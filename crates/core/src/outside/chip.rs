//! Windows' own list "Graphics settings for apps": which graphics chip a program runs on.
//!
//! One text per program, `GpuPreference=2;AutoHDREnable=1;`. Only our part of it is touched.

use std::path::Path;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

use crate::Result;
use crate::error::at;

const PATH: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const NAME: &str = "GpuPreference";

pub fn key() -> Result<RegKey> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    match user.open_subkey_with_flags(PATH, KEY_READ | KEY_WRITE) {
        Ok(key) => Ok(key),
        Err(_) => Ok(user.create_subkey(PATH).map_err(at(Path::new(PATH)))?.0),
    }
}

pub fn read(key: &RegKey, exe: &Path) -> Result<Option<String>> {
    Ok(parts(key, exe)?.into_iter().find(|(name, _)| name == NAME).map(|(_, value)| value))
}

pub fn write(key: &RegKey, exe: &Path, value: Option<&str>) -> Result<()> {
    let mut parts = parts(key, exe)?;
    match (parts.iter_mut().find(|(name, _)| name == NAME), value) {
        (Some(known), Some(value)) => known.1 = value.into(),
        (None, Some(value)) => parts.push((NAME.into(), value.into())),
        (_, None) => parts.retain(|(name, _)| name != NAME),
    }
    let result = if parts.is_empty() {
        key.delete_value(exe)
    } else {
        let text: String = parts.iter().map(|(name, value)| format!("{name}={value};")).collect();
        key.set_value(exe, &text)
    };
    match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(at(Path::new(PATH))(e)),
        _ => Ok(()),
    }
}

fn parts(key: &RegKey, exe: &Path) -> Result<Vec<(String, String)>> {
    let text = match key.get_value::<String, _>(exe) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(at(Path::new(PATH))(e)),
    };
    let pair = |part: &str| part.split_once('=').map(|(name, value)| (name.to_owned(), value.to_owned()));
    Ok(text.split(';').filter_map(pair).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_its_own_part() {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\FrameHunter test {}", std::process::id());
        let (key, _) = user.create_subkey(&path).unwrap();
        let exe = Path::new(r"C:\Games\Borderlands4.exe");
        let text = || key.get_value::<String, _>(exe).ok();

        assert_eq!(read(&key, exe).unwrap(), None);
        write(&key, exe, Some("2")).unwrap();
        assert_eq!(text().as_deref(), Some("GpuPreference=2;"));
        write(&key, exe, None).unwrap();
        assert_eq!(text(), None, "nothing of ours stays");
        write(&key, exe, None).unwrap();

        key.set_value(exe, &"AutoHDREnable=1;GpuPreference=1;").unwrap();
        assert_eq!(read(&key, exe).unwrap().as_deref(), Some("1"));
        write(&key, exe, Some("2")).unwrap();
        assert_eq!(text().as_deref(), Some("AutoHDREnable=1;GpuPreference=2;"));
        write(&key, exe, None).unwrap();
        assert_eq!(text().as_deref(), Some("AutoHDREnable=1;"));
        user.delete_subkey_all(&path).unwrap();
    }
}
