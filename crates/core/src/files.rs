//! Reading and writing files without ever leaving half of one behind.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result, at};

const PREFIX: &str = ".framehunter-";

/// `None` only when there is no such file. A file somebody else holds open for a moment is tried again.
pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    let mut wait = Duration::from_millis(20);
    loop {
        match std::fs::read(path) {
            Ok(data) => return Ok(Some(data)),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) if held(&e) && wait < Duration::from_secs(1) => pause(&mut wait),
            Err(e) => return Err(at(path)(e)),
        }
    }
}

/// The file is either completely the old one or completely the new one.
pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    let folder = path.parent().ok_or_else(|| Error::Invalid(format!("{} has no folder", path.display())))?;
    std::fs::create_dir_all(folder).map_err(at(folder))?;
    let mut temp = tempfile::Builder::new().prefix(PREFIX).tempfile_in(folder).map_err(at(path))?;
    temp.write_all(data).and_then(|()| temp.as_file().sync_all()).map_err(at(path))?;
    let mut wait = Duration::from_millis(20);
    loop {
        match temp.persist(path) {
            Ok(_) => return Ok(()),
            // Another program (virus scanner, editor) has the target open for a moment
            Err(e)
                if (held(&e.error) || e.error.kind() == ErrorKind::PermissionDenied)
                    && wait < Duration::from_secs(1) =>
            {
                temp = e.file;
                pause(&mut wait);
            }
            Err(e) => return Err(at(path)(e.error)),
        }
    }
}

/// Copies a file of any size, completely or not at all, and returns its hash.
pub fn copy(from: &Path, to: &Path) -> Result<String> {
    let folder = to.parent().ok_or_else(|| Error::Invalid(format!("{} has no folder", to.display())))?;
    std::fs::create_dir_all(folder).map_err(at(folder))?;
    let mut source = std::fs::File::open(from).map_err(at(from))?;
    let mut temp = tempfile::Builder::new().prefix(PREFIX).tempfile_in(folder).map_err(at(to))?;
    let sum = pass_through(&mut source, &mut temp).map_err(at(to))?;
    temp.as_file().sync_all().map_err(at(to))?;
    temp.persist(to).map_err(|e| at(to)(e.error))?;
    Ok(sum)
}

/// `None` = there is no such file.
pub fn hash_of(path: &Path) -> Result<Option<String>> {
    match std::fs::File::open(path) {
        Ok(mut file) => pass_through(&mut file, &mut std::io::sink()).map(Some).map_err(at(path)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(path)(e)),
    }
}

fn pass_through(from: &mut impl std::io::Read, to: &mut impl Write) -> std::io::Result<String> {
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let count = from.read(&mut buffer)?;
        if count == 0 {
            return Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        sum.update(&buffer[..count]);
        to.write_all(&buffer[..count])?;
    }
}

pub fn remove(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(at(path)(e)),
        _ => Ok(()),
    }
}

/// `ERROR_SHARING_VIOLATION`, `ERROR_LOCK_VIOLATION`
fn held(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

fn pause(wait: &mut Duration) {
    std::thread::sleep(*wait);
    *wait *= 2;
}

pub fn is_read_only(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

#[allow(clippy::permissions_set_readonly_false)] // Windows: only the file attribute
pub fn set_read_only(path: &Path, on: bool) -> Result<()> {
    let mut permissions = std::fs::metadata(path).map_err(at(path))?.permissions();
    if permissions.readonly() == on {
        return Ok(());
    }
    permissions.set_readonly(on);
    std::fs::set_permissions(path, permissions).map_err(at(path))
}

pub fn sha256(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Files a killed process left behind.
pub fn sweep(folder: &Path) {
    for item in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if item.file_name().to_string_lossy().starts_with(PREFIX) {
            let _ = std::fs::remove_file(item.path());
        }
    }
}

/// One of our own JSON files.
///
/// A missing file means "start empty". A damaged one is set aside, never overwritten. One that cannot be read at all is
/// an error: writing defaults over it would lose what it holds.
#[derive(Debug)]
pub struct Kept<T> {
    path: PathBuf,
    pub value: T,
}

impl<T: Serialize + DeserializeOwned + Default> Kept<T> {
    pub fn open(path: PathBuf) -> Result<Self> {
        let Some(data) = read(&path)? else { return Ok(Self { path, value: T::default() }) };
        let text = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
        let value = match serde_json::from_slice(text) {
            Ok(value) => value,
            Err(e) => {
                let mut aside = path.clone().into_os_string();
                aside.push(format!(".damaged-{}", crate::changes::now()));
                log::error!("{} is damaged ({e}), kept as {}", path.display(), aside.to_string_lossy());
                std::fs::rename(&path, &aside).map_err(at(&path))?;
                T::default()
            }
        };
        Ok(Self { path, value })
    }

    pub fn save(&self) -> Result<()> {
        let data = serde_json::to_vec_pretty(&self.value).map_err(|e| Error::Invalid(e.to_string()))?;
        write(&self.path, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_completely_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/folder/a.ini");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(read(&path).unwrap().unwrap(), b"two");
        set_read_only(&path, true).unwrap();
        assert!(matches!(write(&path, b"three"), Err(Error::Blocked(_))));
        assert_eq!(read(&path).unwrap().unwrap(), b"two");
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "no temporary file stays");
        set_read_only(&path, false).unwrap();
        assert_eq!(read(&dir.path().join("missing")).unwrap(), None);
    }

    #[test]
    fn copies_and_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("a"), dir.path().join("new/b"));
        std::fs::write(&from, vec![7u8; 3 << 20]).unwrap();
        let sum = copy(&from, &to).unwrap();
        assert_eq!(sum, sha256(&vec![7u8; 3 << 20]));
        assert_eq!(hash_of(&to).unwrap(), Some(sum));
        assert_eq!(hash_of(&dir.path().join("missing")).unwrap(), None);
        assert_eq!(std::fs::read_dir(to.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("list.json");
        std::fs::write(&path, b"{ broken").unwrap();
        let kept: Kept<Vec<u32>> = Kept::open(path.clone()).unwrap();
        assert!(kept.value.is_empty() && !path.exists());
        let aside = std::fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap().path();
        assert_eq!(std::fs::read(aside).unwrap(), b"{ broken");
    }

    #[test]
    fn keeps_a_value() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("list.json");
        let mut kept: Kept<Vec<u32>> = Kept::open(path.clone()).unwrap();
        kept.value.push(7);
        kept.save().unwrap();
        assert_eq!(Kept::<Vec<u32>>::open(path).unwrap().value, [7]);
    }
}
