//! Looks at the PC once per second while a recording runs. Asks Windows only, never the game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_HCOUNTER,
    PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{PCWSTR, w};

use super::analysis::Sample;
use super::clock;

pub struct Sampler {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Vec<Sample>>>,
}

impl Sampler {
    /// `game`: file name of the program that is recorded.
    pub fn start(game: &str) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, game) = (stop.clone(), game.to_owned());
        let thread = std::thread::Builder::new().name("sampler".into()).spawn(move || run(&game, &flag)).ok();
        Self { stop, thread }
    }

    pub fn stop(mut self) -> Vec<Sample> {
        self.stop.store(true, Relaxed);
        self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or_default()
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn run(game: &str, stop: &AtomicBool) -> Vec<Sample> {
    let counters = Counters::open();
    let caches = shader_caches();
    let mut machine = sysinfo::System::new().ok();
    let mut cache = size(&caches);
    let mut samples = Vec::new();
    let mut ids: Vec<u32> = Vec::new();
    let mut other = (0.0, String::new());
    let mut next = Instant::now();
    while !stop.load(Relaxed) {
        next += Duration::from_secs(1);
        while Instant::now() < next && !stop.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
        }
        // The list of all programs costs the most: every third second is enough
        if samples.len() % 3 == 0
            && let Some(machine) = &mut machine
        {
            (ids, other) = programs(machine, game);
        }
        let grown = size(&caches);
        let (chip_memory_used_mb, memory_free_mb, pages_read) =
            counters.as_ref().map_or((0, 0, 0.0), Counters::read);
        samples.push(Sample {
            at: clock::now(),
            game_in_front: ids.is_empty() || foreground().is_some_and(|id| ids.contains(&id)),
            chip_memory_used_mb,
            memory_free_mb,
            pages_read,
            other_cores: other.0,
            other_program: other.1.clone(),
            cache_grown_kb: grown.saturating_sub(cache) >> 10,
        });
        cache = grown;
    }
    samples
}

fn foreground() -> Option<u32> {
    let mut id = 0;
    // SAFETY: the window may be gone by now, then the id stays 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id)) };
    (id != 0).then_some(id)
}

/// Ids of the game, and the program that uses the processor most, in cores.
fn programs(machine: &mut sysinfo::System, game: &str) -> (Vec<u32>, (f32, String)) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
    let what = ProcessRefreshKind::nothing().with_cpu();
    machine.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
    let mut ids = Vec::new();
    let mut sums = BTreeMap::<String, f32>::new();
    for (id, process) in machine.processes() {
        let name = process.name().to_string_lossy();
        if name.eq_ignore_ascii_case(game) {
            ids.push(id.as_u32());
        // "System Idle Process" is no program, and PresentMon belongs to us
        } else if id.as_u32() > 4 && !name.starts_with("PresentMon") {
            *sums.entry(name.into_owned()).or_default() += process.cpu_usage() / 100.0;
        }
    }
    let busiest = sums.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
    (ids, (busiest.1, busiest.0))
}

/// Where NVIDIA, AMD, Intel and Windows keep finished shaders.
fn shader_caches() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Vec::new() };
    [r"NVIDIA\DXCache", r"AMD\DxcCache", r"AMD\DxCache", r"Intel\ShaderCache", "D3DSCache"]
        .iter()
        .map(|part| local.join(part))
        .filter(|dir| dir.is_dir())
        .collect()
}

fn size(folders: &[PathBuf]) -> u64 {
    let files =
        |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok());
    folders.iter().flat_map(|dir| files(dir)).map(|about| about.len()).sum()
}

/// Windows' performance counters.
struct Counters {
    query: PDH_HQUERY,
    chip_memory: PDH_HCOUNTER,
    memory_free: PDH_HCOUNTER,
    pages_read: PDH_HCOUNTER,
}

impl Counters {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: plain out-parameter; closed in `drop`.
        if unsafe { PdhOpenQueryW(None, 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut counter = PDH_HCOUNTER::default();
            // SAFETY: the query is open. A counter this PC lacks stays empty and reads as nothing.
            unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
            counter
        };
        let counters = Self {
            query,
            chip_memory: add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage")),
            memory_free: add(w!(r"\Memory\Available MBytes")),
            pages_read: add(w!(r"\Memory\Pages Input/sec")),
        };
        // Rates need a first look to compare with
        unsafe { PdhCollectQueryData(query) };
        Some(counters)
    }

    /// Used graphics memory and free memory in MB, pages read per second.
    fn read(&self) -> (u64, u64, f64) {
        // SAFETY: the query is open.
        unsafe { PdhCollectQueryData(self.query) };
        let value = |counter: PDH_HCOUNTER| {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: with this format the answer is a number with decimals.
            let status = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value) };
            if status == 0 { unsafe { value.Anonymous.doubleValue } } else { 0.0 }
        };
        (self.largest(self.chip_memory) >> 20, value(self.memory_free) as u64, value(self.pages_read))
    }

    /// The chip with the most used memory is the one that plays.
    fn largest(&self, counter: PDH_HCOUNTER) -> u64 {
        let (mut size, mut count) = (0, 0);
        // SAFETY: the first call only asks for the size; the buffer is aligned like the items and exactly that large.
        unsafe {
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, None)
                != PDH_MORE_DATA
            {
                return 0;
            }
            let length = (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); length];
            let buffer = Some(items.as_mut_ptr());
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, buffer) != 0 {
                return 0;
            }
            let values = items.iter().take(count as usize).map(|i| i.FmtValue.Anonymous.largeValue);
            values.max().and_then(|v| u64::try_from(v).ok()).unwrap_or(0)
        }
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, not used after this.
        unsafe { PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_at_this_pc() {
        let look = |millis| {
            let sampler = Sampler::start("no-such-game.exe");
            std::thread::sleep(Duration::from_millis(millis));
            sampler.stop()
        };
        let mut samples = look(2300);
        assert!(samples.len() <= 4, "{}", samples.len());
        if samples.len() < 2 {
            // A PC that is busy with other tests needs longer for its first look
            samples = look(12_000);
        }
        assert!(samples.len() >= 2, "{}", samples.len());
        assert!(samples.windows(2).all(|s| s[0].at < s[1].at));
        assert!(samples.iter().all(|s| s.memory_free_mb > 0 && s.game_in_front), "{samples:?}");
    }
}
