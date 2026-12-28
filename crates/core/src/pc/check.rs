//! What on this PC holds Borderlands 4 back. Every rule names where it comes from; nothing here changes anything.

use serde::Serialize;
use ts_rs::TS;

use super::{Maker, Pc, Program};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Finding.ts")]
pub struct Finding {
    pub level: FindingLevel,
    pub check: Check,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "FindingLevel.ts")]
pub enum FindingLevel {
    Problem,
    Hint,
    Good,
}

/// One check with the numbers its text needs.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, export_to = "Check.ts")]
pub enum Check {
    /// The screen runs slower than it can.
    ScreenRate {
        now: u32,
        best: u32,
    },
    /// Older than the version the game itself asks for.
    Driver {
        version: String,
        needed: String,
        months: Option<u32>,
    },
    ChipMemory {
        gb: u32,
    },
    Cores {
        cores: u32,
        name: String,
    },
    MemorySize {
        gb: u32,
    },
    /// Free memory right now, with the programs that hold the most.
    MemoryFree {
        free_gb: u32,
        programs: Vec<Program>,
    },
    MemorySpeed {
        now: u32,
        rated: u32,
    },
    /// A single stick halves the speed of the memory.
    MemorySticks {
        sticks: u32,
    },
    /// Room for everything programs reserve: memory plus page file.
    Reserve {
        gb: u32,
        page_file_gb: u32,
    },
    Drive {
        name: String,
        ssd: Option<bool>,
        free_gb: u32,
    },
    Scheduling {
        on: bool,
    },
    Power {
        battery: bool,
    },
    /// Intel 13th/14th generation with a BIOS from before the correction.
    IntelBios {
        board: Option<String>,
        date: Option<String>,
    },
}

/// `DriverDenyList` in the game's own BaseHardware.ini.
const NVIDIA: (u32, u32) = (536, 0);
const AMD_DATE: [u32; 3] = [2024, 2, 19];
const INTEL: (u32, u32) = (101, 5333);
/// Intel's first complete correction for the processors that damage themselves.
const RAPTOR_LAKE_FIX: u32 = 0x12b;
/// The game reserves 25 to 27 GB, Windows and other programs come on top.
const RESERVE_GB: u32 = 40;
/// What the game itself holds while playing, with some air.
const FREE_GB: u32 = 12;

/// `today`: year, month, day.
pub fn check(pc: &Pc, programs: &[Program], today: [u32; 3]) -> Vec<Finding> {
    use FindingLevel::{Good, Hint, Problem};
    let mut findings = Vec::new();
    let mut add = |level, check| findings.push(Finding { level, check });
    let gb = |mb: u64| (mb as f64 / 1024.0).round() as u32;

    if let Some(screen) = pc.screen {
        // 59 and 60 are the same rate, rounded differently
        let slow = screen.hertz + 1 < screen.best_hertz;
        let check = Check::ScreenRate { now: screen.hertz, best: screen.best_hertz };
        add(if slow { Problem } else { Good }, check);
    }
    if let Some(chip) = pc.main_chip() {
        if let Some(version) = &chip.driver {
            let (old, needed) = match chip.maker {
                Maker::Nvidia => (number(version, 0) < Some(NVIDIA), format!("{}.{:02}", NVIDIA.0, NVIDIA.1)),
                Maker::Amd => (chip.driver_date.is_some_and(|date| date < AMD_DATE), "24.3.1".into()),
                Maker::Intel => (number(version, 2) < Some(INTEL), format!("{}.{}", INTEL.0, INTEL.1)),
                Maker::Other => (false, String::new()),
            };
            let months = chip.driver_date.map(|date| months(date, today));
            let level = match months {
                _ if old => Problem,
                Some(n) if n >= 9 => Hint,
                _ => Good,
            };
            add(level, Check::Driver { version: version.clone(), needed, months });
        }
        if chip.memory_mb > 0 {
            let size = gb(chip.memory_mb);
            add(if size < 8 { Problem } else { Good }, Check::ChipMemory { gb: size });
        }
        if chip.maker == Maker::Nvidia
            && let Some(on) = chip.scheduling
        {
            add(if on { Good } else { Hint }, Check::Scheduling { on });
        }
    }
    if pc.processor.cores > 0 {
        let check = Check::Cores { cores: pc.processor.cores, name: pc.processor.name.clone() };
        add(if pc.processor.cores < 8 { Problem } else { Good }, check);
    }
    if pc.memory.total_mb > 0 {
        let size = gb(pc.memory.total_mb);
        let level = match size {
            0..=15 => Problem,
            16..=31 => Hint,
            _ => Good,
        };
        add(level, Check::MemorySize { gb: size });
        let free_gb = gb(pc.memory.free_mb);
        let programs = programs.iter().take(5).cloned().collect();
        add(if free_gb < FREE_GB { Hint } else { Good }, Check::MemoryFree { free_gb, programs });
        let page_file_gb = gb(pc.memory.page_file_mb);
        let reserve = size + page_file_gb;
        let level = match (page_file_gb, reserve) {
            (0, 0..64) => Problem,
            (_, 0..RESERVE_GB) => Hint,
            _ => Good,
        };
        add(level, Check::Reserve { gb: reserve, page_file_gb });
    }
    if let (Some(now), Some(rated)) = (pc.firmware.memory_speed, pc.firmware.memory_rated) {
        // Boards round differently: 2933 and 2934 are the same speed
        let slow = now + 50 < rated;
        add(if slow { Problem } else { Good }, Check::MemorySpeed { now, rated });
    }
    // Laptops with soldered memory report whatever they like
    if pc.firmware.sticks > 0 && !pc.system.battery {
        let level = if pc.firmware.sticks == 1 { Hint } else { Good };
        add(level, Check::MemorySticks { sticks: pc.firmware.sticks });
    }
    if let Some(drive) = &pc.drive {
        let free_gb = u32::try_from(drive.free_gb).unwrap_or(u32::MAX);
        let level = match drive.ssd {
            Some(false) => Problem,
            _ if free_gb < 20 => Hint,
            _ => Good,
        };
        add(level, Check::Drive { name: drive.name.clone(), ssd: drive.ssd, free_gb });
    }
    if pc.system.battery || pc.system.power_saver {
        let slow = pc.system.on_battery || pc.system.power_saver;
        add(if slow { Problem } else { Good }, Check::Power { battery: pc.system.on_battery });
    }
    if is_raptor_lake(&pc.processor.name)
        && let Some(microcode) = pc.processor.microcode
    {
        let check =
            Check::IntelBios { board: pc.firmware.board.clone(), date: pc.firmware.bios_date.clone() };
        add(if microcode < RAPTOR_LAKE_FIX { Problem } else { Good }, check);
    }
    findings.sort_by_key(|f| f.level);
    findings
}

/// Two parts of a version: `621.47` from 0, `32.0.101.5333` from 2.
fn number(version: &str, from: usize) -> Option<(u32, u32)> {
    let mut parts = version.split('.').skip(from).map(|p| p.parse().ok());
    Some((parts.next()??, parts.next()??))
}

fn months(from: [u32; 3], to: [u32; 3]) -> u32 {
    (to[0] * 12 + to[1]).saturating_sub(from[0] * 12 + from[1])
}

/// Desktop processors from i5-13600K upwards of both generations; `i9-14900HX` in laptops is another chip.
fn is_raptor_lake(name: &str) -> bool {
    let Some(model) = name.split_whitespace().find_map(|word| {
        let (series, model) = word.split_once('-')?;
        (matches!(series, "i5" | "i7" | "i9")).then_some(model)
    }) else {
        return false;
    };
    let digits: String = model.chars().take_while(char::is_ascii_digit).collect();
    let letters = &model[digits.len()..];
    let desktop = !["H", "U", "P"].iter().any(|l| letters.starts_with(l));
    digits.len() == 5
        && desktop
        && ["13", "14"].iter().any(|g| digits.starts_with(g))
        && &digits[2..] >= "600"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::{Chip, Drive, Firmware, Memory, Processor, Screen, System};

    const TODAY: [u32; 3] = [2026, 12, 29];

    fn good() -> Pc {
        Pc {
            chips: vec![Chip {
                name: "NVIDIA GeForce RTX 5070".into(),
                maker: Maker::Nvidia,
                memory_mb: 12_227,
                driver: Some("621.47".into()),
                driver_date: Some([2026, 12, 1]),
                scheduling: Some(true),
            }],
            processor: Processor {
                name: "AMD Ryzen 7 9800X3D 8-Core Processor".into(),
                cores: 8,
                threads: 16,
                microcode: Some(1),
            },
            memory: Memory { total_mb: 32_600, free_mb: 24_000, page_file_mb: 16_000 },
            screen: Some(Screen { width: 2560, height: 1440, hertz: 144, best_hertz: 144 }),
            firmware: Firmware {
                sticks: 2,
                memory_speed: Some(6000),
                memory_rated: Some(6000),
                ..Firmware::default()
            },
            system: System { build: 26_300, ..System::default() },
            drive: Some(Drive { name: "C:\\".into(), ssd: Some(true), free_gb: 300 }),
        }
    }

    fn bad(change: impl Fn(&mut Pc)) -> Vec<(FindingLevel, Check)> {
        let mut pc = good();
        change(&mut pc);
        let findings = check(&pc, &[], TODAY);
        findings.into_iter().filter(|f| f.level != FindingLevel::Good).map(|f| (f.level, f.check)).collect()
    }

    #[test]
    fn a_good_pc_has_nothing_to_complain_about() {
        assert_eq!(bad(|_| ()), []);
        assert!(check(&good(), &[], TODAY).len() >= 10);
        assert_eq!(check(&Pc::default(), &[], TODAY), [], "what is unknown is not judged");
    }

    #[test]
    fn finds_every_brake() {
        use FindingLevel::{Hint, Problem};
        let only = |change: &dyn Fn(&mut Pc)| {
            let mut found = bad(change);
            assert_eq!(found.len(), 1, "{found:?}");
            found.remove(0)
        };
        assert_eq!(
            only(&|pc| pc.screen.as_mut().unwrap().hertz = 60),
            (Problem, Check::ScreenRate { now: 60, best: 144 })
        );
        assert!(bad(|pc| pc.screen.as_mut().unwrap().hertz = 143).is_empty());
        let driver = |maker, version: &'static str, date| {
            bad(move |pc: &mut Pc| {
                pc.chips[0].maker = maker;
                pc.chips[0].driver = Some(version.into());
                pc.chips[0].driver_date = Some(date);
            })
        };
        let new = [2026, 11, 1];
        assert_eq!(driver(Maker::Nvidia, "535.98", new)[0].0, Problem);
        assert!(driver(Maker::Nvidia, "536.00", new).is_empty());
        assert_eq!(driver(Maker::Nvidia, "560.10", [2025, 1, 1])[0].0, Hint);
        assert_eq!(driver(Maker::Amd, "31.0.24002.92", [2024, 2, 18])[0].0, Problem);
        assert!(driver(Maker::Amd, "32.0.21001.9024", new).is_empty());
        assert_eq!(driver(Maker::Intel, "31.0.101.5332", new)[0].0, Problem);
        assert!(driver(Maker::Intel, "32.0.101.6734", new).is_empty());
        assert_eq!(only(&|pc| pc.chips[0].memory_mb = 6144), (Problem, Check::ChipMemory { gb: 6 }));
        assert!(bad(|pc| pc.chips[0].memory_mb = 8018).is_empty(), "a card with 8 GB reports a little less");
        assert_eq!(only(&|pc| pc.processor.cores = 4).0, Problem);
        assert_eq!(only(&|pc| pc.memory.free_mb = 6000).0, Hint);
        assert_eq!(only(&|pc| pc.memory.page_file_mb = 0).0, Problem);
        assert_eq!(
            only(&|pc| pc.firmware.memory_speed = Some(4800)),
            (Problem, Check::MemorySpeed { now: 4800, rated: 6000 })
        );
        assert_eq!(only(&|pc| pc.firmware.sticks = 1).0, Hint);
        assert_eq!(only(&|pc| pc.drive.as_mut().unwrap().ssd = Some(false)).0, Problem);
        assert_eq!(only(&|pc| pc.drive.as_mut().unwrap().free_gb = 5).0, Hint);
        assert_eq!(only(&|pc| pc.chips[0].scheduling = Some(false)).0, Hint);
        assert_eq!(only(&|pc| pc.system.power_saver = true).0, Problem);
    }

    #[test]
    fn warns_only_about_the_affected_intel_processors() {
        for (name, affected) in [
            ("Intel(R) Core(TM) i9-14900K", true),
            ("13th Gen Intel(R) Core(TM) i7-13700KF", true),
            ("13th Gen Intel(R) Core(TM) i5-13400F", false),
            ("Intel(R) Core(TM) i9-14900HX", false),
            ("12th Gen Intel(R) Core(TM) i9-12900K", false),
            ("Intel(R) Core(TM) i7-7700 CPU @ 3.60GHz", false),
            ("Intel(R) Core(TM) Ultra 9 285K", false),
            ("AMD Ryzen 7 9800X3D 8-Core Processor", false),
            ("", false),
        ] {
            assert_eq!(is_raptor_lake(name), affected, "{name}");
        }
        let with = |microcode| {
            bad(move |pc: &mut Pc| {
                pc.processor.name = "Intel(R) Core(TM) i9-14900K".into();
                pc.processor.microcode = Some(microcode);
            })
        };
        assert_eq!(with(0x11d)[0].0, FindingLevel::Problem);
        assert!(with(0x12b).is_empty() && with(0x133).is_empty());
    }
}
