//! The marks — one drawing routine per mark, each a `pub(crate)` method on
//! `SvgRenderer` in its own file, dispatched by `SvgRenderer::render`. The
//! toolkit shared across marks (bar thickness, the `dodge` offset) lives here.
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, Transform};
use crate::render::polar::Polar;
use crate::render::svg::unit_norm;
use crate::render::{Layout, Whole};

mod area;
mod bar;
mod boxplot;
mod interval;
mod line;
mod path;
mod point;
pub(crate) use point::SwarmTally;
mod ribbon;
mod rule;
mod step;
mod surface;
mod text;
pub(crate) use text::{label_pad, Crowding, Edge, LabelInk, LabelReach};
#[cfg(test)]
pub(crate) use text::label_air;
// Not a mark — the slot reading of `density`, drawn by `area` and `ribbon` alike
// (spec §5). It sits here because it *is* a drawing routine, and beside the two
// marks whose geometry it is rather than inside either, since neither owns it.
pub(crate) mod violin;
mod edge;
mod flow;
pub(crate) use flow::shared_names_past;
pub(crate) use flow::link_flow_ground;
mod zone;

/// The color `style(color = )` sets, escaped, when no mapping owns the channel.
///
/// A mapping owns `color` whether the sentence wrote it (`color(continent)`) or the
/// reading filled it by itself (a heatmap's count, a contour's level), and legality
/// refuses a layer that also sets it (spec §8, the column rules' third). Drawn
/// anyway under `GOG_STRICT=0`, every mark keeps the mapping and drops the setting,
/// so the picture is the one its legend decodes. Each writer read the setting on its
/// own before this, and nine of them let it paint over a mapping whose key still
/// stood beside the plot.
pub(crate) fn set_color(layer: &Layer) -> Option<String> {
    let mapped = layer.encodings.contains_key(&Channel::Color)
        || crate::legality::color_measure(layer).is_some();
    if mapped {
        return None;
    }
    layer.style.color.as_deref().map(crate::render::text::esc)
}

/// The width and the opacity of each stroke a mark draws one per row: `edge`,
/// `interval` and `rule` (spec §6, decided 2026-11-12).
///
/// One row is one whole stroke on these three, so a width and an opacity have a
/// single answer per row, as a color has: the mapped column through its channel's
/// scale, else the layer's setting, else the mark's own default. The three marks
/// used to read the setting each on its own, which is why this lives here rather
/// than in any of them. A mapped width is rounded to a hundredth of a pixel; a set
/// width is written exactly as given, so a set width draws the bytes it drew before.
pub(crate) struct StrokeRows<'a> {
    widths: Option<&'a [f64]>,
    opacities: Option<&'a [f64]>,
    width_scale: crate::scale::ChannelScale,
    opacity_scale: crate::scale::ChannelScale,
    width: f64,
    opacity: f64,
}

impl<'a> StrokeRows<'a> {
    /// `width` and `opacity` are the mark's defaults, used when the layer neither
    /// maps nor sets the channel.
    pub(crate) fn resolve(
        layer: &Layer, df: &'a DataFrame, whole: &Whole<'_>, width: f64, opacity: f64,
    ) -> Self {
        let mapped = |ch: &Channel| layer.encodings.get(ch)
            .and_then(|def| df.measured_col(&def.field))
            .map(Vec::as_slice);
        StrokeRows {
            widths: mapped(&Channel::Size),
            opacities: mapped(&Channel::Opacity),
            width_scale: whole.channel_scale(layer, &Channel::Size),
            opacity_scale: whole.channel_scale(layer, &Channel::Opacity),
            width: layer.style.size.unwrap_or(width),
            opacity: layer.style.opacity.unwrap_or(opacity),
        }
    }

    /// This row's stroke width, in pixels.
    pub(crate) fn width(&self, row: usize) -> f64 {
        self.segment_width(row, row)
    }

    /// This row's stroke opacity.
    pub(crate) fn opacity(&self, row: usize) -> f64 {
        self.segment_opacity(row, row)
    }

    /// Whether `size` maps a column here, so the width can change from row to row.
    pub(crate) fn maps_width(&self) -> bool {
        self.widths.is_some()
    }

    /// Whether `opacity` maps a column here.
    pub(crate) fn maps_opacity(&self) -> bool {
        self.opacities.is_some()
    }

    /// The opacity the layer sets, or the mark's default: what every stroke
    /// takes when `opacity` maps nothing.
    pub(crate) fn set_opacity(&self) -> f64 {
        self.opacity
    }

    /// The width of the segment joining two rows of a stroke drawn through many
    /// (`line`, `step`, `path`): the width halfway between the two, the rule a
    /// measured color follows along the same segment ([`StrokeRamp::segment`]), so in
    /// classes it is one of the widths the legend shows ([`ChannelScale::between`]).
    /// A row joined to itself is that row's own width, which is all a stroke drawn
    /// one per row ever asks for.
    pub(crate) fn segment_width(&self, i: usize, j: usize) -> f64 {
        match self.widths {
            Some(vals) => {
                let v = |k: usize| vals.get(k).copied().unwrap_or(f64::NAN);
                let w = crate::render::encode::width_at(self.width_scale.between(v(i), v(j)));
                (w * 100.0).round() / 100.0
            }
            None => self.width,
        }
    }

    /// The opacity of the segment joining two rows, read as [`Self::segment_width`] is.
    pub(crate) fn segment_opacity(&self, i: usize, j: usize) -> f64 {
        match self.opacities {
            Some(vals) => {
                let v = |k: usize| vals.get(k).copied().unwrap_or(f64::NAN);
                crate::render::encode::opacity_at(self.opacity_scale.between(v(i), v(j)))
            }
            None => self.opacity,
        }
    }
}

/// What one segment of a stroke is painted with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ink {
    pub(crate) color: String,
    pub(crate) width: f64,
    pub(crate) opacity: f64,
}

/// How a stroke drawn through many rows (`line`, `step`, `path`) is written
/// (spec §6, decided 2026-11-13).
///
/// A stroke whose width and opacity do not change along it is one element, or
/// one per run of a measured color, exactly as before: those figures keep their
/// bytes. A mapped width or opacity draws **filled tiles** (`render::stroke`),
/// since separate stroked elements overlap where they meet. And a measured
/// color under a set opacity below 1 is drawn at full opacity inside one group
/// that fades the whole series, so the runs' overlapping caps are painted once,
/// as a single polyline's are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StrokeMode {
    /// Today's elements, unchanged.
    Plain,
    /// Today's ramped runs at full opacity, in a `<g opacity>` per series.
    Faded(f64),
    /// Tiles. `seam` is how far a tile reaches past a cut where two runs meet
    /// (only under full opacity), and `group` is a set opacity carried by a
    /// `<g opacity>` per series when the tiles themselves are drawn opaque.
    Tiled { seam: f64, group: Option<f64> },
}

/// Choose how a stroke is written. `cube` is a route in `space()`, whose
/// segments are separate elements sorted by depth, so no group can fade a
/// whole series there.
pub(crate) fn stroke_mode(rows: &StrokeRows<'_>, ramped: bool, cube: bool) -> StrokeMode {
    let o = rows.set_opacity();
    if rows.maps_opacity() {
        return StrokeMode::Tiled { seam: 0.0, group: None };
    }
    if rows.maps_width() {
        return if cube {
            StrokeMode::Tiled { seam: if o < 1.0 { 0.0 } else { 0.5 }, group: None }
        } else {
            StrokeMode::Tiled { seam: 0.5, group: (o < 1.0).then_some(o) }
        };
    }
    if cube && o < 1.0 {
        return StrokeMode::Tiled { seam: 0.0, group: None };
    }
    if ramped && o < 1.0 {
        return StrokeMode::Faded(o);
    }
    StrokeMode::Plain
}

/// The run each segment belongs to: consecutive segments of one ink share a run.
fn ink_runs(inks: &[Ink]) -> Vec<usize> {
    let mut id = Vec::with_capacity(inks.len());
    for k in 0..inks.len() {
        let next = match k { 0 => 0, _ => id[k - 1] + usize::from(inks[k] != inks[k - 1]) };
        id.push(next);
    }
    id
}

/// A stroke through `pts` drawn as filled tiles, one `<path>` per run of one ink.
///
/// `ink_of(k)` is segment `k`'s ink, from `pts[k]` to `pts[k + 1]`. A dash
/// (`dash`, the attribute `pattern_dasharray` writes) is cut along the route,
/// starting `run` pixels into its pattern, and the phase at the end is returned
/// for a route drawn in pieces to carry on from.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_tiled_runs(
    svg: &mut String, pts: &[(f64, f64)], ink_of: &dyn Fn(usize) -> Ink,
    look: crate::render::stroke::Look, seam: f64, dash: &str, run: f64,
) -> f64 {
    use crate::render::stroke;
    let n = pts.len();
    if n < 2 {
        return run;
    }
    let inks: Vec<Ink> = (0..n - 1).map(ink_of).collect();
    let id = ink_runs(&inks);
    let mut d_of: Vec<String> = vec![String::new(); id.last().map_or(0, |l| l + 1)];
    let mut put = |r: usize, d: &str| {
        if d.is_empty() { return; }
        if !d_of[r].is_empty() { d_of[r].push(' '); }
        d_of[r].push_str(d);
    };
    let lengths = crate::render::pattern::dash_lengths(dash);
    let end = if lengths.is_empty() {
        let t = stroke::tiles(pts, &|k| inks[k].width / 2.0,
            &|k| if k + 1 < inks.len() && id[k] != id[k + 1] { seam } else { 0.0 }, look);
        for (k, d) in t.iter().enumerate() { put(id[k], d); }
        run + pts.windows(2).map(|w| seg_len(w[0], w[1])).sum::<f64>()
    } else {
        let (ds, end) = stroke::dashes(pts, &lengths, run);
        for dash in &ds {
            let t = stroke::tiles(&dash.pts, &|j| inks[dash.seg[j]].width / 2.0,
                &|j| if j + 1 < dash.seg.len() && id[dash.seg[j]] != id[dash.seg[j + 1]] { seam } else { 0.0 },
                look);
            for (j, d) in t.iter().enumerate() { put(id[dash.seg[j]], d); }
        }
        end
    };
    for (r, d) in d_of.iter().enumerate() {
        if d.is_empty() { continue; }
        let Some(k) = id.iter().position(|&x| x == r) else { continue };
        let ink = &inks[k];
        let _ = writeln!(svg, r#"    <path d="{d}" fill="{}" fill-opacity="{:.3}" stroke="none"/>"#,
            ink.color, ink.opacity);
    }
    end
}

/// A route in the cube drawn as filled tiles, each segment its own piece at its
/// mean depth, for the depth sort to interleave with every other route's.
/// `pts` carry each vertex's depth; the dash phase runs from 0 along the route.
pub(crate) fn tiled_pieces(
    pts: &[(f64, f64, f64)], ink_of: &dyn Fn(usize) -> Ink,
    look: crate::render::stroke::Look, seam: f64, dash: &str,
) -> Vec<(f64, String)> {
    use crate::render::stroke;
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let flat: Vec<(f64, f64)> = pts.iter().map(|p| (p.0, p.1)).collect();
    let inks: Vec<Ink> = (0..n - 1).map(ink_of).collect();
    let mut d_of: Vec<String> = vec![String::new(); n - 1];
    let mut put = |k: usize, d: &str| {
        if d.is_empty() { return; }
        if !d_of[k].is_empty() { d_of[k].push(' '); }
        d_of[k].push_str(d);
    };
    let lengths = crate::render::pattern::dash_lengths(dash);
    if lengths.is_empty() {
        let t = stroke::tiles(&flat, &|k| inks[k].width / 2.0, &|k| if k + 2 < n { seam } else { 0.0 }, look);
        for (k, d) in t.iter().enumerate() { put(k, d); }
    } else {
        let (ds, _) = stroke::dashes(&flat, &lengths, 0.0);
        for dash in &ds {
            let t = stroke::tiles(&dash.pts, &|j| inks[dash.seg[j]].width / 2.0,
                &|j| if j + 1 < dash.seg.len() { seam } else { 0.0 }, look);
            for (j, d) in t.iter().enumerate() { put(dash.seg[j], d); }
        }
    }
    d_of.into_iter().enumerate().filter(|(_, d)| !d.is_empty()).map(|(k, d)| {
        let ink = &inks[k];
        ((pts[k].2 + pts[k + 1].2) / 2.0, format!(
            "    <path d=\"{d}\" fill=\"{}\" fill-opacity=\"{:.3}\" stroke=\"none\"/>\n",
            ink.color, ink.opacity))
    }).collect()
}

/// `style(border_color =, border_size =)` as an SVG stroke — the frame round each
/// region a fill mark paints.
///
/// `zone` joined the **closed-glyph fills** on 2026-07-27 (spec §4, the settable
/// rule), reversing a ruling the treemap entry had recorded as settled. What forced
/// it was the mosaic: `partition` is `zone`-only, so unlike the packing there was no
/// `bar` to fall back on, and a mosaic whose cells have no edges is one blob
/// wherever two neighbors share a color.
///
/// One function so every writer — rectangle, sector, hexagon, the filled
/// contour's band, and the flow's slots — cannot disagree about what a border is
/// (Law 2). It moved down here from `zone.rs` when the flow family became its
/// second reader, on the rule that a helper two modules need moves down rather
/// than being poked out of one of them. Either half works alone, on `bar`'s
/// precedent: a color with no width takes a hairline, a width with no color takes
/// the panel background, which is the white gutter a mosaic is read by.
/// `border_size = 0` is how a caller says *no* edge.
pub(crate) fn border_edge(st: &crate::ir::StyleSpec) -> String {
    match (st.border_color.as_deref(), st.border_size) {
        // Compared rather than matched: a float literal in a pattern draws a
        // warning from Rust 1.75, the oldest compiler the engine builds with.
        (c, w) if (c.is_none() && w.is_none()) || w == Some(0.0) => r#"stroke="none""#.to_string(),
        (c, w) => format!(
            r#"stroke="{}" stroke-width="{:.2}""#,
            c.map(crate::render::text::esc).unwrap_or_else(|| crate::render::svg::PANEL_BG.to_string()),
            w.unwrap_or(1.0),
        ),
    }
}

/// The rows of one drawn series, and the value that colors it.
pub(crate) struct Series {
    pub(crate) rows: Vec<usize>,
    /// What the palette is keyed by: the `color` column's value in this series.
    /// Empty when nothing encodes color, in which case the caller picks its own.
    pub(crate) color_key: String,
}

/// **Which split each row of a contour reading belongs to**, as an index in
/// first-appearance order: every text column on `color`, `group` or `pattern`
/// together, the key the estimate was run under once per group. Empty when nothing
/// splits, so a single estimate reads as one group. A split restarts the ring
/// numbering, so this is what keeps two groups' rings apart in the band and terrace
/// writers (ruled 2026-12-11).
pub(super) fn split_index(layer: &Layer, df: &DataFrame) -> Vec<usize> {
    let cols: Vec<&Vec<String>> = [Channel::Color, Channel::Group, Channel::Pattern].iter()
        .filter_map(|ch| layer.encodings.get(ch))
        .filter_map(|c| df.str_col(&c.field))
        .collect();
    if cols.is_empty() {
        return Vec::new();
    }
    let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
    let mut seen: HashMap<String, usize> = HashMap::new();
    (0..n).map(|i| {
        let key = cols.iter().map(|c| c[i].as_str()).collect::<Vec<_>>().join("\u{1}");
        let next = seen.len();
        *seen.entry(key).or_insert(next)
    }).collect()
}

/// Which rows form each series, when a mark is split into several.
///
/// **Every channel that splits, splits.** `color` splits and encodes what it
/// split by; `group` splits and encodes nothing; `pattern` splits and encodes a
/// texture. Bind two of them and both statements are true at once, so the mark is
/// drawn once per *combination* — one polyline per ring, colored by continent.
///
/// This function exists because that was not what happened. Each of the five
/// series marks picked a **single** field to split by, in the order
/// `color`, then `group`, then `pattern`, so binding `color` beside `group`
/// silently discarded the `group` — the accept-and-drop §12 forbids, and one that
/// draws a plausible picture rather than an empty one. A world map grouped by
/// coastline and colored by continent came out as seven scribbles, each one every
/// ring of a continent joined end to end.
///
/// Written once here rather than five times for the reason [`place`] is one
/// function: five marks resolving "which rows are one series" separately is five
/// chances to disagree, and a Law-2 gap is exactly what a per-mark copy produces.
///
/// `None` means nothing splits and the caller draws every row as one series.
pub(crate) fn split_series(
    df: &DataFrame,
    n: usize,
    color_field: Option<&str>,
    group_field: Option<&str>,
    pattern_field: Option<&str>,
) -> Option<Vec<Series>> {
    // Deduplicated, because binding `color` and `group` to the *same* column is a
    // legal thing to write and must not split twice by it.
    let mut fields: Vec<&str> = Vec::new();
    for f in [color_field, group_field, pattern_field].into_iter().flatten() {
        if !fields.contains(&f) {
            fields.push(f);
        }
    }
    if fields.is_empty() {
        return None;
    }
    // A field that is not text cannot split — the caller's own checks have already
    // refused a continuous `group`, and a numeric `color` is a ramp rather than a
    // partition, resolved before this is reached.
    let cols: Vec<&Vec<String>> = fields.iter().filter_map(|f| df.str_col(f)).collect();
    if cols.len() != fields.len() {
        return None;
    }
    let color_at = color_field.and_then(|f| df.str_col(f));

    // First appearance decides the order, which is the order every other split in
    // this renderer uses. The separator is a byte no column value can contain, so
    // two different tuples cannot collide into one key.
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Series> = Vec::new();
    for i in 0..n {
        if cols.iter().any(|c| c.len() <= i) {
            continue;
        }
        let key = cols.iter().map(|c| c[i].as_str()).collect::<Vec<_>>().join("\u{1}");
        match seen.get(&key) {
            Some(&at) => out[at].rows.push(i),
            None => {
                seen.insert(key, out.len());
                out.push(Series {
                    rows: vec![i],
                    color_key: color_at.map(|c| c[i].clone()).unwrap_or_default(),
                });
            }
        }
    }
    Some(out)
}

/// Where a data pair lands on the page, in whichever coordinate space the plot
/// is drawn in.
///
/// Flat, that is the two axes taken independently — the mapping `Layout` has
/// always done. Polar, it is the same two numbers read as an angle and a radius
/// (`render::polar`). One function rather than one per mark, so a point, the line
/// through it and a label beside it cannot disagree about where the datum is; the
/// marks that place a value at an (x, y) all call this and learn nothing about
/// the space they are in.
fn place(l: &Layout, polar: Option<&Polar>, x: f64, y: f64, xs: (f64, f64), ys: (f64, f64)) -> (f64, f64) {
    match polar {
        Some(p) => p.at(unit_norm(x, xs), unit_norm(y, ys)),
        None => (l.map_x(x, xs.0, xs.1), l.map_y(y, ys.0, ys.1)),
    }
}

/// Where a position column's values sit on its axis, whichever kind of axis it is.
///
/// A numeric column already *is* positions and is borrowed as it stands; a
/// categorical one becomes its category's index in the axis order — the order
/// `detect_categories` fixed, which `order()` may have sorted — so category *k*
/// sits at *k* and everything downstream (the sort, the slot width, the polar
/// angle) reads plain numbers and learns nothing about strings.
///
/// One function rather than one per mark, for the reason [`place`] is one
/// function: nine marks resolving "where is this category" separately is nine
/// chances to disagree, and a Law-2 gap is exactly what a per-mark copy of this
/// block produces. `None` means the column is neither — a string column on an
/// axis that resolved no categories — and the caller draws nothing.
fn positions<'a>(df: &'a DataFrame, field: &str, cats: Option<&[String]>) -> Option<Cow<'a, [f64]>> {
    if let Some(vals) = df.float_col(field) {
        return Some(Cow::Borrowed(vals));
    }
    let cats = cats?;
    let strs = df.str_col(field)?;
    Some(Cow::Owned(
        strs.iter()
            .map(|s| match s.as_str() {
                // A row put back for a missing category has no place, so it breaks
                // the stroke there (`runs`).
                crate::data::NO_CATEGORY => f64::NAN,
                _ => cats.iter().position(|c| c == s).map(|i| i as f64).unwrap_or(0.0),
            })
            .collect(),
    ))
}

/// Which rows of this frame a stated `limits` leaves out: a computed value outside
/// the domain of the `color`, `size` or `opacity` that reads it
/// (`svg::leave_out_beyond_limits`). Every mark that draws one shape per row asks
/// this and skips the row; one that joins its rows reads [`placed`].
fn left_out(df: &DataFrame) -> impl Fn(usize) -> bool + '_ {
    let marked = df.float_col(crate::data::LEFT_OUT);
    move |i| marked.is_some_and(|m| m.get(i).is_some_and(|&v| v != 0.0))
}

/// One of a joined mark's positions, with no place at a row that is left out
/// ([`left_out`]), so the stroke breaks there ([`runs`]) as it does at a value the
/// scale cannot place, and a sheet has no face over it.
fn placed<'a>(df: &DataFrame, vals: Cow<'a, [f64]>) -> Cow<'a, [f64]> {
    if df.float_col(crate::data::LEFT_OUT).is_none() {
        return vals;
    }
    let gone = left_out(df);
    Cow::Owned(vals.iter().enumerate().map(|(i, &v)| if gone(i) { f64::NAN } else { v }).collect())
}

/// A joined mark's rows, in the order it joins them, cut into the strokes a
/// missing value leaves.
///
/// A row `placeable` refuses ends the stroke before it and is not drawn, and the
/// next row it accepts starts another. That is how a `line` breaks at a missing
/// value (`svg::with_breaks` puts such a row back for exactly this) rather than
/// joining the rows on either side with a segment nobody measured, and how it
/// breaks at a value the scale cannot place, such as zero on a log axis. A stroke
/// of one row is kept, for the caller to decide whether one point draws anything.
fn runs(order: &[usize], placeable: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    for &i in order {
        if placeable(i) {
            run.push(i);
        } else if !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

/// Bring a path's vertex list back to its first vertex when the angular domain
/// wraps — the closing segment of a radar.
///
/// Only ever fires in polar on a *categorical* angular axis, where the categories
/// exhaust the turn and nothing repeats the first one ([`Polar::wraps`]). Flat, and
/// on a measured angle, the list is returned untouched: there the curve either has
/// two ends because the domain has two ends, or closes itself because the data
/// supplied both. Shared by `line` and `area` so the two cannot disagree about
/// whether a radar is a closed shape.
fn close_if_wrapped(idxs: &mut Vec<usize>, polar: Option<&Polar>) {
    if idxs.len() >= 2 && polar.is_some_and(|p| p.wraps()) {
        idxs.push(idxs[0]);
    }
}

/// The two edges each row owns along one **floor** axis of the cube, in data units.
///
/// A cut mesh publishes them as columns; a category owns `[k-½, k+½]` and the scale
/// already holds it, so the slot is read back rather than stored. A *number* on an
/// axis no mesh cut is a point and owns no slot at all — `None`, and the caller draws
/// a line there rather than a solid (a `bar`'s spike, through `floor_places`), since a
/// width would have to be guessed.
///
/// `fill` is how much of a category's slot the mark takes, and it is the mark's own
/// business rather than this function's: a `bar` takes four fifths and the empty fifth
/// is what *says* the categories are separate, where a `box` takes less again so its
/// whiskers have air. A cut axis ignores `fill` entirely — a histogram's bins are
/// adjacent intervals and must touch (Wilkinson: "there cannot be gaps between bars").
/// `cut_fill` is the exception a reader writes: `style(gap = )` on a histogram asks
/// for air between bins, and each cut cell then keeps that share about its center.
///
/// Lives here rather than inside `write_bars_3d` because all three **slot marks**
/// stand on the same floor (`legality::is_slot_mark`), and a footprint each of them
/// computed separately is three chances to disagree about where a cell is — the Law-2
/// gap a per-mark copy always produces.
fn cell_edges(
    df: &DataFrame, cut: (&str, &str), field: &str, cats: Option<&[String]>, fill: f64,
    cut_fill: f64,
) -> Option<(Vec<f64>, Vec<f64>)> {
    if let (Some(lo), Some(hi)) = (df.float_col(cut.0), df.float_col(cut.1)) {
        let shrink = |a: f64, b: f64| ((a + b) / 2.0, (b - a) * cut_fill / 2.0);
        return Some((
            lo.iter().zip(hi).map(|(&a, &b)| { let (c, h) = shrink(a, b); c - h }).collect(),
            lo.iter().zip(hi).map(|(&a, &b)| { let (c, h) = shrink(a, b); c + h }).collect(),
        ));
    }
    df.str_col(field)?;
    let p = positions(df, field, cats)?;
    let half = fill / 2.0;
    Some((p.iter().map(|v| v - half).collect(), p.iter().map(|v| v + half).collect()))
}

/// Where each row stands along one **floor** axis of the cube when the axis owns no
/// cell: at its own value, or at the center of its category's slot (ruled
/// 2026-12-12). A `bar` there draws a spike and an `interval` an upright whisker,
/// both lines, which need a place and no width. `None` when the column is absent.
fn floor_places(df: &DataFrame, field: &str, cats: Option<&[String]>) -> Option<Vec<f64>> {
    positions(df, field, cats).map(Cow::into_owned)
}

/// The extent of an **upright whisker's cap** along one floor axis: the cell's or
/// slot's edges where the axis owns cells, and otherwise a short arm either side of
/// the row's point, a fixed share of the axis (ruled 2026-12-12). A cap says where a
/// span stops, so on a point it needs a length to be seen, and the flat cap's is
/// fixed too.
fn floor_extent(
    df: &DataFrame, cut: (&str, &str), field: &str, cats: Option<&[String]>, fill: f64,
    range: (f64, f64),
) -> Option<(Vec<f64>, Vec<f64>)> {
    /// Half a cap's arm on a point, as a share of the axis.
    const POINT_CAP: f64 = 0.015;
    if let Some(edges) = cell_edges(df, cut, field, cats, fill, 1.0) {
        return Some(edges);
    }
    let half = POINT_CAP * (range.1 - range.0).abs();
    let p = floor_places(df, field, cats)?;
    Some((p.iter().map(|v| v - half).collect(), p.iter().map(|v| v + half).collect()))
}

/// **The cube's `dodge`: each cell divided into one strip per group, along the floor
/// axis `dodge(along = )` names** (ruled 2026-12-12). The footprints arrive as each
/// mark computed them (`cell_edges`, or `floor_extent` for a whisker), and only the
/// named axis's pair is narrowed, so the groups of a cell share it as the flat groups
/// share a slot: together they take exactly the width one undivided mark would. A
/// layer with one group, or no direction, is left as it came.
fn dodge_floor(
    layer: &Layer, df: &DataFrame, x_field: &str, y_field: &str,
    x: (&mut [f64], &mut [f64]), y: (&mut [f64], &mut [f64]),
) {
    let Some(along) = layer.dodge.as_ref().and_then(|d| d.along.as_deref()) else { return };
    let Some(d) = Dodge::resolve_without(layer, df, &[x_field, y_field]) else { return };
    let (lo, hi) = if along == "y" { y } else { x };
    for i in 0..lo.len().min(hi.len()) {
        let (a, b) = d.strip(i, lo[i], hi[i]);
        lo[i] = a;
        hi[i] = b;
    }
}

/// The order to paint solids standing on the cube's floor: far foot first.
///
/// **The sorted unit is the footprint, not the solid** (spec §15). Every slot mark
/// stands on the same floor, so which one occludes which is settled entirely by where
/// their feet are — a near column hides a far one however tall either is. Sorting by
/// a solid's center would let a tall far one claim to be nearer than a short near one
/// and paint over it, which is the picture being wrong in a way the reader cannot see.
/// Shared for the reason `cell_edges` is: one floor, one order.
fn floor_order(
    n: usize, x0s: &[f64], x1s: &[f64], y0s: &[f64], y1s: &[f64],
    xs: (f64, f64), ys: (f64, f64), base: f64, scene: &crate::render::project::Scene,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        let d = |i: usize| {
            let (cx, cy) = ((x0s[i] + x1s[i]) / 2.0, (y0s[i] + y1s[i]) / 2.0);
            scene.to_screen(unit_norm(cx, xs), unit_norm(cy, ys), base).depth
        };
        d(b).partial_cmp(&d(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    order
}

/// One solid standing on the cube's floor, from `lo` to `hi` on `z`.
///
/// A bar's column and a box's body are the **same shape**: an axis-aligned box on a
/// footprint, differing only in where its two ends come from — a baseline and a value
/// for one, two quartiles for the other. One routine, so they cannot part company
/// about face order, shading or the seam hairline.
///
/// The six faces take the shade their **data axis** earns: the top is the color
/// itself, the `x`-facing pair one step down, the `y`-facing pair two. Fixed to the
/// axes rather than to the light, so turning the scene rearranges the faces without
/// recoloring them (`palette::shade`).
#[allow(clippy::too_many_arguments)]
///
/// **`style(border_color =, border_size =)` edges every face** (2026-10-14, found
/// walking settings against spaces): a cube's bar took neither and drew the seam
/// hairline whatever was set. The edge is the setting, or the face's own color at
/// the setting's width when only a size is given, as a flat bar's derived edge.
fn write_solid(
    svg: &mut String, scene: &crate::render::project::Scene,
    nx: (f64, f64), ny: (f64, f64), nz: (f64, f64),
    color: &str, opacity: f64, style: &crate::ir::StyleSpec,
) {
    let bordered = style.border_color.is_some() || style.border_size.is_some();
    let (lo, hi) = (nz.0.min(nz.1), nz.0.max(nz.1));
    // A solid with no height is no solid: an empty cell is left as floor rather than
    // drawn flat, the same refusal `zone` makes when it declines to paint an empty
    // cell the bottom of its ramp (spec §5).
    if (hi - lo).abs() < 1e-9 { return; }
    if ![nx.0, nx.1, ny.0, ny.1, lo, hi].iter().all(|v| v.is_finite()) { return; }

    // The 8 corners, `(x, y, z)` in the unit cube: floor first, then ceiling, each
    // counter-clockwise seen from above.
    let c = [
        (nx.0, ny.0, lo), (nx.1, ny.0, lo), (nx.1, ny.1, lo), (nx.0, ny.1, lo),
        (nx.0, ny.0, hi), (nx.1, ny.0, hi), (nx.1, ny.1, hi), (nx.0, ny.1, hi),
    ];
    let p: Vec<_> = c.iter().map(|&(a, b, d)| scene.to_screen(a, b, d)).collect();

    const FACES: [([usize; 4], f64); 6] = [
        ([4, 5, 6, 7], 0.00), // top    (z = high)
        ([0, 3, 2, 1], 0.34), // bottom (z = low) — culled from above, kept
                              //   so a tilt below the floor still draws a solid
        ([0, 1, 5, 4], 0.30), // y = y0
        ([3, 7, 6, 2], 0.30), // y = y1
        ([0, 4, 7, 3], 0.18), // x = x0
        ([1, 2, 6, 5], 0.18), // x = x1
    ];
    // Back-face culling by the projected winding, then painter's order among what is
    // left. A box is convex, so a face turned away from the camera is hidden by the
    // ones facing it and drawing it is wasted bytes — which is worth caring about
    // here, where a 30×30 mesh is 900 solids.
    let mut faces: Vec<(f64, usize)> = FACES.iter().enumerate()
        .filter_map(|(fi, (idx, _))| {
            let area: f64 = (0..4).map(|k| {
                let (a, b) = (&p[idx[k]], &p[idx[(k + 1) % 4]]);
                a.x * b.y - b.x * a.y
            }).sum();
            // SVG's y grows downward, so a counter-clockwise face in data space comes
            // out with negative signed area when it faces us.
            (area < 0.0).then(|| {
                let d = idx.iter().map(|&k| p[k].depth).sum::<f64>() / 4.0;
                (d, fi)
            })
        })
        .collect();
    faces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    for (_, fi) in faces {
        let (idx, dim) = FACES[fi];
        let fill = crate::render::palette::shade(color, dim);
        let d: String = idx.iter().enumerate()
            .map(|(k, &v)| format!("{}{:.2},{:.2}", if k == 0 { "M" } else { "L" }, p[v].x, p[v].y))
            .collect::<Vec<_>>()
            .join(" ");
        // A hairline in the face's own shade closes the seam antialiasing leaves
        // between two abutting polygons — the same job the histogram's panel-color
        // separator does one dimension down, with the opposite sign: there the bars
        // must be parted, here the faces must not be.
        let (edge, edge_w) = if bordered {
            (style.border_color.as_deref().map(crate::render::text::esc)
                .unwrap_or_else(|| fill.clone()), style.border_size.unwrap_or(1.0))
        } else {
            (fill.clone(), 0.5)
        };
        let _ = writeln!(svg,
            r#"    <path d="{d} Z" fill="{fill}" fill-opacity="{opacity:.3}" stroke="{edge}" stroke-width="{edge_w}"/>"#);
    }
}

/// The smallest gap between two distinct positions, in data units: the slot a
/// `bar` takes on a continuous axis, and a `zone` on a date axis, so a body and a
/// bar over the same dates are one width. `None` when fewer than two positions
/// differ, which leaves no gap to read.
fn smallest_step(vals: &[f64]) -> Option<f64> {
    let mut sorted: Vec<f64> = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let min_gap = sorted.windows(2).map(|w| (w[1] - w[0]).abs()).filter(|&d| d > 1e-12)
        .fold(f64::INFINITY, f64::min);
    min_gap.is_finite().then_some(min_gap)
}

/// How thick a bar is, across the axis it sits on.
///
/// Takes the position axis's pixel length and scale rather than the whole
/// `Layout`, so it reads the same whether the bars stand up or lie down.
fn bar_thickness_svg(pos_vals: &[f64], n: usize, pos_px: f64, pos_scale: (f64, f64), contiguous: bool) -> f64 {
    if n == 1 { return pos_px * 0.20; }
    let Some(min_gap) = smallest_step(&pos_vals[..n]) else { return pos_px * 0.20 };
    let span = (pos_scale.1 - pos_scale.0).abs().max(1e-12);
    // A histogram's bins are adjacent intervals on a continuous axis, so a bar
    // fills its whole bin and touches its neighbors (factor 1.0). A categorical
    // bar leaves a fifth of its slot empty — that gap is what *says* the
    // categories are separate rather than a divided continuum.
    let fill = if contiguous { 1.0 } else { 0.80 };
    (min_gap / span) * pos_px * fill
}

/// Side-by-side placement for a `dodge`d, group-split mark (spec §5). The groups a
/// `color`/`group` split would stack at one shared position are tiled across that
/// position's slot instead: with `G` groups, group `g` (in canonical order) draws
/// at `1/G` of the slot's bar-thickness, its center offset `(g − (G−1)/2)·(slot/G)`
/// along the position axis. So the whole group occupies exactly the width one
/// undivided mark would — the between-category air is untouched — and, because the
/// offset resolves the overlap, dodged marks draw solid (the caller drops the
/// overlay's translucency).
///
/// Built only when the layer carries `Transform::Dodge` *and* the split has at
/// least two groups; otherwise the mark draws un-dodged, and a lone group is the
/// identity rather than a needless narrowing.
struct Dodge {
    /// Each original row's place among the split's combinations — the offset
    /// index, looked up by row so a writer iterating rows (or low/high pairs)
    /// finds its offset without a second pass.
    ranks: Vec<usize>,
    /// How many combinations share the slot.
    groups: usize,
}

impl Dodge {
    /// Resolve a layer's dodge, or `None` when it is not dodged / has nothing to
    /// separate. Keys off every channel that splits (`legality::split_fields_of`),
    /// in the order the statistics split and the legend lists them, so the offset
    /// order matches the swatch order. It keyed off `color`, else `group`, until
    /// the statistics learned to split by all of them; a `pattern(era)` dodge was
    /// refused for having no groups while the legend showed two.
    ///
    /// `slot_field` is the column the slots themselves come from, and it is left out:
    /// inside one slot it holds one value, so it has nothing to set side by side.
    /// Counted in, `color(continent) + pattern(era)` over `x(continent)` cut every slot
    /// into ten lanes, one per continent and era, and filled two of them.
    fn resolve(layer: &Layer, df: &DataFrame, slot_field: &str) -> Option<Dodge> {
        Dodge::resolve_without(layer, df, &[slot_field])
    }

    /// `resolve`, leaving out every column that makes the slot. Flat that is the one
    /// position axis; in the cube a cell is made by both floor columns, and a split by
    /// either is one value inside it.
    fn resolve_without(layer: &Layer, df: &DataFrame, slot_fields: &[&str]) -> Option<Dodge> {
        if !layer.transforms.iter().any(|t| matches!(t, Transform::Dodge)) {
            return None;
        }
        let fields: Vec<&str> = crate::legality::split_fields_of(layer).into_iter()
            .filter(|f| !slot_fields.contains(f))
            .collect();
        let ranks = crate::transform::split_rank(df, &fields)?;
        let groups = ranks.iter().max().map_or(0, |m| m + 1);
        if groups < 2 {
            return None; // one group: nothing to set beside anything
        }
        Some(Dodge { ranks, groups })
    }

    fn count(&self) -> f64 {
        self.groups as f64
    }

    /// Each dodged mark is this fraction of the full slot width.
    fn width_frac(&self) -> f64 {
        1.0 / self.count()
    }

    /// Which tile of the slot the mark on `row` stands in — the swarm's key for
    /// which points share a tile and so can collide (`point.rs`).
    fn rank(&self, row: usize) -> Option<usize> {
        self.ranks.get(row).copied()
    }

    /// The strip of `lo ..= hi` the mark on `row` stands in: the span cut into one
    /// equal strip per group, in the groups' order. An unknown group keeps the whole.
    fn strip(&self, row: usize, lo: f64, hi: f64) -> (f64, f64) {
        match self.ranks.get(row) {
            Some(&k) => {
                let w = (hi - lo) / self.count();
                (lo + k as f64 * w, lo + (k as f64 + 1.0) * w)
            }
            None => (lo, hi),
        }
    }

    /// The position-axis offset (same units as `slot`) for the mark on `row`. An
    /// unknown group sits at the slot center rather than off the end.
    fn offset_at(&self, row: usize, slot: f64) -> f64 {
        match self.ranks.get(row) {
            Some(&i) => (i as f64 - (self.count() - 1.0) / 2.0) * (slot / self.count()),
            None => 0.0,
        }
    }
}


// ---------------------------------------------------------------------------
// A measure along a stroke — the `color` channel's other reading
//
// `color` on a stroke mark (`line`, `step`, `path`) answers one of two
// questions depending on the column it is handed, exactly as it does on a
// `point`: a *category* says which series this stroke is, and a *measure* says
// what the route was carrying as it went. The first splits the mark into one
// stroke per group; the second varies the color **along** a single stroke.
//
// The second reading is what makes these marks' `color` row read `Either`
// rather than `Discrete`. It costs a change of geometry: a ramped stroke cannot
// be one `<polyline>` (an element takes one `stroke`), so it is emitted as one
// element per segment. That switch is invisible in the grammar — the same
// sentence with a categorical column still emits the single polyline, byte for
// byte — and it is the same shape the 3-D depth sort needs, which is why the
// segment writer below is shared by both.
// ---------------------------------------------------------------------------

/// The color a stroke's segments take when `color` maps a measure.
pub(crate) struct StrokeRamp<'a> {
    vals: &'a [f64],
    scale: crate::scale::ChannelScale,
    stops: Vec<&'a str>,
}

impl<'a> StrokeRamp<'a> {
    /// Present only when `color` maps a **numeric** column. A categorical one is
    /// the series split, which the caller already does, so returning `None` here
    /// leaves that path exactly as it was.
    pub(crate) fn resolve(
        layer: &Layer, df: &'a DataFrame, whole: &Whole<'_>, ramp: &'a [String],
    ) -> Option<Self> {
        let def = layer.encodings.get(&Channel::Color)?;
        // A mapped color wins over a set one on every mark (`set_color`); legality
        // refuses a layer that has both, written or filled by the reading.
        Self::of(df, whole, &def.field, ramp, Some(def))
    }

    /// The same ramp over a column named directly rather than bound.
    ///
    /// Needed because a **two-dimensional reading** measures itself by a column no
    /// binding named — a contour's `level` — and the rule the heatmap established is
    /// that when both positions are spoken for, the measurement goes to `color`
    /// whether or not anybody said so. Without this the rings drew in one color
    /// while a color-bar legend claimed they decoded the level, which is a key for
    /// an encoding that was not drawn.
    ///
    /// The values are the share's and the scale is the whole layer's, so a
    /// panel holding only high readings draws them at the top of the ramp rather
    /// than spreading them across all of it.
    pub(crate) fn of(
        df: &'a DataFrame, whole: &Whole<'_>, field: &str, ramp: &'a [String],
        def: Option<&crate::ir::ChannelDef>,
    ) -> Option<Self> {
        let vals = df.measured_col(field)?;
        Some(StrokeRamp {
            vals,
            scale: whole.scale(&Channel::Color, field, def),
            stops: ramp.iter().map(String::as_str).collect(),
        })
    }

    /// The color of the segment joining two rows: the ramp at the **middle** of
    /// the two ([`ChannelScale::between`](crate::scale::ChannelScale::between)). A segment spans two values and has to show one
    /// color, and the midpoint is the only choice that treats its two ends
    /// alike — the same rule, and the same reason, as the mean depth that sorts
    /// a segment in 3-D.
    pub(crate) fn segment(&self, i: usize, j: usize) -> String {
        let v = |k: usize| self.vals.get(k).copied().unwrap_or(f64::NAN);
        crate::render::palette::ramp_at(&self.stops, self.scale.between(v(i), v(j)))
    }
}

/// One segment of a stroke, as its own SVG element.
///
/// `run` is how far along the route this segment starts, in page pixels, and it
/// becomes the `stroke-dashoffset`. That is what keeps a dash a property of the
/// **route**: a dash restarts at the start of an element, so without the carried
/// phase a segmented stroke would show one identical dash per vertex — a texture
/// the data never asked for. Solid strokes add no attribute and so are
/// unaffected.
pub(crate) fn segment_svg(
    a: (f64, f64), b: (f64, f64), stroke: &str,
    width: f64, opacity: f64, dash: &str, run: f64,
) -> String {
    // Round caps on a slanted stroke: consecutive segments meet at a point, and
    // a round cap fills the wedge a butt cap would leave open at the join.
    segment_svg_capped(a, b, stroke, width, opacity, dash, run, "round")
}

/// Half the angle at the arrowhead's tip. 22.5° gives a head that reads as an
/// arrow at a glance without the needle look a narrower one has.
const HEAD_HALF_ANGLE: f64 = 22.5_f64 * std::f64::consts::PI / 180.0;

/// How long a head is, in multiples of the stroke width, and the floor it will
/// not go below. Tied to the stroke so a thick path gets a head in proportion,
/// clamped so a hairline path still shows one.
const HEAD_LEN_PER_WIDTH: f64 = 4.0;
const HEAD_LEN_MIN: f64 = 7.0;

/// The air between an arrowhead's tip and the dot it points at, in px, so the
/// tip reads as touching the node rather than as buried in it (`edge`'s heads).
pub(crate) const HEAD_GAP: f64 = 1.5;

/// The arrowhead at `tip`, aimed along the direction from `from` to `tip`.
///
/// Shared by the two marks with a direction to point in, `path` and `edge`, so a
/// head is one shape wherever it is drawn (moved down from `path.rs` 2026-09-24).
///
/// Returns the three points of a filled triangle. Working in *page* coordinates
/// rather than data ones is deliberate and is not the page-space drawing §18
/// refuses: the head's two data-space facts (where it sits, which way it points)
/// both come from the path's own vertices, and only its *size* is in pixels —
/// the same footing as a stroke width or a point radius.
pub(crate) fn head_points(from: (f64, f64), tip: (f64, f64), stroke_w: f64) -> Option<String> {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    // A zero-length last segment has no direction to point along. Walking further
    // back down the path to find one would be guessing at intent; drawing nothing
    // is the honest answer, and the stroke itself is unaffected.
    if !len.is_finite() || len < 1e-9 {
        return None;
    }
    let head = (stroke_w * HEAD_LEN_PER_WIDTH).max(HEAD_LEN_MIN);
    let (ux, uy) = (dx / len, dy / len);
    let (sin, cos) = (HEAD_HALF_ANGLE.sin(), HEAD_HALF_ANGLE.cos());
    // The two barbs are the reversed unit vector rotated by ±the half-angle,
    // scaled to the head length and hung off the tip.
    let barb = |s: f64| {
        (
            tip.0 - head * (ux * cos - s * uy * sin),
            tip.1 - head * (uy * cos + s * ux * sin),
        )
    };
    let (ax, ay) = barb(1.0);
    let (bx, by) = barb(-1.0);
    Some(format!("{:.2},{:.2} {ax:.2},{ay:.2} {bx:.2},{by:.2}", tip.0, tip.1))
}

/// How far an arrowhead reaches back from its tip along the stroke, for a stroke
/// drawn as tiles to stop at the head's base rather than under it.
pub(crate) fn head_depth(stroke_w: f64) -> f64 {
    (stroke_w * HEAD_LEN_PER_WIDTH).max(HEAD_LEN_MIN) * HEAD_HALF_ANGLE.cos()
}

/// [`segment_svg`] with the cap named, for the one mark whose corners are square.
pub(crate) fn segment_svg_capped(
    a: (f64, f64), b: (f64, f64), stroke: &str,
    width: f64, opacity: f64, dash: &str, run: f64, cap: &str,
) -> String {
    let off = if dash.is_empty() { String::new() } else { format!(r#" stroke-dashoffset="{run:.2}""#) };
    format!(
        "    <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{stroke}\" \
         stroke-width=\"{width}\" stroke-opacity=\"{opacity:.3}\"{dash}{off} \
         stroke-linecap=\"{cap}\"/>\n",
        a.0, a.1, b.0, b.1)
}

/// The page distance between two points — the arc length a dash phase advances by.
pub(crate) fn seg_len(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
}

/// A ramped stroke through `pts`, written as **runs of one color**.
///
/// The ramp gives each segment the color of the rows it joins, so a measure that
/// changes along a route needs an element per color, since an element takes one
/// `stroke`. A stretch where the color does not change is one stroke, and drawn as
/// one it has no seams: drawn as its separate segments it was a row of overlapping
/// caps, a darker bead at every vertex under partial opacity and a faint seam at
/// full, and several times the bytes (a contour ring of one level was hundreds of
/// `<line>`s). So each run of equal colors is one `<polyline>`, joined and capped as
/// the mark's single-color stroke is (`join`, `cap`), and a run of one segment is
/// written exactly as before (`segment_svg_capped`), so a ramp whose color changes
/// at every vertex draws the same bytes.
///
/// `color_of(k)` is segment `k`'s color, from `pts[k]` to `pts[k + 1]`. `run` is the
/// dash phase the stroke starts at, and the phase at its end is returned, for a
/// route drawn in pieces to carry on from.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_ramped_runs(
    svg: &mut String, pts: &[(f64, f64)], color_of: &dyn Fn(usize) -> String,
    width: f64, opacity: f64, dash: &str, mut run: f64, cap: &str, join: &str,
) -> f64 {
    let n = pts.len();
    let mut k = 0;
    while k + 1 < n {
        let c = color_of(k);
        // The run's last vertex: extend while the next segment keeps the color.
        let mut j = k + 1;
        while j + 1 < n && color_of(j) == c {
            j += 1;
        }
        if j == k + 1 {
            svg.push_str(&segment_svg_capped(pts[k], pts[j], &c, width, opacity, dash, run, cap));
        } else {
            let points = pts[k..=j].iter()
                .map(|(x, y)| format!("{x:.2},{y:.2}"))
                .collect::<Vec<_>>()
                .join(" ");
            let off = if dash.is_empty() { String::new() } else { format!(r#" stroke-dashoffset="{run:.2}""#) };
            svg.push_str(&format!(
                "    <polyline points=\"{points}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{width}\" \
                 stroke-opacity=\"{opacity:.3}\"{dash}{off} stroke-linejoin=\"{join}\" \
                 stroke-linecap=\"{cap}\"/>\n"));
        }
        for w in pts[k..=j].windows(2) {
            run += seg_len(w[0], w[1]);
        }
        k = j;
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A run of one color is one stroke** (`write_ramped_runs`). Two colors in
    /// two runs of two segments each are two polylines, where they were four
    /// `<line>`s whose caps overlapped at every vertex; colors that change at every
    /// vertex are separate lines, byte for byte what `segment_svg_capped` wrote;
    /// and a dash carries its phase from one run into the next.
    #[test]
    fn a_ramped_stroke_is_written_as_runs_of_one_color() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0), (40.0, 0.0)];
        let colors = |cs: [&'static str; 4]| move |k: usize| cs[k].to_string();

        let mut runs = String::new();
        let end = write_ramped_runs(&mut runs, &pts, &colors(["#a", "#a", "#b", "#b"]),
            2.0, 1.0, "", 0.0, "round", "round");
        assert_eq!(runs.matches("<polyline").count(), 2, "{runs}");
        assert_eq!(runs.matches("<line").count(), 0, "{runs}");
        assert!(runs.contains(r##"points="0.00,0.00 10.00,0.00 20.00,0.00" fill="none" stroke="#a""##), "{runs}");
        assert!(runs.contains(r##"points="20.00,0.00 30.00,0.00 40.00,0.00" fill="none" stroke="#b""##), "{runs}");
        assert!((end - 40.0).abs() < 1e-9, "the phase runs the whole route: {end}");

        let mut each = String::new();
        write_ramped_runs(&mut each, &pts, &colors(["#a", "#b", "#a", "#b"]),
            2.0, 1.0, "", 0.0, "round", "round");
        let by_segment: String = pts.windows(2).enumerate()
            .map(|(k, w)| segment_svg_capped(w[0], w[1], ["#a", "#b", "#a", "#b"][k],
                2.0, 1.0, "", 10.0 * k as f64, "round"))
            .collect();
        assert_eq!(each, by_segment, "a color per segment draws what it always drew");

        let mut dashed = String::new();
        write_ramped_runs(&mut dashed, &pts, &colors(["#a", "#a", "#b", "#b"]),
            2.0, 1.0, r#" stroke-dasharray="4,2""#, 0.0, "butt", "miter");
        assert!(dashed.contains(r#"stroke-dashoffset="20.00" stroke-linejoin="miter" stroke-linecap="butt""#),
            "the second run starts its dash where the first left off: {dashed}");
    }
}
