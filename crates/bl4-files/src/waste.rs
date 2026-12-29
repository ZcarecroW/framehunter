//! Room in the game's pak folder that the game never reads: data that a later patch has replaced, and voices in other
//! languages. Only finds it; nothing here writes.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::PathBuf;

use crate::layers::GamePaks;
use crate::pak::Pak;
use crate::toc::Layout;
use crate::{Result, io};

/// Windows gives back the room inside of a file in units of this size.
const UNIT: u64 = 64 << 10;
/// Smaller stretches stay: they bring 3 % more room, but cut the files into three times as many pieces.
const LEAST: u64 = 1 << 20;

/// Stretches of a file that nobody reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waste {
    pub file: PathBuf,
    /// Length of the file when it was looked at. A file with another length is not the same any more.
    pub len: u64,
    pub holes: Vec<Range<u64>>,
}

impl Waste {
    pub fn bytes(&self) -> u64 {
        self.holes.iter().map(|h| h.end - h.start).sum()
    }
}

/// What later patches have replaced. The game takes each chunk from the newest container that brings it.
///
/// Mods do not count: what a mod replaces is needed again as soon as the mod is gone.
pub fn old_copies(paks: &GamePaks) -> Result<Vec<Waste>> {
    let mut newest: HashMap<[u8; 12], u64> = HashMap::new();
    let files: Vec<_> =
        paks.named().iter().map(|(name, pak)| (name.order, pak.with_extension("utoc"))).collect();
    for (order, toc) in &files {
        for id in Layout::open(toc)?.ids {
            let best = newest.entry(id).or_default();
            *best = (*best).max(*order);
        }
    }
    let mut found = Vec::new();
    for (order, toc) in &files {
        let layout = Layout::open(toc)?;
        let mut needed = vec![false; layout.blocks.len()];
        for (id, part) in layout.ids.iter().zip(&layout.parts) {
            // Of two containers with the same rank both stay
            if newest.get(id) == Some(order) {
                needed[part.clone()].fill(true);
            }
        }
        let parts = layout.blocks.into_iter().zip(needed).collect();
        found.extend(waste(toc.with_extension("ucas"), parts)?);
    }
    Ok(found)
}

/// Recorded voices by language, as the game's audio engine names it (`German`, `Spanish(Spain)`).
pub fn voices(paks: &GamePaks) -> Result<BTreeMap<String, Vec<Waste>>> {
    let mut found = BTreeMap::<String, Vec<Waste>>::new();
    for file in paks.files() {
        let pak = Pak::open(file)?;
        let mut languages: Vec<&str> = pak.entries.iter().filter_map(|e| language(&e.path)).collect();
        languages.sort_unstable();
        languages.dedup();
        for wanted in languages {
            let parts = pak.entries.iter().map(|e| (e.place(), language(&e.path) != Some(wanted))).collect();
            if let Some(waste) = waste(file.to_path_buf(), parts)? {
                found.entry(wanted.to_owned()).or_default().push(waste);
            }
        }
    }
    Ok(found)
}

/// `…/WwiseAudio/Media/German/1000023045.wem`. Sounds without a language lie directly in `Media`.
fn language(path: &str) -> Option<&str> {
    let (_, rest) = path.split_once("/WwiseAudio/Media/")?;
    let (language, file) = rest.split_once('/')?;
    file.ends_with(".wem").then_some(language)
}

fn waste(file: PathBuf, parts: Vec<(Range<u64>, bool)>) -> Result<Option<Waste>> {
    let len = std::fs::metadata(&file).map_err(io(&file))?.len();
    let holes = holes(parts, len);
    Ok((!holes.is_empty()).then_some(Waste { file, len, holes }))
}

/// Joins neighbours that nobody needs. `parts`: every known piece of the file, and whether it is needed. What no piece
/// covers counts as needed, unless it lies between two neighbours that are not.
fn holes(mut parts: Vec<(Range<u64>, bool)>, len: u64) -> Vec<Range<u64>> {
    parts.sort_by_key(|(place, _)| place.start);
    let mut found: Vec<Range<u64>> = Vec::new();
    let mut open: Option<Range<u64>> = None;
    let mut needed_until = 0;
    for (place, needed) in parts {
        if needed {
            if let Some(hole) = open.take() {
                found.push(hole.start..hole.end.min(place.start));
            }
            needed_until = place.end.max(needed_until);
        } else if place.end > needed_until {
            match &mut open {
                Some(hole) => hole.end = hole.end.max(place.end),
                None => open = Some(place.start.max(needed_until)..place.end),
            }
        }
    }
    found.extend(open);
    found
        .into_iter()
        .filter(|hole| hole.end <= len)
        .map(|hole| hole.start.next_multiple_of(UNIT)..hole.end / UNIT * UNIT)
        .filter(|hole| hole.end >= hole.start.saturating_add(LEAST))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{pak, toc};

    const MB: usize = 1 << 20;

    fn game_pak(folder: &Path, name: &str, files: &[(&str, &[u8])], chunks: &[([u8; 12], &[u8])]) {
        let (utoc, ucas) = toc::build(chunks);
        let pak = pak::build("../../../", files);
        for (ext, data) in [("pak", pak), ("utoc", utoc), ("ucas", ucas)] {
            std::fs::write(folder.join(format!("{name}.{ext}")), data).unwrap();
        }
    }

    /// Fills the holes with noise and hands back the bytes.
    fn without(waste: &Waste) -> Vec<u8> {
        let mut data = std::fs::read(&waste.file).unwrap();
        for hole in &waste.holes {
            data[hole.start as usize..hole.end as usize].fill(0xEE);
        }
        data
    }

    #[test]
    fn finds_what_a_patch_replaced_and_only_that() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (vec![1; 3 * MB], vec![2; 2 * MB], vec![3; 4 * MB]);
        let new = vec![9; 100];
        game_pak(dir.path(), "pakchunk7-Windows_0_P", &[], &[([1; 12], &a), ([2; 12], &b), ([3; 12], &c)]);
        // Another chunk of the game, and a higher patch
        game_pak(dir.path(), "pakchunk4-Windows_2_P", &[], &[([1; 12], &new)]);
        game_pak(dir.path(), "pakchunk7-Windows_10_P", &[], &[([3; 12], &new)]);
        // A mod does not count, whatever its number says
        game_pak(dir.path(), "MyMod_99_P", &[], &[([2; 12], &new)]);

        let found = old_copies(&GamePaks::scan(dir.path()).unwrap()).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].file.ends_with("pakchunk7-Windows_0_P.ucas"));
        assert!(found[0].bytes() as usize > 6 * MB, "{:?}", found[0]);
        let left = without(&found[0]);
        assert_eq!(left[3 * MB..5 * MB], b);
        assert!(left[MB] == 0xEE && left[7 * MB] == 0xEE);
    }

    #[test]
    fn the_same_rank_keeps_both_copies() {
        let dir = tempfile::tempdir().unwrap();
        let data = vec![1; 3 * MB];
        game_pak(dir.path(), "pakchunk4-Windows_3_P", &[], &[([1; 12], &data)]);
        game_pak(dir.path(), "pakchunk7-Windows_3_P", &[], &[([1; 12], &data)]);
        assert!(old_copies(&GamePaks::scan(dir.path()).unwrap()).unwrap().is_empty());
    }

    #[test]
    fn finds_the_voices_of_each_language_and_leaves_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let (voice, bank) = (vec![5; 3 * MB / 2], vec![6; MB]);
        let audio = "OakGame/Content/WwiseAudio";
        let files: Vec<(String, &[u8])> = vec![
            (format!("{audio}/Media/German/1.wem"), &voice),
            (format!("{audio}/Media/German/2.wem"), &voice),
            (format!("{audio}/German/1861358138.bnk"), &bank),
            (format!("{audio}/Media/Italian/1.wem"), &voice),
            (format!("{audio}/Media/3.wem"), &voice),
        ];
        let files: Vec<(&str, &[u8])> = files.iter().map(|(p, d)| (p.as_str(), *d)).collect();
        game_pak(dir.path(), "pakchunk12-Windows_0_P", &files, &[]);
        let found = voices(&GamePaks::scan(dir.path()).unwrap()).unwrap();
        assert_eq!(found.keys().collect::<Vec<_>>(), ["German", "Italian"]);
        assert!(found["German"][0].bytes() as usize > 2 * MB);

        let kept = without(&found["German"][0]);
        std::fs::write(&found["German"][0].file, kept).unwrap();
        let pak = Pak::open(&found["German"][0].file).unwrap();
        let read = |path: &str| pak.read(pak.entries.iter().find(|e| e.path == path).unwrap()).unwrap();
        assert_eq!(read(files[2].0), bank);
        assert_eq!((read(files[3].0), read(files[4].0)), (voice.clone(), voice.clone()));
        assert_ne!(read(files[0].0), voice);
    }

    #[test]
    fn a_hole_never_touches_a_needed_byte() {
        // Pieces of any length, also overlapping ones, in any order: a small generator instead of a random one
        let mut seed = 7u64;
        let mut next = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % below
        };
        for _ in 0..300 {
            let mut parts = Vec::new();
            for _ in 0..next(40) + 1 {
                let start = next(40 * MB as u64);
                parts.push((start..start + next(6 * MB as u64), next(4) == 0));
            }
            let len = parts.iter().map(|(p, _)| p.end).max().unwrap();
            let needed: Vec<_> = parts.iter().filter(|p| p.1).map(|p| p.0.clone()).collect();
            for hole in holes(parts, len) {
                assert!(hole.end <= len && hole.end - hole.start >= LEAST);
                assert!((hole.start | hole.end) % UNIT == 0);
                let hit = |n: &&Range<u64>| n.start < hole.end && hole.start < n.end && n.start < n.end;
                assert_eq!(needed.iter().find(hit), None, "{hole:?}");
            }
        }
    }
}
