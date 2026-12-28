//! Settings outside of the game's ini files. Which ones exist is fixed here; how they are read and written is up to an
//! [`Outside`], so that tests never touch the real system.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SystemSetting.ts")]
pub enum SystemSetting {
    /// NVIDIA driver, all programs, in megabytes. NVIDIA's own control panel offers it only for all programs, too.
    NvidiaShaderCache,
    /// NVIDIA driver, profile of Borderlands 4: 1 = prefer maximum performance.
    NvidiaPower,
    /// Windows: which graphics chip runs the game, 2 = the fast one.
    GraphicsChip,
}

impl SystemSetting {
    pub fn accepts(self, value: &str) -> bool {
        let number = value.parse::<u32>().ok();
        match self {
            Self::NvidiaShaderCache => matches!(number, Some(16_384 | 32_768 | 65_536 | 102_400)),
            Self::NvidiaPower => number == Some(1),
            Self::GraphicsChip => number == Some(2),
        }
    }
}

pub trait Outside: Send {
    /// `None` = the system's own default applies.
    fn read(&self, setting: SystemSetting) -> Result<Option<String>>;
    fn write(&self, setting: SystemSetting, value: Option<&str>) -> Result<()>;
}
