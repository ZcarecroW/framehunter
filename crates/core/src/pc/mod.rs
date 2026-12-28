//! The user's PC, as far as it matters for Borderlands 4. Only read, never sent anywhere.

pub mod check;
pub mod firmware;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

pub use firmware::Firmware;

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Pc.ts")]
pub struct Pc {
    /// Real graphics chips, the strongest one first.
    pub chips: Vec<Chip>,
    pub processor: Processor,
    pub memory: Memory,
    pub screen: Option<Screen>,
    pub firmware: Firmware,
    pub system: System,
    /// Drive the game is installed on.
    pub drive: Option<Drive>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Chip.ts")]
pub struct Chip {
    pub name: String,
    pub maker: Maker,
    pub memory_mb: u64,
    /// As the maker counts it for NVIDIA (`621.47`), otherwise the version Windows shows.
    pub driver: Option<String>,
    /// Year, month, day.
    pub driver_date: Option<[u32; 3]>,
    /// "Hardware-accelerated GPU scheduling" is on.
    pub scheduling: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Maker.ts")]
pub enum Maker {
    Nvidia,
    Amd,
    Intel,
    Other,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Processor.ts")]
pub struct Processor {
    pub name: String,
    pub cores: u32,
    pub threads: u32,
    /// Correction the BIOS or Windows loaded into the processor.
    pub microcode: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Memory.ts")]
pub struct Memory {
    pub total_mb: u64,
    pub free_mb: u64,
    pub page_file_mb: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Screen.ts")]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub hertz: u32,
    /// Highest rate the screen offers at this resolution.
    pub best_hertz: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "System.ts")]
pub struct System {
    /// Windows build number, 26300 for example.
    pub build: u32,
    /// A laptop or handheld.
    pub battery: bool,
    pub on_battery: bool,
    pub power_saver: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Drive.ts")]
pub struct Drive {
    pub name: String,
    /// `None` = Windows does not know.
    pub ssd: Option<bool>,
    pub free_gb: u64,
}

/// A program with everything it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Program.ts")]
pub struct Program {
    pub name: String,
    pub memory_mb: u64,
}

impl Pc {
    /// Takes about 100 ms. `game`: the game's folder. What Windows does not tell stays empty.
    pub fn read(game: Option<&Path>) -> Self {
        let mb = |bytes: u64| bytes >> 20;
        let (mut processor, mut memory) = (Processor::default(), Memory::default());
        if let Some(mut machine) = machine() {
            machine.refresh_memory();
            machine.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
            processor = Processor {
                name: machine.cpus().first().map(|c| c.brand().trim().to_owned()).unwrap_or_default(),
                cores: sysinfo::System::physical_core_count().map_or(0, |n| n as u32),
                threads: machine.cpus().len() as u32,
                microcode: platform::microcode(),
            };
            memory = Memory {
                total_mb: mb(machine.total_memory()),
                free_mb: mb(machine.available_memory()),
                page_file_mb: mb(machine.total_swap()),
            };
        }
        Self {
            chips: platform::chips(),
            processor,
            memory,
            screen: platform::screen(),
            firmware: firmware::read(&platform::firmware_table()),
            system: platform::system(),
            drive: game.and_then(drive),
        }
    }

    pub fn main_chip(&self) -> Option<&Chip> {
        self.chips.first()
    }
}

fn machine() -> Option<sysinfo::System> {
    sysinfo::System::new().inspect_err(|e| log::warn!("Windows tells nothing about this PC: {e}")).ok()
}

fn drive(folder: &Path) -> Option<Drive> {
    let folder = std::fs::canonicalize(folder).ok()?;
    let folder = folder.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase();
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let disk = disks
        .iter()
        .filter(|d| folder.starts_with(&d.mount_point().to_string_lossy().to_lowercase()))
        .max_by_key(|d| d.mount_point().as_os_str().len())?;
    Some(Drive {
        name: disk.mount_point().to_string_lossy().into_owned(),
        ssd: match disk.kind() {
            sysinfo::DiskKind::SSD => Some(true),
            sysinfo::DiskKind::HDD => Some(false),
            _ => None,
        },
        free_gb: disk.available_space() >> 30,
    })
}

/// Programs that hold at least `from_mb` of memory, the largest first. Helpers count towards the program that started
/// them; Windows itself, the virus scanner and the game are left out.
pub fn programs(from_mb: u64) -> Vec<Program> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    let Some(mut machine) = machine() else { return Vec::new() };
    let what = ProcessRefreshKind::nothing().with_memory().with_exe(UpdateKind::OnlyIfNotSet);
    machine.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let is_own = |process: &sysinfo::Process| {
        process.exe().is_none_or(|exe| {
            let exe = exe.to_string_lossy().to_lowercase();
            !exe.contains(':') || exe.starts_with(&windows) || exe.contains(r"\windows defender\")
        })
    };
    let mut sums = std::collections::BTreeMap::<String, u64>::new();
    for process in machine.processes().values().filter(|p| !is_own(p)) {
        let mut root = process;
        // A number may belong to a newer program by now: a parent is always older than its child
        for _ in 0..10 {
            match root.parent().and_then(|id| machine.process(id)) {
                Some(p) if !is_own(p) && p.start_time() <= root.start_time() => root = p,
                _ => break,
            }
        }
        *sums.entry(root.name().to_string_lossy().into_owned()).or_default() += process.memory();
    }
    let mut programs: Vec<Program> = sums
        .into_iter()
        .map(|(name, bytes)| Program { name, memory_mb: bytes >> 20 })
        .filter(|p| p.memory_mb >= from_mb && !p.name.eq_ignore_ascii_case("Borderlands4.exe"))
        .collect();
    programs.sort_by_key(|p| std::cmp::Reverse(p.memory_mb));
    programs
}

/// `32.0.16.2147` -> `621.47`: NVIDIA's own number is hidden in the last five digits.
#[cfg_attr(not(windows), allow(dead_code))]
fn driver_text(maker: Maker, version: i64) -> String {
    let part = |shift: u32| (version >> shift) & 0xffff;
    if maker == Maker::Nvidia {
        let digits = (part(16) % 10) * 10_000 + part(0);
        format!("{}.{:02}", digits / 100, digits % 100)
    } else {
        format!("{}.{}.{}.{}", part(48), part(32), part(16), part(0))
    }
}

/// `12-9-2026` -> `[2026, 12, 9]`
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_date(text: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = text.split(['-', '/']).map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let [month, day, year] = parts[..] else { return None };
    ((1..=12).contains(&month) && (1..=31).contains(&day) && year > 2000).then_some([year, month, day])
}

#[cfg(windows)]
mod platform {
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter,
        D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, KMTQAITYPE_WDDM_2_7_CAPS,
    };
    use windows::Win32::Foundation::LUID;
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG, DXGI_ADAPTER_FLAG_SOFTWARE,
        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIDevice, IDXGIFactory6,
    };
    use windows::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplaySettingsW,
    };
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
    use windows::core::Interface;
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    use super::{Chip, Maker, Screen, System, driver_text};

    pub fn chips() -> Vec<Chip> {
        let mut chips: Vec<Chip> = Vec::new();
        // SAFETY: plain COM calls; every object is owned by its wrapper and released with it.
        unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory6>() else { return chips };
            for i in 0.. {
                let Ok(adapter) = factory
                    .EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
                else {
                    break;
                };
                let Ok(about) = adapter.GetDesc1() else { continue };
                if DXGI_ADAPTER_FLAG(about.Flags as i32) & DXGI_ADAPTER_FLAG_SOFTWARE
                    == DXGI_ADAPTER_FLAG_SOFTWARE
                {
                    continue;
                }
                let maker = match about.VendorId {
                    0x10de => Maker::Nvidia,
                    0x1002 | 0x1022 => Maker::Amd,
                    0x8086 => Maker::Intel,
                    _ => Maker::Other,
                };
                let end = about.Description.iter().position(|c| *c == 0).unwrap_or(about.Description.len());
                let version = adapter.CheckInterfaceSupport(&IDXGIDevice::IID).ok();
                let name = String::from_utf16_lossy(&about.Description[..end]).trim().to_owned();
                chips.push(Chip {
                    maker,
                    memory_mb: (about.DedicatedVideoMemory >> 20) as u64,
                    driver: version.map(|v| driver_text(maker, v)),
                    driver_date: driver_date(&name),
                    scheduling: scheduling(about.AdapterLuid),
                    name,
                });
            }
        }
        // Virtual screens of streaming software are no graphics chips
        chips.retain(|c| c.maker != Maker::Other);
        chips.dedup_by(|a, b| a.name == b.name);
        chips
    }

    /// Asks the graphics kernel, because the registry only knows it when somebody has flipped the switch.
    fn scheduling(adapter: LUID) -> Option<bool> {
        // SAFETY: the structures say how large the answer buffer is; the adapter is closed again.
        unsafe {
            let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: adapter, ..Default::default() };
            D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
            let mut answer = 0u32;
            let mut question = D3DKMT_QUERYADAPTERINFO {
                hAdapter: open.hAdapter,
                Type: KMTQAITYPE_WDDM_2_7_CAPS,
                pPrivateDriverData: (&raw mut answer).cast(),
                PrivateDriverDataSize: size_of::<u32>() as u32,
            };
            let result = D3DKMTQueryAdapterInfo(&mut question);
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
            // Bit 0: the chip can do it, bit 1: it is on
            result.is_ok().then_some(answer & 0b10 != 0)
        }
    }

    fn driver_date(chip: &str) -> Option<[u32; 3]> {
        const DISPLAYS: &str =
            r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let class = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(DISPLAYS).ok()?;
        class.enum_keys().flatten().find_map(|name| {
            let key = class.open_subkey(name).ok()?;
            let text = |name: &str| key.get_value::<String, _>(name).ok();
            if text("DriverDesc")? != chip {
                return None;
            }
            super::parse_date(&text("DriverDate")?)
        })
    }

    pub fn screen() -> Option<Screen> {
        // SAFETY: the structure has its size set as the function demands.
        let mode = |number: ENUM_DISPLAY_SETTINGS_MODE| unsafe {
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            EnumDisplaySettingsW(None, number, &mut mode).as_bool().then_some(mode)
        };
        let now = mode(ENUM_CURRENT_SETTINGS)?;
        let best = (0..)
            .map_while(|i| mode(ENUM_DISPLAY_SETTINGS_MODE(i)))
            .filter(|m| (m.dmPelsWidth, m.dmPelsHeight) == (now.dmPelsWidth, now.dmPelsHeight))
            .map(|m| m.dmDisplayFrequency)
            .max();
        Some(Screen {
            width: now.dmPelsWidth,
            height: now.dmPelsHeight,
            hertz: now.dmDisplayFrequency,
            best_hertz: best.unwrap_or(0).max(now.dmDisplayFrequency),
        })
    }

    pub fn firmware_table() -> Vec<u8> {
        // SAFETY: the first call only asks for the size, the second one gets a buffer of exactly that size.
        let mut table = unsafe {
            let size = GetSystemFirmwareTable(RSMB, 0, None);
            let mut table = vec![0u8; size as usize];
            let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut table));
            table.truncate(got as usize);
            table
        };
        // Windows puts 8 bytes of its own in front
        if table.len() < 8 { Vec::new() } else { table.split_off(8) }
    }

    pub fn microcode() -> Option<u32> {
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            .ok()?;
        // Four bytes on newer builds of Windows, eight with the number at the end on older ones
        let bytes = key.get_raw_value("Update Revision").ok()?.bytes;
        let number = bytes.last_chunk::<4>().copied().map(u32::from_le_bytes);
        number.filter(|n| *n != 0)
    }

    pub fn system() -> System {
        let build = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|text| text.parse().ok());
        let mut power = SYSTEM_POWER_STATUS::default();
        // SAFETY: plain out-parameter.
        let known = unsafe { GetSystemPowerStatus(&mut power) }.is_ok();
        System {
            build: build.unwrap_or(0),
            battery: known && power.BatteryFlag & 128 == 0 && power.BatteryFlag != 255,
            on_battery: known && power.ACLineStatus == 0,
            power_saver: known && power.SystemStatusFlag == 1,
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Chip, Screen, System};

    pub fn chips() -> Vec<Chip> {
        Vec::new()
    }

    pub fn screen() -> Option<Screen> {
        None
    }

    pub fn firmware_table() -> Vec<u8> {
        Vec::new()
    }

    pub fn microcode() -> Option<u32> {
        None
    }

    pub fn system() -> System {
        System::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_driver_numbers_like_the_makers() {
        let version = |a: i64, b: i64, c: i64, d: i64| a << 48 | b << 32 | c << 16 | d;
        assert_eq!(driver_text(Maker::Nvidia, version(32, 0, 16, 2147)), "621.47");
        assert_eq!(driver_text(Maker::Nvidia, version(31, 0, 15, 3600)), "536.00");
        assert_eq!(driver_text(Maker::Amd, version(32, 0, 21001, 9024)), "32.0.21001.9024");
        assert_eq!(parse_date("2-19-2024"), Some([2024, 2, 19]));
        assert_eq!([parse_date("19-2-2024"), parse_date("2024"), parse_date("")], [None; 3]);
    }

    #[cfg(windows)]
    #[test]
    fn knows_this_pc() {
        let pc = Pc::read(std::env::current_dir().ok().as_deref());
        assert!(pc.processor.cores > 0 && pc.processor.threads >= pc.processor.cores, "{:?}", pc.processor);
        assert!(pc.memory.total_mb > 1024 && pc.memory.free_mb < pc.memory.total_mb, "{:?}", pc.memory);
        assert!(pc.system.build >= 10_000 && pc.drive.is_some());
        assert!(programs(1).windows(2).all(|p| p[0].memory_mb >= p[1].memory_mb));
    }
}
