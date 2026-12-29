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
NVIDIA setting, Windows setting, game file action.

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
| ini pack | nothing is copied | each line is explained and can be taken over as own switches |
| anything else | refused | with the reason |

Archives are unpacked with limits (size, count, ratio) and without absolute paths, `..`, links or device names. Programs and scripts inside are reported.

## Measuring

PresentMon (Intel, MIT) runs as its own program and reads Windows events. The app analyses the frame list: average, 1 % and 0.1 % lows, hitches, and for each
hitch the likely cause from the events around it (pipeline compilation, memory pressure, focus change, loading). Comparisons repeat runs and call a
difference real only when it is larger than the spread.

## Play session

Temporary things (power plan, refresh rate, holding back chosen programs) are written to `session.json` **before** they are done, so that a crash or power cut
can be repaired at the next start. They end with the game.

## Administrator rights

The app runs without them. Steps that need them start a second copy of the program with one fixed task, after a dialog that names it.
