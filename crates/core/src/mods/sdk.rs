//! The Python SDK (bl-sdk/oak2-mod-manager). Installed only from its official release, whose content has to match the
//! hash GitHub publishes. Every file is noted, so that removing it takes away exactly these.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use bl4_files::locate::Install;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zip::ZipArchive;

use super::ModFile;
use crate::error::at;
use crate::net::Net;
use crate::{Error, Result, files};

const RELEASE: &str = "https://api.github.com/repos/bl-sdk/oak2-mod-manager/releases/latest";
const ARCHIVE: &str = "oak2-sdk.zip";
const LARGEST: u64 = 128 << 20;

const PROGRAM: &str = "OakGame/Binaries/Win64/";
const LOADER: &str = "OakGame/Binaries/Win64/dsound.dll";
const ABOUT: &str = "OakGame/Binaries/Win64/Plugins/unrealsdk.toml";
const START: &str = "sdk_mods/__main__.py";
/// Only for people who write mods, in their editor. One of these files starts with a joke that would freeze a Linux
/// system if somebody ran it: players do not need them, so they stay out.
const STUBS: &str = "sdk_mods/.stubs/";
const PARTS: [&str; 4] = ["mods_base", "console_mod_menu", "keybinds", "settings"];
const PARKED: &str = "parked-dsound.dll";

/// The SDK as FrameHunter installed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    /// Below the game folder.
    pub files: Vec<ModFile>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SdkState.ts")]
pub struct SdkState {
    pub installed: bool,
    pub version: Option<String>,
    /// Installed by FrameHunter, so it can also take it out again.
    pub ours: bool,
    /// Every file is there and unchanged in size.
    pub complete: bool,
    /// Another tool uses the same entrance to the game (`dsound.dll`).
    pub other_loader: bool,
    /// Microsoft's Visual C++ runtime, which the SDK needs.
    pub runtime: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SdkRelease.ts")]
pub struct SdkRelease {
    pub version: String,
    /// `2026-06-26`
    pub date: String,
    pub bytes: u64,
    pub page: String,
    pub sha256: String,
    #[serde(skip)]
    #[ts(skip)]
    url: String,
}

/// The newest official release.
pub async fn latest(net: &Net) -> Result<SdkRelease> {
    net.json::<Release>(RELEASE).await?.try_into()
}

/// Loads a release. Anything that does not match its published hash is thrown away.
pub async fn download(
    net: &Net,
    release: &SdkRelease,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>> {
    let data = net.download(&release.url, LARGEST, progress).await?;
    if files::sha256(&data) != release.sha256 {
        return Err(Error::NotAllowed("the SDK that was loaded is not the one that was published".into()));
    }
    Ok(data)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    published_at: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

impl TryFrom<Release> for SdkRelease {
    type Error = Error;

    fn try_from(release: Release) -> Result<Self> {
        let missing =
            |what: &str| Error::Invalid(format!("release {} of the SDK has no {what}", release.tag_name));
        let asset = release.assets.iter().find(|a| a.name == ARCHIVE).ok_or_else(|| missing(ARCHIVE))?;
        let sha256 =
            asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or_else(|| missing("hash"))?;
        Ok(Self {
            version: release.tag_name.trim_start_matches('v').to_owned(),
            date: release.published_at.chars().take(10).collect(),
            bytes: asset.size,
            page: release.html_url.clone(),
            sha256: sha256.to_ascii_lowercase(),
            url: asset.browser_download_url.clone(),
        })
    }
}

pub fn is_there(game: &Install) -> bool {
    game.folder.join(LOADER).is_file() && game.folder.join(START).is_file()
}

/// Names in `sdk_mods` that belong to the SDK itself.
pub fn is_part(name: &str) -> bool {
    PARTS.contains(&name)
}

pub fn state(game: &Install, record: Option<&Installed>) -> SdkState {
    let there = |place: &str| game.folder.join(place).is_file();
    let version = version(game);
    let same_size =
        |f: &ModFile| std::fs::metadata(game.folder.join(&f.place)).is_ok_and(|m| m.len() == f.bytes);
    SdkState {
        installed: is_there(game),
        ours: record.is_some(),
        complete: record.map_or(there(ABOUT) && is_there(game), |r| r.files.iter().all(same_size)),
        other_loader: there(LOADER) && version.is_none(),
        version,
        runtime: runtime(),
    }
}

/// `[mod_manager] display_version = "0.3 (77ec7de7)"`
fn version(game: &Install) -> Option<String> {
    let text = String::from_utf8(files::read(&game.folder.join(ABOUT)).ok()??).ok()?;
    let table = text.parse::<toml::Table>().ok()?;
    Some(table.get("mod_manager")?.get("display_version")?.as_str()?.to_owned())
}

fn runtime() -> bool {
    let Some(windows) = std::env::var_os("SystemRoot").map(PathBuf::from) else { return true };
    ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"]
        .iter()
        .all(|f| windows.join("System32").join(f).is_file())
}

pub fn install(game: &Install, archive: &[u8], version: &str, old: Option<&Installed>) -> Result<Installed> {
    let new = unpack(archive)?;
    let known = self::version(game).is_some();
    let was_ours = |place: &str, sum: &str| {
        old.is_some_and(|o| o.files.iter().any(|f| f.place == place && f.sha256 == sum))
    };
    let mut before: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    for (place, data) in &new {
        let path = game.folder.join(place);
        let now = files::read(&path)?;
        // An SDK that was unpacked by hand may be renewed; anything else in the way belongs to somebody else
        if let Some(now) = &now
            && now != data
            && !known
            && !was_ours(place, &files::sha256(now))
        {
            return Err(Error::Foreign(path));
        }
        before.push((path, now));
    }
    for (i, ((_, data), (path, now))) in new.iter().zip(&before).enumerate() {
        if now.as_ref() == Some(data) {
            continue;
        }
        if let Err(error) = files::write(path, data) {
            for (path, now) in &before[..i] {
                match now {
                    Some(now) => files::write(path, now)?,
                    None => files::remove(path)?,
                }
            }
            return Err(error);
        }
    }
    let files = new.iter().map(|(place, data)| ModFile {
        place: place.clone(),
        bytes: data.len() as u64,
        sha256: files::sha256(data),
    });
    let installed = Installed { version: version.to_owned(), files: files.collect() };
    // What the older version had and this one no longer has
    if let Some(old) = old {
        let gone = old.files.iter().filter(|f| !new.contains_key(&f.place)).cloned().collect();
        delete(game, &Installed { version: String::new(), files: gone })?;
    }
    Ok(installed)
}

fn unpack(archive: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    let bad = |reason: String| Error::Damaged { path: ARCHIVE.into(), reason };
    let mut zip = ZipArchive::new(Cursor::new(archive)).map_err(|e| bad(e.to_string()))?;
    let mut found = BTreeMap::new();
    let mut total = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        if !entry.is_file() {
            continue;
        }
        let place = entry.enclosed_name().ok_or_else(|| bad("a path leads outside".into()))?;
        let place = place.to_string_lossy().replace('\\', "/");
        if place.starts_with(STUBS) {
            continue;
        }
        if !place.starts_with(PROGRAM) && !place.starts_with("sdk_mods/") {
            return Err(bad(format!("{place} does not belong into the SDK")));
        }
        let mut data = Vec::new();
        (&mut entry).take(LARGEST).read_to_end(&mut data).map_err(|e| bad(e.to_string()))?;
        total += data.len() as u64;
        if total > LARGEST {
            return Err(bad("is far too large".into()));
        }
        found.insert(place, data);
    }
    let complete = [LOADER, ABOUT, START].iter().all(|place| found.contains_key(*place));
    if complete { Ok(found) } else { Err(bad("is not the SDK".into())) }
}

/// Returns files that somebody has changed; they stay. Settings and logs of the SDK stay as well.
pub fn remove(game: &Install, record: Option<&Installed>) -> Result<Vec<String>> {
    let record = record.ok_or_else(|| Error::Foreign(game.folder.join(LOADER)))?;
    delete(game, record)
}

fn delete(game: &Install, record: &Installed) -> Result<Vec<String>> {
    let mut left = Vec::new();
    let mut folders = BTreeSet::new();
    for file in &record.files {
        let path = game.folder.join(&file.place);
        match files::hash_of(&path)? {
            Some(sum) if sum == file.sha256 => files::remove(&path)?,
            Some(_) => left.push(file.place.clone()),
            None => {}
        }
        // Folders below the two that belong to the game itself
        let mut folder = Path::new(&file.place).parent();
        while let Some(inner) =
            folder.filter(|f| f.starts_with("sdk_mods") || f.starts_with(format!("{PROGRAM}Plugins")))
        {
            folders.insert(inner.to_path_buf());
            folder = inner.parent();
        }
    }
    // The innermost first; one with something in it stays
    for folder in folders.iter().rev() {
        let folder = game.folder.join(folder);
        let _ = std::fs::remove_dir_all(folder.join("__pycache__"));
        let _ = std::fs::remove_dir(&folder);
    }
    Ok(left)
}

/// Mods start switched off in the SDK. The user has switched this one on here, so it shall be on there, too.
pub fn enable(game: &Install, module: &str) -> Result<()> {
    let path = game.folder.join("sdk_mods/settings").join(format!("{module}.json"));
    let mut settings = match files::read(&path)? {
        Some(data) => match serde_json::from_slice::<serde_json::Value>(&data) {
            Ok(serde_json::Value::Object(settings)) => settings,
            // Not ours to repair
            _ => return Ok(()),
        },
        None => serde_json::Map::new(),
    };
    if settings.get("enabled") == Some(&true.into()) {
        return Ok(());
    }
    settings.insert("enabled".into(), true.into());
    let text = serde_json::to_vec_pretty(&settings).map_err(|e| Error::Invalid(e.to_string()))?;
    files::write(&path, &text)
}

/// Takes the entrance of the SDK away and puts it back. One that was installed by hand stays where it is.
pub fn park(game: &Install, library: &Path, record: Option<&Installed>, park: bool) -> Result<()> {
    let (loader, parked) = (game.folder.join(LOADER), library.join(PARKED));
    let sum = record.and_then(|r| r.files.iter().find(|f| f.place == LOADER)).map(|f| f.sha256.clone());
    let (from, to) = if park { (loader, parked) } else { (parked, loader) };
    if sum.is_none() || files::hash_of(&from)? != sum || !park && to.exists() {
        return Ok(());
    }
    files::copy(&from, &to)?;
    std::fs::remove_file(&from).map_err(at(&from))
}

#[cfg(test)]
mod tests {
    use bl4_files::locate::Store;

    use super::super::package::tests::zip;
    use super::*;

    struct World {
        _dir: tempfile::TempDir,
        game: Install,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let folder = dir.path().join("Game");
            files::write(&folder.join("OakGame/Binaries/Win64/Borderlands4.exe"), b"MZ").unwrap();
            Self {
                _dir: dir,
                game: Install {
                    folder,
                    store: Store::Other,
                    build: None,
                    busy: false,
                    launch: None,
                    language: None,
                },
            }
        }

        fn write(&self, place: &str, data: &[u8]) {
            files::write(&self.game.folder.join(place), data).unwrap();
        }

        fn read(&self, place: &str) -> Option<Vec<u8>> {
            files::read(&self.game.folder.join(place)).unwrap()
        }
    }

    fn archive(version: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
        let about = format!("[pyunrealsdk]\n[mod_manager]\ndisplay_version = \"{version}\"\n");
        let mut files: Vec<(&str, &[u8])> = vec![
            (LOADER, version.as_bytes()),
            (ABOUT, about.as_bytes()),
            ("OakGame/Binaries/Win64/Plugins/DLLs/a.dll", b"a"),
            (START, b"start"),
            ("sdk_mods/mods_base.sdkmod", b"base"),
            ("sdk_mods/.stubs/joke.pyi", b"#!"),
        ];
        files.extend(extra);
        zip(&files)
    }

    #[test]
    fn installs_updates_and_removes_without_a_trace() {
        let world = World::new();
        assert_eq!(state(&world.game, None).version, None);
        let first =
            install(&world.game, &archive("0.3", &[("sdk_mods/old.py", b"old")]), "0.3", None).unwrap();
        let now = state(&world.game, Some(&first));
        assert!(now.installed && now.ours && now.complete && !now.other_loader);
        assert_eq!(now.version.as_deref(), Some("0.3"));
        assert_eq!(world.read("sdk_mods/.stubs/joke.pyi"), None, "players do not need it");
        let second = install(&world.game, &archive("0.4", &[]), "0.4", Some(&first)).unwrap();
        assert_eq!(state(&world.game, Some(&second)).version.as_deref(), Some("0.4"));
        assert_eq!(world.read("sdk_mods/old.py"), None, "the new version no longer has it");
        // The user's own things in the same folders
        world.write("sdk_mods/settings/mine.json", b"{}");
        world.write("OakGame/Binaries/Win64/Plugins/__pycache__/x.pyc", b"");
        assert!(remove(&world.game, Some(&second)).unwrap().is_empty());
        assert!(!is_there(&world.game) && !world.game.folder.join("OakGame/Binaries/Win64/Plugins").exists());
        assert!(world.read("sdk_mods/settings/mine.json").is_some());
        assert!(world.read("OakGame/Binaries/Win64/Borderlands4.exe").is_some());
    }

    #[test]
    fn respects_what_others_have_installed() {
        let world = World::new();
        world.write(LOADER, b"another loader");
        assert!(state(&world.game, None).other_loader);
        assert!(matches!(install(&world.game, &archive("0.3", &[]), "0.3", None), Err(Error::Foreign(_))));
        assert_eq!(world.read(START), None, "nothing at all was written");
        assert!(matches!(remove(&world.game, None), Err(Error::Foreign(_))));
        // An SDK that was unpacked by hand may be renewed
        let world = World::new();
        world.write(LOADER, b"0.2");
        world.write(ABOUT, b"[mod_manager]\ndisplay_version = \"0.2\"\n");
        world.write(START, b"older start");
        install(&world.game, &archive("0.3", &[]), "0.3", None).unwrap();
        assert_eq!(world.read(LOADER).unwrap(), b"0.3");
    }

    #[test]
    fn a_changed_file_stays_and_is_reported() {
        let world = World::new();
        let record = install(&world.game, &archive("0.3", &[]), "0.3", None).unwrap();
        world.write(START, b"changed by hand, and longer");
        assert!(!state(&world.game, Some(&record)).complete);
        assert_eq!(remove(&world.game, Some(&record)).unwrap(), [START]);
        assert!(world.read(START).is_some());
    }

    #[test]
    fn refuses_an_archive_with_something_else_in_it() {
        let world = World::new();
        for archive in [
            archive("0.3", &[("OakGame/Content/Paks/x.pak", b"x")]),
            archive("0.3", &[("../evil.dll", b"x")]),
            zip(&[("sdk_mods/__main__.py", b"")]),
            b"no zip".to_vec(),
        ] {
            assert!(install(&world.game, &archive, "0.3", None).is_err());
            assert_eq!(world.read(LOADER), None);
        }
    }

    #[test]
    fn parks_only_its_own_entrance() {
        let world = World::new();
        let library = world.game.folder.join("library");
        let record = install(&world.game, &archive("0.3", &[]), "0.3", None).unwrap();
        park(&world.game, &library, Some(&record), true).unwrap();
        assert_eq!(world.read(LOADER), None);
        park(&world.game, &library, Some(&record), false).unwrap();
        assert_eq!(world.read(LOADER).unwrap(), b"0.3");
        park(&world.game, &library, None, true).unwrap();
        assert!(world.read(LOADER).is_some(), "installed by hand");
    }

    #[test]
    fn understands_the_release() {
        let release = |digest: Option<&str>| Release {
            tag_name: "v0.3".into(),
            html_url: "https://github.com/x".into(),
            published_at: "2026-06-26T17:01:01Z".into(),
            assets: vec![Asset {
                name: ARCHIVE.into(),
                size: 7,
                digest: digest.map(str::to_owned),
                browser_download_url: "https://github.com/y".into(),
            }],
        };
        let good = SdkRelease::try_from(release(Some("sha256:AB"))).unwrap();
        assert_eq!(
            (good.version.as_str(), good.date.as_str(), good.sha256.as_str()),
            ("0.3", "2026-06-26", "ab")
        );
        assert!(SdkRelease::try_from(release(None)).is_err(), "without a hash nothing is installed");
    }

    /// The real release into an empty folder. `cargo test -- --ignored`
    #[test]
    #[ignore = "needs the internet"]
    fn installs_the_official_release() {
        use crate::net::tests::wait;
        let world = World::new();
        let net = Net::new().unwrap();
        let release = wait(latest(&net)).unwrap();
        println!("{release:?}");
        let data = wait(download(&net, &release, |_, _| ())).unwrap();
        let record = install(&world.game, &data, &release.version, None).unwrap();
        let now = state(&world.game, Some(&record));
        println!("{now:?}, {} files", record.files.len());
        assert!(now.installed && now.complete && now.version.is_some());
        assert!(remove(&world.game, Some(&record)).unwrap().is_empty());
        assert!(!world.game.folder.join("sdk_mods").exists());
    }
}
