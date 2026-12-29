//! Borderlands 4's own files, read-only: which pak holds the newest copy of a file, what the graphics menu sets inside
//! the engine, whether a console variable exists at all.
//!
//! Everything that is not the installed game (mod files above all) is untrusted input: lengths are checked before they
//! are used, nothing panics on a broken file, and mod paks are only listed, never decompressed.

pub mod config;
pub mod exe;
pub mod ini;
pub mod layers;
pub mod locate;
pub mod pak;
mod reader;
pub mod toc;
pub mod waste;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path}: {reason}")]
    Format { path: PathBuf, reason: String },
    #[error("{0} was not found in the game's files")]
    Missing(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn io(path: &std::path::Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io { path: path.to_path_buf(), source }
}

pub(crate) fn bad(path: &std::path::Path, reason: impl Into<String>) -> Error {
    Error::Format { path: path.to_path_buf(), reason: reason.into() }
}
