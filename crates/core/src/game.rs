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

#[cfg(windows)]
pub use session::{Running, running, watch};

/// Notices the start and the end of the game without asking again and again: Windows says when another window comes to
/// the front, and when a program has ended. The handle only allows to wait; nobody can look into the game with it.
#[cfg(windows)]
mod session {
    use std::cell::Cell;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    };
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetWindowThreadProcessId, MSG,
        MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
        WINEVENT_OUTOFCONTEXT,
    };
    use windows::core::PWSTR;

    use super::{EXE_NAME, processes};

    /// In case Windows' message was missed.
    const LOOK_AGAIN: Duration = Duration::from_secs(120);

    /// The running game.
    pub struct Running(HANDLE);

    impl Running {
        fn open(id: u32) -> Option<Self> {
            let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
            // SAFETY: a plain call; the handle is closed in `drop`.
            unsafe { OpenProcess(rights, false, id) }.ok().map(Self)
        }

        fn is_called(&self, exe: &str) -> bool {
            let (mut name, mut length) = ([0u16; 1024], 1024);
            // SAFETY: the buffer has the length that is named.
            let known = unsafe {
                QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length)
            };
            let path = String::from_utf16_lossy(&name[..length.min(1024) as usize]);
            known.is_ok() && path.rsplit('\\').next().is_some_and(|file| file.eq_ignore_ascii_case(exe))
        }

        /// `true` = it has ended, `false` = it still runs after this time.
        pub fn has_ended_within(&self, time: Duration) -> bool {
            let time = u32::try_from(time.as_millis()).unwrap_or(INFINITE);
            // SAFETY: the handle is open.
            unsafe { WaitForSingleObject(self.0, time) == WAIT_OBJECT_0 }
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            // SAFETY: owned by this object.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    pub fn running() -> Option<Running> {
        find(EXE_NAME)
    }

    fn find(exe: &str) -> Option<Running> {
        processes(exe).into_iter().find_map(Running::open)
    }

    thread_local! {
        static FRONT_CHANGED: Cell<bool> = const { Cell::new(false) };
    }

    extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
        FRONT_CHANGED.set(true);
    }

    /// Says `true` when the game has started and `false` when it has ended, for as long as the app lives. Needs a thread
    /// of its own.
    pub fn watch(change: impl FnMut(bool)) -> ! {
        watch_for(EXE_NAME, LOOK_AGAIN, change, || false);
        unreachable!("only a test ends the watch")
    }

    fn watch_for(exe: &str, look_again: Duration, mut change: impl FnMut(bool), done: impl Fn() -> bool) {
        // SAFETY: the function above lives as long as the program; Windows calls it on this thread only, while
        // messages are fetched below. The hook goes away together with the thread.
        unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(front_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        let mut game = find(exe);
        if game.is_some() {
            change(true);
        }
        while !done() {
            let ends: Vec<HANDLE> = game.iter().map(|g| g.0).collect();
            let time = look_again.as_millis() as u32;
            // SAFETY: the handle in the list is open; `game` is not touched while waiting.
            let woken =
                unsafe { MsgWaitForMultipleObjectsEx(Some(&ends), time, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            let mut message = MSG::default();
            // SAFETY: the usual loop; it also delivers the calls of `front_changed`.
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            let front_changed = FRONT_CHANGED.take();
            if game.is_some() {
                if woken == WAIT_OBJECT_0 {
                    // The starter in the game's folder has the same name and ends when the real program runs
                    game = find(exe);
                    if game.is_none() {
                        change(false);
                    }
                }
            } else {
                game = if front_changed { in_front().filter(|g| g.is_called(exe)) } else { find(exe) };
                if game.is_some() {
                    change(true);
                }
            }
        }
    }

    fn in_front() -> Option<Running> {
        let mut id = 0;
        // SAFETY: the window may be gone by now, then the id stays 0.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id)) };
        (id != 0).then(|| Running::open(id)).flatten()
    }

    #[cfg(test)]
    mod tests {
        use std::path::Path;
        use std::process::{Command, Stdio};
        use std::time::Instant;

        use super::*;

        /// A copy of `program` under a name nobody else has.
        fn copy(folder: &Path, program: &Path) -> (String, Command) {
            let name = format!("fh-{}-test.exe", std::process::id());
            let exe = folder.join(&name);
            std::fs::copy(program, &exe).unwrap();
            let mut command = Command::new(exe);
            command.stdout(Stdio::null());
            (name, command)
        }

        #[test]
        fn notices_the_end_at_once() {
            let dir = tempfile::tempdir().unwrap();
            let windows = std::env::var_os("SystemRoot").unwrap();
            let ping = Path::new(&windows).join("System32/PING.EXE");
            let (name, mut command) = copy(dir.path(), &ping);
            let mut child = command.args(["-n", "30", "127.0.0.1"]).spawn().unwrap();
            let game = find(&name).unwrap();
            assert!(game.is_called(&name) && !game.is_called(EXE_NAME));
            assert!(!game.has_ended_within(Duration::from_millis(50)));
            let mut heard = Vec::new();
            let start = Instant::now();
            let killer = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                child.kill().and_then(|()| child.wait())
            });
            let ended = Cell::new(false);
            watch_for(
                &name,
                Duration::from_secs(4),
                |running| {
                    heard.push(running);
                    ended.set(!running);
                },
                || ended.get() || start.elapsed() > Duration::from_secs(15),
            );
            assert_eq!(heard, [true, false]);
            assert!(start.elapsed() < Duration::from_secs(20) && game.has_ended_within(Duration::ZERO));
            killer.join().unwrap().unwrap();
        }

        #[test]
        #[ignore = "only a helper"]
        fn a_window_for_the_other_test() {
            use windows::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, SetForegroundWindow, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
            };
            use windows::core::w;
            // SAFETY: a plain window of a class Windows brings along; it goes away with this process.
            unsafe {
                let style = WS_POPUP | WS_VISIBLE;
                let window = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    w!("STATIC"),
                    None,
                    style,
                    0,
                    0,
                    60,
                    20,
                    None,
                    None,
                    None,
                    None,
                );
                let _ = SetForegroundWindow(window.unwrap());
                let mut message = MSG::default();
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(5) {
                    while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&message);
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }

        #[test]
        #[ignore = "opens a tiny window in front for a second"]
        fn notices_the_start_when_the_window_comes_to_the_front() {
            let dir = tempfile::tempdir().unwrap();
            let (name, mut command) = copy(dir.path(), &std::env::current_exe().unwrap());
            command.args(["--ignored", "--exact", "game::session::tests::a_window_for_the_other_test"]);
            let start = Instant::now();
            let starter = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(500));
                let mut child = command.spawn().unwrap();
                // A virus scanner looks at an unknown program first: count from here
                let started = start.elapsed();
                std::thread::sleep(Duration::from_millis(1500));
                child.kill().and_then(|()| child.wait()).unwrap();
                [started, start.elapsed()]
            });
            let ended = Cell::new(false);
            let mut heard = Vec::new();
            watch_for(
                &name,
                Duration::from_secs(60),
                |running| {
                    heard.push((running, start.elapsed()));
                    ended.set(!running);
                },
                || ended.get() || start.elapsed() > Duration::from_secs(15),
            );
            let happened = starter.join().unwrap();
            assert_eq!(heard.iter().map(|(running, _)| *running).collect::<Vec<_>>(), [true, false]);
            for ((_, noticed), happened) in heard.iter().zip(happened) {
                assert!(*noticed < happened + Duration::from_secs(1), "{heard:?}, {happened:?}");
            }
        }
    }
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
