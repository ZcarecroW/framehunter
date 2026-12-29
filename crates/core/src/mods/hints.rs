//! What a Python mod can do beyond the game, read from its source. A hint, not a virus scan: it finds what is written
//! openly and says nothing about intentions.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Hint.ts")]
pub enum Hint {
    /// Contains compiled code that nobody can read here.
    Compiled,
    /// Hides code: packs it and unpacks it at run time.
    Hidden,
    Internet,
    /// Starts other programs or calls Windows directly.
    Programs,
    Deletes,
}

const WORDS: [(Hint, &[&str]); 4] = [
    (
        Hint::Hidden,
        &["marshal.loads", "exec(base64", "exec(zlib", "exec(marshal", "exec(bytes", "eval(compile"],
    ),
    (
        Hint::Internet,
        &[
            "urllib.request",
            "urlopen(",
            "http.client",
            "import socket",
            "import requests",
            "websocket",
            "aiohttp",
            "ftplib",
        ],
    ),
    (
        Hint::Programs,
        &[
            "subprocess",
            "os.system(",
            "os.popen(",
            "os.startfile(",
            "ctypes.windll",
            "ctypes.WinDLL",
            "ctypes.CDLL",
        ],
    ),
    (Hint::Deletes, &["shutil.rmtree", "os.remove(", "os.unlink(", ".unlink(", "os.rmdir("]),
];

/// `files`: names and contents of one mod. Contents are only needed for `.py`.
pub fn read<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Vec<Hint> {
    let mut found = std::collections::BTreeSet::new();
    let files: Vec<(String, &[u8])> = files.into_iter().map(|(n, d)| (n.to_ascii_lowercase(), d)).collect();
    for (name, data) in &files {
        // Python's own translation is fine as long as the source it was made from lies beside it
        let source = name.replace("__pycache__/", "").split(".cpython-").next().map(|n| format!("{n}.py"));
        let translated =
            name.ends_with(".pyc") && files.iter().any(|(other, _)| Some(other) == source.as_ref());
        if [".pyd", ".dll", ".exe", ".pyc", ".so"].iter().any(|end| name.ends_with(end)) && !translated {
            found.insert(Hint::Compiled);
        }
        if !name.ends_with(".py") {
            continue;
        }
        let text = String::from_utf8_lossy(data);
        let code: String =
            text.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
        for (hint, words) in WORDS {
            if words.iter().any(|word| code.contains(word)) {
                found.insert(hint);
            }
        }
        if code.contains("b64decode(") && (code.contains("exec(") || code.contains("eval(")) {
            found.insert(Hint::Hidden);
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str, text: &str) -> Vec<Hint> {
        read([(name, text.as_bytes())])
    }

    #[test]
    fn finds_what_is_written_openly() {
        assert_eq!(of("a/__init__.py", "from mods_base import build_mod\nbuild_mod()"), []);
        assert_eq!(of("a/net.py", "import urllib.request as r"), [Hint::Internet]);
        assert_eq!(of("a/net.py", "# import urllib.request as r"), [], "a comment does nothing");
        assert_eq!(of("a/x.py", "import base64\nexec(base64.b64decode(X))"), [Hint::Hidden]);
        assert_eq!(of("a/x.PYD", ""), [Hint::Compiled]);
        assert_eq!(of("a/__pycache__/x.cpython-313.pyc", ""), [Hint::Compiled], "without its source");
        assert_eq!(read([("a/x.py", &b""[..]), ("a/__pycache__/x.cpython-313.pyc", b"")]), []);
        assert_eq!(of("a/x.py", "import subprocess\nPath(p).unlink()"), [Hint::Programs, Hint::Deletes]);
        assert_eq!(of("a/readme.txt", "subprocess"), []);
    }
}
