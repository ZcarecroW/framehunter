use std::path::{Path, PathBuf};

/// Each kind has its own explanation in the interface; the English text here is the detail for logs and reports.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Borderlands 4 is running")]
    GameRunning,
    #[error("the store is still updating or checking Borderlands 4")]
    GameBusy,
    #[error("Borderlands 4 was not found")]
    GameMissing,
    #[error("Borderlands 4 has not been started yet, so its settings file is missing")]
    StartGameFirst,
    /// Windows refuses the write: missing rights, another program, or Controlled Folder Access.
    #[error("Windows does not allow writing to {0}")]
    Blocked(PathBuf),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path} is damaged: {reason}")]
    Damaged { path: PathBuf, reason: String },
    #[error("Borderlands 4 did not start")]
    DidNotStart,
    /// The user said no when Windows asked for administrator rights.
    #[error("administrator rights were declined")]
    Declined,
    /// No connection, or it broke off.
    #[error("no connection: {0}")]
    Offline(String),
    #[error("{url} answers with {status}")]
    Server { status: u16, url: String },
    /// Something that FrameHunter did not put there lies in the way and stays untouched.
    #[error("{0} belongs to somebody else")]
    Foreign(PathBuf),
    /// Mods in Python need the SDK first.
    #[error("the Python SDK is not installed")]
    NeedsSdk,
    #[error("not allowed: {0}")]
    NotAllowed(String),
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Files(#[from] bl4_files::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Turns "access denied" into the answer that helps, everything else into an I/O error with its path.
pub fn at(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| match source.kind() {
        std::io::ErrorKind::PermissionDenied => Error::Blocked(path.to_path_buf()),
        _ => Error::Io { path: path.to_path_buf(), source },
    }
}
