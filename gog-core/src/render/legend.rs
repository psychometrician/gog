//! Legends — the key that lets a reader decode a channel.
//!
//! One box per active channel. The shape of a box follows from what the channel
//! can depict rather than from taste: **show the whole scale where samples would
//! leave the reader guessing, and sample it where they would not.** A continuous
//! color is drawn as one gradient strip, because a ramp can change hue, and a
//! reader cannot picture the colors between three swatches of `viridis`. `size`
//! and `opacity` change in one direction only, small to large and faint to
//! solid, so a reader can picture the values between three samples, and each
//! sample is drawn as the mark is (a circle, a short line, a letter). An opacity
//! strip could be drawn; it is not, because it would add nothing the samples do
//! not show, and it would look like none of the marks. Same rule, different
//! shapes.
//!
//! A *set* value earns no box at all — `style(color = "red")` encodes nothing,
//! so there is nothing to decode. See `ir::StyleSpec`.

use std::fmt::Write;

use crate::data::{categories_across, DataFrame};
use crate::ir::{Channel, ChannelDef, Layer, Mark, PlotSpec, ThemeSpec};
use crate::legality::{Diagnostic, DiagnosticKind};
use crate::render::number::NumberFormat;
use crate::render::palette::{ramp_at, ColorMaps, LAND, NEUTRAL_INK, PALETTE_GOG};
use crate::render::pattern::{pattern_dasharray, FillTexture, PatternTable};
use crate::render::shape::{write_shape, ShapeKind, ShapeTable};
use crate::render::text::{esc, estimate_cap_height, estimate_text_width};
use crate::render::ticks::auto_label;
use crate::render::{RenderContext, Whole};
use crate::render::encode::{opacity_at, radius_at, text_size_at, width_at, OPACITY_DEFAULT, SIZE_MAX_R};
use crate::scale::ChannelScale;

/// Format a value for a legend row.
///
/// Large magnitudes get a suffix. A log ramp over population runs from about
/// 200 thousand to 1.3 billion, and "1318683096" under a swatch is a number
/// nobody reads — it is measured, not read.
///
/// **Each tier keeps its precision and drops the zeros it leaves.** A count key
/// read 38.00 / 22.00 / 6.00 and a year key 2007.0 / 1979.5 / 1952.0; they read
/// 38 / 22 / 6 and 2007 / 1979.5 / 1952. The middle row is the value halfway
/// along the scale, so a half is printed when that is where the middle is.
/// Below one the precision is three significant digits rather than two
/// decimals, which printed a share of 0.004 as 0.00, the same as zero.
///
/// **A key's rows share one precision, the one its largest row needs** (ruled
/// 2026-12-04). Three significant digits of each row's own size printed a
/// density key's smallest row, 8.97e-23, as a zero, a point and 22 more zeros
/// before the digits: the rows are points on one scale, read against each
/// other, and the precision that tells 0.0185 from 0.0369 prints 8.97e-23 as
/// 0, as an axis prints its tick there. Below one that is three significant
/// digits of the largest row; a key that reaches one or more keeps two
/// decimals, the precision of the tier just above. `largest` is the largest
/// magnitude among the key's rows.
pub(crate) fn fmt_value(v: f64, largest: f64) -> String {
    let abs = v.abs();
    let bare = |s: String| -> String {
        match s.contains('.') {
            true => s.trim_end_matches('0').trim_end_matches('.').to_string(),
            false => s,
        }
    };
    let trim = |x: f64, suffix: &str| format!("{}{suffix}", bare(format!("{x:.1}")));
    if abs == 0.0           { "0".into() }
    else if abs >= 1e12     { trim(v / 1e12, "T") }
    else if abs >= 1e9      { trim(v / 1e9, "B") }
    else if abs >= 1e6      { trim(v / 1e6, "M") }
    else if abs >= 10_000.0 { trim(v / 1e3, "K") }
    else if abs >= 100.0    { bare(format!("{v:.1}")) }
    else if abs >= 1.0      { bare(format!("{v:.2}")) }
    else {
        let digits = |a: f64| (2 - a.log10().floor() as i32).max(2);
        let largest = largest.max(abs);
        let cap = if largest < 1.0 { digits(largest) } else { 2 };
        let decimals = digits(abs).min(cap) as usize;
        // A tiny negative rounds to "-0", which no key should print.
        match bare(format!("{v:.decimals$}")) {
            s if s == "-0" => "0".into(),
            s => s,
        }
    }
}

/// The largest magnitude among a key's row values: what `fmt_value` sets the
/// key's one precision by.
fn largest_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().filter(|v| v.is_finite()).fold(0.0, |m, v| m.max(v.abs()))
}

// ---------------------------------------------------------------------------
// Legend types — each active channel produces one LegendBox
// ---------------------------------------------------------------------------

pub(crate) const LEGEND_SWATCH_W: f64 = SIZE_MAX_R * 2.0; // swatch column width (covers all swatch kinds)
/// The dash swatch's column, wider than the rest because a dash is the one
/// swatch whose *repeat* is the thing being decoded.
///
/// A key has to show the pattern happening at least twice, or it is not a key.
/// `longdash` is 12 on and 5 off, so a 16px run drew one dash and a stub and
/// read as `solid` with a slightly short line — two rows of the legend
/// indistinguishable while the plot drew them clearly apart. 32px carries
/// dash-gap-dash for the longest of the five, and more than two repeats for
/// every shorter one.
pub(crate) const LEGEND_DASH_SWATCH_W: f64 = 32.0;
pub(crate) const LEGEND_SWATCH_GAP: f64 = 6.0;
pub(crate) const LEGEND_ROW_H: f64 = 20.0;
/// Row height inside a gradient legend — the strip spans the label rows, so
/// this is what decides how long the strip is. At the plain row height the
/// whole ramp got 40 px, a stub too short to see the gradient *as* a gradient,
/// which defeats the reason a strip is drawn instead of three swatches. The
/// labels still print at row centers, so they stay on the strip's ends and
/// middle whatever this value is.
pub(crate) const LEGEND_RAMP_ROW_H: f64 = LEGEND_ROW_H * 2.5;
/// One class's height in a strip drawn in steps, and so the distance between the two
/// cut values printed at its ends: enough to see its color as a color and no more,
/// since a strip of seven classes has seven of them where a ramp has two rows.
pub(crate) const LEGEND_STEP_H: f64 = 24.0;
pub(crate) const LEGEND_PLOT_GAP: f64 = 24.0;
pub(crate) const LEGEND_PADDING: f64 = 10.0;
pub(crate) const LEGEND_BOX_GAP: f64 = 12.0;
/// Between the canvas's edge and a legend on the left, and on each side of a
/// band of legends laid across.
pub(crate) const LEGEND_EDGE: f64 = 10.0;
/// Between a legend laid across and the plot's own text above or below it: the
/// title over a legend on top, the x axis's name over a legend at the bottom.
pub(crate) const LEGEND_ACROSS_GAP: f64 = 12.0;
/// Between two keys in one row of a legend laid across.
const LEGEND_KEY_GAP: f64 = 14.0;
/// On each side of the rule that parts a title from its keys, laid across.
const LEGEND_SEP_GAP: f64 = 8.0;
/// Between two rows of keys, when a legend laid across wraps.
const LEGEND_LINE_GAP: f64 = 4.0;
/// How thick a continuous color's strip is, laid across.
const LEGEND_RAMP_ACROSS_H: f64 = 10.0;

/// Which side of the plot its legends sit on (`theme(legend = )`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LegendSide {
    Right,
    Left,
    Top,
    Bottom,
}

impl LegendSide {
    /// The side a theme names, the right when it names none. `check_theme` has
    /// refused any other word, so an unknown one only reaches here under
    /// `GOG_STRICT=0`, and the plot is drawn as if it had not been written.
    pub(crate) fn of(theme: &ThemeSpec) -> LegendSide {
        match theme.legend.as_deref() {
            Some("left") => LegendSide::Left,
            Some("top") => LegendSide::Top,
            Some("bottom") => LegendSide::Bottom,
            _ => LegendSide::Right,
        }
    }

    /// Above or below the plot, where a legend is laid across rather than down.
    pub(crate) fn across(self) -> bool {
        matches!(self, LegendSide::Top | LegendSide::Bottom)
    }
}

#[derive(Clone)]
pub(crate) enum LegendSwatch {
    ColorRect(String),
    /// A category's glyph, in the category's color when `color` maps the same
    /// column (the redundant encoding), else in the neutral ink.
    ShapeMark(ShapeKind, Option<String>),
    SizeCircle(f64),  // pixel radius
    OpacityRect(f64), // fill-opacity 0..1
    /// One column on `size` and `opacity` (F9): each row's circle at its size and
    /// at its opacity, the one key both channels read.
    SizeOpacityCircle(f64, f64), // pixel radius, fill-opacity 0..1
    /// A `text` layer's size and opacity keys: the letter `a` at the font size or
    /// the opacity the labels are drawn at, since a label's size is its letters'
    /// and a circle beside a word decodes neither.
    SizeText(f64),    // font px
    OpacityText(f64), // fill-opacity 0..1
    /// A category's fill texture (spec §5's mapped `pattern` on a fill mark) — a
    /// small rect hatched in the category's color.
    PatternFill { texture: &'static str, color: String },
    /// A category's dash (mapped `pattern` on a stroke mark) — a short line.
    PatternStroke { dash: &'static str, color: String },
    /// The keys of a mark drawn one stroke per row (`edge`, `interval`, `rule`):
    /// a short line at the width or the opacity the strokes are drawn at, since a
    /// key is drawn the way its mark is (the F9 ruling), and a circle beside a
    /// stroke decodes neither.
    SizeStroke(f64),             // pixel width
    OpacityStroke(f64),          // stroke-opacity 0..1
    SizeOpacityStroke(f64, f64), // pixel width, stroke-opacity 0..1
    /// One key row for layers of different marks that share a column: each
    /// layer's own key, drawn on top of each other, so the one key decodes them
    /// all (decided 2026-11-13). A line and a point sized by one column draw a
    /// short line at each width with a dot of each radius on it; drawn as the
    /// first layer's key alone, the dots' sizes went undecoded.
    Overlay(Vec<LegendSwatch>),
    /// A class's size or opacity key drawn in the class's own color, as solid as the
    /// marks: the one key of a column that `color` cuts at the same values
    /// ([`ColorClasses`]). A size key that carries an opacity keeps that opacity.
    Inked { key: Box<LegendSwatch>, ink: String, solid: f64 },
}

/// How a mark draws its key for a channel that sizes or fades it: a stroke as a
/// short line, a label as its letters, anything else as a circle or a square.
/// Ordered as the overlay paints them, the line under the dot under the letters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum KeyGlyph { Stroke, Glyph, Letters }

fn key_glyph(mark: &Mark) -> KeyGlyph {
    if *mark == Mark::Text {
        KeyGlyph::Letters
    } else if drawn_as_a_stroke(mark) {
        KeyGlyph::Stroke
    } else {
        KeyGlyph::Glyph
    }
}

/// The key glyphs of every layer that maps `channel` to `field`, once each, in
/// the order an overlay paints them. A `bar` drawn as a spike is a line, so its
/// width and opacity are keyed as a stroke's (ruled 2026-12-12).
fn key_glyphs(ctx: &RenderContext<'_>, channel: &Channel, field: &str) -> Vec<KeyGlyph> {
    let spec = ctx.spec;
    let mut gs: Vec<KeyGlyph> = spec.layers.iter()
        .filter(|l| l.encodings.get(channel).is_some_and(|d| d.field == field))
        .map(|l| match crate::legality::bar_is_spike(spec, ctx.resolve_data(&l.data), l) {
            true => KeyGlyph::Stroke,
            false => key_glyph(&l.mark),
        })
        .collect();
    gs.sort();
    gs.dedup();
    gs
}

/// One key swatch, or the overlay of several when layers of different marks
/// share the column.
fn one_or_overlay(mut parts: Vec<LegendSwatch>) -> LegendSwatch {
    if parts.len() == 1 { parts.remove(0) } else { LegendSwatch::Overlay(parts) }
}

/// Is this mark a stroke, so that its `size` and `opacity` keys are short lines?
/// A key is drawn the way its mark is (the F9 ruling of 2026-10-11). Every
/// stroke maps both channels: the three drawn one per row since 2026-11-12, and
/// `line`, `step` and `path`, along which they change, since 2026-11-13 (spec §6).
/// The class is `legality::texture_of`'s, the one statement of which marks are
/// strokes, which the `pattern` key already reads.
fn drawn_as_a_stroke(mark: &Mark) -> bool {
    crate::legality::texture_of(mark) == Some(crate::legality::Texture::Dash)
}

/// The key of one size, drawn as each mark that shows it is.
fn size_key(glyphs: &[KeyGlyph], f: f64) -> LegendSwatch {
    one_or_overlay(glyphs.iter().map(|g| match g {
        KeyGlyph::Letters => LegendSwatch::SizeText(text_size_at(f)),
        KeyGlyph::Stroke => LegendSwatch::SizeStroke(width_at(f)),
        KeyGlyph::Glyph => LegendSwatch::SizeCircle(radius_at(f)),
    }).collect())
}

/// The key of one opacity, drawn as each mark that shows it is.
fn opacity_key(glyphs: &[KeyGlyph], f: f64) -> LegendSwatch {
    one_or_overlay(glyphs.iter().map(|g| match g {
        KeyGlyph::Letters => LegendSwatch::OpacityText(opacity_at(f)),
        KeyGlyph::Stroke => LegendSwatch::OpacityStroke(opacity_at(f)),
        KeyGlyph::Glyph => LegendSwatch::OpacityRect(opacity_at(f)),
    }).collect())
}

/// A color legend in classes, kept so that a size or an opacity cut at the same
/// values can join it.
///
/// **One column cut at the same values is one legend** (ruled 2026-12-23), as one
/// column on `size` and `opacity` is. A smooth ramp stays beside the size key, since
/// nobody can picture the colors between three circles. In classes there is nothing
/// between them: each class has one color and one size, so a circle for each class in
/// that color shows all there is.
struct ColorClasses {
    /// The legend's place among the boxes.
    at: usize,
    column: String,
    /// Each class's range of values, and its color, from the smallest class up.
    ranges: Vec<String>,
    colors: Vec<String>,
    solid: f64,
}

impl ColorClasses {
    /// The keys of `channel`'s classes in this legend's colors, or `None` when the two
    /// are separate legends: another column or other cuts, a layer that maps one of
    /// the channels and not the other, or a name written for each.
    fn joined(&self, spec: &PlotSpec, channel: &Channel, column: &str, rows: &[LegendRow]) -> Option<Vec<LegendRow>> {
        let reads = |l: &Layer, c: &Channel| l.encodings.get(c).is_some_and(|d| d.field == column);
        let name = |c: &Channel| crate::legality::legend_name(spec, c, column);
        let one_name = match (name(&Channel::Color), name(channel)) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };
        let same = self.column == column && one_name
            && self.ranges.len() == rows.len()
            && self.ranges.iter().zip(rows).all(|(range, row)| *range == row.label)
            && spec.layers.iter().all(|l| reads(l, &Channel::Color) == reads(l, channel));
        same.then(|| rows.iter().zip(&self.colors).map(|(row, ink)| LegendRow {
            label: row.label.clone(),
            swatch: LegendSwatch::Inked {
                key: Box::new(row.swatch.clone()), ink: ink.clone(), solid: self.solid,
            },
        }).collect())
    }
}

impl LegendSwatch {
    /// The column width this swatch needs. Every kind takes the standard column
    /// except a line, which needs room for its pattern to repeat and for a width
    /// to read as a width.
    pub(crate) fn column_w(&self) -> f64 {
        match self {
            LegendSwatch::PatternStroke { .. } | LegendSwatch::SizeStroke(_)
                | LegendSwatch::OpacityStroke(_) | LegendSwatch::SizeOpacityStroke(..) =>
                LEGEND_DASH_SWATCH_W,
            LegendSwatch::Overlay(parts) =>
                parts.iter().map(LegendSwatch::column_w).fold(LEGEND_SWATCH_W, f64::max),
            LegendSwatch::Inked { key, .. } => key.column_w(),
            _ => LEGEND_SWATCH_W,
        }
    }

    /// The height this swatch's row takes, upright: a sized key is as tall as it
    /// draws, with air, and every other key takes the standard row.
    fn row_h(&self) -> f64 {
        match self {
            LegendSwatch::SizeCircle(rad) | LegendSwatch::SizeOpacityCircle(rad, _) =>
                (rad * 2.0 + 6.0).max(LEGEND_ROW_H),
            LegendSwatch::SizeText(px) => (px + 6.0).max(LEGEND_ROW_H),
            LegendSwatch::Overlay(parts) =>
                parts.iter().map(LegendSwatch::row_h).fold(LEGEND_ROW_H, f64::max),
            LegendSwatch::Inked { key, .. } => key.row_h(),
            _ => LEGEND_ROW_H,
        }
    }
}

/// The font size of a `text` layer's opacity key, which decodes no size.
const OPACITY_TEXT_PX: f64 = 14.0;

#[derive(Clone)]
pub(crate) struct LegendRow {
    pub(crate) label: String,
    pub(crate) swatch: LegendSwatch,
}

pub(crate) struct LegendBox {
    /// The column's name, capitalized: what a note calls this legend, and what
    /// the merges below compare. Drawn unless a name was written ([`heading`]).
    ///
    /// [`heading`]: LegendBox::heading
    pub(crate) title: String,
    /// The name written for this legend with `color_label()` and its siblings
    /// (ruled 2026-12-04), set once every legend is collected. `Some("")` draws
    /// no name and no rule under it, as `x_label("")` leaves out an axis's name.
    pub(crate) heading: Option<String>,
    pub(crate) rows: Vec<LegendRow>,
    /// Ramp stops, when this legend decodes a continuous color.
    ///
    /// A legend should show the scale wherever samples would leave the reader
    /// guessing. A color ramp can change hue, so it is drawn as one strip;
    /// `size` and `opacity` change in one direction, so three samples drawn as
    /// the mark is show them. Different shapes, one rule — not an exception.
    ///
    /// The `rows` are still built, and still carry the min/mid/max labels and
    /// the widths the box is sized from; only the swatch column is replaced.
    ///
    /// A ramp cut into classes (`color(v, levels = 5)`) is the same strip drawn in
    /// steps, and its rows are the values at the steps' boundaries.
    pub(crate) gradient: Option<Strip>,
    /// Whether some region the plot drew has no value to color it. A strip of colors
    /// then has one key more, under it or after it; among swatches it is one of the rows.
    pub(crate) no_data: bool,
    /// The opacity the decoded layer was set to (`style(opacity = )`), which its
    /// swatches take so a key matches its marks. `None` keeps each swatch's own
    /// default. A set opacity was ignored here: areas drawn at 1.0 or at 0.3 were
    /// both keyed at 0.82, so a horizon chart's darkest key read paler than its
    /// band.
    pub(crate) opacity: Option<f64>,
    /// The channel and the column this key decodes, set once every legend is
    /// collected: what a note that leaves the key out names as the place to turn
    /// it off (`color(country)`). A key carrying two channels names the first;
    /// `legend` set to false on either leaves the key out ([`keyed`]).
    pub(crate) key_of: Option<(Channel, String)>,
}

/// How the strip of a continuous color is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Strip {
    /// A smooth ramp, by its stops from the low end up.
    Ramp(Vec<String>),
    /// One flat color for each class, from the low end up (ruled 2026-12-23). `n`
    /// classes have `n + 1` boundaries, so the legend has `n + 1` rows, and a row
    /// with no words is an end whose value nothing states.
    /// Its colors from the smallest class up, and how solid they are drawn.
    Steps(Vec<String>, f64),
}

impl Strip {
    /// The height of one of the rows the strip spans.
    fn row_h(&self) -> f64 {
        match self {
            Strip::Ramp(_) => LEGEND_RAMP_ROW_H,
            Strip::Steps(..) => LEGEND_STEP_H,
        }
    }

    /// Draw the strip in a rectangle, its low end at the bottom, or on the left when
    /// it is laid across.
    fn write(&self, svg: &mut String, (x, y, w, h): (f64, f64, f64, f64), across: bool) {
        let fill = match self {
            Strip::Ramp(stops) => {
                let gid = ramp_id(stops);
                let axis = if across { r#"x1="0" y1="0" x2="1" y2="0""# } else { r#"x1="0" y1="1" x2="0" y2="0""# };
                writeln!(svg, r#"    <defs><linearGradient id="{gid}" {axis}>"#).unwrap();
                let last = stops.len().saturating_sub(1).max(1) as f64;
                for (i, c) in stops.iter().enumerate() {
                    writeln!(svg, r#"      <stop offset="{o:.4}" stop-color="{c}"/>"#, o = i as f64 / last).unwrap();
                }
                writeln!(svg, r#"    </linearGradient></defs>"#).unwrap();
                format!("url(#{gid})")
            }
            Strip::Steps(colors, opacity) => {
                let n = colors.len().max(1) as f64;
                let (sw, sh) = if across { (w / n, h) } else { (w, h / n) };
                for (i, c) in colors.iter().enumerate() {
                    let (sx, sy) = if across { (x + i as f64 * sw, y) } else { (x, y + h - (i + 1) as f64 * sh) };
                    writeln!(svg,
                        r#"    <rect x="{sx:.2}" y="{sy:.2}" width="{sw:.2}" height="{sh:.2}" fill="{c}" fill-opacity="{opacity:.3}"/>"#
                    ).unwrap();
                }
                // A hairline of the card's white at each cut, so two neighbors close in
                // color still read as two.
                for i in 1..colors.len() {
                    let (x1, y1, x2, y2) = match across {
                        true => (x + i as f64 * sw, y, x + i as f64 * sw, y + h),
                        false => (x, y + i as f64 * sh, x + w, y + i as f64 * sh),
                    };
                    writeln!(svg,
                        r#"    <line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}" stroke="white" stroke-width="1"/>"#
                    ).unwrap();
                }
                writeln!(svg,
                    r##"    <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="none" stroke="#d2d2da" stroke-width="0.5"/>"##
                ).unwrap();
                return;
            }
        };
        writeln!(svg,
            r##"    <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}" fill-opacity="0.9" stroke="#d2d2da" stroke-width="0.5" rx="2"/>"##
        ).unwrap();
    }
}

/// What a region with no value is called in the legend.
const NO_DATA: &str = "no data";

/// The key of the regions with no value: a swatch of [`LAND`].
fn no_data_row() -> LegendRow {
    LegendRow { label: NO_DATA.to_string(), swatch: LegendSwatch::ColorRect(LAND.to_string()) }
}

/// Whether a region this layer drew has no value in the color column.
fn has_no_data(layer: &Layer, drawn: Option<&DataFrame>, field: &str) -> bool {
    let Some(df) = drawn.filter(|_| layer.mark == Mark::Zone && layer.encodings.contains_key(&Channel::Group)) else {
        return false;
    };
    match (df.str_col(field), df.measured_col(field)) {
        (Some(c), _) => c.iter().any(|v| v == crate::data::NO_CATEGORY),
        (None, Some(c)) => c.iter().any(|v| !v.is_finite()),
        (None, None) => false,
    }
}

impl LegendBox {
    /// Draw these keys in place of the strip, one for each class. The countries with no
    /// value keep their key, after the others.
    fn take_keys(&mut self, mut rows: Vec<LegendRow>) {
        if std::mem::take(&mut self.no_data) {
            rows.push(no_data_row());
        }
        self.rows = rows;
        self.gradient = None;
    }

    /// The name drawn at the top of the legend: the one written, else the
    /// column's.
    pub(crate) fn shown(&self) -> &str {
        self.heading.as_deref().unwrap_or(&self.title)
    }

    /// What a note calls this legend: the name drawn, or the column's when the
    /// name was left out, so a message never quotes an empty name.
    pub(crate) fn called(&self) -> &str {
        match self.shown() {
            "" => &self.title,
            shown => shown,
        }
    }

    /// The height of the name and the gap under it, or nothing when the name
    /// was left out.
    fn head_h(&self, font_md: f64) -> f64 {
        if self.shown().is_empty() { 0.0 } else { estimate_cap_height(font_md) + 8.0 }
    }

    /// **The title is measured against the row, not added to it.** It is drawn at
    /// `lx + LEGEND_PADDING`, flush with the swatch column rather than beside it,
    /// so folding its width in with the labels charged it for a swatch and a gap
    /// it never sits behind. Every legend in the book was wider than its contents
    /// by that much, and a title longer than its labels — which is the ordinary
    /// case, since a column name is longer than a number — paid the whole of it.
    ///
    /// Invisible at full size, where the key is a sixth of the plot either way. A
    /// **composed** cell is where it shows: the box does not shrink with the panel
    /// beside it, so on a page of four cubes the key was taking three fifths of
    /// its panel's width.
    pub(crate) fn width(&self, font_sm: f64, font_md: f64) -> f64 {
        let col = self.swatch_col_w();
        let widest_row = self.rows.iter().map(|r| r.label.as_str()).chain(self.no_data.then_some(NO_DATA))
            .map(|label| col + LEGEND_SWATCH_GAP + estimate_text_width(label, font_sm))
            .fold(0.0_f64, f64::max);
        let title = estimate_text_width(self.shown(), font_md);
        LEGEND_PADDING + widest_row.max(title) + LEGEND_PADDING
    }

    /// The swatch column for this box: the widest its rows ask for, so the
    /// swatches stay aligned even in a legend that merges two kinds.
    pub(crate) fn swatch_col_w(&self) -> f64 {
        self.rows.iter().map(|r| r.swatch.column_w()).fold(LEGEND_SWATCH_W, f64::max)
    }

    pub(crate) fn height(&self, font_md: f64) -> f64 {
        // The height each row is drawn at. The keys of a line and a point sized by one
        // column were measured at the standard row and drawn at the circle's, so the
        // largest circle ran into the edge of the card.
        let rows_h: f64 = self.rows.iter()
            .map(|r| self.gradient.as_ref().map_or(r.swatch.row_h(), Strip::row_h)).sum();
        let rows_h = rows_h + if self.no_data { LEGEND_ROW_H } else { 0.0 };
        LEGEND_PADDING + self.head_h(font_md) + rows_h + LEGEND_PADDING
    }
}


/// One row's label on a continuous legend: the value as the reader was given
/// it. For a temporal column that is a date — `fmt_value` would render epoch
/// seconds as "1.7B", a number that is true and useless. A legend row stands
/// alone, with no neighbors to borrow context from, so it gets the full
/// self-contained ISO form rather than an axis tick's `Mar 4`.
///
/// A key whose binding states `decimals`, `short` or `percent` writes its rows
/// that way (`NumberFormat::key`); one that states nothing keeps `fmt_value`,
/// at the precision of `largest`, the key's largest row (`largest_of`).
fn continuous_label(df: &DataFrame, field: &str, v: f64, format: &NumberFormat,
                    largest: f64) -> String {
    match df.time_unit(field) {
        Some(unit) => crate::time::fmt_moment(v, unit),
        None if format.is_stated() => format.key(v),
        None => fmt_value(v, largest),
    }
}

/// How a key over `field` on `channel` writes its numbers: the first binding of
/// the column that states a format, anywhere in the plot. One column on `size`
/// and `opacity` is one key (F9), so a format stated on either is the key's;
/// `legality` refuses two bindings of one key that state different ones.
fn key_format(spec: &PlotSpec, channel: &Channel, field: &str) -> NumberFormat {
    let channels: &[Channel] = match channel {
        Channel::Size | Channel::Opacity => &[Channel::Size, Channel::Opacity],
        _ => std::slice::from_ref(channel),
    };
    channels.iter()
        .flat_map(|ch| spec.channels.get(ch).into_iter()
            .chain(spec.layers.iter().filter_map(move |l| l.encodings.get(ch))))
        .filter(|d| d.field == field)
        .map(|d| NumberFormat::of(Some(d)))
        .find(NumberFormat::is_stated)
        .unwrap_or_default()
}

/// Whether the plot draws the key of `column` on `channel`.
///
/// A key belongs to the column, not to one layer's binding of it: every layer
/// that colors by a column reads that column's one scale, and one key decodes it
/// (ruled 2026-12-12; until then a key belonged to the channel). So a single
/// `legend = FALSE` on any binding of the column leaves its key out, and the
/// other bindings saying nothing do not bring it back — the direct-label
/// sentence colors its lines and its labels by one column and should need to say
/// so once. Another column's key is its own. A binding that says `legend = TRUE`
/// beside one that says `FALSE` is the contradiction `legality::check_legend`
/// refuses, so it never reaches here.
fn keyed(spec: &PlotSpec, channel: &Channel, column: &str) -> bool {
    !spec.channels.get(channel).into_iter()
        .chain(spec.layers.iter().filter_map(|l| l.encodings.get(channel)))
        .any(|d| d.field == column && d.hides_legend())
}

/// **A layer the color legend does not describe is drawn in neutral ink** (spec
/// §7). A plot with a color legend gives each hue a meaning, and a layer that maps
/// no color was drawn in the palette's first one: a `smooth` curve over points
/// colored by continent was stroked in the legend's color for Asia, and read as
/// Asia's trend though it was fitted to every country.
///
/// So when some layer maps `color` and the legend is kept, or colors itself by a
/// measure (a density's cells, a contour's levels), each layer with neither a
/// `color` mapping nor a set color is given [`NEUTRAL_INK`] as its set color,
/// which every mark's drawing honors. A plot with no color legend keeps the
/// default ink, a set color is never replaced, and `text` keeps its own ink.
/// So does a flow's slot: its default is white inside a black line, which is in
/// no palette and cannot be read as a category, and the neutral ink put in its
/// place drew every slot dark gray beside a legend of the bands' colors, with
/// the names' ink unreadable on it (2026-10-03).
/// Runs on the renderer's resolved copy of the spec, so nothing the author wrote
/// changes.
pub(crate) fn neutral_beside_a_color_guide(spec: &mut PlotSpec) {
    land_under_marks(spec);
    let guided = spec.layers.iter().any(|l| {
        crate::legality::color_column(spec, l).is_some_and(|c| keyed(spec, &Channel::Color, c))
    });
    if !guided {
        return;
    }
    for layer in spec.layers.iter_mut() {
        let described = layer.encodings.contains_key(&Channel::Color)
            || layer.style.color.is_some()
            || crate::legality::color_measure(layer).is_some()
            || layer.mark == Mark::Text
            || (layer.mark == Mark::Zone
                && layer.transforms.contains(&crate::ir::Transform::Flow));
        if !described {
            layer.style.color = Some(NEUTRAL_INK.to_string());
        }
    }
}

/// **Countries drawn with something else are land** (ruled 2026-12-23). A `zone` that
/// fills each `group` on a map or a globe is the ground the other layers stand on, and
/// it was drawn as one of them: beside a color legend it took [`NEUTRAL_INK`], nearly
/// black under the points, and with no legend it took the points' own blue. So when it
/// says nothing with a color, a texture or an opacity, it is drawn in [`LAND`]. Alone on
/// its plot it is the plot, and keeps the default ink.
fn land_under_marks(spec: &mut PlotSpec) {
    let on_earth = matches!(spec.coord, crate::ir::CoordSpace::Map(_) | crate::ir::CoordSpace::Globe(_));
    if !on_earth || spec.layers.len() < 2 {
        return;
    }
    for layer in spec.layers.iter_mut().filter(|l| l.mark == Mark::Zone && l.encodings.contains_key(&Channel::Group)) {
        let plain = layer.encodings.keys().all(|c| matches!(c, Channel::X | Channel::Y | Channel::Group));
        if plain && layer.style.color.is_none() && layer.style.opacity.is_none() {
            layer.style.color = Some(LAND.to_string());
        }
    }
}

/// Collect one LegendBox per active channel (color → shape → size), in that order.
///
/// `eff` is the per-layer frame *after* transforms, parallel to `spec.layers`. Every
/// legend here reads the raw table, which is right for a binding that names a column
/// the user has — and wrong for the one channel whose column the engine invents. A
/// 2-D `bin` measures each cell by its count and puts that measurement on `color`, so
/// its legend can only be built from the transformed frame.
///
/// A channel whose key was turned off (`legend = FALSE`, see [`keyed`]) is skipped
/// here and nowhere else: it still maps, so the marks and the color map are
/// untouched, and with no box to hold the panel gives the room back to the data.
pub(crate) fn collect_legends(
    ctx: &RenderContext<'_>, color_maps: &ColorMaps, ramps: &[Vec<String>], eff: &[DataFrame],
    // What each layer's marks were drawn by (`Whole`): a key decodes the fit
    // its marks used, not a second fit of its own over a different frame.
    wholes: &[Whole<'_>],
) -> Vec<LegendBox> {
    let mut boxes = Vec::new();
    // The channels each box decodes, in step with `boxes`: one, or two when a
    // key carries a second channel mapping the same column. Read at the end for
    // the name written for the legend.
    let mut decodes: Vec<Vec<Channel>> = Vec::new();
    // The column each box decodes, in step with `boxes`: what the name written
    // for a legend is looked up by (`legality::legend_name`).
    let mut columns: Vec<String> = Vec::new();
    let spec = ctx.spec;

    // **A legend for each column** (ruled 2026-12-12). Each loop below draws one
    // key for every column its channel maps, in layer order, and skips a column it
    // has keyed already; until this ruling each drew the first column's key and
    // stopped, since a second column was refused.
    let mut keyed_color: Vec<String> = Vec::new();
    let mut color_classes: Vec<ColorClasses> = Vec::new();

    // Color legend (categorical string column)
    for layer in spec.layers.iter() {
        let Some(def) = layer.encodings.get(&Channel::Color) else { continue };
        if keyed_color.contains(&def.field) || !keyed(spec, &Channel::Color, &def.field) {
            continue;
        }
        let color_map = color_maps.column(&def.field);
        // **The direction `cumulative` writes** (2026-11-06) is in no table: its key
        // lists the two written categories in their declared order, those the plot
        // colored. A table with its own `direction` keys it as any column.
        if crate::transform::accumulates(&layer.transforms)
            && def.field == crate::transform::DIRECTION
            && ctx.resolve_data(&layer.data).is_some_and(|df| df.str_col(&def.field).is_none())
        {
            let rows: Vec<LegendRow> = crate::transform::DIRECTIONS.iter()
                .filter_map(|label| {
                    let color = color_map.get(*label)?.clone();
                    Some(LegendRow { label: label.to_string(), swatch: LegendSwatch::ColorRect(color) })
                })
                .collect();
            if !rows.is_empty() {
                boxes.push(LegendBox { title: auto_label(&def.field), heading: None, key_of: None, rows, gradient: None, no_data: false,
                                       opacity: layer.style.opacity });
                decodes.push(vec![Channel::Color]);
                columns.push(def.field.clone());
                keyed_color.push(def.field.clone());
            }
            continue;
        }
        let Some(df)  = ctx.resolve_data(&layer.data)        else { continue };
        if df.str_col(&def.field).is_none() { continue }
        // If `pattern` or `shape` maps the same column, its legend already shows each
        // category's hue *and* its texture or glyph — a complete key — so a separate
        // color legend would just repeat it. Suppress the duplicate (the redundant-
        // encoding merge): the other legend becomes the one key, which is exactly
        // what a colorblind reader needs. `shape` joined `pattern` here late: the
        // engine calls a mapped `pattern` `shape`'s twin, and the twin merged while
        // `shape` drew a key of colored squares above a second one of gray glyphs,
        // both titled with the one column.
        //
        // Only a key that is drawn can absorb this one. With `shape(g, legend =
        // FALSE)` there is no glyph key to carry the hues, so the color key stands
        // on its own again rather than vanishing with the key it was merged into.
        if spec.layers.iter().any(|l| [Channel::Pattern, Channel::Shape]
            .iter()
            .any(|ch| keyed(spec, ch, &def.field) && l.encodings.get(ch).is_some_and(|p| p.field == def.field)))
        {
            keyed_color.push(def.field.clone());
            continue;
        }
        // Only the categories the plot colored. The map is built from the drawn
        // frames, so a category whose rows a transform dropped has no color, and
        // the key used to list it anyway in the first palette color: a `flow` that
        // left out Crew's rows for a missing stage keyed "Crew" in 1st class's blue
        // over bands that never drew it.
        //
        // Every table whose layer colors by this column, joined in layer order as the
        // map joined them. Read from the first table alone, a second table's
        // categories were colored and never keyed: four colors under a key of two.
        let mut labels: Vec<String> = Vec::new();
        for other in &spec.layers {
            if other.encodings.get(&Channel::Color).map_or(true, |d| d.field != def.field) { continue }
            let Some(table) = ctx.resolve_data(&other.data) else { continue };
            for label in categories_across(&[table], &def.field) {
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
        }
        let rows: Vec<LegendRow> = labels.into_iter()
            .filter_map(|label| {
                let color = color_map.get(label.as_str())?.clone();
                Some(LegendRow { label, swatch: LegendSwatch::ColorRect(color) })
            })
            .collect();
        let blank = spec.layers.iter().enumerate().any(|(i, l)|
            l.encodings.get(&Channel::Color).is_some_and(|d| d.field == def.field) && has_no_data(l, eff.get(i), &def.field));
        let rows: Vec<LegendRow> = rows.into_iter().chain(blank.then(no_data_row)).collect();
        if !rows.is_empty() {
            boxes.push(LegendBox { title: auto_label(&def.field), heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: layer.style.opacity });
            decodes.push(vec![Channel::Color]);
            columns.push(def.field.clone());
            keyed_color.push(def.field.clone());
        }
    }

    // Color legend (numeric column — a continuous strip, labeled min/mid/max)
    //
    // Drawn as the whole ramp rather than three sampled swatches: three
    // swatches under-describe a multi-hue ramp like viridis, where the reader
    // cannot guess what sits between the stops. `size` and `opacity` change in
    // one direction, small to large and faint to solid, so the reader can, and
    // they are sampled — same rule, different shapes.
    for (i, layer) in spec.layers.iter().enumerate() {
        // One strip for each column of numbers, the column a ring's level is a
        // value of included (`legality::color_column`), and none for a column
        // keyed above or whose key was turned off.
        let Some(column) = crate::legality::color_column(spec, layer) else { continue };
        if keyed_color.iter().any(|c| c == column) || !keyed(spec, &Channel::Color, column) {
            continue;
        }
        // A two-dimensional reading measures itself by a column no binding named —
        // a cell's count or density, a ring's level — so its key is the one that has
        // to look past the raw table: the column exists only downstream of the
        // transform. Every other legend keeps reading what the user actually bound,
        // which is what the raw table is right for.
        // Asked of `field_measure`, which follows the *geometry* rather than the mark:
        // rings are measured by the level they were cut at whether a `path` strokes
        // them or a `zone` fills them, cells by what was tallied or estimated in each.
        // Deriving it here instead is how a banded zone briefly drew no legend at all
        // — this looked up `density`, the banded frame publishes `level`, and a
        // missing column silently skipped the key. The panel then took the width the
        // legend would have used, so the two readings of one sentence did not even
        // line up on the page.
        let synthesized = crate::legality::color_measure(layer);
        let def = layer.encodings.get(&Channel::Color);
        let field = match (def, synthesized) {
            (Some(d), _) => d.field.as_str(),
            (None, Some(f)) => f,
            (None, None) => continue,
        };
        // **Which frame holds the numbers this key decodes**, and the rule is *is the
        // color column this layer's own measurement* — not *is its name synthesized*,
        // which is the same question only for the four transforms that invent one.
        // The five that reduce a column the reader named rewrite it in place, so the
        // raw table still has that column with every original row in it: reading the
        // domain there drew a heatmap of cell means beside a key spanning the raw
        // column's range, fills self-consistent under a legend that decoded them
        // wrongly. `color_is_the_measurement` covers both halves (spec §5).
        // A column the layer's transform writes is read from the rows the marks
        // were drawn from too, a layout's `degree` among them: looked for in the
        // table, `color(degree)` found nothing there and drew no key at all.
        let table = ctx.resolve_data(&layer.data);
        let src = if crate::legality::color_is_the_measurement(spec, layer)
            || crate::legality::names_a_written_column(spec, layer, table, &Channel::Color, field)
        {
            eff.get(i)
        } else {
            table
        };
        let Some(df)  = src                  else { continue };
        let Some(col) = df.measured_col(field)  else { continue };
        let no_data = spec.layers.iter().enumerate().any(|(i, l)|
            crate::legality::color_column(spec, l) == Some(column) && has_no_data(l, eff.get(i), field));
        // No region has a value: there is no scale to show, only what the gray means.
        if no_data && !col.iter().any(|v| v.is_finite()) {
            boxes.push(LegendBox { title: auto_label(field), heading: None, key_of: None, rows: vec![no_data_row()],
                                   gradient: None, no_data: false, opacity: None });
            decodes.push(vec![Channel::Color]);
            columns.push(column.to_string());
            keyed_color.push(column.to_string());
            continue;
        }
        let sc = drawn_scale(wholes.get(i), &Channel::Color, df, col, field, def);
        let ramp = &ramps[i];
        let stops: Vec<&str> = ramp.iter().map(String::as_str).collect();
        // Largest at the top, so the strip runs the way the axis does.
        //
        // The middle row is the value at *half way along the scale*, which on a
        // log ramp is the geometric mean — the arithmetic one would name a
        // color the strip does not paint there.
        // **A ring is a level, not an amount**, so its key is one swatch per ring.
        // `depth` counts the levels of a hierarchy, 1 for the top, and nothing sits
        // between two of them: the sunburst fills each ring with one flat color, and
        // a strip beside it would claim values the plot never draws. The swatches
        // run in the levels' order and take each ring's own fill off the same scale.
        // The column stays a number, because it is also the ring's place on the
        // radius, where `y(depth, limits = …)` hollows out the middle.
        if layer.transforms.contains(&crate::ir::Transform::Partition)
            && field == crate::transform::NODE_DEPTH
            && sc.classes().is_none()
        {
            let mut rings: Vec<f64> = col.iter().copied().filter(|v| v.is_finite()).collect();
            rings.sort_by(|a, b| a.total_cmp(b));
            rings.dedup();
            let format = key_format(spec, &Channel::Color, field);
            let largest = largest_of(rings.iter().copied());
            let rows = rings.iter().map(|&v| LegendRow {
                label: continuous_label(df, field, v, &format, largest),
                swatch: LegendSwatch::ColorRect(ramp_at(&stops, sc.fraction(v))),
            }).collect();
            boxes.push(LegendBox { title: auto_label(field), heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: None });
            decodes.push(vec![Channel::Color]);
            columns.push(column.to_string());
            keyed_color.push(column.to_string());
            continue;
        }
        let format = key_format(spec, &Channel::Color, field);
        let (rows, strip) = match sc.classes() {
            // In classes: the strip in steps, with each cut's value where the color
            // changes, largest at the top as in the smooth strip.
            Some(classes) => {
                let colors: Vec<String> = (0..classes.count())
                    .map(|c| ramp_at(&stops, sc.turn(classes.place(c)))).collect();
                let rows = class_labels(df, field, &sc, classes, &format).into_iter().rev()
                    .map(|label| LegendRow { label, swatch: LegendSwatch::ColorRect(String::new()) })
                    .collect();
                color_classes.push(ColorClasses {
                    at: boxes.len(), column: column.to_string(),
                    ranges: class_ranges(df, field, &sc, classes, &format),
                    colors: colors.clone(), solid: step_opacity(layer),
                });
                (rows, Some(Strip::Steps(colors, step_opacity(layer))))
            }
            None => {
                let at = key_stops(&sc, col, [1.0, 0.5, 0.0]);
                let one_value = at.len() == 1;
                let largest = largest_of(at.iter().map(|&(v, _, _)| v));
                let rows = at.into_iter().map(|(v, f, past)| LegendRow {
                    label: format!("{past}{}", continuous_label(df, field, v, &format, largest)),
                    swatch: LegendSwatch::ColorRect(ramp_at(&stops, f)),
                }).collect();
                // The strip runs from the smallest value at the bottom to the largest
                // at the top, as its labels do; on a reversed scale its colors run
                // the other way, so it is read upside down.
                // One value has one color, so no strip runs beside it.
                let strip = (!one_value).then(|| {
                    let mut strip = crate::render::palette::strip_stops(&stops);
                    if sc.turn(0.0) > 0.5 { strip.reverse() }
                    Strip::Ramp(strip)
                });
                (rows, strip)
            }
        };
        // A mark that measures by color carries its share here, where a bar carries
        // it on its axis (F2): `zone * sum * proportion + color(n)` is read as
        // shares, and the key said N over them.
        let title = if crate::transform::shares_a_statistic(&layer.transforms)
            && crate::legality::has_no_measure_axis(&layer.mark)
        {
            "Proportion".to_string()
        } else {
            auto_label(field)
        };
        boxes.push(LegendBox {
            title,
            heading: None, key_of: None,
            rows,
            gradient: strip,
            no_data,
            opacity: None,
        });
        decodes.push(vec![Channel::Color]);
        columns.push(column.to_string());
        keyed_color.push(column.to_string());
    }

    // Shape legend (categorical string column)
    let mut keyed_shape: Vec<String> = Vec::new();
    for (i, layer) in spec.layers.iter().enumerate() {
        let Some(def) = layer.encodings.get(&Channel::Shape) else { continue };
        if keyed_shape.contains(&def.field) || !keyed(spec, &Channel::Shape, &def.field) {
            continue;
        }
        let Some(df)  = ctx.resolve_data(&layer.data)        else { continue };
        if df.str_col(&def.field).is_none() { continue }
        // Colored to match the mark when `color` maps the same column, the way the
        // pattern legend below is: then this is the one key for both channels.
        //
        // Not when the color key was turned off. The merged key *is* the color key
        // as well as this one, so leaving its hues in would decode the channel the
        // author asked not to have decoded, and `color(g, legend = FALSE)` beside a
        // `shape(g)` would change nothing on the page. The glyphs go back to the
        // neutral ink a shape key has when color maps nothing.
        let colored = keyed(spec, &Channel::Color, &def.field) && spec.layers.iter().any(|l|
            l.encodings.get(&Channel::Color).is_some_and(|c| c.field == def.field));
        let color_map = color_maps.column(&def.field);
        // The marks' own table (`ShapeTable`), so `values` decodes as it draws.
        let cats = drawn_categories(wholes.get(i), df, &def.field);
        let table = ShapeTable::of(Some(def), &cats);
        let rows: Vec<LegendRow> = cats.into_iter()
            .map(|label| {
                let color = colored.then(|| color_map.get(&label).cloned()
                    .unwrap_or_else(|| PALETTE_GOG[0].to_string()));
                let kind = table.kind(&label);
                LegendRow { label, swatch: LegendSwatch::ShapeMark(kind, color) }
            })
            .collect();
        if !rows.is_empty() {
            boxes.push(LegendBox { title: auto_label(&def.field), heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: layer.style.opacity });
            // The one key for both when `color` maps the same column, so either
            // channel's written name names it.
            decodes.push(if colored { vec![Channel::Shape, Channel::Color] } else { vec![Channel::Shape] });
            columns.push(def.field.clone());
            keyed_shape.push(def.field.clone());
        }
    }

    // Pattern legend (categorical) — the mapped `pattern` channel (spec §5),
    // `shape`'s twin one geometry class over: on a fill mark each category is a
    // texture swatch, on a stroke a dashed sample. Colored to match the mark — the
    // category's hue when `color` maps the same column (the redundant, colorblind-
    // safe encoding), else the default. This legend is what lets a texture-mapped
    // plot be read without relying on hue.
    //
    // With the color key turned off the swatches take the default, as if `color`
    // mapped nothing: the reason is the shape key's, one geometry class over.
    let mut keyed_pattern: Vec<String> = Vec::new();
    for (i, layer) in spec.layers.iter().enumerate() {
        let Some(def) = layer.encodings.get(&Channel::Pattern) else { continue };
        if keyed_pattern.contains(&def.field) || !keyed(spec, &Channel::Pattern, &def.field) {
            continue;
        }
        let Some(df)  = ctx.resolve_data(&layer.data)          else { continue };
        if df.str_col(&def.field).is_none() { continue }
        // A dash on every stroke, read off the one statement of which marks are
        // strokes (`legality::texture_of`). A hand-typed list here named three of
        // the six, so a mapped `pattern` on a `path` or a `rule` was decoded by
        // hatched squares under lines drawn dashed.
        let stroke = crate::legality::texture_of(&layer.mark)
            == Some(crate::legality::Texture::Dash);
        // The hue a swatch takes. When `color` maps this same column, the category's
        // own hue (the redundant encoding). When it maps another column, neutral
        // ink, the shape key's: a textured key in one of the other column's hues
        // claims an association that is not there, and `color(sex) +
        // pattern(survived)` keyed "Survived" in Male's blue, the first hue, since
        // the map knew no "No" or "Yes". When `color` maps nothing, the one ink
        // the marks are drawn in: a set color, the neutral ink a layer gets beside
        // a color legend (`neutral_beside_a_color_guide`), else the default. Keyed
        // in the default alone, bars set to firebrick were decoded by blue swatches.
        let same = keyed(spec, &Channel::Color, &def.field) && spec.layers.iter().any(|l|
            l.encodings.get(&Channel::Color).is_some_and(|c| c.field == def.field));
        let color_map = color_maps.column(&def.field);
        let other = spec.layers.iter().any(|l|
            l.encodings.get(&Channel::Color).is_some_and(|c| c.field != def.field));
        // The marks' own table (`PatternTable`), so `values` decodes as it draws.
        let cats = drawn_categories(wholes.get(i), df, &def.field);
        let table = PatternTable::of(Some(def), &cats);
        let rows: Vec<LegendRow> = cats.into_iter()
            .map(|label| {
                let color = match (same, other) {
                    (true, _) => color_map.get(&label).cloned()
                        .unwrap_or_else(|| PALETTE_GOG[0].to_string()),
                    (false, true) => NEUTRAL_INK.to_string(),
                    (false, false) => layer.style.color.as_deref().map(esc)
                        .unwrap_or_else(|| PALETTE_GOG[0].to_string()),
                };
                let swatch = if stroke {
                    LegendSwatch::PatternStroke { dash: table.dash(&label), color }
                } else {
                    LegendSwatch::PatternFill { texture: table.fill_texture(&label), color }
                };
                LegendRow { label, swatch }
            })
            .collect();
        if !rows.is_empty() {
            boxes.push(LegendBox { title: auto_label(&def.field), heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: layer.style.opacity });
            decodes.push(if same { vec![Channel::Pattern, Channel::Color] } else { vec![Channel::Pattern] });
            columns.push(def.field.clone());
            keyed_pattern.push(def.field.clone());
        }
    }

    // Size legend (numeric column — show min / mid / max, or each class)
    let mut keyed_size: Vec<String> = Vec::new();
    for (i, layer) in spec.layers.iter().enumerate() {
        let Some(def) = layer.encodings.get(&Channel::Size) else { continue };
        if keyed_size.contains(&def.field) || !keyed(spec, &Channel::Size, &def.field) {
            continue;
        }
        let Some((df, col)) = key_source(ctx, layer, wholes.get(i), &Channel::Size, &def.field) else { continue };
        let sc = drawn_scale(wholes.get(i), &Channel::Size, df, col, &def.field, Some(def));
        let format = key_format(spec, &Channel::Size, &def.field);
        // Every layer sized by this column is decoded here, each by its own glyph.
        let glyphs = key_glyphs(ctx, &Channel::Size, &def.field);
        let rows = sampled_rows(df, &def.field, col, &sc, &format, |f| size_key(&glyphs, f));
        keyed_size.push(def.field.clone());
        if let Some((at, rows)) = color_classes.iter()
            .find_map(|c| c.joined(spec, &Channel::Size, &def.field, &rows).map(|rows| (c.at, rows)))
        {
            boxes[at].take_keys(rows);
            decodes[at].push(Channel::Size);
            continue;
        }
        boxes.push(LegendBox { title: auto_label(&def.field), heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: None });
        decodes.push(vec![Channel::Size]);
        columns.push(def.field.clone());
    }

    // Opacity legend (numeric column — show min / mid / max, or each class),
    // mirroring size.
    let mut keyed_opacity: Vec<String> = Vec::new();
    for (i, layer) in spec.layers.iter().enumerate() {
        let Some(def) = layer.encodings.get(&Channel::Opacity) else { continue };
        if keyed_opacity.contains(&def.field) || !keyed(spec, &Channel::Opacity, &def.field) {
            continue;
        }
        keyed_opacity.push(def.field.clone());
        let Some((df, col)) = key_source(ctx, layer, wholes.get(i), &Channel::Opacity, &def.field) else { continue };
        let sc = drawn_scale(wholes.get(i), &Channel::Opacity, df, col, &def.field, Some(def));
        let format = key_format(spec, &Channel::Opacity, &def.field);
        let glyphs = key_glyphs(ctx, &Channel::Opacity, &def.field);
        let rows = sampled_rows(df, &def.field, col, &sc, &format, |f| opacity_key(&glyphs, f));
        // **One column on `size` and `opacity` is one key** (ruled 2026-10-11, the
        // consistency audit's F9), as one category on `color` and `shape` is: two
        // keys under one title, each with the same three values, read as two
        // columns that share a name. Merged when the size key reads the same
        // column at the same three values, so each circle is drawn as the mark is.
        //
        // **A color ramp is not merged into the circles** (ruled the same day,
        // reversing an option first chosen from a drawn pair): a ramp is
        // shown as a strip because a reader can picture the sizes between three
        // circles and cannot picture the colors between three swatches, which
        // `channels.qmd` states as the legend rule. Three colored circles would break
        // it (on `viridis` a point's color matched none of them), so `color` with
        // `size` keeps its strip beside the size key. In classes nothing lies between
        // two swatches, so there the three do share one key ([`ColorClasses`]).
        let title = auto_label(&def.field);
        let colored = color_classes.iter()
            .find_map(|c| c.joined(spec, &Channel::Opacity, &def.field, &rows).map(|rows| (c.at, rows)));
        // A color strip that no size has joined yet takes the opacity keys whole.
        if let Some((at, inked)) = &colored {
            if boxes[*at].gradient.is_some() {
                boxes[*at].take_keys(inked.clone());
                decodes[*at].push(Channel::Opacity);
                continue;
            }
        }
        // A stroke's two keys merge the same way, into one line at each width
        // and opacity.
        // An overlay merges part by part, each part with its own mark's opacity.
        // A size key in a color's classes takes it when the opacity is cut there too.
        let merged = boxes.iter().enumerate().position(|(i, b)| b.title == title
            && b.rows.len() == rows.len()
            && (colored.as_ref().is_some_and(|(at, _)| *at == i)
                || !color_classes.iter().any(|c| c.at == i))
            && b.rows.iter().zip(&rows).all(|(s, o)| s.label == o.label
                && merge_size_opacity(&s.swatch, &o.swatch).is_some()));
        if let Some(at) = merged {
            for (s, o) in boxes[at].rows.iter_mut().zip(&rows) {
                if let Some(m) = merge_size_opacity(&s.swatch, &o.swatch) {
                    s.swatch = m;
                }
            }
            decodes[at].push(Channel::Opacity);
            continue;
        }
        boxes.push(LegendBox { title, heading: None, key_of: None, rows, gradient: None, no_data: false, opacity: None });
        decodes.push(vec![Channel::Opacity]);
        columns.push(def.field.clone());
    }

    // **The name written for a legend replaces the column's** (ruled
    // 2026-12-04), `color_label()` as `x_label()` names an axis. Set last, after
    // every merge above has compared the column's names, so naming a legend
    // never changes which keys are drawn together. A key carrying two channels
    // takes the name written for either; two different names for one key are
    // refused before anything is drawn (`legality::check_legend_labels`).
    //
    // **Each legend's own name** (ruled 2026-12-12): one written after the mark of
    // a layer that maps the column, else the plot's when the plot draws one key
    // for the channel (`legality::legend_name`).
    debug_assert_eq!(boxes.len(), decodes.len());
    debug_assert_eq!(boxes.len(), columns.len());
    for ((b, channels), column) in boxes.iter_mut().zip(&decodes).zip(&columns) {
        b.heading = channels.iter()
            .find_map(|c| crate::legality::legend_name(spec, c, column))
            .map(str::to_string);
        b.key_of = channels.first().map(|c| (c.clone(), column.clone()));
    }

    boxes
}

/// The scale a key decodes: the one its layer's marks were drawn by, or the
/// table's own column when the layer drew no rows to fit one over.
/// The value a continuous key shows at fraction `f` of its scale, and the
/// fraction it is drawn at (decided 2026-11-13).
///
/// The two ends are the column's own. A middle that falls between two whole
/// numbers, in a column that holds only whole numbers (a year, a count), is
/// rounded to the nearest one and drawn at that value's own place, so the key
/// never names a value such a column cannot hold: years 1952 to 2007 key their
/// middle as 1980, not 1979.5. A size or an opacity key draws it exactly there;
/// a color strip's labels sit at fixed rows, so its middle label stays within a
/// pixel of its place on the strip.
///
/// `f` is in the values' order, so a key lists its values the same way on a
/// reversed scale; the fraction returned is where the swatch is drawn
/// ([`ChannelScale::turn`]), so on a reversed scale the largest value takes the
/// first color.
fn key_stop(sc: &ChannelScale, col: &[f64], f: f64) -> (f64, f64) {
    let v = sc.value_at(f);
    let whole = col.iter().filter(|x| x.is_finite()).all(|x| x.fract() == 0.0);
    if f > 0.0 && f < 1.0 && whole && v.is_finite() && v.fract() != 0.0 {
        let r = v.round();
        let at = sc.fraction(r);
        if at.is_finite() {
            return (r, at);
        }
    }
    (v, sc.turn(f))
}

/// A key's rows at the given fractions, or one row when the scale holds one value.
///
/// **A key of one value prints it once** (ruled 2026-12-07). `bar * count +
/// x(class) + color(count)` on `titanic` counts 8 rows in every class, and the
/// key read 8, 8 and 8, three swatches of three colors for one value, while every
/// bar took one color. With one value the marks all take the scale's low end, so
/// the one row takes that swatch.
///
/// **An end that a value passed is marked `≤` or `≥`** (ruled 2026-12-22), the
/// third of each row: with `outside = "end"` that end's color stands for the values
/// past it as well, and a bare 75 would say each of them is 75. An end no value
/// passed is written plainly, since nothing there is drawn away from its value.
fn key_stops(sc: &ChannelScale, col: &[f64], fracs: [f64; 3]) -> Vec<(f64, f64, &'static str)> {
    let [low, high] = sc.passed();
    let at: Vec<(f64, f64, &str)> = fracs.iter().map(|&f| {
        let (v, drawn) = key_stop(sc, col, f);
        let past = if low && f == 0.0 { "≤ " } else if high && f == 1.0 { "≥ " } else { "" };
        (v, drawn, past)
    }).collect();
    if at.iter().all(|&(v, _, _)| v == at[0].0) {
        let v = at[0].0;
        return vec![match (low, high) {
            (true, _) => (v, sc.turn(0.0), "≤ "),
            (_, true) => (v, sc.turn(1.0), "≥ "),
            _ => (v, sc.fraction(v), ""),
        }];
    }
    at
}

fn drawn_scale(
    whole: Option<&Whole<'_>>, channel: &Channel, df: &DataFrame, col: &[f64], field: &str,
    def: Option<&ChannelDef>,
) -> ChannelScale {
    match whole {
        Some(w) if w.has_numbers(field) => w.scale(channel, field, def),
        _ => crate::render::classes::scale(col, def, df.time_unit(field)),
    }
}

/// The value at each boundary of a scale in classes, from the low end up, as the
/// legend prints it: nothing at an end no one stated, and `≤` or `≥` before an end
/// that a value passed (`outside = "end"`), as in a smooth key.
///
/// **A cut is printed as the number it is.** A key abbreviates its values to a few
/// digits, which is right for the ends of a ramp and wrong here: 17250 printed as
/// 17.2K would name a cut 50 below the one the colors change at. So when any of them
/// would lose a digit, all of them are written out in full. A format the author
/// states is theirs, and is used as stated.
fn class_labels(
    df: &DataFrame, field: &str, sc: &ChannelScale, classes: &crate::scale::Classes, format: &NumberFormat,
) -> Vec<String> {
    let bounds = classes.bounds();
    let largest = largest_of(bounds.iter().flatten().copied());
    let abridged = df.time_unit(field).is_none() && !format.is_stated()
        && bounds.iter().flatten().any(|&v| !prints_whole(&fmt_value(v, largest), v));
    let [low, high] = sc.passed();
    let last = bounds.len() - 1;
    bounds.iter().enumerate().map(|(i, bound)| {
        let Some(v) = *bound else { return String::new() };
        let past = if low && i == 0 { "≤ " } else if high && i == last { "≥ " } else { "" };
        let value = match abridged {
            true => crate::render::number::fmt_label_num(v),
            false => continuous_label(df, field, v, format, largest),
        };
        format!("{past}{value}")
    }).collect()
}

/// The range of values each class holds, from the smallest class up, for a legend
/// that draws one swatch for each class: `10M to 100M` (ruled 2026-12-23). An open end
/// is written with a sign, `< 10M` and `≥ 100M`, and so is an end that a value passed
/// (`outside = "end"`), whose class holds the values past it too.
///
/// A value on a cut is in the class above it ([`Classes`]), so the last class's own end
/// is the one value a range includes at the top.
fn class_ranges(
    df: &DataFrame, field: &str, sc: &ChannelScale, classes: &crate::scale::Classes, format: &NumberFormat,
) -> Vec<String> {
    let ends = class_labels(df, field, sc, classes, format);
    let bounds = classes.bounds();
    let [low, high] = sc.passed();
    let last = classes.count() - 1;
    (0..=last).map(|c| {
        if c == 0 && (low || bounds[0].is_none()) {
            format!("< {}", ends[1])
        } else if c == last && (high || bounds[last + 1].is_none()) {
            format!("≥ {}", ends[last])
        } else {
            format!("{} to {}", ends[c], ends[c + 1])
        }
    }).collect()
}

/// The rows of a size or an opacity legend, smallest first: three samples of a smooth
/// scale, or every class of one in classes.
fn sampled_rows(
    df: &DataFrame, field: &str, col: &[f64], sc: &ChannelScale, format: &NumberFormat,
    swatch: impl Fn(f64) -> LegendSwatch,
) -> Vec<LegendRow> {
    if let Some(classes) = sc.classes() {
        return class_ranges(df, field, sc, classes, format).into_iter().enumerate()
            .map(|(c, label)| LegendRow { label, swatch: swatch(sc.turn(classes.place(c))) })
            .collect();
    }
    let at = key_stops(sc, col, [0.0, 0.5, 1.0]);
    let largest = largest_of(at.iter().map(|&(v, _, _)| v));
    at.into_iter().map(|(v, f, past)| LegendRow {
        label: format!("{past}{}", continuous_label(df, field, v, format, largest)),
        swatch: swatch(f),
    }).collect()
}

/// Whether a key's text for a number, as [`fmt_value`] writes it, still says exactly
/// that number.
fn prints_whole(text: &str, v: f64) -> bool {
    let (digits, times) = match text.char_indices().last() {
        Some((at, 'K')) => (&text[..at], 1e3),
        Some((at, 'M')) => (&text[..at], 1e6),
        Some((at, 'B')) => (&text[..at], 1e9),
        Some((at, 'T')) => (&text[..at], 1e12),
        _ => (text, 1.0),
    };
    digits.parse::<f64>().is_ok_and(|d| (d * times - v).abs() <= 1e-9 * v.abs())
}

/// How solid a legend's step is: as solid as the marks it decodes. A reader finds a
/// class by matching its color exactly, and a map's regions and a heatmap's cells are
/// drawn solid, so a step at a swatch's own opacity is paler than the cells it names.
fn step_opacity(layer: &Layer) -> f64 {
    layer.style.opacity.unwrap_or(match layer.mark {
        Mark::Point | Mark::Bar | Mark::Box | Mark::Area | Mark::Ribbon | Mark::Edge => OPACITY_DEFAULT,
        _ => 1.0,
    })
}

/// A filled swatch's opacity as written: the decoded layer's set opacity, or the
/// swatch's own 0.82, written as it always was so an unset key keeps its bytes.
fn swatch_opacity(set: Option<f64>) -> String {
    set.map(|o| format!("{o:.3}")).unwrap_or_else(|| "0.82".to_string())
}

/// The frame a numeric key reads its column from, for the labels' format: the
/// layer's table, or the frame its marks were drawn from when the table does not
/// hold the column. A layout's `degree` is made by the transform, so
/// `point * layout(from, to) + size(degree)` sized its nodes and drew no key.
///
/// **A column the transform writes is always read from the drawn frame**, even when
/// the table holds one by the same name (spec §8, the column rules' fourth): the
/// marks were sized by the transform's `degree`, and a key read off the table's
/// would decode numbers no node was drawn with.
fn key_source<'a>(
    ctx: &'a RenderContext<'a>, layer: &Layer, whole: Option<&'a Whole<'a>>,
    channel: &Channel, field: &str,
) -> Option<(&'a DataFrame, &'a [f64])> {
    let table = ctx.resolve_data(&layer.data);
    let drawn = || whole.and_then(|w| {
        w.unsplit.measured_col(field).map(|col| (w.unsplit, col.as_slice()))
    });
    if crate::legality::names_a_written_column(ctx.spec, layer, table, channel, field) {
        return drawn();
    }
    table.and_then(|df| df.float_col(field).map(|col| (df, col.as_slice()))).or_else(drawn)
}

/// The categories a key lists, in the order its layer's marks were assigned
/// them, or the table's own order when the layer's frames hold none.
fn drawn_categories(whole: Option<&Whole<'_>>, df: &DataFrame, field: &str) -> Vec<String> {
    match whole.map(|w| w.categories(field)) {
        Some(cats) if !cats.is_empty() => cats,
        _ => categories_across(&[df], field),
    }
}

/// Where one legend of a column is drawn, or why it is not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Placed {
    /// Drawn with its top at `y`, its rows at `squeeze` of their natural height
    /// (1.0 unless a gradient gave some up to fit).
    Drawn { y: f64, squeeze: f64 },
    /// Left out: it needs `need` px of height and `room` are left, both whole.
    Left { need: f64, room: f64 },
}

/// **Which legends of a column fit, and where** (ruled 2026-12-12): the keep
/// test of [`write_legends`] as a question with no drawing in it, so the
/// renderer can ask it before the panels are laid out. A legend left out for
/// height kept the width set aside for it, an empty band beside a narrower
/// panel: `color(country)` on 142 countries dropped its key and left 227 of
/// 800px blank. The width rule already gave its room back to the panels,
/// and the height rule now does the same, through this.
///
/// The legends stack from `top` down, each a [`LEGEND_BOX_GAP`] below the last
/// one drawn; a legend left out takes no room, so one below it may still fit.
pub(crate) fn place_column(boxes: &[LegendBox], fonts: (f64, f64), top: f64, bottom: f64) -> Vec<Placed> {
    let (font_sm, font_md) = fonts;
    let mut cur_y = top;
    boxes.iter().map(|lb| {
        // Everything in a box that is not rows: two paddings, the title, and
        // the gap above the separator. Fixed — shrinking a title to fit a panel
        // is how a legend becomes unreadable while still technically being
        // drawn. A legend whose name was left out has no title to hold.
        let head = lb.head_h(font_md);
        let overhead = LEGEND_PADDING + head + LEGEND_PADDING;
        let remaining = bottom - cur_y;
        let natural = lb.height(font_md);
        let natural_rows = (natural - overhead).max(1.0);
        let available_rows = remaining - overhead;

        // How far the rows may be compressed. A row still has to hold its own
        // label, and for a gradient that is all it holds, so the floor is the
        // text itself plus enough air to keep two labels apart.
        let min_row = estimate_cap_height(font_sm) + 6.0;
        let n_rows = (lb.rows.len().max(1) + usize::from(lb.no_data)) as f64;
        let squeezable = lb.gradient.is_some();
        let floor_rows = if squeezable { min_row * n_rows } else { natural_rows };

        // **Decided on whole pixels, the numbers the note prints** (ruled
        // 2026-12-04). Compared unrounded, a legend 0.6px short of its room was
        // left out under a note that it needed 137px and had room for 137, which
        // contradicts itself. A shortfall under a pixel reaches only into the
        // canvas's padding below `bottom`, where nobody can see it, so the legend
        // is drawn; one a whole pixel short is left out, and its note then always
        // shows a need larger than the room.
        let (need, room) = ((floor_rows + overhead).round(), remaining.round());
        if room < need {
            return Placed::Left { need, room };
        }
        // 1.0 whenever the legend fits, so nothing that fits today moves.
        let squeeze = if squeezable { (available_rows / natural_rows).min(1.0) } else { 1.0 };
        let y = cur_y;
        cur_y += overhead + natural_rows * squeeze + LEGEND_BOX_GAP;
        Placed::Drawn { y, squeeze }
    }).collect()
}

/// The note for a legend too tall for the room beside its plot.
///
/// Two ways out, the usable one first. A key with more entries than a plot has
/// height (142 countries need 2,877px) is turned off on its channel, which is
/// also the way to say it is not wanted; a taller plot is the way to keep it.
/// Only a plot composed into an arrangement hears that its room is a share of
/// the arrangement's.
pub(crate) fn legend_too_tall(lb: &LegendBox, need: f64, room: f64, composed: bool) -> Diagnostic {
    Diagnostic {
        kind: DiagnosticKind::Assumption,
        message: format!(
            "gog: the `{}` legend needs {need}px of height and there is room for {room}, so it \
             was left out and the panel takes the room. {}",
            lb.called(), ways_out(&[lb], "height", composed),
        ),
    }
}

/// How a note that left keys out ends: turn each off on the channel that names
/// it, which is also how to say it is not wanted, or give the plot more room
/// along `dimension` (`theme(width = )` or `theme(height = )`). A key that
/// decodes no channel the author wrote has no switch to name, and hears only the
/// second.
pub(crate) fn ways_out(boxes: &[&LegendBox], dimension: &str, composed: bool) -> String {
    let calls: Vec<String> = boxes.iter()
        .filter_map(|b| b.key_of.as_ref())
        .map(|(c, column)| format!("`{}({column})`", crate::legality::channel_name(c)))
        .collect();
    let them = if boxes.len() == 1 { "it" } else { "them" };
    let grow = format!("the plot more room with `theme({dimension} = )`{}", share_clause(composed));
    match calls.as_slice() {
        [] => format!("Give {grow}."),
        [one] => format!("Set `legend` to false in {one} to leave {them} out without this note, or give {grow}."),
        [init @ .., last] => format!(
            "Set `legend` to false in {} and {last} to leave {them} out without this note, or give {grow}.",
            init.join(", "),
        ),
    }
}

/// What a note asking for more room adds when the plot is one cell of an
/// arrangement, and nothing when it is drawn alone.
pub(crate) fn share_clause(composed: bool) -> &'static str {
    match composed {
        true => ", which here is a share of the arrangement, so the other plots have to give \
                 some up",
        false => "",
    }
}

/// Draw the legend panel to the right of the plot area.
///
/// A free function taking the font sizes rather than a method: the only thing
/// it ever wanted from the renderer was three numbers.
///
/// **A short panel squeezes the strip; it does not spill out of the box.** This
/// used to clamp the box's background to the room left (`.min(remaining)`) and
/// then draw the rows at full size regardless, so any plot shorter than a
/// legend's natural height — about 188px for a gradient — drew its strip and
/// its bottom label *outside the box*, and often outside the image. It was
/// reachable from `theme(height = )` on any plot with any legend, and from every
/// composed page with more than two rows, since the page canvas is fixed and the
/// cells divide it. Found while composing six ramps into one figure, which put
/// six of them on one page at 200px a row.
///
/// The gradient is the case that can give: a strip is a strip at any length, so
/// its rows shrink to the room available. Swatch rows cannot — a 12px swatch in
/// a 6px row is the same defect one level down — so when they do not fit, the
/// legend is **not drawn and says so**. A key drawn outside the picture is not a
/// key, and silently omitting one is what §12 forbids; a remark is the third
/// option both of those refuse.
/// `bottom` is the lowest y a legend may occupy, which is the **canvas**, not
/// the panel: `top` places the stack level with the panel's top, but a legend
/// taller than the panel may run down into the margin the x axis labels live
/// beside, and always could. Measuring the room against the panel's foot
/// instead would drop legends that fit the image perfectly well.
///
/// `lx` is the stack's left edge: `LEGEND_PLOT_GAP` right of the panel for a
/// legend on the right, `LEGEND_EDGE` in from the canvas for one on the left.
/// The column is the same either way, which is what lets one routine draw both.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_legends(
    svg: &mut String, lx: f64, top: f64, boxes: &[LegendBox], fonts: (f64, f64),
    bottom: f64,
    // The figure paints nothing behind itself (a `transparent` background), so
    // the card each key sits on paints nothing either and keeps only its outline.
    see_through: bool,
    // One cell of an arrangement: a note that asks for more room says the room
    // is a share of the arrangement.
    composed: bool,
    remarks: &mut Vec<Diagnostic>,
) {
    let (font_sm, font_md) = fonts;
        let panel_w = boxes.iter()
            .map(|b| b.width(font_sm, font_md))
            .fold(0.0_f64, f64::max);

        let title_cap_h = estimate_cap_height(font_md);

        for (lb, placed) in boxes.iter().zip(place_column(boxes, fonts, top, bottom)) {
            let (cur_y, squeeze) = match placed {
                Placed::Drawn { y, squeeze } => (y, squeeze),
                Placed::Left { need, room } => {
                    remarks.push(legend_too_tall(lb, need, room, composed));
                    continue;
                }
            };
            let head = lb.head_h(font_md);
            let overhead = LEGEND_PADDING + head + LEGEND_PADDING;
            let natural_rows = (lb.height(font_md) - overhead).max(1.0);
            let strip_row_h = lb.gradient.as_ref().map_or(0.0, Strip::row_h) * squeeze;
            let box_h = overhead + natural_rows * squeeze;

            // Box background + border
            let card = if see_through { "none" } else { "white" };
            writeln!(svg,
                r##"  <rect x="{lx:.2}" y="{cur_y:.2}" width="{panel_w:.2}" height="{box_h:.2}" fill="{card}" stroke="#d2d2da" stroke-width="1" rx="4"/>"##,
            ).unwrap();

            // Title, and the separator under it, unless the name was left out.
            if head > 0.0 {
                let title_y = cur_y + LEGEND_PADDING + title_cap_h;
                writeln!(svg,
                    r##"  <text x="{tx:.2}" y="{title_y:.2}" font-family="system-ui,sans-serif" font-size="{fs}" font-weight="600" fill="#28283a">{title}</text>"##,
                    tx = lx + LEGEND_PADDING, fs = font_md, title = esc(lb.shown()),
                ).unwrap();
                let sep_y = title_y + 5.0;
                writeln!(svg,
                    r##"  <line x1="{lx:.2}" y1="{sep_y:.2}" x2="{x2:.2}" y2="{sep_y:.2}" stroke="#d2d2da" stroke-width="1"/>"##,
                    x2 = lx + panel_w,
                ).unwrap();
            }

            // Rows: 6px under the separator, which is 3px past the head's share
            // of the box, and the same 3px past the padding when there is none.
            let mut row_y = cur_y + LEGEND_PADDING + head + 3.0;
            let swatch_col_w = lb.swatch_col_w();
            let text_x = lx + LEGEND_PADDING + swatch_col_w + LEGEND_SWATCH_GAP;
            let swatch_cx = lx + LEGEND_PADDING + swatch_col_w / 2.0; // center of swatch column

            writeln!(svg,
                r##"  <g font-family="system-ui,sans-serif" font-size="{}" fill="#3c3c46">"##,
                font_sm
            ).unwrap();

            // A continuous color is drawn as one strip spanning all three
            // label rows, so the reader sees the scale itself rather than three
            // points on it. The labels below still print at their row centers,
            // which lines them up with the strip's ends and middle.
            if let Some(strip) = &lb.gradient {
                // Span center-of-first-row to center-of-last-row, so the strip's
                // ends line up with the labels that name them: the top of the
                // strip *is* the maximum, not half a row above it.
                let n = lb.rows.len().max(2) as f64;
                let strip_y = row_y + strip_row_h / 2.0;
                let strip_h = strip_row_h * (n - 1.0);
                let strip_w = LEGEND_SWATCH_W;
                let strip_x = swatch_cx - strip_w / 2.0;
                strip.write(svg, (strip_x, strip_y, strip_w, strip_h), false);
            }

            // Dedups any repeated (texture, color) tile across this box's swatches.
            let mut swatch_tex = FillTexture::new();
            for row in &lb.rows {
                // The strip already drew the swatch column for this box.
                if lb.gradient.is_some() {
                    let text_y = row_y + strip_row_h / 2.0 + estimate_cap_height(font_sm) / 2.0;
                    if !row.label.is_empty() {
                        writeln!(svg, r#"    <text x="{text_x:.2}" y="{text_y:.2}">{label}</text>"#,
                            label = esc(&row.label)).unwrap();
                    }
                    row_y += strip_row_h;
                    continue;
                }
                let row_h = row.swatch.row_h();
                let swatch_cy = row_y + row_h / 2.0;
                let text_y   = swatch_cy + estimate_cap_height(font_sm) / 2.0;

                write_swatch(svg, &row.swatch, swatch_cx, swatch_cy, lb.opacity, &mut swatch_tex);
                writeln!(svg, r#"    <text x="{text_x:.2}" y="{text_y:.2}">{label}</text>"#,
                    label = esc(&row.label)).unwrap();
                row_y += row_h;
            }
            if lb.no_data {
                let cy = row_y + LEGEND_ROW_H * squeeze / 2.0;
                write_swatch(svg, &LegendSwatch::ColorRect(LAND.to_string()), swatch_cx, cy, Some(1.0), &mut swatch_tex);
                writeln!(svg, r#"    <text x="{text_x:.2}" y="{:.2}">{NO_DATA}</text>"#,
                    cy + estimate_cap_height(font_sm) / 2.0).unwrap();
            }
            writeln!(svg, "  </g>").unwrap();
        }
    }

/// The id of a ramp's gradient.
///
/// It must be unique per gradient *content*, not per box. The book inlines many
/// SVGs into one HTML document, and SVG ids are document-global there: the first
/// definition wins for every reference on the page. The old geometry hash
/// collided the moment two plots shared a layout, and a viridis legend upstream
/// painted its colors into a white–navy strip downstream. Hashing the stops
/// instead means two ids only collide when the gradients are identical, the one
/// collision that cannot mislead. A strip laid across shares the id of an upright
/// one with the same stops, which is safe for a reason one level up: a plot keys
/// on one side only, and `svg::namespace_ids` prefixes every id with a hash of
/// the drawing it belongs to.
fn ramp_id(stops: &[String]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for c in stops {
        for b in c.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h = (h ^ 0xff).wrapping_mul(0x0100_0000_01b3);
    }
    format!("ramp{h:016x}")
}

/// A size key and an opacity key on one column, merged into one swatch: a circle
/// at each radius and opacity, a line at each width and opacity, and an overlay
/// part by part. `None` when the two do not pair.
fn merge_size_opacity(size: &LegendSwatch, opacity: &LegendSwatch) -> Option<LegendSwatch> {
    match (size, opacity) {
        (LegendSwatch::SizeCircle(r), LegendSwatch::OpacityRect(a)) =>
            Some(LegendSwatch::SizeOpacityCircle(*r, *a)),
        (LegendSwatch::SizeStroke(w), LegendSwatch::OpacityStroke(a)) =>
            Some(LegendSwatch::SizeOpacityStroke(*w, *a)),
        (LegendSwatch::Overlay(ss), LegendSwatch::Overlay(os)) if ss.len() == os.len() =>
            ss.iter().zip(os).map(|(s, o)| merge_size_opacity(s, o))
                .collect::<Option<Vec<_>>>().map(LegendSwatch::Overlay),
        (LegendSwatch::Inked { key, ink, solid }, o) => merge_size_opacity(key, o)
            .map(|key| LegendSwatch::Inked { key: Box::new(key), ink: ink.clone(), solid: *solid }),
        _ => None,
    }
}

/// One key's swatch, centered on (`cx`, `cy`). The same drawing whichever way the
/// legend is laid, so a key reads the same beside the plot as under it.
fn write_swatch(svg: &mut String, swatch: &LegendSwatch, cx: f64, cy: f64,
                opacity: Option<f64>, tex: &mut FillTexture) {
    write_key(svg, swatch, NEUTRAL_INK, None, cx, cy, opacity, tex);
}

/// A swatch in `ink`, and as solid as `solid` says when the key itself carries no
/// opacity: the neutral ink at a key's own opacity, or a class's color at the marks'
/// ([`LegendSwatch::Inked`]).
#[allow(clippy::too_many_arguments)]
fn write_key(svg: &mut String, swatch: &LegendSwatch, ink: &str, solid: Option<f64>,
             cx: f64, cy: f64, opacity: Option<f64>, tex: &mut FillTexture) {
    match swatch {
        LegendSwatch::Inked { key, ink, solid } =>
            write_key(svg, key, ink, Some(*solid), cx, cy, opacity, tex),
        LegendSwatch::Overlay(parts) => {
            for part in parts {
                write_key(svg, part, ink, solid, cx, cy, opacity, tex);
            }
        }
        LegendSwatch::ColorRect(color) => {
            let s = 6.0;
            writeln!(svg,
                r#"    <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{w:.2}" fill="{color}" fill-opacity="{o}" rx="2"/>"#,
                x = cx - s, y = cy - s, w = s * 2.0, o = swatch_opacity(opacity)
            ).unwrap();
        }
        LegendSwatch::ShapeMark(kind, color) => {
            let ink = color.as_deref().unwrap_or(ink);
            write_shape(svg, *kind, cx, cy, 5.5, ink, opacity.unwrap_or(OPACITY_DEFAULT), None);
        }
        LegendSwatch::OpacityRect(o) => {
            let s = 6.0;
            writeln!(svg,
                r##"    <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{w:.2}" fill="{ink}" fill-opacity="{o:.3}" rx="2"/>"##,
                x = cx - s, y = cy - s, w = s * 2.0
            ).unwrap();
        }
        LegendSwatch::SizeCircle(rad) => {
            writeln!(svg,
                r##"    <circle cx="{cx:.2}" cy="{cy:.2}" r="{rad:.2}" fill="{ink}" fill-opacity="{o}"/>"##,
                o = solid.map_or("0.60".to_string(), |o| format!("{o:.3}")),
            ).unwrap();
        }
        LegendSwatch::SizeOpacityCircle(rad, o) => {
            writeln!(svg,
                r##"    <circle cx="{cx:.2}" cy="{cy:.2}" r="{rad:.2}" fill="{ink}" fill-opacity="{o:.3}"/>"##,
            ).unwrap();
        }
        LegendSwatch::SizeText(px) | LegendSwatch::OpacityText(px) => {
            let (px, o) = match swatch {
                LegendSwatch::SizeText(_) => (*px, solid.unwrap_or(1.0)),
                _ => (OPACITY_TEXT_PX, *px),
            };
            writeln!(svg,
                r##"    <text x="{cx:.2}" y="{y:.2}" font-size="{px:.1}" text-anchor="middle" fill="{ink}" fill-opacity="{o:.3}">a</text>"##,
                y = cy + estimate_cap_height(px) / 2.0
            ).unwrap();
        }
        LegendSwatch::PatternFill { texture, color } => {
            // A hatched rect in the category's color — `solid` (index 0)
            // draws a plain fill. The thin outline keeps a faint hatch
            // legible in the small swatch.
            let s = 6.0;
            let fill = tex.fill(svg, Some(texture), color);
            writeln!(svg,
                r#"    <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{w:.2}" fill="{fill}" fill-opacity="{o}" stroke="{color}" stroke-width="0.6" rx="2"/>"#,
                x = cx - s, y = cy - s, w = s * 2.0, o = swatch_opacity(opacity)
            ).unwrap();
        }
        LegendSwatch::SizeStroke(_) | LegendSwatch::OpacityStroke(_)
            | LegendSwatch::SizeOpacityStroke(..) => {
            // A short solid line in the neutral ink, at the width and the opacity
            // the strokes are drawn at. A size key alone draws at the opacity a
            // stroke has by default, and an opacity key alone at a 2 px width,
            // the dash key's.
            let (w, o) = match swatch {
                LegendSwatch::SizeStroke(w) => (*w, solid.unwrap_or(OPACITY_DEFAULT)),
                LegendSwatch::OpacityStroke(o) => (2.0, *o),
                LegendSwatch::SizeOpacityStroke(w, o) => (*w, *o),
                _ => unreachable!(),
            };
            let half = LEGEND_DASH_SWATCH_W / 2.0 - 1.0;
            writeln!(svg,
                r##"    <line x1="{:.2}" y1="{cy:.2}" x2="{:.2}" y2="{cy:.2}" stroke="{ink}" stroke-width="{w:.2}" stroke-opacity="{o:.3}" stroke-linecap="round"/>"##,
                cx - half + w / 2.0, cx + half - w / 2.0
            ).unwrap();
        }
        LegendSwatch::PatternStroke { dash, color } => {
            // A short line with the dash — round caps so `dotted` reads as
            // dots, matching the stroke marks.
            let dash_attr = pattern_dasharray(Some(dash));
            // Half the dash column, less a hair so a round cap does
            // not sit on the column's edge.
            let half = LEGEND_DASH_SWATCH_W / 2.0 - 1.0;
            let faded = opacity.map(|o| format!(r#" stroke-opacity="{o:.3}""#)).unwrap_or_default();
            writeln!(svg,
                r##"    <line x1="{:.2}" y1="{cy:.2}" x2="{:.2}" y2="{cy:.2}" stroke="{color}" stroke-width="2"{dash_attr}{faded} stroke-linecap="round"/>"##,
                cx - half, cx + half
            ).unwrap();
        }
    }
}

// ---------------------------------------------------------------------------
// Laid across — `theme(legend = "top")` and `"bottom"`
// ---------------------------------------------------------------------------

/// One legend laid across the plot: its title on the left, a rule, then its
/// keys in a row that wraps when the plot is too narrow for them. A continuous
/// color is one strip laid across, with its numbers under it, smallest first.
///
/// Laid this way so that a legend above or below the plot costs height and not
/// width, which is the whole reason to move it there. A column of keys under
/// the plot would cost as much height as the plot has keys.
pub(crate) struct Across {
    pub(crate) width: f64,
    pub(crate) height: f64,
    /// The narrowest this card can be: its title and its widest key. A card that
    /// even this is too wide for is not drawn, and that is said.
    pub(crate) least: f64,
    /// The keys on each line, as row indices, and the line's height.
    lines: Vec<(Vec<usize>, f64)>,
    /// A ramp's strip: its length, and how far its first label overhangs its
    /// left end, since each label is centered on the value it names.
    ramp: Option<(f64, f64)>,
}

impl LegendBox {
    /// What comes before the keys: the padding, the title, and the rule with a
    /// gap on each side of it.
    /// A legend whose name was left out starts its keys after the padding.
    fn head_across(&self, font_md: f64) -> f64 {
        if self.shown().is_empty() {
            return LEGEND_PADDING;
        }
        LEGEND_PADDING + estimate_text_width(self.shown(), font_md) + 2.0 * LEGEND_SEP_GAP
    }

    /// One key's height, the height its row takes in an upright legend.
    fn key_h(row: &LegendRow) -> f64 {
        row.swatch.row_h()
    }

    /// This legend laid across a band `room` px wide.
    pub(crate) fn across(&self, fonts: (f64, f64), room: f64) -> Across {
        let (font_sm, font_md) = fonts;
        let head = self.head_across(font_md);
        if let Some(strip) = &self.gradient {
            // Read left to right, smallest first: the rows run from the top of an
            // upright strip, which is its largest value, down.
            let widths: Vec<f64> = self.rows.iter().rev()
                .map(|r| estimate_text_width(&r.label, font_sm)).collect();
            let n = widths.len().max(2) as f64;
            let widest = widths.iter().copied().fold(0.0_f64, f64::max);
            // As long as an upright strip, and long enough that no two of the
            // labels centered along it meet.
            let len = (strip.row_h() * (n - 1.0)).max((n - 1.0) * (widest + LEGEND_KEY_GAP));
            let over_l = widths.first().copied().unwrap_or(0.0) / 2.0;
            let over_r = widths.last().copied().unwrap_or(0.0) / 2.0;
            let line = LEGEND_RAMP_ACROSS_H + 4.0 + estimate_cap_height(font_sm) + 4.0;
            let last = match self.no_data {
                true => LEGEND_KEY_GAP + LEGEND_SWATCH_W + LEGEND_SWATCH_GAP + estimate_text_width(NO_DATA, font_sm),
                false => 0.0,
            };
            let width = head + over_l + len + over_r + last + LEGEND_PADDING;
            return Across {
                width,
                height: 2.0 * LEGEND_PADDING + line,
                least: width,
                lines: vec![(Vec::new(), line)],
                ramp: Some((len, over_l)),
            };
        }
        let col = self.swatch_col_w();
        let keys: Vec<f64> = self.rows.iter()
            .map(|r| col + LEGEND_SWATCH_GAP + estimate_text_width(&r.label, font_sm))
            .collect();
        let room_for_keys = room - head - LEGEND_PADDING;
        let mut lines: Vec<(Vec<usize>, f64)> = Vec::new();
        let mut widest_line = 0.0_f64;
        let (mut line, mut line_w, mut line_h): (Vec<usize>, f64, f64) = (Vec::new(), 0.0, 0.0);
        for (i, w) in keys.iter().enumerate() {
            if !line.is_empty() && line_w + LEGEND_KEY_GAP + w > room_for_keys {
                widest_line = widest_line.max(line_w);
                lines.push((std::mem::take(&mut line), line_h));
                line_w = 0.0;
                line_h = 0.0;
            }
            line_w += if line.is_empty() { *w } else { LEGEND_KEY_GAP + w };
            line_h = line_h.max(Self::key_h(&self.rows[i]));
            line.push(i);
        }
        if !line.is_empty() {
            widest_line = widest_line.max(line_w);
            lines.push((line, line_h));
        }
        let rows_h = lines.iter().map(|(_, h)| h).sum::<f64>()
            + LEGEND_LINE_GAP * lines.len().saturating_sub(1) as f64;
        let widest_key = keys.iter().copied().fold(0.0_f64, f64::max);
        Across {
            width: head + widest_line + LEGEND_PADDING,
            height: 2.0 * LEGEND_PADDING + rows_h.max(LEGEND_ROW_H),
            least: head + widest_key + LEGEND_PADDING,
            lines,
            ramp: None,
        }
    }
}

/// The legends laid across, as one band: each card's layout, and which cards
/// share a row. Cards sit side by side and wrap onto a new row, as the keys
/// inside each one do.
pub(crate) struct AcrossPlan {
    /// The cards drawn, each with the index of the legend it lays out.
    cards: Vec<(usize, Across)>,
    /// The cards on each row, as indices into `cards`, with the row's width and
    /// height.
    rows: Vec<(Vec<usize>, f64, f64)>,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// Lay the legends across a band `room` px wide. A legend whose narrowest card
/// is still wider than the band cannot be drawn, so it is left out, and its
/// index comes back for the caller to say so (§12).
pub(crate) fn plan_across(boxes: &[LegendBox], fonts: (f64, f64), room: f64) -> (AcrossPlan, Vec<usize>) {
    let mut cards = Vec::new();
    let mut left_out = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        let card = b.across(fonts, room);
        if card.least > room { left_out.push(i) } else { cards.push((i, card)) }
    }
    let mut rows: Vec<(Vec<usize>, f64, f64)> = Vec::new();
    let (mut row, mut row_w, mut row_h): (Vec<usize>, f64, f64) = (Vec::new(), 0.0, 0.0);
    for (ci, (_, card)) in cards.iter().enumerate() {
        if !row.is_empty() && row_w + LEGEND_BOX_GAP + card.width > room {
            rows.push((std::mem::take(&mut row), row_w, row_h));
            row_w = 0.0;
            row_h = 0.0;
        }
        row_w += if row.is_empty() { card.width } else { LEGEND_BOX_GAP + card.width };
        row_h = row_h.max(card.height);
        row.push(ci);
    }
    if !row.is_empty() {
        rows.push((row, row_w, row_h));
    }
    let width = rows.iter().map(|r| r.1).fold(0.0_f64, f64::max);
    let height = rows.iter().map(|r| r.2).sum::<f64>()
        + LEGEND_BOX_GAP * rows.len().saturating_sub(1) as f64;
    (AcrossPlan { cards, rows, width, height }, left_out)
}

/// Draw the legends laid across, the band's top left corner at (`x`, `y`). A
/// row of cards narrower than the band is centered in it.
pub(crate) fn write_legends_across(
    svg: &mut String, boxes: &[LegendBox], plan: &AcrossPlan, fonts: (f64, f64),
    x: f64, y: f64, see_through: bool,
) {
    let mut row_y = y;
    for (members, row_w, row_h) in &plan.rows {
        let mut card_x = x + (plan.width - row_w) / 2.0;
        for &ci in members {
            let (bi, card) = &plan.cards[ci];
            write_card_across(svg, &boxes[*bi], card, fonts, card_x, row_y, see_through);
            card_x += card.width + LEGEND_BOX_GAP;
        }
        row_y += row_h + LEGEND_BOX_GAP;
    }
}

fn write_card_across(
    svg: &mut String, lb: &LegendBox, card: &Across, fonts: (f64, f64),
    x: f64, y: f64, see_through: bool,
) {
    let (font_sm, font_md) = fonts;
    let fill = if see_through { "none" } else { "white" };
    writeln!(svg,
        r##"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}" stroke="#d2d2da" stroke-width="1" rx="4"/>"##,
        w = card.width, h = card.height,
    ).unwrap();

    // The title, level with the first line of keys, unless the name was left
    // out: then the keys start after the padding, with no rule before them.
    let keys_x = if lb.shown().is_empty() {
        x + LEGEND_PADDING
    } else {
        let first = card.lines.first().map_or(LEGEND_ROW_H, |l| l.1);
        let title_y = y + LEGEND_PADDING + first / 2.0 + estimate_cap_height(font_md) / 2.0;
        writeln!(svg,
            r##"  <text x="{tx:.2}" y="{title_y:.2}" font-family="system-ui,sans-serif" font-size="{fs}" font-weight="600" fill="#28283a">{title}</text>"##,
            tx = x + LEGEND_PADDING, fs = font_md, title = esc(lb.shown()),
        ).unwrap();

        // The rule parting the title from its keys: an upright legend's line
        // under its title, turned to stand between them.
        let rule_x = x + LEGEND_PADDING + estimate_text_width(lb.shown(), font_md) + LEGEND_SEP_GAP;
        writeln!(svg,
            r##"  <line x1="{rule_x:.2}" y1="{y:.2}" x2="{rule_x:.2}" y2="{y2:.2}" stroke="#d2d2da" stroke-width="1"/>"##,
            y2 = y + card.height,
        ).unwrap();
        rule_x + LEGEND_SEP_GAP
    };

    writeln!(svg,
        r##"  <g font-family="system-ui,sans-serif" font-size="{}" fill="#3c3c46">"##,
        font_sm
    ).unwrap();
    if let (Some(strip), Some((len, over_l))) = (&lb.gradient, card.ramp) {
        let strip_x = keys_x + over_l;
        let strip_y = y + LEGEND_PADDING;
        strip.write(svg, (strip_x, strip_y, len, LEGEND_RAMP_ACROSS_H), true);
        // Each number centered under the value it names, smallest on the left.
        let n = lb.rows.len().max(2) as f64;
        let text_y = strip_y + LEGEND_RAMP_ACROSS_H + 4.0 + estimate_cap_height(font_sm);
        for (i, row) in lb.rows.iter().rev().enumerate().filter(|(_, r)| !r.label.is_empty()) {
            writeln!(svg,
                r#"    <text x="{tx:.2}" y="{text_y:.2}" text-anchor="middle">{label}</text>"#,
                tx = strip_x + len * i as f64 / (n - 1.0), label = esc(&row.label)
            ).unwrap();
        }
        if lb.no_data {
            let words = estimate_text_width(NO_DATA, font_sm);
            let text_x = x + card.width - LEGEND_PADDING - words;
            let cy = y + card.height / 2.0;
            write_swatch(svg, &LegendSwatch::ColorRect(LAND.to_string()),
                text_x - LEGEND_SWATCH_GAP - LEGEND_SWATCH_W / 2.0, cy, Some(1.0), &mut FillTexture::new());
            writeln!(svg, r#"    <text x="{text_x:.2}" y="{:.2}">{NO_DATA}</text>"#,
                cy + estimate_cap_height(font_sm) / 2.0).unwrap();
        }
    } else {
        let col = lb.swatch_col_w();
        // Dedups any repeated (texture, color) tile across this card's swatches.
        let mut tex = FillTexture::new();
        let mut line_y = y + LEGEND_PADDING;
        for (keys, h) in &card.lines {
            let mut key_x = keys_x;
            let cy = line_y + h / 2.0;
            for &ri in keys {
                let row = &lb.rows[ri];
                write_swatch(svg, &row.swatch, key_x + col / 2.0, cy, lb.opacity, &mut tex);
                writeln!(svg, r#"    <text x="{tx:.2}" y="{ty:.2}">{label}</text>"#,
                    tx = key_x + col + LEGEND_SWATCH_GAP,
                    ty = cy + estimate_cap_height(font_sm) / 2.0,
                    label = esc(&row.label)).unwrap();
                key_x += col + LEGEND_SWATCH_GAP + estimate_text_width(&row.label, font_sm)
                    + LEGEND_KEY_GAP;
            }
            line_y += h + LEGEND_LINE_GAP;
        }
    }
    writeln!(svg, "  </g>").unwrap();
}

#[cfg(test)]
mod tests {
    use super::fmt_value;

    /// A key prints each tier's precision without the zeros it leaves: a count
    /// read 38.00, a year 2007.0, and a share of 0.004 read 0.00, as zero did.
    #[test]
    fn a_key_prints_its_numbers_without_trailing_zeros() {
        let printed = |vals: &[f64]| {
            let largest = super::largest_of(vals.iter().copied());
            vals.iter().map(|&v| fmt_value(v, largest)).collect::<Vec<_>>()
        };
        assert_eq!(printed(&[38.0, 22.0, 6.0]), ["38", "22", "6"]);
        assert_eq!(printed(&[2007.0, 1979.5, 1952.0]), ["2007", "1979.5", "1952"]);
        assert_eq!(printed(&[500.0, 275.0, 50.0]), ["500", "275", "50"]);
        assert_eq!(printed(&[54.81, 5.5, -3.0]), ["54.81", "5.5", "-3"]);
        assert_eq!(printed(&[0.03, 0.015, 0.004, 0.0]), ["0.03", "0.015", "0.004", "0"]);
        assert_eq!(printed(&[20_000.0, 1.25e6, 1.3e9, 2.5e12]), ["20K", "1.2M", "1.3B", "2.5T"]);
    }

    /// A key's rows share the precision its largest row needs: a density key
    /// whose smallest row is 8.97e-23 printed it with 25 decimals, and now
    /// prints 0, as an axis would at that precision. Never "-0".
    #[test]
    fn a_key_prints_every_row_at_the_precision_of_its_largest() {
        let printed = |vals: &[f64]| {
            let largest = super::largest_of(vals.iter().copied());
            vals.iter().map(|&v| fmt_value(v, largest)).collect::<Vec<_>>()
        };
        assert_eq!(printed(&[8.97e-23, 0.01846, 0.03692]), ["0", "0.0185", "0.0369"]);
        assert_eq!(printed(&[0.004, 2.502, 5.0]), ["0", "2.5", "5"]);
        assert_eq!(printed(&[-1e-20, 0.1, 0.2]), ["0", "0.1", "0.2"]);
        // A key that is small all through keeps every digit it needs.
        assert_eq!(printed(&[1.2e-9, 2.4e-9, 3.6e-9]),
                   ["0.0000000012", "0.0000000024", "0.0000000036"]);
    }
}
