---
name: bl4-performance
description: What really costs frames and causes hitches in Borderlands 4, with numbers and sources - cost of each graphics option, VRAM per texture level, shader compilation, frame generation rebuilds, memory pressure, driver cache size, NVIDIA profile ids, Windows settings that matter or don't, popular myths, and how to measure from outside with PresentMon. Use for "BL4 ruckelt", "FPS", "stutter", "hitch", "input lag", "VRAM", "shader cache", "optimize Borderlands 4", "best settings".
---

# Borderlands 4 performance

Evidence marks as in `bl4-modding`. Build 26007962 unless a line says otherwise.

## Order of work

1. **Name the problem.** Low average, bad 1 % lows, single hitches and input lag have different causes.
2. **Rule out the PC:** driver, monitor refresh rate, RAM speed, page file, free memory, SSD, Intel 13th/14th gen microcode.
3. **Menu options first.** They are the only levers with published measurements.
4. **Then single tweaks**, one at a time, measured before and after.

Any graphics change recompiles shaders; play about 15 minutes before measuring (**official**).

## Cost of each option (**measured**, TechSpot / Hardware Unboxed, September 2025, RTX 5060 Ti, 1440p DLSS Quality)

The 2026 patches changed absolute numbers (Gearbox: about +20 % on average by March 2026), the ranking is still the best we have.

| Option | Step | Gain | Visible |
|---|---|---|---|
| Lighting | Very High -> High / Medium | 12 % / 27 % | hardly / caves and bounce light |
| Shading | High -> Medium / Low | 8 % / 12 % | little / water and ground suffer |
| Volumetric fog | Very High -> High | 5 % | hardly |
| Shadows | Very High -> Medium / Low | 3 % / 5-6 % | hardly / hard edges |
| Directional shadows | Very High -> High / Medium | 3 % / 5 % | hardly / a bit of flicker |
| Cloud shadows | off | 4-5 % | light no longer changes with clouds |
| Reflections | High -> Low | 6 % | clearly |
| Volumetric clouds | Very High -> Medium | 3 % | grain at the edges |
| Post-processing | Very High -> High | 2 % | no |
| Foliage | Very High -> Medium / Low | 1-3 % / 5 % in dense areas | little / bare ground |
| Geometry | Low | up to 4 % on 1 % lows | trees stand still earlier |
| Anisotropic filter, texture speed, HLOD | - | 0-2 % | leave high |
| Textures | - | 0 %, only VRAM | slower sharpening |

Since December 2025 shadows, clouds and fog can be switched off in the menu (**official**).

VRAM with DLSS Quality in GB, Very High / High / Medium / Low: 1080p 10.3 / 9.6 / 8.7 / 7.8 - 1440p 10.8 / 10.2 / 9.2 / 8.2 - 4K 12.0 / 11.5 / 10.5 / 9.5.
An 8 GB card therefore needs Low or Medium textures even at 1080p.

## Hitches (**measured**, bl4-fix `docs/game-performance.md`, RTX 3080 Ti, external sampling)

| Cause | Sign | Remedy |
|---|---|---|
| Shaders compiled during play | first time in an area, new weapon effects, after driver or game updates | keep the driver cache large enough, do not clear it for fun, let it settle |
| Frame generation rebuilt | freeze right after closing a menu or switching windows | `gbx.GbxFrameGenDisableMode=0` keeps it on in menus (3 = game's value), or frame generation off |
| Game code or data pushed out of RAM | hitches grow with playtime and open programs; the game commits 25-27 GB | close browsers and launchers, never disable the page file, 32 GB RAM |
| Input calls blocked | only with desktop streaming or virtual displays | stop the streaming software |

Ruled out in that session: garbage collection, the DLSS upscaler, Reflex Boost, `r.GTSyncType`, contact and capsule shadows, fewer shadow rays,
half-resolution Lumen reflections (no measurable change while standing in one interior scene).

Frame generation costs about 20 % of the really rendered frames and adds about 3.4 ms per rendered frame. It does not fix a low base rate.

## Shader cache

- NVIDIA default limit is 16 GB for **all** games (`PS_SHADERDISKCACHE_MAX_SIZE_DEFAULT = 0x4000` MB, **official** header). The famous "100 GB"
  tip helps when other games push BL4 out of the cache (**community**).
- Bigger is not free: the driver maps this game's cache files into RAM (7 GB seen, **measured**). Pre-compiling everything with SCSKiller gave
  32-64 GB of cache after 1-5 hours and filled 48 GB of RAM for one user (**community**, its issues #25 and #52).
- Since v1.3 the game no longer clears the cache after its own updates with NVIDIA drivers 590 and newer (**official**).
- Clear it only when stutter stays after an update: files over 10 MB in `%LOCALAPPDATA%\NVIDIA\DXCache` (**official**).
- NVIDIA app: Graphics > Global > Shader Cache > Auto Shader Compilation (beta, off by default) recompiles after driver updates while the PC is idle.

## NVIDIA profile, official ids (`NvApiDriverSettings.h`)

| Setting | Id | Values |
|---|---|---|
| Shader cache size | `0x00AC8497` | MB; `0x2800` 10 GB, `0x4000` 16 GB, `0x19000` 100 GB, `0xFFFFFFFF` unlimited |
| Power management | `0x1057EB71` | 5 default, 1 prefer maximum |
| Frame rate limit | `0x10835002` | 0 off, otherwise fps |
| DLSS override / preset | `0x10E41E01` / `0x10E41DF3` | 1 on / 11 = K, 12 = L, 13 = M, `0x00FFFFFF` recommended |

RTX 20 and 30 cards: stay on preset K, the newer L and M cost clearly more there (**community**, quoting Digital Foundry).
AMD offers no comparable public per-game interface; explain the steps in Adrenalin instead.

## Windows

| Worth checking | Why |
|---|---|
| Hardware-accelerated GPU scheduling | required for DLSS frame generation; off by default on Windows 10 (**official**) |
| Monitor really at its highest refresh rate | the most common silent brake |
| Page file enabled, enough free disk | commit of 25-27 GB |
| Intel 13th/14th gen microcode | crashes that look like GPU or decompression errors (**official** hint) |
| Laptop: game on the fast GPU, on mains power | - |

Noise or placebo on current Windows: `NetworkThrottlingIndex`, `SystemResponsiveness`, `Win32PrioritySeparation`, killing services, RAM cleaners.
**Do not recommend:** switching off Control Flow Guard, Memory Integrity or the antivirus, running the game as administrator. Small or no gain, real risk.

## Measuring without touching the game

- [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT) reads Windows events, no injection. It needs administrator rights or membership
  in the group "Performance Log Users". Version 2.6 and newer also reports pipeline (shader) compilation.
- There is no built-in benchmark. Use the same spot, the same direction and the same time of day, 60 seconds, three runs each.
- Report average, 1 % low and the number of hitches. One interior scene varies by about ±0.5 fps (**measured**), open world and fights far more:
  a difference inside the spread of the runs is no difference.
- Interleave A/B/A/B instead of AAA/BBB; memory use and time of day drift.

## Myths worth answering

| Tip | Why not |
|---|---|
| Universal Engine.ini packs | more than half of the lines do not exist in this game (`bl4-engine-config`) |
| Hardware Lumen lines | ray tracing is not built into this game |
| `-USEALLAVAILABLECORES` | not in the executable |
| Frame generation fixes stutter | it adds latency and its own hitches |
| Delete the shader cache regularly | every deletion brings the stutter back |
