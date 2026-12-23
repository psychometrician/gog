//! Words written by hand, for `theme(sketch = true)`.
//!
//! **A word is drawn as the outlines of its letters, not named as a typeface**
//! (ruled 2026-12-22). A font a page names is there only if the reader's machine
//! has it, so a plot would look handwritten on one screen and not on the next, and
//! neither the PNG nor the PDF of it would. An outline is the same everywhere and
//! asks for nothing to be installed.

use super::lettering_table::{ACCENTED, LETTERS, MARKS};

/// The size the outlines are drawn at: a letter `s` pixels tall is scaled by
/// `s / EM`.
pub(super) const EM: f64 = 1024.0;

/// How far an accent stands from its letter.
const AIR: i32 = 40;

pub(super) struct Letter {
    pub(super) is: char,
    /// How far on the next letter starts.
    pub(super) wide: i32,
    /// The middle and the top of the ink, where an accent goes.
    pub(super) mid: i32,
    pub(super) top: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) rest: &'static str,
}

pub(super) struct Mark {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) rest: &'static str,
}

fn letter(c: char) -> Option<&'static Letter> {
    LETTERS.binary_search_by(|l| l.is.cmp(&c)).ok().map(|i| &LETTERS[i])
}

/// `text` as one path in units of [`EM`], from the start of its baseline, and how
/// wide it is. `None` where a letter is not in the hand's alphabet: the whole text
/// then stays in the reader's own font, since a word half in each reads as two.
pub(super) fn write(text: &str) -> Option<(f64, String)> {
    let mut path = String::new();
    let mut at = 0;
    let mut put = |x: i32, y: i32, rest: &str| {
        if !rest.is_empty() {
            path.push_str(&format!("M{x} {y}{rest}"));
        }
    };
    for c in text.chars() {
        // A narrow or an unbreakable space is a space.
        let c = if matches!(c, '\u{a0}' | '\u{2009}' | '\u{202f}') { ' ' } else { c };
        let accented = ACCENTED.iter().find(|a| a.0 == c);
        let l = letter(accented.map_or(c, |a| a.1))?;
        put(at + l.x, l.y, l.rest);
        if let Some(mark) = accented.map(|a| &MARKS[a.2]) {
            // An accent whose ink starts below its own foot hangs from the baseline.
            let foot = if mark.y > 0 { 0 } else { -(l.top + AIR) };
            put(at + l.mid + mark.x, foot + mark.y, mark.rest);
        }
        at += l.wide;
    }
    Some((f64::from(at), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alphabet_is_in_order_and_whole() {
        assert!(LETTERS.windows(2).all(|w| w[0].is < w[1].is), "searched by halves");
        for c in ' '..='~' {
            assert!(letter(c).is_some(), "{c:?} is missing");
        }
        for (c, plain, mark) in ACCENTED {
            assert!(letter(*plain).is_some() && *mark < MARKS.len(), "{c}");
        }
        // The signs the engine itself writes: a minus, a degree, a key's ends, a power.
        for c in "−°≥≤×10⁴…·–".chars() {
            assert!(write(&c.to_string()).is_some(), "{c}");
        }
        // Money, units, and the Latin letters no accent makes: one of them missing
        // would leave a whole title in the system font.
        for c in "€£¥¢©¿¡ıÐðÞþ«»µμ≈≠șȚ".chars() {
            assert!(write(&c.to_string()).is_some(), "{c}");
        }
    }

    #[test]
    fn a_word_is_as_wide_as_its_letters_and_an_accent_takes_no_room() {
        let wide = |s: &str| write(s).expect(s).0;
        assert_eq!(wide("Asia"), wide("As") + wide("ia"));
        assert_eq!(wide("Côte d’Ivoire"), wide("Cote d’Ivoire"));
        assert!(write("Côte").unwrap().1.len() > write("Cote").unwrap().1.len(), "the accent is drawn");
        assert!(write("서울").is_none() && write("서울 2007").is_none(), "one text, one hand");
    }
}
