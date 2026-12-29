//! What the lines of other tools are worth in this version of the game: many of them do nothing at all.

use bl4_files::config::{GameConfig, same_value};
use bl4_files::exe::ExeNames;
use bl4_files::layers::GamePaks;
use serde::Serialize;
use ts_rs::TS;

use crate::changes::{Cleaning, Engine, ForeignLine, INPUT_SETTINGS, IniFile};
use crate::game::Game;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "LineVerdict.ts")]
pub enum LineVerdict {
    /// The program does not know the name: the line does nothing.
    Unknown,
    /// The graphics menu or the game's own profile sets it with a higher rank: the line does nothing.
    Overruled,
    /// The game has this value anyway: the line does nothing.
    SameAsGame,
    /// It can have an effect.
    Works,
    /// A setting that cannot be looked up.
    CannotTell,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "JudgedLine.ts")]
pub struct JudgedLine {
    #[serde(flatten)]
    pub line: ForeignLine,
    pub verdict: LineVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Leftovers.ts")]
pub struct Leftovers {
    pub lines: Vec<JudgedLine>,
    /// Taken out earlier; each one can be put back.
    pub cleanings: Vec<Cleaning>,
}

/// Takes a second or two when there is something to judge: the game's program and configuration are read for it.
pub fn look(engine: &Engine, game: &Game) -> Result<Leftovers> {
    let lines = engine.foreign()?;
    let verdicts = if lines.is_empty() { Vec::new() } else { judge(&lines, game)? };
    let lines = lines.into_iter().zip(verdicts).map(|(line, verdict)| JudgedLine { line, verdict }).collect();
    Ok(Leftovers { lines, cleanings: engine.cleanings().to_vec() })
}

fn judge(lines: &[ForeignLine], game: &Game) -> Result<Vec<LineVerdict>> {
    let broken = |_| Error::Invalid("reading the game was cut off".into());
    let (exe, config) = std::thread::scope(|scope| {
        let config = scope.spawn(|| GamePaks::scan(&game.install.paks()).and_then(|p| GameConfig::load(&p)));
        (ExeNames::open(&game.install.exe()), config.join())
    });
    let (exe, config) = (&exe?, config.map_err(broken)??);
    // A name that does not exist means one look through all constants: packages bring hundreds of them
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        let parts: Vec<_> = lines
            .chunks(lines.len().div_ceil(threads).max(1))
            .map(|part| scope.spawn(move || part.iter().map(|l| exe.contains(&l.name)).collect::<Vec<_>>()))
            .collect();
        let mut known = Vec::with_capacity(lines.len());
        for part in parts {
            known.extend(part.join().map_err(broken)?);
        }
        Ok(lines.iter().zip(known).map(|(line, known)| verdict(line, known, &config)).collect())
    })
}

fn verdict(line: &ForeignLine, known: bool, config: &GameConfig) -> LineVerdict {
    let is_variable = line.name.contains('.');
    let is_input = line.file == IniFile::Input && line.section.eq_ignore_ascii_case(INPUT_SETTINGS);
    if !is_variable && !is_input || line.name.len() < 3 {
        return LineVerdict::CannotTell;
    }
    if !known {
        return LineVerdict::Unknown;
    }
    let variable = config.variable(&line.name);
    match line.file {
        IniFile::Engine => {
            let Some(variable) = variable else { return LineVerdict::Works };
            if variable.profile.is_some() || variable.levels.iter().any(|l| l.applies_to_desktops()) {
                LineVerdict::Overruled
            } else if variable.default.as_ref().is_some_and(|(value, _)| same_value(value, &line.value)) {
                LineVerdict::SameAsGame
            } else {
                LineVerdict::Works
            }
        }
        IniFile::DeviceProfiles | IniFile::Input => LineVerdict::Works,
        IniFile::Scalability | IniFile::GameUserSettings => LineVerdict::CannotTell,
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use bl4_files::locate::Install;

    use super::*;
    use crate::outside::Nothing;

    #[test]
    fn says_what_each_line_is_worth() {
        let root = tempfile::tempdir().unwrap();
        crate::testing::fake_game(root.path()).unwrap();
        let game = Game {
            install: Install::from_folder(&root.path().join("Game")).unwrap(),
            saved: root.path().join("Saved"),
        };
        let write = |name: &str, text: &str| std::fs::write(game.config().join(name), text).unwrap();
        let engine = Engine::open(&root.path().join("Data"), &game.config(), Box::new(Nothing)).unwrap();
        assert!(look(&engine, &game).unwrap().lines.is_empty());

        write(
            "Engine.ini",
            "[SystemSettings]\nr.NoSuchThing=1\nr.Fake=1.0\nr.Fake.Fog=3\ngbx.Critters.Enabled=0\n\
             [Core.Log]\nLogTemp=off\n",
        );
        write("DeviceProfiles.ini", "[Windows DeviceProfile]\n+CVars=r.Fake.Fog=3\n");
        write("Scalability.ini", "[ShadowQuality@3]\nr.Fake=2\nr.NoSuchThing=2\n");
        use LineVerdict::*;
        let expected = [Unknown, SameAsGame, Overruled, Works, CannotTell, Works, CannotTell, Unknown];
        let found = look(&engine, &game).unwrap();
        assert_eq!(found.lines.iter().map(|l| l.verdict).collect::<Vec<_>>(), expected, "{found:#?}");
    }
}
