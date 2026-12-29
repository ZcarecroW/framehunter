//! One error type for every command. It serializes as `{ kind, message, path }`: the interface explains `kind` in the
//! user's language and shows `message` only as the detail (see `src/lib/ipc.ts`).

use framehunter_core::Error as CoreError;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
    #[error("update: {0}")]
    Update(#[from] tauri_plugin_updater::Error),
    #[error("{0}")]
    InvalidInput(String),
}

/// Serialized shape of [`AppError`], exported to `src/bindings/AppErrorPayload.ts`.
#[derive(Serialize, TS)]
#[ts(export, export_to = "AppErrorPayload.ts")]
pub struct AppErrorPayload {
    pub kind: AppErrorKind,
    pub message: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "AppErrorKind.ts")]
pub enum AppErrorKind {
    Io,
    Tauri,
    InvalidInput,
    GameRunning,
    GameBusy,
    GameMissing,
    StartGameFirst,
    DidNotStart,
    /// Windows refuses writing.
    Blocked,
    Damaged,
    Foreign,
    NeedsSdk,
    NotAllowed,
    /// The user declined administrator rights.
    Declined,
    Offline,
    Server,
    /// The game's own files could not be read.
    GameFiles,
    Update,
}

impl AppError {
    fn kind(&self) -> AppErrorKind {
        use AppErrorKind as Kind;
        match self {
            Self::Tauri(_) => Kind::Tauri,
            Self::Update(_) => Kind::Update,
            Self::InvalidInput(_) => Kind::InvalidInput,
            Self::Core(error) => match error {
                CoreError::GameRunning => Kind::GameRunning,
                CoreError::GameBusy => Kind::GameBusy,
                CoreError::GameMissing => Kind::GameMissing,
                CoreError::StartGameFirst => Kind::StartGameFirst,
                CoreError::DidNotStart => Kind::DidNotStart,
                CoreError::Blocked(_) => Kind::Blocked,
                CoreError::Io { .. } => Kind::Io,
                CoreError::Damaged { .. } => Kind::Damaged,
                CoreError::Foreign(_) => Kind::Foreign,
                CoreError::NeedsSdk => Kind::NeedsSdk,
                CoreError::NotAllowed(_) => Kind::NotAllowed,
                CoreError::Declined => Kind::Declined,
                CoreError::Offline(_) => Kind::Offline,
                CoreError::Server { .. } => Kind::Server,
                CoreError::Files(_) => Kind::GameFiles,
                CoreError::Invalid(_) => Kind::InvalidInput,
            },
        }
    }

    fn path(&self) -> Option<String> {
        match self {
            Self::Core(
                CoreError::Blocked(path)
                | CoreError::Foreign(path)
                | CoreError::Io { path, .. }
                | CoreError::Damaged { path, .. },
            ) => Some(path.display().to_string()),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        AppErrorPayload { kind: self.kind(), message: self.to_string(), path: self.path() }
            .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
