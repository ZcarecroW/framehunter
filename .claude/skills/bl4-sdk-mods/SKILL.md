---
name: bl4-sdk-mods
description: Writing, installing, debugging and publishing Python SDK mods for Borderlands 4 (bl-sdk oak2-mod-manager v0.3, unrealsdk 3.2, pyunrealsdk 1.10, Python inside the game) - install layout, mod skeleton with hooks, options, commands and keybinds, finding the right function, rules that prevent crashes, reading console variables back, packaging as .sdkmod, the mod database and its pyproject format, loading rules and failure messages. Use for "sdkmod", "sdk_mods", "unrealsdk", "Python mod", "BL4 Mod programmieren", "hook", "mod database".
---

# Python SDK mods for Borderlands 4

Sources: the official developer pages (<https://bl-sdk.github.io/developing/>, work in progress; its authors ask people to come to their
Discord for advice), the SDK's own source, and the [bl4-fix modding guide](https://github.com/flameaway/bl4-fix/blob/main/BL4_MODDING_GUIDE.md)
(GPL-3.0, summarised here in own words). State: v0.3 of 2026-06-26, build 26007962. The release's own type stubs in `sdk_mods/.stubs` are
the exact API reference - read them before guessing.

## Install

1. Current x64 Microsoft Visual C++ runtime.
2. `oak2-sdk.zip` from <https://github.com/bl-sdk/oak2-mod-manager/releases>; GitHub shows its SHA-256, compare it. Extract into the game
   folder, so that `OakGame/Binaries/Win64/dsound.dll`, `.../Win64/Plugins/` and `sdk_mods/` appear.
3. Proton: `WINEDLLOVERRIDES="dsound=n,b" %command% -pf_tricks=vcrun2022`.
4. Check: `~` twice opens the console, `mods` lists the mods.

Recognise the version: `[mod_manager] display_version` in `Plugins/unrealsdk.toml`, e.g. `0.3 (77ec7de7)`.

Remove: `dsound.dll`, `Plugins/` and `sdk_mods/` - 63 files in v0.3, 17 of them editor stubs; everything else in those folders is yours or a mod's (settings, logs). Another
loader may also be called `dsound.dll` (a signature bypass for other games is): compare the hash with the release before you delete or replace it.

Do not run anything from `sdk_mods/.stubs`: the files are only for editors, and one of them starts with a joke line that would freeze a Linux
system if somebody executed the file. Players do not need the folder at all.

## Loading rules

Checked in `sdk_mods/__main__.py` of v0.3:

- A mod is `sdk_mods/<name>.sdkmod` (a zip with exactly one root folder of the same name) or a folder `sdk_mods/<name>/` with `__init__.py`.
- `<name> (1).sdkmod` from a second download is refused; the log suggests the right name.
- A folder wins over a `.sdkmod` with the same name. Old loose folders therefore hide updates.
- Names starting with `.` are skipped, names containing `.` are refused.
- **Every mod in the folder is imported, also a disabled one**: its start code runs, and it can crash the game. Only taking the file out really
  switches it off. One mod that fails to import does not stop the others.
- `mods_base.sdkmod`, `console_mod_menu.sdkmod` and `keybinds/` belong to the SDK, not to the user's mods.
- Settings: `sdk_mods/settings/<name>.json`. Mods start disabled; `{"enabled": true}` there switches one on at the next start (unless the mod
  sets `auto_enable` to false).
- Log: `OakGame/Binaries/Win64/Plugins/unrealsdk.log`.

## Development setup

`OakGame/Binaries/Win64/Plugins/unrealsdk.user.toml`:

```toml
[unrealsdk]
console_log_level = "DWRN"      # developer warnings
[mod_manager]
extra_folders = ["C:\\dev\\my_bl4_mods"]   # load mods from your repository, no copying
```

`py <code>` and `pyexec <file>` run Python from the console. Breakpoints: install `debugpy` in a virtual environment of the same Python version,
add its `site-packages` to `mod_manager.extra_sys_path`, set `[pyunrealsdk] debugpy = true`, attach to `localhost:5678`.

## Skeleton

```python
# my_mod/__init__.py
from typing import Any
from mods_base import build_mod, hook, keybind, BoolOption, get_pc
from unrealsdk.hooks import Type
from unrealsdk.unreal import BoundFunction, UObject, WrappedStruct

quiet = BoolOption("Quiet mode", False, description="No messages.")

@hook("/Script/Engine.PlayerController:ClientRestart", Type.POST)
def on_spawn(obj: UObject, args: WrappedStruct, ret: Any, func: BoundFunction) -> None:
    if not quiet.value:
        print("spawned")

@keybind("Say hello")
def say_hello() -> None:
    print(get_pc())

build_mod()      # collects the options, hooks and keybinds of this module
```

```toml
# my_mod/pyproject.toml - single source of truth for name, version and the mod database
[project]
name = "my_mod"
version = "1.0.0"
description = "One clear sentence."
authors = [{ name = "you" }]
license = { text = "MIT" }
dependencies = ["oak2_mod_manager >= 0.3"]
[tool.sdkmod]
supported_games = ["BL4"]
coop_support = "ClientSide"      # Unknown | Incompatible | RequiresAllPlayers | ClientSide
download = "https://github.com/you/my_mod/releases/latest/download/my_mod.sdkmod"
```

## Rules that prevent crashes

- **Only unreal functions can be hooked** (UFunctions). Native C++ is out of reach: change data instead, or hook a function nearby.
- **Never touch unreal objects from another thread.** Background threads do files and network only; hand results over to a hook.
- **Never keep an object across frames.** Store `unrealsdk.unreal.WeakPointer(obj)` and test the result of calling it. Even reading `.Name`
  of a freed object ends the game.
- **A map change destroys the player controller** and everything attached to it: compare `get_pc()` with the one you stored and drop old references.
- **Do not travel or open levels inside a UI callback**; close the UI and wait a few ticks.
- Clean up in `on_disable`: every changed value goes back to what it was.
- Per-frame work costs everyone frames. Hook events; if you must tick, return at once when there is nothing to do.

## Finding things

```python
import unrealsdk
unrealsdk.find_class("OakCharacter")                       # by name
unrealsdk.find_all("OakCharacter", exact=False)            # live objects, skip names starting with Default__
unrealsdk.find_object("Function", "/Script/Engine.PlayerController:ClientRestart")
unrealsdk.hooks.log_all_calls(True)                        # for a few seconds: writes every call to Plugins/unrealsdk.calls.tsv
```

Search existing mods first; most problems (menus, fast travel, loot, camera) are solved in open source.
Strings in `Borderlands4.exe` (UTF-16) contain class names, console variables and log formats.

**Read an engine value back** - the only proof that a config tweak works:

```python
lib = unrealsdk.find_class("KismetSystemLibrary").ClassDefaultObject
lib.GetConsoleVariableStringValue("r.Fog")
```

## Release

- One `.sdkmod`. A plain `.zip` only when a compiled `.pyd` or files outside `sdk_mods` belong to it; then arrange the zip relative to the game folder.
- Check versions at the top of `__init__.py` (`assert __import__("mods_base").__version_info__ >= (1, 12)`), so an old SDK gives a clear message.
- **Mod database** (<https://bl-sdk.github.io/oak2-mod-db/>): add `_oak2_mods/<Name>.md` to `bl-sdk/bl-sdk.github.io` with
  `pyproject_url: https://raw.githubusercontent.com/...` in the front matter and a detailed description. Title, version, licence, co-op support
  and requirements are read from your `pyproject.toml`, also for later updates. Installers can use the same data.
- Say in the description who needs the mod in co-op.

## A mod is a program

It runs with the rights of the game: files, network, everything. Read the source of what you install; be careful with native modules
(`uses_native_modules`), with code built at run time, and with mods that download code themselves.
