//! What the catalogue needs to know about the installed version of the game. Read from the game's own files, once per
//! version: it takes some seconds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bl4_files::config::GameConfig;
use bl4_files::exe::ExeNames;
use bl4_files::layers::GamePaks;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catalogue::Catalogue;
use crate::changes::{IniFile, Target};
use crate::files::{self, Kept};
use crate::game::Game;
use crate::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameFacts {
    /// Fingerprint of the files this was read from, and of the names that were looked up.
    version: String,
    /// Name -> does the program know it?
    names: BTreeMap<String, bool>,
    /// Variable in lower case -> menu option that sets it.
    owners: BTreeMap<String, String>,
    /// Menu option -> its levels.
    options: BTreeMap<String, Vec<String>>,
    /// Preset in lower case -> menu option -> level.
    presets: BTreeMap<String, BTreeMap<String, String>>,
}

/// Why an entry of the catalogue does not fit this version of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
#[ts(export, export_to = "Problem.ts")]
pub enum Problem {
    /// The program does not know this name.
    Missing(String),
    /// The graphics menu sets this variable, so a line in Engine.ini would lose.
    Owned(String),
    /// The graphics menu has no such option or level.
    Level(String),
}

impl GameFacts {
    /// Takes the kept facts if they are still right, otherwise reads the game's files again.
    pub fn load(data: &Path, game: &Game, list: &Catalogue) -> Result<Self> {
        let version = fingerprint(game, list)?;
        let mut kept = Kept::<Self>::open(data.join("game-facts.json"))?;
        if kept.value.version != version {
            kept.value = Self::read(game, list)?;
            kept.value.version = version;
            kept.save()?;
        }
        Ok(kept.value)
    }

    fn read(game: &Game, list: &Catalogue) -> Result<Self> {
        let names = names(list);
        // Two big readers side by side: the program's constants and the configuration in the paks
        let (known, config) = std::thread::scope(|scope| {
            let known = scope.spawn(|| {
                let exe = ExeNames::open(&game.install.exe())?;
                Ok::<_, bl4_files::Error>(names.iter().map(|n| (n.clone(), exe.contains(n))).collect())
            });
            let config = GamePaks::scan(&game.install.paks()).and_then(|paks| GameConfig::load(&paks));
            (known.join(), config)
        });
        let known: BTreeMap<String, bool> =
            known.map_err(|_| Error::Invalid("reading the program was cut off".into()))??;
        let config = config?;
        let owners = names
            .iter()
            .filter_map(|name| {
                let level = config.variable(name)?.levels.iter().find(|l| l.applies_to_desktops())?;
                Some((name.to_ascii_lowercase(), level.option.clone()))
            })
            .collect();
        let options = config
            .options()
            .iter()
            .map(|(option, levels)| (option.clone(), levels.iter().map(|(level, _)| level.clone()).collect()))
            .collect();
        let presets = config
            .presets()
            .iter()
            .map(|(name, parts)| (name.to_ascii_lowercase(), parts.iter().cloned().collect()))
            .collect();
        Ok(Self { version: String::new(), names: known, owners, options, presets })
    }

    pub fn problem(&self, target: &Target, to: &str) -> Option<Problem> {
        let missing = |name: &String| (!self.knows(name)).then(|| Problem::Missing(name.clone()));
        match target {
            Target::Ini { file: IniFile::Engine, key, .. } => missing(key)
                .or_else(|| self.owners.get(&key.to_ascii_lowercase()).cloned().map(Problem::Owned)),
            Target::Ini { key, .. } => missing(key),
            Target::Profile { variable } => missing(variable),
            Target::Graphics { option } => {
                let levels = self.options.iter().find(|(name, _)| name.eq_ignore_ascii_case(option));
                let fits = levels.is_some_and(|(_, list)| list.iter().any(|l| l.eq_ignore_ascii_case(to)));
                (!fits).then(|| Problem::Level(format!("{option}.{to}")))
            }
            Target::System { .. } => None,
        }
    }

    /// Names that were not looked up count as unknown.
    pub fn knows(&self, name: &str) -> bool {
        self.names.get(name).copied().unwrap_or(false)
    }

    /// Level of a menu option in one of the game's presets.
    pub fn preset_level(&self, preset: &str, option: &str) -> Option<&str> {
        let parts = self.presets.get(&preset.to_ascii_lowercase())?;
        parts.iter().find(|(name, _)| name.eq_ignore_ascii_case(option)).map(|(_, level)| level.as_str())
    }
}

/// Every name the catalogue mentions.
pub(crate) fn names(list: &Catalogue) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = list.myths.iter().flat_map(|m| m.missing.iter().cloned()).collect();
    for step in list.tweaks.iter().flat_map(|t| &t.variants).flat_map(|v| &v.steps) {
        match step.target() {
            Some(Target::Ini { key, .. }) => _ = names.insert(key),
            Some(Target::Profile { variable }) => _ = names.insert(variable),
            _ => {}
        }
    }
    names
}

/// Changes with every game update and with every new name in the catalogue. Looks only at sizes and dates.
fn fingerprint(game: &Game, list: &Catalogue) -> Result<String> {
    let mut text = format!("{:?}\n", names(list));
    let exe = game.install.exe();
    let paks = GamePaks::scan(&game.install.paks())?;
    for path in std::iter::once(exe.as_path()).chain(paks.files()) {
        let about = std::fs::metadata(path).map_err(crate::error::at(path))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        text.push_str(&format!("{name} {} {:?}\n", about.len(), about.modified().ok()));
    }
    Ok(files::sha256(text.as_bytes()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::changes::SYSTEM_SETTINGS;

    /// A game that fits the built-in catalogue completely.
    pub fn fitting(list: &Catalogue) -> GameFacts {
        let mut options: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for step in list.tweaks.iter().flat_map(|t| &t.variants).flat_map(|v| &v.steps) {
            if let Some(Target::Graphics { option }) = step.target() {
                options.entry(option).or_default().push(step.to.clone());
            }
        }
        let missing: BTreeSet<_> = list.myths.iter().flat_map(|m| &m.missing).collect();
        let level = |option: &str, level: &str| (option.to_owned(), level.to_owned());
        GameFacts {
            version: "test".into(),
            names: names(list).into_iter().map(|n| (n.clone(), !missing.contains(&n))).collect(),
            owners: BTreeMap::new(),
            options,
            presets: BTreeMap::from([(
                "high".into(),
                BTreeMap::from([level("lumen", "Medium"), level("Shadows", "Medium"), level("fog", "High")]),
            )]),
        }
    }

    #[test]
    fn says_why_an_entry_does_not_fit() {
        let list = Catalogue::built_in().unwrap();
        let mut facts = fitting(&list);
        let engine = |key: &str| Target::Ini {
            file: IniFile::Engine,
            section: SYSTEM_SETTINGS.into(),
            key: key.into(),
        };
        let menu = |option: &str| Target::Graphics { option: option.into() };
        assert_eq!(facts.problem(&engine("r.Fog"), "0"), None);
        assert_eq!(facts.problem(&menu("fog"), "off"), None);
        assert_eq!(facts.problem(&menu("Fog"), "Gone"), Some(Problem::Level("Fog.Gone".into())));
        assert_eq!(facts.problem(&menu("Gone"), "Low"), Some(Problem::Level("Gone.Low".into())));
        assert_eq!(facts.problem(&engine("r.Gone"), "0"), Some(Problem::Missing("r.Gone".into())));
        facts.owners.insert("r.fog".into(), "Fog".into());
        assert_eq!(facts.problem(&engine("r.Fog"), "0"), Some(Problem::Owned("Fog".into())));
        let profile = Target::Profile { variable: "r.Fog".into() };
        assert_eq!(facts.problem(&profile, "0"), None, "this way outranks the menu");
        assert_eq!(facts.preset_level("High", "Lumen"), Some("Medium"));
    }

    /// The whole catalogue against the installed game. `cargo test -- --ignored`
    #[test]
    #[ignore = "needs Borderlands 4"]
    fn the_catalogue_fits_the_installed_game() {
        let list = Catalogue::built_in().unwrap();
        let game = Game::find(None).unwrap();
        let data = tempfile::tempdir().unwrap();
        let facts = GameFacts::load(data.path(), &game, &list).unwrap();
        let mut problems = Vec::new();
        for tweak in &list.tweaks {
            for variant in &tweak.variants {
                for (target, to) in variant.steps(variant.input.as_ref().map(|i| i.start)).unwrap() {
                    problems.extend(facts.problem(&target, &to).map(|p| (&tweak.id, p)));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
        for myth in &list.myths {
            let known: Vec<_> = myth.missing.iter().filter(|n| facts.knows(n)).collect();
            assert!(known.is_empty(), "{}: {known:?} exist after all", myth.id);
        }
        assert!(["low", "medium", "high"].iter().all(|p| facts.preset_level(p, "Lumen").is_some()));
        let again = std::time::Instant::now();
        assert_eq!(GameFacts::load(data.path(), &game, &list).unwrap(), facts);
        assert!(again.elapsed().as_millis() < 500, "kept facts have to be quick: {:?}", again.elapsed());
    }
}
