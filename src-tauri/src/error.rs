//! One error type for every command. It serializes as `{ kind, message }`, so the
//! frontend can branch on `kind` and show `message` (see `src/lib/ipc.ts`).

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
    #[error("{0}")]
    InvalidInput(String),
}

/// Serialized shape of [`AppError`], exported to `src/bindings/AppErrorPayload.ts`.
#[derive(Serialize, TS)]
#[ts(export, export_to = "AppErrorPayload.ts")]
pub struct AppErrorPayload {
    pub kind: AppErrorKind,
    pub message: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "AppErrorKind.ts")]
pub enum AppErrorKind {
    Io,
    Tauri,
    InvalidInput,
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let kind = match self {
            AppError::Io(_) => AppErrorKind::Io,
            AppError::Tauri(_) => AppErrorKind::Tauri,
            AppError::InvalidInput(_) => AppErrorKind::InvalidInput,
        };
        AppErrorPayload { kind, message: self.to_string() }.serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
