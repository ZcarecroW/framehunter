<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">FrameHunter</h1>
<p align="center">Optimize and mod Borderlands 4 - with every change explained, measurable and reversible.</p>

> [!IMPORTANT]
> **In development.** There is no release yet. The knowledge below is usable today; the app is being built in the open.

## What it will do

- **Autopilot:** looks at your PC, proposes a plan in plain words, applies it with one click. Every change also has its own switch.
- **Stutter hunter:** records while you play, from outside the game, and names the cause of each hitch. Guided before/after tests show what helps on *your* PC.
- **Mod manager:** install, switch on and off and update pak mods and Python SDK mods, with warnings before something breaks.
- **Clean exit:** each change can be taken back on its own, or everything at once, checked against a copy of your original files.
- **Myths:** the popular tips that do nothing in this game, with proof.

It never injects anything into the game, never reads its memory, needs no account and sends no telemetry.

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
pnpm tauri dev      # run
pnpm check          # lint, build, types, tests
```

Design: [docs/architecture.md](docs/architecture.md), decisions: [docs/decisions.md](docs/decisions.md).

## Legal

MIT licence. FrameHunter is an unofficial fan project. Borderlands is a trademark of Gearbox and 2K, who neither made nor approved this program. This
repository contains no files of the game. Icons: [Nucleo](https://nucleoapp.com), © Nucleo, not covered by the MIT licence.
