//! What the mainboard tells about itself (SMBIOS table): memory sticks, board, BIOS date.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Firmware.ts")]
pub struct Firmware {
    pub board: Option<String>,
    /// As the board writes it, mostly month/day/year.
    pub bios_date: Option<String>,
    pub sticks: u32,
    /// Speed the memory runs at, in MT/s.
    pub memory_speed: Option<u32>,
    /// Speed it is made for, as far as the stick or its name tells.
    pub memory_rated: Option<u32>,
}

/// Usual speeds of memory kits. Sticks without their profile often report only the slow standard speed; the name on
/// them tells the truth (`F4-3600C16`).
const SPEEDS: [u32; 28] = [
    2400, 2666, 2800, 2933, 3000, 3200, 3333, 3400, 3466, 3600, 3733, 3800, 4000, 4133, 4266, 4400, 4800,
    5200, 5600, 6000, 6200, 6400, 6600, 6800, 7200, 7600, 8000, 8400,
];

struct Entry<'a> {
    kind: u8,
    data: &'a [u8],
    strings: Vec<String>,
}

impl Entry<'_> {
    fn number(&self, at: usize) -> Option<u32> {
        let bytes = self.data.get(at..at + 2)?;
        Some(u32::from(u16::from_le_bytes([bytes[0], bytes[1]]))).filter(|n| (1..0xffff).contains(n))
    }

    fn text(&self, at: usize) -> Option<String> {
        let index = usize::from(*self.data.get(at)?).checked_sub(1)?;
        self.strings.get(index).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
    }
}

/// `table`: the bytes behind the header Windows puts in front.
pub fn read(table: &[u8]) -> Firmware {
    let mut firmware = Firmware::default();
    let mut slowest: Option<u32> = None;
    for entry in entries(table) {
        match entry.kind {
            0 => firmware.bios_date = entry.text(0x08),
            2 if firmware.board.is_none() => {
                let parts: Vec<String> = [entry.text(0x04), entry.text(0x05)].into_iter().flatten().collect();
                firmware.board = (!parts.is_empty()).then(|| parts.join(" "));
            }
            // Size 0 = an empty slot
            17 if entry.number(0x0c).is_some() || entry.data.get(0x0c..0x0e) == Some(&[0xff, 0x7f]) => {
                firmware.sticks += 1;
                let runs = entry.number(0x20).or_else(|| entry.number(0x15));
                slowest = match (slowest, runs) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                let name = entry.text(0x1a).unwrap_or_default();
                let named = SPEEDS.iter().rev().find(|speed| name.contains(&speed.to_string())).copied();
                firmware.memory_rated = firmware.memory_rated.max(named.max(entry.number(0x15)));
            }
            _ => {}
        }
    }
    firmware.memory_speed = slowest;
    firmware
}

fn entries(table: &[u8]) -> Vec<Entry<'_>> {
    let mut found = Vec::new();
    let mut rest = table;
    while let [kind, length, ..] = *rest {
        let length = usize::from(length);
        // 127 closes the table
        if length < 4 || kind == 127 || rest.len() < length {
            break;
        }
        let (data, tail) = rest.split_at(length);
        // Texts end with a zero each, the list with another one
        let Some(end) = tail.windows(2).position(|w| w == [0, 0]) else { break };
        let strings =
            tail[..end].split(|b| *b == 0).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
        found.push(Entry { kind, data, strings });
        rest = &tail[end + 2..];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: u8, length: u8, set: &[(usize, &[u8])], strings: &[&str]) -> Vec<u8> {
        let mut data = vec![0u8; usize::from(length)];
        data[0] = kind;
        data[1] = length;
        for (at, bytes) in set {
            data[*at..*at + bytes.len()].copy_from_slice(bytes);
        }
        for s in strings {
            data.extend(s.as_bytes());
            data.push(0);
        }
        if strings.is_empty() {
            data.push(0);
        }
        data.push(0);
        data
    }

    fn stick(size: u16, speed: u16, runs: u16, name: &str) -> Vec<u8> {
        let set: [(usize, &[u8]); 4] = [
            (0x0c, &size.to_le_bytes()),
            (0x15, &speed.to_le_bytes()),
            (0x20, &runs.to_le_bytes()),
            (0x1a, &[1]),
        ];
        entry(17, 0x28, &set, &[name])
    }

    #[test]
    fn finds_memory_that_runs_too_slowly() {
        let table = [
            entry(0, 0x18, &[(0x08, &[2])], &["Vendor", "09/18/2024"]),
            entry(2, 0x0f, &[(0x04, &[1]), (0x05, &[2])], &["ASUS", " ROG STRIX "]),
            stick(16384, 2133, 2133, "F4-3600C16-16GTZR"),
            stick(0, 0, 0, "empty"),
            stick(16384, 2133, 2133, "F4-3600C16-16GTZR"),
            entry(127, 4, &[], &[]),
        ]
        .concat();
        assert_eq!(
            read(&table),
            Firmware {
                board: Some("ASUS ROG STRIX".into()),
                bios_date: Some("09/18/2024".into()),
                sticks: 2,
                memory_speed: Some(2133),
                memory_rated: Some(3600),
            }
        );
    }

    #[test]
    fn a_damaged_table_is_no_problem() {
        for bytes in [&b""[..], &[17], &[17, 200, 1], &[17, 2, 0, 0], &[0xff; 64], &[2, 4, 0, 0, b'x']] {
            assert_eq!(read(bytes).sticks, 0);
        }
        assert_eq!(read(&entry(17, 0x0e, &[(0x0c, &[1, 0])], &[])).memory_speed, None, "old, short entry");
    }
}
