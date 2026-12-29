//! The mod library. It lives in FrameHunter's own folder; the game folder only holds copies of what is switched on. "Off"
//! means the copy is gone: the SDK loads everything it finds, also mods that are switched off inside of the game.
//!
//! A file in the game folder is only deleted when FrameHunter put it there and it is still the same.

pub mod database;
pub mod hints;
pub mod package;
pub mod sdk;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use bl4_files::layers::{self, PakName};
use bl4_files::locate::Install;
use bl4_files::pak::Pak;
use bl4_files::toc::Toc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use package::{Found, ModAbout, ModKind, Package, Refusal, Refused};

use crate::changes::now;
use crate::error::at;
use crate::files::{self, Kept};
use crate::{Error, Result};

const SDK_FOLDER: &str = "sdk_mods";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Mod.ts")]
pub struct Mod {
    pub id: String,
    pub name: String,
    pub kind: ModKind,
    #[serde(default)]
    pub about: ModAbout,
    pub files: Vec<ModFile>,
    pub on: bool,
    /// Seconds since 1970.
    pub added: i64,
    /// Version of the game it was last switched on with.
    pub build: Option<String>,
    /// Its entry in the SDK's mod database.
    #[serde(default)]
    pub entry: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ModFile.ts")]
pub struct ModFile {
    /// Below the target folder, with `/`.
    pub place: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ModState.ts")]
pub enum ModState {
    Off,
    On,
    /// Switched on, but its files are gone: another program or the store removed them.
    Missing,
    /// Switched on, but somebody else has replaced a file.
    Changed,
    /// Taken out for a start without mods.
    Parked,
}

/// A mod in the game folder that FrameHunter did not put there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ForeignMod.ts", rename = "ForeignMod")]
pub struct Foreign {
    pub name: String,
    pub kind: ModKind,
    /// Belongs to Vortex, which puts it back when it is missing.
    pub vortex: bool,
    /// Lies in a folder the game no longer reads.
    pub ignored: bool,
    #[serde(skip)]
    #[ts(skip)]
    path: PathBuf,
}

/// Two mods that are switched on and change the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Conflict.ts")]
pub struct Conflict {
    /// Ids. The game takes the files of this one.
    pub winner: String,
    pub loser: String,
    pub files: u32,
    /// Different files, but the same kind of game data: they may or may not get along.
    pub maybe: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Shelf {
    mods: Vec<Mod>,
    sdk: Option<sdk::Installed>,
    /// Everything is taken out for a start without mods.
    parked: bool,
}

pub struct Mods {
    folder: PathBuf,
    game: Install,
    newest_patch: u32,
    shelf: Kept<Shelf>,
}

impl Mods {
    pub fn open(data: &Path, game: &Install) -> Result<Self> {
        let folder = data.join("mods");
        // What an interrupted run left behind
        for item in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if item.file_name().to_string_lossy().starts_with("incoming-") {
                let _ = std::fs::remove_dir_all(item.path());
            }
        }
        let newest_patch = layers::GamePaks::scan(&game.paks()).map_or(0, |paks| paks.newest_patch());
        Ok(Self { folder, game: game.clone(), newest_patch, shelf: Kept::open(data.join("mods.json"))? })
    }

    pub fn all(&self) -> &[Mod] {
        &self.shelf.value.mods
    }

    pub fn is_parked(&self) -> bool {
        self.shelf.value.parked
    }

    pub fn newest_patch(&self) -> u32 {
        self.newest_patch
    }

    pub fn state(&self, one: &Mod) -> ModState {
        if !one.on {
            return ModState::Off;
        }
        if self.is_parked() {
            return ModState::Parked;
        }
        let sizes =
            one.files.iter().map(|f| (f.bytes, std::fs::metadata(self.target(one.kind, &f.place)).ok()));
        let mut state = ModState::On;
        for (bytes, about) in sizes {
            match about {
                None => return ModState::Missing,
                Some(about) if about.len() != bytes => state = ModState::Changed,
                Some(_) => {}
            }
        }
        state
    }

    /// Takes mods over into the library, switched off. One that is there already is replaced and keeps its switch.
    pub fn add(
        &mut self,
        found: &[&Found],
        entry: Option<&str>,
        idle: impl Fn() -> Result<()>,
    ) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        for one in found {
            let old = self.all().iter().find(|m| is_same(m, one)).cloned();
            let was_on = old.as_ref().is_some_and(|m| m.on);
            if let Some(old) = old.as_ref().filter(|m| m.on) {
                self.switch(&old.id, false, None, &idle)?;
            }
            let id = old.as_ref().map_or_else(|| self.free_id(&one.name), |m| m.id.clone());
            // Next to the old version first, so that a failure leaves that one alone
            let (home, new) = (self.folder.join(&id), self.folder.join(format!("incoming-{id}")));
            let _ = std::fs::remove_dir_all(&new);
            let mut files = Vec::new();
            for (from, place) in &one.files {
                let to = new.join(place);
                let sha256 = files::copy(from, &to)?;
                let bytes = std::fs::metadata(&to).map_err(at(&to))?.len();
                files.push(ModFile { place: place.clone(), bytes, sha256 });
            }
            if home.exists() {
                std::fs::remove_dir_all(&home).map_err(at(&home))?;
            }
            std::fs::rename(&new, &home).map_err(at(&home))?;
            let new = Mod {
                id: id.clone(),
                name: one.name.clone(),
                kind: one.kind,
                about: one.about.clone(),
                files,
                on: false,
                added: now(),
                build: None,
                entry: entry.map(str::to_owned).or_else(|| old.as_ref()?.entry.clone()),
            };
            match self.shelf.value.mods.iter_mut().find(|m| m.id == id) {
                Some(known) => *known = new,
                None => self.shelf.value.mods.push(new),
            }
            self.shelf.save()?;
            if was_on {
                self.switch(&id, true, None, &idle)?;
            }
            ids.push(id);
        }
        Ok(ids)
    }

    /// Returns files that stayed in the game folder because somebody else has changed them.
    pub fn switch(
        &mut self,
        id: &str,
        on: bool,
        build: Option<&str>,
        idle: impl Fn() -> Result<()>,
    ) -> Result<Vec<String>> {
        idle()?;
        let one = self.get(id)?.clone();
        if on && one.kind == ModKind::Sdk && !sdk::is_there(&self.game) {
            return Err(Error::NeedsSdk);
        }
        let mut left = Vec::new();
        if on {
            // Noted first: if the power goes out while copying, the mod shows up as incomplete and not as a stranger
            self.note(id, true, build)?;
            if !self.is_parked()
                && let Err(error) = self.put_in(&one)
            {
                self.note(id, one.on, None)?;
                return Err(error);
            }
        } else {
            left = self.take_out(&one)?;
            self.note(id, false, None)?;
        }
        Ok(left)
    }

    /// Out of the game folder and out of the library.
    pub fn remove(&mut self, id: &str, idle: impl Fn() -> Result<()>) -> Result<Vec<String>> {
        let left = if self.get(id)?.on { self.switch(id, false, None, idle)? } else { Vec::new() };
        self.shelf.value.mods.retain(|m| m.id != id);
        self.shelf.save()?;
        let home = self.folder.join(id);
        if home.exists() {
            std::fs::remove_dir_all(&home).map_err(at(&home))?;
        }
        Ok(left)
    }

    /// Everything out for one start, or back in again. What is switched on stays noted.
    pub fn park(&mut self, park: bool, idle: impl Fn() -> Result<()>) -> Result<()> {
        if park == self.is_parked() {
            return Ok(());
        }
        idle()?;
        let on: Vec<Mod> = self.all().iter().filter(|m| m.on).cloned().collect();
        if park {
            self.shelf.value.parked = true;
            self.shelf.save()?;
            for one in &on {
                self.take_out(one)?;
            }
            sdk::park(&self.game, &self.folder, self.shelf.value.sdk.as_ref(), true)?;
        } else {
            sdk::park(&self.game, &self.folder, self.shelf.value.sdk.as_ref(), false)?;
            for one in &on {
                self.put_in(one)?;
            }
            self.shelf.value.parked = false;
            self.shelf.save()?;
        }
        Ok(())
    }

    /// Mods that lie in the game folder without FrameHunter's doing.
    pub fn foreign(&self) -> Vec<Foreign> {
        let mut found = Vec::new();
        let ours: BTreeSet<PathBuf> = self
            .all()
            .iter()
            .filter(|m| m.on)
            .flat_map(|m| {
                m.files.iter().map(|f| self.target(m.kind, f.place.split('/').next().unwrap_or(&f.place)))
            })
            .collect();
        let paks = self.game.paks();
        let folders = [
            (paks.clone(), false),
            (paks.join("~mods"), true),
            (paks.join("Mods"), true),
            (paks.join("LogicMods"), true),
        ];
        for (folder, ignored) in folders {
            let vortex = vortex_files(&folder);
            for path in entries(&folder).into_iter().filter(|p| p.extension().is_some_and(|e| e == "pak")) {
                let name = file_name(&path);
                // The game's own paks come with two companions and stay below its own patch number
                let own = layers::is_game_name(&name)
                    && path.with_extension("utoc").is_file()
                    && PakName::parse(&name).patch <= Some(self.newest_patch);
                if !(own && !ignored) && !ours.contains(&path) {
                    let vortex = vortex.contains(&name.to_lowercase());
                    found.push(Foreign { name, kind: ModKind::Pak, vortex, ignored, path });
                }
            }
        }
        let folder = self.game.folder.join(SDK_FOLDER);
        let vortex = vortex_files(&folder);
        for path in entries(&folder) {
            let name = file_name(&path);
            let is_mod =
                if path.is_dir() { path.join("__init__.py").is_file() } else { name.ends_with(".sdkmod") };
            let stem = name.trim_end_matches(".sdkmod");
            if is_mod && !name.starts_with('.') && !sdk::is_part(stem) && !ours.contains(&path) {
                let start = format!("{}/", name.to_lowercase());
                let vortex = vortex.iter().any(|v| *v == name.to_lowercase() || v.starts_with(&start));
                found.push(Foreign { name, kind: ModKind::Sdk, vortex, ignored: false, path });
            }
        }
        found
    }

    /// Takes a foreign mod into the library; from now on FrameHunter looks after it.
    pub fn take_over(
        &mut self,
        name: &str,
        data: &Path,
        idle: impl Fn() -> Result<()>,
    ) -> Result<Vec<String>> {
        idle()?;
        let foreign = self.foreign().into_iter().find(|f| f.name == name);
        let foreign = foreign.ok_or_else(|| Error::Invalid(format!("{name} is not there any more")))?;
        if foreign.vortex {
            return Err(Error::Foreign(foreign.path));
        }
        let package = Package::open(data, std::slice::from_ref(&foreign.path), self.newest_patch)?;
        let Some(found) = package.found.first() else {
            return Err(Error::Invalid(format!("{name} is no mod that FrameHunter understands")));
        };
        let ids = self.add(&[found], None, &idle)?;
        // The library has its copy now: the stray files go, and the mod comes back under its right name
        for (path, _) in &found.files {
            files::remove(path)?;
        }
        remove_empty(&foreign.path);
        for id in &ids {
            self.switch(id, true, None, &idle)?;
        }
        Ok(ids)
    }

    /// Mods that get in each other's way. Reads the lists of all paks that are switched on.
    pub fn conflicts(&self) -> Vec<Conflict> {
        struct Content<'a> {
            one: &'a Mod,
            order: u64,
            things: BTreeSet<Vec<u8>>,
        }
        let mut paks: Vec<Content> = Vec::new();
        for one in self.all().iter().filter(|m| m.on && m.kind == ModKind::Pak) {
            let mut things = BTreeSet::new();
            let mut order = 0;
            for file in &one.files {
                let path = self.folder.join(&one.id).join(&file.place);
                if file.place.ends_with(".pak") {
                    order = PakName::parse(&file.place).order;
                    let entries = Pak::open(&path).map(|pak| pak.entries).unwrap_or_default();
                    things.extend(entries.into_iter().map(|e| e.path.to_ascii_lowercase().into_bytes()));
                } else if file.place.ends_with(".utoc") {
                    let chunks = Toc::open(&path).map(|toc| toc.chunks).unwrap_or_default();
                    things.extend(chunks.into_iter().map(|c| c.to_vec()));
                }
            }
            paks.push(Content { one, order, things });
        }
        let mut conflicts = Vec::new();
        for (i, a) in paks.iter().enumerate() {
            for b in &paks[i + 1..] {
                let files = a.things.intersection(&b.things).count() as u32;
                let maybe: Vec<String> =
                    a.one.about.data.iter().filter(|d| b.one.about.data.contains(d)).cloned().collect();
                if files == 0 && maybe.is_empty() {
                    continue;
                }
                // With the same number the name decides
                let a_wins = (a.order, &a.one.files[0].place) > (b.order, &b.one.files[0].place);
                let (winner, loser) = if a_wins { (a, b) } else { (b, a) };
                let maybe = if files == 0 { maybe } else { Vec::new() };
                conflicts.push(Conflict {
                    winner: winner.one.id.clone(),
                    loser: loser.one.id.clone(),
                    files,
                    maybe,
                });
            }
        }
        conflicts
    }

    pub fn sdk(&self) -> sdk::SdkState {
        sdk::state(&self.game, self.shelf.value.sdk.as_ref())
    }

    /// `archive`: the official release, already checked against its published hash.
    pub fn install_sdk(
        &mut self,
        archive: &[u8],
        version: &str,
        idle: impl Fn() -> Result<()>,
    ) -> Result<()> {
        idle()?;
        let installed = sdk::install(&self.game, archive, version, self.shelf.value.sdk.as_ref())?;
        self.shelf.value.sdk = Some(installed);
        self.shelf.save()
    }

    /// Takes all Python mods out first: without the SDK they do nothing.
    pub fn remove_sdk(&mut self, idle: impl Fn() -> Result<()>) -> Result<Vec<String>> {
        idle()?;
        let on: Vec<String> =
            self.all().iter().filter(|m| m.on && m.kind == ModKind::Sdk).map(|m| m.id.clone()).collect();
        for id in on {
            self.switch(&id, false, None, &idle)?;
        }
        let left = sdk::remove(&self.game, self.shelf.value.sdk.as_ref())?;
        self.shelf.value.sdk = None;
        self.shelf.save()?;
        Ok(left)
    }

    fn get(&self, id: &str) -> Result<&Mod> {
        self.all().iter().find(|m| m.id == id).ok_or_else(|| Error::Invalid(format!("there is no mod {id}")))
    }

    fn note(&mut self, id: &str, on: bool, build: Option<&str>) -> Result<()> {
        if let Some(one) = self.shelf.value.mods.iter_mut().find(|m| m.id == id) {
            one.on = on;
            if let Some(build) = build {
                one.build = Some(build.to_owned());
            }
        }
        self.shelf.save()
    }

    fn target(&self, kind: ModKind, place: &str) -> PathBuf {
        match kind {
            ModKind::Pak => self.game.paks().join(place),
            ModKind::Sdk => self.game.folder.join(SDK_FOLDER).join(place),
        }
    }

    /// Copies the files into the game folder, all or none. What is there and not ours stays.
    fn put_in(&self, one: &Mod) -> Result<()> {
        for file in &one.files {
            let target = self.target(one.kind, &file.place);
            if files::hash_of(&target)?.is_some_and(|sum| sum != file.sha256) {
                return Err(Error::Foreign(target));
            }
        }
        for (i, file) in one.files.iter().enumerate() {
            let target = self.target(one.kind, &file.place);
            if target.is_file() {
                continue;
            }
            let copied = files::copy(&self.folder.join(&one.id).join(&file.place), &target);
            let failed = match copied {
                Ok(sum) if sum == file.sha256 => continue,
                Ok(_) => {
                    let _ = files::remove(&target);
                    Error::Damaged { path: target, reason: "the copy in the library has changed".into() }
                }
                Err(error) => error,
            };
            for done in &one.files[..i] {
                let _ = files::remove(&self.target(one.kind, &done.place));
            }
            return Err(failed);
        }
        if one.kind == ModKind::Sdk {
            sdk::enable(&self.game, one.files.first().map_or("", |f| module(&f.place)))?;
        }
        Ok(())
    }

    /// Deletes exactly our own files. Returns those that somebody else has changed.
    fn take_out(&self, one: &Mod) -> Result<Vec<String>> {
        let mut left = Vec::new();
        for file in &one.files {
            let target = self.target(one.kind, &file.place);
            match files::hash_of(&target)? {
                Some(sum) if sum == file.sha256 => files::remove(&target)?,
                Some(_) => left.push(file.place.clone()),
                None => {}
            }
        }
        // Python leaves its own translation of a loose folder behind
        if let Some((root, _)) = one.files.first().and_then(|f| f.place.split_once('/')) {
            remove_empty(&self.target(one.kind, root));
        }
        Ok(left)
    }

    fn free_id(&self, name: &str) -> String {
        let mut id: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
            .collect();
        while id.contains("--") {
            id = id.replace("--", "-");
        }
        let id = id.trim_matches('-').chars().take(40).collect::<String>();
        let id = if id.is_empty() || id.starts_with("incoming") { format!("mod-{id}") } else { id };
        let taken = |id: &str| self.all().iter().any(|m| m.id == id);
        (1..)
            .map(|n| if n == 1 { id.clone() } else { format!("{id}-{n}") })
            .find(|id| !taken(id))
            .unwrap_or(id)
    }
}

/// `my_mod.sdkmod`, `my_mod/__init__.py` -> `my_mod`
fn module(place: &str) -> &str {
    let root = place.split('/').next().unwrap_or(place);
    root.strip_suffix(".sdkmod").unwrap_or(root)
}

/// The same mod in another version.
fn is_same(old: &Mod, new: &Found) -> bool {
    let first = |place: Option<&String>| place.cloned().unwrap_or_default();
    let (a, b) =
        (first(old.files.first().map(|f| &f.place)), first(new.files.first().map(|(_, place)| place)));
    old.kind == new.kind
        && match new.kind {
            ModKind::Sdk => module(&a).eq_ignore_ascii_case(module(&b)),
            ModKind::Pak => a.eq_ignore_ascii_case(&b),
        }
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    paths.sort();
    paths
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Lower-case places of everything Vortex has put into this folder.
fn vortex_files(folder: &Path) -> BTreeSet<String> {
    #[derive(Deserialize)]
    struct Deployment {
        files: Vec<Deployed>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Deployed {
        rel_path: String,
    }
    let lists = entries(folder).into_iter().filter(|p| {
        let name = file_name(p);
        name.starts_with("vortex.deployment") && name.ends_with(".json")
    });
    lists
        .filter_map(|path| serde_json::from_slice::<Deployment>(&files::read(&path).ok()??).ok())
        .flat_map(|list| list.files)
        .map(|file| file.rel_path.replace('\\', "/").to_lowercase())
        .collect()
}

/// Removes a folder of a mod if only empty folders and Python's `__pycache__` are left in it.
fn remove_empty(folder: &Path) {
    if !folder.is_dir() {
        return;
    }
    for path in entries(folder) {
        if path.is_dir() {
            if file_name(&path) == "__pycache__" {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                remove_empty(&path);
            }
        }
    }
    // Fails when something is left, and that is right
    let _ = std::fs::remove_dir(folder);
}

#[cfg(test)]
mod tests {
    use bl4_files::locate::{EXE, Store};

    use super::package::tests::{pak, sdkmod, zip};
    use super::*;

    struct World {
        dir: tempfile::TempDir,
        game: Install,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let folder = dir.path().join("Game");
            let game = Install {
                folder,
                store: Store::Other,
                build: None,
                busy: false,
                launch: None,
                language: None,
            };
            let world = Self { dir, game };
            world.write(EXE, b"MZ");
            for patch in ["0", "23"] {
                for ext in ["pak", "utoc", "ucas"] {
                    world.write(&format!("OakGame/Content/Paks/pakchunk0-Windows_{patch}_P.{ext}"), b"game");
                }
            }
            world
        }

        fn write(&self, place: &str, data: &[u8]) {
            files::write(&self.game.folder.join(place), data).unwrap();
        }

        fn has(&self, place: &str) -> bool {
            self.game.folder.join(place).exists()
        }

        fn data(&self) -> PathBuf {
            self.dir.path().join("data")
        }

        fn mods(&self) -> Mods {
            Mods::open(&self.data(), &self.game).unwrap()
        }

        fn with_sdk(self) -> Self {
            self.write("OakGame/Binaries/Win64/dsound.dll", b"loader");
            self.write("sdk_mods/__main__.py", b"");
            self
        }

        fn add(&self, mods: &mut Mods, name: &str, data: &[u8]) -> Result<String> {
            let path = self.dir.path().join(name);
            std::fs::write(&path, data).unwrap();
            let package = Package::open(&self.data(), &[path], mods.newest_patch()).unwrap();
            assert!(package.refused.is_empty(), "{:?}", package.refused);
            let found: Vec<&Found> = package.found.iter().collect();
            Ok(mods.add(&found, None, idle)?.remove(0))
        }

        /// Everything below the game folder, for before-and-after comparisons.
        fn listing(&self) -> Vec<String> {
            fn walk(folder: &Path, list: &mut Vec<String>) {
                for path in entries(folder) {
                    if path.is_dir() {
                        walk(&path, list);
                    } else {
                        list.push(format!("{} {:?}", path.display(), files::hash_of(&path).unwrap()));
                    }
                }
            }
            let mut list = Vec::new();
            walk(&self.game.folder, &mut list);
            list
        }
    }

    fn idle() -> Result<()> {
        Ok(())
    }

    const FOG: &str = "OakGame/Content/Paks/pakchunk120-Windows_99_P.pak";

    #[test]
    fn a_pak_goes_in_and_out_without_a_trace() {
        let world = World::new();
        let before = world.listing();
        let mut mods = world.mods();
        let id = world.add(&mut mods, "pakchunk120-Windows_99_P.pak", &pak(&["a.uasset"])).unwrap();
        assert_eq!(world.listing(), before, "the library is not in the game folder");
        assert_eq!(mods.state(&mods.all()[0]), ModState::Off);
        mods.switch(&id, true, Some("26007962"), idle).unwrap();
        assert!(world.has(FOG));
        assert_eq!(mods.all()[0].build.as_deref(), Some("26007962"));
        // After a restart of the app
        let mut mods = world.mods();
        assert_eq!(mods.state(&mods.all()[0]), ModState::On);
        assert!(mods.foreign().is_empty());
        assert!(mods.remove(&id, idle).unwrap().is_empty());
        assert_eq!(world.listing(), before);
        assert!(mods.all().is_empty() && !world.data().join("mods").join(&id).exists());
    }

    #[test]
    fn never_overwrites_or_deletes_what_is_not_ours() {
        let world = World::new();
        world.write(FOG, b"somebody else's");
        let mut mods = world.mods();
        let id = world.add(&mut mods, "pakchunk120-Windows_99_P.pak", &pak(&["a.uasset"])).unwrap();
        assert!(matches!(mods.switch(&id, true, None, idle), Err(Error::Foreign(_))));
        assert!(!mods.all()[0].on);
        std::fs::remove_file(world.game.folder.join(FOG)).unwrap();
        mods.switch(&id, true, None, idle).unwrap();
        world.write(FOG, b"replaced by another program");
        assert_eq!(mods.state(&mods.all()[0]), ModState::Changed);
        let left = mods.switch(&id, false, None, idle).unwrap();
        assert_eq!(left, ["pakchunk120-Windows_99_P.pak"]);
        assert!(world.has(FOG), "stays, and the user is told");
        std::fs::remove_file(world.game.folder.join(FOG)).unwrap();
        mods.switch(&id, true, None, idle).unwrap();
        std::fs::remove_file(world.game.folder.join(FOG)).unwrap();
        assert_eq!(mods.state(&mods.all()[0]), ModState::Missing);
        assert!(matches!(mods.switch(&id, false, None, || Err(Error::GameRunning)), Err(Error::GameRunning)));
    }

    #[test]
    fn python_mods_need_the_sdk_and_are_enabled_in_it() {
        let world = World::new();
        let mut mods = world.mods();
        let id = world.add(&mut mods, "my_mod.sdkmod", &sdkmod("my_mod")).unwrap();
        assert!(matches!(mods.switch(&id, true, None, idle), Err(Error::NeedsSdk)));
        let world = world.with_sdk();
        world.write("sdk_mods/settings/my_mod.json", b"{\"options\": {\"a\": 1}, \"enabled\": false}");
        mods.switch(&id, true, None, idle).unwrap();
        let settings =
            std::fs::read_to_string(world.game.folder.join("sdk_mods/settings/my_mod.json")).unwrap();
        let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
        assert_eq!(settings, serde_json::json!({"options": {"a": 1}, "enabled": true}));
        assert!(world.has("sdk_mods/my_mod.sdkmod"));
        mods.switch(&id, false, None, idle).unwrap();
        assert!(!world.has("sdk_mods/my_mod.sdkmod"));
    }

    #[test]
    fn a_folder_mod_leaves_no_folder_behind() {
        let world = World::new().with_sdk();
        let before = world.listing();
        let mut mods = world.mods();
        let archive = zip(&[("gui/__init__.py", b"x = 1"), ("gui/lib/native.pyd", b"MZ")]);
        let id = world.add(&mut mods, "gui.zip", &archive).unwrap();
        mods.switch(&id, true, None, idle).unwrap();
        world.write("sdk_mods/gui/__pycache__/__init__.cpython-313.pyc", b"made by Python");
        mods.switch(&id, false, None, idle).unwrap();
        assert!(!world.has("sdk_mods/gui"));
        std::fs::remove_dir_all(world.game.folder.join("sdk_mods/settings")).unwrap();
        assert_eq!(world.listing(), before);
        // A file of the user inside of it stays
        mods.switch(&id, true, None, idle).unwrap();
        world.write("sdk_mods/gui/my notes.txt", b"mine");
        mods.switch(&id, false, None, idle).unwrap();
        assert!(world.has("sdk_mods/gui/my notes.txt") && !world.has("sdk_mods/gui/__init__.py"));
    }

    #[test]
    fn an_update_keeps_the_switch() {
        let world = World::new();
        let mut mods = world.mods();
        let id = world.add(&mut mods, "pakchunk120-Windows_99_P.pak", &pak(&["a.uasset"])).unwrap();
        mods.switch(&id, true, None, idle).unwrap();
        let newer = pak(&["a.uasset", "b.uasset"]);
        assert_eq!(world.add(&mut mods, "pakchunk120-Windows_99_P (1).pak", &newer).unwrap(), id);
        assert_eq!((mods.all().len(), mods.state(&mods.all()[0])), (1, ModState::On));
        assert_eq!(std::fs::read(world.game.folder.join(FOG)).unwrap(), newer);
    }

    #[test]
    fn starts_without_mods_and_back() {
        let world = World::new().with_sdk();
        let mut mods = world.mods();
        let a = world.add(&mut mods, "pakchunk120-Windows_99_P.pak", &pak(&["a.uasset"])).unwrap();
        let b = world.add(&mut mods, "my_mod.sdkmod", &sdkmod("my_mod")).unwrap();
        mods.switch(&a, true, None, idle).unwrap();
        mods.switch(&b, true, None, idle).unwrap();
        let before = world.listing();
        mods.park(true, idle).unwrap();
        assert!(!world.has(FOG) && !world.has("sdk_mods/my_mod.sdkmod"));
        // The app was closed in between
        let mut mods = world.mods();
        assert!(mods.is_parked() && mods.all().iter().all(|m| mods.state(m) == ModState::Parked));
        mods.park(false, idle).unwrap();
        assert_eq!(world.listing(), before);
        assert!(mods.all().iter().all(|m| mods.state(m) == ModState::On));
    }

    #[test]
    fn finds_conflicts_and_who_wins() {
        let world = World::new();
        let mut mods = world.mods();
        let ncs = |n: u32| format!("Engine/Content/_NCS/Nexus-Data-Loot{n}.ncs");
        let files: [(&str, Vec<u8>); 4] = [
            ("pakchunk120-Windows_99_P.pak", pak(&["OakGame/Content/A.uasset", "x"])),
            ("pakchunk121-Windows_120_P.pak", pak(&["oakgame/content/a.uasset"])),
            ("pakchunk122-Windows_99_P.pak", pak(&[&ncs(122)])),
            ("pakchunk123-Windows_99_P.pak", pak(&[&ncs(123)])),
        ];
        let ids: Vec<String> =
            files.iter().map(|(name, data)| world.add(&mut mods, name, data).unwrap()).collect();
        assert!(mods.conflicts().is_empty(), "nothing is switched on");
        for id in &ids {
            mods.switch(id, true, None, idle).unwrap();
        }
        let conflicts = mods.conflicts();
        assert_eq!(conflicts.len(), 2, "{conflicts:?}");
        assert_eq!((&conflicts[0].winner, &conflicts[0].loser, conflicts[0].files), (&ids[1], &ids[0], 1));
        assert_eq!(conflicts[1].maybe, ["Loot"]);
    }

    #[test]
    fn shows_foreign_mods_and_takes_them_over() {
        let world = World::new().with_sdk();
        world.write("OakGame/Content/Paks/Cool_P.pak", &pak(&["a.uasset"]));
        world.write("OakGame/Content/Paks/~mods/old_99_P.pak", &pak(&["b.uasset"]));
        world.write("sdk_mods/their_mod.sdkmod", &sdkmod("their_mod"));
        world.write("sdk_mods/mods_base.sdkmod", b"part of the SDK");
        world.write(
            "sdk_mods/vortex.deployment.json",
            br#"{"files":[{"relPath":"managed\\__init__.py","source":"x"}]}"#,
        );
        world.write("sdk_mods/managed/__init__.py", b"");
        let mut mods = world.mods();
        let foreign: Vec<_> = mods.foreign().into_iter().map(|f| (f.name, f.vortex, f.ignored)).collect();
        let expected = [
            ("Cool_P.pak", false, false),
            ("old_99_P.pak", false, true),
            ("managed", true, false),
            ("their_mod.sdkmod", false, false),
        ];
        assert_eq!(foreign, expected.map(|(n, v, i)| (n.to_owned(), v, i)));
        assert!(matches!(mods.take_over("managed", &world.data(), idle), Err(Error::Foreign(_))));
        mods.take_over("Cool_P.pak", &world.data(), idle).unwrap();
        assert!(!world.has("OakGame/Content/Paks/Cool_P.pak"));
        assert!(world.has("OakGame/Content/Paks/Cool_99_P.pak"), "under a name that wins");
        mods.take_over("their_mod.sdkmod", &world.data(), idle).unwrap();
        assert!(world.has("sdk_mods/their_mod.sdkmod"));
        assert_eq!(mods.foreign().len(), 2);
        assert!(mods.all().iter().all(|m| mods.state(m) == ModState::On));
    }

    #[test]
    fn a_damaged_library_copy_is_not_installed() {
        let world = World::new();
        let mut mods = world.mods();
        let id = world.add(&mut mods, "pakchunk120-Windows_99_P.pak", &pak(&["a.uasset"])).unwrap();
        std::fs::write(world.data().join("mods").join(&id).join("pakchunk120-Windows_99_P.pak"), b"changed")
            .unwrap();
        assert!(matches!(mods.switch(&id, true, None, idle), Err(Error::Damaged { .. })));
        assert!(!world.has(FOG) && !mods.all()[0].on);
    }
}
