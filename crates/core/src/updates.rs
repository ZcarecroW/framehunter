//! A newer list of optimizations from the project's repository. It only counts with a valid signature and a higher
//! number; whatever is wrong with it, the present list stays.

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
