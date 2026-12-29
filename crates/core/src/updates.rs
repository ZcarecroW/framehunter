//! A newer list of optimizations from the project's repository. It only counts with a valid signature and a higher
//! number; whatever is wrong with it, the present list stays.
//!
//! And which release of the program is the newest. Loading and installing it is the work of Tauri's updater, which checks
//! the signature of the installer.

use std::path::Path;

use minisign_verify::{PublicKey, Signature};

use crate::catalogue::Catalogue;
use crate::net::Net;
use crate::{Error, Result, files};

/// The same key that signs the updates of the program (`tauri.conf.json`).
const KEY: &str = "RWRFN3ugwADWMCuz3D+rpND5wi0SpYLvLXqaqxOX78rJhnU1bSkiD+DY";
const ADDRESS: &str = "https://raw.githubusercontent.com/ZcarecroW/framehunter/main/catalogue/catalogue.json";
const LIST: &str = "catalogue.json";
const SIGNATURE: &str = "catalogue.json.minisig";

const RELEASES: &str = "https://api.github.com/repos/ZcarecroW/framehunter/releases?per_page=20";
/// The file Tauri's updater reads.
const MANIFEST: &str = "latest.json";
/// Where the releases of this project lie, and nothing else.
const DOWNLOADS: &str = "https://github.com/ZcarecroW/framehunter/releases/download/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRelease {
    pub version: String,
    /// Address of its `latest.json`.
    pub manifest: String,
    pub page: String,
}

/// The newest release above the running version. GitHub's own "latest" link leaves out pre-releases, so somebody with an
/// alpha would never hear of the next one: whoever runs a pre-release is offered them, everybody else is not.
pub async fn newest_app(net: &Net, running: &str) -> Result<Option<AppRelease>> {
    Ok(pick(net.json(RELEASES).await?, running))
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

fn pick(releases: Vec<Release>, running: &str) -> Option<AppRelease> {
    let running = semver::Version::parse(running).ok()?;
    let candidates = releases.into_iter().filter(|r| !r.draft && (!r.prerelease || !running.pre.is_empty()));
    let newer = candidates.filter_map(|release| {
        let version = semver::Version::parse(release.tag_name.trim_start_matches('v')).ok()?;
        let is_ours = |a: &Asset| a.name == MANIFEST && a.browser_download_url.starts_with(DOWNLOADS);
        let manifest = release.assets.into_iter().find(is_ours)?.browser_download_url;
        let one = AppRelease { version: version.to_string(), manifest, page: release.html_url };
        (version > running).then_some((version, one))
    });
    newer.max_by(|a, b| a.0.cmp(&b.0)).map(|(_, release)| release)
}

/// The best list at hand: the built-in one, or a newer one loaded before.
pub fn current(data: &Path) -> Result<Catalogue> {
    let built_in = Catalogue::built_in()?;
    match kept(data, KEY) {
        Ok(Some(list)) if list.serial > built_in.serial => Ok(list),
        Ok(_) => Ok(built_in),
        Err(error) => {
            log::warn!("the kept list of optimizations is not used: {error}");
            Ok(built_in)
        }
    }
}

/// `Some` when there was a newer list; it is kept for the next start, too.
pub async fn refresh(net: &Net, data: &Path, serial: u32) -> Result<Option<Catalogue>> {
    refresh_from(net, data, serial, ADDRESS, KEY).await
}

async fn refresh_from(
    net: &Net,
    data: &Path,
    serial: u32,
    address: &str,
    key: &str,
) -> Result<Option<Catalogue>> {
    let text = net.text(address).await?;
    let signature = net.text(&format!("{address}.minisig")).await?;
    let list = verified(&text, &signature, key)?;
    if list.serial <= serial {
        return Ok(None);
    }
    // The signature last: cut off in between, the pair does not fit and is ignored
    files::write(&data.join(LIST), &text)?;
    files::write(&data.join(SIGNATURE), &signature)?;
    Ok(Some(list))
}

fn kept(data: &Path, key: &str) -> Result<Option<Catalogue>> {
    let (Some(text), Some(signature)) = (files::read(&data.join(LIST))?, files::read(&data.join(SIGNATURE))?)
    else {
        return Ok(None);
    };
    verified(&text, &signature, key).map(Some)
}

fn verified(text: &[u8], signature: &[u8], key: &str) -> Result<Catalogue> {
    let wrong = |reason: &str| Error::NotAllowed(format!("list of optimizations: {reason}"));
    let key = PublicKey::from_base64(key).map_err(|e| wrong(&e.to_string()))?;
    let signature = String::from_utf8_lossy(signature);
    let signature = Signature::decode(&signature).map_err(|e| wrong(&e.to_string()))?;
    key.verify(text, &signature, false).map_err(|e| wrong(&e.to_string()))?;
    // The key signs installers, too: only what was signed as this list counts as one
    if !signature.trusted_comment().split('\t').any(|part| part.trim() == "file:catalogue.json") {
        return Err(wrong("signed as something else"));
    }
    Catalogue::parse(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::tests::{answer, serve, wait};

    const TEXT: &str = include_str!("../../../catalogue/catalogue.json");
    const SIGNED: &str = include_str!("../../../catalogue/catalogue.json.minisig");

    #[test]
    fn the_list_in_the_repository_is_signed() {
        let list = verified(TEXT.as_bytes(), SIGNED.as_bytes(), KEY)
            .expect("the list has changed: run `pnpm catalogue:sign`");
        assert_eq!(list.serial, Catalogue::built_in().unwrap().serial);
    }

    #[test]
    fn alphas_are_only_for_people_with_an_alpha() {
        let release = |tag: &str, prerelease, draft| Release {
            tag_name: tag.into(),
            html_url: format!("https://github.com/{tag}"),
            draft,
            prerelease,
            assets: vec![Asset {
                name: MANIFEST.into(),
                browser_download_url: format!("{DOWNLOADS}{tag}/{MANIFEST}"),
            }],
        };
        let all = || {
            let mut all = vec![
                release("v0.1.0-alpha.2", true, false),
                release("v0.1.0-alpha.10", true, false),
                release("v0.1.0-alpha.11", true, true),
                release("nightly", true, false),
            ];
            all.push(Release { assets: Vec::new(), ..release("v9.0.0", false, false) });
            let mut elsewhere = release("v9.1.0", false, false);
            elsewhere.assets[0].browser_download_url = "https://github.com/somebody/else/latest.json".into();
            all.push(elsewhere);
            all
        };
        let version = |list, running| pick(list, running).map(|r| r.version);
        assert_eq!(version(all(), "0.1.0-alpha.1").as_deref(), Some("0.1.0-alpha.10"));
        assert_eq!(version(all(), "0.1.0-alpha.10"), None);
        assert_eq!(version(all(), "0.0.9"), None, "a finished version stays with finished versions");
        let mut later = all();
        later.push(release("v0.1.0", false, false));
        assert_eq!(version(later, "0.1.0-alpha.10").as_deref(), Some("0.1.0"), "and an alpha moves on to it");
        assert_eq!(version(Vec::new(), "0.1.0"), None);
    }

    #[test]
    fn a_changed_list_or_a_strange_signature_is_refused() {
        let changed = TEXT.replacen("\"to\": \"True\"", "\"to\": \"False\"", 1);
        assert_ne!(changed, TEXT);
        assert!(verified(changed.as_bytes(), SIGNED.as_bytes(), KEY).is_err());
        assert!(verified(TEXT.as_bytes(), b"", KEY).is_err());
        let renamed = SIGNED.replace("file:catalogue.json", "file:setup.exe");
        assert!(verified(TEXT.as_bytes(), renamed.as_bytes(), KEY).is_err(), "the comment is signed, too");
    }

    #[test]
    fn loads_only_something_newer() {
        let dir = tempfile::tempdir().unwrap();
        let pair = || vec![answer("200 OK", TEXT), answer("200 OK", SIGNED)];
        let serial = Catalogue::built_in().unwrap().serial;
        let (net, url) = serve([pair(), pair()].concat());
        let url = format!("{url}/catalogue.json");
        assert!(wait(refresh_from(&net, dir.path(), serial, &url, KEY)).unwrap().is_none());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        let newer = wait(refresh_from(&net, dir.path(), serial - 1, &url, KEY)).unwrap();
        assert_eq!(newer.unwrap().serial, serial);
        assert_eq!(kept(dir.path(), KEY).unwrap().unwrap().serial, serial);
        // Somebody edits the kept copy by hand
        std::fs::write(dir.path().join(LIST), TEXT.replacen("Low", "Off", 1)).unwrap();
        assert!(kept(dir.path(), KEY).is_err());
        assert_eq!(current(dir.path()).unwrap().serial, serial, "the built-in list steps in");
    }
}
