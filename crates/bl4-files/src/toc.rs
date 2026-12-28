//! The table of contents of an IoStore container (`.utoc`): which chunks (cooked assets) it brings.

use std::path::Path;

use crate::reader::Reader;
use crate::{Result, bad, io};

const MAGIC: &[u8; 16] = b"-==--==--==--==-";
/// The largest `.utoc` of the game has 5 MB.
const LIMIT: u64 = 256 << 20;
/// Each container describes itself in a chunk of this type; it is no asset.
const HEADER_CHUNK: u8 = 6;

#[derive(Debug, Clone)]
pub struct Toc {
    pub version: u8,
    pub encrypted: bool,
    /// 12-byte chunk ids without the container's own header.
    pub chunks: Vec<[u8; 12]>,
}

impl Toc {
    pub fn open(path: &Path) -> Result<Self> {
        let len = std::fs::metadata(path).map_err(io(path))?.len();
        if len > LIMIT {
            return Err(bad(path, "is unreasonably large"));
        }
        let data = std::fs::read(path).map_err(io(path))?;
        Self::parse(&data).map_err(|reason| bad(path, reason))
    }

    fn parse(data: &[u8]) -> std::result::Result<Self, String> {
        let mut r = Reader::new(data);
        if r.take(16)? != MAGIC {
            return Err("is not an IoStore table of contents".into());
        }
        let version = r.u8()?;
        r.skip(3)?;
        let header = r.u32()? as usize;
        let count = r.u32()? as usize;
        let flags = *data.get(80).ok_or("ends early")?;
        let mut ids = Reader::at(data, header);
        if ids.left() / 12 < count {
            return Err("lists more chunks than it has room for".into());
        }
        let mut chunks = Vec::with_capacity(count);
        for _ in 0..count {
            let mut id = [0; 12];
            id.copy_from_slice(ids.take(12)?);
            if id[11] != HEADER_CHUNK {
                chunks.push(id);
            }
        }
        Ok(Self { version, encrypted: flags & 2 != 0, chunks })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(ids: &[[u8; 12]]) -> Vec<u8> {
        let mut d = MAGIC.to_vec();
        d.extend([8, 0, 0, 0]);
        d.extend(144u32.to_le_bytes());
        d.extend((ids.len() as u32).to_le_bytes());
        d.resize(144, 0);
        ids.iter().for_each(|id| d.extend(id));
        d
    }

    #[test]
    fn lists_chunks_without_the_header_chunk() {
        let asset = [1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 1];
        let toc = Toc::parse(&build(&[asset, [9, 9, 9, 9, 9, 9, 9, 9, 0, 0, 0, HEADER_CHUNK]])).unwrap();
        assert_eq!((toc.version, toc.encrypted), (8, false));
        assert_eq!(toc.chunks, [asset]);
    }

    #[test]
    fn a_damaged_table_is_an_error() {
        let good = build(&[[1; 12]]);
        assert!((0..good.len()).all(|cut| Toc::parse(&good[..cut]).is_err()));
        let mut lies = good;
        lies[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Toc::parse(&lies).is_err());
    }
}
