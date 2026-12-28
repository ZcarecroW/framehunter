---
name: bl4-data-mods
description: Changing Borderlands 4's data and assets with pak mods - pak v11 and IoStore containers, the exact precedence rule behind the _N_P file names, which folder really loads, Gearbox's NCS (Nexus Config Store) format for loot, items, enemies, weather and fog, unpacking and repacking step by step, conflicts between mods, co-op effects, and surviving game patches. Use for "NCS", "Nexus Config Store", "pak mod", "repak", "retoc", "loot table", "drop rate", "TimeOfDayCycle", "fog density", "mod conflict", "mod does not load".
---

# Data and pak mods for Borderlands 4

Evidence marks as in `bl4-modding`. Build 26007962.

## Containers (**file**)

| File | Contents |
|---|---|
| `.pak` v11 | loose files: configs, `.ncs` data, interface files (`uiresources`), audio. Index not encrypted, Oodle blocks |
| `.utoc` v8 + `.ucas` | cooked Unreal assets (Zen packages), Oodle, not encrypted, not signed |

The game has 15 chunks (0-7, 10-16) with 24 patch levels (0-23), always all three files per level.

## Precedence: why a mod "does nothing"

Unreal gives every pak a read order (the open-source reader CUE4Parse contains the same rule and tests it):

`order = 3 + 100 x (N + 1)` for names ending in `_<N>_P.pak` with N >= 1 - `3 + 100` for `_0_P` or `_P` without a number - `3` for anything else.

The highest order wins for the same path. Consequences:

| Name of the mod file | Result |
|---|---|
| `MyMod.pak` | loses against every game file |
| `MyMod_P.pak`, `pakchunk99-Windows_0_P.pak` | works only for files no patch has touched since release |
| `..._99_P.pak` | wins, as long as the game stays below level 99 |
| `..._99_P (1).pak` (browser duplicate) | no longer ends in `_P`: loses |

For `.utoc/.ucas` the same number counts, and all three files must keep one common name.

## Which folder

- **`OakGame/Content/Paks/` itself is the safe place.** Since patch 1.0.3 (autumn 2025) mod authors and the Vortex extension report that paks
  in subfolders such as `~mods` are no longer loaded, and moved their mods to the main folder (**community**, several sources).
- `~mods` is not dead for everything: bl4-fix loads its interface pak from there on v1.11 (**community**). NCS data mods are the ones reported broken.
- Because mods then lie between 1,082 game files, keep a list of what you added. A mod pak usually has no `.ucas/.utoc` partner and a chunk number
  the game does not use.
- Symbolic links are not followed (**community**). Hard links and copies work.

## NCS: where the numbers are

Loot pools, items and parts, enemies, damage types, missions, critters, corpses, time of day, weather and fog are **not** normal assets but
"Nexus Config Store" files: `Engine/Content/_NCS/Nexus-Data-<type><chunk>.ncs`. All 2,524 files follow this rule: **the number at the end is the
chunk number of the pak it lies in** (**file**). 244 data types exist.

So a mod in chunk 120 brings its own layer `…<type>120.ncs` instead of replacing the game's file. That is why data mods are described as
"compatible with anything that does not use the same chunk" (**community**), and why you must never rename a finished NCS pak to another chunk.
Two mods with different chunks can still change the same record; which one wins is not documented - test it.

Outer header, checked against the game's files:

| Offset | Size | Meaning |
|---|---|---|
| 0x00 | 1 | version, 1 |
| 0x01 | 3 | `NCS` |
| 0x04 | 4 | flags, 0 = not compressed (3 in current files) |
| 0x08 | 4 | unpacked size, little endian |
| 0x0C | 4 | packed size, little endian |
| 0x10 | - | Oodle container, magic `B7 75 63 62`, then hash, flags, block count (big endian) |

Inside: a table type, dependency names, type codes, three string blocks and bit-packed records. Full specification: chapter 6 of
<https://book.bl4.dev>. About 2 % of the files need the original Oodle library to unpack (**community**).

## Making a data mod

1. Copy the newest version of the file out of the game: `bl4-inspect extract "Nexus-Data-TimeOfDayCycle" out/` takes the highest patch level.
2. [NcsParser](https://github.com/Cr4nkSt4r/Borderlands-4.NcsParser) (AGPL-3.0) turns `.ncs` into JSON and back. Change as little as possible; keep
   keys, types and order. Do not write your own encoder.
3. Choose a chunk number nobody uses (popular mods sit at 99-120) and a patch number above the game's.
4. Folder inside the pak: `Engine/Content/_NCS/Nexus-Data-<type><your chunk>.ncs`, mount point `../../../` - the layout of the game's own paks
   (**file**; our own test of a mod built this way is still open). The parser's author documents a second layout for
   the hotfix folder (`_PATCH/PAK/_NCS/<name without number>`, placed under `Saved/PersistentDownloadDir/Gearbox/Patch/<id>`); that folder is
   refilled by the game, so mods there disappear.
5. Pack with [repak](https://github.com/trumank/repak): `repak pack --version V11 <folder> pakchunk<C>-Windows_<P>_P.pak`.
6. Copy it into `Paks/`, start the game, check the changed value.

Fog example: `TimeOfDayCycle` holds density and start distance per region and weather. Lower values uncover cut-off terrain at the southern edge of
the map, because Gearbox hides the end of the world behind fog (**community**, "Less Fog").

## Replacing a config file

A pak may contain `OakGame/Config/DefaultEngine.ini` or `DefaultDeviceProfiles.ini`. It changes the game's own defaults, but freezes the whole file:
after a patch the old copy hides Gearbox's changes. Prefer the user's ini files (`bl4-engine-config`).

## Conflicts

- Same path (ignore case, include the mount point) in two paks: the higher order wins as a whole. Unreal never merges two versions of a file.
- Same chunk id in two `.utoc` containers: the same.
- Same NCS chunk number: conflict. Same NCS type in different chunks: possible conflict.
- To combine two NCS mods, merge the JSON and pack once.

## Co-op

Loot, enemies, storage sizes and rewards come from the host. A host with changed data affects everyone; friends without the mod sometimes cannot
join, and crossplay may fail (**community**, reports under "Big Backpacks"). Mods that only change the picture or the interface stay local.

## Removing a mod without a surprise

1. Close the game, back up the saves (`bl4-saves`).
2. Mods that make storage bigger: move items out of the additional slots **before** you remove the mod. What happens to the rest is not documented.
3. Delete exactly the files that were added. Steam's "Verify integrity" repairs game files but leaves foreign files where they are.
4. Files deployed by Vortex (`vortex.deployment*.json` next to them) must be removed with Vortex, otherwise it puts them back.

## After a game patch

Rebuild from the new file, never repack the old one. Signs of an outdated data mod: missing items, "required content" pop-ups, vendors without
stock, crashes while loading a map. First test: move the mod out of `Paks` and start again.

## Publishing

Publish your changed values and a build script, or the finished pak - not Gearbox's complete extracted data. State build number, chunk and patch
number, the data types you change, and who needs the mod in co-op.
