//! A play session: get everything ready, start the game, and clean up when it is closed. Runs on its own thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use bl4_files::locate::{self, Store};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::crashes::{self, Crash};
use crate::game::{self, Game};
use crate::saves::{BackupReason, Saves};
use crate::{Error, Result, changes};

/// Skips the clips of 2K and Gearbox. Unreal's own option, it exists in the game's program.
const NO_LOGOS: &str = "-NoStartupMovies";
/// Cloud sync, updates and questions of the store take their time.
const START_TIME: Duration = Duration::from_secs(300);
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// What happens around a session. Everything that touches other programs is off until the user wants it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "PlayOptions.ts")]
pub struct PlayOptions {
    pub skip_logos: bool,
    pub back_up_saves: bool,
    /// Record hitches while playing.
    pub record: bool,
    /// File names of programs that are asked to close first.
    pub close: Vec<String>,
    /// Start them again afterwards.
    pub reopen: bool,
}

impl Default for PlayOptions {
    fn default() -> Self {
        Self { skip_logos: true, back_up_saves: true, record: false, close: Vec::new(), reopen: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Phase.ts")]
pub enum Phase {
    Preparing,
    /// The store was asked, the game is not there yet.
    Starting,
    Playing,
    Ending,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "PlayReport.ts")]
pub struct PlayReport {
    /// Seconds since 1970.
    pub started: i64,
    pub seconds: u32,
    pub backed_up: bool,
    /// Programs that did not close, mostly because they ask something.
    pub still_open: Vec<String>,
    pub crash: Option<Crash>,
}

/// Runs a whole session. `watch` hears about every phase and can record while playing; `stop` ends the waiting, never
/// the game.
pub fn play(
    game: &Game,
    saves: &Saves,
    options: &PlayOptions,
    stop: &AtomicBool,
    mut watch: impl FnMut(Phase) -> Result<()>,
) -> Result<PlayReport> {
    game.check_idle()?;
    watch(Phase::Preparing)?;
    let mut report = PlayReport { started: changes::now(), ..PlayReport::default() };
    if options.back_up_saves {
        // Without a copy nothing starts: that is what the option promises
        report.backed_up = saves.back_up(BackupReason::BeforePlay)?.is_some();
    }
    let closed = programs::close(&options.close);
    report.still_open = closed.still_open;
    let session = (|| {
        watch(Phase::Starting)?;
        launch(game, options.skip_logos)?;
        wait_for_start(stop)?;
        let start = Instant::now();
        watch(Phase::Playing)?;
        while let Some(running) = game::running().filter(|_| !stop.load(Relaxed)) {
            // Windows wakes this thread when the game ends; the short steps are only for `stop`
            while !stop.load(Relaxed) && !running.has_ended_within(LOOK_EVERY) {}
        }
        report.seconds = start.elapsed().as_secs() as u32;
        watch(Phase::Ending)
    })();
    if options.reopen {
        programs::open(&closed.gone);
    }
    session?;
    // Its report needs a moment to be written
    std::thread::sleep(Duration::from_secs(2));
    report.crash = crashes::all(&game.saved, report.started).into_iter().next();
    Ok(report)
}

fn wait_for_start(stop: &AtomicBool) -> Result<()> {
    let start = Instant::now();
    while !game::is_running() {
        if stop.load(Relaxed) || start.elapsed() > START_TIME {
            return Err(Error::DidNotStart);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

/// Starts the game through its store, as a double click there would.
pub fn launch(game: &Game, skip_logos: bool) -> Result<()> {
    match call(game, locate::steam_folder().as_deref(), skip_logos) {
        Some((file, options)) => programs::start(&file, &options),
        None => Err(Error::DidNotStart),
    }
}

/// Program or address to open, and its options.
fn call(game: &Game, steam: Option<&Path>, skip_logos: bool) -> Option<(PathBuf, Vec<&'static str>)> {
    let logos = skip_logos.then_some(NO_LOGOS);
    match &game.install.store {
        Store::Steam => {
            let options = ["-applaunch", locate::STEAM_APP].into_iter().chain(logos).collect();
            Some((steam?.join("steam.exe"), options))
        }
        // Epic's launcher takes no options with this address
        Store::Epic => Some((game.install.launch.clone()?.into(), Vec::new())),
        Store::Other => {
            let starter = game.install.folder.join("Borderlands4.exe");
            let exe = if starter.is_file() { starter } else { game.install.exe() };
            Some((exe, logos.into_iter().collect()))
        }
    }
}

#[cfg(windows)]
mod programs {
    //! Asks other programs to close, the way the X in their corner does. Nothing is ever forced.

    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SW_SHOWMINNOACTIVE,
        SW_SHOWNORMAL, WM_CLOSE,
    };
    use windows::core::{BOOL, HSTRING, w};

    use crate::{Error, Result};

    #[derive(Default)]
    pub struct Closed {
        pub gone: Vec<PathBuf>,
        pub still_open: Vec<String>,
    }

    pub fn close(names: &[String]) -> Closed {
        if names.is_empty() {
            return Closed::default();
        }
        let running = running(names);
        let ids: BTreeSet<u32> = running.iter().map(|(id, _, _)| *id).collect();
        for window in windows_of(&ids) {
            // SAFETY: the window may be gone by now, then nothing happens.
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        let start = Instant::now();
        let mut open = running.clone();
        while !open.is_empty() && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(400));
            open = self::running(names);
        }
        let mut closed = Closed::default();
        for (_, name, path) in running {
            let is_open = open.iter().any(|(_, other, _)| *other == name);
            match path {
                _ if is_open && !closed.still_open.contains(&name) => closed.still_open.push(name),
                Some(path) if !is_open && !closed.gone.contains(&path) => closed.gone.push(path),
                _ => {}
            }
        }
        closed
    }

    pub fn open(paths: &[PathBuf]) {
        for path in paths {
            if let Err(error) = run(path, "", true) {
                log::warn!("{} did not start again: {error}", path.display());
            }
        }
    }

    /// A program or an address. The options are our own constants without blanks.
    pub fn start(file: &Path, options: &[&str]) -> Result<()> {
        run(file, &options.join(" "), false)
    }

    fn run(file: &Path, options: &str, quietly: bool) -> Result<()> {
        let show = if quietly { SW_SHOWMINNOACTIVE } else { SW_SHOWNORMAL };
        let (file, options) = (HSTRING::from(file.as_os_str()), HSTRING::from(options));
        // SAFETY: all texts live until the call returns. The answer is a number above 32 when it worked.
        let answer = unsafe { ShellExecuteW(None, w!("open"), &file, &options, None, show) };
        if answer.0 as usize > 32 { Ok(()) } else { Err(Error::Invalid(format!("{file} did not start"))) }
    }

    fn running(names: &[String]) -> Vec<(u32, String, Option<PathBuf>)> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
        let Ok(mut machine) = sysinfo::System::new() else { return Vec::new() };
        let what = ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet);
        machine.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        let own = std::process::id();
        let all = machine.processes().iter().filter(|(id, _)| id.as_u32() != own);
        all.filter_map(|(id, process)| {
            let name = process.name().to_string_lossy().into_owned();
            let wanted = names.iter().any(|n| n.eq_ignore_ascii_case(&name));
            wanted.then(|| (id.as_u32(), name, process.exe().map(Path::to_path_buf)))
        })
        .collect()
    }

    fn windows_of(ids: &BTreeSet<u32>) -> Vec<HWND> {
        extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
            // SAFETY: `list` is the vector below; it lives until EnumWindows returns.
            let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
            list.push(window);
            true.into()
        }
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: see `collect`.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM((&raw mut all) as isize)) };
        all.retain(|window| {
            let mut id = 0;
            // SAFETY: the window may be gone by now, then the id stays 0.
            unsafe {
                GetWindowThreadProcessId(*window, Some(&mut id)) != 0
                    && IsWindowVisible(*window).as_bool()
                    && ids.contains(&id)
            }
        });
        all
    }
}

#[cfg(not(windows))]
mod programs {
    use std::path::{Path, PathBuf};

    use crate::{Error, Result};

    #[derive(Default)]
    pub struct Closed {
        pub gone: Vec<PathBuf>,
        pub still_open: Vec<String>,
    }

    pub fn close(_: &[String]) -> Closed {
        Closed::default()
    }

    pub fn open(_: &[PathBuf]) {}

    pub fn start(_: &Path, _: &[&str]) -> Result<()> {
        Err(Error::DidNotStart)
    }
}

#[cfg(test)]
mod tests {
    use bl4_files::locate::Install;

    use super::*;

    fn game(store: Store, launch: Option<&str>) -> Game {
        let install = Install {
            folder: "C:/Games/BL4".into(),
            store,
            build: None,
            busy: false,
            launch: launch.map(str::to_owned),
            language: None,
        };
        Game { install, saved: "C:/none".into() }
    }

    #[test]
    fn starts_through_the_store() {
        let steam = Path::new("C:/Steam");
        let (file, options) = call(&game(Store::Steam, None), Some(steam), true).unwrap();
        assert_eq!(file, steam.join("steam.exe"));
        assert_eq!(options, ["-applaunch", "1285190", "-NoStartupMovies"]);
        assert_eq!(call(&game(Store::Steam, None), Some(steam), false).unwrap().1.len(), 2);
        assert!(call(&game(Store::Steam, None), None, true).is_none());
        let address = "com.epicgames.launcher://apps/a%3Ab%3Ac?action=launch&silent=true";
        let (file, options) = call(&game(Store::Epic, Some(address)), None, true).unwrap();
        assert_eq!((file.to_str().unwrap(), options.len()), (address, 0));
        let (file, options) = call(&game(Store::Other, None), None, true).unwrap();
        assert!(file.ends_with("OakGame/Binaries/Win64/Borderlands4.exe") && options == ["-NoStartupMovies"]);
    }

    #[test]
    fn closes_nothing_by_default() {
        let options = PlayOptions::default();
        assert!(options.close.is_empty() && !options.record);
        assert_eq!(serde_json::from_str::<PlayOptions>("{}").unwrap(), options);
        assert!(programs::close(&["no-such-program.exe".into()]).gone.is_empty());
    }
}
