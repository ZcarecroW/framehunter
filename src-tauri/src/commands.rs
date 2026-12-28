//! Commands callable from the frontend through `src/lib/ipc.ts`.
//! Every payload type derives `TS` so `cargo test` regenerates `src/bindings/*.ts`.

use serde::Serialize;
use tauri::ipc::Channel;
use ts_rs::TS;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "AppInfo.ts")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub debug: bool,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    let pkg = app.package_info();
    AppInfo {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        debug: cfg!(debug_assertions),
    }
}

/// Progress messages streamed through a [`Channel`] (ordered, fast, one consumer).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "event", content = "data")]
#[ts(export, export_to = "JobEvent.ts")]
pub enum JobEvent {
    Started { total: u32 },
    Progress { done: u32 },
    Finished { elapsed_ms: u32 },
}

/// Example of a long-running job: runs off the main thread and reports progress.
#[tauri::command]
pub async fn run_demo_job(steps: u32, on_event: Channel<JobEvent>) -> AppResult<()> {
    if steps == 0 || steps > 1000 {
        return Err(AppError::InvalidInput("steps must be between 1 and 1000".into()));
    }
    let started = std::time::Instant::now();
    on_event.send(JobEvent::Started { total: steps })?;
    for done in 1..=steps {
        tauri::async_runtime::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_millis(10)))
            .await
            .map_err(|e| AppError::InvalidInput(e.to_string()))?;
        on_event.send(JobEvent::Progress { done })?;
    }
    let elapsed_ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
    on_event.send(JobEvent::Finished { elapsed_ms })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_steps() {
        let err = tauri::async_runtime::block_on(run_demo_job(0, Channel::new(|_| Ok(()))));
        assert!(matches!(err, Err(AppError::InvalidInput(_))));
    }

    #[test]
    fn job_reports_every_step() {
        let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = events.clone();
        let channel = Channel::new(move |body| {
            sink.lock().unwrap().push(body);
            Ok(())
        });
        tauri::async_runtime::block_on(run_demo_job(3, channel)).unwrap();
        // Started + 3 × Progress + Finished
        assert_eq!(events.lock().unwrap().len(), 5);
    }
}
