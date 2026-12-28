//! Prints what FrameHunter reads about this PC: `cargo run --example pc`
fn main() {
    let start = std::time::Instant::now();
    let game = framehunter_core::game::Game::find(None).ok();
    println!("{:#?}", framehunter_core::pc::Pc::read(game.as_ref().map(|g| g.install.folder.as_path())));
    println!("read in {:?}", start.elapsed());
    let programs = framehunter_core::pc::programs(300);
    println!("{programs:?}");
    let game = game.as_ref().map(|g| g.install.folder.as_path());
    for f in
        framehunter_core::pc::check::check(&framehunter_core::pc::Pc::read(game), &programs, [2026, 12, 29])
    {
        println!("{:?} {:?}", f.level, f.check);
    }
}
