//! Starts Intel's PresentMon. It is the only program that ever gets administrator rights for measuring, and only this
//! exact version of it.

use std::fs::File;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::IntoRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use super::access::{RecordAccess, access};
use crate::elevate::{self, Process};
use crate::error::at;
use crate::{Error, Result};

pub const VERSION: &str = "2.6.1";
const SHA256: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
const SESSION: &str = "FrameHunter";
const SHARE_READ: u32 = 1;

/// A running recording. Ends by itself together with the game.
pub struct PresentMon {
    exe: PathBuf,
    process: Process,
    /// Started without administrator rights, so it can be ended at any time.
    ours: bool,
}

impl PresentMon {
    /// `game`: file name of the program. `longest`: the recording ends at the latest then.
    pub fn start(exe: &Path, game: &str, table: &Path, longest: Duration) -> Result<Self> {
        if !exe.is_absolute() || !is_plain(game) {
            return Err(Error::Invalid("bad call of PresentMon".into()));
        }
        // Held open until it runs: nobody can swap the file between the check and the start
        let _guard = verified(exe)?;
        let seconds = longest.as_secs().to_string();
        let table = table
            .to_str()
            .ok_or_else(|| Error::Invalid("the path of the recording is not readable".into()))?;
        let options = [
            "--session_name",
            SESSION,
            "--stop_existing_session",
            "--process_name",
            game,
            "--terminate_on_proc_exit",
            "--timed",
            &seconds,
            "--terminate_after_timed",
            "--no_console_stats",
            "--no_track_input",
            "--qpc_time_ms",
            "--output_file",
            table,
        ];
        let ours = access() == RecordAccess::Ready;
        let process = if ours { directly(exe, &options)? } else { elevate::start(exe, &options)? };
        Ok(Self { exe: exe.to_path_buf(), process, ours })
    }

    pub fn is_running(&self) -> bool {
        self.process.is_running()
    }

    pub fn is_ours(&self) -> bool {
        self.ours
    }

    /// Ends the recording if that is possible without asking; otherwise it goes on until the game is closed.
    pub fn stop(&self) {
        if !self.ours || !self.is_running() {
            return;
        }
        // The clean way: a second call closes the session, the first one writes the rest of its table and ends
        let end = Command::new(&self.exe)
            .args(["--session_name", SESSION, "--terminate_existing_session"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .status();
        if let Err(error) = end {
            log::warn!("PresentMon could not be ended: {error}");
        }
        self.process.wait(5000);
    }
}

/// The file must be exactly the release this program was built for.
fn verified(exe: &Path) -> Result<File> {
    let mut file = File::options().read(true).share_mode(SHARE_READ).open(exe).map_err(at(exe))?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(at(exe))?;
    let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if sum == SHA256 {
        Ok(file)
    } else {
        Err(Error::NotAllowed(format!("{} is not PresentMon {VERSION}", exe.display())))
    }
}

/// Goes into a command line without quotes.
fn is_plain(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn directly(exe: &Path, options: &[&str]) -> Result<Process> {
    let child = Command::new(exe)
        .args(options)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(at(exe))?;
    Ok(Process::new(HANDLE(child.into_raw_handle())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("PresentMon.exe");
        std::fs::write(&fake, b"MZ something else").unwrap();
        let start = |exe: &Path, game: &str| {
            PresentMon::start(exe, game, &dir.path().join("t.csv"), Duration::from_secs(1)).map(|_| ())
        };
        assert!(matches!(start(&fake, "Borderlands4.exe"), Err(Error::NotAllowed(_))));
        assert!(matches!(start(&fake, "a.exe\" --output_file C:\\x"), Err(Error::Invalid(_))));
        assert!(matches!(start(Path::new("PresentMon.exe"), "a.exe"), Err(Error::Invalid(_))));
        assert!(matches!(start(&dir.path().join("missing.exe"), "a.exe"), Err(Error::Io { .. })));
    }
}
