//! The stutter hunter: watches the game from outside and never touches it.
//!
//! PresentMon writes down every picture, a sampler looks at the PC once per second, and - with the right to do so - the
//! shader watch notes every shader the driver builds. Afterwards the three are laid on top of each other.

#[cfg(windows)]
pub mod access;
pub mod analysis;
#[cfg(windows)]
mod clock;
pub mod frames;
#[cfg(windows)]
pub mod presentmon;
#[cfg(windows)]
mod sampler;
#[cfg(windows)]
mod shaders;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use analysis::{Analysis, Comparison, compare};

use crate::{Error, Result, files};

/// A finished recording, as it is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Recording.ts")]
pub struct Recording {
    /// Start in seconds since 1970, also its file name.
    pub id: i64,
    pub note: Option<String>,
    /// Version of the game.
    pub build: Option<String>,
    /// Optimizations that were on.
    pub switches: Vec<String>,
    pub analysis: Analysis,
}

/// All kept recordings, one file each.
pub struct Recordings {
    folder: PathBuf,
}

impl Recordings {
    pub fn new(data: &Path) -> Self {
        Self { folder: data.join("recordings") }
    }

    /// Newest first. A damaged one is left out.
    pub fn all(&self) -> Vec<Recording> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut all: Vec<Recording> = files
            .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
            .filter_map(|f| serde_json::from_slice(&files::read(&f.path()).ok()??).ok())
            .collect();
        all.sort_by_key(|r| std::cmp::Reverse(r.id));
        all
    }

    pub fn save(&self, recording: &Recording) -> Result<()> {
        let data = serde_json::to_vec(recording).map_err(|e| Error::Invalid(e.to_string()))?;
        files::write(&self.path(recording.id), &data)
    }

    pub fn remove(&self, id: i64) -> Result<()> {
        files::remove(&self.path(id))
    }

    fn path(&self, id: i64) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }
}

/// Where the raw table of a running recording goes.
#[cfg(windows)]
const TABLE: &str = "frames.csv";

/// A recording that runs right now.
#[cfg(windows)]
pub struct Recorder {
    game: String,
    table: PathBuf,
    started: std::time::Instant,
    presentmon: presentmon::PresentMon,
    sampler: sampler::Sampler,
    shaders: Option<shaders::ShaderWatch>,
}

#[cfg(windows)]
impl Recorder {
    /// `presentmon`: the program that came with FrameHunter. `game`: file name of the program to watch.
    pub fn start(presentmon: &Path, game: &str, data: &Path, longest: std::time::Duration) -> Result<Self> {
        let folder = data.join("recordings");
        std::fs::create_dir_all(&folder).map_err(crate::error::at(&folder))?;
        sweep(&folder);
        // A recording that still ends in the background keeps its file open: take another name
        let table = folder.join(format!("{}-{TABLE}", crate::changes::now()));
        let presentmon = presentmon::PresentMon::start(presentmon, game, &table, longest)?;
        let shaders = if presentmon.is_ours() {
            shaders::ShaderWatch::start().inspect_err(|e| log::warn!("{e}")).ok()
        } else {
            None
        };
        let sampler = sampler::Sampler::start(game);
        Ok(Self {
            game: game.into(),
            table,
            started: std::time::Instant::now(),
            presentmon,
            sampler,
            shaders,
        })
    }

    /// `false` as soon as the game was closed or the time is up.
    pub fn is_running(&self) -> bool {
        self.presentmon.is_running()
    }

    /// Recorded with administrator rights, it ends only with the game or when the time is up: PresentMon keeps its table
    /// locked until then, and no program without those rights can end it.
    pub fn can_stop(&self) -> bool {
        self.presentmon.is_ours()
    }

    pub fn seconds(&self) -> u32 {
        self.started.elapsed().as_secs() as u32
    }

    /// Ends the recording and works out what happened.
    pub fn finish(self, chip_memory_mb: u64, hertz: Option<u32>) -> Result<Analysis> {
        if self.is_running() && !self.can_stop() {
            return Err(Error::GameRunning);
        }
        let game = crate::game::processes(&self.game).first().copied();
        self.presentmon.stop();
        let samples = self.sampler.stop();
        // Without the id (the game is closed already) all programs count: next to a game nothing else builds shaders
        let compiles = self.shaders.map(|watch| watch.stop(game));
        let table = files::read(&self.table)?.unwrap_or_default();
        if let Err(error) = files::remove(&self.table) {
            log::info!("the table is still in use and goes with the next recording: {error}");
        }
        let frames = frames::read(&table)?;
        Ok(analysis::analyse(&frames, &samples, compiles.as_deref(), chip_memory_mb, hertz))
    }
}

/// Tables of earlier recordings that were still open when they ended.
#[cfg(windows)]
fn sweep(folder: &Path) {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if file.file_name().to_string_lossy().ends_with(TABLE) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording(id: i64) -> Recording {
        Recording { id, note: None, build: None, switches: vec!["fog".into()], analysis: Analysis::default() }
    }

    #[test]
    fn keeps_recordings() {
        let dir = tempfile::tempdir().unwrap();
        let recordings = Recordings::new(dir.path());
        assert!(recordings.all().is_empty());
        recordings.save(&recording(1)).unwrap();
        recordings.save(&recording(3)).unwrap();
        std::fs::write(dir.path().join("recordings/2.json"), b"{ broken").unwrap();
        assert_eq!(recordings.all(), [recording(3), recording(1)]);
        recordings.remove(3).unwrap();
        assert_eq!(recordings.all().len(), 1);
    }

    /// Records whatever this program shows: `FRAMEHUNTER_PRESENTMON=…exe FRAMEHUNTER_WATCH=msedgewebview2.exe`
    #[cfg(windows)]
    #[test]
    #[ignore = "needs PresentMon and the right to record"]
    fn records_a_running_program() {
        let exe = PathBuf::from(std::env::var_os("FRAMEHUNTER_PRESENTMON").unwrap());
        let watch = std::env::var("FRAMEHUNTER_WATCH").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::start(&exe, &watch, dir.path(), std::time::Duration::from_secs(60)).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(6));
        assert!(recorder.is_running() && recorder.seconds() >= 6);
        recorder.presentmon.stop();
        let frames = frames::read(&files::read(&recorder.table).unwrap().unwrap()).unwrap();
        let analysis = analysis::analyse(&frames, &[], None, 8000, Some(60));
        println!("{} frames, {:?}, {} hitches", frames.len(), analysis.stats, analysis.hitches.len());
        assert!(!analysis.curve.is_empty());
        assert!(recorder.finish(8000, Some(60)).unwrap().shaders_known);
        assert_eq!(std::fs::read_dir(dir.path().join("recordings")).unwrap().count(), 0, "no table stays");
    }
}
