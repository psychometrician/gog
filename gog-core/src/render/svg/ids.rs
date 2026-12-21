//! The drawing's names: its accessible name, and the ids that keep many drawings
//! on one page apart.

use super::*;
use crate::ir::ConfidenceSpec;

/// A plot's **accessible name**, the words a screen reader says for the image: its
/// `title()`, or with none, what it draws and what its positions read, in the book's
/// read-aloud words ("Bars derived by count, x is continent"). A written
/// axis name stands for its column there, as it does under the axis.
///
/// Every plot was an anonymous image until 2026-09-24, in the book and in every
/// binding. It rides on an `aria-label` rather than a `<title>` element, because a
/// browser shows a `<title>` as a tooltip whenever the pointer rests on the plot, and
/// a name for a listener should change nothing a reader sees.
pub(super) fn accessible_name(spec: &PlotSpec) -> String {
    if let Some(title) = spec.title.as_deref().filter(|t| !t.trim().is_empty()) {
        return title.to_string();
    }
    let noun = |m: &Mark| match m {
        Mark::Point => "points", Mark::Line => "lines", Mark::Area => "areas",
        Mark::Bar => "bars", Mark::Step => "steps", Mark::Interval => "intervals",
        Mark::Box => "boxes", Mark::Ribbon => "ribbons", Mark::Text => "text",
        Mark::Path => "paths", Mark::Rule => "rules", Mark::Zone => "zones",
        Mark::Surface => "a surface", Mark::Edge => "edges",
    };
    // Each layer as the book reads it aloud: "bars derived by sum and stack". A
    // `box` carries its own summary and says only "boxes". The transforms are named
    // in the order they run, whatever order they were written in (a cut, then what
    // measures, then what rescales, then what moves), which is the order the book
    // asks a reader to write them in, and it keeps the name, like the picture, the
    // same for every spelling of one chain.
    // A cut in the chain makes `density` a rescaling, so it is read after `bin`.
    let runs = |t: &Transform, ts: &[Transform]| {
        let ctx = crate::transform::JobContext {
            cut: ts.contains(&Transform::Bin), ..crate::transform::JobContext::default()
        };
        let j = crate::transform::jobs(t, ctx);
        [j.extent, j.measure, j.scale, j.position].iter().position(|b| *b).unwrap_or(4)
    };
    let mut marks: Vec<String> = Vec::new();
    for layer in &spec.layers {
        // The floor is a place, not a derivation: said as where the marks lie.
        let mut ordered: Vec<&Transform> = layer.transforms.iter()
            .filter(|t| **t != Transform::Box && **t != Transform::Floor)
            .collect();
        ordered.sort_by_key(|t| runs(t, &layer.transforms));
        let derived: Vec<&str> = ordered.into_iter()
            .map(crate::legality::transform_name)
            .collect();
        let n = match derived.is_empty() {
            true => noun(&layer.mark).to_string(),
            false => format!("{} derived by {}", noun(&layer.mark), derived.join(" and ")),
        };
        let n = if layer.on_floor() { format!("{n} on the floor") } else { n };
        if !marks.contains(&n) {
            marks.push(n);
        }
    }
    let bound = |ch: Channel| -> Option<String> {
        spec.axis_def(&ch).map(|d| d.field.clone())
            .or_else(|| spec.channels.get(&ch).map(|d| d.field.clone()))
            .or_else(|| spec.layers.iter().find_map(|l| l.encodings.get(&ch).map(|d| d.field.clone())))
    };
    let mut parts = vec![marks.join(" and ")];
    for (c, ch, written) in [
        ("x", Channel::X, &spec.x_axis.label),
        ("y", Channel::Y, &spec.y_axis.label),
        ("z", Channel::Z, &spec.z_axis.label),
    ] {
        let name = written.clone().filter(|w| !w.trim().is_empty()).or_else(|| bound(ch));
        if let Some(n) = name {
            parts.push(format!("{c} is {n}"));
        }
    }
    // A legend for each column (ruled 2026-12-12), so the name says every column
    // `color` reads, in the order the plot first writes them: "color by country and
    // by population". **And every other channel that maps a column** (2026-12-18),
    // in the read-aloud words and order: `line + color(cause) + group(period)` and
    // `line + color(cause) + pattern(period)` draw different plots, and both were
    // named only "color by cause", so a listener could not tell them apart.
    // A `group` column that the same layer already splits by (`color`, `pattern`
    // or `shape` on that column, `legality::split_fields_of`) splits nothing more,
    // so it is not said: `pattern(k)` and `pattern(k) + group(k)` draw one picture
    // and carry one name.
    fn on<'a>(spec: &'a PlotSpec, l: &'a Layer, ch: Channel) -> Option<&'a str> {
        l.encodings.get(&ch).or_else(|| spec.channels.get(&ch)).map(|d| d.field.as_str())
    }
    let split_already = |field: &str| spec.layers.iter()
        .filter(|l| on(spec, l, Channel::Group) == Some(field))
        .all(|l| [Channel::Color, Channel::Pattern, Channel::Shape].into_iter()
            .any(|c| on(spec, l, c) == Some(field)));
    for (ch, said) in [
        (Channel::Color, "color by"), (Channel::Size, "size by"), (Channel::Shape, "shape by"),
        (Channel::Opacity, "opacity by"), (Channel::Pattern, "pattern by"),
        (Channel::Label, "label by"), (Channel::Group, "grouped by"), (Channel::Play, "played by"),
    ] {
        let mut columns: Vec<String> = Vec::new();
        let written = spec.channels.get(&ch).into_iter()
            .chain(spec.layers.iter().filter_map(|l| l.encodings.get(&ch)));
        for def in written {
            if ch == Channel::Group && split_already(&def.field) {
                continue
            }
            if !columns.contains(&def.field) {
                columns.push(def.field.clone());
            }
        }
        if !columns.is_empty() {
            parts.push(format!("{said} {}", columns.join(" and by ")));
        }
    }
    let text = parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ");
    let name = capitalized(&text).unwrap_or_else(|| String::from("A plot"));
    // What an interval measures, said after the rest (ruled 2026-12-21). A whisker
    // or a band looks the same whether it is a confidence interval, a standard
    // deviation or a standard error, so a listener is told which, as the caption
    // tells a reader. It is said even under `caption(FALSE)`, which takes the
    // words off the picture only.
    match interval_statement(spec) {
        Some(said) => format!("{name}. {said}"),
        None => name,
    }
}

fn capitalized(text: &str) -> Option<String> {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// **What each interval in the plot measures, in words** (ruled 2026-12-21):
/// "95% confidence interval of the mean", "Mean ± 1 standard error". A whisker
/// or a band draws the same shape for a confidence interval, a spread and a
/// standard error, and Law 5 asks that what the picture cannot show be said. So
/// a plot with no `caption()` carries these words as its caption, and its
/// accessible name ends with them.
///
/// Only the transforms whose shape is ambiguous say anything: `confidence`,
/// `deviation`, `standard_error`, `smooth_band`, `straight_band`, and `range`
/// between two percentiles. A bare `range` runs from the least to the greatest
/// value, which is what a whisker is read as with no caption, and `bounds`
/// reads two columns whose meaning only their author knows. `None` when no layer
/// says anything. Each statement is said once, in the order the layers are
/// written, joined by semicolons.
pub(crate) fn interval_statement(spec: &PlotSpec) -> Option<String> {
    let mut said: Vec<String> = Vec::new();
    for layer in &spec.layers {
        for t in &layer.transforms {
            let level = |c: Option<&ConfidenceSpec>| percent(c.and_then(|c| c.level).unwrap_or(0.95));
            let many = |k: f64, one: &str| {
                format!("mean ± {} {one}{}", plain(k), if k == 1.0 { "" } else { "s" })
            };
            let statement = match t {
                Transform::Confidence => Some(format!(
                    "{} confidence interval of the mean", level(layer.confidence.as_ref()))),
                Transform::SmoothBand => Some(format!(
                    "{} confidence band of the smooth curve", level(layer.smooth_band.as_ref()))),
                Transform::StraightBand => Some(format!(
                    "{} confidence band of the least-squares line", level(layer.straight_band.as_ref()))),
                Transform::Deviation => Some(many(
                    layer.deviation.as_ref().and_then(|d| d.multiplier).unwrap_or(1.0),
                    "standard deviation")),
                Transform::StandardError => Some(many(
                    layer.standard_error.as_ref().and_then(|d| d.multiplier).unwrap_or(1.0),
                    "standard error")),
                Transform::Range => {
                    let r = layer.range.as_ref();
                    let low = r.and_then(|r| r.low).unwrap_or(0.0);
                    let high = r.and_then(|r| r.high).unwrap_or(1.0);
                    let (lo, hi) = (ordinal(low * 100.0), ordinal(high * 100.0));
                    match (low > 0.0, high < 1.0) {
                        (true, true) => Some(format!("from the {lo} to the {hi} percentile")),
                        (true, false) => Some(format!("from the {lo} percentile to the maximum")),
                        (false, true) => Some(format!("from the minimum to the {hi} percentile")),
                        (false, false) => None,
                    }
                }
                _ => None,
            };
            if let Some(s) = statement {
                if !said.contains(&s) {
                    said.push(s);
                }
            }
        }
    }
    capitalized(&said.join("; "))
}

/// The caption the picture carries: the one written, nothing for an empty one
/// (`caption(FALSE)` arrives as `""`), and with none written the words of
/// [`interval_statement`].
pub(crate) fn caption_drawn(spec: &PlotSpec) -> Option<String> {
    match &spec.caption {
        Some(c) if c.trim().is_empty() => None,
        Some(c) => Some(c.clone()),
        None => interval_statement(spec),
    }
}

/// A number as a reader writes it: `0.95` as `95%`, `2` as `2`, `1.5` as `1.5`.
fn plain(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn percent(level: f64) -> String {
    format!("{}%", plain(level * 100.0))
}

/// `25` as `25th`, `1` as `1st`, `2.5` as `2.5th`.
fn ordinal(v: f64) -> String {
    let n = plain(v);
    let suffix = match n.parse::<u64>() {
        Ok(k) if (11..=13).contains(&(k % 100)) => "th",
        Ok(k) if k % 10 == 1 => "st",
        Ok(k) if k % 10 == 2 => "nd",
        Ok(k) if k % 10 == 3 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Give every id this render minted a prefix of its own.
///
/// **An id is resolved against the whole document, and a plot is not the whole
/// document.** Ids here are hashed from the *element's* content, on the
/// reasoning that two elements sharing an id are byte-identical and so cannot
/// mislead. That is true of a `clipPath` — a dangling `clip-path` simply does
/// not clip — and it is false of a `<pattern>`, whose dangling
/// `fill="url(#…)"` falls back to **no fill** and empties the shape.
///
/// A notebook is where this bites: every plot is one document, so two plots
/// using the same texture in the same color are handed the same id and the
/// second borrows the first's definition. It draws correctly until a host
/// detaches the owning cell — JupyterLab's default windowing does exactly that
/// to anything scrolled out of view — and then a correct plot renders as
/// nothing. Latent since patterns were built; it could not show in a suite that
/// writes one picture per file.
///
/// **The prefix is hashed from the finished picture**, so it is deterministic
/// (four bindings must agree byte for byte) and two renders share a prefix only
/// when the whole SVG is identical — in which case either copy serves, and
/// whichever survives in the document is the right one.
/// The SVG without its accessible name, which reads the plot aloud and draws
/// nothing: `namespace_ids` hashes ink, so the name stays out of the hash, and
/// naming a plot moves no id and no byte of what it draws. The name's value is
/// escaped, so its closing quote is the first one after it.
pub(super) fn without_accessible_name(svg: &str) -> String {
    const NAME: &str = r#" role="img" aria-label=""#;
    let Some(at) = svg.find(NAME) else { return svg.to_string() };
    let rest = &svg[at + NAME.len()..];
    match rest.find('"') {
        Some(end) => format!("{}{}", &svg[..at], &rest[end + 1..]),
        None => svg.to_string(),
    }
}

pub(super) fn namespace_ids(svg: &str) -> String {
    // Nothing to rename, and the common case: no defs, no references.
    if !svg.contains("id=\"") {
        return svg.to_string();
    }
    // **Hashed from the ink, not from the file.** Anything that draws nothing
    // must not move the prefix, because moving it moves every id and so every
    // byte — and two invariants in this module say exactly that. A brush nobody
    // has dragged adds panel metadata and not one mark
    // (`a_resting_brush_draws_exactly_the_same_ink`), and two moments of one
    // played plot differ only in which is shown
    // (`two_stills_of_one_plot_differ_only_in_which_moment_shows`). Both would
    // fail if the attribute they turn on reached this hash.
    //
    // So this list *is* the definition of "draws nothing", and an attribute of
    // that kind added later belongs in it. A flow's slot outlines, written beside
    // its slots for the page's click, are the second such line.
    let ink = without_accessible_name(svg)
        .replace(r#" display="inline""#, "")
        .replace(r#" display="none""#, "");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for line in ink.lines().filter(|l| !l.contains("data-gog-panel") && !l.contains("data-gog-slot")) {
        for b in line.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h = (h ^ 0x0a).wrapping_mul(0x0100_0000_01b3);
    }
    let prefix = format!("g{h:016x}-");
    // Only two forms reach the output, and a test pins that: `id="…"` where a
    // definition is minted, and `url(#…)` where one is used.
    svg.replace("id=\"", &format!("id=\"{prefix}"))
        .replace("url(#", &format!("url(#{prefix}"))
}

/// Every id the drawing minted, and every reference to one, with `salt` in front.
///
/// `namespace_ids` makes a drawing's ids its own among *different* drawings; this
/// makes them its own among copies of one drawing, which content alone cannot do.
/// The two forms it rewrites are the two `namespace_ids` writes, so a salted
/// drawing resolves every reference exactly as the unsalted one did. The salt is
/// reduced to letters, digits, `-` and `_`, the characters an id and a URL
/// fragment both take unescaped; one left with none of them salts nothing.
pub(crate) fn salt_ids(svg: &str, salt: &str) -> String {
    let salt: String = salt
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if salt.is_empty() || !svg.contains("id=\"") {
        return svg.to_string();
    }
    svg.replace("id=\"", &format!("id=\"{salt}-"))
        .replace("url(#", &format!("url(#{salt}-"))
}

/// A clip id derived from the rectangle it clips.
///
/// The book inlines many SVGs into one HTML page, where ids are global and the
/// first definition wins — the lesson the gradient legend's id taught. Deriving
/// the id from the geometry means two clips share an id only when they clip the
/// same rectangle, which is the one collision that cannot mislead. (The old
/// fixed `plot-clip` id had exactly that latent defect; faceting, whose panel
/// rectangles genuinely differ from plot to plot, is what made it real.)
pub(super) fn clip_id(l: &Layout) -> String {
    format!(
        "clip-{}-{}-{}-{}",
        (l.x0 * 10.0).round() as i64,
        (l.y0 * 10.0).round() as i64,
        (l.x1 * 10.0).round() as i64,
        (l.y1 * 10.0).round() as i64,
    )
}
