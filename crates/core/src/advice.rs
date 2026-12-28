//! Which optimizations fit this PC, this version of the game and the user's goal.

use std::collections::BTreeMap;

use bl4_files::config::same_value;
use serde::Serialize;
use ts_rs::TS;

use crate::Result;
use crate::catalogue::{Catalogue, Choice, Goal, Need, Tweak, Variant};
use crate::changes::{Engine, IniFile, MENU_SETTINGS, Record, SwitchState, Target};
use crate::facts::{GameFacts, Problem};
use crate::pc::{Maker, Pc};

/// Everything a piece of advice rests on.
#[derive(Clone, Copy)]
pub struct Situation<'a> {
    pub list: &'a Catalogue,
    pub facts: &'a GameFacts,
    pub pc: &'a Pc,
    pub engine: &'a Engine,
}

/// Something that speaks against an entry right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Hurdle.ts")]
pub enum Hurdle {
    /// Meant for another kind of PC or another situation.
    NotForThisPc,
    /// No longer fits the installed version of the game: paused.
    Paused(Problem),
    /// The game writes its menu file at the first start; until then there is nothing to change.
    StartGameFirst,
}

/// State of one entry of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Entry.ts")]
pub struct Entry {
    pub tweak: String,
    /// `None` = off.
    pub state: Option<SwitchState>,
    /// What is on. `None` although it is on = an older version of this switch.
    pub chosen: Option<Choice>,
    /// Present level, for options of the graphics menu.
    pub now: Option<String>,
    pub hurdle: Option<Hurdle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Proposal.ts")]
pub struct Proposal {
    pub choice: Choice,
    /// Proven well enough to be ticked from the start; everything else is an experiment.
    pub solid: bool,
    pub now: Option<String>,
}

/// What the autopilot proposes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Advice.ts")]
pub struct Advice {
    pub goal: Goal,
    pub proposals: Vec<Proposal>,
    /// Part of the goal, and already as good or better.
    pub already: Vec<String>,
    pub hurdles: BTreeMap<String, Hurdle>,
}

impl Situation<'_> {
    pub fn overview(&self) -> Result<Vec<Entry>> {
        let states = self.engine.states()?;
        self.list
            .tweaks
            .iter()
            .map(|tweak| {
                let state = states.get(&tweak.id).copied();
                Ok(Entry {
                    tweak: tweak.id.clone(),
                    state,
                    chosen: state.and_then(|_| tweak.chosen(&self.records(tweak))),
                    now: self.level_now(tweak)?,
                    hurdle: self.hurdle(tweak, tweak.variants.first())?,
                })
            })
            .collect()
    }

    pub fn advise(&self, goal: Goal) -> Result<Advice> {
        let mut advice =
            Advice { goal, proposals: Vec::new(), already: Vec::new(), hurdles: BTreeMap::new() };
        for tweak in self.list.tweaks.iter().filter(|t| !t.outside) {
            let Some(wanted) = tweak.goals.get(goal) else { continue };
            let variant = match wanted {
                "auto" => tweak.variants.iter().find(|v| self.fits(&v.when).unwrap_or(false)),
                id => tweak.variant(id),
            };
            if let Some(hurdle) = self.hurdle(tweak, variant)? {
                advice.hurdles.insert(tweak.id.clone(), hurdle);
                continue;
            }
            let Some(variant) = variant else { continue };
            if self.is_there(variant)? {
                advice.already.push(tweak.id.clone());
                continue;
            }
            advice.proposals.push(Proposal {
                choice: Choice {
                    tweak: tweak.id.clone(),
                    variant: variant.id.clone(),
                    value: variant.input.as_ref().map(|input| input.start),
                },
                solid: tweak.evidence.is_solid(),
                now: self.level_now(tweak)?,
            });
        }
        Ok(advice)
    }

    fn records(&self, tweak: &Tweak) -> Vec<&Record> {
        self.engine.records().iter().filter(|r| r.switch == tweak.id).collect()
    }

    fn hurdle(&self, tweak: &Tweak, variant: Option<&Variant>) -> Result<Option<Hurdle>> {
        let Some(variant) = variant.filter(|_| self.fits(&tweak.needs).unwrap_or(false)) else {
            return Ok(Some(Hurdle::NotForThisPc));
        };
        let steps = variant.steps(variant.input.as_ref().map(|input| input.start)).unwrap_or_default();
        if let Some(problem) = steps.iter().find_map(|(target, to)| self.facts.problem(target, to)) {
            return Ok(Some(Hurdle::Paused(problem)));
        }
        let in_menu = steps.iter().any(|(target, _)| target.file() == Some(IniFile::GameUserSettings));
        Ok((in_menu && !self.engine.has_menu_file()).then_some(Hurdle::StartGameFirst))
    }

    /// `None` = the PC does not tell.
    fn fits(&self, needs: &[Need]) -> Option<bool> {
        let mut all = true;
        for need in needs {
            all &= match need {
                Need::Nvidia => self.pc.main_chip()?.maker == Maker::Nvidia,
                Need::VramBelow(gb) => {
                    let memory = self.pc.main_chip()?.memory_mb;
                    memory > 0 && memory < u64::from(*gb) * 1024
                }
                Need::ScreenFrom(lines) => self.pc.screen?.height >= *lines,
                Need::TwoChips => self.pc.chips.len() >= 2,
                Need::FrameGeneration => self.frame_generation().ok()?,
            };
        }
        Some(all)
    }

    fn frame_generation(&self) -> Result<bool> {
        let flag = self.menu_value("IsFrameGenerationEnabled")?;
        let level = self.level("FrameGeneration")?;
        Ok(flag.is_some_and(|v| same_value(&v, "True"))
            || level.is_some_and(|l| !l.eq_ignore_ascii_case("Disabled")))
    }

    fn menu_value(&self, key: &str) -> Result<Option<String>> {
        let section = MENU_SETTINGS.into();
        self.engine.current(&Target::Ini { file: IniFile::GameUserSettings, section, key: key.into() })
    }

    /// The user's own choice in the menu, otherwise what the active preset says.
    fn level(&self, option: &str) -> Result<Option<String>> {
        if let Some(level) = self.engine.current(&Target::Graphics { option: option.into() })? {
            return Ok(Some(level));
        }
        let preset = self.menu_value("ActiveGraphicsPreset")?;
        Ok(preset.and_then(|p| self.facts.preset_level(p.trim_matches('"'), option).map(str::to_owned)))
    }

    fn level_now(&self, tweak: &Tweak) -> Result<Option<String>> {
        let option = tweak.variants.iter().flat_map(|v| &v.steps).find_map(|step| match step.target() {
            Some(Target::Graphics { option }) => Some(option),
            _ => None,
        });
        option.map_or(Ok(None), |option| self.level(&option))
    }

    /// Whether everything a variant wants is there already. A menu option may also be lower than wanted.
    fn is_there(&self, variant: &Variant) -> Result<bool> {
        for (target, to) in variant.steps(variant.input.as_ref().map(|i| i.start)).unwrap_or_default() {
            let there = match &target {
                Target::Graphics { option } => {
                    self.level(option)?.is_some_and(|now| match (rank(&now), rank(&to)) {
                        (Some(now), Some(to)) => now <= to,
                        _ => now.eq_ignore_ascii_case(&to),
                    })
                }
                _ => self.engine.current(&target)?.is_some_and(|now| same_value(&now, &to)),
            };
            if !there {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Order of the levels inside one menu option, the cheapest first.
fn rank(level: &str) -> Option<usize> {
    const RANKS: [&[&str]; 7] = [
        &["off", "disabled"],
        &["staticonly", "ultraperformance"],
        &["verylow", "performance", "near"],
        &["low", "balanced"],
        &["medium", "quality"],
        &["high", "ultraquality", "far", "enabled"],
        &["veryhigh", "fullresolution"],
    ];
    RANKS.iter().position(|names| names.iter().any(|name| name.eq_ignore_ascii_case(level)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::changes::{Outside, SystemSetting};
    use crate::facts;
    use crate::pc::{Chip, Screen};

    struct Nothing;

    impl Outside for Nothing {
        fn read(&self, _: SystemSetting) -> Result<Option<String>> {
            Ok(None)
        }

        fn write(&self, _: SystemSetting, _: Option<&str>) -> Result<()> {
            Ok(())
        }
    }

    fn pc(memory_mb: u64, height: u32) -> Pc {
        let chip = Chip {
            name: "Test".into(),
            maker: Maker::Nvidia,
            memory_mb,
            driver: None,
            driver_date: None,
            scheduling: None,
        };
        let screen = Screen { width: 1920, height, hertz: 60, best_hertz: 60 };
        Pc { chips: vec![chip], screen: Some(screen), ..Pc::default() }
    }

    struct World {
        dir: tempfile::TempDir,
        list: Catalogue,
        facts: GameFacts,
    }

    impl World {
        fn new(menu: Option<&str>) -> Self {
            let dir = tempfile::tempdir().unwrap();
            if let Some(menu) = menu {
                std::fs::write(dir.path().join("GameUserSettings.ini"), menu).unwrap();
            }
            let list = Catalogue::built_in().unwrap();
            let facts = facts::tests::fitting(&list);
            Self { dir, list, facts }
        }

        fn engine(&self) -> Engine {
            let config: &Path = self.dir.path();
            Engine::open(&config.join("data"), config, Box::new(Nothing)).unwrap()
        }

        fn advise(&self, pc: &Pc, goal: Goal) -> Advice {
            let engine = self.engine();
            Situation { list: &self.list, facts: &self.facts, pc, engine: &engine }.advise(goal).unwrap()
        }
    }

    const MENU: &str = "[/Script/OakGame.OakUIGameUserSettings]\nActiveGraphicsPreset=High\n\
        IsFrameGenerationEnabled=False\nGraphicsSettings=((\"Shadows\", \"VeryHigh\"),(\"Reflections\", \"Low\"))\n";

    fn variant<'a>(advice: &'a Advice, tweak: &str) -> Option<&'a str> {
        advice.proposals.iter().find(|p| p.choice.tweak == tweak).map(|p| p.choice.variant.as_str())
    }

    #[test]
    fn proposes_only_what_brings_something() {
        let world = World::new(Some(MENU));
        let advice = world.advise(&pc(8192, 1080), Goal::Smooth);
        assert!(advice.already.contains(&"lighting".into()), "the preset is at Medium: {advice:#?}");
        assert_eq!(variant(&advice, "shadows"), Some("medium"), "the user's own choice beats the preset");
        assert!(advice.already.contains(&"reflections".into()), "Low is less than High, never raise it");
        assert_eq!(variant(&advice, "textures"), Some("low"), "8 GB");
        assert_eq!(advice.hurdles.get("frame-generation-menus"), Some(&Hurdle::NotForThisPc));
        assert!(advice.proposals.iter().all(|p| !world.list.tweak(&p.choice.tweak).unwrap().outside));
    }

    #[test]
    fn fits_the_pc() {
        let world = World::new(Some(&MENU.replace("Enabled=False", "Enabled=True")));
        let of = |memory, height, goal, tweak| {
            variant(&world.advise(&pc(memory, height), goal), tweak).map(str::to_owned)
        };
        assert_eq!(of(12_282, 1440, Goal::Fps, "textures").as_deref(), Some("high"));
        assert_eq!(of(16_376, 1440, Goal::Fps, "textures"), None, "enough memory for everything");
        assert_eq!(of(0, 1440, Goal::Fps, "textures"), None, "unknown is not little");
        assert_eq!(of(8192, 1080, Goal::Fps, "upscaling").as_deref(), Some("quality"));
        assert_eq!(of(8192, 1440, Goal::Fps, "upscaling").as_deref(), Some("balanced"));
        assert_eq!(of(8192, 2160, Goal::Fps, "upscaling").as_deref(), Some("performance"));
        assert_eq!(of(8192, 1080, Goal::Smooth, "frame-generation-menus").as_deref(), Some("on"));
    }

    #[test]
    fn unproven_things_are_never_ticked() {
        let world = World::new(Some(MENU));
        let advice = world.advise(&pc(8192, 1080), Goal::Fps);
        let experiment = advice.proposals.iter().find(|p| p.choice.tweak == "coarser-shapes").unwrap();
        assert!(!experiment.solid);
        assert!(advice.proposals.iter().filter(|p| p.solid).count() >= 5);
    }

    #[test]
    fn says_what_is_in_the_way() {
        let mut world = World::new(None);
        world.facts = GameFacts::default();
        let advice = world.advise(&pc(8192, 1080), Goal::Weak);
        assert!(advice.proposals.is_empty());
        assert!(matches!(advice.hurdles["critters"], Hurdle::Paused(Problem::Missing(_))));
        world.facts = facts::tests::fitting(&world.list);
        let advice = world.advise(&pc(8192, 1080), Goal::Weak);
        assert_eq!(advice.hurdles["shadows"], Hurdle::StartGameFirst);
        assert_eq!(variant(&advice, "critters"), Some("off"), "Engine.ini may be created");
    }

    #[test]
    fn knows_what_is_on() {
        let world = World::new(Some(MENU));
        let mut engine = world.engine();
        let choice = Choice { tweak: "shadows".into(), variant: "low".into(), value: None };
        engine.apply(&[world.list.switch(&choice).unwrap()], &[], None, || Ok(())).unwrap();
        let pc = pc(8192, 1080);
        let situation = Situation { list: &world.list, facts: &world.facts, pc: &pc, engine: &engine };
        let entries = situation.overview().unwrap();
        let shadows = entries.iter().find(|e| e.tweak == "shadows").unwrap();
        assert_eq!(shadows.chosen, Some(choice));
        assert_eq!((shadows.state, shadows.now.as_deref()), (Some(SwitchState::On), Some("Low")));
        assert!(entries.iter().filter(|e| e.state.is_some()).count() == 1);
        // The same goal does not propose it a second time
        assert_eq!(variant(&situation.advise(Goal::Fps).unwrap(), "shadows"), None);
    }
}
