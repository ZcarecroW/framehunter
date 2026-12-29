//! The table of contents of an IoStore container (`.utoc`): which chunks (cooked assets) it brings, and where they lie.

use std::ops::Range;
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

fn read(path: &Path) -> Result<Vec<u8>> {
    let len = std::fs::metadata(path).map_err(io(path))?.len();
    if len > LIMIT {
        return Err(bad(path, "is unreasonably large"));
    }
    std::fs::read(path).map_err(io(path))
}

impl Toc {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&read(path)?).map_err(|reason| bad(path, reason))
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

/// Where the chunks of a container lie in its `.ucas`. The data is cut into blocks of equal size, and each of them is
/// packed on its own; a chunk always starts with a new block.
pub(crate) struct Layout {
    /// All chunk ids, the container's own header included.
    pub ids: Vec<[u8; 12]>,
    /// For each chunk: its blocks.
    pub parts: Vec<Range<usize>>,
    /// For each block: its place in the `.ucas`.
    pub blocks: Vec<Range<u64>>,
}

impl Layout {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&read(path)?).map_err(|reason| bad(path, reason))
    }

    fn parse(data: &[u8]) -> std::result::Result<Self, String> {
        let mut r = Reader::new(data);
        if r.take(16)? != MAGIC {
            return Err("is not an IoStore table of contents".into());
        }
        let version = r.u8()?;
        r.skip(3)?;
        let mut number = || r.u32().map(|n| n as usize);
        let (header, count, block_count, block_entry) = (number()?, number()?, number()?, number()?);
        let (_methods, _name, block_size, _folders, partitions) =
            (number()?, number()?, number()?, number()?, number()?);
        // Only what the game really uses. Anything else could be read wrongly, and what is read here may be deleted.
        if version != 8 || partitions != 1 || block_entry != 12 || !block_size.is_power_of_two() {
            return Err(format!("has an unknown layout (version {version}, {partitions} parts)"));
        }
        let flags = *data.get(80).ok_or("ends early")?;
        if flags & 2 != 0 {
            return Err("is encrypted".into());
        }
        let seeds = Reader::at(data, 84).u32()? as usize;
        let without_hash = Reader::at(data, 96).u32()? as usize;

        let big = |bytes: &[u8]| bytes.iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
        let little = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |n, b| n << 8 | u64::from(*b));
        let mut r = Reader::at(data, header);
        if r.left() / 22 < count || r.left() / 12 < block_count {
            return Err("lists more than it has room for".into());
        }
        let mut ids = Vec::with_capacity(count);
        for _ in 0..count {
            let mut id = [0; 12];
            id.copy_from_slice(r.take(12)?);
            ids.push(id);
        }
        let mut parts = Vec::with_capacity(count);
        for _ in 0..count {
            let raw = r.take(10)?;
            let (offset, length) = (big(&raw[..5]), big(&raw[5..]));
            if offset % block_size as u64 != 0 {
                return Err("has a chunk in the middle of a block".into());
            }
            let first = (offset / block_size as u64) as usize;
            let end = (offset + length).div_ceil(block_size as u64) as usize;
            if end > block_count {
                return Err("has a chunk behind its last block".into());
            }
            parts.push(first..end);
        }
        r.skip(4 * (seeds + without_hash))?;
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let raw = r.take(12)?;
            let (offset, size) = (little(&raw[..5]), little(&raw[5..8]));
            blocks.push(offset..offset + size);
        }
        Ok(Self { ids, parts, blocks })
    }
}

/// A container like the game's own, without compression: `(utoc, ucas)`.
#[cfg(any(test, feature = "testing"))]
pub fn build(chunks: &[([u8; 12], &[u8])]) -> (Vec<u8>, Vec<u8>) {
    const BLOCK: usize = 64 * 1024;
    let (mut spans, mut blocks, mut cas) = (Vec::<u8>::new(), Vec::<u8>::new(), Vec::<u8>::new());
    let mut count = 0u32;
    for (_, data) in chunks {
        spans.extend(&(u64::from(count) * BLOCK as u64).to_be_bytes()[3..]);
        spans.extend(&(data.len() as u64).to_be_bytes()[3..]);
        for block in data.chunks(BLOCK) {
            blocks.extend(&(cas.len() as u64).to_le_bytes()[..5]);
            blocks.extend(&(block.len() as u32).to_le_bytes()[..3]);
            blocks.extend(&(block.len() as u32).to_le_bytes()[..3]);
            blocks.push(0);
            cas.extend(block);
            cas.resize(cas.len().next_multiple_of(16), 0);
            count += 1;
        }
    }
    let mut toc = MAGIC.to_vec();
    toc.extend([8, 0, 0, 0]);
    for number in [144, chunks.len() as u32, count, 12, 0, 0, BLOCK as u32, 0, 1] {
        toc.extend(number.to_le_bytes());
    }
    toc.resize(144, 0);
    chunks.iter().for_each(|(id, _)| toc.extend(id));
    toc.extend(spans);
    toc.extend(blocks);
    (toc, cas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_chunks_without_the_header_chunk() {
        let asset = [1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 1];
        let header = [9, 9, 9, 9, 9, 9, 9, 9, 0, 0, 0, HEADER_CHUNK];
        let toc = Toc::parse(&build(&[(asset, b"asset"), (header, b"header")]).0).unwrap();
        assert_eq!((toc.version, toc.encrypted), (8, false));
        assert_eq!(toc.chunks, [asset]);
    }

    #[test]
    fn a_damaged_table_is_an_error() {
        let good = build(&[([1; 12], b"data")]).0;
        assert!((0..144 + 12).all(|cut| Toc::parse(&good[..cut]).is_err()));
        assert!((0..good.len()).all(|cut| Layout::parse(&good[..cut]).is_err()));
        let mut lies = good;
        lies[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Toc::parse(&lies).is_err() && Layout::parse(&lies).is_err());
    }

    #[test]
    fn finds_the_bytes_of_each_chunk() {
        let (long, short) = (vec![1; 150_000], [2; 100]);
        let (toc, cas) = build(&[([1; 12], &long), ([2; 12], &short)]);
        let layout = Layout::parse(&toc).unwrap();
        let read = |i: usize| -> Vec<u8> {
            layout.blocks[layout.parts[i].clone()]
                .iter()
                .flat_map(|b| cas[b.start as usize..b.end as usize].to_vec())
                .collect()
        };
        assert_eq!((layout.ids.len(), layout.blocks.len()), (2, 4));
        assert_eq!((read(0), read(1)), (long, short.to_vec()));
    }

    #[test]
    fn a_layout_nobody_has_checked_is_refused() {
        let good = build(&[([1; 12], b"data")]).0;
        // Version, encryption, two partitions, a chunk that starts inside of a block
        for (at, value) in [(16, 9), (80, 2), (52, 2), (144 + 12 + 4, 1)] {
            let mut other = good.clone();
            other[at] = value;
            assert!(Layout::parse(&other).is_err(), "{at}");
        }
        assert!(Layout::parse(&good).is_ok());
    }
}
