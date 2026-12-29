//! Starts Intel's PresentMon. It is the only program that ever gets administrator rights for measuring, and only this
//! exact version of it.

use std::fs::File;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_TIMEOUT};
use windows::Win32::Security::{
    CheckTokenMembership, CreateWellKnownSid, PSID, SECURITY_MAX_SID_SIZE, WELL_KNOWN_SID_TYPE,
    WinBuiltinAdministratorsSid, WinBuiltinPerfLoggingUsersSid,
};
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HRESULT, PCWSTR, w};

use crate::error::at;
use crate::{Error, Result};

pub const VERSION: &str = "2.6.1";
const SHA256: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
const SESSION: &str = "FrameHunter";
const SHARE_READ: u32 = 1;

/// A running recording. Ends by itself together with the game.
pub struct PresentMon {
    exe: PathBuf,
    process: Handle,
    /// Started without administrator rights, so it can be ended at any time.
    ours: bool,
}

struct Handle(HANDLE);

// SAFETY: a process handle may be used from any thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: owned by this object.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Whether this account may record without asking: it belongs to "Performance Log Users", or everything runs elevated.
pub fn may_record() -> bool {
    [WinBuiltinPerfLoggingUsersSid, WinBuiltinAdministratorsSid].into_iter().any(is_member)
}

fn is_member(group: WELL_KNOWN_SID_TYPE) -> bool {
    let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = SECURITY_MAX_SID_SIZE;
    let place = PSID(sid.as_mut_ptr().cast());
    let mut member = false.into();
    // SAFETY: the buffer has the size Windows names as the largest possible one.
    unsafe {
        CreateWellKnownSid(group, None, Some(place), &mut size).is_ok()
            && CheckTokenMembership(None, place, &mut member).is_ok()
            && member.as_bool()
    }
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
        let ours = may_record();
        let process = if ours { directly(exe, &options)? } else { as_administrator(exe, &options)? };
        Ok(Self { exe: exe.to_path_buf(), process, ours })
    }

    pub fn is_running(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.process.0, 0) == WAIT_TIMEOUT }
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
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.process.0, 5000) };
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

fn directly(exe: &Path, options: &[&str]) -> Result<Handle> {
    use std::os::windows::io::IntoRawHandle;
    let child = Command::new(exe)
        .args(options)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(at(exe))?;
    Ok(Handle(HANDLE(child.into_raw_handle())))
}

/// Windows asks the user; the window names Intel as the publisher.
fn as_administrator(exe: &Path, options: &[&str]) -> Result<Handle> {
    // Only the path of the table can contain blanks. A file name cannot contain quotes
    let line: Vec<String> =
        options.iter().map(|o| if is_plain(o) { (*o).into() } else { format!("\"{o}\"") }).collect();
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (file, line) = (wide(exe.as_os_str()), wide(line.join(" ").as_ref()));
    let mut call = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(line.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: all texts live until the call returns and end with a zero.
    match unsafe { ShellExecuteExW(&mut call) } {
        Ok(()) if !call.hProcess.is_invalid() => Ok(Handle(call.hProcess)),
        Ok(()) => Err(Error::Invalid("PresentMon did not start".into())),
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Err(Error::Declined),
        Err(e) => Err(Error::Invalid(format!("PresentMon did not start: {e}"))),
    }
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
