//! A complete, tiny fake of Borderlands 4 that fits the built-in catalogue: for UI tests, screenshots and for working on
//! FrameHunter without the game. Nothing in it comes from the real game's files.

use std::collections::BTreeMap;
use std::path::Path;

use bl4_files::locate::{EXE, PAKS};

use crate::catalogue::Catalogue;
use crate::changes::{IniFile, Target, now};
use crate::measure::analysis::{Compile, Sample, analyse};
use crate::measure::frames::Frame;
use crate::measure::{Recording, Recordings};
use crate::mods::database::{Database, Entry};
use crate::mods::{ModAbout, hints::Hint};
use crate::{Error, Result, facts, files};

const LEVELS: [&str; 5] = ["low", "medium", "high", "veryhigh", "badass"];

/// `<root>/Game` and `<root>/Saved`.
pub fn fake_game(root: &Path) -> Result<()> {
    let list = Catalogue::built_in()?;
    let game = root.join("Game");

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
    // The program knows every name of the catalogue, but not those of the myths
    let missing: Vec<&String> = list.myths.iter().flat_map(|m| &m.missing).collect();
    let mut names: Vec<String> = facts::names(&list).into_iter().filter(|n| !missing.contains(&n)).collect();
    names.push("r.Fake".into());
    names.extend(options.keys().map(|option| format!("r.Fake.{option}")));
    let constants = names.iter().flat_map(|n| n.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    files::write(&game.join(EXE), &bl4_files::exe::build(&constants.collect::<Vec<u8>>()))?;

    let config: [(&str, &[u8]); 2] = [
        ("OakGame/Config/DefaultEngine.ini", b"[SystemSettings]\nr.Fake=1\n"),
        ("OakGame/Config/DefaultDeviceProfiles.ini", profiles.as_bytes()),
    ];
    let (old, new) = (vec![3; 5 << 20], vec![4; 2 << 20]);
    let voice = vec![5; 3 << 20];
    game_pak(&game, "pakchunk0-Windows_0_P", &config, &[([1; 12], &old), ([2; 12], &new)])?;
    game_pak(&game, "pakchunk0-Windows_23_P", &config, &[([1; 12], &new)])?;
    for (chunk, language) in [(3, "English(US)"), (11, "French(France)"), (12, "German"), (13, "Italian")] {
        let path = format!("OakGame/Content/WwiseAudio/Media/{language}/1000023045.wem");
        game_pak(&game, &format!("pakchunk{chunk}-Windows_0_P"), &[(&path, &voice)], &[])?;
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

fn game_pak(game: &Path, name: &str, files: &[(&str, &[u8])], chunks: &[([u8; 12], &[u8])]) -> Result<()> {
    let (utoc, ucas) = bl4_files::toc::build(chunks);
    let pak = bl4_files::pak::build("../../../", files);
    for (ext, data) in [("pak", pak), ("utoc", utoc), ("ucas", ucas)] {
        files::write(&game.join(PAKS).join(format!("{name}.{ext}")), &data)?;
    }
    Ok(())
}

/// What a user has after some days, next to the fake game: two recordings, a loaded mod database, a downloaded mod in
/// `<root>/Downloads`, the lines of a tweak package, a crash. `data`: the app's own folder.
pub fn fake_days(root: &Path, data: &Path) -> Result<()> {
    let package = "; Ultimate Engine.ini\r\n[SystemSettings]\r\nr.UseAsyncShaderPrecompilation=1\r\n\
        r.ParallelShaderCompile=1\r\nr.Fake=1\r\nr.Fake.Fog=0\r\ngbx.Wind.Active=1\r\n";
    let saved = root.join("Saved");
    files::write(&saved.join("Config/Windows").join(IniFile::Engine.file_name()), package.as_bytes())?;
    let crash = "<FGenericCrashContext><RuntimeProperties><CrashType>Crash</CrashType><ErrorMessage>Out of video memory \
        trying to allocate a rendering resource.</ErrorMessage><SecondsSinceStart>4521</SecondsSinceStart>\
        </RuntimeProperties></FGenericCrashContext>";
    files::write(&saved.join("Crashes/UECC-Windows-1/CrashContext.runtime-xml"), crash.as_bytes())?;
    let recordings = Recordings::new(data);
    let start = now() - 86_400;
    for (id, note, frame, hitch_every) in
        [(start, "Vorher", 21.0, 550), (start + 3600, "Nachher", 14.0, 2600)]
    {
        recordings.save(&recording(id, note, frame, hitch_every))?;
    }
    let entry = |id: &str, name: &str, text: &str, category: &str, hints: Vec<Hint>| Entry {
        id: id.into(),
        name: name.into(),
        about: ModAbout {
            version: Some("1.2".into()),
            authors: Some("Ann".into()),
            text: Some(text.into()),
            coop: Some("ClientSide".into()),
            hints,
            ..ModAbout::default()
        },
        categories: vec![category.into()],
        page: format!("https://github.com/example/{id}"),
        download: (id != "PageOnly").then(|| format!("https://github.com/example/{id}/raw/main/{id}.sdkmod")),
    };
    let database = Database {
        loaded: now(),
        entries: vec![
            entry("LootFilter", "Loot Filter", "Hides white guns on the ground.", "loot", Vec::new()),
            entry("PageOnly", "Only a Page", "Has no file to load.", "utility", vec![Hint::Internet]),
        ],
    };
    let text = serde_json::to_vec(&database).map_err(|e| Error::Invalid(e.to_string()))?;
    files::write(&data.join("mod-database.json"), &text)?;
    let pak = bl4_files::pak::build(
        "../../../",
        &[("Engine/Content/_NCS/Nexus-Data-TimeOfDayCycle120.ncs", b"fog")],
    );
    files::write(&root.join("Downloads/Less Fog-268-1-2-1760000000.pak"), &pak)
}

/// Four minutes of play, made up: usual frames, slower fights, hitches of every kind.
fn recording(id: i64, note: &str, usual: f32, hitch_every: usize) -> Recording {
    let (mut frames, mut samples, mut compiles) = (Vec::new(), Vec::new(), Vec::new());
    let (mut at, mut i) = (0.0f64, 0usize);
    while at < 240_000.0 {
        i += 1;
        let fight = if (at / 30_000.0) as usize % 4 == 3 { 1.3 } else { 1.0 };
        let mut time = usual * fight * (0.97 + (i * 37 % 100) as f32 * 0.0006);
        let (mut cpu, mut gpu) = (time * 0.7, time * 0.8);
        if i % hitch_every == 0 {
            time = 60.0 + (i / hitch_every * 53 % 190) as f32;
            (cpu, gpu) = (time * 0.9, time * 0.2);
            if i / hitch_every % 3 != 0 {
                compiles.push(Compile { from: at + 5.0, to: at + f64::from(time) - 4.0 });
            } else if i / hitch_every % 2 == 0 {
                gpu = time * 0.9;
            }
        }
        at += f64::from(time);
        frames.push(Frame { at, time, cpu, gpu });
        if samples.len() < (at / 1000.0) as usize {
            samples.push(Sample {
                at,
                game_in_front: true,
                chip_memory_used_mb: 6400,
                memory_free_mb: 7000,
                ..Sample::default()
            });
        }
    }
    let analysis = analyse(&frames, &samples, Some(&compiles), 8192, Some(144));
    Recording { id, note: Some(note.into()), build: Some("26007962".into()), switches: Vec::new(), analysis }
}

#[cfg(test)]
mod tests {
    use bl4_files::locate::Install;

    use super::*;
    use crate::facts::GameFacts;
    use crate::game::Game;

    #[test]
    fn the_fake_days_can_be_read_again() {
        let root = tempfile::tempdir().unwrap();
        fake_days(root.path(), root.path()).unwrap();
        let all = Recordings::new(root.path()).all();
        assert_eq!(all.len(), 2);
        assert!(
            all[1].analysis.hitches.len() > 10 && all[1].analysis.limit.is_some(),
            "{:?}",
            all[1].analysis.stats
        );
        assert_eq!(crate::mods::database::kept(root.path()).unwrap().entries.len(), 2);
    }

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
