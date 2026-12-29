//! What a change may touch at all. The catalogue, share codes and tweak packs only bring names and values; this list is
//! part of the program and cannot be changed by any of them.

use super::{IniFile, Target};
use crate::{Error, Result};

const VARIABLES: [&str; 15] = [
    "r.",
    "fx.",
    "foliage.",
    "grass.",
    "gc.",
    "s.",
    "gbx.Corpse.",
    "gbx.Critters.",
    "gbx.DisableDlssInCinematics",
    "gbx.GbxFrameGenDisableMode",
    "Gbx.Wind.",
    "landscape.",
    "Niagara.",
    "t.MaxFPS",
    "t.Streamline.Reflex.",
];
/// Diagnosis for developers: slows the game down or fills the disk.
const NEVER: [&str; 6] =
    ["r.Dump", "r.GPUCrash", "r.ShaderDevelopmentMode", "r.Shaders.", "r.RHICmd", "r.D3D12.GPUCrash"];
const INPUT: [&str; 2] = ["bEnableMouseSmoothing", "bEnableFOVScaling"];
const MENU: [&str; 9] = [
    "ActiveGraphicsPreset",
    "bUseVSync",
    "FrameRateLimit",
    "FramesToGenerate",
    "IsFrameGenerationEnabled",
    "LimitFrameRate",
    "MotionBlurAmount",
    "ReflexMode",
    "ShowFPSMode",
];
const OPTIONS: [&str; 24] = [
    "AnisotropicFiltering",
    "AntiAliasingMethod",
    "DepthOfField",
    "DirectionalShadows",
    "Fog",
    "Foliage",
    "FrameGeneration",
    "HLODLoadingRange",
    "Lumen",
    "MaterialsQuality",
    "MotionBlurQuality",
    "NaniteQuality",
    "PostProcessQuality",
    "Reflections",
    "SceneCaptureUpscaling",
    "SecondaryUpscaling",
    "Shadows",
    "Textures",
    "TexturesStreamingSpeed",
    "TranslucencyResolution",
    "Upscaling",
    "UpscalingMethod",
    "VolumetricCloud",
    "VolumetricCloudShadows",
];

pub const SYSTEM_SETTINGS: &str = "SystemSettings";
pub const INPUT_SETTINGS: &str = "/Script/Engine.InputSettings";
pub const MENU_SETTINGS: &str = "/Script/OakGame.OakUIGameUserSettings";

pub fn check(target: &Target, value: &str) -> Result<()> {
    let is_word = |text: &str| {
        (1..=64).contains(&text.len())
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
    };
    let in_list = |list: &[&str], name: &str| list.iter().any(|known| known.eq_ignore_ascii_case(name));
    let fits = match target {
        Target::Ini { file: IniFile::Engine, section, key } => {
            section.eq_ignore_ascii_case(SYSTEM_SETTINGS) && variable(key)
        }
        Target::Ini { file: IniFile::Input, section, key } => {
            section.eq_ignore_ascii_case(INPUT_SETTINGS) && in_list(&INPUT, key)
        }
        Target::Ini { file: IniFile::GameUserSettings, section, key } => {
            section.eq_ignore_ascii_case(MENU_SETTINGS) && in_list(&MENU, key)
        }
        Target::Ini { file: IniFile::DeviceProfiles | IniFile::Scalability, .. } => false,
        Target::Profile { variable: name } => variable(name),
        Target::Graphics { option } => in_list(&OPTIONS, option),
        Target::System { setting } => setting.accepts(value),
    };
    if fits && is_word(value) { Ok(()) } else { Err(Error::NotAllowed(format!("{target:?} = {value}"))) }
}

pub fn variable(name: &str) -> bool {
    let starts = |start: &&str| name.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start));
    name.len() <= 120
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && VARIABLES.iter().any(starts)
        && !NEVER.iter().any(starts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(section: &str, key: &str) -> Target {
        Target::Ini { file: IniFile::Engine, section: section.into(), key: key.into() }
    }

    #[test]
    fn lets_performance_settings_through() {
        for (target, value) in [
            (engine("SystemSettings", "r.Fog"), "0"),
            (engine("systemsettings", "GBX.critters.Enabled"), "0"),
            (Target::Profile { variable: "r.VolumetricFog.GridPixelSize".into() }, "32"),
            (Target::Graphics { option: "Fog".into() }, "VeryHigh"),
        ] {
            assert!(check(&target, value).is_ok(), "{target:?}");
        }
    }

    #[test]
    fn stops_everything_else() {
        let long = "r.".repeat(100);
        for (target, value) in [
            (engine("OnlineSubsystem", "DefaultPlatformService"), "Null"),
            (engine("/Script/Engine.Engine", "r.Fog"), "0"),
            (engine("SystemSettings", "net.AllowPIESeamlessTravel"), "1"),
            (engine("SystemSettings", "r.DumpShaderDebugInfo"), "1"),
            (engine("SystemSettings", "r.Fog\n[OnlineSubsystem]\nx"), "0"),
            (engine("SystemSettings", "r.Fog"), "0\r\n[X]"),
            (engine("SystemSettings", "r.Fog"), ""),
            (engine("SystemSettings", &long), "0"),
            (Target::Graphics { option: "RayTracing".into() }, "Enabled"),
            (Target::Graphics { option: "Fog".into() }, "Low\"),(\"X"),
            (
                Target::Ini {
                    file: IniFile::DeviceProfiles,
                    section: "Windows DeviceProfile".into(),
                    key: "+CVars".into(),
                },
                "1",
            ),
        ] {
            assert!(check(&target, value).is_err(), "{target:?} = {value:?}");
        }
    }
}
