//! Room on the drive: what the game's folder takes, and what of it the game never reads.
//!
//! Emptying makes holes inside of the game's files (NTFS calls such files "sparse"). Names, lengths and every byte that
//! is still needed stay as they are, so neither the game nor the store sees a difference. The data itself is gone: only
//! the store can bring it back, by checking its files and loading what is missing.

use std::ops::Range;
use std::path::Path;

use bl4_files::layers::GamePaks;
use bl4_files::locate::Install;
use bl4_files::waste::{self, Waste};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Error, Result};

/// The game's default voices. Without them the first mission stops with "required content" (reported by a user of bl-slim).
const DEFAULT_VOICES: &str = "English(US)";
/// Folder of the voices, language tag, name in Steam.
const LANGUAGES: [(&str, &str, &str); 8] = [
    (DEFAULT_VOICES, "en", "english"),
    ("German", "de", "german"),
    ("French(France)", "fr", "french"),
    ("Italian", "it", "italian"),
    ("Spanish(Spain)", "es", "spanish"),
    ("Japanese", "ja", "japanese"),
    ("Korean", "ko", "koreana"),
    ("Chinese(Simplified)", "zh", "schinese"),
];

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Space.ts")]
pub struct Space {
    /// Bytes that the game's folder takes on the drive.
    pub used: u64,
    /// Bytes that are still free on that drive.
    pub free: u64,
    /// `false`: this drive cannot make holes in files (exFAT, some network drives).
    pub possible: bool,
    /// Data that later patches have replaced.
    pub old_copies: Room,
    pub voices: Vec<Voice>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Room.ts")]
pub struct Room {
    /// Still on the drive.
    pub there: u64,
    /// Emptied already.
    pub gone: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Voice.ts")]
pub struct Voice {
    /// The game's own name for the language, e.g. `Spanish(Spain)`.
    pub id: String,
    /// Language tag for a readable name, if it is known.
    pub tag: Option<String>,
    pub room: Room,
    pub keep: Option<KeepReason>,
}

/// Why voices should stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "KeepReason.ts")]
pub enum KeepReason {
    /// The game falls back to them: they cannot be removed.
    Always,
    /// The language chosen in Steam.
    Store,
    /// The language of Windows.
    Windows,
}

/// What the user wants to be gone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SpaceWish.ts")]
pub struct SpaceWish {
    pub old_copies: bool,
    /// Ids of [`Voice`]s.
    pub voices: Vec<String>,
}

pub fn look(install: &Install) -> Result<Space> {
    let paks = GamePaks::scan(&install.paks())?;
    let windows = system_language();
    let voices = waste::voices(&paks)?
        .into_iter()
        .map(|(id, list)| {
            let known = LANGUAGES.iter().find(|(name, ..)| *name == id);
            Ok(Voice {
                tag: known.map(|(_, tag, _)| (*tag).to_owned()),
                keep: keep(&id, install.language.as_deref(), windows.as_deref()),
                room: room(&list)?,
                id,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Space {
        used: folder_size(&install.folder),
        free: free_bytes(&install.folder),
        possible: can_have_holes(&install.folder),
        old_copies: room(&waste::old_copies(&paks)?)?,
        voices,
    })
}

fn keep(id: &str, steam: Option<&str>, windows: Option<&str>) -> Option<KeepReason> {
    let (name, tag, store) = LANGUAGES.iter().find(|(name, ..)| *name == id)?;
    let is_windows = |locale: &str| locale.split('-').next().is_some_and(|l| l.eq_ignore_ascii_case(tag));
    if *name == DEFAULT_VOICES {
        Some(KeepReason::Always)
    } else if steam.is_some_and(|l| l.eq_ignore_ascii_case(store)) {
        Some(KeepReason::Store)
    } else {
        windows.is_some_and(is_windows).then_some(KeepReason::Windows)
    }
}

/// Empties what the user has chosen and returns the bytes that Windows gave back. What is to go is worked out anew right
/// before: a game update since the last look must not lead to wrong places. If it is cut off half-way, nothing is
/// broken - every single hole lies in data that nobody reads.
pub fn empty(install: &Install, wish: &SpaceWish, idle: impl Fn() -> Result<()>) -> Result<u64> {
    if wish.voices.iter().any(|id| id == DEFAULT_VOICES) {
        return Err(Error::NotAllowed(format!("the game needs {DEFAULT_VOICES}")));
    }
    idle()?;
    if !can_have_holes(&install.folder) {
        return Err(Error::NotAllowed("this drive cannot make holes in files".into()));
    }
    let paks = GamePaks::scan(&install.paks())?;
    let mut list = if wish.old_copies { waste::old_copies(&paks)? } else { Vec::new() };
    for (id, voices) in waste::voices(&paks)? {
        if wish.voices.contains(&id) {
            list.extend(voices);
        }
    }
    let mut won = 0;
    for waste in &list {
        idle()?; // the game may have been started meanwhile
        let before = size_on_drive(&waste.file);
        punch(waste)?;
        won += before.saturating_sub(size_on_drive(&waste.file));
    }
    Ok(won)
}

fn room(list: &[Waste]) -> Result<Room> {
    let mut room = Room::default();
    for waste in list {
        let there = match allocated(waste)? {
            None => waste.bytes(),
            Some(parts) => waste.holes.iter().map(|hole| overlap(hole, &parts)).sum(),
        };
        room.there += there;
        room.gone += waste.bytes() - there;
    }
    Ok(room)
}

/// Bytes of `hole` that lie in one of the `parts`.
fn overlap(hole: &Range<u64>, parts: &[Range<u64>]) -> u64 {
    parts.iter().map(|p| p.end.min(hole.end).saturating_sub(p.start.max(hole.start))).sum()
}

fn folder_size(folder: &Path) -> u64 {
    let Ok(items) = std::fs::read_dir(folder) else { return 0 };
    items
        .flatten()
        .map(|item| match item.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&item.path()),
            Ok(kind) if kind.is_file() => size_on_drive(&item.path()),
            _ => 0,
        })
        .sum()
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::fs::File;
    use std::ops::Range;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use bl4_files::waste::Waste;
    use windows::Win32::Foundation::{
        ERROR_MORE_DATA, FILETIME, GetLastError, HANDLE, NO_ERROR, SetLastError,
    };
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_SPARSE_FILE, GetCompressedFileSizeW, GetDiskFreeSpaceExW, GetVolumeInformationW,
        GetVolumePathNameW, INVALID_FILE_SIZE, SetFileTime,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        FILE_ALLOCATED_RANGE_BUFFER, FILE_ZERO_DATA_INFORMATION, FSCTL_QUERY_ALLOCATED_RANGES,
        FSCTL_SET_SPARSE, FSCTL_SET_ZERO_DATA,
    };
    use windows::core::PCWSTR;

    use crate::error::at;
    use crate::{Error, Result};

    /// `FILE_SUPPORTS_SPARSE_FILES`
    const SPARSE_FILES: u32 = 0x40;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    fn handle(file: &File) -> HANDLE {
        HANDLE(file.as_raw_handle())
    }

    /// Bytes a file really takes.
    pub fn size_on_drive(path: &Path) -> u64 {
        let name = wide(path);
        let mut high = 0;
        // SAFETY: the name ends with a zero and lives longer than the call. `INVALID_FILE_SIZE` is also a real size;
        // only the last error tells them apart.
        let (low, error) = unsafe {
            SetLastError(NO_ERROR);
            (GetCompressedFileSizeW(PCWSTR(name.as_ptr()), Some(&mut high)), GetLastError())
        };
        if low == INVALID_FILE_SIZE && error != NO_ERROR { 0 } else { u64::from(high) << 32 | u64::from(low) }
    }

    pub fn free_bytes(folder: &Path) -> u64 {
        let name = wide(folder);
        let mut free = 0;
        // SAFETY: as above; a failure leaves 0.
        let _ = unsafe { GetDiskFreeSpaceExW(PCWSTR(name.as_ptr()), Some(&mut free), None, None) };
        free
    }

    pub fn can_have_holes(folder: &Path) -> bool {
        let name = wide(folder);
        let (mut root, mut flags) = (vec![0u16; name.len() + 8], 0);
        // SAFETY: `root` is longer than the path it is made from and ends with a zero.
        unsafe {
            GetVolumePathNameW(PCWSTR(name.as_ptr()), &mut root).is_ok()
                && GetVolumeInformationW(PCWSTR(root.as_ptr()), None, None, None, Some(&mut flags), None)
                    .is_ok()
                && flags & SPARSE_FILES != 0
        }
    }

    /// `de-DE`
    pub fn system_language() -> Option<String> {
        let mut name = [0u16; 85];
        // SAFETY: the buffer has the length the function documents as the longest.
        let length = unsafe { GetUserDefaultLocaleName(&mut name) };
        let text = usize::try_from(length).ok()?.checked_sub(1).and_then(|n| name.get(..n))?;
        Some(String::from_utf16_lossy(text))
    }

    /// The parts of the file that take room; `None` = all of it.
    pub fn allocated(waste: &Waste) -> Result<Option<Vec<Range<u64>>>> {
        let path = &waste.file;
        let file = File::open(path).map_err(at(path))?;
        let about = file.metadata().map_err(at(path))?;
        if about.file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE.0 == 0 {
            return Ok(None);
        }
        let mut found = Vec::new();
        let mut from = 0i64;
        let end = i64::try_from(about.len()).map_err(|e| Error::Invalid(e.to_string()))?;
        while from < end {
            let question = FILE_ALLOCATED_RANGE_BUFFER { FileOffset: from, Length: end - from };
            let mut answer = [FILE_ALLOCATED_RANGE_BUFFER::default(); 512];
            let mut bytes = 0;
            // SAFETY: both buffers are plain structures of exactly the size that is named.
            let done = unsafe {
                DeviceIoControl(
                    handle(&file),
                    FSCTL_QUERY_ALLOCATED_RANGES,
                    Some((&raw const question).cast::<c_void>()),
                    size_of_val(&question) as u32,
                    Some(answer.as_mut_ptr().cast::<c_void>()),
                    size_of_val(&answer) as u32,
                    Some(&mut bytes),
                    None,
                )
            };
            let more = done.as_ref().is_err_and(|e| e.code() == ERROR_MORE_DATA.to_hresult());
            if !more {
                done.map_err(|e| at(path)(e.into()))?;
            }
            let count = bytes as usize / size_of::<FILE_ALLOCATED_RANGE_BUFFER>();
            for part in answer.iter().take(count) {
                found.push(part.FileOffset as u64..(part.FileOffset + part.Length) as u64);
                from = part.FileOffset + part.Length;
            }
            if !more || count == 0 {
                break;
            }
        }
        Ok(Some(found))
    }

    /// Makes the holes. Nobody else may have the file open meanwhile, and it keeps its time: for the store it is the same file.
    pub fn punch(waste: &Waste) -> Result<()> {
        let path = &waste.file;
        let file =
            std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(path).map_err(at(path))?;
        let about = file.metadata().map_err(at(path))?;
        if about.len() != waste.len || waste.holes.iter().any(|hole| hole.end > waste.len) {
            return Err(Error::Damaged {
                path: path.clone(),
                reason: "it has changed since the last look".into(),
            });
        }
        let control = |code, input: Option<&FILE_ZERO_DATA_INFORMATION>| {
            let size = input.map_or(0, |i| size_of_val(i) as u32);
            let input = input.map(|i| std::ptr::from_ref(i).cast::<c_void>());
            // SAFETY: the input is one plain structure of exactly the size that is named, or nothing.
            unsafe { DeviceIoControl(handle(&file), code, input, size, None, 0, Some(&mut 0), None) }
                .map_err(|e| at(path)(e.into()))
        };
        control(FSCTL_SET_SPARSE, None)?;
        let result = waste.holes.iter().try_for_each(|hole| {
            let place = FILE_ZERO_DATA_INFORMATION {
                FileOffset: hole.start as i64,
                BeyondFinalZero: hole.end as i64,
            };
            control(FSCTL_SET_ZERO_DATA, Some(&place))
        });
        let time = about.last_write_time();
        let time = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
        // SAFETY: the handle is open for writing. Without the old time the app would only look at the game once more.
        let _ = unsafe { SetFileTime(handle(&file), None, None, Some(&time)) };
        result
    }
}

#[cfg(windows)]
use system::{allocated, can_have_holes, free_bytes, punch, size_on_drive, system_language};

#[cfg(not(windows))]
mod other {
    use super::*;
    pub fn size_on_drive(path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |about| about.len())
    }
    pub fn free_bytes(_: &Path) -> u64 {
        0
    }
    pub fn can_have_holes(_: &Path) -> bool {
        false
    }
    pub fn system_language() -> Option<String> {
        None
    }
    pub fn allocated(_: &Waste) -> Result<Option<Vec<Range<u64>>>> {
        Ok(None)
    }
    pub fn punch(_: &Waste) -> Result<()> {
        Err(Error::NotAllowed("only on Windows".into()))
    }
}
#[cfg(not(windows))]
use other::*;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const MB: usize = 1 << 20;

    #[test]
    fn makes_holes_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        assert!(can_have_holes(dir.path()), "the temporary folder lies on a drive without sparse files");
        let file = dir.path().join("pakchunk7-Windows_0_P.ucas");
        let data: Vec<u8> = (0..12 * MB + 123).map(|i| (i * 31 % 251) as u8 + 1).collect();
        std::fs::write(&file, &data).unwrap();
        let about = std::fs::metadata(&file).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));

        let holes = vec![MB as u64..4 * MB as u64, 6 * MB as u64..11 * MB as u64];
        let waste = Waste { file: file.clone(), len: data.len() as u64, holes };
        assert_eq!(room(std::slice::from_ref(&waste)).unwrap(), Room { there: 8 * MB as u64, gone: 0 });
        let before = size_on_drive(&file);
        punch(&waste).unwrap();
        // A file with holes counts in whole units: its last, unfinished one weighs a little more
        let won = before - size_on_drive(&file);
        assert!(won.abs_diff(8 * MB as u64) < 64 << 10, "{won}");
        assert_eq!(room(std::slice::from_ref(&waste)).unwrap(), Room { there: 0, gone: 8 * MB as u64 });

        let now = std::fs::metadata(&file).unwrap();
        assert_eq!((now.len(), now.modified().unwrap()), (about.len(), about.modified().unwrap()));
        let left = std::fs::read(&file).unwrap();
        for (i, (new, old)) in left.iter().zip(&data).enumerate() {
            let in_hole = waste.holes.iter().any(|h| h.contains(&(i as u64)));
            assert!(*new == if in_hole { 0 } else { *old }, "byte {i}");
        }
        punch(&waste).unwrap(); // once more does no harm
    }

    #[test]
    fn a_file_that_changed_or_is_open_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.ucas");
        std::fs::write(&file, vec![1; 2 * MB]).unwrap();
        let (hole, too_long) = (0..MB as u64, 0..3 * MB as u64);
        let shorter = Waste { file: file.clone(), len: MB as u64, holes: vec![hole.clone()] };
        assert!(matches!(punch(&shorter), Err(Error::Damaged { .. })));
        let outside = Waste { file: file.clone(), len: 2 * MB as u64, holes: vec![too_long] };
        assert!(matches!(punch(&outside), Err(Error::Damaged { .. })));
        let reader = std::fs::File::open(&file).unwrap();
        let right = Waste { file: file.clone(), len: 2 * MB as u64, holes: vec![hole] };
        assert!(punch(&right).is_err());
        drop(reader);
        assert_eq!(std::fs::read(&file).unwrap(), vec![1; 2 * MB]);
    }

    #[test]
    fn many_holes_are_counted_completely() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.ucas");
        let unit = 64 << 10;
        std::fs::write(&file, vec![1u8; 1400 * unit]).unwrap();
        let holes = (0..700).map(|i| (2 * i * unit) as u64..((2 * i + 1) * unit) as u64).collect();
        let waste = Waste { file, len: (1400 * unit) as u64, holes };
        punch(&waste).unwrap();
        assert_eq!(allocated(&waste).unwrap().unwrap().len(), 700);
        assert_eq!(room(&[waste]).unwrap(), Room { there: 0, gone: (700 * unit) as u64 });
    }

    #[test]
    fn keeps_the_voices_somebody_needs() {
        use KeepReason::*;
        assert_eq!(keep("English(US)", Some("german"), Some("de-DE")), Some(Always));
        assert_eq!(keep("German", Some("german"), Some("de-DE")), Some(Store));
        assert_eq!(keep("German", Some("english"), Some("de-AT")), Some(Windows));
        assert_eq!(keep("Italian", Some("english"), Some("de-DE")), None);
        assert_eq!(keep("Klingon", None, Some("tlh")), None);
        assert!(system_language().unwrap().len() >= 2);
    }

    /// For a check with the game's real files: copy some of them into `<folder>/OakGame/Content/Paks` first.
    #[test]
    #[ignore = "needs a copy of game files in the folder FRAMEHUNTER_COPY"]
    fn empties_a_copy_of_the_game() {
        let folder = std::path::PathBuf::from(std::env::var_os("FRAMEHUNTER_COPY").unwrap());
        assert!(!folder.to_string_lossy().contains("steamapps"), "a copy, not the game");
        let store = bl4_files::locate::Store::Other;
        let install = Install { folder, store, build: None, busy: false, launch: None, language: None };
        let before = look(&install).unwrap();
        let voices =
            before.voices.iter().filter(|v| v.keep != Some(KeepReason::Always)).map(|v| v.id.clone());
        let wish = SpaceWish { old_copies: true, voices: voices.collect() };
        let won = empty(&install, &wish, || Ok(())).unwrap();
        let after = look(&install).unwrap();
        println!("{before:#?}\n{won} bytes\n{after:#?}");
        assert_eq!(after.old_copies.there, 0);
        assert!(won > 0 && before.used - after.used == won);
    }

    #[test]
    fn overlaps_are_counted_once() {
        assert_eq!(overlap(&(10..20), &[0..12, 15..16, 19..30]), 2 + 1 + 1);
        assert_eq!(overlap(&(10..20), &[0..10, 20..30]), 0);
    }
}
