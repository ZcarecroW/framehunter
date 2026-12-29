//! Unreal ini files, edited without touching anything else: encoding, line ends, order, comments and unknown lines stay
//! as they were found.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// Neither UTF-8 nor UTF-16: every byte is kept as one character and written back the same.
    Bytes,
}

/// One line that sets something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting<'a> {
    /// Its number in the file, from 0.
    pub line: usize,
    pub section: &'a str,
    pub key: &'a str,
    pub value: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ini {
    lines: Vec<String>,
    encoding: Encoding,
    eol: &'static str,
    ends_with_eol: bool,
}

impl Default for Ini {
    fn default() -> Self {
        Self { lines: Vec::new(), encoding: Encoding::Utf8, eol: "\r\n", ends_with_eol: true }
    }
}

impl Ini {
    pub fn parse(bytes: &[u8]) -> Self {
        let (encoding, text) = decode(bytes);
        let eol = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let ends_with_eol = text.is_empty() || text.ends_with('\n');
        let mut lines: Vec<String> =
            text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_owned()).collect();
        if ends_with_eol {
            lines.pop();
        }
        Self { lines, encoding, eol, ends_with_eol }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut text = self.lines.join(self.eol);
        if self.ends_with_eol && !self.lines.is_empty() {
            text.push_str(self.eol);
        }
        match self.encoding {
            Encoding::Utf8 => text.into_bytes(),
            Encoding::Utf8Bom => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
            Encoding::Utf16Le => wide(&text, 0xfeff, u16::to_le_bytes),
            Encoding::Utf16Be => wide(&text, 0xfeff, u16::to_be_bytes),
            Encoding::Bytes => text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|line| line.trim().is_empty())
    }

    pub fn sections(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for name in self.lines.iter().filter_map(|l| section_name(l)) {
            if !all.iter().any(|seen| seen.eq_ignore_ascii_case(name)) {
                all.push(name);
            }
        }
        all
    }

    /// Every line that sets something, in file order.
    pub fn settings(&self) -> Vec<Setting<'_>> {
        let mut section = "";
        let mut all = Vec::new();
        for (line, text) in self.lines.iter().enumerate() {
            if let Some(name) = section_name(text) {
                section = name;
            } else if let Some((key, value)) = key_value(text) {
                all.push(Setting { line, section, key, value });
            }
        }
        all
    }

    /// Takes lines out. A section that holds no setting any more goes completely, with its name and its comments.
    /// Returns the numbers of all lines that are gone.
    pub fn take_out(&mut self, lines: &[usize]) -> Vec<usize> {
        let mut gone: Vec<bool> = (0..self.lines.len()).map(|i| lines.contains(&i)).collect();
        let heads: Vec<usize> =
            (0..self.lines.len()).filter(|i| section_name(&self.lines[*i]).is_some()).collect();
        for (n, head) in heads.iter().enumerate() {
            let block = *head..heads.get(n + 1).copied().unwrap_or(self.lines.len());
            let lost_one = block.clone().any(|i| gone[i]);
            if lost_one && !block.clone().any(|i| !gone[i] && key_value(&self.lines[i]).is_some()) {
                gone[block].fill(true);
            }
        }
        let first = heads.first().copied().unwrap_or(self.lines.len());
        if (first..self.lines.len()).all(|i| gone[i]) && gone.contains(&true) {
            // Only the introduction of the package is left: it speaks about lines that are no longer there
            gone.fill(true);
        }
        let mut numbers = gone.iter();
        self.lines.retain(|_| numbers.next() != Some(&true));
        (0..gone.len()).filter(|i| gone[*i]).collect()
    }

    /// Takes back [`Ini::take_out`], also when the file has changed since: every line returns to where it stood, and what
    /// is there now stays. `before`: the file from before, `gone`: what `take_out` returned.
    pub fn put_back(&mut self, before: &Self, gone: &[usize]) {
        let is_gone = |i: &usize| gone.binary_search(i).is_ok();
        let kept: Vec<usize> = (0..before.lines.len()).filter(|i| !is_gone(i)).collect();
        let cleaned: Vec<&String> = kept.iter().map(|i| &before.lines[*i]).collect();
        let present: Vec<&String> = self.lines.iter().collect();
        // For each line of the old file that was kept: where does it stand today?
        let mut today = std::collections::BTreeMap::new();
        for op in similar::capture_diff_slices(similar::Algorithm::Myers, &cleaned, &present) {
            use similar::DiffOp::{Equal, Replace};
            let (old, new, count) = match op {
                Equal { old_index, new_index, len } => (old_index, new_index, len),
                // A line with another value is still the same line
                Replace { old_index, old_len, new_index, new_len } => {
                    (old_index, new_index, old_len.min(new_len))
                }
                _ => continue,
            };
            today.extend((0..count).map(|n| (kept[old + n], new + n)));
        }
        // From the end, so that places in front of it stay right
        for i in gone.iter().rev().filter(|i| **i < before.lines.len()) {
            let place = today.range(..*i).next_back().map_or(0, |(_, now)| now + 1);
            self.lines.insert(place, before.lines[*i].clone());
        }
    }

    /// `(key, value)` of every line in the section, in file order, repeated sections included. Keys keep Unreal's list
    /// marks (`+Key`).
    pub fn entries(&self, section: &str) -> Vec<(&str, &str)> {
        self.lines_of(section).filter_map(|i| key_value(&self.lines[i])).collect()
    }

    /// The value that counts: Unreal applies lines in order, the last one stays.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.position(section, key).and_then(|i| key_value(&self.lines[i])).map(|(_, value)| value)
    }

    /// Writes the value and returns the one that stood there.
    pub fn set(&mut self, section: &str, key: &str, value: &str) -> Option<String> {
        let line = format!("{key}={value}");
        if let Some(i) = self.position(section, key) {
            let old = key_value(&self.lines[i]).map(|(_, value)| value.to_owned());
            // The spelling of the key stays as the file has it
            let start = self.lines[i].find('=').map_or(0, |at| at + 1);
            let head = self.lines[i][..start].to_owned();
            self.lines[i] = if head.is_empty() { line } else { head + value };
            return old;
        }
        self.append(section, line);
        None
    }

    /// Behind the last line of the section that is not blank.
    fn append(&mut self, section: &str, line: String) {
        self.add_section(section);
        let place = self.lines_of(section).filter(|i| !self.lines[*i].trim().is_empty()).last();
        let place = place.or_else(|| self.lines.iter().rposition(|l| is_section(l, section)));
        self.lines.insert(place.map_or(self.lines.len(), |i| i + 1), line);
    }

    /// Value of one item in a list such as `+CVars=r.Fog=0`: key `CVars`, item `r.Fog`.
    pub fn get_item(&self, section: &str, key: &str, item: &str) -> Option<&str> {
        self.item_position(section, key, item).and_then(|i| list_item(&self.lines[i], key)).map(|(_, v)| v)
    }

    pub fn set_item(&mut self, section: &str, key: &str, item: &str, value: &str) -> Option<String> {
        let line = format!("+{key}={item}={value}");
        if let Some(i) = self.item_position(section, key, item) {
            let old = list_item(&self.lines[i], key).map(|(_, v)| v.to_owned());
            self.lines[i] = line;
            return old;
        }
        self.append(section, line);
        None
    }

    pub fn remove_item(&mut self, section: &str, key: &str, item: &str) -> Option<String> {
        let i = self.item_position(section, key, item)?;
        let line = self.lines.remove(i);
        list_item(&line, key).map(|(_, v)| v.to_owned())
    }

    fn item_position(&self, section: &str, key: &str, item: &str) -> Option<usize> {
        self.lines_of(section)
            .filter(|i| {
                list_item(&self.lines[*i], key).is_some_and(|(name, _)| name.eq_ignore_ascii_case(item))
            })
            .last()
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.lines.iter().any(|line| is_section(line, section))
    }

    /// Adds the section at the end unless it exists. The answer says whether a blank line was put in front of it:
    /// [`Ini::drop_section`] needs to know to leave the file exactly as it was.
    pub fn add_section(&mut self, section: &str) -> bool {
        if self.has_section(section) {
            return false;
        }
        let gap = self.lines.last().is_some_and(|last| !last.trim().is_empty());
        if gap {
            self.lines.push(String::new());
        }
        self.lines.push(format!("[{section}]"));
        gap
    }

    /// Takes the line out and returns its value. The section stays, even when it is empty.
    pub fn remove(&mut self, section: &str, key: &str) -> Option<String> {
        let i = self.position(section, key)?;
        let line = self.lines.remove(i);
        key_value(&line).map(|(_, value)| value.to_owned())
    }

    /// Takes back [`Ini::add_section`]. Does nothing as long as the section holds anything, comments included.
    pub fn drop_section(&mut self, section: &str, gap: bool) -> bool {
        if self.lines_of(section).any(|i| !self.lines[i].trim().is_empty()) {
            return false;
        }
        let Some(head) = self.lines.iter().position(|l| is_section(l, section)) else { return false };
        self.lines.remove(head);
        if gap && head > 0 && self.lines[head - 1].trim().is_empty() {
            self.lines.remove(head - 1);
        }
        true
    }

    fn position(&self, section: &str, key: &str) -> Option<usize> {
        self.lines_of(section)
            .filter(|i| key_value(&self.lines[*i]).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)))
            .last()
    }

    fn lines_of(&self, section: &str) -> impl Iterator<Item = usize> {
        let mut inside = false;
        self.lines.iter().enumerate().filter_map(move |(i, line)| {
            if let Some(name) = section_name(line) {
                inside = name.eq_ignore_ascii_case(section);
                return None;
            }
            inside.then_some(i)
        })
    }
}

fn section_name(line: &str) -> Option<&str> {
    let line = line.trim();
    line.strip_prefix('[')?.strip_suffix(']')
}

fn is_section(line: &str, section: &str) -> bool {
    section_name(line).is_some_and(|name| name.eq_ignore_ascii_case(section))
}

/// `+CVars=r.Fog=0` -> (`r.Fog`, `0`)
fn list_item<'a>(line: &'a str, key: &str) -> Option<(&'a str, &'a str)> {
    let (name, value) = key_value(line)?;
    if !name.trim_start_matches(['+', '.']).eq_ignore_ascii_case(key) {
        return None;
    }
    value.split_once('=').map(|(item, value)| (item.trim(), value.trim()))
}

/// Comments start with `;`. Behind a value only a `;` after white space or at its start begins one, because values such
/// as paths may contain it.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with(';') {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    let value = value.trim();
    let mut quoted = false;
    let mut end = value.len();
    let mut before = ' ';
    for (at, c) in value.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted && before.is_whitespace() => {
                end = at;
                break;
            }
            _ => {}
        }
        before = c;
    }
    let key = key.trim();
    (!key.is_empty()).then(|| (key, value[..end].trim_end()))
}

fn decode(bytes: &[u8]) -> (Encoding, String) {
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] if std::str::from_utf8(rest).is_ok() => {
            (Encoding::Utf8Bom, String::from_utf8_lossy(rest).into_owned())
        }
        [0xff, 0xfe, rest @ ..] => (Encoding::Utf16Le, narrow(rest, u16::from_le_bytes)),
        [0xfe, 0xff, rest @ ..] => (Encoding::Utf16Be, narrow(rest, u16::from_be_bytes)),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => (Encoding::Utf8, text.to_owned()),
            Err(_) => (Encoding::Bytes, bytes.iter().map(|b| char::from(*b)).collect()),
        },
    }
}

fn narrow(bytes: &[u8], from: fn([u8; 2]) -> u16) -> String {
    let wide: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| from(*pair)).collect();
    String::from_utf16_lossy(&wide)
}

fn wide(text: &str, bom: u16, to: fn(u16) -> [u8; 2]) -> Vec<u8> {
    std::iter::once(bom).chain(text.encode_utf16()).flat_map(to).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "; mine\r\n[SystemSettings]\r\nr.Fog=0 ; no fog\r\n\r\n[Other]\r\n+List=a\r\n+List=b\r\n";

    #[test]
    fn an_unchanged_file_comes_back_byte_for_byte() {
        let long = format!("\u{feff}{FILE}");
        let utf16: Vec<u8> = long.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let utf16be: Vec<u8> = long.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for bytes in [
            FILE.as_bytes().to_vec(),
            long.into_bytes(),
            utf16,
            utf16be,
            b"[A]\nx=1".to_vec(),
            b"[A]\nx=\xe4\xf6\n".to_vec(),
            b"\n\n".to_vec(),
            b"".to_vec(),
        ] {
            assert_eq!(Ini::parse(&bytes).to_bytes(), bytes, "{bytes:?}");
        }
    }

    const PACKAGE: &str = "; The very best package\n\n[Core.System]\nPaths=x\n\n[SystemSettings]\n; fast\nr.A=1\nr.B=2\n\n\
        [ConsoleVariables]\n; more\nr.C=3\n";

    #[test]
    fn takes_lines_out_and_puts_them_back_where_they_stood() {
        let before = Ini::parse(PACKAGE.as_bytes());
        let lines = |ini: &Ini, keys: &[&str]| -> Vec<usize> {
            ini.settings().iter().filter(|s| keys.contains(&s.key)).map(|s| s.line).collect()
        };
        let mut ini = before.clone();
        let gone = ini.take_out(&lines(&before, &["r.B", "r.C"]));
        let text = |ini: &Ini| String::from_utf8(ini.to_bytes()).unwrap();
        assert_eq!(
            text(&ini),
            "; The very best package\n\n[Core.System]\nPaths=x\n\n[SystemSettings]\n; fast\nr.A=1\n\n"
        );
        let clean = ini.clone();
        ini.put_back(&before, &gone);
        assert_eq!(text(&ini), PACKAGE);

        // Changed since: a new line, a changed one, a new section
        let mut later = clean;
        later.set("SystemSettings", "r.A", "9");
        later.set("SystemSettings", "r.New", "1");
        later.set("Mine", "x", "1");
        later.put_back(&before, &gone);
        let expected = "; The very best package\n\n[Core.System]\nPaths=x\n\n[SystemSettings]\n; fast\nr.A=9\nr.B=2\n\
            r.New=1\n\n[ConsoleVariables]\n; more\nr.C=3\n[Mine]\nx=1\n";
        assert_eq!(text(&later), expected);
    }

    #[test]
    fn nothing_is_left_of_a_package_that_goes_completely() {
        let before = Ini::parse(b"; The very best package\n[SystemSettings]\nr.A=1\n; bye\n");
        let mut ini = before.clone();
        let gone = ini.take_out(&[2]);
        assert_eq!((gone.as_slice(), ini.to_bytes().as_slice()), ([0, 1, 2, 3].as_slice(), b"".as_slice()));
        ini.put_back(&before, &gone);
        assert_eq!(ini, before);
        // Without a line to take out, nothing else goes either
        assert!(ini.take_out(&[]).is_empty() && ini == before);
    }

    #[test]
    fn finds_values_whatever_the_spelling() {
        let ini = Ini::parse(FILE.as_bytes());
        assert_eq!(ini.get("systemsettings", "R.FOG"), Some("0"));
        assert_eq!(ini.get("Other", "r.Fog"), None);
        assert_eq!(ini.entries("Other"), [("+List", "a"), ("+List", "b")]);
        assert_eq!(ini.sections(), ["SystemSettings", "Other"]);
    }

    #[test]
    fn the_last_line_counts() {
        let ini = Ini::parse(b"[A]\nx=1\nx=2\n[B]\nx=9\n[A]\nx=3\n");
        assert_eq!(ini.get("A", "x"), Some("3"));
    }

    #[test]
    fn a_semicolon_inside_a_value_is_no_comment() {
        let ini = Ini::parse(b"[A]\npath=C:/a;b/c\nnote=\"x ; y\" ; real\nempty= ; nothing\n");
        assert_eq!(ini.get("A", "path"), Some("C:/a;b/c"));
        assert_eq!(ini.get("A", "note"), Some("\"x ; y\""));
        assert_eq!(ini.get("A", "empty"), Some(""));
    }

    #[test]
    fn setting_and_taking_back_restores_the_file() {
        for start in [
            "",
            "\n",
            FILE,
            "[A]\nx=1",
            "[A]\nx=1\n\n\n",
            "[SystemSettings]\n",
            "[SystemSettings]",
            "[SystemSettings]\n\n[B]\ny=1\n",
        ] {
            let mut ini = Ini::parse(start.as_bytes());
            let ours = !ini.has_section("SystemSettings");
            let gap = ini.add_section("SystemSettings");
            assert_eq!(ini.set("SystemSettings", "r.New", "1"), None);
            assert_eq!(ini.set("SystemSettings", "r.Second", "2"), None);
            assert_eq!(ini.get("SystemSettings", "r.New"), Some("1"));
            // Taken back in the order they were added: the section must outlive the first one
            assert_eq!(ini.remove("SystemSettings", "r.New").as_deref(), Some("1"));
            assert!(!ini.drop_section("SystemSettings", gap));
            assert_eq!(ini.remove("SystemSettings", "r.Second").as_deref(), Some("2"));
            if ours {
                assert!(ini.drop_section("SystemSettings", gap));
            }
            assert_eq!(String::from_utf8(ini.to_bytes()).unwrap(), start);
        }
    }

    #[test]
    fn list_items_are_changed_one_by_one() {
        let start = "[Windows DeviceProfile]\n+CVars=r.Fog=1\nCVars=r.Other=2 ; note\n+Else=r.Fog=9\n";
        let mut ini = Ini::parse(start.as_bytes());
        let s = "Windows DeviceProfile";
        assert_eq!(ini.get_item(s, "CVars", "r.fog"), Some("1"));
        assert_eq!(ini.get_item(s, "CVars", "r.Other"), Some("2"));
        assert_eq!(ini.set_item(s, "CVars", "r.New", "3"), None);
        assert_eq!(ini.set_item(s, "CVars", "r.Fog", "0").as_deref(), Some("1"));
        assert_eq!(ini.set_item(s, "CVars", "r.Fog", "1").as_deref(), Some("0"));
        assert_eq!(ini.remove_item(s, "CVars", "r.New").as_deref(), Some("3"));
        assert_eq!(ini.remove_item(s, "CVars", "r.New"), None);
        assert_eq!(String::from_utf8(ini.to_bytes()).unwrap(), start);
    }

    #[test]
    fn a_section_with_a_comment_is_not_dropped() {
        let mut ini = Ini::parse(b"[A]\n; keep me\n");
        assert!(!ini.drop_section("A", false));
        assert!(!ini.drop_section("Missing", false));
    }

    #[test]
    fn changing_keeps_the_neighbours_and_returns_the_old_value() {
        let mut ini = Ini::parse(FILE.as_bytes());
        assert_eq!(ini.set("SystemSettings", "R.fog", "1").as_deref(), Some("0"));
        let text = String::from_utf8(ini.to_bytes()).unwrap();
        assert!(text.contains("\r\nr.Fog=1\r\n\r\n[Other]\r\n"), "{text}");
        ini.set("SystemSettings", "r.X", "5");
        assert!(String::from_utf8(ini.to_bytes()).unwrap().contains("r.Fog=1\r\nr.X=5\r\n\r\n[Other]"));
    }

    #[test]
    fn a_new_section_goes_to_the_end() {
        let mut ini = Ini::parse(b"[A]\nx=1");
        ini.set("B", "y", "2");
        assert_eq!(ini.to_bytes(), b"[A]\nx=1\n\n[B]\ny=2");
        let mut empty = Ini::default();
        empty.set("B", "y", "2");
        assert_eq!(empty.to_bytes(), b"[B]\r\ny=2\r\n");
    }
}
