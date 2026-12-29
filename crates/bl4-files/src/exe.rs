//! Which names exist in the game's program. A console variable, a launch option or a section that is not in there does
//! nothing, whatever a guide says.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use memchr::memmem;

use crate::reader::Reader;
use crate::{Result, bad, io};

/// The program's constants (`.rdata`), lower case.
pub struct ExeNames {
    data: Vec<u8>,
}

impl ExeNames {
    pub fn open(path: &Path) -> Result<Self> {
        const LIMIT: u32 = 256 << 20;
        let mut file = File::open(path).map_err(io(path))?;
        let mut head = vec![0; 4096];
        let got = file.read(&mut head).map_err(io(path))?;
        head.truncate(got);
        let (size, offset) = constants(&head).map_err(|reason| bad(path, reason))?;
        if size > LIMIT {
            return Err(bad(path, "has unreasonably large constants"));
        }
        file.seek(SeekFrom::Start(offset.into())).map_err(io(path))?;
        let mut data = vec![0; size as usize];
        file.read_exact(&mut data).map_err(io(path))?;
        data.make_ascii_lowercase();
        Ok(Self { data })
    }

    /// Looks for the complete name. Unreal keeps names as UTF-16, some parts as ASCII; both end with a zero. What stands
    /// in front is not checked: other text may touch it without a gap.
    pub fn contains(&self, name: &str) -> bool {
        let name = name.trim().to_ascii_lowercase();
        if name.len() < 3 || !name.is_ascii() {
            return false;
        }
        let wide: Vec<u8> = name.bytes().chain([0]).flat_map(|b| [b, 0]).collect();
        let narrow: Vec<u8> = name.bytes().chain([0]).collect();
        memmem::find(&self.data, &wide).is_some() || memmem::find(&self.data, &narrow).is_some()
    }
}

/// Size and place of the first `.rdata` section.
fn constants(head: &[u8]) -> std::result::Result<(u32, u32), String> {
    let start = Reader::at(head, 0x3c).u32()? as usize;
    let mut r = Reader::at(head, start);
    if r.take(4)? != b"PE\0\0" {
        return Err("is not a Windows program".into());
    }
    r.skip(2)?;
    let count = r.take(2)?;
    let count = u16::from_le_bytes([count[0], count[1]]);
    r.skip(12)?;
    let optional = r.take(2)?;
    let optional = usize::from(u16::from_le_bytes([optional[0], optional[1]]));
    r.skip(2 + optional)?;
    for _ in 0..count {
        let name = r.take(8)?;
        r.skip(8)?;
        let (size, offset) = (r.u32()?, r.u32()?);
        r.skip(16)?;
        if name == b".rdata\0\0" {
            return Ok((size, offset));
        }
    }
    Err("has no constants".into())
}

/// The smallest program with these constants, for tests here and in other crates.
#[cfg(any(test, feature = "testing"))]
pub fn build(constants: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 0x40];
    d[0x3c] = 0x40;
    d.extend(b"PE\0\0\x64\x86\x02\0");
    d.extend([0u8; 12]);
    d.extend([0, 0, 0, 0]); // no optional header
    for (name, size, at) in [(b".text\0\0\0", 0u32, 0u32), (b".rdata\0\0", constants.len() as u32, 512)] {
        d.extend(name);
        d.extend([0u8; 8]);
        d.extend(size.to_le_bytes());
        d.extend(at.to_le_bytes());
        d.extend([0u8; 16]);
    }
    d.resize(512, 0);
    d.extend(constants);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(constants: &[u8]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), build(constants)).unwrap();
        file
    }

    #[test]
    fn finds_whole_names_only() {
        let mut data = b"some ascii\0".to_vec();
        data.extend("r.Fog\0r.VolumetricFog.Grid\0".encode_utf16().flat_map(u16::to_le_bytes));
        let file = exe(&data);
        let names = ExeNames::open(file.path()).unwrap();
        assert!(
            names.contains("r.fog") && names.contains("R.VolumetricFog.Grid") && names.contains("some ASCII")
        );
        assert!(!names.contains("r.VolumetricFog"), "only the beginning of a longer name");
        assert!(!names.contains("r.Depth0fField") && !names.contains("") && !names.contains("ä.b"));
    }

    #[test]
    fn anything_else_is_an_error() {
        for bytes in [&b""[..], b"MZ", &[0u8; 4096]] {
            let file = tempfile::NamedTempFile::new().unwrap();
            std::fs::write(file.path(), bytes).unwrap();
            assert!(ExeNames::open(file.path()).is_err());
        }
    }
}
