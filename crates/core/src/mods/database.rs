//! The mod database of the SDK's makers (bl-sdk.github.io). Each entry only names an address; name, version and download
//! stand in the mod's own `pyproject.toml`. Everything in it is foreign text.

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::package::{ModAbout, Project};
use crate::changes::now;
use crate::files::Kept;
use crate::net::Net;
use crate::{Error, Result};

const LIST: &str = "https://api.github.com/repos/bl-sdk/bl-sdk.github.io/contents/_oak2_mods";
/// The SDK itself is in the list, too.
const SDK: &str = "oak2_mod_manager";
const LARGEST: u64 = 256 << 20;
const AT_ONCE: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "DatabaseEntry.ts", rename = "DatabaseEntry")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub about: ModAbout,
    pub categories: Vec<String>,
    /// Where its source code is.
    pub page: String,
    /// Address of a file FrameHunter can load; otherwise the page has to do.
    pub download: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "Database.ts")]
pub struct Database {
    /// Seconds since 1970, 0 = never loaded.
    pub loaded: i64,
    pub entries: Vec<Entry>,
}

/// The list from the last time.
pub fn kept(data: &Path) -> Result<Database> {
    Ok(open(data)?.value)
}

fn open(data: &Path) -> Result<Kept<Database>> {
    Kept::open(data.join("mod-database.json"))
}

#[derive(Deserialize)]
struct Listed {
    name: String,
    download_url: Option<String>,
}

/// Loads the list anew. An entry that cannot be read is left out: one careless author must not hide all the others.
pub async fn refresh(net: &Net, data: &Path) -> Result<Database> {
    let listed: Vec<Listed> = net.json(LIST).await?;
    let entries = listed.into_iter().filter_map(|l| {
        let id = l.name.strip_suffix(".md")?.to_owned();
        (id != SDK).then(|| Some((id, l.download_url?)))?
    });
    let mut waiting: Vec<(String, String)> = entries.collect();
    let total = waiting.len();
    let net = Arc::new(net.clone());
    let mut running = tokio::task::JoinSet::new();
    let mut entries = Vec::new();
    loop {
        while running.len() < AT_ONCE
            && let Some((id, url)) = waiting.pop()
        {
            let net = net.clone();
            running.spawn(async move {
                entry(&net, &id, &url).await.inspect_err(|e| log::info!("{id}: {e}")).ok()
            });
        }
        match running.join_next().await {
            Some(done) => entries.extend(done.ok().flatten()),
            None => break,
        }
    }
    if entries.is_empty() && total > 0 {
        return Err(Error::Offline("no entry of the mod database could be loaded".into()));
    }
    entries.sort_by_key(|e| e.name.to_lowercase());
    let mut kept = open(data)?;
    kept.value = Database { loaded: now(), entries };
    kept.save()?;
    Ok(kept.value)
}

async fn entry(net: &Net, id: &str, url: &str) -> Result<Entry> {
    let page = net.text(url).await?;
    let page = String::from_utf8_lossy(&page).into_owned();
    let head = Head::read(&page).ok_or_else(|| Error::Invalid("has no pyproject_url".into()))?;
    let project = net.text(&head.project).await?;
    build(net, id, head, &String::from_utf8_lossy(&project))
}

/// The lines between the first two `---`, and the first paragraph behind them.
struct Head {
    project: String,
    categories: Vec<String>,
    text: Option<String>,
}

impl Head {
    fn read(page: &str) -> Option<Self> {
        let page = page.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let (head, body) = page.strip_prefix("---\n")?.split_once("\n---")?;
        let value = |key: &str| {
            let line = head.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
            Some(line.trim().trim_matches(['"', '\'']).to_owned())
        };
        let mut paragraphs = body.trim_start_matches('-').split("\n\n").map(str::trim);
        let text = paragraphs.find(|p| !p.is_empty() && !p.starts_with(['#', '!', '<', '-', '`', '|']));
        let text =
            text.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect());
        Some(Self {
            project: value("pyproject_url")?,
            categories: value("mod_categories")
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            text,
        })
    }
}

fn build(net: &Net, id: &str, head: Head, project: &str) -> Result<Entry> {
    let project = Project::parse(project);
    if project.other_game {
        return Err(Error::Invalid("is for another game".into()));
    }
    let mut about = project.about;
    about.text = about.text.or(head.text);
    let file = |url: &String| {
        let name = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
        net.allows(url) && (name.ends_with(".sdkmod") || name.ends_with(".zip"))
    };
    Ok(Entry {
        id: id.to_owned(),
        name: project.name.unwrap_or_else(|| id.to_owned()),
        page: repository(&head.project).ok_or_else(|| Error::Invalid("does not lie on GitHub".into()))?,
        download: project.download.filter(file),
        categories: head.categories,
        about,
    })
}

/// `https://raw.githubusercontent.com/owner/name/…` -> `https://github.com/owner/name`
fn repository(url: &str) -> Option<String> {
    let mut parts = url.strip_prefix("https://raw.githubusercontent.com/")?.split('/');
    let plain =
        |t: &&str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let (owner, name) = (parts.next().filter(plain)?, parts.next().filter(plain)?);
    Some(format!("https://github.com/{owner}/{name}"))
}

/// Loads the file of an entry into a folder. The caller opens it like any other download.
pub async fn download(
    net: &Net,
    entry: &Entry,
    folder: &Path,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<std::path::PathBuf> {
    let url = entry
        .download
        .as_ref()
        .ok_or_else(|| Error::Invalid(format!("{} has no file to load", entry.name)))?;
    let name = url.split(['?', '#']).next().and_then(|u| u.rsplit('/').next()).unwrap_or_default();
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "._- ".contains(*c)).collect();
    let data = net.download(url, LARGEST, progress).await?;
    let path = folder.join(name);
    crate::files::write(&path, &data)?;
    Ok(path)
}

/// Whether the second version is higher: `1.10` than `1.9`. Without numbers to compare: no.
pub fn is_newer(have: &str, offered: &str) -> bool {
    let numbers = |text: &str| -> Vec<u64> {
        text.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok())
            .collect()
    };
    let (mut have, mut offered) = (numbers(have), numbers(offered));
    let length = have.len().max(offered.len());
    if have.is_empty() || offered.is_empty() {
        return false;
    }
    have.resize(length, 0);
    offered.resize(length, 0);
    offered > have
}

#[cfg(test)]
mod tests {
    use super::super::package::tests::PROJECT;
    use super::*;

    const PAGE: &str = "---\npyproject_url: https://raw.githubusercontent.com/ann/mods/refs/heads/main/my_mod/pyproject.toml\n\
        mod_categories: utility ui\n---\n\n## What\n\nMakes things\nbetter.\n\nMore.\n";

    fn entry(download: &str) -> Entry {
        let project = format!("{PROJECT}download = \"{download}\"\n");
        build(&Net::new().unwrap(), "MyMod", Head::read(PAGE).unwrap(), &project).unwrap()
    }

    #[test]
    fn puts_an_entry_together() {
        let one = entry("https://github.com/ann/mods/raw/main/my_mod.sdkmod");
        assert_eq!((one.name.as_str(), one.page.as_str()), ("My Mod", "https://github.com/ann/mods"));
        assert_eq!(one.categories, ["utility", "ui"]);
        assert_eq!(one.about.text.as_deref(), Some("Does things."), "the author's own line comes first");
        assert!(one.download.is_some());
        let without = build(&Net::new().unwrap(), "x", Head::read(PAGE).unwrap(), "").unwrap();
        assert_eq!(
            (without.name.as_str(), without.about.text.as_deref()),
            ("x", Some("Makes things better."))
        );
    }

    #[test]
    fn loads_only_files_from_known_places() {
        for page in [
            "https://github.com/ann/mods/releases",
            "https://evil.example/my_mod.sdkmod",
            "http://github.com/ann/mods/my_mod.sdkmod",
            "https://github.com/ann/mods/setup.exe",
        ] {
            assert_eq!(entry(page).download, None, "{page}");
        }
        assert!(Head::read("no head").is_none());
        assert_eq!(repository("https://example.org/a/b"), None);
        assert_eq!(repository("https://raw.githubusercontent.com/a b/c/d"), None);
    }

    #[test]
    fn compares_versions() {
        for (have, offered) in [("1.9", "1.10"), ("1", "1.0.1"), ("v1.2", "1.3"), ("0.2.13", "0.3")] {
            assert!(is_newer(have, offered) && !is_newer(offered, have), "{have} {offered}");
        }
        assert!(!is_newer("1.0", "1") && !is_newer("1", "1.0.0") && !is_newer("beta", "1.0"));
    }

    #[test]
    #[ignore = "needs the internet"]
    fn reads_the_real_database() {
        let dir = tempfile::tempdir().unwrap();
        let database = crate::net::tests::wait(refresh(&Net::new().unwrap(), dir.path())).unwrap();
        let with_file = database.entries.iter().filter(|e| e.download.is_some()).count();
        println!("{} mods, {with_file} can be loaded", database.entries.len());
        assert!(database.entries.len() >= 30 && with_file >= 25);
        assert!(database.entries.iter().all(|e| e.id != SDK));
        assert_eq!(kept(dir.path()).unwrap(), database);
    }

    /// Every mod that can be loaded goes through the recognition. Nothing is installed or run.
    #[test]
    #[ignore = "loads some megabytes from the internet"]
    fn understands_every_mod_of_the_real_database() {
        use crate::mods::Package;
        use crate::net::tests::wait;
        let dir = tempfile::tempdir().unwrap();
        let net = Net::new().unwrap();
        let database = wait(refresh(&net, dir.path())).unwrap();
        let mut wrong = Vec::new();
        for (i, entry) in database.entries.iter().filter(|e| e.download.is_some()).enumerate() {
            let folder = dir.path().join(i.to_string());
            let file = match wait(download(&net, entry, &folder, |_, _| ())) {
                Ok(file) => file,
                Err(error) => {
                    println!("{}: {error}", entry.name);
                    continue;
                }
            };
            let package = Package::open(dir.path(), &[file], 23).unwrap();
            for one in &package.found {
                let about = &one.about;
                println!(
                    "{} {:?} {:?} {:?} {:?}",
                    one.name, about.version, about.hints, about.needs, one.renamed_from
                );
            }
            if package.found.len() != 1 || !package.refused.is_empty() {
                wrong.push(format!("{}: {} found, {:?}", entry.name, package.found.len(), package.refused));
            }
        }
        println!("{wrong:#?}");
        assert!(wrong.len() <= 2, "too many mods that are not understood");
    }
}
