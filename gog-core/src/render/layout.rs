//! Where every rectangle on the canvas comes from.
//!
//! The founding spec's pipeline puts a layout stage between the grammar and
//! the renderer, and for five milestones it did not exist — `svg.rs` computed
//! its margins inline, which was fine while there was exactly one panel.
//! M6 faceting is the feature that forced the stage into being: a faceted
//! plot is Wilkinson's frame of frames, and *some* single owner has to decide
//! how the outer frame divides into panels, where the strips sit, and which
//! panels touch the margins and so get tick labels. This module is that owner.
//! It computes rectangles and answers questions about them; it draws nothing.
//!
//! An unfaceted plot is the degenerate case on purpose: one panel, no strips,
//! no gaps, and the panel rectangle equals the outer rectangle to the pixel.
//! That identity is what keeps every existing plot byte-for-byte stable and
//! is pinned by the tests below.

use super::text::{estimate_cap_height, estimate_text_width, line_pitch};
use super::ticks::TickSpec;
use super::Layout;

/// The words over and under a plot that each take a band of height: `title()`
/// and `subtitle()` above the plot, `caption()` at its foot. Each counts the
/// lines it is set on, 0 when it is not written: words wider than the canvas
/// wrap onto more lines (`text::wrap_words`), and each line more takes one line
/// pitch more. The renderer draws them; the layout only keeps their room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Heads {
    pub title: usize,
    pub subtitle: usize,
    pub caption: usize,
}

/// The lines after the first, in pixels.
fn more_lines(lines: usize, font: f64) -> f64 {
    lines.saturating_sub(1) as f64 * line_pitch(font)
}

/// The height a title takes over the plot: its letters, a gap, and a line pitch
/// for each line after the first.
pub(crate) fn title_band(font_lg: f64, lines: usize) -> f64 {
    if lines == 0 { 0.0 } else { estimate_cap_height(font_lg) + 12.0 + more_lines(lines, font_lg) }
}

/// The height a subtitle takes under the title: its own letters and a gap.
pub(crate) fn subtitle_band(font_md: f64, lines: usize) -> f64 {
    if lines == 0 { 0.0 } else { estimate_cap_height(font_md) + 8.0 + more_lines(lines, font_md) }
}

/// The height a caption takes at the foot of the plot: its own letters and a
/// gap above them, so it does not touch what is drawn over it.
pub(crate) fn caption_band(font_sm: f64, lines: usize) -> f64 {
    if lines == 0 { 0.0 } else { estimate_cap_height(font_sm) + 10.0 + more_lines(lines, font_sm) }
}

/// Space between adjacent panels, in px. Enough to separate, not to strand.
pub(crate) const PANEL_GAP: f64 = 8.0;
/// Height of the strip naming each panel column, above the top row.
pub(crate) const STRIP_H: f64 = 20.0;
/// Width of the strip naming each panel row, right of the last column.
pub(crate) const STRIP_W: f64 = 20.0;

/// The margin a plot keeps on a side whose axis a page-mate draws: room for the
/// frame's stroke and no more, since the page's gap separates the two plots.
const GIVEN_UP_PAD: f64 = 2.0;

/// What a *page* has already decided about this plot's panels.
///
/// A composed plot no longer owns its own margins: two plots sharing an axis
/// share the extent their panels run over (`render::page`), so the panel area is
/// handed down rather than computed from the tick labels. Everything else about
/// the layout is unchanged, which is why this is four fields on the existing
/// computation and not a second layout engine.
///
/// [`Fit::free`] is the uncomposed plot — nothing decided elsewhere, every panel
/// where this module would have put it. Every existing plot renders through it,
/// and its layout is identical to the pixel.
#[derive(Debug, Clone)]
pub(crate) struct Fit {
    /// The panel area's left and right edges, in this plot's own coordinates.
    pub(crate) panel_x: Option<(f64, f64)>,
    /// The panel area's top and bottom edges.
    pub(crate) panel_y: Option<(f64, f64)>,
    /// Does this plot draw the x axis — its ticks, its labels, its name?
    ///
    /// False when a plot beside or below it shares the axis and is nearer the
    /// edge it lives on. A shared axis is *one* axis, so it is drawn once, which
    /// is the rule a facet already follows for its own panels ([`labels_x`]).
    pub(crate) draw_x_axis: bool,
    pub(crate) draw_y_axis: bool,
    /// The category order the page decided for a shared axis, in axis order —
    /// `Some` only when a composed, clustered panel derived one (§9). Page
    /// state exactly like the panel extents above: it reaches the renderer
    /// through this struct and never enters the wire (Law 9).
    pub(crate) cats_x: Option<Vec<String>>,
    pub(crate) cats_y: Option<Vec<String>>,
    /// The slot range a shared categorical axis runs over, in slot indices
    /// (`-0.5 ..= n-0.5` when nothing overhangs): the widest any plot on it
    /// needs (`page::share_scale`). A ridge with `density(reach = )` reaches past its
    /// own slot and grows its plot's axis, and a plot beside it that kept the
    /// narrower range spaced the same rows differently, under one set of names
    /// (ruled 2026-12-12). `None` for every plot drawn alone. Page state, never
    /// on the wire.
    pub(crate) slots_x: Option<(f64, f64)>,
    pub(crate) slots_y: Option<(f64, f64)>,
    /// What a shared axis chooses its ticks over: the union of the spans each
    /// plot on it chose its own ticks over alone. `Some` only beside a domain the
    /// page stated, which is a range with margins in it; the ticks are chosen over
    /// this and the range stays the stated one (`svg::build_axis`). Page state like
    /// the rest of this struct, never on the wire.
    pub(crate) ticks_x: Option<(f64, f64)>,
    pub(crate) ticks_y: Option<(f64, f64)>,
    /// Which ends of this axis's domain the page wrote (`page::set_limits`), low
    /// then high: the range the plots beside it share, margins and all, and not an
    /// end the author stated. A bin is cut on an end the author stated and never on
    /// one of these, or a histogram composed beside a scatter would be cut
    /// differently from the same histogram alone (Law 6). Per end, because the page
    /// fills only what the author left open: `limits = c(0, NA)` keeps its 0 as the
    /// author's, and only the upper end is the page's. Page state, never on the wire.
    pub(crate) shared_domain_x: [bool; 2],
    pub(crate) shared_domain_y: [bool; 2],
    /// Where the y axis's name goes, in the plot's own coordinates, when the page
    /// lined its panel up with others that start on one line: the column their
    /// names share (`render::page::align`). `None` puts the name beside the panel
    /// wherever the page moved it ([`PanelGrid::moved_x`]). Page state, never on
    /// the wire.
    pub(crate) y_name_at: Option<f64>,
    /// The span a density on this plot is drawn over, in the scale's units, when
    /// the page shared it instead of the curve's tails
    /// (`AxisFacts::estimate_rows`): its rows. Past them is the margin of the plot beside it, where no row is, and on
    /// `gdp` that margin is below zero. Page state, never on the wire.
    pub(crate) rows_x: Option<(f64, f64)>,
    pub(crate) rows_y: Option<(f64, f64)>,
    /// The selections of the other brushed plots on this plot's table, each its
    /// active bounds and its traced outline (`page::render_for`). A row is selected
    /// only where every one of them and this plot's own keep it, the rows the
    /// page's count counts (`legality::page_keeps`). Handed only to a plot that
    /// declares a brush, so a plot with no `brush()` is drawn as it always was.
    /// Page state, never on the wire.
    pub(crate) selection_beside: Vec<(Vec<crate::ir::BrushDef>, Option<crate::ir::RegionDef>)>,
}

impl Fit {
    /// A plot nobody has composed: it decides everything itself.
    pub(crate) const fn free() -> Fit {
        Fit {
            panel_x: None, panel_y: None,
            draw_x_axis: true, draw_y_axis: true,
            cats_x: None, cats_y: None,
            slots_x: None, slots_y: None,
            ticks_x: None, ticks_y: None,
            shared_domain_x: [false; 2], shared_domain_y: [false; 2],
            y_name_at: None,
            rows_x: None, rows_y: None,
            selection_beside: Vec::new(),
        }
    }
}

impl Default for Fit {
    fn default() -> Self {
        Fit::free()
    }
}

/// The room a plot's legends take on each side of it, in px, set aside before
/// the panels are laid out so that a legend never takes the panels' room.
///
/// `theme(legend = )` names one side, so one field is ever above zero. The four
/// are kept apart so each margin reads the band that belongs to it: beside the
/// plot a legend costs width, above or below it a legend costs height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LegendRoom {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
}

/// One cell of the facet grid — a frame with its place in the crossing.
pub(crate) struct Panel {
    pub(crate) rect: Layout,
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// Which subset this panel shows, as an index into the plot's panel list.
    ///
    /// For a crossing that is `row * ncols + col`, which is what the renderer
    /// computed inline before wrapping existed. A folded ribbon numbers its
    /// panels *along the ribbon*, so the two disagree the moment a row is
    /// ragged — and the renderer must not have to know which it is looking at.
    pub(crate) slot: usize,
    /// The band naming this one panel — `Some` only in a folded ribbon.
    ///
    /// A crossing can name each column once above the grid, because every panel
    /// in a column shares that level. A ribbon has a different level in every
    /// cell, so the name belongs to the panel rather than to the column, and it
    /// costs a strip's height inside every cell rather than once at the top.
    pub(crate) strip: Option<Layout>,
}

/// A nested facet's groups — `facet(country, within = continent)` — in the order
/// they are drawn: each outer value's name and how many inner panels it holds.
/// The inner values themselves arrive as the facet's levels, already grouped, so
/// the slots `0..n` of the first group come first, and so on.
pub(crate) struct Nest {
    pub(crate) groups: Vec<(String, usize)>,
}

/// The plot's frames: the outer rectangle the margins leave free, divided
/// into one panel per facet-category combination. Row-major, like reading.
pub(crate) struct PanelGrid {
    /// Everything inside the margins: panels, gaps, and strips.
    pub(crate) outer: Layout,
    pub(crate) panels: Vec<Panel>,
    pub(crate) nrows: usize,
    pub(crate) ncols: usize,
    /// Category per panel column — empty when the plot is not column-faceted.
    pub(crate) col_values: Vec<String>,
    /// Category per panel row — empty when the plot is not row-faceted.
    pub(crate) row_values: Vec<String>,
    /// The levels of a folded ribbon, in ribbon order — empty unless `wrap` is
    /// set. Indexed by [`Panel::slot`], and the authority for whether this grid
    /// is a ribbon at all.
    pub(crate) wrap_values: Vec<String>,
    /// A nested facet's outer names, each with the band it is written in: across
    /// the top of its line of panels for `|`, across the top of its column for
    /// `/`. Empty unless `within` is set.
    pub(crate) group_strips: Vec<(Layout, String)>,
    /// The band naming the frame currently showing — `None` unless `play` is
    /// bound. A facet strip names one panel; this one names the whole plot,
    /// because a frame is the whole plot, so it spans the panel area and sits
    /// above every strip rather than beside one.
    pub(crate) play_strip: Option<Layout>,
    /// Which axes were freed, `(x, y)` — see [`PanelGrid::compute`]. Read by
    /// [`PanelGrid::labels_x`] and [`PanelGrid::labels_y`], which is the whole of
    /// what the layout does with it: a freed axis is ticked in every panel.
    pub(crate) free: (bool, bool),
    /// How far `theme(ratio = )` moved each panel inside its cell, `(x, y)`, on
    /// each side: the slack of the axis the ratio shortened, halved, because the
    /// panel centers. `(0, 0)` for every plot without a ratio.
    ///
    /// The axis names and the legend are placed against `outer`, and the panels
    /// move by this much inside it, so the renderer shrinks `outer` by it before
    /// placing them. Without that a square panel in a wide image kept its y name
    /// at the image's edge, 135px from its own tick labels.
    pub(crate) inset: (f64, f64),
    /// How far a page moved the panel area's left edge in from where the margins
    /// put it, in px; 0 for a plot drawn alone. The y name moves in by as much,
    /// so it stays beside its tick labels: left at the edge, it stood 453 px from
    /// its panel in `(a | b) / c`, where a shared column ran the panel under a
    /// plot on another line.
    pub(crate) moved_x: f64,
}

impl PanelGrid {
    /// Compute the margins and divide what remains into panels.
    ///
    /// The margin arithmetic is exactly what the single-panel renderer always
    /// did: space for ticks, labels and the title, plus the legend's band on the
    /// side `theme(legend = )` names, the right unless it names another.
    /// Faceting adds only the strips — a row of names above the panels, a
    /// column of names beside them — and the division into cells.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn compute(
        width: f64,
        height: f64,
        fonts: (f64, f64, f64), // (sm, md, lg)
        x_ticks: &TickSpec,
        y_ticks: &TickSpec,
        x_label: &str,
        y_label: &str,
        // Which lines of words over and under the plot take a band of height:
        // the title and the subtitle above, the caption at the foot.
        heads: Heads,
        // The legend's band, on the one side it sits (see [`LegendRoom`]). Above
        // the plot it sits between the title and what is under the title; below,
        // under the x axis's name; on the left, outside the y axis's name.
        legend: LegendRoom,
        col_values: Vec<String>,
        row_values: Vec<String>,
        // `theme(ratio = )` — the panel's width ÷ height, or `None` to fill the cell.
        ratio: Option<f64>,
        // `theme(tick_angle = )` — degrees the x tick labels are turned through.
        tick_angle: Option<f64>,
        // How far those labels, turned, hang left of the first panel column's
        // left edge, measured by the caller on a layout already made, since only
        // a layout says where the first tick stands. 0 when nothing hangs past.
        x_lean: f64,
        // How far below the panel the names a layer writes there reach (a flat
        // shared flow's, `text::style(size =, angle =, background =)`), measured by
        // the caller. 0 when no layer writes under its panel.
        names_foot: f64,
        // `theme(axis_label = "beside")` — the y name turns and moves into the
        // left margin, so the band it costs moves from the top to the side. The
        // x name stays in the same band either way and only its anchor changes,
        // which is why one bool carries the whole property here.
        y_label_beside: bool,
        // Is `play` bound? A frame sequence earns a strip the way a facet does,
        // and it costs the same band of height whatever the frame count is.
        has_play: bool,
        // `facet(g, wrap = n)` — fold the line of panels after `n` of them. The
        // *direction* is not passed because it is not a second decision: the
        // levels are in `col_values` when `|` made the facet and in `row_values`
        // when `/` did, so which list is non-empty is which way the line runs.
        wrap: Option<usize>,
        // `facet(g, within = k)` — the nested facet's groups (see [`Nest`]). Its
        // levels are a ribbon like a folded one, read along the same direction,
        // and the lines break where the outer value changes instead of every
        // `wrap` panels.
        nest: Option<&Nest>,
        // Which axes were freed — `y(life, free = TRUE)` (spec §11). A freed axis
        // is a different scale in every panel, so every panel draws its own ticks
        // and every cell owes them room.
        free: (bool, bool),
        // How much room that is: (width on each cell's left for y labels, height
        // at each cell's foot for x labels). Measured in `render::svg`, which owns text
        // metrics and has every panel's own labels in hand; `(0.0, 0.0)` whenever
        // nothing is freed, which is every plot drawn before free scales existed.
        cell_axis: (f64, f64),
        // What each cell owes a faceted mosaic's other two sides: (height under
        // the cell's strip for the third level's names, width on the cell's right
        // for the fourth's). A mosaic names all four sides in every panel, so the
        // names its strip would otherwise cover go between the strip and the
        // panel, and the names beside it go between the panel and the next cell.
        // `(0.0, 0.0)` for every plot that is not a faceted mosaic that deep.
        cell_sides: (f64, f64),
        // What a page has already decided (see [`Fit`]). `Fit::free()` for a plot
        // drawn on its own, which is every plot that is not composed.
        fit: Fit,
    ) -> PanelGrid {
        let (font_sm, font_md, font_lg) = fonts;
        let tick_h = estimate_cap_height(font_sm);
        let label_h = estimate_cap_height(font_md);

        let y_tick_w = y_ticks
            .labels
            .iter()
            .map(|l| estimate_text_width(l, font_sm))
            .fold(0.0_f64, f64::max);

        let y_label_band = !y_label.is_empty();
        let pad_top = 16.0
            + title_band(font_lg, heads.title)
            + subtitle_band(font_md, heads.subtitle)
            + legend.top
            + if y_label_band && !y_label_beside { label_h + 6.0 } else { 0.0 };

        // A turned x label is taller than an upright one by as much of its own
        // *width* as the angle borrows: height = w·sin θ + h·cos θ, the bounding
        // box of a rotated rectangle. Measured off the longest label, because the
        // margin has to hold the worst one — the whole reason to turn them is
        // that they are long.
        let x_tick_w = x_ticks
            .labels
            .iter()
            .map(|l| estimate_text_width(l, font_sm))
            .fold(0.0_f64, f64::max);
        let turned_tick_h = turned_height(x_tick_w, tick_h, tick_angle);

        // An axis with no tick labels reserves no room for them. Three plots
        // already ask for that — the cube, the circle and the packing all draw
        // their guides *inside* the panel and are handed an empty tick list —
        // and a page adds the fourth: a plot whose axis another plot on the page
        // is drawing (`Fit::draw_x_axis`). Without it, a marginal histogram
        // floats a tick label's height above the scatter it describes, and the
        // one thing a marginal plot has to do is touch.
        let tick_band = if x_ticks.labels.is_empty() { 0.0 } else { turned_tick_h + 8.0 };

        // The foot keeps its 10 px base under an axis it draws. When a page-mate
        // draws it, the foot keeps only what the y labels hang below the panel: the
        // lowest is centered on the panel's bottom edge, so half its height lies
        // outside, and a 2 px foot cut the marginal histogram's "0" in half.
        let given_up_foot = if y_ticks.labels.is_empty() {
            GIVEN_UP_PAD
        } else {
            tick_h / 2.0 + GIVEN_UP_PAD
        };
        // Names a layer writes under the panel are its own size, turned its own way
        // and maybe in a box, where the band above is one row of the axis's
        // letters. The foot's base is empty, so they may stand in it.
        let foot = if fit.draw_x_axis { 10.0 } else { given_up_foot };
        let tick_band = tick_band.max(names_foot + GIVEN_UP_PAD - foot);
        let pad_bottom = tick_band
            + if !x_label.is_empty() { label_h + 8.0 } else { 0.0 }
            + foot
            + legend.bottom
            + caption_band(font_sm, heads.caption);

        // **An axis a page-mate draws costs no margin on this side** (2026-10-09),
        // beyond what the other axis's labels hang over it: the first x label is
        // centered on the panel's left edge, so half of it lies outside, and the
        // page's gap does the rest of the separating. The 24 px beside the tick
        // labels had stayed, so a marginal histogram beside a scatter stood 66 px
        // from it while the one above stood 46. Read off the page's decision
        // rather than an empty tick list, which the cube, the circle and the
        // packing also pass and which keep their margin.
        let first_x_tick_half = match (x_ticks.labels.first(), tick_angle) {
            (None, _) => 0.0,
            (Some(l), Some(deg)) if deg != 0.0 =>
                (estimate_text_width(l, font_sm) * deg.to_radians().cos().abs()).max(tick_h / 2.0),
            (Some(l), _) => estimate_text_width(l, font_sm) / 2.0,
        };
        let given_up_left = GIVEN_UP_PAD.max(first_x_tick_half + GIVEN_UP_PAD);
        // **A turned name stays on the canvas** (2026-12-18). Anchored at its
        // end, a name turned less than 90 degrees hangs down and left from its
        // tick, and the first column's first one hung past the canvas's left
        // edge: `theme(tick_angle = 45)` on "Bosnia and Herzegovina" lost
        // "Bosnia an" to the edge. It hangs under the y axis's numbers, which
        // end at the panel's foot, so the margin grows only by what they do not
        // already give it, and never into a legend on the left.
        let pad_left = (y_tick_w + if fit.draw_y_axis { 24.0 } else { given_up_left }
            + if y_label_band && y_label_beside { label_h + 8.0 } else { 0.0 })
            .max(x_lean + GIVEN_UP_PAD)
            + legend.left;

        // A turned label hangs *left* of its tick rather than straddling it (it
        // is anchored at its end), so the right margin no longer has to hold half
        // of the last one. Left unchanged rather than tightened: the y tick
        // labels already set `pad_left`, and a label leaning past the panel's
        // left edge is the one case this could make worse, not better.
        //
        // **An axis with no tick labels has no last one to hang past the panel**,
        // which is `tick_band`'s rule above on the other margin it governs, and
        // it reaches the same four plots: the cube, the circle and the packing
        // all draw their guides inside the panel, and so does a plot whose axis a
        // page-mate is drawing. The fallback here was 20px — half of a label that
        // is never written — and it dates from before any of those four existed.
        // On a full canvas it is a rounding error. In a *composed* cell it is not:
        // beside a key, a cube's panel had 234px of a 390px cell, and 20 of the
        // 131 it gave up were being held for nothing.
        let last_x_tick_half = if x_ticks.labels.is_empty() {
            0.0
        } else {
            match tick_angle {
                Some(deg) if deg != 0.0 => 8.0,
                _ => x_ticks
                    .labels
                    .last()
                    .map(|l| estimate_text_width(l, font_sm) / 2.0)
                    .unwrap_or(0.0),
            }
        };
        let pad_right = last_x_tick_half + 12.0 + legend.right;

        let mut outer = Layout {
            x0: pad_left,
            y0: pad_top,
            x1: width - pad_right,
            y1: height - pad_bottom,
        };

        // Is this a ribbon to fold? Only a *one*-dimensional facet has a line of
        // panels; `check_facet` refuses `wrap` on a crossing and on no facet at
        // all, but `GOG_STRICT=0` downgrades an Illegal to a warning and draws
        // anyway, so the layout declines the fold rather than trusting the gate.
        let one_line = col_values.is_empty() != row_values.is_empty();
        let nest = nest.filter(|n| one_line && !n.groups.is_empty());
        let wrap = if nest.is_some() { None } else { wrap.filter(|n| *n > 0 && one_line) };
        // Along the columns when `|` made the facet, down the rows when `/` did.
        let along_cols = !col_values.is_empty();
        let wrap_values: Vec<String> = match (wrap, nest) {
            (Some(_), _) | (_, Some(_)) if along_cols => col_values.clone(),
            (Some(_), _) | (_, Some(_)) => row_values.clone(),
            _ => Vec::new(),
        };
        // Where each nested group starts along the ribbon, and how many it holds.
        let group_starts: Vec<(usize, usize)> = nest.map_or_else(Vec::new, |n| {
            let mut at = 0;
            n.groups.iter().map(|(_, k)| { let start = at; at += k; (start, *k) }).collect()
        });

        // Folding replaces the line's own count with the rectangle's two. `wrap`
        // is the extent *in the direction the levels run*, and the other extent
        // is however many turns that takes — which is why one number is enough.
        let (nrows, ncols) = match (wrap, nest) {
            // A nested facet: one line per group, as long as its largest group.
            (_, Some(n)) => {
                let lines = n.groups.len();
                let longest = n.groups.iter().map(|(_, k)| *k).max().unwrap_or(1).max(1);
                if along_cols { (lines, longest) } else { (longest, lines) }
            }
            (Some(n), _) => {
                let levels = wrap_values.len().max(1);
                let along = n.min(levels).max(1);
                let across = levels.div_ceil(along);
                if along_cols { (across, along) } else { (along, across) }
            }
            (None, None) => (row_values.len().max(1), col_values.len().max(1)),
        };
        let faceted = !col_values.is_empty() || !row_values.is_empty();

        // Strips claim their band only on the axis that is actually faceted,
        // and the gap only exists when there is more than one frame to keep
        // apart — so the unfaceted panel *is* the outer rectangle.
        //
        // A folded ribbon claims neither band: its names do not belong to the
        // columns or to the rows, so they are not written once along an edge.
        // They cost a strip's height inside every cell instead (`cell_strip_h`).
        let ribbon = wrap.is_some() || nest.is_some();
        // A nested facet names each group once. Across `|`, a group is a line of
        // panels, and its name takes a band above that line; down `/`, a group is
        // a column, and the names share one band along the top, as a crossing's
        // column names do.
        let group_h = if nest.is_some() && along_cols { STRIP_H } else { 0.0 };
        let group_top = if nest.is_some() && !along_cols { STRIP_H } else { 0.0 };
        let strip_h = if col_values.is_empty() || ribbon { 0.0 } else { STRIP_H };
        let strip_w = if row_values.is_empty() || ribbon { 0.0 } else { STRIP_W };
        let cell_strip_h = if ribbon { STRIP_H } else { 0.0 };
        let gap = if faceted { PANEL_GAP } else { 0.0 };

        // The play strip claims its band on the same terms, and above the facet
        // strips rather than among them: a facet strip names one panel column,
        // this names every panel at once, because a frame is the whole plot. An
        // unplayed plot claims nothing, which is what keeps its layout identical.
        let play_h = if has_play { STRIP_H } else { 0.0 };

        // A page has the last word on the panel area, because two plots sharing
        // an axis must run over the same pixels of it or the shared axis is a
        // lie. The margins above still do all the *measuring* — the fit is an
        // intersection of what they asked for (`render::page`), so it only ever
        // takes room away, never puts a tick label somewhere it does not fit.
        //
        // `outer` moves with it: it is the rectangle the axis names and the
        // legend are placed against, and leaving it where the margins put it
        // would write them against an edge the panels no longer have.
        let margin_x0 = outer.x0;
        if let Some((x0, x1)) = fit.panel_x {
            outer.x0 = x0;
            outer.x1 = x1 + strip_w;
        }
        if let Some((y0, y1)) = fit.panel_y {
            outer.y0 = y0 - play_h - strip_h - group_top;
            outer.y1 = y1;
        }

        let area_x0 = outer.x0;
        let area_x1 = outer.x1 - strip_w;
        let area_y0 = outer.y0 + play_h + strip_h + group_top;
        let area_y1 = outer.y1;

        let cell_w = ((area_x1 - area_x0) - gap * (ncols as f64 - 1.0)) / ncols as f64;
        let cell_h = ((area_y1 - area_y0) - gap * (nrows as f64 - 1.0)) / nrows as f64;
        // In a ribbon the cell holds a name *and* a panel, so the panel gets what
        // is left under the name. Everything below — the ratio, the inset, the
        // centering — then works on the panel's own room, exactly as it does when
        // there is no name to make room for.
        //
        // A freed axis takes its room the same way and for the same reason: what
        // a shared thing writes once along an edge, an unshared thing writes in
        // every cell. So `cell_axis` is subtracted here beside the strip, and the
        // panel is what is left inside its cell.
        let cell_h = cell_h - cell_strip_h - cell_sides.0 - cell_axis.1 - group_h;
        let cell_w = cell_w - cell_axis.0 - cell_sides.1;
        // One cell to the next, across and down: the panel and everything each
        // cell owes beside it.
        let step_x = cell_w + cell_axis.0 + cell_sides.1 + gap;
        let step_y = cell_h + cell_strip_h + cell_sides.0 + cell_axis.1 + group_h + gap;

        // `theme(ratio = )` fixes the panel's width ÷ height. The cell keeps the
        // size the grid gave it and the *panel* shrinks inside it on whichever
        // axis has slack, then centers — so a ratio never changes what the plot
        // costs to place on a page, and a faceted row of circles gets round
        // circles rather than a re-negotiated layout. Applied per panel because
        // that is what the four callers waiting for it wanted (a circle, a
        // hexagon, a pile of dots, a cube), none of which is a claim about the
        // image (spec §7).
        let (panel_w, panel_h) = match ratio {
            Some(r) if r > 0.0 && cell_w > 0.0 && cell_h > 0.0 => {
                if cell_w / cell_h > r { (cell_h * r, cell_h) } else { (cell_w, cell_w / r) }
            }
            _ => (cell_w, cell_h),
        };
        let inset_x = (cell_w - panel_w) / 2.0;
        let inset_y = (cell_h - panel_h) / 2.0;

        // A name sits against what it names, so the strips move with the panels a
        // ratio centered. They stayed at the top of the area: seven maps in a row,
        // each shortened to the projection's shape, had their continents' names a
        // third of the page above them. With no ratio there is no slack, the inset
        // is zero, and every strip is where it always was.
        let play_strip = has_play.then(|| Layout {
            x0: area_x0,
            y0: outer.y0 + inset_y,
            x1: area_x1,
            y1: outer.y0 + inset_y + STRIP_H,
        });

        let mut panels = Vec::with_capacity(nrows * ncols);
        for row in 0..nrows {
            for col in 0..ncols {
                // Which subset this cell shows. A crossing reads its two levels
                // off the cell's own coordinates, so every cell has one. A ribbon
                // is numbered along its own direction — across then down for `|`,
                // down then across for `/` — and the cells past the last level are
                // the slack the fold left over, not combinations with no rows, so
                // they get no panel at all.
                // A nested facet's group is its line, and a cell past the end of
                // its group is slack, as a folded ribbon's tail is.
                let slot = if nest.is_some() {
                    let (line, along) = if along_cols { (row, col) } else { (col, row) };
                    match group_starts.get(line) {
                        Some(&(start, k)) if along < k => start + along,
                        _ => continue,
                    }
                } else {
                    match wrap {
                        Some(_) if along_cols => row * ncols + col,
                        Some(_) => col * nrows + row,
                        None => row * ncols + col,
                    }
                };
                if wrap.is_some() && slot >= wrap_values.len() { continue }

                let cell_x0 = area_x0 + col as f64 * step_x;
                let cell_y0 = area_y0 + row as f64 * step_y + group_h;
                let x0 = cell_x0 + cell_axis.0 + inset_x;
                let y0 = cell_y0 + cell_strip_h + cell_sides.0 + inset_y;
                panels.push(Panel {
                    rect: Layout { x0, y0, x1: x0 + panel_w, y1: y0 + panel_h },
                    row,
                    col,
                    slot,
                    // Spanning the *cell*, not the panel: a `theme(ratio = )`
                    // narrows the panel inside its cell, and a name that narrowed
                    // with it would drift away from the column of names above and
                    // below it.
                    // Down by the inset, though, so the name stays on top of the
                    // panel it names rather than at the top of an empty cell.
                    strip: (cell_strip_h > 0.0).then(|| Layout {
                        x0: cell_x0 + cell_axis.0,
                        y0: cell_y0 + inset_y,
                        x1: cell_x0 + cell_axis.0 + cell_w,
                        y1: cell_y0 + inset_y + cell_strip_h,
                    }),
                });
            }
        }

        // Each group's name, once, across what the group holds: above its line of
        // panels for `|`, above its column for `/`.
        let group_strips: Vec<(Layout, String)> = nest.map_or_else(Vec::new, |n| {
            n.groups.iter().enumerate().filter_map(|(g, (name, k))| {
                if *k == 0 { return None }
                if along_cols {
                    let row_top = area_y0 + g as f64 * step_y;
                    let x0 = area_x0 + cell_axis.0;
                    let x1 = area_x0 + (*k - 1) as f64 * step_x + cell_axis.0 + cell_w;
                    Some((Layout { x0, y0: row_top + inset_y, x1, y1: row_top + inset_y + group_h }, name.clone()))
                } else {
                    let x0 = area_x0 + g as f64 * step_x + cell_axis.0;
                    let y0 = outer.y0 + play_h + inset_y;
                    Some((Layout { x0, y0, x1: x0 + cell_w, y1: y0 + group_top }, name.clone()))
                }
            }).collect()
        });

        // Never outward: a page only takes room away (`page::align`), so an edge it
        // hands back left of this plot's own margin is the margin measured before a
        // shared scale widened the tick labels. Following it there drew the y name
        // off the edge of the cell.
        let moved_x = (outer.x0 - margin_x0).max(0.0);
        PanelGrid { outer, panels, nrows, ncols, col_values, row_values, wrap_values,
                    group_strips, inset: (inset_x, inset_y), moved_x,
                    play_strip, free }
    }

    /// Fixed scales mean one set of tick labels is enough — they are drawn
    /// only where a panel touches the margin they live in: x labels under the
    /// bottom row, y labels beside the left column.
    ///
    /// "The bottom row" stops being true the moment a ribbon is folded: with ten
    /// panels in a 4 × 3 rectangle the last row holds two, and the two above the
    /// gap have nothing below them either. So the rule is stated as *no panel
    /// sits directly below this one*, which is the same sentence one step more
    /// general — a full rectangle reduces to the bottom row exactly.
    /// A **freed** axis short-circuits both of these, and the reason is the one
    /// sentence above read backwards: one set of tick labels is enough only
    /// because one scale is. Give every panel its own scale and the numbers under
    /// the bottom row describe nothing but the bottom row.
    pub(crate) fn labels_x(&self, p: &Panel) -> bool {
        if self.free.0 {
            return true;
        }
        if self.wrap_values.is_empty() {
            return p.row == self.nrows - 1;
        }
        !self.panels.iter().any(|q| q.col == p.col && q.row == p.row + 1)
    }

    pub(crate) fn labels_y(&self, p: &Panel) -> bool {
        self.free.1 || p.col == 0
    }
}

// ---------------------------------------------------------------------------
// Crowded category names
// ---------------------------------------------------------------------------

/// How far apart two names have to be, measured *across* their lines, to be
/// read: a cap height and one pixel. That is tight leading (0.81 em at the
/// default size), and deliberately so: 142 names down a 1400px axis sit 9.4px
/// apart and read cleanly, and a rule that thinned them would thin a plot that
/// works. Upright names side by side are measured along their lines instead,
/// by their widths.
///
/// **Along a line the clearance is the width estimate's own generosity**, and
/// no gap is added to it. `estimate_text_width` allows 0.58 em a letter, and the
/// tick font sets about 0.50 to 0.55, so two names whose estimates just meet
/// stand a letter or so apart when drawn: about a word space, which is the gap
/// that keeps two neighbors from reading as one name. Adding 4px on top turned
/// ten country names that read cleanly upright (`United States` beside
/// `Indonesia`, 71px apart).
pub(crate) fn name_pitch(font_sm: f64) -> f64 {
    estimate_cap_height(font_sm) + 1.0
}

/// The height of a row of x names drawn at `angle`: upright, one cap height;
/// turned, the bounding box of the widest name turned through it,
/// w·sin θ + h·cos θ. The one measure for every such row: the margin under a
/// shared axis, the band under each panel of a freed one, and the place the
/// axis's own name is set below them.
pub(crate) fn turned_height(widest: f64, cap: f64, angle: Option<f64>) -> f64 {
    match angle {
        Some(deg) if deg != 0.0 => {
            let t = deg.abs().to_radians();
            widest * t.sin() + cap * t.cos()
        }
        _ => cap,
    }
}

/// Do these names clear each other when every `stride`-th one is drawn?
///
/// `at` is each name's tick in pixels along its axis, `widths` its estimated
/// width, `across` the pitch [`name_pitch`] asks for, and `angle` the degrees
/// the names are turned through (0 upright, 90 reading upward; names stacked
/// down a y axis are the 90 case, since they are lines side by side too).
///
/// Upright names are placed where `write_ticks` draws them ([`upright_span`]):
/// centered on their ticks, or, with `inward` set, drawn inward from a tick
/// whose centered name would cross the panel's edge. Two neighbors clear when
/// one ends where the next begins, or before, and with `inward` set each name
/// must also end inside its panel: one wider than the room from its tick to the
/// far edge runs into the next panel's names however it is drawn (2026-12-18:
/// one country to a panel, "Central African Republic" over "United Kingdom"),
/// and no neighbor in its own panel shows that. Turned names are parallel lines
/// anchored at their ends, so two neighbors clear when the lines are far enough
/// apart across (`d·sin θ`), or when the longer one ends before the other
/// begins along (`d·cos θ`), which is what lets a few short names at a shallow
/// angle keep every one. A turned name is never drawn inward.
pub(crate) fn names_clear(at: &[f64], widths: &[f64], across: f64, angle: f64,
                          stride: usize, inward: Option<(f64, f64)>) -> bool {
    let t = angle.abs().to_radians();
    let kept: Vec<usize> = (0..at.len()).step_by(stride.max(1)).collect();
    let inside = |&i: &usize| match (angle == 0.0, inward) {
        (true, Some((lo, hi))) => {
            let (a, b) = upright_span(at[i], widths[i], inward);
            a >= lo - 0.5 && b <= hi + 0.5
        }
        _ => true,
    };
    kept.iter().all(inside) && kept.windows(2).all(|w| {
        let (i, j) = (w[0], w[1]);
        let d = (at[j] - at[i]).abs();
        if angle == 0.0 {
            let (a, b) = (upright_span(at[i], widths[i], inward),
                          upright_span(at[j], widths[j], inward));
            let (first, second) = if at[i] <= at[j] { (a, b) } else { (b, a) };
            first.1 <= second.0
        } else {
            d * t.sin() >= across || d * t.cos() >= widths[i].max(widths[j])
        }
    })
}

/// Where `write_ticks` draws an upright label `w` wide on the tick at `x`, as
/// the span it covers along the axis. It is centered on the tick, except in a
/// grid of several panel columns, where `inward` holds the panel's edges and a
/// label that centered would cross one is drawn inward from its tick, so no
/// label narrower than its panel reaches into the next. Every check on whether
/// labels clear each other measures this span, never the centered one: an edge
/// name drawn inward moves half its width toward its neighbor, and measured
/// centered it was printed over that neighbor (2026-12-17: "United Kingdom"
/// over "Peru" in every panel of a faceted bar chart, and "Male" over "Female"
/// in a faceted mosaic).
pub(crate) fn upright_span(x: f64, w: f64, inward: Option<(f64, f64)>) -> (f64, f64) {
    let half = w / 2.0;
    match inward {
        Some((lo, _)) if x - half < lo => (x, x + w),
        Some((_, hi)) if x + half > hi => (x - w, x),
        _ => (x - half, x + half),
    }
}

/// The angle a row of x names is drawn at. A stated `tick_angle` is the
/// caller's and is kept whatever it costs; an unstated one stays upright while
/// every name fits side by side and turns to 90 when any two collide. Ninety
/// rather than 45 because it is the angle that fits the most names: a name
/// turned upright takes one line's height of the axis whatever its length, and
/// it is the reading ggdendro and `guide_axis(angle = 90)` give a crowded axis.
///
/// `inward` is the panel's edges in a grid of several columns ([`upright_span`]).
pub(crate) fn names_angle(at: &[f64], widths: &[f64], stated: Option<f64>,
                          inward: Option<(f64, f64)>) -> Option<f64> {
    match stated {
        Some(a) => Some(a),
        None if !names_clear(at, widths, 0.0, 0.0, 1, inward) => Some(90.0),
        None => None,
    }
}

/// How many names to step over so that the drawn ones clear each other: 1 when
/// every name fits, otherwise the smallest stride that does. The names kept are
/// the first and every `stride`-th after it, so the ones drawn are always a
/// subset of a roomier axis's, at even spacing, which is the cube's rule for a
/// foreshortened axis applied to a row of names.
pub(crate) fn names_stride(at: &[f64], widths: &[f64], across: f64, angle: f64,
                           inward: Option<(f64, f64)>) -> usize {
    let n = at.len().max(1);
    (1..=n).find(|&k| names_clear(at, widths, across, angle, k, inward)).unwrap_or(n)
}

/// The names a row draws: their indices, the stride they were kept at, and how
/// many were too wide for their panel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeptNames {
    pub(crate) kept: Vec<usize>,
    pub(crate) stride: usize,
    pub(crate) too_wide: usize,
}

/// Which names a row keeps. **A name too wide for its panel is never drawn**
/// (2026-12-18): upright in a grid of several columns, one wider than the room
/// from its tick to its panel's far edge runs into the next panel's names
/// however it is placed, and no stride leaves it out, since the first name is
/// always kept. At a stated `tick_angle = 0`, one country to a panel printed
/// "Central African Republic" over "United Kingdom", on a freed axis and a
/// shared one alike. Of the names that fit, the first and every `stride`-th
/// after it are kept, by [`names_stride`], so with none too wide the row is
/// thinned exactly as before.
pub(crate) fn names_kept(at: &[f64], widths: &[f64], across: f64, angle: f64,
                         inward: Option<(f64, f64)>) -> KeptNames {
    let n = at.len().min(widths.len());
    let fit: Vec<usize> = (0..n)
        .filter(|&i| names_clear(&at[i..=i], &widths[i..=i], across, angle, 1, inward))
        .collect();
    let pick = |v: &[f64]| -> Vec<f64> { fit.iter().map(|&i| v[i]).collect() };
    let stride = names_stride(&pick(at), &pick(widths), across, angle, inward);
    KeptNames { too_wide: n - fit.len(), kept: fit.into_iter().step_by(stride).collect(), stride }
}

/// Is this an evenly spaced run, and what is its step?
fn even_step(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let step = values[1] - values[0];
    let even = values.windows(2).all(|w| ((w[1] - w[0]) - step).abs() <= step.abs() * 1e-9);
    (even && step > 0.0).then_some(step)
}

/// How round a number is: the largest power of ten it is a multiple of, and zero
/// the roundest of all.
fn roundness(v: f64) -> f64 {
    if v == 0.0 {
        return f64::INFINITY;
    }
    let mut p = 10f64.powf(v.abs().log10().floor());
    while p >= 1e-12 {
        let q = v / p;
        if (q - q.round()).abs() < 1e-6 {
            return p;
        }
        p /= 10.0;
    }
    0.0
}

/// The strides worth trying on a run of numbers, smallest first. On an evenly
/// spaced linear axis whose step is round (1, 2 or 5 times a power of ten), only
/// the strides that land on a larger round step, so the numbers kept are the ones
/// that step would have chosen: a step of 5 thins to 10, 20 and 50, a step of 2 to
/// 10 and 20, a step of 1 to 2, 5 and 10. Elsewhere (a log axis, a calendar, an
/// uneven run) every stride in turn, as for names.
pub(crate) fn number_strides(values: &[f64], linear: bool) -> Vec<usize> {
    let n = values.len().max(1);
    let Some(step) = even_step(values).filter(|_| linear) else {
        return (1..=n).collect();
    };
    let p = 10f64.powf(step.log10().floor());
    let m = step / p;
    if ![1.0, 2.0, 5.0].iter().any(|r| (m - r).abs() < 1e-9) {
        return (1..=n).collect();
    }
    let mut strides = vec![1];
    for power in 0..12 {
        for mantissa in [1.0, 2.0, 5.0] {
            let wider = mantissa * p * 10f64.powi(power);
            let k = wider / step;
            if wider > step && (k - k.round()).abs() < 1e-9 && (k.round() as usize) < n {
                strides.push(k.round() as usize);
            }
        }
    }
    strides.dedup();
    strides
}

/// Where a thinned run of numbers starts. On an evenly spaced linear axis it is
/// the first tick that lands on a multiple of the wider step, so a thinned 10,
/// 20, 30, 40, 50 keeps 20 and 40. When one number is all that fits, it is the
/// roundest, 2000 of 1960, 1980 and 2000, or 0 wherever 0 is drawn. Elsewhere
/// (a log axis, a calendar, an uneven run), the first, as for names.
pub(crate) fn numbers_from(values: &[f64], stride: usize, linear: bool) -> usize {
    let k = stride.max(1);
    let Some(step) = even_step(values).filter(|_| linear) else {
        return 0;
    };
    if k >= values.len() {
        return (0..values.len())
            .fold(0, |best, i| if roundness(values[i]) > roundness(values[best]) { i } else { best });
    }
    let wide = step * k as f64;
    (0..k.min(values.len()))
        .find(|&o| { let q = values[o] / wide; (q - q.round()).abs() < 1e-6 })
        .unwrap_or(0)
}

/// Do these upright numbers clear each other when every `stride`-th one from
/// `from` is drawn? Each is placed where `write_ticks` puts it: centered on its
/// tick, or, where `snap` is set and a centered label would cross the panel's
/// edge `lo`..`hi`, drawn inward from its tick. Two neighbors clear when one ends
/// where the next begins, or before, since the width estimate already allows a
/// letter's room ([`name_pitch`] says why no gap is added). Names are placed
/// the same way, by [`names_clear`], since both are drawn by [`upright_span`].
pub(crate) fn numbers_clear(at: &[f64], widths: &[f64], lo: f64, hi: f64, snap: bool,
                            stride: usize, from: usize) -> bool {
    let extent = |i: usize| upright_span(at[i], widths[i], snap.then_some((lo, hi)));
    let kept: Vec<usize> = (from..at.len()).step_by(stride.max(1)).collect();
    kept.windows(2).all(|w| extent(w[0]).1 <= extent(w[1]).0)
}

/// How many upright numbers to step over so that the drawn ones clear each
/// other: 1 when every one fits, otherwise the smallest stride that does.
pub(crate) fn numbers_stride(values: &[f64], at: &[f64], widths: &[f64], lo: f64, hi: f64,
                             snap: bool, linear: bool) -> usize {
    let n = at.len().max(1);
    number_strides(values, linear).into_iter()
        .find(|&k| numbers_clear(at, widths, lo, hi, snap, k, numbers_from(values, k, linear)))
        .unwrap_or(n)
}

/// The same question for numbers one above another down a `y` axis, which clear
/// when they stand a line's height apart ([`names_clear`] at 90 degrees).
pub(crate) fn numbers_stride_stacked(values: &[f64], at: &[f64], widths: &[f64], across: f64,
                                     linear: bool) -> usize {
    let n = at.len().max(1);
    number_strides(values, linear).into_iter()
        .find(|&k| names_clear(at, widths, across, 90.0, k, None))
        .unwrap_or(n)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ticks::nice_ticks;

    /// A thinned even run starts on the wider step: 10 to 50 keeps 20 and 40,
    /// and 0 to 50 keeps 0, 20 and 40. A log or calendar run starts at the first.
    #[test]
    fn thinned_numbers_start_on_the_wider_step() {
        assert_eq!(numbers_from(&[10.0, 20.0, 30.0, 40.0, 50.0], 2, true), 1);
        assert_eq!(numbers_from(&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0], 2, true), 0);
        assert_eq!(numbers_from(&[10.0, 20.0, 30.0, 40.0, 50.0], 2, false), 0);
        assert_eq!(numbers_from(&[1.0, 2.0, 5.0, 10.0], 2, true), 0, "uneven: the first");
        assert_eq!(numbers_from(&[1960.0, 1980.0, 2000.0], 3, true), 2, "one kept: the roundest");
        assert_eq!(numbers_from(&[-2000.0, 0.0, 2000.0], 3, true), 1, "one kept: zero");
    }

    /// The strides tried on a round step land on larger round steps only, so a
    /// 5K step thins to 10K, 20K or 50K and never to 15K.
    #[test]
    fn numbers_thin_to_larger_round_steps() {
        let five: Vec<f64> = (0..11).map(|i| i as f64 * 5_000.0).collect();
        assert_eq!(number_strides(&five, true), vec![1, 2, 4, 10]);
        let two: Vec<f64> = (0..11).map(|i| i as f64 * 2.0).collect();
        assert_eq!(number_strides(&two, true), vec![1, 5, 10]);
        assert_eq!(number_strides(&five, false), (1..=11).collect::<Vec<_>>(), "not linear");
    }

    /// An edge number drawn inward takes its width toward the middle, so two
    /// that clear when centered can meet once placed as drawn.
    #[test]
    fn numbers_are_measured_where_they_are_drawn() {
        let (at, w) = ([10.0, 60.0], [30.0, 30.0]);
        assert!(numbers_clear(&at, &w, 0.0, 70.0, false, 1, 0), "centered, 30 apart clears");
        assert!(!numbers_clear(&at, &w, 20.0, 50.0, true, 1, 0),
                "drawn inward from both edges, the two meet");
        assert_eq!(numbers_stride(&[0.0, 1.0], &at, &w, 20.0, 50.0, true, true), 2);
    }

    fn grid(cols: Vec<&str>, rows: Vec<&str>) -> PanelGrid {
        grid_with(cols, rows, None, None)
    }

    fn grid_with(cols: Vec<&str>, rows: Vec<&str>, ratio: Option<f64>,
                 tick_angle: Option<f64>) -> PanelGrid {
        grid_played(cols, rows, ratio, tick_angle, false)
    }

    fn grid_played(cols: Vec<&str>, rows: Vec<&str>, ratio: Option<f64>,
                   tick_angle: Option<f64>, has_play: bool) -> PanelGrid {
        grid_fitted(cols, rows, ratio, tick_angle, has_play, Fit::free())
    }

    fn grid_fitted(cols: Vec<&str>, rows: Vec<&str>, ratio: Option<f64>,
                   tick_angle: Option<f64>, has_play: bool, fit: Fit) -> PanelGrid {
        grid_wrapped(cols, rows, ratio, tick_angle, has_play, fit, None)
    }

    fn grid_wrapped(cols: Vec<&str>, rows: Vec<&str>, ratio: Option<f64>,
                    tick_angle: Option<f64>, has_play: bool, fit: Fit,
                    wrap: Option<usize>) -> PanelGrid {
        grid_freed(cols, rows, ratio, tick_angle, has_play, fit, wrap,
                   (false, false), (0.0, 0.0))
    }

    #[allow(clippy::too_many_arguments)]
    fn grid_freed(cols: Vec<&str>, rows: Vec<&str>, ratio: Option<f64>,
                  tick_angle: Option<f64>, has_play: bool, fit: Fit,
                  wrap: Option<usize>, free: (bool, bool),
                  cell_axis: (f64, f64)) -> PanelGrid {
        let t = nice_ticks(0.0, 10.0, 5);
        PanelGrid::compute(
            800.0,
            600.0,
            (12.0, 14.0, 18.0),
            &t,
            &t,
            "X",
            "Y",
            Heads::default(),
            LegendRoom::default(),
            cols.into_iter().map(String::from).collect(),
            rows.into_iter().map(String::from).collect(),
            ratio,
            tick_angle,
            0.0,
            0.0,
            false,
            has_play,
            wrap,
            None,
            free,
            cell_axis,
            (0.0, 0.0),
            fit,
        )
    }

    /// **A name that leaves its panel does not fit upright** (2026-12-18). One
    /// name wider than the room from its tick to the far edge runs into the next
    /// panel's names however it is drawn, and with no neighbor in its own panel
    /// nothing showed it: one country to a panel printed "Central African
    /// Republic" over "United Kingdom". Turned, it is a line and fits.
    #[test]
    fn a_name_that_leaves_its_panel_does_not_fit_upright() {
        let (at, w, edges) = ([60.0], [145.0], Some((0.0, 120.0)));
        assert!(names_clear(&at, &w, 9.0, 0.0, 1, None), "alone in a margin, it fits");
        assert!(!names_clear(&at, &w, 9.0, 0.0, 1, edges));
        assert_eq!(names_angle(&at, &w, None, edges), Some(90.0));
        assert!(names_clear(&at, &w, 9.0, 90.0, 1, edges));
        // One that fits between its tick and the far edge is untouched.
        assert!(names_clear(&[60.0], &[100.0], 9.0, 0.0, 1, edges));
    }

    /// **At a stated upright angle, a name too wide for its panel is left out**
    /// (2026-12-18), and the names that fit are thinned among themselves. No
    /// stride can leave out the first name, so before this a panel whose first
    /// name was too wide kept that one name alone, across the next panel.
    #[test]
    fn a_name_too_wide_for_its_panel_is_left_out() {
        let edges = Some((0.0, 120.0));
        let across = name_pitch(11.0);
        // One name, too wide: none kept.
        let k = names_kept(&[60.0], &[145.0], across, 0.0, edges);
        assert_eq!((k.kept, k.stride, k.too_wide), (vec![], 1, 1));
        // Three slots, the first and last too wide, the middle one fits.
        let (at, w) = ([20.0, 60.0, 100.0], [154.0, 89.0, 140.0]);
        assert_eq!(names_stride(&at, &w, across, 0.0, edges), 3, "the stride alone keeps the first");
        let k = names_kept(&at, &w, across, 0.0, edges);
        assert_eq!((k.kept, k.too_wide), (vec![1], 2));
        // With none too wide, the row is kept as the stride keeps it.
        let (at, w) = ([50.0, 150.0, 250.0, 350.0, 450.0], [120.0; 5]);
        let wide = Some((0.0, 500.0));
        assert_eq!(names_stride(&at, &w, across, 0.0, wide), 2);
        let k = names_kept(&at, &w, across, 0.0, wide);
        assert_eq!((k.kept, k.stride, k.too_wide), (vec![0, 2, 4], 2, 0));
        // Turned, nothing is too wide.
        let k = names_kept(&[60.0], &[145.0], across, 90.0, edges);
        assert_eq!((k.kept, k.too_wide), (vec![0], 0));
    }

    /// **The left margin holds what turned names hang past the first panel**
    /// (2026-12-18), and grows only by what the y axis's numbers do not already
    /// give it. A name turned to 45 degrees hangs left of its tick, and the
    /// longest ran off the canvas.
    #[test]
    fn the_left_margin_holds_the_lean_of_turned_names() {
        let t = nice_ticks(0.0, 10.0, 5);
        let leaning = |lean: f64| PanelGrid::compute(800.0, 600.0, (12.0, 14.0, 18.0), &t, &t, "X", "Y",
            Heads::default(), LegendRoom::default(), vec![], vec![], None, Some(45.0), lean, 0.0, false, false,
            None, None, (false, false), (0.0, 0.0), (0.0, 0.0), Fit::free()).panels[0].rect.x0;
        assert_eq!(leaning(10.0), leaning(0.0), "the y numbers' margin already holds a short lean");
        assert!((leaning(120.0) - (120.0 + GIVEN_UP_PAD)).abs() < 1e-9, "{}", leaning(120.0));
    }

    /// An axis with no tick labels reserves nothing on **either** margin.
    ///
    /// `tick_band` has zeroed the bottom for this case since the cube was built,
    /// and its comment names all four plots in it — the cube, the circle, the
    /// packing, and a plot whose axis a page-mate draws. The *right* margin kept
    /// a 20px fallback for half of a last label that none of the four writes, so
    /// "the cube takes the whole panel" was false by 20px the whole time.
    ///
    /// Pinned on both margins together, because one rule stated in two places is
    /// how the second one came to be missed.
    #[test]
    fn an_axis_with_no_tick_labels_reserves_neither_margin() {
        let empty = TickSpec::empty();
        let ticked = nice_ticks(0.0, 10.0, 5);
        let bare = |xt: &TickSpec, yt: &TickSpec, xl: &str, yl: &str| {
            PanelGrid::compute(800.0, 600.0, (12.0, 14.0, 18.0), xt, yt, xl, yl,
                               Heads::default(), LegendRoom::default(), vec![], vec![], None, None, 0.0, 0.0, false, false,
                               None, None, (false, false), (0.0, 0.0), (0.0, 0.0), Fit::free())
        };
        let cube = bare(&empty, &empty, "", "");
        let flat = bare(&ticked, &ticked, "X", "Y");

        // The bottom: already right, and asserted here so the pair cannot drift.
        assert!(cube.panels[0].rect.y1 > flat.panels[0].rect.y1,
                "no x tick labels means no band reserved under the panel");
        // The right: the defect. A cube's panel must reach further right than a
        // ticked plot's, not stop 20px short of the same place.
        assert!(cube.panels[0].rect.x1 > flat.panels[0].rect.x1,
                "no x tick labels means no half-label reserved beside the panel");
        // And exactly: nothing but the general 12px margin is held back.
        assert!((800.0 - cube.panels[0].rect.x1 - 12.0).abs() < 1e-9,
                "a cube gives up the margin and nothing else, got {}",
                800.0 - cube.panels[0].rect.x1);
    }

    /// The composed plot's whole promise, at the layout level: the page says
    /// where the panels run and the margins give up the difference. Without it
    /// a marginal histogram sits over the scatter it is supposed to describe by
    /// however much their tick labels happen to differ in width.
    #[test]
    fn a_fitted_panel_takes_the_extent_the_page_gives_it() {
        let free = grid(vec![], vec![]);
        let fit = Fit { panel_x: Some((120.0, 500.0)), ..Fit::free() };
        let fitted = grid_fitted(vec![], vec![], None, None, false, fit);
        let p = &fitted.panels[0].rect;
        assert!((p.x0 - 120.0).abs() < 1e-9 && (p.x1 - 500.0).abs() < 1e-9,
                "the panel runs exactly where the page put it");
        assert_eq!((p.y0, p.y1), (free.panels[0].rect.y0, free.panels[0].rect.y1),
                   "the axis nobody shared keeps the margins it measured for itself");
        assert!((fitted.outer.x0 - 120.0).abs() < 1e-9,
                "the axis name and the legend follow the panel, not the old margin");
    }

    /// Faceting inside a composed plot: the *area* the panels divide is what the
    /// page fixed, so the strips still get their band out of it rather than the
    /// page's arithmetic being redone per panel.
    #[test]
    fn a_fitted_facet_divides_the_extent_it_was_given() {
        let fit = Fit { panel_x: Some((100.0, 600.0)), ..Fit::free() };
        let g = grid_fitted(vec!["a", "b"], vec![], None, None, false, fit);
        assert!((g.panels[0].rect.x0 - 100.0).abs() < 1e-9);
        assert!((g.panels[1].rect.x1 - 600.0).abs() < 1e-9);
        assert!((g.panels[0].rect.y0 - (g.outer.y0 + STRIP_H)).abs() < 1e-9,
                "the strip band is still taken from inside the fitted area");
    }

    // `theme(ratio = )` is a statement about a *panel*, and the property worth
    // pinning is that it stays one when there are several: a faceted row of
    // circles wants every circle round, not one.
    #[test]
    fn ratio_fixes_every_panel_and_leaves_the_image_alone() {
        let plain = grid(vec![], vec![]);
        let square = grid_with(vec![], vec![], Some(1.0), None);
        assert!((square.panels[0].rect.w() - square.panels[0].rect.h()).abs() < 0.01,
                "ratio = 1 should give a square panel");
        assert!(square.panels[0].rect.w() < plain.panels[0].rect.w(),
                "the panel shrinks to meet the ratio, it does not grow");
        assert_eq!(plain.outer.w(), square.outer.w(),
                   "the image keeps the size it was given");

        let faceted = grid_with(vec!["a", "b", "c"], vec![], Some(1.0), None);
        for panel in &faceted.panels {
            assert!((panel.rect.w() - panel.rect.h()).abs() < 0.01,
                    "every panel is square, not just the first");
        }
    }

    // Turning the labels has to buy them the room they now need, or the plot
    // draws them over the axis title and says nothing.
    #[test]
    fn turned_tick_labels_earn_a_taller_bottom_margin() {
        let upright = grid(vec![], vec![]);
        let turned = grid_with(vec![], vec![], None, Some(45.0));
        assert!(turned.panels[0].rect.h() < upright.panels[0].rect.h(),
                "a turned label is taller, so the panel gives up the height");
    }

    /// Names that fit side by side stay upright and all drawn; names that do not
    /// turn to 90 and stay all drawn while a line's height fits between ticks;
    /// past that, every `stride`-th one. A stated angle is never overridden.
    #[test]
    fn crowded_names_turn_then_thin() {
        let across = name_pitch(11.0);
        let ticks = |n: usize, pitch: f64| (0..n).map(|i| i as f64 * pitch).collect::<Vec<_>>();
        let words = |n: usize, w: f64| vec![w; n];

        // Five 40px names 150px apart: upright, every one.
        let (at, w) = (ticks(5, 150.0), words(5, 40.0));
        assert_eq!(names_angle(&at, &w, None, None), None);
        assert_eq!(names_stride(&at, &w, across, 0.0, None), 1);

        // Forty 50px names 17.5px apart: turned, every one.
        let (at, w) = (ticks(40, 17.5), words(40, 50.0));
        assert_eq!(names_angle(&at, &w, None, None), Some(90.0));
        assert_eq!(names_stride(&at, &w, across, 90.0, None), 1);

        // 142 names 5.1px apart: turned, and 1 in 2, since two slots are 10.2px.
        let (at, w) = (ticks(142, 5.1), words(142, 50.0));
        assert_eq!(names_angle(&at, &w, None, None), Some(90.0));
        assert_eq!(names_stride(&at, &w, across, 90.0, None), 2);

        // A stated angle is kept, and thinned at that angle: 45 degrees needs
        // √2 times the pitch 90 does.
        assert_eq!(names_angle(&at, &w, Some(45.0), None), Some(45.0));
        assert_eq!(names_stride(&at, &w, across, 45.0, None), 3);
        // Stated upright is kept upright, and thinned by the names' widths.
        assert_eq!(names_angle(&at, &w, Some(0.0), None), Some(0.0));
        assert_eq!(names_stride(&at, &w, across, 0.0, None), 10);
    }

    /// In a grid of several columns a name that centered would cross its
    /// panel's edge is drawn inward from its tick, so it is measured there. Two
    /// names on a 140px panel, 80px and 26px wide on ticks 70px apart, clear
    /// each other centered. Drawn inward, the first covers 35..115 and the
    /// second 92..118, so they turn.
    #[test]
    fn a_name_drawn_inward_is_measured_where_it_is_drawn() {
        let (at, w, edges) = (vec![35.0, 105.0], vec![80.0, 26.0], Some((0.0, 140.0)));
        assert_eq!(upright_span(35.0, 80.0, None), (-5.0, 75.0));
        assert_eq!(upright_span(35.0, 80.0, edges), (35.0, 115.0));
        assert_eq!(upright_span(130.0, 40.0, edges), (90.0, 130.0));
        assert_eq!(names_angle(&at, &w, None, None), None);
        assert_eq!(names_angle(&at, &w, None, edges), Some(90.0));
        // A stated upright angle is kept, and one of the two is left out.
        assert_eq!(names_stride(&at, &w, name_pitch(11.0), 0.0, edges), 2);
        // Numbers have always been measured this way, through the same span.
        assert!(!numbers_clear(&at, &w, 0.0, 140.0, true, 1, 0));
        assert!(numbers_clear(&at, &w, 0.0, 140.0, false, 1, 0));
    }

    #[test]
    fn an_unfaceted_plot_is_one_panel_equal_to_the_outer_frame() {
        let g = grid(vec![], vec![]);
        assert_eq!(g.panels.len(), 1);
        let (p, o) = (&g.panels[0].rect, &g.outer);
        assert_eq!((p.x0, p.y0, p.x1, p.y1), (o.x0, o.y0, o.x1, o.y1));
        assert!(g.play_strip.is_none(), "an unplayed plot claims no band");
    }

    /// A frame sequence earns a strip, and pays for it out of the panel — the
    /// same trade a facet's column names make. The point being pinned is the
    /// *unplayed* half: nothing above moves unless `play` is bound.
    #[test]
    fn play_claims_a_band_and_only_when_it_is_bound() {
        let plain = grid_played(vec![], vec![], None, None, false);
        let played = grid_played(vec![], vec![], None, None, true);

        let strip = played.play_strip.as_ref().expect("a played plot has a band");
        assert_eq!(strip.y0, played.outer.y0, "the band is the topmost thing inside the margins");
        assert!((strip.h() - STRIP_H).abs() < 1e-9);
        assert!((played.panels[0].rect.y0 - (plain.panels[0].rect.y0 + STRIP_H)).abs() < 1e-9,
                "the panel starts exactly one strip lower, and gives up exactly that height");
        assert_eq!(plain.panels[0].rect.y1, played.panels[0].rect.y1, "nothing else moves");
    }

    /// The band names the whole plot, so it sits *above* the names of the
    /// panels rather than among them — otherwise the facet's strip and the
    /// play strip would be written into the same pixels.
    #[test]
    fn a_played_facet_stacks_the_two_strips_rather_than_overlapping_them() {
        let g = grid_played(vec!["a", "b"], vec![], None, None, true);
        let strip = g.play_strip.as_ref().expect("still a band");
        assert_eq!(strip.y0, g.outer.y0);
        assert!(g.panels[0].rect.y0 >= strip.y1 + STRIP_H - 1e-9,
                "the facet's own strip fits between the play band and the panels");
    }

    #[test]
    fn column_facets_divide_the_width_equally_with_gaps_between() {
        let g = grid(vec!["a", "b", "c"], vec![]);
        assert_eq!((g.nrows, g.ncols, g.panels.len()), (1, 3, 3));
        let w0 = g.panels[0].rect.w();
        assert!(g.panels.iter().all(|p| (p.rect.w() - w0).abs() < 1e-9));
        assert!((g.panels[1].rect.x0 - g.panels[0].rect.x1 - PANEL_GAP).abs() < 1e-9);
        // The strip band sits above the panels, inside the outer frame.
        assert!((g.panels[0].rect.y0 - g.outer.y0 - STRIP_H).abs() < 1e-9);
        assert!((g.panels[2].rect.x1 - g.outer.x1).abs() < 1e-9);
    }

    #[test]
    fn a_crossed_grid_is_row_major_and_complete() {
        let g = grid(vec!["a", "b", "c"], vec!["u", "v"]);
        assert_eq!((g.nrows, g.ncols, g.panels.len()), (2, 3, 6));
        assert_eq!((g.panels[4].row, g.panels[4].col), (1, 1));
        // Row strips claim width on the right.
        assert!((g.panels[2].rect.x1 - (g.outer.x1 - STRIP_W)).abs() < 1e-9);
    }

    #[test]
    fn tick_labels_belong_to_the_margin_edges_only() {
        let g = grid(vec!["a", "b"], vec!["u", "v"]);
        let at = |r: usize, c: usize| &g.panels[r * g.ncols + c];
        assert!(g.labels_x(at(1, 0)) && !g.labels_x(at(0, 0)));
        assert!(g.labels_y(at(0, 0)) && !g.labels_y(at(0, 1)));
    }

    // -- wrap: the ribbon folded into a rectangle ---------------------------

    fn ten() -> Vec<&'static str> {
        vec!["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
    }

    fn wrapped(cols: Vec<&str>, rows: Vec<&str>, n: usize) -> PanelGrid {
        grid_wrapped(cols, rows, None, None, false, Fit::free(), Some(n))
    }

    /// Ten panels across the page are ten slivers; folded at four they are a
    /// 4 × 3 rectangle. One number decides both extents, because the second is
    /// however many turns the first takes.
    #[test]
    fn a_wrapped_ribbon_folds_into_a_rectangle() {
        let g = wrapped(ten(), vec![], 4);
        assert_eq!((g.nrows, g.ncols), (3, 4));
        assert_eq!(g.panels.len(), 10, "ten levels are ten panels");
        // Numbered along the ribbon: across, then down.
        assert_eq!((g.panels[4].row, g.panels[4].col, g.panels[4].slot), (1, 0, 4));
    }

    /// The two cells after the last level are the slack the fold left over, not
    /// combinations with no rows — so unlike a crossing's empty panel they get
    /// no frame at all, and nothing indexes them.
    #[test]
    fn the_cells_past_the_last_level_are_not_panels() {
        let g = wrapped(ten(), vec![], 4);
        assert_eq!(g.nrows * g.ncols, 12);
        assert_eq!(g.panels.len(), 10);
        assert!(g.panels.iter().all(|p| p.slot < 10));
        // Nothing sits in the bottom row past the second column.
        assert!(!g.panels.iter().any(|p| p.row == 2 && p.col >= 2));
    }

    /// The direction is the operator's, never the count's: `/` runs the levels
    /// down and turns after four *rows*, which numbers the ribbon column-major.
    #[test]
    fn wrapping_down_runs_the_levels_down() {
        let g = wrapped(vec![], ten(), 4);
        assert_eq!((g.nrows, g.ncols), (4, 3));
        let at = |r: usize, c: usize| g.panels.iter()
            .find(|p| p.row == r && p.col == c).map(|p| p.slot);
        // Column 0 holds levels 0..3 top to bottom; column 1 starts at 4.
        assert_eq!((at(0, 0), at(1, 0), at(3, 0)), (Some(0), Some(1), Some(3)));
        assert_eq!(at(0, 1), Some(4));
    }

    /// A ribbon has a different level in every cell, so alignment cannot name
    /// them: each panel carries its own band, and it spans the cell rather than
    /// the panel so the names stay in a column when a ratio narrows the panels.
    #[test]
    fn every_panel_of_a_ribbon_carries_its_own_name() {
        let g = wrapped(ten(), vec![], 4);
        assert_eq!(g.wrap_values.len(), 10);
        assert!(g.panels.iter().all(|p| p.strip.is_some()));
        for p in &g.panels {
            let s = p.strip.as_ref().unwrap();
            assert!((s.y1 - p.rect.y0).abs() < 1e-9, "the band sits directly on its panel");
            assert!(s.x0 <= p.rect.x0 + 1e-9 && s.x1 >= p.rect.x1 - 1e-9);
        }
        // A crossing keeps naming its columns once, above the grid.
        assert!(grid(vec!["a", "b"], vec![]).panels.iter().all(|p| p.strip.is_none()));
    }

    /// "The bottom row" is the wrong sentence the moment a row is ragged: with
    /// ten panels in a 4 × 3 rectangle, the two above the gap have nothing below
    /// them either and would otherwise lose their axis.
    #[test]
    fn a_ragged_row_still_draws_its_axis() {
        let g = wrapped(ten(), vec![], 4);
        let at = |r: usize, c: usize| g.panels.iter()
            .find(|p| p.row == r && p.col == c).expect("panel");
        // Bottom row, and the two hanging over the gap it left.
        assert!(g.labels_x(at(2, 0)) && g.labels_x(at(2, 1)));
        assert!(g.labels_x(at(1, 2)) && g.labels_x(at(1, 3)));
        // Everything with a panel under it stays silent.
        assert!(!g.labels_x(at(0, 0)) && !g.labels_x(at(1, 0)) && !g.labels_x(at(0, 3)));
        assert!(g.labels_y(at(1, 0)) && !g.labels_y(at(1, 1)));
    }

    /// The generalized rule has to *reduce* to the old one, or it is a second
    /// rule wearing the same name. A full rectangle is the case where it does.
    #[test]
    fn a_full_rectangle_is_the_bottom_row_exactly() {
        let g = wrapped(vec!["a", "b", "c", "d"], vec![], 2);
        assert_eq!((g.nrows, g.ncols, g.panels.len()), (2, 2, 4));
        for p in &g.panels {
            assert_eq!(g.labels_x(p), p.row == g.nrows - 1);
        }
    }

    /// One set of tick labels is enough only because one scale is. Free the
    /// axis and the numbers under the bottom row describe nothing but the bottom
    /// row, so every panel draws its own — and only for the axis that asked.
    #[test]
    fn a_freed_axis_is_ticked_in_every_panel() {
        let free_y = grid_freed(vec!["a", "b", "c"], vec!["u", "v"], None, None,
                                false, Fit::free(), None, (false, true), (30.0, 0.0));
        assert!(free_y.panels.iter().all(|p| free_y.labels_y(p)),
                "a freed y is ticked beside every panel, not just the left column");
        assert!(free_y.panels.iter().any(|p| !free_y.labels_x(p)),
                "x was not freed, so it is still ticked only along the bottom");

        let free_x = grid_freed(vec!["a", "b", "c"], vec!["u", "v"], None, None,
                                false, Fit::free(), None, (true, false), (0.0, 20.0));
        assert!(free_x.panels.iter().all(|p| free_x.labels_x(p)));
        assert!(free_x.panels.iter().any(|p| !free_x.labels_y(p)));
    }

    /// The room those labels need is taken out of each cell, the way a ribbon's
    /// strip is — what a shared thing writes once along an edge, an unshared one
    /// writes in every cell — so the panels shrink and the image does not.
    #[test]
    fn a_freed_axis_takes_its_room_from_every_cell() {
        let plain = grid(vec!["a", "b", "c"], vec![]);
        let freed = grid_freed(vec!["a", "b", "c"], vec![], None, None,
                               false, Fit::free(), None, (false, true), (30.0, 0.0));
        assert_eq!(freed.outer.x0, plain.outer.x0, "the outer frame is unmoved");
        assert!(freed.panels[0].rect.w() < plain.panels[0].rect.w(),
                "each panel gives up the width its own labels need");
        // And it is given up inside the cell: the first panel starts a gutter's
        // width right of where it used to.
        assert!((freed.panels[0].rect.x0 - plain.panels[0].rect.x0 - 30.0).abs() < 1e-9);
    }

    /// `check_facet` refuses `wrap` on a crossing, but `GOG_STRICT=0` draws an
    /// Illegal anyway — so the layout must decline the fold rather than trust
    /// the gate and index a rectangle that was never built.
    #[test]
    fn a_crossing_ignores_a_wrap_it_was_never_allowed_to_have() {
        let crossed = grid(vec!["a", "b", "c"], vec!["u", "v"]);
        let same = wrapped(vec!["a", "b", "c"], vec!["u", "v"], 2);
        assert_eq!((same.nrows, same.ncols), (crossed.nrows, crossed.ncols));
        assert!(same.wrap_values.is_empty());
        assert!(same.panels.iter().all(|p| p.strip.is_none()));
    }
}
