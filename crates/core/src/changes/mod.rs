//! The only place that changes anything for good.
//!
//! A run either succeeds completely or leaves everything as it was. Undo gives back what stood there before - unless
//! somebody else has changed it since, then it is left alone and reported.

mod allow;
mod cleaning;
mod graphics;
mod system;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bl4_files::ini::Ini;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use allow::{
    INPUT_SETTINGS, MENU_SETTINGS, SYSTEM_SETTINGS, check as check_allowed, variable as is_allowed_variable,
};
pub use cleaning::{Cleaning, ForeignLine};
pub use system::{Outside, SystemSetting};

use crate::files::{self, Kept};
use crate::{Error, Result};

const PROFILE_SECTION: &str = "Windows DeviceProfile";
const PROFILE_LIST: &str = "CVars";
const GRAPHICS_KEY: &str = "GraphicsSettings";
const HISTORY: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "IniFile.ts")]
pub enum IniFile {
    Engine,
    Input,
    GameUserSettings,
    DeviceProfiles,
    /// Never written by a switch, only looked at for lines of other tools.
    Scalability,
}

impl IniFile {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Engine => "Engine.ini",
            Self::Input => "Input.ini",
            Self::GameUserSettings => "GameUserSettings.ini",
            Self::DeviceProfiles => "DeviceProfiles.ini",
            Self::Scalability => "Scalability.ini",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, export_to = "Target.ts")]
pub enum Target {
    /// One line of an ini file.
    Ini {
        file: IniFile,
        section: String,
        key: String,
    },
    /// A console variable with the rank of the graphics menu (`DeviceProfiles.ini`).
    Profile {
        variable: String,
    },
    /// An option of the graphics menu.
    Graphics {
        option: String,
    },
    System {
        setting: SystemSetting,
    },
}

impl Target {
    pub fn file(&self) -> Option<IniFile> {
        match self {
            Self::Ini { file, .. } => Some(*file),
            Self::Profile { .. } => Some(IniFile::DeviceProfiles),
            Self::Graphics { .. } => Some(IniFile::GameUserSettings),
            Self::System { .. } => None,
        }
    }

    /// Unreal ignores case.
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Ini { file: a, section: b, key: c }, Self::Ini { file: x, section: y, key: z }) => {
                a == x && b.eq_ignore_ascii_case(y) && c.eq_ignore_ascii_case(z)
            }
            (Self::Profile { variable: a }, Self::Profile { variable: x })
            | (Self::Graphics { option: a }, Self::Graphics { option: x }) => a.eq_ignore_ascii_case(x),
            _ => self == other,
        }
    }
}

/// What the user wants to be on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub id: String,
    pub steps: Vec<(Target, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ChangeRecord.ts", rename = "ChangeRecord")]
pub struct Record {
    pub switch: String,
    pub target: Target,
    pub before: Option<String>,
    pub after: String,
    /// Seconds since 1970.
    pub time: i64,
    pub build: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "HistoryEntry.ts")]
pub struct HistoryEntry {
    pub time: i64,
    pub build: Option<String>,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// Lines of other tools: how many were taken out, or put back (negative).
    #[serde(default)]
    pub cleaned: i32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Journal {
    records: Vec<Record>,
    /// Sections and keys that only exist because of us.
    own: Vec<Own>,
    originals: BTreeMap<IniFile, Original>,
    history: Vec<HistoryEntry>,
    cleanings: Vec<Cleaning>,
    /// Set while a run is writing. Still set at the next start = the run was cut off.
    pending: Option<Pending>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Own {
    file: IniFile,
    section: String,
    /// A blank line stands in front of the section because of us.
    gap: bool,
    /// The section was there, only this key is ours.
    key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Original {
    /// `None` = there was no such file.
    sha256: Option<String>,
    read_only: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Pending {
    files: Vec<IniFile>,
    system: Vec<(SystemSetting, Option<String>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SwitchState.ts")]
pub enum SwitchState {
    On,
    /// Somebody else changed a part of it since.
    Partly,
    /// Somebody else changed all of it since.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "StepKind.ts")]
pub enum StepKind {
    Change,
    /// The value is already what the switch wants.
    Already,
    /// Not ours any more: it was changed since and stays as it is.
    Foreign,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "PlannedStep.ts")]
pub struct PlannedStep {
    pub switch: String,
    pub target: Target,
    pub now: Option<String>,
    pub then: Option<String>,
    pub kind: StepKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "FileResult.ts")]
pub struct FileResult {
    pub name: String,
    /// Byte for byte the file from before the first change (or gone, if there was none).
    pub as_before: bool,
}

/// What `apply` did, or what it would do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Outcome.ts")]
pub struct Outcome {
    pub steps: Vec<PlannedStep>,
    pub files: Vec<FileResult>,
}

pub struct Engine {
    data: PathBuf,
    config: PathBuf,
    journal: Kept<Journal>,
    outside: Box<dyn Outside>,
}

type NowAndThen = (Option<String>, Option<String>);

/// The files of a run, changed in memory first.
#[derive(Default)]
struct Desk {
    files: BTreeMap<IniFile, Page>,
    system: BTreeMap<SystemSetting, NowAndThen>,
    own: Vec<Own>,
}

struct Page {
    bytes: Option<Vec<u8>>,
    ini: Ini,
}

impl Engine {
    /// `data`: the app's own folder. `config`: the game's `Config/Windows`.
    pub fn open(data: &Path, config: &Path, outside: Box<dyn Outside>) -> Result<Self> {
        let journal = Kept::open(data.join("changes.json"))?;
        let mut engine = Self { data: data.to_path_buf(), config: config.to_path_buf(), journal, outside };
        engine.recover()?;
        Ok(engine)
    }

    pub fn records(&self) -> &[Record] {
        &self.journal.value.records
    }

    pub fn history(&self) -> &[HistoryEntry] {
        &self.journal.value.history
    }

    /// State of every switch that is on.
    pub fn states(&self) -> Result<BTreeMap<String, SwitchState>> {
        let mut desk = Desk::default();
        let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for record in &self.journal.value.records {
            let ours = self.value(&mut desk, &record.target)?.as_deref() == Some(record.after.as_str());
            let count = counts.entry(record.switch.clone()).or_default();
            count.0 += 1;
            count.1 += usize::from(ours);
        }
        let state = |(all, ours)| match ours {
            0 => SwitchState::Lost,
            n if n == all => SwitchState::On,
            _ => SwitchState::Partly,
        };
        Ok(counts.into_iter().map(|(id, count)| (id, state(count))).collect())
    }

    /// The game writes its menu file at the first start. Before that its options cannot be changed: a file of ours would
    /// make the game believe it had been set up already.
    pub fn has_menu_file(&self) -> bool {
        self.config.join(IniFile::GameUserSettings.file_name()).is_file()
    }

    /// The value a target has now.
    pub fn current(&self, target: &Target) -> Result<Option<String>> {
        self.value(&mut Desk::default(), target)
    }

    /// What would happen. Changes nothing.
    pub fn preview(&self, on: &[Switch], off: &[String]) -> Result<Outcome> {
        let mut desk = Desk { own: self.journal.value.own.clone(), ..Desk::default() };
        let (steps, _) = self.work(&mut desk, on, off, None)?;
        Ok(Outcome { steps, files: Vec::new() })
    }

    /// Switches on and off in one run. `idle` says whether files may be changed right now.
    pub fn apply(
        &mut self,
        on: &[Switch],
        off: &[String],
        build: Option<&str>,
        idle: impl Fn() -> Result<()>,
    ) -> Result<Outcome> {
        idle()?;
        let mut desk = Desk { own: self.journal.value.own.clone(), ..Desk::default() };
        let (steps, records) = self.work(&mut desk, on, off, build)?;
        self.tidy(&mut desk);
        let entry = HistoryEntry {
            time: now(),
            build: build.map(str::to_owned),
            on: on.iter().map(|s| s.id.clone()).collect(),
            off: off.to_vec(),
            cleaned: 0,
        };
        self.commit(&mut desk, idle, |journal| {
            journal.records = records;
            journal.history.push(entry);
        })?;
        let files = self.compare(desk.files.keys())?;
        Ok(Outcome { steps, files })
    }

    /// Writes what lies on the desk, completely or not at all. `note` enters it in the journal.
    fn commit(
        &mut self,
        desk: &mut Desk,
        idle: impl Fn() -> Result<()>,
        note: impl FnOnce(&mut Journal),
    ) -> Result<()> {
        let changed: Vec<IniFile> = desk
            .files
            .iter()
            .filter(|(file, page)| self.target_bytes(**file, page) != page.bytes)
            .map(|(file, _)| *file)
            .collect();
        let system: Vec<_> = desk.system.iter().filter(|(_, (now, then))| now != then).collect();
        if !changed.is_empty() || !system.is_empty() {
            self.snapshot(desk, &changed)?;
            self.journal.value.pending = Some(Pending {
                files: changed.clone(),
                system: system.iter().map(|(setting, (now, _))| (**setting, now.clone())).collect(),
            });
            self.journal.save()?;
            idle()?; // the game may have been started meanwhile
            let written = self.write_all(desk, &changed, &system);
            if let Err(error) = written {
                self.recover()?;
                return Err(error);
            }
        }
        let journal = &mut self.journal.value;
        note(journal);
        journal.own = std::mem::take(&mut desk.own);
        journal.pending = None;
        let excess = journal.history.len().saturating_sub(HISTORY);
        journal.history.drain(..excess);
        if let Err(error) = self.journal.save() {
            // Without its record a change could not be taken back: undo it
            self.journal.value = Kept::open(self.data.join("changes.json"))?.value;
            self.recover()?;
            return Err(error);
        }
        let _ = std::fs::remove_dir_all(self.data.join("pending"));
        Ok(())
    }

    /// Takes back every change, the newest first.
    pub fn remove_all(&mut self, build: Option<&str>, idle: impl Fn() -> Result<()>) -> Result<Outcome> {
        let mut steps = Vec::new();
        while let Some(last) = self.journal.value.cleanings.last().map(|c| c.id) {
            let newer = self.switches_since(last);
            if !newer.is_empty() {
                steps.extend(self.apply(&[], &newer, build, &idle)?.steps);
            }
            self.undo_cleaning(last, build, &idle)?;
        }
        let mut outcome = self.apply(&[], &self.switches_since(i64::MIN), build, idle)?;
        steps.append(&mut outcome.steps);
        outcome.steps = steps;
        let all: Vec<IniFile> = self.journal.value.originals.keys().copied().collect();
        outcome.files = self.compare(all.iter())?;
        Ok(outcome)
    }

    /// Ids of the switches that have changed something after this second.
    fn switches_since(&self, time: i64) -> Vec<String> {
        let records = self.journal.value.records.iter().filter(|r| r.time > time);
        let ids: std::collections::BTreeSet<_> = records.map(|r| r.switch.clone()).collect();
        ids.into_iter().collect()
    }

    fn work(
        &self,
        desk: &mut Desk,
        on: &[Switch],
        off: &[String],
        build: Option<&str>,
    ) -> Result<(Vec<PlannedStep>, Vec<Record>)> {
        let mut records = self.journal.value.records.clone();
        let mut steps = Vec::new();
        let wants = |id: &str, target: &Target| {
            on.iter().any(|s| s.id == id && s.steps.iter().any(|(t, _)| t.same(target)))
        };
        // Newest first: a later change may stand on an earlier one
        let leaving = |r: &Record| {
            off.contains(&r.switch) || on.iter().any(|s| s.id == r.switch) && !wants(&r.switch, &r.target)
        };
        for i in (0..records.len()).rev() {
            if !leaving(&records[i]) {
                continue;
            }
            let record = records.remove(i);
            let now = self.value(desk, &record.target)?;
            let ours = now.as_deref() == Some(record.after.as_str());
            if ours {
                self.put(desk, &record.target, record.before.as_deref())?;
            }
            let then = if ours { record.before.clone() } else { now.clone() };
            let kind = match ours {
                false => StepKind::Foreign,
                true if now == then => StepKind::Already,
                true => StepKind::Change,
            };
            steps.push(PlannedStep { switch: record.switch, target: record.target, now, then, kind });
        }
        for switch in on {
            for (target, value) in &switch.steps {
                check_allowed(target, value)?;
                if target.file() == Some(IniFile::GameUserSettings) && !self.has_menu_file() {
                    return Err(Error::StartGameFirst);
                }
                if let Some(other) = records.iter().find(|r| r.switch != switch.id && r.target.same(target)) {
                    return Err(Error::Invalid(format!("{} already sets this value", other.switch)));
                }
                let now = self.value(desk, target)?;
                self.put(desk, target, Some(value))?;
                match records.iter_mut().find(|r| r.target.same(target)) {
                    Some(known) => {
                        // Somebody else's value would get lost: from now on that one is "before"
                        if now.as_deref() != Some(known.after.as_str()) {
                            known.before = now.clone();
                        }
                        known.after.clone_from(value);
                    }
                    None => records.push(Record {
                        switch: switch.id.clone(),
                        target: target.clone(),
                        before: now.clone(),
                        after: value.clone(),
                        time: self::now(),
                        build: build.map(str::to_owned),
                    }),
                }
                let kind = if now.as_deref() == Some(value) { StepKind::Already } else { StepKind::Change };
                steps.push(PlannedStep {
                    switch: switch.id.clone(),
                    target: target.clone(),
                    now,
                    then: Some(value.clone()),
                    kind,
                });
            }
        }
        Ok((steps, records))
    }

    fn page<'a>(&self, desk: &'a mut Desk, file: IniFile) -> Result<&'a mut Page> {
        if let std::collections::btree_map::Entry::Vacant(place) = desk.files.entry(file) {
            let bytes = files::read(&self.config.join(file.file_name()))?;
            let ini = Ini::parse(bytes.as_deref().unwrap_or_default());
            place.insert(Page { bytes, ini });
        }
        desk.files.get_mut(&file).ok_or(Error::GameMissing)
    }

    fn value(&self, desk: &mut Desk, target: &Target) -> Result<Option<String>> {
        if let Target::System { setting } = target {
            if let Some((_, then)) = desk.system.get(setting) {
                return Ok(then.clone());
            }
            let now = self.outside.read(*setting)?;
            desk.system.insert(*setting, (now.clone(), now.clone()));
            return Ok(now);
        }
        let ini = &self.page(desk, target.file().ok_or(Error::GameMissing)?)?.ini;
        let found = match target {
            Target::Ini { section, key, .. } => ini.get(section, key),
            Target::Profile { variable } => ini.get_item(PROFILE_SECTION, PROFILE_LIST, variable),
            Target::Graphics { option } => {
                ini.get(MENU_SETTINGS, GRAPHICS_KEY).and_then(|text| graphics::get(text, option))
            }
            Target::System { .. } => None,
        };
        Ok(found.map(str::to_owned))
    }

    fn put(&self, desk: &mut Desk, target: &Target, value: Option<&str>) -> Result<()> {
        if let Target::System { setting } = target {
            self.value(desk, target)?;
            if let Some(entry) = desk.system.get_mut(setting) {
                entry.1 = value.map(str::to_owned);
            }
            return Ok(());
        }
        let file = target.file().ok_or(Error::GameMissing)?;
        let section = match target {
            Target::Ini { section, .. } => section.as_str(),
            Target::Profile { .. } => PROFILE_SECTION,
            _ => MENU_SETTINGS,
        };
        self.page(desk, file)?;
        let Desk { files, own, .. } = desk;
        let Some(Page { ini, .. }) = files.get_mut(&file) else { return Err(Error::GameMissing) };
        if value.is_some() && !ini.has_section(section) {
            let gap = ini.add_section(section);
            own.push(Own { file, section: section.to_owned(), gap, key: None });
        }
        match (target, value) {
            (Target::Ini { key, .. }, Some(value)) => _ = ini.set(section, key, value),
            (Target::Ini { key, .. }, None) => _ = ini.remove(section, key),
            (Target::Profile { variable }, Some(value)) => {
                _ = ini.set_item(section, PROFILE_LIST, variable, value)
            }
            (Target::Profile { variable }, None) => _ = ini.remove_item(section, PROFILE_LIST, variable),
            (Target::Graphics { option }, level) => {
                let text = ini.get(section, GRAPHICS_KEY).map(str::to_owned);
                let new =
                    graphics::set(text.as_deref().unwrap_or_default(), option, level).ok_or_else(|| {
                        Error::Damaged {
                            path: self.config.join(file.file_name()),
                            reason: "the list of graphics options is not understood".into(),
                        }
                    })?;
                let is_ours = |o: &Own| o.file == file && o.key.as_deref() == Some(GRAPHICS_KEY);
                if text.is_none() && level.is_some() {
                    own.push(Own {
                        file,
                        section: section.into(),
                        gap: false,
                        key: Some(GRAPHICS_KEY.into()),
                    });
                }
                if graphics::is_empty(&new) && own.iter().any(is_ours) {
                    ini.remove(section, GRAPHICS_KEY);
                    own.retain(|o| !is_ours(o));
                } else if text.is_some() || level.is_some() {
                    ini.set(section, GRAPHICS_KEY, &new);
                }
            }
            (Target::System { .. }, _) => {}
        }
        Ok(())
    }

    /// Takes out sections that only existed for us and are empty now.
    fn tidy(&self, desk: &mut Desk) {
        let Desk { files, own, .. } = desk;
        // Last added first, so that each one finds its blank line
        let mut kept = Vec::new();
        while let Some(o) = own.pop() {
            let gone = o.key.is_none()
                && files.get_mut(&o.file).is_some_and(|page| {
                    page.ini.drop_section(&o.section, o.gap) || !page.ini.has_section(&o.section)
                });
            if !gone {
                kept.push(o);
            }
        }
        kept.reverse();
        *own = kept;
    }

    /// The new content, `None` = the file goes: it was never there before us and holds nothing any more.
    fn target_bytes(&self, file: IniFile, page: &Page) -> Option<Vec<u8>> {
        let was_missing = match self.journal.value.originals.get(&file) {
            Some(original) => original.sha256.is_none(),
            None => page.bytes.is_none(),
        };
        (!(was_missing && page.ini.is_empty())).then(|| page.ini.to_bytes())
    }

    /// Keeps the very first version for good, and the present one until the run is complete.
    fn snapshot(&mut self, desk: &Desk, changed: &[IniFile]) -> Result<()> {
        for file in changed {
            let Some(page) = desk.files.get(file) else { continue };
            let pending = self.data.join("pending").join(file.file_name());
            match &page.bytes {
                Some(bytes) => files::write(&pending, bytes)?,
                None => files::remove(&pending)?,
            }
            if !self.journal.value.originals.contains_key(file) {
                if let Some(bytes) = &page.bytes {
                    files::write(&self.data.join("originals").join(file.file_name()), bytes)?;
                }
                let original = Original {
                    sha256: page.bytes.as_deref().map(files::sha256),
                    read_only: files::is_read_only(&self.config.join(file.file_name())),
                };
                self.journal.value.originals.insert(*file, original);
            }
        }
        Ok(())
    }

    fn write_all(
        &self,
        desk: &Desk,
        changed: &[IniFile],
        system: &[(&SystemSetting, &NowAndThen)],
    ) -> Result<()> {
        for file in changed {
            let Some(page) = desk.files.get(file) else { continue };
            self.store(*file, self.target_bytes(*file, page).as_deref())?;
        }
        for (setting, (_, then)) in system {
            self.outside.write(**setting, then.as_deref())?;
        }
        Ok(())
    }

    /// Writes one ini file, keeps its read-only flag, and reads it again.
    fn store(&self, file: IniFile, content: Option<&[u8]>) -> Result<()> {
        let path = self.config.join(file.file_name());
        let read_only = files::is_read_only(&path);
        if read_only {
            files::set_read_only(&path, false)?;
        }
        let result = match content {
            Some(content) => files::write(&path, content),
            None => files::remove(&path),
        };
        if read_only && path.exists() {
            files::set_read_only(&path, true)?;
        }
        result?;
        if files::read(&path)?.as_deref() != content {
            return Err(Error::Damaged { path, reason: "the file does not hold what was written".into() });
        }
        Ok(())
    }

    /// Puts everything back that an interrupted run had already changed.
    fn recover(&mut self) -> Result<()> {
        let Some(pending) = self.journal.value.pending.clone() else { return Ok(()) };
        log::warn!("an interrupted change is taken back: {pending:?}");
        for file in &pending.files {
            let copy = files::read(&self.data.join("pending").join(file.file_name()))?;
            self.store(*file, copy.as_deref())?;
        }
        for (setting, before) in &pending.system {
            self.outside.write(*setting, before.as_deref())?;
        }
        self.journal.value.pending = None;
        self.journal.save()?;
        let _ = std::fs::remove_dir_all(self.data.join("pending"));
        Ok(())
    }

    fn compare<'a>(&self, list: impl Iterator<Item = &'a IniFile>) -> Result<Vec<FileResult>> {
        list.map(|file| {
            let present = files::read(&self.config.join(file.file_name()))?.as_deref().map(files::sha256);
            let original = self.journal.value.originals.get(file).map(|o| o.sha256.clone());
            Ok(FileResult { name: file.file_name().into(), as_before: original.is_none_or(|o| o == present) })
        })
        .collect()
    }
}

/// Seconds since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

#[cfg(test)]
mod tests;
