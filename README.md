<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">FrameHunter</h1>
<p align="center">Optimize and mod Borderlands 4 - with every change explained, measurable and reversible.</p>
<p align="center"><a href="README.de.md">Deutsch</a></p>

> [!WARNING]
> **There is no download yet.** The first alpha comes out after the tests in the running game. If you build FrameHunter yourself before that, expect mistakes,
> and make a copy of your saves (`Documents\My Games\Borderlands 4\Saved`) first.

## What it does

- **Optimizations with an autopilot.** Say what matters to you: smooth play, frames, looks, or a weak PC. FrameHunter looks at your PC and proposes what
  fits. You see every single value before it is written, and every optimization has its own switch, with the gain, what you will notice and the proof.
- **Stutter hunter.** Records your session from outside the game and shows where it hitched and what was probably the reason: a shader being built, full
  graphics memory, another program. Two recordings can be compared, and only real differences count.
- **Mod manager.** Adds pak mods and Python SDK mods, installs the SDK from its official release, finds mods in the open database, warns about conflicts and
  about code that does more than expected. "Off" means the file is really gone from the game folder.
- **Care.** Checks your PC, explains crashes in plain words, backs up your saves, removes dead lines that tweak packages left behind, and frees disk space:
  old copies from updates and voices in other languages take up to 127 of the game's 189 GB.
- **Myths.** Popular tips that do nothing in this game, with the proof.
- **Play button.** Backs up your saves, skips the logos and starts the game. Closing other programs or recording is up to you.

## What it promises

- Nothing is changed before you have seen and confirmed it. Everything can be taken back, one by one or all at once, and FrameHunter compares your files with
  the state from before.
  The one exception is freed disk space: that data comes back through Steam or Epic, and FrameHunter says so before.
- Nothing is injected into the game, and its memory is never read.
- Settings outside of Borderlands 4 are off, stand in a section of their own, and are never suggested.
- No account, no telemetry. FrameHunter only talks to GitHub: for its updates, the list of optimizations, the SDK and mods you ask for.

## Install

You need Windows 10 or 11 (64 bit) and Borderlands 4 from Steam or Epic.

1. Download the newest `FrameHunter_…_x64-setup.exe` from [Releases](https://github.com/ZcarecroW/framehunter/releases).
2. Windows may say that it protected your PC, because the program is not signed with a paid certificate. "More info", then "Run anyway".
   If you want to be sure where the file comes from: GitHub builds it from the source you see here, and
   `gh attestation verify <file> -R ZcarecroW/framehunter` proves it.
3. Start Borderlands 4 once before you use FrameHunter: the game writes its settings file at the first start.

FrameHunter looks for updates by itself, daily by default. You can change that or turn it off in the settings, and check at any time.

**Leaving again:** "History", "Take everything back", switch your mods off, then uninstall FrameHunter like any other program.

## Knowledge for modders

Everything we find out is written down, with a mark for how sure we are (`file`, `exe`, `measured`, `official`, `community`, `theory`):

| Topic | |
|---|---|
| Start here: routes, folders, tools, nasty surprises | [bl4-modding](.claude/skills/bl4-modding/SKILL.md) |
| Engine settings: what really takes effect, what every graphics option sets | [bl4-engine-config](.claude/skills/bl4-engine-config/SKILL.md) |
| Performance: costs, causes of hitches, driver, myths, measuring | [bl4-performance](.claude/skills/bl4-performance/SKILL.md) |
| Pak and NCS data mods | [bl4-data-mods](.claude/skills/bl4-data-mods/SKILL.md) |
| Python SDK mods | [bl4-sdk-mods](.claude/skills/bl4-sdk-mods/SKILL.md) |
| Save files | [bl4-saves](.claude/skills/bl4-saves/SKILL.md) |

The files are [Agent Skills](https://agentskills.io): readable for people, and coding agents such as Claude Code load them by themselves when you open this
repository. Corrections are welcome - please say how you checked them.

One result up front: of the 408 settings in the most downloaded universal "performance ini", **217 do not exist in Borderlands 4**.

## Build

Windows 10/11, [Rust](https://rustup.rs), Node LTS, [pnpm](https://pnpm.io).

```powershell
pnpm install
pnpm tools          # PresentMon, checked against its hash
pnpm tauri dev      # run
pnpm check          # lint, build, types, tests
pnpm test:e2e       # the real app with a small fake game (not as administrator)
```

Design: [docs/architecture.md](docs/architecture.md), decisions: [docs/decisions.md](docs/decisions.md).

## Legal

MIT licence. FrameHunter is an unofficial fan project. Borderlands is a trademark of Gearbox and 2K, who neither made nor approved this program. This
repository contains no files of the game. Icons: [Nucleo](https://nucleoapp.com), © Nucleo, not covered by the MIT licence. Programs that come with
FrameHunter: [THIRD-PARTY.md](THIRD-PARTY.md).
