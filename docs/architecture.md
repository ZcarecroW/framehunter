# FrameHunter - architecture

```
crates/bl4-files      no UI, no Tauri: paks, IoStore index, Unreal ini files, names in the exe + command line tool `bl4-inspect`
crates/core           no Tauri: change engine, catalogue, game and PC facts, autopilot, mods, measuring, care tools
src-tauri             the app: windows, tray, commands that call `crates/core`
src                   Vue interface, calls Rust only through src/lib/ipc.ts
catalogue             the signed list of optimizations and myths (data only)
.claude/skills        everything we know about modding this game, for people and for coding agents
```

## The change engine

Every lasting change goes through one place, `crates/core/src/changes/`.

1. **Plan** - switches become a list of single steps: target, value now, value then. The interface shows exactly this list.
2. **Check** - game closed, files readable, nobody else owns the target, target inside the fixed allow list.
3. **Snapshot** - before the first write to a file its bytes (or the fact that it did not exist) are kept for good; each run also keeps a copy.
4. **Write** - all files of a run or none: a failing step puts back everything written before it. Files are replaced atomically and read again to verify.
   Encoding, line ends, order, comments and the read-only flag stay as found.
5. **Record** - the journal holds target, value before and after, switch, time and game build.

Undo looks at the present value first:

| Present value | Switching off does |
|---|---|
| ours | puts the old value back, or removes the key if there was none |
| something else | leaves it alone and says so: the game or another program changed it since |

"Remove everything" undoes the whole journal, deletes files we created if nothing else is in them, and compares the result with the snapshot. Only an
identical file is reported as "exactly as before".

Targets are an enum in the program, never a path or registry key from the catalogue: ini value (fixed files, sections and name patterns), graphics option,
NVIDIA setting, Windows setting.

## Cleaning up

**Lines of other tools** (`changes/cleaning.rs`, `leftovers.rs`): every line in the user's ini files that neither the game nor a switch has written is looked up
in the installed game: does the program know the name, does the menu overrule it, does the game have the value anyway? Taking lines out goes through the change
engine. A cleaning keeps a copy and can be undone later, also when the file has changed since: the lines return to where they stood.

**Disk space** (`bl4-files/src/waste.rs`, `space.rs`): the only thing FrameHunter cannot take back itself, so it asks first and names the way back (the store
downloads the data again). It never deletes a file. It makes holes (NTFS sparse ranges) where

- an IoStore chunk lies that a container with a higher patch number brings again. The same rank keeps both copies, mods do not count;
- recorded voices of a language lie that the user has given up. English stays, the game falls back to it.

Names, lengths and times of the files stay. An unknown container layout is refused instead of guessed. The places are worked out anew right before.
Check with real files: `empties_a_copy_of_the_game` in `space.rs` works on a copy.

## Catalogue

`catalogue/catalogue.json` is built into the app and can be replaced by a newer, signed copy from this repository (minisign, the key of the app updates,
rising serial number; the signed comment has to name this file). After every change: raise `serial`, `pnpm catalogue:sign`, commit both files.
Texts, conditions and evidence live there, too. Unknown target types or values outside the allow list make an entry invalid, not the app.

After a game update the app reads the new game files itself: does each variable still exist, who sets it, what is the default now? An entry that no longer fits
is paused and explained.

## Evidence

`live` proven in the running game - `measured` published measurement - `official` - `file` read from the game's files - `community` - `theory`.
`live` is only set together with the build number and the method (`docs/live-tests.md`).

## Internet

`crates/core/src/net.rs` is the only door: five GitHub hosts, HTTPS through Windows' own TLS, a size limit for every answer, no redirects elsewhere,
nothing about the user in a request.

## Mods

The library lives in the app's data folder; the game folder only holds copies of what is switched on, listed with hashes. "Off" means the file is gone from
the game folder. The app deletes a file only when it put it there and the hash still matches.

| Kind | Goes to | Checked |
|---|---|---|
| pak, with or without `.utoc/.ucas` | `OakGame/Content/Paks` | index readable, name and patch number, paths replaced, conflicts, chunk number |
| Python SDK mod | `sdk_mods` | one root folder = file name, supported game, dependencies, what its code uses |
| Python SDK | game folder | official release, published SHA-256, file list for clean removal |
| ini pack | refused | with a hint to FrameHunter's own switches |
| anything else | refused | with the reason |

Archives are unpacked with limits (size, count, ratio) and without absolute paths, `..`, links or device names. Programs and scripts inside are reported.

## Measuring

PresentMon (Intel, MIT) runs as its own program and reads Windows events. The app analyses the frame list: average, 1 % and 0.1 % lows, hitches, and for each
hitch the likely cause from the events around it (pipeline compilation, memory pressure, focus change, loading). Comparisons repeat runs and call a
difference real only when it is larger than the spread.

## Play session

Back up the saves, ask chosen programs to close (never by force), take the mods out for once if wanted, start the game through its store, wait, look for a
crash, open the programs again, put the mods back. Mods that are taken out are marked on disk, so that they come back even if the PC goes off meanwhile.
Power plan and refresh rate are not touched: the PC check says when they are wrong and opens the page of Windows.

## Administrator rights

The app runs without them. Two steps need them, each after a question of Windows: PresentMon while it records, and `net.exe` for the one-time permission to
record without asking (membership in "Performance Log Users"). FrameHunter itself never runs as administrator.

## Releases

1. `pnpm release` measures the performance budget, raises the version, tags and pushes.
2. GitHub builds the installer in a job that may not write anything; a second job, which runs none of the packages' code, attaches GitHub's proof of origin,
   makes a draft, and deletes the copy in the run, which everybody with a GitHub account could load (`.github/workflows/release.yml`).
3. `pnpm release:sign` on the owner's PC checks that proof, signs the installer with the updater key and adds `latest.json`. The key is never on GitHub: whoever
   takes over the repository still cannot send an update to installed apps.
4. Test the installer, publish the draft. Only published releases reach installed apps; pre-releases reach only people who run one.
