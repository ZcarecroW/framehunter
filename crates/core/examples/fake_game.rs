//! Writes a fake game and some days of use into a folder, for tests and screenshots of the app:
//! `pnpm fake-game <folder>`, then start the app with `FABULA_DATA_DIR=<folder>`.
use framehunter_core::testing::{fake_days, fake_game};

fn main() {
    let folder = std::path::PathBuf::from(std::env::args_os().nth(1).expect("folder missing"));
    fake_game(&folder)
        .and_then(|()| fake_days(&folder, &folder))
        .expect("the fake game could not be written");
}
