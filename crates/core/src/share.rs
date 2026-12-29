//! A setup as a line of text that everybody can read before using it:
//! `FrameHunter 1 fog:high frame-limit:own:60 lighting:medium #3f2a`
//!
//! It holds names from the catalogue and nothing else, and nothing outside of the game: other people's drivers and
//! Windows settings are none of our business.

use crate::catalogue::{Catalogue, Choice};
use crate::{Error, Result, files};

const START: &str = "FrameHunter 1";
const MOST: usize = 200;

pub fn write(list: &Catalogue, choices: &[Choice]) -> String {
    let mut words: Vec<String> = choices
        .iter()
        .filter(|c| list.tweak(&c.tweak).is_some_and(|t| !t.outside))
        .map(|c| match c.value {
            Some(value) => format!("{}:{}:{value}", c.tweak, c.variant),
            None => format!("{}:{}", c.tweak, c.variant),
        })
        .collect();
    words.sort();
    let text = words.join(" ");
    format!("{START} {text} #{}", check(&text))
}

/// Everything this version of the catalogue knows. The second list: names it does not know.
pub fn read(list: &Catalogue, code: &str) -> Result<(Vec<Choice>, Vec<String>)> {
    let wrong = |reason: &str| Error::Invalid(format!("setup code: {reason}"));
    // Chat programs break lines and add blanks
    let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let at = code.find(START).ok_or_else(|| wrong("does not start as one"))?;
    let (text, sum) = code[at + START.len()..].split_once('#').ok_or_else(|| wrong("is cut off"))?;
    let text = text.trim();
    if sum.get(..4).is_none_or(|sum| !sum.eq_ignore_ascii_case(&check(text))) {
        return Err(wrong("is not complete"));
    }
    let (mut choices, mut unknown) = (Vec::new(), Vec::new());
    for word in text.split(' ').filter(|w| !w.is_empty()).take(MOST) {
        let mut parts = word.split(':');
        let (tweak, variant) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        let value = parts.next().and_then(|v| v.parse().ok());
        let choice = Choice { tweak: tweak.into(), variant: variant.into(), value };
        let inside = list.tweak(tweak).is_some_and(|t| !t.outside);
        let is_new = choices.iter().all(|c: &Choice| c.tweak != choice.tweak);
        if inside && is_new && list.switch(&choice).is_ok() {
            choices.push(choice);
        } else {
            unknown.push(word.chars().take(60).collect());
        }
    }
    Ok((choices, unknown))
}

fn check(text: &str) -> String {
    files::sha256(text.as_bytes())[..4].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(tweak: &str, variant: &str, value: Option<u32>) -> Choice {
        Choice { tweak: tweak.into(), variant: variant.into(), value }
    }

    #[test]
    fn a_code_brings_the_same_setup_back() {
        let list = Catalogue::built_in().unwrap();
        let mine = [
            choice("lighting", "medium", None),
            choice("fog", "high", None),
            choice("frame-limit", "own", Some(60)),
        ];
        let code = write(&list, &mine);
        assert!(code.starts_with("FrameHunter 1 fog:high frame-limit:own:60 lighting:medium #"), "{code}");
        let (read_back, unknown) =
            read(&list, &format!("Try this:\n{}\nhave fun", code.replace(' ', "\n  "))).unwrap();
        assert_eq!(read_back.len(), 3);
        assert!(mine.iter().all(|c| read_back.contains(c)) && unknown.is_empty());
    }

    #[test]
    fn nothing_outside_of_the_game_travels() {
        let list = Catalogue::built_in().unwrap();
        let code = write(&list, &[choice("nvidia-power", "on", None), choice("fog", "off", None)]);
        assert!(!code.contains("nvidia"));
        let text = "fog:off nvidia-power:on";
        let forged = format!("{START} {text} #{}", check(text));
        let (choices, unknown) = read(&list, &forged).unwrap();
        assert_eq!((choices.len(), unknown), (1, vec!["nvidia-power:on".to_owned()]));
    }

    #[test]
    fn a_damaged_code_is_refused_and_unknown_names_are_shown() {
        let list = Catalogue::built_in().unwrap();
        let code = write(&list, &[choice("fog", "off", None)]);
        for bad in ["", "hello", &code[..code.len() - 6], &code.replace("off", "high")] {
            assert!(read(&list, bad).is_err(), "{bad}");
        }
        let text = "fog:thick future:on frame-limit:own:99999 fog:high fog:off";
        let (choices, unknown) = read(&list, &format!("{START} {text} #{}", check(text))).unwrap();
        assert_eq!(choices, [choice("fog", "high", None)]);
        assert_eq!(unknown, ["fog:thick", "future:on", "frame-limit:own:99999", "fog:off"]);
    }
}
