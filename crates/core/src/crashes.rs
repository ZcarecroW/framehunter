//! Why the game crashed, as far as it left something behind: its own report, or the entry in Windows' event log.

use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use ts_rs::TS;

use crate::files;

const LONGEST: u64 = 16 << 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Crash.ts")]
pub struct Crash {
    /// Seconds since 1970.
    pub time: i64,
    pub kind: CrashKind,
    /// The game's own words.
    pub message: String,
    /// File the program stopped in, if Windows knows it.
    pub module: Option<String>,
    /// Seconds since the start of the game.
    pub after: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "CrashKind.ts")]
pub enum CrashKind {
    /// The memory of the graphics card was full.
    ChipMemory,
    MainMemory,
    /// The graphics driver stopped answering.
    ChipLost,
    /// Data could not be unpacked: damaged files, or a processor or memory that makes mistakes.
    BadData,
    /// Happened inside of the Python SDK or one of its mods.
    Mods,
    Unknown,
}

/// Newest first, not older than `since` (seconds since 1970).
pub fn all(saved: &Path, since: i64) -> Vec<Crash> {
    let folders = std::fs::read_dir(saved.join("Crashes")).into_iter().flatten().flatten();
    let mut crashes: Vec<Crash> =
        folders.filter_map(|folder| read(&folder.path())).filter(|c| c.time >= since).collect();
    #[cfg(windows)]
    for entry in events::read(since) {
        // The same crash twice: Windows adds the module
        match crashes.iter_mut().find(|c| (c.time - entry.time).abs() < 120) {
            Some(known) => {
                if known.kind == CrashKind::Unknown {
                    known.kind = entry.kind;
                }
                known.module = entry.module;
            }
            None => crashes.push(entry),
        }
    }
    crashes.sort_by_key(|c| std::cmp::Reverse(c.time));
    crashes
}

fn read(folder: &Path) -> Option<Crash> {
    let report = folder.join("CrashContext.runtime-xml");
    let about = std::fs::metadata(&report).ok().filter(|m| m.len() <= LONGEST)?;
    let text = files::read(&report).ok()??;
    let text = String::from_utf8_lossy(&text);
    let value = |name: &str| {
        let start = text.find(&format!("<{name}>"))? + name.len() + 2;
        let end = start + text[start..].find(&format!("</{name}>"))?;
        Some(plain(&text[start..end]))
    };
    let message = value("ErrorMessage").unwrap_or_default();
    let stack = value("CallStack").unwrap_or_default();
    let time = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let crash_type = value("CrashType").unwrap_or_default();
    Some(Crash {
        time,
        kind: kind(&message, &stack, &crash_type),
        message: message.chars().take(600).collect(),
        module: None,
        after: value("SecondsSinceStart").and_then(|s| s.parse().ok()),
    })
}

fn plain(text: &str) -> String {
    let text =
        text.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    text.replace("&amp;", "&")
}

fn kind(message: &str, stack: &str, crash_type: &str) -> CrashKind {
    let (message, stack) = (message.to_ascii_lowercase(), stack.to_ascii_lowercase());
    let says = |words: &[&str]| words.iter().any(|w| message.contains(w));
    // The first lines are where it happened; mods can stand further down without having done anything
    let top: Vec<&str> = stack.lines().filter(|l| !l.trim().is_empty()).take(4).collect();
    if says(&["out of video memory"]) {
        CrashKind::ChipMemory
    } else if says(&["ran out of memory", "out of memory"]) || crash_type.eq_ignore_ascii_case("OutOfMemory")
    {
        CrashKind::MainMemory
    } else if says(&[
        "device removed",
        "device hung",
        "dxgi_error",
        "gpu crash",
        "device_removed",
        "device_hung",
    ]) || crash_type.eq_ignore_ascii_case("GPUCrash")
    {
        CrashKind::ChipLost
    } else if says(&["decompress", "oodle", "corrupt", "failed to uncompress"]) {
        CrashKind::BadData
    } else if top.iter().any(|line| is_mod_part(line)) {
        CrashKind::Mods
    } else {
        CrashKind::Unknown
    }
}

fn is_mod_part(text: &str) -> bool {
    ["unrealsdk", "python3", "sdk_mods"].iter().any(|part| text.contains(part))
}

fn kind_of_module(module: &str) -> CrashKind {
    let module = module.to_ascii_lowercase();
    if is_mod_part(&module) {
        CrashKind::Mods
    } else if ["nvwgf2umx", "nvoglv", "amdxc", "atidxx", "igd12", "d3d12", "dxgi", "nvgpucomp"]
        .iter()
        .any(|m| module.starts_with(m))
    {
        CrashKind::ChipLost
    } else {
        CrashKind::Unknown
    }
}

#[cfg(windows)]
mod events {
    //! "Application Error" in Windows' event log.

    use windows::Win32::System::EventLog::{
        EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender,
        EvtRenderEventXml,
    };
    use windows::core::{HSTRING, w};

    use super::{Crash, kind_of_module, plain};

    struct Handle(EVT_HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: owned by this object.
            let _ = unsafe { EvtClose(self.0) };
        }
    }

    pub fn read(since: i64) -> Vec<Crash> {
        let age = (crate::changes::now() - since).max(0) * 1000;
        let query = HSTRING::from(format!(
            "*[System[Provider[@Name='Application Error'] and EventID=1000 and TimeCreated[timediff(@SystemTime) <= {age}]] \
             and EventData[Data='Borderlands4.exe']]"
        ));
        let flags = EvtQueryChannelPath.0 | EvtQueryReverseDirection.0;
        // SAFETY: the texts live until the call returns; handles are closed by their owner.
        let Ok(results) = (unsafe { EvtQuery(None, w!("Application"), &query, flags) }) else {
            return Vec::new();
        };
        let results = Handle(results);
        let mut crashes = Vec::new();
        for _ in 0..50 {
            let (mut next, mut got) = ([0isize; 1], 0);
            // SAFETY: room for one handle, as the length of the slice says.
            if unsafe { EvtNext(results.0, &mut next, 1000, 0, &mut got) }.is_err() || got == 0 {
                break;
            }
            let event = Handle(EVT_HANDLE(next[0]));
            crashes.extend(text(&event).as_deref().and_then(parse));
        }
        crashes
    }

    fn text(event: &Handle) -> Option<String> {
        let mut buffer = vec![0u16; 32 << 10];
        let (mut used, mut count) = (0, 0);
        let size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer has the size that is passed.
        unsafe {
            EvtRender(
                None,
                event.0,
                EvtRenderEventXml.0,
                size,
                Some(buffer.as_mut_ptr().cast()),
                &mut used,
                &mut count,
            )
        }
        .ok()?;
        let end = buffer.iter().position(|c| *c == 0)?;
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    /// `<TimeCreated SystemTime='2026-12-24T18:03:21.1234567Z'/> … <Data Name='ModuleName'>nvwgf2umx.dll</Data>`
    pub(super) fn parse(xml: &str) -> Option<Crash> {
        let after = |start: &str| xml.find(start).map(|at| &xml[at + start.len()..]);
        let time = after("SystemTime=")?.trim_start_matches(['\'', '"']);
        let time = seconds(time.get(..19)?)?;
        let data: Vec<String> = xml
            .split("<Data")
            .skip(1)
            .filter_map(|d| Some(plain(d.split_once('>')?.1.split_once("</Data>")?.0)))
            .collect();
        // Name, version and time stamp of the program, then of the module, then the error
        let module = data.get(3).filter(|m| !m.is_empty())?.clone();
        let code = data.get(6).cloned().unwrap_or_default();
        Some(Crash {
            time,
            kind: kind_of_module(&module),
            message: format!("{module} (0x{code})"),
            module: Some(module),
            after: None,
        })
    }

    /// `2026-12-24T18:03:21` in UTC to seconds since 1970.
    fn seconds(text: &str) -> Option<i64> {
        let mut parts = text.split(['-', 'T', ':']).map(|p| p.parse::<i64>().ok());
        let mut next = || parts.next()?;
        let (year, month, day, hour, minute, second) = (next()?, next()?, next()?, next()?, next()?, next()?);
        // Days since 1970 (Howard Hinnant's days_from_civil)
        let shifted = if month <= 2 { year - 1 } else { year };
        let era = shifted.div_euclid(400);
        let of_era = shifted - era * 400;
        let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
        Some(days * 86_400 + hour * 3600 + minute * 60 + second)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::crashes::CrashKind;

        #[test]
        fn reads_an_entry_of_the_event_log() {
            let xml = "<Event><System><Provider Name='Application Error'/><TimeCreated SystemTime='2026-12-24T18:03:21.1234567Z'/></System>\
                <EventData><Data Name='AppName'>Borderlands4.exe</Data><Data>5.5.4.0</Data><Data>671</Data>\
                <Data Name='ModuleName'>nvwgf2umx.dll</Data><Data>32.0</Data><Data>1</Data><Data>c0000005</Data></EventData></Event>";
            let crash = parse(xml).unwrap();
            assert_eq!((crash.time, crash.kind), (1_798_135_401, CrashKind::ChipLost));
            assert_eq!(crash.message, "nvwgf2umx.dll (0xc0000005)");
            assert!(parse("<Event/>").is_none());
            assert_eq!(seconds("1970-01-01T00:00:00"), Some(0));
            assert_eq!(seconds("2024-02-29T12:00:00"), Some(1_709_208_000));
        }

        #[test]
        fn asks_the_real_log_without_trouble() {
            assert!(read(crate::changes::now() - 60).len() < 50);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(dir: &Path, name: &str, xml: &str) {
        files::write(&dir.join("Crashes").join(name).join("CrashContext.runtime-xml"), xml.as_bytes())
            .unwrap();
    }

    #[test]
    fn explains_the_common_crashes() {
        let of = |message: &str, stack: &str, crash_type: &str| kind(message, stack, crash_type);
        for (message, expected) in [
            ("Out of video memory trying to allocate a rendering resource.", CrashKind::ChipMemory),
            ("Ran out of memory allocating 8388608 bytes with alignment 16.", CrashKind::MainMemory),
            ("GPU Crashed or D3D Device Removed. DXGI_ERROR_DEVICE_HUNG", CrashKind::ChipLost),
            ("Failed to decompress shader with Oodle", CrashKind::BadData),
            ("Unhandled Exception: EXCEPTION_ACCESS_VIOLATION", CrashKind::Unknown),
        ] {
            assert_eq!(of(message, "", ""), expected, "{message}");
        }
        assert_eq!(of("EXCEPTION", "unrealsdk\nBorderlands4", "Crash"), CrashKind::Mods);
        let below = "Borderlands4\nBorderlands4\nBorderlands4\nBorderlands4\npython313";
        assert_eq!(of("EXCEPTION", below, "Crash"), CrashKind::Unknown);
        assert_eq!(of("", "", "GPUCrash"), CrashKind::ChipLost);
    }

    #[test]
    fn reads_the_reports_of_the_game() {
        let dir = tempfile::tempdir().unwrap();
        report(
            dir.path(),
            "UECC-Windows-1",
            "<FGenericCrashContext><RuntimeProperties><CrashType>Crash</CrashType><ErrorMessage>Out of video memory &amp; more\
             </ErrorMessage><SecondsSinceStart>754</SecondsSinceStart></RuntimeProperties></FGenericCrashContext>",
        );
        report(dir.path(), "UECC-Windows-2", "not xml at all");
        std::fs::create_dir_all(dir.path().join("Crashes/empty")).unwrap();
        let crashes = all(dir.path(), crate::changes::now() - 60);
        let known = crashes.iter().find(|c| c.kind == CrashKind::ChipMemory).unwrap();
        assert_eq!((known.message.as_str(), known.after), ("Out of video memory & more", Some(754)));
        assert!(all(dir.path(), crate::changes::now() + 60).is_empty(), "only what is new");
        assert!(all(Path::new("Z:/nowhere"), i64::MAX).is_empty());
    }
}
