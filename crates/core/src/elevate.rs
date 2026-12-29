//! Administrator rights for one single, named step - always for a program of Windows or Intel, never for FrameHunter.
//! Windows asks the user every time.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HRESULT, PCWSTR, w};

use crate::{Error, Result};

/// A program that was started.
pub struct Process(HANDLE);

// SAFETY: a process handle may be used from any thread.
unsafe impl Send for Process {}
// SAFETY: as above; no function changes anything behind the handle.
unsafe impl Sync for Process {}

impl Process {
    /// Takes over the handle.
    pub fn new(handle: HANDLE) -> Self {
        Self(handle)
    }

    pub fn is_running(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }

    /// `None` = still running after this time.
    pub fn wait(&self, ms: u32) -> Option<u32> {
        let mut code = 0;
        // SAFETY: the handle is open; plain out-parameter.
        unsafe {
            if WaitForSingleObject(self.0, ms) == WAIT_TIMEOUT {
                return None;
            }
            GetExitCodeProcess(self.0, &mut code).ok()?;
        }
        Some(code)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: owned by this object.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Starts a program with administrator rights and without a window.
pub fn start(exe: &Path, options: &[&str]) -> Result<Process> {
    if !exe.is_absolute() || options.iter().any(|o| o.contains('"') || o.ends_with('\\')) {
        return Err(Error::Invalid(format!("bad call of {}", exe.display())));
    }
    let quoted: Vec<String> = options.iter().map(|o| format!("\"{o}\"")).collect();
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (file, line) = (wide(exe.as_os_str()), wide(quoted.join(" ").as_ref()));
    let mut call = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(line.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let failed = |reason: String| Error::Invalid(format!("{} did not start: {reason}", exe.display()));
    // SAFETY: all texts live until the call returns and end with a zero.
    match unsafe { ShellExecuteExW(&mut call) } {
        Ok(()) if !call.hProcess.is_invalid() => Ok(Process(call.hProcess)),
        Ok(()) => Err(failed("no process".into())),
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Err(Error::Declined),
        Err(e) => Err(failed(e.to_string())),
    }
}
