---
name: bl4-modding
description: Start here for anything that changes Borderlands 4 (Steam app 1285190, Unreal Engine 5.5.4) - which route fits the goal (config file, pak data mod, Python SDK mod), where every file lives, how the game layers its patches, what 2K's detection does, which tools exist under which licence, and what to check after a game patch. Routes to bl4-engine-config, bl4-performance, bl4-sdk-mods, bl4-data-mods and bl4-saves. Use for "Borderlands 4 mod", "BL4 modding", "mod installieren", "pak", "sdkmod", "NCS", "Engine.ini", "Oak2".
---

# Modding Borderlands 4 - overview

Verified 2026-12-28 against build **26007962** (v1.11, 2026-10-22). Every statement carries its evidence:

| Mark | Meaning |
|---|---|
| **file** | read from the installed game's own files |
| **exe** | the name exists as a string in `Borderlands4.exe` |
| **measured** | a published measurement, source named |
| **official** | Gearbox, 2K, Epic, NVIDIA |
| **community** | reported by modders or players, not checked by us |
| **theory** | follows from Unreal's rules, not yet proven in the running game |

Never upgrade a mark without doing the check. "Many guides say so" is **community**.

## Facts

- Internal project name `OakGame`, codename Oak2. Unreal 5.5.4, DirectX 12 only, software Lumen, Nanite, virtual shadow maps.
- Real executable: `OakGame/Binaries/Win64/Borderlands4.exe` (647 MB). The 566 KB `Borderlands4.exe` in the root is only the store launcher.
- Denuvo was removed with v1.11 (**community**, verified by PCGamingWiki; not announced). Tools that failed before October 2026 may work now.
- 2K's own user-mode anti-tamper stays ("Symbiote"). 2K's support page: when the game detects a tool that is not permitted, the session
  is interrupted and "your game account has not been banned or suspended" (**official**). No list of tools is published. The Python SDK
  is used online by many players without trouble (**community**).
- Unreal's own log is switched off in this build; crash reports are in `Saved/Crashes/`.
- There are no mod files for consoles; everything here is Windows, or Proton on Linux.

## Which route for which goal

| Goal | Route | Skill |
|---|---|---|
| Frame rate, stutters, input lag, fog, outlines | user config files, driver profile | `bl4-performance`, `bl4-engine-config` |
| Change numbers and data: loot, XP, enemies, weather, fog density | pak mod with changed NCS data | `bl4-data-mods` |
| New behaviour, hotkeys, menus, camera, automation | Python SDK mod | `bl4-sdk-mods` |
| Interface look and pages | HTML/CSS/JS of the Coherent UI in `OakGame/Content/uiresources` (inside the paks) | `bl4-data-mods`, `bl4-sdk-mods` |
| Models, textures, materials | cooked assets with retoc (`.utoc/.ucas`) | `bl4-data-mods` |
| Characters, items, progress | save files | `bl4-saves` |
| Lua scripts, blueprint loader | UE4SS needs a BL4-specific build; the Nexus upload says "Not fully working" (**community**): prefer the Python SDK | - |

Pick the smallest route that does the job. A config value beats a pak, a pak beats code in the game's process.

## Where things live

```
<game>/                                   Steam: steamapps/common/Borderlands 4   Epic: Epic Games/Borderlands 4
  OakGame/Binaries/Win64/                 exe; dsound.dll + Plugins/ = Python SDK
  OakGame/Content/Paks/                   pakchunk<N>-Windows_<P>_P.pak|.utoc|.ucas; mods go here (not reliably in ~mods/, see bl4-data-mods)
  OakGame/Content/Movies/                 *.bk2; 2KLOGO.bk2 + GBXLOGO.bk2 are the logo clips
  sdk_mods/                               Python SDK mods (.sdkmod or folders), settings/ inside
Documents/My Games/Borderlands 4/Saved/   the real Documents folder, may be redirected (OneDrive)
  Config/Windows/                         GameUserSettings.ini, Engine.ini, Input.ini ...
  SaveGames/<account id>/Profiles/client/ *.sav, profile.sav
  PersistentDownloadDir/Gearbox/Patch/    hotfix paks (community)
Proton: steamapps/compatdata/1285190/pfx/drive_c/users/steamuser/Documents/My Games/...
```

The build number is `buildid` in `steamapps/appmanifest_1285190.acf`. Always note it next to a finding.

## How the game layers its files (**file**)

15 chunks x 24 patch levels, 360 paks. For the same path inside a pak, or the same IoStore chunk id, the **highest patch number `P` wins**;
older copies stay on disk unused. So:

- to read a current value, look in the newest patch level that contains the file, not in `_0_P`;
- a mod pak wins only when its name ends in `_<number>_P` with a number above the game's (0-23 today; authors use 99 and more). The exact rule is in
  `bl4-data-mods`;
- mods made from an old `_0_P` file bring back old data after a patch. That is the usual reason for "the mod broke my game".

Paks are version 11 with an open index and Oodle compression; `.utoc` is version 8, not encrypted, signed or split.

### What of the 189 GB is never read (**file**, build 26007962; `bl4-inspect waste` measures yours)

- **Old copies: 67 GB.** Chunk ids that a container with a higher patch number brings again; most of it in pak chunk 7 (52 of 61 GB). 2,783 ids stand twice on
  their best rank (two pak chunks, same patch): which one wins is unknown, keep both.
- **Voices: 7.8-9.4 GB per language**, each in its own pak chunk: 3 English(US), 10 Chinese(Simplified), 11 French(France), 12 German, 13 Italian, 14 Japanese,
  15 Korean, 16 Spanish(Spain). `.wem` files under `OakGame/Content/WwiseAudio/Media/<language>/`; files directly in `Media/` have no language.
- `DefaultLanguage=English(US)` in `DefaultGame.ini`; without the English voices the first mission stops with "required content" (**community**, bl-slim).
- The menu option is called "Audio Language" / "Audio-Sprache". It is stored in the profile save (`DialogLanguage`), in no ini file: a tool cannot look it up.
- Room comes back with holes in the files (`FSCTL_SET_SPARSE`, `FSCTL_SET_ZERO_DATA`; names and lengths stay, so the store sees no difference). Holes from 1 MB up
  catch 97 % of it in about 3,000 places. A chunk always starts with a new compression block, so its blocks belong to nobody else. The game brings no
  DirectStorage library, so nothing is lost by sparse files, which Windows excludes from BypassIO. Undo: verify the files in the store.

## Tools and licences

| Tool | For | Licence |
|---|---|---|
| `crates/bl4-files` in this repo (`bl4-inspect`) | read paks and layered config, check whether a variable exists | MIT |
| [repak](https://github.com/trumank/repak), [retoc](https://github.com/trumank/retoc) | pack/unpack `.pak`; `.utoc/.ucas` | Apache-2.0 or MIT; MIT |
| [FModel](https://github.com/4sval/FModel) / CUE4Parse | browse assets | GPL-3.0 / Apache-2.0 |
| [oak2-mod-manager](https://github.com/bl-sdk/oak2-mod-manager) | Python SDK, v0.3 | LGPL-3.0 |
| [NcsParser](https://github.com/Cr4nkSt4r/Borderlands-4.NcsParser) | NCS <-> JSON | AGPL-3.0 |
| [bl4](https://github.com/monokrome/bl4), [book.bl4.dev](https://book.bl4.dev) | saves, serials, NCS, the best format documentation | BSD-2-Clause |
| [bl4-fix](https://github.com/flameaway/bl4-fix) | 20+ finished SDK mods and measured docs - read before writing your own | GPL-3.0 |
| [bl-slim](https://github.com/nanafy/bl-slim) | removes unused voices and dead patch data | MIT |

Do not publish extracted game files (configs, NCS, assets). Publish facts, tools and your own changes.

**Fakes:** searches for BL4 tools return many repositories with a download and no source ("golden key bridge", "DirectX fix", "offline
installer", trainers). Only install what has readable source, a history and issues, or comes from the mod database or Nexus with a scan.

## Nasty surprises, and how to avoid them

| Surprise | Cause | Avoid it |
|---|---|---|
| "The mod does nothing" | pak in `~mods`, or a file name without a patch number, or `(1)` added by the browser | main `Paks` folder, name ends in `_<99+>_P.pak` |
| An SDK mod is missing from the list | `Mod (1).sdkmod`, a folder with a dot in its name, or a double folder `X/X/__init__.py` | the file name must equal the folder inside the zip |
| An updated SDK mod still behaves like the old one | an old loose folder wins over the new `.sdkmod` | remove the folder |
| "I switched the mod off, but the game still crashes" | the SDK loads every mod in the folder and only then looks at on/off | take the file out of `sdk_mods` |
| Everything breaks on patch day | SDK signatures and copied data files are out of date | note the build number per mod, test without mods first |
| Friends cannot join | host data differs | say who needs the mod, test co-op |
| Items gone after removing a storage mod | more items than the normal size | empty the additional slots first |
| Mods come back or vanish by themselves | Vortex redeploys its files | one manager per file |
| Config changes disappear | the game rewrites files on exit, or Windows' Controlled Folder Access blocks writes to Documents | game closed, allow the program |
| Nothing is found in Documents | the folder was moved (OneDrive, other drive) | ask Windows for the folder, never build the path from the user name |

## Rules for every change

1. Close the game first. It rewrites `GameUserSettings.ini` and saves on exit.
2. Copy `SaveGames` before anything that touches the game's process (`bl4-saves`).
3. Change one thing at a time and measure (`bl4-performance`).
4. Keep an exact way back: note the old value, or whether the file existed at all. Steam's "Verify integrity" restores game files, but not
   config files, and it does not remove extra mod files.
5. Multiplayer: say whether every player, the host or nobody else needs the mod. Data the host decides (loot, enemies) follows the host.

## After a game patch

1. New `buildid`? Then assume every mod is untested.
2. SDK: errors in `OakGame/Binaries/Win64/Plugins/unrealsdk.log` mean waiting for a new SDK release. Gearbox changed the exe's optimisation
   back and forth in 2026 (v0.1 and v0.2 of the SDK each worked for some patches only, **community**).
3. Pak mods: rebuild from the newest patch level of each file.
4. Config: run `bl4-inspect check <names>` to see whether the variables still exist and what the new defaults are.
5. Disk savings (voices, dead patch data) come back with every update.
