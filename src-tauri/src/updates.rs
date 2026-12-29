//! Updates: of the program (Tauri's updater, signed installers) and of the list of optimizations (signed as well). Both
//! follow the same setting, and "Check for updates" always works.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use framehunter_core::changes::now;
use framehunter_core::updates;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

use crate::background;
use crate::commands::Progress;
use crate::error::{AppError, AppResult};
use crate::hunter::Hunter;
use crate::system::{self, Work};

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "UpdateState.ts")]
pub struct UpdateState {
    /// Seconds since 1970, 0 = never.
    pub checked: i64,
    pub running_version: String,
    /// A newer version waits.
    pub version: Option<String>,
    pub notes: Option<String>,
    pub page: Option<String>,
    /// Number of the list of optimizations in use.
    pub list: u32,
    /// It was renewed by this check.
    pub list_renewed: bool,
}

static FOUND: Mutex<Option<(Update, String)>> = Mutex::new(None);

fn found() -> Option<(Update, String)> {
    FOUND.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn describe(app: &AppHandle, hunter: &Hunter, list_renewed: bool) -> UpdateState {
    let found = found();
    UpdateState {
        checked: hunter.memory().last_update_check,
        running_version: app.package_info().version.to_string(),
        version: found.as_ref().map(|(update, _)| update.version.clone()),
        notes: found.as_ref().and_then(|(update, _)| update.body.clone()),
        page: found.map(|(_, page)| page),
        list: hunter.list().serial,
        list_renewed,
    }
}

#[tauri::command]
pub fn update_state(app: AppHandle, hunter: State<'_, Arc<Hunter>>) -> UpdateState {
    describe(&app, &hunter, false)
}

#[tauri::command]
pub async fn check_updates(app: AppHandle, hunter: State<'_, Arc<Hunter>>) -> AppResult<UpdateState> {
    check(&app, &hunter).await
}

async fn check(app: &AppHandle, hunter: &Hunter) -> AppResult<UpdateState> {
    // The list first: it is small, and it also helps when the program itself is current
    let list = hunter.refresh_list().await;
    let running = app.package_info().version.to_string();
    let mut newer = None;
    if let Some(release) = updates::newest_app(hunter.net()?, &running).await? {
        let address =
            release.manifest.parse().map_err(|_| AppError::InvalidInput(release.manifest.clone()))?;
        let updater = app.updater_builder().endpoints(vec![address])?.build()?;
        newer = updater.check().await?.map(|update| (update, release.page));
    }
    *FOUND.lock().unwrap_or_else(PoisonError::into_inner) = newer;
    hunter.remember(|memory| memory.last_update_check = now())?;
    let renewed = list.inspect_err(|e| log::warn!("list of optimizations: {e}")).unwrap_or(false);
    Ok(describe(app, hunter, renewed))
}

/// Loads and installs what the last check found. Windows then closes the app and starts the new version.
#[tauri::command]
pub async fn install_update(app: AppHandle, progress: Channel<Progress>) -> AppResult<()> {
    let (update, _) =
        found().ok_or_else(|| AppError::InvalidInput("there is no update to install".into()))?;
    let mut done = 0u64;
    let installer = update
        .download(
            |length, total| {
                done += length as u64;
                let _ = progress.send(Progress { done, total });
            },
            || (),
        )
        .await?;
    update.install(installer)?;
    app.restart();
}

/// Checks by itself, as often as the user has set it, and never while a game runs in full screen.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        background::settled().await;
        let hunter = app.state::<Arc<Hunter>>().inner().clone();
        let mut first = true;
        loop {
            let every = hunter.settings().update_every;
            let due = match every.seconds() {
                Some(0) => first,
                Some(seconds) => now() - hunter.memory().last_update_check >= seconds,
                None => false,
            };
            first = false;
            if due {
                system::until_allowed(Work::Light).await;
                match check(&app, &hunter).await {
                    Ok(state) if state.version.is_some() || state.list_renewed => {
                        let payload = serde_json::to_value(&state).unwrap_or_default();
                        background::deliver(&app, "app://update", payload);
                    }
                    Ok(_) => {}
                    Err(error) => log::info!("no update check: {error}"),
                }
            }
            tokio::time::sleep(system::interval(Duration::from_secs(3600))).await;
        }
    });
}
