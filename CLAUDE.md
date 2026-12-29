# FrameHunter

Windows app (Tauri 2 + Rust, Vue 3 + Nuxt UI 4, fabula.vision stack) for optimizing and modding Borderlands 4. Public repository, MIT.

- `docs/decisions.md` - what was decided and the rules that follow. `docs/architecture.md` - how it is built. Read both before a larger change.
- `.claude/skills/bl4-*` - knowledge about the game. Load `bl4-modding` first. New findings go there, with an evidence mark, never as a guess.

## Rules

- **Never start Borderlands 4 or install anything into the game folder without the owner's go in the current session.** The game's files may be read.
- Every setting that is changed goes through `crates/core/src/changes/`. No second way. The game folder is only touched by `mods/` (own copies, listed with
  hashes) and `space.rs` (holes in data that is never read).
- Targets are enums in Rust. No file path, registry key or command may come from the catalogue, a share code or a mod.
- Mod files, crash reports, ini files and the catalogue are untrusted input: check lengths, never panic, never trust a path.
- No code from GPL/AGPL projects (bl4-fix, NcsParser, SCSKiller, OptiScaler). Facts from their documentation are fine, with credit.
- No extracted game files in the repository, also not as test data. Tests build their own small paks and ini files.
- Texts in English and German. Plain words first; technical names only in the details.
- At most 100 Nucleo icons in `icons/nucleo` (licence limit for public sources).

## Commands

`pnpm check` - everything before a commit. `pnpm test:e2e` - the real app with a fake game (`crates/core/src/testing.rs`), not as administrator. `cargo test --manifest-path crates/bl4-files/Cargo.toml` - file formats.
`cargo run --manifest-path crates/bl4-files/Cargo.toml --bin bl4-inspect -- --help` - look into the installed game.
