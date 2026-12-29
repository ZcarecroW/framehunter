# Live tests

What only the running game can prove. **Nothing on this page has been done yet.** Until a line has a result, the app shows the matching optimization with
its weaker mark. The first release waits for this page (decided 2026-12-29).

Rules: only after the owner's go, with a copy of `Saved` made first, build number noted, one change at a time. A result goes here, into the matching skill,
and into the catalogue (`evidence: live`, serial up, `pnpm catalogue:sign`).

| # | Question | How | Decides about | Result |
|---|---|---|---|---|
| 1 | What does the game write at its first start? | start once, close, look at `Config/Windows/*.ini` | format of `GraphicsSettings`; sections that count as the game's own (`GAME_SECTIONS` in `changes/cleaning.rs`) | |
| 2 | Do lines in `[SystemSettings]` of `Engine.ini` arrive? | Python SDK: read each variable of the catalogue back | every optimization with an engine step | |
| 3 | Does the menu really beat `Engine.ini`? | set `r.VolumetricFog` in both, read back | "overruled by the game" in the clean-up, several myths | |
| 4 | Does a user `DeviceProfiles.ini` beat the menu? | the same variable there | optimizations with a profile step | |
| 5 | Do levels written into `GameUserSettings.ini` arrive, and does the menu show them? | write with the app, look at the menu, read back | every optimization with a menu step | |
| 6 | Does the game keep our values when it is closed? | start, change something in the menu, close, compare | "changed in the game" notices | |
| 7 | Do the logos stay away with `-NoStartupMovies` through `steam.exe -applaunch`? | Play button | option "Skip the logos" | |
| 8 | Recording with a question from Windows | Play button with recording, close the game | table is complete, the app finds it | |
| 9 | Recording with the one-time permission | allow, sign in again, record, stop in the middle | shader builds from Windows' events; thresholds for hitches | |
| 10 | Are the causes right? | first visit of an area, full graphics memory, browser with a video, change of windows | weights in `measure/analysis.rs` | |
| 11 | Mods: on, off, conflict, wrong name | one pak mod, one Python mod, SDK in and out | mod manager | |
| 12 | NVIDIA settings: write, read back, take back | NVIDIA App shows the same | section "Outside the game" | |
| 13 | Disk space: does the game run without the old copies? | empty, start, travel through several areas | clean-up, mark in the text | |
| 14 | Disk space: does it run without other voices, and what does it do with a missing one? | empty all but English, then choose a missing language | text of the question | |
| 15 | Does "Let Steam check" bring everything back? | after 13 and 14 | text of the question | |
| 16 | Restore saves, also with Steam Cloud | test character, restore an older copy | hint about the conflict window | |
| 17 | What does a crash leave behind? | wait for one, or `-ExecCmds` if the game allows it | crash help | |
| 18 | What do the four goals bring on this PC? | same spot, three minutes, three runs each | numbers in the catalogue | |

## Then, before the release

- `.github/alpha-note.md`: "none of it has been tested yet" is no longer true. Say what was tested and what was not.
- The warning at the top of both READMEs: there is a download now, and it is an alpha.
- Release notes and a new version: the draft `0.1.0-alpha.1` holds the state from before the tests.
