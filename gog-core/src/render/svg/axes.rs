//! The axes: the domain each position is fit to, and the ticks it carries.

use std::cmp::Ordering;

use super::*;

/// Collect the categories on one axis, in the order they should be drawn.
///
/// Any mark with a string column on this axis defines the categorical scale,
/// not just `bar` — a `point` on a categorical axis is a strip plot, and gating
/// that to one mark was a per-mark special case.
///
/// `reverse` flips the result for the y axis. Screen y grows downward while the
/// scale grows upward, so without it the first category would land at the bottom
/// and `order(gold, desc = TRUE)` would put the largest bar at the bottom of a
/// horizontal chart and the leftmost of a vertical one. Reversing keeps
/// `order` meaning one thing: first in sort order, first in reading order.
///
/// This doc comment spent several sessions attached to `FRAME_INSET`, 280 lines
/// up: a second `///` block was added directly beneath it with no blank line
/// between, so rustdoc glued both onto the const and this function had none.
pub(super) fn detect_categories(
    eff: &[&DataFrame],
    // The `order()` this axis takes, which the caller decides: the plot's, or
    // none when it names the column of the other categorical axis.
    order: Option<&crate::ir::OrderSpec>,
    field: &str,
    reverse: bool,
    // Each category's rank when `order()` names another column, read from the
    // layer's statistic over the category's unsplit rows; `None` falls back to
    // the first drawn row, for a transform with no one statistic to rank by.
    ranked: Option<&[(String, f64)]>,
    // The order the unsplit tables give this column; `None` when a transform
    // decides the order itself. Panels, frames and a layer's color split all cut
    // the tables, and none of them reorders an axis it does not name.
    natural: Option<&[String]>,
) -> Option<Vec<String>> {
    let mut labels = crate::data::categories_across(eff, field);
    if labels.is_empty() {
        return None;
    }
    // **A split does not reorder the axis it does not name.** `eff` is every panel's
    // and every frame's frames chained, so read in that order the first panel's
    // categories came first: `zone + x(exporter) + y(importer) + play(exporter)`
    // listed the importers China exports to before the rest, where the same plot
    // unsplit lists them in row order. Ruled 2026-10-13, found walking the
    // mark × channel grid; `order()` reaching an axis
    // it did not name was the same shape, fixed the same day. Declared levels
    // already decide the order and are left alone, and `order()` sorts below.
    if let Some(natural) = natural.filter(|_| eff.iter().all(|df| df.levels(field).is_none())) {
        let at = |c: &String| natural.iter().position(|n| n == c).unwrap_or(usize::MAX);
        labels.sort_by_key(at);
    }

    if let Some(s) = order {
        if s.field == field {
            // Ordering an axis **by itself** means "in this column's own order",
            // and which order that is depends on what the column carries. Plain
            // text carries nothing but its spelling, so alphabetical is the only
            // answer there is. A **factor carries declared levels**, and those are
            // the column's own order — `categories_across` has already applied
            // them, so ascending is the list we are holding and descending is that
            // list reversed.
            //
            // Sorting the labels alphabetically in both cases is what this did
            // until 2026-07-26, and it silently threw the levels away: five-year
            // age bands ordered `0 10 15 5 50 55` and a population pyramid came out
            // with its floors shuffled. Nothing failed, because a scrambled
            // categorical axis is still a well-formed axis. Note the asymmetry it
            // created, which is the Law-2 smell that names the bug: the levels were
            // honored by *every* other reader of this column (the facet strips say
            // so at `layout_panels`, and the axis itself when no `order` is present)
            // and discarded only by the one atom whose whole job is ordering.
            //
            // `order` by *another* column still overrides the levels, in the branch
            // below. That is the documented power and it is untouched: the levels
            // are what the column says about itself, and a second column outranks
            // them. Nothing outranks the column's own order but itself.
            match eff.iter().find_map(|df| df.levels(field)) {
                Some(_) if s.descending => labels.reverse(),
                Some(_) => {}
                None if s.descending => labels.sort_by(|a, b| b.cmp(a)),
                None => labels.sort(),
            }
        } else {
            // By another column: the layer's statistic over each category's
            // rows when there is one, else category → value from the first
            // layer that carries both.
            let mut sort_map: Vec<(String, f64)> = ranked.map(<[_]>::to_vec).unwrap_or_default();
            for df in eff.iter().filter(|_| ranked.is_none()) {
                let Some(keys) = df.str_col(field)        else { continue };
                let Some(vals) = df.float_col(&s.field)   else { continue };
                for (k, v) in keys.iter().zip(vals.iter()) {
                    if !sort_map.iter().any(|(e, _)| e == k) {
                        sort_map.push((k.clone(), *v));
                    }
                }
                break;
            }
            if !sort_map.is_empty() {
                // A category with no value to sort by comes last in both
                // directions (ruled 2026-12-21). It was read as 0, which put it
                // before every category with a positive value.
                let value_of = |k: &String| {
                    sort_map.iter().find(|(e, _)| e == k).map(|(_, v)| *v).filter(|v| !v.is_nan())
                };
                labels.sort_by(|a, b| match (value_of(a), value_of(b)) {
                    (Some(va), Some(vb)) if s.descending => vb.partial_cmp(&va).unwrap_or(Ordering::Equal),
                    (Some(va), Some(vb)) => va.partial_cmp(&vb).unwrap_or(Ordering::Equal),
                    (va, vb) => va.is_none().cmp(&vb.is_none()),
                });
            }
        }
    }

    // **A category no table holds stays after the sorted ones** (ruled 2026-12-12).
    // A transform made it: the closing bar `cumulative(total = TRUE)` adds after the
    // last item. `order()` sorts the items, and the total of them all is not one, so
    // a sorted waterfall still ends on its closing bar.
    if let (Some(_), Some(natural)) = (order, natural) {
        let (held, made): (Vec<String>, Vec<String>) =
            labels.into_iter().partition(|c| natural.contains(c));
        labels = held;
        labels.extend(made);
    }

    if reverse { labels.reverse(); }
    Some(labels)
}

/// The `order()` one categorical axis takes: the plot's, unless it names the
/// column of the other categorical axis. That column is the other axis's own
/// order (spec §9) and holds no number to rank this axis by, so this axis keeps
/// its own order. Every categorical axis used to take the plot's `order`, and
/// one that did not own the column ranked by it as by any other: under a tally
/// that is the row count whatever the column, so `zone * count + x(month) +
/// y(category) + order(category)` sorted the months by how many rows each had.
pub(super) fn axis_order<'s>(
    spec: &'s PlotSpec,
    ctx: &RenderContext,
    field: &str,
    other: &str,
) -> Option<&'s crate::ir::OrderSpec> {
    let category_axis = spec.layers.iter()
        .any(|l| ctx.resolve_data(&l.data).is_some_and(|df| df.str_col(other).is_some()));
    spec.order.as_ref().filter(|o| o.field == field || o.field != other || !category_axis)
}

/// What `order()` ranks each category of `field` by when it names another column:
/// the first layer's own statistic over all of a category's rows, read from its
/// table rather than from its drawn pieces (`transform::category_ranks`). Over the
/// whole table, so every panel and every frame agrees on one order. A statistic
/// turned into a share (`sum * proportion`) writes `proportion`, which the table
/// does not hold; each share is its total over one sum, so `order(proportion)`
/// ranks by the statistic over the column it reads, bound on the position that is
/// not this axis.
pub(super) fn order_ranks(
    spec: &PlotSpec,
    ctx: &RenderContext,
    field: &str,
    x_field: &str,
    order: Option<&crate::ir::OrderSpec>,
) -> Option<Vec<(String, f64)>> {
    let o = order.filter(|o| o.field != field)?;
    let of = |layer: &Layer, df: &DataFrame| {
        df.str_col(field)?;
        let measure = if field == x_field { Channel::Y } else { Channel::X };
        let by = match o.field == crate::transform::CELL_SHARE
            && crate::transform::shares_a_statistic(&layer.transforms)
        {
            true => spec.position_for(layer, &measure)?.field.as_str(),
            false => o.field.as_str(),
        };
        crate::transform::category_ranks(
            df, field, by, &layer.transforms, layer.quantile.as_ref())
    };
    let mut ranks = spec.layers.iter()
        .find_map(|layer| of(layer, ctx.resolve_data(&layer.data)?))?;
    // A joined mark also shows a category whose every row was dropped for a missing
    // measure, as a break (`with_breaks`). Its rows still hold the column `order()`
    // names, so it is ranked by them rather than left without a place.
    for layer in &spec.layers {
        let back = ctx.resolve_data(&layer.data)
            .and_then(|df| super::with_breaks(df, spec, layer))
            .and_then(|df| of(layer, &df));
        for (k, v) in back.into_iter().flatten() {
            if !ranks.iter().any(|(e, _)| *e == k) { ranks.push((k, v)); }
        }
    }
    Some(ranks)
}

/// The order each category column has in the unsplit tables (`detect_categories`).
/// A clustered layer derives its own order, which no table holds, so it gets none.
///
/// **Every axis, not only a split one** (2026-11-07). It was passed only when the
/// plot had several panels or frames, but a layer split by `color` is cut too: a
/// pair transform (`interval * bounds`, `ribbon * bounds`, `interval * range`)
/// runs group by group and chains the groups, so `d b c a` under a two-color split
/// came out `d c b a`, while `point + color()` kept the table's order. Found
/// drawing a candlestick over dates written as text: the ten rising sessions stood
/// before the four falling ones.
///
/// **The tables as they arrived**, with the rows a missing value dropped
/// (2026-12-21). A joined mark shows a category that has only such rows, as a
/// break, and no table held it after the drop, so it stood at the end of the axis
/// and the stroke crossed the place it left.
pub(super) fn natural_order(spec: &PlotSpec, ctx: &RenderContext, field: &str) -> Option<Vec<String>> {
    if spec.layers.iter().any(|l| l.transforms.contains(&Transform::Cluster)) {
        return None;
    }
    let tables: Vec<&DataFrame> = spec.layers.iter()
        .filter_map(|l| ctx.resolve_data(&l.data))
        .filter(|df| df.str_col(field).is_some())
        .map(DataFrame::as_sent)
        .collect();
    (!tables.is_empty()).then(|| crate::data::categories_across(&tables, field))
}

/// **The order a running total walks a sorted categorical axis in** (ruled
/// 2026-12-12, reversing the refusal of 2026-10-11): the order the axis shows,
/// read from the tables before any transform runs. `cumulative` adds the
/// categories up in their declared order, so the renderer declares this one on
/// the layer's rows first, and each total is drawn at the category it was added
/// at. `None` when `order()` does not sort this axis.
pub(super) fn total_order(
    spec: &PlotSpec,
    ctx: &RenderContext,
    field: &str,
    other: &str,
    x_field: &str,
) -> Option<Vec<String>> {
    let order = axis_order(spec, ctx, field, other)?;
    let tables: Vec<&DataFrame> = spec.layers.iter()
        .filter_map(|l| ctx.resolve_data(&l.data))
        .filter(|df| df.str_col(field).is_some())
        .collect();
    if tables.is_empty() {
        return None;
    }
    let ranked = order_ranks(spec, ctx, field, x_field, Some(order));
    let natural = natural_order(spec, ctx, field);
    detect_categories(&tables, Some(order), field, false, ranked.as_deref(), natural.as_deref())
}

/// **An axis a running total was sorted along shows the order it was added up in**
/// (ruled 2026-12-12). `total_order` read that order from the tables, and the
/// renderer declared it on the layer's rows. The axis then reads those rows, where
/// the declared order looks like the column's own: `order(continent, desc = TRUE)`
/// reversed it a second time, so the axis ran A to Z while the totals were added
/// from Z. So the axis keeps its categories and takes their order from `total`. A
/// category the transform made (the closing bar) stays after the rest, and the
/// `y` axis is reversed again as `detect_categories` reverses it.
pub(super) fn follow_total(
    categories: Option<Vec<String>>,
    total: Option<&Vec<String>>,
    reverse: bool,
) -> Option<Vec<String>> {
    let (Some(mut labels), Some(total)) = (categories.clone(), total) else { return categories };
    if reverse { labels.reverse(); }
    labels.sort_by_key(|c| total.iter().position(|t| t == c).unwrap_or(usize::MAX));
    if reverse { labels.reverse(); }
    Some(labels)
}

/// Build the ticks and scale for one axis.
///
/// `bar_position` — the axis the bars sit on, when their positions are numeric:
/// ticks land on the bars rather than at round numbers.
/// `bar_extent` — the axis the bars measure along: the range is stretched to
/// include zero, because a bar is read from the baseline.
///
/// `eff` is every panel's effective frames together: a facet shares one scale
/// across its panels, so the axis is built from all of them at once.
/// `bar_frames` is the subset the bar layers drew — the frames bar-aligned
/// ticks read their positions from.
#[allow(clippy::too_many_arguments)]
/// A fitted range widened by half a slot at each end — the *support* of the
/// slots rather than the span between their centers.
///
/// The slot width is read the same way [`super::marks::bar_thickness_svg`] reads
/// it, as the smallest gap between distinct positions, and from the same frames
/// the bars are drawn from; the two have to agree or the wedges will not tile
/// whatever the range says. Returns the range untouched when there is no second
/// position to measure a gap against.
/// Fit an axis to a **tiling's outer edges**, when the plot has one.
///
/// `build_axis` reads the position columns, and a 2-D `bin` fills those with cell
/// *centers* — so the outer half of every edge cell hangs past the fitted range
/// and is clipped away by the panel, visibly, as a border of short cells. The
/// tiling's own edge columns are the honest range: they are where the data
/// actually stops.
///
/// Flush by construction, and that is the point rather than an omission. A
/// breathing margin would leave a band of panel no cell covers, which on a
/// heatmap does not read as margin — it reads as a region that was measured and
/// found empty.
///
/// A plot with no binned zone passes its range and ticks through untouched.
/// `center`/`half` is how a **hexagonal** mesh describes the same extent — one
/// center column and one half-extent — since a hexagon has no edges to name. The
/// two forms are asked in that order and the first that answers wins, which is
/// the mark's own rule ("ask the tiling what its cells look like") applied to the
/// axis.
///
/// **A stated end is not fitted away** (spec §10, §12). The mesh's edges are a
/// *derivation* — where the data stopped — and `stated` is the caller's own
/// domain, so each end that was stated survives this pass and each end that was
/// not is taken from the cells. Overriding both was a live silent drop:
/// `y(depth, limits = c(0, 4))` on a sunburst reached the ticks and nothing else,
/// so the innermost ring still ran to the center and the hole the book promised
/// was never drawn — while the tick labels moved, which is what made it look as
/// though the domain had landed. Which end came from where is why the fix is
/// per-end rather than a flag: `c(0, NA)` opens the hole and still lets the rim
/// grow to the tree.
pub(super) fn fit_to_cells(
    frames: &[&DataFrame], lo_field: &str, hi_field: &str,
    center: &str, half: &str,
    t: TickSpec, range: (f64, f64),
    stated: (Option<f64>, Option<f64>),
    // Whether to choose the ticks again over the cells themselves, and with what
    // count ([`Retick`]).
    retick: Retick,
) -> (TickSpec, (f64, f64)) {
    let fresh = |n: usize, lo: f64, hi: f64| nice_ticks_within(lo, hi, n, Some((lo, hi)));
    let reduce = |field: &str, pick: fn(f64, f64) -> f64, seed: f64| -> Option<f64> {
        let v = frames.iter()
            .filter_map(|d| d.float_col(field))
            .flat_map(|c| c.iter().copied())
            .filter(|v| v.is_finite())
            .fold(seed, pick);
        v.is_finite().then_some(v)
    };
    // A hexagon's outermost point on each axis is its center plus its own half-
    // extent, so the mesh's bounds are the extreme centers pushed out by one.
    // Read as a pair rather than per row because every cell in a mesh is the same
    // size — that is what makes it a mesh.
    let span = match (reduce(center, f64::min, f64::INFINITY),
                      reduce(center, f64::max, f64::NEG_INFINITY),
                      reduce(half, f64::max, f64::NEG_INFINITY)) {
        (Some(lo), Some(hi), Some(h)) => Some((lo - h, hi + h)),
        _ => match (reduce(lo_field, f64::min, f64::INFINITY),
                    reduce(hi_field, f64::max, f64::NEG_INFINITY)) {
            (Some(lo), Some(hi)) => Some((lo, hi)),
            _ => None,
        },
    };
    match span {
        Some((lo, hi)) => {
            let (lo, hi) = (stated.0.unwrap_or(lo), stated.1.unwrap_or(hi));
            match (hi > lo, stated.0.is_some() || stated.1.is_some()) {
                // `clip_ticks`'s give-up guard is for a range gog *derived* on the
                // caller's behalf; a range the caller had a hand in is `adopt_range`'s,
                // which is the same distinction those two functions already draw.
                (true, true) => match retick {
                    Retick::Always(n) => adopt_range(fresh(n, lo, hi), lo, hi),
                    _ => adopt_range(t, lo, hi),
                },
                // `t` was chosen over the cell *centers*, and those can miss the
                // cells: every center of a one-level crossed partition sits at 0.5,
                // so the ticks were the degenerate triple −0.5, 0.5 and 1.5, one of
                // them fell inside `0 .. 1`, and `clip_ticks` gave the fit up. The
                // spine plot drew its bands across the middle half of the panel,
                // under an axis reading `-0`, `0` and `2`. The cells are where the
                // data is, so the ticks are chosen again over them.
                (true, false) => match retick {
                    Retick::Stated => (t, (lo, hi)),
                    Retick::Always(n) => clip_ticks(fresh(n, lo, hi), lo, hi),
                    Retick::WhenMissed(n) if ticks_inside(&t, lo, hi).1 < 2 =>
                        clip_ticks(fresh(n, lo, hi), lo, hi),
                    _ => clip_ticks(t, lo, hi),
                },
                _ => (t, range),
            }
        }
        None => (t, range),
    }
}

/// When [`fit_to_cells`] may choose an axis's ticks again, over the cells.
///
/// **A partition's axes always are** (spec §15, ruled 2026-09-24). Its cells are
/// laid end to end from 0, so its measure axis runs from 0 to the total and its
/// share axis from 0 to 1, and those ends are what the axis means; ticked over
/// the cells' centers instead, a mosaic's shares read 0.2 to 0.8 and a donut's
/// amounts started at 1000, wherever the centers fell, where every other measure
/// axis labels its zero. A sunburst's angle then ticks 0 and its total on one
/// spoke, and `polar_angles` keeps the first. Every other mesh keeps the ticks it
/// chose over its centers unless they miss the cells, which is the spine plot's
/// rescue and moves nothing that drew.
#[derive(Clone, Copy)]
pub(super) enum Retick {
    /// A log, calendar or categorical axis keeps the ticks it chose.
    Never,
    /// Choose again only when fewer than two of the ticks land on the cells.
    WhenMissed(usize),
    /// Choose again over the cells, always: a partition's axes.
    Always(usize),
    /// The caller stated the ticks, so the range is the cells' whatever ticks fall on
    /// it, and `restate` places the list there (2026-12-22). Judged as chosen ticks
    /// are, a list with fewer than two on the cells' centers gave the fit up and took
    /// the ticks' own span: `zone * bin(5) + x(wt, ticks = c(1.6, 3, 5.4))` fitted an
    /// axis "from about 3 to 3" and refused two ticks the tiles reach.
    Stated,
}

/// A stated domain (spec §10) in the **axis's own units**.
///
/// `limits` arrives in the data's units, like the ticks, so a log axis converts —
/// its columns already hold log positions. Shared by the two readers of a stated
/// domain rather than written twice: `build_axis`, which adopts it, and
/// `fit_to_cells`, which must not fit it away. Two copies is how the second one
/// came to disagree with the first.
pub(super) fn stated_domain(
    limits: (Option<f64>, Option<f64>), is_log: bool, base: scale::Warp,
) -> (Option<f64>, Option<f64>) {
    let to_axis = |v: f64| if is_log { base.to(v) } else { v };
    (
        limits.0.map(to_axis).filter(|v| v.is_finite()),
        limits.1.map(to_axis).filter(|v| v.is_finite()),
    )
}

/// The slots' own support: from half a slot below the first center to half a slot
/// above the last, where the slot is the smallest gap between centers. `None`
/// when fewer than two centers leave no gap to read a slot from.
pub(super) fn slot_support(bar_frames: &[&DataFrame], field: &str) -> Option<(f64, f64)> {
    let mut vals: Vec<f64> = bar_frames
        .iter()
        .filter_map(|d| d.float_col(field))
        .flat_map(|c| c.iter().copied())
        .filter(|v| v.is_finite())
        .collect();
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let slot = vals.windows(2).map(|w| w[1] - w[0]).filter(|&d| d > 1e-12)
        .fold(f64::INFINITY, f64::min);
    (vals.len() >= 2 && slot.is_finite())
        .then(|| (vals[0] - slot / 2.0, vals[vals.len() - 1] + slot / 2.0))
}

pub(super) fn widen_to_slot_support(bar_frames: &[&DataFrame], field: &str, xs: (f64, f64)) -> (f64, f64) {
    let mut vals: Vec<f64> = bar_frames
        .iter()
        .filter_map(|d| d.float_col(field))
        .flat_map(|c| c.iter().copied())
        .filter(|v| v.is_finite())
        .collect();
    if vals.len() < 2 {
        return xs;
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let slot = vals
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&d| d > 1e-12)
        .fold(f64::INFINITY, f64::min);
    if !slot.is_finite() {
        return xs;
    }
    (xs.0 - slot / 2.0, xs.1 + slot / 2.0)
}

/// What a set of panels implies about the axes — the whole answer, so that the
/// shared fit and a freed one differ only in *which panels were asked*.
///
/// Built by the `fit_axes` closure in `render`. A default plot builds one of
/// these over every panel at once; a binding that says `free = TRUE` builds
/// another per panel and takes that axis's fields from it (spec §11).
#[derive(Clone)]
pub(super) struct PanelAxes {
    pub(super) x_ticks: TickSpec,
    pub(super) xs: (f64, f64),
    pub(super) y_ticks: TickSpec,
    pub(super) ys: (f64, f64),
    pub(super) z_ticks: TickSpec,
    pub(super) zs: (f64, f64),
    pub(super) cat_x: Option<Vec<String>>,
    pub(super) cat_y: Option<Vec<String>>,
    /// Where a polar plot's spokes start, as a fraction of the radial range —
    /// read off the cells' inner edge, so it follows whichever fit produced `ys`.
    pub(super) inner_edge: f64,
    /// What `x`'s and `y`'s ticks were chosen over, which a page reads back to
    /// choose a shared axis's ticks (`build_axis`'s third value).
    pub(super) x_extent: (f64, f64),
    pub(super) y_extent: (f64, f64),
    /// Whether a stated `decimals` would leave `x` or `y` fewer than two ticks
    /// (`ticks::relabel`), which the drawing refuses.
    pub(super) too_few: (bool, bool),
}

impl PanelAxes {
    /// One position's ticks, for the questions asked of all three alike.
    pub(super) fn ticks(&self, channel: &Channel) -> &TickSpec {
        match channel {
            Channel::X => &self.x_ticks,
            Channel::Y => &self.y_ticks,
            _ => &self.z_ticks,
        }
    }
}

pub(super) fn build_axis(
    eff: &[&DataFrame],
    bar_frames: &[&DataFrame],
    // The `(frame, column)` pairs that place marks on this axis *without* going
    // through `field` — a bounded `zone`'s sides, and nothing else today. See
    // where they are gathered for why this mark is the exception.
    sides: &[(&DataFrame, &str)],
    field: &str,
    cats: Option<&[String]>,
    bar_position: bool,
    // Whether the bars stand at values from the table, so each may be given a tick
    // of its own. A fit or a density puts its bars at places it computed, evenly
    // spaced and not round, and those take the ordinary axis: `bar * smooth(places
    // = 20)` labeled every bar `0K`, `3K`, `5K` from places like 277 and 2,857.
    bar_at_values: bool,
    bar_extent: bool,
    // Suppress the free-end breathing margin: the axis an `area` fills along
    // sits flush to its data rather than leaving an empty band each side.
    flush: bool,
    tick_count: Option<usize>,
    // The ticks the binding states (`x(year, ticks = c(1952, 1972))`), sorted,
    // in the data's own units (`scale::ticks_of`). They replace the *choice* of
    // ticks and nothing else: the range is fitted exactly as without them, since
    // a tick never moves the axis, and one outside it is refused where the axis
    // is drawn (ruled 2026-12-03).
    stated_ticks: Option<&[f64]>,
    // A log or a power axis (`scale::Warp`): `is_log` says whether the column
    // holds positions rather than values, `base` how they were bent.
    is_log: bool,
    base: scale::Warp,
    time: Option<crate::time::TimeUnit>,
    // The domain the binding states, in the data's own units (spec §10). Each
    // end is independent: `c(0, NA)` pins the baseline and leaves the top to the
    // data.
    limits: (Option<f64>, Option<f64>),
    // How far, **in slots**, the marks on a *categorical* axis reach below the
    // first category and above the last (`legality::slot_reach`). `(0.0, 0.0)` for
    // every axis nothing overhangs, which is every axis but a violin's.
    slot_reach: (f64, f64),
    // The span a **page** chose this axis's ticks over, when it shares the axis
    // with another plot (`render::page`): the union of what each plot's ticks were
    // chosen over alone. `None` for every plot drawn by itself, which then chooses
    // over its own data. See the third value returned.
    tick_extent: Option<(f64, f64)>,
    // Where each end has to reach for the labels' letters to fit the panel
    // (`room_for_labels`), from a first drawing; `(None, None)` on the first. A
    // stated end and a bar's baseline keep their place, so it widens only an end
    // the data chose.
    label_room: (Option<f64>, Option<f64>),
) -> (TickSpec, (f64, f64), (f64, f64)) {
    if let Some(cats) = cats {
        let vals: Vec<f64> = (0..cats.len()).map(|i| i as f64).collect();
        // Half a slot each side is exactly right for everything that *stands in* its
        // slot — a bar, a box, a whisker. A violin does not have to: `density(reach =
        // )` is measured in slots and a ridgeline's whole point is reaching past its
        // own, so the axis is told how far and grows to hold it. Without this the top
        // ridge was clipped by the frame — the mark drawing outside the panel, which
        // is the same defect as an area whose baseline fell off the scale, and just
        // as invisible to every check because the plot still rendered.
        //
        // Only the end the shapes actually reach toward grows: an `area` or a stroke
        // reaches one way, so the other keeps its half slot rather than opening a
        // matching band of nothing.
        let (lo, hi) = slot_reach;
        let range =
            ((-0.5f64).min(-lo), (cats.len() as f64 - 0.5).max(cats.len() as f64 - 1.0 + hi));
        return (ticks_with_labels(vals, cats.to_vec()), range, range);
    }

    // The axis spans everything placed on it: the values of its own column, and
    // the columns a bounded `zone` draws its sides from. Unioned rather than used
    // as a fallback, because the two coexist — a zone highlighting part of a line
    // chart must not shrink the axis to itself, and one reaching past the line's
    // last point must widen it.
    let (mut mn, mut mx) = std::iter::once(channel_range_eff(eff, field))
        .chain(sides.iter().map(|(d, c)| channel_range_eff(&[d], c)))
        .flatten()
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        .unwrap_or((0.0, 1.0));

    // A stated end replaces the data's, before anything downstream reads the
    // range — the ticks, the baseline stretch, the bar slots and the polar wrap
    // all have to agree about where the axis ends, and they do that by there
    // being one range rather than by each being told.
    //
    // In log space the column already holds log positions, so a stated end —
    // which arrives in the data's own units, like the ticks — is converted here.
    let stated = stated_domain(limits, is_log, base);
    if let Some(l) = stated.0 { mn = l }
    if let Some(h) = stated.1 { mx = h }

    // Every branch below picks its ticks against the range above, and then the
    // one closing step puts the stated ends back — because each branch widens
    // the range its own way (a calendar to its boundaries, a log axis to whole
    // powers, a fitted axis by 5%) and a stated end must survive all three
    // identically. Doing it once here is also what gives `limits` the **flush**
    // rule for free: replacing a breathed end with the exact stated value *is*
    // suppressing `AXIS_EXPAND` on that end, and only on that end, so
    // `c(0, NA)` pins the baseline while the top still breathes (spec §10).
    let close = |(t, range): (TickSpec, (f64, f64))| -> (TickSpec, (f64, f64)) {
        if stated.0.is_none() && stated.1.is_none() {
            return (t, range);
        }
        adopt_range(t, stated.0.unwrap_or(range.0), stated.1.unwrap_or(range.1))
    };
    // `clip_ticks` widens a range that would leave fewer than two of *its* ticks;
    // a stated list is the caller's, so the range keeps its fit and any stated
    // tick outside it is left for the drawing to refuse by name.
    let fit = |t: TickSpec, lo: f64, hi: f64| -> (TickSpec, (f64, f64)) {
        match stated_ticks {
            Some(_) => adopt_range(t, lo, hi),
            None => clip_ticks(t, lo, hi),
        }
    };

    // **What the ticks are chosen over, which on a page is not the range.** A page
    // shares an axis by stating the union of its plots' *fitted* ranges as their
    // domain, margins included, and a tick step chosen over that is chosen over a
    // wider span than any of the plots has: gdp alone spans 49K, which rounds to
    // 50K and gives a step of 5K at `tick_count = 12`; the shared range spans 54K,
    // which rounds to 100K and doubles the step to 10K. So every composed page drew
    // coarser ticks than its plots drew alone, and a chapter putting 3 ticks beside
    // 12 drew 2 beside 6. The page therefore also hands down the span the plots'
    // ticks were chosen over alone, and the ticks are chosen over that while the
    // range stays the shared one. A plot by itself has no such span and chooses
    // over its own data, exactly as it always did.
    let over = |mn: f64, mx: f64| tick_extent.unwrap_or((mn, mx));

    // **Room for the labels' letters**, on an end the data chose. A stated end is
    // the author's and a baseline is where a bar stands, so neither moves (`close`
    // would put a stated end back in any case). Joined before the ticks are
    // clipped, so a round number the wider range now holds is ticked.
    let room = |(lo, hi): (f64, f64), pinned: (bool, bool)| -> (f64, f64) {
        let lo = match label_room.0 {
            Some(v) if stated.0.is_none() && !pinned.0 => lo.min(v),
            _ => lo,
        };
        let hi = match label_room.1 {
            Some(v) if stated.1.is_none() && !pinned.1 => hi.max(v),
            _ => hi,
        };
        (lo, hi)
    };

    // A temporal axis ticks at calendar boundaries, whatever else is going on.
    // Deliberately ahead of the bar paths: bars at dates get calendar
    // gridlines, not a tick per bar — daily bars would label every one — and
    // `bar_extent`'s stretch-to-zero would put the baseline at 1970.
    //
    // **The ticks come from the calendar; the range comes from the data.** That
    // is the section's own rule (§10) and the calendar is not exempt from it —
    // it used to be, taking `(first tick, last tick)` as the range, which is
    // precisely the bracket-outward failure the rule exists to undo. Six weeks
    // of daily orders ticked on Mondays drew a 49-day axis for 41 days of data,
    // four dead days at each end, because the first Monday at or before Mar 1 is
    // Feb 26 and the first at or after Apr 11 is Apr 15. An axis is allowed to
    // end between ticks; that is the whole point of fitting.
    if let Some(unit) = time {
        // A bar owns a slot, so the range has to hold the half-slot beyond the
        // first and last one or the end bars are sliced by the frame. Everything
        // else fits with the ordinary free-end breathing, and an `area` fills
        // flush — the same three answers the linear path gives, reached here
        // rather than skipped.
        let (lo, hi) = room(if bar_position {
            widen_to_slot_support(bar_frames, field, (mn, mx))
        } else {
            fitted_range(mn, mx, false, flush)
        }, (false, false));
        // A stated count picks among the calendar's strides, counted over what
        // the axis shows; the default keeps its own rule, so no plot that did not
        // ask moves.
        let (tlo, thi) = over(mn, mx);
        let t = match (stated_ticks, tick_count) {
            (Some(at), _) => stated_ticks_at(at, None, true),
            (None, Some(n)) => time_ticks_counted(
                tlo, thi, unit, n, (stated.0.unwrap_or(lo), stated.1.unwrap_or(hi))),
            (None, None) => time_ticks(tlo, thi, unit),
        };
        let (t, range) = close(fit(t, lo, hi));
        return (t, range, (tlo, thi));
    }

    // The column already holds log positions, so the range is in decades and the
    // ticks have to be chosen there too. `bar_extent` is deliberately not
    // honored: stretching to include zero is meaningless when zero is
    // infinitely far down the axis — the bars measure from its foot instead.
    //
    // **The ticks come from the powers; the range comes from the data** — §10's
    // rule, and the log axis was the last branch still exempt from it. It took
    // `(first tick, last tick)` as its range, which is the bracket-outward failure
    // the calendar branch above was fixed for, arriving through the one door left
    // open. On a histogram it did not merely waste space, it **clipped data**: a
    // bar's range is read off its *centers*, and a slot reaches half a bin past the
    // last of them, so `bar * bin(20) + x(gdp, scale = "log")` over gapminder ended
    // its axis at 10^5 while the last bar reached 10^5.055 — 41% of that bar sliced
    // off by the frame — and opened 2.9 empty bar-widths at the other end, where
    // the first center sat well above 10^2. Both are the one mistake, and the
    // asymmetry is why it read as two: bracketing outward is invisible below the
    // data and fatal above it.
    if let (true, Some(base)) = (is_log, base.log_base()) {
        // A bar owns a slot, so the range has to hold the half-slot beyond the
        // first and last one or the end bars are sliced by the frame. Everything
        // else fits with the ordinary free-end breathing, and an `area` fills
        // flush — the same three answers the linear and calendar paths give,
        // reached here rather than skipped.
        let (lo, hi) = room(if bar_position {
            widen_to_slot_support(bar_frames, field, (mn, mx))
        } else {
            fitted_range(mn, mx, false, flush)
        }, (false, false));
        // A stated count picks among the powers and the 1-2-5 fill, counted over
        // what the axis shows; the default keeps its own rule.
        let (tlo, thi) = over(mn, mx);
        let t = match (stated_ticks, tick_count) {
            (Some(at), _) => stated_ticks_at(at, Some(scale::Warp::Log(base)), false),
            (None, Some(n)) => log_ticks_counted(
                tlo, thi, base, n, (stated.0.unwrap_or(lo), stated.1.unwrap_or(hi))),
            (None, None) => log_ticks(tlo, thi, base),
        };
        let (t, range) = close(fit(t, lo, hi));
        return (t, range, (tlo, thi));
    }

    // A stated end is a real coordinate, so the stretch-to-baseline does not
    // reach it: `y(v, limits = c(10, 50))` on bars means the axis starts at 10,
    // and pulling it back to 0 would draw the baseline where the caller said it
    // is not. The *unstated* end still stretches, which is what keeps
    // `c(NA, 50)` a bar chart rather than a floating one.
    if bar_extent {
        if stated.0.is_none() { mn = mn.min(0.0) }
        if stated.1.is_none() { mx = mx.max(0.0) }
    }

    if bar_position {
        // What the axis will show, which is where the ceiling on the count is
        // counted: the fit `bar_x_ticks_eff` makes, with a stated end put back.
        let (lo, hi) = fitted_range(mn, mx, false, false);
        let shown = (stated.0.unwrap_or(lo), stated.1.unwrap_or(hi));
        let chosen_over = over(mn, mx);
        let (t, range) = bar_x_ticks_eff(
            bar_frames, field, mn, mx, chosen_over, tick_count, shown, bar_at_values);
        // Bars standing at values take a tick under each bar; a stated list takes
        // their place, over the same range.
        let (t, range) = match stated_ticks {
            Some(at) => adopt_range(stated_ticks_at(at, None, false), range.0, range.1),
            None => (t, range),
        };
        let (t, range) = close((t, range));
        return (t, range, chosen_over);
    }
    // Nice numbers for the *ticks*; the data for the *range*. `nice_ticks`
    // brackets the data outward with round numbers — that is the right set of
    // tick values, but the wrong scale bounds (§6.2.2). `fit_axis` keeps the
    // values and pins the range to the data instead.
    //
    // **A stated count is refined until the fit survives it; a derived one is
    // not.** `nice_ticks` picks a *step* from the target and cannot know how many
    // of the round numbers it lands on will fall inside the fitted range — and
    // when fewer than two do, `clip_ticks` gives the fit up and widens the axis to
    // the bracketing numbers instead. That trade was made when this parameter was
    // reachable from no binding, so only odd data could reach it. A caller asking
    // for two ticks reaches it on purpose: `x(year, tick_count = 2)` over
    // 1952–2007 takes a step of 100, lands on 1900/2000/2100, keeps one, and drew
    // a **1900–2100 axis for 55 years of data** — the bracket-outward failure §10
    // exists to undo, arriving through the new door.
    //
    // So a stated count asks for a finer step until at least two of its ticks land
    // inside the data's own range. It is the distinction `adopt_range` already
    // draws one line over: the guard exists because a *derivation* was the lesser
    // thing to give up, and a count the caller wrote is not a derivation.
    //
    // **A derived count is refined too, but only where it leaves two ticks.** The
    // step comes from the range rounded *up* first (Heckbert's loose labeling),
    // which assumes the axis runs out to the bracketing ticks; this axis is fitted
    // to the data instead, so a range just above a round number keeps only the
    // two ticks inside it. Orders from 13 to 34 round to a range of 50, a step of
    // 10, and an axis ticked only at 20 and 30, which shows a place and a
    // direction and nothing to read a value between. A finer step is taken only
    // while fewer than three ticks land inside what the axis shows, and only when
    // one reaches three, so every axis with three ticks or more is left exactly
    // as it was (ruled 2026-09-28: the narrow change, which moves only the
    // two-tick axes).
    let default_target = 5;
    // The ceiling on the count (`ticks::MAX_TICKS`) is counted over what the axis
    // will show: this fit, with a stated end put back by `close`.
    let (lo, hi) = room(fitted_range(mn, mx, bar_extent, flush),
                        (bar_extent && mn == 0.0, bar_extent && mx == 0.0));
    let (show_lo, show_hi) = (stated.0.unwrap_or(lo), stated.1.unwrap_or(hi));
    let shown = Some((show_lo, show_hi));
    let (tlo, thi) = over(mn, mx);
    // **A power axis ticks at round numbers in the data's units** (ruled
    // 2026-12-02). Its column holds positions, the values raised to the exponent,
    // so round numbers chosen there would label the axis 10, 20, 30 for a square
    // root whose data runs to 900. The ticks are chosen over the same span taken
    // back to the data's units, and each is placed at its power: 0, 200, 400, 600,
    // 800 on a square-root axis, closer together as they rise, which is the picture
    // the scale was asked for. The step stays in the data's units, where the labels
    // are written. A log axis took its own branch above; every other axis passes
    // through unchanged.
    let power = match (is_log, base) {
        (true, scale::Warp::Power(p)) => Some(scale::Warp::Power(p)),
        _ => None,
    };
    let pick = |tlo: f64, thi: f64, target: usize, shown: Option<(f64, f64)>| -> TickSpec {
        let Some(w) = power else { return nice_ticks_within(tlo, thi, target, shown) };
        let back = |v: f64| w.from(v.max(0.0));
        let mut t = nice_ticks_within(back(tlo), back(thi), target,
                                      shown.map(|(a, b)| (back(a), back(b))));
        let placed: Vec<(f64, String)> = t.values.iter().zip(&t.labels)
            .filter(|(v, _)| **v >= 0.0)
            .map(|(v, l)| (w.to(*v), l.clone()))
            .collect();
        t.values = placed.iter().map(|p| p.0).collect();
        t.labels = placed.into_iter().map(|p| p.1).collect();
        t
    };
    if let Some(at) = stated_ticks {
        let t = stated_ticks_at(at, power, false);
        let (t, range) = close(fit(t, lo, hi));
        return (t, range, (tlo, thi));
    }
    let mut t = pick(tlo, thi, tick_count.unwrap_or(default_target), shown);
    if tick_count.is_some() {
        let mut target = tick_count.unwrap_or(default_target);
        // Bounded: each step is at least a factor 2 finer, so a handful of tries
        // covers any range a nice number can straddle.
        for _ in 0..8 {
            if ticks_inside(&t, lo, hi).1 >= 2 { break }
            target += 1;
            t = pick(tlo, thi, target, shown);
        }
    } else if ticks_inside(&t, show_lo, show_hi).1 < 3 {
        // Raising the target by one does not always change the step, so the
        // bound is two turns of the 1-2-5 ladder rather than one.
        let mut target = default_target;
        for _ in 0..16 {
            target += 1;
            let finer = pick(tlo, thi, target, shown);
            if ticks_inside(&finer, show_lo, show_hi).1 >= 3 {
                t = finer;
                break;
            }
        }
    }
    // `fit_axis`'s two steps, with the labels' room between them.
    let (t, range) = close(clip_ticks(t, lo, hi));
    (t, range, (tlo, thi))
}

/// Where each end of an axis has to reach for every label's letters to fit the
/// panel, or `None` for an end that is already far enough or may not move.
///
/// `ink` is one entry per label: the value it names on this axis, its letters'
/// reach past that value toward the low end and toward the high end in pixels,
/// and the panel's length along the axis in pixels. A reach in pixels is a reach
/// in the scale's units only for a given range, and widening the range shrinks
/// every pixel's worth of data, so the ends are found by repeating the fit until
/// it holds. It settles quickly, since no label is given more than
/// [`LABEL_ROOM_MAX`] of the panel.
///
/// **A label wider than that keeps today's cut** rather than squeezing the data
/// into a corner of the panel for one word: a smaller `style(size = )`, a shorter
/// label, or `limits` gives it room.
pub(crate) fn room_for_labels(
    range: (f64, f64),
    ink: &[(f64, f64, f64, f64)],
    free: (bool, bool),
) -> (Option<f64>, Option<f64>) {
    let (mut lo, mut hi) = range;
    if !(hi > lo) || !(free.0 || free.1) {
        return (None, None);
    }
    let tol = (hi - lo) * 1e-9;
    for _ in 0..64 {
        let mut need = (lo, hi);
        for &(v, low, high, len) in ink {
            if !v.is_finite() || !(len > 0.0) {
                continue;
            }
            let per = (hi - lo) / len;
            if free.0 && low / len <= LABEL_ROOM_MAX {
                need.0 = need.0.min(v - low * per);
            }
            if free.1 && high / len <= LABEL_ROOM_MAX {
                need.1 = need.1.max(v + high * per);
            }
        }
        if need.0 >= lo - tol && need.1 <= hi + tol {
            break;
        }
        (lo, hi) = need;
    }
    (
        (lo < range.0 - tol).then_some(lo),
        (hi > range.1 + tol).then_some(hi),
    )
}

/// [`room_for_labels`] for a panel whose shape follows its axes, one unit as long
/// on both: a `map()`, and `theme(ratio = "units")` (ruled 2026-12-22).
///
/// Such a panel is as large as its cell allows in one direction and shorter than
/// it in the other, so the two axes cannot be widened one at a time. Room given
/// to a name on the right makes the panel wider where its cell has width to
/// spare, and costs the data nothing. Where the cell has none, the whole drawing
/// shrinks, `y` with `x`, and a name at the top then reaches past in turn. So the
/// ends and the size of a pixel are found together, over the cell.
///
/// `ink` holds the labels along `x` and along `y`, as [`room_for_labels`] takes
/// them, `cell` is the width and height the panel may use, and `unit` how long one
/// unit of each axis is in the measure they share (1 and 1, but for two log axes
/// of different bases).
///
/// A label may take [`LABEL_ROOM_MAX`] of the cell, and as large a share of the
/// length the panel leaves empty in it, which costs the data nothing. The empty
/// length is less than the cell's, so two labels at opposite ends ask for less
/// than all of it, and the data keeps half of what it had, as on a flat plot.
pub(super) fn room_for_labels_to_scale(
    ranges: [(f64, f64); 2],
    ink: [&[(f64, f64, f64, f64)]; 2],
    free: [(bool, bool); 2],
    cell: (f64, f64),
    unit: [f64; 2],
) -> [(Option<f64>, Option<f64>); 2] {
    let len = [cell.0, cell.1];
    let spans = |r: &[(f64, f64); 2]| [0, 1].map(|a| (r[a].1 - r[a].0) * unit[a]);
    if spans(&ranges).iter().chain(&len).any(|v| !(*v > 0.0)) {
        return [(None, None); 2];
    }
    let tol = [0, 1].map(|a| (ranges[a].1 - ranges[a].0) * 1e-9);
    let first = spans(&ranges);
    let pixel = (first[0] / len[0]).max(first[1] / len[1]);
    let most = [0, 1].map(|a| LABEL_ROOM_MAX * (len[a] + (len[a] - first[a] / pixel)));
    let mut ends = ranges;
    for _ in 0..64 {
        let span = spans(&ends);
        let pixel = (span[0] / len[0]).max(span[1] / len[1]);
        let mut need = ends;
        for a in [0, 1] {
            let per = pixel / unit[a];
            for &(v, low, high, _) in ink[a] {
                if !v.is_finite() {
                    continue;
                }
                if free[a].0 && low <= most[a] {
                    need[a].0 = need[a].0.min(v - low * per);
                }
                if free[a].1 && high <= most[a] {
                    need[a].1 = need[a].1.max(v + high * per);
                }
            }
        }
        if [0, 1].iter().all(|&a| need[a].0 >= ends[a].0 - tol[a] && need[a].1 <= ends[a].1 + tol[a]) {
            break;
        }
        ends = need;
    }
    [0, 1].map(|a| (
        (ends[a].0 < ranges[a].0 - tol[a]).then_some(ends[a].0),
        (ends[a].1 > ranges[a].1 + tol[a]).then_some(ends[a].1),
    ))
}

/// The most of a panel's length one label's letters may take past its point and
/// still be given room ([`room_for_labels`]).
pub(super) const LABEL_ROOM_MAX: f64 = 0.25;

/// The display range for a linear axis: fit the data closely, with a small
/// breathing margin on each *free* end and none on a baseline end.
///
/// `mn`/`mx` arrive with the baseline (0) already folded in when `baseline` is
/// set, so an end sitting exactly at 0 is the baseline and is pinned; every
/// other end breathes by `AXIS_EXPAND`.
pub(super) fn fitted_range(mn: f64, mx: f64, baseline: bool, flush: bool) -> (f64, f64) {
    let span = mx - mn;
    if !(span > 0.0) {
        // A single distinct value: give it a unit of room either side so the
        // degenerate tick triple (v-1, v, v+1) has somewhere to land.
        return (mn - 1.0, mx + 1.0);
    }
    // A flush axis fits its data exactly; otherwise a free end breathes.
    let margin = if flush { 0.0 } else { span * AXIS_EXPAND };
    let mut lo = mn - margin;
    let mut hi = mx + margin;
    if baseline {
        if mn == 0.0 { lo = 0.0; } // data was all ≥ 0 — bottom is the baseline
        if mx == 0.0 { hi = 0.0; } // data was all ≤ 0 — top is the baseline
    }
    (lo, hi)
}

/// Pin an axis's range to its data and drop the ticks that fall outside it.
///
/// `nice_ticks` returns round tick values that bracket the data *outward*; this
/// keeps their values and labels but replaces the loose range with a close fit.
/// A tick beyond the fitted range is simply not drawn — the axis can end between
/// ticks, which is what lets the range follow the data.
///
/// The guard: if fewer than two ticks survive, the data span is narrower than a
/// single nice step, and fitting would leave a bare axis (Wilkinson's "too few
/// tick marks" failure, the twin of the one this fixes). There the loose
/// bracketing range is the lesser evil, so it is kept.
pub(super) fn fit_axis(t: TickSpec, mn: f64, mx: f64, baseline: bool, flush: bool) -> (TickSpec, (f64, f64)) {
    let (lo, hi) = fitted_range(mn, mx, baseline, flush);
    clip_ticks(t, lo, hi)
}

/// Adopt `lo..=hi` as the axis range and drop the ticks that fall outside it.
///
/// Split out of [`fit_axis`] because a tiling arrives at its range a different
/// way — from its own cell edges rather than from a fitted spread — but has the
/// identical duty afterwards. The guard below is why it must be shared: an axis
/// whose surviving ticks number fewer than two is bare, and both callers would
/// otherwise have to remember that.
pub(super) fn clip_ticks(t: TickSpec, lo: f64, hi: f64) -> (TickSpec, (f64, f64)) {
    let (clipped, kept) = ticks_inside(&t, lo, hi);
    if kept < 2 {
        let s = (t.scale_min(), t.scale_max());
        return (t, s);
    }
    (clipped, (lo, hi))
}

/// Adopt `lo..=hi` because the caller **stated** it — no guard.
///
/// [`clip_ticks`]'s guard exists for a range gog *derived*: when fitting would
/// bare the axis, the derivation was the lesser thing and is given up. A stated
/// domain (spec §10) is not a derivation to second-guess. Dropping back to the
/// loose bracketing range here would draw an axis over a range the caller did
/// not ask for, having accepted the binding — the silent override §12 forbids,
/// and it would take the polar cycle with it, since `limits = c(0, 24)` closing
/// the circle is the whole point of stating it.
///
/// A bare axis is possible in return and is the honest outcome: the ticks are
/// chosen against the stated range upstream, so it takes a deliberately odd
/// domain to get one.
pub(super) fn adopt_range(t: TickSpec, lo: f64, hi: f64) -> (TickSpec, (f64, f64)) {
    (ticks_inside(&t, lo, hi).0, (lo, hi))
}

/// A stated list placed over the range its axis ends with (2026-12-22). `build_axis`
/// places it over the range it fitted, and several fits after that one move the range:
/// to a mesh's edges, a flow's whole, a histogram's outer bins, a polar turn. A tick in
/// what they added was dropped and then refused as outside an axis that reached it.
pub(super) fn restate(
    t: TickSpec, at: Option<&[f64]>, range: (f64, f64), warp: Option<scale::Warp>, time: bool,
) -> TickSpec {
    match at {
        Some(at) => ticks_inside(
            &stated_ticks_at(at, warp, time), range.0.min(range.1), range.0.max(range.1)).0,
        None => t,
    }
}

/// The ticks that fall within `lo..=hi`, and how many there were.
pub(super) fn ticks_inside(t: &TickSpec, lo: f64, hi: f64) -> (TickSpec, usize) {
    let eps = (hi - lo) * 1e-9;
    let keep: Vec<usize> = (0..t.values.len())
        .filter(|&i| t.values[i] >= lo - eps && t.values[i] <= hi + eps)
        .collect();
    let values = keep.iter().map(|&i| t.values[i]).collect();
    let labels = keep.iter().map(|&i| t.labels[i].clone()).collect();
    (TickSpec { values, labels, step: t.step, widened: t.widened.clone() }, keep.len())
}

/// The declared time resolution of this field, wherever it is bound.
///
/// Read from the *source* tables, not the transformed frames: a transform
/// rebuilds its output with plain floats, but grouping by a date column keeps
/// the key values as epoch seconds, so the declaration on the source is still
/// the truth about what the axis is showing.
pub(super) fn detect_time(ctx: &RenderContext<'_>, field: &str) -> Option<crate::time::TimeUnit> {
    ctx.spec.layers.iter()
        .filter_map(|layer| ctx.resolve_data(&layer.data))
        .find_map(|df| df.time_unit(field))
}

/// Say that a stated tick count put more ticks on an axis than it carries, when
/// it did (spec §12).
///
/// The spacing the count asked for and the spacing drawn are the generator's own
/// words ([`crate::render::ticks::Widening`]), written the way the axis writes its
/// ticks, so the message and a linear axis say `2K` alike, and a calendar axis
/// says days. The direction is the two ways to a finer spacing: fewer ticks asked
/// for, or a shorter axis, since `limits` narrows the range the same number of
/// ticks has to cover.
pub(super) fn widened_ticks(c: &str, field: &str, asked: usize, ticks: &TickSpec) -> Option<Diagnostic> {
    let w = ticks.widened.as_ref()?;
    let field = if field.is_empty() { "<column>" } else { field };
    Some(Diagnostic {
        kind: crate::legality::DiagnosticKind::Assumption,
        message: format!(
            "gog: `{c}({field}, tick_count = {})` rounds to {from}, which puts more \
             than {max} ticks on this axis, the most one axis draws. The axis draws {to} \
             instead, the finest spacing that fits, so it is still labeled from end to end. \
             Ask for fewer ticks, or leave `tick_count` off; for {from}, narrow the axis \
             with `limits`.",
            crate::ir::count::shown(asked),
            from = w.asked,
            to = w.drawn,
            max = crate::render::ticks::MAX_TICKS,
        ),
    })
}

/// A position axis with a domain its author stated: judged in the axis's own
/// units, a log axis's in decades, and quoted back in the data's.
pub(super) struct StatedAxis<'a> {
    pub(super) channel: Channel,
    pub(super) field: &'a str,
    pub(super) judged: (Option<f64>, Option<f64>),
    pub(super) quoted: (Option<f64>, Option<f64>),
    /// The scale the values are positions of, to quote one in the data's units.
    pub(super) warp: Option<scale::Warp>,
    /// Set when the column holds dates, to quote one as a date.
    pub(super) time: Option<crate::time::TimeUnit>,
}

/// How many computed values a stated domain left out, of how many, and the range
/// they all ran over, in the units they were judged in.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Outside {
    gone: usize,
    total: usize,
    span: Option<(f64, f64)>,
}

impl Outside {
    fn see(&mut self, v: f64, gone: bool) {
        self.total += 1;
        self.gone += usize::from(gone);
        let (lo, hi) = self.span.unwrap_or((v, v));
        self.span = Some((lo.min(v), hi.max(v)));
    }
    pub(super) fn add(&mut self, other: Outside) {
        self.gone += other.gone;
        self.total += other.total;
        self.span = match (self.span, other.span) {
            (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
            (a, b) => a.or(b),
        };
    }
}

/// **A value a transform wrote outside a stated domain has no position** (spec
/// §10), which is what a logarithm meets at zero, and it gets the same mechanism:
/// the value is blanked, every mark skips it as it skips one a log axis cannot
/// place, and the count is said aloud. A table's own rows outside a domain are cut
/// before any transform reads them (`legality::limit_cut`), and `bin` cuts inside
/// the domain, so a value left outside here is one a statistic computed: a count
/// taller than `y(count, limits = c(0, 20))`, a ring past `y(depth, limits = c(0,
/// 3))`. Flat, the panel's clip cut them off at its edge, so a bar of 52 read as
/// one of 20; in `polar()` the ring was drawn past the circle.
///
/// Judged per drawn element: its value on the axis, and a cell's two edges along
/// it, since a ring that starts inside the domain and ends past it has no place
/// either. Returns, per axis, how many values were left out and of how many
/// ([`Outside`]).
///
/// **A mark that joins its rows breaks at one** (ruled 2026-12-22): `line * mean` ends
/// before a mean past the limit and starts again after it, as at a missing value. It
/// was cut at the panel's edge with nothing said, so a mean of 90 under limits of 0 to
/// 50 read as a line that went up and never came to a value.
///
/// **Not for a curve** (`transform::is_curve`), a fit, a density or a contour, on a mark
/// that joins its points. Its points are a grid the engine chose, close together, and
/// the curve has a true position right up to the limit, so it is drawn to it and cut
/// there: at a flat panel's edge, and at the circle in `polar()`. Nor for a `flow`'s
/// bands, whose ends are the slots they leave and enter.
pub(super) fn unplace_outside_domains(
    spec: &PlotSpec, frames: &mut [DataFrame], axes: &[StatedAxis<'_>],
) -> Vec<Outside> {
    let mut counts = vec![Outside::default(); axes.len()];
    for (layer, df) in spec.layers.iter().zip(frames.iter_mut()) {
        let joins = matches!(layer.mark, Mark::Line | Mark::Area | Mark::Step | Mark::Ribbon | Mark::Path);
        let curve = joins && layer.transforms.iter()
            .any(|t| crate::transform::is_curve(t) || matches!(t, Transform::Flow));
        if layer.transforms.is_empty() || curve { continue }
        for (k, axis) in axes.iter().enumerate() {
            let (lo, hi) = axis.judged;
            let edges = match axis.channel {
                Channel::X => [crate::transform::CELL_START, crate::transform::CELL_END],
                _ => [crate::transform::CELL_LOWER, crate::transform::CELL_UPPER],
            };
            let cols: Vec<&str> = std::iter::once(axis.field).chain(edges)
                .filter(|c| df.float_col(c).is_some())
                .collect();
            if cols.is_empty() { continue }
            let tol = 1e-9 * (hi.unwrap_or(0.0) - lo.unwrap_or(0.0)).abs().max(1.0);
            let outside = |v: f64| v.is_finite()
                && (lo.is_some_and(|l| v < l - tol) || hi.is_some_and(|h| v > h + tol));
            let mut gone = vec![false; df.len()];
            // The first place each row has, which is the value it is quoted by.
            let mut placed: Vec<Option<f64>> = vec![None; df.len()];
            for c in &cols {
                for (i, &v) in df.float_col(c).into_iter().flatten().enumerate() {
                    placed[i] = placed[i].or(v.is_finite().then_some(v));
                    gone[i] |= outside(v);
                }
            }
            for (v, &g) in placed.iter().zip(&gone) {
                if let Some(v) = v { counts[k].see(*v, g); }
            }
            if !gone.iter().any(|&g| g) { continue }
            for c in &cols {
                *df = blanked(std::mem::take(df), c, &gone);
            }
        }
    }
    counts
}

/// `df` with no value in `field` on the rows marked `gone`; a date column stays one.
pub(super) fn blanked(df: DataFrame, field: &str, gone: &[bool]) -> DataFrame {
    let Some(col) = df.float_col(field) else { return df };
    let values: Vec<f64> = col.iter().enumerate()
        .map(|(i, &v)| if gone.get(i).copied().unwrap_or(false) { f64::NAN } else { v })
        .collect();
    match df.time_unit(field) {
        Some(unit) => df.with_time(field, values, unit),
        None => df.with_float(field, values),
    }
}

/// What [`unplace_outside_domains`] left out, said the way a table's own rows are
/// (`legality::check_limit_rows`), with the same direction.
pub(super) fn warn_outside_domains(out: &mut Vec<Diagnostic>, axes: &[StatedAxis<'_>], counts: &[Outside]) {
    for (axis, tally) in axes.iter().zip(counts) {
        let c = if axis.channel == Channel::X { "x" } else { "y" };
        let unit = |v: f64| axis.warp.map_or(v, |w| w.from(v));
        let tally = Outside { span: tally.span.map(|(lo, hi)| (unit(lo), unit(hi))), ..*tally };
        out.extend(left_out(c, axis.field, &tally, axis.quoted, axis.time));
    }
}

/// Keep the data's own values beside a warped axis's positions, for a `color`,
/// `size` or `opacity` that reads the axis's column
/// ([`DataFrame::measured_col`]). `axes` holds each warped axis's column and scale.
pub(super) fn keep_measured(spec: &PlotSpec, frames: &mut [DataFrame], axes: &[(&str, scale::Warp)]) {
    for (layer, df) in spec.layers.iter().zip(frames.iter_mut()) {
        for &(field, warp) in axes {
            if !SCALED_AESTHETICS.iter().any(|ch| layer.encodings.get(ch).is_some_and(|d| d.field == field)) {
                continue;
            }
            let Some(vals) = df.float_col(field) else { continue };
            let vals = vals.iter().map(|&v| warp.from(v)).collect();
            *df = std::mem::take(df).with_measured(field, vals);
        }
    }
}

/// How many computed values a channel's stated domain left out, by layer and channel.
pub(super) type LeftOut = std::collections::BTreeMap<(usize, usize), Outside>;

/// The channels that read a scale and are not positions, in the order they are said.
const SCALED_AESTHETICS: [Channel; 3] = [Channel::Color, Channel::Size, Channel::Opacity];

/// **A computed value outside the domain its `color`, `size` or `opacity` states is
/// left out too** (spec §10, ruled 2026-12-22): [`unplace_outside_domains`]' rule on
/// the channels that are not positions. A tally of 12 under `zone * count +
/// color(count, limits = c(4, 8))` was painted the color of 8, with no message,
/// while a table's own 12 was excluded and said.
///
/// The row is marked ([`crate::data::LEFT_OUT`]) rather than dropped or blanked. Its
/// slot stays on the axis, as a bar's does whose count is past `y`'s domain, and a
/// neighbor's width and a pile's order are still measured from it. A mark that draws
/// one shape per row skips it, and one that joins its rows breaks there.
///
/// `computed` answers whether a layer's channel reads what its own transform writes
/// (`legality::reads_a_computed_value`), the question the row filter asked first.
pub(super) fn leave_out_beyond_limits(
    spec: &PlotSpec, frames: &mut [DataFrame], computed: &dyn Fn(&crate::ir::Layer, &Channel) -> bool,
    counts: &mut LeftOut,
) {
    for (li, (layer, df)) in spec.layers.iter().zip(frames.iter_mut()).enumerate() {
        let mut gone = vec![false; df.len()];
        for (k, channel) in SCALED_AESTHETICS.iter().enumerate() {
            let def = layer.encodings.get(channel);
            if !scale::has_limits(def) || !computed(layer, channel) { continue }
            // `outside = "end"` keeps the value and draws it as the end it passed.
            if def.is_some_and(crate::ir::ChannelDef::keeps_outside) { continue }
            let Some(vals) = def.and_then(|d| df.measured_col(&d.field)) else { continue };
            let (lo, hi) = scale::loosened(scale::domain_of(def));
            let count = counts.entry((li, k)).or_default();
            for (g, &v) in gone.iter_mut().zip(vals) {
                if !v.is_finite() { continue }
                let beyond = !scale::within_domain(lo, hi, v);
                count.see(v, beyond);
                *g |= beyond;
            }
        }
        if gone.iter().any(|&g| g) {
            let marks = gone.iter().map(|&g| f64::from(u8::from(g))).collect();
            *df = std::mem::take(df).with_float(crate::data::LEFT_OUT, marks);
        }
    }
}

/// What [`leave_out_beyond_limits`] left out, in the words the positions use.
pub(super) fn warn_beyond_limits(out: &mut Vec<Diagnostic>, spec: &PlotSpec, counts: &LeftOut) {
    for (&(li, k), tally) in counts {
        let channel = &SCALED_AESTHETICS[k];
        let Some(def) = spec.layers.get(li).and_then(|l| l.encodings.get(channel)) else { continue };
        out.extend(left_out(crate::legality::channel_name(channel), &def.field, tally, scale::domain_of(Some(def)), None));
    }
}

/// One sentence for every computed value a stated domain leaves out, whichever
/// channel stated it: a note while something is left to draw.
///
/// **Refused when nothing is** (2026-12-22), as `legality::check_limit_rows` refuses
/// a domain that keeps no row of the table: the axes would be drawn over nothing.
/// The number is known only once the transform has run, so the refusal is drawing's
/// to make, as a panel with no room is.
fn left_out(
    channel: &str, field: &str, tally: &Outside, domain: (Option<f64>, Option<f64>),
    time: Option<crate::time::TimeUnit>,
) -> Option<Diagnostic> {
    use crate::legality::DiagnosticKind::{Assumption, Illegal};
    let &Outside { gone, total, span } = tally;
    if gone == 0 { return None }
    // A date is quoted as a date, as `legality::check_limit_rows` quotes one.
    let end = |v: Option<f64>| match (v, time) {
        (Some(v), Some(unit)) => crate::time::fmt_moment(v, unit),
        (Some(v), None) => format!("{v}"),
        (None, _) => "…".to_string(),
    };
    let domain = format!("[{}, {}]", end(domain.0), end(domain.1));
    if gone < total {
        return Some(Diagnostic { kind: Assumption, message: format!(
            "gog: `{channel}({field}, limits = …)` leaves out {gone} of {total} computed \
             values, which fall outside {domain}. Stating limits is what removes them — \
             widen the limits if they should be drawn{}.",
            crate::legality::or_at_the_end(channel),
        ) });
    }
    // Written as the legend writes them, so a density of 0.0004 is not quoted as 0.
    let largest = span.map_or(0.0, |(lo, hi)| lo.abs().max(hi.abs()));
    let short = |v: f64| match time {
        Some(unit) => crate::time::fmt_moment(v, unit),
        None => crate::render::legend::fmt_value(v, largest),
    };
    let run = match span {
        Some((lo, hi)) if total > 1 && lo < hi => format!("the {total} values computed run from {} to {}", short(lo), short(hi)),
        Some((lo, _)) if total > 1 => format!("each of the {total} values computed is {}", short(lo)),
        Some((lo, _)) => format!("the one value computed is {}", short(lo)),
        None => return None,
    };
    Some(Diagnostic { kind: Illegal, message: format!(
        "gog: `{channel}({field}, limits = …)` leaves nothing to draw — {run}, and none is \
         inside {domain}, so the axes would be drawn over nothing. Widen the limits, or \
         remove them."
    ) })
}

/// Say how many rows a log axis could not place, when any survive to this point.
///
/// `legality` refuses the plot outright when the *source* data has values a
/// logarithm is undefined at, so in the normal path this never fires. It covers
/// the two cases the check cannot see: `GOG_STRICT=0`, where the caller has
/// asked for best effort, and a transform whose *output* goes non-positive —
/// `bar * sum` over a column that nets out at zero. Dropping a row without
/// saying so is the one outcome gog forbids (§12) — which is why
/// this lands in `remarks` rather than on stderr: a browser has no stderr, and
/// a dropped-rows report only the CLI can hear is the silent drop one hop out.
pub(super) fn warn_unplaceable(out: &mut Vec<Diagnostic>, eff: &[&DataFrame], field: &str, warp: Option<scale::Warp>, axis: &str) {
    let Some(warp) = warp else { return };
    if field.is_empty() { return }
    let (mut bad, mut total) = (0usize, 0usize);
    for df in eff {
        let Some(vals) = df.float_col(field) else { continue };
        total += vals.len();
        bad += vals.iter().filter(|v| !v.is_finite()).count();
    }
    if bad == 0 { return }
    let message = match warp {
        scale::Warp::Log(_) => format!(
            "gog: {bad} of {total} rows have no place on the log `{axis}` axis — a \
             logarithm is undefined at zero and below, so they are not drawn. Filter \
             those rows, or drop `scale = \"log\"` from `{axis}({field})`."
        ),
        scale::Warp::Power(_) => format!(
            "gog: {bad} of {total} rows have no place on the power `{axis}` axis — a \
             power scale places values from zero up, so they are not drawn. Filter \
             those rows, or drop `scale = \"power\"` from `{axis}({field})`."
        ),
    };
    out.push(Diagnostic { kind: crate::legality::DiagnosticKind::Assumption, message });
}

pub(super) fn channel_range_eff(eff: &[&DataFrame], field: &str) -> Option<(f64, f64)> {
    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    for df in eff {
        let Some(vals) = df.float_col(field) else { continue };
        for &v in vals { if v < mn { mn = v; } if v > mx { mx = v; } }
    }
    if mn.is_finite() { Some((mn, mx)) } else { None }
}

// **The missing-binding warnings were deleted 2026-08-17, and the deletion is the
// fourth narrowing of the same function.** It printed three messages -- a reading
// transform with no `y`, one with no `x`, and a mark with no `x` -- each ending
// "Rendering empty chart".
//
// Every case it named is refused by `legality::check` first, measured across all
// twelve marks on both axes, so the warning was never the only voice and never the
// deciding one. Its sentence was false in both switch positions besides: under
// `GOG_STRICT=1` nothing is rendered at all, and under `GOG_STRICT=0` a chart *is*
// rendered, so "Rendering empty chart" described neither.
//
// The history is the argument. The comments removed with it recorded three earlier
// narrowings, each after this function libeled a plot the gate had already blessed:
// a `partition`, a `text` in `nest` drawing its labels perfectly, and
// `interval * bounds(lo, hi) + y(term)` -- a good forest plot told it was empty.
// Each fix taught it one more of `legality`'s exceptions. A second copy of a
// judgment that belongs to the gate has to be taught every exception the gate
// knows, forever, and it is wrong in the window before it is. So it is gone rather
// than corrected a fourth time: one question, one answer, in `legality`.

/// A categorical axis with only the categories its binding names labeled (ruled
/// 2026-12-22, `ticks = c("Asia", "Europe")`). The others keep their places and lose
/// their tick marks and gridlines with their names, as a crowded axis's do
/// ([`thin_names`](super::crowding::thin_names)). Any other axis comes back as it is.
pub(super) fn keep_named(t: TickSpec, cats: Option<&[String]>, def: Option<&crate::ir::ChannelDef>) -> TickSpec {
    let (Some(_), Some(names)) = (cats, scale::tick_names_of(def)) else { return t };
    let kept: Vec<usize> = (0..t.labels.len()).filter(|&i| names.contains(&t.labels[i])).collect();
    super::crowding::pick_names(&t, &kept)
}

/// Refuse a stated name the axis does not hold (spec §12), or a list of names on an
/// axis that writes none. Asked of the axis as drawn, because its categories come
/// from every layer's table and from the rows the limits kept.
pub(super) fn refuse_unheld_names(
    channel: &Channel, def: &crate::ir::ChannelDef, cats: Option<&[String]>, hidden: bool,
) -> Vec<Diagnostic> {
    let Some(names) = scale::tick_names_of(Some(def)) else { return Vec::new() };
    let (c, f) = (crate::legality::channel_name(channel), &def.field);
    let refusal = |message: String| Diagnostic { kind: crate::legality::DiagnosticKind::Illegal, message };
    let Some(cats) = cats.filter(|_| !hidden) else {
        return vec![refusal(format!(
            "gog: `{c}({f}, ticks = …)` names categories to label on an axis that this plot \
             draws without names, so there is nowhere to write them. Drop `ticks`."))];
    };
    names.iter().filter(|n| !cats.contains(n)).map(|name| {
        let near = crate::legality::near_category(name, cats.iter().filter(|k| !names.contains(k)));
        refusal(format!(
            "gog: `{c}({f}, ticks = …)` names \"{name}\", and the {c} axis has no category \
             called that.{near} Its categories are {}.", crate::legality::quoted_levels(cats)))
    }).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn bar_x_ticks_eff(
    bar_frames: &[&DataFrame],
    x_field: &str,
    data_min: f64, data_max: f64,
    // What a continuous-looking axis chooses its ticks over: the data's own span,
    // or the one a page shares (`build_axis`).
    ticks_over: (f64, f64),
    target_count: Option<usize>,
    // What the axis will show, for the ceiling on the count (`build_axis`).
    shown: (f64, f64),
    // The bars stand at values from the table (`build_axis`'s `bar_at_values`).
    at_values: bool,
) -> (TickSpec, (f64, f64)) {
    let mut vals: Vec<f64> = Vec::new();
    for df in bar_frames {
        let Some(col) = df.float_col(x_field) else { continue };
        for &v in col {
            if !vals.iter().any(|&e: &f64| (e - v).abs() < 1e-10) { vals.push(v); }
        }
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    if vals.is_empty() || vals.len() > 20 || !at_values {
        // Too many distinct positions to tick one-per-bar, or positions a fit or a
        // density computed rather than values to name; this axis behaves
        // like a continuous one, so it fits its data the same way (no baseline —
        // it carries positions, not amounts).
        let t = nice_ticks_within(ticks_over.0, ticks_over.1, target_count.unwrap_or(5), Some(shown));
        return fit_axis(t, data_min, data_max, false, false);
    }

    let step = if vals.len() > 1 {
        vals.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .filter(|&d| d > 1e-12)
            .fold(f64::INFINITY, f64::min)
    } else {
        (data_max - data_min).abs().max(1.0)
    };
    let step = if step.is_infinite() { 1.0 } else { step };
    let padding   = step * 0.5;
    // **The axis holds every layer's positions, not only the bars'.** It was built
    // from the bar slots alone, so a second table's points past the last bar were
    // placed beyond the panel and clipped away, in silence: `bar` over 2019 to
    // 2023 with a forecast `point` at 2024 to 2026 drew the points at cx 847 to
    // 1133 on an 800-wide canvas. The span of every layer (`data_min`/`data_max`)
    // now widens the range, with the same half slot of breathing as a bar. Where
    // the bars stand at an even step, a year each, the ticks go on at that step
    // into the added span, so the forecast years are labeled as the bars' are.
    let (first, last) = (vals[0], vals[vals.len() - 1]);
    let (lo, hi) = (first.min(data_min), last.max(data_max));
    let mut ticks = vals.clone();
    let even = vals.len() > 1
        && vals.windows(2).all(|w| ((w[1] - w[0]) - step).abs() <= 1e-9 * step.abs().max(1.0));
    if even {
        let slack = 1e-9 * step.abs().max(1.0);
        let mut t = first - step;
        while t >= lo - slack && ticks.len() < 20 {
            ticks.insert(0, t);
            t -= step;
        }
        let mut t = last + step;
        while t <= hi + slack && ticks.len() < 20 {
            ticks.push(t);
            t += step;
        }
    }
    (ticks_at(ticks), (lo - padding, hi + padding))
}

/// What a **mosaic** names on each side of its panel (spec §5, `partition`).
///
/// A crossed partition alternates its levels between the two directions: the
/// first divides the width, the second the height of each column, the third the
/// width of each cell again, the fourth its height. No number on either axis
/// describes that, since the panel's coordinates are running totals and shares
/// within shares, so a mosaic draws none. What a reader needs is which category
/// each tile is, and the mosaic tools agree on where to say it (base R's
/// `mosaicplot()`, `vcd`, `statsmodels`): each side names the cells that touch it.
/// The first level along the bottom, one name under each column; the second down
/// the left, against the first column's bands; the third along the top, over the
/// cells of the top row; the fourth down the right, against the last column's.
///
/// Each entry is a center in data units and the name drawn there, in the order
/// the cells lie. A level the tree does not reach on that side, an empty name and
/// a cell of no size are left out, so a ragged hierarchy names what it has.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct MosaicSides {
    pub(crate) bottom: Vec<(f64, String)>,
    pub(crate) left: Vec<(f64, String)>,
    pub(crate) top: Vec<(f64, String)>,
    pub(crate) right: Vec<(f64, String)>,
}

/// A mosaic panel's own bottom or left names, keeping only those that clear the
/// one before them by 4 px, the rule [`write_mosaic_top`] and
/// [`write_mosaic_right`] follow on the other two sides; the count left out comes
/// back. `at` places a name on the page along its side and `extent` is how much
/// of that side it takes: its width along the bottom, its cap height down the
/// left. A faceted mosaic writes these as each panel's own axis labels, which
/// were never thinned, so the narrow panel of a total too small to fill its
/// width printed its names on top of each other (2026-11-28, the 0.6.4 audit:
/// the Titanic's children, "1st 2nd 3rd" in one place). `inward` holds the
/// panel's edges where the bottom names of a grid of several columns are drawn
/// inward at an edge, so each is measured where it is drawn
/// ([`upright_span`](crate::render::layout::upright_span)); down the left it is
/// `None`. With `inward` set, a name too wide for its panel is left out too
/// (2026-12-18): "Male applicants of the year" ran across the next panel's
/// name, since there was none before it in its own panel to run into.
pub(crate) fn spaced_names(t: &TickSpec, at: impl Fn(f64) -> f64,
                           extent: impl Fn(&str) -> f64,
                           inward: Option<(f64, f64)>) -> (TickSpec, usize) {
    let mut order: Vec<usize> = (0..t.values.len()).collect();
    order.sort_by(|&i, &j| at(t.values[i]).partial_cmp(&at(t.values[j])).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep = vec![false; t.values.len()];
    let mut last_end = f64::NEG_INFINITY;
    let mut left_out = 0usize;
    for i in order {
        let (start, end) = crate::render::layout::upright_span(
            at(t.values[i]), extent(&t.labels[i]), inward);
        let outside = inward.is_some_and(|(lo, hi)| start < lo - 0.5 || end > hi + 0.5);
        if outside || start < last_end + 4.0 { left_out += 1; continue; }
        last_end = end;
        keep[i] = true;
    }
    let spaced = TickSpec {
        values: t.values.iter().zip(&keep).filter(|(_, k)| **k).map(|(v, _)| *v).collect(),
        labels: t.labels.iter().zip(&keep).filter(|(_, k)| **k).map(|(s, _)| s.clone()).collect(),
        ..t.clone()
    };
    (spaced, left_out)
}

/// Write a mosaic's top names against one panel: the third level's, over the
/// cells of its top row. The same for a single mosaic and for each panel of a
/// faceted one, so a facet changes where the names go and never whether they
/// are written. A name that would run into the one before it is left out; the
/// count comes back so the caller can say so once for the whole plot.
///
/// **The top names keep to their panel** (2026-12-18), as a grid's bottom
/// names do ([`spaced_names`]): one that centered would cross an edge is drawn
/// inward from its place, and one too wide for the panel is left out. No margin
/// holds them, so centered, "Survived the long voyage" ran past its panel's
/// edge, across the gap into the next panel in a grid, and off the canvas's
/// left edge over a single mosaic's narrow first column.
pub(crate) fn write_mosaic_top(svg: &mut String, l: &Layout, m: &MosaicSides,
                               xs: (f64, f64), font_sm: f64) -> usize {
    let ink = "#3c3c46";
    let mut left_out = 0usize;
    if !m.top.is_empty() {
        let base = l.y0 - 6.0;
        let edges = Some((l.x0, l.x1));
        let mut last_end = f64::NEG_INFINITY;
        writeln!(svg, r##"  <g font-family="system-ui,sans-serif" font-size="{font_sm}" fill="{ink}" text-anchor="middle">"##).unwrap();
        for (v, name) in &m.top {
            let x = l.map_x(*v, xs.0, xs.1);
            let w = estimate_text_width(name, font_sm);
            let (start, end) = crate::render::layout::upright_span(x, w, edges);
            let outside = edges.is_some_and(|(lo, hi)| start < lo - 0.5 || end > hi + 0.5);
            if outside || start < last_end + 4.0 { left_out += 1; continue; }
            last_end = end;
            let anchor = match (start, end) {
                (a, _) if a == x => r#" text-anchor="start""#,
                (_, b) if b == x => r#" text-anchor="end""#,
                _ => "",
            };
            writeln!(svg, r#"    <text x="{x:.2}" y="{base:.2}"{anchor}>{}</text>"#, esc(name)).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();
    }
    left_out
}

/// Write a mosaic's right names against one panel: the fourth level's, beside
/// the cells of its last column, by [`write_mosaic_top`]'s rule.
pub(crate) fn write_mosaic_right(svg: &mut String, l: &Layout, m: &MosaicSides,
                                 ys: (f64, f64), font_sm: f64) -> usize {
    let cap_sm = estimate_cap_height(font_sm);
    let ink = "#3c3c46";
    let mut left_out = 0usize;
    if !m.right.is_empty() {
        let x = l.x1 + 6.0;
        // Top to bottom: each name's top must clear the last one's baseline.
        let mut last_base = f64::NEG_INFINITY;
        writeln!(svg, r##"  <g font-family="system-ui,sans-serif" font-size="{font_sm}" fill="{ink}" text-anchor="start">"##).unwrap();
        for (v, name) in m.right.iter().rev() {
            let y = l.map_y(*v, ys.0, ys.1) + cap_sm / 2.0;
            if y - cap_sm < last_base + 4.0 { left_out += 1; continue; }
            last_base = y;
            writeln!(svg, r#"    <text x="{x:.2}" y="{y:.2}">{}</text>"#, esc(name)).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();
    }
    left_out
}

/// The four sides of a mosaic, read off the leaves a crossed `partition` wrote:
/// each carries every level's name and its four edges ([`crate::transform::CELL_START`]).
pub(crate) fn mosaic_sides(df: &DataFrame, levels: &[String], turned: bool) -> MosaicSides {
    use crate::transform::{CELL_END, CELL_LOWER, CELL_START, CELL_UPPER};
    let (Some(s), Some(e), Some(lo), Some(hi)) = (df.float_col(CELL_START), df.float_col(CELL_END),
        df.float_col(CELL_LOWER), df.float_col(CELL_UPPER)) else { return MosaicSides::default() };
    let names: Vec<&[String]> = levels.iter().filter_map(|l| df.str_col(l)).map(|v| v.as_slice()).collect();
    if names.len() != levels.len() || s.is_empty() {
        return MosaicSides::default();
    }
    let n = s.len();
    // A cell of no size names nothing and bounds nothing: an empty combination
    // sits at its column's edge with no width, so a panel whose first column is
    // empty would otherwise read that column's bands, which have no size, and
    // name nothing down its left.
    let sized = |r: usize| e[r] > s[r] && hi[r] > lo[r];
    let fold = |c: &[f64], f: fn(f64, f64) -> f64, start: f64| (0..n).filter(|&r| sized(r))
        .map(|r| c[r]).filter(|v| v.is_finite()).fold(start, f);
    let (s_min, e_max, hi_max) = (fold(s, f64::min, f64::INFINITY), fold(e, f64::max, f64::NEG_INFINITY),
        fold(hi, f64::max, f64::NEG_INFINITY));
    let lo_min = fold(lo, f64::min, f64::INFINITY);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (1.0 + b.abs());

    // Group the rows that pass `keep` by their first `depth` names, in the order
    // the cells lie, and name each group by its last one at the middle of its
    // extent along the side.
    let side = |depth: usize, keep: &dyn Fn(usize) -> bool, across: bool| -> Vec<(f64, String)> {
        if depth > levels.len() {
            return Vec::new();
        }
        let mut groups: Vec<(Vec<&str>, f64, f64)> = Vec::new();
        for r in (0..n).filter(|&r| keep(r) && sized(r)) {
            let key: Vec<&str> = (0..depth).map(|d| names[d][r].as_str()).collect();
            if key.last().map_or(true, |k| k.is_empty()) {
                continue;
            }
            let (a, b) = if across { (s[r], e[r]) } else { (lo[r], hi[r]) };
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => { g.1 = g.1.min(a); g.2 = g.2.max(b); }
                None => groups.push((key, a, b)),
            }
        }
        groups.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal));
        groups.into_iter()
            .filter(|g| g.2 > g.1)
            .map(|g| ((g.1 + g.2) / 2.0, g.0[depth - 1].to_string()))
            .collect()
    };
    // The first column is the one whose left edge is the panel's.
    let first: Option<&str> = (0..n).find(|&r| sized(r) && near(s[r], s_min)).map(|r| names[0][r].as_str());
    match turned {
        false => MosaicSides {
            bottom: side(1, &|_| true, true),
            left: side(2, &|r| Some(names[0][r].as_str()) == first, false),
            top: side(3, &|r| near(hi[r], hi_max), true),
            right: side(4, &|r| near(e[r], e_max), false),
        },
        // **Turned** (`legality::partition_turned`), the first level divides the
        // height, so it is named down the left, one name beside each row; the second
        // along the bottom, under the bottom row's cells; the third down the right,
        // beside the last column's; the fourth across the top row.
        true => {
            let bottom_row: Option<&str> = (0..n).find(|&r| sized(r) && near(lo[r], lo_min))
                .map(|r| names[0][r].as_str());
            MosaicSides {
                left: side(1, &|_| true, false),
                bottom: side(2, &|r| Some(names[0][r].as_str()) == bottom_row, true),
                right: side(3, &|r| near(e[r], e_max), false),
                top: side(4, &|r| near(hi[r], hi_max), true),
            }
        }
    }
}
