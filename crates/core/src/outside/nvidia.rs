//! Driver settings through NVAPI, the interface NVIDIA publishes for this (numbers and structures from the official
//! headers, MIT licence). Nothing is saved before [`Session::save`].

use std::ffi::c_void;
use std::mem::transmute;
use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{s, w};

use crate::changes::SystemSetting;
use crate::{Error, Result};

const SHADER_CACHE_SIZE: u32 = 0x00AC_8497;
const POWER_MODE: u32 = 0x1057_EB71;

type Status = i32;
type Handle = *mut c_void;
type Text = [u16; 2048];

const OK: Status = 0;
const NEEDS_ADMIN: Status = -137;
const NO_SETTING: Status = -160;
const NO_PROGRAM: Status = -166;

#[repr(C)]
struct Setting {
    version: u32,
    name: Text,
    id: u32,
    /// 0 = number
    kind: u32,
    /// 0 = this profile, otherwise inherited
    location: u32,
    is_predefined: u32,
    has_predefined: u32,
    /// Unions of up to 4100 bytes; a number stands in the first four.
    predefined: [u32; 1025],
    current: [u32; 1025],
}

#[repr(C)]
struct Program {
    version: u32,
    is_predefined: u32,
    texts: [Text; 4],
    flags: u32,
    command_line: Text,
}

const SETTING_VERSION: u32 = size_of::<Setting>() as u32 | 1 << 16;
const PROGRAM_VERSION: u32 = size_of::<Program>() as u32 | 4 << 16;

/// The functions of the driver's library.
struct Driver {
    create: unsafe extern "C" fn(*mut Handle) -> Status,
    destroy: unsafe extern "C" fn(Handle) -> Status,
    load: unsafe extern "C" fn(Handle) -> Status,
    save: unsafe extern "C" fn(Handle) -> Status,
    find: unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut Program) -> Status,
    base: unsafe extern "C" fn(Handle, *mut Handle) -> Status,
    get: unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> Status,
    set: unsafe extern "C" fn(Handle, Handle, *mut Setting) -> Status,
    delete: unsafe extern "C" fn(Handle, Handle, u32) -> Status,
}

#[allow(clippy::missing_transmute_annotations)] // the fields of `Driver` name the types
fn driver() -> Result<&'static Driver> {
    static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();
    // SAFETY: the library is taken from the Windows folder only and stays loaded. The numbers and signatures are those of
    // NVIDIA's nvapi_interface.h and nvapi.h; a function that is missing makes the whole table `None`.
    let load = || unsafe {
        let library = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let query = GetProcAddress(library, s!("nvapi_QueryInterface"))?;
        let query: unsafe extern "C" fn(u32) -> *const c_void = transmute(query);
        let function = |id| Some(query(id)).filter(|f| !f.is_null());
        let start: unsafe extern "C" fn() -> Status = transmute(function(0x0150_e828)?);
        if start() != OK {
            return None;
        }
        Some(Driver {
            create: transmute(function(0x0694_d52e)?),
            destroy: transmute(function(0xdad9_cff8)?),
            load: transmute(function(0x375d_bd6b)?),
            save: transmute(function(0xfcbc_7e14)?),
            find: transmute(function(0xeee5_66b2)?),
            base: transmute(function(0xda84_66a0)?),
            get: transmute(function(0x73bf_8338)?),
            set: transmute(function(0x577d_d202)?),
            delete: transmute(function(0xe4a2_6362)?),
        })
    };
    DRIVER
        .get_or_init(load)
        .as_ref()
        .ok_or_else(|| Error::Invalid("the NVIDIA driver does not answer".into()))
}

fn done(what: &str, status: Status) -> Result<()> {
    match status {
        OK => Ok(()),
        NEEDS_ADMIN => Err(Error::Blocked("NVIDIA driver settings".into())),
        code => Err(Error::Invalid(format!("NVIDIA driver, {what}: error {code}"))),
    }
}

/// A private copy of all driver settings.
pub struct Session {
    driver: &'static Driver,
    handle: Handle,
}

#[derive(Clone, Copy)]
pub struct Profile(Handle);

impl Session {
    pub fn open() -> Result<Self> {
        let driver = driver()?;
        let mut handle = std::ptr::null_mut();
        // SAFETY: plain out-parameter; the handle is given back in `drop`.
        done("open", unsafe { (driver.create)(&mut handle) })?;
        let session = Self { driver, handle };
        // SAFETY: the handle is the one just created.
        done("load", unsafe { (driver.load)(handle) })?;
        Ok(session)
    }

    /// Where a setting lives: like NVIDIA's own control panel, the cache is set for all programs, the rest for the game.
    pub fn place(&self, setting: SystemSetting, exe: &Path) -> Result<(Profile, u32)> {
        match setting {
            SystemSetting::NvidiaShaderCache => Ok((self.base()?, SHADER_CACHE_SIZE)),
            SystemSetting::NvidiaPower => Ok((self.program(exe)?, POWER_MODE)),
            SystemSetting::GraphicsChip => Err(Error::Invalid("not a driver setting".into())),
        }
    }

    fn base(&self) -> Result<Profile> {
        let mut profile = std::ptr::null_mut();
        // SAFETY: plain out-parameter.
        done("base profile", unsafe { (self.driver.base)(self.handle, &mut profile) })?;
        Ok(Profile(profile))
    }

    /// The driver brings a profile for every bigger game.
    fn program(&self, exe: &Path) -> Result<Profile> {
        let mut name: Text = [0; 2048];
        let path = exe.to_string_lossy().replace('\\', "/");
        // The last character stays zero
        for (to, from) in name[..2047].iter_mut().zip(path.encode_utf16()) {
            *to = from;
        }
        let mut profile = std::ptr::null_mut();
        // SAFETY: all-zero is a valid value for a structure of numbers.
        let mut program: Box<Program> = Box::new(unsafe { std::mem::zeroed() });
        program.version = PROGRAM_VERSION;
        // SAFETY: the name ends with a zero, the structure tells its size in `version`.
        match unsafe { (self.driver.find)(self.handle, name.as_ptr(), &mut profile, &mut *program) } {
            NO_PROGRAM => Err(Error::Invalid(
                "the NVIDIA driver has no profile for Borderlands 4: it is too old".into(),
            )),
            status => done("find the game", status).map(|()| Profile(profile)),
        }
    }

    /// The user's own value. `None` = NVIDIA's default applies, whether it comes from this or from another profile.
    pub fn get(&self, profile: Profile, id: u32) -> Result<Option<u32>> {
        let mut setting = Self::empty();
        // SAFETY: the structure tells its size in `version`.
        match unsafe { (self.driver.get)(self.handle, profile.0, id, &mut *setting) } {
            NO_SETTING => Ok(None),
            status => {
                done("read", status)?;
                let own = setting.location == 0 && setting.is_predefined == 0 && setting.kind == 0;
                Ok(own.then_some(setting.current[0]))
            }
        }
    }

    pub fn set(&self, profile: Profile, id: u32, value: u32) -> Result<()> {
        let mut setting = Self::empty();
        setting.id = id;
        setting.current[0] = value;
        // SAFETY: as above.
        done("change", unsafe { (self.driver.set)(self.handle, profile.0, &mut *setting) })
    }

    /// Back to what NVIDIA has set.
    pub fn reset(&self, profile: Profile, id: u32) -> Result<()> {
        // SAFETY: plain values.
        match unsafe { (self.driver.delete)(self.handle, profile.0, id) } {
            NO_SETTING => Ok(()),
            status => done("reset", status),
        }
    }

    pub fn save(&self) -> Result<()> {
        // SAFETY: the handle is open.
        done("save", unsafe { (self.driver.save)(self.handle) })
    }

    fn empty() -> Box<Setting> {
        // SAFETY: all-zero is a valid value for a structure of numbers.
        let mut setting: Box<Setting> = Box::new(unsafe { std::mem::zeroed() });
        setting.version = SETTING_VERSION;
        setting
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the handle was created in `open` and is not used after this.
        unsafe { (self.driver.destroy)(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structures_are_as_large_as_nvidia_says() {
        assert_eq!(SETTING_VERSION, 0x0001_3020);
        assert_eq!(size_of::<Program>(), 4 + 4 + 4 * 4096 + 4 + 4096);
    }

    /// Changes only a copy of the settings that is thrown away. `cargo test -- --ignored`
    #[test]
    #[ignore = "needs an NVIDIA card and Borderlands 4"]
    fn changes_and_takes_back_without_saving() {
        let exe = crate::game::Game::find(None).unwrap().install.exe();
        for (setting, value) in [(SystemSetting::NvidiaShaderCache, 32_768), (SystemSetting::NvidiaPower, 1)]
        {
            let session = Session::open().unwrap();
            let (profile, id) = session.place(setting, &exe).unwrap();
            let before = session.get(profile, id).unwrap();
            println!("{setting:?} is {before:?}");
            session.set(profile, id, value).unwrap();
            assert_eq!(session.get(profile, id).unwrap(), Some(value));
            session.reset(profile, id).unwrap();
            assert_eq!(session.get(profile, id).unwrap(), None);
            drop(session);
            let fresh = Session::open().unwrap();
            let (profile, id) = fresh.place(setting, &exe).unwrap();
            assert_eq!(fresh.get(profile, id).unwrap(), before, "nothing was saved");
        }
    }
}
