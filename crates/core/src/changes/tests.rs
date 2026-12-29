use std::cell::Cell;
use std::sync::{Arc, Mutex};

use super::*;

/// Stands in for Windows and the driver.
#[derive(Clone, Default)]
struct Fake {
    values: Arc<Mutex<BTreeMap<SystemSetting, String>>>,
    refuse: Arc<Mutex<Option<SystemSetting>>>,
}

impl Outside for Fake {
    fn read(&self, setting: SystemSetting) -> Result<Option<String>> {
        Ok(self.values.lock().unwrap().get(&setting).cloned())
    }

    fn write(&self, setting: SystemSetting, value: Option<&str>) -> Result<()> {
        if *self.refuse.lock().unwrap() == Some(setting) {
            return Err(Error::Invalid("refused".into()));
        }
        let mut values = self.values.lock().unwrap();
        match value {
            Some(value) => _ = values.insert(setting, value.into()),
            None => _ = values.remove(&setting),
        }
        Ok(())
    }
}

struct World {
    dir: tempfile::TempDir,
    outside: Fake,
}

impl World {
    fn new(files: &[(&str, &str)]) -> Self {
        let world = Self { dir: tempfile::tempdir().unwrap(), outside: Fake::default() };
        std::fs::create_dir_all(world.config()).unwrap();
        for (name, text) in files {
            std::fs::write(world.config().join(name), text).unwrap();
        }
        world
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join("Config")
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("Data")
    }

    fn engine(&self) -> Engine {
        Engine::open(&self.data(), &self.config(), Box::new(self.outside.clone())).unwrap()
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.config().join(name)).ok()
    }
}

fn ini(file: IniFile, section: &str, key: &str) -> Target {
    Target::Ini { file, section: section.into(), key: key.into() }
}

fn fog(value: &str) -> Switch {
    switch("fog", &[(ini(IniFile::Engine, SYSTEM_SETTINGS, "r.Fog"), value)])
}

fn switch(id: &str, steps: &[(Target, &str)]) -> Switch {
    Switch { id: id.into(), steps: steps.iter().map(|(t, v)| (t.clone(), (*v).to_owned())).collect() }
}

fn idle() -> Result<()> {
    Ok(())
}

fn off(id: &str) -> Vec<String> {
    vec![id.to_owned()]
}

const MENU: &str = "[/Script/OakGame.OakUIGameUserSettings]\r\nActiveGraphicsPreset=medium\r\nGraphicsSettings=((\"Textures\", \"High\"))\r\nFrameRateLimit=0.000000\r\n";
const MINE: &str = "; my own notes\r\n[SystemSettings]\r\nr.Fog=1\r\nr.Bloom=0 ; keep\r\n\r\n[Other]\r\nx=1";

#[test]
fn everything_can_be_taken_back_byte_for_byte() {
    let world = World::new(&[("GameUserSettings.ini", MENU), ("Engine.ini", MINE)]);
    let mut engine = world.engine();
    let input = switch("mouse", &[(ini(IniFile::Input, INPUT_SETTINGS, "bEnableMouseSmoothing"), "False")]);
    let many = switch(
        "effects",
        &[
            (ini(IniFile::Engine, SYSTEM_SETTINGS, "r.EmitterSpawnRateScale"), "0.25"),
            (Target::Graphics { option: "Fog".into() }, "Low"),
            (Target::Graphics { option: "Textures".into() }, "Low"),
            (Target::Profile { variable: "r.VolumetricFog.GridPixelSize".into() }, "32"),
            (Target::System { setting: SystemSetting::NvidiaShaderCache }, "32768"),
        ],
    );
    engine.apply(&[fog("0"), input, many], &[], Some("26007962"), idle).unwrap();
    let engine_ini = world.text("Engine.ini").unwrap();
    assert!(
        engine_ini.contains("r.Fog=0\r\nr.Bloom=0 ; keep\r\nr.EmitterSpawnRateScale=0.25\r\n"),
        "{engine_ini}"
    );
    assert!(
        world.text("GameUserSettings.ini").unwrap().contains("((\"Textures\", \"Low\"),(\"Fog\", \"Low\"))")
    );
    assert_eq!(
        world.text("Input.ini").unwrap(),
        "[/Script/Engine.InputSettings]\r\nbEnableMouseSmoothing=False\r\n"
    );
    assert_eq!(
        world.text("DeviceProfiles.ini").unwrap(),
        "[Windows DeviceProfile]\r\n+CVars=r.VolumetricFog.GridPixelSize=32\r\n"
    );
    assert_eq!(world.outside.values.lock().unwrap().len(), 1);

    let outcome = engine.remove_all(None, idle).unwrap();
    assert!(outcome.files.len() == 4 && outcome.files.iter().all(|f| f.as_before), "{outcome:?}");
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
    assert_eq!(world.text("GameUserSettings.ini").unwrap(), MENU);
    assert_eq!(world.text("Input.ini"), None, "files we created are gone");
    assert_eq!(world.text("DeviceProfiles.ini"), None);
    assert!(world.outside.values.lock().unwrap().is_empty());
    assert!(engine.records().is_empty());
}

#[test]
fn switches_come_off_in_any_order() {
    let a = || switch("a", &[(ini(IniFile::Engine, SYSTEM_SETTINGS, "r.A"), "1")]);
    let b = || switch("b", &[(ini(IniFile::Engine, SYSTEM_SETTINGS, "r.B"), "1")]);
    for start in [None, Some("[X]\r\ny=1\r\n"), Some(MINE), Some("\r\n")] {
        for order in [["a", "b"], ["b", "a"]] {
            let world = World::new(&start.map(|s| ("Engine.ini", s)).into_iter().collect::<Vec<_>>());
            // Each step with a fresh engine, as after a restart of the app
            world.engine().apply(&[a()], &[], None, idle).unwrap();
            world.engine().apply(&[b()], &[], None, idle).unwrap();
            for id in order {
                world.engine().apply(&[], &off(id), None, idle).unwrap();
            }
            assert_eq!(world.text("Engine.ini").as_deref(), start, "{order:?}");
        }
    }
}

#[test]
fn a_value_somebody_else_changed_stays() {
    let world = World::new(&[("Engine.ini", MINE)]);
    let mut engine = world.engine();
    engine.apply(&[fog("0")], &[], None, idle).unwrap();
    std::fs::write(world.config().join("Engine.ini"), MINE.replace("r.Fog=1", "r.Fog=5")).unwrap();
    assert_eq!(engine.states().unwrap()["fog"], SwitchState::Lost);
    let outcome = engine.apply(&[], &off("fog"), None, idle).unwrap();
    assert_eq!(outcome.steps[0].kind, StepKind::Foreign);
    assert!(world.text("Engine.ini").unwrap().contains("r.Fog=5"));
    assert!(!outcome.files[0].as_before);
    assert!(engine.records().is_empty(), "and it is not ours any more");
}

#[test]
fn a_value_that_is_already_right_is_not_lost_when_switching_off() {
    let world = World::new(&[("Engine.ini", "[SystemSettings]\nr.Fog=0\n")]);
    let mut engine = world.engine();
    let outcome = engine.apply(&[fog("0")], &[], None, idle).unwrap();
    assert_eq!(outcome.steps[0].kind, StepKind::Already);
    engine.apply(&[], &off("fog"), None, idle).unwrap();
    assert_eq!(world.text("Engine.ini").unwrap(), "[SystemSettings]\nr.Fog=0\n");
}

#[test]
fn a_new_version_of_a_switch_keeps_the_first_before() {
    let world = World::new(&[("Engine.ini", MINE)]);
    let mut engine = world.engine();
    let old = switch(
        "x",
        &[
            (ini(IniFile::Engine, SYSTEM_SETTINGS, "r.Fog"), "0"),
            (ini(IniFile::Engine, SYSTEM_SETTINGS, "r.Gone"), "1"),
        ],
    );
    engine.apply(&[old], &[], None, idle).unwrap();
    // The catalogue changed the switch: another value, and one variable less
    let new = switch("x", &[(ini(IniFile::Engine, SYSTEM_SETTINGS, "r.Fog"), "2")]);
    engine.apply(&[new], &[], None, idle).unwrap();
    let text = world.text("Engine.ini").unwrap();
    assert!(text.contains("r.Fog=2") && !text.contains("r.Gone"));
    engine.remove_all(None, idle).unwrap();
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
}

#[test]
fn two_switches_cannot_own_the_same_value() {
    let world = World::new(&[]);
    let mut engine = world.engine();
    engine.apply(&[fog("0")], &[], None, idle).unwrap();
    let other = switch("clear-air", &[(ini(IniFile::Engine, "systemsettings", "R.FOG"), "0")]);
    assert!(engine.apply(std::slice::from_ref(&other), &[], None, idle).is_err());
    engine.apply(&[other], &off("fog"), None, idle).unwrap();
    assert_eq!(engine.records().len(), 1);
    engine.remove_all(None, idle).unwrap();
    assert_eq!(world.text("Engine.ini"), None);
}

#[test]
fn previewing_changes_nothing() {
    let world = World::new(&[("Engine.ini", MINE)]);
    let engine = world.engine();
    let plan = engine.preview(&[fog("0")], &[]).unwrap();
    assert_eq!((plan.steps[0].now.as_deref(), plan.steps[0].then.as_deref()), (Some("1"), Some("0")));
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
    assert!(engine.records().is_empty() && !world.data().join("changes.json").exists());
}

#[test]
fn nothing_is_written_while_the_game_runs() {
    let world = World::new(&[("Engine.ini", MINE)]);
    let running = || Err(Error::GameRunning);
    assert!(matches!(world.engine().apply(&[fog("0")], &[], None, running), Err(Error::GameRunning)));
    // Started in the very moment between checking and writing
    let calls = Cell::new(0);
    let late = || {
        calls.set(calls.get() + 1);
        if calls.get() > 1 { Err(Error::GameRunning) } else { Ok(()) }
    };
    assert!(world.engine().apply(&[fog("0")], &[], None, late).is_err());
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
    assert!(world.engine().records().is_empty());
}

#[test]
fn a_failing_step_takes_the_whole_run_back() {
    let world = World::new(&[("Engine.ini", MINE)]);
    *world.outside.refuse.lock().unwrap() = Some(SystemSetting::NvidiaPower);
    let both = switch(
        "both",
        &[
            (ini(IniFile::Engine, SYSTEM_SETTINGS, "r.Fog"), "0"),
            (Target::System { setting: SystemSetting::NvidiaShaderCache }, "32768"),
            (Target::System { setting: SystemSetting::NvidiaPower }, "1"),
        ],
    );
    let mut engine = world.engine();
    // Taking back meets the refusal again: the run stays open and is finished at the next start
    assert!(engine.apply(&[both], &[], None, idle).is_err());
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
    *world.outside.refuse.lock().unwrap() = None;
    let engine = world.engine();
    assert!(world.outside.values.lock().unwrap().is_empty());
    assert!(engine.records().is_empty() && engine.journal.value.pending.is_none());
}

#[test]
fn a_cut_off_run_is_taken_back_at_the_next_start() {
    let world = World::new(&[("Engine.ini", MINE)]);
    world.engine().apply(&[fog("0")], &[], None, idle).unwrap();
    let before = world.text("Engine.ini").unwrap();
    let mut engine = world.engine();
    // As if the power went out after writing two files, before the run was recorded
    let mut desk = Desk::default();
    engine.put(&mut desk, &ini(IniFile::Engine, SYSTEM_SETTINGS, "r.B"), Some("1")).unwrap();
    engine.put(&mut desk, &Target::Profile { variable: "r.C".into() }, Some("1")).unwrap();
    let changed = [IniFile::Engine, IniFile::DeviceProfiles];
    engine.snapshot(&desk, &changed).unwrap();
    engine.journal.value.pending = Some(Pending { files: changed.to_vec(), system: Vec::new() });
    engine.journal.save().unwrap();
    engine.write_all(&desk, &changed, &[]).unwrap();
    assert!(world.text("DeviceProfiles.ini").is_some());
    drop(engine);

    let engine = world.engine();
    assert_eq!(world.text("Engine.ini").unwrap(), before);
    assert_eq!(world.text("DeviceProfiles.ini"), None);
    assert_eq!(engine.records().len(), 1);
    assert!(!world.data().join("pending").exists());
}

#[test]
fn a_read_only_file_stays_read_only() {
    let world = World::new(&[("Engine.ini", MINE)]);
    let path = world.config().join("Engine.ini");
    files::set_read_only(&path, true).unwrap();
    let mut engine = world.engine();
    engine.apply(&[fog("0")], &[], None, idle).unwrap();
    assert!(files::is_read_only(&path) && world.text("Engine.ini").unwrap().contains("r.Fog=0"));
    engine.remove_all(None, idle).unwrap();
    assert!(files::is_read_only(&path));
    assert_eq!(world.text("Engine.ini").unwrap(), MINE);
    files::set_read_only(&path, false).unwrap();
}

#[test]
fn an_unknown_list_of_options_is_left_alone() {
    let odd = "[/Script/OakGame.OakUIGameUserSettings]\nGraphicsSettings=something new\n";
    let world = World::new(&[("GameUserSettings.ini", odd)]);
    let change = switch("t", &[(Target::Graphics { option: "Textures".into() }, "Low")]);
    assert!(matches!(world.engine().apply(&[change], &[], None, idle), Err(Error::Damaged { .. })));
    assert_eq!(world.text("GameUserSettings.ini").unwrap(), odd);
}

#[test]
fn values_outside_the_allow_list_never_get_that_far() {
    let world = World::new(&[]);
    let evil = switch("evil", &[(ini(IniFile::Engine, "OnlineSubsystem", "DefaultPlatformService"), "Null")]);
    assert!(matches!(world.engine().apply(&[evil], &[], None, idle), Err(Error::NotAllowed(_))));
    assert_eq!(world.text("Engine.ini"), None);
}

#[test]
fn remembers_what_was_done() {
    let world = World::new(&[]);
    world.engine().apply(&[fog("0")], &[], Some("1"), idle).unwrap();
    world.engine().apply(&[], &off("fog"), Some("2"), idle).unwrap();
    let engine = world.engine();
    let history: Vec<_> =
        engine.history().iter().map(|h| (h.on.len(), h.off.len(), h.build.clone())).collect();
    assert_eq!(history, [(1, 0, Some("1".into())), (0, 1, Some("2".into()))]);
}

const PACKAGE: &str = "; Ultimate Engine.ini\r\n[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\n; speed\r\nr.NoSuchThing=1\r\nr.Fog=1\r\nr.Bloom=0\r\n\r\n[ConsoleVariables]\r\nr.Other=1\r\n";

fn names(lines: &[ForeignLine]) -> Vec<&str> {
    lines.iter().map(|l| l.name.as_str()).collect()
}

#[test]
fn lines_of_other_tools_go_and_come_back() {
    let profiles = "[Windows DeviceProfile]\r\n+CVars=r.Lumen.X=1\r\n";
    let world = World::new(&[("Engine.ini", PACKAGE), ("DeviceProfiles.ini", profiles)]);
    let mut engine = world.engine();
    let found = engine.foreign().unwrap();
    assert_eq!(names(&found), ["r.NoSuchThing", "r.Fog", "r.Bloom", "r.Other", "r.Lumen.X"]);
    assert_eq!((found[4].file, found[4].value.as_str()), (IniFile::DeviceProfiles, "1"));

    // A switch takes a line over: it is not foreign any more
    engine.apply(&[fog("0")], &[], None, idle).unwrap();
    let found = engine.foreign().unwrap();
    assert_eq!(names(&found), ["r.NoSuchThing", "r.Bloom", "r.Other", "r.Lumen.X"]);

    engine.clean(&found, None, idle).unwrap();
    let left = "; Ultimate Engine.ini\r\n[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\n; speed\r\nr.Fog=0\r\n\r\n";
    assert_eq!(world.text("Engine.ini").unwrap(), left);
    assert_eq!(world.text("DeviceProfiles.ini").unwrap(), "");
    assert!(engine.foreign().unwrap().is_empty());
    assert_eq!((engine.cleanings()[0].lines, engine.history().last().unwrap().cleaned), (4, 4));

    // Everything back, in whatever order things were switched
    engine
        .apply(
            &[switch("critters", &[(ini(IniFile::Engine, SYSTEM_SETTINGS, "gbx.Critters.Enabled"), "0")])],
            &[],
            None,
            idle,
        )
        .unwrap();
    let outcome = world.engine().remove_all(None, idle).unwrap();
    assert!(outcome.files.iter().all(|f| f.as_before), "{outcome:?}");
    assert_eq!(world.text("Engine.ini").unwrap(), PACKAGE);
    assert_eq!(world.text("DeviceProfiles.ini").unwrap(), profiles);
    assert!(!world.data().join("cleaned").join("1").exists());
}

#[test]
fn a_cleaning_can_be_undone_while_switches_are_on() {
    let world = World::new(&[("Engine.ini", PACKAGE)]);
    let mut engine = world.engine();
    let all = engine.foreign().unwrap();
    engine.clean(&all, None, idle).unwrap();
    assert_eq!(
        world.text("Engine.ini").unwrap(),
        "; Ultimate Engine.ini\r\n[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n"
    );
    engine.apply(&[fog("0")], &[], None, idle).unwrap();
    engine.undo_cleaning(engine.cleanings()[0].id, None, idle).unwrap();
    let text = world.text("Engine.ini").unwrap();
    assert!(text.contains("r.NoSuchThing=1\r\nr.Fog=1\r\nr.Bloom=0") && text.contains("r.Other=1"), "{text}");
    // Unreal takes the last line, and that is the one of the switch
    assert_eq!(Ini::parse(text.as_bytes()).get(SYSTEM_SETTINGS, "r.Fog"), Some("0"));
    assert_eq!(engine.states().unwrap()["fog"], SwitchState::On);
}

#[test]
fn only_lines_that_are_still_there_are_taken_out() {
    let world = World::new(&[("Engine.ini", PACKAGE)]);
    let mut engine = world.engine();
    let all = engine.foreign().unwrap();
    std::fs::write(world.config().join("Engine.ini"), PACKAGE.replace("r.Fog=1", "r.Fog=2")).unwrap();
    assert!(matches!(engine.clean(&all, None, idle), Err(Error::Invalid(_))));
    assert!(matches!(engine.clean(&all[..1], None, || Err(Error::GameRunning)), Err(Error::GameRunning)));
    assert!(world.text("Engine.ini").unwrap().contains("r.NoSuchThing"));
    assert!(engine.cleanings().is_empty());
    assert!(engine.undo_cleaning(5, None, idle).is_err());
}

#[test]
fn a_cut_off_cleaning_leaves_the_old_file() {
    let world = World::new(&[("Engine.ini", PACKAGE)]);
    let mut engine = world.engine();
    let all = engine.foreign().unwrap();
    // The game starts between the check and the write
    let asked = Cell::new(0);
    let starts = || {
        asked.set(asked.get() + 1);
        if asked.get() > 1 { Err(Error::GameRunning) } else { Ok(()) }
    };
    assert!(matches!(engine.clean(&all, None, starts), Err(Error::GameRunning)));
    assert_eq!(world.text("Engine.ini").unwrap(), PACKAGE);
    let engine = world.engine();
    assert_eq!(world.text("Engine.ini").unwrap(), PACKAGE);
    assert!(engine.cleanings().is_empty());
}
