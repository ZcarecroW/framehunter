//! The few settings outside of Borderlands 4 that FrameHunter can change, each only when the user asks for it.

#[cfg(windows)]
mod chip;
#[cfg(windows)]
mod nvidia;

use std::path::{Path, PathBuf};

use crate::changes::{Outside, SystemSetting};
use crate::{Error, Result};

/// Stands in for Windows and the driver in tests and in the test build of the app.
pub struct Nothing;

impl Outside for Nothing {
    fn read(&self, _: SystemSetting) -> Result<Option<String>> {
        Ok(None)
    }

    fn write(&self, setting: SystemSetting, _: Option<&str>) -> Result<()> {
        Err(Error::NotAllowed(format!("{setting:?} in a test")))
    }
}

/// The real Windows and the real driver.
pub struct RealOutside {
    /// The program that is really running, not the launcher in the game's folder.
    exe: PathBuf,
}

impl RealOutside {
    pub fn new(exe: &Path) -> Self {
        Self { exe: exe.to_path_buf() }
    }
}

#[cfg(windows)]
impl Outside for RealOutside {
    fn read(&self, setting: SystemSetting) -> Result<Option<String>> {
        match setting {
            SystemSetting::GraphicsChip => chip::read(&chip::key()?, &self.exe),
            _ => {
                let session = nvidia::Session::open()?;
                let (profile, id) = session.place(setting, &self.exe)?;
                Ok(session.get(profile, id)?.map(|value| value.to_string()))
            }
        }
    }

    fn write(&self, setting: SystemSetting, value: Option<&str>) -> Result<()> {
        match setting {
            SystemSetting::GraphicsChip => chip::write(&chip::key()?, &self.exe, value),
            _ => {
                let session = nvidia::Session::open()?;
                let (profile, id) = session.place(setting, &self.exe)?;
                match value {
                    Some(value) => {
                        let number =
                            value.parse().map_err(|_| Error::Invalid(format!("{setting:?} = {value}")))?;
                        session.set(profile, id, number)?;
                    }
                    None => session.reset(profile, id)?,
                }
                session.save()
            }
        }
    }
}

#[cfg(not(windows))]
impl Outside for RealOutside {
    fn read(&self, _: SystemSetting) -> Result<Option<String>> {
        Ok(None)
    }

    fn write(&self, setting: SystemSetting, _: Option<&str>) -> Result<()> {
        Err(Error::Invalid(format!("{setting:?} of {} needs Windows", self.exe.display())))
    }
}
