pub(crate) mod encode;
pub(crate) mod geo;
pub(crate) mod globe;
pub(crate) mod ground;
pub mod layout;
pub(crate) mod page;
pub(crate) mod pattern;
pub(crate) mod classes;
pub mod legend;
pub mod palette;
pub(crate) mod nest;
pub(crate) mod number;
pub(crate) mod polar;
pub(crate) mod stroke;
pub mod project;
pub mod shape;
pub mod svg;
pub mod text;
pub mod ticks;
pub(crate) mod marks;

use crate::data::DataFrame;
use crate::ir::{Channel, PlotSpec};
use crate::legality::Diagnostic;
use std::collections::HashMap;

/// Shared context passed to every renderer.
pub struct RenderContext<'a> {
    pub spec: &'a PlotSpec,
    pub data: &'a HashMap<String, DataFrame>,
}

impl<'a> RenderContext<'a> {
    pub fn new(spec: &'a PlotSpec, data: &'a HashMap<String, DataFrame>) -> Self {
        Self { spec, data }
    }

    /// Resolve the data table for a layer (layer-local first, then plot-level).
    pub fn resolve_data(&self, layer_data: &Option<String>) -> Option<&DataFrame> {
        let name = layer_data.as_ref().or(self.spec.data.as_ref())?;
        self.data.get(name)
    }

    /// The name a coordinate axis (x, y, z) goes by.
    ///
    /// The plot's binding when there is one, else the first layer that names its
    /// own — see [`PlotSpec::axis_def`]. Every layer's column has been resolved
    /// onto this name by the time a frame is read, so one name per axis still
    /// describes the whole plot; what a layer can differ in is only which column
    /// of *its* table supplies the values (spec §8).
    pub fn coord_field(&self, channel: &Channel) -> Option<&str> {
        self.spec.axis_def(channel).map(|c| c.field.as_str())
    }
}

/// Every row one layer draws, for fitting the scales its channels are read by.
///
/// A writer is handed a **share** of its layer: one panel of a facet, one moment
/// of a `play` sequence, one pass of a selection. A scale fitted over the share is
/// a different scale in every share, and the plot has one legend. That drew
/// Australia at China's size in the Oceania panel of a faceted bubble chart,
/// drew each year's most populous country at the largest size in a played one,
/// and gave a dash to a different category in a panel that lacked the first.
/// So the scale is fitted here, over every share at once, and a writer reads its
/// share's rows against it. The legend reads the same fit.
///
/// The categorical color map already worked this way, for the reason given where
/// it is built: a reader tracks a mark by what it looks like, and nothing on the
/// page would say the mapping had changed under them.
pub(crate) struct Whole<'a> {
    /// The layer's frame before a facet, a moment or a selection took a share of
    /// it, in the table's own order. A category's place comes from here, as a
    /// color does, so splitting the rows into panels cannot reorder them.
    pub(crate) unsplit: &'a DataFrame,
    /// Each panel's frame at each moment: the rows the layer actually draws. A
    /// range is fitted over these rather than over `unsplit`, because a
    /// transform run per panel yields values the unsplit frame never holds.
    pub(crate) shares: Vec<&'a DataFrame>,
    /// The plot-wide order of each column a `shape` or `pattern` maps, over every
    /// layer that maps it. `None` for a frame drawn on its own.
    ///
    /// A glyph or a texture is handed out by a category's place in this order, so
    /// the order has to be the plot's and not the layer's: `shape(k)` over two
    /// tables gave each table's `k` an order of its own, the second table's first
    /// category took the first table's first glyph, and the key listed the first
    /// table's categories alone. A reader took `c` for `a`.
    pub(crate) shared: Option<&'a HashMap<String, Vec<String>>>,
    /// The plot-wide range of each number column that two or more layers read
    /// through one legend channel, by channel and then by column. `None` for a
    /// frame drawn on its own.
    ///
    /// The plot draws one legend for `color`, and it decodes one scale. Fitted per
    /// layer, `color(v)` over 0 to 4 in one table and 0 to 100 in another drew the
    /// 4 and the 100 in the same darkest color under one key, and a sheet colored by
    /// `elevation` drew its floor's 180 m contour in the color its key gave to 193 m.
    /// So the range is fitted over every layer that reads the column, as the
    /// categories of a `shape` already are (`shared`).
    pub(crate) joined: Option<&'a HashMap<Channel, HashMap<String, Joined>>>,
    /// The column this layer's own `level` is a value of, when its `color` reads
    /// the level it was cut at (`legality::legend_reading`): `level` is looked up
    /// in [`joined`](Self::joined) under that column.
    pub(crate) level_of: Option<&'a str>,
}

/// One column's values over every layer that reads it through one channel, and
/// the stated scale that reads them: the first binding's, which legality has
/// checked every other binding of the column states the same way.
pub(crate) struct Joined {
    pub(crate) vals: Vec<f64>,
    pub(crate) def: Option<crate::ir::ChannelDef>,
}

impl<'a> Whole<'a> {
    /// A frame drawn in one piece, which is its own whole.
    #[cfg(test)]
    pub(crate) fn of(df: &'a DataFrame) -> Self {
        Whole { unsplit: df, shares: vec![df], shared: None, joined: None, level_of: None }
    }

    /// The scale `field` is read by on `channel`: its range over every share, with
    /// the binding's stated ends laid over it; or, when other layers read the same
    /// column through the same channel, the range over all of them
    /// ([`joined`](Self::joined)).
    pub(crate) fn scale(
        &self, channel: &Channel, field: &str, def: Option<&crate::ir::ChannelDef>,
    ) -> crate::scale::ChannelScale {
        let column = match (channel, field) {
            (Channel::Color, crate::transform::FIELD_LEVEL) => self.level_of.unwrap_or(field),
            _ => field,
        };
        if let Some(j) = self.joined.and_then(|m| m.get(channel)).and_then(|m| m.get(column)) {
            return crate::render::classes::scale(&j.vals, j.def.as_ref().or(def), self.time_unit(field));
        }
        let vals: Vec<f64> = self.shares.iter()
            .filter_map(|df| df.measured_col(field))
            .flat_map(|col| col.iter().copied())
            .collect();
        crate::render::classes::scale(&vals, def, self.time_unit(field))
    }

    /// The unit of a column of dates, which decides where classes are cut.
    fn time_unit(&self, field: &str) -> Option<crate::time::TimeUnit> {
        self.shares.iter().find_map(|df| df.time_unit(field))
    }

    /// Whether any share holds a number in `field`, which is when
    /// [`scale`](Self::scale) has a range to fit.
    pub(crate) fn has_numbers(&self, field: &str) -> bool {
        self.shares.iter().any(|df| df.float_col(field).is_some_and(|col| !col.is_empty()))
    }

    /// The scale a channel `layer` binds is read by, or an unbound one when the
    /// layer maps no numbers to it.
    pub(crate) fn channel_scale(
        &self, layer: &crate::ir::Layer, channel: &Channel,
    ) -> crate::scale::ChannelScale {
        match layer.encodings.get(channel) {
            Some(def) if self.has_numbers(&def.field) => self.scale(channel, &def.field, Some(def)),
            _ => crate::scale::ChannelScale::unbound(),
        }
    }

    /// The order `field`'s categories take: the plot's, when a legend channel
    /// maps the column across layers ([`shared`](Self::shared)); otherwise the
    /// unsplit table's, then any a transform made that the table does not hold.
    pub(crate) fn categories(&self, field: &str) -> Vec<String> {
        if let Some(order) = self.shared.and_then(|m| m.get(field)).filter(|o| !o.is_empty()) {
            return order.clone();
        }
        self.own_categories(field)
    }

    /// This layer's own order for `field`, whatever the rest of the plot holds:
    /// what [`shared`](Self::shared) is joined from.
    pub(crate) fn own_categories(&self, field: &str) -> Vec<String> {
        let frames: Vec<&DataFrame> = std::iter::once(self.unsplit)
            .chain(self.shares.iter().copied())
            .collect();
        crate::data::categories_across(&frames, field)
    }
}

/// A deterministic `u64 → [0, 1)` hash (SplitMix64's finalizer). Pure and
/// dependency-free — the seeded-from-data rule the whole engine follows for
/// anything that must look arbitrary yet render identically every run.
///
/// It lives here rather than in a mark because two marks need it and neither owns
/// it: `jitter` spreads a strip plot's points from it, and `repel` parts two labels
/// that landed on the exact same pixel, where there is no direction in the data to
/// part along. Both are the same rule — one spec is one picture, so anything that
/// must *look* arbitrary is a function of the row rather than of the clock.
pub(crate) fn hash01(mut z: u64) -> f64 {
    z = z.wrapping_add(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    // Top 53 bits → the same resolution an f64 mantissa carries.
    (z >> 11) as f64 / ((1u64 << 53) as f64)
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

pub(crate) struct Layout {
    pub(crate) x0: f64,
    pub(crate) y0: f64,
    pub(crate) x1: f64,
    pub(crate) y1: f64,
}

// ---------------------------------------------------------------------------
// What a render says about itself
// ---------------------------------------------------------------------------

/// A drawn plot, and the two facts a *page* needs back from it.
///
/// A composed plot is drawn twice: once to find out where it would put its
/// panels and what its axes measure, and once for real, with the page's answer
/// (`render::page`). The measuring pass is a whole render because the panel
/// rectangle is the *end* of the layout — it depends on the tick labels, which
/// depend on the ticks, which depend on the transformed frames. Anything cheaper
/// would be a second implementation of the layout, drifting from the first.
/// **A plot that sizes its panels is told to size its panels** (ruled
/// 2026-12-21). A note that asks for more room names `theme(width = )` or
/// `theme(height = )`, and a plot that states `panel_width` or `panel_height`
/// is refused the image's size along that side. So its notes name the panel's
/// setting instead, with no number: a number the note worked out for the image
/// is not the panel's.
pub(crate) fn panel_directions(remarks: Vec<Diagnostic>, theme: &crate::ir::ThemeSpec) -> Vec<Diagnostic> {
    let (by_w, by_h) = (theme.panel_width.is_some(), theme.panel_height.is_some());
    if !by_w && !by_h {
        return remarks;
    }
    // Each `theme(<side> = …)` the note writes, up to its closing parenthesis.
    let swap = |text: &str, side: &str, panel: &str| -> String {
        let open = format!("theme({side} =");
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(&open) {
            let after = &rest[at + open.len()..];
            let Some(close) = after.find(')') else { break };
            out.push_str(&rest[..at]);
            out.push_str(&format!("theme({panel} = )"));
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        out
    };
    remarks.into_iter().map(|mut d| {
        let both = "theme(width =, height =)";
        if d.message.contains(both) {
            let said = match (by_w, by_h) {
                (true, true) => "theme(panel_width =, panel_height =)",
                (true, false) => "theme(panel_width =, height =)",
                _ => "theme(width =, panel_height =)",
            };
            d.message = d.message.replace(both, said);
        }
        if by_w {
            d.message = swap(&d.message, "width", "panel_width");
        }
        if by_h {
            d.message = swap(&d.message, "height", "panel_height");
        }
        d
    }).collect()
}

pub(crate) struct Drawn {
    pub(crate) svg: String,
    /// The panel area, in this plot's own coordinates. The rectangle a page
    /// intersects with its siblings' to fit a shared axis.
    pub(crate) panel: Layout,
    /// One panel's width and height; the room it was given, which is larger
    /// only on the side a `theme(ratio = )` or a map's shape shortened; and how
    /// many columns and rows of panels the plot has. What `plot::canvas_for`
    /// measures to size the image around panels of a stated size.
    pub(crate) panel_size: (f64, f64),
    pub(crate) panel_room: (f64, f64),
    pub(crate) panel_grid: (usize, usize),
    /// The height the legends beside the panels need, from the image's top to its
    /// foot, once the first panel starts at the top of its room. 0 with none there.
    /// `plot::map_slack` never makes a map's image shorter than this.
    pub(crate) legend_need: f64,
    pub(crate) x: AxisFacts,
    pub(crate) y: AxisFacts,
    /// Where the y axis's name was written, turned beside the panel, as an x in
    /// this plot's own coordinates; `None` when no name was written there. With
    /// `panel` it gives the name's distance from its panel, which is what a page
    /// keeps when it moves one (`render::page::align`).
    pub(crate) y_name: Option<f64>,
    /// What drawing the plot found that the legality check could not.
    ///
    /// **A stage that can drop something has to be able to say so** (§12), and a
    /// few facts are only knowable once the page has a size: whether a label fits
    /// the region it names is the first of them, since the region comes from the
    /// panel and the ink from the font. `legality::check` has neither, and giving
    /// it a layout to reason about would be the renderer written twice.
    ///
    /// These are never fatal — the plot drew. They ride back to `plot::Drawing`
    /// beside the check's own, on the rule that a caller reports one list.
    pub(crate) remarks: Vec<Diagnostic>,
    /// Where the plot's text labels are and how far their letters reach
    /// (`marks::LabelInk`). A plot alone widens its own free axis ends with these;
    /// a page shares a scale across plots and widens the shared range with the
    /// labels of every plot in the group (`page::share_scale`), since a range one plot
    /// widened for its labels shrinks back to too few pixels once it is unioned
    /// with a wider one.
    pub(crate) label_ink: Vec<marks::LabelInk>,
    /// How far the outermost dots of every `point` layer reach past their
    /// centers, in the same form as [`label_ink`](Self::label_ink): each dot's
    /// radius on every side. Read only where a page shares a scale
    /// (`page::share_scale`); a plot alone already pads its free ends enough for its
    /// dots, and a shared range wider than its own did not.
    pub(crate) glyph_ink: Vec<marks::LabelInk>,
}

/// What one axis of a drawn plot turned out to measure.
#[derive(Debug, Clone, Default)]
pub(crate) struct AxisFacts {
    /// The column on it, empty when nothing is bound. Two plots share an axis
    /// when this matches and so does [`reading`](Self::reading) — the rule the
    /// whole of composition rests on.
    pub(crate) field: String,
    /// How the plot's sentence reads that column: its stated scale and limits.
    /// A column read two ways is two axes, each with its own scale.
    pub(crate) reading: crate::legality::AxisReading,
    /// The range the axis ran over, in the units the *scale* works in — decades
    /// on a log axis, seconds on a calendar, slot indices on a categorical one.
    pub(crate) range: (f64, f64),
    /// The categories, in order, when the axis is categorical.
    pub(crate) cats: Option<Vec<String>>,
    /// The warp, when the axis is a log or a power scale. A stated domain arrives
    /// in the data's own units (spec §10), so a shared range has to be converted
    /// back out of scale space before it can be handed to the other plot.
    pub(crate) warp: Option<crate::scale::Warp>,
    /// Does this axis measure in units that are **not the column's own**?
    ///
    /// True for exactly one space today: a `map` reprojects its frames before the
    /// scales are fitted, so `range` is in projected units while `lon` and `lat`
    /// are still degrees.
    ///
    /// It exists because a page shares a scale by writing `limits`, and `limits`
    /// does **two jobs at once**: it selects rows, in the column's own units, and
    /// it sets the scale, in the scale's. On every other axis those are the same
    /// units and the double duty is invisible. On a map they diverge, and neither
    /// choice is right — degrees select correctly and scale wrongly, projected
    /// numbers scale correctly and exclude every row. So a page reads this and
    /// declines to share the scale at all, rather than picking a side.
    ///
    /// [`warp`](Self::warp) looks like the same problem and is not: decades
    /// convert back by `base.powf`, and a power's positions by the inverse power,
    /// so one range serves both jobs. A projection
    /// mixes the two axes together, so no per-axis formula recovers degrees from it.
    ///
    /// Before this, composing two maps wrote each cell a domain of projected
    /// numbers against a degree column, excluding every row and drawing two empty
    /// panels. Silently, because a page injects that domain *after*
    /// `check_limit_rows` — the check that refuses this exact mistake, in those
    /// words, when a reader makes it by hand.
    pub(crate) projected: bool,
    /// What the ticks were chosen over, in the scale's units: the data's span,
    /// stretched to a bar's baseline where there is one. Narrower than `range`
    /// by the breathing margin, and the page needs both: two plots sharing an
    /// axis share the range, and choose their ticks over the union of these, so
    /// a shared axis is ticked as each plot alone would tick it rather than as
    /// the wider range rounds.
    pub(crate) ticks_over: (f64, f64),
    /// Where every layer on this axis is a density estimated along it: the range
    /// of the rows it was estimated from, in the scale's units, which is narrower
    /// than [`range`](Self::range) by the curve's tails. A curve is drawn three
    /// bandwidths past its smallest and largest rows so that it falls back to
    /// zero, and that reach is the estimate's, not the data's. So a page shares this rather than `range`
    /// whenever another plot on the axis draws rows, and draws the curve over it
    /// alone: a marginal density over a scatter of `gdp` stretched the scatter's
    /// axis from 0–50K to about −12K–62K.
    pub(crate) estimate_rows: Option<(f64, f64)>,
}

/// The width of a scale range, keeping its sign. A position's range runs from its
/// low end to its high end, or the other way for `reverse = TRUE`, and a mapping
/// that divides by the width must keep the direction. A range of no width maps
/// as one a hair wide, as before.
pub(crate) fn signed_span(lo: f64, hi: f64) -> f64 {
    let span = hi - lo;
    if span.abs() < 1e-12 { if span < 0.0 { -1e-12 } else { 1e-12 } } else { span }
}

/// `v` held inside a scale range in either direction. `f64::clamp` needs its low
/// end first and panics otherwise, and a reversed position hands its ends over
/// high first.
pub(crate) fn clamp_in(v: f64, range: (f64, f64)) -> f64 {
    v.clamp(range.0.min(range.1), range.0.max(range.1))
}

impl Layout {
    pub(crate) fn w(&self) -> f64 { self.x1 - self.x0 }
    pub(crate) fn h(&self) -> f64 { self.y1 - self.y0 }

    pub(crate) fn map_x(&self, v: f64, smin: f64, smax: f64) -> f64 {
        let span = signed_span(smin, smax);
        self.x0 + (v - smin) / span * self.w()
    }

    pub(crate) fn map_y(&self, v: f64, smin: f64, smax: f64) -> f64 {
        let span = signed_span(smin, smax);
        self.y1 - (v - smin) / span * self.h()
    }
}

