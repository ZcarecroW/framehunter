//! Commands callable from the interface through `src/lib/ipc.ts`. All work happens in `hunter.rs` and `crates/core`; it
//! runs on its own threads, so the window never waits.
//! Every payload type derives `TS` so `cargo test` regenerates `src/bindings/*.ts`.

use std::path::PathBuf;
use std::sync::Arc;

use framehunter_core::advice::{Advice, Entry};
use framehunter_core::catalogue::{Catalogue, Choice, Goal};
use framehunter_core::changes::{ForeignLine, HistoryEntry, Outcome};
use framehunter_core::crashes::Crash;
use framehunter_core::leftovers::Leftovers;
use framehunter_core::measure::access::RecordAccess;
use framehunter_core::measure::{Comparison, Recording};
use framehunter_core::mods::database::{self, Database};
use framehunter_core::mods::sdk::{self, SdkRelease};
use framehunter_core::space::{Space, SpaceWish};
use framehunter_core::{Error, Result};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::hunter::{
    GameInfo, Hunter, ModsView, PackageView, PcCheck, RunningRecording, SavesView, Settings, SharedSetup,
};

type Hunting<'a> = State<'a, Arc<Hunter>>;

/// Files and Windows can be slow: never on the thread of the window.
async fn work<T: Send + 'static>(
    hunter: Hunting<'_>,
    job: impl FnOnce(&Hunter) -> Result<T> + Send + 'static,
) -> AppResult<T> {
    let hunter = hunter.inner().clone();
    let done = tauri::async_runtime::spawn_blocking(move || job(&hunter)).await;
    Ok(done.map_err(|e| AppError::InvalidInput(format!("the work was cut off: {e}")))??)
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "AppInfo.ts")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub data_folder: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle, hunter: Hunting<'_>) -> AppInfo {
    let package = app.package_info();
    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        data_folder: hunter.data().display().to_string(),
    }
}

/// How far a download is. Sent through a [`Channel`].
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[ts(export, export_to = "Progress.ts")]
pub struct Progress {
    pub done: u64,
    pub total: Option<u64>,
}

/// Forwards at most every 256 KB: the interface needs no message for every packet.
fn report(channel: Channel<Progress>) -> impl FnMut(u64, Option<u64>) {
    let mut sent = 0;
    move |done, total| {
        if done >= sent + (256 << 10) || Some(done) == total {
            sent = done;
            let _ = channel.send(Progress { done, total });
        }
    }
}

// ------------------------------------------------------------------------------------------------- game and settings

#[tauri::command]
pub async fn game_info(hunter: Hunting<'_>) -> AppResult<GameInfo> {
    work(hunter, Hunter::game_info).await
}

#[tauri::command]
pub async fn pick_game(hunter: Hunting<'_>, folder: String) -> AppResult<GameInfo> {
    work(hunter, move |h| h.pick_game(&folder)).await
}

#[tauri::command]
pub async fn accept_build(hunter: Hunting<'_>) -> AppResult<()> {
    work(hunter, Hunter::accept_build).await
}

#[tauri::command]
pub fn settings(hunter: Hunting<'_>) -> Settings {
    hunter.settings()
}

#[tauri::command]
pub async fn set_settings(hunter: Hunting<'_>, settings: Settings) -> AppResult<()> {
    work(hunter, move |h| h.set_settings(settings)).await
}

/// Folders the interface can open. Names, not paths: it cannot ask for anything else.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "FolderName.ts")]
pub enum FolderName {
    Game,
    Paks,
    SdkMods,
    Config,
    Saves,
    Crashes,
    Data,
}

#[tauri::command]
pub async fn open_folder(app: AppHandle, hunter: Hunting<'_>, name: FolderName) -> AppResult<()> {
    let path = work(hunter, move |h| {
        if matches!(name, FolderName::Data) {
            return Ok(h.data().to_path_buf());
        }
        let game = h.find_game()?;
        let path = match name {
            FolderName::Paks => game.install.paks(),
            FolderName::SdkMods => game.install.folder.join("sdk_mods"),
            FolderName::Config => game.config(),
            FolderName::Saves => game.saves(),
            FolderName::Crashes => game.saved.join("Crashes"),
            FolderName::Game | FolderName::Data => game.install.folder,
        };
        if path.is_dir() {
            Ok(path)
        } else {
            Err(Error::Invalid(format!("{} does not exist yet", path.display())))
        }
    })
    .await?;
    let opened = app.opener().open_path(path.display().to_string(), None::<&str>);
    opened.map_err(|e| AppError::InvalidInput(e.to_string()))
}

/// Pages of the Windows settings. FrameHunter leads there and changes nothing itself.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "WindowsPage.ts")]
pub enum WindowsPage {
    Display,
    RefreshRate,
    Graphics,
    Power,
    Storage,
    StartupApps,
    PageFile,
}

#[tauri::command]
pub fn open_windows_page(app: AppHandle, page: WindowsPage) -> AppResult<()> {
    let address = match page {
        WindowsPage::Display => "ms-settings:display",
        WindowsPage::RefreshRate => "ms-settings:display-advanced",
        WindowsPage::Graphics => "ms-settings:display-advancedgraphics",
        WindowsPage::Power => "ms-settings:powersleep",
        WindowsPage::Storage => "ms-settings:storagesense",
        WindowsPage::StartupApps => "ms-settings:startupapps",
        WindowsPage::PageFile => "ms-settings:about",
    };
    app.opener().open_url(address, None::<&str>).map_err(|e| AppError::InvalidInput(e.to_string()))
}

// --------------------------------------------------------------------------------------------------- optimizations

#[tauri::command]
pub fn catalogue(hunter: Hunting<'_>) -> Catalogue {
    (*hunter.list()).clone()
}

#[tauri::command]
pub async fn switches(hunter: Hunting<'_>) -> AppResult<Vec<Entry>> {
    work(hunter, Hunter::switches).await
}

#[tauri::command]
pub async fn advise(hunter: Hunting<'_>, goal: Goal) -> AppResult<Advice> {
    work(hunter, move |h| h.advise(goal)).await
}

/// What a change would do, line by line.
#[tauri::command]
pub async fn preview(hunter: Hunting<'_>, on: Vec<Choice>, off: Vec<String>) -> AppResult<Outcome> {
    work(hunter, move |h| h.change(&on, &off, false)).await
}

#[tauri::command]
pub async fn change(hunter: Hunting<'_>, on: Vec<Choice>, off: Vec<String>) -> AppResult<Outcome> {
    work(hunter, move |h| h.change(&on, &off, true)).await
}

#[tauri::command]
pub async fn remove_everything(hunter: Hunting<'_>) -> AppResult<Outcome> {
    work(hunter, Hunter::remove_everything).await
}

#[tauri::command]
pub async fn history(hunter: Hunting<'_>) -> AppResult<Vec<HistoryEntry>> {
    work(hunter, Hunter::history).await
}

#[tauri::command]
pub async fn known_names(hunter: Hunting<'_>) -> AppResult<Vec<String>> {
    work(hunter, Hunter::known_names).await
}

#[tauri::command]
pub async fn share_code(hunter: Hunting<'_>) -> AppResult<String> {
    work(hunter, Hunter::share_code).await
}

#[tauri::command]
pub async fn read_code(hunter: Hunting<'_>, code: String) -> AppResult<SharedSetup> {
    work(hunter, move |h| h.read_code(&code)).await
}

// ------------------------------------------------------------------------------------------------------------- care

#[tauri::command]
pub async fn pc_check(hunter: Hunting<'_>) -> AppResult<PcCheck> {
    work(hunter, |h| Ok(h.pc_check())).await
}

#[tauri::command]
pub async fn crashes(hunter: Hunting<'_>, days: u32) -> AppResult<Vec<Crash>> {
    work(hunter, move |h| h.crashes(days)).await
}

#[tauri::command]
pub async fn saves(hunter: Hunting<'_>) -> AppResult<SavesView> {
    work(hunter, Hunter::saves_view).await
}

#[tauri::command]
pub async fn back_up_saves(hunter: Hunting<'_>) -> AppResult<bool> {
    work(hunter, Hunter::back_up).await
}

#[tauri::command]
pub async fn restore_saves(hunter: Hunting<'_>, id: i64, only: Option<Vec<String>>) -> AppResult<()> {
    work(hunter, move |h| h.restore(id, only.as_deref())).await
}

#[tauri::command]
pub async fn remove_backup(hunter: Hunting<'_>, id: i64) -> AppResult<()> {
    work(hunter, move |h| h.saves()?.remove(id)).await
}

/// Lines of other tools in the configuration files, and what each of them is worth.
#[tauri::command]
pub async fn leftovers(hunter: Hunting<'_>) -> AppResult<Leftovers> {
    work(hunter, Hunter::leftovers).await
}

#[tauri::command]
pub async fn clean_lines(hunter: Hunting<'_>, lines: Vec<ForeignLine>) -> AppResult<()> {
    work(hunter, move |h| h.clean(&lines)).await
}

#[tauri::command]
pub async fn undo_cleaning(hunter: Hunting<'_>, id: i64) -> AppResult<()> {
    work(hunter, move |h| h.undo_cleaning(id)).await
}

/// Room that the game's folder takes, and what of it the game never reads.
#[tauri::command]
pub async fn space(hunter: Hunting<'_>) -> AppResult<Space> {
    work(hunter, Hunter::space).await
}

/// Returns the bytes that are free now.
#[tauri::command]
pub async fn empty_space(hunter: Hunting<'_>, wish: SpaceWish) -> AppResult<u64> {
    work(hunter, move |h| h.empty_space(&wish)).await
}

/// Lets Steam compare the files of the game and load what is missing.
#[tauri::command]
pub async fn check_game_files(app: AppHandle, hunter: Hunting<'_>) -> AppResult<()> {
    let address = work(hunter, |h| {
        let nobody = || Error::Invalid("only Steam can be asked to check its files".into());
        h.find_game()?.install.check_address().ok_or_else(nobody)
    })
    .await?;
    app.opener().open_url(address, None::<&str>).map_err(|e| AppError::InvalidInput(e.to_string()))
}

// ------------------------------------------------------------------------------------------------------------- mods

#[tauri::command]
pub async fn mods(hunter: Hunting<'_>) -> AppResult<ModsView> {
    work(hunter, Hunter::mods_view).await
}

#[tauri::command]
pub async fn open_package(hunter: Hunting<'_>, paths: Vec<PathBuf>) -> AppResult<PackageView> {
    work(hunter, move |h| h.open_package(&paths, None)).await
}

#[tauri::command]
pub fn close_package(hunter: Hunting<'_>) {
    hunter.close_package();
}

#[tauri::command]
pub async fn add_mods(hunter: Hunting<'_>, chosen: Vec<usize>, on: bool) -> AppResult<Vec<String>> {
    work(hunter, move |h| h.add_mods(&chosen, on)).await
}

/// Returns files that stayed in the game folder because somebody else has changed them.
#[tauri::command]
pub async fn switch_mod(hunter: Hunting<'_>, id: String, on: bool) -> AppResult<Vec<String>> {
    work(hunter, move |h| h.switch_mod(&id, on)).await
}

#[tauri::command]
pub async fn remove_mod(hunter: Hunting<'_>, id: String) -> AppResult<Vec<String>> {
    work(hunter, move |h| h.remove_mod(&id)).await
}

#[tauri::command]
pub async fn take_over_mod(hunter: Hunting<'_>, name: String) -> AppResult<Vec<String>> {
    work(hunter, move |h| h.take_over(&name)).await
}

#[tauri::command]
pub async fn park_mods(hunter: Hunting<'_>, park: bool) -> AppResult<()> {
    work(hunter, move |h| h.park_mods(park)).await
}

/// The list from the last time, or a fresh one.
#[tauri::command]
pub async fn mod_database(hunter: Hunting<'_>, fresh: bool) -> AppResult<Database> {
    if fresh {
        return Ok(database::refresh(hunter.net()?, hunter.data()).await?);
    }
    work(hunter, Hunter::database).await
}

/// Loads a mod of the database and opens it like any other download.
#[tauri::command]
pub async fn load_mod(
    hunter: Hunting<'_>,
    id: String,
    progress: Channel<Progress>,
) -> AppResult<PackageView> {
    let entry = hunter.database()?.entries.into_iter().find(|e| e.id == id);
    let entry = entry.ok_or_else(|| AppError::InvalidInput(format!("{id} is not in the database")))?;
    let folder = hunter.data().join("mods").join(format!("incoming-{}", std::process::id()));
    let file = database::download(hunter.net()?, &entry, &folder, report(progress)).await?;
    let view = work(hunter, move |h| h.open_package(&[file], Some(entry.id))).await;
    let _ = std::fs::remove_dir_all(&folder);
    view
}

#[tauri::command]
pub async fn sdk_release(hunter: Hunting<'_>) -> AppResult<SdkRelease> {
    Ok(sdk::latest(hunter.net()?).await?)
}

#[tauri::command]
pub async fn install_sdk(hunter: Hunting<'_>, progress: Channel<Progress>) -> AppResult<()> {
    let release = sdk::latest(hunter.net()?).await?;
    let archive = sdk::download(hunter.net()?, &release, report(progress)).await?;
    work(hunter, move |h| h.install_sdk(&archive, &release.version)).await
}

#[tauri::command]
pub async fn remove_sdk(hunter: Hunting<'_>) -> AppResult<Vec<String>> {
    work(hunter, Hunter::remove_sdk).await
}

// -------------------------------------------------------------------------------------------------------- measuring

#[tauri::command]
pub async fn record_access(hunter: Hunting<'_>) -> AppResult<RecordAccess> {
    work(hunter, |h| Ok(h.record_access())).await
}

#[tauri::command]
pub async fn set_record_access(hunter: Hunting<'_>, member: bool) -> AppResult<RecordAccess> {
    work(hunter, move |h| h.set_record_access(member).map(|()| h.record_access())).await
}

#[tauri::command]
pub async fn start_recording(app: AppHandle, hunter: Hunting<'_>, note: Option<String>) -> AppResult<()> {
    work(hunter, move |h| h.start_recording(note)).await?;
    crate::session::watch_recording(&app);
    Ok(())
}

#[tauri::command]
pub fn running_recording(hunter: Hunting<'_>) -> Option<RunningRecording> {
    hunter.running_recording()
}

#[tauri::command]
pub async fn finish_recording(hunter: Hunting<'_>) -> AppResult<Recording> {
    work(hunter, Hunter::finish_recording).await
}

#[tauri::command]
pub async fn recordings(hunter: Hunting<'_>) -> AppResult<Vec<Recording>> {
    work(hunter, |h| Ok(h.recordings().all())).await
}

#[tauri::command]
pub async fn note_recording(hunter: Hunting<'_>, id: i64, note: Option<String>) -> AppResult<()> {
    work(hunter, move |h| h.note_recording(id, note)).await
}

#[tauri::command]
pub async fn remove_recording(hunter: Hunting<'_>, id: i64) -> AppResult<()> {
    work(hunter, move |h| h.recordings().remove(id)).await
}

#[tauri::command]
pub async fn compare_recordings(
    hunter: Hunting<'_>,
    before: Vec<i64>,
    after: Vec<i64>,
) -> AppResult<Option<Comparison>> {
    work(hunter, move |h| Ok(h.compare(&before, &after))).await
}
