---
name: bl4-engine-config
description: How Borderlands 4 reads its settings - user ini files (Engine.ini, GameUserSettings.ini, Input.ini, DeviceProfiles.ini), Unreal 5.5 priority order, why the graphics menu beats Engine.ini, what every menu option sets inside the engine, which console variables exist, Gearbox's Steam Deck values, launch options, and how to check a tweak before believing it. Use when writing, reviewing or debugging any BL4 ini tweak, "Engine.ini", "cvar", "console variable", "r.", "gbx.", "launch options", "GameUserSettings", "device profile".
---

# Borderlands 4 engine configuration

Evidence marks as in `bl4-modding`. Build 26007962. Folder: `Documents/My Games/Borderlands 4/Saved/Config/Windows/`.

## The rule that decides whether a tweak works

Unreal applies console variables by priority (**official**, `EConsoleVariableFlags`). Lowest to highest, only the ones that matter here:

`constructor < Scalability (sg.*) < GameSetting < ProjectSetting < Engine.ini [SystemSettings] and [ConsoleVariables] < DeviceProfile < … < command line < code < console`

A lower priority write is ignored without a visible error.

**Borderlands 4's graphics menu is built from device profile fragments** (**file** + **exe**: `UGbxUISettingValueDiscrete_DeviceProfileFragment`).
So for a variable that a menu option sets, a line in `Engine.ini` loses (**theory**, the live test is still open). Three cases:

| The variable is … | `Engine.ini` line | Do this instead |
|---|---|---|
| set by no menu option (`r.Fog`, `r.EdgeDetection.Enabled`, `r.EyeAdaptation.LensAttenuation`) | works (**community**, several reports) | - |
| set by a menu option (`r.VolumetricFog*`, `r.Lumen.ScreenProbeGather.*`, `r.Shadow.Virtual.*`, `r.MaxAnisotropy`, `r.Streaming.PoolSize` …) | ignored (**theory**) | change the menu option; finer steps need a user `DeviceProfiles.ini` (**theory**: the same trick is measured in another UE 5.4 game) |
| a part of "Shading Quality" (`sg.EffectsQuality`: `r.EmitterSpawnRateScale`, `r.DetailMode`, `r.SSS.*`, `r.MaterialQualityLevel`, `fx.Niagara.QualityLevel`) | works, because `sg.*` has the lowest priority (**theory**) | - |

Full table of what each option sets: `references/graphics-options.md`.

## Files

| File | Holds | Notes |
|---|---|---|
| `GameUserSettings.ini` | the menu | written by the game on exit. Section `[/Script/OakGame.OakUIGameUserSettings]` |
| `Engine.ini` | `[SystemSettings]` for variables | created by you; mark it read-only if the game removes lines (**community**) |
| `Input.ini` | `[/Script/Engine.InputSettings]` | the game ships `bEnableMouseSmoothing=True` (**file**), so `bEnableMouseSmoothing=False` is a real change |
| `DeviceProfiles.ini` | `[Windows DeviceProfile]` with `+CVars=name=value` | highest user layer for menu-owned variables (**theory**) |
| `Scalability.ini` | `[EffectsQuality@N]` … | rarely needed |

Text is ASCII/UTF-8 or UTF-16 with BOM: keep the encoding and line ends you found. Section names must match exactly. A `;` starts a comment.

### Names in the menu (**file**, `Localization/Game/<language>/Game.locres`)

| Option in the files | English menu | German menu |
|---|---|---|
| `Lumen` | Lighting Quality | Lichtqualität |
| `Reflections` | Reflections Quality | Reflexionsqualität |
| `Shadows` | Shadow Quality | Schattenqualität |
| `DirectionalShadows` | Directional Shadow Quality | Punktschattenqualität |
| `VolumetricCloudShadows` | Volumetric Cloud Shadows | Volumetrische Wolkenschatten |
| `Fog` | Volumetric Fog | Volumetrischer Nebel |
| `VolumetricCloud` | Volumetric Cloud | Volumetrische Wolken |
| `Foliage` | Foliage Density | Laubdichte |
| `NaniteQuality` | Vegetation Sway Distance ("Geometry Quality" at release) | Vegatationseinfluss-Distanz |
| `MaterialsQuality` | Shading Quality | Shading-Qualität |
| `PostProcessQuality` | Post-Process Quality | Nachbearbeitungsqualität |
| `Textures` | Texture Pool | Texturpool |
| `Upscaling` | Upscaling Quality | Upscaling-Qualität |
| `DepthOfField` | Depth Of Field | Tiefenschärfe |

What the game's own descriptions add (**official**): cloud shadows have "a big impact on GPU performance", the sway distance "a high impact on GPU";
without an upscaling method the upscaling quality is overridden to full resolution; lowering the frame limit "may alleviate issues such as
stuttering"; mouse smoothing is a menu option of its own, so the `Input.ini` line is not needed.

`GraphicsSettings` holds **only what differs from the preset** in `ActiveGraphicsPreset` (methods `HasOverridenGraphicsSettings`,
`RevertGraphicsSetting`, **exe**). The present level is therefore: the entry in the map, else the level of the preset. Presets never set
`Textures` and `Upscaling`; the game picks those from its benchmark.

`GameUserSettings.ini` fields (class layout from a public SDK dump): `ActiveGraphicsPreset`, `GraphicsSettings` (a map: option name -> level
name, the names of the reference table), `IsFrameGenerationEnabled`, `FramesToGenerate`, `ReflexMode`, `ShowFPSMode`, `BaseFOV`,
`MotionBlurAmount`, `BlackLevel`, `UseHighRefreshRatePerfTargets`, `BestGraphicsPreset`, `BestUpscalingPreset`, plus Unreal's own
(`ResolutionSizeX/Y`, `FullscreenMode`, `bUseVSync`, `FrameRateLimit`). `HWRayTracingEnabled` exists but does nothing: ray tracing is switched
off in the project (`r.RayTracing=False`, `RayTracingMode=Disabled`, **file**), and PCGamingWiki saw no change either.

## Launch options (**exe**)

| Option | Effect |
|---|---|
| `-NoStartupMovies` | skips the logo clips |
| `-NOSPLASH` | no splash image |
| `-clearPSODriverCache` | clears the driver's shader cache once - remove it after one start |
| `-DeviceProfile=<name>` / `-DP=<name>` | Unreal's switch for another device profile, e.g. `Windows_Handheld` (**theory**) |
| `-corelimit=N`, `-physicalcorelimit=N` | limits CPU cores, for tests |
| `-dx12` | default anyway |

**Not in the executable, so they do nothing:** `-USEALLAVAILABLECORES`, `-ExecCmds`, `-DPCVars`. Steam: `steam -applaunch 1285190 -NoStartupMovies` passes options for one start.

## Gearbox's own low-end values (**file**)

`WindowsDeviceProfiles.ini` contains `Windows_Handheld` and a `PlatformMisc.SteamDeckCommon` fragment that normal PCs never use:
no critters (`gbx.Critters.Enabled=0`), no wind simulation (`Gbx.Wind.Active=0`, `Gbx.Wind.Simulate=0`), simpler characters
(`r.SkeletalMeshLODBias=1`), cheaper ink lines (`r.EdgeDetection2.NumDepthSamples=4`, `r.EdgeDetection2.ThicknessMode=1`), rarer shadow updates
(`r.Shadow.Virtual.GbxSkipSmallShadowMove=30`, desktop 10; `r.Shadow.Virtual.GbxClipmapPerFrame=1`, desktop 3), coarser Lumen
(`r.Lumen.ScreenProbeGather.DownsampleFactor=64`, desktop 24-32), a smaller Lumen surface cache, two swap chain buffers. These are the best
candidates for weak PCs because the developers themselves ship them.

Levels that exist in the files but no desktop preset uses: `Foliage.Off`, `Foliage.VeryLow`, `Fog.Low`, `Fog.Medium`,
`TranslucencyResolution.*` (smoke and effects at 50-100 % resolution), `SceneCaptureUpscaling.Low/High`.

## Check a tweak before you believe it

1. **Does the variable exist?** `bl4-inspect check r.Fog r.UseFastIntersect` looks for the exact name in the exe. Case does not matter,
   spelling does: guides spread `r.Depth0fFieldQuality` with a zero.
2. **Who owns it?** `bl4-inspect show r.VolumetricFog.GridPixelSize` prints the game's value per file and per menu level.
3. **Is it already the default?** Many "tweaks" repeat what the game sets.
4. **Does it take effect?** Only the running game can answer: read it back with the SDK
   (`find_class("KismetSystemLibrary").ClassDefaultObject.GetConsoleVariableStringValue("r.Fog")`), then measure.

Audit example (2026-12-28): the most downloaded universal tweak pack has 408 variables. **217 do not exist in Borderlands 4**, 13 are owned by the
menu, 12 repeat the game's value. Two independent searches of the exe; three names the first search missed were found by the second, so
always confirm a "missing" with a plain substring search before you publish it.

## Pitfalls

- Values set with a console command keep the highest priority until the game restarts; menu changes to them are then ignored (**measured**, bl4-fix).
- `[SystemSettings]` lines for read-only or cheat variables are dropped silently in shipping builds.
- Two `Engine.ini` mods cannot be combined by copying files over each other. Merge by section and key.
- Any graphics change makes the game compile shaders again: judge after about 15 minutes of play (**official**).
- "Hardware Lumen" lines (`r.Lumen.HardwareRayTracing=1` …) from guides have nothing to switch on here, see above.
