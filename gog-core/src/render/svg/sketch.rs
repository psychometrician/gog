//! The hand-drawn look, `theme(sketch = true)`: every line and every
//! outline bends a little, and no word bends (ruled 2026-12-08).
//!
//! **One filter over the finished drawing, not a wobble in each mark's writer.**
//! A displacement filter moves the ink a mark already drew, so every mark in
//! every space bends the same way, and a mark added later bends without being
//! taught to (Law 2). No position changes: the rows, the brush and the cards read
//! the geometry the plot would have had, and the bend is at most a few pixels.
//!
//! The noise is fixed in the drawing's own units, not per element, so two things
//! that touch on the page (a bar and the axis it stands on, a tick and its axis
//! line) bend together and still touch.

use std::fmt::Write;

/// How far the filter moves ink: `feDisplacementMap`'s scale, in pixels. The
/// noise's values sit near the middle of its range, so a line strays by about a
/// fifth of this either way. 12 was chosen over 6 and 20 by drawing all three on
/// a line, a bar, a scatter, a faceted, a polar and a labeled plot.
const AMOUNT: f64 = 12.0;

/// The noise's frequency, per pixel: about one bend every 80 px along a line,
/// with a second, finer octave for the tremor of a hand.
const WAVE: f64 = 0.012;

/// The elements whose ink bends. Everything else on a line of its own (a word, a
/// definition, a closing tag) is copied unchanged.
const SHAPES: &[&str] = &["<line", "<polyline", "<polygon", "<path", "<circle", "<ellipse", "<rect"];

/// Definitions that open on one line and close on a later one. Their contents are
/// never drawn where they stand, so they are copied whole and never wrapped.
const DEFINITIONS: &[&str] = &["<clipPath", "<pattern", "<linearGradient", "<radialGradient",
                               "<defs", "<mask", "<marker", "<symbol", "<filter"];

/// The drawing, sketched: the filter defined once after the `<svg>` line, and
/// every run of ink that holds no word wrapped in one group that uses it.
///
/// It works on the renderer's own output, one element to a line, which is the
/// form `namespace_ids` relies on too; the filter's id is minted here and
/// namespaced there with the rest. A group that holds a word is opened and its
/// children are sorted the same way, so a legend's swatches bend and its names
/// do not. Wrapping a run of siblings keeps their order, so nothing is drawn over
/// anything it was not drawn over before, and one filter over a run draws what one
/// filter per element would, at a fraction of the browser's cost.
pub(super) fn sketch(svg: &str, width: f64, height: f64) -> String {
    let lines: Vec<&str> = svg.lines().collect();
    let Some((head, body)) = lines.split_first() else { return svg.to_string() };
    let mut out = String::with_capacity(svg.len() + 1024);
    out.push_str(head);
    out.push('\n');
    writeln!(out,
        r#"  <filter id="sketch" filterUnits="userSpaceOnUse" x="0" y="0" width="{width}" height="{height}" color-interpolation-filters="sRGB">"#
    ).unwrap();
    writeln!(out,
        r#"    <feTurbulence type="fractalNoise" baseFrequency="{WAVE}" numOctaves="2" seed="3" result="wobble"/>"#
    ).unwrap();
    writeln!(out,
        r#"    <feDisplacementMap in="SourceGraphic" in2="wobble" scale="{AMOUNT}" xChannelSelector="R" yChannelSelector="G"/>"#
    ).unwrap();
    out.push_str("  </filter>\n");
    siblings(body, &mut out);
    // `lines()` drops the final newline the renderer wrote after `</svg>`.
    if svg.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// What one item among siblings is.
enum Item {
    /// Ink with no word in it: a shape, or a group of shapes.
    Ink,
    /// A group that holds a word, to be opened and sorted.
    Words,
    /// Copied as it is: a word, a definition, anything else.
    Other,
}

fn tag_is(line: &str, tags: &[&str]) -> bool {
    let t = line.trim_start();
    tags.iter().any(|tag| t.strip_prefix(tag).is_some_and(|rest| rest.starts_with([' ', '>', '/'])))
}

fn opens_group(line: &str) -> usize {
    line.matches("<g ").count() + line.matches("<g>").count()
}

/// Where the element starting at `lines[i]` ends (inclusive), and what it is.
fn item(lines: &[&str], i: usize) -> (usize, Item) {
    let first = lines[i];
    if tag_is(first, &["<g"]) {
        let mut depth = 0isize;
        let mut j = i;
        loop {
            depth += opens_group(lines[j]) as isize - lines[j].matches("</g>").count() as isize;
            if depth <= 0 || j + 1 == lines.len() {
                break;
            }
            j += 1;
        }
        let words = lines[i..=j].iter().any(|l| l.contains("<text"));
        return (j, if words { Item::Words } else { Item::Ink });
    }
    if tag_is(first, DEFINITIONS) && !first.trim_end().ends_with("/>") {
        let name = first.trim_start()[1..].split([' ', '>']).next().unwrap_or("");
        let close = format!("</{name}>");
        if !first.contains(&close) {
            let j = (i + 1..lines.len()).find(|&j| lines[j].contains(&close)).unwrap_or(i);
            return (j, Item::Other);
        }
        return (i, Item::Other);
    }
    // The canvas is the whole picture's paper: bending it would bend its edges in
    // from the image's own, so it is the one shape that stays put.
    let canvas = first.trim_start().starts_with("<rect width=");
    if tag_is(first, SHAPES) && !canvas {
        return (i, Item::Ink);
    }
    (i, Item::Other)
}

/// Sort a run of sibling lines, writing them to `out`.
fn siblings(lines: &[&str], out: &mut String) {
    let mut i = 0;
    let mut run: Vec<&str> = Vec::new();
    let flush = |run: &mut Vec<&str>, out: &mut String| {
        if run.is_empty() {
            return;
        }
        let indent = &run[0][..run[0].len() - run[0].trim_start().len()];
        writeln!(out, r#"{indent}<g filter="url(#sketch)">"#).unwrap();
        for l in run.iter() {
            out.push_str(l);
            out.push('\n');
        }
        writeln!(out, "{indent}</g>").unwrap();
        run.clear();
    };
    while i < lines.len() {
        let (end, kind) = item(lines, i);
        match kind {
            Item::Ink => run.extend_from_slice(&lines[i..=end]),
            Item::Words => {
                flush(&mut run, out);
                out.push_str(lines[i]);
                out.push('\n');
                if end > i {
                    siblings(&lines[i + 1..end], out);
                    out.push_str(lines[end]);
                    out.push('\n');
                }
            }
            Item::Other => {
                flush(&mut run, out);
                for l in &lines[i..=end] {
                    out.push_str(l);
                    out.push('\n');
                }
            }
        }
        i = end + 1;
    }
    flush(&mut run, out);
}
