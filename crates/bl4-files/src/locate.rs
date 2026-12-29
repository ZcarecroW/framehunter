//! Finds the installed game through Steam and Epic. Nothing is guessed from the user name or a drive letter.

use std::path::{Path, PathBuf};

pub const STEAM_APP: &str = "1285190";
/// The part of the game folder that proves it is Borderlands 4.
pub const EXE: &str = "OakGame/Binaries/Win64/Borderlands4.exe";
pub const PAKS: &str = "OakGame/Content/Paks";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    Steam,
    Epic,
    /// A folder the user picked.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub folder: PathBuf,
    pub store: Store,
    /// Steam's build number or Epic's version text.
    pub build: Option<String>,
    /// The store is still downloading or checking files.
    pub busy: bool,
    /// Address that makes Epic's launcher start the game.
    pub launch: Option<String>,
    /// The language chosen in Steam, in Steam's words: `german`, `koreana`.
    pub language: Option<String>,
}

impl Install {
    pub fn exe(&self) -> PathBuf {
        self.folder.join(EXE)
    }

    pub fn paks(&self) -> PathBuf {
        self.folder.join(PAKS)
    }

    /// Address that makes Steam compare every file of the game and load what is missing.
    pub fn check_address(&self) -> Option<String> {
        (self.store == Store::Steam).then(|| format!("steam://validate/{STEAM_APP}"))
    }

    /// Accepts the game folder itself or any folder inside of it.
    pub fn from_folder(picked: &Path) -> Option<Self> {
        let folder = picked.ancestors().find(|dir| dir.join(EXE).is_file())?;
        let known = find_all().into_iter().find(|i| same_folder(&i.folder, folder));
        Some(known.unwrap_or(Self {
            folder: folder.into(),
            store: Store::Other,
            build: None,
            busy: false,
            launch: None,
            language: None,
        }))
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Every installation, Steam first.
pub fn find_all() -> Vec<Install> {
    let mut all = Vec::new();
    if let Some(steam) = steam_folder() {
        all.extend(steam_install(&steam));
    }
    all.extend(epic_install(Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests")));
    all
}

#[cfg(windows)]
pub fn steam_folder() -> Option<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let user = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .and_then(|key| key.get_value::<String, _>("SteamPath"));
    let machine = || {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
            .and_then(|key| key.get_value::<String, _>("InstallPath"))
    };
    user.or_else(|_| machine()).ok().map(PathBuf::from).filter(|dir| dir.is_dir())
}

#[cfg(not(windows))]
pub fn steam_folder() -> Option<PathBuf> {
    None
}

fn steam_install(steam: &Path) -> Option<Install> {
    let mut libraries = vec![steam.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        libraries.extend(vdf_values(&text, "path").map(PathBuf::from));
    }
    libraries.iter().find_map(|library| {
        let apps = library.join("steamapps");
        let manifest = std::fs::read_to_string(apps.join(format!("appmanifest_{STEAM_APP}.acf"))).ok()?;
        let folder = apps.join("common").join(vdf_values(&manifest, "installdir").next()?);
        let value = |key| vdf_values(&manifest, key).next();
        folder.join(EXE).is_file().then(|| Install {
            store: Store::Steam,
            build: value("buildid"),
            // 4 = completely installed and nothing to do
            busy: value("StateFlags").is_some_and(|flags| flags != "4"),
            folder,
            launch: None,
            language: value("language"),
        })
    })
}

fn epic_install(manifests: &Path) -> Option<Install> {
    std::fs::read_dir(manifests).ok()?.flatten().find_map(|item| {
        let path = item.path();
        if path.extension().is_none_or(|ext| ext != "item") {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let folder = PathBuf::from(json_text(&text, "InstallLocation")?);
        folder.join(EXE).is_file().then(|| Install {
            folder,
            store: Store::Epic,
            build: json_text(&text, "AppVersionString"),
            busy: text.contains("\"bIsIncompleteInstall\": true"),
            launch: epic_address(&text),
            language: None,
        })
    })
}

fn epic_address(manifest: &str) -> Option<String> {
    let part = |key| {
        json_text(manifest, key).filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric()))
    };
    let (space, item, app) = (part("CatalogNamespace")?, part("CatalogItemId")?, part("AppName")?);
    Some(format!("com.epicgames.launcher://apps/{space}%3A{item}%3A{app}?action=launch&silent=true"))
}

/// Values of `"key"  "value"` lines in Valve's text format, unescaped.
fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = quoted(line);
        (parts.next()?.eq_ignore_ascii_case(key)).then(|| parts.next())?
    })
}

fn json_text(text: &str, key: &str) -> Option<String> {
    let line = text.lines().find(|l| l.trim_start().starts_with(&format!("\"{key}\"")))?;
    quoted(line).nth(1)
}

fn quoted(line: &str) -> impl Iterator<Item = String> + '_ {
    let mut chars = line.chars();
    std::iter::from_fn(move || {
        chars.by_ref().find(|c| *c == '"')?;
        let mut text = String::new();
        loop {
            match chars.next()? {
                '"' => return Some(text),
                '\\' => text.push(chars.next()?),
                c => text.push(c),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_at(dir: &Path) {
        let exe = dir.join(EXE);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(exe, b"").unwrap();
    }

    #[test]
    fn finds_the_game_in_a_second_steam_library() {
        let (steam, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::create_dir_all(steam.path().join("steamapps")).unwrap();
        let library = other.path().to_str().unwrap().replace('\\', "\\\\");
        std::fs::write(
            steam.path().join("steamapps/libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{library}\"\n\t}}\n}}"),
        )
        .unwrap();
        let folder = other.path().join("steamapps/common/Borderlands 4");
        game_at(&folder);
        std::fs::write(
            other.path().join("steamapps/appmanifest_1285190.acf"),
            "\"AppState\"\n{\n\t\"StateFlags\"\t\t\"1026\"\n\t\"installdir\"\t\t\"Borderlands 4\"\n\t\"buildid\"\t\t\"26007962\"\n\t\"UserConfig\"\n\t{\n\t\t\"language\"\t\t\"german\"\n\t}\n}",
        )
        .unwrap();
        let found = steam_install(steam.path()).unwrap();
        assert_eq!((found.store, found.build.as_deref(), found.busy), (Store::Steam, Some("26007962"), true));
        assert_eq!(found.folder, folder);
        assert_eq!(found.language.as_deref(), Some("german"));
    }

    #[test]
    fn finds_the_game_through_epic() {
        let (manifests, game) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        game_at(game.path());
        let place = game.path().to_str().unwrap().replace('\\', "\\\\");
        let text = format!(
            "{{\n\t\"bIsIncompleteInstall\": false,\n\t\"AppVersionString\": \"1.11\",\n\t\"CatalogNamespace\": \"ab1\",\n\
             \t\"CatalogItemId\": \"cd2\",\n\t\"AppName\": \"Ef3\",\n\t\"InstallLocation\": \"{place}\"\n}}"
        );
        std::fs::write(manifests.path().join("a.item"), text).unwrap();
        std::fs::write(manifests.path().join("b.item"), "not json").unwrap();
        let found = epic_install(manifests.path()).unwrap();
        assert_eq!((found.store, found.build.as_deref(), found.busy), (Store::Epic, Some("1.11"), false));
        let address = "com.epicgames.launcher://apps/ab1%3Acd2%3AEf3?action=launch&silent=true";
        assert_eq!(found.launch.as_deref(), Some(address));
        assert_eq!(epic_address("\"CatalogNamespace\": \"a b\""), None);
    }

    #[test]
    fn a_manifest_without_the_game_finds_nothing() {
        let steam = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(steam.path().join("steamapps")).unwrap();
        std::fs::write(steam.path().join("steamapps/appmanifest_1285190.acf"), "\"installdir\" \"Gone\"")
            .unwrap();
        assert_eq!(steam_install(steam.path()), None);
        assert_eq!(epic_install(Path::new("Z:/nowhere")), None);
    }

    #[test]
    fn accepts_a_folder_inside_the_game() {
        let game = tempfile::tempdir().unwrap();
        game_at(game.path());
        let found = Install::from_folder(&game.path().join("OakGame/Binaries")).unwrap();
        assert_eq!((found.folder.as_path(), found.store), (game.path(), Store::Other));
        assert_eq!(Install::from_folder(tempfile::tempdir().unwrap().path()), None);
    }
}
