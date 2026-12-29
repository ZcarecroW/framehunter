//! Play sessions and everything else that waits for the game. The core knows how; this part tells the interface.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use framehunter_core::play::{self, Phase, PlayReport};
use framehunter_core::{Error, game};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::background;
use crate::error::{AppError, AppErrorPayload, AppResult};
use crate::hunter::Hunter;

/// Sent as `app://play` whenever it changes.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "PlayState.ts")]
pub struct PlayState {
    /// `None` = no session runs.
    pub phase: Option<Phase>,
    pub without_mods: bool,
    /// The last session of this run of the app.
    pub report: Option<PlayReport>,
    /// Recording made during it.
    pub recording: Option<i64>,
    #[ts(type = "import('./AppErrorPayload').AppErrorPayload | null")]
    pub error: Option<serde_json::Value>,
}

static STATE: Mutex<Option<PlayState>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);

fn state() -> PlayState {
    STATE.lock().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_default()
}

fn update(app: &AppHandle, change: impl FnOnce(&mut PlayState)) {
    let mut place = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = place.get_or_insert_default();
    change(state);
    if background::awake() {
        let _ = app.emit("app://play", &*state);
    }
}

fn payload(error: &AppError) -> Option<serde_json::Value> {
    serde_json::to_value(error).ok()
}

#[tauri::command]
pub fn play_state() -> PlayState {
    state()
}

/// Starts the game with everything the user has set around it. Returns at once; `app://play` tells the rest.
#[tauri::command]
pub fn play(app: AppHandle, without_mods: bool) -> AppResult<()> {
    if app.state::<Arc<Hunter>>().is_test() {
        // Only a fake game lies there: Windows would show an error window of its own
        return Err(Error::DidNotStart.into());
    }
    if BUSY.swap(true, SeqCst) {
        return Err(Error::GameRunning.into());
    }
    let hunter = app.state::<Arc<Hunter>>().inner().clone();
    hunter.stop.store(false, SeqCst);
    update(&app, |s| *s = PlayState { phase: Some(Phase::Preparing), without_mods, ..PlayState::default() });
    std::thread::spawn(move || {
        let result = run(&app, &hunter, without_mods);
        if without_mods && let Err(error) = hunter.park_mods(false) {
            log::error!("the mods did not come back: {error}");
        }
        update(&app, |s| {
            s.phase = None;
            match result {
                Ok(report) => s.report = Some(report),
                Err(error) => s.error = payload(&error.into()),
            }
        });
        BUSY.store(false, SeqCst);
        // Something happened that the user should see
        if state().report.is_some_and(|r| r.crash.is_some()) {
            background::show(&app);
        }
    });
    Ok(())
}

/// Gives up waiting for the game. Never ends the game itself.
#[tauri::command]
pub fn stop_waiting(hunter: State<'_, Arc<Hunter>>) {
    hunter.stop_waiting();
}

fn run(app: &AppHandle, hunter: &Hunter, without_mods: bool) -> framehunter_core::Result<PlayReport> {
    let (game, saves, options) = (hunter.find_game()?, hunter.saves()?, hunter.settings().play);
    if without_mods {
        game.check_idle()?;
        hunter.park_mods(true)?;
    }
    let own_recording = options.record && hunter.running_recording().is_none();
    play::play(&game, &saves, &options, &hunter.stop, |phase| {
        update(app, |s| s.phase = Some(phase));
        match phase {
            // Before the game: Windows may ask, and that question should not lie behind a full screen
            Phase::Starting if own_recording => {
                if let Err(error) = hunter.start_recording(None) {
                    log::warn!("playing without a recording: {error}");
                }
            }
            Phase::Ending if own_recording => finish(app, hunter),
            _ => {}
        }
        Ok(())
    })
}

/// PresentMon needs a moment after the game to write the rest of its table.
fn finish(app: &AppHandle, hunter: &Hunter) {
    for _ in 0..40 {
        if hunter.running_recording().is_none() || hunter.recording_is_over() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    match hunter.finish_recording() {
        Ok(recording) => update(app, |s| s.recording = Some(recording.id)),
        Err(error) => log::warn!("the recording was lost: {error}"),
    }
}

/// Sent as `app://recording` when a recording has ended by itself: the number of the recording, or what went wrong.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "RecordingDone.ts")]
pub struct RecordingDone {
    pub id: Option<i64>,
    #[ts(type = "import('./AppErrorPayload').AppErrorPayload | null")]
    pub error: Option<serde_json::Value>,
}

/// A recording ends with the game or when its time is up. Somebody has to notice.
pub fn watch_recording(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let hunter = app.state::<Arc<Hunter>>().inner().clone();
        // Ended by the user in the meantime: then there is nothing left to do here
        while hunter.running_recording().is_some() {
            if hunter.recording_is_over() {
                let done = match hunter.finish_recording() {
                    Ok(recording) => RecordingDone { id: Some(recording.id), error: None },
                    Err(error) => RecordingDone { id: None, error: payload(&error.into()) },
                };
                let _ = app.emit("app://recording", done);
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Tells the interface when the game starts and ends (`app://game`), and looks after a game that was started without
/// FrameHunter if the user wants that. One look at the list of programs takes about a millisecond.
pub fn watch_game(app: &AppHandle) {
    if WATCHING.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let hunter = app.state::<Arc<Hunter>>().inner().clone();
        let mut was_running = game::is_running();
        let mut since = framehunter_core::changes::now();
        loop {
            let notice = hunter.settings().notice_game;
            std::thread::sleep(Duration::from_secs(if background::awake() { 3 } else { 10 }));
            if !background::awake() && !notice {
                continue;
            }
            let running = game::is_running();
            if running == was_running {
                continue;
            }
            was_running = running;
            if background::awake() {
                let _ = app.emit("app://game", running);
            }
            if running {
                since = framehunter_core::changes::now();
            } else if notice && !BUSY.load(SeqCst) {
                // Its report needs a moment to be written
                std::thread::sleep(Duration::from_secs(3));
                let crash = hunter.crashes(1).unwrap_or_default().into_iter().find(|c| c.time >= since);
                if crash.is_some() {
                    let started = since;
                    update(&app, |s| {
                        *s = PlayState {
                            report: Some(PlayReport { started, crash, ..PlayReport::default() }),
                            ..PlayState::default()
                        }
                    });
                    background::show(&app);
                }
            }
        }
    });
}

/// For the type of errors in [`PlayState`].
#[allow(dead_code)]
type Shape = AppErrorPayload;
