//! Writes a fake game into a folder, for tests and screenshots of the app:
//! `cargo run --example fake_game --features testing -- <folder>`, then start the app with `FABULA_DATA_DIR=<folder>`.
fn main() {
    let folder = std::env::args_os().nth(1).expect("folder missing");
    framehunter_core::testing::fake_game(std::path::Path::new(&folder))
        .expect("the fake game could not be written");
}
