//! The installed game and its folders.

use std::path::{Path, PathBuf};

use bl4_files::locate::{self, Install, Store};

use crate::{Error, Result};

const EXE_NAME: &str = "Borderlands4.exe";

#[derive(Debug, Clone)]
pub struct Game {
    pub install: Install,
    /// `Documents/My Games/Borderlands 4/Saved`
    pub saved: PathBuf,
}

impl Game {
    /// `picked`: the folder the user chose, if the stores do not know the game.
    pub fn find(picked: Option<&Path>) -> Result<Self> {
        let install = picked
            .and_then(Install::from_folder)
            .or_else(|| locate::find_all().into_iter().next())
            .ok_or(Error::GameMissing)?;
        let saved = documents()?.join("My Games").join("Borderlands 4").join("Saved");
        Ok(Self { install, saved })
    }

    pub fn config(&self) -> PathBuf {
        self.saved.join("Config").join("Windows")
    }

    pub fn saves(&self) -> PathBuf {
        self.saved.join("SaveGames")
    }

    pub fn build(&self) -> Option<&str> {
        self.install.build.as_deref()
    }

    /// Whether files may be changed now.
    pub fn check_idle(&self) -> Result<()> {
        if is_running() {
            return Err(Error::GameRunning);
        }
        if self.install.busy && self.install.store == Store::Steam {
            return Err(Error::GameBusy);
        }
        Ok(())
    }
}

/// The real Documents folder. It may have been moved (OneDrive, another drive), so it is never built from the user name.
#[cfg(windows)]
fn documents() -> Result<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the returned text is copied before it is freed, and freed exactly once.
    unsafe {
        let text = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None)
            .map_err(|e| Error::Invalid(format!("the Documents folder is unknown: {e}")))?;
        let path = text.to_string();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        path.map(PathBuf::from).map_err(|e| Error::Invalid(e.to_string()))
    }
}

#[cfg(not(windows))]
fn documents() -> Result<PathBuf> {
    Err(Error::GameMissing)
}

pub fn is_running() -> bool {
    !processes(EXE_NAME).is_empty()
}

/// Ids of the running programs with this file name.
#[cfg(windows)]
pub fn processes(exe: &str) -> Vec<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    let mut found = Vec::new();
    // SAFETY: the entry has its size set as the function demands; the handle is closed once.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case(exe) {
                found.push(entry.th32ProcessID);
            }
            more = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}

#[cfg(not(windows))]
pub fn processes(_exe: &str) -> Vec<u32> {
    Vec::new()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn asks_windows_for_folders_and_programs() {
        assert!(documents().unwrap().is_absolute());
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_str().unwrap().to_uppercase();
        assert!(processes(&name).contains(&std::process::id()));
        assert!(processes("no-such-program.exe").is_empty());
    }
}
