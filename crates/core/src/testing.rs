//! A complete, tiny fake of Borderlands 4 that fits the built-in catalogue: for UI tests, screenshots and for working on
//! FrameHunter without the game. Nothing in it comes from the real game's files.

use std::collections::BTreeMap;
use std::path::Path;

use bl4_files::locate::{EXE, PAKS};

use crate::catalogue::Catalogue;
use crate::changes::Target;
use crate::{Result, facts, files};

const LEVELS: [&str; 5] = ["low", "medium", "high", "veryhigh", "badass"];

/// `<root>/Game` and `<root>/Saved`.
pub fn fake_game(root: &Path) -> Result<()> {
    let list = Catalogue::built_in()?;
    let game = root.join("Game");
    let mut constants = Vec::new();
    let missing: Vec<&String> = list.myths.iter().flat_map(|m| &m.missing).collect();
    for name in facts::names(&list).iter().filter(|n| !missing.contains(n)) {
        constants.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    files::write(&game.join(EXE), &bl4_files::exe::build(&constants))?;

    // Every option of the menu with every level the catalogue uses
    let mut options: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for step in list.tweaks.iter().flat_map(|t| &t.variants).flat_map(|v| &v.steps) {
        if let Some(Target::Graphics { option }) = step.target() {
            let levels = options.entry(option).or_default();
            for level in [step.to.as_str(), "VeryHigh"] {
                if !levels.iter().any(|l| l == level) {
                    levels.push(level.to_owned());
                }
            }
        }
    }
    let mut profiles = String::new();
    for (option, levels) in &options {
        for (i, level) in levels.iter().enumerate() {
            profiles
                .push_str(&format!("[{option}.{level} DeviceProfileFragment]\n+CVars=r.Fake.{option}={i}\n"));
        }
    }
    for preset in LEVELS {
        profiles.push_str(&format!("[Windows@{preset} DeviceProfile]\nBaseProfileName=Windows\n"));
        for option in options.keys().filter(|o| !["Textures", "Upscaling"].contains(&o.as_str())) {
            profiles.push_str(&format!("+FragmentIncludes={option}.VeryHigh\n"));
        }
    }
    let pak = bl4_files::pak::build(
        "../../../",
        &[
            ("OakGame/Config/DefaultEngine.ini", b"[SystemSettings]\nr.Fake=1\n"),
            ("OakGame/Config/DefaultDeviceProfiles.ini", profiles.as_bytes()),
        ],
    );
    for (ext, data) in [("pak", pak.as_slice()), ("utoc", b"toc"), ("ucas", b"cas")] {
        files::write(&game.join(PAKS).join(format!("pakchunk0-Windows_23_P.{ext}")), data)?;
    }

    let saved = root.join("Saved");
    let menu = "[/Script/OakGame.OakUIGameUserSettings]\r\nActiveGraphicsPreset=veryhigh\r\n\
        IsFrameGenerationEnabled=True\r\nGraphicsSettings=((\"Textures\", \"High\"),(\"Upscaling\", \"FullResolution\"))\r\n";
    files::write(&saved.join("Config/Windows/GameUserSettings.ini"), menu.as_bytes())?;
    for (name, size) in [("1", 9000), ("2", 21_000), ("profile", 14_000)] {
        let path = format!("SaveGames/76500000000000000/Profiles/client/{name}.sav");
        files::write(&saved.join(path), &vec![7; size])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use bl4_files::locate::Install;

    use super::*;
    use crate::facts::GameFacts;
    use crate::game::Game;

    #[test]
    fn the_fake_game_fits_the_catalogue() {
        let root = tempfile::tempdir().unwrap();
        fake_game(root.path()).unwrap();
        let install = Install::from_folder(&root.path().join("Game")).unwrap();
        let game = Game { install, saved: root.path().join("Saved") };
        let list = Catalogue::built_in().unwrap();
        let facts = GameFacts::load(&root.path().join("data"), &game, &list).unwrap();
        for tweak in &list.tweaks {
            for variant in &tweak.variants {
                for (target, to) in variant.steps(variant.input.as_ref().map(|i| i.start)).unwrap() {
                    assert_eq!(facts.problem(&target, &to), None, "{}", tweak.id);
                }
            }
        }
        assert_eq!(facts.preset_level("veryhigh", "Lumen"), Some("VeryHigh"));
        assert!(!facts.knows("r.UseFastIntersect"));
    }
}
