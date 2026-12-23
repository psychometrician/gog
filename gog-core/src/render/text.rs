//! Text: escaping, and enough metrics to reserve space for it.
//!
//! SVG lays text out itself, so nothing here has to be exact — it only has to
//! be good enough to size a margin. Two bugs live in this file's history and
//! both are guarded by tests: user data was once interpolated raw (a category
//! called `R&D` produced SVG that no XML parser would accept), and width was
//! measured in *bytes*, which counted every Hangul syllable three times over.

// ---------------------------------------------------------------------------
// Text width estimation
//
// SVG text is rendered by the viewer, so we estimate width for layout only.
// A proportional sans-serif character is roughly 0.58 × font-size wide on
// average. Good enough for margin computation.
// ---------------------------------------------------------------------------

/// Escape a string for embedding in SVG/XML.
///
/// Escapes all five predefined XML entities, which makes the result safe in both
/// character data and double- or single-quoted attribute values. Category names
/// come straight from user data — `R&D` or `<10%` would otherwise produce a
/// document that no parser will accept.
///
/// XML 1.0 also forbids most control characters, and no entity can carry them:
/// `&#1;` is as ill-formed as the raw byte. A value read from a file can hold
/// one, so each is drawn as U+FFFD, the replacement character, where the reader
/// sees that something was there. Tab, line feed and carriage return are allowed.
pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => out.push('\u{fffd}'),
            _ => out.push(c),
        }
    }
    out
}

/// Approximate advance width of one character, in em units.
///
/// CJK, Hangul, and emoji are rendered fullwidth — roughly one em — while
/// proportional Latin averages about 0.58 em. Measuring in *bytes* (the previous
/// behavior) counted every Hangul syllable three times over and inflated the
/// margins accordingly.
pub(crate) fn char_width_em(c: char) -> f64 {
    let cp = c as u32;
    let fullwidth = matches!(cp,
        0x1100..=0x115F |   // Hangul Jamo
        0x2E80..=0x303E |   // CJK radicals, Kangxi, CJK symbols & punctuation
        0x3041..=0x33FF |   // Hiragana, Katakana, Bopomofo, Hangul compat jamo
        0x3400..=0x4DBF |   // CJK unified ideographs extension A
        0x4E00..=0x9FFF |   // CJK unified ideographs
        0xA000..=0xA4CF |   // Yi
        0xAC00..=0xD7A3 |   // Hangul syllables
        0xF900..=0xFAFF |   // CJK compatibility ideographs
        0xFE30..=0xFE6F |   // CJK compatibility forms
        0xFF00..=0xFF60 |   // Fullwidth forms
        0xFFE0..=0xFFE6 |
        0x1F300..=0x1F64F | // emoji
        0x1F900..=0x1F9FF |
        0x20000..=0x2FFFD | // CJK extension B and beyond
        0x30000..=0x3FFFD
    );
    if fullwidth { 1.0 } else { 0.58 }
}

/// Estimate rendered text width. SVG text is laid out by the viewer, so this
/// only has to be good enough to reserve margin space.
pub(crate) fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    text.chars().map(char_width_em).sum::<f64>() * font_size
}

/// How wide `text` is drawn, letter by letter, in pixels.
///
/// [`estimate_text_width`] gives every letter one generous width, which is right
/// for making room and wrong for saying that a word is cut: it puts "Illinois" a
/// quarter longer than any font draws it. These are the widths of Helvetica, which
/// the common screen fonts keep close to, in thousandths of the letters' size. A
/// letter outside the table counts as that estimate does.
pub(crate) fn drawn_text_width(text: &str, font_size: f64) -> f64 {
    /// From the space (32) to the tilde (126).
    const WIDTHS: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
        1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
        667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
        333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
        556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
    ];
    text.chars()
        .map(|c| match (c as usize).checked_sub(32).and_then(|i| WIDTHS.get(i)) {
            Some(&w) => f64::from(w) / 1000.0,
            None => char_width_em(c),
        })
        .sum::<f64>() * font_size
}

pub(crate) fn estimate_cap_height(font_size: f64) -> f64 {
    font_size * 0.72
}

/// The distance from one line's baseline to the next, for words set on more
/// than one line.
pub(crate) fn line_pitch(font_size: f64) -> f64 {
    font_size * 1.2
}

/// The lines a title, subtitle or caption is set on, so that none is wider than
/// `max` (ruled 2026-12-21). A line that fits is returned as written, so a plot
/// whose words fit draws exactly as before. One that does not is broken between
/// words, on as few lines as fit, and those lines are made as even as they can
/// be: "95% confidence / interval of the mean" rather than "95% confidence
/// interval of the / mean". A single word wider than `max` keeps a line of its
/// own and runs over, since cutting a word would change what it says.
pub(crate) fn wrap_words(text: &str, font_size: f64, max: f64) -> Vec<String> {
    if estimate_text_width(text, font_size) <= max {
        return vec![text.to_string()];
    }
    // A call written in the words, such as `density(places = 24)`, is kept
    // whole: the spaces inside its parentheses are not places to break, so a
    // line never ends at "density(places".
    let mut words: Vec<String> = Vec::new();
    let mut open = 0_i32;
    for w in text.split_whitespace() {
        match words.last_mut() {
            Some(last) if open > 0 => { last.push(' '); last.push_str(w); }
            _ => words.push(w.to_string()),
        }
        open += w.matches('(').count() as i32 - w.matches(')').count() as i32;
        open = open.max(0);
    }
    if words.len() < 2 {
        return vec![text.to_string()];
    }
    let space = estimate_text_width(" ", font_size);
    let widths: Vec<f64> = words.iter().map(|w| estimate_text_width(w, font_size)).collect();
    // Greedy: as many words on each line as fit in `limit`.
    let breaks = |limit: f64| -> Vec<usize> {
        let mut starts = vec![0];
        let mut run = widths[0];
        for i in 1..words.len() {
            if run + space + widths[i] > limit {
                starts.push(i);
                run = widths[i];
            } else {
                run += space + widths[i];
            }
        }
        starts
    };
    let lines = breaks(max).len();
    // The narrowest limit that still needs no more lines: the greedy count only
    // falls as the limit grows, so a bisection finds it.
    let (mut lo, mut hi) = (widths.iter().cloned().fold(0.0_f64, f64::max), max.max(0.0));
    if lo < hi {
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if breaks(mid).len() <= lines { hi = mid } else { lo = mid }
        }
    }
    let starts = breaks(hi.max(lo));
    let mut out = Vec::with_capacity(starts.len());
    for (k, &at) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(words.len());
        out.push(words[at..end].join(" "));
    }
    out
}

// ---------------------------------------------------------------------------
// Turned text
// ---------------------------------------------------------------------------

/// `style(angle = )`, in degrees counterclockwise, or `None` for an upright label.
/// Zero is upright and asks for no transform, so the sentence without the setting
/// and the one with `angle = 0` write the same bytes.
pub(crate) fn turn_of(st: &crate::ir::StyleSpec) -> Option<f64> {
    st.angle.filter(|a| a.is_finite() && a.rem_euclid(360.0) != 0.0)
}

/// Shared by the `text` mark and a layered flow's names, which are written by
/// the flow's own writer.
///
/// The SVG turn for one label about `(cx, cy)`, the point it names. SVG measures
/// a rotation clockwise, because its y runs down the page, so the sign flips.
pub(crate) fn turn_attr(turn: Option<f64>, cx: f64, cy: f64) -> String {
    match turn {
        Some(a) => format!(r#" transform="rotate({:.2} {cx:.2} {cy:.2})""#, -a),
        None => String::new(),
    }
}

#[cfg(test)]
mod wrap_tests {
    use super::*;

    #[test]
    fn words_that_fit_keep_one_line_as_written() {
        let t = "95%  confidence interval of the mean";
        assert_eq!(wrap_words(t, 11.0, 400.0), vec![t.to_string()]);
    }

    #[test]
    fn words_wider_than_the_room_wrap_into_even_lines() {
        let t = "95% confidence interval of the mean";
        let max = estimate_text_width(t, 11.0) * 0.7;
        let lines = wrap_words(t, 11.0, max);
        assert_eq!(lines, vec!["95% confidence".to_string(), "interval of the mean".to_string()]);
        assert!(lines.iter().all(|l| estimate_text_width(l, 11.0) <= max));
        // The words, in order, with nothing lost.
        assert_eq!(lines.join(" "), t);
    }

    #[test]
    fn a_call_in_the_words_is_not_broken_inside_its_parentheses() {
        let t = "density, and density(places = 24) as points";
        let lines = wrap_words(t, 16.0, estimate_text_width(t, 16.0) * 0.7);
        assert!(lines.iter().any(|l| l.contains("density(places = 24)")), "{lines:?}");
        assert_eq!(lines.join(" "), t);
    }

    #[test]
    fn a_word_wider_than_the_room_keeps_a_line_of_its_own() {
        let lines = wrap_words("a Llanfairpwllgwyngyll b", 11.0, 40.0);
        assert_eq!(lines, vec!["a", "Llanfairpwllgwyngyll", "b"]);
        assert_eq!(wrap_words("Llanfairpwllgwyngyll", 11.0, 40.0), vec!["Llanfairpwllgwyngyll"]);
    }
}
