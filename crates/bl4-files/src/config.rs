//! The game's own configuration: which value a console variable has out of the box and which menu option sets it.

use std::collections::BTreeMap;

use crate::Result;
use crate::ini::Ini;
use crate::layers::GamePaks;

/// In the order Unreal applies them; a later file wins.
const ENGINE: [&str; 5] = [
    "Engine/Config/BaseEngine.ini",
    "Engine/Config/Windows/BaseWindowsEngine.ini",
    "OakGame/Config/DefaultEngine.ini",
    "Engine/Config/Windows/WindowsEngine.ini",
    "OakGame/Config/Windows/WindowsEngine.ini",
];
const PROFILES: [&str; 3] = [
    "Engine/Config/BaseDeviceProfiles.ini",
    "OakGame/Config/DefaultDeviceProfiles.ini",
    "OakGame/Config/Windows/WindowsDeviceProfiles.ini",
];
const SCALABILITY: [&str; 2] = ["Engine/Config/BaseScalability.ini", "OakGame/Config/DefaultScalability.ini"];
/// Lower priority first.
const SECTIONS: [&str; 5] = [
    "/Script/Engine.RendererSettings",
    "/Script/Engine.StreamingSettings",
    "/Script/Engine.GarbageCollectionSettings",
    "SystemSettings",
    "ConsoleVariables",
];
const FRAGMENT: &str = " DeviceProfileFragment";
const PROFILE: &str = " DeviceProfile";
/// The profile of a normal PC.
const DESKTOP: &str = "Windows";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Variable {
    /// Spelled as in the game's files.
    pub name: String,
    /// Value and file it comes from.
    pub default: Option<(String, String)>,
    /// Set by the graphics menu: these beat the user's Engine.ini.
    pub levels: Vec<Level>,
    /// Set for every normal PC, with the same rank as the menu.
    pub profile: Option<String>,
    /// Set by a quality group such as `EffectsQuality`: Engine.ini beats these.
    pub scalability: Vec<Level>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    pub option: String,
    pub level: String,
    pub value: String,
}

impl Level {
    /// Groups that only handhelds or nobody uses; they do not decide anything on a normal PC.
    pub fn applies_to_desktops(&self) -> bool {
        !["PlatformMisc", "GlobalSignedDistanceField", "RayTracing"]
            .iter()
            .any(|unused| self.option.eq_ignore_ascii_case(unused))
    }
}

/// Level name -> variable -> value.
pub type Levels = Vec<(String, Vec<(String, String)>)>;

#[derive(Debug, Clone, Default)]
pub struct GameConfig {
    variables: BTreeMap<String, Variable>,
    options: Vec<(String, Levels)>,
    presets: Vec<(String, Vec<(String, String)>)>,
}

impl GameConfig {
    pub fn load(paks: &GamePaks) -> Result<Self> {
        let wanted: Vec<String> = ENGINE
            .iter()
            .chain(&PROFILES)
            .chain(&SCALABILITY)
            .map(|path| path.to_ascii_lowercase())
            .collect();
        let found = paks.newest(|path| wanted.iter().any(|w| w.eq_ignore_ascii_case(path)))?;
        let mut files = BTreeMap::new();
        for (path, file) in found {
            files.insert(path, Ini::parse(&file.read()?));
        }
        Ok(Self::from_files(|path| files.get(&path.to_ascii_lowercase())))
    }

    fn from_files<'a>(file: impl Fn(&str) -> Option<&'a Ini>) -> Self {
        let mut config = Self::default();
        for section in SECTIONS {
            for path in ENGINE {
                for (key, value) in file(path).map(|ini| ini.entries(section)).unwrap_or_default() {
                    if !key.starts_with(['+', '-', '.', '!', '@']) {
                        let short = path.rsplit('/').next().unwrap_or(path).to_owned();
                        config.variable_mut(key).default = Some((value.to_owned(), short));
                    }
                }
            }
        }
        for path in SCALABILITY {
            let Some(ini) = file(path) else { continue };
            for section in ini.sections() {
                let Some((group, level)) = section.split_once('@') else { continue };
                for (key, value) in ini.entries(section) {
                    config.variable_mut(key).scalability.push(Level {
                        option: group.to_owned(),
                        level: level.to_owned(),
                        value: value.to_owned(),
                    });
                }
            }
        }
        for path in PROFILES {
            let Some(ini) = file(path) else { continue };
            for section in ini.sections() {
                config.read_profile(section, &ini.entries(section));
            }
        }
        config
    }

    fn read_profile(&mut self, section: &str, entries: &[(&str, &str)]) {
        let variables = entries.iter().filter_map(|(key, value)| {
            let key = key.trim_start_matches('+');
            key.eq_ignore_ascii_case("CVars").then(|| value.split_once('='))?
        });
        if let Some(name) = section.strip_suffix(FRAGMENT) {
            let Some((option, level)) = name.split_once('.') else { return };
            for (variable, value) in variables {
                let (variable, value) = (variable.trim(), value.trim());
                self.remember_level(option, level, variable, value);
            }
        } else if let Some(name) = section.strip_suffix(PROFILE) {
            if name.eq_ignore_ascii_case(DESKTOP) {
                for (variable, value) in variables {
                    self.variable_mut(variable.trim()).profile = Some(value.trim().to_owned());
                }
            }
            if let Some((DESKTOP, preset)) = name.split_once('@') {
                let parts = entries.iter().filter_map(|(key, value)| {
                    let key = key.trim_start_matches('+');
                    let (option, level) = value.split_once('.')?;
                    key.eq_ignore_ascii_case("FragmentIncludes")
                        .then(|| (option.to_owned(), level.to_owned()))
                });
                self.presets.push((preset.to_owned(), parts.collect()));
            }
        }
    }

    fn remember_level(&mut self, option: &str, level: &str, variable: &str, value: &str) {
        let spelled = self.variable_mut(variable);
        let same = |l: &Level| l.option.eq_ignore_ascii_case(option) && l.level.eq_ignore_ascii_case(level);
        if let Some(known) = spelled.levels.iter_mut().find(|l| same(l)) {
            known.value = value.to_owned();
        } else {
            spelled.levels.push(Level { option: option.into(), level: level.into(), value: value.into() });
        }
        let at = self.options.iter().position(|(name, _)| name.eq_ignore_ascii_case(option)).unwrap_or_else(
            || {
                self.options.push((option.to_owned(), Vec::new()));
                self.options.len() - 1
            },
        );
        let levels = &mut self.options[at].1;
        let at = levels.iter().position(|(name, _)| name.eq_ignore_ascii_case(level)).unwrap_or_else(|| {
            levels.push((level.to_owned(), Vec::new()));
            levels.len() - 1
        });
        let values = &mut levels[at].1;
        match values.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(variable)) {
            Some(known) => known.1 = value.to_owned(),
            None => values.push((variable.to_owned(), value.to_owned())),
        }
    }

    fn variable_mut(&mut self, name: &str) -> &mut Variable {
        self.variables
            .entry(name.to_ascii_lowercase())
            .or_insert_with(|| Variable { name: name.to_owned(), ..Variable::default() })
    }

    pub fn variable(&self, name: &str) -> Option<&Variable> {
        self.variables.get(&name.to_ascii_lowercase())
    }

    /// Menu options with their levels, in the order of the game's files.
    pub fn options(&self) -> &[(String, Levels)] {
        &self.options
    }

    /// `low`, `medium` … with the level of each option.
    pub fn presets(&self) -> &[(String, Vec<(String, String)>)] {
        &self.presets
    }
}

/// `1`, `1.0`, `1.0f` and `True` mean the same to Unreal.
pub fn same_value(a: &str, b: &str) -> bool {
    fn plain(value: &str) -> String {
        let value = value.trim().trim_matches('"').to_ascii_lowercase();
        match value.as_str() {
            "true" | "on" | "yes" => return "1".into(),
            "false" | "off" | "no" => return "0".into(),
            _ => {}
        }
        let number = value.strip_suffix('f').unwrap_or(&value);
        number.parse::<f64>().map_or(value.clone(), |n| n.to_string())
    }
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> GameConfig {
        let engine = Ini::parse(
            b"[/Script/Engine.RendererSettings]\nr.RayTracing=False\nr.Both=1\n+List=x\n[SystemSettings]\nr.Both=2\n",
        );
        let windows = Ini::parse(b"[ConsoleVariables]\nr.AllowHDR=1\n");
        let scalability = Ini::parse(b"[EffectsQuality@0]\nr.EmitterSpawnRateScale=0.125 ; few\n");
        let profiles = Ini::parse(
            b"[Fog.Low DeviceProfileFragment]\n+CVARs=r.VolumetricFog=1\n+CVars=r.VolumetricFog.GridPixelSize=64\n\
              [Fog.High DeviceProfileFragment]\n+CVars=r.VolumetricFog.GridPixelSize=16 ; fine\n",
        );
        let desktop = Ini::parse(
            b"[Windows DeviceProfile]\n+CVars=r.GTSyncType=2\n[Windows@low DeviceProfile]\nBaseProfileName=Windows\n\
              +FragmentIncludes=fog.Low\n[Windows_Handheld DeviceProfile]\n+CVars=r.GTSyncType=9\n\
              [fog.low DeviceProfileFragment]\n+CVars=r.volumetricfog=0\n",
        );
        GameConfig::from_files(|path| match path {
            "OakGame/Config/DefaultEngine.ini" => Some(&engine),
            "OakGame/Config/Windows/WindowsEngine.ini" => Some(&windows),
            "Engine/Config/BaseScalability.ini" => Some(&scalability),
            "OakGame/Config/DefaultDeviceProfiles.ini" => Some(&profiles),
            "OakGame/Config/Windows/WindowsDeviceProfiles.ini" => Some(&desktop),
            _ => None,
        })
    }

    #[test]
    fn knows_defaults_and_who_sets_a_variable() {
        let config = config();
        let default = |name: &str| config.variable(name).unwrap().default.clone().unwrap().0;
        assert_eq!(default("R.raytracing"), "False");
        assert_eq!(default("r.Both"), "2", "SystemSettings outranks project settings");
        assert_eq!(default("r.AllowHDR"), "1");
        assert!(config.variable("List").is_none());
        let grid = config.variable("r.VolumetricFog.GridPixelSize").unwrap();
        assert_eq!(grid.default, None);
        assert_eq!(grid.levels.iter().map(|l| l.value.as_str()).collect::<Vec<_>>(), ["64", "16"]);
        assert_eq!(
            config.variable("r.GTSyncType").unwrap().profile.as_deref(),
            Some("2"),
            "not the handheld's"
        );
        assert_eq!(config.variable("r.EmitterSpawnRateScale").unwrap().scalability[0].value, "0.125");
    }

    #[test]
    fn later_files_change_a_level_instead_of_doubling_it() {
        let config = config();
        let fog = config.variable("r.VolumetricFog").unwrap();
        assert_eq!(fog.levels.len(), 1);
        assert_eq!(fog.levels[0].value, "0");
        assert_eq!(config.options().len(), 1);
        assert_eq!(
            config.options()[0].1.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(),
            ["Low", "High"]
        );
        assert_eq!(config.presets(), [("low".into(), vec![("fog".into(), "Low".into())])]);
    }

    #[test]
    fn compares_values_like_unreal() {
        for (a, b) in
            [("1", "True"), ("0.50", ".5"), ("32.0f", "32"), ("off", "0"), ("-1", "-1.0"), ("abc", "ABC")]
        {
            assert!(same_value(a, b), "{a} {b}");
        }
        for (a, b) in [("1", "0"), ("2", "True"), ("", "0")] {
            assert!(!same_value(a, b), "{a} {b}");
        }
    }
}
