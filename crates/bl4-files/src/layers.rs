//! The game's pak folder: file names, their precedence, and the newest copy of a file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::pak::{Entry, Pak};
use crate::{Error, Result, io};

/// What a pak's file name says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PakName {
    /// `pakchunk120-…` -> 120
    pub chunk: Option<u32>,
    /// The number in `…_99_P.pak`. `None` when the name does not end in `_<number>_P`.
    pub patch: Option<u32>,
    /// Unreal's rank: for the same path the highest one wins.
    pub order: u64,
}

impl PakName {
    /// `file_name` with or without extension.
    pub fn parse(file_name: &str) -> Self {
        let stem = strip_extension(file_name);
        let chunk = strip_prefix_ignore_case(stem, "pakchunk").and_then(leading_number);
        let Some(base) = strip_suffix_ignore_case(stem, "_P") else {
            return Self { chunk, patch: None, order: 3 };
        };
        let patch = base.rsplit_once('_').and_then(|(_, number)| {
            (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then(|| number.parse().ok())?
        });
        // `_0_P` and `_P` rank alike: the first patch level counts from 1
        let level = patch.filter(|n| *n >= 1).map_or(1, |n| u64::from(n) + 1);
        Self { chunk, patch, order: 3 + 100 * level }
    }
}

fn strip_extension(name: &str) -> &str {
    ["pak", "utoc", "ucas"]
        .iter()
        .find_map(|ext| strip_suffix_ignore_case(name, ext)?.strip_suffix('.'))
        .unwrap_or(name)
}

fn strip_suffix_ignore_case<'a>(text: &'a str, end: &str) -> Option<&'a str> {
    let at = text.len().checked_sub(end.len())?;
    (text.is_char_boundary(at) && text[at..].eq_ignore_ascii_case(end)).then(|| &text[..at])
}

fn strip_prefix_ignore_case<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    (text.is_char_boundary(start.len()) && text.len() >= start.len())
        .then(|| text.split_at(start.len()))
        .filter(|(head, _)| head.eq_ignore_ascii_case(start))
        .map(|(_, tail)| tail)
}

fn leading_number(text: &str) -> Option<u32> {
    let end = text.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(text.len());
    text[..end].parse().ok()
}

/// The paks that belong to the game itself.
#[derive(Debug, Clone)]
pub struct GamePaks {
    files: Vec<(PakName, PathBuf)>,
}

impl GamePaks {
    /// `folder` is `OakGame/Content/Paks`. A pak counts as the game's own when it follows the game's naming scheme and
    /// has its `.utoc` and `.ucas` beside it; anything else is a mod and must not answer for the game.
    pub fn scan(folder: &Path) -> Result<Self> {
        let mut files = Vec::new();
        for item in std::fs::read_dir(folder).map_err(io(folder))? {
            let path = item.map_err(io(folder))?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if is_game_name(name)
                && name.to_ascii_lowercase().ends_with(".pak")
                && ["utoc", "ucas"].iter().all(|ext| path.with_extension(ext).is_file())
            {
                files.push((PakName::parse(name), path));
            }
        }
        if files.is_empty() {
            return Err(Error::Missing(format!("a game pak in {}", folder.display())));
        }
        files.sort_by(|a, b| a.0.order.cmp(&b.0.order).then_with(|| a.1.cmp(&b.1)));
        Ok(Self { files })
    }

    pub(crate) fn named(&self) -> &[(PakName, PathBuf)] {
        &self.files
    }

    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|(_, path)| path.as_path())
    }

    /// The highest patch level the game itself uses.
    pub fn newest_patch(&self) -> u32 {
        self.files.iter().filter_map(|(name, _)| name.patch).max().unwrap_or(0)
    }

    pub fn chunks(&self) -> std::collections::BTreeSet<u32> {
        self.files.iter().filter_map(|(name, _)| name.chunk).collect()
    }

    /// The newest copy of every file whose path passes `keep`, by lower-case path.
    pub fn newest(&self, keep: impl Fn(&str) -> bool) -> Result<BTreeMap<String, Found>> {
        let mut found = BTreeMap::new();
        for (name, path) in &self.files {
            let mut pak = Pak::open_with(path, &keep)?;
            let entries = std::mem::take(&mut pak.entries);
            let pak = std::rc::Rc::new(pak);
            for entry in entries {
                // In ascending order: a later pak replaces what an earlier one said
                let key = entry.path.to_ascii_lowercase();
                found.insert(key, Found { patch: name.patch.unwrap_or(0), pak: pak.clone(), entry });
            }
        }
        Ok(found)
    }
}

/// `pakchunk0-Windows_12_P.pak`
pub fn is_game_name(file_name: &str) -> bool {
    let stem = strip_extension(file_name);
    let Some(rest) = strip_prefix_ignore_case(stem, "pakchunk") else { return false };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let Some(level) = strip_prefix_ignore_case(&rest[digits..], "-Windows_") else { return false };
    let Some(level) = strip_suffix_ignore_case(level, "_P") else { return false };
    digits > 0 && !level.is_empty() && level.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Debug, Clone)]
pub struct Found {
    pub patch: u32,
    pub entry: Entry,
    pak: std::rc::Rc<Pak>,
}

impl Found {
    pub fn read(&self) -> Result<Vec<u8>> {
        self.pak.read(&self.entry)
    }

    pub fn pak_file(&self) -> &Path {
        &self.pak.file
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pak::build;

    fn order(name: &str) -> u64 {
        PakName::parse(name).order
    }

    #[test]
    fn ranks_names_like_unreal() {
        assert_eq!(order("MyMod.pak"), 3);
        assert_eq!(order("MyMod_P.pak"), 103);
        assert_eq!(order("pakchunk99-Windows_0_P.pak"), 103);
        assert_eq!(order("pakchunk0-Windows_23_P.pak"), 2403);
        assert_eq!(order("pakchunk0-Windows_23_p.UTOC"), 2403);
        assert_eq!(order("BL4Fix_UILink_4251_P.pak"), 425_203);
        assert_eq!(order("pakchunk99-Windows_99_P (1).pak"), 3, "a second download loses its rank");
        assert_eq!(order("ä_P"), 103);
        assert_eq!(order(""), 3);
    }

    #[test]
    fn reads_the_chunk_number() {
        assert_eq!(PakName::parse("pakchunk120-Windows_99_P.pak").chunk, Some(120));
        assert_eq!(PakName::parse("MyMod_99_P.pak").chunk, None);
        assert_eq!(PakName::parse("pakchunk-Windows_1_P.pak").chunk, None);
    }

    #[test]
    fn tells_the_games_names_from_mods() {
        assert!(is_game_name("pakchunk0-Windows_0_P.pak"));
        assert!(is_game_name("pakchunk16-Windows_23_P.ucas"));
        for mod_name in
            ["pakchunk0-Windows_P.pak", "MyMod_99_P.pak", "pakchunk0-Windows_1_P (1).pak", "global.utoc"]
        {
            assert!(!is_game_name(mod_name), "{mod_name}");
        }
    }

    fn game_folder(files: &[(&str, &str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (pak, path, content) in files {
            let file = dir.path().join(pak);
            std::fs::write(&file, build("../../../", &[(path, content)])).unwrap();
            std::fs::write(file.with_extension("utoc"), b"").unwrap();
            std::fs::write(file.with_extension("ucas"), b"").unwrap();
        }
        dir
    }

    #[test]
    fn the_highest_patch_level_answers() {
        let dir = game_folder(&[
            ("pakchunk0-Windows_0_P.pak", "OakGame/Config/A.ini", b"old"),
            ("pakchunk0-Windows_12_P.pak", "OakGame/Config/a.ini", b"new"),
            ("pakchunk0-Windows_2_P.pak", "OakGame/Config/A.ini", b"middle"),
        ]);
        let paks = GamePaks::scan(dir.path()).unwrap();
        let newest = paks.newest(|p| p.to_ascii_lowercase().ends_with(".ini")).unwrap();
        assert_eq!(newest.len(), 1);
        assert_eq!(newest["oakgame/config/a.ini"].read().unwrap(), b"new");
        assert_eq!((paks.newest_patch(), paks.chunks().into_iter().collect::<Vec<_>>()), (12, vec![0]));
    }

    #[test]
    fn a_mod_does_not_answer_for_the_game() {
        let dir = game_folder(&[("pakchunk0-Windows_0_P.pak", "A.ini", b"game")]);
        let fake = dir.path().join("pakchunk0-Windows_99_P.pak");
        std::fs::write(&fake, build("../../../", &[("A.ini", b"mod")])).unwrap();
        let newest = GamePaks::scan(dir.path()).unwrap().newest(|_| true).unwrap();
        assert_eq!(newest["a.ini"].read().unwrap(), b"game");
    }

    #[test]
    fn an_empty_folder_is_not_a_game() {
        assert!(GamePaks::scan(tempfile::tempdir().unwrap().path()).is_err());
    }
}
