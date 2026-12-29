mod background;
mod commands;
mod efficiency;
mod error;
mod hardening;
mod hunter;
mod session;
#[cfg(windows)]
mod standin;
mod system;
mod updates;
mod window;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::Manager;
use tauri::utils::config::AppDirectoriesOverride;

/// Measurements and tests run the finished program with a folder of their own (`FABULA_DATA_DIR`): never with
/// the data of the installed app, whose queue, sync or watchers would start to work. The other identifier keeps
/// the two apart in the system, too (single instance, keychain).
fn context() -> tauri::Context {
    let mut context = tauri::generate_context!();
    if let Some(dir) = std::env::var_os("FABULA_DATA_DIR") {
        let config = context.config_mut();
        config.identifier.push_str(".test");
        config.app.app_directories_override = Some(AppDirectoriesOverride::Root(dir.into()));
    }
    context
}

/// The folder of a test - from the variable above or from the test build's configuration (`e2e/tauri.e2e.conf.json`).
/// In a test the app only knows the fake game in this folder: it must never find the real one.
fn test_folder(app: &tauri::App) -> Option<PathBuf> {
    let is_test = app.config().app.app_directories_override.is_some();
    is_test.then(|| app.path().app_local_data_dir().unwrap_or_default())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    hardening::harden_process();
    // Panics bypass the logger (stderr only; release builds have no console and abort), so log them
    // first - otherwise a crash leaves no trace in the log file.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        default_hook(info);
    }));
    let builder = tauri::Builder::default()
        // Must be registered first: a second launch focuses the running instance.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            // Tray apps: a hidden start (`--autostart`, `--background`) stays silent. Otherwise open
            // the window - built again if it was unloaded.
            #[cfg(feature = "tray")]
            if background::tray::wants_hidden(&_argv) {
                return;
            }
            background::show(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(if cfg!(debug_assertions) { log::LevelFilter::Debug } else { log::LevelFilter::Info })
                .build(),
        )
        // without visibility and decorations (window.rs STATE_FLAGS)
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(window::STATE_FLAGS).build())
        .plugin(tauri_plugin_store::Builder::default().build());
    // Login item / Run key with `--autostart`. The Windows installer writes the same Run value (name =
    // product name) when "Start with Windows" is ticked (windows/installer-hooks.nsh). Tray apps start
    // hidden with it (background.rs); other apps ignore the argument.
    let builder = builder.plugin(tauri_plugin_autostart::Builder::new().args(["--autostart"]).build());
    let builder = builder
        // Copy/paste of the app's own text context menu (no WebView clipboard permission prompt).
        .plugin(tauri_plugin_clipboard_manager::init())
        // File/folder pickers only - messages and confirmations are app dialogs (useConfirm).
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            system::watch(app.handle());
            // Local and not roaming: mods and backups can be large
            let (data, tools) = (app.path().app_local_data_dir()?, app.path().resource_dir()?);
            let test = test_folder(app);
            let is_test = test.is_some();
            app.manage(Arc::new(hunter::Hunter::open(&data, &tools, test)?));
            if !is_test {
                updates::watch(app.handle());
            }
            session::watch_game(app.handle());
            #[cfg(feature = "tray")]
            {
                if let Err(e) = background::tray::create(app.handle()) {
                    log::error!("tray: {e}");
                }
                // Started with Windows or by a script: no interface until the user opens it.
                let args: Vec<_> = std::env::args().collect();
                if background::tray::wants_hidden(&args) {
                    background::started_hidden(&args);
                    return Ok(());
                }
            }
            window::create_main_window(app.handle())?;
            Ok(())
        })
        .on_window_event(background::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::game_info,
            commands::pick_game,
            commands::accept_build,
            commands::settings,
            commands::set_settings,
            commands::open_folder,
            commands::open_windows_page,
            commands::catalogue,
            commands::switches,
            commands::advise,
            commands::preview,
            commands::change,
            commands::remove_everything,
            commands::history,
            commands::known_names,
            commands::share_code,
            commands::read_code,
            commands::pc_check,
            commands::crashes,
            commands::saves,
            commands::back_up_saves,
            commands::restore_saves,
            commands::remove_backup,
            commands::leftovers,
            commands::clean_lines,
            commands::undo_cleaning,
            commands::space,
            commands::empty_space,
            commands::check_game_files,
            commands::mods,
            commands::open_package,
            commands::close_package,
            commands::add_mods,
            commands::switch_mod,
            commands::remove_mod,
            commands::take_over_mod,
            commands::park_mods,
            commands::mod_database,
            commands::load_mod,
            commands::sdk_release,
            commands::install_sdk,
            commands::remove_sdk,
            commands::record_access,
            commands::set_record_access,
            commands::start_recording,
            commands::running_recording,
            commands::finish_recording,
            commands::recordings,
            commands::note_recording,
            commands::remove_recording,
            commands::compare_recordings,
            session::play,
            session::play_state,
            session::stop_waiting,
            updates::check_updates,
            updates::install_update,
            updates::update_state,
            background::ui_ready,
            background::ui_session,
            background::set_ui_session,
            background::set_ui_hold,
            system::system_state,
        ]);

    let app = builder.build(context()).expect("error while building FrameHunter");
    app.run(|app, event| match event {
        // The interface was unloaded (tray, minimized for long): the app goes on.
        tauri::RunEvent::ExitRequested { api, code: None, .. } if background::stays_without_window() => {
            api.prevent_exit();
        }
        // macOS: click on the Dock icon while no window exists
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { has_visible_windows: false, .. } => background::show(app),
        _ => {
            let _ = app;
        }
    });
}
