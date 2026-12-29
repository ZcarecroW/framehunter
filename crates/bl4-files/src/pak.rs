//! Unreal's `.pak` archives. The game uses version 11; mods come in every version since 3, and Unreal still loads them.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::reader::Reader;
use crate::{Result, bad, io};

const MAGIC: u32 = 0x5A6F_12E1;
/// Larger indexes than this are not read: the game's biggest one has 40 MB.
const INDEX_LIMIT: u64 = 256 << 20;
/// `(version, footer size)`: the footer grew with the format. Version 8 exists with four and with five method names.
const FOOTERS: [(u32, u64); 11] = [
    (11, 221),
    (10, 221),
    (9, 222),
    (8, 221),
    (8, 189),
    (7, 61),
    (6, 45),
    (5, 45),
    (4, 45),
    (3, 44),
    (2, 44),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Path as the game sees it, e.g. `OakGame/Config/DefaultEngine.ini`.
    pub path: String,
    pub size: u64,
    offset: u64,
    packed: u64,
    method: u32,
    encrypted: bool,
    block_size: u32,
    blocks: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct Pak {
    pub file: PathBuf,
    pub version: u32,
    pub mount: String,
    pub entries: Vec<Entry>,
    /// The names in the archive are encrypted: it cannot be listed.
    pub encrypted: bool,
    methods: Vec<String>,
}

impl Entry {
    /// Its place in the pak, with the copy of its record in front of the data.
    pub(crate) fn place(&self) -> std::ops::Range<u64> {
        self.offset..self.offset.saturating_add(self.header()).saturating_add(self.packed)
    }

    fn header(&self) -> u64 {
        53 + if self.method == 0 { 0 } else { 4 + 16 * self.blocks.len() as u64 }
    }
}

struct Footer {
    version: u32,
    index_offset: u64,
    index_size: u64,
    encrypted: bool,
    methods: Vec<String>,
    four_names: bool,
}

impl Pak {
    /// Lists every file.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, |_| true)
    }

    /// Lists only the files whose path passes `keep` - the game's audio paks hold a million names.
    pub fn open_with(path: &Path, keep: impl Fn(&str) -> bool) -> Result<Self> {
        let mut file = File::open(path).map_err(io(path))?;
        let len = file.seek(SeekFrom::End(0)).map_err(io(path))?;
        let footer = read_footer(&mut file, path, len)?;
        let mut pak = Pak {
            file: path.to_path_buf(),
            version: footer.version,
            mount: String::new(),
            entries: Vec::new(),
            encrypted: footer.encrypted,
            methods: footer.methods,
        };
        if footer.encrypted {
            return Ok(pak);
        }
        let index = read_part(&mut file, path, len, footer.index_offset, footer.index_size)?;
        let listed = if footer.version >= 10 {
            let mut r = Reader::new(&index);
            read_index_v10(&mut r, &keep, |offset, size| read_part(&mut file, path, len, offset, size))
        } else {
            read_index_old(&index, footer.version, footer.four_names, &keep)
        };
        let (mount, entries) = listed.map_err(|reason| bad(path, format!("index: {reason}")))?;
        pak.mount = mount;
        pak.entries = entries;
        Ok(pak)
    }

    /// Unpacks one file of the **game**. Not meant for mod paks: the decompressor is not hardened against hostile data.
    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>> {
        const FILE_LIMIT: u64 = 512 << 20;
        let path = &self.file;
        if entry.encrypted {
            return Err(bad(path, format!("{} is encrypted", entry.path)));
        }
        if entry.size > FILE_LIMIT || entry.packed > FILE_LIMIT {
            return Err(bad(path, format!("{} is too large", entry.path)));
        }
        let method = match entry.method {
            0 => "",
            n => self.methods.get(n as usize - 1).map_or("unknown", String::as_str),
        };
        let mut file = File::open(path).map_err(io(path))?;
        let len = file.seek(SeekFrom::End(0)).map_err(io(path))?;
        // Every file starts with a copy of its own record
        let start = entry.offset.saturating_add(entry.header());
        let packed = read_part(&mut file, path, len, start, entry.packed)?;
        if method.is_empty() {
            return Ok(packed);
        }
        if !method.eq_ignore_ascii_case("oodle") {
            return Err(bad(path, format!("{} uses {method}", entry.path)));
        }
        unpack_oodle(&packed, entry).map_err(|reason| bad(path, format!("{}: {reason}", entry.path)))
    }
}

fn unpack_oodle(packed: &[u8], entry: &Entry) -> std::result::Result<Vec<u8>, String> {
    let mut extractor = oozextract::Extractor::new();
    let mut out = vec![0u8; entry.size as usize];
    let mut source = Reader::new(packed);
    let mut done = 0usize;
    for block in &entry.blocks {
        let input = source.take(*block as usize)?;
        let size = if entry.blocks.len() == 1 { out.len() } else { entry.block_size as usize };
        let end = done.saturating_add(size).min(out.len());
        let target = &mut out[done..end];
        if input.len() == target.len() {
            target.copy_from_slice(input);
        } else {
            extractor.read_from_slice(input, target).map_err(|e| format!("cannot be unpacked ({e:?})"))?;
        }
        done = end;
    }
    if done == out.len() { Ok(out) } else { Err(format!("only {done} of {} bytes", out.len())) }
}

fn read_part(file: &mut File, path: &Path, len: u64, offset: u64, size: u64) -> Result<Vec<u8>> {
    if size > INDEX_LIMIT.max(512 << 20) || offset.checked_add(size).is_none_or(|end| end > len) {
        return Err(bad(path, "points outside of itself"));
    }
    file.seek(SeekFrom::Start(offset)).map_err(io(path))?;
    let mut data = vec![0; size as usize];
    file.read_exact(&mut data).map_err(io(path))?;
    Ok(data)
}

fn read_footer(file: &mut File, path: &Path, len: u64) -> Result<Footer> {
    for (version, size) in FOOTERS {
        if len < size {
            continue;
        }
        let raw = read_part(file, path, len, len - size, size)?;
        let mut r = Reader::new(&raw);
        let parsed = (|| -> std::result::Result<Option<Footer>, String> {
            if version >= 7 {
                r.skip(16)?;
            }
            let encrypted = version >= 4 && r.u8()? != 0;
            if r.u32()? != MAGIC || r.u32()? != version {
                return Ok(None);
            }
            let index_offset = r.u64()?;
            let index_size = r.u64()?;
            r.skip(20)?;
            if version == 9 {
                r.skip(1)?;
            }
            let mut methods = Vec::new();
            while r.left() >= 32 {
                let name = r.take(32)?;
                let end = name.iter().position(|b| *b == 0).unwrap_or(32);
                methods.push(String::from_utf8_lossy(&name[..end]).into_owned());
            }
            Ok(Some(Footer {
                version,
                index_offset,
                index_size,
                encrypted,
                methods,
                four_names: size == 189,
            }))
        })();
        if let Ok(Some(footer)) = parsed {
            if footer.index_size > INDEX_LIMIT {
                return Err(bad(path, "the index is unreasonably large"));
            }
            return Ok(footer);
        }
    }
    Err(bad(path, "is not an Unreal pak file"))
}

type Listing = std::result::Result<(String, Vec<Entry>), String>;

fn read_index_v10(
    r: &mut Reader,
    keep: &impl Fn(&str) -> bool,
    mut part: impl FnMut(u64, u64) -> Result<Vec<u8>>,
) -> Listing {
    let mount = clean_mount(&r.fstring()?);
    r.skip(4 + 8)?; // number of files, seed of the hash index
    if r.u32()? != 0 {
        r.skip(8 + 8 + 20)?; // hash index: not needed
    }
    if r.u32()? == 0 {
        return Err("has no list of names".into());
    }
    let (offset, size) = (r.u64()?, r.u64()?);
    r.skip(20)?;
    let encoded_size = r.u32()? as usize;
    let encoded = r.take(encoded_size)?;
    let plain_count = r.u32()? as usize;
    let mut plain = Vec::new();
    for _ in 0..plain_count {
        plain.push(read_record(r, 11, false)?);
    }
    if size > INDEX_LIMIT {
        return Err("the list of names is unreasonably large".into());
    }
    let names = part(offset, size).map_err(|e| e.to_string())?;
    let mut n = Reader::new(&names);
    let mut entries = Vec::new();
    for _ in 0..n.u32()? {
        let folder = n.fstring()?;
        let folder = folder.trim_start_matches('/');
        for _ in 0..n.u32()? {
            let name = n.fstring()?;
            let place = n.i32()?;
            if place == i32::MIN {
                continue; // deleted
            }
            let path = join(&mount, folder, &name);
            if !keep(&path) {
                continue;
            }
            let record = if place >= 0 {
                read_encoded(&mut Reader::at(encoded, place as usize))?
            } else {
                let i = -(i64::from(place) + 1);
                plain.get(i as usize).cloned().ok_or("a name without a file")?
            };
            entries.push(Entry { path, ..record });
        }
    }
    Ok((mount, entries))
}

fn read_index_old(index: &[u8], version: u32, four_names: bool, keep: &impl Fn(&str) -> bool) -> Listing {
    let mut r = Reader::new(index);
    let mount = clean_mount(&r.fstring()?);
    let count = r.u32()?;
    let mut entries = Vec::new();
    for _ in 0..count {
        let name = r.fstring()?;
        let record = read_record(&mut r, version, four_names)?;
        let path = join(&mount, "", &name);
        if keep(&path) {
            entries.push(Entry { path, ..record });
        }
    }
    Ok((mount, entries))
}

/// A file record as it stands in old indexes and in front of the data.
fn read_record(r: &mut Reader, version: u32, method_is_a_byte: bool) -> std::result::Result<Entry, String> {
    let (offset, packed, size) = (r.u64()?, r.u64()?, r.u64()?);
    let method = if method_is_a_byte { u32::from(r.u8()?) } else { r.u32()? };
    r.skip(20)?;
    let (mut encrypted, mut block_size, mut blocks) = (false, 0, Vec::new());
    if version >= 3 {
        if method != 0 {
            for _ in 0..r.u32()? {
                let (start, end) = (r.u64()?, r.u64()?);
                blocks.push(u32::try_from(end.saturating_sub(start)).map_err(|_| "a block over 4 GB")?);
            }
        }
        encrypted = r.u8()? & 1 != 0;
        block_size = r.u32()?;
    }
    Ok(Entry { path: String::new(), size, offset, packed, method, encrypted, block_size, blocks })
}

/// The bit-packed record of version 10 and 11.
fn read_encoded(r: &mut Reader) -> std::result::Result<Entry, String> {
    let bits = r.u32()?;
    let block_size = if bits & 0x3f == 0x3f { r.u32()? } else { (bits & 0x3f) << 11 };
    let mut number = |bit: u32| if bits >> bit & 1 == 1 { r.u32().map(u64::from) } else { r.u64() };
    let offset = number(31)?;
    let size = number(30)?;
    let method = bits >> 23 & 0x3f;
    let packed = if method == 0 { size } else { number(29)? };
    let encrypted = bits >> 22 & 1 == 1;
    let count = bits >> 6 & 0xffff;
    let blocks = if count == 1 && !encrypted {
        vec![u32::try_from(packed).map_err(|_| "a block over 4 GB")?]
    } else {
        (0..count).map(|_| r.u32()).collect::<std::result::Result<_, _>>()?
    };
    Ok(Entry { path: String::new(), size, offset, packed, method, encrypted, block_size, blocks })
}

/// `../../../OakGame/Content/` -> `OakGame/Content/`
fn clean_mount(mount: &str) -> String {
    let mut rest = mount.trim();
    while let Some(shorter) = rest.strip_prefix("../").or_else(|| rest.strip_prefix('/')) {
        rest = shorter;
    }
    rest.to_owned()
}

fn join(mount: &str, folder: &str, name: &str) -> String {
    let mut path = String::with_capacity(mount.len() + folder.len() + name.len() + 1);
    path.push_str(mount);
    if !mount.is_empty() && !mount.ends_with('/') {
        path.push('/');
    }
    path.push_str(folder);
    path.push_str(name);
    path
}

#[cfg(any(test, feature = "testing"))]
pub use testing::build;

/// Small paks for tests, here and in other crates.
#[cfg(any(test, feature = "testing"))]
mod testing {
    use super::MAGIC;

    pub fn text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as i32 + 1).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    }

    /// Builds a small uncompressed version 11 pak, laid out like the game's own.
    pub fn build(mount: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoded = Vec::new();
        let mut names = (files.len() as u32).to_le_bytes().to_vec();
        for (path, content) in files {
            let offset = data.len() as u32;
            let mut record = Vec::new();
            for n in [0u64, content.len() as u64, content.len() as u64] {
                record.extend(n.to_le_bytes());
            }
            record.extend([0u8; 4 + 20 + 1 + 4]);
            data.extend(record);
            data.extend(*content);
            let place = encoded.len() as i32;
            encoded.extend((0b11u32 << 30).to_le_bytes());
            encoded.extend(offset.to_le_bytes());
            encoded.extend((content.len() as u32).to_le_bytes());
            let (folder, name) =
                path.rsplit_once('/').map_or(("/".into(), *path), |(f, n)| (format!("{f}/"), n));
            text(&mut names, &folder);
            names.extend(1u32.to_le_bytes());
            text(&mut names, name);
            names.extend(place.to_le_bytes());
        }
        let names_at = data.len() as u64;
        data.extend(&names);
        let index_at = data.len() as u64;
        let mut index = Vec::new();
        text(&mut index, mount);
        index.extend((files.len() as u32).to_le_bytes());
        index.extend([0u8; 8]);
        index.extend(0u32.to_le_bytes());
        index.extend(1u32.to_le_bytes());
        index.extend(names_at.to_le_bytes());
        index.extend((names.len() as u64).to_le_bytes());
        index.extend([0u8; 20]);
        index.extend((encoded.len() as u32).to_le_bytes());
        index.extend(&encoded);
        index.extend(0u32.to_le_bytes());
        data.extend(&index);
        footer(&mut data, 11, index_at, index.len() as u64, 5);
        data
    }

    pub fn footer(data: &mut Vec<u8>, version: u32, at: u64, size: u64, names: usize) {
        if version >= 7 {
            data.extend([0u8; 16]);
        }
        if version >= 4 {
            data.push(0);
        }
        data.extend(MAGIC.to_le_bytes());
        data.extend(version.to_le_bytes());
        data.extend(at.to_le_bytes());
        data.extend(size.to_le_bytes());
        data.extend([0u8; 20]);
        data.extend(vec![0u8; names * 32]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::testing::{footer, text};
    use super::*;

    fn save(bytes: &[u8]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), bytes).unwrap();
        file
    }

    #[test]
    fn lists_and_reads_a_current_pak() {
        let bytes = build("../../../", &[("OakGame/Config/A.ini", b"[X]\nA=1"), ("top.txt", b"hello")]);
        let file = save(&bytes);
        let pak = Pak::open(file.path()).unwrap();
        assert_eq!(pak.version, 11);
        let paths: Vec<_> = pak.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["OakGame/Config/A.ini", "top.txt"]);
        assert_eq!(pak.read(&pak.entries[0]).unwrap(), b"[X]\nA=1");
        assert_eq!(pak.read(&pak.entries[1]).unwrap(), b"hello");
        assert_eq!(Pak::open_with(file.path(), |p| p.ends_with(".txt")).unwrap().entries.len(), 1);
    }

    #[test]
    fn puts_the_mount_point_in_front() {
        let file = save(&build("../../../OakGame/Content/", &[("Movies/x.bk2", b"1")]));
        assert_eq!(Pak::open(file.path()).unwrap().entries[0].path, "OakGame/Content/Movies/x.bk2");
    }

    #[test]
    fn lists_an_old_pak() {
        let mut data = b"content".to_vec();
        let mut index = Vec::new();
        text(&mut index, "../../../OakGame/");
        index.extend(1u32.to_le_bytes());
        text(&mut index, "Content/a.uasset");
        for n in [0u64, 7, 7] {
            index.extend(n.to_le_bytes());
        }
        index.extend([0u8; 4 + 20 + 1 + 4]);
        let at = data.len() as u64;
        data.extend(&index);
        footer(&mut data, 4, at, index.len() as u64, 0);
        let pak = Pak::open(save(&data).path()).unwrap();
        assert_eq!((pak.version, pak.entries[0].path.as_str()), (4, "OakGame/Content/a.uasset"));
    }

    #[test]
    fn a_damaged_pak_is_an_error_and_never_a_panic() {
        let good = build("../../../", &[("OakGame/Config/A.ini", b"[X]\nA=1")]);
        assert!(Pak::open(save(b"no pak at all").path()).is_err());
        assert!(Pak::open(save(&[]).path()).is_err());
        // One file for all rounds: creating thousands is what would take time
        let file = save(&[]);
        for cut in 0..good.len() {
            std::fs::write(file.path(), &good[..cut]).unwrap();
            let _ = Pak::open(file.path());
        }
        // Every byte of index and footer turned around once
        for at in good.len().saturating_sub(420)..good.len() {
            let mut broken = good.clone();
            broken[at] ^= 0xff;
            std::fs::write(file.path(), &broken).unwrap();
            if let Ok(pak) = Pak::open(file.path()) {
                for entry in &pak.entries {
                    let _ = pak.read(entry);
                }
            }
        }
    }
}
