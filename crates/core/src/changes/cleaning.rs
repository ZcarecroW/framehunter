//! Lines that other tools (or the user) have left in the game's configuration files: finds them, takes them out at the
//! user's wish, and puts them back.

use std::collections::BTreeMap;

use bl4_files::ini::Ini;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Desk, Engine, HistoryEntry, IniFile, PROFILE_LIST, PROFILE_SECTION, Record, Target, now};
use crate::files;
use crate::{Error, Result};

/// Not `GameUserSettings.ini`: that one belongs to the game.
const FILES: [IniFile; 4] = [IniFile::Engine, IniFile::DeviceProfiles, IniFile::Scalability, IniFile::Input];
/// Unreal writes these itself.
const GAME_SECTIONS: [&str; 3] = ["Core.System", "Internationalization", "WindowsApplication.Accessibility"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ForeignLine.ts")]
pub struct ForeignLine {
    pub file: IniFile,
    /// Its number in the file, from 0.
    pub line: usize,
    pub section: String,
    /// The setting. For `+CVars=r.Fog=0` that is `r.Fog`.
    pub name: String,
    pub value: String,
}

/// Lines taken out in one go.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Cleaning.ts")]
pub struct Cleaning {
    /// Seconds since 1970. No two have the same.
    pub id: i64,
    /// Settings that were taken out.
    pub lines: usize,
    /// Per file: the numbers of all lines that went, comments and section names included.
    #[ts(skip)]
    files: BTreeMap<IniFile, Vec<usize>>,
}

fn foreign_lines(file: IniFile, ini: &Ini, records: &[Record]) -> Vec<ForeignLine> {
    let mut found = Vec::new();
    for one in ini.settings() {
        if GAME_SECTIONS.iter().any(|s| s.eq_ignore_ascii_case(one.section)) {
            continue;
        }
        let list = one.key.trim_start_matches(['+', '.']);
        let item = list.eq_ignore_ascii_case(PROFILE_LIST).then(|| one.value.split_once('=')).flatten();
        let (name, value) = item.map_or((one.key, one.value), |(name, value)| (name.trim(), value.trim()));
        let target = match item {
            Some(_) if one.section.eq_ignore_ascii_case(PROFILE_SECTION) => {
                Target::Profile { variable: name.into() }
            }
            _ => Target::Ini { file, section: one.section.into(), key: name.into() },
        };
        if records.iter().any(|r| r.target.same(&target) && r.after == value) {
            continue;
        }
        let (section, name, value) = (one.section.to_owned(), name.to_owned(), value.to_owned());
        found.push(ForeignLine { file, line: one.line, section, name, value });
    }
    found
}

impl Engine {
    /// Settings that neither the game nor a switch has written.
    pub fn foreign(&self) -> Result<Vec<ForeignLine>> {
        let mut desk = Desk::default();
        let mut found = Vec::new();
        for file in FILES {
            found.extend(foreign_lines(file, &self.page(&mut desk, file)?.ini, &self.journal.value.records));
        }
        Ok(found)
    }

    pub fn cleanings(&self) -> &[Cleaning] {
        &self.journal.value.cleanings
    }

    /// Takes these lines out. They have to be exactly the ones that [`Engine::foreign`] has named: if a file was changed
    /// in between, nothing happens.
    pub fn clean(
        &mut self,
        lines: &[ForeignLine],
        build: Option<&str>,
        idle: impl Fn() -> Result<()>,
    ) -> Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        idle()?;
        let present = self.foreign()?;
        if lines.iter().any(|line| !present.contains(line)) {
            return Err(Error::Invalid("the configuration files have changed since the last look".into()));
        }
        let id = now().max(self.cleanings().last().map_or(0, |last| last.id + 1));
        let copies = self.data.join("cleaned").join(id.to_string());
        let mut desk = self.desk();
        let mut gone = BTreeMap::new();
        for file in FILES {
            let numbers: Vec<usize> = lines.iter().filter(|l| l.file == file).map(|l| l.line).collect();
            if numbers.is_empty() {
                continue;
            }
            let page = self.page(&mut desk, file)?;
            files::write(&copies.join(file.file_name()), page.bytes.as_deref().unwrap_or_default())?;
            gone.insert(file, page.ini.take_out(&numbers));
        }
        let cleaning = Cleaning { id, lines: lines.len(), files: gone };
        let entry = cleaning_entry(build, i32::try_from(lines.len()).unwrap_or(i32::MAX));
        let result = self.commit(&mut desk, idle, |journal| {
            journal.cleanings.push(cleaning);
            journal.history.push(entry);
        });
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&copies);
        }
        result
    }

    /// Puts the lines of a cleaning back where they stood. What has been written since stays.
    pub fn undo_cleaning(
        &mut self,
        id: i64,
        build: Option<&str>,
        idle: impl Fn() -> Result<()>,
    ) -> Result<()> {
        idle()?;
        let known = self.cleanings().iter().find(|c| c.id == id).cloned();
        let cleaning = known.ok_or_else(|| Error::Invalid(format!("there is no cleaning {id}")))?;
        let copies = self.data.join("cleaned").join(id.to_string());
        let mut desk = self.desk();
        for (file, gone) in &cleaning.files {
            let copy = copies.join(file.file_name());
            let bytes = files::read(&copy)?
                .ok_or_else(|| Error::Damaged { path: copy, reason: "the copy is missing".into() })?;
            let before = Ini::parse(&bytes);
            let page = self.page(&mut desk, *file)?;
            let mut cleaned = before.clone();
            cleaned.take_out(gone);
            // Nothing has happened since: then the old file comes back byte for byte, whatever its encoding
            if page.ini.to_bytes() == cleaned.to_bytes() || page.ini.is_empty() {
                page.ini = before;
            } else {
                page.ini.put_back(&before, gone);
            }
        }
        let entry = cleaning_entry(build, -i32::try_from(cleaning.lines).unwrap_or(i32::MAX));
        self.commit(&mut desk, idle, |journal| {
            journal.cleanings.retain(|c| c.id != id);
            journal.history.push(entry);
        })?;
        let _ = std::fs::remove_dir_all(&copies);
        Ok(())
    }

    fn desk(&self) -> Desk {
        Desk { own: self.journal.value.own.clone(), ..Desk::default() }
    }
}

fn cleaning_entry(build: Option<&str>, cleaned: i32) -> HistoryEntry {
    HistoryEntry { time: now(), build: build.map(str::to_owned), on: Vec::new(), off: Vec::new(), cleaned }
}
