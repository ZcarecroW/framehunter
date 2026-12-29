//! Copies of the save games. FrameHunter never opens a save: it only copies whole files, and puts them back when the
//! user asks for it.

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::changes::now;
use crate::error::at;
use crate::{Error, Result, files};

const ABOUT: &str = "framehunter.json";
/// Automatic copies: the newest ones, and one for each of the last days.
const NEWEST: usize = 20;
const DAYS: i64 = 30;
/// A save has some hundred kilobytes; anything this large is something else.
const LARGEST: u64 = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "BackupReason.ts")]
pub enum BackupReason {
    /// Made by the user: never removed by itself.
    Manual,
    BeforePlay,
    BeforeMods,
    BeforeRestore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Backup.ts")]
pub struct Backup {
    /// Seconds since 1970, also the file name.
    pub id: i64,
    pub reason: BackupReason,
    pub files: Vec<SaveFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SaveFile.ts")]
pub struct SaveFile {
    /// `<account>/Profiles/client/3.sav`
    pub path: String,
    pub bytes: u64,
    /// Seconds since 1970.
    pub changed: i64,
    pub sha256: String,
}

pub struct Saves {
    /// The game's `SaveGames`.
    source: PathBuf,
    backups: PathBuf,
}

impl Saves {
    pub fn new(source: PathBuf, data: &Path) -> Self {
        Self { source, backups: data.join("saves") }
    }

    /// The saves as they are now.
    pub fn current(&self) -> Result<Vec<SaveFile>> {
        Ok(self.read_all()?.into_iter().map(|(file, _)| file).collect())
    }

    /// Newest first. Files that are no backups of ours are left out.
    pub fn all(&self) -> Vec<Backup> {
        let files = std::fs::read_dir(&self.backups).into_iter().flatten().flatten();
        let mut all: Vec<Backup> = files.filter_map(|f| about(&mut open(&f.path()).ok()??).ok()).collect();
        all.sort_by_key(|b| std::cmp::Reverse(b.id));
        all
    }

    /// `None` when nothing has changed since the last copy, or there is nothing to copy.
    pub fn back_up(&self, reason: BackupReason) -> Result<Option<Backup>> {
        let files = self.read_all()?;
        let same = |b: &Backup| {
            let (old, new) = (
                b.files.iter().map(|f| (&f.path, &f.sha256)),
                files.iter().map(|(f, _)| (&f.path, &f.sha256)),
            );
            old.eq(new)
        };
        let all = self.all();
        if files.is_empty() || all.first().is_some_and(same) {
            return Ok(None);
        }
        // Two copies in the same second need two names
        let id = all.first().map_or(0, |b| b.id + 1).max(now());
        let backup = Backup { id, reason, files: files.iter().map(|(file, _)| file.clone()).collect() };
        let data = pack(&backup, &files)?;
        let path = self.path(id);
        files::write(&path, &data)?;
        // A copy that cannot be read is worse than none
        let written = open(&path)?.ok_or_else(|| Error::Invalid("the backup is gone".into()))?;
        unpack(written, &backup)?;
        self.thin_out(id);
        Ok(Some(backup))
    }

    /// Puts files of a backup back; `only`: some of them. What is there now is copied first.
    pub fn restore(&self, id: i64, only: Option<&[String]>, idle: impl Fn() -> Result<()>) -> Result<()> {
        idle()?;
        let mut archive =
            open(&self.path(id))?.ok_or_else(|| Error::Invalid(format!("there is no backup {id}")))?;
        let backup = about(&mut archive)?;
        let files = unpack(archive, &backup)?;
        let before = self.read_all()?;
        self.back_up(BackupReason::BeforeRestore)?;
        idle()?;
        let chosen = files.iter().filter(|(file, _)| only.is_none_or(|only| only.contains(&file.path)));
        for (file, data) in chosen {
            if let Err(error) = files::write(&self.source.join(&file.path), data) {
                // All or nothing: a character and a profile from different days can contradict each other
                for (file, data) in &before {
                    files::write(&self.source.join(&file.path), data)?;
                }
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn remove(&self, id: i64) -> Result<()> {
        files::remove(&self.path(id))
    }

    fn path(&self, id: i64) -> PathBuf {
        self.backups.join(format!("{id}.zip"))
    }

    fn read_all(&self) -> Result<Vec<(SaveFile, Vec<u8>)>> {
        let mut found = Vec::new();
        let mut folders = vec![(self.source.clone(), String::new(), 0)];
        while let Some((folder, prefix, depth)) = folders.pop() {
            let Ok(items) = std::fs::read_dir(&folder) else { continue };
            for item in items.flatten() {
                let (path, name) = (item.path(), item.file_name());
                let name = format!("{prefix}{}", name.to_string_lossy());
                let about = item.metadata().map_err(at(&path))?;
                if about.is_dir() {
                    if depth < 4 {
                        folders.push((path, format!("{name}/"), depth + 1));
                    }
                } else if is_save(&name) && about.len() <= LARGEST {
                    let Some(data) = files::read(&path)? else { continue };
                    let changed = about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                    let file = SaveFile {
                        path: name,
                        bytes: data.len() as u64,
                        changed: changed.map_or(0, |d| d.as_secs() as i64),
                        sha256: files::sha256(&data),
                    };
                    found.push((file, data));
                }
            }
        }
        found.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        Ok(found)
    }

    /// Removes automatic copies that are neither among the newest nor the last one of a recent day.
    fn thin_out(&self, today: i64) {
        let mut days = std::collections::BTreeSet::new();
        let automatic = self.all().into_iter().filter(|b| b.reason != BackupReason::Manual);
        for (i, backup) in automatic.enumerate() {
            let day = backup.id / 86_400;
            let last_of_day = days.insert(day) && today / 86_400 - day <= DAYS;
            if i >= NEWEST && !last_of_day {
                let _ = self.remove(backup.id);
            }
        }
    }
}

/// `<account>/Profiles/client/<name>.sav` and nothing that could leave the folder.
fn is_save(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    };
    let Some((name, folders)) = parts.split_last() else { return false };
    (1..=4).contains(&folders.len())
        && folders.iter().all(plain)
        && name.strip_suffix(".sav").as_ref().is_some_and(plain)
}

type Archive = ZipArchive<Cursor<Vec<u8>>>;

fn open(path: &Path) -> Result<Option<Archive>> {
    let Some(data) = files::read(path)? else { return Ok(None) };
    ZipArchive::new(Cursor::new(data)).map(Some).map_err(|e| broken(path, &e.to_string()))
}

fn broken(path: &Path, reason: &str) -> Error {
    Error::Damaged { path: path.to_path_buf(), reason: reason.to_owned() }
}

fn about(archive: &mut Archive) -> Result<Backup> {
    let data = entry(archive, ABOUT, 1 << 20)?;
    let backup: Backup =
        serde_json::from_slice(&data).map_err(|e| broken(Path::new(ABOUT), &e.to_string()))?;
    if backup.files.iter().all(|f| is_save(&f.path)) {
        Ok(backup)
    } else {
        Err(broken(Path::new(ABOUT), "strange path"))
    }
}

fn entry(archive: &mut Archive, name: &str, limit: u64) -> Result<Vec<u8>> {
    let wrong = |e: String| broken(Path::new(name), &e);
    let file = archive.by_name(name).map_err(|e| wrong(e.to_string()))?;
    let mut data = Vec::new();
    file.take(limit + 1).read_to_end(&mut data).map_err(|e| wrong(e.to_string()))?;
    if data.len() as u64 > limit { Err(wrong("is too large".into())) } else { Ok(data) }
}

/// Every file of the backup, checked against its hash.
fn unpack(mut archive: Archive, backup: &Backup) -> Result<Vec<(SaveFile, Vec<u8>)>> {
    let mut files = Vec::new();
    for file in &backup.files {
        let data = entry(&mut archive, &file.path, LARGEST)?;
        if files::sha256(&data) != file.sha256 {
            return Err(broken(Path::new(&file.path), "does not have the content it was saved with"));
        }
        files.push((file.clone(), data));
    }
    Ok(files)
}

fn pack(backup: &Backup, files: &[(SaveFile, Vec<u8>)]) -> Result<Vec<u8>> {
    let failed = |e: String| Error::Invalid(format!("the backup could not be packed: {e}"));
    let about = serde_json::to_vec_pretty(backup).map_err(|e| failed(e.to_string()))?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let all =
        std::iter::once((ABOUT, &about)).chain(files.iter().map(|(file, data)| (file.path.as_str(), data)));
    for (name, data) in all {
        zip.start_file(name, SimpleFileOptions::default()).map_err(|e| failed(e.to_string()))?;
        zip.write_all(data).map_err(|e| failed(e.to_string()))?;
    }
    Ok(zip.finish().map_err(|e| failed(e.to_string()))?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        dir: tempfile::TempDir,
        saves: Saves,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let saves = Saves::new(dir.path().join("SaveGames"), &dir.path().join("data"));
            let world = Self { dir, saves };
            world.write("765/Profiles/client/1.sav", b"one");
            world.write("765/Profiles/client/profile.sav", b"bank");
            world.write("765/steam_autocloud.vdf", b"not a save");
            world
        }

        fn write(&self, path: &str, data: &[u8]) {
            files::write(&self.dir.path().join("SaveGames").join(path), data).unwrap();
        }

        fn read(&self, path: &str) -> Vec<u8> {
            files::read(&self.dir.path().join("SaveGames").join(path)).unwrap().unwrap()
        }
    }

    fn idle() -> Result<()> {
        Ok(())
    }

    #[test]
    fn copies_and_puts_back() {
        let world = World::new();
        let first = world.saves.back_up(BackupReason::Manual).unwrap().unwrap();
        assert_eq!(first.files.len(), 2);
        assert_eq!(world.saves.back_up(BackupReason::BeforePlay).unwrap(), None, "nothing has changed");
        world.write("765/Profiles/client/1.sav", b"later");
        world.write("765/Profiles/client/profile.sav", b"");
        world.saves.restore(first.id, None, idle).unwrap();
        assert_eq!(world.read("765/Profiles/client/1.sav"), b"one");
        assert_eq!(world.read("765/Profiles/client/profile.sav"), b"bank");
        let all = world.saves.all();
        assert_eq!(
            all.iter().map(|b| b.reason).collect::<Vec<_>>(),
            [BackupReason::BeforeRestore, BackupReason::Manual]
        );
        // And the way back again
        world.saves.restore(all[0].id, Some(&["765/Profiles/client/1.sav".into()]), idle).unwrap();
        assert_eq!(world.read("765/Profiles/client/1.sav"), b"later");
        assert_eq!(world.read("765/Profiles/client/profile.sav"), b"bank", "was not chosen");
    }

    #[test]
    fn never_while_the_game_runs() {
        let world = World::new();
        let backup = world.saves.back_up(BackupReason::Manual).unwrap().unwrap();
        world.write("765/Profiles/client/1.sav", b"later");
        assert!(world.saves.restore(backup.id, None, || Err(Error::GameRunning)).is_err());
        assert_eq!(world.read("765/Profiles/client/1.sav"), b"later");
    }

    #[test]
    fn a_damaged_or_strange_backup_changes_nothing() {
        let world = World::new();
        let backup = world.saves.back_up(BackupReason::Manual).unwrap().unwrap();
        world.write("765/Profiles/client/1.sav", b"later");
        // Content that does not fit the hash
        let mut files = world.saves.read_all().unwrap();
        files[0].1 = b"evil".to_vec();
        files::write(&world.saves.path(backup.id), &pack(&backup, &files).unwrap()).unwrap();
        assert!(world.saves.restore(backup.id, None, idle).is_err());
        // A path that leaves the folder
        let mut outside = backup.clone();
        outside.files[0].path = "../../evil.sav".into();
        let files = [(outside.files[0].clone(), b"one".to_vec())];
        files::write(&world.saves.path(backup.id), &pack(&outside, &files).unwrap()).unwrap();
        assert!(world.saves.restore(backup.id, None, idle).is_err());
        assert_eq!(world.read("765/Profiles/client/1.sav"), b"later");
        assert!(!world.dir.path().join("evil.sav").exists());
        assert!(world.saves.all().is_empty(), "and it is not offered");
    }

    #[test]
    fn keeps_the_folder_small() {
        let world = World::new();
        let day = 86_400;
        for i in 0..60 {
            world.write("765/Profiles/client/1.sav", format!("{i}").as_bytes());
            let files = world.saves.read_all().unwrap();
            let reason = if i == 0 { BackupReason::Manual } else { BackupReason::BeforePlay };
            let list = files.iter().map(|(f, _)| f.clone()).collect();
            // Three copies a day, for twenty days
            let backup = Backup { id: 1_000_000_000 + i * day / 3, reason, files: list };
            files::write(&world.saves.path(backup.id), &pack(&backup, &files).unwrap()).unwrap();
        }
        world.saves.thin_out(1_000_000_000 + 20 * day);
        let all = world.saves.all();
        assert!((30..=40).contains(&all.len()), "{}", all.len());
        assert_eq!(all.last().unwrap().reason, BackupReason::Manual, "the user's own copy stays");
    }

    #[test]
    fn knows_a_save_by_its_place() {
        for good in ["765/Profiles/client/1.sav", "abc-1/profile.sav"] {
            assert!(is_save(good), "{good}");
        }
        for bad in [
            "1.sav",
            "../1.sav",
            "765/../1.sav",
            "765//1.sav",
            "C:/1.sav",
            "765/1.sav.bak",
            "765/.sav",
            "765/a b.sav",
            "",
        ] {
            assert!(!is_save(bad), "{bad}");
        }
    }
}
