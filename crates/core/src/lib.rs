//! Everything FrameHunter does, without its window.

pub mod advice;
pub mod catalogue;
pub mod changes;
pub mod crashes;
#[cfg(windows)]
mod elevate;
pub mod error;
pub mod facts;
pub mod files;
pub mod game;
pub mod leftovers;
pub mod measure;
pub mod mods;
pub mod net;
pub mod outside;
pub mod pc;
pub mod play;
pub mod saves;
pub mod share;
pub mod space;
#[cfg(feature = "testing")]
pub mod testing;
pub mod updates;

pub use error::{Error, Result};
