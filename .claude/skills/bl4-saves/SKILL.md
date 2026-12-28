---
name: bl4-saves
description: Borderlands 4 save files - where characters and the profile are stored for Steam, Epic and Proton, how to back up and restore them safely with Steam Cloud running, what the encrypted format is, which tools edit it, and how testing with mods or two game copies can damage saves. Use before any test or mod that touches the running game, and for "Spielstand", "save backup", "restore character", "profile.sav", "Steam Cloud conflict", "save editor".
---

# Borderlands 4 save files

## Where

`Documents/My Games/Borderlands 4/Saved/SaveGames/<account id>/Profiles/client/`

| File | Holds |
|---|---|
| `1.sav`, `2.sav` … | one character each |
| `profile.sav` | account-wide: bank, unlocks, cosmetics |

`<account id>` is the 17-digit SteamID64 or the Epic account id. The numbers are slots, not play order. The newest change date tells which character
was played last. `steam_autocloud.vdf` beside them belongs to Steam Cloud.

## Back up

1. Game closed (it writes on exit).
2. Copy the whole `<account id>` folder with a date in the name, outside `Saved/`.
3. Check: same number of files, none with 0 bytes.

Always do this before: installing or testing mods, running two copies of the game, save editors, large game updates.

## Restore

1. Game closed. Copy the current state aside first.
2. Copy the files back, all of them from the same backup - a character and a `profile.sav` from different days can disagree.
3. Start the game. If Steam reports a cloud conflict, choose the **local** files.

`Steam/logs/cloud_log.txt` shows which version was uploaded.

## What damages saves

- **Two copies of the game on one account** write the same files. One test overwrote `profile.sav` with a version 88 % smaller and removed all
  fast travel stations (bl4-fix, observed).
- Killing the game while the save symbol is visible.
- Editors that write a format older than the current patch.

## Format

AES-256-ECB, key derived from the account id, then zlib, then YAML (documented in chapter 4 of <https://book.bl4.dev>). Because the id is part of
the key, a save of another account or platform must be re-signed. Tools: `monokrome/bl4` (BSD-2-Clause, command line),
`glacierpiece/borderlands-4-save-utility` (MIT).

FrameHunter itself never opens or changes a save. It only makes copies, and puts one back when the user asks for it.
