//! The list of optimizations, myths and guides. Data only: what a step may touch is decided by
//! [`crate::changes::check_allowed`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::changes::{self, IniFile, Record, Switch, SystemSetting, Target};
use crate::{Error, Result};

/// The format this program understands.
const FORMAT: u32 = 1;
/// Built into the program; a newer signed copy replaces it.
const BUILT_IN: &[u8] = include_bytes!("../../../../catalogue/catalogue.json");
/// Stands for the number the user typed in.
const VALUE: &str = "{value}";
const GOALS: [Goal; 4] = [Goal::Smooth, Goal::Fps, Goal::Looks, Goal::Weak];

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Catalogue.ts")]
pub struct Catalogue {
    pub format: u32,
    /// Rises with every change. An older list never replaces a newer one.
    pub serial: u32,
    /// The newest game build the entries were checked against.
    pub tested_build: String,
    pub sources: BTreeMap<String, Source>,
    pub tweaks: Vec<Tweak>,
    pub myths: Vec<Myth>,
    pub guides: Vec<Guide>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Source.ts")]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "Words.ts")]
pub struct Words {
    pub en: String,
    pub de: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Area.ts")]
pub enum Area {
    Smoothness,
    Resolution,
    Light,
    World,
    Effects,
    Memory,
    Driver,
    Windows,
}

/// How sure we are, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Evidence.ts")]
pub enum Evidence {
    /// Read back and measured in the running game by us.
    Live,
    /// Somebody published a measurement.
    Measured,
    Official,
    /// Follows from the game's own files.
    File,
    Community,
    Theory,
}

impl Evidence {
    /// Good enough to be ticked without being asked.
    pub fn is_solid(self) -> bool {
        self <= Self::File
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Goal.ts")]
pub enum Goal {
    /// Few hitches, even frame times.
    Smooth,
    Fps,
    /// Only what hardly anybody sees.
    Looks,
    /// Old PCs and handhelds.
    Weak,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Tweak.ts")]
pub struct Tweak {
    pub id: String,
    pub area: Area,
    /// Outside of Borderlands 4: off by default and never part of the autopilot's plan.
    #[serde(default)]
    pub outside: bool,
    pub evidence: Evidence,
    #[serde(default)]
    pub sources: Vec<String>,
    /// Without these the switch makes no sense on this PC.
    #[serde(default)]
    pub needs: Vec<Need>,
    /// Another switch that must not be on at the same time.
    #[serde(default)]
    pub excludes: Vec<String>,
    pub name: Words,
    /// What the game's own menu calls it.
    #[serde(default)]
    pub menu_name: Option<Words>,
    /// One plain sentence.
    pub short: Words,
    /// What the player notices.
    pub notice: Words,
    #[serde(default)]
    pub caution: Option<Words>,
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub goals: Goals,
}

/// Which variant the autopilot takes; `auto` = the first one whose `when` fits this PC.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "Goals.ts")]
pub struct Goals {
    pub smooth: Option<String>,
    pub fps: Option<String>,
    pub looks: Option<String>,
    pub weak: Option<String>,
}

impl Goals {
    pub fn get(&self, goal: Goal) -> Option<&str> {
        match goal {
            Goal::Smooth => &self.smooth,
            Goal::Fps => &self.fps,
            Goal::Looks => &self.looks,
            Goal::Weak => &self.weak,
        }
        .as_deref()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Variant.ts")]
pub struct Variant {
    pub id: String,
    /// Missing for levels of the graphics menu: the interface has their names.
    #[serde(default)]
    pub name: Option<Words>,
    /// 0 = none … 4 = very strong
    pub gain: u8,
    /// Published measurement in percent, if there is one.
    #[serde(default)]
    pub percent: Option<u8>,
    /// 0 = invisible … 4 = obvious
    pub visible: u8,
    #[serde(default)]
    pub when: Vec<Need>,
    #[serde(default)]
    pub input: Option<Range>,
    pub steps: Vec<Step>,
}

/// The user types a number.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "Range.ts")]
pub struct Range {
    pub min: u32,
    pub max: u32,
    pub start: u32,
}

/// A condition the PC or the game has to meet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Need.ts")]
pub enum Need {
    Nvidia,
    /// Memory of the graphics card in GB, not reached.
    VramBelow(u32),
    /// Lines of the main monitor.
    ScreenFrom(u32),
    /// Two graphics chips.
    TwoChips,
    /// Frame generation is on in the game's menu.
    FrameGeneration,
}

/// Exactly one target per step, written short.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Step.ts")]
pub struct Step {
    /// Console variable in Engine.ini.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    engine: Option<String>,
    /// Console variable that the graphics menu owns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    /// Option of the graphics menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    menu: Option<String>,
    /// Another value of the menu's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setting: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    system: Option<SystemSetting>,
    pub to: String,
}

impl Step {
    pub fn target(&self) -> Option<Target> {
        let ini = |file, section: &str, key: &String| Target::Ini {
            file,
            section: section.into(),
            key: key.clone(),
        };
        let mut all = [
            self.engine.as_ref().map(|key| ini(IniFile::Engine, changes::SYSTEM_SETTINGS, key)),
            self.setting.as_ref().map(|key| ini(IniFile::GameUserSettings, changes::MENU_SETTINGS, key)),
            self.profile.as_ref().map(|variable| Target::Profile { variable: variable.clone() }),
            self.menu.as_ref().map(|option| Target::Graphics { option: option.clone() }),
            self.system.map(|setting| Target::System { setting }),
        ]
        .into_iter()
        .flatten();
        let target = all.next();
        target.filter(|_| all.next().is_none())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Verdict.ts")]
pub enum Verdict {
    /// Does nothing in this game.
    Nothing,
    /// Helps sometimes, for other reasons than told.
    Partly,
    Harmful,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Myth.ts")]
pub struct Myth {
    pub id: String,
    pub verdict: Verdict,
    pub tip: Words,
    pub why: Words,
    #[serde(default)]
    pub sources: Vec<String>,
    /// Names that are missing in the program: looked up again in the user's own game.
    #[serde(default)]
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "Guide.ts")]
pub struct Guide {
    pub id: String,
    #[serde(default)]
    pub needs: Vec<Need>,
    pub name: Words,
    pub short: Words,
    pub steps: Vec<Words>,
    #[serde(default)]
    pub caution: Option<Words>,
    /// Text for the clipboard.
    #[serde(default)]
    pub copy: Option<String>,
    pub url: Option<String>,
}

/// What the user picked for a switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Choice.ts")]
pub struct Choice {
    pub tweak: String,
    pub variant: String,
    pub value: Option<u32>,
}

impl Catalogue {
    pub fn built_in() -> Result<Self> {
        Self::parse(BUILT_IN)
    }

    /// Reads a list and refuses it as a whole when anything in it is not as it should be.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let list: Self =
            serde_json::from_slice(data).map_err(|e| Error::Invalid(format!("catalogue: {e}")))?;
        list.validate().map_err(|e| Error::Invalid(format!("catalogue: {e}")))?;
        Ok(list)
    }

    fn validate(&self) -> std::result::Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("format {} needs another version of FrameHunter", self.format));
        }
        let mut ids = BTreeSet::new();
        for tweak in &self.tweaks {
            if !is_id(&tweak.id) || !ids.insert(&tweak.id) {
                return Err(format!("{}: bad or double id", tweak.id));
            }
            tweak.validate().map_err(|e| format!("{}: {e}", tweak.id))?;
        }
        let known = |list: &[String]| list.iter().all(|s| self.sources.contains_key(s));
        if let Some(t) =
            self.tweaks.iter().find(|t| !known(&t.sources) || t.excludes.iter().any(|x| !ids.contains(x)))
        {
            return Err(format!("{}: unknown source or switch", t.id));
        }
        if let Some(m) = self.myths.iter().find(|m| !is_id(&m.id) || !known(&m.sources)) {
            return Err(format!("myth {}", m.id));
        }
        let links =
            self.sources.values().map(|s| &s.url).chain(self.guides.iter().filter_map(|g| g.url.as_ref()));
        if let Some(url) = links.into_iter().find(|url| !url.starts_with("https://")) {
            return Err(format!("link {url}"));
        }
        Ok(())
    }

    pub fn tweak(&self, id: &str) -> Option<&Tweak> {
        self.tweaks.iter().find(|t| t.id == id)
    }

    /// The switch for the change engine.
    pub fn switch(&self, choice: &Choice) -> Result<Switch> {
        self.tweak(&choice.tweak)
            .and_then(|tweak| Some((tweak, tweak.variant(&choice.variant)?)))
            .and_then(|(tweak, variant)| {
                Some(Switch { id: tweak.id.clone(), steps: variant.steps(choice.value)? })
            })
            .ok_or_else(|| Error::Invalid(format!("unknown choice {choice:?}")))
    }
}

impl Tweak {
    pub fn variant(&self, id: &str) -> Option<&Variant> {
        self.variants.iter().find(|v| v.id == id)
    }

    /// What is on according to the journal. `None` = an older version of this switch.
    pub fn chosen(&self, records: &[&Record]) -> Option<Choice> {
        self.variants.iter().find_map(|variant| {
            let value = variant.value_in(records)?;
            let steps = variant.steps(value)?;
            let same = steps.len() == records.len()
                && steps.iter().all(|(t, to)| records.iter().any(|r| r.target == *t && r.after == *to));
            same.then(|| Choice { tweak: self.id.clone(), variant: variant.id.clone(), value })
        })
    }

    fn validate(&self) -> std::result::Result<(), String> {
        if self.variants.is_empty() {
            return Err("no variants".into());
        }
        if self.outside && GOALS.iter().any(|goal| self.goals.get(*goal).is_some()) {
            return Err("outside of the game and still part of a goal".into());
        }
        for variant in &self.variants {
            let fail = |what: &str| Err(format!("{what} in {}", variant.id));
            if !is_id(&variant.id) || variant.gain > 4 || variant.visible > 4 || variant.steps.is_empty() {
                return fail("bad value");
            }
            // The smallest and the largest number both have to be allowed
            let ends =
                variant.input.as_ref().map_or(vec![None], |i| vec![Some(i.min), Some(i.max), Some(i.start)]);
            for value in ends {
                let Some(steps) = variant.steps(value) else { return fail("bad step or number") };
                for (target, to) in steps {
                    changes::check_allowed(&target, &to).map_err(|e| e.to_string())?;
                    if self.outside != matches!(target, Target::System { .. }) {
                        return fail("inside and outside of the game are mixed up");
                    }
                }
            }
        }
        for goal in GOALS {
            if self.goals.get(goal).is_some_and(|wanted| wanted != "auto" && self.variant(wanted).is_none()) {
                return Err(format!("unknown variant for {goal:?}"));
            }
        }
        Ok(())
    }
}

impl Variant {
    /// `None` when a step is not understood, or the number is missing, unexpected or out of range.
    pub fn steps(&self, value: Option<u32>) -> Option<Vec<(Target, String)>> {
        match (&self.input, value) {
            (Some(range), Some(value)) if (range.min..=range.max).contains(&value) => {}
            (None, None) => {}
            _ => return None,
        }
        let to = |step: &Step| match value {
            Some(value) => step.to.replace(VALUE, &value.to_string()),
            None => step.to.clone(),
        };
        self.steps.iter().map(|step| Some((step.target()?, to(step)))).collect()
    }

    /// `Some(None)` = the variant has no number.
    fn value_in(&self, records: &[&Record]) -> Option<Option<u32>> {
        if self.input.is_none() {
            return Some(None);
        }
        let step = self.steps.iter().find(|s| s.to.contains(VALUE))?;
        let target = step.target()?;
        let (start, end) = step.to.split_once(VALUE)?;
        let after = &records.iter().find(|r| r.target == target)?.after;
        after.strip_prefix(start)?.strip_suffix(end)?.parse().ok().map(Some)
    }
}

fn is_id(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_list_is_complete() {
        let list = Catalogue::built_in().unwrap();
        assert!(list.tweaks.len() >= 25 && list.myths.len() >= 10 && list.guides.len() >= 8);
        let both = |words: &Words, id: &str| {
            assert!(!words.en.is_empty() && !words.de.is_empty() && words.en != words.de, "{id}: {words:?}");
        };
        for tweak in &list.tweaks {
            assert!(!tweak.name.en.is_empty() && !tweak.name.de.is_empty(), "{}", tweak.id);
            for words in [Some(&tweak.short), Some(&tweak.notice), tweak.caution.as_ref()] {
                words.inspect(|w| both(w, &tweak.id));
            }
            assert!(tweak.short.en.len() <= 150 && tweak.short.de.len() <= 180, "{} is not short", tweak.id);
            for variant in &tweak.variants {
                let steps = variant.steps(None).unwrap_or_default();
                let named =
                    matches!(steps.first(), Some((Target::Graphics { .. }, _))) || variant.name.is_some();
                assert!(named || tweak.variants.len() == 1, "{} {}", tweak.id, variant.id);
            }
            assert!(
                tweak.evidence == Evidence::Theory || !tweak.sources.is_empty(),
                "{} has no source",
                tweak.id
            );
        }
        for myth in &list.myths {
            both(&myth.tip, &myth.id);
            both(&myth.why, &myth.id);
        }
        for guide in &list.guides {
            both(&guide.short, &guide.id);
            guide.steps.iter().for_each(|s| both(s, &guide.id));
        }
    }

    #[test]
    fn every_goal_is_a_consistent_set() {
        let list = Catalogue::built_in().unwrap();
        for goal in GOALS {
            let chosen: Vec<_> = list.tweaks.iter().filter(|t| t.goals.get(goal).is_some()).collect();
            assert!(chosen.len() >= 8, "{goal:?}");
            let mut targets = BTreeSet::new();
            for tweak in &chosen {
                assert!(
                    !tweak.excludes.iter().any(|x| chosen.iter().any(|t| t.id == *x)),
                    "{goal:?}: {}",
                    tweak.id
                );
                let own: BTreeSet<_> = tweak
                    .variants
                    .iter()
                    .flat_map(|v| v.steps(v.input.as_ref().map(|i| i.start)).unwrap())
                    .map(|(target, _)| target)
                    .collect();
                for target in own {
                    assert!(targets.insert(target.clone()), "{goal:?}: {target:?} is set twice");
                }
            }
        }
    }

    fn with(change: impl Fn(&mut serde_json::Value)) -> Result<Catalogue> {
        let mut list: serde_json::Value = serde_json::from_slice(BUILT_IN).unwrap();
        change(&mut list);
        Catalogue::parse(&serde_json::to_vec(&list).unwrap())
    }

    #[test]
    fn a_manipulated_list_is_refused_as_a_whole() {
        use serde_json::json;
        assert!(with(|_| ()).is_ok());
        for bad in [
            json!({"engine": "net.X", "to": "1"}),
            json!({"file": "C:/x.ini", "to": "1"}),
            json!({"menu": "Fog", "engine": "r.Fog", "to": "1"}),
            json!({"engine": "r.Fog", "to": "1\n[Core.System]"}),
            json!({"system": "nvidiaPower", "to": "1"}),
            json!({"to": "1"}),
        ] {
            let list = with(|l| *l.pointer_mut("/tweaks/0/variants/0/steps/0").unwrap() = bad.clone());
            assert!(list.is_err(), "{bad}");
        }
        assert!(with(|l| l["format"] = 2.into()).is_err());
        assert!(with(|l| l["tweaks"][1]["id"] = l["tweaks"][0]["id"].clone()).is_err());
        assert!(with(|l| l["tweaks"][0]["outside"] = true.into()).is_err());
        assert!(with(|l| l["guides"][0]["url"] = "http://example.org".into()).is_err());
        assert!(with(|l| l["tweaks"][0]["run"] = "cmd".into()).is_err());
    }

    #[test]
    fn a_typed_number_stays_in_its_range_and_is_found_again() {
        let list = Catalogue::built_in().unwrap();
        let choice = |value| Choice { tweak: "frame-limit".into(), variant: "own".into(), value };
        let steps = list.switch(&choice(Some(72))).unwrap().steps;
        for wrong in [None, Some(5), Some(100_000)] {
            assert!(list.switch(&choice(wrong)).is_err());
        }
        let records: Vec<Record> = steps
            .into_iter()
            .map(|(target, after)| Record {
                switch: "frame-limit".into(),
                target,
                before: None,
                after,
                time: 0,
                build: None,
            })
            .collect();
        let records: Vec<&Record> = records.iter().collect();
        let tweak = list.tweak("frame-limit").unwrap();
        assert_eq!(tweak.chosen(&records), Some(choice(Some(72))));
        assert_eq!(tweak.chosen(&records[..1]), None, "not the switch of this list");
    }
}
