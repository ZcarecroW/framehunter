//! What is in a download? Archives are unpacked into a folder of our own, with limits; then the mods in it are
//! recognised. Nothing reaches the game folder from here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use bl4_files::layers::PakName;
use bl4_files::pak::Pak;
use bl4_files::toc::Toc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zip::ZipArchive;

use super::hints::{self, Hint};
use crate::error::at;
use crate::{Error, Result};

const MOST_FILES: usize = 20_000;
const MOST_BYTES: u64 = 20 << 30;
/// Source code and descriptions; anything larger is not read for hints.
const LARGEST_TEXT: u64 = 2 << 20;
/// Patch number of a mod whose name does not win over the game's own files.
const WINNING_PATCH: u32 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ModKind.ts")]
pub enum ModKind {
    /// Changed game data, a `.pak` in the game's pak folder.
    Pak,
    /// A program in Python for the SDK.
    Sdk,
}

/// What is known about a mod from its own files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "ModAbout.ts")]
pub struct ModAbout {
    pub version: Option<String>,
    pub authors: Option<String>,
    pub text: Option<String>,
    /// `ClientSide`, `HostOnly`, `RequiresAllPlayers` …, as the author wrote it.
    pub coop: Option<String>,
    pub licence: Option<String>,
    /// Number of its page on Nexus Mods, taken from the file name.
    pub nexus: Option<u32>,
    /// Other mods it needs.
    pub needs: Vec<String>,
    pub hints: Vec<Hint>,
    /// Kinds of game data it changes (`TimeOfDayCycle`).
    pub data: Vec<String>,
    /// Settings files of the game it replaces as a whole.
    pub config: Vec<String>,
}

/// A mod in a download that can be installed on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "FoundMod.ts", rename = "FoundMod")]
pub struct Found {
    pub name: String,
    pub kind: ModKind,
    pub about: ModAbout,
    pub bytes: u64,
    /// The name it had, if the game would not have loaded it under that one.
    pub renamed_from: Option<String>,
    /// Made for another game.
    pub other_game: bool,
    /// Where each file is now, and its place below the target folder.
    #[serde(skip)]
    #[ts(skip)]
    pub files: Vec<(PathBuf, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Refused.ts")]
pub struct Refused {
    pub file: String,
    pub why: Refusal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Refusal.ts")]
pub enum Refusal {
    /// `.dll`, `.exe` and the like: would run with all rights of the user.
    Program,
    /// Settings for the game: FrameHunter has its own switches for that.
    Settings,
    /// `.7z`, `.rar`: Windows can unpack them.
    Archive,
    /// The SDK itself: has its own button.
    Sdk,
    Damaged(String),
}

pub struct Package {
    pub found: Vec<Found>,
    pub refused: Vec<Refused>,
    /// Unpacked files; gone together with the package.
    _folder: tempfile::TempDir,
}

struct Item {
    path: PathBuf,
    /// Place inside the download, with `/`.
    name: String,
}

impl Item {
    fn extension(&self) -> String {
        extension(&self.name)
    }

    fn file_name(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }

    fn stem(&self) -> &str {
        let name = self.file_name();
        name.rsplit_once('.').map_or(name, |(stem, _)| stem)
    }
}

fn extension(name: &str) -> String {
    name.rsplit('/')
        .next()
        .and_then(|n| n.rsplit_once('.'))
        .map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

impl Package {
    /// `paths`: files and folders the user dropped or picked. `newest_patch`: the highest one of the game itself.
    pub fn open(data: &Path, paths: &[PathBuf], newest_patch: u32) -> Result<Self> {
        let parent = data.join("mods");
        std::fs::create_dir_all(&parent).map_err(at(&parent))?;
        let folder = tempfile::Builder::new().prefix("incoming-").tempdir_in(&parent).map_err(at(&parent))?;
        let mut reader =
            Reader { folder: folder.path().into(), items: Vec::new(), refused: Vec::new(), bytes: 0 };
        for path in paths {
            reader.add(path)?;
        }
        let Reader { items, mut refused, .. } = reader;
        let source = paths.first().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned());
        let found = recognise(&items, source.as_deref().unwrap_or_default(), newest_patch, &mut refused);
        Ok(Self { found, refused, _folder: folder })
    }
}

struct Reader {
    folder: PathBuf,
    items: Vec<Item>,
    refused: Vec<Refused>,
    bytes: u64,
}

impl Reader {
    fn add(&mut self, path: &Path) -> Result<()> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.is_dir() {
            return self.add_folder(path, &name, 0);
        }
        match extension(&name).as_str() {
            "zip" => self.unpack(path, 0),
            "utoc" | "ucas" => self.add(&path.with_extension("pak")),
            "pak" => {
                // Its two companions belong to it, also when only one of the three was picked
                for ext in ["pak", "utoc", "ucas"] {
                    let part = path.with_extension(ext);
                    if part.is_file() {
                        let name = part.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        self.push(part, name)?;
                    }
                }
                Ok(())
            }
            _ => self.push(path.into(), name),
        }
    }

    fn push(&mut self, path: PathBuf, name: String) -> Result<()> {
        if self.items.iter().any(|i| i.path == path) {
            return Ok(());
        }
        self.bytes += std::fs::metadata(&path).map_err(at(&path))?.len();
        if self.items.len() >= MOST_FILES || self.bytes > MOST_BYTES {
            return Err(Error::Invalid("this is far too much for a mod".into()));
        }
        self.items.push(Item { path, name });
        Ok(())
    }

    fn add_folder(&mut self, folder: &Path, prefix: &str, depth: usize) -> Result<()> {
        if depth > 12 {
            return Ok(());
        }
        for item in std::fs::read_dir(folder).map_err(at(folder))?.flatten() {
            let (path, name) = (item.path(), format!("{prefix}/{}", item.file_name().to_string_lossy()));
            // Links could lead anywhere
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_dir() {
                self.add_folder(&path, &name, depth + 1)?;
            } else if kind.is_file() && extension(&name) == "zip" {
                self.unpack(&path, 1)?;
            } else if kind.is_file() {
                self.push(path, name)?;
            }
        }
        Ok(())
    }

    fn unpack(&mut self, path: &Path, depth: usize) -> Result<()> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let damaged = |e: String| Refused { file: name.clone(), why: Refusal::Damaged(e) };
        let file = File::open(path).map_err(at(path))?;
        let mut archive = match ZipArchive::new(file) {
            Ok(archive) if archive.len() <= MOST_FILES => archive,
            Ok(_) => return Err(Error::Invalid("this is far too much for a mod".into())),
            Err(e) => {
                self.refused.push(damaged(e.to_string()));
                return Ok(());
            }
        };
        let own = self.folder.join(self.items.len().to_string()).join(depth.to_string());
        let mut inner = Vec::new();
        for i in 0..archive.len() {
            let mut entry = match archive.by_index(i) {
                Ok(entry) => entry,
                Err(e) => {
                    self.refused.push(damaged(e.to_string()));
                    return Ok(());
                }
            };
            // Paths that lead out of the folder, and links, are left out
            let Some(inside) = entry.enclosed_name().filter(|_| entry.is_file() && !entry.is_symlink())
            else {
                continue;
            };
            let text = inside.to_string_lossy().replace('\\', "/");
            if text.starts_with("__MACOSX/") || text.split('/').any(is_strange) {
                continue;
            }
            let target = own.join(&inside);
            let parent = target.parent().unwrap_or(&own);
            std::fs::create_dir_all(parent).map_err(at(parent))?;
            let mut file = File::create(&target).map_err(at(&target))?;
            // The size an archive claims can be a lie: count what really comes out
            let left = MOST_BYTES - self.bytes.min(MOST_BYTES);
            let mut limited = (&mut entry).take(left + 1);
            let written = match std::io::copy(&mut limited, &mut file) {
                Ok(written) if written <= left => written,
                Ok(_) => return Err(Error::Invalid("this is far too much for a mod".into())),
                Err(e) => {
                    self.refused.push(damaged(e.to_string()));
                    return Ok(());
                }
            };
            file.flush().map_err(at(&target))?;
            drop(file);
            if extension(&text) == "zip" && depth < 2 {
                self.bytes += written;
                inner.push(target);
            } else {
                self.push(target, text)?;
            }
        }
        inner.iter().try_for_each(|path| self.unpack(path, depth + 1))
    }
}

/// Names that Windows treats in a special way.
fn is_strange(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    device
        || part.ends_with('.')
        || part.ends_with(' ')
        || part.contains(':')
        || part.chars().any(char::is_control)
}

fn recognise(items: &[Item], source: &str, newest_patch: u32, refused: &mut Vec<Refused>) -> Vec<Found> {
    if items.iter().any(|i| i.name.ends_with("sdk_mods/__main__.py") || i.file_name() == "mods_base.sdkmod") {
        refused.push(Refused { file: format!("{source}.zip"), why: Refusal::Sdk });
        return Vec::new();
    }
    let page = nexus(source);
    let mut found = Vec::new();
    let mut taken = BTreeSet::new();
    let mut add =
        |result: std::result::Result<Found, String>, file: &str, refused: &mut Vec<Refused>| match result {
            Ok(mut one) => {
                if let Some((_, number, version)) = &page {
                    one.about.nexus = Some(*number);
                    one.about.version.get_or_insert_with(|| version.clone());
                }
                found.push(one);
            }
            Err(reason) => refused.push(Refused { file: file.into(), why: Refusal::Damaged(reason) }),
        };
    for item in items.iter().filter(|i| i.extension() == "sdkmod") {
        taken.insert(&item.name);
        add(sdkmod(item), item.file_name(), refused);
    }
    for folder in sdk_folders(items) {
        let files: Vec<&Item> = items.iter().filter(|i| i.name.starts_with(&format!("{folder}/"))).collect();
        taken.extend(files.iter().map(|i| &i.name));
        add(sdk_folder(&folder, &files), &folder, refused);
    }
    let title = page.as_ref().map(|(title, _, _)| title.as_str());
    let paks: Vec<&Item> =
        items.iter().filter(|i| i.extension() == "pak" && !taken.contains(&i.name)).collect();
    for item in &paks {
        let beside = |ext: &str| {
            let name = format!("{}.{ext}", &item.name[..item.name.len() - 4]);
            items.iter().find(|i| i.name.eq_ignore_ascii_case(&name))
        };
        let parts = [beside("utoc"), beside("ucas")];
        taken.extend(parts.iter().flatten().map(|i| &i.name));
        taken.insert(&item.name);
        // Several paks in one download are variants: then the file name tells them apart
        let title = title.filter(|_| paks.len() == 1);
        add(pak(item, parts, title, newest_patch), item.file_name(), refused);
    }
    // A program and its data in one download carry the same name
    let of_kind = |kind| found.iter().filter(move |f: &&Found| f.kind == kind).count();
    if of_kind(ModKind::Sdk) == 1 && of_kind(ModKind::Pak) == 1 {
        let program =
            found.iter().find(|f| f.kind == ModKind::Sdk).map(|f| (f.name.clone(), f.about.version.clone()));
        if let (Some((name, version)), Some(data)) =
            (program, found.iter_mut().find(|f| f.kind == ModKind::Pak))
        {
            data.name = name;
            data.about.version = data.about.version.take().or(version);
        }
    }
    for item in items.iter().filter(|i| !taken.contains(&i.name)) {
        let why = match item.extension().as_str() {
            "dll" | "exe" | "asi" | "bat" | "cmd" | "ps1" | "vbs" | "msi" | "scr" | "com" | "lnk" | "reg" => {
                Refusal::Program
            }
            "ini" => Refusal::Settings,
            "7z" | "rar" => Refusal::Archive,
            "utoc" | "ucas" => Refusal::Damaged("the .pak that belongs to it is missing".into()),
            _ => continue,
        };
        refused.push(Refused { file: item.file_name().into(), why });
    }
    found
}

/// `Less Fog-268-1-2-1760000000` -> name, number of the page, version
fn nexus(stem: &str) -> Option<(String, u32, String)> {
    let stem = without_copy_number(stem);
    let (rest, time) = stem.rsplit_once('-')?;
    let mut parts = rest.split('-');
    let is_number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if time.len() != 10 || !is_number(time) {
        return None;
    }
    // The name itself may contain hyphens: the page number is the first part that is a number
    let mut name = vec![parts.next()?];
    let number = loop {
        let part = parts.next()?;
        if is_number(part) {
            break part.parse().ok()?;
        }
        name.push(part);
    };
    Some((name.join("-").trim().to_owned(), number, parts.collect::<Vec<_>>().join(".")))
}

/// `Name (1)`, as browsers call a second download
fn without_copy_number(stem: &str) -> &str {
    let stem = stem.trim();
    let Some((rest, number)) = stem.strip_suffix(')').and_then(|s| s.rsplit_once('(')) else { return stem };
    let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    if is_number { rest.trim_end() } else { stem }
}

/// The SDK imports a mod under this name.
fn is_module(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"_- ".contains(&b);
    (1..=80).contains(&name.len()) && name.bytes().all(plain) && !super::sdk::is_part(name)
}

fn sdkmod(item: &Item) -> std::result::Result<Found, String> {
    let file = File::open(&item.path).map_err(|e| e.to_string())?;
    let bytes = file.metadata().map_err(|e| e.to_string())?.len();
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    let names: std::result::Result<Vec<String>, String> =
        archive.file_names().map(|name| name.map(|n| n.into_owned()).map_err(|e| e.to_string())).collect();
    let names = names?;
    let roots: BTreeSet<&str> = names.iter().filter_map(|n| n.split('/').next()).collect();
    let root = match roots.iter().collect::<Vec<_>>()[..] {
        [root] => (*root).to_owned(),
        _ => return Err("does not have exactly one folder inside".into()),
    };
    if !is_module(&root) || !names.contains(&format!("{root}/__init__.py")) {
        return Err(format!("{root} is not a mod for the SDK"));
    }
    let mut texts = Vec::new();
    for name in &names {
        let mut entry = archive.by_name(name).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        if matches!(extension(name).as_str(), "py" | "toml") && entry.size() <= LARGEST_TEXT {
            (&mut entry).take(LARGEST_TEXT).read_to_end(&mut data).map_err(|e| e.to_string())?;
        }
        texts.push((name.clone(), data));
    }
    let renamed_from = (item.stem() != root).then(|| item.file_name().to_owned());
    let (name, about, other_game) = about_sdk(&root, &texts);
    let files = vec![(item.path.clone(), format!("{root}.sdkmod"))];
    Ok(Found { name, kind: ModKind::Sdk, about, bytes, renamed_from, other_game, files })
}

/// Outermost folders with an `__init__.py`.
fn sdk_folders(items: &[Item]) -> Vec<String> {
    let mut folders: Vec<&str> = items
        .iter()
        .filter_map(|i| i.name.strip_suffix("/__init__.py"))
        .filter(|f| !f.split('/').any(|part| part.starts_with('.')))
        .collect();
    folders.sort_by_key(|f| f.len());
    let mut outer: Vec<String> = Vec::new();
    for folder in folders {
        if !outer.iter().any(|o| folder.starts_with(&format!("{o}/"))) {
            outer.push(folder.to_owned());
        }
    }
    outer
}

fn sdk_folder(folder: &str, items: &[&Item]) -> std::result::Result<Found, String> {
    let root = folder.rsplit('/').next().unwrap_or(folder);
    if !is_module(root) {
        return Err(format!("{root} is not a mod for the SDK"));
    }
    let (mut texts, mut files, mut bytes) = (Vec::new(), Vec::new(), 0);
    for item in items {
        let place = format!("{root}{}", &item.name[folder.len()..]);
        let size = std::fs::metadata(&item.path).map_err(|e| e.to_string())?.len();
        let is_text = matches!(item.extension().as_str(), "py" | "toml") && size <= LARGEST_TEXT;
        let data = if is_text { std::fs::read(&item.path).map_err(|e| e.to_string())? } else { Vec::new() };
        texts.push((place.clone(), data));
        files.push((item.path.clone(), place));
        bytes += size;
    }
    let (name, about, other_game) = about_sdk(root, &texts);
    Ok(Found { name, kind: ModKind::Sdk, about, bytes, renamed_from: None, other_game, files })
}

fn about_sdk(root: &str, texts: &[(String, Vec<u8>)]) -> (String, ModAbout, bool) {
    let project = texts.iter().find(|(name, _)| *name == format!("{root}/pyproject.toml"));
    let project = project.map(|(_, data)| Project::parse(&String::from_utf8_lossy(data))).unwrap_or_default();
    let mut about = project.about;
    about.hints = hints::read(texts.iter().map(|(name, data)| (name.as_str(), data.as_slice())));
    (project.name.unwrap_or_else(|| root.to_owned()), about, project.other_game)
}

/// `pyproject.toml` of a mod, in the form the SDK's mod database asks for.
#[derive(Debug, Default)]
pub struct Project {
    pub name: Option<String>,
    pub about: ModAbout,
    pub download: Option<String>,
    pub other_game: bool,
}

impl Project {
    /// What is missing or of another type stays empty: many authors fill in only half of it.
    pub fn parse(text: &str) -> Self {
        let Ok(table) = text.parse::<toml::Table>() else { return Self::default() };
        let project = table.get("project");
        let own = table.get("tool").and_then(|t| t.get("sdkmod"));
        let text = |from: Option<&toml::Value>, key: &str| match from?.get(key)? {
            toml::Value::String(s) => Some(clean(s)).filter(|s| !s.is_empty()),
            toml::Value::Integer(n) => Some(n.to_string()),
            toml::Value::Float(n) => Some(n.to_string()),
            _ => None,
        };
        let list = |from: Option<&toml::Value>, key: &str| -> Vec<toml::Value> {
            from.and_then(|t| t.get(key)).and_then(|v| v.as_array()).cloned().unwrap_or_default()
        };
        let authors: Vec<String> =
            list(project, "authors").iter().filter_map(|a| Some(clean(a.get("name")?.as_str()?))).collect();
        let games = list(own, "supported_games");
        let needs = list(project, "dependencies");
        let licence = own.and_then(|o| o.get("license")).and_then(|l| l.get("name")).and_then(|n| n.as_str());
        Self {
            name: text(own, "name").or_else(|| text(project, "name")),
            download: own.and_then(|o| o.get("download")).and_then(|d| d.as_str()).map(str::to_owned),
            other_game: !games.is_empty() && !games.iter().any(|g| g.as_str() == Some("BL4")),
            about: ModAbout {
                version: text(own, "version").or_else(|| text(project, "version")),
                authors: (!authors.is_empty()).then(|| authors.join(", ")),
                text: text(project, "description"),
                coop: text(own, "coop_support"),
                licence: licence.map(clean),
                needs: needs
                    .iter()
                    .filter_map(|n| n.as_str())
                    .filter(|n| !n.starts_with("oak2_mod_manager"))
                    .map(clean)
                    .collect(),
                ..ModAbout::default()
            },
        }
    }
}

/// Foreign text for the interface: one line, not endless.
fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect()
}

fn pak(
    item: &Item,
    parts: [Option<&Item>; 2],
    title: Option<&str>,
    newest_patch: u32,
) -> std::result::Result<Found, String> {
    let content = Pak::open(&item.path).map_err(|e| e.to_string())?;
    if let Some(toc) = parts[0] {
        Toc::open(&toc.path).map_err(|e| e.to_string())?;
    }
    if parts[0].is_some() != parts[1].is_some() {
        return Err("one of the files .utoc and .ucas is missing".into());
    }
    if content.entries.is_empty() && parts[0].is_none() {
        return Err("is empty".into());
    }
    let mut about = ModAbout::default();
    let mut data = BTreeMap::new();
    for entry in &content.entries {
        if let Some(kind) = data_kind(&entry.path) {
            data.insert(kind.to_ascii_lowercase(), kind);
        }
        if entry.path.to_ascii_lowercase().ends_with(".ini") {
            about.config.push(entry.path.rsplit('/').next().unwrap_or(&entry.path).to_owned());
        }
    }
    about.data = data.into_values().collect();
    let stem = winning_name(item.stem(), newest_patch);
    let mut files = vec![(item.path.clone(), format!("{stem}.pak"))];
    for (part, ext) in parts.into_iter().zip(["utoc", "ucas"]) {
        files.extend(part.map(|p| (p.path.clone(), format!("{stem}.{ext}"))));
    }
    let bytes = files.iter().filter_map(|(path, _)| std::fs::metadata(path).ok()).map(|m| m.len()).sum();
    Ok(Found {
        name: title.map_or_else(|| item.stem().to_owned(), str::to_owned),
        kind: ModKind::Pak,
        about,
        bytes,
        renamed_from: (stem != item.stem()).then(|| item.file_name().to_owned()),
        other_game: false,
        files,
    })
}

/// `Engine/Content/_NCS/Nexus-Data-TimeOfDayCycle120.ncs` -> `TimeOfDayCycle`
pub fn data_kind(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let name = name.get(..11).filter(|n| n.eq_ignore_ascii_case("Nexus-Data-")).and(name.get(11..))?;
    let name = name.rsplit_once('.').filter(|(_, ext)| ext.eq_ignore_ascii_case("ncs"))?.0;
    Some(name.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned()).filter(|n| !n.is_empty())
}

/// The game reads the pak with the highest number last, and only `_<number>_P` counts as one. A name without it, or with
/// one the game itself has reached, would do nothing. The chunk number in front is never touched: it belongs to the
/// content.
fn winning_name(stem: &str, newest_patch: u32) -> String {
    let plain: String = without_copy_number(stem)
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
        .collect();
    if PakName::parse(&plain).patch.is_some_and(|patch| patch > newest_patch) {
        return plain;
    }
    let base = plain.strip_suffix("_P").or_else(|| plain.strip_suffix("_p")).unwrap_or(&plain);
    let base = match base.rsplit_once('_') {
        Some((front, number)) if base != plain && number.bytes().all(|b| b.is_ascii_digit()) => front,
        _ => base,
    };
    format!("{base}_{}_P", WINNING_PATCH.max(newest_patch + 50))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use super::*;

    pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    pub const PROJECT: &str = "[project]\nname = \"my_mod\"\nversion = \"1.2\"\ndescription = \"Does\\n things.\"\n\
        authors = [{ name = \"Ann\" }, { name = \"Bob\" }]\ndependencies = [\"oak2_mod_manager >= 0.3\", \"blimgui\"]\n\
        [tool.sdkmod]\nname = \"My Mod\"\nsupported_games = [\"BL4\"]\ncoop_support = \"ClientSide\"\n\
        license = { name = \"MIT\", url = \"https://example.org\" }\n";

    pub fn sdkmod(name: &str) -> Vec<u8> {
        let project = PROJECT.replace("My Mod", name);
        zip(&[
            (&format!("{name}/__init__.py"), b"import urllib.request"),
            (&format!("{name}/pyproject.toml"), project.as_bytes()),
        ])
    }

    /// A pak as the game writes them, with these files.
    pub fn pak(files: &[&str]) -> Vec<u8> {
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (*f, &b"data"[..])).collect();
        bl4_files::pak::build("../../../", &files)
    }

    fn open(files: &[(&str, &[u8])]) -> Package {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = files
            .iter()
            .map(|(name, data)| {
                let path = dir.path().join(name);
                std::fs::write(&path, data).unwrap();
                path
            })
            .collect();
        Package::open(&dir.path().join("data"), &paths, 23).unwrap()
    }

    fn places(package: &Package) -> Vec<&str> {
        package.found.iter().flat_map(|f| &f.files).map(|(_, place)| place.as_str()).collect()
    }

    #[test]
    fn reads_an_sdk_mod() {
        let package = open(&[("my_mod (1).sdkmod", &sdkmod("my_mod"))]);
        let found = &package.found[0];
        assert_eq!((found.name.as_str(), found.kind), ("my_mod", ModKind::Sdk));
        assert_eq!(found.renamed_from.as_deref(), Some("my_mod (1).sdkmod"));
        assert_eq!(places(&package), ["my_mod.sdkmod"]);
        let about = &found.about;
        assert_eq!((about.version.as_deref(), about.authors.as_deref()), (Some("1.2"), Some("Ann, Bob")));
        assert_eq!(
            (about.text.as_deref(), about.coop.as_deref()),
            (Some("Does things."), Some("ClientSide"))
        );
        assert_eq!(
            (about.needs.as_slice(), about.hints.as_slice()),
            (&["blimgui".to_owned()][..], &[Hint::Internet][..])
        );
        assert!(package.refused.is_empty() && !found.other_game);
    }

    #[test]
    fn finds_mods_wherever_they_are_in_an_archive() {
        let inner = sdkmod("deep");
        let package = open(&[(
            "Pack-12-1-0-1760000000.zip",
            &zip(&[
                ("sdk_mods/folder_mod/__init__.py", b"x = 1"),
                ("sdk_mods/folder_mod/part/__init__.py", b""),
                ("sdk_mods/folder_mod/native.pyd", b"MZ"),
                ("some/where/deep.sdkmod", &inner),
                (
                    "OakGame/Content/Paks/~mods/pakchunk120-Windows_99_P.pak",
                    &pak(&["Engine/Content/_NCS/Nexus-Data-Loot120.ncs"]),
                ),
                ("readme.txt", b"hello"),
            ]),
        )]);
        assert_eq!(package.found.len(), 3, "{:?} {:?}", package.found, package.refused);
        assert_eq!(
            places(&package),
            [
                "deep.sdkmod",
                "folder_mod/__init__.py",
                "folder_mod/part/__init__.py",
                "folder_mod/native.pyd",
                "pakchunk120-Windows_99_P.pak"
            ]
        );
        assert_eq!(package.found[1].about.hints, [Hint::Compiled]);
        assert_eq!(package.found[2].about.data, ["Loot"]);
        assert_eq!(package.found[2].name, "Pack", "the name of the page says more than the file name");
        assert!(package.found.iter().all(|f| f.about.nexus == Some(12)));
        assert!(package.refused.is_empty());
    }

    #[test]
    fn a_program_and_its_data_belong_together() {
        let package = open(&[(
            "Grapple.zip",
            &zip(&[
                ("sdk_mods/my_mod.sdkmod", &sdkmod("my_mod")),
                ("Grapple_Windows_999_P.pak", &pak(&["a"])),
            ]),
        )]);
        let names: Vec<_> =
            package.found.iter().map(|f| (f.name.as_str(), f.about.version.as_deref())).collect();
        assert_eq!(names, [("my_mod", Some("1.2")), ("my_mod", Some("1.2"))]);
    }

    #[test]
    fn gives_a_pak_a_name_that_works() {
        for (given, wanted) in [
            ("pakchunk120-Windows_99_P", "pakchunk120-Windows_99_P"),
            ("pakchunk120-Windows_99_P (1)", "pakchunk120-Windows_99_P"),
            ("pakchunk120-Windows_5_P", "pakchunk120-Windows_99_P"),
            ("MyMod", "MyMod_99_P"),
            ("MyMod_P", "MyMod_99_P"),
            ("My_Mod_2", "My_Mod_2_99_P"),
            ("Big (final)", "Big (final)_99_P"),
        ] {
            assert_eq!(winning_name(given, 23), wanted, "{given}");
        }
        assert_eq!(
            winning_name("pakchunk120-Windows_99_P", 99),
            "pakchunk120-Windows_149_P",
            "the game caught up"
        );
    }

    #[test]
    fn refuses_what_it_does_not_install() {
        let package = open(&[
            (
                "tool.zip",
                &zip(&[("dxgi.dll", b"MZ"), ("Engine.ini", b"[SystemSettings]"), ("notes.md", b"")]),
            ),
            ("other.7z", b"7z"),
            ("broken.pak", b"not a pak"),
            ("broken.sdkmod", b"not a zip"),
            ("two.sdkmod", &zip(&[("a/__init__.py", b""), ("b/__init__.py", b"")])),
            ("mods_base.zip", &zip(&[("keybinds/__init__.py", b"")])),
            ("damaged.zip", b"PK nothing"),
        ]);
        assert!(package.found.is_empty(), "{:?}", package.found);
        let why = |file: &str| package.refused.iter().find(|r| r.file == file).map(|r| r.why.clone());
        assert_eq!(why("dxgi.dll"), Some(Refusal::Program));
        assert_eq!(why("Engine.ini"), Some(Refusal::Settings));
        assert_eq!(why("other.7z"), Some(Refusal::Archive));
        for file in ["broken.pak", "broken.sdkmod", "two.sdkmod", "keybinds", "damaged.zip"] {
            assert!(matches!(why(file), Some(Refusal::Damaged(_))), "{file}: {:?}", package.refused);
        }
        let sdk = open(&[(
            "oak2-sdk.zip",
            &zip(&[("sdk_mods/__main__.py", b""), ("OakGame/Binaries/Win64/dsound.dll", b"")]),
        )]);
        assert_eq!(sdk.refused, [Refused { file: "oak2-sdk.zip".into(), why: Refusal::Sdk }]);
    }

    #[test]
    fn an_archive_cannot_write_outside() {
        let evil = zip(&[
            ("../../evil.pak", b"x"),
            ("C:/evil.pak", b"x"),
            ("a/NUL.pak", b"x"),
            ("ok/__init__.py", b""),
        ]);
        let package = open(&[("evil.zip", &evil)]);
        assert_eq!(places(&package), ["ok/__init__.py"]);
    }

    #[test]
    fn understands_file_names_from_nexus() {
        let of = |s: &str| nexus(s);
        assert_eq!(of("Less Fog-268-1-2-1760000000"), Some(("Less Fog".into(), 268, "1.2".into())));
        assert_eq!(
            of("Anti-Aliasing Fix-7-1-0-1760000000 (2)"),
            Some(("Anti-Aliasing Fix".into(), 7, "1.0".into()))
        );
        assert_eq!(of("pakchunk120-Windows_99_P"), None);
        assert_eq!(of("my_mod"), None);
    }

    #[test]
    fn knows_mods_for_other_games() {
        let of = |games: &str| Project::parse(&PROJECT.replace("[\"BL4\"]", games)).other_game;
        assert!(!of("[\"BL4\", \"BL3\"]") && !of("[]"));
        assert!(of("[\"BL2\", \"TPS\"]"));
        assert!(Project::parse("not = [toml").name.is_none());
        assert_eq!(Project::parse("[project]\nversion = 3").about.version.as_deref(), Some("3"));
    }
}
