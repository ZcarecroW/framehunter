//! The graphics menu's text in `GameUserSettings.ini`: `(("Fog", "Low"),("Textures", "High"))`.
//!
//! Only the touched pair changes, so that taking a change back gives the same text again.

use std::ops::Range;

struct Pair {
    whole: Range<usize>,
    name: Range<usize>,
    level: Range<usize>,
}

pub fn get<'a>(text: &'a str, option: &str) -> Option<&'a str> {
    let pairs = scan(text)?;
    pairs.iter().find(|p| text[p.name.clone()].eq_ignore_ascii_case(option)).map(|p| &text[p.level.clone()])
}

/// `None` when the text is not such a list: it is then left alone.
pub fn set(text: &str, option: &str, level: Option<&str>) -> Option<String> {
    let text = if text.trim().is_empty() { "()" } else { text };
    let pairs = scan(text)?;
    let found = pairs.iter().position(|p| text[p.name.clone()].eq_ignore_ascii_case(option));
    Some(match (found, level) {
        (Some(i), Some(level)) => replace(text, pairs[i].level.clone(), level),
        (Some(i), None) => {
            // With the comma that separated it
            let whole = &pairs[i].whole;
            let range = if i > 0 {
                pairs[i - 1].whole.end..whole.end
            } else {
                whole.start..pairs.get(1).map_or(whole.end, |next| next.whole.start)
            };
            replace(text, range, "")
        }
        (None, Some(level)) => {
            let pair = format!("(\"{option}\", \"{level}\")");
            match pairs.last() {
                Some(last) => replace(text, last.whole.end..last.whole.end, &format!(",{pair}")),
                None => {
                    let start = text.find('(')? + 1;
                    replace(text, start..start, &pair)
                }
            }
        }
        (None, None) => text.to_owned(),
    })
}

pub fn is_empty(text: &str) -> bool {
    scan(text).is_some_and(|pairs| pairs.is_empty())
}

fn replace(text: &str, range: Range<usize>, with: &str) -> String {
    format!("{}{with}{}", &text[..range.start], &text[range.end..])
}

fn scan(text: &str) -> Option<Vec<Pair>> {
    let mut at = skip(text, 0);
    at = expect(text, at, b'(')?;
    let mut pairs = Vec::new();
    loop {
        at = skip(text, at);
        match text.as_bytes().get(at)? {
            b')' => return (skip(text, at + 1) == text.len()).then_some(pairs),
            b',' if !pairs.is_empty() => at += 1,
            b'(' => {
                let start = at;
                let name = word(text, skip(text, at + 1))?;
                at = expect(text, skip(text, name.1), b',')?;
                let level = word(text, skip(text, at))?;
                at = expect(text, skip(text, level.1), b')')?;
                pairs.push(Pair { whole: start..at, name: name.0, level: level.0 });
            }
            _ => return None,
        }
    }
}

fn skip(text: &str, mut at: usize) -> usize {
    while text.as_bytes().get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    at
}

fn expect(text: &str, at: usize, byte: u8) -> Option<usize> {
    (text.as_bytes().get(at) == Some(&byte)).then_some(at + 1)
}

/// The word without its quotes, and the place behind it.
fn word(text: &str, at: usize) -> Option<(Range<usize>, usize)> {
    let quoted = text.as_bytes().get(at) == Some(&b'"');
    let start = if quoted { at + 1 } else { at };
    let length = text[start..].bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
    let end = start + length;
    if length == 0 || quoted && text.as_bytes().get(end) != Some(&b'"') {
        return None;
    }
    Some((start..end, if quoted { end + 1 } else { end }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"(("Fog", "Low"),("Textures", "High"),("Lumen", "Medium"))"#;

    #[test]
    fn changes_one_pair_and_nothing_else() {
        assert_eq!(get(LIST, "textures"), Some("High"));
        assert_eq!(get(LIST, "Shadows"), None);
        assert_eq!(set(LIST, "Textures", Some("Low")).unwrap(), LIST.replace("High", "Low"));
    }

    #[test]
    fn taking_back_gives_the_same_text() {
        for list in [LIST, "()", r#"(("A", "B"))"#, "((A,B), (C,D))", r#" ( ("A" , "B") ) "#] {
            let added = set(list, "New", Some("Low")).unwrap();
            assert_eq!(get(&added, "New"), Some("Low"), "{added}");
            assert_eq!(set(&added, "New", None).unwrap(), list);
        }
        assert_eq!(set(LIST, "Fog", None).unwrap(), r#"(("Textures", "High"),("Lumen", "Medium"))"#);
        assert_eq!(set(LIST, "Lumen", None).unwrap(), r#"(("Fog", "Low"),("Textures", "High"))"#);
        assert!(is_empty(&set(r#"(("A", "B"))"#, "A", None).unwrap()));
        assert_eq!(set("", "Fog", Some("Low")).unwrap(), r#"(("Fog", "Low"))"#);
    }

    #[test]
    fn leaves_alone_what_it_does_not_understand() {
        for odd in ["Low", "((\"A\", \"B\")", "((A))", "((\"A, B))", "(,)", "(()) x", "((ä,B))"] {
            assert_eq!(set(odd, "Fog", Some("Low")), None, "{odd}");
        }
    }
}
