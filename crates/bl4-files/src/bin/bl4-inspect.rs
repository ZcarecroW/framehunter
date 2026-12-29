//! Looks into the installed Borderlands 4 without changing anything.

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use bl4_files::config::GameConfig;
use bl4_files::exe::ExeNames;
use bl4_files::layers::{GamePaks, PakName};
use bl4_files::locate::{self, Install};
use bl4_files::pak::Pak;
use bl4_files::toc::Toc;
use bl4_files::waste::{self, Waste};

const HELP: &str = "bl4-inspect [--game <folder>] <command>

  check <name>...            does the console variable or launch option exist in the program?
  show <variable>...         the game's own value, and which menu option sets it
  options [option]           what each graphics option sets
  list <text>                files whose path contains the text, with patch level and pak
  extract <text> <folder>    copies the newest version of those files out of the paks
  pak <file>                 what a mod pak replaces, and whether the game would load it
  waste                      room that old patches and other voice languages take";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

type Outcome = Result<(), String>;

fn run(args: &[String]) -> Outcome {
    let (game, rest) = match args {
        [flag, folder, rest @ ..] if flag == "--game" => (Some(PathBuf::from(folder)), rest),
        rest => (None, rest),
    };
    let [command, rest @ ..] = rest else { return Err(HELP.into()) };
    if let ("pak", [file]) = (command.as_str(), rest) {
        return pak(Path::new(file), find(game).ok().as_ref());
    }
    match (command.as_str(), rest) {
        ("check", names @ [_, ..]) => check(&find(game)?, names),
        ("show", names @ [_, ..]) => show(&find(game)?, names),
        ("options", []) => options(&find(game)?, None),
        ("options", [name]) => options(&find(game)?, Some(name)),
        ("list", [text]) => list(&find(game)?, text),
        ("extract", [text, folder]) => extract(&find(game)?, text, Path::new(folder)),
        ("waste", []) => waste(&find(game)?),
        _ => Err(HELP.into()),
    }
}

fn find(folder: Option<PathBuf>) -> Result<Install, String> {
    let found = match folder {
        Some(folder) => Install::from_folder(&folder),
        None => locate::find_all().into_iter().next(),
    };
    found.ok_or_else(|| "Borderlands 4 was not found. Name its folder with --game <folder>.".into())
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn check(game: &Install, names: &[String]) -> Outcome {
    let exe = ExeNames::open(&game.exe()).map_err(text)?;
    for name in names {
        println!("{}  {name}", if exe.contains(name) { "exists " } else { "MISSING" });
    }
    Ok(())
}

fn show(game: &Install, names: &[String]) -> Outcome {
    let config = GameConfig::load(&GamePaks::scan(&game.paks()).map_err(text)?).map_err(text)?;
    let exe = ExeNames::open(&game.exe()).map_err(text)?;
    for name in names {
        println!("{name}{}", if exe.contains(name) { "" } else { "  (not in the program: does nothing)" });
        let Some(variable) = config.variable(name) else {
            println!("  no value in the game's files: the engine's own default applies");
            continue;
        };
        if let Some((value, file)) = &variable.default {
            println!("  {value:<12} {file}");
        }
        if let Some(value) = &variable.profile {
            println!("  {value:<12} device profile of every PC (beats Engine.ini)");
        }
        for level in &variable.levels {
            let what = if level.applies_to_desktops() {
                "menu (beats Engine.ini)"
            } else {
                "not used on normal PCs"
            };
            println!("  {:<12} {}.{} {what}", level.value, level.option, level.level);
        }
        for level in &variable.scalability {
            println!(
                "  {:<12} quality group {}@{} (Engine.ini beats it)",
                level.value, level.option, level.level
            );
        }
    }
    Ok(())
}

fn waste(game: &Install) -> Outcome {
    let paks = GamePaks::scan(&game.paks()).map_err(text)?;
    let print = |what: &str, list: &[Waste]| {
        let bytes: u64 = list.iter().map(Waste::bytes).sum();
        let holes: usize = list.iter().map(|w| w.holes.len()).sum();
        // GB as Windows counts them
        let size = bytes as f64 / f64::from(1 << 30);
        println!("{size:>8.2} GB  {what} ({} files, {holes} places)", list.len());
    };
    print("replaced by patches", &waste::old_copies(&paks).map_err(text)?);
    for (language, list) in waste::voices(&paks).map_err(text)? {
        print(&format!("voices: {language}"), &list);
    }
    Ok(())
}

fn options(game: &Install, only: Option<&String>) -> Outcome {
    let config = GameConfig::load(&GamePaks::scan(&game.paks()).map_err(text)?).map_err(text)?;
    for (option, levels) in config.options() {
        if only.is_some_and(|o| !o.eq_ignore_ascii_case(option)) {
            continue;
        }
        for (level, values) in levels {
            println!("{option}.{level}");
            values.iter().for_each(|(name, value)| println!("  {name}={value}"));
        }
    }
    Ok(())
}

fn list(game: &Install, wanted: &str) -> Outcome {
    let wanted = wanted.to_ascii_lowercase();
    let paks = GamePaks::scan(&game.paks()).map_err(text)?;
    for file in paks.files() {
        let pak = Pak::open_with(file, |path| path.to_ascii_lowercase().contains(&wanted)).map_err(text)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        pak.entries.iter().for_each(|e| println!("{:>10}  {name:<30} {}", e.size, e.path));
    }
    Ok(())
}

fn extract(game: &Install, wanted: &str, folder: &Path) -> Outcome {
    let wanted = wanted.to_ascii_lowercase();
    let paks = GamePaks::scan(&game.paks()).map_err(text)?;
    let found = paks.newest(|path| path.to_ascii_lowercase().contains(&wanted)).map_err(text)?;
    for file in found.values() {
        let relative = Path::new(&file.entry.path);
        if !relative.components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(format!("{} does not stay inside the folder", file.entry.path));
        }
        let target = folder.join(relative);
        std::fs::create_dir_all(target.parent().unwrap_or(folder)).map_err(text)?;
        match file.read() {
            Ok(data) => std::fs::write(&target, data).map_err(text)?,
            Err(e) => eprintln!("{e}"),
        }
        println!("patch {:>2}  {}", file.patch, target.display());
    }
    if found.is_empty() { Err("Nothing found.".into()) } else { Ok(()) }
}

fn pak(file: &Path, game: Option<&Install>) -> Outcome {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let pak = Pak::open(file).map_err(text)?;
    let parsed = PakName::parse(&name);
    println!("version {}, {} files, rank {}", pak.version, pak.entries.len(), parsed.order);
    if pak.encrypted {
        println!("The list of files is encrypted.");
    }
    if let Some(paks) = game.and_then(|g| GamePaks::scan(&g.paks()).ok()) {
        let newest = paks.newest_patch();
        if parsed.patch.is_none_or(|patch| patch <= newest) {
            println!(
                "WARNING: the name must end in _<number>_P.pak with a number above {newest}, or game patches win."
            );
        }
        if parsed.chunk.is_some_and(|chunk| paks.chunks().contains(&chunk)) {
            println!("Note: uses a chunk number of the game.");
        }
    }
    pak.entries.iter().for_each(|e| println!("{:>10}  {}", e.size, e.path));
    if let Ok(toc) = Toc::open(&file.with_extension("utoc")) {
        println!("container: {} assets", toc.chunks.len());
    }
    Ok(())
}
