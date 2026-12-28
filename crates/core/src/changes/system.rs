//! Settings outside of the game's ini files. Which ones exist is fixed here; how they are read and written is up to an
//! [`Outside`], so that tests never touch the real system.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SystemSetting.ts")]
pub enum SystemSetting {
    /// NVIDIA profile of Borderlands 4, in megabytes.
    NvidiaShaderCache,
    /// NVIDIA profile: 1 = prefer maximum performance.
    NvidiaPower,
    /// NVIDIA profile: highest frame rate, 0 = no limit.
    NvidiaFrameLimit,
    /// NVIDIA profile: letter of the DLSS model as a number, 11 = K.
    NvidiaDlssPreset,
    /// Windows: which graphics chip runs the game, 2 = the fast one.
    GraphicsChip,
    /// Windows: "Optimizations for windowed games", 1 = on.
    WindowedGames,
    /// Game folder: `off` = the 2K and Gearbox clips are set aside.
    LogoClips,
}

impl SystemSetting {
    pub fn accepts(self, value: &str) -> bool {
        let number = value.parse::<u32>().ok();
        match self {
            Self::NvidiaShaderCache => {
                matches!(number, Some(4096 | 8192 | 10240 | 16384 | 24576 | 32768 | 49152 | 65536 | 102_400))
            }
            Self::NvidiaPower | Self::WindowedGames => matches!(number, Some(0 | 1)),
            Self::NvidiaFrameLimit => matches!(number, Some(0 | 30..=1000)),
            Self::NvidiaDlssPreset => matches!(number, Some(10..=13)),
            Self::GraphicsChip => matches!(number, Some(1 | 2)),
            Self::LogoClips => value == "off",
        }
    }
}

pub trait Outside: Send {
    /// `None` = the system's own default applies.
    fn read(&self, setting: SystemSetting) -> Result<Option<String>>;
    fn write(&self, setting: SystemSetting, value: Option<&str>) -> Result<()>;
}
