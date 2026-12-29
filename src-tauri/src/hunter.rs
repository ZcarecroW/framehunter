//! The state of the running app: which game, which switches, which mods. Knows nothing about windows.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use framehunter_core::advice::{Advice, Entry, Situation};
use framehunter_core::catalogue::{Catalogue, Choice, Goal};
use framehunter_core::changes::{Engine, ForeignLine, HistoryEntry, Outcome, Outside, SwitchState};
use framehunter_core::crashes::{self, Crash};
use framehunter_core::facts::GameFacts;
use framehunter_core::files::Kept;
use framehunter_core::game::{self, Game};
use framehunter_core::leftovers::{self, Leftovers};
use framehunter_core::measure::access::{self, RecordAccess};
use framehunter_core::measure::{self, Comparison, Recorder, Recording, Recordings};
use framehunter_core::mods::{Conflict, Foreign, Mod, ModState, Mods, Package, Refused, sdk::SdkState};
use framehunter_core::net::Net;
use framehunter_core::outside::{Nothing, RealOutside};
use framehunter_core::pc::{self, Pc, check::Finding};
use framehunter_core::play::PlayOptions;
use framehunter_core::saves::{Backup, BackupReason, SaveFile, Saves};
use framehunter_core::space::{self, Space, SpaceWish};
use framehunter_core::{Error, Result, changes, mods, share, updates};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The longest recording: PresentMon's table then has some hundred megabytes.
const LONGEST: Duration = Duration::from_secs(3 * 3600);
const GAME: &str = "Borderlands4.exe";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "UpdateInterval.ts")]
pub enum UpdateInterval {
    EveryStart,
    #[default]
    Daily,
    Weekly,
    Monthly,
    Never,
}

impl UpdateInterval {
    pub fn seconds(self) -> Option<i64> {
        match self {
            Self::EveryStart => Some(0),
            Self::Daily => Some(86_400),
            Self::Weekly => Some(7 * 86_400),
            Self::Monthly => Some(30 * 86_400),
            Self::Never => None,
        }
    }
}

/// What the user has set. Colours, language and zoom belong to the interface (`settings.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "Settings.ts")]
pub struct Settings {
    /// Only when the stores do not know the game.
    pub game_folder: Option<String>,
    pub goal: Goal,
    pub play: PlayOptions,
    pub update_every: UpdateInterval,
    /// Look after the game although it was not started from here.
    pub notice_game: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game_folder: None,
            goal: Goal::Smooth,
            play: PlayOptions::default(),
            update_every: UpdateInterval::default(),
            notice_game: false,
        }
    }
}

/// What the app remembers for itself.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Memory {
    pub settings: Settings,
    pub last_update_check: i64,
    /// Version of the game at the last visit.
    pub build: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "GameInfo.ts")]
pub struct GameInfo {
    pub folder: String,
    pub store: StoreName,
    pub build: Option<String>,
    /// The store is still updating it.
    pub busy: bool,
    pub running: bool,
    /// It has been started at least once, so its menu can be changed.
    pub started_once: bool,
    /// Version before the last update, until the user has seen the notice.
    pub updated_from: Option<String>,
    /// Newest version the list of optimizations was checked against.
    pub tested_build: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "StoreName.ts")]
pub enum StoreName {
    Steam,
    Epic,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "PcCheck.ts")]
pub struct PcCheck {
    pub pc: Pc,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ModEntry.ts")]
pub struct ModEntry {
    pub one: Mod,
    pub state: ModState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "ModsView.ts")]
pub struct ModsView {
    pub mods: Vec<ModEntry>,
    pub foreign: Vec<Foreign>,
    pub conflicts: Vec<Conflict>,
    pub sdk: SdkState,
    /// Everything is taken out for a start without mods.
    pub parked: bool,
}

/// A download that waits for the user's decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "PackageView.ts")]
pub struct PackageView {
    pub found: Vec<framehunter_core::mods::Found>,
    pub refused: Vec<Refused>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SavesView.ts")]
pub struct SavesView {
    pub current: Vec<SaveFile>,
    pub backups: Vec<Backup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "SharedSetup.ts")]
pub struct SharedSetup {
    pub choices: Vec<Choice>,
    /// Names this version does not know.
    pub unknown: Vec<String>,
}

/// A recording that runs right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "RunningRecording.ts")]
pub struct RunningRecording {
    pub seconds: u32,
    /// Otherwise it ends with the game or when the time is up.
    pub can_stop: bool,
}

struct Site {
    game: Game,
    engine: Engine,
    mods: Mods,
    facts: Option<(Instant, Arc<GameFacts>)>,
}

struct Active {
    recorder: Recorder,
    note: Option<String>,
}

pub struct Hunter {
    data: PathBuf,
    presentmon: PathBuf,
    /// Tests and measurements: a fake game in this folder, and nothing outside of it is ever touched.
    test: Option<PathBuf>,
    memory: Mutex<Kept<Memory>>,
    list: RwLock<Arc<Catalogue>>,
    site: Mutex<Option<Site>>,
    pc: Mutex<Option<(Instant, Arc<Pc>)>>,
    package: Mutex<Option<(Package, Option<String>)>>,
    recording: Mutex<Option<Active>>,
    net: OnceLock<Net>,
    /// Ends the waiting of a play session.
    pub stop: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hunter {
    pub fn open(data: &Path, tools: &Path, test: Option<PathBuf>) -> Result<Self> {
        std::fs::create_dir_all(data).map_err(framehunter_core::error::at(data))?;
        framehunter_core::files::sweep(data);
        Ok(Self {
            data: data.to_path_buf(),
            presentmon: tools.join("PresentMon.exe"),
            test,
            memory: Mutex::new(Kept::open(data.join("framehunter.json"))?),
            list: RwLock::new(Arc::new(updates::current(data)?)),
            site: Mutex::new(None),
            pc: Mutex::new(None),
            package: Mutex::new(None),
            recording: Mutex::new(None),
            net: OnceLock::new(),
            stop: AtomicBool::new(false),
        })
    }

    pub fn data(&self) -> &Path {
        &self.data
    }

    pub fn is_test(&self) -> bool {
        self.test.is_some()
    }

    pub fn net(&self) -> Result<&Net> {
        if self.net.get().is_none() {
            let _ = self.net.set(Net::new()?);
        }
        self.net.get().ok_or_else(|| Error::Offline("no connection".into()))
    }

    pub fn list(&self) -> Arc<Catalogue> {
        self.list.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn settings(&self) -> Settings {
        lock(&self.memory).value.settings.clone()
    }

    pub fn set_settings(&self, settings: Settings) -> Result<()> {
        self.remember(|memory| memory.settings = settings)
    }

    pub fn memory(&self) -> Memory {
        lock(&self.memory).value.clone()
    }

    pub fn remember(&self, change: impl FnOnce(&mut Memory)) -> Result<()> {
        let mut memory = lock(&self.memory);
        change(&mut memory.value);
        memory.save()
    }

    /// Loads a newer signed list if there is one. `true` = it is in use now.
    pub async fn refresh_list(&self) -> Result<bool> {
        let serial = self.list().serial;
        let Some(newer) = updates::refresh(self.net()?, &self.data, serial).await? else { return Ok(false) };
        *self.list.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(newer);
        // The new list may ask for names nobody has looked up yet
        if let Some(site) = lock(&self.site).as_mut() {
            site.facts = None;
        }
        Ok(true)
    }

    // ------------------------------------------------------------------------------------------------- the game

    pub fn find_game(&self) -> Result<Game> {
        if let Some(root) = &self.test {
            let install =
                bl4_files::locate::Install::from_folder(&root.join("Game")).ok_or(Error::GameMissing)?;
            return Ok(Game { install, saved: root.join("Saved") });
        }
        let picked = lock(&self.memory).value.settings.game_folder.clone();
        Game::find(picked.as_deref().map(Path::new))
    }

    pub fn game_info(&self) -> Result<GameInfo> {
        use bl4_files::locate::Store;
        let game = self.find_game()?;
        let build = game.build().map(str::to_owned);
        let mut updated_from = None;
        let known = self.memory().build;
        match (&known, &build) {
            (None, Some(_)) => self.remember(|m| m.build.clone_from(&build))?,
            (Some(old), Some(new)) if old != new => updated_from = Some(old.clone()),
            _ => {}
        }
        Ok(GameInfo {
            folder: game.install.folder.display().to_string(),
            store: match game.install.store {
                Store::Steam => StoreName::Steam,
                Store::Epic => StoreName::Epic,
                Store::Other => StoreName::Other,
            },
            build,
            busy: game.install.busy,
            running: game::is_running(),
            started_once: game.config().join("GameUserSettings.ini").is_file(),
            updated_from,
            tested_build: self.list().tested_build.clone(),
        })
    }

    /// The user has seen that the game was updated.
    pub fn accept_build(&self) -> Result<()> {
        let build = self.find_game()?.build().map(str::to_owned);
        self.remember(|m| m.build = build)
    }

    pub fn pick_game(&self, folder: &str) -> Result<GameInfo> {
        let install = bl4_files::locate::Install::from_folder(Path::new(folder)).ok_or(Error::GameMissing)?;
        self.remember(|m| m.settings.game_folder = Some(install.folder.display().to_string()))?;
        *lock(&self.site) = None;
        self.game_info()
    }

    fn idle(&self) -> Result<()> {
        // Asked anew every time: the store may have started an update in the meantime
        self.find_game()?.check_idle()
    }

    fn outside(&self, game: &Game) -> Box<dyn Outside> {
        if self.test.is_some() { Box::new(Nothing) } else { Box::new(RealOutside::new(&game.install.exe())) }
    }

    fn with_site<T>(&self, work: impl FnOnce(&mut Site) -> Result<T>) -> Result<T> {
        let mut place = lock(&self.site);
        let game = self.find_game()?;
        let same = place
            .as_ref()
            .is_some_and(|s| s.game.install.folder == game.install.folder && s.game.saved == game.saved);
        if !same {
            let engine = Engine::open(&self.data, &game.config(), self.outside(&game))?;
            let mods = Mods::open(&self.data, &game.install)?;
            *place = Some(Site { game: game.clone(), engine, mods, facts: None });
        }
        let site = place.as_mut().ok_or(Error::GameMissing)?;
        site.game = game;
        work(site)
    }

    fn facts(&self, site: &mut Site, list: &Catalogue) -> Result<Arc<GameFacts>> {
        if let Some((_, facts)) =
            site.facts.as_ref().filter(|(time, _)| time.elapsed() < Duration::from_secs(20))
        {
            return Ok(facts.clone());
        }
        let facts = Arc::new(GameFacts::load(&self.data, &site.game, list)?);
        site.facts = Some((Instant::now(), facts.clone()));
        Ok(facts)
    }

    fn known_pc(&self) -> Arc<Pc> {
        let mut known = lock(&self.pc);
        if let Some((_, pc)) = known.as_ref().filter(|(time, _)| time.elapsed() < Duration::from_secs(60)) {
            return pc.clone();
        }
        let folder = self.find_game().ok().map(|g| g.install.folder);
        let pc = Arc::new(Pc::read(folder.as_deref()));
        *known = Some((Instant::now(), pc.clone()));
        pc
    }

    // --------------------------------------------------------------------------------------------- optimizations

    fn advised<T>(&self, work: impl FnOnce(Situation) -> Result<T>) -> Result<T> {
        let (list, pc) = (self.list(), self.known_pc());
        self.with_site(|site| {
            let facts = self.facts(site, &list)?;
            work(Situation { list: &list, facts: &facts, pc: &pc, engine: &site.engine })
        })
    }

    pub fn switches(&self) -> Result<Vec<Entry>> {
        self.advised(|situation| situation.overview())
    }

    pub fn advise(&self, goal: Goal) -> Result<Advice> {
        self.advised(|situation| situation.advise(goal))
    }

    /// Names from the page of myths that do exist in the user's game after all.
    pub fn known_names(&self) -> Result<Vec<String>> {
        let list = self.list();
        self.with_site(|site| {
            let facts = self.facts(site, &list)?;
            let names = list.myths.iter().flat_map(|m| &m.missing);
            Ok(names.filter(|name| facts.knows(name)).cloned().collect())
        })
    }

    pub fn change(&self, on: &[Choice], off: &[String], really: bool) -> Result<Outcome> {
        let list = self.list();
        let switches = on.iter().map(|choice| list.switch(choice)).collect::<Result<Vec<_>>>()?;
        self.with_site(|site| {
            let facts = self.facts(site, &list)?;
            let steps = switches.iter().flat_map(|s| &s.steps);
            if let Some(problem) = steps.clone().find_map(|(target, to)| facts.problem(target, to)) {
                return Err(Error::Invalid(format!("does not fit this version of the game: {problem:?}")));
            }
            // Two switches for the same thing: the new one replaces the old one
            let rivals = on.iter().filter_map(|c| list.tweak(&c.tweak)).flat_map(|t| &t.excludes);
            let is_on = |id: &&String| site.engine.records().iter().any(|r| r.switch == **id);
            let mut off = off.to_vec();
            off.extend(rivals.filter(is_on).cloned());
            off.sort();
            off.dedup();
            if really {
                site.engine.apply(&switches, &off, site.game.build(), || self.idle())
            } else {
                site.engine.preview(&switches, &off)
            }
        })
    }

    pub fn remove_everything(&self) -> Result<Outcome> {
        self.with_site(|site| site.engine.remove_all(site.game.build(), || self.idle()))
    }

    pub fn history(&self) -> Result<Vec<HistoryEntry>> {
        self.with_site(|site| Ok(site.engine.history().iter().rev().cloned().collect()))
    }

    // --------------------------------------------------------------------------------------------------- cleaning up

    pub fn leftovers(&self) -> Result<Leftovers> {
        self.with_site(|site| leftovers::look(&site.engine, &site.game))
    }

    pub fn clean(&self, lines: &[ForeignLine]) -> Result<()> {
        self.with_site(|site| site.engine.clean(lines, site.game.build(), || self.idle()))
    }

    pub fn undo_cleaning(&self, id: i64) -> Result<()> {
        self.with_site(|site| site.engine.undo_cleaning(id, site.game.build(), || self.idle()))
    }

    pub fn space(&self) -> Result<Space> {
        space::look(&self.find_game()?.install)
    }

    /// Returns the bytes that are free now.
    pub fn empty_space(&self, wish: &SpaceWish) -> Result<u64> {
        // Mods and switches wait meanwhile: nothing else may change the game's folder
        self.with_site(|site| space::empty(&site.game.install, wish, || self.idle()))
    }

    // ------------------------------------------------------------------------------------------------------- sharing

    pub fn share_code(&self) -> Result<String> {
        let choices: Vec<Choice> = self.switches()?.into_iter().filter_map(|e| e.chosen).collect();
        Ok(share::write(&self.list(), &choices))
    }

    pub fn read_code(&self, code: &str) -> Result<SharedSetup> {
        let (choices, unknown) = share::read(&self.list(), code)?;
        Ok(SharedSetup { choices, unknown })
    }

    // ------------------------------------------------------------------------------------------------ PC and care

    pub fn pc_check(&self) -> PcCheck {
        *lock(&self.pc) = None;
        let pc = self.known_pc();
        let findings = pc::check::check(&pc, &pc::programs(250), today());
        PcCheck { pc: (*pc).clone(), findings }
    }

    pub fn crashes(&self, days: u32) -> Result<Vec<Crash>> {
        Ok(crashes::all(&self.find_game()?.saved, changes::now() - i64::from(days) * 86_400))
    }

    pub fn saves(&self) -> Result<Saves> {
        Ok(Saves::new(self.find_game()?.saves(), &self.data))
    }

    pub fn saves_view(&self) -> Result<SavesView> {
        let saves = self.saves()?;
        Ok(SavesView { current: saves.current()?, backups: saves.all() })
    }

    /// `false` = nothing has changed since the last copy.
    pub fn back_up(&self) -> Result<bool> {
        Ok(self.saves()?.back_up(BackupReason::Manual)?.is_some())
    }

    pub fn restore(&self, id: i64, only: Option<&[String]>) -> Result<()> {
        self.saves()?.restore(id, only, || self.idle())
    }

    // ------------------------------------------------------------------------------------------------------ mods

    fn with_mods<T>(&self, work: impl FnOnce(&mut Mods, Option<&str>) -> Result<T>) -> Result<T> {
        self.with_site(|site| {
            let build = site.game.build().map(str::to_owned);
            work(&mut site.mods, build.as_deref())
        })
    }

    pub fn mods_view(&self) -> Result<ModsView> {
        self.with_mods(|mods, _| {
            let list = mods.all().iter().map(|one| ModEntry { one: one.clone(), state: mods.state(one) });
            Ok(ModsView {
                mods: list.collect(),
                foreign: mods.foreign(),
                conflicts: mods.conflicts(),
                sdk: mods.sdk(),
                parked: mods.is_parked(),
            })
        })
    }

    /// `entry`: where it came from, if it was loaded from the mod database.
    pub fn open_package(&self, paths: &[PathBuf], entry: Option<String>) -> Result<PackageView> {
        let newest = self.with_mods(|mods, _| Ok(mods.newest_patch()))?;
        let package = Package::open(&self.data, paths, newest)?;
        let view = PackageView { found: package.found.clone(), refused: package.refused.clone() };
        *lock(&self.package) = Some((package, entry));
        Ok(view)
    }

    pub fn close_package(&self) {
        *lock(&self.package) = None;
    }

    /// Takes the chosen ones over and, if wanted, switches them on. Mods can damage saves: these are copied first.
    pub fn add_mods(&self, chosen: &[usize], on: bool) -> Result<Vec<String>> {
        let Some((package, entry)) = lock(&self.package).take() else {
            return Err(Error::Invalid("there is no open download".into()));
        };
        let found: Vec<_> = chosen.iter().filter_map(|i| package.found.get(*i)).collect();
        let ids = self.with_mods(|mods, _| mods.add(&found, entry.as_deref(), || self.idle()))?;
        if on {
            for id in &ids {
                self.switch_mod(id, true)?;
            }
        }
        Ok(ids)
    }

    pub fn switch_mod(&self, id: &str, on: bool) -> Result<Vec<String>> {
        if on {
            self.saves()?.back_up(BackupReason::BeforeMods)?;
        }
        self.with_mods(|mods, build| mods.switch(id, on, build, || self.idle()))
    }

    pub fn remove_mod(&self, id: &str) -> Result<Vec<String>> {
        self.with_mods(|mods, _| mods.remove(id, || self.idle()))
    }

    pub fn take_over(&self, name: &str) -> Result<Vec<String>> {
        self.with_mods(|mods, _| mods.take_over(name, &self.data, || self.idle()))
    }

    pub fn park_mods(&self, park: bool) -> Result<()> {
        self.with_mods(|mods, _| mods.park(park, || self.idle()))
    }

    pub fn install_sdk(&self, archive: &[u8], version: &str) -> Result<()> {
        self.with_mods(|mods, _| mods.install_sdk(archive, version, || self.idle()))
    }

    pub fn remove_sdk(&self) -> Result<Vec<String>> {
        self.with_mods(|mods, _| mods.remove_sdk(|| self.idle()))
    }

    pub fn database(&self) -> Result<mods::database::Database> {
        mods::database::kept(&self.data)
    }

    // ------------------------------------------------------------------------------------------------- measuring

    pub fn record_access(&self) -> RecordAccess {
        if self.test.is_some() { RecordAccess::Ask } else { access::access() }
    }

    pub fn set_record_access(&self, member: bool) -> Result<()> {
        if self.test.is_some() {
            return Err(Error::Declined);
        }
        access::set(member)
    }

    pub fn start_recording(&self, note: Option<String>) -> Result<()> {
        let mut place = lock(&self.recording);
        if place.is_some() {
            return Err(Error::Invalid("a recording is running already".into()));
        }
        let recorder = Recorder::start(&self.presentmon, GAME, &self.data, LONGEST)?;
        *place = Some(Active { recorder, note });
        Ok(())
    }

    pub fn running_recording(&self) -> Option<RunningRecording> {
        let place = lock(&self.recording);
        let active = place.as_ref()?;
        Some(RunningRecording { seconds: active.recorder.seconds(), can_stop: active.recorder.can_stop() })
    }

    /// The game was closed or the time is up.
    pub fn recording_is_over(&self) -> bool {
        lock(&self.recording).as_ref().is_some_and(|active| !active.recorder.is_running())
    }

    pub fn finish_recording(&self) -> Result<Recording> {
        let mut place = lock(&self.recording);
        let active = place.take().ok_or_else(|| Error::Invalid("no recording is running".into()))?;
        if active.recorder.is_running() && !active.recorder.can_stop() {
            *place = Some(active);
            return Err(Error::GameRunning);
        }
        drop(place);
        let pc = self.known_pc();
        let memory = pc.main_chip().map_or(0, |chip| chip.memory_mb);
        let analysis = active.recorder.finish(memory, pc.screen.map(|s| s.hertz))?;
        let recording = Recording {
            id: changes::now(),
            note: active.note,
            build: self.find_game().ok().and_then(|g| g.build().map(str::to_owned)),
            switches: self.on_now(),
            analysis,
        };
        self.recordings().save(&recording)?;
        Ok(recording)
    }

    fn on_now(&self) -> Vec<String> {
        let states = self.with_site(|site| site.engine.states()).unwrap_or_default();
        states.into_iter().filter(|(_, state)| *state != SwitchState::Lost).map(|(id, _)| id).collect()
    }

    pub fn recordings(&self) -> Recordings {
        Recordings::new(&self.data)
    }

    pub fn note_recording(&self, id: i64, note: Option<String>) -> Result<()> {
        let all = self.recordings().all();
        let mut one =
            all.into_iter().find(|r| r.id == id).ok_or_else(|| Error::Invalid("it is gone".into()))?;
        one.note = note.map(|n| n.chars().take(200).collect());
        self.recordings().save(&one)
    }

    pub fn compare(&self, before: &[i64], after: &[i64]) -> Option<Comparison> {
        let all = self.recordings().all();
        let side = |ids: &[i64]| -> Vec<_> {
            all.iter().filter(|r| ids.contains(&r.id)).map(|r| &r.analysis.stats).collect()
        };
        measure::compare(&side(before), &side(after))
    }

    pub fn stop_waiting(&self) {
        self.stop.store(true, SeqCst);
    }
}

/// Year, month, day in the time of this PC.
fn today() -> [u32; 3] {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: no parameters.
    let time = unsafe { GetLocalTime() };
    [time.wYear.into(), time.wMonth.into(), time.wDay.into()]
}

#[cfg(test)]
mod tests {
    use framehunter_core::advice::Hurdle;
    use framehunter_core::leftovers::LineVerdict;
    use framehunter_core::testing::fake_game;

    use super::*;

    struct World {
        _dir: tempfile::TempDir,
        hunter: Hunter,
    }

    fn world() -> World {
        let dir = tempfile::tempdir().unwrap();
        fake_game(dir.path()).unwrap();
        let hunter = Hunter::open(&dir.path().join("data"), dir.path(), Some(dir.path().into())).unwrap();
        World { _dir: dir, hunter }
    }

    #[test]
    fn a_whole_visit() {
        let World { hunter, _dir } = world();
        let info = hunter.game_info().unwrap();
        assert!(info.started_once && !info.busy && info.updated_from.is_none());
        let advice = hunter.advise(Goal::Smooth).unwrap();
        assert!(advice.proposals.len() >= 8, "{advice:#?}");
        let choices: Vec<Choice> =
            advice.proposals.iter().filter(|p| p.solid).map(|p| p.choice.clone()).collect();
        let plan = hunter.change(&choices, &[], false).unwrap();
        assert!(
            plan.steps.len() >= choices.len() && hunter.history().unwrap().is_empty(),
            "only a look ahead"
        );
        hunter.change(&choices, &[], true).unwrap();
        let on = hunter.switches().unwrap().into_iter().filter(|e| e.state.is_some()).count();
        assert_eq!(on, choices.len());
        let code = hunter.share_code().unwrap();
        assert_eq!(hunter.read_code(&code).unwrap().choices.len(), choices.len());
        assert!(
            hunter.advise(Goal::Smooth).unwrap().proposals.iter().all(|p| !p.solid),
            "nothing left to do"
        );
        let outcome = hunter.remove_everything().unwrap();
        assert!(outcome.files.iter().all(|f| f.as_before));
        assert_eq!(hunter.history().unwrap().len(), 2);
    }

    #[test]
    fn rivals_replace_each_other() {
        let World { hunter, _dir } = world();
        let choice = |tweak: &str| Choice { tweak: tweak.into(), variant: "on".into(), value: None };
        hunter.change(&[choice("outlines")], &[], true).unwrap();
        hunter.change(&[choice("no-outlines")], &[], true).unwrap();
        let on: Vec<String> =
            hunter.switches().unwrap().into_iter().filter(|e| e.state.is_some()).map(|e| e.tweak).collect();
        assert_eq!(on, ["no-outlines"]);
    }

    #[test]
    fn gives_room_back_but_never_the_voices_the_game_needs() {
        let World { hunter, _dir } = world();
        let before = hunter.space().unwrap();
        let names: Vec<&str> = before.voices.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(names, ["English(US)", "French(France)", "German", "Italian"]);
        assert!(before.old_copies.there > 4 << 20 && before.old_copies.gone == 0);

        let wish = |voices: &[&str]| SpaceWish {
            old_copies: true,
            voices: voices.iter().map(|v| (*v).to_owned()).collect(),
        };
        assert!(matches!(hunter.empty_space(&wish(&["English(US)"])), Err(Error::NotAllowed(_))));
        let won = hunter.empty_space(&wish(&["Italian"])).unwrap();
        let after = hunter.space().unwrap();
        assert_eq!(after.used, before.used - won);
        assert_eq!((after.old_copies.there, after.voices[3].room.there), (0, 0));
        assert_eq!(after.voices[1], before.voices[1]);
        // The app still sees the same game
        assert!(hunter.switches().unwrap().iter().all(|e| !matches!(e.hurdle, Some(Hurdle::Paused(_)))));
    }

    #[test]
    fn takes_lines_of_other_tools_out_and_back() {
        let World { hunter, _dir } = world();
        assert!(hunter.leftovers().unwrap().lines.is_empty());
        let file = hunter.find_game().unwrap().config().join("Engine.ini");
        std::fs::write(&file, "[SystemSettings]\nr.NoSuchThing=1\ngbx.Critters.Enabled=0\n").unwrap();
        let found = hunter.leftovers().unwrap().lines;
        let dead: Vec<ForeignLine> =
            found.iter().filter(|l| l.verdict == LineVerdict::Unknown).map(|l| l.line.clone()).collect();
        assert_eq!((found.len(), dead.len()), (2, 1));
        hunter.clean(&dead).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[SystemSettings]\ngbx.Critters.Enabled=0\n");
        assert_eq!(hunter.history().unwrap()[0].cleaned, 1);
        let id = hunter.leftovers().unwrap().cleanings[0].id;
        hunter.undo_cleaning(id).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("r.NoSuchThing=1"));
    }

    #[test]
    fn a_test_never_leaves_its_folder() {
        let World { hunter, _dir } = world();
        let power = Choice { tweak: "nvidia-power".into(), variant: "on".into(), value: None };
        assert!(matches!(hunter.change(&[power], &[], true), Err(Error::NotAllowed(_))));
        assert!(matches!(hunter.set_record_access(true), Err(Error::Declined)));
    }

    #[test]
    fn remembers_settings_and_notices_a_new_version() {
        let World { hunter, _dir } = world();
        let settings = Settings { update_every: UpdateInterval::Never, ..hunter.settings() };
        hunter.set_settings(settings.clone()).unwrap();
        let again = Hunter::open(hunter.data(), Path::new("."), hunter.test.clone()).unwrap();
        assert_eq!(again.settings(), settings);
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(), Settings::default());
        assert!(
            UpdateInterval::Never.seconds().is_none() && Settings::default().update_every.seconds().is_some()
        );
        assert!(!Settings::default().notice_game && Settings::default().play.close.is_empty());
        assert_eq!(today()[0] / 1000, 2);
    }

    #[test]
    fn backs_up_and_checks_the_pc() {
        let World { hunter, _dir } = world();
        assert!(hunter.back_up().unwrap() && !hunter.back_up().unwrap());
        let view = hunter.saves_view().unwrap();
        assert_eq!((view.current.len(), view.backups.len()), (3, 1));
        assert!(!hunter.pc_check().findings.is_empty());
        assert!(hunter.mods_view().unwrap().mods.is_empty());
        assert!(hunter.running_recording().is_none() && hunter.finish_recording().is_err());
    }
}
