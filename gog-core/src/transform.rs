/// Data transforms — applied to a DataFrame before rendering.
///
/// Each transform takes the bound data and produces a new DataFrame whose
/// column names are the same as the spec's x/y fields.  The renderer sees
/// only the transformed data and needs no special-casing per transform.
///
/// # Transforms
/// | Name      | Input needed           | What it produces              |
/// |-----------|------------------------|-------------------------------|
/// | `bin`     | x column (numeric)     | bin centers → x, counts → y  |
/// | `count`   | x column (any)         | unique values → x, counts → y |
/// | `smooth`  | x + y columns (numeric)| LOESS-smoothed x → x, y → y  |
/// | `density` | x column (numeric)     | eval points → x, KDE → y     |
use std::collections::{HashMap, HashSet};

use crate::data::DataFrame;
use crate::ir::{BinSpec, BoundsSpec, BoxSpec, ConfidenceSpec, CumulativeSpec, DensitySpec,
                DeviationSpec, FitSpec, QuantileSpec, RangeSpec, StackSpec, Transform,
                DEFAULT_CURVE_PLACES, DEFAULT_FIELD_PLACES, DEFAULT_FIT_PLACES,
                DEFAULT_SLOT_PLACES, MIN_PLACES};

/// Apply a sequence of transforms to `df`.
///
/// Every transform here reads one axis and writes the other: `count` groups by
/// the key and writes tallies to the output, `bin` groups by the key and writes
/// counts, `smooth` fits the output against the key. Which *axis* plays which
/// role is not fixed — a horizontal bar chart groups by y and measures along x —
/// so the caller names them rather than assuming `(x, y)`.
///
/// `cut` is the bin layout for `key_field`, resolved by the caller from every
/// panel's rows at once (spec §11). `None` means "derive it here", which is what
/// an unfaceted caller and every test want — see [`BinCut`].
#[allow(clippy::too_many_arguments)]
pub fn apply(
    df: &DataFrame,
    transforms: &[Transform],
    key_field: &str,
    out_field: &str,
    bin_spec: Option<&BinSpec>,
    cut: Option<&BinLayout>,
    density_spec: Option<&DensitySpec>,
    range_spec: Option<&RangeSpec>,
    conf_spec: Option<&ConfidenceSpec>,
    dev_spec: Option<&DeviationSpec>,
    q_spec: Option<&QuantileSpec>,
    box_spec: Option<&BoxSpec>,
    bounds_spec: Option<&BoundsSpec>,
    stack_spec: Option<&StackSpec>,
    cumulative_spec: Option<&CumulativeSpec>,
    fit_spec: Option<&FitSpec>,
    group_fields: &[&str],
) -> DataFrame {
    // A statistic runs *within* each group when anything splits the mark: a
    // histogram split by species is three histograms, not one combined bar with the
    // split silently dropped (the bug this closes). Every output row carries each of
    // its split columns, so the renderer can color, dash or shape it and the legend
    // agrees. No split means one group — the whole frame — which is the same code,
    // degenerate.
    //
    // **Every column that splits, splits**, the rule `marks::split_series` states for
    // drawing, and the caller hands them all (`legality::split_fields_of`). This took
    // one column until 2026-09-23, `color` else `group`, so every other split was
    // merged away before the mark saw it: `pattern(era)` under `interval * range`
    // drew one solid whisker per continent beneath a legend keyed by era, `shape` under
    // `point * mean` drew circles only, and `color` beside `group` under `line * mean`
    // drew an **empty panel**, since the output carried no `group` column for the line
    // to split by. Only a column of text splits: a numeric `color` is a ramp, which is
    // measured rather than partitioned.
    let fields: Vec<&str> = group_fields.iter().copied()
        .filter(|g| df.str_col(g).is_some_and(|c| !c.is_empty()))
        .collect();
    let result = if fields.is_empty() {
        apply_seq(df, transforms, key_field, out_field, bin_spec, density_spec, range_spec, conf_spec, dev_spec, q_spec, box_spec, bounds_spec, fit_spec, cut)
    } else {
        apply_grouped(df, transforms, key_field, out_field, bin_spec, cut, density_spec, range_spec, conf_spec, dev_spec, q_spec, box_spec, bounds_spec, fit_spec, &fields)
    };

    // **`proportion` normalizes here, always** — the one pass that makes it a
    // *normalizer* rather than a statistic (spec §5). It divides the measurement
    // already in `out_field` by that column's total, and it has to run after the
    // groups recombine for the reason `stack` does: a share is a fraction of the
    // **whole frame**, and inside the split each group sees only its own rows.
    //
    // Until 2026-07-26 this ran only when the mark had no position axis, so a
    // *keyed* `proportion` normalized inside each group instead — `bar * proportion
    // + x(direction) + color(season)` drew two conditional distributions summing to
    // 1 each, a plot totaling 2. The word means one thing in every context (Law 6),
    // and §5 had said "over the whole frame" throughout while the code disagreed
    // wherever a `color` was bound. The conditional reading is the *facet*, which
    // partitions the data before any of this runs and so still sums to 1 per panel.
    //
    // **A statistic's values are kept** (ruled 2026-10-11, building the feature the
    // `label(population)` refusal had set aside): after `sum * proportion` the column
    // the statistic read holds the sums again once the shares are made, and the
    // shares, stacked when the chain stacks, are the column [`CELL_SHARE`]. So the
    // measure is drawn from `proportion` (the renderer's measure field follows) and
    // `label(population)` prints each total beside its share.
    let kept = shares_a_statistic(transforms).then(|| result.float_col(out_field).cloned()).flatten();
    let result = if transforms.contains(&Transform::Proportion) {
        normalize_shares(&result, out_field)
    } else {
        result
    };

    // **`cumulative` runs here too** (spec §5, 2026-10-11): a running total walks
    // the positions in the axis's order, and inside the split each group's rows
    // arrive in that group's own order. It adds within each group, so every split
    // runs its own total, and it writes beside the measure rather than over it.
    let accumulates = transforms.contains(&Transform::Cumulative);
    let result = if accumulates {
        // `y(cumulative)` names the total as the axis's column, so the tally arrived
        // under that name: it keeps its own name too before the total takes the
        // column, and `label(count)` still prints each bin's count.
        let result = match cell_measure(transforms) {
            Some(name) if out_field == CELL_CUMULATIVE => match result.float_col(out_field).cloned() {
                Some(tallies) => result.with_float(name, tallies),
                None => result,
            },
            _ => result,
        };
        cumulate_frame(&result, key_field, out_field, &fields, cumulative_spec)
    } else {
        result
    };

    // `stack` runs here, *after* the per-group statistics have recombined, because
    // it is the one transform that reads across groups: each element's baseline is
    // the summed height of the groups stacked below it at the same position. Every
    // statistic before it partitioned the frame; stack re-reads the whole thing.
    // A no-op when the modifier is absent (the common case) or nothing splits.
    // Over running totals it piles the totals, which are what the marks draw.
    let piled = if accumulates { CELL_CUMULATIVE } else { out_field };
    let result = if transforms.contains(&Transform::Stack) {
        stack_frame(&result, key_field, piled, &fields, stack_spec)
    } else {
        result
    };
    match (kept, result.float_col(out_field).cloned()) {
        // Same length or not at all: rows a running total added carry no value of the
        // statistic, and a strict-off chain of `proportion` and `cumulative` reaches here.
        (Some(values), Some(shares)) if values.len() == shares.len() =>
            result.with_float(CELL_SHARE, shares).with_float(out_field, values),
        _ => result,
    }
}

/// Each row's place in the order its split's combinations pile and dodge in, or
/// `None` when nothing splits.
///
/// The order is each column's own category order with the first column outermost, so
/// under `color(a) + pattern(b)` every pattern of the first color comes before any row
/// of the second. That is the order [`by_groups`] emits its parts in, which is what
/// keeps a pile, a dodge and the frame they were built from agreeing about which group
/// is first. The ranks are dense over the combinations present, so a single column
/// ranks exactly as its categories do and the one-column case is unchanged.
///
/// Only a column of text takes part; a numeric one is a ramp and splits nothing.
pub fn split_rank(df: &DataFrame, fields: &[&str]) -> Option<Vec<usize>> {
    let cols: Vec<(&Vec<String>, HashMap<String, usize>)> = fields.iter()
        .filter_map(|f| {
            let col = df.str_col(f).filter(|c| !c.is_empty())?;
            let at = crate::data::categories_across(&[df], f).into_iter()
                .enumerate()
                .map(|(i, v)| (v, i))
                .collect();
            Some((col, at))
        })
        .collect();
    if cols.is_empty() {
        return None;
    }
    let n = cols.iter().map(|(c, _)| c.len()).min().unwrap_or(0);
    let keys: Vec<Vec<usize>> = (0..n)
        .map(|i| cols.iter().map(|(c, at)| at.get(&c[i]).copied().unwrap_or(usize::MAX)).collect())
        .collect();
    let mut distinct = keys.clone();
    distinct.sort();
    distinct.dedup();
    Some(keys.iter().map(|k| distinct.binary_search(k).unwrap_or(0)).collect())
}

/// `proportion`, in two dimensions — the same normalizer over a cell frame.
///
/// The plane's counterpart of the pass [`apply`] runs, and it exists so the word
/// means one thing in both readings (Law 6): whatever measured the cells,
/// `proportion` divides that measurement by its total across the whole frame. So
/// `zone * bin * proportion` is the relative-frequency heatmap on the mesh
/// `zone * bin` cuts, and `zone * mean * proportion` reads each cell's mean as a
/// share — the two-dimensional twins of the histogram and the summary bar.
///
/// A tally is *renamed* as it is divided ([`CELL_COUNT`] → [`CELL_SHARE`]), because
/// the legend titles itself from the column and a key reading `count` over a column
/// of fractions is the mislabeling this session existed to remove. A reduction
/// keeps the user's own column name — it is their quantity, rescaled in place.
///
/// Runs **after** the group split recombines, never inside it, which is the whole
/// frame rule [`apply`] follows and for the same reason.
///
/// `reduced` names the column a reduction wrote its answer into, when one measured
/// the cells. It has to be handed in because this frame cannot tell a reduced column
/// from any other number it carries. Until 2026-09-23 it was not, so everything above
/// about the reduction was true of `bar` and false of `zone`: `zone * sum *
/// proportion` drew exactly `zone * sum`, legend and all, and said nothing (§12).
pub fn share_cells(df: &DataFrame, transforms: &[Transform], reduced: Option<&str>) -> DataFrame {
    if !transforms.contains(&Transform::Proportion) { return df.clone() }
    // `count2d` already divided — it is handed `share` directly, being the one
    // reading where the tally and the normalization are one pass over one frame.
    if df.float_col(CELL_SHARE).is_some() { return df.clone() }

    if let Some(counts) = df.float_col(CELL_COUNT) {
        let total: f64 = counts.iter().filter(|v| v.is_finite()).sum();
        if !(total > 0.0) { return df.clone() }
        let shares: Vec<f64> = counts.iter().map(|c| c / total).collect();
        return df.clone().without_col(CELL_COUNT).with_float(CELL_SHARE, shares);
    }
    match reduced {
        Some(field) => normalize_shares(df, field),
        None => df.clone(),
    }
}

/// Divide `out_field` by its own total, so the column reads as shares of one.
fn normalize_shares(df: &DataFrame, out_field: &str) -> DataFrame {
    let Some(vals) = df.float_col(out_field) else { return df.clone() };
    let total: f64 = vals.iter().filter(|v| v.is_finite()).sum();
    if !(total > 0.0) { return df.clone(); }
    let shares: Vec<f64> = vals.iter().map(|v| v / total).collect();
    df.clone().with_float(out_field, shares)
}

// ---------------------------------------------------------------------------
// cumulative — the running total along the measured axis
// ---------------------------------------------------------------------------

/// **A running total has a value at every position, for every group** (ruled
/// 2026-10-14, found reading the chains of three and four). A group with
/// no rows at a position still has a total there: the total so far, or zero before
/// its first row. Without one, `bar * bin * sum * cumulative * stack + color(era)`
/// stood 2007's bar on zero in the last bin, where 1957 had no countries, so the
/// pile's height there was 2007's total alone; counts carried only because `bin`
/// writes an empty bin as a zero count, which a summary of nothing cannot.
///
/// So each group gains a row at each position the frame holds and the group lacks:
/// its key is the position's, its group columns (and any other column constant
/// within the group, such as a panel's or a frame's) are the group's, and every
/// other value is empty, since nothing was measured there. [`cumulate_frame`] then
/// gives it the total so far. `None` when nothing is missing, which is every frame
/// a single group or a full grid of groups makes, so those draw as before. The new
/// rows come after the old, and the frame's declarations are the old frame's, so no
/// category changes its place.
fn carry_positions(df: &DataFrame, key_field: &str, out_field: &str, group_fields: &[&str]) -> Option<DataFrame> {
    if key_field.is_empty() || group_fields.is_empty() {
        return None;
    }
    let n = df.len();
    let groups = split_rank(df, group_fields).filter(|r| r.len() == n)?;
    let num = df.float_col(key_field);
    let txt = df.str_col(key_field);
    let key = |i: usize| -> Option<String> {
        match (num, txt) {
            (Some(k), _) if k[i].is_finite() => Some(format!("{:x}", k[i].to_bits())),
            (_, Some(k)) => Some(k[i].clone()),
            _ => None,
        }
    };
    // Every position, once, with a row that stands at it.
    let mut positions: Vec<(String, usize)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for i in 0..n {
        if let Some(k) = key(i) {
            if seen.insert(k.clone()) { positions.push((k, i)); }
        }
    }
    // Each group's first row, which lends the new rows its group columns, and the
    // positions it already has.
    let mut members: std::collections::BTreeMap<usize, (usize, HashSet<String>)> =
        std::collections::BTreeMap::new();
    for i in 0..n {
        let entry = members.entry(groups[i]).or_insert((i, HashSet::new()));
        if let Some(k) = key(i) { entry.1.insert(k); }
    }
    if members.len() < 2 {
        return None;
    }
    let (mut lend, mut at) = (Vec::new(), Vec::new());
    for (first, have) in members.values() {
        for (k, row) in &positions {
            if !have.contains(k) {
                lend.push(*first);
                at.push(*row);
            }
        }
    }
    if lend.is_empty() {
        return None;
    }
    let m = lend.len();
    let mut extra = df.take_rows(&lend);
    // Constant within every group: kept from the lending row. Anything else was a
    // value of a row that is not there, and is emptied.
    let constant = |name: &str| -> bool {
        let mut first_seen: HashMap<usize, &str> = HashMap::new();
        match df.str_col(name) {
            Some(c) => (0..n).all(|i| *first_seen.entry(groups[i]).or_insert(c[i].as_str()) == c[i].as_str()),
            None => false,
        }
    };
    let names: Vec<String> = df.column_names().map(str::to_string).collect();
    for name in &names {
        if name == key_field {
            continue;
        }
        if df.float_col(name).is_some() {
            extra = extra.with_float(name.as_str(), vec![f64::NAN; m]);
        } else if !constant(name) {
            extra = extra.with_str(name.as_str(), vec![String::new(); m]);
        }
    }
    extra = match (num, txt) {
        (Some(k), _) => extra.with_float(key_field, at.iter().map(|&r| k[r]).collect()),
        (_, Some(k)) => extra.with_str(key_field, at.iter().map(|&r| k[r].clone()).collect()),
        _ => return None,
    };
    debug_assert!(df.float_col(out_field).is_none() || extra.float_col(out_field).is_some());
    Some(DataFrame::vconcat(&[df.clone(), extra]))
}

/// Add each row's measure to the ones before it, within each split, in the order
/// the axis draws its positions, and write the totals to [`CELL_CUMULATIVE`].
///
/// The order is the axis's: ascending for a numeric key, and for a text key the
/// categories' own order (`categories_across`: declared levels, else first
/// appearance), which is the order the axis puts them in. Rows at one position are
/// added in the order they arrived, so a tie draws a riser rather than losing a
/// row. With no key named (a mark with no position axis) the walk is the table's
/// own order. The measure's column is left as it was, each row's own value.
///
/// A missing measure adds nothing, and its row's total is missing too, so the mark
/// leaves that row out as it leaves out any missing value. `share` divides each
/// total by its group's last, so every group ends at 1; a group whose last total
/// is zero keeps its own units, as a pile summing to zero does in [`stack_frame`].
fn cumulate_frame(df: &DataFrame, key_field: &str, out_field: &str, group_fields: &[&str], spec: Option<&CumulativeSpec>) -> DataFrame {
    // The rows from `first_added` on are the ones `carry_positions` gave a group
    // at a position it lacked: a total with nothing measured.
    let carried = carry_positions(df, key_field, out_field, group_fields);
    let first_added = carried.as_ref().map(|_| df.len());
    let df = carried.as_ref().unwrap_or(df);
    let Some(vals) = df.float_col(out_field) else { return df.clone() };
    let n = vals.len();
    let share = spec.is_some_and(|s| s.share.unwrap_or(false));
    let groups = split_rank(df, group_fields).filter(|r| r.len() == n).unwrap_or_else(|| vec![0; n]);
    let mut walk: Vec<usize> = (0..n).collect();
    if !key_field.is_empty() {
        if let Some(k) = df.float_col(key_field) {
            // A missing position sorts last, so the comparison is a total order.
            walk.sort_by(|&a, &b| k[a].partial_cmp(&k[b])
                .unwrap_or_else(|| k[a].is_nan().cmp(&k[b].is_nan())));
        } else if let Some(k) = df.str_col(key_field) {
            let order = crate::data::categories_across(&[df], key_field);
            let rank: HashMap<&str, usize> = order.iter().enumerate()
                .map(|(i, c)| (c.as_str(), i)).collect();
            walk.sort_by_key(|&i| rank.get(k[i].as_str()).copied().unwrap_or(usize::MAX));
        }
    }
    let mut running: HashMap<usize, f64> = HashMap::new();
    let mut totals = vec![f64::NAN; n];
    let mut before = vec![f64::NAN; n];
    // Each group's last row along the axis, in the order groups first appear: the
    // row a closing total copies, so a facet's or a frame's key holds on it.
    let mut last_row: Vec<(usize, usize)> = Vec::new();
    for i in walk {
        let added = first_added.is_some_and(|f| i >= f);
        if !vals[i].is_finite() && !added { continue }
        let total = running.entry(groups[i]).or_insert(0.0);
        before[i] = *total;
        if vals[i].is_finite() { *total += vals[i]; }
        totals[i] = *total;
        match last_row.iter_mut().find(|(g, _)| *g == groups[i]) {
            Some(slot) => slot.1 = i,
            None => last_row.push((groups[i], i)),
        }
    }
    if share {
        for i in 0..n {
            if let Some(last) = running.get(&groups[i]).filter(|l| l.abs() > 1e-12) {
                totals[i] /= last;
                before[i] /= last;
            }
        }
    }
    // **`start_from = "previous"` draws each row from the total before it** (spec §5,
    // 2026-11-06): the foot goes where a stacked bar's and a stacked label's foot
    // goes, so the bar, the label and the axis read it as they read a pile.
    let from_previous = spec.is_some_and(|s| s.from_previous());
    let mut out = df.clone().with_float(CELL_CUMULATIVE, totals);
    if from_previous {
        out = out.with_float(STACK_BASE, before);
    }
    // **`direction` says whether each row raised the total or lowered it**, written
    // beside it as `count` is beside a tally, unless the table has a column of that
    // name, which is the table's. A zero, or a row that measured nothing, counts as
    // an increase: its bar has no length, so nothing is drawn in that color.
    if df.str_col(DIRECTION).is_none() && df.float_col(DIRECTION).is_none() {
        let direction = vals.iter()
            .map(|v| DIRECTIONS[usize::from(v.is_finite() && *v < 0.0)].to_string())
            .collect();
        out = out.with_levels(DIRECTION, direction, DIRECTIONS.iter().map(|d| d.to_string()).collect());
    }
    // **`total = true` closes the waterfall** (spec §5, 2026-11-06): one more row in
    // each group, in a category named `total` after the last one, from zero to the
    // group's final total. It copies the group's last row, so a facet's or a frame's
    // key holds on it, and its measure is the total, so `label(amount)` prints it.
    // A category needs a text axis; `legality::check_total` refuses a number.
    let closes = from_previous && spec.is_some_and(|s| s.closes());
    if closes && df.str_col(key_field).is_some() && !last_row.is_empty() {
        let rows: Vec<usize> = last_row.iter().map(|(_, i)| *i).collect();
        let finals: Vec<f64> = rows.iter().map(|&i| totals_at(&out, i)).collect();
        let m = rows.len();
        let mut extra = out.take_rows(&rows)
            .with_str(key_field, vec![TOTAL_CATEGORY.to_string(); m])
            .with_float(out_field, finals.clone())
            .with_float(CELL_CUMULATIVE, finals)
            .with_float(STACK_BASE, vec![0.0; m]);
        if extra.str_col(DIRECTION).is_some() && df.str_col(DIRECTION).is_none() {
            extra = extra.with_levels(DIRECTION, vec![DIRECTIONS[2].to_string(); m],
                                      DIRECTIONS.iter().map(|d| d.to_string()).collect());
        }
        out = DataFrame::vconcat(&[out, extra]);
    }
    out
}

/// The running total written at row `i`, the closing bar's height.
fn totals_at(df: &DataFrame, i: usize) -> f64 {
    df.float_col(CELL_CUMULATIVE).and_then(|t| t.get(i).copied()).unwrap_or(f64::NAN)
}

// ---------------------------------------------------------------------------
// direction — whether each row raised a running total or lowered it
// ---------------------------------------------------------------------------

/// The column `cumulative` writes beside the total, naming each row an increase or
/// a decrease of it, so `color(direction)` colors a waterfall's bars by their sign
/// without the table holding a column made for the plot.
pub const DIRECTION: &str = "direction";
/// The values of [`DIRECTION`], in the order a legend lists them: `total` names
/// the bar `cumulative(total = true)` adds.
pub const DIRECTIONS: [&str; 3] = ["increase", "decrease", "total"];
/// The category the closing bar of a waterfall is drawn in.
pub const TOTAL_CATEGORY: &str = "total";

// ---------------------------------------------------------------------------
// stack — the cross-group offset that piles marks along the measure axis
// ---------------------------------------------------------------------------

/// Pile the `color`/`group` split along the measure axis: rewrite `out_field` so
/// each element holds its cumulative **top**, and add a `stack_base` column with
/// its cumulative **bottom**. A `bar`/`area` element then spans `[stack_base,
/// out_field]` instead of `[0, value]`, and the axis — reading `out_field` — sees
/// the stacked total with no special plumbing (the same trick `range` uses to put
/// its extents on the ordinary y-domain).
///
/// The stacking order is category order (`categories_across`), so the first group
/// sits at the bottom and the legend reads bottom-to-top. The baseline is computed
/// directly — the sum of `out_field` over every row that shares this element's
/// position **and** belongs to an earlier group — rather than by trusting the row
/// order, so it is correct however the upstream statistic happened to emit its
/// rows. Expects one value per (position, group), the way the rest of the engine
/// treats pre-summarized data; feed it `bar * count * stack` or `area * sum * stack`
/// when the raw table has several rows per cell.
///
/// **`stack(share = true)` fills every pile to 1** — the 100% stacked bar. Each
/// element is divided by the total of the pile it sits in *before* the piling runs,
/// so the cumulative arithmetic below is untouched and every slot tops out at
/// exactly 1. It is a parameter here rather than a second normalizer beside
/// `proportion` because it divides by the **slot's** total where `proportion`
/// divides by the **frame's**, and because it composes with any measurement: a share
/// of summed revenue is `bar * sum * stack(share = true)`, which no reading of
/// `proportion` can say (spec §5, and [`crate::ir::StackSpec`]).
///
/// A pile summing to zero is left alone rather than divided — with nothing in the
/// slot there is no composition to show, and the alternative is a column of NaN.
fn stack_frame(df: &DataFrame, key_field: &str, out_field: &str, group_fields: &[&str], spec: Option<&StackSpec>) -> DataFrame {
    let Some(outs) = df.float_col(out_field) else { return df.clone() };
    let n = outs.len();
    let share = spec.is_some_and(|s| s.share.unwrap_or(false));

    // With no split there is nothing to pile: every element sits on zero, which is
    // exactly what an un-stacked bar/area already does. Emit a zero baseline so the
    // renderer's stacked path is a no-op rather than a special case.
    //
    // A pile's order is its split's combination order (`split_rank`), so a pile split
    // by `color` and `pattern` stacks every pattern of one color before the next.
    //
    // **A centered pile of one still moves** (2026-11-06): with no split each position
    // holds one element, and `"center"` hangs it so its middle is at zero. That is the
    // funnel, `bar * sum * stack(baseline = "center") + y(stage)`, drawn from a plain
    // table where it once needed `-n/2` and `n/2` computed in the host. Every row ranks
    // first, so each pile is its one row and `baseline_shift` centers it.
    let centered = spec.and_then(|s| s.baseline.as_deref()) == Some("center");
    let ranks = match split_rank(df, group_fields) {
        Some(r) => r,
        None if centered => vec![0; n],
        None => return df.clone().with_float(STACK_BASE, vec![0.0; n]),
    };

    // Two elements share a position when their key columns match — string equality
    // for a categorical axis, a tolerance compare for a numeric one.
    let key_str = df.str_col(key_field);
    let key_num = df.float_col(key_field);
    let same_pos = |a: usize, b: usize| -> bool {
        // No key column *named* at all: the mark has no position axis, so every
        // element is in the one slot and the whole split piles into a single column
        // (the share-of-total bar, and the pie once the plane is bent — spec §15).
        //
        // Asked *before* the columns are consulted, and that order is the whole
        // point: a synthesizing transform with no `y()` writes its output under the
        // empty name too, so a lookup of `""` here finds the *counts* and reads
        // them as positions — which silently unstacked the pie until this was
        // moved up. A key that is named but absent is a different thing, a missing
        // column, already refused by `legality`.
        if key_field.is_empty() { return true; }
        if let Some(k) = key_str { return k[a] == k[b]; }
        if let Some(k) = key_num { return (k[a] - k[b]).abs() < 1e-9; }
        a == b
    };

    // `share` rescales each element to its own pile's total *before* the piling, so
    // the cumulative arithmetic below never learns the difference and every slot
    // tops out at 1. Dividing here rather than after is what keeps `stack_base`
    // right: a foot is a sum of tops, so scaling the tops scales the feet with them.
    let owned;
    let outs: &[f64] = if share {
        let totals: Vec<f64> = (0..n)
            .map(|i| (0..n).filter(|&j| same_pos(i, j)).map(|j| outs[j]).sum())
            .collect();
        owned = (0..n)
            .map(|i| if totals[i].abs() > 1e-12 { outs[i] / totals[i] } else { outs[i] })
            .collect::<Vec<f64>>();
        &owned
    } else {
        outs
    };

    if ranks.len() < n {
        return df.clone().with_float(STACK_BASE, vec![0.0; n]);
    }
    let mut base = vec![0.0; n];
    let mut top = vec![0.0; n];
    for i in 0..n {
        let ri = ranks[i];
        // The foot: everything at this position that stacks below this group.
        let below: f64 = (0..n)
            .filter(|&j| j != i && same_pos(i, j) && ranks[j] < ri)
            .map(|j| outs[j])
            .sum();
        base[i] = below;
        top[i] = below + outs[i];
    }

    // **Where the pile hangs** — the other free choice, once the heights are fixed
    // (spec §5, [`crate::ir::StackSpec`]). Applied as one subtraction per position to
    // *both* the foot and the top, which is the whole of it: displacing a pile moves
    // it bodily and never changes a band's thickness, so every reading the plot
    // supports is untouched and only the origin is spent.
    let mut piles = positions_in_order(df, key_field, n);
    // Sorted bottom band first, so a pile can be read as a stack and — the part that
    // matters for `"wiggle"` — the same group can be found at the next position by its
    // rank rather than by where the table happened to put its row.
    for rows in piles.iter_mut() {
        rows.sort_by_key(|&i| ranks[i]);
    }
    if let Some(shift) = baseline_shift(spec, &piles, &ranks, &base, &top) {
        for i in 0..n {
            base[i] -= shift[i];
            top[i] -= shift[i];
        }
    }

    df.clone().with_float(out_field, top).with_float(STACK_BASE, base)
}

/// **A pile in the cube stands in a cell of the floor** (ruled 2026-11-29). Flat,
/// `stack` piles the groups that share one position; in the cube a bar's position
/// is a *pair*, the cell its footprint covers, and it measures along `z`. So the
/// pile is the same arithmetic with the cell as its key:
/// each group's foot is the summed height of the groups below it in that cell,
/// written to [`STACK_BASE`], and its top goes back into the measure column, which
/// is what the `z` axis is fitted from. Nothing moves sideways inside the cell,
/// which is why this one of the three collision modifiers could be built and
/// `dodge` and `jitter`, which would have to choose a floor direction, are not.
///
/// A cell is named by what places it: a category by its name, a cut axis by the
/// cell's near edge, which `bin` publishes ([`CELL_START`], [`CELL_LOWER`]).
pub fn stack_cells(
    df: &DataFrame, x_field: &str, y_field: &str, out_field: &str,
    group_fields: &[&str], spec: Option<&StackSpec>,
) -> DataFrame {
    const KEY: &str = "\u{1f}cell";
    let part = |edge: &str, field: &str, i: usize| -> String {
        if let Some(c) = df.float_col(edge) { return format!("{:e}", c[i]); }
        if let Some(c) = df.str_col(field) { return c[i].clone(); }
        if let Some(c) = df.float_col(field) { return format!("{:e}", c[i]); }
        String::new()
    };
    let keys: Vec<String> = (0..df.len())
        .map(|i| format!("{}\u{1f}{}", part(CELL_START, x_field, i), part(CELL_LOWER, y_field, i)))
        .collect();
    let fields: Vec<&str> = group_fields.iter().copied()
        .filter(|g| df.str_col(g).is_some_and(|c| !c.is_empty()))
        .collect();
    stack_frame(&df.clone().with_str(KEY, keys), KEY, out_field, &fields, spec).without_col(KEY)
}

/// The distinct positions a pile can stand at, **in the order they are drawn** —
/// which is what a displaced baseline has to walk, since `"wiggle"` carries a running
/// offset from one position to the next.
///
/// Row order for a categorical key (the axis's own order, `categories_across`), and
/// ascending for a numeric one. Returned as one representative row index per position
/// so the caller can read any column at that position without a second lookup.
fn positions_in_order(df: &DataFrame, key_field: &str, n: usize) -> Vec<Vec<usize>> {
    // No key named: one pile holding everything (the share-of-total bar, and the pie).
    if key_field.is_empty() {
        return vec![(0..n).collect()];
    }
    let mut groups: Vec<(Option<f64>, String, Vec<usize>)> = Vec::new();
    for i in 0..n {
        let (num, name) = match (df.float_col(key_field), df.str_col(key_field)) {
            (Some(k), _) => (Some(k[i]), String::new()),
            (_, Some(k)) => (None, k[i].clone()),
            _ => (Some(i as f64), String::new()),
        };
        match groups.iter_mut().find(|(gn, gs, _)| match (gn, num) {
            (Some(a), Some(b)) => (a - &b).abs() < 1e-9,
            _ => *gs == name,
        }) {
            Some((_, _, rows)) => rows.push(i),
            None => groups.push((num, name, vec![i])),
        }
    }
    // A numeric key is a *position*, so it is walked left to right whatever order the
    // table happened to hold. A categorical key has no between, and its order is the
    // axis's, which is the order the rows arrived in.
    if groups.iter().all(|(n, _, _)| n.is_some()) {
        groups.sort_by(|a, b| a.0.unwrap().partial_cmp(&b.0.unwrap()).unwrap_or(std::cmp::Ordering::Equal));
    }
    groups.into_iter().map(|(_, _, rows)| rows).collect()
}

/// How far to lower each row, per `stack(baseline = )`. `None` for the default, so the
/// plain stacked bar does no arithmetic it did not do before.
///
/// **`"center"`** hangs every pile so its midpoint is at zero: subtract half the pile's
/// own total, one position at a time, nothing carried between them. That is the
/// ThemeRiver, and it is the *symmetric* layout rather than the streamgraph — a
/// distinction worth keeping, because the readability result that motivates this
/// parameter found the streamgraph better than both the floor and the ThemeRiver.
///
/// **`"wiggle"`** chooses the foot that leaves the bands as flat as it can: Byron and
/// Wattenberg's weighted-wiggle layout, the one a streamgraph means. Walking positions
/// left to right, the baseline moves by the *thickness-weighted mean* of how far each
/// band's own middle would otherwise travel — so a thick band, which the eye reads
/// first, is the one held steadiest, and thin bands absorb the movement. There is no
/// optimizer here: the minimizing offset has a closed form at each step, which is why
/// the whole layout is one pass.
fn baseline_shift(
    spec: Option<&StackSpec>,
    piles: &[Vec<usize>],
    ranks: &[usize],
    base: &[f64],
    top: &[f64],
) -> Option<Vec<f64>> {
    let kind = spec.and_then(|s| s.baseline.as_deref()).unwrap_or("zero");
    if kind == "zero" {
        return None;
    }
    let mut shift = vec![0.0; base.len()];
    // A band's own height, which is what it had before the cumulative sum went through
    // it. Read back rather than carried, so this function needs only the two arrays the
    // pile is already described by.
    let thick = |i: usize| top[i] - base[i];

    if kind == "center" {
        for rows in piles {
            // The pile's total is the sum of its bands. Taken as a sum rather than as
            // the last band's top so a pile the caller handed us out of order, or one
            // with a group missing, still centers on what it actually contains.
            let total: f64 = rows.iter().map(|&i| thick(i)).sum();
            for &i in rows { shift[i] = total / 2.0; }
        }
        return Some(shift);
    }

    // `"wiggle"` — Byron and Wattenberg's weighted-wiggle baseline, one pass. `foot` is
    // where the bottom band stands, carried from the previous position; each step moves
    // it by the thickness-weighted mean of how far the bands would otherwise travel, so
    // the thick bands (the ones the eye reads first) are the ones held steadiest.
    let mut foot = 0.0;
    for (p, rows) in piles.iter().enumerate() {
        if p > 0 {
            // The previous pile by *rank*, never by row order: a group's row can sit
            // anywhere in the table, and a group absent at one position must not slide
            // the whole pairing by one.
            let prev = &piles[p - 1];
            let was = |r: usize| prev.iter().find(|&&j| ranks[j] == r).map_or(0.0, |&j| thick(j));
            let (mut num, mut den) = (0.0, 0.0);
            let mut below = 0.0; // how far everything under this band has already moved
            for &i in rows {
                let t = thick(i);
                let grew = t - was(ranks[i]);
                // This band's own middle travels by half its own growth, on top of
                // every change stacked beneath it, which pushes it bodily.
                num += (below + grew / 2.0) * t;
                den += t;
                below += grew;
            }
            if den.abs() > 1e-12 {
                foot -= num / den;
            }
        }
        for &i in rows { shift[i] = -foot; }
    }
    Some(shift)
}

/// Spend a stacked span on *glyphs* instead of on length — the dot plot (spec §5).
///
/// `stack` hands every element the same thing whatever mark draws it: the span
/// `[stack_base, out_field]` along the measure axis. Each mark then draws that span
/// as its own geometry, and the marks divide by whether they can *stretch*. A bar
/// fills the span; an area fills it across x; a **point** cannot stretch, so it
/// spends the span on how many glyphs there are — one per unit of it. A row that
/// counted seven observations becomes seven rows at `base + 1 ..= base + 7`, and
/// the top one lands exactly where the un-piled `point * bin` drew its single
/// summary dot, with the pile filled in beneath.
///
/// **A row-level rewrite, not a render-stage one**, for the reason `stack` itself is
/// (see [`stack_frame`]): the pile reaches *down* to its foot, so it moves the
/// measure domain, and a renderer that expanded the glyphs on its own would draw
/// dots the axis had never heard of. Built render-side first, and that is exactly
/// what happened — `point * count * stack` on three categories counting 5, 3 and 7
/// put its bottom two dots below a y axis that started at 3, clipping them in
/// silence.
///
/// The unit is one row, which is why `legality::check_stack` requires a transform
/// that counts rows before it will accept `point * stack`: a pile of 3.7 dots means
/// nothing, so a mean or a proportion is refused there rather than rounded here.
pub fn pile(df: &DataFrame, out_field: &str) -> DataFrame {
    let Some(tops) = df.float_col(out_field) else { return df.clone() };
    let n = tops.len();
    let feet: Vec<f64> = match df.float_col(STACK_BASE) {
        Some(b) => (0..n).map(|i| b.get(i).copied().unwrap_or(0.0)).collect(),
        None    => vec![0.0; n],
    };
    // How many glyphs each row is worth, and where each of them sits. A count is a
    // whole number by construction, so rounding only undoes float arithmetic.
    let times: Vec<usize> = (0..n)
        .map(|i| {
            let (foot, top) = (feet[i], tops[i]);
            if !foot.is_finite() || !top.is_finite() { return 0 }
            (top - foot).round().max(0.0) as usize
        })
        .collect();
    let mut rungs: Vec<f64> = Vec::with_capacity(times.iter().sum());
    for (i, &k) in times.iter().enumerate() {
        rungs.extend((1..=k).map(|r| feet[i] + r as f64));
    }
    df.repeat_rows(&times).with_float(out_field, rungs)
}

/// Run the transform sequence separately inside each group of `group_field`,
/// then stack the results back into one frame tagged with the group.
#[allow(clippy::too_many_arguments)]
fn apply_grouped(
    df: &DataFrame,
    transforms: &[Transform],
    key_field: &str,
    out_field: &str,
    bin_spec: Option<&BinSpec>,
    cut: Option<&BinLayout>,
    density_spec: Option<&DensitySpec>,
    range_spec: Option<&RangeSpec>,
    conf_spec: Option<&ConfidenceSpec>,
    dev_spec: Option<&DeviationSpec>,
    q_spec: Option<&QuantileSpec>,
    box_spec: Option<&BoxSpec>,
    bounds_spec: Option<&BoundsSpec>,
    fit_spec: Option<&FitSpec>,
    group_fields: &[&str],
) -> DataFrame {
    // Bin edges are shared across the groups, or overlaid histograms would not
    // line up — the layout is computed once from every row, then each group
    // counts *its* rows into those fixed bins. No other statistic needs a shared
    // frame: a per-group mean or density stands on its own rows alone.
    //
    // A cut the caller already resolved wins, because it was resolved from *more*
    // rows than these: `df` here is one panel, and a facet shares its cut across
    // panels the same way it shares its scale (spec §11). Both splits then land on
    // the one lattice — a `color` split inside a `facet` gives every species in
    // every panel the same edges, which is the composition Law 1 promised and
    // neither split has to know about the other to keep.
    let shared = if transforms.iter().any(|t| *t == Transform::Bin) {
        cut.copied().or_else(|| df.float_col(key_field).and_then(|xs| bin_layout(xs, bin_spec)))
    } else {
        None
    };

    by_groups(df, group_fields, &|sub: &DataFrame| {
        apply_seq(sub, transforms, key_field, out_field, bin_spec, density_spec, range_spec, conf_spec, dev_spec, q_spec, box_spec, bounds_spec, fit_spec, shared.as_ref())
    })
}

#[allow(clippy::too_many_arguments)]
fn apply_seq(
    df: &DataFrame,
    transforms: &[Transform],
    key_field: &str,
    out_field: &str,
    bin_spec: Option<&BinSpec>,
    density_spec: Option<&DensitySpec>,
    range_spec: Option<&RangeSpec>,
    conf_spec: Option<&ConfidenceSpec>,
    dev_spec: Option<&DeviationSpec>,
    q_spec: Option<&QuantileSpec>,
    box_spec: Option<&BoxSpec>,
    bounds_spec: Option<&BoundsSpec>,
    fit_spec: Option<&FitSpec>,
    layout: Option<&BinLayout>,
) -> DataFrame {
    // **A cut is an extent description, and the tally was never `bin`'s to keep**
    // (spec §5). When something else in the sequence was handed a column to measure,
    // `bin` supplies only the cells: it rewrites the key to its cell's center and
    // keeps every row, so whatever measures next groups by the cut exactly as it
    // would group by categorical slots. Running the tally first is what silently
    // dropped the statistic — `bin` overwrote the named column with counts, and the
    // reduction then averaged one count per bin and gave it back unchanged, leaving
    // a histogram under an axis labeled for the column nobody had read.
    // **The cut runs first wherever it was written**, which is not this rule going
    // soft on order but the one ordering the rule allows: a cell has to *exist*
    // before anything can be measured in it, so an extent description is prior to a
    // measurement rather than earlier in a queue. `bar * mean * bin` therefore draws
    // what `bar * bin * mean` draws, and the two-dimensional reading already worked
    // this way — `render::svg` dispatches on which transforms are present, never on their
    // order — so this is the two readings agreeing rather than a new liberty. Left
    // alone, the reversed spelling aggregated the raw rows into their own groups and
    // then cut *that*, drawing 1704 overlapping bars at ten positions.
    //
    // **This used to be a second code path, and that is what made it wrong.** The cut
    // ran in a `fold` of its own that filtered out `Bin` and nothing else, so the
    // `proportion` guard below — the twin loop's, six lines away — never applied to a
    // binned frame. `proportion` is `count` when it has nothing to rescale, so on the
    // hoisted path it re-tallied the frame the cut had just built: `bar * bin *
    // proportion * mean` threw the mean away and drew the histogram, and `bar * bin *
    // mean * proportion` computed the mean, overwrote it with a tally of one row per
    // cell, and drew every non-empty cell at 1/k — ten identical bars. Neither
    // spelling was a reading of anything, which is why this is one loop now: a guard
    // that holds on one path and not its twin is not a guard.
    let cut_first = transforms.contains(&Transform::Bin) && measures_a_column(transforms);

    // `proportion` makes the tally only when nothing else measured. It is a
    // **normalizer** (spec §5): its job is the division `apply` runs over the
    // recombined frame, and the tally is what it falls back to when there is no
    // measurement to rescale — which is every sentence that spells it alone, and so
    // is why the class change is invisible to `bar * proportion + x(<category>)`.
    // Composed with a statistic it steps aside here and lets that statistic write
    // `out_field`: `bar * bin * proportion` is `bin`'s own tally as shares (the
    // relative-frequency histogram, empty cells included, on the mesh `bar * bin`
    // cuts), and `bar * sum * proportion + y(<column>)` is each slot's summed
    // column as a share of the total.
    let measured = measures_beside_share(transforms);
    // A density over bins skips its kernel and divides the tally below.
    let over_bins = density_over_bins(transforms);
    let mut current = if cut_first {
        bin_cut(df, key_field, bin_spec, layout)
    } else {
        df.clone()
    };
    for t in transforms {
        // The cut already ran, above, wherever it was written.
        if cut_first && *t == Transform::Bin { continue }
        if *t == Transform::Proportion && measured { continue }
        if *t == Transform::Density && over_bins { continue }
        current = apply_one(&current, t, key_field, out_field, bin_spec, density_spec, range_spec, conf_spec, dev_spec, q_spec, box_spec, bounds_spec, fit_spec, layout);
    }
    if over_bins {
        // The same cut `bin` made: the shared one when the caller resolved it, or
        // the one `bin` derived from these rows.
        let cut = layout.copied()
            .or_else(|| df.float_col(key_field).and_then(|xs| bin_layout(xs, bin_spec)));
        if let Some(l) = cut {
            current = tally_as_density(&current, out_field, l.step);
        }
    }
    current
}

/// **A histogram drawn as a density** (ruled 2026-12-02): each cell's tally divided
/// by (the rows tallied × the cell's size), so the cells have an area of 1, as a
/// kernel estimate's curve does.
///
/// Within one group, since [`apply_seq`] and the 2-D dispatch call it once per
/// group, for the reason a kernel estimate is per group: each group's bars then sit
/// under that group's curve. `proportion` divides by the whole frame instead, which
/// is a different word with a different meaning. An empty frame, or one that
/// tallied no rows, is returned as it came.
fn tally_as_density(df: &DataFrame, field: &str, cell_size: f64) -> DataFrame {
    let Some(counts) = df.float_col(field) else { return df.clone() };
    let rows: f64 = counts.iter().filter(|v| v.is_finite()).sum();
    if !(rows > 0.0) || !(cell_size > 0.0) { return df.clone() }
    let heights: Vec<f64> = counts.iter().map(|c| c / (rows * cell_size)).collect();
    df.clone().with_float(field, heights)
}

/// Does `density` read bins rather than a kernel window?
///
/// True when the chain cuts with `bin` and nothing else was handed a column to
/// measure: then `density` divides the tally into rows per unit of the axis
/// ([`tally_as_density`]). `bin * density * mean` is refused upstream
/// (`legality::check_density_over_bins`), so the second condition only keeps a
/// strict-off chain from dividing a mean.
pub fn density_over_bins(transforms: &[Transform]) -> bool {
    transforms.contains(&Transform::Bin) && transforms.contains(&Transform::Density)
        && !measures_a_column(transforms)
}

/// Is this chain's `density` the kernel estimate, a curve with a window of its own?
///
/// The reading every density check and every kernel setting is about. Over bins
/// ([`density_over_bins`]) there is no window, no bandwidth and no curve.
pub fn kernel_density(transforms: &[Transform]) -> bool {
    transforms.contains(&Transform::Density) && !transforms.contains(&Transform::Bin)
}

/// Did some transform other than `proportion` make a measurement, so `proportion`
/// has something to rescale rather than a tally to make first?
///
/// The predicate that makes `proportion` a normalizer rather than a fifth
/// synthesizing transform (spec §5). `density`, `smooth` and the pair transforms
/// are deliberately absent: `legality::check_share_composition` refuses `proportion`
/// against all of them upstream, so naming them here would describe a state the
/// engine never reaches.
pub fn measures_beside_share(transforms: &[Transform]) -> bool {
    transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Count))
        || has_reduction(transforms)
}

/// Was some transform in this sequence handed a column to measure?
///
/// The question that decides who owns a composed measurement (spec §5). The five
/// value statistics reduce a named column to one number and the pair transforms
/// reduce it to two; either way the *user* named it, which is what makes the
/// measurement theirs and leaves `bin` with only its cut to contribute. `smooth` is
/// deliberately absent: it fits a curve rather than measuring cells, and the
/// composition rule refuses it upstream.
///
/// **Read off [`jobs`] rather than assembled here**, which is how `bounds` joined on
/// 2026-07-31. It had been missing, because the list was built from
/// [`reduces_column`] and [`pairs_a_column`] and the second deliberately excludes
/// `bounds` — for a good reason of its own (`bounds` names the pair instead of
/// computing it, so a cell has nothing to reduce) that was never a reason to leave it
/// out of *this* question. The cost was `line * bin * bounds`: the cut was not
/// hoisted, so written order ran the tallying `bin` first, which rebuilt the frame
/// and destroyed the two columns `bounds` was about to read, and the plot came out a
/// histogram. Reversed, it came out something else. One list, one answer.
pub fn measures_a_column(transforms: &[Transform]) -> bool {
    transforms.iter().any(|t| jobs(t, JobContext::default()).reads_a_column)
}

/// **A statistic's result turned into a share**: `sum * proportion`, `mean *
/// proportion` and their kin (ruled 2026-10-11, the consistency audit's F2). The
/// share is rescaled in place in the column the statistic read, and it is also
/// written under [`CELL_SHARE`], the name `proportion` writes after a tally, so
/// `label(proportion)` reads it here as it does after `count`, and the measure is
/// titled for the share rather than for the column it was made from. A partition
/// divides its own extents (`partition_shares`) and is not this.
pub fn shares_a_statistic(transforms: &[Transform]) -> bool {
    transforms.contains(&Transform::Proportion)
        && measures_a_column(transforms)
        && !transforms.iter().any(|t| matches!(t,
            Transform::Partition | Transform::Flow | Transform::Layout | Transform::Cluster))
}

/// Does this layer run a **total** along its axis (`cumulative`, spec §5)? Its
/// measure is then drawn from [`CELL_CUMULATIVE`], and its categories have to be
/// walked in the order the axis draws them.
pub fn accumulates(transforms: &[Transform]) -> bool {
    transforms.contains(&Transform::Cumulative)
}

// ---------------------------------------------------------------------------
// Jobs — what a transform is *for*, and why two of a kind cannot compose
// ---------------------------------------------------------------------------

/// The four **jobs** a transform can do (spec §5).
///
/// Every transform in the kernel fills at least one of these, and two transforms
/// filling the same one contradict: the frame holds one answer per cell, so the
/// engine would have to discard one of them. That is the rule the whole family of
/// composition refusals derives from, and it was written three times by hand — once
/// per transform family — before it was written once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// **Where the cells are.** `bin` cuts an axis into bands; `bounds` names their
    /// sides from columns you already have; `partition` carves a rectangle into a
    /// hierarchy. Its default filler is the positions themselves — a categorical
    /// axis owns one slot per category and needs no transform to say so.
    Extent,
    /// **What is in them.** The tally, the reduction, the fitted curve, the pair.
    /// Its default filler is the tally, which is what lets `proportion` stand alone.
    Measure,
    /// **What scale the answer is read on.** `proportion` divides a measurement into
    /// shares of the whole; `stack(share = TRUE)` divides it into shares of its pile.
    Scale,
    /// **Where the marks sit** once everything above is settled. `dodge` puts
    /// colliding groups side by side, `stack` piles them, `jitter` scatters them
    /// inside their slot.
    Position,
}

/// What the mark and its settings contribute to reading a transform's job.
///
/// Two transforms answer differently depending on their surroundings, and both
/// answers are facts about the frame rather than about the mark, so they arrive as
/// plain bits rather than as a `Mark`. Keeping marks out of this module is the same
/// discipline that makes [`apply`] take `key_field`/`out_field` instead of working
/// out which axis is which.
#[derive(Debug, Clone, Copy, Default)]
pub struct JobContext {
    /// Does the mark carry its measurement on `color` rather than on an axis?
    ///
    /// A `zone` has no measure axis, so its `bounds(start, end)` names the sides of a
    /// rectangle — an extent. Every other mark reads `bounds(lower, upper)` as the
    /// low/high pair on the measure axis — a measurement. `legality::has_no_measure_axis`
    /// is the caller that answers this.
    pub measures_by_color: bool,
    /// Was `stack` given `share = TRUE`?
    ///
    /// A plain `stack` only piles, which is a position. A sharing one divides each
    /// element by its own pile's total first, which is a scale — and that is why
    /// `proportion` beside it is two divisions that cancel.
    pub stack_shares: bool,
    /// Does the chain cut an axis, with `bin`?
    ///
    /// Set by [`job_conflict`] from the chain itself, so no caller can disagree with
    /// it. A cut changes `density`'s job: with bins to read it estimates nothing of
    /// its own, and only rescales the tally ([`density_over_bins`]).
    pub cut: bool,
}

/// Which jobs one transform fills, and on what terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Jobs {
    /// Does it say where the cells are?
    pub extent: bool,
    /// Does it say what is in them?
    pub measure: bool,
    /// Was that measurement made from a column the **caller** named?
    ///
    /// The distinction [`Job::Measure`] turns on. `mean` was handed `life` and reduces
    /// it; `count` was handed nothing and tallies rows. Only the first kind can take
    /// the measure job over from `bin`, which is why `bar * bin * mean` composes and
    /// `bar * bin * count` does not.
    pub reads_a_column: bool,
    /// Does it **reduce** that column to an answer for each cell?
    ///
    /// What `bin` actually needs before it can hand over its tally, and narrower than
    /// [`Jobs::reads_a_column`]. `mean` and `range` each reduce the rows in a cell to
    /// one answer. `bounds` reads two columns and reduces nothing: it draws each row's
    /// own low and high. Until 2026-10-13 `bin` stepped aside for anything that read
    /// a column, so `line * bin * bounds` put every row's pair at its bin's center,
    /// on an axis still titled `Count`.
    pub reduces: bool,
    /// Does it hand the measure job over when something else was handed a column?
    ///
    /// True of `bin` alone. A cut *has* to describe an extent and only *happens* to
    /// tally, so the tally is the half it can give up; every other transform that
    /// measures was written to measure and has nothing to give.
    pub yields_measure: bool,
    /// Does it say what scale the answer is read on?
    pub scale: bool,
    /// Does it say where the marks sit?
    pub position: bool,
}

/// Which jobs this transform fills, given what the mark and settings contribute.
///
/// The single table the composition rule reads. Adding a transform without adding a
/// row here is caught by `every_transform_has_a_job`, on the same reasoning as
/// `legality::every_mark_channel_pair_has_a_rule`: a transform that arrives jobless
/// composes silently with everything, which is exactly how `range`, `confidence`,
/// `bounds` and the three collision modifiers spent the project's life outside every
/// composition check.
pub fn jobs(t: &Transform, ctx: JobContext) -> Jobs {
    let measure = |reads_a_column| Jobs { measure: true, reads_a_column, ..Jobs::default() };
    let reduce = Jobs { measure: true, reads_a_column: true, reduces: true, ..Jobs::default() };
    match t {
        // Cuts the axis into cells, and tallies them only because it can. The tally
        // is the half it yields — see [`bin_cut`], which is that yield in code.
        Transform::Bin => Jobs {
            extent: true, measure: true, yields_measure: true, ..Jobs::default()
        },
        // Fits a curve through the rows. The window it fits over is its own extent,
        // and the fit is its own measurement, and it can give up neither: a curve
        // sampled at somebody else's cells is not the curve.
        Transform::Smooth | Transform::SmoothBand | Transform::Straight
        | Transform::StraightBand => Jobs {
            extent: true, measure: true, ..Jobs::default()
        },
        // **Over bins, a density is a scale** (ruled 2026-12-02). `density` says how
        // densely the rows lie along the axis: rows per unit, with an area of 1.
        // Alone, a kernel window decides which rows are near a point, so the window is
        // its extent and the estimate its measurement. After `bin`, the bins decide
        // it, and each bin's tally divided by (rows × the bin's width) is the same
        // quantity: the histogram as a density. That reading cuts nothing and counts
        // nothing, so it fills the job `proportion` fills, and two rescalings of one
        // tally still collide.
        Transform::Density => if ctx.cut {
            Jobs { scale: true, ..Jobs::default() }
        } else {
            Jobs { extent: true, measure: true, ..Jobs::default() }
        },
        // The field's grid is its extent and the level each line was cut at its
        // measurement, as for a density in two dimensions; the difference is that the
        // field was handed a column rather than estimated, which is the half that
        // `reads_a_column` records. It reduces nothing (every row is one sample of the
        // field), so a cut never hands it the tally: `bin * contour` collides, and so
        // does `density * contour`, two fields for one set of lines.
        Transform::Contour => Jobs { extent: true, measure: true, reads_a_column: true, ..Jobs::default() },
        // Carves one rectangle into a hierarchy of them, and measures each node.
        Transform::Partition => Jobs { extent: true, measure: true, ..Jobs::default() },
        // Lays out the whole diagram — slots, stacks, and the bands between them —
        // so it holds every job at once and composes with nothing. Deliberately
        // wider than `partition`'s claim: `flow * proportion` may one day divide
        // the measure axis into shares the way `partition * proportion` does, but
        // until that is built the refusal is honest and a relaxation is cheap,
        // where a composition that silently does nothing is §12's forbidden drop.
        Transform::Flow => Jobs {
            extent: true, measure: true, scale: true, position: true,
            ..Jobs::default()
        },
        // The graph layout holds every job for `flow`'s reason: it places its
        // own marks, measures nothing a caller could rename, and composes with
        // no other computation until a relaxation is argued for.
        Transform::Layout => Jobs {
            extent: true, measure: true, scale: true, position: true,
            ..Jobs::default()
        },
        // The cluster tree holds every job the same way: its vertices are the
        // whole geometry, its distance axis is its own measurement, and a
        // composition (`cluster * mean`, say) waits for its own argument — the
        // refusal is honest today and a relaxation is cheap, where a chain
        // that silently ignored one half is §12's forbidden drop.
        Transform::Cluster => Jobs {
            extent: true, measure: true, scale: true, position: true,
            ..Jobs::default()
        },
        // Tallies rows into whatever cells already exist. It was handed no column, so
        // it cannot take the measure job over from a cut.
        Transform::Count => measure(false),
        Transform::Sum | Transform::Mean | Transform::Median
            | Transform::Max | Transform::Min | Transform::Quantile => reduce,
        // The pair transforms reduce a named column to two numbers rather than one.
        // Two numbers are still one answer per cell, so two of them still collide.
        Transform::Range | Transform::Confidence | Transform::Deviation
            | Transform::StandardError | Transform::Box => reduce,
        // The one entry that reads differently per mark: sides of a rectangle on a
        // mark that measures by color, the low/high pair on the measure axis
        // everywhere else. Either way it reads two columns and reduces neither, so a
        // cut cannot hand its tally to it.
        Transform::Bounds => if ctx.measures_by_color {
            Jobs { extent: true, measure: true, reads_a_column: true, ..Jobs::default() }
        } else {
            measure(true)
        },
        Transform::Proportion => Jobs { scale: true, ..Jobs::default() },
        // **A running total is read on a scale of its own**: the same measurements,
        // each added to the ones before it. So it fills the job `proportion` fills,
        // and the two contradict exactly as two divisions do: `proportion *
        // cumulative` would divide by the whole frame and then add, where
        // `cumulative(share = true)` adds and then ends each group at 1, and the
        // frame can hold one of those answers per cell.
        Transform::Cumulative => Jobs { scale: true, ..Jobs::default() },
        Transform::Stack => Jobs {
            scale: ctx.stack_shares, position: true, ..Jobs::default()
        },
        // `repel` says where the marks sit for the same reason the other two offsets
        // do — it is the last word on where a label lands. It fills the job in page
        // units rather than data units, which changes when the answer is computed
        // and not what job it answers.
        Transform::Dodge | Transform::Jitter =>
            Jobs { position: true, ..Jobs::default() },
        // `repel` is **deliberately jobless**, and the distinction from the
        // accidental joblessness the comment above warns about is that this one
        // is argued: repel moves *ink*, at draw time, after every job in this
        // enum has already run — it does not decide where a mark sits, only
        // where its word rests once everything else has. So it contradicts
        // nothing, and in particular it composes with the whole-picture layouts
        // (`text * layout(from, to) * repel` is how a network's names come off
        // their dots), which claim every positional job precisely to refuse the
        // modifiers that *do* move marks. This was the relaxation the layout's
        // claim-everything entry said would be cheap when argued; a label
        // striking through its own node was the argument.
        Transform::Repel => Jobs::default(),
        // `floor` is jobless for `repel`'s reason, one stage earlier: it decides
        // where along `z` a layer lies, and `z` is no job in this enum, so it can
        // contradict nothing. `path * density * floor` keeps density's extent and
        // measure, `point * jitter * floor` keeps jitter's position.
        Transform::Floor => Jobs::default(),
    }
}

/// The first pair in this sequence that fills the same job, if any.
///
/// **Two transforms that do one job contradict, and `bin` is the only one that can
/// step aside.** The frame holds one extent, one measurement, one scale and one
/// arrangement per cell, so a second filler is a request the engine can only answer
/// by throwing one of the two away — the silent drop §12 forbids.
///
/// Measure is asked first because it is the job most pairs collide on and its
/// messages are the ones that read best: `bin * smooth` is a collision on both extent
/// and measure, and *"`smooth` already averages locally as it goes"* is what the
/// reader needs, not *"two things cut the axis"*.
///
/// This finds the contradiction; `legality` says what to do about it. The split is
/// deliberate — a transform's job is a fact about frames, which is this module's
/// subject, while a refusal is a sentence addressed to a person, which is not.
pub fn job_conflict(ts: &[Transform], ctx: JobContext) -> Option<(Transform, Transform, Job)> {
    let ctx = JobContext { cut: ts.contains(&Transform::Bin), ..ctx };
    let of = |t: &Transform| jobs(t, ctx);

    // Measure. `bin` steps aside only when somebody else reduces a column it was
    // handed, which is why `bin * mean` composes, `bin * count` and `bin * bounds`
    // do not, and three measurements never do however the yield falls.
    let measures: Vec<&Transform> = ts.iter().filter(|t| of(t).measure).collect();
    if measures.len() > 1 {
        let claimed = measures.iter().any(|t| of(t).reduces);
        let standing: Vec<&Transform> = measures.iter().copied()
            .filter(|t| !(claimed && of(t).yields_measure))
            .collect();
        if standing.len() > 1 {
            return Some((standing[0].clone(), standing[1].clone(), Job::Measure));
        }
    }

    for (job, filled) in [
        (Job::Extent,   ts.iter().filter(|t| of(t).extent).collect::<Vec<_>>()),
        (Job::Scale,    ts.iter().filter(|t| of(t).scale).collect::<Vec<_>>()),
        (Job::Position, ts.iter().filter(|t| of(t).position).collect::<Vec<_>>()),
    ] {
        if filled.len() > 1 {
            return Some((filled[0].clone(), filled[1].clone(), job));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn apply_one(df: &DataFrame, t: &Transform, key_field: &str, out_field: &str, bin_spec: Option<&BinSpec>, density_spec: Option<&DensitySpec>, range_spec: Option<&RangeSpec>, conf_spec: Option<&ConfidenceSpec>, dev_spec: Option<&DeviationSpec>, q_spec: Option<&QuantileSpec>, box_spec: Option<&BoxSpec>, bounds_spec: Option<&BoundsSpec>, fit_spec: Option<&FitSpec>, layout: Option<&BinLayout>) -> DataFrame {
    match t {
        Transform::Bin     => bin(df, key_field, out_field, bin_spec, layout),
        Transform::Count   => count(df, key_field, out_field),
        Transform::Smooth  => smooth(df, key_field, out_field, fit_places(fit_spec.and_then(|f| f.places)),
                                     fit_spec.and_then(|f| f.span)),
        Transform::Straight => straight(df, key_field, out_field, fit_places(fit_spec.and_then(|f| f.places))),
        Transform::Density => density(df, key_field, out_field, density_spec),
        Transform::Sum        => aggregate(df, key_field, out_field, AggFn::Sum),
        Transform::Mean       => aggregate(df, key_field, out_field, AggFn::Mean),
        Transform::Median     => aggregate(df, key_field, out_field, AggFn::Median),
        Transform::Max        => aggregate(df, key_field, out_field, AggFn::Max),
        Transform::Min        => aggregate(df, key_field, out_field, AggFn::Min),
        Transform::Quantile   => aggregate(df, key_field, out_field,
                                           AggFn::Quantile(quantile_p(q_spec))),
        Transform::Proportion => proportion(df, key_field, out_field),
        Transform::Range      => range(df, key_field, out_field, range_spec),
        Transform::Confidence => confidence(df, key_field, out_field, conf_spec),
        Transform::SmoothBand => smooth_band(df, key_field, out_field, conf_spec),
        Transform::StraightBand => straight_band(df, key_field, out_field, conf_spec),
        Transform::Deviation  => deviation(df, key_field, out_field, dev_spec),
        Transform::StandardError => standard_error(df, key_field, out_field, dev_spec),
        Transform::Box        => box_summary(df, key_field, out_field, box_spec),
        Transform::Bounds     => bounds(df, key_field, out_field, bounds_spec),
        // `dodge` is a collision modifier, not a statistic: it repositions the
        // groups at render time and synthesizes no rows, so here it is the
        // identity. It rides in the transform sequence only so `*` can carry it
        // uniformly; the renderer reads it off `layer.transforms` (spec §5).
        // `partition` is an *extent description*, not a keyed statistic: it reads
        // hierarchy columns the sequence here knows nothing about and emits one
        // row per node. Like the two-dimensional readings (`bin2d`, `count2d`) it
        // is dispatched by the renderer, which knows the mark and the bindings, so
        // reaching this one-key pipeline at all means a mark that does not take it
        // slipped past `mark_takes_transform`. Identity rather than a panic, on
        // §12's rule that the engine never invents a plot nobody asked for.
        Transform::Partition  => df.clone(),
        Transform::Flow       => df.clone(),
        Transform::Layout     => df.clone(),
        Transform::Cluster    => df.clone(),
        Transform::Dodge      => df.clone(),
        // `stack` is also a collision modifier, but its offset accumulates *across*
        // groups — group b sits on group a's height — so it cannot run inside a
        // single group's sequence, where each group sees only its own rows. Here it
        // is the per-group identity; the real accumulation is `stack_frame`, run by
        // `apply` once the groups have recombined (spec §5).
        Transform::Stack      => df.clone(),
        // Runs over the recombined frame in [`apply`], for the reason `stack` does.
        Transform::Cumulative => df.clone(),
        // `jitter` is `dodge`'s render-stage kin: it spreads overlapping points
        // within their categorical slot, an offset bounded to that slot so it never
        // moves the scale domain. Like `dodge` it synthesizes no rows here; the
        // `Jitter` helper in `render/marks/point.rs` computes each point's offset
        // (spec §5).
        Transform::Jitter     => df.clone(),
        // `repel` is the same shape one stage later. It moves labels off one
        // another, and what overlaps is *ink* rather than a position, so the offset
        // cannot be known until the glyphs have a size — `render/marks/text.rs`
        // computes it. No rows here either (spec §5).
        Transform::Repel      => df.clone(),
        // `floor` places a layer on the cube's floor, which the renderer does by
        // giving every row the floor's height. No rows here (spec §15).
        Transform::Floor      => df.clone(),
        // `contour` traces a field over both positions, so like `density` in two
        // dimensions it is dispatched by the mark in the renderer
        // ([`measured_contour`]), never one axis at a time here.
        Transform::Contour    => df.clone(),
    }
}

/// Attach a transform's categorical key column while **carrying the input
/// column's declared factor order** onto the output.
///
/// Every summary/count transform rebuilds its key column from scratch, and doing
/// that with `with_str` drops the input's `levels` — so a factor axis
/// (`factor(cyl)` → 4, 6, 8) fell back to first-appearance order the moment it was
/// counted or aggregated (`bar * count + x(cyl)` drew 6, 8, 4). That breaks Law 4:
/// a factor declares its order once, and the transform must not lose it.
///
/// `categories_across` already orders present values by `levels` and drops absent
/// ones, so re-attaching the input's levels is the whole fix: present categories
/// read in declared order, and a level with no rows leaves no empty slot. A plain
/// (non-factor) string column has no levels and keeps first-appearance order, as
/// before — the numeric key branches sort ascending and never pass through here.
fn keyed(base: DataFrame, field: &str, keys: Vec<String>, src: &DataFrame) -> DataFrame {
    match src.levels(field) {
        Some(levels) => base.with_levels(field, keys, levels.to_vec()),
        None         => base.with_str(field, keys),
    }
}

// ---------------------------------------------------------------------------
// bin — histogram transform
// ---------------------------------------------------------------------------

/// Where a histogram's bins start, how wide they are, and how many. Split out of
/// `bin` so a grouped histogram can bin every color on the *same* edges: the
/// layout is computed once from all the rows, then each group counts into it. A
/// per-group layout would give each species its own edges, and overlaid bars
/// that do not line up.
///
/// **A facet split is that same sentence one dimension up** (spec §11). A cut is
/// an extent description and the tally was never `bin`'s to keep (spec §5), so
/// the two halves of a histogram land on opposite sides of the panel boundary:
/// the cut is shared across panels, exactly as the scale is, and each panel
/// tallies only its own rows into it. Derived per panel instead, `bar * bin +
/// x(life) | facet(continent)` gave every panel its own width — 5.5 years in
/// Asia against 1.7 in Europe on one shared axis — so the bars were counts of
/// different quantities drawn at the same height. [`BinCut`] is how the renderer
/// hands the shared answer down.
/// Opaque by construction: a caller resolves one and hands it back, and only this
/// module reads `mn`/`step`/`k`. That is what keeps "where the bins are" a single
/// answer rather than three numbers anyone may re-derive.
#[derive(Clone, Copy)]
pub struct BinLayout {
    mn: f64,
    step: f64,
    k: usize,
}

/// How near an edge a value must be, in bin widths, to count as lying on it.
///
/// A value on an edge belongs to the bin on its right, and without a tolerance
/// rounding decides that instead of the rule. Thirty bins over 9 to 35 put an
/// edge at 22, and so do thirty bins over the stated domain 8.55 to 35.45, but
/// the quotient that finds 22's bin comes out as 15.0 in the first and as
/// 14.999999999999998 in the second: the same value went right in one cut and
/// left in the other. A ten-millionth of a bin is far above that rounding and
/// far below any difference a drawn bin can show.
const ON_EDGE: f64 = 1e-7;

impl BinLayout {
    /// The bin `v` falls in: the one whose left edge it reaches, so a value on an
    /// edge is counted in the bin on its right (`[40, 45)` holds 40). The top
    /// edge belongs to the last bin, because nothing lies to its right:
    /// thirty bins over the rows end exactly at the largest value, and a stated
    /// end is where the bins stop. A width read off the rows adds a bin instead
    /// ([`bin_layout_within`]), so the largest value never joins its neighbor.
    ///
    /// A missing value never reaches it from a plot: the renderer drops the row,
    /// with a warning, before any transform runs. Called directly, `NaN` lands
    /// in the first bin and `+∞` in the last, where the bare cast always put
    /// them, and the mesh builders skip non-finite values themselves.
    fn cell(&self, v: f64) -> usize {
        let at = ((v - self.mn) / self.step + ON_EDGE).floor();
        (at.max(0.0) as usize).min(self.k - 1)
    }
}

/// The cut a plot's `bin` makes on each domain axis, resolved **once** from every
/// panel's rows rather than per panel.
///
/// Indexed by the plot's real axes rather than by a transform's key/measure roles,
/// because that is what the renderer knows when it derives them and what the
/// two-dimensional readings need: a mesh cuts x and y, and which of the two a
/// one-dimensional `bin` groups by is the caller's exchange to resolve
/// ([`BinCut::axis`]).
///
/// `None` on an axis means "derive from the rows you were given", which stays the
/// honest answer for a caller holding all of them — a test, or any plot whose one
/// panel *is* the frame. So an unfaceted plot is byte-identical either way, and
/// only a facet split can tell the difference.
#[derive(Clone, Copy, Default)]
pub struct BinCut {
    pub x: Option<BinLayout>,
    pub y: Option<BinLayout>,
}

impl BinCut {
    /// The cut on one axis, named the way the caller already names it.
    pub fn axis(&self, is_x: bool) -> Option<&BinLayout> {
        if is_x { self.x.as_ref() } else { self.y.as_ref() }
    }
}

/// Choose the bin layout for `xs`. The count comes from `spec`: an explicit
/// `bins`, or a `width` (bins of exactly that many data units, with an edge at
/// zero), or — the common case, `spec` absent or empty — Sturges' rule. `bins` and
/// `width` are mutually exclusive; if both somehow arrive (the R binding refuses
/// them upstream) `bins` wins. `None` when there is nothing finite to bin.
///
/// Reachable from the renderer because *when* this runs is the whole question: it
/// must see every panel's rows, so `render::svg` calls it before the facet filters and
/// passes the answer back down. Both of its inputs are otherwise panel-sized —
/// `n` decides Sturges' `k`, the span decides the width — which is why an
/// explicit `bin(10)` did not rescue the faceted histogram either.
pub(crate) fn bin_layout(xs: &[f64], spec: Option<&BinSpec>) -> Option<BinLayout> {
    bin_layout_within(xs, spec, (None, None))
}

/// [`bin_layout`] over a stated domain (spec §10): a stated end is where the bins
/// start or stop, and only an end left unstated is read off the rows. The rows
/// outside a stated domain are already gone (`legality::limit_cut`), so the rows
/// alone would cut over whatever range the survivors happen to span, and
/// `x(bearing, limits = c(0, 360))` binned 2.6 to 359.7, not the turn it names.
///
/// **Where a width puts its edges** (spec §5). A count of bins spans the range
/// exactly, smallest value to largest, because that is what thirty bins of the
/// data means. A width has no range to fill, so its edges sit on multiples of
/// the width, one of them at zero: five-year bins run 35–40, 40–45, not
/// 39.6–44.6. That is Wilkinson's cutpoint at zero, and it makes the edges the
/// round numbers a histogram is read by, the same edges for every plot cut at
/// that width. A stated start still wins, which is how a reader puts the edges
/// anywhere else. And since every bin of a width is half-open, the bins run on
/// until the largest value has one of its own: folded into its neighbor's, the
/// 35 of a whole-number column was drawn beside the 33, where a 34 would be.
pub(crate) fn bin_layout_within(
    xs: &[f64], spec: Option<&BinSpec>, stated: (Option<f64>, Option<f64>),
) -> Option<BinLayout> {
    let n = xs.len();
    if n == 0 { return None; }
    let lo = stated.0.unwrap_or_else(|| xs.iter().cloned().fold(f64::INFINITY, f64::min));
    let hi = stated.1.unwrap_or_else(|| xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
    if !lo.is_finite() || !hi.is_finite() { return None; }

    let span = (hi - lo).max(1e-12);
    let (mn, k, step) = match spec {
        Some(BinSpec { bins: Some(b), .. }) => {
            let k = (*b).max(1);
            (lo, k, span / k as f64)
        }
        Some(BinSpec { width: Some(w), .. }) if *w > 0.0 => {
            let mn = if stated.0.is_some() { lo } else { (lo / w + ON_EDGE).floor() * w };
            let along = (hi - mn) / w;
            let k = if stated.1.is_some() {
                (along - ON_EDGE).ceil()        // the stated end closes the last bin
            } else {
                (along + ON_EDGE).floor() + 1.0 // the largest value opens one of its own
            };
            (mn, k.max(1.0) as usize, *w)
        }
        _ => {
            let k = ((n as f64).log2().ceil() as usize + 1).max(2);
            (lo, k, span / k as f64)
        }
    };
    Some(BinLayout { mn, step, k })
}

/// Bin `x_field` into equal-width bins and count observations per bin. Outputs
/// bin centers → `x_field`, counts → `y_field`.
///
/// `layout` is the shared bin frame for a grouped histogram — `Some` when this is
/// one color group of many, so every group lands on the same edges. `None` for a
/// plain histogram, which derives its own layout from these rows.
fn bin(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&BinSpec>, layout: Option<&BinLayout>) -> DataFrame {
    // A categorical key is refused by `legality::check_distribution_axis`, fatally,
    // before this runs. The guard stays so the transform is total under
    // `GOG_STRICT=0` — where the user has read the diagnostic and asked to draw
    // anyway — but it says nothing: printing here is what made the refusal
    // unrefusable, and repeating it would only double the message.
    if df.str_col(x_field).is_some() {
        return DataFrame::new();
    }
    let Some(xs) = df.float_col(x_field) else { return DataFrame::new() };

    let owned;
    let l = *match layout {
        Some(l) => l,
        None => match bin_layout(xs, spec) {
            Some(l) => { owned = l; &owned }
            None    => return DataFrame::new(),
        },
    };
    let BinLayout { mn, step, k } = l;

    let mut counts = vec![0u32; k];
    for &v in xs {
        counts[l.cell(v)] += 1;
    }

    let centers: Vec<f64> = (0..k).map(|i| mn + (i as f64 + 0.5) * step).collect();
    let ys: Vec<f64>      = counts.iter().map(|&c| c as f64).collect();

    DataFrame::new()
        .with_float(x_field, centers)
        .with_float(y_field, ys)
}

/// [`bin`] with the tally left off: cut `x_field` into the same cells and move every
/// row to its cell's center, keeping the rest of the frame intact.
///
/// **`bin`'s half of a composition** (spec §5). A `bin` supplies two things — where
/// the cells are, and how many rows fell in each — and only the first is what makes
/// it a `bin`. Composed with a transform that was handed a column, it gives the
/// tally up and keeps the cut, which leaves a frame the *next* transform can measure
/// with no knowledge that a cut happened at all: every row in a cell now shares one
/// key, so `aggregate` groups them exactly as it groups a category's rows. That is
/// why the binned mean needed no new statistic, only a `bin` that stops answering a
/// question nobody asked it.
///
/// **Rows are kept, not summarized** — the opposite of every other transform here,
/// and the reason this one is not `apply_one`'s business: it is an extent
/// description, so it belongs to the sequence rather than to a step in it.
///
/// **A non-finite key is dropped rather than binned**, which is [`bin2d`]'s rule
/// rather than [`bin`]'s. A NaN cast to an index saturates to zero in Rust, so the
/// tallying path silently counts missing values into the first cell; a cut cannot
/// afford that, because the row would then carry a real measurement at a position
/// its own data never named.
///
/// An empty cell simply has no rows, so it emits nothing — the absent-cell rule
/// [`bin2d`] and [`agg2d`] already share, arrived at here for free rather than
/// written a third time.
fn bin_cut(df: &DataFrame, x_field: &str, spec: Option<&BinSpec>, layout: Option<&BinLayout>) -> DataFrame {
    // As in `bin`: a categorical key is refused fatally upstream, and this guard is
    // only what keeps the transform total under `GOG_STRICT=0`.
    if df.str_col(x_field).is_some() { return DataFrame::new(); }
    let Some(xs) = df.float_col(x_field) else { return DataFrame::new() };

    let owned;
    let l = *match layout {
        Some(l) => l,
        None => match bin_layout(xs, spec) {
            Some(l) => { owned = l; &owned }
            None    => return DataFrame::new(),
        },
    };

    let keep: Vec<bool> = xs.iter().map(|v| v.is_finite()).collect();
    let centers: Vec<f64> = xs.iter().filter(|v| v.is_finite())
        .map(|&v| l.mn + (l.cell(v) as f64 + 0.5) * l.step)
        .collect();

    df.keep_rows(&keep).with_float(x_field, centers)
}

// ---------------------------------------------------------------------------
// bin, in two dimensions — the tiling
// ---------------------------------------------------------------------------

/// The columns a 2-D `bin` synthesizes: the cell's four edges, and the count it
/// measured inside them.
///
/// **The contract, stated once here because a second tiling has to keep it**
/// (spec §5). A 2-D bin emits one row per cell carrying that cell's **center**
/// on the two position columns, and its **extent** in synthesized columns the
/// tiling chooses. The split is not arbitrary: a center is what every tiling
/// has — a hexagon has one, a triangle has one — so it rides on `x`/`y` where
/// the axes and the ticks can see it. The extent is what tilings *differ* on: a
/// rectangle needs four edges, a hexagon needs a circumradius and a row parity.
/// So a mark asks the tiling what its cells look like rather than assuming four
/// sides, and hexagonal binning adds columns beside these instead of reopening
/// the contract.
pub const CELL_START: &str = "cell_start";

/// Where a stacked element's **foot** sits, in the measure column's units — the
/// bottom of the span whose top `stack` writes back into the measure column itself.
///
/// Plumbing of the same kind as [`CELL_START`], and it was a bare `"stack_base"` in
/// four modules until the axis became the fifth reader: `stack_frame` writes it, the
/// `bar` and `area` writers read it for each element's foot, `pile` reads it to know
/// where a dot column starts, and `build_axis` reads it so a **displaced** pile's feet
/// are inside the fitted range (spec §5's baseline ruling). A name that many places
/// share belongs in one of them.
pub const STACK_BASE: &str = "stack_base";
/// The cell's far edge along the domain axis. See [`CELL_START`].
pub const CELL_END: &str = "cell_end";
/// The cell's near edge along the measure axis. See [`CELL_START`].
pub const CELL_LOWER: &str = "cell_lower";
/// The cell's far edge along the measure axis. See [`CELL_START`].
pub const CELL_UPPER: &str = "cell_upper";
/// What a 2-D bin measured in each cell. Named plainly because it is not
/// internal: it is the column the color legend titles itself from, and the one
/// a user may name out loud as `color(count)`.
///
/// Shared with the two-dimensional `count` (the tile plot), and deliberately: both
/// tally rows into the cells of a mesh, and they differ only in where the mesh came
/// from — cut out of continuous axes, or handed over by the categories. A tally is a
/// tally, so it wears one name.
pub const CELL_COUNT: &str = "count";
/// The middle of a span a statistic writes beside its two ends: the mean under
/// `confidence` and `deviation`, the fitted value under `smooth_band`. The mark
/// draws it for you (an `interval`'s dot), and a sentence may name it.
pub const SPAN_CENTER: &str = "center";
/// Where an `interval`'s whisker **along the other axis** stands, on the measure axis, when
/// `bounds` names both pairs (ruled 2026-12-12). The pair rows write the low and the
/// high over the measure column, so the row's own value there is kept under this
/// name, and the mark draws that whisker at it.
pub const SPAN_AT: &str = "span_at";
/// The same tally as a **share of the whole** — what `zone * proportion` measures.
/// Its own name rather than `count`, because a legend reading "count" over numbers
/// summing to 1 would be a lie the reader cannot see.
pub const CELL_SHARE: &str = "proportion";
/// The **running total** `cumulative` writes, and the column the measure is drawn
/// from once a layer accumulates. Its own name rather than the measure's, so the
/// measure's column keeps each row's value (`label(count)` prints a bin's count,
/// `label(cumulative)` the total so far), as a share of a statistic is written
/// beside the statistic it was made from.
pub const CELL_CUMULATIVE: &str = "cumulative";

/// A hexagonal cell's center along the domain axis. See [`CELL_Y`].
pub const CELL_X: &str = "cell_x";
/// A hexagonal cell's center along the measure axis.
///
/// The center also rides on the plot's own `x`/`y` columns, as every tiling's
/// does — this pair is the same numbers under names the *tiling* chose. A
/// rectangle never needed them, because its center is implied by its four
/// edges; a hexagon is anchored at its center and has no edges to imply one. The
/// duplication buys the property that matters: a mark can draw any tiling
/// knowing only the names the tiling published, never the names the plot's axes
/// happen to be bound to.
pub const CELL_Y: &str = "cell_y";
/// A hexagonal cell's half-width, in the x column's own units. See [`CELL_DY`].
pub const CELL_DX: &str = "cell_dx";
/// A hexagonal cell's half-height, in the y column's own units.
///
/// The pair that the `hex` tiling emits **instead of** the four edges, and the
/// evidence that [`CELL_START`]'s contract held: hexagonal binning added two
/// columns beside the rectangular ones and reopened nothing. A hexagon has no
/// four edges to name, but it does have a center (which every tiling has, and
/// which rides on `x`/`y` as before) and a size, which is what these two carry.
/// The six vertices follow from them, so the parity of the staggered row never
/// has to be recorded: it is already in the center.
pub const CELL_DY: &str = "cell_dy";
/// The stage a flow row stands at (a node's own stage; a band's **left** stage),
/// holding the stage *column's name* as its value with the declared order of the
/// `flow(...)` atom as its levels. The domain axis reads this when nothing is
/// bound to `x`, exactly as an unbound radial axis under a `partition` reads
/// [`NODE_DEPTH`] — the axis, the scale and the mark all read one column.
pub const FLOW_STAGE: &str = "stage";
/// Which path a flow band row belongs to. The band projection is one row per
/// (path, stage) — the low/high-rows shape `range` established, one column
/// deeper — and consecutive rows sharing this key are one band's two ends. A
/// per-gap row carrying both ends was the first shape built, and it starved
/// the axis: only *left* stages appeared in [`FLOW_STAGE`], so a two-stage
/// flow drawn by `ribbon` alone had a one-category axis and no second end to
/// place. Per-stage rows put every stage in the data itself, which is what a
/// seen-levels axis reads.
pub const FLOW_PATH: &str = "path";
/// A `layout`'s computed positions, published under names of their own — the
/// axis fallbacks read these when nothing is bound, the [`NODE_DEPTH`] pattern
/// a third time. In the unit square flat, the unit cube when the network
/// states a view.
pub const LAYOUT_X: &str = "layout_x";
/// See [`LAYOUT_X`].
pub const LAYOUT_Y: &str = "layout_y";
/// See [`LAYOUT_X`].
pub const LAYOUT_Z: &str = "layout_z";
/// An edge row's second endpoint, beside [`LAYOUT_X`]'s first — synthesized
/// columns, never channels, which is the `ymin`/`ymax` ruling holding for a
/// second endpoint exactly as it held for a second extent.
pub const EDGE_X: &str = "edge_x";
/// See [`EDGE_X`].
pub const EDGE_Y: &str = "edge_y";
/// See [`EDGE_X`].
pub const EDGE_Z: &str = "edge_z";
/// A node's relation count — how many rows name it, parallel relations each
/// counted — published so `size(degree)` and `color(degree)` can name it: the
/// one fact an edge table implies about its nodes.
pub const NODE_DEGREE: &str = "degree";
/// A `cluster` vertex's position along the leaf axis, in **slot units** — leaf
/// k at k.0, the same place the category lookup puts it, and a merge node at
/// the midpoint of its two children. Fractions no category lookup can produce,
/// which is why the elbow vertices publish their own coordinate while the leaf
/// column beside them stays categorical and keeps the axis its labels.
pub const CLUSTER_AT: &str = "cluster_at";
/// Which merge a `cluster` vertex belongs to — [`FIELD_RING`]'s job under its
/// own name, because a contour ring and a merge are different facts. The
/// vertices of one merge are consecutive and a change of merge ends the
/// stroke, so the tree draws as elbows rather than as one wandering route.
pub const CLUSTER_MERGE: &str = "cluster_merge";
/// The merge distance a `cluster` synthesizes onto the unbound position — the
/// [`NODE_DEPTH`] pattern again: the axis, the scale and the mark all read one
/// column, and the axis names itself.
pub const CLUSTER_DISTANCE: &str = "distance";

/// The extent description a 2-D `bin` synthesizes, in the form a mark reads
/// extents in. Here rather than at either end so the transform that *writes*
/// these columns and the mark that *reads* them cannot drift apart — the
/// hand-maintained-list-beside-a-generated-one failure, avoided by there being
/// only one list.
pub fn cell_bounds() -> BoundsSpec {
    BoundsSpec {
        start: Some(CELL_START.to_string()),
        end: Some(CELL_END.to_string()),
        lower: Some(CELL_LOWER.to_string()),
        upper: Some(CELL_UPPER.to_string()),
    }
}

/// The center of `a..b`, computed exactly as the standard library's
/// `f64::midpoint` computes it. That method arrived in Rust 1.85 and the engine
/// builds on 1.75, the Rust that Ubuntu's long-term releases install. Copying its
/// definition, rather than writing `(a + b) / 2.0`, keeps every cell center the
/// same bits it was, including near `f64::MAX`, where the plain sum overflows.
fn midpoint(a: f64, b: f64) -> f64 {
    const HI: f64 = f64::MAX * 0.5;
    if a.abs() <= HI && b.abs() <= HI {
        (a + b) * 0.5
    } else {
        a * 0.5 + b * 0.5
    }
}

/// Cut **both** axes and count what lands in each cell — one `bin`, read in two
/// dimensions, which is the heatmap.
///
/// One row per **non-empty** cell. An empty cell is deliberately not a
/// zero-count rectangle: painting it the bottom of the ramp would claim a
/// measurement nobody made, where leaving it as panel says the data did not go
/// there. That is also what makes a tiling legible — the ragged edge of a
/// binned cloud *is* its support.
///
/// One `BinSpec` cuts both axes, so `bin(30)` means thirty bins each way. A
/// per-axis count is a second knob and is deliberately not invented here (spec
/// §5): the axes of a heatmap are usually the same kind of thing, and the one
/// case that wants them different can say `bin(width = )` in shared units.
///
/// `cut` carries the mesh a facet resolved across its panels, or `Default` to cut
/// these rows alone. Per panel the cells do not line up across the plot, and cells
/// that do not line up are not a mesh — [`bin2d_mixed`] states the rule and
/// [`BinCut`] is what finally makes faceting keep it.
pub fn bin2d(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&BinSpec>, cut: BinCut) -> DataFrame {
    // **The mixed mesh**, and it is `bin` cuts, `count` tallies read one axis at a
    // time. A `bin` does not need two continuous axes, it needs *something to
    // cut*: the axis that arrives already cut is left alone, because a category is
    // a cell. Dispatched on the column rather than on the plot's axis, since what
    // decides this is whether there is a width there to cut.
    match (df.str_col(x_field).is_some(), df.str_col(y_field).is_some()) {
        // Nothing to cut on either axis — refused fatally by
        // `legality::check_distribution_axis`, which names `count` as the transform
        // that tallies into cells the categories already are.
        (true, true) => return DataFrame::new(),
        (true, false) => return bin2d_mixed(df, x_field, y_field, spec, false, cut.y.as_ref()),
        (false, true) => return bin2d_mixed(df, y_field, x_field, spec, true, cut.x.as_ref()),
        (false, false) => {}
    }

    // Both guards mirror `bin`'s: a categorical axis is refused fatally by
    // `legality::check_distribution_axis` before this runs, and saying anything
    // here would only double a message the user has already read.
    let (Some(xs), Some(ys)) = (df.float_col(x_field), df.float_col(y_field)) else {
        return DataFrame::new();
    };
    let (Some(lx), Some(ly)) = (
        cut.x.or_else(|| bin_layout(xs, spec)),
        cut.y.or_else(|| bin_layout(ys, spec)),
    ) else {
        return DataFrame::new();
    };

    // The mesh. `rect` is the default and everything below is its case; `hex`
    // partitions the same plane a different way, so it is a different function
    // rather than a flag threaded through this one. The value is validated by
    // `legality::check_tiling` before it arrives.
    if spec.and_then(|s| s.tiling.as_deref()) == Some("hex") {
        return bin2d_hex(x_field, y_field, xs, ys, &lx, &ly);
    }

    let mut counts = vec![0u32; lx.k * ly.k];
    for (&vx, &vy) in xs.iter().zip(ys.iter()) {
        if !vx.is_finite() || !vy.is_finite() {
            continue;
        }
        counts[ly.cell(vy) * lx.k + lx.cell(vx)] += 1;
    }

    let mut cx = Vec::new();
    let mut cy = Vec::new();
    let mut start = Vec::new();
    let mut end = Vec::new();
    let mut lower = Vec::new();
    let mut upper = Vec::new();
    let mut n = Vec::new();
    for j in 0..ly.k {
        for i in 0..lx.k {
            let c = counts[j * lx.k + i];
            if c == 0 {
                continue;
            }
            let (x0, x1) = (lx.mn + i as f64 * lx.step, lx.mn + (i + 1) as f64 * lx.step);
            let (y0, y1) = (ly.mn + j as f64 * ly.step, ly.mn + (j + 1) as f64 * ly.step);
            cx.push(midpoint(x0, x1));
            cy.push(midpoint(y0, y1));
            start.push(x0);
            end.push(x1);
            lower.push(y0);
            upper.push(y1);
            n.push(c as f64);
        }
    }

    DataFrame::new()
        .with_float(x_field, cx)
        .with_float(y_field, cy)
        .with_float(CELL_START, start)
        .with_float(CELL_END, end)
        .with_float(CELL_LOWER, lower)
        .with_float(CELL_UPPER, upper)
        .with_float(CELL_COUNT, n)
}

/// [`bin2d`] read as a density (ruled 2026-12-02): each cell's tally divided by
/// (the rows tallied × the cell's area), under the name [`FIELD_DENSITY`], so the
/// cells have a volume of 1, as `zone * density`'s field does.
///
/// A rectangle's area is one step of each cut. A hexagon's is half of one step of
/// each lattice unit, since the two interleaved lattices put two centers in every
/// unit rectangle and each center owns the cell nearest it. Called once per group,
/// so each group's cells hold that group's density. The mixed mesh is refused
/// upstream (`legality::check_density_over_bins`) and keeps its tally here.
///
/// **On the earth each cell has an area of its own** (ruled 2026-12-04; [`Surface`]).
/// The cells are still cut in degrees, the same cells as on a flat plot, but a cell
/// near the pole covers less ground than one at the equator, so each count is divided
/// by its own cell's area: the step of longitude times the difference of the sines of
/// its two latitudes, in square degrees, which is the step times the step at the
/// equator. Equal densities then mean equally crowded ground, whatever the latitude.
pub fn bin2d_density(
    df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&BinSpec>, cut: BinCut, surface: Surface,
) -> DataFrame {
    let cells = bin2d(df, x_field, y_field, spec, cut);
    if let Surface::Sphere { .. } = surface {
        return cells_per_area_of_earth(&cells);
    }
    let (Some(xs), Some(ys)) = (df.float_col(x_field), df.float_col(y_field)) else {
        return cells;
    };
    let (Some(lx), Some(ly)) = (
        cut.x.or_else(|| bin_layout(xs, spec)),
        cut.y.or_else(|| bin_layout(ys, spec)),
    ) else {
        return cells;
    };
    let area = if spec.and_then(|s| s.tiling.as_deref()) == Some("hex") {
        let mesh = HexMesh::of(&lx, &ly);
        mesh.cx_unit * mesh.cy_unit / 2.0
    } else {
        lx.step * ly.step
    };
    let Some(counts) = cells.float_col(CELL_COUNT).cloned() else { return cells };
    let dense = tally_as_density(&cells.clone().with_float(FIELD_DENSITY, counts), FIELD_DENSITY, area);
    dense.without_col(CELL_COUNT)
}

/// The area a cell cut in degrees covers on the earth, in square degrees: its step
/// of longitude times the difference of the sines of its two latitudes, read in
/// degrees. A latitude past a pole is not a place, so each edge stops at ±90.
pub fn area_of_earth(x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
    let (lo, hi) = (y0.min(y1).clamp(-90.0, 90.0), y0.max(y1).clamp(-90.0, 90.0));
    (x1 - x0).abs() * ((hi * RAD).sin() - (lo * RAD).sin()) / RAD
}

/// [`bin2d`]'s cells read as a density on the earth: each cell's tally divided by the
/// rows tallied and by that cell's own area ([`area_of_earth`]). A cell with no area,
/// one cut wholly past a pole, holds no ground and is left out.
fn cells_per_area_of_earth(cells: &DataFrame) -> DataFrame {
    let (Some(counts), Some(x0), Some(x1), Some(y0), Some(y1)) = (
        cells.float_col(CELL_COUNT), cells.float_col(CELL_START), cells.float_col(CELL_END),
        cells.float_col(CELL_LOWER), cells.float_col(CELL_UPPER),
    ) else {
        return cells.clone();
    };
    let rows: f64 = counts.iter().filter(|v| v.is_finite()).sum();
    if !(rows > 0.0) { return cells.clone() }
    let areas: Vec<f64> = (0..counts.len()).map(|i| area_of_earth(x0[i], x1[i], y0[i], y1[i])).collect();
    let keep: Vec<usize> = (0..counts.len()).filter(|&i| areas[i] > 0.0).collect();
    let dense: Vec<f64> = keep.iter().map(|&i| counts[i] / (rows * areas[i])).collect();
    cells.take_rows(&keep).with_float(FIELD_DENSITY, dense).without_col(CELL_COUNT)
}

/// Cut **one** axis and take the other's cells from the categories — the mixed
/// mesh, which is a distribution per category drawn as cells.
///
/// [`bin2d`] and [`count2d`] are its two ends: cut both axes, or cut neither. The
/// middle case needed no new rule, only the removal of an assumption nobody had
/// stated — that a layer's two axes describe their extents the *same* way. They
/// need not. `bin` cuts the axis with a width to cut and leaves alone the one that
/// arrives already cut, because a category **is** a cell (spec §5).
///
/// **The output contract holds by publishing less**, which is the third
/// combination of a split that already existed rather than a fifth extent
/// description. The cut axis publishes its two edges exactly as a rectangular
/// mesh does; the slotted axis publishes nothing at all, exactly as a tally does,
/// because `build_axis` has already put category *k* at *k* over `[k−½, k+½]`. So
/// the mark reads each axis's extent from wherever that axis's description is,
/// and there is no case in the middle to teach it.
///
/// **One layout across the whole column, never per category.** Per-category
/// cutpoints would give each slot its own edges, and cells that do not line up
/// across the plot are not a mesh — the same rule a grouped histogram already
/// obeys ([`bin_layout`] exists for it), and the same rule faceting obeys with
/// fixed shared scales. It is what lets a reader compare one column of cells
/// straight across.
///
/// That last clause was an aspiration until `cut` existed: faceting shared the
/// *scale* and cut per panel, so the mesh a reader was invited to compare straight
/// across was five different meshes. A panel is a column of cells one dimension
/// out, and it takes the rule this paragraph already states.
///
/// One row per **non-empty** cell, which is [`bin2d`]'s rule for [`bin2d`]'s
/// reason: an empty cell is an absence rather than a zero, and a category whose
/// rows never reach an interval should show panel there, not the floor of the ramp.
fn bin2d_mixed(
    df: &DataFrame, key_field: &str, num_field: &str, spec: Option<&BinSpec>, cut_is_x: bool,
    cut: Option<&BinLayout>,
) -> DataFrame {
    let (Some(keys), Some(vs)) = (df.str_col(key_field), df.float_col(num_field)) else {
        return DataFrame::new();
    };
    let Some(l) = cut.copied().or_else(|| bin_layout(vs, spec)) else {
        return DataFrame::new();
    };

    // First-seen order for the categories, re-leveled by `keyed` below — the same
    // treatment every keyed transform gives its key column, so a declared factor's
    // order survives being binned against.
    let mut cats: Vec<String> = Vec::new();
    let mut counts: Vec<u32> = Vec::new();
    for (k, &v) in keys.iter().zip(vs.iter()) {
        if !v.is_finite() {
            continue;
        }
        let ci = match cats.iter().position(|c| c == k) {
            Some(i) => i,
            None => {
                cats.push(k.clone());
                counts.resize(cats.len() * l.k, 0);
                cats.len() - 1
            }
        };
        counts[ci * l.k + l.cell(v)] += 1;
    }

    let mut key_out = Vec::new();
    let mut center = Vec::new();
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    let mut n = Vec::new();
    for (ci, k) in cats.iter().enumerate() {
        for i in 0..l.k {
            let c = counts[ci * l.k + i];
            if c == 0 {
                continue;
            }
            let (a, b) = (l.mn + i as f64 * l.step, l.mn + (i + 1) as f64 * l.step);
            key_out.push(k.clone());
            center.push(midpoint(a, b));
            lo.push(a);
            hi.push(b);
            n.push(c as f64);
        }
    }

    // Which pair of edge names the cut axis publishes is the only thing that turns
    // on *which* axis was cut — the mark asks the axis, so the names have to say.
    let (lo_name, hi_name) = match cut_is_x {
        true => (CELL_START, CELL_END),
        false => (CELL_LOWER, CELL_UPPER),
    };
    keyed(
        DataFrame::new()
            .with_float(num_field, center)
            .with_float(lo_name, lo)
            .with_float(hi_name, hi)
            .with_float(CELL_COUNT, n),
        key_field, key_out, df,
    )
}

/// Tally rows into the cells **two categorical axes already make** — one `count`,
/// read in two dimensions, which is the tile plot.
///
/// [`bin2d`]'s twin, and the pair says the whole rule: *`bin` cuts, `count`
/// tallies.* A continuous axis has to be cut into cells before anything can be
/// counted in them; a categorical axis arrives already cut, because a category **is**
/// a cell. So the two-dimensional readings divide exactly as the one-dimensional
/// ones always have — `bar * bin` against `bar * count` — and the second dimension
/// changes nothing but where the answer goes: a `bar` has a measure axis to write
/// its tally to, a `zone` does not, so the tally goes to `color` (spec §5).
///
/// **No extent columns, and that is the fourth extent description.** A rectangular
/// mesh publishes four edges, a hexagonal one a center and a half-extent, a level set
/// the curve itself — and a slot publishes **nothing at all**, because the axis
/// already knows: category *k* sits at *k* and owns `[k−½, k+½]`. There is no fact
/// about the cell for the transform to carry that the scale does not hold already,
/// so the honest output is the two key columns and the tally. The extent
/// description that costs no columns is still an extent description.
///
/// One row per **non-empty** pair, which is [`bin2d`]'s rule and for its reason: a
/// pair no row landed on is not a zero, it is an absence, and painting it the floor
/// of the ramp would claim a measurement nobody made. On a confusion matrix that is
/// the difference between "never confused these two" and "scored zero", and the blank
/// cell says the first.
///
/// `share` divides each tally by the total, which is `proportion` — the same rows
/// under [`CELL_SHARE`] instead of [`CELL_COUNT`].
pub fn count2d(df: &DataFrame, x_field: &str, y_field: &str, share: bool) -> DataFrame {
    // Both axes must own slots (a category, a date, or a grid's evenly spaced
    // numbers), which `check_distribution_axis` has already refused otherwise, so
    // saying anything here would double a message the user has read.
    let (Some(xk), Some(yk)) = (CellKeys::of(df, x_field), CellKeys::of(df, y_field)) else {
        return DataFrame::new();
    };
    let (firsts, members) = group_cells(&xk, &yk, |_| true);
    let n: Vec<f64> = members.iter().map(|m| m.len() as f64).collect();

    let (measure, total) = match share {
        // Normalized over the **whole frame**, not within a row or a column of the
        // matrix. Which margin normalizes is a real question and it has a real
        // answer here: `proportion` has always meant *this key's share of every
        // row counted*, and a second dimension does not change what the word means.
        // A row-wise confusion matrix (each true class summing to 1) is the same
        // open question the 100% stacked bar asks, and is not answered by giving
        // one transform two meanings depending on the mark.
        true => (CELL_SHARE, n.iter().sum::<f64>().max(1e-12)),
        false => (CELL_COUNT, 1.0),
    };
    let vals: Vec<f64> = n.iter().map(|c| c / total).collect();
    let base = DataFrame::new().with_float(measure, vals);
    let base = xk.column(base, x_field, &firsts, df);
    yk.column(base, y_field, &firsts, df)
}

/// One position's cell keys, read per row: a category's name, or a number, which is
/// a date or one of a grid's evenly spaced values (ruled 2026-12-12). A plain zone
/// already takes a slot from either, so a tally or a summary groups by either; the
/// legality gate decides which numbers may key a cell, and this only reads them.
enum CellKeys<'a> {
    Text(&'a [String]),
    Number(&'a [f64]),
}

/// A key that can be hashed: the name, or the number's bits with `-0.0` read as
/// `0.0`, so two rows at one grid line always share a cell.
#[derive(PartialEq, Eq, Hash)]
enum CellKey<'a> {
    Text(&'a str),
    Number(u64),
}

impl<'a> CellKeys<'a> {
    fn of(df: &'a DataFrame, field: &str) -> Option<Self> {
        df.str_col(field).map(|c| CellKeys::Text(c.as_slice()))
            .or_else(|| df.float_col(field).map(|c| CellKeys::Number(c.as_slice())))
    }

    fn len(&self) -> usize {
        match self { CellKeys::Text(c) => c.len(), CellKeys::Number(c) => c.len() }
    }

    /// Row `i`'s key; `None` for a missing number, which falls in no cell.
    fn key(&self, i: usize) -> Option<CellKey<'a>> {
        match *self {
            CellKeys::Text(c) => c.get(i).map(|s| CellKey::Text(s.as_str())),
            CellKeys::Number(c) => c.get(i).copied().filter(|v| v.is_finite())
                .map(|v| CellKey::Number(if v == 0.0 { 0.0f64.to_bits() } else { v.to_bits() })),
        }
    }

    /// The key column of the output, one value per cell from each cell's first row.
    /// A category is re-leveled by `keyed`, so a declared order survives; a date
    /// keeps its unit, so the axis still reads as a calendar.
    fn column(&self, base: DataFrame, field: &str, firsts: &[usize], src: &DataFrame) -> DataFrame {
        match self {
            CellKeys::Text(c) => keyed(base, field, firsts.iter().map(|&i| c[i].clone()).collect(), src),
            CellKeys::Number(c) => {
                let vals: Vec<f64> = firsts.iter().map(|&i| c[i]).collect();
                match src.time_unit(field) {
                    Some(unit) => base.with_time(field, vals, unit),
                    None => base.with_float(field, vals),
                }
            }
        }
    }
}

/// The rows of each non-empty pair of keys, in first-seen order: each cell's first
/// row, and every row in it. `keep` drops a row before it can make a cell, so a cell
/// whose rows were all dropped is absent, as a pair no row landed on is. A hash map
/// rather than a search of the cells so far: a grid can hold as many cells as rows.
fn group_cells<'a>(xk: &CellKeys<'a>, yk: &CellKeys<'a>, keep: impl Fn(usize) -> bool) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut index: std::collections::HashMap<(CellKey<'a>, CellKey<'a>), usize> = std::collections::HashMap::new();
    let mut firsts: Vec<usize> = Vec::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for i in 0..xk.len().min(yk.len()) {
        let (Some(a), Some(b)) = (xk.key(i), yk.key(i)) else { continue };
        if !keep(i) { continue; }
        let next = firsts.len();
        let c = *index.entry((a, b)).or_insert(next);
        if c == next {
            firsts.push(i);
            members.push(Vec::new());
        }
        members[c].push(i);
    }
    (firsts, members)
}

/// Reduce `val_field` within each cell **two categorical axes already make** — a
/// value statistic grouped by a *pair* of keys instead of one.
///
/// [`count2d`]'s twin, and the pair says which half of §5's division each belongs
/// to: `count2d` was handed no column, so it tallies rows and publishes its answer
/// under a name of its own; this one *was* handed a column, so it reduces that column
/// and writes the answer back into it. One key or two is a fact about the mark — the
/// positions it does not measure with — never about what `mean` means, which is what
/// Law 2 asks of a transform that gains a dimension.
///
/// **The output has the same shape as [`count2d`]'s and for the same reasons.** Two
/// key columns and a measure; no extent columns at all, because a category owns its
/// slot and the axis already holds it (the fourth extent description); one row per
/// **non-empty** pair, because a pair no row landed on has no mean — not a zero, an
/// absence — and the blank cell says so. What differs is only the third column's
/// name: `val_field`, the column the user named, reduced in place.
pub fn agg2d(df: &DataFrame, x_field: &str, y_field: &str, val_field: &str, agg: AggFn) -> DataFrame {
    // Both axes owning slots and the value column numeric — all three already
    // refused otherwise by `check_pair_summary`, so saying anything here would
    // double a message the user has read.
    let (Some(xk), Some(yk), Some(vs)) =
        (CellKeys::of(df, x_field), CellKeys::of(df, y_field), df.float_col(val_field)) else {
        return DataFrame::new();
    };

    // First-seen order, then re-leveled by `keyed` on **both** axes — the same
    // treatment every keyed transform gives its key column, so a declared factor's
    // order survives being summarized (the Law 4 fix `keyed` exists for).
    //
    // A non-finite value is dropped rather than poisoning its cell: one `NA` would
    // otherwise make the whole cell's mean `NaN` and paint it off the ramp. A cell
    // whose values were *all* non-finite has nothing to reduce, so it is an absent
    // pair like any other and gets no row.
    let (firsts, members) = group_cells(&xk, &yk, |i| vs.get(i).is_some_and(|v| v.is_finite()));
    let vals: Vec<f64> = members.iter()
        .map(|m| { let mut c: Vec<f64> = m.iter().map(|&i| vs[i]).collect(); agg.reduce(&mut c) })
        .collect();
    let base = DataFrame::new().with_float(val_field, vals);
    let base = xk.column(base, x_field, &firsts, df);
    yk.column(base, y_field, &firsts, df)
}

/// How one position axis says where its cells are — the four extent descriptions
/// (spec §5) reduced to the two a *mesh* can be built from, read one axis at a time.
///
/// A cut axis carries a layout and a number per row; a slotted one carries a category
/// per row and the ordered list of categories. Both answer the same two questions —
/// *how many cells* and *which cell is this row in* — so [`bin2d_agg`] below asks
/// them per axis and never learns which combination it was handed. That is what makes
/// the summary heatmap, the mixed summary mesh and the confusion matrix one function:
/// the extent description was always per axis, and only the code that read it was not.
enum CellAxis<'a> {
    Cut(&'a [f64], BinLayout),
    Slot(&'a [String], Vec<String>),
}

impl<'a> CellAxis<'a> {
    /// `cut` is the layout a facet resolved for this axis across its panels; a
    /// slotted axis ignores it, because its cells are the categories and
    /// `categories_across` already reads every panel's frames at once.
    fn of(df: &'a DataFrame, field: &str, spec: Option<&BinSpec>, cut: Option<&BinLayout>) -> Option<Self> {
        if let Some(c) = df.str_col(field) {
            return Some(CellAxis::Slot(c, crate::data::categories_across(&[df], field)));
        }
        let c = df.float_col(field)?;
        cut.copied().or_else(|| bin_layout(c, spec)).map(|l| CellAxis::Cut(c, l))
    }

    fn k(&self) -> usize {
        match self {
            CellAxis::Cut(_, l) => l.k,
            CellAxis::Slot(_, cats) => cats.len(),
        }
    }

    /// Which cell row `i` falls in, or `None` when it falls in none — a non-finite
    /// number, or a category outside the declared levels. Dropping the row is
    /// [`bin2d`]'s rule: the cell it would land in is not the one its data names.
    fn index(&self, i: usize) -> Option<usize> {
        match self {
            CellAxis::Cut(vals, l) => {
                let v = *vals.get(i)?;
                v.is_finite().then(|| l.cell(v))
            }
            CellAxis::Slot(vals, cats) => {
                let v = vals.get(i)?;
                cats.iter().position(|c| c == v)
            }
        }
    }
}

/// Cut a plane into cells and reduce a **named column** inside each — the summary
/// heatmap, and [`bin2d`]'s twin exactly as [`agg2d`] is [`count2d`]'s.
///
/// **A cut is an extent description, and the tally was never `bin`'s to keep**
/// (spec §5). `bin2d` answers *where are the cells* and *how many rows are in each*;
/// composed with a value statistic it keeps the first answer and gives up the second,
/// so this function is `bin2d` with `counts[…] += 1` replaced by `cells[…].push(v)`
/// and the same four edge columns published at the end. The mesh does not move — a
/// summary heatmap and the histogram of the same two columns cut identically, which
/// is what lets a reader compare them.
///
/// **One function for three meshes**, because [`CellAxis`] reads each axis's extent
/// description on its own: both axes cut is the summary heatmap, one cut and one
/// slotted is the mixed summary mesh, and neither cut is the tile plot — which is
/// [`agg2d`]'s job and never arrives here, since a layer with no `bin` takes the
/// other branch. The mixed mesh needed no second function this time, which is the
/// 2026-07-25 mixed-mesh ruling paying off rather than being re-derived.
///
/// One row per **non-empty** cell, and a non-finite value dropped rather than
/// poisoning its cell — [`agg2d`]'s two rules, kept for [`agg2d`]'s reasons. A cell
/// nothing landed in has no mean, which is an absence and not a zero.
#[allow(clippy::too_many_arguments)]
pub fn bin2d_agg(
    df: &DataFrame, x_field: &str, y_field: &str, val_field: &str,
    agg: AggFn, spec: Option<&BinSpec>, cut: BinCut,
) -> DataFrame {
    let Some(vs) = df.float_col(val_field) else { return DataFrame::new() };
    let (Some(ax), Some(ay)) = (
        CellAxis::of(df, x_field, spec, cut.x.as_ref()),
        CellAxis::of(df, y_field, spec, cut.y.as_ref()),
    ) else { return DataFrame::new() };

    // A different mesh puts different rows in different cells, so the tiling is
    // asked *before* anything is measured — the same order [`bin2d`] asks it in, and
    // the reason the tiling ruling put the parameter on `bin` rather than on the
    // mark. `legality::check_tiling` has already refused `hex` on anything but a
    // plane, so both axes are cut whenever this branch is reachable.
    if spec.and_then(|s| s.tiling.as_deref()) == Some("hex") {
        if let (CellAxis::Cut(xs, lx), CellAxis::Cut(ys, ly)) = (&ax, &ay) {
            return bin2d_hex_agg(x_field, y_field, val_field, xs, ys, vs, lx, ly, agg);
        }
    }

    let (kx, ky) = (ax.k(), ay.k());
    if kx == 0 || ky == 0 { return DataFrame::new() }

    let mut cells: Vec<Vec<f64>> = vec![Vec::new(); kx * ky];
    for (i, &v) in vs.iter().enumerate() {
        if !v.is_finite() { continue }
        let (Some(cx), Some(cy)) = (ax.index(i), ay.index(i)) else { continue };
        cells[cy * kx + cx].push(v);
    }

    // Two accumulators per axis: the center, which every extent description has and
    // which rides on the plot's own position column, and the pair of edges, which
    // only a *cut* axis publishes — a slot's bounds are already held by the scale
    // (`build_axis` puts category k at k over [k−½, k+½]), so publishing them here
    // would be a second opinion about where a category sits.
    let mut xs_out: Vec<f64> = Vec::new();
    let mut ys_out: Vec<f64> = Vec::new();
    let mut xk_out: Vec<String> = Vec::new();
    let mut yk_out: Vec<String> = Vec::new();
    let (mut start, mut end) = (Vec::new(), Vec::new());
    let (mut lower, mut upper) = (Vec::new(), Vec::new());
    let mut vals: Vec<f64> = Vec::new();

    for j in 0..ky {
        for i in 0..kx {
            let cell = &mut cells[j * kx + i];
            if cell.is_empty() { continue }
            match &ax {
                CellAxis::Cut(_, l) => {
                    let (a, b) = (l.mn + i as f64 * l.step, l.mn + (i + 1) as f64 * l.step);
                    xs_out.push(midpoint(a, b));
                    start.push(a);
                    end.push(b);
                }
                CellAxis::Slot(_, cats) => xk_out.push(cats[i].clone()),
            }
            match &ay {
                CellAxis::Cut(_, l) => {
                    let (a, b) = (l.mn + j as f64 * l.step, l.mn + (j + 1) as f64 * l.step);
                    ys_out.push(midpoint(a, b));
                    lower.push(a);
                    upper.push(b);
                }
                CellAxis::Slot(_, cats) => yk_out.push(cats[j].clone()),
            }
            vals.push(agg.reduce(cell));
        }
    }

    let mut out = DataFrame::new().with_float(val_field, vals);
    out = match &ax {
        CellAxis::Cut(..) => out.with_float(x_field, xs_out)
            .with_float(CELL_START, start).with_float(CELL_END, end),
        CellAxis::Slot(..) => keyed(out, x_field, xk_out, df),
    };
    match &ay {
        CellAxis::Cut(..) => out.with_float(y_field, ys_out)
            .with_float(CELL_LOWER, lower).with_float(CELL_UPPER, upper),
        CellAxis::Slot(..) => keyed(out, y_field, yk_out, df),
    }
}

/// The **two-dimensional form of the pair transforms** — [`agg2d`]'s twin, and the
/// piece that lets a whisker and a box stand in the cube (spec §15).
///
/// `agg2d` reduces a named column to **one** value per cell; these reduce it to a
/// *pair* — a low and a high — with whatever a particular statistic carries beside
/// them (a center for `confidence`, the quartiles and the outliers for `box`). The
/// grouping is identical, and so is the reason it can be: **one key or two is a fact
/// about the mark, never about what `range` means** (Law 2, and the sentence `AggFn`
/// already carries for the five reductions). The per-cell arithmetic is `extents_of`,
/// `ci_of` and `box_stat`, the same functions the one-key forms call.
///
/// Rows come out in the low/high pairing every pair transform uses, so `interval`,
/// `ribbon` and `box` read a cell exactly as they read a slot and no mark learns a
/// second output contract. `box` additionally appends its outlier rows, flagged by a
/// `NaN` in `middle`, which is that mark's existing sentinel.
///
/// A cell whose values are all non-finite has nothing to summarize and gets no row —
/// the absent-pair rule `agg2d` and `count2d` already follow.
pub fn pairs2d(
    df: &DataFrame, x_field: &str, y_field: &str, val_field: &str,
    kind: &Transform, conf: Option<&ConfidenceSpec>, bx: Option<&BoxSpec>,
    rng: Option<&RangeSpec>, dev: Option<&DeviationSpec>,
) -> DataFrame {
    // Both keys present and the value column numeric. A key is a category, or a
    // number standing at its own place: a whisker in the cube on a floor of numbers
    // groups the rows at each exact point (ruled 2026-12-12), as a zone's summary
    // groups by a date or a grid's values.
    let (Some(xk_in), Some(yk_in), Some(vs)) =
        (CellKeys::of(df, x_field), CellKeys::of(df, y_field), df.float_col(val_field)) else {
        return DataFrame::new();
    };
    let (firsts, members) = group_cells(&xk_in, &yk_in, |i| vs.get(i).is_some_and(|v| v.is_finite()));
    let cells: Vec<Vec<f64>> = members.iter().map(|m| m.iter().map(|&i| vs[i]).collect()).collect();

    let level = conf.and_then(|s| s.level).unwrap_or(0.95);
    let tukey = bx.and_then(|s| s.whiskers.as_deref()) != Some("range");

    // Each output row names its cell by the cell's first input row, so the key
    // columns are written once, by `CellKeys::column`, as `agg2d` writes them.
    let mut rows: Vec<usize> = Vec::new();
    let (mut vals, mut ctr) = (Vec::new(), Vec::new());
    let (mut lower, mut middle, mut upper) = (Vec::new(), Vec::new(), Vec::new());
    for (&first, cell) in firsts.iter().zip(cells.iter()) {
        let mut push = |v: f64| { rows.push(first); vals.push(v); };
        match kind {
            Transform::Confidence => {
                let (lo, hi, c) = ci_of(cell, level);
                push(lo); ctr.push(c);
                push(hi); ctr.push(c);
            }
            // The same triple from the same function the one-key reading calls,
            // so a cube's spread band and a panel's report one number (Law 2).
            Transform::Deviation => {
                let (lo, hi, c) = sd_band_of(cell, dev.and_then(|s| s.multiplier).unwrap_or(1.0));
                push(lo); ctr.push(c);
                push(hi); ctr.push(c);
            }
            Transform::StandardError => {
                let (lo, hi, c) = se_band_of(cell, dev.and_then(|s| s.multiplier).unwrap_or(1.0));
                push(lo); ctr.push(c);
                push(hi); ctr.push(c);
            }
            Transform::Box => {
                let st = box_stat(cell, tukey);
                push(st.w_lo); lower.push(st.q1); middle.push(st.median); upper.push(st.q3);
                push(st.w_hi); lower.push(st.q1); middle.push(st.median); upper.push(st.q3);
                for &o in &st.outliers {
                    push(o);
                    lower.push(f64::NAN); middle.push(f64::NAN); upper.push(f64::NAN);
                }
            }
            // `range`, and the default for anything else that pairs. The band is
            // `range_pair`'s, the same function the one-key reading calls, so a
            // cell and a slot cannot report different quartiles.
            _ => {
                let (lo, hi) = range_pair(cell, rng);
                push(lo);
                push(hi);
            }
        }
    }

    let mut out = DataFrame::new().with_float(val_field, vals);
    if !ctr.is_empty() { out = out.with_float(SPAN_CENTER, ctr); }
    if !lower.is_empty() {
        out = out.with_float("lower", lower).with_float("middle", middle).with_float("upper", upper);
    }
    let out = xk_in.column(out, x_field, &rows, df);
    yk_in.column(out, y_field, &rows, df)
}

/// Cut the plane into **hexagons** and count what lands in each — Carr's tiling
/// (1987), and the reason it exists is a defect in the rectangular one.
///
/// A square mesh lines its cell centers up in rows *and* columns, and the eye
/// reads that regularity as if it were in the data. A hexagonal mesh staggers
/// alternate rows, so no such lattice is there to be seen. Wilkinson states it
/// exactly: "rectangular bins lead the eye to align bin centers and to see
/// regularity where there is none."
///
/// **Pointy-top hexagons**, matching Carr's `hexbin` and every implementation
/// since, so a reader who knows the plot recognizes it.
///
/// *The assignment is two interleaved rectangular lattices*, which is the
/// standard trick and is exact rather than approximate: hexagon centers are
/// precisely the union of a lattice at the integers and one offset by half a
/// step in both directions, so "which hexagon contains this point" is "which of
/// those two candidate centers is nearer". The metric weights the vertical
/// difference by 3 because the working space is stretched: one `sy` unit is
/// √3 `sx` units, which is what makes the two lattices interleave into a
/// *regular* hexagonal one rather than a squashed one.
///
/// *Regular on the page when the panel is square.* Both axes are normalized to
/// the same number of steps, so a hexagon is regular in that space and the panel
/// then stretches it by whatever the panel's own aspect is. This is what `hexbin`
/// exposes as `shape` and what ggplot2 does silently; the honest fix is a
/// square-panel hint in the layout, already parked for `polar`, which wants the
/// identical thing for its circles.
/// The hexagonal mesh itself — which cell a point falls in, and how big a cell is —
/// held apart from what gets *measured* in it.
///
/// Extracted when the summary heatmap gained its hexagonal reading (2026-07-26). A
/// tally and a reduction must land on the **same** mesh or the two plots of one pair
/// of columns cannot be compared, and two copies of this arithmetic is two chances to
/// disagree about where a hexagon is — the hand-maintained-list-beside-a-generated-one
/// failure, in geometry. `CELL_START`'s contract is the rectangular version of the
/// same care.
struct HexMesh {
    cx_unit: f64,
    cy_unit: f64,
    mn_x: f64,
    mn_y: f64,
}

impl HexMesh {
    fn of(lx: &BinLayout, ly: &BinLayout) -> Self {
        let sqrt3 = 3.0_f64.sqrt();
        // One step across x is one bin; one step up y is √3 bins, which is what puts
        // the two lattices at the right vertical spacing to interleave regularly.
        let k = lx.k.max(1) as f64;
        let x_span = (lx.step * lx.k as f64).max(1e-12);
        let y_span = (ly.step * ly.k as f64).max(1e-12);
        HexMesh {
            cx_unit: x_span / k,          // data units per `sx` step
            cy_unit: y_span * sqrt3 / k,  // data units per `sy` step
            mn_x: lx.mn,
            mn_y: ly.mn,
        }
    }

    /// Which hexagon `(vx, vy)` falls in, keyed on **doubled** lattice coordinates so
    /// a half-step is still an integer and the two interleaved lattices share one map
    /// with no rounding to argue about.
    fn key(&self, vx: f64, vy: f64) -> Option<(i64, i64)> {
        if !vx.is_finite() || !vy.is_finite() {
            return None;
        }
        let sx = (vx - self.mn_x) / self.cx_unit;
        let sy = (vy - self.mn_y) / self.cy_unit;

        // Lattice A: centers on the integers.
        let (ja, ia) = (sx.round(), sy.round());
        let da = (sx - ja).powi(2) + 3.0 * (sy - ia).powi(2);
        // Lattice B: centers on the half-steps of both axes.
        let (jb, ib) = (sx.floor() + 0.5, sy.floor() + 0.5);
        let db = (sx - jb).powi(2) + 3.0 * (sy - ib).powi(2);

        Some(if da <= db {
            ((ja * 2.0) as i64, (ia * 2.0) as i64)
        } else {
            ((jb * 2.0) as i64, (ib * 2.0) as i64)
        })
    }

    fn center(&self, (j, i): (i64, i64)) -> (f64, f64) {
        (self.mn_x + (j as f64 / 2.0) * self.cx_unit,
         self.mn_y + (i as f64 / 2.0) * self.cy_unit)
    }

    /// A hexagon's own size, in each column's own units. Half the horizontal
    /// spacing across, and a third of an `sy` step up — the pointy-top geometry,
    /// where the circumradius is width/√3 and the top vertex sits one of those
    /// above the center.
    fn half_extent(&self) -> (f64, f64) {
        (self.cx_unit / 2.0, self.cy_unit / 3.0)
    }

    /// Row-major, so the emitted order is stable across runs — a `HashMap`'s is not,
    /// and an unstable order would make two renders of one spec differ.
    fn ordered(keys: impl Iterator<Item = (i64, i64)>) -> Vec<(i64, i64)> {
        let mut ks: Vec<(i64, i64)> = keys.collect();
        ks.sort_unstable_by_key(|&(j, i)| (i, j));
        ks
    }

    /// The four columns every hexagonal cell publishes, whatever was measured in it.
    fn frame(&self, x_field: &str, y_field: &str, keys: &[(i64, i64)]) -> DataFrame {
        let (cxs, cys): (Vec<f64>, Vec<f64>) = keys.iter().map(|&k| self.center(k)).unzip();
        let (dx, dy) = self.half_extent();
        let n = keys.len();
        DataFrame::new()
            .with_float(x_field, cxs.clone())
            .with_float(y_field, cys.clone())
            .with_float(CELL_X, cxs)
            .with_float(CELL_Y, cys)
            .with_float(CELL_DX, vec![dx; n])
            .with_float(CELL_DY, vec![dy; n])
    }
}

fn bin2d_hex(
    x_field: &str, y_field: &str, xs: &[f64], ys: &[f64],
    lx: &BinLayout, ly: &BinLayout,
) -> DataFrame {
    let mesh = HexMesh::of(lx, ly);
    let mut cells: std::collections::HashMap<(i64, i64), u32> = std::collections::HashMap::new();
    for (&vx, &vy) in xs.iter().zip(ys.iter()) {
        if let Some(key) = mesh.key(vx, vy) {
            *cells.entry(key).or_insert(0) += 1;
        }
    }
    let keys = HexMesh::ordered(cells.keys().copied());
    let counts: Vec<f64> = keys.iter().map(|k| cells[k] as f64).collect();
    mesh.frame(x_field, y_field, &keys).with_float(CELL_COUNT, counts)
}

/// [`bin2d_hex`]'s reducing twin — the summary heatmap on a hexagonal mesh.
///
/// The same relation [`bin2d_agg`] has to [`bin2d`], one tiling over, and the
/// evidence that the tiling ruling still holds under composition: a different mesh
/// puts different rows in different cells, and it does that identically whether the
/// cell is then counted or reduced. So the mesh is [`HexMesh`] in both and only the
/// accumulator differs — `u32` against `Vec<f64>`.
///
/// One row per **non-empty** cell, and a non-finite value dropped rather than
/// poisoning its cell, exactly as in the rectangular reading.
fn bin2d_hex_agg(
    x_field: &str, y_field: &str, val_field: &str, xs: &[f64], ys: &[f64], vs: &[f64],
    lx: &BinLayout, ly: &BinLayout, agg: AggFn,
) -> DataFrame {
    let mesh = HexMesh::of(lx, ly);
    let mut cells: std::collections::HashMap<(i64, i64), Vec<f64>> = std::collections::HashMap::new();
    for ((&vx, &vy), &v) in xs.iter().zip(ys.iter()).zip(vs.iter()) {
        if !v.is_finite() { continue }
        if let Some(key) = mesh.key(vx, vy) {
            cells.entry(key).or_default().push(v);
        }
    }
    let keys = HexMesh::ordered(cells.keys().copied());
    let vals: Vec<f64> = keys.iter()
        .map(|k| agg.reduce(cells.get_mut(k).expect("key came from the map"))).collect();
    mesh.frame(x_field, y_field, &keys).with_float(val_field, vals)
}

// ---------------------------------------------------------------------------
// density in two dimensions — one field, and the two geometries a mark draws it as
//
// The dimensionality is read off the **mark**, never asked for (spec §5): a `line`
// leaves an axis free to measure the density along, so `line * density` estimates
// one; a `path` and a `zone` have no measure axis, so `density` cuts both and the
// measure goes to `color`. That is the same sentence `bin` is read by one section
// up, and the same rule decides both.
//
// What each mark then does with the field is the `step` ruling — the mark chooses
// the geometry, the transform stays constant. A `zone` draws a field as *cells*
// (`density2d_cells`, the smooth heatmap); a `path` draws it as its *iso-lines*
// (`density2d_contour`, the contour plot), because a path is the mark that strokes
// vertices in the order given, and a contour ring is a closed curve that doubles
// back in x. A `line` would sort that ring into a zigzag, which is why
// `legality::mark_takes_transform` sends the 2-D reading to `path` and not there.
// ---------------------------------------------------------------------------

/// What a 2-D `density` measured in each cell. `bin`'s [`CELL_COUNT`] one reading
/// over: named plainly because it is the column a color legend titles itself from,
/// and the one a user may say out loud as `color(density)`.
pub const FIELD_DENSITY: &str = "density";

/// The iso-value a contour ring was traced at.
///
/// **Numeric**, which is what makes it read correctly through the sequential ramp a
/// stroke's `color` takes when it is handed a measure: every vertex of one ring
/// carries the same level, so the ring comes out one uniform color off the ramp and
/// the legend is a color bar the reader decodes outward-in. A level *is* a quantity
/// — the density the line was cut at — so a categorical hue per level would be
/// throwing the ordering away and asking the reader to recover it from the legend's
/// row order.
pub const FIELD_LEVEL: &str = "level";

/// Which ring a contour vertex belongs to — plumbing, like [`CELL_START`] and
/// `stack_base`, shared by the transform that writes it and the mark that reads it.
///
/// It exists because *level* is not fine enough to stroke by: one level can enclose
/// two separate modes, and joining those two rings into one polyline would draw a
/// segment across the valley between them. So the ring is what breaks the stroke
/// and the level is what colors it — two different questions, which is why they
/// are two columns rather than one compound key.
pub const FIELD_RING: &str = "contour_ring";

/// How many grid points each axis of the field is evaluated on: the layer's
/// `places`, or [`DEFAULT_FIELD_PLACES`].
///
/// 64 is the resolution at which a traced ring stops looking polygonal at ordinary
/// panel sizes; the cost is 64² evaluations, each over a bounded window of rows, so
/// it does not scale with the data the way the naive product would. A count below
/// [`MIN_PLACES`] reaches here only with the legality check downgraded, and is
/// raised to it rather than dividing by zero.
fn field_places(spec: Option<&DensitySpec>) -> usize {
    spec.and_then(|s| s.places).unwrap_or(DEFAULT_FIELD_PLACES).max(MIN_PLACES)
}

/// Which column a two-dimensional reading measured its cells by — the name `color`
/// titles itself from, and the one a user may name out loud. `bin` and `count` tally
/// rows; `density` estimates a value; `proportion` is the tally as a share. One
/// function so the mark, the legend and the legality check cannot disagree about
/// what a heatmap is colored by.
///
/// **The four are one class, and it is not "distributional".** What they share is
/// that each **invents its own measurement**: none is handed a measured column to
/// reduce, so each publishes its answer under a name of its own (`count`, `density`,
/// `proportion`) that no column in the user's table had. Every *other* value
/// statistic (`mean`, `sum`, `median`, `max`, `min`) reduces a column the user
/// **names** and writes the answer back into it, so its measure column is the user's
/// own — which is why those five answer `None` here rather than being absent: this
/// function names a *synthesized* column, and they synthesize none.
///
/// The five are read in two dimensions too, by [`agg2d`] and [`reduces_column`]
/// beside it. What decides which of the two functions a layer asks is not the
/// dimension but the class: *were you handed a column to reduce?*
/// **A composed `bin` synthesizes nothing**, so it answers `None` here along with the
/// five. Cut and handed to a statistic it supplies only the extent, and the
/// measurement lands in the column the *user* named — which is what every caller of
/// this function is really asking for, since each of them wants to know *where the
/// number is*, not which transform is present. Reading it the other way is what let
/// `zone * bin * mean` route to the counting branch and paint a tally under a legend
/// titled for a column nobody had reduced. The other three cannot be composed at all
/// (`legality::check_chain_jobs`), so they need no such reading.
///
/// **A partition measures nodes, not cells**, so it answers `None` whatever rides
/// with it. Its measurement is each node's extent along the measure axis, and a
/// `proportion` beside it divides those extents by the total ([`partition_shares`]);
/// it tallies no rows into the cells two categories make. Read as a tally, `zone *
/// partition(…) * proportion` was refused as a tile plot with no `y()`, in a message
/// that never named `partition`. The three whole-picture layouts answer `None` for
/// the same reason: each places and measures its own marks, so a statistic beside one
/// is refused for colliding with it, and not a second time as a tile plot.
pub fn cell_measure(transforms: &[Transform]) -> Option<&'static str> {
    let lays_out = transforms.iter().any(|t| matches!(t,
        Transform::Partition | Transform::Flow | Transform::Layout | Transform::Cluster));
    if lays_out || (transforms.contains(&Transform::Bin) && measures_a_column(transforms)) {
        None
    // `proportion` is asked **first**, because it is a normalizer and so has the last
    // word on what the number is: composed with a `bin` or a `count` the cells hold
    // shares, not tallies, and reading the list in transform order gave `bin` the
    // answer and painted a legend titled `count` over a column of fractions. Composed
    // with one of the five it answers `None` along with them — the measurement is in
    // the user's own column, rescaled in place, so there is no synthesized name.
    } else if transforms.contains(&Transform::Proportion) {
        if measures_a_column(transforms) { None } else { Some(CELL_SHARE) }
    // A density over bins rescales the tally in place, and the cells hold densities.
    } else if density_over_bins(transforms) {
        Some(FIELD_DENSITY)
    } else if transforms.contains(&Transform::Bin) || transforms.contains(&Transform::Count) {
        Some(CELL_COUNT)
    } else if transforms.contains(&Transform::Density) {
        Some(FIELD_DENSITY)
    // A measured field's lines are measured by the level each was cut at, as a
    // density's rings are; the value also rides in the measure's own column.
    } else if transforms.contains(&Transform::Contour) {
        Some(FIELD_LEVEL)
    } else {
        None
    }
}

/// Does this transform sequence measure **into cells**, so that on a mark with no
/// measure axis it reads in two dimensions? The question `render::svg` asks to route a
/// layer, and `zone.rs` asks to know its measurement was made for it.
///
/// Named for the cells rather than for a *field*, which it was called until the tile
/// plot: a `bin` cuts a continuous plane into a mesh and a `density` estimates over
/// one, but a `count` tallies into cells the **categories** already are, and calling
/// that a field would be calling a confusion matrix a density estimate.
pub fn measures_cells(transforms: &[Transform]) -> bool {
    cell_measure(transforms).is_some()
}

/// Run a whole-frame transform separately inside each group, then stack the results
/// back into one frame tagged with the group.
///
/// [`apply_grouped`]'s shape, for the transforms that do **not** go through
/// [`apply`]: a two-dimensional reading is dispatched by the mark (see the note
/// above), so it never passes the per-group split every statistic in `apply` gets for
/// free. Without this a `group` binding on a contour was legal grammar that drew
/// nothing at all — the group column is absent from the transform's output, so the
/// mark writer found no series and returned. A silent drop, which §12 forbids.
///
/// A group's rings are numbered from one again, and that is deliberate: the mark
/// splits a stroke on *runs* of the ring column, and each group's rows are
/// contiguous, so ring 1 of one group can never be joined to ring 1 of another.
pub fn by_group(
    df: &DataFrame,
    group_field: Option<&str>,
    f: impl Fn(&DataFrame) -> DataFrame,
) -> DataFrame {
    by_groups(df, group_field.as_slice(), &f)
}

/// [`by_group`] over any number of columns: run `f` inside every combination of
/// their values, and tag each result with every column it was split by.
///
/// The first column is outermost, so the parts come out in [`split_rank`]'s order.
/// Each column contributes its own category order, a declared factor's included,
/// and each tag carries that column's levels onto the output, so a legend keyed by
/// the second column reads in the order it would have alone. A column that is
/// absent or holds no text splits nothing and is passed over, which keeps a numeric
/// `color`, a ramp, out of the partition.
pub fn by_groups<F: Fn(&DataFrame) -> DataFrame>(df: &DataFrame, fields: &[&str], f: &F) -> DataFrame {
    let Some((&g, rest)) = fields.split_first() else {
        return f(df);
    };
    if !df.str_col(g).is_some_and(|c| !c.is_empty()) {
        return by_groups(df, rest, f);
    }
    // A declared factor's order carries onto the output, as everywhere else.
    let levels = df.levels(g).map(<[String]>::to_vec);
    let parts: Vec<DataFrame> = crate::data::categories_across(&[df], g)
        .iter()
        .filter_map(|gv| {
            let sub = df.filter_str_eq(g, gv);
            if sub.is_empty() { return None; }
            let res = by_groups(&sub, rest, f);
            let n = res.len();
            if n == 0 { return None; }
            let tag = vec![gv.clone(); n];
            Some(match &levels {
                Some(lv) => res.with_levels(g, tag, lv.clone()),
                None => res.with_str(g, tag),
            })
        })
        .collect();
    DataFrame::vconcat(&parts)
}

/// A scalar field on a grid — what a two-dimensional `density` estimates, or what a
/// table measured on a grid holds (`contour`), before any mark has said how to draw
/// it.
///
/// **The grid's lines are stored, not stepped**, so a measured table's uneven
/// spacing is traced where its rows are. A density's grid is regular, and
/// [`Field::regular`] fills its lines with the same `x0 + i·dx` the estimate summed
/// at, so its contours come out bit-identical to the stepped grid's.
///
/// **A crossing with no value is `NaN`**, and every cell that touches one is skipped
/// ([`cell_segments`]): a line stops open at a hole in the table, as a `surface`
/// leaves the same hole open in its sheet.
struct Field {
    nx: usize,
    ny: usize,
    xs: Vec<f64>,
    ys: Vec<f64>,
    /// Row-major in y: `z[j * nx + i]` is the field's value at grid point *(i, j)*.
    z: Vec<f64>,
    /// How far above a level a value **equal** to it is read, so that it counts as
    /// inside. A measured field's values are often whole numbers sitting exactly on
    /// a round level (a 100 m point on the 100 m line); read a hair above it, the
    /// region traced is "at or above 100 m", as maps and R's `contourLines` read it,
    /// and each edge meeting that point is crossed at its own place a hair from the
    /// corner, so the cells around it join into one line rather than all ending at
    /// one corner. A billionth of the field's range: no drawing can show it. An
    /// estimated density never lands on a level exactly and keeps `0.0`, the strict
    /// rule it was always traced with.
    tie: f64,
}

impl Field {
    /// A regular grid of `nx` by `ny` points from `(x0, y0)` in steps of `dx`, `dy`.
    fn regular(nx: usize, ny: usize, x0: f64, y0: f64, dx: f64, dy: f64, z: Vec<f64>) -> Field {
        let xs = (0..nx).map(|i| x0 + i as f64 * dx).collect();
        let ys = (0..ny).map(|j| y0 + j as f64 * dy).collect();
        Field { nx, ny, xs, ys, z, tie: 0.0 }
    }
    fn at(&self, i: usize, j: usize) -> f64 { self.z[j * self.nx + i] }
    fn x(&self, i: usize) -> f64 { self.xs[i] }
    fn y(&self, j: usize) -> f64 { self.ys[j] }
    fn max(&self) -> f64 { self.z.iter().copied().fold(0.0, f64::max) }
}

/// Estimate the density over the plane — a product Gaussian kernel on a
/// [`field_places`] × [`field_places`] lattice (64 × 64 by default),
/// with a per-axis Silverman bandwidth.
///
/// **The kernel is a product of the two axes' kernels**, which is what lets each
/// axis carry its own bandwidth in its own units. The alternative — one radial
/// kernel — would need a single length scale, and the two columns of a scatter
/// rarely measure the same quantity.
///
/// **The grid reaches 3 bandwidths past the data** on every side, as the 1-D curve
/// does, so the outermost iso-line closes inside the lattice instead of being cut
/// off at the data's own extreme.
///
/// **Each row is accumulated into a bounded window** rather than every grid point
/// summing over every row: past four bandwidths a Gaussian contributes less than a
/// ten-thousandth of its peak, so the window is where the arithmetic is, and the
/// cost stops being *grid × rows*.
///
/// **An axis `smoothing` names is smoothed at that length**, the layer's shared one
/// ([`Smoothing`]), already scaled by `adjust`; an axis it leaves `None` takes this
/// group's own.
fn kde2d(xs: &[f64], ys: &[f64], spec: Option<&DensitySpec>, smoothing: Smoothing) -> Option<Field> {
    let rows: Vec<(f64, f64)> = xs.iter().zip(ys.iter())
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .map(|(&a, &b)| (a, b))
        .collect();
    if rows.len() < 2 { return None; }

    let col = |f: fn(&(f64, f64)) -> f64| -> Vec<f64> { rows.iter().map(f).collect() };
    let (cx, cy) = (col(|r| r.0), col(|r| r.1));
    let hx = smoothing.x.unwrap_or_else(|| bandwidth(&cx, 2, spec));
    let hy = smoothing.y.unwrap_or_else(|| bandwidth(&cy, 2, spec));

    let span = |v: &[f64], h: f64| -> (f64, f64) {
        let mn = v.iter().copied().fold(f64::INFINITY, f64::min) - 3.0 * h;
        let mx = v.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 3.0 * h;
        (mn, mx)
    };
    let (x0, x1) = span(&cx, hx);
    let (y0, y1) = span(&cy, hy);
    if !(x1 > x0) || !(y1 > y0) { return None; }

    let (nx, ny) = (field_places(spec), field_places(spec));
    let dx = (x1 - x0) / (nx - 1) as f64;
    let dy = (y1 - y0) / (ny - 1) as f64;
    let mut z = vec![0.0_f64; nx * ny];

    // Four bandwidths of reach, in grid steps, on each axis.
    let wx = ((4.0 * hx / dx).ceil() as usize).max(1);
    let wy = ((4.0 * hy / dy).ceil() as usize).max(1);
    for &(px, py) in &rows {
        let ci = ((px - x0) / dx).round();
        let cj = ((py - y0) / dy).round();
        if !ci.is_finite() || !cj.is_finite() { continue; }
        let (ci, cj) = (ci as isize, cj as isize);
        let i_lo = (ci - wx as isize).max(0) as usize;
        let i_hi = ((ci + wx as isize).max(0) as usize).min(nx - 1);
        let j_lo = (cj - wy as isize).max(0) as usize;
        let j_hi = ((cj + wy as isize).max(0) as usize).min(ny - 1);
        for j in j_lo..=j_hi {
            let v = (y0 + j as f64 * dy - py) / hy;
            let ky = (-0.5 * v * v).exp();
            for i in i_lo..=i_hi {
                let u = (x0 + i as f64 * dx - px) / hx;
                z[j * nx + i] += ky * (-0.5 * u * u).exp();
            }
        }
    }

    // Normalize to a density: each kernel integrates to 2π·hx·hy, and there are
    // `n` of them. The scale never changes a contour's *shape* — the levels are
    // fractions of the peak — but it is what makes `color(density)` a number in
    // the two columns' own units rather than an arbitrary tally.
    let norm = rows.len() as f64 * 2.0 * std::f64::consts::PI * hx * hy;
    for v in &mut z { *v /= norm; }

    Some(Field::regular(nx, ny, x0, y0, dx, dy, z))
}

/// The surface a two-dimensional statistic measures distance and area on (ruled
/// 2026-12-04). **A cut reads coordinates; a size reads the surface.** A cell's edges
/// come from the positions alone, so `bin` cuts the same cells in every space. A
/// size, the area a count is divided by or the distance a kernel spreads over, is
/// the surface's: the plane in a flat plot, `polar()` and the cube, and the earth on
/// a map or a globe, where the positions are longitude and latitude in degrees.
///
/// So on the earth a density is per area of the earth, and it is the same number on
/// every projection and on the globe. Read on the plane of degrees instead, a degree
/// of longitude near the pole counted as much ground as one at the equator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Surface {
    #[default]
    Plane,
    /// The earth. `lat_limit` is the furthest latitude the space draws: 90, or
    /// Mercator's cut, past which nothing can be placed.
    Sphere { lat_limit: f64 },
}

/// Degrees to radians, for the earth's two statistics.
const RAD: f64 = std::f64::consts::PI / 180.0;

/// The rows a statistic on the earth reads: finite, and at a latitude that is a place.
fn places_on_earth(lon: &[f64], lat: &[f64]) -> Vec<(f64, f64)> {
    lon.iter().zip(lat.iter())
        .filter(|(a, b)| a.is_finite() && b.is_finite() && b.abs() <= 90.0)
        .map(|(&a, &b)| (a, b))
        .collect()
}

/// One group's own smoothing length on the earth, in degrees of arc, before
/// `adjust`; `None` when the rows have no spread to read.
///
/// **One length, not one per axis.** On the plane the two columns measure different
/// things, so each axis takes its own. On the earth both are angles on one sphere,
/// and a kernel over distance along the surface has a single width. Silverman's rule
/// is read on each axis of the ground the rows cover: latitude as it is, and
/// longitude times the cosine of each row's latitude, which is how far apart two
/// meridians are there. The two are joined by their geometric mean. A group whose
/// rows lie on one parallel or one meridian has spread on one axis only, and takes
/// that one.
fn sphere_bandwidth(rows: &[(f64, f64)]) -> Option<f64> {
    if rows.len() < 2 { return None }
    let mean_lon = rows.iter().map(|r| r.0).sum::<f64>() / rows.len() as f64;
    let across: Vec<f64> = rows.iter().map(|&(lon, lat)| (lon - mean_lon) * (lat * RAD).cos()).collect();
    let up: Vec<f64> = rows.iter().map(|r| r.1).collect();
    match (own_bandwidth(&across, 2), own_bandwidth(&up, 2)) {
        (Some(a), Some(b)) => Some((a * b).sqrt()),
        (Some(h), None) | (None, Some(h)) => Some(h),
        (None, None) => None,
    }
}

/// Estimate the density over the **earth**: a kernel on the distance along the
/// surface, on a lattice of longitude and latitude, in rows per square degree of
/// the earth's surface (ruled 2026-12-04; [`Surface`]).
///
/// **The kernel is von Mises–Fisher**, the sphere's Gaussian: `exp(−κ(1 − cos θ))`
/// for two places an angle θ apart, with κ = 1/h² for a width `h` in radians. Near
/// its center it is the planar Gaussian of width `h`, so at the equator the number
/// is the one [`kde2d`] gives with both widths `h`. It is evaluated through the
/// haversine, `1 − cos θ = 2 hav θ`, which keeps its precision for places close
/// together, and its normalizing constant is written without `sinh κ`, which
/// overflows for a width under about two degrees.
///
/// **The unit is a square degree of the surface**, the area of a cell one degree on
/// each side at the equator, so a density here and on a flat plot of the same rows
/// agree near the equator, and only the earth's curvature parts them.
///
/// The lattice reaches 3 widths past the rows, as [`kde2d`]'s does, in degrees of arc
/// rather than of longitude: east and west that is wider near the poles, where a
/// degree of longitude is short. It never passes the latitude the space can draw, and
/// it spans at most one turn of longitude. A lattice that spans the whole turn is
/// read across its seam, so rows near one edge are smoothed onto the other.
fn kde2d_sphere(
    lon: &[f64], lat: &[f64], spec: Option<&DensitySpec>, smoothing: Smoothing, lat_limit: f64,
) -> Option<Field> {
    let rows = places_on_earth(lon, lat);
    if rows.len() < 2 { return None; }
    let adjust = spec.and_then(|s| s.adjust).unwrap_or(1.0);
    let h = match smoothing.x {
        Some(h) => h,
        None => (sphere_bandwidth(&rows)? * adjust).max(1e-12),
    };

    let cap = lat_limit.min(90.0);
    let (mut lon_lo, mut lon_hi, mut lat_lo, mut lat_hi) =
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &(a, b) in &rows {
        lon_lo = lon_lo.min(a);
        lon_hi = lon_hi.max(a);
        lat_lo = lat_lo.min(b);
        lat_hi = lat_hi.max(b);
    }
    let y0 = (lat_lo - 3.0 * h).max(-cap);
    let y1 = (lat_hi + 3.0 * h).min(cap);
    // Three widths of arc, in degrees of longitude at the rows' highest latitude.
    let widest = lat_lo.abs().max(lat_hi.abs()).min(90.0);
    let shrink = (widest * RAD).cos();
    let reach = if shrink < 1e-6 { 360.0 } else { (3.0 * h / shrink).min(360.0) };
    let (mut x0, mut x1) = (lon_lo - reach, lon_hi + reach);
    if x1 - x0 >= 360.0 {
        let mid = (lon_lo + lon_hi) / 2.0;
        x0 = mid - 180.0;
        x1 = mid + 180.0;
    }
    let full_turn = x1 - x0 >= 360.0 - 1e-9;
    if !(x1 > x0) || !(y1 > y0) { return None; }

    let (nx, ny) = (field_places(spec), field_places(spec));
    let dx = (x1 - x0) / (nx - 1) as f64;
    let dy = (y1 - y0) / (ny - 1) as f64;
    let mut z = vec![0.0_f64; nx * ny];

    let h_rad = h * RAD;
    let kappa = 1.0 / (h_rad * h_rad);
    let cos_at: Vec<f64> = (0..ny).map(|j| ((y0 + j as f64 * dy) * RAD).cos()).collect();
    // Four widths of reach, as on the plane: past that a kernel adds less than a
    // ten-thousandth of its peak.
    let wy = ((4.0 * h / dy).ceil() as usize).max(1);
    for &(px, py) in &rows {
        let cos_p = (py * RAD).cos();
        let cj = ((py - y0) / dy).round();
        if !cj.is_finite() { continue; }
        let cj = cj as isize;
        let j_lo = (cj - wy as isize).max(0) as usize;
        let j_hi = ((cj + wy as isize).max(0) as usize).min(ny - 1);
        // How far east and west four widths of arc reach, read at the latitude
        // nearest the pole the window touches.
        let near_pole = ((py.abs() + 4.0 * h).min(90.0) * RAD).cos();
        let wide = if near_pole < 1e-6 { 360.0 } else { (4.0 * h / near_pole).min(360.0) };
        let (i_lo, i_hi) = if full_turn || wide >= 180.0 {
            (0, nx - 1)
        } else {
            let lo = ((px - wide - x0) / dx).floor().max(0.0) as usize;
            let hi = (((px + wide - x0) / dx).ceil().max(0.0) as usize).min(nx - 1);
            (lo, hi)
        };
        for j in j_lo..=j_hi {
            let half_up = ((y0 + j as f64 * dy - py) * RAD / 2.0).sin();
            let lat_part = half_up * half_up;
            let coupling = cos_p * cos_at[j];
            for i in i_lo..=i_hi {
                // The half-angle's sine repeats every turn, so a lattice spanning the
                // whole turn is read across its seam with no wrapping of its own.
                let along = x0 + i as f64 * dx - px;
                let half_across = (along * RAD / 2.0).sin();
                let hav = lat_part + coupling * half_across * half_across;
                z[j * nx + i] += (-2.0 * kappa * hav).exp();
            }
        }
    }

    // Each kernel integrates to 2π(1 − e^(−2κ))/κ over the sphere, in steradians;
    // `exp_m1` keeps that exact for a wide kernel and finite for a narrow one. Divided
    // by the square degrees a steradian holds, the density is per square degree.
    let per_kernel = 2.0 * std::f64::consts::PI * -(-2.0 * kappa).exp_m1() / kappa / (RAD * RAD);
    let norm = rows.len() as f64 * per_kernel;
    for v in &mut z { *v /= norm; }

    Some(Field::regular(nx, ny, x0, y0, dx, dy, z))
}

/// The field a two-dimensional `density` estimates, on the surface the space reads.
fn field_on(
    xs: &[f64], ys: &[f64], spec: Option<&DensitySpec>, smoothing: Smoothing, surface: Surface,
) -> Option<Field> {
    match surface {
        Surface::Plane => kde2d(xs, ys, spec, smoothing),
        Surface::Sphere { lat_limit } => kde2d_sphere(xs, ys, spec, smoothing, lat_limit),
    }
}

/// How many iso-lines to trace, and at what values.
///
/// **Equal fractions of the peak**, `i/(k+1)` for *i* in 1..=k, which is the choice
/// that always yields exactly *k* non-empty rings: a level above the peak encloses
/// nothing, and a level at zero encloses the whole grid. Levels are returned
/// ascending, so the outermost ring is traced first and the legend reads outward-in.
fn contour_levels(peak: f64, count: usize) -> Vec<f64> {
    if !(peak > 0.0) { return Vec::new(); }
    (1..=count).map(|i| peak * i as f64 / (count + 1) as f64).collect()
}

/// One line segment of an iso-line, as two endpoints on cell edges.
type Seg = ((f64, f64), (f64, f64));

/// Marching squares over one cell of the field, at one level.
///
/// Each of the four edges is interpolated in a **canonical direction** — bottom and
/// top both run left-to-right, left and right both run bottom-to-top — so the
/// crossing two neighboring cells share is computed from the same two corners in
/// the same order, and comes out bit-identical. That is what lets [`chain`] join
/// segments by exact equality instead of by an epsilon nobody could justify.
///
/// The two **saddle** cases (opposite corners above the level) are resolved by the
/// cell's own average: it says whether the high ground connects through the middle
/// or the low ground does, which is the only information the cell holds. Guessing
/// one way always would put a visible notch in every ring that crossed a saddle.
fn cell_segments(f: &Field, i: usize, j: usize, level: f64) -> Vec<Seg> {
    // A value exactly at the level is read a hair above it (`Field::tie`); with no
    // tie, as for a density, every value is read as it is.
    let read = |v: f64| if v == level { level + f.tie } else { v };
    let (va, vb, vc, vd) = (read(f.at(i, j)), read(f.at(i + 1, j)),
        read(f.at(i + 1, j + 1)), read(f.at(i, j + 1)));
    // A corner the table did not measure: no line crosses this cell, so a line that
    // reaches it ends open, as the sheet `surface` draws has a hole here. A band's
    // field reads that corner as minus infinity instead ([`rimmed`]), and traces it.
    if [va, vb, vc, vd].iter().any(|v| v.is_nan()) { return Vec::new(); }
    let mask = (va > level) as u8
        | (((vb > level) as u8) << 1)
        | (((vc > level) as u8) << 2)
        | (((vd > level) as u8) << 3);
    if mask == 0 || mask == 15 { return Vec::new(); }

    let (xi, xj) = (f.x(i), f.x(i + 1));
    let (yi, yj) = (f.y(j), f.y(j + 1));
    // An edge to a gap (minus infinity) is crossed at its measured end, whatever
    // the level, so every band's hole has one edge.
    let lerp = |v1: f64, v2: f64| -> f64 {
        if v2 == f64::NEG_INFINITY { return 0.0 }
        if v1 == f64::NEG_INFINITY { return 1.0 }
        let d = v2 - v1;
        if d.abs() < 1e-300 { 0.5 } else { ((level - v1) / d).clamp(0.0, 1.0) }
    };
    // At either end the crossing *is* the corner, to the bit, so a hole's edge
    // reached from two different edges of a corner still joins there.
    let along = |a: f64, b: f64, t: f64| if t == 0.0 { a } else if t == 1.0 { b } else { a + t * (b - a) };
    let bottom = || (along(xi, xj, lerp(va, vb)), yi);
    let top    = || (along(xi, xj, lerp(vd, vc)), yj);
    let left   = || (xi, along(yi, yj, lerp(va, vd)));
    let right  = || (xj, along(yi, yj, lerp(vb, vc)));

    let segs = match mask {
        1 | 14 => vec![(left(), bottom())],
        2 | 13 => vec![(bottom(), right())],
        3 | 12 => vec![(left(), right())],
        4 | 11 => vec![(right(), top())],
        6 | 9  => vec![(bottom(), top())],
        7 | 8  => vec![(left(), top())],
        // The saddles. `mask == 5` is the low-left/high-right diagonal, `10` the
        // other; in both, whether the middle belongs to the high ground decides
        // which pair of corners the two segments cut off.
        _ => {
            let middle_high = (va + vb + vc + vd) / 4.0 > level;
            let joined = (mask == 5) == middle_high;
            if joined {
                vec![(bottom(), right()), (left(), top())]
            } else {
                vec![(left(), bottom()), (right(), top())]
            }
        }
    };
    // A corner between two gaps is crossed at that corner on both its edges: a
    // segment of no length, which joins nothing.
    segs.into_iter().filter(|(p, q)| p != q).collect()
}

/// Join loose segments into polylines, following each one end to end.
///
/// Endpoints are matched on their **exact bits**, which is sound because
/// [`cell_segments`] interpolates every shared edge identically from both sides —
/// see its note. A walk that comes back to where it started is a closed ring; one
/// that runs out of segments is an open line ending at the grid's edge. Both are
/// legitimate contours, and the caller draws them the same way.
fn chain(segs: &[Seg]) -> Vec<Vec<(f64, f64)>> {
    let key = |p: (f64, f64)| (p.0.to_bits(), p.1.to_bits());
    let mut at: std::collections::HashMap<(u64, u64), Vec<usize>> = std::collections::HashMap::new();
    for (idx, &(p, q)) in segs.iter().enumerate() {
        at.entry(key(p)).or_default().push(idx);
        at.entry(key(q)).or_default().push(idx);
    }

    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    for start in 0..segs.len() {
        if used[start] { continue; }
        used[start] = true;
        let mut poly = vec![segs[start].0, segs[start].1];

        // Forward, then backward from the other end — an open line can be entered
        // anywhere along it, so one direction is not enough.
        for forward in [true, false] {
            loop {
                let tip = if forward { *poly.last().unwrap() } else { poly[0] };
                if poly.len() > 2 && key(tip) == key(if forward { poly[0] } else { *poly.last().unwrap() }) {
                    break; // already closed
                }
                let Some(next) = at.get(&key(tip)).and_then(|v| v.iter().copied().find(|&i| !used[i]))
                else { break };
                used[next] = true;
                let (p, q) = segs[next];
                let far = if key(p) == key(tip) { q } else { p };
                if forward { poly.push(far) } else { poly.insert(0, far) }
                // Closed when the new tip meets the *other* end. Read as `poly[0]`
                // on both walks, the backward walk met itself (the vertex it had
                // just put there) and stopped after one step, so the rest of an
                // open line came out as a second line from the same point.
                let other = if forward { poly[0] } else { *poly.last().unwrap() };
                if key(far) == key(other) { break; }
            }
        }
        if poly.len() >= 2 { out.push(poly); }
    }
    out
}

/// Trace the field's iso-lines — the contour plot, and what a `path` draws a
/// two-dimensional `density` as.
///
/// One row per **vertex**, carrying the ring it belongs to ([`FIELD_RING`], which
/// breaks the stroke) and the level it was traced at ([`FIELD_LEVEL`], which
/// colors it). Adds **no channel** to the kernel: the level rides a synthesized
/// column exactly as a 2-D bin's count does, unbound by default and namable out
/// loud as `color(level)`.
pub fn density2d_contour(
    df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DensitySpec>, smoothing: Smoothing,
    surface: Surface,
) -> DataFrame {
    // A categorical axis is refused fatally by `legality::check_distribution_axis`
    // before this runs; saying it again here would only double a message the user
    // has read (the guard `bin2d` keeps, for the same reason).
    let (Some(xs), Some(ys)) = (df.float_col(x_field), df.float_col(y_field)) else {
        return DataFrame::new();
    };
    let Some(field) = field_on(xs, ys, spec, smoothing, surface) else { return DataFrame::new() };

    let count = spec.and_then(|s| s.levels).unwrap_or(crate::ir::DEFAULT_LEVELS);
    let levels = contour_levels(field.max(), count);
    let (vx, vy, ring, at) = trace_levels(&field, &levels);

    DataFrame::new()
        .with_float(x_field, vx)
        .with_float(y_field, vy)
        .with_float(FIELD_RING, ring)
        .with_float(FIELD_LEVEL, at)
}

/// The vertices of every iso-line of `field` at each of `levels`, as four columns:
/// x, y, the ring each vertex belongs to (numbered from 1 across all levels), and
/// the level it was traced at. Shared by the estimated field and the measured one,
/// so a `density` and a `contour` are traced by one walk.
fn trace_levels(field: &Field, levels: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let (mut vx, mut vy, mut ring, mut at) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if field.nx < 2 || field.ny < 2 { return (vx, vy, ring, at); }
    let mut rings = 0.0_f64;
    for &level in levels {
        let mut segs = Vec::new();
        for j in 0..field.ny - 1 {
            for i in 0..field.nx - 1 {
                segs.extend(cell_segments(field, i, j, level));
            }
        }
        for poly in chain(&segs) {
            // A peak that only touches a level, read a hair above it, is ringed by
            // a line no drawing can show: dropped. An estimated field never makes one.
            if field.tie > 0.0 && poly_extent(&poly) < field.tie * 1e3 * grid_extent(field) {
                continue;
            }
            rings += 1.0;
            for (px, py) in poly {
                vx.push(px);
                vy.push(py);
                ring.push(rings);
                at.push(level);
            }
        }
    }
    (vx, vy, ring, at)
}

/// The larger side of the box around a line's vertices.
fn poly_extent(poly: &[(f64, f64)]) -> f64 {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &(x, y) in poly {
        x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y);
    }
    (x1 - x0).max(y1 - y0)
}

/// The larger side of the grid, in its own units, over the field's range: what
/// turns the tie (a fraction of the range) into a fraction of the grid's width.
fn grid_extent(f: &Field) -> f64 {
    let span = |v: &[f64]| v.last().copied().unwrap_or(0.0) - v.first().copied().unwrap_or(0.0);
    let (lo, hi) = f.z.iter().copied().filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let range = if hi > lo { hi - lo } else { 1.0 };
    span(&f.xs).abs().max(span(&f.ys).abs()) / range
}

/// The field a table **measured** on a grid: `measure` at each crossing of the
/// distinct `x` and `y` values, read through [`Lattice`] as a `surface` reads its
/// sheet, with `NaN` where the table has no row.
///
/// `None` when a column is missing or the grid has fewer than two lines on an
/// axis, where no cell exists to trace through. Two rows on one crossing are
/// refused before this runs (`legality`), as they are for a `surface`.
fn measured_field(df: &DataFrame, x_field: &str, y_field: &str, measure: &str) -> Option<Field> {
    let (xs, ys, zs) = (df.float_col(x_field)?, df.float_col(y_field)?, df.float_col(measure)?);
    let lat = crate::data::Lattice::of(xs, ys)?;
    let (nx, ny) = (lat.xs.len(), lat.ys.len());
    if nx < 2 || ny < 2 { return None; }
    let mut z = vec![f64::NAN; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            if let Some(r) = lat.at(i, j) {
                z[j * nx + i] = zs.get(r).copied().filter(|v| v.is_finite()).unwrap_or(f64::NAN);
            }
        }
    }
    let (lo, hi) = z.iter().copied().filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let tie = if hi > lo { (hi - lo) * 1e-9 } else { 0.0 };
    Some(Field { nx, ny, xs: lat.xs, ys: lat.ys, z, tie })
}

/// The same field inside a **rim** that lies below every level, so each level set
/// closes along the grid's border instead of running off it.
///
/// What a *region* needs and a line does not. A measured field, unlike an estimated
/// one, is not near zero at its edges: the volcano is 100 m high where the survey
/// stops. Its lines end open at the border, which is right for a stroke, but a band
/// filled between two of them, or a terrace standing on one, has to be a closed
/// ring. The rim sits at the border's own coordinates, so the closing run lies on
/// the border exactly.
///
/// A **gap** in the table is read as minus infinity, below every level as the rim
/// is, so a band goes around it rather than across it. It is not given the rim's
/// finite value: an edge from a measured crossing to the gap would then be crossed
/// at a different place for each level, and around the hole each lower band would
/// show as a thin strip of its own color. At minus infinity every level crosses
/// that edge at the measured crossing itself ([`cell_segments`]), so every band
/// leaves the same hole (ruled 2026-12-10).
fn rimmed(field: &Field, below: f64) -> Field {
    let (nx, ny) = (field.nx + 2, field.ny + 2);
    let mut xs = Vec::with_capacity(nx);
    xs.push(field.xs[0]);
    xs.extend_from_slice(&field.xs);
    xs.push(field.xs[field.nx - 1]);
    let mut ys = Vec::with_capacity(ny);
    ys.push(field.ys[0]);
    ys.extend_from_slice(&field.ys);
    ys.push(field.ys[field.ny - 1]);
    let mut z = vec![below; nx * ny];
    for j in 0..field.ny {
        for i in 0..field.nx {
            let v = field.at(i, j);
            z[(j + 1) * nx + i + 1] = if v.is_finite() { v } else { f64::NEG_INFINITY };
        }
    }
    Field { nx, ny, xs, ys, z, tie: field.tie }
}

/// About `target` **round numbers strictly inside** `(lo, hi)`: the levels a
/// measured field is cut at (spec §5, ruled 2026-12-10).
///
/// A map prints 100 m, 120 m and 140 m, not fractions of its highest point, and a
/// measured field crosses every round number inside its range, so no level comes
/// out empty. The step is a power of ten times 1, 2 or 5, the one whose count of
/// levels lands nearest the target; on a tie the fewer lines win. Each level is
/// computed as a whole multiple of the step's digits and then scaled once, so 0.3
/// is written `0.3`, never `0.30000000000000004`.
pub fn measured_levels(lo: f64, hi: f64, target: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite() && hi > lo) { return Vec::new(); }
    let target = target.max(1);
    let e0 = ((hi - lo) / target as f64).log10().floor() as i32;
    let at = |m: f64, e: i32, k: i64| -> f64 {
        let digits = k as f64 * m;
        if e >= 0 { digits * 10_f64.powi(e) } else { digits / 10_f64.powi(-e) }
    };
    let mut best: Option<(usize, f64, i32)> = None; // (distance, mantissa, exponent)
    let mut best_count = 0usize;
    for e in (e0 - 1)..=(e0 + 1) {
        for m in [1.0, 2.0, 5.0] {
            let step = at(m, e, 1);
            if !(step > 0.0 && step.is_finite()) { continue; }
            let first = (lo / step).floor() as i64 + 1;
            let last = (hi / step).ceil() as i64 - 1;
            let count = (first..=last).filter(|&k| { let v = at(m, e, k); v > lo && v < hi }).count();
            if count == 0 { continue; }
            let dist = count.abs_diff(target);
            let better = match best {
                None => true,
                Some((d, _, _)) => dist < d || (dist == d && count < best_count),
            };
            if better { best = Some((dist, m, e)); best_count = count; }
        }
    }
    let Some((_, m, e)) = best else { return Vec::new() };
    let step = at(m, e, 1);
    let first = (lo / step).floor() as i64 + 1;
    let last = (hi / step).ceil() as i64 - 1;
    (first..=last).map(|k| at(m, e, k)).filter(|&v| v > lo && v < hi).collect()
}

/// Trace the level sets of a **measured** field — the contour map, and what a
/// `path`, a `zone` or a `surface` draws `contour` as.
///
/// The rows are density's rings ([`FIELD_RING`], [`FIELD_LEVEL`]), so every mark
/// that draws a density's levels draws these unchanged, and the measure column
/// itself carries each vertex's level: the line at 120 m *is* at 120 m, so
/// `color(elevation)` colors it and `z(elevation)` raises it to that height.
///
/// `closed` traces the rimmed field ([`rimmed`]) for a mark that fills or stands on
/// its rings, from the lowest value measured up; a `path` traces the field as
/// measured, its lines open at the border.
pub fn measured_contour(
    df: &DataFrame, x_field: &str, y_field: &str, measure: &str, spec: Option<&crate::ir::ContourSpec>,
    closed: bool,
) -> DataFrame {
    let Some(field) = measured_field(df, x_field, y_field, measure) else { return DataFrame::new() };
    let (lo, hi) = field.z.iter().copied().filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let count = spec.and_then(|s| s.levels).unwrap_or(crate::ir::DEFAULT_LEVELS);
    // **Named values are traced as named** (ruled 2026-12-12): `contour(at = 0)` is
    // the curve where a function of `x` and `y` is zero. In order, since a band
    // lies between two neighbors; the check has refused a repeat and any value
    // outside the range the table measures.
    let mut levels = match spec.and_then(|s| s.at.as_ref()) {
        Some(at) => {
            let mut at: Vec<f64> = at.iter().copied().filter(|v| v.is_finite()).collect();
            at.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            at
        }
        None => measured_levels(lo, hi, count),
    };
    // A band or a terrace starts at the lowest value measured: the rows under the
    // first round level were measured too, and leaving their band empty would read
    // as a gap in the data (ruled 2026-12-10). A density has no such band, since
    // below its lowest level the rows are absent. A line has none either: the
    // border of the grid is not a level.
    if closed && lo.is_finite() {
        levels.insert(0, lo);
    }
    let field = if closed { rimmed(&field, lo - (hi - lo).abs().max(1.0)) } else { field };
    let (vx, vy, ring, at) = trace_levels(&field, &levels);
    let mut out = DataFrame::new()
        .with_float(x_field, vx)
        .with_float(y_field, vy)
        .with_float(FIELD_RING, ring);
    if measure != x_field && measure != y_field && measure != FIELD_RING && measure != FIELD_LEVEL {
        out = out.with_float(measure, at.clone());
    }
    out.with_float(FIELD_LEVEL, at)
}

/// Paint the field's cells — the smooth heatmap, and what a `zone` draws a
/// two-dimensional `density` as.
///
/// The rectangular extent contract, unchanged from `bin2d`: a center on the two
/// position columns and four edges beside it, read through [`cell_bounds`]. A grid
/// cell *is* a rectangle, so it takes the rectangular form rather than the
/// center-and-half-extent pair `hex` needed — which is the output contract doing
/// its job a third time.
///
/// **Every cell is emitted, including the faint ones**, and that is where it parts
/// from `bin2d` deliberately. A bin *counts rows*, so an empty cell means the data
/// did not go there and painting it the floor of the ramp would claim a measurement
/// nobody made. A density *estimates a value*, and the estimate exists at every
/// point of the plane — there is no such thing as a cell the estimator had no
/// opinion about, so leaving one out would be the omission rather than the honesty.
pub fn density2d_cells(
    df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DensitySpec>, smoothing: Smoothing,
    surface: Surface,
) -> DataFrame {
    let (Some(xs), Some(ys)) = (df.float_col(x_field), df.float_col(y_field)) else {
        return DataFrame::new();
    };
    let Some(f) = field_on(xs, ys, spec, smoothing, surface) else { return DataFrame::new() };

    let n = (f.nx - 1) * (f.ny - 1);
    let mut cx = Vec::with_capacity(n);
    let mut cy = Vec::with_capacity(n);
    let mut start = Vec::with_capacity(n);
    let mut end = Vec::with_capacity(n);
    let mut lower = Vec::with_capacity(n);
    let mut upper = Vec::with_capacity(n);
    let mut val = Vec::with_capacity(n);
    for j in 0..f.ny - 1 {
        for i in 0..f.nx - 1 {
            let (x0, x1) = (f.x(i), f.x(i + 1));
            let (y0, y1) = (f.y(j), f.y(j + 1));
            cx.push(midpoint(x0, x1));
            cy.push(midpoint(y0, y1));
            start.push(x0);
            end.push(x1);
            lower.push(y0);
            upper.push(y1);
            // The cell's value is its four corners' mean — the field is sampled at
            // grid *points*, and a cell spans four of them.
            val.push((f.at(i, j) + f.at(i + 1, j) + f.at(i, j + 1) + f.at(i + 1, j + 1)) / 4.0);
        }
    }

    DataFrame::new()
        .with_float(x_field, cx)
        .with_float(y_field, cy)
        .with_float(CELL_START, start)
        .with_float(CELL_END, end)
        .with_float(CELL_LOWER, lower)
        .with_float(CELL_UPPER, upper)
        .with_float(FIELD_DENSITY, val)
}

// ---------------------------------------------------------------------------
// count — frequency aggregation
// ---------------------------------------------------------------------------

/// Count occurrences of each unique value in `x_field`.
/// Works on both string and numeric columns.
/// Outputs unique values → `x_field`, counts → `y_field`.
fn count(df: &DataFrame, x_field: &str, y_field: &str) -> DataFrame {
    // No position axis: one tally for the whole frame. `apply_grouped` has already
    // split by the color split when there is one, so "one value for these rows"
    // *is* one value per group — a keyless `bar * count + color(cut)` is one bar
    // per cut, all in the single slot (spec §15).
    if x_field.is_empty() {
        return DataFrame::new().with_float(y_field, vec![df.len() as f64]);
    }

    // String x column
    if let Some(xs) = df.str_col(x_field) {
        let mut entries: Vec<(String, f64)> = Vec::new();
        for x in xs {
            if let Some(e) = entries.iter_mut().find(|(k, _)| k == x) {
                e.1 += 1.0;
            } else {
                entries.push((x.clone(), 1.0));
            }
        }
        let keys:   Vec<String> = entries.iter().map(|(k, _)| k.clone()).collect();
        let counts: Vec<f64>    = entries.iter().map(|(_, c)| *c).collect();
        return keyed(DataFrame::new().with_float(y_field, counts), x_field, keys, df);
    }

    // Numeric x column
    if let Some(xs) = df.float_col(x_field) {
        let mut entries: Vec<(f64, f64)> = Vec::new();
        for &x in xs {
            if let Some(e) = entries.iter_mut().find(|(k, _)| (*k - x).abs() < 1e-12) {
                e.1 += 1.0;
            } else {
                entries.push((x, 1.0));
            }
        }
        entries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let keys:   Vec<f64> = entries.iter().map(|(k, _)| *k).collect();
        let counts: Vec<f64> = entries.iter().map(|(_, c)| *c).collect();
        return DataFrame::new().with_float(x_field, keys).with_float(y_field, counts);
    }

    df.clone()
}

// ---------------------------------------------------------------------------
// proportion — the tally a normalizer falls back to when nothing else measured
// ---------------------------------------------------------------------------

/// `proportion`'s fallback measurement: tally the rows, exactly as [`count`] does.
///
/// **The division is not here**, and that is the whole of what makes `proportion` a
/// normalizer rather than a fifth synthesizing transform (spec §5). It runs once in
/// [`apply`], over the recombined frame, so a share is a fraction of the **whole
/// frame** in every context — with a `color` split bound or without one, and
/// whether the number being rescaled is this tally or a `bin`'s or a `sum`'s.
///
/// Dividing *here* is what made the word mean two things: inside the per-group split
/// each group could see only its own rows, so a keyed `proportion` normalized within
/// its group and `bar * proportion + x(direction) + color(season)` drew a plot
/// summing to 2. The keyless reading had always deferred the division to `apply` for
/// exactly this reason; the keyed one now does the same thing, which is one rule
/// instead of two readings of it.
fn proportion(df: &DataFrame, x_field: &str, y_field: &str) -> DataFrame {
    // No position axis: the whole group is one number, its share of the frame.
    if x_field.is_empty() {
        return DataFrame::new().with_float(y_field, vec![df.len() as f64]);
    }
    count(df, x_field, y_field)
}

// ---------------------------------------------------------------------------
// smooth — LOESS (locally weighted scatter-plot smoother)
// ---------------------------------------------------------------------------

/// How many rows each local fit of a LOESS curve reads: the `⌊n · span⌋` nearest,
/// the rule R's `loess()` uses (ruled 2026-12-02; it was rounded up, one row more
/// than R's on 142 rows, which left the curve a few hundredths off R's). The tricube
/// weight of the farthest of them is zero, so a window of `w` rows fits through
/// `w − 1` that count.
pub fn loess_window(n: usize, span: f64) -> usize {
    (n as f64 * span).floor() as usize
}

/// The window a fit actually reads: [`loess_window`], widened to
/// [`loess_min_window`] for a group so small that the default span leaves it
/// less, and never more than the group. A span that was written is refused before
/// this when it leaves less (`legality`), so only the default is ever widened, and
/// the default never turns a group away once [`fit_min_rows`] holds.
pub fn loess_fit_window(t: &Transform, n: usize, span: f64) -> usize {
    loess_window(n, span).max(loess_min_window(t)).max(2).min(n)
}

/// Whether every local fit over these rows reads one value of `x`, which draws a
/// staircase: flat at one value's mean, then a jump to the next (ruled 2026-12-22).
/// The farthest row of a window has no weight, so a window that reaches only from
/// one value of `x` to its nearest neighbor fits through that one value's rows, and
/// they give a mean with no slope. Two values of `x` always end this way, and so do
/// more of them under a span that reads less than two values' rows.
///
/// **Asked of the counts and never of the distances**, so the legality check, which
/// reads the table, and the transform, which on a log axis reads logarithms, cannot
/// answer differently. A value between two others counts only when either neighbor
/// alone would fill the window, so this is true only of a fit that is a staircase
/// at any spacing. `counts` is [`value_counts`].
fn fits_no_slope(counts: &[usize], window: usize) -> bool {
    let last = counts.len().saturating_sub(1);
    counts.len() >= 2 && counts.iter().enumerate().all(|(i, &own)| {
        let nearest = match i {
            0 => counts[1],
            i if i == last => counts[last - 1],
            i => counts[i - 1].min(counts[i + 1]),
        };
        own + nearest >= window
    })
}

/// How many rows hold each different `x`, in the order of the values.
fn value_counts(xs: &[f64]) -> Vec<usize> {
    let mut sorted = xs.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut counts: Vec<usize> = Vec::new();
    for (i, x) in sorted.iter().enumerate() {
        match counts.last_mut() {
            Some(n) if sorted[i - 1] == *x => *n += 1,
            _ => counts.push(1),
        }
    }
    counts
}

/// The smallest span, in hundredths, that draws a curve through these rows: a window
/// ([`loess_window`]) with rows enough, holding more than one value of `x`. What a
/// message about a span too small suggests instead. A span of 1 always does over
/// three values of `x`, since the window then leaves only the farthest one out.
pub fn least_span(t: &Transform, xs: &[f64]) -> f64 {
    let counts = value_counts(xs);
    (1..=100).map(|h| h as f64 / 100.0)
        .find(|&s| {
            let window = loess_window(xs.len(), s);
            window >= loess_min_window(t) && !fits_no_slope(&counts, window)
        })
        .unwrap_or(1.0)
}

/// The smallest window a LOESS fit takes ([`loess_window`]): what the default span
/// gives the fewest rows each one accepts ([`fit_min_rows`]). A curve needs 3, so
/// that two rows carry weight; a parabola needs three, so a window that thin fits a
/// line instead ([`local_fit`]). A band needs 5, so that four rows carry weight and
/// the parabola misses some of them, which is what the band's width is measured
/// from: through three it passes exactly, and the band was drawn at zero width. A
/// `span` that leaves a group less is refused with the smallest span that would not
/// (`legality`).
pub fn loess_min_window(t: &Transform) -> usize {
    if is_fit_band(t) { 5 } else { 3 }
}

/// The fewest rows a fit is drawn from, read by the transform and by the legality
/// check alike, so the refusal and the `GOG_STRICT=0` fallback agree about which fits
/// exist. Two points are a line and one is a point; three is where a *local*
/// regression has a neighborhood to weight.
///
/// The band needs five. Each local fit gives the farthest row of its window no
/// weight, and a parabola passes exactly through three, so a window needs five rows
/// for four to carry weight and leave a residual to measure the band's width from.
/// With fewer, every fit passed through its rows and the band was drawn at zero
/// width: a curve claiming to be known exactly. Five rows is a window of all five.
///
/// A least-squares line needs two rows, and its band three: the band's width is
/// measured on n − 2 degrees of freedom. Rows that all lie on the line give a band of
/// zero width, which is true of them. Both also need two different `x` values, and a
/// curve and its band three ([`no_fit`]).
pub fn fit_min_rows(t: &Transform) -> usize {
    match t {
        Transform::SmoothBand => 5,
        Transform::Straight => 2,
        Transform::StraightBand => 3,
        _ => 3,
    }
}

/// How many different `x` values a group's rows hold, up to three: a least-squares
/// line has no slope over a single `x`, so every fit needs two, and a curve needs
/// three, since two values can show a slope and never a bend.
pub fn distinct_x(xs: &[f64]) -> usize {
    let Some(&first) = xs.first() else { return 0 };
    let Some(&second) = xs.iter().find(|&&x| x != first) else { return 1 };
    if xs.iter().any(|&x| x != first && x != second) { 3 } else { 2 }
}

/// Why a fit cannot be fitted to one group's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFit {
    /// Fewer rows than [`fit_min_rows`].
    Rows,
    /// Every row has one value of `x`: a line has no slope there, a curve no length.
    OneX,
    /// The rows of a curve have two values of `x`, and two cannot show a bend: every
    /// local fit reads one of them, so the curve is two flat lines and a jump. The
    /// least-squares line is the fit for them.
    TwoX,
    /// A written `span` leaves each local fit fewer rows than [`loess_min_window`].
    Window,
    /// Every local fit reads one value of `x` ([`fits_no_slope`]), so the curve is a
    /// staircase. A wider span reads more values.
    Flat,
}

/// Whether a fit can be fitted to one group, whose `x` values are `xs`, and if not,
/// why. **The one answer the transform and the legality check both read**
/// (ruled 2026-12-02): the transform draws nothing for such a group, and `legality`
/// says which groups those are, or refuses the sentence when no group is left to
/// draw. Asked in the order a reader fixes them: rows first, then their values,
/// then the span. `span` is the one the layer wrote, `None` for the default. The
/// default always holds rows enough ([`loess_fit_window`] widens it), and leaves
/// each fit one value of `x` only where one value holds most of the rows.
pub fn no_fit(t: &Transform, xs: &[f64], span: Option<f64>) -> Option<NoFit> {
    if xs.len() < fit_min_rows(t) { return Some(NoFit::Rows) }
    if distinct_x(xs) < 2 { return Some(NoFit::OneX) }
    if !matches!(t, Transform::Smooth | Transform::SmoothBand) { return None }
    if distinct_x(xs) < 3 { return Some(NoFit::TwoX) }
    let written = span.filter(|s| *s > 0.0 && *s <= 1.0);
    if written.is_some_and(|s| loess_window(xs.len(), s) < loess_min_window(t)) {
        return Some(NoFit::Window);
    }
    let window = loess_fit_window(t, xs.len(), written.unwrap_or(crate::ir::DEFAULT_SPAN));
    fits_no_slope(&value_counts(xs), window).then_some(NoFit::Flat)
}

/// What a fit draws for a group [`no_fit`] turns down: no rows, under the fit's own
/// columns. It used to be the group's rows, unchanged, the `GOG_STRICT=0` fallback
/// behind a refusal of the whole plot. Since the refusal became a note about the
/// groups left out (2026-12-02), this is what every such group draws, and the raw
/// rows would be a scatter passed off as a fit beside the groups that were fitted.
fn unfitted(x_field: &str, y_field: &str, band: bool) -> DataFrame {
    let df = DataFrame::new().with_float(x_field, Vec::new()).with_float(y_field, Vec::new());
    if band { df.with_float(SPAN_CENTER, Vec::new()) } else { df }
}

/// How many places a fit is computed at: the layer's `places`, or
/// [`DEFAULT_FIT_PLACES`]. One function for `smooth`, `straight` and both bands, so
/// a line and its band are computed at the same places. A count below
/// [`MIN_PLACES`] reaches here only with the legality check downgraded.
fn fit_places(places: Option<usize>) -> usize {
    places.unwrap_or(DEFAULT_FIT_PLACES).max(MIN_PLACES)
}

/// One local fit of a LOESS curve at `xi`: a weighted least-squares **parabola**
/// through the `neighbors`, each weighted by the tricube of its distance over `h`,
/// read at `xi`. Returns the fitted value and each neighbor's share of it, `lᵢ`, so
/// that the fit is `Σ lᵢ·yᵢ`; `smooth_band` measures its variance from them.
///
/// **A parabola, as R's `loess()` fits by default** (ruled 2026-12-02). It was a
/// line, which is `lowess`'s degree without `lowess`'s second, robust pass, and so
/// was neither of R's two smoothers: on `mpg` the two curves parted by 7.7 at the
/// right end, and by 5 years where life expectancy bends against GDP. A parabola
/// follows a bend a line cuts across, and R's and ggplot2's curves are the ones a
/// reader compares with. Computed exactly at every place (R's `loess()` interpolates
/// between a few, by default, which moves its curve a little).
///
/// **Too few distinct weighted values for a parabola** (a window of three rows has
/// two with weight) fits the line instead, and one value fits their weighted mean,
/// so every group that drew before still draws. Distances are taken over `h`, so
/// the arithmetic is the same at any scale of `x`.
fn local_fit(pts: &[(f64, f64)], neighbors: &mut dyn Iterator<Item = usize>, xi: f64, h: f64)
    -> (f64, Vec<(usize, f64)>) {
    let h = h.max(1e-12);
    let mut near: Vec<(usize, f64, f64)> = Vec::new(); // (row, v = (x − xi)/h, weight)
    let (mut s0, mut s1, mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut distinct: Vec<f64> = Vec::with_capacity(3);
    for i in neighbors {
        let v = (pts[i].0 - xi) / h;
        let w = (1.0 - v.abs().powi(3)).powi(3).max(0.0);
        if w > 0.0 && distinct.len() < 3 && !distinct.contains(&pts[i].0) {
            distinct.push(pts[i].0);
        }
        s0 += w;
        s1 += w * v;
        s2 += w * v * v;
        s3 += w * v * v * v;
        s4 += w * v * v * v * v;
        near.push((i, v, w));
    }
    // The first row of the inverse of the normal equations: the fit at `xi` is
    // `Σ wᵢ (c0 + c1·vᵢ + c2·vᵢ²) yᵢ`.
    let (c0, c1, c2) = 'coef: {
        if distinct.len() >= 3 {
            let det = s0 * (s2 * s4 - s3 * s3) - s1 * (s1 * s4 - s2 * s3) + s2 * (s1 * s3 - s2 * s2);
            if det.is_finite() && det.abs() > 1e-14 * s0.powi(3) {
                break 'coef ((s2 * s4 - s3 * s3) / det, (s2 * s3 - s1 * s4) / det, (s1 * s3 - s2 * s2) / det);
            }
        }
        if distinct.len() >= 2 {
            let det = s0 * s2 - s1 * s1;
            if det.is_finite() && det.abs() > 1e-14 * s0 * s0 {
                break 'coef (s2 / det, -s1 / det, 0.0);
            }
        }
        if s0 > 0.0 {
            break 'coef (1.0 / s0, 0.0, 0.0);
        }
        // No row carries weight: the plain mean of the window.
        let k = near.len().max(1) as f64;
        let ls: Vec<(usize, f64)> = near.iter().map(|&(i, _, _)| (i, 1.0 / k)).collect();
        let fit = ls.iter().map(|&(i, l)| l * pts[i].1).sum();
        return (fit, ls);
    };
    let ls: Vec<(usize, f64)> = near.iter()
        .map(|&(i, v, w)| (i, w * (c0 + c1 * v + c2 * v * v)))
        .collect();
    let fit = ls.iter().map(|&(i, l)| l * pts[i].1).sum();
    (fit, ls)
}

/// Fit a LOESS curve through `(x_field, y_field)` and evaluate it at `m` evenly
/// spaced x points (100 unless `places` says). Each place's fit is [`local_fit`]'s
/// tricube-weighted parabola through its nearest rows.
///
/// `span` is the one the layer wrote, `None` for the default, 0.75. Each local fit
/// reads the `⌊n · span⌋` nearest rows ([`loess_fit_window`]). A group too small to
/// fit, by rows, by its values of `x` or by a written span's window, draws nothing
/// ([`no_fit`]), and `legality` says which groups those are.
fn smooth(df: &DataFrame, x_field: &str, y_field: &str, m: usize, written: Option<f64>) -> DataFrame {
    // Both axes categorical-checked by `legality::check_distribution_axis` (fatally,
    // and before this runs); see the note on `bin`. Returning the input unchanged is
    // the honest fallback for `GOG_STRICT=0` — but it is *why* this had to move: the
    // raw scatter drawn as if it were the fitted curve looks finished.
    if df.str_col(x_field).is_some() || df.str_col(y_field).is_some() {
        return df.clone();
    }
    let Some(xs) = df.float_col(x_field) else { return df.clone() };
    let Some(ys) = df.float_col(y_field) else { return df.clone() };
    let n = xs.len().min(ys.len());
    if no_fit(&Transform::Smooth, &xs[..n], written).is_some() {
        return unfitted(x_field, y_field, false);
    }
    let span = written.unwrap_or(crate::ir::DEFAULT_SPAN);

    // Sort by x
    let mut pts: Vec<(f64, f64)> = xs[..n].iter()
        .zip(ys[..n].iter())
        .map(|(&x, &y)| (x, y))
        .collect();
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let window  = loess_fit_window(&Transform::Smooth, n, span);
    let x_lo    = pts[0].0;
    let x_hi    = pts[n - 1].0;

    let smooth_x: Vec<f64> = (0..m)
        .map(|i| x_lo + (i as f64 / (m - 1) as f64) * (x_hi - x_lo))
        .collect();

    let smooth_y: Vec<f64> = smooth_x.iter().map(|&xi| {
        // Find the `window` nearest points by |x − xi|
        let mut dists: Vec<(f64, usize)> = pts.iter()
            .enumerate()
            .map(|(i, (px, _))| ((px - xi).abs(), i))
            .collect();
        dists.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let h = dists[window - 1].0.max(1e-12);
        local_fit(&pts, &mut dists[..window].iter().map(|&(_, i)| i), xi, h).0
    }).collect();

    DataFrame::new()
        .with_float(x_field, smooth_x)
        .with_float(y_field, smooth_y)
}

// ---------------------------------------------------------------------------
// straight — the least-squares line, `smooth`'s sibling
// ---------------------------------------------------------------------------

/// One least-squares fit of `y` on `x`: what `straight` draws and what
/// `straight_band` measures its width from. `None` when the rows cannot carry a line:
/// fewer than two, or a single `x`, where the slope is undefined.
struct LeastSquares {
    n: usize,
    x_mean: f64,
    y_mean: f64,
    slope: f64,
    sxx: f64,
    rss: f64,
    x_lo: f64,
    x_hi: f64,
}

impl LeastSquares {
    fn of(xs: &[f64], ys: &[f64]) -> Option<Self> {
        let n = xs.len().min(ys.len());
        if n < 2 { return None; }
        let (xs, ys) = (&xs[..n], &ys[..n]);
        let x_mean = xs.iter().sum::<f64>() / n as f64;
        let y_mean = ys.iter().sum::<f64>() / n as f64;
        // Centered sums, which keep their digits where the raw sums of squares would
        // cancel: a date in seconds is ~1.7e9, and its square swallows a day.
        let sxx: f64 = xs.iter().map(|x| (x - x_mean).powi(2)).sum();
        let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| (x - x_mean) * (y - y_mean)).sum();
        if !(sxx > 0.0) { return None; }
        let slope = sxy / sxx;
        let rss = xs.iter().zip(ys)
            .map(|(x, y)| (y - (y_mean + slope * (x - x_mean))).powi(2))
            .sum();
        let x_lo = xs.iter().cloned().fold(f64::INFINITY, f64::min);
        let x_hi = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        Some(Self { n, x_mean, y_mean, slope, sxx, rss, x_lo, x_hi })
    }

    /// The line at `x`, written once so the band's center is the line to the bit.
    fn at(&self, x: f64) -> f64 {
        self.y_mean + self.slope * (x - self.x_mean)
    }

    /// `smooth`'s grid: `m` evenly spaced points from the smallest `x` to the largest,
    /// so a `straight` and a `smooth` of one table are sampled at the same places.
    fn grid(&self, m: usize) -> impl Iterator<Item = f64> + '_ {
        (0..m).map(move |i| self.x_lo + (i as f64 / (m - 1) as f64) * (self.x_hi - self.x_lo))
    }
}

/// `straight` — the least-squares line of `y` against `x`, evaluated at `smooth`'s 100
/// points across the rows' range. One fit per call; the caller splits by group, as it
/// does for `smooth`. Where no line exists (fewer than two rows, or one value of
/// `x`) the group draws nothing ([`no_fit`]).
fn straight(df: &DataFrame, x_field: &str, y_field: &str, m: usize) -> DataFrame {
    if df.str_col(x_field).is_some() || df.str_col(y_field).is_some() {
        return df.clone();
    }
    let Some(xs) = df.float_col(x_field) else { return df.clone() };
    let Some(ys) = df.float_col(y_field) else { return df.clone() };
    // Asked before the arithmetic, not left to it: three rows at 5.4 have a mean of
    // 5.3999999999999995, so their spread in `x` is a rounding error above zero and
    // the least-squares slope through them is enormous. `no_fit` compares the values
    // themselves, as the legality check does, so both agree there is no line.
    let n = xs.len().min(ys.len());
    if no_fit(&Transform::Straight, &xs[..n], None).is_some() {
        return unfitted(x_field, y_field, false);
    }
    let Some(fit) = LeastSquares::of(xs, ys) else { return unfitted(x_field, y_field, false) };
    let (gx, gy): (Vec<f64>, Vec<f64>) = fit.grid(m).map(|x| (x, fit.at(x))).unzip();
    DataFrame::new().with_float(x_field, gx).with_float(y_field, gy)
}

/// `straight_band` — the interval of the fitted line's **mean**, `straight`'s pair form
/// as `smooth_band` is `smooth`'s. At each of `straight`'s points it writes
/// ŷ ± t·s·√(1/n + (x − x̄)²/Sxx), with s² the residual sum of squares over n − 2 and
/// t Student's at n − 2 degrees for the layer's level (0.95 default). Emitted as
/// `smooth_band` emits: two rows per point, the low then the high, and a `center`
/// column holding the line.
fn straight_band(df: &DataFrame, x_field: &str, y_field: &str,
                 spec: Option<&ConfidenceSpec>) -> DataFrame {
    if df.str_col(x_field).is_some() || df.str_col(y_field).is_some() {
        return df.clone();
    }
    let Some(xs) = df.float_col(x_field) else { return df.clone() };
    let Some(ys) = df.float_col(y_field) else { return df.clone() };
    let n = xs.len().min(ys.len());
    if no_fit(&Transform::StraightBand, &xs[..n], None).is_some() {
        return unfitted(x_field, y_field, true);
    }
    let Some(fit) = LeastSquares::of(xs, ys) else { return unfitted(x_field, y_field, true) };
    let level = spec.and_then(|s| s.level).unwrap_or(0.95);
    let dof = (fit.n - 2) as f64;
    let s = (fit.rss / dof).sqrt();
    let t = t_quantile(1.0 - level, dof);

    let m = fit_places(spec.and_then(|s| s.places));
    let mut kx = Vec::with_capacity(2 * m);
    let mut vals = Vec::with_capacity(2 * m);
    let mut ctr = Vec::with_capacity(2 * m);
    for x in fit.grid(m) {
        let y = fit.at(x);
        let se = s * (1.0 / fit.n as f64 + (x - fit.x_mean).powi(2) / fit.sxx).sqrt();
        kx.push(x); vals.push(y - t * se); ctr.push(y);
        kx.push(x); vals.push(y + t * se); ctr.push(y);
    }
    DataFrame::new().with_float(x_field, kx).with_float(y_field, vals).with_float(SPAN_CENTER, ctr)
}

/// `smooth_band` — the LOESS fit's **confidence band**, `smooth`'s pair form as
/// `confidence` is `mean`'s.
///
/// At each of `smooth`'s 100 evaluation points the fit is the same local parabola,
/// computed by [`local_fit`] as `smooth` computes it, so the band's
/// center is `smooth`'s line to the bit and `ribbon * smooth_band + line * smooth` is
/// one trend with its band. The fit is linear in the data, `ŷ(x) = Σ lᵢ(x)·yᵢ`, so its
/// standard error is `σ̂·√Σ lᵢ(x)²`, and σ̂ comes from the residuals at the data points
/// divided by the smoother's residual degrees of freedom, `δ₁ = n − 2·tr L + tr LᵀL`
/// (Cleveland's estimate). The band is the fit ± t·se, t from Student's t at the
/// layer's level (0.95 default) and δ₁ degrees of freedom, `confidence`'s interval
/// read along a curve. Emitted as `confidence` emits: two rows per point, the low then
/// the high, and a `center` column holding the fit.
///
/// The residual pass visits every data point once over a window of its nearest
/// neighbors, found by sliding along the sorted x, so it costs n × window and no sort
/// per point.
fn smooth_band(df: &DataFrame, x_field: &str, y_field: &str,
               spec: Option<&ConfidenceSpec>) -> DataFrame {
    if df.str_col(x_field).is_some() || df.str_col(y_field).is_some() {
        return df.clone();
    }
    let Some(xs) = df.float_col(x_field) else { return df.clone() };
    let Some(ys) = df.float_col(y_field) else { return df.clone() };
    let n = xs.len().min(ys.len());
    if no_fit(&Transform::SmoothBand, &xs[..n], spec.and_then(|s| s.span)).is_some() {
        return unfitted(x_field, y_field, true);
    }
    let level = spec.and_then(|s| s.level).unwrap_or(0.95);

    let mut pts: Vec<(f64, f64)> = xs[..n].iter()
        .zip(ys[..n].iter())
        .map(|(&x, &y)| (x, y))
        .collect();
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let span   = spec.and_then(|s| s.span).unwrap_or(crate::ir::DEFAULT_SPAN);
    let window = loess_fit_window(&Transform::SmoothBand, n, span);
    let x_lo   = pts[0].0;
    let x_hi   = pts[n - 1].0;
    let m      = fit_places(spec.and_then(|s| s.places));

    // One point's local fit over a given set of neighbors: the fit, and each
    // neighbor's share of it, for the variance and the residual pass.
    let local = |xi: f64, idx: &mut dyn Iterator<Item = usize>, h: f64| local_fit(&pts, idx, xi, h);

    // The residual pass: every data point's fit over its own `window` nearest
    // neighbors, which in sorted order are one contiguous run that only moves right.
    let (mut rss, mut tr_l, mut tr_ltl) = (0.0, 0.0, 0.0);
    let mut lo = 0_usize;
    for j in 0..n {
        let xj = pts[j].0;
        while lo + window < n && (pts[lo + window].0 - xj) < (xj - pts[lo].0) {
            lo += 1;
        }
        let h = (xj - pts[lo].0).max(pts[lo + window - 1].0 - xj).max(1e-12);
        let (fit, ls) = local(xj, &mut (lo..lo + window), h);
        rss += (pts[j].1 - fit).powi(2);
        tr_l += ls.iter().find(|(i, _)| *i == j).map(|(_, l)| *l).unwrap_or(0.0);
        tr_ltl += ls.iter().map(|(_, l)| l * l).sum::<f64>();
    }
    let delta1 = n as f64 - 2.0 * tr_l + tr_ltl;
    let sigma = if delta1 > 0.0 { (rss / delta1).sqrt() } else { 0.0 };
    let t = t_quantile(1.0 - level, delta1.max(1.0));

    let mut kx = Vec::with_capacity(2 * m);
    let mut vals = Vec::with_capacity(2 * m);
    let mut ctr = Vec::with_capacity(2 * m);
    for i in 0..m {
        let xi = x_lo + (i as f64 / (m - 1) as f64) * (x_hi - x_lo);
        // `smooth`'s own neighbors and bandwidth, so the center is its line.
        let mut dists: Vec<(f64, usize)> = pts.iter()
            .enumerate()
            .map(|(i, (px, _))| ((px - xi).abs(), i))
            .collect();
        dists.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let h = dists[window - 1].0.max(1e-12);
        let (fit, ls) = local(xi, &mut dists[..window].iter().map(|&(_, i)| i), h);
        let se = sigma * ls.iter().map(|(_, l)| l * l).sum::<f64>().sqrt();
        kx.push(xi); vals.push(fit - t * se); ctr.push(fit);
        kx.push(xi); vals.push(fit + t * se); ctr.push(fit);
    }
    DataFrame::new().with_float(x_field, kx).with_float(y_field, vals).with_float(SPAN_CENTER, ctr)
}

// ---------------------------------------------------------------------------
// aggregate — generic group-by-x, summarize-y transform
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// range — per-group (min, max), the first transform to synthesize a *pair*
// ---------------------------------------------------------------------------

/// Group rows by `x_field` and reduce `y_field` to a **quantile band** within
/// each group, emitting **two rows per group** — the low, then the high — both in
/// the `y_field` column. Unparameterized the band is the whole group, so bare
/// `range` is the minimum and the maximum it always was.
///
/// That two-row encoding is deliberate: it lets an interval's extents ride the
/// ordinary single-column machinery. The axis domain reads both low and high
/// straight out of `y_field` (no special range plumbing), and `write_interval`
/// pairs the consecutive rows back into one whisker. Grouping matches the
/// aggregation family — string x keeps first-appearance order, numeric x sorts
/// ascending — so `interval * range` reads like `bar * mean`, one range where
/// the other has a point.
fn range(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&RangeSpec>) -> DataFrame {
    let Some(ys) = df.float_col(y_field) else { return df.clone() };

    let extents = |v: &[f64]| range_pair(v, spec);

    // String x: one (low, high) pair per group, groups in first-seen order.
    if let Some(xs) = df.str_col(x_field) {
        let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
        for (x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| k == x) {
                g.1.push(y);
            } else {
                groups.push((x.clone(), vec![y]));
            }
        }
        let mut keys = Vec::with_capacity(groups.len() * 2);
        let mut vals = Vec::with_capacity(groups.len() * 2);
        for (k, v) in &groups {
            let (lo, hi) = extents(v);
            keys.push(k.clone()); vals.push(lo);
            keys.push(k.clone()); vals.push(hi);
        }
        return keyed(DataFrame::new().with_float(y_field, vals), x_field, keys, df);
    }

    // Numeric x: group by distinct value, ascending.
    if let Some(xs) = df.float_col(x_field) {
        let mut groups: Vec<(f64, Vec<f64>)> = Vec::new();
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| *k == x) {
                g.1.push(y);
            } else {
                groups.push((x, vec![y]));
            }
        }
        groups.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut kx = Vec::with_capacity(groups.len() * 2);
        let mut vals = Vec::with_capacity(groups.len() * 2);
        for (k, v) in &groups {
            let (lo, hi) = extents(v);
            kx.push(*k); vals.push(lo);
            kx.push(*k); vals.push(hi);
        }
        return DataFrame::new().with_float(x_field, kx).with_float(y_field, vals);
    }

    df.clone()
}

// ---------------------------------------------------------------------------
// bounds — reshape two pre-computed columns into the low/high pair (no compute)
// ---------------------------------------------------------------------------

/// The non-computing counterpart to [`range`]. Where `range` reduces raw `y` into
/// a per-group (low, high) pair, `bounds` takes two columns the caller **already
/// computed** — `bounds(lower, upper)` — and emits them as that same pair of rows
/// in `out_field`, keyed by `key_field`. So a pre-computed band (a model's SE, a
/// psychometric CSEM, a bootstrap interval) rides the identical pair-row machinery
/// `interval`/`ribbon` already read, with no `ymin`/`ymax` channels and no
/// statistics in the plot.
///
/// It **groups and reduces nothing**: one input row becomes one (low, high) pair,
/// in input order — the caller's table is already one row per position. Both rows
/// of a pair repeat the key, so they share a position the way `range`'s do.
fn bounds(df: &DataFrame, key_field: &str, out_field: &str, spec: Option<&BoundsSpec>) -> DataFrame {
    let Some(spec) = spec else { return df.clone() };
    // The measure pair only. A `zone`'s `start`/`end` name a *domain* extent, which
    // is not a pair of rows at a shared position — a zone never reaches this
    // function at all (`render::svg` passes its frame through untouched), so there
    // is nothing here to widen.
    let Some((lower, upper)) = spec.measure() else { return df.clone() };
    let (Some(lo), Some(hi)) = (df.float_col(lower), df.float_col(upper)) else {
        return df.clone();
    };
    // **With both pairs, the row keeps its own place on the measure axis.** An
    // `interval` draws `start`/`end` as a whisker along the other axis, at that place,
    // and the pair below writes the low and the high over it (ruled 2026-12-12).
    let at: Option<Vec<f64>> = spec.domain()
        .and_then(|_| df.float_col(out_field))
        .map(|v| v.iter().flat_map(|&a| [a, a]).collect());
    let keep_at = |frame: DataFrame| match &at {
        Some(v) if v.len() == frame.len() => frame.with_float(SPAN_AT, v.clone()),
        _ => frame,
    };

    // low then high, interleaved, into out_field.
    let interleave = |n: usize| -> Vec<f64> {
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n { v.push(lo[i]); v.push(hi[i]); }
        v
    };

    // **Every other column rides along, repeated on both rows of its pair.** A
    // row here is still one shape, so the shape keeps what its row held. A brush
    // tests a row's own columns against the frame the mark is drawn from, and a
    // frame holding only the key and the pair gave it nothing to test: a
    // selection on `interval * bounds` drew every whisker at full strength and
    // said nothing. The key and the pair are written over the copies below.
    let carried = |n: usize| -> DataFrame {
        if n == df.len() { df.repeat_rows(&vec![2; n]) } else { DataFrame::new() }
    };

    // String key (a categorical error bar) — carry declared factor order via `keyed`.
    if let Some(xs) = df.str_col(key_field) {
        let n = xs.len().min(lo.len()).min(hi.len());
        let mut keys = Vec::with_capacity(n * 2);
        for i in 0..n { keys.push(xs[i].clone()); keys.push(xs[i].clone()); }
        return keep_at(keyed(carried(n).with_float(out_field, interleave(n)), key_field, keys, df));
    }
    // Numeric key (a band across a score / time). Input order preserved.
    if let Some(xs) = df.float_col(key_field) {
        let n = xs.len().min(lo.len()).min(hi.len());
        let mut kx = Vec::with_capacity(n * 2);
        for i in 0..n { kx.push(xs[i]); kx.push(xs[i]); }
        return keep_at(carried(n).with_float(key_field, kx).with_float(out_field, interleave(n)));
    }
    df.clone()
}

// ---------------------------------------------------------------------------
// confidence — the t-interval of the mean per group (a whisker with a center)
// ---------------------------------------------------------------------------

/// Inverse of the standard normal CDF — the z with lower-tail probability `p`.
/// Acklam's rational approximation, accurate to ~1.1e-9 over (0, 1); used by the
/// t-quantile below. No statistics dependency, in the spirit of the LOESS and
/// KDE numerics already in this file.
fn inv_norm(p: f64) -> f64 {
    const A: [f64; 6] = [-3.969683028665376e+01, 2.209460984245205e+02, -2.759285104469687e+02,
                          1.383577518672690e+02, -3.066479806614716e+01, 2.506628277459239e+00];
    const B: [f64; 5] = [-5.447609879822406e+01, 1.615858368580409e+02, -1.556989798598866e+02,
                          6.680131188771972e+01, -1.328068155288572e+01];
    const C: [f64; 6] = [-7.784894002430293e-03, -3.223964580411365e-01, -2.400758277161838e+00,
                         -2.549732539343734e+00, 4.374664141464968e+00, 2.938163982698783e+00];
    const D: [f64; 4] = [7.784695709041462e-03, 3.224671290700398e-01, 2.445134137142996e+00,
                         3.754408661907416e+00];
    const P_LOW: f64 = 0.02425;
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    if p < P_LOW {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0]*q+C[1])*q+C[2])*q+C[3])*q+C[4])*q+C[5]) / ((((D[0]*q+D[1])*q+D[2])*q+D[3])*q+1.0)
    } else if p <= 1.0 - P_LOW {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0]*r+A[1])*r+A[2])*r+A[3])*r+A[4])*r+A[5]) * q
            / (((((B[0]*r+B[1])*r+B[2])*r+B[3])*r+B[4])*r+1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0]*q+C[1])*q+C[2])*q+C[3])*q+C[4])*q+C[5]) / ((((D[0]*q+D[1])*q+D[2])*q+D[3])*q+1.0)
    }
}

/// The two-sided critical value of Student's t: the positive `t` leaving
/// `two_tail` probability in the two tails at `df` degrees of freedom, so a 95%
/// interval passes `two_tail = 0.05`. Hill's Algorithm 396 (1970) for df ≥ 3,
/// with the df = 1 (Cauchy) and df = 2 closed forms. Verified against the
/// t-table in the tests.
fn t_quantile(two_tail: f64, df: f64) -> f64 {
    use std::f64::consts::PI;
    let p = two_tail.clamp(1e-12, 1.0 - 1e-12);
    if df <= 1.0 { return 1.0 / (p * PI / 2.0).tan(); }        // Cauchy
    if (df - 2.0).abs() < 1e-9 { return (2.0 / (p * (2.0 - p)) - 2.0).sqrt(); }
    let n = df;
    let a = 1.0 / (n - 0.5);
    let b = 48.0 / (a * a);
    let mut c = ((20700.0 * a / b - 98.0) * a - 16.0) * a + 96.36;
    let d = ((94.5 / (b + c) - 3.0) / b + 1.0) * (a * PI / 2.0).sqrt() * n;
    let x0 = d * p;
    let mut y = x0.powf(2.0 / n);
    if y > a + 0.05 {
        let x = inv_norm(p / 2.0);   // negative
        y = x * x;
        if n < 5.0 { c += 0.3 * (n - 4.5) * (x + 0.6); }
        c = (((0.05 * d * x - 5.0) * x - 7.0) * x - 2.0) * x + b + c;
        y = (((((0.4 * y + 6.3) * y + 36.0) * y + 94.5) / c - y - 3.0) / b + 1.0) * x;
        y = a * y * y;
        y = if y > 0.002 { y.exp() - 1.0 } else { 0.5 * y * y + y };
    } else {
        y = ((1.0 / (((n + 6.0) / (n * y) - 0.089 * d - 0.822) * (n + 2.0) * 3.0)
            + 0.5 / (n + 4.0)) * y - 1.0) * (n + 1.0) / (n + 2.0) + 1.0 / y;
    }
    (n * y).sqrt()
}

/// The confidence interval of the mean within each x group — mean ± t·se, at the
/// given `level` (0.95 default). Emits the low/high pair as two rows (like
/// `range`) **and** a `center` column (the mean, repeated on both rows), so
/// `interval` draws a whisker with a center dot: a pointrange. A group of n < 2
/// has no spread, so it collapses to a point (low = high = center = its value).
/// The t-interval of a cell's values: `(low, high, center)`.
///
/// Public to this module because it is read by **two** keyings rather than one, for
/// the reason [`AggFn`] is: [`confidence`] groups by a single key (the plane) and
/// [`pairs2d`] by a *pair* (a cell), and the arithmetic between them must be the
/// same function or the same words would mean two things (Law 2).
fn ci_of(vals: &[f64], level: f64) -> (f64, f64, f64) {
    let n = vals.len();
    let mean = vals.iter().sum::<f64>() / n as f64;
    if n < 2 { return (mean, mean, mean); }
    let var = vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
    let se = (var / n as f64).sqrt();
    let m = t_quantile(1.0 - level, n as f64 - 1.0) * se;
    (mean - m, mean + m, mean)
}

/// The extents of a cell's values: `(min, max)`. [`ci_of`]'s sibling, shared by
/// [`range`] and [`pairs2d`] for the same reason.
fn extents_of(vals: &[f64]) -> (f64, f64) {
    (
        vals.iter().cloned().fold(f64::INFINITY, f64::min),
        vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    )
}

/// The low/high pair `range` reduces one group to — **the one place the band is
/// decided**, called by both readings so a slot and a cell cannot disagree
/// (Law 2: how many keys a mark has is never a fact about what `range` means).
///
/// Unparameterized it is the extremes, and it takes the cheap path to say so:
/// a type-7 quantile at p = 0 and p = 1 *is* the minimum and the maximum, so the
/// two agree by arithmetic, and the fold is the same answer without a sort. The
/// test `bare_range_is_the_extremes_by_both_paths` holds the two together, which
/// is what makes this an optimization rather than a second opinion.
///
/// Anything else sorts and interpolates with [`quantile_sorted`], the function
/// `box` already uses, so `interval * range(0.25, 0.75)` and a box's body report
/// the same quartile from the same code.
fn range_pair(vals: &[f64], spec: Option<&RangeSpec>) -> (f64, f64) {
    let (lo_p, hi_p) = RangeSpec::probabilities(spec);
    if lo_p == 0.0 && hi_p == 1.0 {
        return extents_of(vals);
    }
    let mut s: Vec<f64> = vals.iter().cloned().filter(|v| v.is_finite()).collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if s.is_empty() { return (f64::NAN, f64::NAN); }
    (quantile_sorted(&s, lo_p), quantile_sorted(&s, hi_p))
}

/// The probability a `quantile` layer asks for. The one place `None` becomes a
/// number, so the transform and `reduces_column` cannot disagree about what an
/// unnamed probability means — and both are downstream of the refusal that stops
/// an unnamed one from getting here at all.
fn quantile_p(spec: Option<&QuantileSpec>) -> f64 {
    spec.and_then(|s| s.p).unwrap_or(0.5)
}

/// One group's spread band, mean ± k·sd, as the same *(low, high, center)*
/// triple [`ci_of`] returns — which is what lets `deviation` reuse every line
/// below rather than growing a second copy of the grouping.
///
/// The sample standard deviation, dividing by n−1, so it matches what a reader
/// gets from `sd(x)` and from the `var` inside `ci_of`. A group of one has no
/// spread to draw and collapses to its own value, exactly as `confidence` does
/// there, because the alternative is a band of width NaN that silently removes
/// the group from the axis domain.
fn sd_band_of(vals: &[f64], multiplier: f64) -> (f64, f64, f64) {
    let n = vals.len();
    let mean = vals.iter().sum::<f64>() / n as f64;
    if n < 2 { return (mean, mean, mean); }
    let var = vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
    let m = multiplier * var.sqrt();
    (mean - m, mean + m, mean)
}

/// One group's standard-error band, mean ± k·s/√n: [`sd_band_of`]'s spread
/// divided by √n, the standard error [`ci_of`] multiplies by Student's t. The
/// same n−1 variance, so `standard_error` and `confidence` report one standard
/// error from one formula, and a group of one collapses to its value as both
/// neighbors do.
fn se_band_of(vals: &[f64], multiplier: f64) -> (f64, f64, f64) {
    let n = vals.len();
    let mean = vals.iter().sum::<f64>() / n as f64;
    if n < 2 { return (mean, mean, mean); }
    let var = vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
    let m = multiplier * (var / n as f64).sqrt();
    (mean - m, mean + m, mean)
}

/// `deviation` — the spread band per group. [`confidence`]'s twin, and the two
/// are one function apart on purpose: they emit the identical shape and differ
/// only in what the band *means*, which is the distinction `interval`'s chapter
/// exists to make visible.
fn deviation(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DeviationSpec>) -> DataFrame {
    let k = spec.and_then(|s| s.multiplier).unwrap_or(1.0);
    centered_pairs(df, x_field, y_field, &move |vals: &[f64]| sd_band_of(vals, k))
}

/// `standard_error` — the standard error of the mean per group, `deviation`'s
/// twin with the spread divided by √n.
fn standard_error(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DeviationSpec>) -> DataFrame {
    let k = spec.and_then(|s| s.multiplier).unwrap_or(1.0);
    centered_pairs(df, x_field, y_field, &move |vals: &[f64]| se_band_of(vals, k))
}

fn confidence(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&ConfidenceSpec>) -> DataFrame {
    let level = spec.and_then(|s| s.level).unwrap_or(0.95);
    centered_pairs(df, x_field, y_field, &move |vals: &[f64]| ci_of(vals, level))
}

/// The emitting half of every *centered* pair transform: group by `x_field`,
/// reduce each group to a (low, high, center) triple, and write the pair as two
/// rows in `y_field` with the center repeated beside them.
///
/// Split out when `deviation` arrived, because the alternative was a second copy
/// of this grouping. Two copies of a grouping rule is how `confidence` and
/// `deviation` would come to disagree about which rows form a group, which is
/// the drift §14 records for the second renderer in a smaller place.
fn centered_pairs(
    df: &DataFrame, x_field: &str, y_field: &str,
    reduce: &dyn Fn(&[f64]) -> (f64, f64, f64),
) -> DataFrame {
    let Some(ys) = df.float_col(y_field) else { return df.clone() };

    let ci = reduce;

    // String x: one (low, high) pair + center per group, groups first-seen.
    if let Some(xs) = df.str_col(x_field) {
        let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
        for (x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| k == x) { g.1.push(y); }
            else { groups.push((x.clone(), vec![y])); }
        }
        let mut keys = Vec::with_capacity(groups.len() * 2);
        let mut vals = Vec::with_capacity(groups.len() * 2);
        let mut ctr  = Vec::with_capacity(groups.len() * 2);
        for (k, v) in &groups {
            let (lo, hi, c) = ci(v);
            keys.push(k.clone()); vals.push(lo); ctr.push(c);
            keys.push(k.clone()); vals.push(hi); ctr.push(c);
        }
        return keyed(DataFrame::new().with_float(y_field, vals).with_float(SPAN_CENTER, ctr), x_field, keys, df);
    }

    // Numeric x: group by distinct value, ascending.
    if let Some(xs) = df.float_col(x_field) {
        let mut groups: Vec<(f64, Vec<f64>)> = Vec::new();
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| *k == x) { g.1.push(y); }
            else { groups.push((x, vec![y])); }
        }
        groups.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut kx = Vec::with_capacity(groups.len() * 2);
        let mut vals = Vec::with_capacity(groups.len() * 2);
        let mut ctr = Vec::with_capacity(groups.len() * 2);
        for (k, v) in &groups {
            let (lo, hi, c) = ci(v);
            kx.push(*k); vals.push(lo); ctr.push(c);
            kx.push(*k); vals.push(hi); ctr.push(c);
        }
        return DataFrame::new().with_float(x_field, kx).with_float(y_field, vals).with_float(SPAN_CENTER, ctr);
    }

    df.clone()
}

// ---------------------------------------------------------------------------
// box — the five-number summary per group (min, Q1, median, Q3, max)
// ---------------------------------------------------------------------------

/// The p-th quantile of an already-sorted slice by *type 7* (R's `quantile()`
/// default): linear interpolation between the two order statistics that straddle
/// `(n − 1)·p`. Chosen over Tukey's hinges because it is the quantile a reader
/// gets from `quantile(x)` — the box then matches the number they can compute.
fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 0 { return f64::NAN; }
    if n == 1 { return sorted[0]; }
    let h = (n as f64 - 1.0) * p.clamp(0.0, 1.0);
    let lo = h.floor() as usize;
    let frac = h - lo as f64;
    if lo + 1 < n { sorted[lo] + frac * (sorted[lo + 1] - sorted[lo]) } else { sorted[lo] }
}

/// The summary of one group: the two whisker ends, the three quartiles, and any
/// outlier values. `whiskers = "tukey"` (the default) runs the whiskers to the
/// most extreme datum **within 1.5·IQR of the box** and returns everything beyond
/// as outliers — the standard box plot; `"range"` runs them to the true min and
/// max with no outliers (the plain five-number summary).
struct BoxStat { w_lo: f64, w_hi: f64, q1: f64, median: f64, q3: f64, outliers: Vec<f64> }

fn box_stat(vals: &[f64], tukey: bool) -> BoxStat {
    let mut s: Vec<f64> = vals.iter().cloned().filter(|v| v.is_finite()).collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if s.is_empty() {
        let n = f64::NAN;
        return BoxStat { w_lo: n, w_hi: n, q1: n, median: n, q3: n, outliers: Vec::new() };
    }
    let (q1, median, q3) = (quantile_sorted(&s, 0.25), quantile_sorted(&s, 0.50), quantile_sorted(&s, 0.75));
    let (min, max) = (s[0], s[s.len() - 1]);
    if !tukey {
        return BoxStat { w_lo: min, w_hi: max, q1, median, q3, outliers: Vec::new() };
    }
    // Tukey's fences: the whiskers stop at the last datum inside 1.5·IQR of the
    // box, and everything past the fence is an outlier drawn on its own.
    let iqr = q3 - q1;
    let (lo_fence, hi_fence) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
    let w_lo = s.iter().cloned().find(|&v| v >= lo_fence).unwrap_or(min);
    let w_hi = s.iter().rev().cloned().find(|&v| v <= hi_fence).unwrap_or(max);
    let outliers = s.iter().cloned().filter(|&v| v < lo_fence || v > hi_fence).collect();
    BoxStat { w_lo, w_hi, q1, median, q3, outliers }
}

/// Group rows by `x_field` and reduce `y_field` to a **box-and-whisker summary**
/// per group — the whisker ends, the three quartiles, and (under the Tukey rule)
/// the outliers.
///
/// The encoding mirrors [`range`], and for the same reason: the two whisker ends
/// are emitted as a **low/high pair of rows** in `y_field`, so they ride the
/// ordinary y-domain machinery (`build_axis` already reads both out of `y_field`)
/// with no special plumbing. The three interior quartiles travel as extra columns
/// `lower`/`middle`/`upper`, repeated on both rows, the way [`confidence`] carries
/// its `center`. **Outliers append as their own rows** — `y` is the outlier value
/// (so the axis stretches to include it, which is the whole point of flagging it),
/// and `middle` is `NaN`, the sentinel that tells `write_box` "draw me as a point,
/// not part of a box." `write_box` partitions the rows on that sentinel.
///
/// Grouping matches the aggregation family: string x keeps first-appearance
/// order, numeric x sorts ascending. Read by the `box` mark, which injects this
/// transform; it is never composed by hand.
fn box_summary(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&BoxSpec>) -> DataFrame {
    let Some(ys) = df.float_col(y_field) else { return df.clone() };
    let tukey = spec.and_then(|s| s.whiskers.as_deref()) != Some("range");

    // Append one group's summary to the column builders: two box rows (whisker
    // ends, quartiles set), then one row per outlier (y = the value, quartiles NaN).
    let emit = |st: &BoxStat, key_lo: &mut dyn FnMut(),
                vals: &mut Vec<f64>, lower: &mut Vec<f64>, middle: &mut Vec<f64>, upper: &mut Vec<f64>| {
        for &(y, is_box) in &[(st.w_lo, true), (st.w_hi, true)] {
            key_lo();
            vals.push(y);
            if is_box { lower.push(st.q1); middle.push(st.median); upper.push(st.q3); }
        }
        for &o in &st.outliers {
            key_lo();
            vals.push(o); lower.push(f64::NAN); middle.push(f64::NAN); upper.push(f64::NAN);
        }
    };

    // String x: one summary per group, groups in first-seen order.
    if let Some(xs) = df.str_col(x_field) {
        let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
        for (x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| k == x) { g.1.push(y); }
            else { groups.push((x.clone(), vec![y])); }
        }
        let (mut keys, mut vals) = (Vec::new(), Vec::new());
        let (mut lower, mut middle, mut upper) = (Vec::new(), Vec::new(), Vec::new());
        for (k, v) in &groups {
            let st = box_stat(v, tukey);
            let mut push_key = || keys.push(k.clone());
            emit(&st, &mut push_key, &mut vals, &mut lower, &mut middle, &mut upper);
        }
        return keyed(DataFrame::new().with_float(y_field, vals)
            .with_float("lower", lower).with_float("middle", middle).with_float("upper", upper), x_field, keys, df);
    }

    // Numeric x: group by distinct value, ascending.
    if let Some(xs) = df.float_col(x_field) {
        let mut groups: Vec<(f64, Vec<f64>)> = Vec::new();
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| *k == x) { g.1.push(y); }
            else { groups.push((x, vec![y])); }
        }
        groups.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let (mut kx, mut vals) = (Vec::new(), Vec::new());
        let (mut lower, mut middle, mut upper) = (Vec::new(), Vec::new(), Vec::new());
        for (k, v) in &groups {
            let st = box_stat(v, tukey);
            let mut push_key = || kx.push(*k);
            emit(&st, &mut push_key, &mut vals, &mut lower, &mut middle, &mut upper);
        }
        return DataFrame::new().with_float(x_field, kx).with_float(y_field, vals)
            .with_float("lower", lower).with_float("middle", middle).with_float("upper", upper);
    }

    df.clone()
}

/// The five reductions a user names — `sum`, `mean`, `median`, `max`, `min`.
///
/// Public because the arithmetic is now read by **two** keyings rather than one:
/// [`aggregate`] groups by a single key (the plane), [`agg2d`] by a *pair* (a cell).
/// The reduction itself is the same function in both, which is the point — one key
/// or two is a fact about the mark, never about what `mean` means (Law 2).
/// `Eq` is deliberately absent: `Quantile` carries the probability, and a float
/// has no total equality. Nothing compares an `AggFn`, so the derive was only
/// ever a convenience — where `Transform` keeps its `Eq` by pushing parameters
/// onto the layer, this enum is internal and can hold its one knob directly.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AggFn { Sum, Mean, Median, Max, Min, Quantile(f64) }

impl AggFn {
    /// Reduce one group's values to one number. Takes `&mut` because the median
    /// sorts in place; the caller owns a scratch vector per group either way.
    ///
    /// Non-finite values are dropped **here**, in the one place every keying
    /// passes through: filtered only on the keyless path, one NaN poisoned a
    /// keyed group's whole bar while the same transform without an `x` quietly
    /// skipped it — the two-ways behavior Law 2 forbids. A group with nothing
    /// finite reduces to NaN, which no mark draws.
    fn reduce(self, vals: &mut Vec<f64>) -> f64 {
        vals.retain(|v| v.is_finite());
        if vals.is_empty() {
            return f64::NAN;
        }
        match self {
            AggFn::Sum    => vals.iter().sum(),
            AggFn::Mean   => vals.iter().sum::<f64>() / vals.len() as f64,
            AggFn::Max    => vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            AggFn::Min    => vals.iter().cloned().fold(f64::INFINITY,     f64::min),
            AggFn::Median => {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let n = vals.len();
                if n % 2 == 1 { vals[n / 2] } else { (vals[n / 2 - 1] + vals[n / 2]) / 2.0 }
            }
            // Type 7, the same `quantile_sorted` the box and the band call, so
            // `bar * quantile(0.5)` and `bar * median` report the same middle
            // and the Assumption that names one for the other stays true.
            AggFn::Quantile(p) => {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                quantile_sorted(vals, p)
            }
        }
    }
}

/// Which reduction this transform sequence asks for, if any — the five that reduce
/// a column the user names, as against the four that invent their own measurement
/// ([`cell_measure`]).
///
/// The two classes are what §5 divides the value statistics by, and the division is
/// a property of the transform rather than a list anyone maintains: *were you handed
/// a column to reduce?* `count` was not, so it tallies rows and publishes its answer
/// under a name of its own; `mean` was, so it reduces that column and writes the
/// answer back into it.
/// Does this layer's sequence reduce a named column to a **pair** rather than to one
/// value — `range`, `confidence`, or the summary a `box` injects?
///
/// [`reduces_column`]'s sibling, and the two are asked together wherever the question
/// is *is there a reduction here* (`legality::reads_two_dimensions`). `bounds` is
/// **not** one of them: it names two columns that already hold the pair rather than
/// computing one from a group, so there is nothing for a cell to reduce.
pub fn pairs_a_column(transforms: &[Transform]) -> bool {
    transforms.iter().any(|t| matches!(t, Transform::Range | Transform::Confidence
                                          | Transform::Deviation | Transform::StandardError
                                          | Transform::Box))
}

/// A statistic that reduces the data to **one value per x-group** (or per bin),
/// which any *locus* mark can then draw. "One `bin`, three marks" (spec §5)
/// generalized: `point`/`line`/`area`/`bar`/`step` all draw a value at each x.
///
/// Lives here rather than in `legality` because it answers a question about a
/// *transform*, and two modules need it: the Mark × Transform grid asks which
/// pairs are legal, and `line` asks whether connecting its rows in x order was
/// intended. `line` kept its own copy of this list until 2026-08-05 and had
/// fallen two members behind — `quantile` never joined it, and `bin` never had,
/// so the frequency polygon warned about a zigzag it cannot draw.
pub fn is_value_statistic(t: &Transform) -> bool {
    matches!(
        t,
        Transform::Bin | Transform::Smooth | Transform::Straight | Transform::Count
            | Transform::Density | Transform::Proportion | Transform::Sum | Transform::Mean
            | Transform::Median | Transform::Max | Transform::Min | Transform::Quantile
    )
}

/// A line fitted through the rows: `smooth` or `straight`. The two differ only in the
/// fit, so every rule that reads one reads the other (spec §5, `straight`).
pub fn is_fit(t: &Transform) -> bool {
    matches!(t, Transform::Smooth | Transform::Straight)
}

/// A fitted line's band: `smooth_band` or `straight_band`, each its line's pair form.
pub fn is_fit_band(t: &Transform) -> bool {
    matches!(t, Transform::SmoothBand | Transform::StraightBand)
}

/// A fit or its band: the four transforms that fit `y` against `x`.
pub fn is_fitted(t: &Transform) -> bool {
    is_fit(t) || is_fit_band(t)
}

/// Does this transform draw a **curve**: values it works out on a grid of its own,
/// close enough together to read as one line, a band or a field's level?
///
/// The other transforms a joined mark takes give one value for each place, a mean per
/// month or a count per bin, and the stroke only joins them. The difference is what a
/// stated limit does (spec §10, ruled 2026-12-22). A separate value past it is left out
/// and the stroke breaks there, as at a missing value. A curve has a true position at
/// every point up to the limit, so it is drawn that far and cut there.
pub fn is_curve(t: &Transform) -> bool {
    is_fitted(t) || matches!(t, Transform::Density | Transform::Contour | Transform::Cluster)
}

/// What a fit draws, for a message that describes it: a `straight` is a line and a
/// `smooth` a curve, and a message saying "curve" of a straight line would describe
/// a plot the reader did not ask for.
pub fn fit_shape(t: &Transform) -> &'static str {
    match t {
        Transform::Straight | Transform::StraightBand => "line",
        _ => "curve",
    }
}

/// The line a band is the pair form of, so a message can offer the line without the
/// band in the reader's own word: `smooth` for `smooth_band`, `straight` for
/// `straight_band`.
pub fn line_of(t: &Transform) -> Transform {
    match t {
        Transform::StraightBand | Transform::Straight => Transform::Straight,
        _ => Transform::Smooth,
    }
}

/// Is this one transform a member of the **aggregation family**?
///
/// [`reduces_column`] answers *which* reduction to run, so it takes the first it
/// finds and stops. This answers *how many were asked for*, which is a different
/// question and the one `legality::check_chain_jobs` needs: two reductions in
/// one layer measure the cell twice, exactly as two synthesizers do.
///
/// Until 2026-07-30 nothing asked it, and `bar * sum * mean` drew the sum and
/// discarded the mean without a word — the silent drop §12 forbids, sitting in the
/// engine rather than in the book. The two lists are bound by
/// `the_reduction_family_is_one_list`, so a sixth statistic cannot join `AggFn`
/// below and skip the rule above.
pub fn is_reduction(t: &Transform) -> bool {
    matches!(t, Transform::Sum | Transform::Mean | Transform::Median
                | Transform::Max | Transform::Min | Transform::Quantile)
}

/// **Is** there a reduction in this sequence — the classification question.
///
/// Split from [`reduces_column`] when `quantile` arrived, because the two
/// questions stopped having one answer. Knowing *that* a layer reduces needs no
/// parameter; knowing *which* reduction to run needs the probability when the
/// answer is a quantile. Every caller that only wanted the first question now
/// asks it directly, so no site can obtain an `AggFn` without the knob that
/// completes it.
pub fn has_reduction(transforms: &[Transform]) -> bool {
    transforms.iter().any(is_reduction)
}

/// **Which** reduction, ready to run. `q` supplies `quantile`'s probability and
/// is ignored by the other five; a `quantile` layer that names no probability is
/// refused by `legality::check_quantile_params` before this is reached, and the
/// 0.5 fallback here exists only so a `GOG_STRICT=0` draw has a defined answer
/// rather than a NaN that would quietly empty the axis.
pub fn reduces_column(transforms: &[Transform], q: Option<&QuantileSpec>) -> Option<AggFn> {
    transforms.iter().find_map(|t| match t {
        Transform::Sum      => Some(AggFn::Sum),
        Transform::Mean     => Some(AggFn::Mean),
        Transform::Median   => Some(AggFn::Median),
        Transform::Max      => Some(AggFn::Max),
        Transform::Min      => Some(AggFn::Min),
        Transform::Quantile => Some(AggFn::Quantile(q.and_then(|s| s.p).unwrap_or(0.5))),
        _ => None,
    })
}

/// Does `order()` rank this layer's categories by how many rows each has? It does
/// under `count` and `proportion` with no reduction beside them, whatever column
/// `order` names: the tally reads no column. So the column to name is the one the
/// tally writes, `order(count)` or `order(proportion)` (spec §8, the column rules'
/// first), and `legality::check_order` refuses a number of the table there, which
/// would never be read.
pub fn ranks_by_tally(transforms: &[Transform], q: Option<&QuantileSpec>) -> bool {
    reduces_column(transforms, q).is_none()
        && transforms.iter().any(|t| matches!(t, Transform::Count | Transform::Proportion))
}

/// What `order()` ranks each category by when it names a column: the layer's own
/// statistic over **all** of that category's rows, before any split (ruled
/// 2026-09-28).
///
/// The renderer used to read the first row each category has after the
/// transform, and when a channel splits the statistic that row is one piece: under
/// `bar * sum + color(era)` it was the first era's subtotal, so Europe outranked
/// the Americas and Africa, which it trails in total, and a packing sorted "largest
/// first" was not. Reading the statistic before the split makes the order a fact
/// about the category, which no way of dividing its bar can change.
///
/// A reduction runs over the category's values; `count` and `proportion` rank by
/// how many rows the category has, which is what both measure. A layer with no
/// statistic, whose rows are drawn as they are (a collision modifier moves them
/// and nothing more), ranks by their **sum**: the one total every split of its
/// rows adds back up to, and the height a stack of them draws. `cumulative` ranks
/// the same way (ruled 2026-12-12): what a category adds to the running total is
/// the sum of its rows, which is what the Pareto chart sorts by. Any other
/// transform answers `None`, and the caller falls back to the drawn rows.
pub fn category_ranks(
    df: &DataFrame,
    key_field: &str,
    value_field: &str,
    transforms: &[Transform],
    q: Option<&QuantileSpec>,
) -> Option<Vec<(String, f64)>> {
    let keys = df.str_col(key_field)?;
    let agg = reduces_column(transforms, q);
    let tally = ranks_by_tally(transforms, q);
    let as_drawn = transforms.iter().all(|t| matches!(t,
        Transform::Stack | Transform::Dodge | Transform::Jitter | Transform::Repel
        | Transform::Floor | Transform::Cumulative));
    if agg.is_none() && !tally && !as_drawn {
        return None;
    }
    let values = match tally {
        true => None,
        false => Some(df.float_col(value_field)?),
    };
    let mut order: Vec<&str> = Vec::new();
    let mut groups: HashMap<&str, Vec<f64>> = HashMap::new();
    for (i, key) in keys.iter().enumerate() {
        let v = values.map_or(1.0, |vs| vs[i]);
        groups.entry(key.as_str()).or_insert_with(|| {
            order.push(key.as_str());
            Vec::new()
        }).push(v);
    }
    Some(order.into_iter().map(|key| {
        let vals = groups.get_mut(key).expect("every key was grouped");
        let rank = match agg {
            Some(a) => a.reduce(vals),
            None if tally => vals.len() as f64,
            // No finite value is no rank, not a rank of 0.
            None if !vals.iter().any(|v| v.is_finite()) => f64::NAN,
            None => vals.iter().filter(|v| v.is_finite()).sum(),
        };
        (key.to_string(), rank)
    }).collect())
}

/// Group rows by `x_field`, apply `agg_fn` to `y_field` within each group.
/// Works on both string and numeric x columns.
/// String x: preserves first-appearance order.
/// Numeric x: groups sorted ascending.
fn aggregate(df: &DataFrame, x_field: &str, y_field: &str, agg_fn: AggFn) -> DataFrame {
    let Some(ys) = df.float_col(y_field) else { return df.clone() };

    let apply = |vals: &mut Vec<f64>| -> f64 { agg_fn.reduce(vals) };

    // No position axis: one summary for the whole frame, the keyless form `count`
    // takes above. `bar * sum * stack + y(amount) + color(region)` is the total per
    // region in a single column, which is the most common pie there is.
    if x_field.is_empty() {
        let mut vals: Vec<f64> = ys.iter().copied().filter(|v| v.is_finite()).collect();
        if vals.is_empty() { return DataFrame::new(); }
        return DataFrame::new().with_float(y_field, vec![apply(&mut vals)]);
    }

    // String x column
    if let Some(xs) = df.str_col(x_field) {
        let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
        for (x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| k == x) {
                g.1.push(y);
            } else {
                groups.push((x.clone(), vec![y]));
            }
        }
        let keys:   Vec<String> = groups.iter().map(|(k, _)| k.clone()).collect();
        let values: Vec<f64>    = groups.iter_mut().map(|(_, v)| apply(v)).collect();
        return keyed(DataFrame::new().with_float(y_field, values), x_field, keys, df);
    }

    // Numeric x column
    if let Some(xs) = df.float_col(x_field) {
        let mut groups: Vec<(f64, Vec<f64>)> = Vec::new();
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            if let Some(g) = groups.iter_mut().find(|(k, _)| (*k - x).abs() < 1e-12) {
                g.1.push(y);
            } else {
                groups.push((x, vec![y]));
            }
        }
        groups.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let keys:   Vec<f64> = groups.iter().map(|(k, _)| *k).collect();
        let values: Vec<f64> = groups.iter_mut().map(|(_, v)| apply(v)).collect();
        return DataFrame::new().with_float(x_field, keys).with_float(y_field, values);
    }

    df.clone()
}

/// Estimate the probability density of `x_field` using a Gaussian kernel.
/// Bandwidth is chosen by Silverman's rule-of-thumb (IQR-adjusted).
/// Evaluates at 256 points spanning [min − 3h, max + 3h].
/// Silverman's rule-of-thumb bandwidth for `vals`, in `dims` dimensions, with the
/// layer's overrides applied.
///
/// Split out of `density` so the one-dimensional curve and the two-dimensional
/// field cannot drift apart on *how smooth* is decided — they differ in one
/// exponent and nothing else.
///
/// **The robust scale** is the smaller of the sd and the IQR spread, but only when
/// the IQR is real. With many tied values the IQR is zero while the data still has
/// spread (a column of one repeated value plus a few outliers), and taking the min
/// would collapse the bandwidth to ~0: the density then becomes a picket of spikes
/// that integrates to 6·10⁸ instead of 1. R's `bw.nrd0` guards the same way — an
/// empty IQR falls back to the sd.
///
/// **The exponent is where the dimension enters**, and it is derived rather than
/// tuned: Silverman's rule is *n*^(−1/(d+4)), so a curve smooths at *n*^(−1/5) and
/// a field at *n*^(−1/6). One rule, read in the number of dimensions the mark asked
/// for (spec §5) — the same shape as the transform itself.
///
/// **Only `adjust` reaches the two-dimensional reading.** An absolute `bandwidth`
/// is a length in *one* column's units, and a field has two columns carrying
/// different quantities, so one number cannot mean both — the lesson `hex` learned
/// when its circumradius came out as a half-width/half-height pair. So
/// `legality::check_density_params` refuses it there and points at `adjust`, which
/// is dimensionless and means the same thing on either axis.
fn bandwidth(vals: &[f64], dims: u32, spec: Option<&DensitySpec>) -> f64 {
    let n = vals.len();
    if n == 0 { return 1.0; }
    let mean = vals.iter().sum::<f64>() / n as f64;
    let sd = (vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt();

    let mut sorted: Vec<f64> = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (q1, q3) = (sorted[n / 4], sorted[(3 * n) / 4]);
    let robust = if q3 > q1 { (q3 - q1) / 1.34 } else { f64::INFINITY };
    let sigma = sd.min(robust);

    let h_auto = (0.9 * sigma * (n as f64).powf(-1.0 / (dims as f64 + 4.0))).max(1e-12);
    // An absolute `bandwidth` in the data's units wins outright; otherwise an
    // `adjust` multiplier scales the automatic one (`density(2)` → twice as
    // smooth). Both floored away from zero so a mistaken tiny value cannot spike
    // the estimate.
    match (spec.and_then(|s| s.bandwidth), spec.and_then(|s| s.adjust)) {
        (Some(bw), _) if dims == 1 => bw.max(1e-12),
        (_, Some(a)) => (h_auto * a).max(1e-12),
        _ => h_auto,
    }
}

/// How smooth a `density` layer is drawn: **one automatic bandwidth per axis the
/// estimate spreads along, shared by every group the layer draws** (spec §5).
///
/// Each group once chose its own Silverman bandwidth, so every violin, every ridge
/// and every curve split by `color` was smoothed at a different length, and the
/// shapes could not be compared: a sharp peak beside a broad hump said as much about
/// two bandwidths as about two distributions. It was worst where it was least
/// visible as a choice. Two rows that happen to sit close together have a tiny
/// spread, so their group chose a tiny bandwidth and drew a needle (Oceania in 1952:
/// two countries 0.27 years apart, a bandwidth of 0.1 years). One smoothing length
/// for the whole layer is what `density(bandwidth = )` already gave, and this makes
/// the automatic default mean the same thing.
///
/// **The rule is the mean of the bandwidths each drawn group would choose alone**
/// ([`shared_bandwidth`]), and three properties decided it:
///
/// - *It depends on each group's own spread and size and on nothing between the
///   groups.* Silverman's rule on the pooled rows fails this both ways: the spread
///   between groups inflates its scale (4.0 years for the 2007 continents, twice the
///   typical group's), and the pooled row count shrinks it for rows no single
///   estimate uses (2.6 for twelve years of 142 countries, below every year's own
///   3.5 to 4.1).
/// - *It leaves one group exactly as it was.* A lone curve, violin or field keeps
///   the bandwidth it had, to the bit.
/// - *It is the joint bandwidth the ggridges package draws ridgelines with.* Each
///   group counts once, whatever its size, which also keeps the largest group's
///   smaller bandwidth (Silverman's scales as *n*^(−1/5)) from setting everyone's.
///
/// **A group is whatever the layer draws one estimate for**: a category of the slot
/// reading, crossed with every column that splits the layer, and each panel and
/// each frame of it, so the smoothing is the *plot's* the way a `bin`'s cut is
/// (spec §11). ggridges resolves its joint bandwidth per panel; here a facet and a
/// `play` sequence share one, because a curve smoothed differently in two panels
/// cannot be compared across them, and one smoothed differently from frame to frame
/// would change shape on the clock for no reason in the data. A **freed** axis
/// takes its own per panel, as its cut does.
///
/// `None` on an axis leaves each group to its own, which is the fallback for a
/// layer with nothing to share: a stated bandwidth (already one length), or no
/// group with a spread to read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Smoothing {
    pub x: Option<f64>,
    pub y: Option<f64>,
}

impl Smoothing {
    /// The bandwidth along the axis a one-dimensional estimate spreads over.
    pub fn along(&self, x: bool) -> Option<f64> {
        if x { self.x } else { self.y }
    }
}

/// A group's own automatic bandwidth, or `None` when it has no spread to smooth by.
///
/// One row, or rows all at one value, give Silverman's rule nothing to read, and it
/// answers its floor, 10⁻¹²: a mean with that in it would pull every group toward
/// the needle the sharing exists to prevent. Such a group contributes nothing and is
/// drawn at the shared length, as a stated bandwidth would draw it.
fn own_bandwidth(vals: &[f64], dims: u32) -> Option<f64> {
    let v: Vec<f64> = vals.iter().copied().filter(|x| x.is_finite()).collect();
    if v.len() < 2 || v.iter().all(|&x| x == v[0]) { return None }
    Some(bandwidth(&v, dims, None))
}

/// The one bandwidth every group shares: the mean of their own ([`Smoothing`]),
/// scaled by `adjust`. `None` when no group had one to give.
pub fn shared_bandwidth(own: &[f64], adjust: Option<f64>) -> Option<f64> {
    if own.is_empty() { return None }
    let mean = own.iter().sum::<f64>() / own.len() as f64;
    Some((mean * adjust.unwrap_or(1.0)).max(1e-12))
}

/// Each group's own bandwidth for a one-dimensional `density`, grouped exactly as
/// [`apply`] will estimate them: by every column in `split_fields`, then, in the
/// slot reading, by the category on `key_field`.
///
/// Which reading applies is asked the way `density` asks it, off the columns'
/// types, so the two cannot disagree about which rows make a group.
pub fn density_own_bandwidths(
    df: &DataFrame, key_field: &str, out_field: &str, split_fields: &[&str],
) -> Vec<f64> {
    let own = std::cell::RefCell::new(Vec::new());
    by_groups(df, split_fields, &|sub: &DataFrame| {
        match (sub.str_col(key_field), sub.float_col(out_field)) {
            // The slot reading: one estimate per category, in `slot_density`'s groups.
            (Some(keys), Some(vals)) => {
                let mut groups: Vec<(&str, Vec<f64>)> = Vec::new();
                for (k, &v) in keys.iter().zip(vals.iter()) {
                    match groups.iter_mut().find(|(g, _)| *g == k.as_str()) {
                        Some(g) => g.1.push(v),
                        None => groups.push((k.as_str(), vec![v])),
                    }
                }
                own.borrow_mut().extend(groups.iter().filter_map(|(_, v)| own_bandwidth(v, 1)));
            }
            (Some(_), None) => {}
            // The curve: one estimate over the group's rows.
            (None, _) => own.borrow_mut().extend(
                sub.float_col(key_field).and_then(|xs| own_bandwidth(xs, 1))),
        }
        DataFrame::new()
    });
    own.into_inner()
}

/// Each group's own bandwidth on each axis for the two-dimensional reading, from the
/// rows [`kde2d`] estimates with: those finite on both axes. On the earth a group has
/// one length ([`sphere_bandwidth`]), so it is given for both axes and the shared
/// answer is the same on each.
pub fn density2d_own_bandwidths(
    df: &DataFrame, x_field: &str, y_field: &str, split_fields: &[&str], surface: Surface,
) -> (Vec<f64>, Vec<f64>) {
    let own = std::cell::RefCell::new((Vec::new(), Vec::new()));
    by_groups(df, split_fields, &|sub: &DataFrame| {
        if let (Surface::Sphere { .. }, Some(xs), Some(ys)) =
            (surface, sub.float_col(x_field), sub.float_col(y_field))
        {
            let mut own = own.borrow_mut();
            if let Some(h) = sphere_bandwidth(&places_on_earth(xs, ys)) {
                own.0.push(h);
                own.1.push(h);
            }
        } else if let (Some(xs), Some(ys)) = (sub.float_col(x_field), sub.float_col(y_field)) {
            let (cx, cy): (Vec<f64>, Vec<f64>) = xs.iter().zip(ys.iter())
                .filter(|(a, b)| a.is_finite() && b.is_finite())
                .map(|(&a, &b)| (a, b))
                .unzip();
            let mut own = own.borrow_mut();
            own.0.extend(own_bandwidth(&cx, 2));
            own.1.extend(own_bandwidth(&cy, 2));
        }
        DataFrame::new()
    });
    own.into_inner()
}

/// The column a violin's half-extent rides in — the density, per slot, **unscaled**.
///
/// Not normalized here, and that is the division of labor rather than an omission:
/// what the widest violin should measure across the panel is a question about the
/// *page*, so `render::marks::violin` divides by the frame's maximum and the
/// transform stays a statistic. It also has to be that way round for a split
/// violin to be honest — `apply_grouped` runs this once per color and sees only
/// that color's rows, so a maximum taken here would rescale each group against
/// itself and quietly make two unequal groups look alike.
pub const SLOT_WIDTH: &str = "width";

/// The **slot reading** of `density` — the violin (spec §5).
///
/// Handed a categorical key and a continuous measure, `density` estimates the
/// distribution of the measure *within each category*, and the mark draws the
/// estimate as a width across the category's slot. It is the same estimator as the
/// curve (Law 2 — same Gaussian kernel, same Silverman bandwidth, same three-
/// bandwidth extension past the extremes), read per group; only what the answer is
/// drawn *as* differs, which is the mark's business and not the transform's. The
/// bandwidth is the layer's, one for every slot ([`Smoothing`]), and the renderer
/// hands it in as a stated one; called without it, each group takes its own.
///
/// Every group is estimated on **its own** evaluation grid, because a violin is a
/// conditional distribution and a shared grid would draw each group's estimate
/// across the whole panel's range, giving every violin the same flat tails.
///
/// `compare` is the one knob (spec §5): the weight each group's estimate carries.
/// A density integrates to 1 whatever the group's size, so `"count"` (the default —
/// see [`crate::ir::DEFAULT_COMPARE`] for why it is the default and not the
/// convention) multiplies by the group's row count and the areas come out
/// proportional to how many rows each group has; `"shape"` leaves the estimate
/// alone and every violin ends up with the same area. The choice is made here and
/// read nowhere else — the renderer only ever divides by the maximum it is given.
fn slot_density(df: &DataFrame, key_field: &str, val_field: &str, spec: Option<&DensitySpec>) -> DataFrame {
    let (Some(keys), Some(vals)) = (df.str_col(key_field), df.float_col(val_field))
        else { return DataFrame::new() };

    let by_count = spec.and_then(|s| s.compare.as_deref())
        .unwrap_or(crate::ir::DEFAULT_COMPARE) == crate::ir::COMPARE_COUNT;

    // Groups in first-seen order — `box_summary`'s rule, so a violin and a box drawn
    // over the same column stand in the same slots.
    let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
    for (k, &v) in keys.iter().zip(vals.iter()) {
        if !v.is_finite() { continue }
        if let Some(g) = groups.iter_mut().find(|(g, _)| g == k) { g.1.push(v); }
        else { groups.push((k.clone(), vec![v])); }
    }

    let (mut out_keys, mut evals, mut widths) = (Vec::new(), Vec::new(), Vec::new());
    for (k, v) in &groups {
        // One point estimates nothing — a kernel needs a spread to be a spread of.
        // Dropped rather than drawn as a spike, the same silence `density` keeps on
        // an empty frame.
        if v.len() < 2 { continue }
        let h = bandwidth(v, 1, spec);
        let support = spec.map(|s| s.support).unwrap_or_default();
        let (mn, mx) = estimate_span(v, h, support);
        let weight = if by_count { v.len() as f64 } else { 1.0 };

        let m = spec.and_then(|s| s.places).unwrap_or(DEFAULT_SLOT_PLACES).max(MIN_PLACES);
        for i in 0..m {
            let at = mn + (i as f64 / (m - 1) as f64) * (mx - mn);
            out_keys.push(k.clone());
            evals.push(at);
            widths.push(kernel_density_at(at, v, h, support) * weight);
        }
    }

    keyed(DataFrame::new().with_float(val_field, evals).with_float(SLOT_WIDTH, widths),
          key_field, out_keys, df)
}

/// **Where a one-dimensional estimate is drawn**: three bandwidths past its
/// smallest and largest rows, so that it falls back to nearly zero, **and never
/// past an end the author stated** (`support`, ruled 2026-10-09 from the
/// alternatives rendered: the tails stay, cut only at a stated end). A
/// `gdp` curve ran to −12K, over incomes no country has; with `x(gdp, limits =
/// c(0, NA))` it starts at 0 and is corrected there ([`kernel_density_at`]).
/// Drawing every curve over its rows alone was rendered and set aside: wherever
/// the data's edge is dense, life expectancy at 82.6, it ended curves, violins
/// and ridges in a wall.
fn estimate_span(vals: &[f64], h: f64, support: (Option<f64>, Option<f64>)) -> (f64, f64) {
    let finite = vals.iter().copied().filter(|v| v.is_finite());
    let mn = finite.clone().fold(f64::INFINITY, f64::min);
    let mx = finite.fold(f64::NEG_INFINITY, f64::max);
    let lo = support.0.filter(|a| a.is_finite()).map_or(mn - 3.0 * h, |a| a.max(mn - 3.0 * h));
    let hi = support.1.filter(|b| b.is_finite()).map_or(mx + 3.0 * h, |b| b.min(mx + 3.0 * h));
    (lo, hi)
}

/// The Gaussian estimate at `at`, **reflected at a stated end**. A kernel
/// centered near a floor spills part of its mass below it, where no value can
/// be: a `gdp` curve put weight on negative incomes and drew too low just above
/// zero. Each row's mirror image across the floor (`2a − x`) gives that mass
/// back inside, the standard boundary correction, so the estimate integrates
/// to 1 over the stated domain. A ceiling is mirrored the same way.
fn kernel_density_at(at: f64, vals: &[f64], h: f64, support: (Option<f64>, Option<f64>)) -> f64 {
    let two_pi_sqrt = (2.0 * std::f64::consts::PI).sqrt();
    let k = |x: f64| { let u = (at - x) / h; (-0.5 * u * u).exp() / two_pi_sqrt };
    let (a, b) = (support.0.filter(|v| v.is_finite()), support.1.filter(|v| v.is_finite()));
    let n = vals.iter().filter(|v| v.is_finite()).count();
    let sum: f64 = vals.iter().filter(|v| v.is_finite()).map(|&xj| {
        k(xj) + a.map_or(0.0, |a| k(2.0 * a - xj)) + b.map_or(0.0, |b| k(2.0 * b - xj))
    }).sum();
    sum / (n.max(1) as f64 * h)
}

/// How many points each violin's outline is traced from when `places` is not
/// given: [`DEFAULT_SLOT_PLACES`].
///
/// Fewer than the curve's 256 because a violin is drawn at slot width rather than
/// panel width — a fifth of the page for a handful of categories — so the extra
/// vertices land inside the same pixel and cost bytes for nothing.
#[cfg(test)]
const SLOT_SAMPLES: usize = DEFAULT_SLOT_PLACES;

fn density(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DensitySpec>) -> DataFrame {
    // A categorical key with a measure beside it is the **violin** (spec §5): the
    // estimate spreads along the measure axis and is drawn across the category's
    // slot. Without that measure there is nothing to estimate along, which
    // `legality::check_distribution_axis` refuses before this runs; see `bin`.
    if df.str_col(x_field).is_some() {
        return if df.float_col(y_field).is_some() {
            slot_density(df, x_field, y_field, spec)
        } else {
            DataFrame::new()
        };
    }
    let Some(xs) = df.float_col(x_field) else { return df.clone() };
    let n = xs.len();
    if n == 0 { return DataFrame::new(); }

    let mn = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    if !mn.is_finite() { return DataFrame::new(); }

    let h = bandwidth(xs, 1, spec);
    let support = spec.map(|s| s.support).unwrap_or_default();
    let (lo, hi) = estimate_span(xs, h, support);

    let m = spec.and_then(|s| s.places).unwrap_or(DEFAULT_CURVE_PLACES).max(MIN_PLACES);
    let eval_xs: Vec<f64> = (0..m)
        .map(|i| lo + (i as f64 / (m - 1) as f64) * (hi - lo))
        .collect();
    let eval_ys: Vec<f64> = eval_xs.iter().map(|&at| kernel_density_at(at, xs, h, support)).collect();

    DataFrame::new()
        .with_float(x_field, eval_xs)
        .with_float(y_field, eval_ys)
}

// ---------------------------------------------------------------------------
// partition — a whole apportioned among nested parts
// ---------------------------------------------------------------------------

/// A node's own name, at its own level: `"Housing"` on the inner ring,
/// `"Energy"` on the rim. Named plainly because it is not internal — it is the
/// column a caller writes out loud as `label(name)`, the way a binned count is
/// named on `color(count)`.
pub const NODE_NAME: &str = "name";

/// Which ring a node sits on, counting the innermost as 1. The *measure* axis of
/// a partition, synthesized exactly as a tally is: nothing in the table carries
/// it, so the transform publishes it, and `y(depth, limits = c(0, 4))` is what
/// the caller then writes to hollow out the middle (spec §15 — a hole is a
/// stretch of the radial axis with nothing standing on it).
pub const NODE_DEPTH: &str = "depth";

/// A partition node's **place** along the weight axis: the center of its
/// rectangle, where a `text` layer writes its name. It has a name of its own
/// because the weight column keeps the weight (2026-11-25): written over the
/// weight's own name, the place was what `label(people)` printed (723.8 in all four
/// of Ashford's cells) and what `color(people)` colored by, with no message. The
/// renderer reads a partition's weight axis from here, as the network reads its
/// positions from [`LAYOUT_X`].
pub const NODE_PLACE: &str = "node_place";

/// Where each leaf's path stops, and whether any interior node carries a value.
///
/// Split out from [`partition`] because **`legality` asks the same question
/// first** and must answer it fatally: a table where a parent has a number of
/// its own is genuinely ambiguous (plotly spells the two readings
/// `branchvalues="total"` and `"remainder"`), and §12 says refuse rather than
/// guess. One function so the check and the layout cannot disagree about what
/// the tree is — the hand-written-list-beside-a-generated-one failure again.
pub struct Paths {
    /// Per row, how many leading levels are non-empty. `0` means the row names no
    /// root and takes no part in the picture.
    pub depth: Vec<usize>,
    /// Per row, the level values down to `depth`, then empty strings.
    pub path: Vec<Vec<String>>,
    /// A prefix that both **ends** at some node and **continues** past it, which
    /// is an interior node carrying its own value. Carries the offending path,
    /// for the diagnostic.
    pub interior: Option<Vec<String>>,
    /// A row whose levels resume after a gap (`group` set, `item` empty, `detail`
    /// set). A hole in the middle of a path is not a ragged rim: the rim is where
    /// a branch *stops*, and nothing below a stop can be reached.
    pub gap: Option<Vec<String>>,
}

/// Read the hierarchy out of the level columns, without laying anything out.
pub fn paths(df: &DataFrame, levels: &[String]) -> Paths {
    let cols: Vec<Option<&Vec<String>>> =
        levels.iter().map(|l| df.str_col(l)).collect();
    let n = df.len();

    let mut depth = vec![0usize; n];
    let mut path = vec![Vec::<String>::new(); n];
    let mut gap = None;

    for r in 0..n {
        let mut p: Vec<String> = Vec::with_capacity(levels.len());
        let mut d = 0usize;
        let mut stopped = false;
        for c in cols.iter() {
            // A missing column reads as empty rather than as an error: `legality`
            // has already refused a level that is not there, so reaching here with
            // one means the check is being bypassed and an empty branch is the
            // least surprising answer.
            let v = c.and_then(|col| col.get(r)).cloned().unwrap_or_default();
            // Empty **only**. A missing value already arrives here as the empty
            // string (`gog-cli` unwraps a wire `null` to `String::default()`), so
            // there is nothing left for a spelling to catch — and catching one
            // would be a silent coercion of real data: `"NA"` is North America,
            // and a hierarchy of continents would have lost it. Found 2026-07-27
            // running plotly's repeated-labels example, whose first column is
            // exactly that.
            let v = v.trim().to_string();
            if v.is_empty() {
                stopped = true;
                p.push(String::new());
                continue;
            }
            // A value *after* a stop is a hole in the path, not a deeper branch.
            if stopped {
                if gap.is_none() {
                    let mut shown = p.clone();
                    shown.push(v.clone());
                    gap = Some(shown);
                }
                p.push(String::new());
                continue;
            }
            p.push(v);
            d += 1;
        }
        depth[r] = d;
        path[r] = p;
    }

    // An interior value: some row's path *ends* at a prefix that other rows
    // continue past. Checked prefix by prefix rather than node by node, because
    // the ambiguity is about the prefix and not about either row.
    let mut interior = None;
    'outer: for d in 1..levels.len() {
        let mut seen: Vec<(Vec<String>, bool, bool)> = Vec::new();
        for r in 0..n {
            if depth[r] < d {
                continue;
            }
            let key: Vec<String> = path[r][..d].to_vec();
            let ends = depth[r] == d;
            match seen.iter_mut().find(|(k, _, _)| *k == key) {
                Some((_, e, c)) => {
                    *e |= ends;
                    *c |= !ends;
                }
                None => seen.push((key, ends, !ends)),
            }
        }
        if let Some((k, _, _)) = seen.iter().find(|(_, e, c)| *e && *c) {
            interior = Some(k.clone());
            break 'outer;
        }
    }

    Paths { depth, path, interior, gap }
}

/// The gap a crossed partition leaves between the first level's parts, as a share
/// of the panel's width; each deeper level leaves half the one above it. What a
/// mosaic that states no `style(gap = )` leaves (`legality::mosaic_gap`).
pub const MOSAIC_GAP: f64 = 0.02;

/// Apportion a whole among nested parts: one row per **node** of the hierarchy,
/// carrying that node's arc and its ring.
///
/// **Two ideas, and neither of them walks the tree.** Lay every leaf end to end
/// in proportion to its measure, which is a running total; a node's arc is then
/// nothing more than the **extent of its own leaves**, which one minimum and one
/// maximum per group answer. The traversal a hierarchy seems to demand is only
/// needed when descendants are scattered, so the rows are ordered first — by each
/// level's *first appearance* in the table, never alphabetically, so that the
/// caller's row order still decides the sweep round the circle and `order()`
/// remains the way to change it.
///
/// **The output is the rectangular extent description, unchanged** ([`CELL_START`]):
/// four edges plus the center on the position columns. That is what makes this a
/// transform rather than a coordinate space — `zone` needed no new branch to draw
/// it, and `polar` needed no new reading, because a bent rectangle was already a
/// sector.
///
/// `measure` is the bound `x` column when there is one; with none, every leaf
/// weighs 1 and the partition tallies, which is what `count`/`proportion` already
/// do when nothing else measured.
///
/// **`cross` is which way the levels run**, and it is the whole of the difference
/// between two families of plot. Nested (the default) sends every level down the
/// *same* axis and steps the other by one ring: flat that is the icicle, bent the
/// sunburst. Crossed alternates — the first level divides the width, the second
/// divides the height *within* each of those columns, the third the width again —
/// which is Wilkinson's crossed frame (ch. 11 §11.3.5.5) and draws the **mosaic**.
/// One parameter, one orthogonal meaning (§5): everything else here is shared, and
/// the evidence is that the first level's extents come out identical either way.
///
/// Two consequences follow from crossing rather than being chosen alongside it.
/// The **depth axis is spent** — both directions now carry the hierarchy, so there
/// is no ring to step and no hole to hollow — and only the **leaves** are drawn,
/// because a parent's region is exactly the union of its children's and would be
/// nothing but ink they paint over.
///
/// **`turned` lays the weight down `y`** (2026-11-19), the way a bar turns when its
/// measure moves from `y` to `x`: orientation is read off the bindings
/// (`legality::partition_turned`), so there is no `flip`. The layout is computed
/// exactly as unturned and transposed at the end, the weight running down from the
/// top so the first branch is the top row, as a horizontal bar's first category
/// is. The four `CELL_*` columns stay the screen's edges, so nothing that draws or
/// fits them has to know; `measure_out` is the weight's axis and `depth_out` the
/// other one either way.
///
/// **`gap` is the share of the whole length left empty between two parts of the
/// first level**, and each level after leaves half the one above (ruled 2026-12-22;
/// 2026-11-18 had it a constant). One number, because the halving is what tells the
/// levels apart: a number per level would let a writer turn that off and would be a
/// list where a rule already answers. Read only when crossed. A nested partition draws
/// every level along one axis, where a part is as long as its own parts together, and
/// gaps between those would draw one amount at two lengths, so legality refuses one.
pub fn partition(
    df: &DataFrame,
    levels: &[String],
    measure: Option<&str>,
    measure_out: &str,
    depth_out: &str,
    cross: bool,
    turned: bool,
    gap: f64,
) -> DataFrame {
    let n = df.len();
    if levels.is_empty() || n == 0 {
        return DataFrame::new();
    }
    let Paths { depth, path, .. } = paths(df, levels);

    // First-appearance rank per level, so ordering the rows groups each branch
    // without imposing an alphabet on it. A level a row does not reach sorts last,
    // which only ever separates a ragged rim's short branches from long ones
    // sharing their prefix — and never reorders the branches themselves.
    let ranks: Vec<HashMap<String, usize>> = (0..levels.len())
        .map(|d| {
            let mut m = HashMap::new();
            for r in 0..n {
                if depth[r] > d {
                    let k = &path[r][d];
                    let next = m.len();
                    m.entry(k.clone()).or_insert(next);
                }
            }
            m
        })
        .collect();

    let mut rows: Vec<usize> = (0..n).filter(|&r| depth[r] > 0).collect();
    rows.sort_by_key(|&r| {
        (0..levels.len())
            .map(|d| {
                if depth[r] > d {
                    ranks[d].get(&path[r][d]).copied().unwrap_or(usize::MAX)
                } else {
                    usize::MAX
                }
            })
            .collect::<Vec<_>>()
    });

    // Every leaf, laid end to end. The axis runs 0 .. total in the measure's own
    // units, so `* proportion` normalizes it exactly as it normalizes a tally,
    // and no `share =` knob has to exist.
    let weight = |r: usize| -> f64 {
        match measure.and_then(|m| df.float_col(m)) {
            Some(v) => v.get(r).copied().filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(0.0),
            None => 1.0,
        }
    };
    let mut lo = Vec::with_capacity(rows.len());
    let mut hi = Vec::with_capacity(rows.len());
    let mut at = 0.0;
    for &r in &rows {
        lo.push(at);
        at += weight(r);
        hi.push(at);
    }
    if at <= 0.0 {
        return DataFrame::new();
    }

    // One region per level; a node is a run of consecutive rows sharing a prefix,
    // and its extent is that run's.
    let mut name = Vec::new();
    let mut total = Vec::new();
    let mut x_center = Vec::new();
    let mut y_center = Vec::new();
    let mut ring = Vec::new();
    let mut c_start = Vec::new();
    let mut c_end = Vec::new();
    let mut c_lower = Vec::new();
    let mut c_upper = Vec::new();
    let mut level_vals: Vec<Vec<String>> = vec![Vec::new(); levels.len()];

    // The box a node has to divide, and the span of leaves that box was drawn for,
    // carried **per leaf row** rather than in a tree. A level overwrites the rows
    // underneath it before the next one reads them, so a node always finds its
    // parent's rectangle at its own first row and nothing ever walks back up — the
    // same trick the running total plays for the arcs, one dimension over.
    // Crossed only: the nested reading's other axis is the ring, which needs no
    // parent at all.
    //
    // **The two axes carry different quantities, and the root says so.** Width runs
    // `0 .. total` in the measure's own units, exactly as the nested reading's does,
    // so `* proportion` turns it into shares and no knob had to exist. Height runs
    // `0 .. 1` and cannot do otherwise: every column fills it, so what a height
    // reads is that cell's share **of its own column**, and the total measure is not
    // the thing being divided. Drawn `0 .. total` it invited the axis to be read as
    // a count, which it is not for any column but the whole table.
    let mut parent = vec![(0.0, at, 0.0, 1.0, 0.0, at); rows.len()];

    for d in 1..=levels.len() {
        // **Each split leaves a gap between its parts, narrower at each level**
        // (crossed only; ruled 2026-11-18), so a first-level group can be told
        // from a second-level one without color. The mosaic tools all do it, base R's
        // `mosaicplot()`, `vcd` and `statsmodels`, whose gap "will be updated with a
        // decreasing gap": the outline of a first-level group is then the widest
        // channel on the page, and color is free for the last level. A node needs
        // its place among its siblings for that, so the level's nodes are counted
        // first, per parent.
        let mut sib: HashMap<usize, (usize, usize)> = HashMap::new();
        if cross {
            let mut runs: Vec<(usize, Vec<String>, bool)> = Vec::new();
            let mut k = 0;
            while k < rows.len() {
                if depth[rows[k]] < d {
                    k += 1;
                    continue;
                }
                let key = &path[rows[k]][..d];
                let mut m = k;
                while m + 1 < rows.len() && depth[rows[m + 1]] >= d && path[rows[m + 1]][..d] == *key {
                    m += 1;
                }
                runs.push((k, path[rows[k]][..d - 1].to_vec(), hi[m] > lo[k]));
                k = m + 1;
            }
            // Only a part with some weight is separated from its neighbors: an
            // empty combination draws nothing, and a gap kept for it would read as
            // a part that is not there.
            let mut count: HashMap<Vec<String>, usize> = HashMap::new();
            for (_, parent_key, weighed) in &runs {
                *count.entry(parent_key.clone()).or_insert(0) += usize::from(*weighed);
            }
            let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
            for (start, parent_key, weighed) in runs {
                let o = seen.entry(parent_key.clone()).or_insert(0);
                // An empty part sits after the last weighed part before it, at
                // that part's own gap, so it lies on the edge and moves nothing.
                let ord = if weighed { *o } else { o.saturating_sub(1) };
                sib.insert(start, (ord, count[&parent_key].max(1)));
                *o += usize::from(weighed);
            }
        }
        let mut i = 0;
        while i < rows.len() {
            if depth[rows[i]] < d {
                i += 1;
                continue;
            }
            let key = &path[rows[i]][..d];
            let mut j = i;
            while j + 1 < rows.len()
                && depth[rows[j + 1]] >= d
                && path[rows[j + 1]][..d] == *key
            {
                j += 1;
            }
            let (a0, a1) = (lo[i], hi[j]);
            // A **leaf** is a node no row goes deeper than. It is not the same as
            // "sits on the last level": a branch may stop early, which is what
            // gives a hierarchy its ragged rim, and those short branches are leaves
            // where they stop.
            let leaf = rows[i..=j].iter().all(|&r| depth[r] == d);
            let rect = if cross {
                // The node's share **of its parent**, which is the one number the
                // crossed reading needs and the nested one does not. Odd levels
                // divide the width and even levels the height, so a level always
                // cuts across the one above it; that alternation is the whole of
                // what `cross` means.
                let (px0, px1, py0, py1, ps0, ps1) = parent[i];
                let span = ps1 - ps0;
                let (f0, f1) = match span > 0.0 {
                    true => ((a0 - ps0) / span, (a1 - ps0) / span),
                    false => (0.0, 1.0),
                };
                // The parts share the parent's length less the gaps between them,
                // each in proportion as before, so a tile's area still reads its
                // share. The gap is `gap` of the panel at the first level and
                // half the one above at each level after (width in the measure's
                // units, height in shares), held to half the parent's length so a
                // crowded split keeps its tiles.
                let across = d % 2 == 1;
                let (ord, cnt) = sib.get(&i).copied().unwrap_or((0, 1));
                let len = if across { px1 - px0 } else { py1 - py0 };
                let unit = if across { at } else { 1.0 };
                let gaps = cnt.saturating_sub(1) as f64;
                let g = match gaps > 0.0 {
                    true => (gap / 2f64.powi(d as i32 - 1) * unit).min(len * 0.5 / gaps),
                    false => 0.0,
                };
                let room = len - g * gaps;
                let shift = g * ord as f64;
                let r = match across {
                    true => (px0 + f0 * room + shift, px0 + f1 * room + shift, py0, py1),
                    false => (px0, px1, py0 + f0 * room + shift, py0 + f1 * room + shift),
                };
                for p in parent[i..=j].iter_mut() {
                    *p = (r.0, r.1, r.2, r.3, a0, a1);
                }
                r
            } else {
                (a0, a1, d as f64, d as f64 + 1.0)
            };
            if cross && !leaf {
                i = j + 1;
                continue;
            }
            name.push(key[d - 1].clone());
            // The node's own weight: the leaves it covers, added up, in the
            // measure's units and before any gap, so `label(people)` prints the
            // people in a cell and `* proportion` leaves it alone.
            total.push(a1 - a0);
            x_center.push((rect.0 + rect.1) / 2.0);
            y_center.push((rect.2 + rect.3) / 2.0);
            ring.push(d as f64 + 0.5);
            c_start.push(rect.0);
            c_end.push(rect.1);
            c_lower.push(rect.2);
            c_upper.push(rect.3);
            // Every level column is carried, filled down to this node's own depth
            // and empty below it, so `color(group)` colors a rim node by the
            // branch it belongs to rather than by itself.
            for (l, col) in level_vals.iter_mut().enumerate() {
                col.push(if l < d { key[l].clone() } else { String::new() });
            }
            i = j + 1;
        }
    }

    // The ring rides on **both** names, and the duplication is the same one a
    // hexagonal mesh already makes (see [`CELL_Y`]). `depth` is the name a caller
    // says out loud — `y(depth, limits = c(0, 4))` is what hollows out the middle
    // — while `depth_out` is whatever column the plot's measure axis is reading,
    // which is the empty name when nothing is bound there. Writing only the first
    // left an unbound axis with no column to fit and every ring crushed against
    // the rim; writing only the second made the hole unsayable. A tally has the
    // same two duties and answers them the same way.
    // Turned, the weight axis becomes `y`, read from the top: a place `a` along
    // the weight lands at `at - a`, so the first branch is the top row. The other
    // axis (the ring, or a crossed level's share) becomes `x` unchanged.
    let (c_start, c_end, c_lower, c_upper, x_center, y_center) = match turned {
        false => (c_start, c_end, c_lower, c_upper, x_center, y_center),
        true => (
            c_lower,
            c_upper,
            c_end.iter().map(|e| at - e).collect(),
            c_start.iter().map(|s| at - s).collect(),
            x_center.iter().map(|c| at - c).collect(),
            y_center,
        ),
    };
    let mut out = DataFrame::new()
        .with_str(NODE_NAME, name)
        .with_float(NODE_DEPTH, ring.clone())
        .with_float(CELL_START, c_start)
        .with_float(CELL_END, c_end)
        .with_float(CELL_LOWER, c_lower)
        .with_float(CELL_UPPER, c_upper)
        .with_float(measure_out, x_center);
    if depth_out != NODE_DEPTH && depth_out != measure_out {
        // Crossed, the second axis holds a **place** like the first one does, so a
        // `text` layer reads its label's height from it. Nested, it holds the ring,
        // which is that reading's whole vertical story.
        out = out.with_float(depth_out, if cross { y_center } else { ring });
    }
    // **The weight column holds each node's weight**, under the name the sentence
    // gave it (or the tally's, when nothing is weighed), so every channel that
    // names it reads an amount rather than a place: `label(people)` prints a cell's
    // people and `color(people)` colors by them. The place has its own column.
    let weight_name = measure.unwrap_or(CELL_COUNT);
    if weight_name != measure_out && weight_name != depth_out
        && weight_name != NODE_NAME && weight_name != NODE_DEPTH
        && !levels.iter().any(|l| l == weight_name)
    {
        out = out.with_float(weight_name, total);
    }
    for (l, col) in level_vals.into_iter().enumerate() {
        // A level column keeps its declared order, so a factor's levels survive
        // being partitioned — the same courtesy `keyed` does every key column.
        out = match df.levels(&levels[l]) {
            Some(lv) => out.with_levels(levels[l].clone(), col, lv.to_vec()),
            None => out.with_str(levels[l].clone(), col),
        };
    }
    out
}

/// `partition * proportion`: the measure axis divided by its total, so it runs
/// `0 .. 1` and each node's extent along it is its share of the whole.
///
/// This is `proportion`'s one meaning, read on a partition's output. The leaves lie
/// end to end on the measure axis, so the total is where the last one ends, and
/// dividing the two edges and the center by it turns amounts into shares. Nothing
/// else moves: a crossed partition's other axis is already each cell's share of its
/// own column, and a nested one's is the ring.
pub fn partition_shares(df: &DataFrame, measure_out: &str, turned: bool) -> DataFrame {
    // The weight's axis: `x`'s edges, or `y`'s when the partition is turned.
    let (lo, hi) = match turned {
        false => (CELL_START, CELL_END),
        true => (CELL_LOWER, CELL_UPPER),
    };
    let total = df.float_col(hi)
        .map(|c| c.iter().copied().filter(|v| v.is_finite()).fold(0.0, f64::max))
        .unwrap_or(0.0);
    if total <= 0.0 {
        return df.clone();
    }
    let mut out = df.clone();
    for field in [lo, hi, measure_out] {
        if let Some(c) = df.float_col(field) {
            out = out.with_float(field, c.iter().map(|v| v / total).collect());
        }
    }
    out
}

/// The flow diagram's shared layout — one computation, projected per reading
/// mark exactly as `partition` feeds a rectangle and a name (spec §15, the flow
/// entry). One input row is one path through every stage; rows sharing a path
/// are aggregated, and a row missing a stage value is dropped (`check_flow`
/// counts what that costs, so the drop is never silent).
///
/// Everything here is deterministic by construction: slot order per stage is
/// the declared level order, first appearance otherwise; paths at a stage sort
/// node-first and then by their slots at the nearest stages, outward, so a
/// node's paths are contiguous and two layers reading one table land on
/// identical numbers. The stacks are **contiguous** — no padding row is
/// invented between nodes — so the measure axis reads true cumulative
/// magnitude and keeps its ticks, which is half of what parts this mark's ink
/// from the funnel connector §18 refuses.
struct FlowLayout {
    /// The stage columns, in the atom's order.
    stages: Vec<String>,
    /// Distinct paths, each with its per-stage category ranks, values, weight,
    /// and per-stage running offset (the path's interval at stage `k` is
    /// `offset[k] .. offset[k] + weight`).
    paths: Vec<FlowPath>,
    /// Per stage: category names in slot order.
    cats: Vec<Vec<String>>,
}

struct FlowPath {
    values: Vec<String>,
    ranks: Vec<usize>,
    /// The path's values in the columns that split it without being stages
    /// (a `color` or `pattern` of categories on the bands), and their ranks.
    /// Empty for the slots, which no such column reaches.
    split: Vec<String>,
    split_ranks: Vec<usize>,
    weight: f64,
    offsets: Vec<f64>,
}

/// `split` names the columns that divide a path without being stages: a band's
/// `color` or `pattern` of categories that `flow(...)` does not list, read the
/// way a color of categories splits a line. Each part of a path keeps its place
/// at every stage and sorts after the stages, so the parts of one path lie side
/// by side, in the column's order, and never cross one another. The slots are
/// sums over the paths at each stage, so they are the same with or without it.
fn flow_layout(
    df: &DataFrame, stages: &[String], split: &[String], measure: Option<&str>,
) -> Option<FlowLayout> {
    let n = df.len();
    if stages.len() < 2 || n == 0 {
        return None;
    }
    let cols: Vec<&Vec<String>> = stages.iter()
        .map(|s| df.str_col(s))
        .collect::<Option<Vec<_>>>()?;
    let weight = |r: usize| -> f64 {
        match measure.and_then(|m| df.float_col(m)) {
            Some(v) => v.get(r).copied().filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(0.0),
            None => 1.0,
        }
    };

    // Slot order per stage, from `categories_across`, the one owner of category
    // order: the declared levels, then any value they leave out, in order of
    // first appearance. Restating the rule here once kept only the levels, so a
    // row whose value was not listed found no slot and was dropped in silence.
    // A missing value is no slot: its rows are left out below, and the flow
    // check in `legality` says how many.
    let cats: Vec<Vec<String>> = stages.iter()
        .map(|s| crate::data::categories_across(&[df], s).into_iter()
            .filter(|v| !v.is_empty())
            .collect())
        .collect();

    // The columns that split a path, each with its categories in the same order.
    let split_cols: Vec<&Vec<String>> = split.iter().filter_map(|s| df.str_col(s)).collect();
    let split_cats: Vec<Vec<String>> = split.iter()
        .filter(|s| df.str_col(s).is_some())
        .map(|s| crate::data::categories_across(&[df], s))
        .collect();

    // Aggregate rows into paths. A path is the full tuple of stage values, and
    // of the splitting columns' values; rows sharing one add their weights, which
    // is what quietly marginalizes any column the sentence did not name.
    let mut paths: Vec<FlowPath> = Vec::new();
    for r in 0..n {
        let values: Vec<String> = cols.iter().map(|c| c[r].clone()).collect();
        if values.iter().any(|v| v.is_empty()) {
            continue;
        }
        let Some(ranks) = values.iter().enumerate()
            .map(|(k, v)| cats[k].iter().position(|c| c == v))
            .collect::<Option<Vec<usize>>>()
        else {
            continue;
        };
        let part: Vec<String> = split_cols.iter().map(|c| c[r].clone()).collect();
        let split_ranks: Vec<usize> = part.iter().zip(&split_cats)
            .map(|(v, cs)| cs.iter().position(|c| c == v).unwrap_or(cs.len()))
            .collect();
        let w = weight(r);
        match paths.iter_mut().find(|p| p.values == values && p.split == part) {
            Some(p) => p.weight += w,
            None => paths.push(FlowPath {
                values, ranks, split: part, split_ranks, weight: w, offsets: Vec::new(),
            }),
        }
    }
    paths.retain(|p| p.weight > 0.0);
    if paths.is_empty() {
        return None;
    }

    // Stack each stage: paths sort node-first (so a node's interval is one
    // contiguous run), then by their slots at the nearest stages — the one
    // before, the one after, then outward. Two bands sharing a slot take the
    // order of the nearest stage where they part, so a pair changes order only
    // where two stages put it in opposite orders, and only once: no other
    // node-first stacking crosses less in total, counting each crossing pair
    // by the product of its two weights. Breaking the tie by the whole path
    // from stage 0 let the first stage order the bands at every later one.
    // Every stage enters the key, so it is one total order.
    for k in 0..stages.len() {
        let key = nearest_stages_first(k, stages.len());
        let mut order: Vec<usize> = (0..paths.len()).collect();
        order.sort_by(|&a, &b| {
            key.iter().map(|&s| paths[a].ranks[s])
                .cmp(key.iter().map(|&s| paths[b].ranks[s]))
                .then_with(|| paths[a].split_ranks.cmp(&paths[b].split_ranks))
        });
        // Each path is visited exactly once per stage, so `offsets[k]` lands on
        // the right index by construction.
        let mut at = 0.0;
        for &i in &order {
            paths[i].offsets.push(at);
            at += paths[i].weight;
        }
    }

    Some(FlowLayout { stages: stages.to_vec(), paths, cats })
}

/// The order in which stage `k` consults the stages when it stacks its bands:
/// itself first (the node), then outward by distance, the earlier neighbor
/// before the later one — `k, k−1, k+1, k−2, k+2, …` over `0..n`. Which
/// neighbor goes first decides only in which gap a pair's one unavoidable
/// crossing lands, never how much crosses in total.
fn nearest_stages_first(k: usize, n: usize) -> Vec<usize> {
    let mut out = vec![k];
    for d in 1..n {
        if d <= k {
            out.push(k - d);
        }
        if k + d < n {
            out.push(k + d);
        }
    }
    out
}

/// The two column names a flow's count interval is published under: the measure
/// axis's pair, which is `y`'s when the stages run left to right and `x`'s when
/// they run top to bottom (`down`). The fitter of each axis reads its own pair,
/// so publishing under the other axis's names is the whole of turning the flow.
fn flow_interval_names(down: bool) -> (&'static str, &'static str) {
    if down { (CELL_START, CELL_END) } else { (CELL_LOWER, CELL_UPPER) }
}

/// The node projection: one row per (stage, category), read by `zone` (the
/// slot) and `text` (the name at its center, `label(name)` as under
/// `partition`). Publishes the measure pair only — the domain axis is the
/// slotted one, which is the mixed mesh's shape: "the cut axis's two edges,
/// nothing for the slotted one."
pub fn flow_nodes(
    df: &DataFrame, stages: &[String], measure: Option<&str>, measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = flow_layout(df, stages, &[], measure) else {
        return DataFrame::new();
    };
    let mut stage_col = Vec::new();
    let mut name = Vec::new();
    let mut lower = Vec::new();
    let mut upper = Vec::new();
    let mut center = Vec::new();
    for (k, stage) in fl.stages.iter().enumerate() {
        for cat in &fl.cats[k] {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for p in fl.paths.iter().filter(|p| &p.values[k] == cat) {
                lo = lo.min(p.offsets[k]);
                hi = hi.max(p.offsets[k] + p.weight);
            }
            if lo >= hi {
                continue;
            }
            stage_col.push(stage.clone());
            name.push(cat.clone());
            lower.push(lo);
            upper.push(hi);
            center.push((lo + hi) / 2.0);
        }
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let out = DataFrame::new()
        .with_levels(FLOW_STAGE, stage_col, fl.stages.clone())
        .with_str(NODE_NAME, name)
        .with_float(lo_name, lower)
        .with_float(hi_name, upper);
    match measure_out.is_empty() || measure_out == FLOW_STAGE {
        true => out,
        false => out.with_float(measure_out, center),
    }
}

/// The band projection: one row per (path, stage), read by `ribbon`. Rows
/// sharing a [`FLOW_PATH`] key are one path in stage order, and each
/// consecutive pair is one band's two ends — the low/high-rows shape `range`
/// established, one column deeper. [`CELL_LOWER`]/[`CELL_UPPER`] carry the
/// path's interval at that row's stage, and [`FLOW_STAGE`] holds every stage,
/// so the axis a bands-only plot fits from is already complete. Every stage
/// column rides along with its declared levels, so `color(<any stage>)`
/// colors a band by the category its path holds there — well defined
/// precisely because a band is a whole path's slice, never a merged
/// aggregate.
pub fn flow_bands(
    df: &DataFrame, stages: &[String], split: &[String], measure: Option<&str>,
    measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = flow_layout(df, stages, split, measure) else {
        return DataFrame::new();
    };
    // Paths in one global order, each contributing its full run of stages, so
    // the writer pairs consecutive rows and the painting order is the path
    // order.
    let mut order: Vec<usize> = (0..fl.paths.len()).collect();
    order.sort_by(|&a, &b| fl.paths[a].ranks.cmp(&fl.paths[b].ranks)
        .then_with(|| fl.paths[a].split_ranks.cmp(&fl.paths[b].split_ranks)));
    let mut path_key = Vec::new();
    let mut stage_col = Vec::new();
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    let mut center = Vec::new();
    let mut carried: Vec<Vec<String>> = vec![Vec::new(); fl.stages.len()];
    let split_names: Vec<&String> = split.iter().filter(|s| df.str_col(s).is_some()).collect();
    let mut split_carried: Vec<Vec<String>> = vec![Vec::new(); split_names.len()];
    for (slot, &i) in order.iter().enumerate() {
        let p = &fl.paths[i];
        for k in 0..fl.stages.len() {
            path_key.push(format!("p{slot}"));
            stage_col.push(fl.stages[k].clone());
            lo.push(p.offsets[k]);
            hi.push(p.offsets[k] + p.weight);
            center.push(p.offsets[k] + p.weight / 2.0);
            for (s, col) in carried.iter_mut().enumerate() {
                col.push(p.values[s].clone());
            }
            for (s, col) in split_carried.iter_mut().enumerate() {
                col.push(p.split[s].clone());
            }
        }
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let mut out = DataFrame::new()
        .with_str(FLOW_PATH, path_key)
        .with_levels(FLOW_STAGE, stage_col, fl.stages.clone())
        .with_float(lo_name, lo)
        .with_float(hi_name, hi);
    if !measure_out.is_empty() && measure_out != FLOW_STAGE {
        out = out.with_float(measure_out, center);
    }
    for (s, col) in carried.into_iter().enumerate() {
        out = match df.levels(&fl.stages[s]) {
            Some(lv) => out.with_levels(fl.stages[s].clone(), col, lv.to_vec()),
            None => out.with_str(fl.stages[s].clone(), col),
        };
    }
    // The splitting columns ride along too, so the writer colors each part by
    // its own value and the legend's order is the column's.
    for (name, col) in split_names.into_iter().zip(split_carried) {
        if fl.stages.contains(name) {
            continue;
        }
        out = match df.levels(name) {
            Some(lv) => out.with_levels(name.clone(), col, lv.to_vec()),
            None => out.with_str(name.clone(), col),
        };
    }
    out
}

/// Which end of a shared flow's band a row is: the place the amount leaves, or
/// the place it arrives at. A band's two rows are consecutive in the frame, the
/// leaving end first, so the writer pairs them as it pairs a stage flow's rows.
pub const FLOW_END: &str = "end";

/// A shared flow's layout (`flow(from, to, same_places = TRUE)`): one count axis, one
/// slot per place, and each band's two ends on it.
///
/// **A place is one slot, whichever column names it.** Its interval is as long as
/// the amounts leaving it and arriving at it together, so the axis runs from 0 to
/// twice the total: every amount is counted once at each of its two ends, which is
/// what makes each end of a band as wide as the band. The stacks are contiguous,
/// as a stage flow's are, so the count axis keeps its real ticks.
///
/// **A slot is in two parts: the ends where its place is named in the first
/// column, then the ends where it is named in the second** (ruled 2026-10-03).
/// In a table of trade that is what a country sends and then what
/// it receives, so a reader can tell the two apart by where a band meets the slot.
/// The bands' color could not say it: colored by exporter, every band at China
/// was either China's own color, an export, or a partner's, an import, and the two
/// were interleaved along one run. The writer shades the second part.
///
/// **Within a part, the ends are ordered by where their partner is.** Going
/// forward from the place, the partner reached last attaches first and the partner
/// reached first attaches last, so a band to a neighbor before the place leaves
/// from the start of its part and one to a neighbor after it from the end. On a
/// line that nests each part's arches; on a ring, where the same order is read
/// around the circle, it keeps two bands of one part from crossing at their roots.
/// Ties fall to the column the bands are split by, then to the table's order, so
/// the layout is one total order.
struct SharedLayout {
    places: Vec<String>,
    /// Each place's interval on the count axis, in place order.
    slots: Vec<(f64, f64)>,
    /// Where each place's second part begins: the slot's end when nothing arrives
    /// at the place, its start when nothing leaves it.
    arrive: Vec<f64>,
    bands: Vec<SharedBand>,
}

struct SharedBand {
    /// Each end's interval on the count axis: the leaving end, then the arriving one.
    ends: [(f64, f64); 2],
    /// The two columns' values, and the splitting columns' values.
    values: [String; 2],
    split: Vec<String>,
}

/// The order of a shared flow's places: the declared levels of either column,
/// the first column's first, where they have them; then every other value in the
/// order it first appears, reading each row's two columns left to right. One
/// list for both columns, since a place is one place whichever column names it.
fn shared_places(df: &DataFrame, from: &str, to: &str) -> Option<Vec<String>> {
    let (a, b) = (df.str_col(from)?, df.str_col(to)?);
    let present = |v: &String| a.iter().chain(b.iter()).any(|x| x == v);
    let mut places: Vec<String> = Vec::new();
    for col in [from, to] {
        if let Some(lv) = df.levels(col) {
            for v in lv {
                if !places.contains(v) && present(v) {
                    places.push(v.clone());
                }
            }
        }
    }
    for r in 0..a.len().min(b.len()) {
        for v in [&a[r], &b[r]] {
            if !v.is_empty() && !places.contains(v) {
                places.push(v.clone());
            }
        }
    }
    Some(places)
}

/// One part of a link: the rows that name one pair of places and one value of
/// each splitting column, their amounts added, as a stage flow's rows sharing a
/// path are. `split_ranks` is each splitting value's place in its column's
/// order, which orders a link's parts. Shared by the shared flow and the
/// layered flow, so the two cannot disagree about which rows make a link.
struct LinkPart {
    at: [usize; 2],
    values: [String; 2],
    split: Vec<String>,
    split_ranks: Vec<usize>,
    w: f64,
}

/// The parts of a list of links between `places`, in the order they first
/// appear, each with an amount above zero. A row whose amount is missing,
/// negative or not a number weighs nothing, and a row naming no place at
/// either end is no link.
fn link_parts(
    df: &DataFrame, from: &str, to: &str, split: &[String], measure: Option<&str>, places: &[String],
) -> Option<Vec<LinkPart>> {
    let (a, b) = (df.str_col(from)?, df.str_col(to)?);
    let weight = |r: usize| -> f64 {
        match measure.and_then(|m| df.float_col(m)) {
            Some(v) => v.get(r).copied().filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(0.0),
            None => 1.0,
        }
    };
    let split_cols: Vec<&Vec<String>> = split.iter().filter_map(|s| df.str_col(s)).collect();
    let split_cats: Vec<Vec<String>> = split.iter()
        .filter(|s| df.str_col(s).is_some())
        .map(|s| crate::data::categories_across(&[df], s))
        .collect();
    let mut parts: Vec<LinkPart> = Vec::new();
    for r in 0..a.len().min(b.len()) {
        if a[r].is_empty() || b[r].is_empty() {
            continue;
        }
        let (Some(i), Some(j)) = (places.iter().position(|p| *p == a[r]),
                                  places.iter().position(|p| *p == b[r])) else { continue };
        let part: Vec<String> = split_cols.iter().map(|c| c[r].clone()).collect();
        let ranks: Vec<usize> = part.iter().zip(&split_cats)
            .map(|(v, cs)| cs.iter().position(|c| c == v).unwrap_or(cs.len()))
            .collect();
        let w = weight(r);
        match parts.iter_mut().find(|p| p.at == [i, j] && p.split == part) {
            Some(p) => p.w += w,
            None => parts.push(LinkPart {
                at: [i, j], values: [a[r].clone(), b[r].clone()], split: part, split_ranks: ranks, w,
            }),
        }
    }
    parts.retain(|p| p.w > 0.0);
    Some(parts)
}

fn shared_layout(
    df: &DataFrame, from: &str, to: &str, split: &[String], measure: Option<&str>,
) -> Option<SharedLayout> {
    let places = shared_places(df, from, to)?;
    let n = places.len();
    if n == 0 {
        return None;
    }
    // Rows sharing a pair of places, and the splitting columns' values, are one
    // band: their amounts add, as a stage flow's rows sharing a path do.
    let pending = link_parts(df, from, to, split, measure, &places)?;
    if pending.is_empty() {
        return None;
    }

    // Every end, then each place's ends in the order the doc comment states.
    // (band, side): side 0 leaves, side 1 arrives.
    let mut ends: Vec<(usize, usize)> = (0..pending.len()).flat_map(|k| [(k, 0), (k, 1)]).collect();
    let forward = |place: usize, partner: usize| (partner + n - place) % n;
    ends.sort_by(|&(k1, s1), &(k2, s2)| {
        let (p1, q1) = (pending[k1].at[s1], pending[k1].at[1 - s1]);
        let (p2, q2) = (pending[k2].at[s2], pending[k2].at[1 - s2]);
        p1.cmp(&p2)
            .then_with(|| s1.cmp(&s2))
            .then_with(|| forward(p2, q2).cmp(&forward(p1, q1)))
            .then_with(|| pending[k1].split_ranks.cmp(&pending[k2].split_ranks))
            .then_with(|| k1.cmp(&k2))
    });
    let mut at = 0.0;
    let mut slots = vec![(0.0, 0.0); n];
    let mut arrive = vec![0.0; n];
    let mut placed = vec![[(0.0, 0.0); 2]; pending.len()];
    let mut i = 0;
    for (p, slot) in slots.iter_mut().enumerate() {
        let start = at;
        let mut turn = None;
        while i < ends.len() && pending[ends[i].0].at[ends[i].1] == p {
            let (k, s) = ends[i];
            if s == 1 && turn.is_none() {
                turn = Some(at);
            }
            placed[k][s] = (at, at + pending[k].w);
            at += pending[k].w;
            i += 1;
        }
        *slot = (start, at);
        arrive[p] = turn.unwrap_or(at);
    }
    let bands = pending.into_iter().zip(placed)
        .map(|(p, e)| SharedBand { ends: e, values: p.values, split: p.split })
        .collect();
    Some(SharedLayout { places, slots, arrive, bands })
}

/// Where a shared flow's slot turns from its first part to its second, on the
/// count axis: the ends where the place is named in the first column lie before
/// it, and the ends where it is named in the second from it on. The writer shades
/// the part after it.
pub const FLOW_ARRIVE: &str = "flow_arrive";

/// A shared flow's slots: one row per place, read by `zone` (the slot) and
/// `text` (its name), with the place's interval under the measure pair, where its
/// second part begins under [`FLOW_ARRIVE`], and its middle under the measure's
/// own name. A place no amount reaches has no row.
pub fn shared_flow_nodes(
    df: &DataFrame, from: &str, to: &str, measure: Option<&str>, measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = shared_layout(df, from, to, &[], measure) else {
        return DataFrame::new();
    };
    let (mut name, mut lo, mut hi, mut mid) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut arrive = Vec::new();
    for ((p, &(a, b)), &turn) in fl.places.iter().zip(&fl.slots).zip(&fl.arrive) {
        if b > a {
            name.push(p.clone());
            lo.push(a);
            hi.push(b);
            mid.push((a + b) / 2.0);
            arrive.push(turn);
        }
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let out = DataFrame::new()
        .with_levels(NODE_NAME, name, fl.places.clone())
        .with_float(lo_name, lo)
        .with_float(hi_name, hi)
        .with_float(FLOW_ARRIVE, arrive);
    match measure_out.is_empty() || measure_out == FLOW_STAGE {
        true => out,
        false => out.with_float(measure_out, mid),
    }
}

/// A shared flow's bands: two rows per band, its leaving end and then its arriving
/// end, sharing one [`FLOW_PATH`] key, each with its interval on the count axis.
/// Both columns' values ride on both rows, with their declared levels, so a
/// `color` or a `brush` on either column reads the band's own place there; the
/// splitting columns ride along for the parts they make.
pub fn shared_flow_bands(
    df: &DataFrame, from: &str, to: &str, split: &[String], measure: Option<&str>,
    measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = shared_layout(df, from, to, split, measure) else {
        return DataFrame::new();
    };
    let mut path = Vec::new();
    let mut end = Vec::new();
    let (mut lo, mut hi, mut mid) = (Vec::new(), Vec::new(), Vec::new());
    let mut carried: [Vec<String>; 2] = [Vec::new(), Vec::new()];
    let split_names: Vec<&String> = split.iter().filter(|s| df.str_col(s).is_some()).collect();
    let mut split_carried: Vec<Vec<String>> = vec![Vec::new(); split_names.len()];
    for (k, band) in fl.bands.iter().enumerate() {
        for side in 0..2 {
            path.push(format!("p{k}"));
            end.push(if side == 0 { "from".to_string() } else { "to".to_string() });
            let (a, b) = band.ends[side];
            lo.push(a);
            hi.push(b);
            mid.push((a + b) / 2.0);
            for (c, col) in carried.iter_mut().enumerate() {
                col.push(band.values[c].clone());
            }
            for (s, col) in split_carried.iter_mut().enumerate() {
                col.push(band.split[s].clone());
            }
        }
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let mut out = DataFrame::new()
        .with_str(FLOW_PATH, path)
        .with_str(FLOW_END, end)
        .with_float(lo_name, lo)
        .with_float(hi_name, hi);
    if !measure_out.is_empty() && measure_out != FLOW_STAGE {
        out = out.with_float(measure_out, mid);
    }
    for (c, col) in [from, to].into_iter().zip(carried) {
        out = match df.levels(c) {
            Some(lv) => out.with_levels(c.to_string(), col, lv.to_vec()),
            None => out.with_str(c.to_string(), col),
        };
    }
    for (name, col) in split_names.into_iter().zip(split_carried) {
        if name == from || name == to {
            continue;
        }
        out = match df.levels(name) {
            Some(lv) => out.with_levels(name.clone(), col, lv.to_vec()),
            None => out.with_str(name.clone(), col),
        };
    }
    out
}

// ---------------------------------------------------------------------------
// The layered flow — a list of links, its places in layers
//
// `flow(source, target, layered = TRUE)` reads each row as a link, as the shared
// flow does, and stands the places in layers worked out from the links: the
// Sankey diagram in its general form. Three rules place everything, each fixed
// and with no setting, chosen from renders on 2026-10-03:
//
// 1. **A place stands in the first layer after every place that sends to it.**
//    A place nothing reaches stands in the first layer, so every flow starts
//    there, and a band may skip a layer or stop before the last one, which
//    stage columns cannot say.
// 2. **Each layer is sorted by where its partners are**: a place's key is the
//    amount-weighted mean height of the places it links to on one side, read
//    off every layer stacked in its current order. Four sweeps, forward over the
//    places' senders, then back over their receivers.
// 3. **Then each place moves toward its partners, keeping that order**: 32
//    passes, each place pulled to where its links would run level, the pull
//    shrinking pass by pass, and places that overlap pushed apart. This is the
//    relaxation the d3-sankey layout uses, with its re-sorting left out: re-sorted,
//    a small place could jump past a large one, which drew Wind and Solar below
//    Oil in the energy prototype and crossed their bands over it.
//
// Places in one layer stand a fixed share of the axis apart, so the count axis
// runs past the largest layer's total and its numbers are no reading of the
// data; the renderer leaves both axes blank, as it does for the shared flow.
// ---------------------------------------------------------------------------

/// The gap between two places of one layer, as a share of the count axis.
const LAYERED_GAP: f64 = 0.035;
/// The partner sort's sweeps and the relaxation's passes.
const LAYERED_SWEEPS: usize = 4;
const LAYERED_PASSES: usize = 32;

/// A layered flow's layout: each place's layer and interval, and each link
/// part's two ends.
struct LayeredLayout {
    places: Vec<String>,
    /// Each place's layer, from 0; `None` for a place no amount reaches.
    layer: Vec<Option<usize>>,
    layers: usize,
    slots: Vec<(f64, f64)>,
    bands: Vec<LayeredBand>,
}

struct LayeredBand {
    /// The source place's index, then the target's.
    at: [usize; 2],
    ends: [(f64, f64); 2],
    values: [String; 2],
    split: Vec<String>,
}

/// A layer's name on the stage axis: its number, from 1. The axis is drawn
/// blank, so the names only key the slots to their layer.
fn layer_label(k: usize) -> String {
    (k + 1).to_string()
}

/// The links of a list, each pair of places once, its amount the sum of its
/// parts, in the order the pairs first appear.
fn link_pairs(parts: &[LinkPart]) -> Vec<([usize; 2], f64)> {
    let mut pairs: Vec<([usize; 2], f64)> = Vec::new();
    for p in parts {
        match pairs.iter_mut().find(|(at, _)| *at == p.at) {
            Some((_, w)) => *w += p.w,
            None => pairs.push((p.at, p.w)),
        }
    }
    pairs
}

/// A cycle among a list of links, as the places along it with the first one
/// again at the end (`["A", "B", "A"]`), or `None`. A link from a place to
/// itself is a cycle of one. Rows that weigh nothing are no links, as in the
/// layout. A layered flow places each place after every place that sends to
/// it, so a cycle has no order, and `check_flow` refuses it with this path.
pub fn flow_cycle(df: &DataFrame, from: &str, to: &str, measure: Option<&str>) -> Option<Vec<String>> {
    let places = shared_places(df, from, to)?;
    let pairs = link_pairs(&link_parts(df, from, to, &[], measure, &places)?);
    let n = places.len();
    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (at, _) in &pairs {
        outs[at[0]].push(at[1]);
    }
    // Depth-first, in place order: 0 unseen, 1 on the current path, 2 done.
    let mut state = vec![0u8; n];
    let mut path: Vec<usize> = Vec::new();
    fn visit(i: usize, outs: &[Vec<usize>], state: &mut [u8], path: &mut Vec<usize>) -> Option<Vec<usize>> {
        state[i] = 1;
        path.push(i);
        for &j in &outs[i] {
            if state[j] == 1 {
                let from = path.iter().position(|&p| p == j).unwrap_or(0);
                let mut cycle = path[from..].to_vec();
                cycle.push(j);
                return Some(cycle);
            }
            if state[j] == 0 {
                if let Some(c) = visit(j, outs, state, path) {
                    return Some(c);
                }
            }
        }
        path.pop();
        state[i] = 2;
        None
    }
    for i in 0..n {
        if state[i] == 0 {
            if let Some(c) = visit(i, &outs, &mut state, &mut path) {
                return Some(c.into_iter().map(|k| places[k].clone()).collect());
            }
        }
    }
    None
}

fn layered_layout(
    df: &DataFrame, from: &str, to: &str, split: &[String], measure: Option<&str>,
) -> Option<LayeredLayout> {
    let places = shared_places(df, from, to)?;
    let n = places.len();
    let parts = link_parts(df, from, to, split, measure, &places)?;
    let pairs = link_pairs(&parts);
    if pairs.is_empty() || pairs.iter().any(|(at, _)| at[0] == at[1]) {
        return None;
    }
    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut ins: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (k, (at, _)) in pairs.iter().enumerate() {
        outs[at[0]].push(k);
        ins[at[1]].push(k);
    }

    // Rule 1: each place's layer, in an order that reaches a place only after
    // every place that sends to it. A list that never empties is a cycle, which
    // `check_flow` has refused before a layout is asked for.
    let mut waiting: Vec<usize> = ins.iter().map(Vec::len).collect();
    let mut ready: std::collections::VecDeque<usize> = (0..n).filter(|&i| waiting[i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(i) = ready.pop_front() {
        order.push(i);
        for &k in &outs[i] {
            let j = pairs[k].0[1];
            waiting[j] -= 1;
            if waiting[j] == 0 {
                ready.push_back(j);
            }
        }
    }
    if order.len() != n {
        return None;
    }
    let mut depth = vec![0usize; n];
    for &i in &order {
        depth[i] = ins[i].iter().map(|&k| depth[pairs[k].0[0]] + 1).max().unwrap_or(0);
    }
    let amount = |ks: &[usize]| ks.iter().map(|&k| pairs[k].1).sum::<f64>();
    let value: Vec<f64> = (0..n).map(|i| amount(&outs[i]).max(amount(&ins[i]))).collect();
    let layers = (0..n).filter(|&i| value[i] > 0.0).map(|i| depth[i]).max()? + 1;
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); layers];
    for i in 0..n {
        if value[i] > 0.0 {
            cols[depth[i]].push(i);
        }
    }

    // Rule 2: each layer sorted by its places' partners. The sort is stable, so
    // places with one key keep the order they had, the table's to begin with.
    let centers = |cols: &[Vec<usize>]| -> Vec<f64> {
        let mut pos = vec![0.0; n];
        for c in cols {
            let total: f64 = c.iter().map(|&i| value[i]).sum();
            let mut at = 0.0;
            for &i in c {
                pos[i] = (at + value[i] / 2.0) / total;
                at += value[i];
            }
        }
        pos
    };
    for _ in 0..LAYERED_SWEEPS {
        for forward in [true, false] {
            let span: Vec<usize> = if forward {
                (1..layers).collect()
            } else {
                (0..layers.saturating_sub(1)).rev().collect()
            };
            for li in span {
                let pos = centers(&cols);
                let key = |i: usize| -> f64 {
                    let (links, end) = if forward { (&ins[i], 0) } else { (&outs[i], 1) };
                    let w = amount(links);
                    if w <= 0.0 {
                        return pos[i];
                    }
                    links.iter().map(|&k| pos[pairs[k].0[end]] * pairs[k].1).sum::<f64>() / w
                };
                let mut keyed: Vec<(usize, f64)> = cols[li].iter().map(|&i| (i, key(i))).collect();
                keyed.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal));
                cols[li] = keyed.into_iter().map(|(i, _)| i).collect();
            }
        }
    }

    // The axis, and the gap: a fixed share of the axis, so the layer whose
    // places and gaps need the most room fills it.
    let most = cols.iter().map(Vec::len).max().unwrap_or(1);
    let share = if most > 1 { LAYERED_GAP.min(0.8 / (most - 1) as f64) } else { LAYERED_GAP };
    let height = cols.iter()
        .map(|c| c.iter().map(|&i| value[i]).sum::<f64>() / (1.0 - c.len().saturating_sub(1) as f64 * share))
        .fold(0.0, f64::max);
    let gap = share * height;

    // Each layer stacked in its order, its spare room shared out evenly above,
    // between and below its places.
    let mut y0 = vec![0.0; n];
    for c in &cols {
        let mut y = 0.0;
        for &i in c {
            y0[i] = y;
            y += value[i] + gap;
        }
        let spare = (height - (y - gap)) / (c.len() + 1) as f64;
        for (k, &i) in c.iter().enumerate() {
            y0[i] += spare * (k + 1) as f64;
        }
    }

    // Rule 3: each place pulled toward its partners. A link's ends sit in each
    // place in the order of the places at its other end, so a place's ideal
    // height is where its links would run level; the pull shrinks pass by pass
    // and places that overlap are pushed apart, the layer's order kept.
    let sort_links = |outs: &mut [Vec<usize>], ins: &mut [Vec<usize>], y0: &[f64]| {
        for list in outs.iter_mut() {
            list.sort_by(|&p, &q| y0[pairs[p].0[1]].partial_cmp(&y0[pairs[q].0[1]])
                .unwrap_or(std::cmp::Ordering::Equal).then(p.cmp(&q)));
        }
        for list in ins.iter_mut() {
            list.sort_by(|&p, &q| y0[pairs[p].0[0]].partial_cmp(&y0[pairs[q].0[0]])
                .unwrap_or(std::cmp::Ordering::Equal).then(p.cmp(&q)));
        }
    };
    sort_links(&mut outs, &mut ins, &y0);
    // Where `target` would stand for the link from `source` to run level.
    let level_target = |source: usize, target: usize, outs: &[Vec<usize>], ins: &[Vec<usize>], y0: &[f64]| {
        let mut y = y0[source] - (outs[source].len() as f64 - 1.0) * gap / 2.0;
        for &k in &outs[source] {
            if pairs[k].0[1] == target {
                break;
            }
            y += pairs[k].1 + gap;
        }
        for &k in &ins[target] {
            if pairs[k].0[0] == source {
                break;
            }
            y -= pairs[k].1;
        }
        y
    };
    let level_source = |source: usize, target: usize, outs: &[Vec<usize>], ins: &[Vec<usize>], y0: &[f64]| {
        let mut y = y0[target] - (ins[target].len() as f64 - 1.0) * gap / 2.0;
        for &k in &ins[target] {
            if pairs[k].0[0] == source {
                break;
            }
            y += pairs[k].1 + gap;
        }
        for &k in &outs[source] {
            if pairs[k].0[1] == target {
                break;
            }
            y -= pairs[k].1;
        }
        y
    };
    let separate = |c: &[usize], y0: &mut [f64], pull: f64| {
        let bottom = |y0: &[f64], i: usize| y0[i] + value[i];
        // Push down from `y`, from index `i` on.
        let down = |y0: &mut [f64], mut y: f64, from: usize| {
            for &i in &c[from.min(c.len())..] {
                let dy = (y - y0[i]) * pull;
                if dy > 1e-9 {
                    y0[i] += dy;
                }
                y = bottom(y0, i) + gap;
            }
        };
        // Push up from `y`, from index `i` back to the first.
        let up = |y0: &mut [f64], mut y: f64, from: isize| {
            let mut k = from;
            while k >= 0 {
                let i = c[k as usize];
                let dy = (bottom(y0, i) - y) * pull;
                if dy > 1e-9 {
                    y0[i] -= dy;
                }
                y = y0[i] - gap;
                k -= 1;
            }
        };
        if c.is_empty() {
            return;
        }
        let mid = c.len() / 2;
        let subject = c[mid];
        up(y0, y0[subject] - gap, mid as isize - 1);
        down(y0, bottom(y0, subject) + gap, mid + 1);
        up(y0, height, c.len() as isize - 1);
        down(y0, 0.0, 0);
    };
    for pass in 0..LAYERED_PASSES {
        let alpha = 0.99f64.powi(pass as i32);
        let beta = (1.0 - alpha).max((pass + 1) as f64 / LAYERED_PASSES as f64);
        // Back to front, each place toward the places it sends to.
        for col in cols.iter().take(layers.saturating_sub(1)).rev() {
            for &i in col {
                let (mut y, mut w) = (0.0, 0.0);
                for &k in &outs[i] {
                    let t = pairs[k].0[1];
                    let v = pairs[k].1 * (depth[t] - depth[i]) as f64;
                    y += level_source(i, t, &outs, &ins, &y0) * v;
                    w += v;
                }
                if w > 0.0 {
                    y0[i] += (y / w - y0[i]) * alpha;
                    sort_links(&mut outs, &mut ins, &y0);
                }
            }
            separate(col, &mut y0, beta);
        }
        // Front to back, each place toward the places that send to it.
        for col in cols.iter().skip(1) {
            for &i in col {
                let (mut y, mut w) = (0.0, 0.0);
                for &k in &ins[i] {
                    let s = pairs[k].0[0];
                    let v = pairs[k].1 * (depth[i] - depth[s]) as f64;
                    y += level_target(s, i, &outs, &ins, &y0) * v;
                    w += v;
                }
                if w > 0.0 {
                    y0[i] += (y / w - y0[i]) * alpha;
                    sort_links(&mut outs, &mut ins, &y0);
                }
            }
            separate(col, &mut y0, beta);
        }
    }
    sort_links(&mut outs, &mut ins, &y0);

    // Each link's two ends, in its places' link order, and each link's parts in
    // their splitting values' order across it.
    let mut link_ends = vec![[(0.0, 0.0); 2]; pairs.len()];
    for i in 0..n {
        let mut at = y0[i];
        for &k in &outs[i] {
            link_ends[k][0] = (at, at + pairs[k].1);
            at += pairs[k].1;
        }
        let mut at = y0[i];
        for &k in &ins[i] {
            link_ends[k][1] = (at, at + pairs[k].1);
            at += pairs[k].1;
        }
    }
    let mut owned: Vec<(usize, &LinkPart)> = parts.iter()
        .map(|p| (pairs.iter().position(|(at, _)| *at == p.at).unwrap_or(0), p))
        .collect();
    owned.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.split_ranks.cmp(&y.1.split_ranks)));
    let mut filled = vec![0.0; pairs.len()];
    let mut bands = Vec::with_capacity(owned.len());
    for (k, p) in owned {
        let off = filled[k];
        filled[k] += p.w;
        let [(s0, _), (t0, _)] = link_ends[k];
        bands.push(LayeredBand {
            at: p.at,
            ends: [(s0 + off, s0 + off + p.w), (t0 + off, t0 + off + p.w)],
            values: p.values.clone(),
            split: p.split.clone(),
        });
    }
    let slots = (0..n).map(|i| (y0[i], y0[i] + value[i])).collect();
    let layer = (0..n).map(|i| (value[i] > 0.0).then_some(depth[i])).collect();
    Some(LayeredLayout { places, layer, layers, slots, bands })
}

/// A layered flow's slots: one row per place, read by `zone` (the slot) and
/// `text` (its name), with its layer under [`FLOW_STAGE`], its interval under
/// the measure pair, and its middle under the measure's own name.
pub fn layered_flow_nodes(
    df: &DataFrame, from: &str, to: &str, measure: Option<&str>, measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = layered_layout(df, from, to, &[], measure) else {
        return DataFrame::new();
    };
    let (mut name, mut stage, mut lo, mut hi, mut mid) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, p) in fl.places.iter().enumerate() {
        let Some(k) = fl.layer[i] else { continue };
        let (a, b) = fl.slots[i];
        name.push(p.clone());
        stage.push(layer_label(k));
        lo.push(a);
        hi.push(b);
        mid.push((a + b) / 2.0);
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let out = DataFrame::new()
        .with_levels(NODE_NAME, name, fl.places.clone())
        .with_levels(FLOW_STAGE, stage, (0..fl.layers).map(layer_label).collect())
        .with_float(lo_name, lo)
        .with_float(hi_name, hi);
    match measure_out.is_empty() || measure_out == FLOW_STAGE {
        true => out,
        false => out.with_float(measure_out, mid),
    }
}

/// A layered flow's bands: two rows per band, the end at its source and then
/// the end at its target, sharing one [`FLOW_PATH`] key, each with its layer
/// and its interval, so the stage flow's band writer pairs them as it pairs
/// adjacent stages; a link that skips a layer is one band across the gap.
/// Both columns ride on both rows, with their declared levels, and so do the
/// splitting columns.
pub fn layered_flow_bands(
    df: &DataFrame, from: &str, to: &str, split: &[String], measure: Option<&str>,
    measure_out: &str, down: bool,
) -> DataFrame {
    let Some(fl) = layered_layout(df, from, to, split, measure) else {
        return DataFrame::new();
    };
    let mut path = Vec::new();
    let mut stage = Vec::new();
    let (mut lo, mut hi, mut mid) = (Vec::new(), Vec::new(), Vec::new());
    let mut carried: [Vec<String>; 2] = [Vec::new(), Vec::new()];
    let split_names: Vec<&String> = split.iter().filter(|s| df.str_col(s).is_some()).collect();
    let mut split_carried: Vec<Vec<String>> = vec![Vec::new(); split_names.len()];
    for (k, band) in fl.bands.iter().enumerate() {
        for side in 0..2 {
            path.push(format!("p{k}"));
            stage.push(layer_label(fl.layer[band.at[side]].unwrap_or(0)));
            let (a, b) = band.ends[side];
            lo.push(a);
            hi.push(b);
            mid.push((a + b) / 2.0);
            for (c, col) in carried.iter_mut().enumerate() {
                col.push(band.values[c].clone());
            }
            for (s, col) in split_carried.iter_mut().enumerate() {
                col.push(band.split[s].clone());
            }
        }
    }
    let (lo_name, hi_name) = flow_interval_names(down);
    let mut out = DataFrame::new()
        .with_str(FLOW_PATH, path)
        .with_levels(FLOW_STAGE, stage, (0..fl.layers).map(layer_label).collect())
        .with_float(lo_name, lo)
        .with_float(hi_name, hi);
    if !measure_out.is_empty() && measure_out != FLOW_STAGE {
        out = out.with_float(measure_out, mid);
    }
    for (c, col) in [from, to].into_iter().zip(carried) {
        out = match df.levels(c) {
            Some(lv) => out.with_levels(c.to_string(), col, lv.to_vec()),
            None => out.with_str(c.to_string(), col),
        };
    }
    for (name, col) in split_names.into_iter().zip(split_carried) {
        if name == from || name == to {
            continue;
        }
        out = match df.levels(name) {
            Some(lv) => out.with_levels(name.clone(), col, lv.to_vec()),
            None => out.with_str(name.clone(), col),
        };
    }
    out
}

/// The graph's connected parts, each a list of node indices in first-appearance
/// order, largest part first. Parts of one size are ordered by their
/// alphabetically first node name, so the order is the graph's and not the
/// table's: reordering the rows cannot swap two parts across the panel.
fn connected_parts(nodes: &[String], edges: &[(usize, usize, usize)]) -> Vec<Vec<usize>> {
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let n = nodes.len();
    let mut root: Vec<usize> = (0..n).collect();
    for &(i, j, _) in edges {
        let (ri, rj) = (find(&mut root, i), find(&mut root, j));
        if ri != rj {
            root[ri.max(rj)] = ri.min(rj);
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut part_of: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        let r = find(&mut root, i);
        match part_of[r] {
            Some(p) => parts[p].push(i),
            None => {
                part_of[r] = Some(parts.len());
                parts.push(vec![i]);
            }
        }
    }
    let first_name = |p: &[usize]| p.iter().map(|&i| nodes[i].as_str()).min().unwrap_or("");
    parts.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| first_name(a).cmp(first_name(b))));
    parts
}

/// Stress majorization over one connected part (Gansner, Koren and North, 2004),
/// the method Graphviz's `neato` uses by default. Every pair of nodes has a
/// target distance, the number of steps between them in the graph, and each pass
/// moves every node to where its distances to all the others come closest to
/// those targets, a near pair weighing more than a far one (weight 1/steps²). A
/// pass cannot make the fit worse, so the nodes settle instead of swinging.
///
/// **It replaced Fruchterman-Reingold springs**, which stop at the first balance
/// of pushes and pulls they reach. On the book's 22 trade rows that balance
/// pressed the triangle China, Korea, Vietnam almost flat: Korea sat 6 px from the
/// Vietnam–China stroke, and the narrowest angle between two strokes at one node
/// was 3°, so three strokes read as one. A 31-node tree drew one crossing. Placed
/// by stress, the nearest a node comes to a stroke it is not on is 95 px there,
/// the narrowest angle is 26°, and the tree crosses nothing. A pair that two rows
/// name, one each way, is one step, as it is one relation; the springs pulled it
/// twice as hard, which is what pressed the triangle.
///
/// Each pass computes every new position from the old ones, and sums in node
/// order, so the order of the rows still cannot move a node, and every operation
/// is `+ − × ÷ √`. Two nodes that start on one spot are split along the first
/// axis, the lower index first, where a unit vector between them has no
/// direction. The budget is the one the springs had, `repel`'s for the part's own
/// size. `members` are indices into `pos`; the edges of other parts are skipped.
///
/// **The steps are kept in a table only while it is small.** A table of every
/// pair grows as the square of the nodes: a 10,000-node part held as `f64` would
/// need 800 MB, and the browser engine draws the same networks. So a step is a
/// `u16` (a walk longer than 65,535 steps saturates, where its weight is nil),
/// and a part whose table would pass [`STEPS_TABLE_BYTES`] walks each node's row
/// again on every pass instead, in O(n) memory. The two give the same numbers,
/// bit for bit, which a test holds.
fn majorize_part(pos: &mut [Vec<f64>], members: &[usize], edges: &[(usize, usize, usize)], dims: usize) {
    majorize_part_within(pos, members, edges, dims, STEPS_TABLE_BYTES);
}

/// The most memory the table of steps may take before each pass walks the rows
/// again: 64 MB, a part of about 5,800 nodes.
const STEPS_TABLE_BYTES: usize = 64 << 20;

fn majorize_part_within(
    pos: &mut [Vec<f64>],
    members: &[usize],
    edges: &[(usize, usize, usize)],
    dims: usize,
    table_bytes: usize,
) {
    let n = members.len();
    let mut local = vec![usize::MAX; pos.len()];
    for (li, &gi) in members.iter().enumerate() {
        local[gi] = li;
    }
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(i, j, _) in edges {
        if local[i] != usize::MAX && local[j] != usize::MAX {
            next[local[i]].push(local[j]);
            next[local[j]].push(local[i]);
        }
    }
    // Steps from one node to every other, by a breadth-first walk.
    let mut seen = vec![false; n];
    let mut queue = std::collections::VecDeque::with_capacity(n);
    let mut walk = |from: usize, row: &mut [u16]| {
        seen.iter_mut().for_each(|s| *s = false);
        row.iter_mut().for_each(|r| *r = 0);
        seen[from] = true;
        queue.clear();
        queue.push_back(from);
        while let Some(u) = queue.pop_front() {
            for &v in &next[u] {
                if !seen[v] {
                    seen[v] = true;
                    row[v] = row[u].saturating_add(1);
                    queue.push_back(v);
                }
            }
        }
    };
    let table: Option<Vec<u16>> = (n.saturating_mul(n).saturating_mul(2) <= table_bytes).then(|| {
        let mut t = vec![0u16; n * n];
        for from in 0..n {
            walk(from, &mut t[from * n..(from + 1) * n]);
        }
        t
    });
    let mut row_buf = vec![0u16; if table.is_some() { 0 } else { n }];

    let iters = (40_000_000_usize / (n * n)).clamp(24, 240);
    let mut old: Vec<Vec<f64>> = members.iter().map(|&g| pos[g].clone()).collect();
    for _ in 0..iters {
        let mut new = vec![vec![0.0; dims]; n];
        for i in 0..n {
            let row: &[u16] = match &table {
                Some(t) => &t[i * n..(i + 1) * n],
                None => {
                    walk(i, &mut row_buf);
                    &row_buf
                }
            };
            let mut weight = 0.0;
            for j in 0..n {
                if i == j {
                    continue;
                }
                let target = row[j] as f64;
                let w = 1.0 / (target * target);
                let mut gap = [0.0_f64; 3];
                for c in 0..dims {
                    gap[c] = old[i][c] - old[j][c];
                }
                let dist = gap[..dims].iter().map(|v| v * v).sum::<f64>().sqrt();
                for c in 0..dims {
                    let unit = if dist > 1e-12 {
                        gap[c] / dist
                    } else if c == 0 {
                        if i < j { -1.0 } else { 1.0 }
                    } else {
                        0.0
                    };
                    new[i][c] += w * (old[j][c] + target * unit);
                }
                weight += w;
            }
            for v in new[i].iter_mut() {
                *v /= weight;
            }
        }
        old = new;
    }
    for (li, &g) in members.iter().enumerate() {
        pos[g] = old[li].clone();
    }
}

/// Stretch the positions of `members` to fill the unit range in each
/// dimension; a degenerate spread centers.
fn to_unit_range(pos: &mut [Vec<f64>], members: &[usize], dims: usize) {
    for c in 0..dims {
        let lo = members.iter().map(|&i| pos[i][c]).fold(f64::INFINITY, f64::min);
        let hi = members.iter().map(|&i| pos[i][c]).fold(f64::NEG_INFINITY, f64::max);
        for &i in members {
            pos[i][c] = if hi > lo { (pos[i][c] - lo) / (hi - lo) } else { 0.5 };
        }
    }
}

/// The gap between two packed parts, in edge lengths: wide enough that no edge
/// seems to join them, so two parts never read as one.
const PART_GAP: f64 = 1.0;

/// Pack relaxed parts side by side, **every part drawn at one scale**. Each part
/// is measured in its own mean edge length, so an edge is about as long in a pair
/// as in the largest part, and a small part stays small. The parts are laid in
/// rows, largest first, each row as wide as the square root of the parts' total
/// area, so the whole is about square, as one connected graph is; the caller then
/// fits it to the panel exactly as it fits one graph.
///
/// The first build gave each part a cell of the treemap's packing, sized by its
/// node count, and scaled the part to fill the cell. A pair's one edge then ran
/// across its whole cell, a long stroke beside a star whose edges were short, so
/// the same relation was drawn at different lengths in different parts. Measured
/// in edge lengths, the parts need no cells: each takes the room its own shape
/// takes. A third dimension is centered and scaled by the same unit.
fn pack_parts(pos: &mut [Vec<f64>], parts: &[Vec<usize>], edges: &[(usize, usize, usize)], dims: usize) {
    let mut part_of = vec![usize::MAX; pos.len()];
    for (p, part) in parts.iter().enumerate() {
        for &i in part {
            part_of[i] = p;
        }
    }
    // Each part's unit: the mean length of its own edges.
    let (mut total, mut count) = (vec![0.0; parts.len()], vec![0usize; parts.len()]);
    for &(i, j, _) in edges {
        let p = part_of[i];
        let d2: f64 = (0..dims).map(|c| (pos[i][c] - pos[j][c]) * (pos[i][c] - pos[j][c])).sum();
        total[p] += d2.sqrt();
        count[p] += 1;
    }
    let unit: Vec<f64> = (0..parts.len())
        .map(|p| {
            let u = if count[p] > 0 { total[p] / count[p] as f64 } else { 0.0 };
            if u > 1e-12 { u } else { 1.0 }
        })
        .collect();
    let spans: Vec<Vec<(f64, f64)>> = parts.iter()
        .map(|part| (0..dims).map(|c| {
            let lo = part.iter().map(|&i| pos[i][c]).fold(f64::INFINITY, f64::min);
            let hi = part.iter().map(|&i| pos[i][c]).fold(f64::NEG_INFINITY, f64::max);
            (lo, hi)
        }).collect())
        .collect();
    let size = |p: usize, c: usize| (spans[p][c].1 - spans[p][c].0) / unit[p];

    let area: f64 = (0..parts.len()).map(|p| (size(p, 0) + PART_GAP) * (size(p, 1) + PART_GAP)).sum();
    let widest = (0..parts.len()).map(|p| size(p, 0)).fold(0.0, f64::max);
    let row_width = area.sqrt().max(widest);
    let (mut x, mut y, mut row_height) = (0.0, 0.0, 0.0_f64);
    for (p, part) in parts.iter().enumerate() {
        let (w, h) = (size(p, 0), size(p, 1));
        if x > 0.0 && x + w > row_width {
            x = 0.0;
            y += row_height + PART_GAP;
            row_height = 0.0;
        }
        for &i in part {
            let across = (pos[i][0] - spans[p][0].0) / unit[p];
            // Rows are laid downward from the top; the layout's `y` runs up.
            let down = (spans[p][1].1 - pos[i][1]) / unit[p];
            pos[i][0] = x + across;
            pos[i][1] = -(y + down);
            if dims > 2 {
                let mid = (spans[p][2].0 + spans[p][2].1) / 2.0;
                pos[i][2] = (pos[i][2] - mid) / unit[p];
            }
        }
        x += w + PART_GAP;
        row_height = row_height.max(h);
    }
}

/// The graph layout's shared computation — one deterministic placement,
/// projected per reading mark exactly as `flow`'s is (spec §15, the network
/// entry). Nodes derive from the endpoint union of an edge table; positions
/// come from a hash-seeded start refined by budgeted stress majorization.
///
/// **Every arithmetic step is `+ − × ÷ √` or the [`crate::render::hash01`]
/// hash.** No transcendental is called, because the browser engine is a second
/// compiled artifact and an iterative layout amplifies a last-bit `libm`
/// difference into visible drift between the CLI's picture and the first
/// interactive frame. The budget is `repel`'s
/// (`clamp(40_000_000 / n², 24, 240)` — it can only cost quality, never
/// honesty), and the tie-broken start is seeded from each node's own name, so
/// one table is one picture, every run, on every target.
struct GraphLayout {
    /// Node names, first-appearance order across (from, to).
    nodes: Vec<String>,
    /// Neighbor count per node, parallel to `nodes`. Read by nothing since the
    /// placement moved out of the panels: each panel counts its own (see
    /// [`panel_graph`]), and the two walks are one walk a build folds together.
    #[allow(dead_code)]
    degree: Vec<f64>,
    /// Positions per node, `dims` values each, normalized to the unit range.
    pos: Vec<Vec<f64>>,
    /// Edge endpoint indices per surviving input row, with the row's index in
    /// the input frame so carried columns can be read back.
    #[allow(dead_code)]
    edges: Vec<(usize, usize, usize)>,
}

fn graph_layout(
    df: &DataFrame, from: &str, to: &str, alone: &[String], dims: usize,
) -> Option<GraphLayout> {
    let n_rows = df.len();
    let (a, b) = (df.str_col(from)?, df.str_col(to)?);
    let mut nodes: Vec<String> = Vec::new();
    let index = |name: &str, nodes: &mut Vec<String>| -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        match nodes.iter().position(|x| x == name) {
            Some(i) => Some(i),
            None => {
                nodes.push(name.to_string());
                Some(nodes.len() - 1)
            }
        }
    };
    let mut edges: Vec<(usize, usize, usize)> = Vec::new();
    for r in 0..n_rows {
        // A row that draws no edge adds no node. Both ends are asked before either
        // is indexed: indexing them in one tuple added the named end of a row whose
        // other end was missing, so a row reported "left out" still stood its node
        // alone on the page and moved every other one, and a self-loop did the same
        // under `GOG_STRICT=0`.
        if a[r].is_empty() || b[r].is_empty() || a[r] == b[r] {
            continue;
        }
        let (Some(i), Some(j)) = (index(&a[r], &mut nodes), index(&b[r], &mut nodes)) else {
            continue;
        };
        edges.push((i, j, r));
    }
    // **A node table's names join the graph** (ruled 2026-12-11, the node table).
    // A name no edge states is a node with no edges, which stands as a part of its
    // own; a name the edges already state adds nothing, so a node table naming
    // exactly the edges' nodes places them as the edges alone do.
    let stated: std::collections::HashSet<String> = nodes.iter().cloned().collect();
    let mut added: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for name in alone {
        if !name.is_empty() && !stated.contains(name) && added.insert(name) {
            nodes.push(name.clone());
        }
    }

    // **Row order cannot move a node.** The seed below is each node's name, but
    // the placement sums in node and edge order, and a sum of floats
    // rounds differently in a different order: the book's 22 trade rows,
    // shuffled, sorted or reversed, moved nodes by 0.12 to 0.31 px. So the nodes
    // are put in name order and the edges in the order of their end pairs before
    // anything is summed, and the order of the rows no longer reaches a position.
    // Two rows naming one pair stay in row order, which is harmless: their forces
    // are equal, and equal terms sum alike in either order.
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by(|&x, &y| nodes[x].cmp(&nodes[y]));
    let mut rank = vec![0usize; nodes.len()];
    for (sorted, &first_seen) in order.iter().enumerate() {
        rank[first_seen] = sorted;
    }
    let nodes: Vec<String> = order.iter().map(|&k| nodes[k].clone()).collect();
    for edge in edges.iter_mut() {
        edge.0 = rank[edge.0];
        edge.1 = rank[edge.1];
    }
    edges.sort_by_key(|&(i, j, r)| (i.min(j), i.max(j), i, j, r));

    let n = nodes.len();
    if n < 2 || edges.is_empty() {
        return None;
    }
    let mut degree = vec![0.0; n];
    for &(i, j, _) in &edges {
        degree[i] += 1.0;
        degree[j] += 1.0;
    }

    // The seeded start: each coordinate from the node's own name, `jitter`'s
    // seeded-from-data rule. A name-derived seed rather than an index-derived
    // one, so reordering the table's rows cannot move a node.
    let seed_of = |name: &str| -> u64 {
        let mut s: u64 = 0;
        for byte in name.bytes() {
            s = s.wrapping_mul(31).wrapping_add(byte as u64);
        }
        s
    };
    let mut pos: Vec<Vec<f64>> = nodes.iter()
        .map(|name| {
            let s = seed_of(name);
            (0..dims)
                .map(|d| crate::render::hash01(s.wrapping_add(1_000_003 * d as u64)))
                .collect()
        })
        .collect();

    // **Each connected part is placed on its own, and the parts are packed side
    // by side, largest first.** No number of steps joins two parts, so stress has
    // no target distance between them. Under the springs this replaced, placed
    // together, nothing held two parts near each other: every node pushed every
    // other away and only an edge pulled back, so separate parts drifted to the
    // corners, and the unit-range normalization then shrank each into its own
    // (an 11-node star drew in 78 by 61 px of a 764 by 550 panel). A part is
    // placed exactly as a whole graph is, so a connected graph is one part.
    // A node with no edges, which only a node table adds, is a part of one: it
    // has no distance to fit, and the fit would divide nothing by nothing, so it
    // keeps its seeded place and the packing puts it beside the rest.
    let parts = connected_parts(&nodes, &edges);
    for part in parts.iter().filter(|p| p.len() > 1) {
        majorize_part(&mut pos, part, &edges, dims);
    }
    if parts.len() > 1 {
        pack_parts(&mut pos, &parts, &edges, dims);
    }

    // Normalize each dimension to the unit range; a degenerate spread centers.
    let everyone: Vec<usize> = (0..n).collect();
    to_unit_range(&mut pos, &everyone, dims);

    Some(GraphLayout { nodes, degree, pos, edges })
}

/// A graph's node positions, computed once over every row a layer holds and
/// read back by name — the layout's half of the `layer_cuts` hoist (spec §15,
/// the network entry), which is `bin`'s rule applied to a graph. A bin's edges
/// are the plot's and its tally is the panel's; here a node's **position** is
/// the plot's, while which edges a panel draws, and a node's `degree` there,
/// stay the panel's. So a node stands in one place in every panel and every
/// frame, and a panel draws only the relations its own rows state.
#[derive(Clone)]
pub struct NodePlaces {
    /// Each node's index into `pos`. A map read by lookup only, never iterated,
    /// so the determinism rule is not at stake.
    at: HashMap<String, usize>,
    /// Positions per node, `dims` values each, in the unit range.
    pos: Vec<Vec<f64>>,
}

/// Place every node of the graph `df`'s rows describe, once. `None` where
/// [`graph_layout`] draws nothing: fewer than two nodes, or no edge.
pub fn layout_places(df: &DataFrame, from: &str, to: &str, dims: usize) -> Option<NodePlaces> {
    layout_places_with(df, from, to, &[], dims)
}

/// [`layout_places`] with the names a node table adds: each one no edge states is
/// placed as a node with no edges, a part of its own beside the rest.
pub fn layout_places_with(
    df: &DataFrame, from: &str, to: &str, alone: &[String], dims: usize,
) -> Option<NodePlaces> {
    let g = graph_layout(df, from, to, alone, dims)?;
    let at = g.nodes.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    Some(NodePlaces { at, pos: g.pos })
}

/// One panel's rows read as a graph, without placing it: the nodes its rows
/// name in first-appearance order, each one's degree within the panel, and the
/// surviving rows as endpoint pairs. The same walk [`graph_layout`] starts
/// with, so a row that draws no edge adds no node here either.
struct PanelGraph {
    nodes: Vec<String>,
    degree: Vec<f64>,
    edges: Vec<(usize, usize, usize)>,
}

fn panel_graph(df: &DataFrame, from: &str, to: &str) -> Option<PanelGraph> {
    let (a, b) = (df.str_col(from)?, df.str_col(to)?);
    let mut nodes: Vec<String> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut index = |name: &str, nodes: &mut Vec<String>| -> usize {
        *at.entry(name.to_string()).or_insert_with(|| {
            nodes.push(name.to_string());
            nodes.len() - 1
        })
    };
    let mut edges: Vec<(usize, usize, usize)> = Vec::new();
    for r in 0..df.len() {
        if a[r].is_empty() || b[r].is_empty() || a[r] == b[r] {
            continue;
        }
        let i = index(&a[r], &mut nodes);
        let j = index(&b[r], &mut nodes);
        edges.push((i, j, r));
    }
    if nodes.len() < 2 || edges.is_empty() {
        return None;
    }
    let mut degree = vec![0.0; nodes.len()];
    for &(i, j, _) in &edges {
        degree[i] += 1.0;
        degree[j] += 1.0;
    }
    Some(PanelGraph { nodes, degree, edges })
}

/// Where one panel's nodes stand, parallel to its node list. Every node a
/// panel names is one the layer's rows named, since a panel's rows are a
/// subset of the layer's; a node somehow missing is treated as no graph
/// rather than drawn at an invented place.
fn places_of(places: &NodePlaces, g: &PanelGraph) -> Option<Vec<Vec<f64>>> {
    g.nodes.iter().map(|n| places.at.get(n).map(|&i| places.pos[i].clone())).collect()
}

/// The node projection: one row per node — its `name`, its `degree`, and its
/// position under [`LAYOUT_X`]/[`LAYOUT_Y`] (and [`LAYOUT_Z`] in the cube).
/// Read by `point` and by `text + label(name)` through the ordinary writers,
/// which is the leak test the design set: no writer learns a network reading.
pub fn layout_nodes(df: &DataFrame, from: &str, to: &str, dims: usize) -> DataFrame {
    match layout_places(df, from, to, dims) {
        Some(places) => layout_nodes_at(&places, df, from, to, dims),
        None => DataFrame::new(),
    }
}

/// [`layout_nodes`] for one panel of a layer placed once: the panel's own
/// nodes and degrees, at the positions [`layout_places`] gave the whole layer.
pub fn layout_nodes_at(
    places: &NodePlaces, df: &DataFrame, from: &str, to: &str, dims: usize,
) -> DataFrame {
    let Some(g) = panel_graph(df, from, to) else {
        return DataFrame::new();
    };
    let Some(pos) = places_of(places, &g) else {
        return DataFrame::new();
    };
    let mut out = DataFrame::new()
        .with_str(NODE_NAME, g.nodes.clone())
        .with_float(NODE_DEGREE, g.degree.clone())
        .with_float(LAYOUT_X, pos.iter().map(|p| p[0]).collect())
        .with_float(LAYOUT_Y, pos.iter().map(|p| p[1]).collect());
    if dims > 2 {
        out = out.with_float(LAYOUT_Z, pos.iter().map(|p| p[2]).collect());
    }
    out
}

/// A node table's projection (`point * layout(name)`): the table's own rows, one
/// per node, every column carried, at the positions the plot's edges gave each
/// name, with its `degree` counted over `edges`, the edge table's rows in this
/// panel. A row with no name, or a name the placement does not hold, is left out;
/// the check says so first, so nothing is dropped in silence.
pub fn layout_keys_at(
    places: &NodePlaces, df: &DataFrame, key: &str, edges: Option<(&DataFrame, &str, &str)>,
    dims: usize,
) -> DataFrame {
    let Some(names) = df.str_col(key) else {
        return DataFrame::new();
    };
    let rows: Vec<usize> = (0..df.len())
        .filter(|&r| !names[r].is_empty() && places.at.contains_key(&names[r]))
        .collect();
    let mut degree: HashMap<&str, f64> = HashMap::new();
    let graph = edges.and_then(|(e, from, to)| panel_graph(e, from, to));
    if let Some(g) = &graph {
        for (name, d) in g.nodes.iter().zip(&g.degree) {
            degree.insert(name.as_str(), *d);
        }
    }
    let pos: Vec<&Vec<f64>> = rows.iter().map(|&r| &places.pos[places.at[&names[r]]]).collect();
    let mut out = df.take_rows(&rows)
        .with_float(NODE_DEGREE, rows.iter()
            .map(|&r| degree.get(names[r].as_str()).copied().unwrap_or(0.0)).collect())
        .with_float(LAYOUT_X, pos.iter().map(|p| p[0]).collect())
        .with_float(LAYOUT_Y, pos.iter().map(|p| p[1]).collect());
    if dims > 2 {
        out = out.with_float(LAYOUT_Z, pos.iter().map(|p| p[2]).collect());
    }
    out
}

/// The edge projection: one row per surviving input row, both endpoints as
/// synthesized columns, every input column carried through — an edge is 1:1
/// with its row, so `color(<any edge column>)` needs no rule of its own.
pub fn layout_edges(df: &DataFrame, from: &str, to: &str, dims: usize) -> DataFrame {
    match layout_places(df, from, to, dims) {
        Some(places) => layout_edges_at(&places, df, from, to, dims),
        None => DataFrame::new(),
    }
}

/// [`layout_edges`] for one panel of a layer placed once: the panel's own rows,
/// each drawn between the positions [`layout_places`] gave the whole layer.
pub fn layout_edges_at(
    places: &NodePlaces, df: &DataFrame, from: &str, to: &str, dims: usize,
) -> DataFrame {
    let Some(g) = panel_graph(df, from, to) else {
        return DataFrame::new();
    };
    let Some(pos) = places_of(places, &g) else {
        return DataFrame::new();
    };
    let rows: Vec<usize> = g.edges.iter().map(|&(_, _, r)| r).collect();
    let mut out = DataFrame::new()
        .with_float(LAYOUT_X, g.edges.iter().map(|&(i, _, _)| pos[i][0]).collect())
        .with_float(LAYOUT_Y, g.edges.iter().map(|&(i, _, _)| pos[i][1]).collect())
        .with_float(EDGE_X, g.edges.iter().map(|&(_, j, _)| pos[j][0]).collect())
        .with_float(EDGE_Y, g.edges.iter().map(|&(_, j, _)| pos[j][1]).collect());
    if dims > 2 {
        out = out
            .with_float(LAYOUT_Z, g.edges.iter().map(|&(i, _, _)| pos[i][2]).collect())
            .with_float(EDGE_Z, g.edges.iter().map(|&(_, j, _)| pos[j][2]).collect());
    }
    // Sorted, not iterated: the column map has no order, and while nothing
    // downstream reads columns positionally, the determinism rule is cheaper
    // to keep total than to argue per consumer.
    let mut names: Vec<String> = df.column_names().map(String::from).collect();
    names.sort();
    for name in names {
        if let Some(vals) = df.str_col(&name) {
            let col: Vec<String> = rows.iter().map(|&r| vals[r].clone()).collect();
            out = match df.levels(&name) {
                Some(lv) => out.with_levels(name.clone(), col, lv.to_vec()),
                None => out.with_str(name.clone(), col),
            };
        } else if let Some(vals) = df.float_col(&name) {
            out = out.with_float(name.clone(), rows.iter().map(|&r| vals[r]).collect());
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Cluster — the tree of merges (spec §5, the cluster entry)
//
// One computation, two projections, `flow`'s own shape: `cluster_tree` emits
// the elbow vertices a `path` strokes, `cluster_order` the leaf order a
// `zone`'s axis takes. Both call [`cluster_fit`], so they cannot disagree.
//
// **Everything here is `Vec`-indexed and comparison-total on purpose.** The
// parity bar is byte-identical SVG from four bindings, so no map is iterated,
// no clock or randomness is consulted, and every choice among equals falls
// back to original leaf index — a total order floats cannot tie out of.
// ---------------------------------------------------------------------------

/// One node of the fitted tree: a leaf, or a merge of two earlier nodes.
struct ClusterNode {
    /// Ordered leaf indices under this node, low slot first once oriented.
    members: Vec<usize>,
    /// The height this node joined at; 0 for a leaf.
    height: f64,
    /// The two children, as node indices — empty for a leaf.
    children: Option<(usize, usize)>,
}

/// The fitted tree: input leaves, their pairwise distances joined under
/// average linkage, leaves oriented by the Gruvaeus-Wainer rule.
struct ClusterFitted {
    /// Leaf names, input order (declared levels, else first appearance).
    names: Vec<String>,
    /// Every node — leaves 0..n, then one merge per step, in merge order.
    nodes: Vec<ClusterNode>,
    /// Leaf indices in display order — the root's oriented members.
    order: Vec<usize>,
}

/// Each leaf's profile: its value at every level of `over`, coordinates in
/// `over`'s own category order. With no `over`, one coordinate per leaf.
///
/// A missing or non-finite cell reads as 0 and a duplicated cell as its mean —
/// **reachable only under `GOG_STRICT=0`**, because `check_cluster` refuses
/// both with the pair named; here the drawing was asked for anyway, so the
/// degrade is deterministic rather than refused twice. An `over` that names no
/// column of text, numbers or a column the table lacks, has no levels to index a
/// profile by, so it is no profile: the layer draws no tree, which the refusal
/// already explained.
fn cluster_profiles(
    df: &DataFrame, leaf_field: &str, value: &str, over: Option<&str>,
) -> Option<(Vec<String>, Vec<Vec<f64>>)> {
    let leaves = crate::data::categories_across(&[df], leaf_field);
    if leaves.len() < 2 {
        return None;
    }
    let keys = df.str_col(leaf_field)?;
    let vals = df.float_col(value)?;
    let coord_col = match over {
        Some(o) => Some(df.str_col(o)?),
        None => None,
    };
    let coords: Vec<String> = match over {
        Some(o) => crate::data::categories_across(&[df], o),
        None => vec![String::new()],
    };
    let mut sums = vec![vec![0.0_f64; coords.len()]; leaves.len()];
    let mut counts = vec![vec![0.0_f64; coords.len()]; leaves.len()];
    for r in 0..df.len().min(keys.len()).min(vals.len()) {
        if !vals[r].is_finite() {
            continue;
        }
        let Some(li) = leaves.iter().position(|l| *l == keys[r]) else { continue };
        let ci = match coord_col {
            Some(cs) => match coords.iter().position(|c| *c == cs[r]) {
                Some(ci) => ci,
                None => continue,
            },
            None => 0,
        };
        sums[li][ci] += vals[r];
        counts[li][ci] += 1.0;
    }
    let profiles = sums.iter().zip(&counts)
        .map(|(s, c)| s.iter().zip(c).map(|(v, n)| if *n > 0.0 { v / n } else { 0.0 }).collect())
        .collect();
    Some((leaves, profiles))
}

/// Average-linkage agglomeration with Gruvaeus-Wainer orientation.
///
/// Every step is chosen by `(distance, smaller minimum leaf index, larger)`,
/// a total order, so tied distances cannot reach an unordered choice. Average
/// linkage joins at the mean of all cross-pair distances, which never
/// decreases as clusters grow, so merge heights are monotone and no elbow
/// draws below its children.
fn cluster_fit(
    df: &DataFrame, leaf_field: &str, value: &str, over: Option<&str>,
) -> Option<ClusterFitted> {
    let (names, profiles) = cluster_profiles(df, leaf_field, value, over)?;
    let n = names.len();

    // The input distances, kept whole: linkage reads them pairwise, and the
    // orientation reads them again at the junctions.
    let d0 = |i: usize, j: usize| -> f64 {
        profiles[i].iter().zip(&profiles[j])
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            .sqrt()
    };

    let mut nodes: Vec<ClusterNode> = (0..n)
        .map(|i| ClusterNode { members: vec![i], height: 0.0, children: None })
        .collect();
    let mut active: Vec<usize> = (0..n).collect();

    while active.len() > 1 {
        // The closest pair, by average linkage, index-broken.
        let mut best: Option<(f64, usize, usize, usize, usize)> = None;
        for ai in 0..active.len() {
            for bi in (ai + 1)..active.len() {
                let (a, b) = (active[ai], active[bi]);
                let (ma, mb) = (&nodes[a].members, &nodes[b].members);
                let mut sum = 0.0;
                for &i in ma {
                    for &j in mb {
                        sum += d0(i, j);
                    }
                }
                let dist = sum / (ma.len() * mb.len()) as f64;
                let (lo, hi) = {
                    let (pa, pb) = (ma[0].min(*ma.iter().min().unwrap()),
                                    mb[0].min(*mb.iter().min().unwrap()));
                    (pa.min(pb), pa.max(pb))
                };
                let key = (dist, lo, hi);
                let better = match &best {
                    None => true,
                    Some((bd, bl, bh, ..)) => {
                        key.0 < *bd || (key.0 == *bd && (key.1, key.2) < (*bl, *bh))
                    }
                };
                if better {
                    best = Some((dist, lo, hi, a, b));
                }
            }
        }
        let (dist, _, _, a, b) = best?;

        // Low slot to the cluster holding the smaller original index, then the
        // Gruvaeus-Wainer choice: of the four flips, the one whose junction —
        // last leaf of the left part against first leaf of the right — is
        // closest in the input distances. Ties keep the enumeration order:
        // unflipped first, left flip before right.
        let (left, right) = {
            let min_of = |k: usize| *nodes[k].members.iter().min().unwrap();
            if min_of(a) <= min_of(b) { (a, b) } else { (b, a) }
        };
        let (lm, rm) = (nodes[left].members.clone(), nodes[right].members.clone());
        let rev = |v: &[usize]| v.iter().rev().copied().collect::<Vec<_>>();
        let arrangements = [
            (lm.clone(), rm.clone()),
            (lm.clone(), rev(&rm)),
            (rev(&lm), rm.clone()),
            (rev(&lm), rev(&rm)),
        ];
        let mut members = Vec::new();
        let mut best_junction = f64::INFINITY;
        for (l, r) in arrangements {
            let junction = d0(*l.last().unwrap(), r[0]);
            if junction < best_junction {
                best_junction = junction;
                members = [l, r].concat();
            }
        }

        nodes.push(ClusterNode { members, height: dist, children: Some((left, right)) });
        let new = nodes.len() - 1;
        active.retain(|&k| k != left && k != right);
        active.push(new);
    }

    let order = nodes[active[0]].members.clone();
    Some(ClusterFitted { names, nodes, order })
}

/// The leaf order a `cluster` computed — `zone`'s reading, and the levels the
/// tree frame declares. Display order, low slot first.
/// The distance of the tree's last join, the top of its distance axis; the leaves
/// sit at 0. `None` when the profiles make no tree. Read by `check_cluster`, which
/// refuses `limits` on `distance` that would cut joins.
pub fn cluster_top(
    df: &DataFrame, leaf_field: &str, value: &str, over: Option<&str>,
) -> Option<f64> {
    let fit = cluster_fit(df, leaf_field, value, over)?;
    fit.nodes.iter().map(|n| n.height).filter(|h| h.is_finite()).reduce(f64::max)
}

pub fn cluster_order(
    df: &DataFrame, leaf_field: &str, value: &str, over: Option<&str>,
) -> Option<Vec<String>> {
    let fit = cluster_fit(df, leaf_field, value, over)?;
    Some(fit.order.iter().map(|&i| fit.names[i].clone()).collect())
}

/// The tree projection — `path`'s reading: four vertices per merge, riser,
/// tread, riser, merges in merge order, each merge one run of
/// [`CLUSTER_MERGE`]. The leaf column stays categorical with the display
/// order as declared levels, so the axis keeps its labels and takes the
/// order through the one owner every categorical axis already reads; the
/// vertices publish their own slot-unit coordinate under [`CLUSTER_AT`],
/// because a merge stands between two slots and no category lookup can say
/// "two and a half".
pub fn cluster_tree(
    df: &DataFrame, leaf_field: &str, value: &str, over: Option<&str>,
) -> DataFrame {
    let Some(fit) = cluster_fit(df, leaf_field, value, over) else {
        return DataFrame::new();
    };
    let n = fit.names.len();
    let levels: Vec<String> = fit.order.iter().map(|&i| fit.names[i].clone()).collect();
    let slot_of = |leaf: usize| fit.order.iter().position(|&k| k == leaf).unwrap_or(0) as f64;

    // Each node's elbow foot: a leaf stands on its slot, a merge midway
    // between its children's feet — computed forward, which the merge order
    // guarantees is bottom-up.
    let mut at = vec![0.0_f64; fit.nodes.len()];
    for (k, node) in fit.nodes.iter().enumerate() {
        at[k] = match node.children {
            None => slot_of(node.members[0]),
            Some((l, r)) => (at[l] + at[r]) / 2.0,
        };
    }

    // A vertex is labeled by its subtree's first display-order leaf. Every
    // leaf is a singleton at its own first merge, so all of them appear and
    // the declared levels lose no slot.
    let label_of = |k: usize| fit.names[fit.nodes[k].members[0]].clone();

    let mut leaf_col: Vec<String> = Vec::new();
    let mut at_col: Vec<f64> = Vec::new();
    let mut h_col: Vec<f64> = Vec::new();
    let mut merge_col: Vec<f64> = Vec::new();
    for (m, k) in (n..fit.nodes.len()).enumerate() {
        let node = &fit.nodes[k];
        let Some((l, r)) = node.children else { continue };
        for (who, foot, top) in [
            (l, fit.nodes[l].height, node.height),
            (r, node.height, fit.nodes[r].height),
        ] {
            // Two vertices per side: the child's own top, and this merge's
            // tread — emitted in stroke order, so the left riser climbs and
            // the right one descends.
            let (first, second) = (foot, top);
            leaf_col.push(label_of(who));
            at_col.push(at[who]);
            h_col.push(first);
            merge_col.push(m as f64);
            leaf_col.push(label_of(who));
            at_col.push(at[who]);
            h_col.push(second);
            merge_col.push(m as f64);
        }
    }
    // The tread itself: the two inner vertices already sit at (at[l], h) and
    // (at[r], h) consecutively, so the four rows per merge draw riser, tread,
    // riser in one run.
    DataFrame::new()
        .with_levels(leaf_field, leaf_col, levels)
        .with_float(CLUSTER_AT, at_col)
        .with_float(CLUSTER_DISTANCE, h_col)
        .with_float(CLUSTER_MERGE, merge_col)
}

// ---------------------------------------------------------------------------
// Tests
//
// The estimators (`smooth`, `density`) are pinned by invariants a *correct*
// implementation must satisfy rather than by the exact floats this code happens
// to emit — LOESS of a straight line is that line; a density integrates to one.
// A test that only echoes today's output would pass a wrong rewrite too, which
// is the failure mode `scale.rs` recorded (the bar-width test that held with the
// pipeline reversed). The exact transforms assert exact numbers.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    /// **A tally and a summary key their cells by numbers and dates** (ruled
    /// 2026-12-12), as by categories: one row per non-empty crossing, in first-seen
    /// order, a missing key in no cell, a cell whose values are all missing absent,
    /// `-0.0` and `0.0` one line, and a date keeps its unit so the axis still reads
    /// as a calendar.
    #[test]
    fn a_tally_and_a_summary_key_cells_by_numbers_and_dates() {
        let df = DataFrame::new()
            .with_float("x", vec![0.0, 20.0, -0.0, 20.0, 40.0, f64::NAN])
            .with_time("d", vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], crate::time::TimeUnit::Day)
            .with_float("v", vec![1.0, 2.0, 3.0, 6.0, f64::NAN, 9.0]);
        let m = agg2d(&df, "x", "d", "v", AggFn::Mean);
        assert_eq!(m.float_col("x").unwrap(), &vec![0.0, 20.0, 20.0], "a NaN key and an all-NaN cell drop");
        assert_eq!(m.float_col("d").unwrap(), &vec![0.0, 0.0, 1.0]);
        assert_eq!(m.time_unit("d"), Some(crate::time::TimeUnit::Day), "a date keeps its unit");
        assert_eq!(m.float_col("v").unwrap(), &vec![2.0, 2.0, 6.0], "0.0 and -0.0 share a cell");
        let n = count2d(&df, "x", "d", false);
        assert_eq!(n.float_col(CELL_COUNT).unwrap(), &vec![2.0, 1.0, 1.0, 1.0]);
        assert_eq!(n.float_col("x").unwrap(), &vec![0.0, 20.0, 20.0, 40.0]);
    }

    fn flow_frame() -> DataFrame {
        DataFrame::new()
            .with_levels("a", vec!["p".into(), "p".into(), "q".into(), "q".into(), "p".into()],
                         vec!["p".into(), "q".into()])
            .with_str("b", vec!["u".into(), "v".into(), "u".into(), "v".into(), "u".into()])
            .with_float("n", vec![2.0, 3.0, 4.0, 1.0, 5.0])
    }

    /// An edge list of four places: `a` sends to `b` and `c`, `b` and `c` send
    /// back, and `d` only receives.
    fn shared_frame() -> DataFrame {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        DataFrame::new()
            .with_str("from", s(&["a", "a", "b", "c", "c"]))
            .with_str("to", s(&["b", "c", "a", "a", "d"]))
            .with_float("n", vec![5.0, 3.0, 2.0, 1.0, 4.0])
    }

    /// **A shared flow gives each place one slot, whichever column names it**
    /// (2026-10-03). `a` appears as a sender and as a receiver and is one slot,
    /// as long as everything it sends and receives (5 + 3 + 2 + 1); `d`, which
    /// only receives, is a slot too. The places follow first appearance, reading
    /// each row's two columns in turn, and the axis runs from 0 to twice the
    /// total, since every amount stands at both its ends.
    #[test]
    fn a_shared_flow_gives_each_place_one_slot_as_long_as_it_sends_and_receives() {
        let nodes = shared_flow_nodes(&shared_frame(), "from", "to", Some("n"), "count", false);
        let names = nodes.str_col(NODE_NAME).unwrap();
        assert_eq!(names, &vec!["a".to_string(), "b".into(), "c".into(), "d".into()]);
        let lo = nodes.float_col(CELL_LOWER).unwrap();
        let hi = nodes.float_col(CELL_UPPER).unwrap();
        let lengths: Vec<f64> = lo.iter().zip(hi).map(|(a, b)| b - a).collect();
        assert_eq!(lengths, vec![11.0, 7.0, 8.0, 4.0], "a: 5+3+2+1, b: 5+2, c: 3+1+4, d: 4");
        assert_eq!(lo[0], 0.0);
        assert_eq!(hi[3], 30.0, "the axis is twice the total of 15");
        for k in 1..4 {
            assert_eq!(lo[k], hi[k - 1], "the stacks are contiguous, as a stage flow's are");
        }
    }

    /// **A band's two ends are each as wide as the band, and a slot holds what its
    /// place sends before what it receives** (2026-10-03). At `a`, the bands to `c`
    /// and `b` come first, then the bands back from them. Within each part the
    /// partner reached later going forward attaches first, so `c`'s band comes
    /// before `b`'s, and the band back from `b`, the next place, ends the slot.
    /// Both columns ride on both of a band's rows, so a color or a brush on either
    /// reads the band.
    #[test]
    fn a_shared_flows_band_ends_follow_their_partners_around_the_axis() {
        let bands = shared_flow_bands(&shared_frame(), "from", "to", &[], Some("n"), "count", false);
        let path = bands.str_col(FLOW_PATH).unwrap();
        let end = bands.str_col(FLOW_END).unwrap();
        let from = bands.str_col("from").unwrap();
        let to = bands.str_col("to").unwrap();
        let lo = bands.float_col(CELL_LOWER).unwrap();
        let hi = bands.float_col(CELL_UPPER).unwrap();
        assert_eq!(path.len(), 10, "five bands, two rows each");
        for r in (0..10).step_by(2) {
            assert_eq!(path[r], path[r + 1], "a band's two rows are consecutive");
            assert_eq!((end[r].as_str(), end[r + 1].as_str()), ("from", "to"));
            assert_eq!(hi[r] - lo[r], hi[r + 1] - lo[r + 1], "both ends are as wide as the band");
            assert_eq!((&from[r], &to[r]), (&from[r + 1], &to[r + 1]), "both rows carry both columns");
        }
        // The end of each band at `a`, by its partner and direction.
        let at_a = |f: &str, t: &str, side: &str| -> (f64, f64) {
            let r = (0..10).find(|&r| from[r] == f && to[r] == t && end[r] == side).unwrap();
            (lo[r], hi[r])
        };
        let to_c = at_a("a", "c", "from");
        let from_c = at_a("c", "a", "to");
        let to_b = at_a("a", "b", "from");
        let from_b = at_a("b", "a", "to");
        assert!(to_c.1 <= to_b.0 && to_b.1 <= from_c.0 && from_c.1 <= from_b.0,
            "what a sends, c before b, then what it receives, c before b: \
             {to_c:?} {to_b:?} {from_c:?} {from_b:?}");
        assert_eq!(from_b.1, 11.0, "the band back from b, the next place, ends a's slot");
    }

    /// **Each slot says where its second part begins** (2026-10-03). `a` sends
    /// 5 + 3 and then receives, so its second part begins 8 into the axis; `b`'s
    /// slot starts at 11 and sends 2; `c`'s starts at 18 and sends 1 + 4. `d` only
    /// receives, so its second part is the whole slot, and a place that only sent
    /// would have none.
    #[test]
    fn a_shared_flows_slot_turns_from_what_it_sends_to_what_it_receives() {
        let nodes = shared_flow_nodes(&shared_frame(), "from", "to", Some("n"), "count", false);
        let lo = nodes.float_col(CELL_LOWER).unwrap();
        let arrive = nodes.float_col(FLOW_ARRIVE).expect("each slot carries where its second part begins");
        assert_eq!(arrive, &vec![8.0, 13.0, 23.0, 26.0]);
        assert_eq!(arrive[3], lo[3], "a place that only receives is all second part");
    }

    /// A household's month, in links: two incomes into one, and where it went,
    /// with branches that stop at different depths.
    fn link_frame() -> DataFrame {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        DataFrame::new()
            .with_str("source", s(&["Salary", "Side", "Income", "Income", "Housing", "Housing"]))
            .with_str("target", s(&["Income", "Income", "Taxes", "Housing", "Rent", "Repairs"]))
            .with_float("amount", vec![30.0, 10.0, 15.0, 25.0, 20.0, 5.0])
    }

    /// **A layered flow stands each place in the first layer after every place
    /// that sends to it** (2026-10-03). The incomes start, `Income` follows them,
    /// `Taxes` stops one layer later while `Housing` goes on to `Rent` and
    /// `Repairs`. Each slot is as long as the larger of what enters and what
    /// leaves the place, and the places of one layer stand a gap apart.
    #[test]
    fn a_layered_flow_stands_each_place_after_the_places_that_send_to_it() {
        let nodes = layered_flow_nodes(&link_frame(), "source", "target", Some("amount"), "count", false);
        let name = nodes.str_col(NODE_NAME).unwrap();
        let stage = nodes.str_col(FLOW_STAGE).unwrap();
        let lo = nodes.float_col(CELL_LOWER).unwrap();
        let hi = nodes.float_col(CELL_UPPER).unwrap();
        let at = |p: &str| name.iter().position(|n| n == p).unwrap();
        for (p, layer, length) in [("Salary", "1", 30.0), ("Side", "1", 10.0), ("Income", "2", 40.0),
                                   ("Taxes", "3", 15.0), ("Housing", "3", 25.0), ("Rent", "4", 20.0),
                                   ("Repairs", "4", 5.0)] {
            let i = at(p);
            assert_eq!(stage[i], layer, "{p}'s layer");
            assert!((hi[i] - lo[i] - length).abs() < 1e-9, "{p} is {length} long");
        }
        let (t, h) = (at("Taxes"), at("Housing"));
        let gap = if lo[t] < lo[h] { lo[h] - hi[t] } else { lo[t] - hi[h] };
        assert!(gap > 1.0, "two places of one layer stand apart: {gap}");
    }

    /// **A band is as wide at both ends, and may skip a layer.** A link from
    /// `Salary` straight to `Rent` crosses two layers in one band. Every band's
    /// two ends lie inside their places' slots, and the ends at one place do not
    /// overlap.
    #[test]
    fn a_layered_flows_band_is_as_wide_at_both_ends_and_may_skip_a_layer() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut df = link_frame();
        df = DataFrame::new()
            .with_str("source", { let mut v = df.str_col("source").unwrap().clone(); v.extend(s(&["Salary"])); v })
            .with_str("target", { let mut v = df.str_col("target").unwrap().clone(); v.extend(s(&["Rent"])); v })
            .with_float("amount", { let mut v = df.float_col("amount").unwrap().clone(); v.push(2.0); v });
        let bands = layered_flow_bands(&df, "source", "target", &[], Some("amount"), "count", false);
        let nodes = layered_flow_nodes(&df, "source", "target", Some("amount"), "count", false);
        let (path, stage) = (bands.str_col(FLOW_PATH).unwrap(), bands.str_col(FLOW_STAGE).unwrap());
        let (from, to) = (bands.str_col("source").unwrap(), bands.str_col("target").unwrap());
        let (lo, hi) = (bands.float_col(CELL_LOWER).unwrap(), bands.float_col(CELL_UPPER).unwrap());
        assert_eq!(path.len(), 14, "seven links, two rows each");
        let names = nodes.str_col(NODE_NAME).unwrap();
        let slot = |p: &str| {
            let i = names.iter().position(|n| n == p).unwrap();
            (nodes.float_col(CELL_LOWER).unwrap()[i], nodes.float_col(CELL_UPPER).unwrap()[i])
        };
        let mut ends_at: std::collections::HashMap<String, Vec<(f64, f64)>> = Default::default();
        for r in (0..path.len()).step_by(2) {
            assert_eq!(path[r], path[r + 1]);
            assert!((hi[r] - lo[r] - (hi[r + 1] - lo[r + 1])).abs() < 1e-9, "both ends as wide");
            for (row, place) in [(r, &from[r]), (r + 1, &to[r])] {
                let (a, b) = slot(place);
                assert!(lo[row] >= a - 1e-9 && hi[row] <= b + 1e-9, "{place}'s end lies in its slot");
                ends_at.entry(format!("{place}{}", row - r)).or_default().push((lo[row], hi[row]));
            }
            if from[r] == "Salary" && to[r] == "Rent" {
                assert_eq!((stage[r].as_str(), stage[r + 1].as_str()), ("1", "4"), "one band across two layers");
            }
        }
        for (place, mut ends) in ends_at {
            ends.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            for w in ends.windows(2) {
                assert!(w[0].1 <= w[1].0 + 1e-9, "the ends at {place} do not overlap: {ends:?}", ends = w);
            }
        }
    }

    /// **Links that form a cycle have no layers, and the cycle is named.** The layout
    /// gives nothing for them and `flow_cycle` gives the places along the cycle,
    /// so the refusal can say which links to change. A place linked to itself is
    /// a cycle of one, and links that weigh nothing are no links.
    #[test]
    fn a_layered_flows_cycle_is_found_and_named() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let ring = DataFrame::new()
            .with_str("a", s(&["A", "B", "C", "D"]))
            .with_str("b", s(&["B", "C", "A", "A"]))
            .with_float("n", vec![1.0, 2.0, 3.0, 4.0]);
        assert_eq!(flow_cycle(&ring, "a", "b", Some("n")), Some(s(&["A", "B", "C", "A"])));
        assert!(layered_flow_nodes(&ring, "a", "b", Some("n"), "count", false).is_empty());
        let selfish = DataFrame::new().with_str("a", s(&["A"])).with_str("b", s(&["A"]));
        assert_eq!(flow_cycle(&selfish, "a", "b", None), Some(s(&["A", "A"])));
        let weightless = ring.clone().with_float("n", vec![1.0, 2.0, 0.0, 4.0]);
        assert_eq!(flow_cycle(&weightless, "a", "b", Some("n")), None, "a link weighing nothing");
        assert_eq!(flow_cycle(&link_frame(), "source", "target", Some("amount")), None);
    }

    /// **A layer is sorted by its places' partners, and the order is kept while
    /// the places move** (chosen from the prototype's renders). In
    /// the prototype's energy table, five sources feed `Electricity`, `Gas` also
    /// feeds two sectors, and `Oil` feeds `Transport`. d3's layout, which starts
    /// from the table's order and re-sorts each layer as it moves the places,
    /// pushed `Wind` and `Solar` past `Oil`, so their bands crossed it (this
    /// test fails under that rule, seen 2026-10-03); sorted by partners first
    /// and kept in that order, no place that feeds only `Electricity` stands
    /// beyond `Oil`.
    #[test]
    fn a_layered_flow_keeps_a_places_feeders_together() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_str("a", s(&["Coal", "Gas", "Nuclear", "Wind", "Solar", "Gas", "Gas", "Oil", "Oil",
                               "Electricity", "Electricity", "Electricity", "Electricity", "Homes", "Homes",
                               "Industry", "Industry", "Offices", "Offices", "Transport", "Transport"]))
            .with_str("b", s(&["Electricity", "Electricity", "Electricity", "Electricity", "Electricity",
                               "Homes", "Industry", "Transport", "Industry", "Homes", "Industry", "Offices",
                               "Losses", "Used", "Losses", "Used", "Losses", "Used", "Losses", "Used", "Losses"]))
            .with_float("n", vec![90.0, 120.0, 80.0, 40.0, 20.0, 50.0, 60.0, 270.0, 30.0, 60.0, 50.0, 60.0,
                                  180.0, 70.0, 40.0, 100.0, 40.0, 40.0, 20.0, 60.0, 210.0]);
        let nodes = layered_flow_nodes(&df, "a", "b", Some("n"), "count", false);
        let name = nodes.str_col(NODE_NAME).unwrap();
        let lo = nodes.float_col(CELL_LOWER).unwrap();
        let at = |p: &str| lo[name.iter().position(|n| n == p).unwrap()];
        let oil = at("Oil");
        let side: Vec<bool> = ["Coal", "Nuclear", "Wind", "Solar"].iter().map(|p| at(p) < oil).collect();
        assert!(side.iter().all(|x| *x == side[0]), "Electricity's feeders on one side of Oil: {side:?}");
    }

    /// **A column that is not a stage splits each path, and its parts stay
    /// together** (2026-10-03). A band's `color` of categories that `flow(...)`
    /// does not list divides each path by its values, as it divides a line. The
    /// parts of one path lie side by side at every stage, in the column's order,
    /// each as thick as its own rows, and the column rides along for the writer.
    #[test]
    fn a_flow_split_by_a_column_keeps_each_paths_parts_together() {
        let df = flow_frame().with_str("c", vec!["x".into(), "y".into(), "x".into(), "y".into(), "y".into()]);
        let stages = vec!["a".to_string(), "b".to_string()];
        let out = flow_bands(&df, &stages, &["c".to_string()], Some("n"), "count", false);
        let key = out.str_col(FLOW_PATH).unwrap();
        let c = out.str_col("c").expect("the splitting column is carried");
        let a = out.str_col("a").unwrap();
        let b = out.str_col("b").unwrap();
        let lo = out.float_col(CELL_LOWER).unwrap();
        let hi = out.float_col(CELL_UPPER).unwrap();
        assert_eq!(key.len(), 10, "five parts, one row per stage each");
        let mut widths: Vec<f64> = (0..key.len()).step_by(2).map(|r| hi[r] - lo[r]).collect();
        widths.sort_by(|x, y| x.partial_cmp(y).unwrap());
        assert_eq!(widths, vec![1.0, 2.0, 3.0, 4.0, 5.0], "each part is as thick as its rows");
        // The path p -> u holds 2 under x and 5 under y: at both stages its x part
        // ends exactly where its y part begins.
        let part = |cv: &str, st: usize| (0..key.len())
            .find(|&r| a[r] == "p" && b[r] == "u" && c[r] == cv && r % 2 == st).unwrap();
        for st in 0..2 {
            assert_eq!(hi[part("x", st)], lo[part("y", st)], "the parts of p -> u touch at stage {st}");
        }
        // The slots do not change: the splitting column never reaches them.
        let (with, without) = (flow_nodes(&df, &stages, Some("n"), "count", false),
                               flow_nodes(&flow_frame(), &stages, Some("n"), "count", false));
        for col in [CELL_LOWER, CELL_UPPER] {
            assert_eq!(with.float_col(col), without.float_col(col), "{col}");
        }
        assert_eq!(with.str_col(NODE_NAME), without.str_col(NODE_NAME));
    }

    /// **A flow conserves its total at every stage.** Each stage's node intervals
    /// tile `0 .. total` exactly — contiguous stacks, no invented padding — which
    /// is what keeps the measure axis honest, and the alluvial identity (a middle
    /// node's inflow equals its outflow) holds by construction.
    #[test]
    fn a_flow_conserves_its_total_at_every_stage() {
        let stages = vec!["a".to_string(), "b".to_string()];
        let nodes = flow_frame();
        let out = flow_nodes(&nodes, &stages, Some("n"), "count", false);
        let stage = out.str_col(FLOW_STAGE).unwrap();
        let lo = out.float_col(CELL_LOWER).unwrap();
        let hi = out.float_col(CELL_UPPER).unwrap();
        for s in ["a", "b"] {
            let mut spans: Vec<(f64, f64)> = (0..stage.len())
                .filter(|&r| stage[r] == s)
                .map(|r| (lo[r], hi[r]))
                .collect();
            spans.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            assert_eq!(spans.first().unwrap().0, 0.0, "stage `{s}` starts at zero");
            assert_eq!(spans.last().unwrap().1, 15.0, "stage `{s}` ends at the total");
            for w in spans.windows(2) {
                assert_eq!(w[0].1, w[1].0, "stage `{s}` stacks contiguously");
            }
        }
    }

    /// **Rows sharing a path are one band.** The two `p → u` rows (weights 2 and
    /// 5) aggregate to one path of 7, which quietly marginalizes any column the
    /// atom did not name. The projection is one row per (path, stage) — every
    /// stage present in [`FLOW_STAGE`], so a bands-only plot fits a complete
    /// axis — and a path's rows all carry its one thickness, which is the
    /// property that parts this ink from the funnel connector's.
    #[test]
    fn a_flow_aggregates_paths_and_keeps_thickness_at_both_ends() {
        let stages = vec!["a".to_string(), "b".to_string()];
        let out = flow_bands(&flow_frame(), &stages, &[], Some("n"), "count", false);
        let key = out.str_col(FLOW_PATH).unwrap();
        let stage = out.str_col(FLOW_STAGE).unwrap();
        let lo = out.float_col(CELL_LOWER).unwrap();
        let hi = out.float_col(CELL_UPPER).unwrap();
        assert_eq!(key.len(), 8, "four distinct paths, one row per stage each");
        assert!(stage.iter().any(|s| s == "a") && stage.iter().any(|s| s == "b"),
            "every stage appears in the band frame's own rows");
        let mut widths: Vec<f64> = (0..key.len()).step_by(2).map(|r| hi[r] - lo[r]).collect();
        widths.sort_by(|x, y| x.partial_cmp(y).unwrap());
        assert_eq!(widths, vec![1.0, 3.0, 4.0, 7.0]);
        for r in (0..key.len()).step_by(2) {
            assert_eq!(key[r], key[r + 1], "a path's rows are consecutive");
            assert_eq!(hi[r] - lo[r], hi[r + 1] - lo[r + 1],
                "band {r} is as thick at both ends");
        }
    }

    /// **A value the declared levels leave out keeps its slot, after the listed
    /// ones**: `categories_across`'s rule, which every axis and legend follows.
    /// The layout once ranked a stage by its levels alone, so a row whose value
    /// was not listed found no slot and was skipped, and the diagram lost those
    /// rows with nothing said. R never showed it, because `factor()` turns an
    /// unlisted value into a missing one first; JavaScript's `ordered()` keeps the value.
    #[test]
    fn a_flow_keeps_a_value_its_levels_leave_out() {
        let df = DataFrame::new()
            .with_levels("a", vec!["p".into(), "p".into(), "q".into(), "q".into(), "p".into()],
                         vec!["p".into()])
            .with_str("b", vec!["u".into(), "v".into(), "u".into(), "v".into(), "u".into()])
            .with_float("n", vec![2.0, 3.0, 4.0, 1.0, 5.0]);
        let stages = vec!["a".to_string(), "b".to_string()];
        let nodes = flow_nodes(&df, &stages, Some("n"), "count", false);
        let name = nodes.str_col(NODE_NAME).unwrap();
        let stage = nodes.str_col(FLOW_STAGE).unwrap();
        let hi = nodes.float_col(CELL_UPPER).unwrap();
        let at_a: Vec<&str> = name.iter().zip(stage)
            .filter(|(_, s)| *s == "a").map(|(n, _)| n.as_str()).collect();
        assert_eq!(at_a, vec!["p", "q"], "the unlisted `q` keeps a slot, after the listed `p`");
        let top = stage.iter().zip(hi).filter(|(s, _)| *s == "a")
            .map(|(_, h)| *h).fold(0.0, f64::max);
        assert_eq!(top, 15.0, "every row's weight reaches the stage");
    }

    /// **The stage column carries the atom's order as its levels**, so the axis
    /// draws the stages in reading order; a band's carried columns keep their
    /// declared levels; and two runs over one table emit identical frames —
    /// the determinism two layers reading one computation stand on.
    #[test]
    fn a_flow_is_ordered_by_the_atom_and_deterministic() {
        let stages = vec!["a".to_string(), "b".to_string()];
        let nodes = flow_nodes(&flow_frame(), &stages, Some("n"), "count", false);
        assert_eq!(nodes.levels(FLOW_STAGE).unwrap(), &["a".to_string(), "b".to_string()]);
        let bands = flow_bands(&flow_frame(), &stages, &[], Some("n"), "count", false);
        assert_eq!(bands.levels("a").unwrap(), &["p".to_string(), "q".to_string()],
            "a carried stage keeps its declared levels");
        let again = flow_bands(&flow_frame(), &stages, &[], Some("n"), "count", false);
        for col in [CELL_LOWER, CELL_UPPER] {
            assert_eq!(bands.float_col(col), again.float_col(col),
                "one table, one layout, every run (`{col}`)");
        }
        assert_eq!(bands.str_col("a"), again.str_col("a"));
        assert_eq!(bands.str_col(FLOW_PATH), again.str_col(FLOW_PATH));
    }

    /// **Bands sharing a slot keep the order of the nearest stage where they
    /// part.** The two paths meet in `x` at the last stage; at `b` the q-path
    /// sits in `u`, below the p-path in `v`. Ordered by the nearest stage, the
    /// q-path stays below at `x`, so the pair does not cross between `b` and
    /// `c`. The tie used to be broken by the whole path from the first stage,
    /// where `p` comes before `q`, which put the p-path first at `x` and crossed
    /// the two for no reason the diagram shows.
    #[test]
    fn a_flow_orders_a_shared_slot_by_the_nearest_stage() {
        let df = DataFrame::new()
            .with_levels("a", vec!["p".into(), "q".into()], vec!["p".into(), "q".into()])
            .with_levels("b", vec!["v".into(), "u".into()], vec!["u".into(), "v".into()])
            .with_levels("c", vec!["x".into(), "x".into()], vec!["x".into()])
            .with_float("n", vec![1.0, 1.0]);
        let stages = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let bands = flow_bands(&df, &stages, &[], Some("n"), "count", false);
        let stage = bands.str_col(FLOW_STAGE).unwrap();
        let a = bands.str_col("a").unwrap();
        let lo = bands.float_col(CELL_LOWER).unwrap();
        let at = |s: &str, from: &str| (0..stage.len())
            .find(|&r| stage[r] == s && a[r] == from)
            .map(|r| lo[r])
            .unwrap();
        assert!(at("b", "q") < at("b", "p"), "at `b` the band in `u` is below the band in `v`");
        assert!(at("c", "q") < at("c", "p"), "at `c` the nearest stage keeps that order, so they do not cross");
    }

    /// **A row missing a stage value is not a path** and is left out here; the
    /// count a reader is owed for that comes from `check_flow`, which is the
    /// legality layer's half of the same rule (§12: never a silent drop).
    #[test]
    fn a_flow_drops_incomplete_rows_and_tallies_when_unweighted() {
        let stages = vec!["a".to_string(), "b".to_string()];
        let df = DataFrame::new()
            .with_str("a", vec!["p".into(), "p".into(), "".into()])
            .with_str("b", vec!["u".into(), "u".into(), "u".into()]);
        let out = flow_bands(&df, &stages, &[], None, "count", false);
        let hi = out.float_col(CELL_UPPER).unwrap();
        assert_eq!(hi.len(), 2, "one path survives, one row per stage");
        assert_eq!(hi[0], 2.0, "the tally weighs each surviving row 1");
    }

    fn edge_frame() -> DataFrame {
        DataFrame::new()
            .with_str("a", vec!["p".into(), "p".into(), "q".into(), "r".into()])
            .with_str("b", vec!["q".into(), "r".into(), "r".into(), "s".into()])
    }

    /// **One table is one placement, every run, in either dimension.** The
    /// layout is seeded from node names and budgeted, so two computations agree
    /// to the bit — the guarantee three layers reading one table stand on — and
    /// every position lands in the unit range the space states.
    #[test]
    fn a_layout_is_deterministic_and_lands_in_the_unit_range() {
        for dims in [2usize, 3] {
            let one = layout_nodes(&edge_frame(), "a", "b", dims);
            let two = layout_nodes(&edge_frame(), "a", "b", dims);
            for col in [LAYOUT_X, LAYOUT_Y] {
                assert_eq!(one.float_col(col), two.float_col(col),
                    "one table, one placement ({dims}-D, `{col}`)");
                for v in one.float_col(col).unwrap() {
                    assert!((0.0..=1.0).contains(v), "{col} in the unit range");
                }
            }
            assert_eq!(one.float_col(LAYOUT_Z).is_some(), dims == 3,
                "the third coordinate exists exactly in the cube");
        }
    }

    /// **Row order cannot move a node.** The seed is each node's name, but the
    /// placement sums in node and edge order, so the same rows in another
    /// order used to move nodes by a fraction of a pixel (0.12 to 0.31 px on the
    /// book's 22 trade rows). Every node lands on the same bits in any row order.
    #[test]
    fn row_order_cannot_move_a_node() {
        let pairs = [
            ("USA", "CAN"), ("USA", "MEX"), ("CAN", "MEX"), ("CHN", "USA"), ("CHN", "JPN"),
            ("JPN", "KOR"), ("KOR", "CHN"), ("DEU", "FRA"), ("FRA", "ITA"), ("ITA", "DEU"),
            ("DEU", "CHN"), ("GBR", "DEU"), ("GBR", "USA"), ("BRA", "USA"), ("BRA", "CHN"),
            ("IND", "USA"), ("IND", "CHN"), ("AUS", "CHN"), ("AUS", "JPN"), ("MEX", "CHN"),
        ];
        let frame = |order: &[usize]| {
            DataFrame::new()
                .with_str("a", order.iter().map(|&k| pairs[k].0.to_string()).collect())
                .with_str("b", order.iter().map(|&k| pairs[k].1.to_string()).collect())
        };
        let forward: Vec<usize> = (0..pairs.len()).collect();
        let reversed: Vec<usize> = forward.iter().rev().copied().collect();
        let shuffled: Vec<usize> = (0..pairs.len()).map(|k| (k * 7 + 3) % pairs.len()).collect();
        for dims in [2usize, 3] {
            let place = |order: &[usize]| {
                let p = layout_places(&frame(order), "a", "b", dims).expect("a graph");
                let mut named: Vec<(String, Vec<f64>)> =
                    p.at.iter().map(|(n, &i)| (n.clone(), p.pos[i].clone())).collect();
                named.sort_by(|x, y| x.0.cmp(&y.0));
                named
            };
            let base = place(&forward);
            for other in [&reversed, &shuffled] {
                assert_eq!(place(other), base, "the same rows in another order moved a node ({dims}-D)");
            }
        }
    }

    /// A graph's positions on a 760 by 600 panel, and its relations once each.
    fn placed(pairs: &[(String, String)]) -> (HashMap<String, (f64, f64)>, Vec<(String, String)>) {
        let df = DataFrame::new()
            .with_str("a", pairs.iter().map(|p| p.0.clone()).collect())
            .with_str("b", pairs.iter().map(|p| p.1.clone()).collect());
        let p = layout_places(&df, "a", "b", 2).expect("a graph");
        let at = p.at.iter().map(|(n, &i)| (n.clone(), (p.pos[i][0] * 760.0, p.pos[i][1] * 600.0))).collect();
        let mut once: Vec<(String, String)> = Vec::new();
        for (a, b) in pairs {
            let k = if a < b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) };
            if !once.contains(&k) {
                once.push(k);
            }
        }
        (at, once)
    }

    /// **No node sits on a stroke it is not on.** The springs this layout
    /// replaced pressed the trade table's triangle China, Korea, Vietnam almost
    /// flat: Korea 6 px from the Vietnam–China stroke, so three strokes read as
    /// one. Stress majorization keeps it 95 px away; 40 px is the floor here.
    #[test]
    fn layout_keeps_nodes_off_strokes_they_are_not_on() {
        let rows = [
            ("China", "United States"), ("Mexico", "United States"), ("Canada", "United States"),
            ("United States", "Mexico"), ("United States", "Canada"), ("China", "Japan"),
            ("China", "Korea"), ("Korea", "China"), ("China", "Germany"), ("Germany", "China"),
            ("Germany", "France"), ("Germany", "United States"), ("Germany", "Poland"),
            ("Netherlands", "Germany"), ("Germany", "Netherlands"), ("China", "Vietnam"),
            ("Korea", "Vietnam"), ("Japan", "United States"), ("Australia", "China"),
            ("Brazil", "China"), ("India", "United States"), ("France", "Spain"),
        ];
        let pairs: Vec<(String, String)> = rows.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let (at, once) = placed(&pairs);
        let mut nearest = f64::INFINITY;
        for (name, &(px, py)) in &at {
            for (a, b) in &once {
                if name == a || name == b {
                    continue;
                }
                let ((ax, ay), (bx, by)) = (at[a], at[b]);
                let (dx, dy) = (bx - ax, by - ay);
                let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
                nearest = nearest.min((qx * qx + qy * qy).sqrt());
            }
        }
        assert!(nearest > 40.0, "a node sits {nearest:.1} px from a stroke it is not on");
    }

    /// **A part too large for the table of steps lands on the same bits.** Above
    /// the table's limit each pass walks every node's row again rather than keep
    /// n² steps in memory; the two routes must not differ by a bit, or a network
    /// would move when it grew past the limit.
    #[test]
    fn layout_without_the_table_of_steps_places_the_same() {
        let edges: Vec<(usize, usize, usize)> = (0..30)
            .map(|k| (k % 17, (k * 7 + 3) % 17, k))
            .filter(|&(i, j, _)| i != j)
            .chain((0..16).map(|k| (k, k + 1, 100 + k)))
            .collect();
        let members: Vec<usize> = (0..17).collect();
        for dims in [2usize, 3] {
            let start: Vec<Vec<f64>> = (0..17u64)
                .map(|k| (0..dims as u64).map(|c| crate::render::hash01(k * 1_000_003 + c)).collect())
                .collect();
            let (mut kept, mut walked) = (start.clone(), start);
            majorize_part_within(&mut kept, &members, &edges, dims, usize::MAX);
            majorize_part_within(&mut walked, &members, &edges, dims, 0);
            assert_eq!(kept, walked, "the two routes placed a node differently ({dims}-D)");
        }
    }

    /// **A tree crosses nothing.** The springs drew a 31-node binary tree with
    /// one stroke across another; stress majorization draws it with none.
    #[test]
    fn layout_draws_a_tree_without_a_crossing() {
        let pairs: Vec<(String, String)> = (0..15)
            .flat_map(|k| [(format!("n{k}"), format!("n{}", 2 * k + 1)), (format!("n{k}"), format!("n{}", 2 * k + 2))])
            .collect();
        let (at, once) = placed(&pairs);
        let turn = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
        let mut crossings = 0;
        for i in 0..once.len() {
            for j in (i + 1)..once.len() {
                let ((a, b), (c, d)) = (&once[i], &once[j]);
                if a == c || a == d || b == c || b == d {
                    continue;
                }
                let (pa, pb, pc, pd) = (at[a], at[b], at[c], at[d]);
                if turn(pc, pd, pa) * turn(pc, pd, pb) < 0.0 && turn(pa, pb, pc) * turn(pa, pb, pd) < 0.0 {
                    crossings += 1;
                }
            }
        }
        assert_eq!(crossings, 0, "the tree is drawn with {crossings} crossing(s)");
    }

    /// **Nodes derive from the endpoint union**, in first-appearance order, with
    /// the degree the edges imply — the two columns `point` and `text` read.
    #[test]
    fn a_layout_derives_its_nodes_and_their_degrees()  {
        let nodes = layout_nodes(&edge_frame(), "a", "b", 2);
        assert_eq!(nodes.str_col(NODE_NAME).unwrap(),
            &["p".to_string(), "q".into(), "r".into(), "s".into()]);
        assert_eq!(nodes.float_col(NODE_DEGREE).unwrap(), &[2.0, 2.0, 3.0, 1.0]);
    }

    /// **A row that draws no edge adds no node.** A row with a missing end is left
    /// out and said so; its named end stood alone before, and a self-loop's node did
    /// too. Both leave the graph exactly as if the row were not in the table.
    #[test]
    fn a_row_left_out_adds_no_node() {
        let without = layout_nodes(&edge_frame(), "a", "b", 2);
        for (from, to) in [("t", ""), ("", "t"), ("t", "t")] {
            let with = DataFrame::vconcat(&[
                edge_frame(),
                DataFrame::new().with_str("a", vec![from.into()]).with_str("b", vec![to.into()]),
            ]);
            let nodes = layout_nodes(&with, "a", "b", 2);
            assert_eq!(nodes.str_col(NODE_NAME), without.str_col(NODE_NAME),
                "the row {from:?} -> {to:?} added a node");
            assert_eq!(nodes.float_col(LAYOUT_X), without.float_col(LAYOUT_X),
                "the row {from:?} -> {to:?} moved the graph");
        }
    }

    /// **Separate parts are packed side by side, not pushed to the corners.**
    /// Relaxed together, nothing held a star near a ring, so each drifted to a
    /// corner and the star drew in about a tenth of the panel's width. Relaxed
    /// alone and packed, the parts' boxes do not overlap, the larger part takes
    /// the larger box, and reversing the rows swaps no part: parts of one size
    /// are ordered by name, not by where the table first names them.
    #[test]
    fn separate_parts_are_packed_side_by_side() {
        let mut from: Vec<String> = vec!["hub".to_string(); 10];
        let mut to: Vec<String> = (1..=10).map(|i| format!("s{i:02}")).collect();
        for i in 1..=6 {
            from.push(format!("r{i}"));
            to.push(format!("r{}", i % 6 + 1));
        }
        for (a, b) in [("p1", "p2"), ("p3", "p4")] {
            from.push(a.into());
            to.push(b.into());
        }
        let place = |f: Vec<String>, t: Vec<String>| {
            layout_nodes(&DataFrame::new().with_str("a", f).with_str("b", t), "a", "b", 2)
        };
        let nodes = place(from.clone(), to.clone());
        let names = nodes.str_col(NODE_NAME).unwrap();
        let (xs, ys) = (nodes.float_col(LAYOUT_X).unwrap(), nodes.float_col(LAYOUT_Y).unwrap());
        let part_of = |n: &str| match n.chars().next() {
            Some('h') | Some('s') => 0,
            Some('r') => 1,
            _ => if n == "p1" || n == "p2" { 2 } else { 3 },
        };
        let mut boxes = [[f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY]; 4];
        for (i, n) in names.iter().enumerate() {
            let b = &mut boxes[part_of(n)];
            b[0] = b[0].min(xs[i]);
            b[1] = b[1].max(xs[i]);
            b[2] = b[2].min(ys[i]);
            b[3] = b[3].max(ys[i]);
        }
        for p in 0..4 {
            for q in (p + 1)..4 {
                let apart = boxes[p][1] < boxes[q][0] || boxes[q][1] < boxes[p][0]
                    || boxes[p][3] < boxes[q][2] || boxes[q][3] < boxes[p][2];
                assert!(apart, "parts {p} and {q} overlap: {:?} {:?}", boxes[p], boxes[q]);
            }
        }
        assert!(boxes[0][1] - boxes[0][0] > 0.2 && boxes[0][3] - boxes[0][2] > 0.2,
            "the star is still crowded into a corner: {:?}", boxes[0]);
        let again = place(from.iter().rev().cloned().collect(), to.iter().rev().cloned().collect());
        let again_names = again.str_col(NODE_NAME).unwrap();
        let (ax, ay) = (again.float_col(LAYOUT_X).unwrap(), again.float_col(LAYOUT_Y).unwrap());
        for (i, n) in names.iter().enumerate() {
            let j = again_names.iter().position(|m| m == n).unwrap();
            assert!((xs[i] - ax[j]).abs() < 1e-3 && (ys[i] - ay[j]).abs() < 1e-3,
                "reversing the rows moved `{n}` from ({}, {}) to ({}, {})", xs[i], ys[i], ax[j], ay[j]);
        }
    }

    /// **Every part is drawn at one scale**, so an edge is about as long in a pair
    /// as in the largest part. Sizing each part's cell by its node count and
    /// filling the cell drew each pair's one edge as a long stroke across its cell,
    /// several times the length of the big ring's edges. Stretched to the panel, x
    /// and y may scale apart, so the lengths agree to within a ratio.
    #[test]
    fn a_small_part_is_drawn_at_the_scale_of_the_large_one() {
        let mut from: Vec<String> = (0..24).map(|i| format!("r{i:02}")).collect();
        let mut to: Vec<String> = (0..24).map(|i| format!("r{:02}", (i + 1) % 24)).collect();
        for k in 0..4 {
            from.push(format!("a{k}"));
            to.push(format!("b{k}"));
        }
        let nodes = layout_nodes(&DataFrame::new().with_str("a", from).with_str("b", to), "a", "b", 2);
        let names = nodes.str_col(NODE_NAME).unwrap();
        let (xs, ys) = (nodes.float_col(LAYOUT_X).unwrap(), nodes.float_col(LAYOUT_Y).unwrap());
        let edge = |a: &str, b: &str| {
            let at = |n: &str| names.iter().position(|m| m == n).unwrap();
            let (i, j) = (at(a), at(b));
            ((xs[i] - xs[j]).powi(2) + (ys[i] - ys[j]).powi(2)).sqrt()
        };
        let ring = (0..24).map(|i| edge(&format!("r{i:02}"), &format!("r{:02}", (i + 1) % 24))).sum::<f64>() / 24.0;
        for k in 0..4 {
            let ratio = edge(&format!("a{k}"), &format!("b{k}")) / ring;
            assert!((0.5..2.0).contains(&ratio),
                "pair {k}'s edge is drawn {ratio:.2} times the ring's edges");
        }
    }

    /// **An edge row is 1:1 with its input row**, both endpoints synthesized and
    /// every input column carried — which is what lets `color`/`opacity` map any
    /// edge column with no rule of their own. The two projections agree on every
    /// shared node position, asserted across frames rather than assumed.
    #[test]
    fn a_layout_edge_row_carries_its_columns_and_agrees_with_the_nodes() {
        let df = edge_frame().with_float("w", vec![1.0, 2.0, 3.0, 4.0]);
        let nodes = layout_nodes(&df, "a", "b", 2);
        let edges = layout_edges(&df, "a", "b", 2);
        assert_eq!(edges.float_col("w").unwrap(), &[1.0, 2.0, 3.0, 4.0]);
        let names = nodes.str_col(NODE_NAME).unwrap();
        let nx = nodes.float_col(LAYOUT_X).unwrap();
        let from = edges.str_col("a").unwrap();
        let ex = edges.float_col(LAYOUT_X).unwrap();
        for r in 0..from.len() {
            let i = names.iter().position(|n| n == &from[r]).unwrap();
            assert_eq!(ex[r], nx[i], "edge {r} starts where its node stands");
        }
    }

    /// **One placement per layer, read by every panel.** Two panels of one table
    /// put a node they share at one position, the position the whole table gave
    /// it; each draws only the nodes its own rows name, and counts its own
    /// degree — `bin`'s split of the plot's cut and the panel's tally, applied
    /// to a graph.
    #[test]
    fn panels_of_one_layer_share_its_placement() {
        let whole = edge_frame()
            .with_str("era", vec!["x".into(), "x".into(), "y".into(), "y".into()]);
        let places = layout_places(&whole, "a", "b", 2).unwrap();
        let all = layout_nodes(&whole, "a", "b", 2);
        let one = layout_nodes_at(&places, &whole.filter_str_eq("era", "x"), "a", "b", 2);
        let two = layout_nodes_at(&places, &whole.filter_str_eq("era", "y"), "a", "b", 2);
        let at = |df: &DataFrame, name: &str| -> (f64, f64, f64) {
            let i = df.str_col(NODE_NAME).unwrap().iter().position(|n| n == name).unwrap();
            (df.float_col(LAYOUT_X).unwrap()[i], df.float_col(LAYOUT_Y).unwrap()[i],
             df.float_col(NODE_DEGREE).unwrap()[i])
        };
        assert_eq!(one.str_col(NODE_NAME).unwrap(), &["p".to_string(), "q".into(), "r".into()]);
        assert_eq!(two.str_col(NODE_NAME).unwrap(), &["q".to_string(), "r".into(), "s".into()]);
        for name in ["q", "r"] {
            let (w, a, b) = (at(&all, name), at(&one, name), at(&two, name));
            assert_eq!((a.0, a.1), (w.0, w.1), "`{name}` moved in the first panel");
            assert_eq!((b.0, b.1), (w.0, w.1), "`{name}` moved in the second panel");
        }
        assert_eq!(one.float_col(NODE_DEGREE).unwrap(), &[2.0, 1.0, 1.0]);
        assert_eq!(two.float_col(NODE_DEGREE).unwrap(), &[1.0, 2.0, 1.0]);
    }

    /// **A node table's names join the placement without moving it** (ruled
    /// 2026-12-11, the node table). Names the edges already state add nothing, so
    /// every node lands on the same bits as from the edges alone; a name no edge
    /// states is a node of its own, placed at a finite spot inside the unit range,
    /// and its degree is 0.
    #[test]
    fn a_node_table_places_its_rows_by_the_edges() {
        for dims in [2usize, 3] {
            let alone = layout_places(&edge_frame(), "a", "b", dims).unwrap();
            let named: Vec<String> = ["s", "r", "q", "p"].iter().map(|n| n.to_string()).collect();
            let same = layout_places_with(&edge_frame(), "a", "b", &named, dims).unwrap();
            for n in ["p", "q", "r", "s"] {
                assert_eq!(alone.pos[alone.at[n]], same.pos[same.at[n]], "`{n}` moved in {dims}-D");
            }
            let more = layout_places_with(&edge_frame(), "a", "b", &["t".to_string()], dims).unwrap();
            let t = &more.pos[more.at["t"]];
            assert!(t.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                "a node with no edges is placed in the unit range: {t:?}");
        }
        let nodes = DataFrame::new()
            .with_str("who", vec!["q".into(), "t".into(), "p".into()])
            .with_float("size", vec![1.0, 2.0, 3.0]);
        let places = layout_places_with(
            &edge_frame(), "a", "b", nodes.str_col("who").unwrap(), 2).unwrap();
        let out = layout_keys_at(&places, &nodes, "who", Some((&edge_frame(), "a", "b")), 2);
        assert_eq!(out.str_col("who").unwrap(), nodes.str_col("who").unwrap(),
            "the node table's own rows, in its own order");
        assert_eq!(out.float_col("size").unwrap(), &[1.0, 2.0, 3.0], "its columns are carried");
        assert_eq!(out.float_col(NODE_DEGREE).unwrap(), &[2.0, 0.0, 2.0], "degree from the edges");
        assert!(out.float_col(LAYOUT_X).unwrap().iter().all(|v| v.is_finite()));
        assert!(out.str_col(NODE_NAME).is_none(), "a node table writes no `name`");
    }

    /// **The aggregation family is one list, named in two places, and they must agree.**
    ///
    /// [`is_reduction`] gates the refusal in `legality::check_chain_jobs`;
    /// [`reduces_column`] picks the `AggFn` that actually runs. A statistic added to
    /// the second and forgotten in the first would walk straight back into the silent
    /// drop this pair was written to close on 2026-07-30, and nothing else would fail.
    /// Every variant is named on purpose rather than two by hand — the same discipline
    /// as `border_spans_*`, and for the same reason: a list that does not name the
    /// whole family can be widened without the assertion moving.
    #[test]
    fn the_reduction_family_is_one_list() {
        let every = [
            Transform::Bin, Transform::Smooth, Transform::Count, Transform::Density,
            Transform::Sum, Transform::Mean, Transform::Median, Transform::Max,
            Transform::Min, Transform::Proportion, Transform::Range,
            Transform::Confidence, Transform::Box, Transform::Bounds, Transform::Dodge,
            Transform::Stack, Transform::Jitter, Transform::Partition,
        ];
        for t in &every {
            assert_eq!(
                is_reduction(t),
                has_reduction(std::slice::from_ref(t)),
                "{t:?}: `is_reduction` and `reduces_column` disagree, so the refusal and \
                 the arithmetic are reading different lists"
            );
        }
        // And the family is the five it is supposed to be, so widening it is a
        // deliberate edit here rather than a side effect somewhere else.
        let family: Vec<_> = every.iter().filter(|t| is_reduction(t)).collect();
        assert_eq!(family.len(), 5, "the aggregation family is sum/mean/median/max/min: {family:?}");
    }

    // -----------------------------------------------------------------------
    // Cluster — the statistic, pinned by hand (spec §5, the cluster entry)
    // -----------------------------------------------------------------------

    /// Four leaves whose whole geometry is checkable on paper. Profiles over
    /// two coordinates: a=(0,0), b=(0,1), c=(4,0), d=(10,10), so the pair
    /// distances are ab=1, ac=4, bc=√17, and d is far from everything.
    fn cluster_paper_table() -> DataFrame {
        let mut leaf = Vec::new();
        let mut coord = Vec::new();
        let mut val = Vec::new();
        for (name, p, q) in [("a", 0.0, 0.0), ("b", 0.0, 1.0),
                             ("c", 4.0, 0.0), ("d", 10.0, 10.0)] {
            leaf.push(name.to_string()); coord.push("p".to_string()); val.push(p);
            leaf.push(name.to_string()); coord.push("q".to_string()); val.push(q);
        }
        DataFrame::new()
            .with_str("leaf", leaf)
            .with_str("g", coord)
            .with_float("v", val)
    }

    /// The hand-computed answer: UPGMA joins ab at 1, then c at (4+√17)/2,
    /// then d at (√200+√181+√136)/3 — monotone throughout. And the
    /// Gruvaeus-Wainer orientation flips {a,b} at the second join, because a
    /// is nearer c than b is, so the display order is b a c d — the flip is
    /// the point of the test, since the unflipped order passes a lazier rule.
    #[test]
    fn a_cluster_joins_at_average_distance_and_orients_by_the_junction() {
        let df = cluster_paper_table();
        let order = cluster_order(&df, "leaf", "v", Some("g")).unwrap();
        assert_eq!(order, vec!["b", "a", "c", "d"],
            "the second join flips its left child to put a beside c");

        let tree = cluster_tree(&df, "leaf", "v", Some("g"));
        let h = tree.float_col(CLUSTER_DISTANCE).unwrap();
        assert_eq!(h.len(), 12, "three merges, four vertices each");
        // The tread of each merge is its two middle vertices; treads in merge
        // order carry the three join heights.
        let treads: Vec<f64> = (0..3).map(|m| h[m * 4 + 1]).collect();
        assert!((treads[0] - 1.0).abs() < 1e-9, "ab join at 1: {treads:?}");
        assert!((treads[1] - (4.0 + 17.0_f64.sqrt()) / 2.0).abs() < 1e-9,
            "c joins at the average: {treads:?}");
        let root = (200.0_f64.sqrt() + 181.0_f64.sqrt() + 136.0_f64.sqrt()) / 3.0;
        assert!((treads[2] - root).abs() < 1e-9, "d joins last: {treads:?}");
        assert!(treads.windows(2).all(|w| w[0] <= w[1]),
            "average linkage joins are monotone: {treads:?}");

        // The leaf column carries the display order as declared levels — the
        // one channel every categorical axis already reads.
        assert_eq!(tree.levels("leaf").unwrap().to_vec(),
            vec!["b".to_string(), "a".into(), "c".into(), "d".into()]);

        // Same input, same picture — twice, because everything downstream
        // stands on it.
        assert_eq!(cluster_order(&df, "leaf", "v", Some("g")).unwrap(), order);
    }

    /// An `over` that names no column of text has no levels to index a profile
    /// by. `check_cluster` refuses it; drawn anyway under `GOG_STRICT=0`, it is no
    /// tree and no order, where it was an index past an empty row, which killed
    /// the engine on the book's own refusal (`cluster(life, over = year)`).
    #[test]
    fn a_cluster_over_no_text_column_is_no_tree_rather_than_a_crash() {
        let df = cluster_paper_table()
            .with_float("year", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0]);
        for over in ["year", "absent"] {
            assert_eq!(cluster_order(&df, "leaf", "v", Some(over)), None, "over = {over}");
            assert_eq!(cluster_tree(&df, "leaf", "v", Some(over)).len(), 0, "over = {over}");
        }
    }

    /// Tied distances fall back to original leaf index, so the first join is
    /// the earliest pair and the result is a total order — floats cannot tie
    /// their way to an unordered choice.
    #[test]
    fn a_clusters_ties_break_by_leaf_index() {
        let df = DataFrame::new()
            .with_str("leaf", vec!["w".into(), "x".into(), "y".into(), "z".into()])
            .with_float("v", vec![0.0, 1.0, 10.0, 11.0]);
        // d(w,x) = d(y,z) = 1: the tie is broken toward w's pair.
        let order = cluster_order(&df, "leaf", "v", None).unwrap();
        assert_eq!(order, vec!["w", "x", "y", "z"]);
        let tree = cluster_tree(&df, "leaf", "v", None);
        let m = tree.float_col(CLUSTER_MERGE).unwrap();
        assert_eq!(m.len(), 12);
        assert!(m.windows(2).all(|w| w[0] <= w[1]), "merges emit in merge order");
    }

    /// Every transform the kernel has, named here on purpose. `every_transform_has_a_job`
    /// and the table below both walk it, so a twentieth variant fails to compile
    /// against this array before it can reach either rule.
    const EVERY_TRANSFORM: [Transform; 22] = [
        Transform::Bin, Transform::Smooth, Transform::Count, Transform::Density,
        Transform::Sum, Transform::Mean, Transform::Median, Transform::Max,
        Transform::Min, Transform::Proportion, Transform::Range, Transform::Confidence,
        Transform::SmoothBand, Transform::Box, Transform::Bounds, Transform::Dodge,
        Transform::Stack, Transform::Jitter, Transform::Partition, Transform::Cluster,
        Transform::Straight, Transform::StraightBand,
    ];

    /// **A transform with no job composes silently with everything, so there is no
    /// such thing.**
    ///
    /// The totality rule, in the family of `legality::every_mark_channel_pair_has_a_rule`.
    /// Six transforms — `range`, `confidence`, `bounds`, `dodge`, `stack`, `jitter` —
    /// sat outside every composition check for the project's life, not because anyone
    /// decided they should but because the checks named the families they knew and
    /// nobody widened them. A jobless transform is that state, and this is what makes
    /// it impossible to reach by accident.
    #[test]
    fn every_transform_has_a_job() {
        for t in &EVERY_TRANSFORM {
            for ctx in [
                JobContext::default(),
                JobContext { measures_by_color: true, stack_shares: true, cut: true },
            ] {
                let j = jobs(t, ctx);
                assert!(
                    j.extent || j.measure || j.scale || j.position,
                    "{t:?} fills no job, so nothing can tell what it collides with"
                );
                assert!(
                    !j.reads_a_column || j.measure,
                    "{t:?} claims to read a column without measuring one"
                );
                assert!(
                    !j.yields_measure || j.measure,
                    "{t:?} yields a measure job it does not fill"
                );
            }
        }
        // `bin` is the only transform that yields, and the rule is one sentence only
        // because that stays true. A second yielder would need the rule rewritten,
        // not the list widened.
        let yielders: Vec<_> = EVERY_TRANSFORM.iter()
            .filter(|t| jobs(t, JobContext::default()).yields_measure).collect();
        assert_eq!(yielders, vec![&Transform::Bin], "only `bin`'s measurement is a by-product");
    }

    /// **The job table reproduces every composition the engine already judges.**
    ///
    /// The test that says this is one rule rather than a fourth hand-written list.
    /// Each row below is a verdict the engine reached before jobs existed, by one of
    /// three separate enumerated checks; `job_conflict` has to reach the same one from
    /// the table alone. The rows marked *new* are the defects the enumeration missed —
    /// each one a chain that draws today while ignoring something the caller wrote.
    #[test]
    fn the_job_table_reaches_the_verdicts_the_engine_already_reached() {
        let flat = JobContext::default();
        let zone = JobContext { measures_by_color: true, ..JobContext::default() };
        let share = JobContext { stack_shares: true, ..JobContext::default() };
        use Transform::*;
        let cases: &[(&[Transform], JobContext, bool, &str)] = &[
            // Already refused, and the rule has to keep refusing them.
            (&[Bin, Count],        flat, false, "a cut and a tally each invent a measurement"),
            (&[Density, Smooth],   flat, false, "two estimates each claim the curve"),
            (&[Bin, Smooth],       flat, false, "a curve is not sampled at somebody else's cells"),
            (&[Count, Mean],       flat, false, "a tally cannot hand its cells to a reduction"),
            (&[Density, Mean],     flat, false, "same, one estimator over"),
            (&[Mean, Sum],         flat, false, "two reductions of the named column"),
            (&[Bounds, Bin],       zone, false, "a zone's sides said twice"),
            (&[Bounds, Mean],      zone, false, "a bounded zone has no cells to reduce within"),
            // The defects. Every one of these draws today, ignoring one of the two.
            (&[Smooth, Mean],      flat, false, "new: `smooth` already averages as it goes"),
            (&[Range, Confidence], flat, false, "new: two pairs, and the last one written wins"),
            (&[Sum, Range],        flat, false, "new: a reduction and a pair of the same column"),
            (&[Bounds, Mean],      flat, false, "new: mis-scoped until now, silent off a zone"),
            (&[Dodge, Stack],      flat, false, "new: side by side and piled at once"),
            (&[Proportion, Stack], share, false, "new: two divisions that cancel"),
            (&[Partition, Bin],    zone, false, "new: a hierarchy and a cut"),
            (&[Cluster, Mean],     flat, false, "a tree and a reduction each claim the measurement"),
            (&[Cluster, Bin],      flat, false, "a tree and a cut each claim the cells"),
            // Legal, and the rule must not take them away — every one is in the book.
            (&[Bin, Mean],         flat, true, "the cut yields its tally to the reduction"),
            // Ruled 2026-12-02: over bins `density` rescales the tally, the histogram
            // drawn as a density, in either order, and a second rescaling collides.
            (&[Bin, Density],      flat, true, "the bins' counts, as rows per unit"),
            (&[Density, Bin],      flat, true, "the same, written the other way round"),
            (&[Bin, Density, Proportion], flat, false, "two rescalings of one tally"),
            (&[Bin, Density, Cumulative], flat, false, "a density and a running total"),
            (&[Bin, Density, Stack], share, false, "a density and a pile's shares"),
            (&[Bin, Range],        flat, true, "and to a pair just the same"),
            // Reversed 2026-10-13: off a zone `bounds` is the measurement, but it reduces
            // nothing within a bin, so the cut keeps its tally and the two collide.
            (&[Bin, Bounds],       flat, false, "`bounds` reads two columns and reduces neither"),
            (&[Bin, Proportion],   flat, true, "the histogram read as shares"),
            (&[Sum, Proportion],   flat, true, "each slot's sum as a share of the total"),
            (&[Count, Proportion], flat, true, "redundant, but the plot is right — a warning, not a refusal"),
            (&[Sum, Dodge],        flat, true, "measure then arrange"),
            (&[Sum, Stack],        flat, true, "and the other arrangement"),
            (&[Bin, Stack],        flat, true, "the dot plot"),
            (&[Mean, Dodge],       flat, true, "the grouped bar chart"),
            (&[Partition, Proportion], zone, true, "a treemap read as shares"),
            (&[Bin, Mean, Dodge],  flat, true, "three jobs, three transforms"),
            (&[Bin, Mean, Proportion, Dodge], flat, true, "all four, which is the ceiling"),
        ];
        for (ts, ctx, legal, why) in cases {
            let got = job_conflict(ts, *ctx);
            assert_eq!(
                got.is_none(), *legal,
                "{ts:?}: expected {}, got {got:?} — {why}",
                if *legal { "legal" } else { "a conflict" }
            );
        }
    }

    /// **One filler per job caps a chain at four, and that is where the ceiling comes
    /// from.**
    ///
    /// Not a number anyone chose. Four jobs means a fifth transform has to repeat one,
    /// and repeating one is the contradiction above — so the limit derives instead of
    /// being remembered, which is what keeps it out of the reference card.
    #[test]
    fn a_legal_chain_is_at_most_four_transforms_long() {
        use Transform::*;
        assert!(job_conflict(&[Bin, Mean, Proportion, Dodge], JobContext::default()).is_none());
        for fifth in &EVERY_TRANSFORM {
            let mut chain = vec![Bin, Mean, Proportion, Dodge];
            chain.push(fifth.clone());
            assert!(
                job_conflict(&chain, JobContext::default()).is_some(),
                "a fifth transform ({fifth:?}) has to repeat a job, so no legal chain is five long"
            );
        }
    }

    // A unit test holds every row it is testing, so "derive the cut from the rows
    // you were given" is exactly what it means — the `None` case of [`BinCut`].
    // These three shadow the real entry points with that answer filled in, so the
    // tests below say what they are testing rather than restating a parameter that
    // only a faceted renderer has an opinion about. The shared-cut path is covered
    // deliberately instead, in `a_shared_cut_*` below and in `render::svg`'s tests.
    #[allow(clippy::too_many_arguments)]
    fn apply(
        df: &DataFrame, transforms: &[Transform], key_field: &str, out_field: &str,
        bin_spec: Option<&BinSpec>, density_spec: Option<&DensitySpec>,
        conf_spec: Option<&ConfidenceSpec>, box_spec: Option<&BoxSpec>,
        bounds_spec: Option<&BoundsSpec>, stack_spec: Option<&StackSpec>,
        group_field: Option<&str>,
    ) -> DataFrame {
        super::apply(df, transforms, key_field, out_field, bin_spec, None,
                     density_spec, None, conf_spec, None, None, box_spec, bounds_spec,
                     stack_spec, None, None, group_field.as_slice())
    }
    fn bin2d(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&BinSpec>) -> DataFrame {
        super::bin2d(df, x_field, y_field, spec, BinCut::default())
    }
    fn bin2d_agg(
        df: &DataFrame, x_field: &str, y_field: &str, val_field: &str,
        agg: AggFn, spec: Option<&BinSpec>,
    ) -> DataFrame {
        super::bin2d_agg(df, x_field, y_field, val_field, agg, spec, BinCut::default())
    }
    // The field's two shadows answer the same way for the smoothing: a unit test's
    // rows are one group, so its own bandwidth is the shared one. The shared path is
    // covered in `a_density_layer_*` below and in `render::svg`'s tests.
    fn density2d_contour(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DensitySpec>) -> DataFrame {
        super::density2d_contour(df, x_field, y_field, spec, Smoothing::default(), Surface::Plane)
    }
    fn density2d_cells(df: &DataFrame, x_field: &str, y_field: &str, spec: Option<&DensitySpec>) -> DataFrame {
        super::density2d_cells(df, x_field, y_field, spec, Smoothing::default(), Surface::Plane)
    }

    fn num(name: &str, vals: &[f64]) -> DataFrame {
        DataFrame::new().with_float(name, vals.to_vec())
    }
    fn xy(xs: &[f64], ys: &[f64]) -> DataFrame {
        DataFrame::new().with_float("x", xs.to_vec()).with_float("y", ys.to_vec())
    }
    fn cat_y(cats: &[&str], ys: &[f64]) -> DataFrame {
        DataFrame::new()
            .with_str("g", cats.iter().map(|s| s.to_string()).collect())
            .with_float("y", ys.to_vec())
    }
    fn col<'a>(df: &'a DataFrame, name: &str) -> &'a Vec<f64> {
        df.float_col(name).expect("numeric column")
    }

    // -- the keyless statistics: one value, no position axis ----------------
    //
    // A `bar` whose split *is* its segmentation has no `x` (spec §15), so the
    // statistic answers "one value for these rows" rather than "one value per x".
    // These pin what the pie and the share-of-total column are made of.

    fn split(gs: &[&str]) -> DataFrame {
        DataFrame::new().with_str("g", gs.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn a_keyless_count_is_one_tally_per_group() {
        let df = split(&["a", "a", "a", "b", "b", "c"]);
        let out = apply(&df, &[Transform::Count], "", "n", None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&out, "n"), &vec![3.0, 2.0, 1.0]);
        assert_eq!(out.str_col("g").unwrap(), &vec!["a".to_string(), "b".into(), "c".into()]);
    }

    #[test]
    fn a_keyless_stack_piles_the_whole_split_into_one_slot() {
        // Every element is at the same position because there is no position, so
        // the groups lay end to end and the last one carries the total. This is
        // what makes the pie close: the full turn is the sum.
        let df = split(&["a", "a", "a", "b", "b", "c"]);
        let out = apply(&df, &[Transform::Count, Transform::Stack], "", "n",
                        None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&out, "n"), &vec![3.0, 5.0, 6.0], "cumulative tops");
        assert_eq!(col(&out, "stack_base"), &vec![0.0, 3.0, 5.0], "each sits on the one below");
    }

    /// The trap this cost an hour to find: with no `y()` the synthesized output
    /// column is *also* named `""`, so a position lookup of the empty key finds the
    /// counts and reads them as positions. Every group then looks like it is at a
    /// different place and nothing stacks — a pie drawn as overlapping wedges. The
    /// emptiness of the key must be asked before any column is consulted.
    #[test]
    fn a_keyless_stack_is_not_fooled_by_an_unnamed_output_column() {
        let df = split(&["a", "a", "a", "b", "b", "c"]);
        let out = apply(&df, &[Transform::Count, Transform::Stack], "", "",
                        None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&out, ""), &vec![3.0, 5.0, 6.0]);
        assert_eq!(col(&out, "stack_base"), &vec![0.0, 3.0, 5.0]);
    }

    /// `pile` is `stack` spent on glyphs: the tally becomes one row per observation,
    /// each a rung above the one below (spec §5, the dot plot). The count is the
    /// *number of rows*, so the top rung equals the tally the un-piled frame carried.
    #[test]
    fn a_pile_turns_a_tally_back_into_one_row_per_observation() {
        let df = DataFrame::new()
            .with_float("x", vec![1.0, 2.0, 3.0])
            .with_float("n", vec![3.0, 0.0, 2.0]);
        let out = pile(&df, "n");

        assert_eq!(out.len(), 5, "three plus none plus two");
        assert_eq!(col(&out, "n"), &vec![1.0, 2.0, 3.0, 1.0, 2.0], "each pile counts up from its foot");
        // The x column comes along, so a dot knows which bin it is standing in —
        // and the empty bin drops out entirely rather than drawing a dot at zero.
        assert_eq!(col(&out, "x"), &vec![1.0, 1.0, 1.0, 3.0, 3.0]);
    }

    /// The pile reads the same `stack_base` every other mark reads, so a split piles
    /// group *b* on top of group *a* — a stacked bar drawn in dots.
    #[test]
    fn a_split_pile_starts_where_the_group_below_it_stopped() {
        let df = split(&["a", "a", "b", "b", "b"]);
        let counted = apply(&df, &[Transform::Count, Transform::Stack], "", "n",
                            None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&counted, "n"), &vec![2.0, 5.0], "cumulative tops, as ever");

        let out = pile(&counted, "n");
        assert_eq!(col(&out, "n"), &vec![1.0, 2.0, 3.0, 4.0, 5.0],
            "five observations, five rungs, no gap and no overlap at the join");
        assert_eq!(out.str_col("g").unwrap(),
            &vec!["a".to_string(), "a".into(), "b".into(), "b".into(), "b".into()],
            "each dot keeps its group, so the colors pile in order");
    }

    /// The pile's floor is what made this a data-space rewrite rather than a
    /// renderer trick: the rungs reach *below* the tally the axis was fitted to, so
    /// on a frame whose smallest tally is 3 a render-stage pile drew dots at 1 and 2
    /// outside the panel and clipped them in silence.
    #[test]
    fn a_pile_reaches_below_the_tally_that_summarized_it() {
        let df = DataFrame::new().with_float("x", vec![1.0, 2.0]).with_float("n", vec![5.0, 3.0]);
        let lowest = col(&pile(&df, "n"), "n").iter().cloned().fold(f64::INFINITY, f64::min);
        assert_eq!(lowest, 1.0, "the bottom dot of every pile sits at one, not at the tally");
    }

    /// `order()` ranks by the layer's statistic over each category's unsplit rows:
    /// its reduction, a tally's row count, and for rows drawn as they are, their
    /// sum. A transform with no one statistic answers nothing, so the caller can
    /// fall back to the drawn rows.
    #[test]
    fn a_category_is_ranked_by_its_whole_statistic() {
        let df = DataFrame::new()
            .with_str("g", ["a", "a", "b", "b", "c"].into_iter().map(String::from).collect())
            .with_float("v", vec![1.0, 9.0, 4.0, 4.0, 7.0]);
        let ranks = |ts: &[Transform]| category_ranks(&df, "g", "v", ts, None);
        let owned = |pairs: &[(&str, f64)]| -> Option<Vec<(String, f64)>> {
            Some(pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect())
        };
        assert_eq!(ranks(&[Transform::Sum]), owned(&[("a", 10.0), ("b", 8.0), ("c", 7.0)]));
        assert_eq!(ranks(&[Transform::Mean]), owned(&[("a", 5.0), ("b", 4.0), ("c", 7.0)]));
        assert_eq!(ranks(&[Transform::Max, Transform::Stack]),
                   owned(&[("a", 9.0), ("b", 4.0), ("c", 7.0)]));
        assert_eq!(ranks(&[Transform::Count]), owned(&[("a", 2.0), ("b", 2.0), ("c", 1.0)]));
        assert_eq!(ranks(&[]), owned(&[("a", 10.0), ("b", 8.0), ("c", 7.0)]),
                   "rows drawn as they are rank by their sum, what a stack of them draws");
        assert_eq!(ranks(&[Transform::Bin]), None);
    }

    #[test]
    fn a_keyless_sum_totals_each_group() {
        let df = split(&["a", "a", "b"]).with_float("v", vec![2.0, 3.0, 10.0]);
        let out = apply(&df, &[Transform::Sum], "", "v", None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&out, "v"), &vec![5.0, 10.0]);
    }

    /// A share is a fraction of the *total*, and inside the split each group can
    /// only see its own rows — so it counts, and the normalization happens once the
    /// groups have recombined. Without that the answer would be 1.0 everywhere.
    #[test]
    fn a_keyless_proportion_is_a_share_of_the_whole_not_of_the_group() {
        let df = split(&["a", "a", "a", "b"]);
        let out = apply(&df, &[Transform::Proportion], "", "p",
                        None, None, None, None, None, None, Some("g"));
        assert_eq!(col(&out, "p"), &vec![0.75, 0.25]);
        let total: f64 = col(&out, "p").iter().sum();
        assert!((total - 1.0).abs() < 1e-12, "shares must sum to one");
    }

    // -- bin ---------------------------------------------------------------

    #[test]
    fn bin_uses_sturges_number_of_bins() {
        // Sturges: k = ⌈log₂ n⌉ + 1. For n = 100 that is ⌈6.64⌉ + 1 = 8.
        let xs: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let out = bin(&num("x", &xs), "x", "count", None, None);
        assert_eq!(col(&out, "x").len(), 8, "n=100 → 8 Sturges bins");
    }

    #[test]
    fn bin_counts_every_row_exactly_once() {
        // The clamp that folds the maximum into the last bin is what makes this
        // correct: without it the max overflows the count vector. Summing the counts back
        // to n is what proves no row was dropped or double-counted.
        let xs: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let out = bin(&num("x", &xs), "x", "count", None, None);
        let total: f64 = col(&out, "count").iter().sum();
        assert_eq!(total, 10.0, "counts must sum to n");
    }

    #[test]
    fn bin_centers_are_evenly_spaced() {
        let xs: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let out = bin(&num("x", &xs), "x", "count", None, None);
        let c = col(&out, "x");
        let step = c[1] - c[0];
        for w in c.windows(2) {
            assert!((w[1] - w[0] - step).abs() < 1e-9, "uneven bin centers: {c:?}");
        }
    }

    #[test]
    fn bin_refuses_a_categorical_column() {
        let df = DataFrame::new().with_str("x", vec!["a".into(), "b".into()]);
        let out = bin(&df, "x", "count", None, None);
        assert!(out.is_empty(), "a categorical column cannot be binned");
    }

    #[test]
    fn bin_honors_an_explicit_count() {
        // `bar * bin(30)` → exactly 30 bins, whatever Sturges would have said
        // (for n = 100 Sturges gives 8).
        let xs: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let spec = BinSpec { bins: Some(30), width: None, tiling: None };
        let out = bin(&num("x", &xs), "x", "count", Some(&spec), None);
        assert_eq!(col(&out, "x").len(), 30, "explicit count overrides Sturges");
        // Every row still lands in exactly one bin.
        assert_eq!(col(&out, "count").iter().sum::<f64>(), 100.0);
    }

    /// A stated end is where the bins start or stop (spec §10): the rows cover
    /// 2.6 to 359.7, the stated domain 0 to 360, and the ten bins are the compass
    /// in 36-degree steps. An end left unstated is read off the rows.
    #[test]
    fn a_stated_domain_is_where_the_bins_start_and_stop() {
        let xs = [2.6, 90.0, 181.0, 359.7];
        let spec = BinSpec { bins: Some(10), width: None, tiling: None };
        let l = bin_layout_within(&xs, Some(&spec), (Some(0.0), Some(360.0))).unwrap();
        assert_eq!((l.mn, l.step, l.k), (0.0, 36.0, 10));
        let l = bin_layout_within(&xs, Some(&spec), (Some(0.0), None)).unwrap();
        assert_eq!(l.mn, 0.0);
        assert!((l.mn + l.step * l.k as f64 - 359.7).abs() < 1e-9, "the upper end is the rows'");
        let l = bin_layout(&xs, Some(&spec)).unwrap();
        assert_eq!(l.mn, 2.6, "with nothing stated, the rows decide");
    }

    #[test]
    fn bin_honors_an_explicit_width() {
        // `bar * bin(width = 10)` over 0..=99 (span 99) → ceil(99/10) = 10 bins,
        // and the centers sit exactly one width apart.
        let xs: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let spec = BinSpec { bins: None, width: Some(10.0), tiling: None };
        let out = bin(&num("x", &xs), "x", "count", Some(&spec), None);
        let centers = col(&out, "x");
        assert_eq!(centers.len(), 10, "span 99 / width 10 → 10 bins");
        assert!((centers[1] - centers[0] - 10.0).abs() < 1e-9,
            "centers one width apart, got {}", centers[1] - centers[0]);
        assert_eq!(col(&out, "count").iter().sum::<f64>(), 100.0);
    }

    /// A width's edges sit on its multiples, one at zero (spec §5): five-year
    /// bins of life expectancy run 35–40 … 80–85, not from the smallest value,
    /// 39.6. Below zero the same holds, rather than mirroring around it.
    #[test]
    fn a_width_puts_an_edge_at_zero() {
        let five = BinSpec { bins: None, width: Some(5.0), tiling: None };
        let l = bin_layout(&[39.613, 60.0, 82.603], Some(&five)).unwrap();
        assert_eq!((l.mn, l.step, l.k), (35.0, 5.0, 10), "35 to 85 in steps of five");
        let one = BinSpec { bins: None, width: Some(1.0), tiling: None };
        assert_eq!(bin_layout(&[-3.2, 4.0], Some(&one)).unwrap().mn, -4.0);
        // A count spans the rows exactly, as it always has: thirty bins of the
        // data start at its smallest value.
        let thirty = BinSpec { bins: Some(30), width: None, tiling: None };
        assert_eq!(bin_layout(&[39.613, 82.603], Some(&thirty)).unwrap().mn, 39.613);
    }

    /// The largest value of a width-cut column gets a bin of its own. Folded into
    /// the last bin, the 35 of `mpg$cty` was drawn over 34–35, beside the 33, as
    /// if a car did 34; it belongs over 35–36, with 34's bin left empty.
    #[test]
    fn the_largest_value_opens_a_bin_of_its_own() {
        let one = BinSpec { bins: None, width: Some(1.0), tiling: None };
        let out = bin(&num("x", &[9.0, 33.0, 35.0]), "x", "count", Some(&one), None);
        let (centers, counts) = (col(&out, "x"), col(&out, "count"));
        assert_eq!(centers.len(), 27, "9 to 36 in ones");
        let at = |c: f64| counts[centers.iter().position(|x| (x - c).abs() < 1e-9).unwrap()];
        assert_eq!((at(33.5), at(34.5), at(35.5)), (1.0, 0.0, 1.0));
    }

    /// A value on an edge is counted in the bin on its right in every cut, rather
    /// than wherever rounding sends it. Thirty bins over 9 to 35 and over the
    /// stated 8.55 to 35.45 both put an edge at 22; the second's quotient is
    /// 14.999999999999998, which once sent 22 to the left.
    #[test]
    fn a_value_on_an_edge_goes_right_whatever_the_rounding() {
        let thirty = BinSpec { bins: Some(30), width: None, tiling: None };
        let half = 13.0 / 29.0;
        let plain = bin_layout(&[9.0, 35.0], Some(&thirty)).unwrap();
        let stated = bin_layout_within(&[9.0, 35.0], Some(&thirty), (Some(9.0 - half), Some(35.0 + half))).unwrap();
        assert_eq!(plain.cell(22.0), 15);
        assert_eq!(stated.cell(22.0), 15);
        // The top edge of a count is the one exception: nothing lies right of it.
        assert_eq!(plain.cell(35.0), 29);
    }

    /// A decimal width finds its edges without a phantom bin: 0.3 / 0.1 is
    /// 2.9999999999999996, and flooring it bare started the cut at 0.2, one empty
    /// bin below the data.
    #[test]
    fn a_decimal_width_has_no_phantom_first_bin() {
        let tenth = BinSpec { bins: None, width: Some(0.1), tiling: None };
        let out = bin(&num("x", &[0.3, 0.5, 0.7]), "x", "count", Some(&tenth), None);
        assert_eq!(col(&out, "count"), &vec![1.0, 0.0, 1.0, 0.0, 1.0]);
    }

    /// A stated start is still where the bins start, which is how a reader puts
    /// the edges somewhere other than on the multiples: from 8.5, whole numbers
    /// sit in the middle of their bins.
    #[test]
    fn a_stated_start_overrides_the_edge_at_zero() {
        let one = BinSpec { bins: None, width: Some(1.0), tiling: None };
        let l = bin_layout_within(&[9.0, 35.0], Some(&one), (Some(8.5), None)).unwrap();
        assert_eq!((l.mn, l.k), (8.5, 27));
        assert_eq!((l.cell(9.0), l.cell(35.0)), (0, 26));
    }

    // -- bin in two dimensions (the tiling) --------------------------------

    #[test]
    fn bin2d_counts_every_row_into_exactly_one_cell() {
        // The 1-D invariant, one dimension up, and it is the one that matters: a
        // cell is a *partition*, so every row belongs to one and only one. Summing
        // the counts back to n is what proves neither clamp dropped a row nor
        // double-counted the corner where both maxima meet.
        let xs: Vec<f64> = (0..40).map(|i| (i % 8) as f64).collect();
        let ys: Vec<f64> = (0..40).map(|i| (i / 8) as f64).collect();
        let out = bin2d(&xy(&xs, &ys), "x", "y", None);
        assert_eq!(col(&out, CELL_COUNT).iter().sum::<f64>(), 40.0, "counts must sum to n");
    }

    #[test]
    fn bin2d_omits_the_cells_no_row_fell_in() {
        // A cell with no rows is not a zero, it is a place the data did not go —
        // and painting it the bottom of the ramp would claim a measurement nobody
        // made. Two tight clumps in opposite corners of a 4x4 mesh leave most of
        // it untouched, so a full grid of cells would be unmistakable.
        let xs = [0.0, 0.1, 9.9, 10.0];
        let ys = [0.0, 0.1, 9.9, 10.0];
        let spec = BinSpec { bins: Some(4), width: None, tiling: None };
        let out = bin2d(&xy(&xs, &ys), "x", "y", Some(&spec));
        assert_eq!(out.len(), 2, "two clumps, two cells — not the 16 of a full mesh");
        assert_eq!(col(&out, CELL_COUNT), &vec![2.0, 2.0]);
    }

    #[test]
    fn bin2d_puts_the_center_on_the_axes_and_the_extent_beside_it() {
        // The output contract a second tiling has to keep (spec §5): the position
        // columns carry the cell's **center**, which every tiling has, and the
        // extent rides in synthesized columns, which is where tilings differ.
        // Pinned as a relation rather than by echoing numbers — the center must be
        // the midpoint of the edges, and the edges must meet with no gap and no
        // overlap, which is what makes the cells a partition rather than a scatter
        // of rectangles that happen to be near each other.
        let xs: Vec<f64> = (0..20).map(|i| i as f64).collect();
        let ys: Vec<f64> = (0..20).map(|i| (i * 3) as f64).collect();
        let spec = BinSpec { bins: Some(5), width: None, tiling: None };
        let out = bin2d(&xy(&xs, &ys), "x", "y", Some(&spec));

        let (cx, cy) = (col(&out, "x"), col(&out, "y"));
        let (s, e) = (col(&out, CELL_START), col(&out, CELL_END));
        let (lo, hi) = (col(&out, CELL_LOWER), col(&out, CELL_UPPER));
        for i in 0..out.len() {
            assert!((cx[i] - (s[i] + e[i]) / 2.0).abs() < 1e-9, "x is the cell's center");
            assert!((cy[i] - (lo[i] + hi[i]) / 2.0).abs() < 1e-9, "y is the cell's center");
            assert!(e[i] > s[i] && hi[i] > lo[i], "a cell has positive extent");
        }
        // Every cell is one of five widths and one of five heights, all equal —
        // an equal-interval mesh, which is what `rect` binning means.
        let w = e[0] - s[0];
        let h = hi[0] - lo[0];
        for i in 0..out.len() {
            assert!((e[i] - s[i] - w).abs() < 1e-9, "one mesh width");
            assert!((hi[i] - lo[i] - h).abs() < 1e-9, "one mesh height");
        }
    }

    #[test]
    fn bin2d_cuts_each_axis_on_its_own_scale() {
        // One `BinSpec` cuts both axes into the same *number* of bins, not the same
        // width: the two axes are different quantities and a shared width would be
        // meaningless. Here y spans ten times what x does, so its cells must be ten
        // times as tall and exactly as many.
        let xs: Vec<f64> = (0..50).map(|i| i as f64).collect();
        let ys: Vec<f64> = (0..50).map(|i| (i * 10) as f64).collect();
        let spec = BinSpec { bins: Some(5), width: None, tiling: None };
        let out = bin2d(&xy(&xs, &ys), "x", "y", Some(&spec));
        let w = col(&out, CELL_END)[0] - col(&out, CELL_START)[0];
        let h = col(&out, CELL_UPPER)[0] - col(&out, CELL_LOWER)[0];
        assert!((h / w - 10.0).abs() < 1e-6, "y's cells are ten times as tall, got {}", h / w);
    }

    #[test]
    fn bin2d_refuses_two_categorical_axes_by_drawing_nothing() {
        // The fatal refusal is `legality::check_distribution_axis`'s, upstream of
        // here. This is the guard that keeps the transform *total* under
        // `GOG_STRICT=0`, where the user has read the diagnostic and asked to draw
        // anyway — it must return empty rather than panic on the missing column.
        //
        // *Two* categorical axes, since one is the mixed mesh and draws.
        let df = DataFrame::new()
            .with_str("g", vec!["a".into(), "b".into(), "c".into()])
            .with_str("h", vec!["p".into(), "q".into(), "p".into()]);
        assert_eq!(bin2d(&df, "g", "h", None).len(), 0);
        assert_eq!(bin2d(&df, "h", "g", None).len(), 0);
    }

    #[test]
    fn a_mixed_mesh_cuts_the_axis_with_a_width_and_slots_the_other() {
        // The extent description is per axis: the cut axis publishes its two edges
        // exactly as a rectangular mesh does, and the slotted one publishes nothing
        // at all exactly as a tally does. Which pair of names appears is the only
        // thing that turns on which axis was cut, because the mark asks the axis.
        let df = DataFrame::new()
            .with_float("v", vec![0.0, 1.0, 2.0, 3.0])
            .with_str("g", vec!["a".into(), "a".into(), "b".into(), "b".into()]);
        let spec = BinSpec { bins: Some(2), width: None, tiling: None };

        let out = bin2d(&df, "v", "g", Some(&spec));
        assert!(out.float_col(CELL_START).is_some() && out.float_col(CELL_END).is_some(),
            "the cut axis publishes its edges");
        assert!(out.float_col(CELL_LOWER).is_none() && out.float_col(CELL_UPPER).is_none(),
            "and the slotted axis publishes nothing — the axis already holds it");
        assert!(out.str_col("g").is_some(), "the category rides its own column");

        // The mirror, and the names swap with it.
        let out = bin2d(&df, "g", "v", Some(&spec));
        assert!(out.float_col(CELL_LOWER).is_some() && out.float_col(CELL_UPPER).is_some(),
            "cutting y publishes the measure axis's pair");
        assert!(out.float_col(CELL_START).is_none() && out.float_col(CELL_END).is_none());
    }

    #[test]
    fn a_mixed_mesh_cuts_every_category_on_the_same_edges() {
        // Per-category cutpoints would give each slot its own edges, and cells that
        // do not line up across the plot are not a mesh — the reason a grouped
        // histogram shares one `bin_layout`, one dimension along. Group "a" spans
        // 0..1 and "b" spans 8..9, so a per-group layout would give both the same
        // two cells; a shared one puts them at opposite ends of ten.
        let df = DataFrame::new()
            .with_float("v", vec![0.0, 1.0, 8.0, 9.0])
            .with_str("g", vec!["a".into(), "a".into(), "b".into(), "b".into()]);
        let spec = BinSpec { bins: Some(10), width: None, tiling: None };
        let out = bin2d(&df, "v", "g", Some(&spec));

        let (gs, starts) = (out.str_col("g").unwrap(), col(&out, CELL_START));
        let lo = |k: &str| gs.iter().zip(starts.iter())
            .filter(|(g, _)| *g == k).map(|(_, s)| *s).fold(f64::INFINITY, f64::min);
        assert!((lo("b") - lo("a")) > 7.0,
            "the two groups sit in different cells of one mesh, not the same cell of two: {} vs {}",
            lo("a"), lo("b"));
        // Every edge is a multiple of the shared step, which is what "one mesh" means.
        let step = (9.0 - 0.0) / 10.0;
        for s in starts { assert!((s / step - (s / step).round()).abs() < 1e-9, "edge {s} is off the mesh"); }
    }

    #[test]
    fn a_mixed_mesh_counts_every_row_into_exactly_one_cell() {
        // `bin2d`'s invariant, inherited: a tally loses nothing and double-counts
        // nothing, whichever axis was cut. Empty cells stay absent, which is why
        // this counts rows rather than cells.
        let df = DataFrame::new()
            .with_float("v", vec![1.0, 1.5, 2.0, 7.0, 9.0, 9.5, 3.0])
            .with_str("g", vec!["a".into(), "b".into(), "a".into(), "b".into(),
                                "a".into(), "a".into(), "b".into()]);
        for (a, b) in [("v", "g"), ("g", "v")] {
            let out = bin2d(&df, a, b, None);
            let total: f64 = col(&out, CELL_COUNT).iter().sum();
            assert_eq!(total, 7.0, "every row lands in exactly one cell ({a}, {b})");
        }
    }

    #[test]
    fn the_cell_columns_are_named_in_one_place() {
        // The transform writes these and the `zone` mark reads them, so the two
        // ends agree only because they consult the same list. Pinned because the
        // failure mode is silent: a renamed constant on one side draws an empty
        // panel, not an error.
        let b = cell_bounds();
        assert_eq!(b.domain(), Some((CELL_START, CELL_END)));
        assert_eq!(b.measure(), Some((CELL_LOWER, CELL_UPPER)));

        let out = bin2d(&xy(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0]), "x", "y", None);
        for c in [CELL_START, CELL_END, CELL_LOWER, CELL_UPPER, CELL_COUNT] {
            assert!(out.float_col(c).is_some(), "`{c}` must be written by the transform");
        }
    }

    // -- bin in two dimensions, hexagonal ----------------------------------

    fn hex_spec(bins: usize) -> BinSpec {
        BinSpec { bins: Some(bins), width: None, tiling: Some("hex".into()) }
    }

    /// `hex_spec`'s rectangular sibling — a stated cell count, so a test can name the
    /// mesh it means instead of depending on Sturges' rule.
    fn bins(n: usize) -> BinSpec {
        BinSpec { bins: Some(n), width: None, tiling: None }
    }

    /// A cloud dense enough to fill a mesh, deterministic so the tests are.
    fn cloud(n: usize) -> DataFrame {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        let (mut a, mut b) = (12345u64, 6789u64);
        for _ in 0..n {
            a = a.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            b = b.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            xs.push((a >> 11) as f64 / (1u64 << 53) as f64);
            ys.push((b >> 11) as f64 / (1u64 << 53) as f64);
        }
        xy(&xs, &ys)
    }

    #[test]
    fn hex_counts_every_row_into_exactly_one_cell() {
        // The partition invariant, and for a hexagonal mesh it is the one that
        // actually tests the geometry: the cells are found by asking which of two
        // interleaved lattices holds the nearer center, so a wrong metric shows up
        // here as points falling into cells that overlap or leave gaps.
        let out = bin2d(&cloud(2000), "x", "y", Some(&hex_spec(12)));
        assert_eq!(col(&out, CELL_COUNT).iter().sum::<f64>(), 2000.0, "counts must sum to n");
    }

    #[test]
    fn hex_centers_lie_on_two_interleaved_lattices() {
        // The signature of a hexagonal mesh, and the thing that makes it worth
        // having: **alternate rows are staggered**, so there is no aligned grid of
        // centers for the eye to read as structure. Stated as a parity fact, which
        // is exactly what "two lattices, one offset by half a step in both
        // directions" means — a center sits either on both whole steps or on both
        // half steps, never on one of each. A rectangular mesh would put every
        // center on a whole step in both, and would fail this.
        let out = bin2d(&cloud(2000), "x", "y", Some(&hex_spec(10)));
        let (cx, cy) = (col(&out, CELL_X), col(&out, CELL_Y));
        let (dx, dy) = (col(&out, CELL_DX)[0], col(&out, CELL_DY)[0]);
        // One step across is two half-widths; one step up is three half-heights.
        let (x_step, y_step) = (dx * 2.0, dy * 3.0);
        let x0 = cx.iter().cloned().fold(f64::INFINITY, f64::min);
        let y0 = cy.iter().cloned().fold(f64::INFINITY, f64::min);

        let mut staggered = false;
        for i in 0..out.len() {
            let j2 = (cx[i] - x0) / x_step * 2.0;
            let i2 = (cy[i] - y0) / y_step * 2.0;
            let (jr, ir) = (j2.round(), i2.round());
            assert!((j2 - jr).abs() < 1e-6 && (i2 - ir).abs() < 1e-6,
                "every center sits on a half step of the lattice: got ({j2}, {i2})");
            assert_eq!((jr as i64).rem_euclid(2), (ir as i64).rem_euclid(2),
                "a center is on both whole steps or both half steps, never one of each");
            if (jr as i64).rem_euclid(2) == 1 { staggered = true; }
        }
        assert!(staggered, "a hex mesh must actually use its offset rows, or it is a grid");
    }

    #[test]
    fn hex_cells_are_all_one_size() {
        // A mesh, not a scatter of hexagons: every cell is the same, which is what
        // lets the renderer read one half-extent pair and what makes the count
        // comparable from cell to cell.
        let out = bin2d(&cloud(1500), "x", "y", Some(&hex_spec(8)));
        let (dx, dy) = (col(&out, CELL_DX), col(&out, CELL_DY));
        assert!(dx.iter().all(|v| (v - dx[0]).abs() < 1e-12));
        assert!(dy.iter().all(|v| (v - dy[0]).abs() < 1e-12));
    }

    #[test]
    fn hex_cells_are_regular_in_the_space_they_are_cut_in() {
        // Pointy-top and *regular*: the height is 2/√3 of the width, which is the
        // hexagon's own proportion and the reason the mesh tessellates at all.
        // Measured in normalized units — both axes scaled to the same number of
        // steps — because that is the space the lattice is built in. On the page a
        // non-square panel then stretches it, which is `hexbin`'s `shape` question
        // and is answered in the book rather than pretended away.
        let df = cloud(1500);
        let out = bin2d(&df, "x", "y", Some(&hex_spec(10)));
        let (dx, dy) = (col(&out, CELL_DX)[0], col(&out, CELL_DY)[0]);

        // The half-extents come back in each column's **own** units, so comparing
        // them raw measures the data's aspect rather than the hexagon's. Divide
        // each by its axis's span and the units cancel, which is the normalized
        // space the lattice is actually built in. (Getting this wrong is the whole
        // subtlety of the mesh: a first version of this test asserted the raw
        // ratio and failed by 0.14%, which is the cloud's two spans differing.)
        let span = |f: &str| {
            let c = df.float_col(f).unwrap();
            c.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
                - c.iter().cloned().fold(f64::INFINITY, f64::min)
        };
        let ratio = (dy / span("y")) / (dx / span("x"));
        assert!((ratio - 2.0 / 3.0_f64.sqrt()).abs() < 1e-9,
            "height/width must be 2/√3 for a regular pointy-top hexagon, got {ratio}");
    }

    #[test]
    fn hex_emits_a_stable_order() {
        // The cells are collected in a hash map, whose iteration order is not
        // stable across runs — so they are sorted before they leave. Without this
        // two renders of one spec would differ, which breaks the promise the
        // jitter seed already makes: one spec is one picture.
        let a = bin2d(&cloud(800), "x", "y", Some(&hex_spec(9)));
        let b = bin2d(&cloud(800), "x", "y", Some(&hex_spec(9)));
        assert_eq!(col(&a, CELL_X), col(&b, CELL_X));
        assert_eq!(col(&a, CELL_COUNT), col(&b, CELL_COUNT));
    }

    #[test]
    fn the_tilings_describe_their_own_cells() {
        // The output contract (spec §5), tested from both sides: each tiling
        // publishes the columns a mark needs to draw it, and neither has to know
        // what the plot's axes are called. This is the claim that let `hex` be
        // added without reopening anything — rect kept its four edges untouched
        // and hex put a center and a half-extent beside them.
        let df = cloud(500);
        let rect = bin2d(&df, "x", "y", None);
        for c in [CELL_START, CELL_END, CELL_LOWER, CELL_UPPER, CELL_COUNT] {
            assert!(rect.float_col(c).is_some(), "rect publishes `{c}`");
        }
        assert!(rect.float_col(CELL_DX).is_none(), "a rectangle has no half-extent to publish");

        let hex = bin2d(&df, "x", "y", Some(&hex_spec(10)));
        for c in [CELL_X, CELL_Y, CELL_DX, CELL_DY, CELL_COUNT] {
            assert!(hex.float_col(c).is_some(), "hex publishes `{c}`");
        }
        assert!(hex.float_col(CELL_START).is_none(), "a hexagon has no edges to name");
    }

    // -- the composed cut: `bin` supplies cells, a statistic measures them ---

    /// A frame whose answer is known by arithmetic rather than by a previous run:
    /// `v` is a constant per quadrant, so the mean in each cell of a 2×2 mesh *is*
    /// that constant.
    fn quadrants() -> DataFrame {
        let (mut xs, mut ys, mut vs) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..20 {
            for j in 0..20 {
                let (x, y) = (i as f64 * 5.0, j as f64 * 5.0);
                xs.push(x);
                ys.push(y);
                // 1, 2 / 3, 4 by quadrant of a 100×100 square.
                vs.push(1.0 + if x > 47.5 { 1.0 } else { 0.0 } + if y > 47.5 { 2.0 } else { 0.0 });
            }
        }
        DataFrame::new().with_float("x", xs).with_float("y", ys).with_float("v", vs)
    }

    #[test]
    fn a_composed_bin_cuts_and_keeps_its_rows_rather_than_tallying_them() {
        // The 1-D half of the composition ruling (spec §5). Alone, `bin` answers
        // *where are the cells* and *how many rows are in each*; composed, it answers
        // only the first — so every row survives, moved to its cell's center, and the
        // statistic that follows groups them exactly as it groups a category's rows.
        let df = DataFrame::new()
            .with_float("x", (0..100).map(|i| i as f64).collect())
            .with_float("y", (0..100).map(|i| (i / 25) as f64).collect());

        let tallied = apply(&df, &[Transform::Bin], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        assert_eq!(tallied.len(), 4, "a bin alone emits one row per cell");
        assert_eq!(tallied.float_col("y").unwrap(), &vec![25.0; 4], "…carrying the tally");

        // Composed, the same four cells — but `y` now holds the *mean of y*, which by
        // construction is 0, 1, 2, 3 rather than the count 25.
        let reduced = apply(&df, &[Transform::Bin, Transform::Mean], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        assert_eq!(reduced.len(), 4, "the mesh does not move when the measurement changes");
        assert_eq!(reduced.float_col("y").unwrap(), &vec![0.0, 1.0, 2.0, 3.0],
            "the named column is reduced within each cell, not overwritten by a tally");
        assert_eq!(reduced.float_col("x").unwrap(), tallied.float_col("x").unwrap(),
            "both readings cut the same axis into the same cells");
    }

    #[test]
    fn the_cut_runs_first_wherever_it_was_written() {
        // **`*` commutes among the transforms, and this pair was the first case of
        // it rather than the exception it was written as.** The comment here used to
        // say the opposite — "non-commutative in general and stays so, 49 of the 169
        // legal two-transform compositions draw differently reversed" — and the
        // measurement was right while the conclusion was not. Every one of those 49
        // was a chain where reversing it changed which transform got silently
        // discarded, so what the reversal exposed was the drop rather than a meaning.
        // Once the contradictions are refused (`legality::check_chain_jobs`), a legal
        // chain has at most one transform actually running in the sequence, and one
        // transform has no order: across 253 legal chains on every mark, on both a
        // categorical and a continuous domain, every permutation now renders
        // identically. The two here answer *different* questions, so there is nothing
        // for an order to decide. A cell has to exist before anything can be measured
        // in it, which makes the cut prior rather than merely earlier.
        //
        // The two-dimensional reading already worked this way (`render::svg` dispatches on
        // which transforms are present, never on their order), so this is the two
        // readings agreeing. Left alone, `mean * bin` aggregated the raw rows into
        // their own groups and then cut *that*, drawing one bar per row.
        let df = DataFrame::new()
            .with_float("x", (0..100).map(|i| i as f64).collect())
            .with_float("y", (0..100).map(|i| (i / 25) as f64).collect());
        let forward = apply(&df, &[Transform::Bin, Transform::Mean], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        let reverse = apply(&df, &[Transform::Mean, Transform::Bin], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        assert_eq!(forward.len(), reverse.len(), "the same cells either way");
        assert_eq!(forward.float_col("y").unwrap(), reverse.float_col("y").unwrap(),
            "…measured the same way");
        assert_eq!(forward.float_col("x").unwrap(), reverse.float_col("x").unwrap(),
            "…at the same places");
    }

    #[test]
    fn a_composed_bin_does_not_silently_drop_the_statistic() {
        // The bug this ruling closed, pinned so it cannot come back. Until
        // 2026-07-26 every one-dimensional composition ran `bin` first, which
        // overwrote the named column with its own tally; the reduction then averaged
        // one count per cell and handed it straight back. The geometry was
        // byte-identical to a plain histogram and only the axis *title* changed — so
        // the plot read `Life` over a column of counts. A silent drop (§12) that
        // rendered and exited 0.
        let df = DataFrame::new()
            .with_float("x", (0..100).map(|i| i as f64).collect())
            .with_float("y", (0..100).map(|i| (i / 25) as f64).collect());
        let plain   = apply(&df, &[Transform::Bin], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        let reduced = apply(&df, &[Transform::Bin, Transform::Mean], "x", "y", Some(&bins(4)), None, None, None, None, None, None);
        assert_ne!(plain.float_col("y").unwrap(), reduced.float_col("y").unwrap(),
            "a composed statistic must change what is measured, or it was dropped");
    }

    #[test]
    fn the_summary_heatmap_reduces_the_named_column_inside_each_cut_cell() {
        // The two-dimensional reading, checked against arithmetic: `v` is constant
        // within each quadrant, so a 2×2 mesh must report exactly those constants.
        let out = bin2d_agg(&quadrants(), "x", "y", "v", AggFn::Mean, Some(&bins(2)));
        assert_eq!(out.len(), 4, "four cells, one per quadrant");
        let mut got = out.float_col("v").unwrap().clone();
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(got, vec![1.0, 2.0, 3.0, 4.0], "each cell reports its own quadrant's value");

        // And it publishes the extent a cut axis owes, exactly as `bin2d` does —
        // the output contract holding across the composition rather than being
        // restated for it.
        for c in [CELL_START, CELL_END, CELL_LOWER, CELL_UPPER] {
            assert!(out.float_col(c).is_some(), "a cut cell publishes `{c}`");
        }
        assert!(out.float_col(CELL_COUNT).is_none(),
            "a reduced cell measures the named column, so it synthesizes no tally");
    }

    #[test]
    fn a_mixed_summary_mesh_cuts_one_axis_and_slots_the_other() {
        // The extent description is per axis (spec §5), and composition does not
        // change that: cut x, slot y, and the output publishes edges for the first
        // and nothing at all for the second.
        let q = quadrants();
        let cats: Vec<String> = q.float_col("y").unwrap().iter()
            .map(|&v| if v > 47.5 { "high".to_string() } else { "low".to_string() }).collect();
        let df = DataFrame::new()
            .with_float("x", q.float_col("x").unwrap().clone())
            .with_str("y", cats)
            .with_float("v", q.float_col("v").unwrap().clone());

        let out = bin2d_agg(&df, "x", "y", "v", AggFn::Mean, Some(&bins(2)));
        assert_eq!(out.len(), 4, "two cut cells × two slots");
        let mut got = out.float_col("v").unwrap().clone();
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(got, vec![1.0, 2.0, 3.0, 4.0]);
        assert!(out.float_col(CELL_START).is_some(), "the cut axis publishes its edges");
        assert!(out.float_col(CELL_LOWER).is_none(),
            "the slotted axis publishes nothing — the scale already holds its bounds");
        assert!(out.str_col("y").is_some(), "…and keeps its categories");
    }

    #[test]
    fn a_reduced_cell_that_nothing_landed_in_is_absent_rather_than_zero() {
        // `bin2d`'s and `agg2d`'s shared rule, inherited rather than re-argued: a
        // cell no row reached has no mean, which is an absence. Painting it the floor
        // of the ramp would claim a measurement nobody made.
        // Two clumps on the diagonal — both positions low, or both high — so of the
        // sixteen cells a 4×4 mesh cuts, exactly two are ever reached.
        let df = DataFrame::new()
            .with_float("x", vec![0.0, 1.0, 98.0, 99.0])
            .with_float("y", vec![0.0, 1.0, 98.0, 99.0])
            .with_float("v", vec![5.0, 5.0, 9.0, 9.0]);
        let out = bin2d_agg(&df, "x", "y", "v", AggFn::Mean, Some(&bins(4)));
        assert_eq!(out.len(), 2, "only the cells rows actually reached");
        assert_eq!(out.float_col("v").unwrap(), &vec![5.0, 9.0],
            "each clump reports its own value, and the fourteen empty cells report nothing");
    }

    #[test]
    fn a_non_finite_value_is_dropped_rather_than_poisoning_its_cell() {
        // `agg2d`'s rule, kept: one NaN would otherwise make the whole cell's mean
        // NaN and paint it off the ramp entirely.
        let df = DataFrame::new()
            .with_float("x", vec![1.0, 2.0, 3.0])
            .with_float("y", vec![1.0, 1.0, 1.0])
            .with_float("v", vec![2.0, f64::NAN, 4.0]);
        let out = bin2d_agg(&df, "x", "y", "v", AggFn::Mean, Some(&bins(1)));
        assert_eq!(out.float_col("v").unwrap(), &vec![3.0],
            "the finite values are averaged and the NaN ignored");
    }

    #[test]
    fn a_tally_and_a_reduction_land_on_the_same_hexagonal_mesh() {
        // The tiling ruling under composition: a different mesh puts different rows
        // in different cells, and it must do that *identically* whether the cell is
        // then counted or reduced — otherwise the hexbin of a pair of columns and the
        // summary hexbin of the same pair cannot be compared. One `HexMesh` serves
        // both, and this is the assertion that keeps it that way.
        let df = cloud(500);
        let vs: Vec<f64> = (0..df.len()).map(|i| (i % 7) as f64).collect();
        let df = df.with_float("v", vs);

        let tallied = bin2d(&df, "x", "y", Some(&hex_spec(6)));
        let reduced = bin2d_agg(&df, "x", "y", "v", AggFn::Mean, Some(&hex_spec(6)));

        assert_eq!(tallied.len(), reduced.len(), "the same cells are occupied");
        assert_eq!(tallied.float_col(CELL_X).unwrap(), reduced.float_col(CELL_X).unwrap(),
            "…at the same centers");
        assert_eq!(tallied.float_col(CELL_DX).unwrap(), reduced.float_col(CELL_DX).unwrap(),
            "…and the same size");
        assert!(reduced.float_col("v").is_some(), "the reduction rides on the named column");
        assert!(reduced.float_col(CELL_COUNT).is_none(), "…and synthesizes no tally");
    }

    // -- grouped statistics (the split-by-color fix) ----------------------

    fn num_grp(xs: &[f64], groups: &[&str]) -> DataFrame {
        DataFrame::new()
            .with_float("x", xs.to_vec())
            .with_str("g", groups.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn a_grouped_bin_shares_edges_and_tags_each_row() {
        // The heart of the overlaid histogram: two groups over one range must bin
        // on the *same* edges, or their bars would not line up when drawn on top
        // of each other. Each output row also carries its group label so the
        // renderer can color it — the column the old code dropped in silence.
        let df = num_grp(
            &[0.0, 1.0, 2.0,   0.0, 1.0, 2.0, 3.0, 4.0],
            &["a", "a", "a",   "b", "b", "b", "b", "b"],
        );
        let out = apply(&df, &[Transform::Bin], "x", "count", None, None, None, None, None, None, Some("g"));
        let g       = out.str_col("g").expect("group column carried through");
        let centers = out.float_col("x").expect("bin centers");
        let of = |want: &str| -> Vec<f64> {
            centers.iter().zip(g).filter(|(_, gg)| *gg == want).map(|(c, _)| *c).collect()
        };
        assert_eq!(of("a"), of("b"), "both groups share one set of bin edges");
        // No row lost or double-counted across the split.
        assert_eq!(out.float_col("count").unwrap().iter().sum::<f64>(), 8.0);
    }

    #[test]
    fn a_grouped_aggregation_splits_by_key_and_group() {
        // mean of y within each (x, group) cell — the grouped bar case. Group `a`
        // first (its keys in first-seen order), then group `b`.
        let df = DataFrame::new()
            .with_str("x", ["p", "p", "q", "q"].iter().map(|s| s.to_string()).collect())
            .with_float("y", vec![10.0, 20.0, 100.0, 200.0])
            .with_str("g", ["a", "b", "a", "b"].iter().map(|s| s.to_string()).collect());
        let out = apply(&df, &[Transform::Mean], "x", "y", None, None, None, None, None, None, Some("g"));
        assert_eq!(out.len(), 4, "2 keys × 2 groups");
        assert_eq!(out.str_col("x").unwrap(), &["p", "q", "p", "q"]);
        assert_eq!(out.str_col("g").unwrap(), &["a", "a", "b", "b"]);
        assert_eq!(out.float_col("y").unwrap(), &[10.0, 100.0, 20.0, 200.0]);
    }

    #[test]
    fn a_declared_group_order_survives_the_split() {
        // A factor's levels order the groups, so colors read Low, High even when
        // the rows arrive High first — the same rule the axis follows.
        let df = DataFrame::new()
            .with_float("x", vec![0.0, 1.0, 0.0, 1.0])
            .with_levels(
                "g",
                ["high", "high", "low", "low"].iter().map(|s| s.to_string()).collect(),
                vec!["low".into(), "high".into()],
            );
        let out = apply(&df, &[Transform::Bin], "x", "count", None, None, None, None, None, None, Some("g"));
        let g = out.str_col("g").unwrap();
        assert_eq!(g.first().map(String::as_str), Some("low"), "declared order wins");
        assert_eq!(out.levels("g"), Some(["low".to_string(), "high".to_string()].as_slice()));
    }

    #[test]
    fn without_a_group_a_transform_is_the_whole_frame() {
        // The degenerate case: no group means one group, byte-for-byte the old
        // path, and no stray group column invented.
        let xs: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let grouped = apply(&num("x", &xs), &[Transform::Bin], "x", "count", None, None, None, None, None, None, None);
        let direct  = bin(&num("x", &xs), "x", "count", None, None);
        assert_eq!(grouped.float_col("x"), direct.float_col("x"));
        assert_eq!(grouped.float_col("count"), direct.float_col("count"));
        assert!(grouped.column_names().count() == 2, "no group column when none asked for");
    }

    // -- stack (the cross-group collision modifier) ------------------------

    /// A frame of `g` bands over `p` positions, thicknesses given band-major.
    fn bands(p: usize, g: usize, v: &[f64]) -> DataFrame {
        let mut key = Vec::new();
        let mut grp = Vec::new();
        for b in 0..g {
            for i in 0..p {
                key.push(i as f64);
                grp.push(format!("b{b}"));
            }
        }
        DataFrame::new().with_float("t", key).with_str("g", grp).with_float("v", v.to_vec())
    }

    /// The quantity a streamgraph exists to make small: how far each band's own middle
    /// travels from one position to the next, squared, weighted by how thick the band
    /// is there. Byron and Wattenberg's "wiggle", computed off the laid-out spans so it
    /// measures the *drawing* rather than the formula that produced it.
    fn wiggle_of(out: &DataFrame) -> f64 {
        let (top, base) = (out.float_col("v").unwrap(), out.float_col(STACK_BASE).unwrap());
        let g = out.str_col("g").unwrap();
        let t = out.float_col("t").unwrap();
        let mut total = 0.0;
        for b in g.iter().collect::<std::collections::BTreeSet<_>>() {
            let mut rows: Vec<usize> = (0..g.len()).filter(|&i| &g[i] == b).collect();
            rows.sort_by(|&a, &c| t[a].partial_cmp(&t[c]).unwrap());
            let mid = |i: usize| (top[i] + base[i]) / 2.0;
            for w in rows.windows(2) {
                let thick = top[w[1]] - base[w[1]];
                total += thick * (mid(w[1]) - mid(w[0])).powi(2);
            }
        }
        total
    }

    #[test]
    fn a_centered_pile_of_one_hangs_on_its_middle() {
        // The funnel (2026-11-06): with no split, `"center"` still hangs each position's
        // one element so its middle is at zero, and the floor is still a no-op.
        let df = DataFrame::new()
            .with_str("k", vec!["a".into(), "b".into()])
            .with_float("v", vec![10.0, 4.0]);
        let center = StackSpec { share: None, baseline: Some("center".into()) };
        let out = apply(&df, &[Transform::Stack], "k", "v", None, None, None, None, None,
                        Some(&center), None);
        assert_eq!(out.float_col(STACK_BASE).unwrap(), &vec![-5.0, -2.0]);
        assert_eq!(out.float_col("v").unwrap(), &vec![5.0, 2.0]);
        let floor = apply(&df, &[Transform::Stack], "k", "v", None, None, None, None, None,
                          None, None);
        assert_eq!(floor.float_col(STACK_BASE).unwrap(), &vec![0.0, 0.0]);
        assert_eq!(floor.float_col("v").unwrap(), &vec![10.0, 4.0]);
    }

    #[test]
    fn the_wiggle_baseline_actually_wiggles_least_and_center_sits_on_zero() {
        // The parameter's whole claim, checked as a *measurement* rather than as a
        // picture: `"wiggle"` exists only because the floor-anchored pile has a defect
        // the eye can see, where every band above the bottom one rides the sum of the
        // ones below it. If this ordering ever reverses, the layout is wrong however
        // plausible the plot looks.
        let df = bands(6, 3, &[
            4.0, 9.0, 3.0, 8.0, 2.0, 7.0,   // a band that swings hard
            5.0, 5.0, 5.0, 5.0, 5.0, 5.0,   // one that does not move at all
            2.0, 3.0, 9.0, 2.0, 8.0, 3.0,   // and one that swings the other way
        ]);
        let run = |b: Option<&str>| {
            let spec = b.map(|b| StackSpec { share: None, baseline: Some(b.to_string()) });
            apply(&df, &[Transform::Stack], "t", "v", None, None, None, None, None,
                  spec.as_ref(), Some("g"))
        };
        let (zero, center, wiggle) = (run(None), run(Some("center")), run(Some("wiggle")));

        let (wz, wc, ww) = (wiggle_of(&zero), wiggle_of(&center), wiggle_of(&wiggle));
        assert!(ww < wc && wc < wz,
            "the three layouts should order wiggle < center < zero, got \
             wiggle={ww:.2} center={wc:.2} zero={wz:.2}");

        // `"center"` is the *symmetric* layout, which is a different promise and worth
        // pinning separately: every pile straddles zero, whatever its total.
        let (top, base) = (center.float_col("v").unwrap(), center.float_col(STACK_BASE).unwrap());
        let t = center.float_col("t").unwrap();
        for pos in 0..6 {
            let rows: Vec<usize> = (0..t.len()).filter(|&i| t[i] == pos as f64).collect();
            let lo = rows.iter().map(|&i| base[i]).fold(f64::INFINITY, f64::min);
            let hi = rows.iter().map(|&i| top[i]).fold(f64::NEG_INFINITY, f64::max);
            assert!((lo + hi).abs() < 1e-9, "pile {pos} straddles zero: {lo} .. {hi}");
        }

        // And displacing never changes a *thickness*: it moves the pile bodily, so
        // every reading the plot supports survives it and only the origin is spent.
        for other in [&center, &wiggle] {
            let (t2, b2) = (other.float_col("v").unwrap(), other.float_col(STACK_BASE).unwrap());
            let (t0, b0) = (zero.float_col("v").unwrap(), zero.float_col(STACK_BASE).unwrap());
            for i in 0..t0.len() {
                assert!(((t2[i] - b2[i]) - (t0[i] - b0[i])).abs() < 1e-9,
                    "row {i} changed thickness under a displaced baseline");
            }
        }
    }

    #[test]
    fn stack_piles_groups_and_records_each_baseline() {
        // Two groups over two categories. `stack` rewrites `y` to each element's
        // cumulative *top* and adds `stack_base` with its cumulative *bottom*, the
        // first group (category order: a, then b) on the floor. The pairing is what
        // lets a bar span [base, top] and the axis read the stacked total off `y`.
        let df = DataFrame::new()
            .with_str("x", ["p", "q", "p", "q"].iter().map(|s| s.to_string()).collect())
            .with_float("y", vec![10.0, 30.0, 5.0, 7.0])
            .with_str("g", ["a", "a", "b", "b"].iter().map(|s| s.to_string()).collect());
        let out = apply(&df, &[Transform::Stack], "x", "y", None, None, None, None, None, None, Some("g"));
        // apply_grouped emits group-major in category order: (a,p),(a,q),(b,p),(b,q).
        assert_eq!(out.float_col("stack_base").unwrap(), &[0.0, 0.0, 10.0, 30.0],
            "group a sits on zero; group b sits on a's height at the same x");
        assert_eq!(out.float_col("y").unwrap(), &[10.0, 30.0, 15.0, 37.0],
            "each top is its baseline plus its own value");
        // The measure axis reads `y`, so the tallest stack (37) is the domain top —
        // taller than any single value (30), which is the whole point of stacking.
        assert_eq!(out.float_col("y").unwrap().iter().cloned().fold(0.0, f64::max), 37.0);
        assert!(out.str_col("g").is_some(), "the split column survives so the renderer can color it");
    }

    #[test]
    fn stack_of_one_group_rests_on_zero() {
        // No split → nothing to pile: every element keeps its value and sits on a
        // zero baseline, byte-identical to an un-stacked bar. (`check_stack` refuses
        // this upstream; the transform stays a no-op rather than inventing an offset.)
        let out = apply(&num("x", &[1.0, 2.0, 3.0]).with_float("y", vec![4.0, 5.0, 6.0]),
            &[Transform::Stack], "x", "y", None, None, None, None, None, None, None);
        assert_eq!(out.float_col("y").unwrap(), &[4.0, 5.0, 6.0]);
        assert_eq!(out.float_col("stack_base").unwrap(), &[0.0, 0.0, 0.0]);
    }

    // -- factor order survives a summary -----------------------------------

    #[test]
    fn a_summary_carries_the_factor_order_onto_its_key() {
        // `factor(cyl)` declares 4, 6, 8; the rows arrive 6, 4, 8 (first-seen).
        // Before the fix `count` rebuilt the key with `with_str` and dropped the
        // levels, so the axis read 6, 4, 8. It must carry the declared order through.
        let df = DataFrame::new().with_levels(
            "cyl",
            ["6", "4", "8", "6", "4"].iter().map(|s| s.to_string()).collect(),
            vec!["4".into(), "6".into(), "8".into()],
        );
        let out = count(&df, "cyl", "n");
        assert_eq!(
            crate::data::categories_across(&[&out], "cyl"),
            vec!["4".to_string(), "6".to_string(), "8".to_string()],
            "count must preserve the factor's declared order, not first-appearance"
        );

        // A plain (non-factor) string column has no levels → first-appearance order,
        // exactly as before: the fix bites only where a declared order exists to keep.
        let plain = DataFrame::new().with_str("g", ["b", "a", "b"].iter().map(|s| s.to_string()).collect());
        assert_eq!(
            crate::data::categories_across(&[&count(&plain, "g", "n")], "g"),
            vec!["b".to_string(), "a".to_string()],
            "a non-factor column keeps first-appearance order"
        );
    }

    #[test]
    fn apply_keeps_factor_order_through_both_paths() {
        // The render path calls `apply`, not `count` directly, so the levels must
        // survive the wrapper — ungrouped (apply_seq) and grouped (apply_grouped +
        // vconcat). This is the case the mtcars axis exercises.
        let lv = || vec!["4".to_string(), "6".to_string(), "8".to_string()];
        let ungrouped = DataFrame::new().with_levels(
            "cyl", ["6", "4", "8", "6", "4"].iter().map(|s| s.to_string()).collect(), lv());
        let out = apply(&ungrouped, &[Transform::Count], "cyl", "n", None, None, None, None, None, None, None);
        assert_eq!(out.levels("cyl"), Some(lv().as_slice()), "ungrouped apply dropped the key levels");

        let grouped = DataFrame::new()
            .with_levels("cyl", ["6", "4", "8", "6", "4"].iter().map(|s| s.to_string()).collect(), lv())
            .with_str("vs", ["0", "1", "0", "1", "0"].iter().map(|s| s.to_string()).collect());
        let outg = apply(&grouped, &[Transform::Count], "cyl", "n", None, None, None, None, None, None, Some("vs"));
        assert_eq!(crate::data::categories_across(&[&outg], "cyl"), lv(), "grouped apply lost the key order");
    }

    #[test]
    fn a_summary_drops_a_factor_level_with_no_rows() {
        // Declared 4, 5, 6, 8 but no 5s present: the empty level leaves no slot (the
        // ragged-factor choice), while the order among the present ones holds. This
        // falls out of `categories_across`, which orders by levels and drops absent.
        let df = DataFrame::new()
            .with_levels(
                "cyl",
                ["8", "4", "6"].iter().map(|s| s.to_string()).collect(),
                vec!["4".into(), "5".into(), "6".into(), "8".into()],
            )
            .with_float("y", vec![1.0, 2.0, 3.0]);
        let out = aggregate(&df, "cyl", "y", AggFn::Sum);
        assert_eq!(
            crate::data::categories_across(&[&out], "cyl"),
            vec!["4".to_string(), "6".to_string(), "8".to_string()],
            "declared order kept; the empty `5` level leaves no slot"
        );
    }

    // -- count -------------------------------------------------------------

    #[test]
    fn count_tallies_each_category_in_first_seen_order() {
        let df = DataFrame::new().with_str(
            "g",
            ["b", "a", "b", "b", "a"].iter().map(|s| s.to_string()).collect(),
        );
        let out = count(&df, "g", "count");
        assert_eq!(out.str_col("g").unwrap(), &vec!["b".to_string(), "a".to_string()]);
        assert_eq!(col(&out, "count"), &vec![3.0, 2.0]);
    }

    #[test]
    fn count_sorts_numeric_keys_ascending() {
        let out = count(&num("x", &[3.0, 1.0, 3.0, 2.0, 1.0, 3.0]), "x", "count");
        assert_eq!(col(&out, "x"), &vec![1.0, 2.0, 3.0]);
        assert_eq!(col(&out, "count"), &vec![2.0, 1.0, 3.0]);
    }

    // -- proportion --------------------------------------------------------

    // Both tests go through `apply` rather than calling `proportion` directly,
    // and that is the point rather than a detail: since 2026-07-26 the division
    // is `apply`'s, run once over the recombined frame, and `proportion` itself
    // only tallies. Testing the private function would now assert the tally and
    // say nothing at all about the word's meaning.
    fn shares(df: &DataFrame, key: &str, group: Option<&str>) -> Vec<f64> {
        let out = apply(df, &[Transform::Proportion], key, "p",
                        None, None, None, None, None, None, group);
        col(&out, "p").clone()
    }

    #[test]
    fn proportion_is_each_count_over_the_row_total() {
        // Six rows: Europe 3, Asia 2, Africa 1 → 0.5, 0.333…, 0.166…
        let df = DataFrame::new().with_str(
            "g",
            ["Europe", "Asia", "Europe", "Africa", "Europe", "Asia"]
                .iter().map(|s| s.to_string()).collect(),
        );
        let p = shares(&df, "g", None);
        assert!((p[0] - 0.5).abs() < 1e-12);
        assert!((p[1] - 2.0 / 6.0).abs() < 1e-12);
        assert!((p[2] - 1.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn proportions_sum_to_one() {
        let p = shares(&num("x", &[1.0, 1.0, 2.0, 3.0, 3.0, 3.0, 4.0]), "x", None);
        let s: f64 = p.iter().sum();
        assert!((s - 1.0).abs() < 1e-12, "proportions summed to {s}");
    }

    /// The measured defect this session closed, pinned so it cannot come back.
    ///
    /// A `color` split used to normalize *inside* each group, so two seasons of
    /// wind directions each summed to 1 and the plot summed to 2 — the conditional
    /// distribution twice over, where the word had always been defined (§5) as a
    /// share of the whole frame. Law 6: one meaning in every context.
    #[test]
    fn a_split_does_not_give_each_group_its_own_denominator() {
        let df = DataFrame::new()
            .with_str("dir", ["N", "N", "S", "N", "S", "S", "S", "N"]
                .iter().map(|s| s.to_string()).collect())
            .with_str("season", ["Su", "Su", "Su", "Wi", "Wi", "Wi", "Su", "Wi"]
                .iter().map(|s| s.to_string()).collect());

        let split: f64 = shares(&df, "dir", Some("season")).iter().sum();
        assert!((split - 1.0).abs() < 1e-12, "split plot summed to {split}, not 1");

        // And the unsplit reading is unchanged, which is what makes it one rule
        // rather than a second one for the split case.
        let plain: f64 = shares(&df, "dir", None).iter().sum();
        assert!((plain - 1.0).abs() < 1e-12, "unsplit plot summed to {plain}, not 1");
    }

    /// The relative-frequency histogram: `bin` keeps its cut *and* its tally, and
    /// `proportion` rescales the tally it finds (spec §5).
    ///
    /// Refused for one day as "two synthesizing transforms", on the strength of a
    /// plot that had come out twelve equal bars at 1/12 — which was the sequencing
    /// (`proportion` re-counting the binned frame, where every cell appears once)
    /// and not the sentence. So the assertion that matters is that the bars are
    /// **not** all equal, and that they are the histogram's own counts divided by n.
    #[test]
    fn a_binned_proportion_is_the_histogram_read_as_fractions() {
        let xs: Vec<f64> = (0..40).map(|i| (i % 7) as f64 + (i / 20) as f64 * 0.5).collect();
        let df = num("x", &xs);
        let counts = col(&apply(&df, &[Transform::Bin], "x", "y",
                                None, None, None, None, None, None, None), "y").clone();
        let shares = col(&apply(&df, &[Transform::Bin, Transform::Proportion], "x", "y",
                                None, None, None, None, None, None, None), "y").clone();

        assert_eq!(counts.len(), shares.len(), "the mesh moved when the measurement did");
        let n: f64 = counts.iter().sum();
        for (c, s) in counts.iter().zip(&shares) {
            assert!((c / n - s).abs() < 1e-12, "{c}/{n} != {s}");
        }
        let total: f64 = shares.iter().sum();
        assert!((total - 1.0).abs() < 1e-12, "shares summed to {total}");
        // The defect that started this, stated as itself: twelve equal bars.
        let first = shares[0];
        assert!(shares.iter().any(|s| (s - first).abs() > 1e-9),
                "every bar the same height — the 1/12 plot is back: {shares:?}");
    }

    /// **A density over bins is the histogram drawn as a density** (ruled
    /// 2026-12-02): each bin's count divided by (the rows × the bin's width), so the
    /// bars have an area of 1. The values are R's `hist(x, breaks = seq(0, 10, 2),
    /// right = FALSE)$density`, and the two spellings of the chain agree.
    #[test]
    fn a_density_over_bins_is_the_histogram_as_a_density() {
        let df = num("x", &[1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 5.0, 7.5, 9.0]);
        let width = BinSpec { width: Some(2.0), ..BinSpec::default() };
        let r = [0.045454545454545456, 0.227272727272727265, 0.136363636363636354,
                 0.045454545454545456, 0.045454545454545456];
        for ts in [[Transform::Bin, Transform::Density], [Transform::Density, Transform::Bin]] {
            let out = apply(&df, &ts, "x", "y", Some(&width), None, None, None, None, None, None);
            let heights = col(&out, "y");
            assert_eq!(heights.len(), r.len(), "{ts:?} cut different bins: {heights:?}");
            for (h, want) in heights.iter().zip(r) {
                assert!((h - want).abs() < 1e-12, "{ts:?}: {h} where R's hist() gives {want}");
            }
            assert_eq!(col(&out, "x"), &vec![1.0, 3.0, 5.0, 7.0, 9.0], "the bins moved");
        }
    }

    /// Each group's bars have an area of 1, as each group's kernel curve does, so a
    /// group's histogram sits under its own curve. `proportion` divides by the whole
    /// frame instead, and the two must stay different words.
    #[test]
    fn a_density_over_bins_has_an_area_of_one_in_each_group() {
        let xs: Vec<f64> = (0..30).map(|i| (i % 9) as f64 + 0.25 * (i / 9) as f64).collect();
        let gs: Vec<String> = (0..30).map(|i| if i < 21 { "a" } else { "b" }.to_string()).collect();
        let df = num("x", &xs).with_str("g", gs);
        let out = apply(&df, &[Transform::Bin, Transform::Density], "x", "y",
                        None, None, None, None, None, None, Some("g"));
        let (heights, centers, groups) = (col(&out, "y"), col(&out, "x"), out.str_col("g").unwrap());
        let mut sorted = centers.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        sorted.dedup();
        let step = sorted[1] - sorted[0];
        for g in ["a", "b"] {
            let area: f64 = heights.iter().zip(groups).filter(|(_, k)| *k == g)
                .map(|(h, _)| h * step).sum();
            assert!((area - 1.0).abs() < 1e-12, "group {g}'s bars have an area of {area}");
        }
    }

    /// The 2-D reading: each cell's count divided by (the rows × the cell's area),
    /// for a rectangle and for a hexagon, so the cells have a volume of 1.
    #[test]
    fn a_density_over_two_dimensional_bins_has_a_volume_of_one() {
        let xs: Vec<f64> = (0..60).map(|i| ((i * 7) % 13) as f64 + 0.1 * i as f64).collect();
        let ys: Vec<f64> = (0..60).map(|i| ((i * 5) % 11) as f64 * 2.0 + 0.05 * i as f64).collect();
        let df = num("x", &xs).with_float("y", ys);

        let rect = super::bin2d_density(&df, "x", "y", None, BinCut::default(), Surface::Plane);
        assert!(rect.float_col(CELL_COUNT).is_none(), "the tally stayed beside the density");
        let volume: f64 = (0..rect.len()).map(|i| {
            let (w, h) = (col(&rect, CELL_END)[i] - col(&rect, CELL_START)[i],
                          col(&rect, CELL_UPPER)[i] - col(&rect, CELL_LOWER)[i]);
            col(&rect, FIELD_DENSITY)[i] * w * h
        }).sum();
        assert!((volume - 1.0).abs() < 1e-12, "the rectangles' volume is {volume}");

        // A hexagon drawn with half-extents (dx, dy) has an area of 3·dx·dy
        // (`marks::zone`), which is half of one unit of each lattice.
        let hex = BinSpec { tiling: Some("hex".into()), ..BinSpec::default() };
        let cells = super::bin2d_density(&df, "x", "y", Some(&hex), BinCut::default(), Surface::Plane);
        let volume: f64 = (0..cells.len()).map(|i| {
            col(&cells, FIELD_DENSITY)[i] * 3.0 * col(&cells, CELL_DX)[i] * col(&cells, CELL_DY)[i]
        }).sum();
        assert!((volume - 1.0).abs() < 1e-12, "the hexagons' volume is {volume}");
    }

    /// `stack(share = true)` fills every pile to exactly 1, whatever measured it.
    #[test]
    fn a_filled_pile_reaches_one_in_every_slot() {
        let df = DataFrame::new()
            .with_str("k", ["a", "a", "b", "b"].iter().map(|s| s.to_string()).collect())
            .with_str("g", ["x", "y", "x", "y"].iter().map(|s| s.to_string()).collect())
            .with_float("v", vec![3.0, 1.0, 5.0, 15.0]);
        let spec = StackSpec { share: Some(true), baseline: None };
        let out = apply(&df, &[Transform::Sum, Transform::Stack], "k", "v",
                        None, None, None, None, None, Some(&spec), Some("g"));
        let tops = col(&out, "v");
        let base = col(&out, "stack_base");
        // Each slot's tallest top is its pile's total, and every one of them is 1.
        for (t, b) in tops.iter().zip(base) {
            assert!(*t <= 1.0 + 1e-12, "a filled pile overshot 1: {t}");
            assert!(*b >= -1e-12 && *b < 1.0, "a foot left the unit interval: {b}");
        }
        let mut totals: Vec<f64> = tops.clone();
        totals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((totals[totals.len() - 1] - 1.0).abs() < 1e-12,
                "no pile reached 1: {tops:?}");
        // 3:1 and 5:15 are different compositions, so the filled bars differ —
        // a fill that ignored the values would put every boundary in one place.
        assert!(tops.iter().any(|t| (t - tops[0]).abs() > 1e-9),
                "every segment identical — the fill lost the composition: {tops:?}");
    }

    // -- aggregate family --------------------------------------------------

    #[test]
    fn sum_and_mean_group_y_by_x() {
        let df = cat_y(&["a", "b", "a", "b", "a"], &[1.0, 10.0, 2.0, 20.0, 3.0]);
        let s = aggregate(&df, "g", "y", AggFn::Sum);
        assert_eq!(s.str_col("g").unwrap(), &vec!["a".to_string(), "b".to_string()]);
        assert_eq!(col(&s, "y"), &vec![6.0, 30.0]); // a:1+2+3, b:10+20
        let m = aggregate(&df, "g", "y", AggFn::Mean);
        assert_eq!(col(&m, "y"), &vec![2.0, 15.0]); // a:6/3, b:30/2
    }

    #[test]
    fn median_averages_the_two_middles_on_an_even_count() {
        // The even-count midpoint is where a naive median goes wrong.
        let df = cat_y(&["a", "a", "a", "a"], &[10.0, 2.0, 8.0, 4.0]);
        // sorted 2,4,8,10 → (4+8)/2 = 6
        let out = aggregate(&df, "g", "y", AggFn::Median);
        assert_eq!(col(&out, "y"), &vec![6.0]);
    }

    #[test]
    fn median_of_an_odd_count_is_the_middle_value() {
        let df = cat_y(&["a", "a", "a"], &[7.0, 1.0, 5.0]);
        let out = aggregate(&df, "g", "y", AggFn::Median); // sorted 1,5,7 → 5
        assert_eq!(col(&out, "y"), &vec![5.0]);
    }

    #[test]
    fn max_and_min_pick_the_extremes_per_group() {
        let df = cat_y(&["a", "b", "a", "b"], &[3.0, -1.0, -5.0, 9.0]);
        assert_eq!(col(&aggregate(&df, "g", "y", AggFn::Max), "y"), &vec![3.0, 9.0]);
        assert_eq!(col(&aggregate(&df, "g", "y", AggFn::Min), "y"), &vec![-5.0, -1.0]);
    }

    /// One NaN in a keyed group must not poison the group's number: the keyless
    /// reading filters non-finite values, and Law 2 says the keyed readings do
    /// exactly the same. A group with nothing finite reduces to NaN, which no
    /// mark draws.
    #[test]
    fn a_non_finite_value_is_dropped_from_a_keyed_group_as_the_keyless_reading_drops_it() {
        let df = cat_y(
            &["a", "a", "b", "b"],
            &[2.0, f64::NAN, f64::NAN, f64::NAN],
        );
        let m = aggregate(&df, "g", "y", AggFn::Mean);
        assert_eq!(m.str_col("g").unwrap(), &vec!["a".to_string(), "b".to_string()]);
        let got = col(&m, "y");
        assert_eq!(got[0], 2.0, "the finite value alone is the group's mean");
        assert!(got[1].is_nan(), "a group with nothing finite reduces to NaN");
        // The numeric-x keying goes through the same reduction.
        let df = DataFrame::new()
            .with_float("x", vec![1.0, 1.0, 2.0])
            .with_float("y", vec![4.0, f64::INFINITY, 6.0]);
        let m = aggregate(&df, "x", "y", AggFn::Sum);
        assert_eq!(col(&m, "y"), &vec![4.0, 6.0]);
    }

    // -- smooth ------------------------------------------------------------

    #[test]
    fn smooth_evaluates_at_100_points_across_the_data_span() {
        let xs: Vec<f64> = (0..20).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|&x| x * x).collect();
        let out = smooth(&xy(&xs, &ys), "x", "y", DEFAULT_FIT_PLACES, None);
        let sx = col(&out, "x");
        assert_eq!(sx.len(), 100);
        assert!((sx[0] - 0.0).abs() < 1e-9 && (sx[99] - 19.0).abs() < 1e-9,
                "spans [min, max]");
    }

    #[test]
    fn smooth_of_a_straight_line_returns_that_line() {
        // The invariant that catches a broken LOESS: local *linear* regression
        // over globally collinear points reproduces the line exactly, at every
        // evaluation point including the one-sided boundaries.
        let xs: Vec<f64> = (0..30).map(|i| i as f64 * 0.5).collect();
        let ys: Vec<f64> = xs.iter().map(|&x| 2.0 * x + 1.0).collect();
        let out = smooth(&xy(&xs, &ys), "x", "y", DEFAULT_FIT_PLACES, None);
        let (sx, sy) = (col(&out, "x"), col(&out, "y"));
        for (&x, &y) in sx.iter().zip(sy.iter()) {
            assert!((y - (2.0 * x + 1.0)).abs() < 1e-6, "LOESS bent a line at x={x}: y={y}");
        }
    }

    /// A group `smooth` cannot be fitted to draws nothing, under the fit's own columns,
    /// for each reason [`no_fit`] gives: too few rows, one value of `x`, a written
    /// span too small. Its rows were returned unchanged, and drawn as the fit.
    #[test]
    fn smooth_draws_nothing_for_a_group_it_cannot_fit() {
        let none = |out: DataFrame, why: &str| {
            assert_eq!(out.len(), 0, "{why}: no rows");
            assert!(out.float_col("x").is_some() && out.float_col("y").is_some(), "{why}: its columns");
        };
        none(smooth(&xy(&[0.0, 1.0], &[0.0, 1.0]), "x", "y", DEFAULT_FIT_PLACES, None), "two rows");
        none(smooth(&xy(&[2.0, 2.0, 2.0, 2.0], &[1.0, 2.0, 3.0, 4.0]), "x", "y", DEFAULT_FIT_PLACES, None),
             "one value of x");
        let twelve: Vec<f64> = (0..12).map(|i| i as f64).collect();
        // R's window rounds down: 12 × 0.2 is 2 rows, 12 × 0.25 is 3.
        none(smooth(&xy(&twelve, &twelve), "x", "y", DEFAULT_FIT_PLACES, Some(0.2)), "a window of 2");
        assert_eq!(smooth(&xy(&twelve, &twelve), "x", "y", DEFAULT_FIT_PLACES, Some(0.25)).len(),
                   DEFAULT_FIT_PLACES, "a window of 3 is a fit");
        // The default never turns a group away once its rows are enough: three rows
        // are a window of 2 at 0.75, widened to 3.
        assert_eq!(smooth(&xy(&[0.0, 1.0, 2.0], &[0.0, 1.0, 4.0]), "x", "y", DEFAULT_FIT_PLACES, None).len(),
                   DEFAULT_FIT_PLACES, "three rows draw at the default span");
        assert_eq!(no_fit(&Transform::Smooth, &[0.0, 1.0], None), Some(NoFit::Rows));
        assert_eq!(no_fit(&Transform::Straight, &[5.4, 5.4, 5.4], None), Some(NoFit::OneX));
        assert_eq!(no_fit(&Transform::Smooth, &twelve, Some(0.15)), Some(NoFit::Window));
        assert_eq!(no_fit(&Transform::Straight, &twelve, Some(0.15)), None, "a line has no span");
    }

    // -- density -----------------------------------------------------------

    fn trapezoid(xs: &[f64], ys: &[f64]) -> f64 {
        xs.windows(2).zip(ys.windows(2))
            .map(|(x, y)| 0.5 * (y[0] + y[1]) * (x[1] - x[0]))
            .sum()
    }

    #[test]
    fn density_evaluates_at_256_non_negative_points() {
        let xs: Vec<f64> = (0..50).map(|i| (i as f64 * 0.3).sin() * 10.0 + 20.0).collect();
        let out = density(&num("x", &xs), "x", "d", None);
        assert_eq!(col(&out, "x").len(), 256);
        assert!(col(&out, "d").iter().all(|&d| d >= 0.0), "a density is never negative");
    }

    #[test]
    fn density_integrates_to_about_one() {
        // The defining property of a probability density. A KDE over ℝ integrates
        // to exactly 1; over the finite [min−3h, max+3h] grid it loses only the
        // far tails, so the trapezoid rule should land within a hair of 1.
        let xs: Vec<f64> = (0..80).map(|i| ((i * 37) % 50) as f64).collect();
        let out = density(&num("x", &xs), "x", "d", None);
        let area = trapezoid(col(&out, "x"), col(&out, "d"));
        assert!((area - 1.0).abs() < 0.03, "density integrated to {area}, expected ≈ 1");
    }

    #[test]
    fn density_integrates_to_one_over_a_stated_domain() {
        // Stated as the domain, the curve stops at both ends and is reflected there
        // (`kernel_density_at`): the mass its tails held past them comes back
        // inside, so it still integrates to 1, now within the stated domain.
        let xs: Vec<f64> = (0..80).map(|i| ((i * 37) % 50) as f64).collect();
        let stated = DensitySpec { support: (Some(0.0), Some(49.0)), ..Default::default() };
        let out = density(&num("x", &xs), "x", "d", Some(&stated));
        let ex = col(&out, "x");
        assert_eq!((ex[0], ex[ex.len() - 1]), (0.0, 49.0), "drawn within the stated domain");
        let area = trapezoid(ex, col(&out, "d"));
        assert!((area - 1.0).abs() < 0.03, "density integrated to {area}, expected ≈ 1");
    }

    /// **A stated end bounds the tails** (`estimate_span`): with no end stated a
    /// curve runs three bandwidths past its rows; a stated floor inside that reach
    /// is where it starts, and one beyond it changes nothing. The violin reads the
    /// same rule, slot by slot.
    #[test]
    fn a_stated_end_bounds_the_tails_and_nothing_else() {
        let xs: Vec<f64> = vec![3.0, 7.0, 8.0, 12.0, 30.0];
        let spec = |a: Option<f64>| DensitySpec { bandwidth: Some(2.0), support: (a, None), ..Default::default() };
        let ends = |a: Option<f64>| {
            let out = density(&num("x", &xs), "x", "d", Some(&spec(a)));
            let ex = col(&out, "x");
            (ex[0], ex[ex.len() - 1])
        };
        assert_eq!(ends(None), (3.0 - 6.0, 30.0 + 6.0), "three bandwidths past the rows");
        assert_eq!(ends(Some(0.0)), (0.0, 36.0), "a stated floor is where it starts");
        assert_eq!(ends(Some(-100.0)), (-3.0, 36.0), "a floor past the tails changes nothing");
        let v = density(&violin_frame(), "g", "v", Some(&DensitySpec {
            support: (Some(0.0), None), ..Default::default() }));
        let vals = v.float_col("v").unwrap();
        assert!(vals.iter().all(|&x| x >= 0.0), "no violin reaches below the floor");
    }

    /// **A stated floor is reflected, not cut** (`kernel_density_at`). Rows piled
    /// against zero spill half of their kernel below it; the mirror gives it back,
    /// so the estimate at the floor is higher than the leaking one, and nothing
    /// is drawn below it.
    #[test]
    fn a_stated_floor_reflects_the_estimate_instead_of_leaking_past_it() {
        let xs: Vec<f64> = vec![0.2, 0.5, 0.8, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0];
        let open = density(&num("x", &xs), "x", "d", None);
        let floored = DensitySpec { support: (Some(0.0), None), ..Default::default() };
        let held = density(&num("x", &xs), "x", "d", Some(&floored));
        assert!(col(&held, "x").iter().all(|&x| x >= 0.0), "nothing below the floor");
        let at = |out: &DataFrame, x: f64| -> f64 {
            let (ex, d) = (col(out, "x"), col(out, "d"));
            let k = ex.iter().position(|&v| v >= x).unwrap();
            d[k]
        };
        assert!(at(&held, 0.2) > at(&open, 0.2) * 1.3,
                "the floor gives back what leaked: {} vs {}", at(&held, 0.2), at(&open, 0.2));
    }

    // ---------------------------------------------------------------------
    // density in two dimensions — the field, the contour, the cells
    //
    // Pinned by properties a *correct* implementation must have, on the same
    // principle as the 1-D estimators above: a field integrates to one, a ring
    // closes, a mesh tiles. A test that echoed today's vertex floats would pass a
    // wrong rewrite just as happily.
    // ---------------------------------------------------------------------

    /// Two well-separated Gaussian-ish blobs — the shape that makes a contour worth
    /// drawing, and the one case where a level encloses more than one ring.
    fn two_modes() -> DataFrame {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for i in 0..60 {
            let t = i as f64;
            xs.push(2.0 + (t * 0.7).sin());
            ys.push(2.0 + (t * 1.3).cos());
            xs.push(12.0 + (t * 0.9).cos());
            ys.push(12.0 + (t * 1.1).sin());
        }
        xy(&xs, &ys)
    }

    #[test]
    fn a_field_integrates_to_about_one() {
        // The defining property of a *density* in two dimensions, and the reason the
        // estimate is normalized at all: `color(density)` has to be a number in the
        // two columns' own units. Summing the cell values times the cell area is the
        // 2-D counterpart of the trapezoid check on the curve.
        let df = two_modes();
        let cells = density2d_cells(&df, "x", "y", None);
        let v = col(&cells, FIELD_DENSITY);
        let (s, e) = (col(&cells, CELL_START), col(&cells, CELL_END));
        let (lo, hi) = (col(&cells, CELL_LOWER), col(&cells, CELL_UPPER));
        let mass: f64 = (0..v.len())
            .map(|i| v[i] * (e[i] - s[i]) * (hi[i] - lo[i]))
            .sum();
        assert!((mass - 1.0).abs() < 0.05, "the field integrated to {mass}, expected ≈ 1");
    }

    #[test]
    fn the_fields_cells_tile_the_plane_with_no_gap_and_no_overlap() {
        // A mesh is only a mesh if the cells meet. Each row of the grid must hand its
        // right edge to the next cell's left edge exactly — which is also what makes
        // the emitted rectangles seamless on the page instead of hairline-striped.
        let cells = density2d_cells(&two_modes(), "x", "y", None);
        let (s, e) = (col(&cells, CELL_START), col(&cells, CELL_END));
        let (lo, hi) = (col(&cells, CELL_LOWER), col(&cells, CELL_UPPER));
        let width = DEFAULT_FIELD_PLACES - 1;
        assert_eq!(cells.len(), width * width, "one row per cell of the grid");
        for i in 0..cells.len() {
            // Not the last in its row: the next cell continues from this one's edge.
            if (i + 1) % width != 0 {
                assert!((e[i] - s[i + 1]).abs() < 1e-9, "gap in x at cell {i}");
                assert!((lo[i] - lo[i + 1]).abs() < 1e-9, "row {i} is not level");
            }
            // The cell one row up starts where this one's top edge is.
            if i + width < cells.len() {
                assert!((hi[i] - lo[i + width]).abs() < 1e-9, "gap in y at cell {i}");
            }
            assert!(e[i] > s[i] && hi[i] > lo[i], "cell {i} has no area");
        }
    }

    #[test]
    fn a_contour_traces_as_many_levels_as_were_asked_for() {
        // The `levels` knob, and the reason the cutpoints are fractions of the *peak*
        // rather than pretty numbers: every level then encloses something, so asking
        // for four gives four and not "four unless one missed the data".
        for want in [1_usize, 4, 9] {
            let spec = DensitySpec { levels: Some(want), ..Default::default() };
            let out = density2d_contour(&two_modes(), "x", "y", Some(&spec));
            let mut seen: Vec<f64> = col(&out, FIELD_LEVEL).to_vec();
            seen.sort_by(|a, b| a.partial_cmp(b).unwrap());
            seen.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
            assert_eq!(seen.len(), want, "asked for {want} levels, traced {}", seen.len());
        }
    }

    #[test]
    fn every_contour_ring_closes_on_itself() {
        // A traced iso-line of a field whose grid reaches past the data on every side
        // never runs off the edge, so each walk must come back to where it began.
        // This is what `chain`'s exact-bit endpoint matching buys: joined on an
        // epsilon, rings fray into open arcs instead.
        let out = density2d_contour(&two_modes(), "x", "y", None);
        let ring = col(&out, FIELD_RING);
        let (xs, ys) = (col(&out, "x"), col(&out, "y"));
        let mut start = 0;
        let mut rings = 0;
        for i in 0..=ring.len() {
            if i == ring.len() || (i > start && ring[i] != ring[start]) {
                let last = i - 1;
                assert!(
                    (xs[start] - xs[last]).abs() < 1e-9 && (ys[start] - ys[last]).abs() < 1e-9,
                    "ring {} runs from ({}, {}) to ({}, {}) without closing",
                    ring[start], xs[start], ys[start], xs[last], ys[last],
                );
                assert!(last - start >= 3, "ring {} has too few vertices to enclose anything", ring[start]);
                rings += 1;
                start = i;
            }
        }
        assert!(rings >= crate::ir::DEFAULT_LEVELS, "expected at least one ring per level, got {rings}");
    }

    #[test]
    fn one_level_over_two_modes_is_two_rings_which_is_why_the_ring_column_exists() {
        // The claim `FIELD_RING` is *for*. Two separated modes share every level, so
        // splitting the stroke by level alone would join the two rings with a segment
        // straight across the empty valley between them. At least one level must
        // therefore carry more than one ring.
        let out = density2d_contour(&two_modes(), "x", "y", None);
        let (level, ring) = (col(&out, FIELD_LEVEL), col(&out, FIELD_RING));
        let mut worst = 0;
        for i in 0..level.len() {
            let rings: std::collections::HashSet<u64> = (0..level.len())
                .filter(|&j| (level[j] - level[i]).abs() < 1e-12)
                .map(|j| ring[j].to_bits())
                .collect();
            worst = worst.max(rings.len());
        }
        assert!(worst >= 2, "no level enclosed two modes separately; ring is doing nothing");
    }

    #[test]
    fn a_contour_ring_is_not_in_x_order_which_is_why_a_line_cannot_draw_it() {
        // The finding that sent the contour to `path` instead of `line`. A ring
        // doubles back in x by construction, so the sorted order `write_line` imposes
        // is *not* the traversal order — sorting it would replace the ring with a
        // zigzag between its two halves.
        let out = density2d_contour(&two_modes(), "x", "y", None);
        let (xs, ring) = (col(&out, "x"), col(&out, FIELD_RING));
        let first: Vec<f64> = (0..xs.len()).filter(|&i| ring[i] == ring[0]).map(|i| xs[i]).collect();
        let mut sorted = first.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_ne!(first, sorted, "a ring that is already in x order is not a ring");
        // And it really does turn back: some vertex is left of its predecessor.
        assert!(first.windows(2).any(|w| w[1] < w[0]), "the ring never doubles back");
    }

    #[test]
    fn a_group_split_contours_each_category_and_never_joins_two_of_them() {
        // `group` runs the whole estimate per category, which is the split every
        // statistic in `apply` gets for free and this reading had to be given (it is
        // dispatched by the mark, so it never passes through `apply`). Two claims: the
        // group column survives onto the output — without it the mark writer finds no
        // series and silently draws nothing — and each group is numbered from one, so
        // the mark's run-based split cannot weld one group's ring to another's.
        let mut df = two_modes();
        let n = df.len();
        let tag: Vec<String> = (0..n).map(|i| if i % 2 == 0 { "a".into() } else { "b".into() }).collect();
        df = df.with_str("g", tag);

        let split = by_group(&df, Some("g"), |sub| density2d_contour(sub, "x", "y", None));
        let groups = split.str_col("g").expect("the group column rides onto the output");
        assert!(groups.iter().any(|g| g == "a") && groups.iter().any(|g| g == "b"),
            "both groups are present");

        // Inside each group the rings are contiguous runs, so a run never spans two
        // groups — the property the renderer's split depends on.
        let ring = col(&split, FIELD_RING);
        for i in 1..ring.len() {
            if groups[i] != groups[i - 1] {
                assert_ne!(ring[i], ring[i - 1],
                    "a run of one ring id must not straddle the group boundary at {i}");
            }
        }
        // And each group restarts its numbering, which is what makes that safe.
        assert_eq!(ring[0], 1.0, "the first group's first ring is ring 1");
    }

    #[test]
    fn a_smoother_field_spreads_its_contours_wider() {
        // `adjust` is the knob that reaches the 2-D reading, and more smoothing means
        // a broader estimate — so the outermost ring must enclose more of the plane.
        let span = |adjust: Option<f64>| {
            let spec = DensitySpec { adjust, ..Default::default() };
            let out = density2d_contour(&two_modes(), "x", "y", Some(&spec));
            let xs = col(&out, "x");
            xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - xs.iter().copied().fold(f64::INFINITY, f64::min)
        };
        assert!(span(Some(2.0)) > span(Some(0.5)),
            "a wider bandwidth must give wider contours");
    }

    #[test]
    fn density_survives_tied_data_with_a_zero_iqr() {
        // Most values identical, a few outliers: the interquartile range is zero
        // while the data plainly has spread. The bandwidth must not collapse to a
        // spike, or the estimate integrates to nothing.
        let mut xs = vec![5.0; 40];
        xs.extend([80.0, 82.0, 85.0, 88.0]);
        let out = density(&num("x", &xs), "x", "d", None);
        let area = trapezoid(col(&out, "x"), col(&out, "d"));
        assert!((area - 1.0).abs() < 0.05, "zero-IQR density integrated to {area}");
    }

    #[test]
    fn density_refuses_a_categorical_column() {
        // A category with **no measure beside it** is still nothing to estimate
        // along. What changed with the violin is only that a measure makes it the
        // slot reading; a bare categorical key is the same empty answer it always
        // was, refused upstream by `check_distribution_axis`.
        let df = DataFrame::new().with_str("x", vec!["a".into(), "b".into()]);
        assert!(density(&df, "x", "d", None).is_empty());
    }

    // -- the violin: the slot reading of `density` (spec §5) -------------------

    /// Three groups of very different size and spread, so both readings of
    /// `compare` have something to disagree about.
    fn violin_frame() -> DataFrame {
        let mut cats: Vec<String> = Vec::new();
        let mut vals: Vec<f64> = Vec::new();
        for (g, n) in [("a", 40usize), ("b", 10), ("c", 4)] {
            for i in 0..n {
                cats.push(g.to_string());
                vals.push(i as f64);
            }
        }
        DataFrame::new().with_str("g", cats).with_float("v", vals)
    }

    fn violin(spec: Option<&DensitySpec>) -> DataFrame {
        density(&violin_frame(), "g", "v", spec)
    }

    #[test]
    fn a_violin_is_one_block_of_samples_per_category() {
        let out = violin(None);
        // Three groups, each traced from the same number of points, and the slot
        // column survives so the renderer knows which slot each block stands in.
        assert_eq!(out.len(), 3 * SLOT_SAMPLES);
        let keys = out.str_col("g").expect("the slot column");
        assert_eq!(keys[0], "a");
        assert_eq!(keys[SLOT_SAMPLES], "b");
        assert_eq!(keys[2 * SLOT_SAMPLES], "c");
        // Blocks are contiguous and ascending in the measure — the renderer traces
        // the outline in emission order and would fold it over otherwise.
        let vs = col(&out, "v");
        assert!(vs[..SLOT_SAMPLES].windows(2).all(|w| w[1] > w[0]),
                "each block must ascend along the measure");
    }

    #[test]
    fn a_violin_leaves_its_widths_unnormalized() {
        // The renderer divides by the frame maximum, so what arrives here is a
        // density in the measure's own reciprocal units, not a fraction. Pinning
        // this keeps the normalization in exactly one place: were the transform to
        // scale to [0, 1] as well, a split violin would be rescaled per color and
        // two unequal groups would come out looking alike.
        let out = violin(None);
        let w = col(&out, SLOT_WIDTH);
        assert!(w.iter().all(|&v| v >= 0.0), "a density is never negative");
        assert!(w.iter().cloned().fold(f64::NEG_INFINITY, f64::max) != 1.0,
                "widths must not arrive pre-scaled to a maximum of 1");
    }

    #[test]
    fn compare_count_weights_each_violin_by_its_group_size() {
        // The default. Group `a` has ten times `c`'s rows over a wider spread, so
        // its estimate carries ten times the mass — the ratio of the *areas*, which
        // is what the reading promises. Areas rather than peaks, since the peak also
        // moves with the spread.
        let area = |out: &DataFrame, block: usize| -> f64 {
            let w = out.float_col(SLOT_WIDTH).unwrap();
            let v = out.float_col("v").unwrap();
            let lo = block * SLOT_SAMPLES;
            let step = v[lo + 1] - v[lo];
            w[lo..lo + SLOT_SAMPLES].iter().sum::<f64>() * step
        };
        let counted = violin(None);
        let (a, c) = (area(&counted, 0), area(&counted, 2));
        assert!((a / c - 10.0).abs() < 0.05,
                "areas should be proportional to 40:4 rows, got {a} and {c}");

        // `compare = "shape"` is the same three estimates with the weight taken
        // back off: every violin integrates to 1, so every area is equal.
        let spec = DensitySpec { compare: Some("shape".into()), ..Default::default() };
        let shaped = violin(Some(&spec));
        let (a, c) = (area(&shaped, 0), area(&shaped, 2));
        assert!((a - c).abs() < 0.02, "shapes should be equal in area, got {a} and {c}");
    }

    #[test]
    fn a_violin_drops_a_group_too_small_to_estimate() {
        // One row is not a spread, and a kernel over it is a spike asserting a
        // precision the data does not have. Dropped rather than drawn — the silence
        // `density` already keeps on an empty frame, not a silent *substitution*.
        let df = DataFrame::new()
            .with_str("g", vec!["a".into(), "a".into(), "a".into(), "lone".into()])
            .with_float("v", vec![1.0, 2.0, 3.0, 9.0]);
        let out = density(&df, "g", "v", None);
        assert_eq!(out.len(), SLOT_SAMPLES);
        assert!(out.str_col("g").unwrap().iter().all(|k| k == "a"));
    }

    #[test]
    fn density_bandwidth_sets_an_absolute_scale() {
        // An explicit bandwidth replaces Silverman's choice outright. The grid
        // runs [min − 3h, max + 3h], so with h pinned to 4 on data spanning
        // 0..=39 the ends are exactly −12 and 51 — a direct read on the bandwidth.
        let xs: Vec<f64> = (0..40).map(|i| i as f64).collect();
        let spec = DensitySpec { adjust: None, bandwidth: Some(4.0), levels: None , compare: None, reach: None, places: None, support: (None, None) };
        let out = density(&num("x", &xs), "x", "d", Some(&spec));
        let ex = col(&out, "x");
        assert!((ex[0] - (0.0 - 12.0)).abs() < 1e-9, "grid starts at min − 3·bandwidth");
        assert!((ex[255] - (39.0 + 12.0)).abs() < 1e-9, "grid ends at max + 3·bandwidth");
    }

    #[test]
    fn density_adjust_scales_the_automatic_bandwidth() {
        // `adjust` multiplies whatever Silverman picks: 2× widens the [min−3h,
        // max+3h] grid, 0.5× narrows it, both against the un-adjusted default. The
        // exact bandwidth is data-dependent, so assert the ordering, not a value.
        // A longer smoothing flattens the peaks, a shorter one sharpens them, so
        // the tallest value of the estimate orders the three.
        let xs: Vec<f64> = (0..60).map(|i| (i as f64 * 0.5).cos() * 8.0 + 25.0).collect();
        let peak = |spec: Option<&DensitySpec>| {
            let out = density(&num("x", &xs), "x", "d", spec);
            col(&out, "d").iter().copied().fold(0.0_f64, f64::max)
        };
        let auto     = peak(None);
        let wider    = peak(Some(&DensitySpec { adjust: Some(2.0), bandwidth: None, levels: None , compare: None, reach: None, places: None, support: (None, None) }));
        let narrower = peak(Some(&DensitySpec { adjust: Some(0.5), bandwidth: None, levels: None , compare: None, reach: None, places: None, support: (None, None) }));
        assert!(wider < auto,    "adjust = 2 flattens the peaks ({wider} vs {auto})");
        assert!(narrower > auto, "adjust = 0.5 sharpens them ({narrower} vs {auto})");
    }

    // -- one smoothing per layer (`Smoothing`, spec §5) ------------------------

    /// Each group's own bandwidth is asked of exactly the rows it will be estimated
    /// from, in both one-dimensional readings, and the shared one is their mean.
    #[test]
    fn a_density_layer_shares_the_mean_of_its_groups_own_bandwidths() {
        let own = |n: usize| bandwidth(&(0..n).map(|i| i as f64).collect::<Vec<_>>(), 1, None);
        let expected = vec![own(40), own(10), own(4)];
        assert!(expected[0] > expected[1] && expected[1] > expected[2], "the groups must disagree");

        // The slot reading, a: 0..40, b: 0..10, c: 0..4: one estimate per category,
        // and a `color` on the same column splits nothing further.
        let df = violin_frame();
        assert_eq!(density_own_bandwidths(&df, "g", "v", &[]), expected);
        assert_eq!(density_own_bandwidths(&df, "g", "v", &["g"]), expected);

        // The curve reading split by a column: one estimate per group.
        let curve = DataFrame::new()
            .with_float("x", col(&df, "v").clone())
            .with_str("k", df.str_col("g").unwrap().clone());
        assert_eq!(density_own_bandwidths(&curve, "x", "d", &["k"]), expected);
        assert_eq!(density_own_bandwidths(&curve, "x", "d", &[]), vec![bandwidth(col(&df, "v"), 1, None)],
                   "unsplit, the curve is one group");

        // The mean, scaled by `adjust`.
        let mean = expected.iter().sum::<f64>() / 3.0;
        assert_eq!(shared_bandwidth(&expected, None), Some(mean));
        assert_eq!(shared_bandwidth(&expected, Some(2.0)), Some(2.0 * mean));
        assert_eq!(shared_bandwidth(&[], None), None, "no group, nothing to share");
    }

    /// A group with no spread has no bandwidth to give: one row, or rows all at one
    /// value. Counting Silverman's floor would pull the shared length toward the
    /// needle the sharing exists to prevent.
    #[test]
    fn a_group_with_no_spread_gives_no_bandwidth_to_the_mean() {
        let df = DataFrame::new()
            .with_str("g", ["a", "a", "a", "a", "b", "c", "c", "c"].iter().map(|s| s.to_string()).collect())
            .with_float("v", vec![1.0, 2.0, 4.0, 8.0, 5.0, 3.0, 3.0, 3.0]);
        assert_eq!(density_own_bandwidths(&df, "g", "v", &[]),
                   vec![bandwidth(&[1.0, 2.0, 4.0, 8.0], 1, None)]);
    }

    /// One group keeps the bandwidth it chose alone to the bit, so a plot that
    /// splits nothing draws exactly what it drew before any sharing existed: the
    /// shared length handed down as a stated bandwidth, `adjust` inside it, lands
    /// where the automatic path lands.
    #[test]
    fn a_lone_group_draws_at_its_own_bandwidth_to_the_bit() {
        let xs: Vec<f64> = (0..60).map(|i| (i as f64 * 0.5).cos() * 8.0 + 25.0).collect();
        let df = num("x", &xs);
        for adjust in [None, Some(2.0), Some(0.5)] {
            let h = shared_bandwidth(&density_own_bandwidths(&df, "x", "d", &[]), adjust).unwrap();
            let automatic = density(&df, "x", "d", Some(&DensitySpec { adjust, ..Default::default() }));
            let shared = density(&df, "x", "d", Some(&DensitySpec { bandwidth: Some(h), ..Default::default() }));
            assert_eq!(col(&automatic, "x"), col(&shared, "x"), "adjust {adjust:?}");
            assert_eq!(col(&automatic, "d"), col(&shared, "d"), "adjust {adjust:?}");
        }

        // The field, on both axes.
        let (hx, hy) = density2d_own_bandwidths(&two_modes(), "x", "y", &[], Surface::Plane);
        let smoothing = Smoothing { x: shared_bandwidth(&hx, None), y: shared_bandwidth(&hy, None) };
        let automatic = density2d_cells(&two_modes(), "x", "y", None);
        let shared = super::density2d_cells(&two_modes(), "x", "y", None, smoothing, Surface::Plane);
        assert_eq!(col(&automatic, FIELD_DENSITY), col(&shared, FIELD_DENSITY));
    }

    /// The field's groups share one length on each axis, so two groups with the same
    /// shape draw the same field whatever their row counts: here the second group is
    /// the first with every row written twice, which on its own would choose a
    /// bandwidth 2^(−1/6) as long, and a sharper field.
    #[test]
    fn a_field_split_by_a_column_is_smoothed_alike_in_every_group() {
        let one = two_modes();
        let (xs, ys) = (col(&one, "x").clone(), col(&one, "y").clone());
        let twice = |v: &[f64]| [v, v].concat();
        let df = DataFrame::new()
            .with_float("x", [xs.clone(), twice(&xs)].concat())
            .with_float("y", [ys.clone(), twice(&ys)].concat())
            .with_str("g", [vec!["once".to_string(); xs.len()], vec!["twice".to_string(); 2 * xs.len()]].concat());

        let (hx, hy) = density2d_own_bandwidths(&df, "x", "y", &["g"], Surface::Plane);
        assert_eq!((hx.len(), hy.len()), (2, 2), "one bandwidth per group on each axis");
        assert!(hx[1] < hx[0] && hy[1] < hy[0], "alone, the doubled group would smooth less");

        let smoothing = Smoothing { x: shared_bandwidth(&hx, None), y: shared_bandwidth(&hy, None) };
        let field = |g: &str| super::density2d_cells(&df.filter_str_eq("g", g), "x", "y", None, smoothing, Surface::Plane);
        let (a, b) = (field("once"), field("twice"));
        for (p, q) in col(&a, FIELD_DENSITY).iter().zip(col(&b, FIELD_DENSITY)) {
            assert!((p - q).abs() <= 1e-12 * p.abs().max(1.0), "the two fields must agree: {p} vs {q}");
        }
    }

    // -- range -------------------------------------------------------------

    #[test]
    fn range_emits_low_then_high_per_group() {
        // Two rows per group — low first, high second — groups in first-seen
        // order. This is the pairing `write_interval` reconstructs.
        let df = DataFrame::new()
            .with_str("g", ["a", "a", "a", "b", "b"].iter().map(|s| s.to_string()).collect())
            .with_float("v", vec![3.0, 1.0, 2.0, 9.0, 5.0]);
        let out = range(&df, "g", "v", None);
        assert_eq!(out.str_col("g").unwrap(), &["a", "a", "b", "b"]);
        assert_eq!(out.float_col("v").unwrap(), &[1.0, 3.0, 5.0, 9.0]);
    }

    #[test]
    fn range_over_numeric_x_sorts_ascending() {
        let df = DataFrame::new()
            .with_float("x", vec![2.0, 2.0, 1.0, 1.0])
            .with_float("v", vec![8.0, 4.0, 30.0, 10.0]);
        let out = range(&df, "x", "v", None);
        assert_eq!(out.float_col("x").unwrap(), &[1.0, 1.0, 2.0, 2.0]);
        assert_eq!(out.float_col("v").unwrap(), &[10.0, 30.0, 4.0, 8.0]);
    }

    #[test]
    fn bare_range_is_the_extremes_by_both_paths() {
        // `range_pair` shortcuts the default pair to a fold, on the claim that a
        // type-7 quantile at p = 0 and p = 1 *is* the minimum and the maximum.
        // If that ever stops holding, the shortcut becomes a second opinion and
        // bare `range` quietly disagrees with `range(0, 1)` — the two-copies
        // failure the second renderer died of, one function down. This is what
        // holds them together, and it is why the parameter could be added
        // without touching what bare `range` draws.
        for vals in [
            vec![3.0, 1.0, 2.0],
            vec![9.0, 5.0],
            vec![42.0],
            vec![1.0, 1.0, 1.0],
            (1..=10).map(|i| i as f64).collect::<Vec<_>>(),
        ] {
            let mut s = vals.clone();
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            assert_eq!(
                range_pair(&vals, None),
                (quantile_sorted(&s, 0.0), quantile_sorted(&s, 1.0)),
                "bare range disagreed with range(0, 1) on {vals:?}"
            );
        }
    }

    #[test]
    fn range_takes_a_quantile_band() {
        // 1..=10 by type 7: Q1 = 3.25 and Q3 = 7.75 — the numbers R's
        // `quantile()` gives, so a reader can reproduce the band by hand.
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 10])
            .with_float("v", (1..=10).map(|i| i as f64).collect());
        let spec = RangeSpec { low: Some(0.25), high: Some(0.75) };
        let out = range(&df, "g", "v", Some(&spec));
        assert_eq!(out.float_col("v").unwrap(), &[3.25, 7.75]);
    }

    #[test]
    fn the_band_and_the_box_body_agree() {
        // `interval * range(0.25, 0.75)` *is* the box's body, so the two must
        // report the same quartiles. They share `quantile_sorted`; this says so
        // out loud, because sharing it is a choice a later edit could undo.
        let vals: Vec<f64> = vec![2.0, 7.0, 1.0, 9.0, 4.0, 6.0, 3.0];
        let st = box_stat(&vals, true);
        let spec = RangeSpec { low: Some(0.25), high: Some(0.75) };
        assert_eq!(range_pair(&vals, Some(&spec)), (st.q1, st.q3));
    }

    #[test]
    fn one_sided_range_defaults_the_other_end() {
        // An unset side is that side's extreme, which is what makes bare `range`
        // the degenerate case of the parameterized one rather than a rule beside
        // it. Type 7 at p = 0.9 over 1..=10 is 9.1.
        let vals: Vec<f64> = (1..=10).map(|i| i as f64).collect();
        let (lo, hi) = range_pair(&vals, Some(&RangeSpec { low: None, high: Some(0.9) }));
        assert_eq!(lo, 1.0);
        assert!((hi - 9.1).abs() < 1e-12, "expected 9.1, got {hi}");
    }

    /// **The two classes have to nest, and this is what says so.**
    ///
    /// `line` asks `is_value_statistic` whether connecting its rows in x order
    /// was intended, and every reduction leaves one value per x, so a reduction
    /// that is not a value statistic is a member of a class behaving unlike its
    /// siblings. That is exactly what happened: `quantile` joined the
    /// aggregation family, `line` kept a written-out copy of the list, and
    /// `line * quantile(0.9)` warned about a zigzag it cannot draw. The copy is
    /// gone; this keeps the two definitions from drifting apart again.
    #[test]
    fn every_reduction_is_also_a_value_statistic() {
        for t in crate::legality::USER_TRANSFORMS {
            if is_reduction(&t) {
                assert!(
                    is_value_statistic(&t),
                    "{t:?} reduces a column but is not a value statistic, so `line` \
                     will warn about a zigzag it cannot draw"
                );
            }
        }
    }

    #[test]
    fn deviation_is_the_mean_plus_and_minus_k_standard_deviations() {
        // 2,4,4,4,5,5,7,9: mean 5, sample sd 2.138... (n−1). The band is
        // mean ± k·sd, and the center is the mean whatever k is.
        let vals = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let sd = (vals.iter().map(|v| (v - 5.0f64).powi(2)).sum::<f64>() / 7.0).sqrt();
        let (lo, hi, c) = sd_band_of(&vals, 1.0);
        assert!((c - 5.0).abs() < 1e-12);
        assert!((lo - (5.0 - sd)).abs() < 1e-12);
        assert!((hi - (5.0 + sd)).abs() < 1e-12);
        // The multiplier scales the half-width and moves nothing else.
        let (lo2, hi2, c2) = sd_band_of(&vals, 2.0);
        assert!((c2 - c).abs() < 1e-12);
        assert!((hi2 - c) - 2.0 * (hi - c) < 1e-12);
        assert!((c - lo2) - 2.0 * (c - lo) < 1e-12);
    }

    #[test]
    fn a_group_of_one_has_no_spread_and_collapses_to_a_point() {
        // The sample sd of one value is undefined, and a band of width NaN would
        // quietly drop the group out of the axis domain. `confidence` collapses
        // there for the same reason, so `deviation` matches it.
        let (lo, hi, c) = sd_band_of(&[7.0], 1.0);
        assert_eq!((lo, hi, c), (7.0, 7.0, 7.0));
    }

    #[test]
    fn standard_error_is_the_spread_over_root_n_and_confidence_is_t_times_it() {
        // 2,4,4,4,5,5,7,9: mean 5, sample sd √(32/7), n 8, so one standard error
        // is sd/√8. `confidence` multiplies that same number by Student's t at 7
        // degrees (2.3646 at 95%), so the two are one formula apart, not two.
        let vals = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let se = (32.0f64 / 7.0).sqrt() / 8.0f64.sqrt();
        let (lo, hi, c) = se_band_of(&vals, 1.0);
        assert!((c - 5.0).abs() < 1e-12);
        assert!((hi - c - se).abs() < 1e-12 && (c - lo - se).abs() < 1e-12);
        let (lo2, hi2, _) = se_band_of(&vals, 2.0);
        assert!((hi2 - c - 2.0 * se).abs() < 1e-12 && (c - lo2 - 2.0 * se).abs() < 1e-12);
        let (_, ci_hi, _) = ci_of(&vals, 0.95);
        let t = (ci_hi - c) / se;
        assert!((t - 2.3646).abs() < 1e-3, "confidence is t·se with t = {t}");
        // A group of one collapses to its value, as its two neighbors do.
        assert_eq!(se_band_of(&[7.0], 1.0), (7.0, 7.0, 7.0));
    }

    #[test]
    fn a_cell_takes_the_same_standard_error_band_as_a_slot() {
        // Law 2 for the third centered pair: the cube's whisker and the panel's
        // report one band, from one function.
        let vals: Vec<f64> = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let df = DataFrame::new()
            .with_str("a", vec!["p".to_string(); 8])
            .with_str("b", vec!["q".to_string(); 8])
            .with_float("v", vals.clone());
        let spec = DeviationSpec { multiplier: Some(2.0) };
        let out = pairs2d(&df, "a", "b", "v", &Transform::StandardError, None, None, None, Some(&spec));
        let (lo, hi, _) = se_band_of(&vals, 2.0);
        assert_eq!(out.float_col("v").unwrap(), &[lo, hi]);
        let slot = DataFrame::new()
            .with_str("a", vec!["p".to_string(); 8])
            .with_float("v", vals.clone());
        let one = standard_error(&slot, "a", "v", Some(&spec));
        assert_eq!(one.float_col("v").unwrap(), &[lo, hi]);
    }

    #[test]
    fn quantile_at_the_three_plain_points_is_those_plain_atoms() {
        // The Assumption at p = 0, 0.5 and 1 tells a reader to write `min`,
        // `median` and `max` instead. That direction is only honest if the
        // numbers actually agree, and they have to agree on an even-length group
        // too, where the median interpolates. This is what makes the message true.
        for vals in [
            vec![3.0, 1.0, 4.0, 1.0, 5.0],           // odd
            vec![3.0, 1.0, 4.0, 1.0, 5.0, 9.0],      // even, so the median averages
        ] {
            let mut a = vals.clone();
            let mut b = vals.clone();
            assert_eq!(AggFn::Quantile(0.0).reduce(&mut a), AggFn::Min.reduce(&mut b));
            let (mut a, mut b) = (vals.clone(), vals.clone());
            assert_eq!(AggFn::Quantile(0.5).reduce(&mut a), AggFn::Median.reduce(&mut b));
            let (mut a, mut b) = (vals.clone(), vals.clone());
            assert_eq!(AggFn::Quantile(1.0).reduce(&mut a), AggFn::Max.reduce(&mut b));
        }
    }

    #[test]
    fn quantile_reduces_a_group_by_type_seven() {
        // 1..=10 at p = 0.9 is 9.1, the number R's `quantile()` returns, and the
        // same `quantile_sorted` the box and the band call.
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 10])
            .with_float("v", (1..=10).map(|i| i as f64).collect());
        let spec = QuantileSpec { p: Some(0.9) };
        let out = aggregate(&df, "g", "v", AggFn::Quantile(quantile_p(Some(&spec))));
        let got = out.float_col("v").unwrap()[0];
        assert!((got - 9.1).abs() < 1e-12, "expected 9.1, got {got}");
    }

    #[test]
    fn a_cell_takes_the_same_spread_band_as_a_slot() {
        // Law 2 again, for the second pair transform: one key or two is a fact
        // about the mark, never about what `deviation` means.
        let vals: Vec<f64> = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let df = DataFrame::new()
            .with_str("a", vec!["p".to_string(); 8])
            .with_str("b", vec!["q".to_string(); 8])
            .with_float("v", vals.clone());
        let spec = DeviationSpec { multiplier: Some(2.0) };
        let out = pairs2d(&df, "a", "b", "v", &Transform::Deviation, None, None, None, Some(&spec));
        let (lo, hi, _) = sd_band_of(&vals, 2.0);
        assert_eq!(out.float_col("v").unwrap(), &[lo, hi]);
    }

    #[test]
    fn a_cell_takes_the_same_band_as_a_slot() {
        // Law 2: how many keys a mark has is a fact about the mark, never about
        // what `range` means. Both readings call `range_pair`, so the cube's
        // whisker and the panel's report one band.
        let df = DataFrame::new()
            .with_str("a", vec!["p".to_string(); 10])
            .with_str("b", vec!["q".to_string(); 10])
            .with_float("v", (1..=10).map(|i| i as f64).collect());
        let spec = RangeSpec { low: Some(0.25), high: Some(0.75) };
        let out = pairs2d(&df, "a", "b", "v", &Transform::Range, None, None, Some(&spec), None);
        assert_eq!(out.float_col("v").unwrap(), &[3.25, 7.75]);
    }

    /// **A floor of numbers groups by each exact place** (ruled 2026-12-12): the
    /// pair is computed over the rows that share a point, and the key columns come
    /// back as numbers, a date keeping its unit.
    #[test]
    fn pairs2d_groups_a_floor_of_numbers_by_each_place() {
        let df = DataFrame::new()
            .with_float("a", vec![1.0, 1.0, 2.0, 2.0, -0.0, 0.0])
            .with_time("d", vec![0.0, 0.0, 86_400.0, 86_400.0, 0.0, 0.0], crate::time::TimeUnit::Day)
            .with_float("v", vec![4.0, 7.0, 5.0, 6.0, 1.0, 3.0]);
        let out = pairs2d(&df, "a", "d", "v", &Transform::Range, None, None, None, None);
        assert_eq!(out.float_col("a").unwrap(), &vec![1.0, 1.0, 2.0, 2.0, 0.0, 0.0],
            "three places, a low and a high row each, `-0.0` and `0.0` one place");
        assert_eq!(out.float_col("v").map(Vec::len), Some(6));
        assert!(out.time_unit("d").is_some(), "the date keeps its unit");
    }

    #[test]
    fn bounds_reshapes_precomputed_columns_without_reducing() {
        // The non-computing counterpart to `range`: each input row (x, lo, hi)
        // becomes two rows — the low then the high in out_field — one pair per
        // row, in input order, with nothing grouped or reduced.
        let df = DataFrame::new()
            .with_float("x", vec![1.0, 2.0, 3.0])
            .with_float("lo", vec![10.0, 20.0, 30.0])
            .with_float("hi", vec![15.0, 25.0, 35.0]);
        let spec = BoundsSpec { lower: Some("lo".into()), upper: Some("hi".into()), ..Default::default() };
        let out = bounds(&df, "x", "y", Some(&spec));
        assert_eq!(out.float_col("y").unwrap(), &[10.0, 15.0, 20.0, 25.0, 30.0, 35.0]);
        assert_eq!(out.float_col("x").unwrap(), &[1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
    }

    #[test]
    fn bounds_carries_each_rows_other_columns_onto_its_pair() {
        // A pair is still one row's shape, so the row's other columns ride along on
        // both of its rows. A brush tests them against this frame, and a frame of
        // the key and the pair alone left it nothing to test.
        let df = DataFrame::new()
            .with_str("g", vec!["a".into(), "b".into()])
            .with_float("lo", vec![1.0, 3.0])
            .with_float("hi", vec![2.0, 5.0])
            .with_str("tag", vec!["p".into(), "q".into()]);
        let spec = BoundsSpec { lower: Some("lo".into()), upper: Some("hi".into()), ..Default::default() };
        let out = bounds(&df, "g", "y", Some(&spec));
        assert_eq!(out.len(), 4);
        assert_eq!(out.float_col("y").unwrap(), &[1.0, 2.0, 3.0, 5.0]);
        assert_eq!(out.str_col("g").unwrap(), &["a", "a", "b", "b"]);
        assert_eq!(out.float_col("lo").unwrap(), &[1.0, 1.0, 3.0, 3.0]);
        assert_eq!(out.str_col("tag").unwrap(), &["p", "p", "q", "q"]);
    }

    // -- confidence --------------------------------------------------------

    #[test]
    fn t_quantile_matches_the_table() {
        // Two-sided 95% (two_tail = 0.05) and 99% critical values, standard table.
        let close = |a: f64, b: f64| (a - b).abs() < 5e-3;
        assert!(close(t_quantile(0.05, 1.0), 12.706), "df=1: {}", t_quantile(0.05, 1.0));
        assert!(close(t_quantile(0.05, 2.0), 4.303),  "df=2: {}", t_quantile(0.05, 2.0));
        assert!(close(t_quantile(0.05, 5.0), 2.571),  "df=5: {}", t_quantile(0.05, 5.0));
        assert!(close(t_quantile(0.05, 10.0), 2.228), "df=10: {}", t_quantile(0.05, 10.0));
        assert!(close(t_quantile(0.05, 30.0), 2.042), "df=30: {}", t_quantile(0.05, 30.0));
        assert!(close(t_quantile(0.01, 10.0), 3.169), "99% df=10: {}", t_quantile(0.01, 10.0));
        // Large df approaches the normal 1.96.
        assert!((t_quantile(0.05, 100000.0) - 1.960).abs() < 1e-2);
    }

    #[test]
    fn confidence_gives_mean_plus_minus_t_se() {
        // One group of five: mean 5, sd sqrt(2.5)=1.5811, se 0.7071,
        // t(0.975, 4)=2.776, margin 1.963.
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 5])
            .with_float("y", vec![3.0, 4.0, 5.0, 6.0, 7.0]);
        let out = confidence(&df, "g", "y", None);
        let v = out.float_col("y").unwrap();
        let c = out.float_col("center").unwrap();
        assert_eq!(v.len(), 2, "one low/high pair");
        assert!((c[0] - 5.0).abs() < 1e-9, "center is the mean");
        assert!((v[0] - (5.0 - 1.963)).abs() < 1e-2, "low = mean - t*se, got {}", v[0]);
        assert!((v[1] - (5.0 + 1.963)).abs() < 1e-2, "high = mean + t*se, got {}", v[1]);
    }

    #[test]
    fn confidence_level_widens_the_interval() {
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 8])
            .with_float("y", (0..8).map(|i| i as f64).collect());
        let width = |lvl: f64| {
            let o = confidence(&df, "g", "y", Some(&ConfidenceSpec { level: Some(lvl), places: None, span: None }));
            let v = o.float_col("y").unwrap().clone();
            v[1] - v[0]
        };
        assert!(width(0.99) > width(0.95), "99% wider than 95%");
    }

    #[test]
    fn confidence_collapses_a_singleton_to_a_point() {
        // n = 1 per group has no spread: low == high == center.
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(), "b".to_string()])
            .with_float("y", vec![10.0, 20.0]);
        let out = confidence(&df, "g", "y", None);
        assert_eq!(out.float_col("y").unwrap(), &[10.0, 10.0, 20.0, 20.0]);
    }

    // -- box (five-number summary) ----------------------------------------
    #[test]
    fn box_matches_r_type7_quantiles() {
        // 1..=9: R's `quantile(1:9, c(0,.25,.5,.75,1))` gives 1, 3, 5, 7, 9 — the
        // type-7 numbers a reader can reproduce. The extents ride y (two rows),
        // the quartiles ride the interior columns.
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 9])
            .with_float("v", (1..=9).map(|i| i as f64).collect());
        let out = box_summary(&df, "g", "v", None);
        assert_eq!(out.float_col("v").unwrap(), &[1.0, 9.0], "min, max as low/high rows");
        assert_eq!(out.float_col("lower").unwrap(), &[3.0, 3.0], "Q1 repeated on both rows");
        assert_eq!(out.float_col("middle").unwrap(), &[5.0, 5.0], "median");
        assert_eq!(out.float_col("upper").unwrap(), &[7.0, 7.0], "Q3");
    }

    #[test]
    fn box_interpolates_between_order_statistics() {
        // 1..=10: type-7 Q1 = 3.25, median = 5.5, Q3 = 7.75 — the interpolation,
        // not a raw order statistic (which the hinge method would give).
        let df = DataFrame::new()
            .with_str("g", vec!["a".to_string(); 10])
            .with_float("v", (1..=10).map(|i| i as f64).collect());
        let out = box_summary(&df, "g", "v", None);
        let (lo, mid, up) = (out.float_col("lower").unwrap(), out.float_col("middle").unwrap(), out.float_col("upper").unwrap());
        assert!((lo[0] - 3.25).abs() < 1e-9, "Q1 = 3.25, got {}", lo[0]);
        assert!((mid[0] - 5.5).abs() < 1e-9, "median = 5.5, got {}", mid[0]);
        assert!((up[0] - 7.75).abs() < 1e-9, "Q3 = 7.75, got {}", up[0]);
    }

    #[test]
    fn box_summarizes_each_group_independently() {
        // Two groups, first-seen order preserved (like `range`): a's spread and
        // b's are computed apart, two rows each.
        let df = DataFrame::new()
            .with_str("g", vec!["a".into(), "a".into(), "a".into(), "b".into(), "b".into(), "b".into()])
            .with_float("v", vec![1.0, 2.0, 3.0, 10.0, 20.0, 30.0]);
        let out = box_summary(&df, "g", "v", None);
        assert_eq!(out.str_col("g").unwrap(), &["a", "a", "b", "b"]);
        assert_eq!(out.float_col("v").unwrap(), &[1.0, 3.0, 10.0, 30.0], "min/max per group");
        assert_eq!(out.float_col("middle").unwrap(), &[2.0, 2.0, 20.0, 20.0], "each group's median");
    }

    #[test]
    fn box_tukey_pulls_whiskers_to_the_fence_and_splits_off_outliers() {
        // 0..=8 then a far outlier at 100. Q1=2, Q3=6, IQR=4, upper fence =
        // 6 + 1.5*4 = 12, so 100 is an outlier and the high whisker stops at 8.
        // The outlier appends as a third row with a NaN `middle` sentinel.
        let v: Vec<f64> = (0..=8).map(|i| i as f64).chain(std::iter::once(100.0)).collect();
        let df = DataFrame::new().with_str("g", vec!["a".to_string(); v.len()]).with_float("v", v);
        let out = box_summary(&df, "g", "v", None);
        let (y, mid) = (out.float_col("v").unwrap(), out.float_col("middle").unwrap());
        assert_eq!(y.len(), 3, "two whisker rows + one outlier");
        assert_eq!(y[0], 0.0, "low whisker = min (no low outlier)");
        assert_eq!(y[1], 8.0, "high whisker pulled to the fence, not 100");
        assert_eq!(y[2], 100.0, "the outlier rides as its own row");
        assert!(mid[0].is_finite() && mid[1].is_finite(), "box rows keep the median");
        assert!(mid[2].is_nan(), "outlier row's middle is the NaN sentinel");
    }

    #[test]
    fn box_range_mode_keeps_the_extremes_and_draws_no_outliers() {
        // The same data under `whiskers = "range"`: whiskers reach 100, no outlier
        // row — the plain five-number summary, two rows only.
        let v: Vec<f64> = (0..=8).map(|i| i as f64).chain(std::iter::once(100.0)).collect();
        let df = DataFrame::new().with_str("g", vec!["a".to_string(); v.len()]).with_float("v", v);
        let spec = BoxSpec { whiskers: Some("range".into()) };
        let out = box_summary(&df, "g", "v", Some(&spec));
        let y = out.float_col("v").unwrap();
        assert_eq!(y, &[0.0, 100.0], "range whiskers reach the true extremes, no outlier split");
    }

    // -- apply -------------------------------------------------------------

    #[test]
    fn apply_with_no_transforms_returns_the_data_unchanged() {
        let df = xy(&[1.0, 2.0], &[3.0, 4.0]);
        let out = apply(&df, &[], "x", "y", None, None, None, None, None, None, None);
        assert_eq!(col(&out, "x"), &vec![1.0, 2.0]);
    }

    #[test]
    fn apply_runs_transforms_in_sequence() {
        // bin then count: bin makes a count column, and counting *that* tallies
        // how many bins share each count. Proves apply threads one output into
        // the next rather than re-reading the original.
        let xs: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let out = apply(&num("x", &xs), &[Transform::Bin], "x", "count", None, None, None, None, None, None, None);
        assert_eq!(col(&out, "x").len(), 5); // ⌈log₂10⌉+1 = 5
    }

    // -- partition ---------------------------------------------------------
    //
    // Pinned by the invariants a *correct* layout must satisfy rather than by the
    // floats this code happens to emit, which is the rule the estimators above
    // follow and for the same reason: a test that echoed today's numbers would
    // pass a wrong rewrite too. The invariants are the tree's own — children fill
    // their parent exactly, siblings do not overlap, and the first ring tiles the
    // whole — and they are what the *grammar* cannot check for a caller who lays
    // a table out by hand, which is the argument this atom was built on.

    fn tree(levels: &[&[&str]], amount: &[f64]) -> DataFrame {
        let mut df = DataFrame::new().with_float("amount", amount.to_vec());
        for (i, col) in levels.iter().enumerate() {
            df = df.with_str(
                format!("l{i}"),
                col.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            );
        }
        df
    }
    fn names(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("l{i}")).collect()
    }

    #[test]
    fn a_node_is_exactly_the_extent_of_its_own_leaves() {
        // The whole design in one assertion. Two levels, uneven weights, and a
        // branch order that is not alphabetical.
        let df = tree(
            &[&["B", "B", "A", "A", "A"], &["x", "y", "p", "q", "r"]],
            &[3.0, 1.0, 2.0, 2.0, 6.0],
        );
        let out = partition(&df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let (s, e) = (col(&out, CELL_START), col(&out, CELL_END));
        let d = col(&out, CELL_LOWER);
        let n = out.str_col(NODE_NAME).unwrap();

        // The first ring tiles the whole, with no gap and no overlap.
        let mut ring1: Vec<(f64, f64)> = (0..n.len())
            .filter(|&i| d[i] == 1.0)
            .map(|i| (s[i], e[i]))
            .collect();
        ring1.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        assert_eq!(ring1.first().unwrap().0, 0.0, "the turn starts at zero");
        assert_eq!(ring1.last().unwrap().1, 14.0, "and ends at the total");
        for w in ring1.windows(2) {
            assert_eq!(w[0].1, w[1].0, "siblings meet exactly: {ring1:?}");
        }

        // Every child lies inside a parent — the invariant a hand-laid table can
        // break silently, and the reason this is an atom.
        for i in 0..n.len() {
            if d[i] == 1.0 {
                continue;
            }
            let inside = (0..n.len()).any(|p| {
                d[p] == d[i] - 1.0 && s[p] <= s[i] + 1e-9 && e[p] >= e[i] - 1e-9
            });
            assert!(inside, "`{}` escapes its parent", n[i]);
        }
    }

    #[test]
    fn two_nodes_with_one_name_under_different_parents_stay_apart() {
        // plotly's `ids` example, which exists because a sunburst keyed on the
        // *label* merges these two into one wedge. Keying on the whole path is
        // what keeps them separate, and this is the cheapest test that says so.
        let df = tree(
            &[&["North", "North", "South", "South"], &["Alpha", "Beta", "Alpha", "Beta"]],
            &[10.0, 20.0, 30.0, 40.0],
        );
        let out = partition(&df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let d = col(&out, CELL_LOWER);
        let alphas: Vec<usize> = (0..n.len()).filter(|&i| n[i] == "Alpha").collect();
        assert_eq!(alphas.len(), 2, "one `Alpha` per parent, not one in total");
        let widths: Vec<f64> = alphas.iter()
            .map(|&i| col(&out, CELL_END)[i] - col(&out, CELL_START)[i])
            .collect();
        assert_eq!(widths, vec![10.0, 30.0], "each keeps its own parent's weight");
        assert!(d[alphas[0]] == 2.0 && d[alphas[1]] == 2.0);
    }

    #[test]
    fn a_branch_that_stops_early_leaves_the_rim_blank() {
        // The ragged rim, which is what a real hierarchy looks like: `A` reaches
        // the third level and `B` does not, so the third ring has one node.
        let df = tree(
            &[&["A", "B"], &["p", "q"], &["deep", ""]],
            &[4.0, 6.0],
        );
        let out = partition(&df, &names(3), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let d = col(&out, CELL_LOWER);
        assert_eq!(d.iter().filter(|v| **v == 1.0).count(), 2);
        assert_eq!(d.iter().filter(|v| **v == 2.0).count(), 2);
        assert_eq!(d.iter().filter(|v| **v == 3.0).count(), 1, "one node on the rim");
    }

    #[test]
    fn with_nothing_to_weigh_by_every_leaf_weighs_one() {
        // The tally, and it is the same courtesy `count`/`proportion` do when
        // nothing else measured: bind no `x` and the picture is the tree's shape
        // rather than its size.
        let df = tree(&[&["A", "A", "B"], &["p", "q", "r"]], &[99.0, 1.0, 1.0]);
        let out = partition(&df, &names(2), None, "amount", "depth", false, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let i = n.iter().position(|s| s == "A").unwrap();
        let w = col(&out, CELL_END)[i] - col(&out, CELL_START)[i];
        assert_eq!(w, 2.0, "two leaves, two units — the 99 is not read");
    }

    #[test]
    fn the_tables_own_order_decides_the_sweep() {
        // Ordering is by **first appearance**, never alphabetical, so the caller's
        // row order still decides where each branch lands and `order()` stays the
        // way to change it. Alphabetical sorting would put `Apple` first here.
        let df = tree(&[&["Zebra", "Apple"], &["z", "a"]], &[1.0, 1.0]);
        let out = partition(&df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let s = col(&out, CELL_START);
        let z = n.iter().position(|x| x == "Zebra").unwrap();
        let a = n.iter().position(|x| x == "Apple").unwrap();
        assert!(s[z] < s[a], "the table put Zebra first, so the circle does too");
    }

    #[test]
    fn scattered_rows_are_gathered_before_they_are_laid_out() {
        // The reason the layout needs no traversal is that descendants end up
        // contiguous — which is the sort's doing, not the table's. A table whose
        // branches are interleaved must give the same answer as one already
        // grouped, or the "extent of its own leaves" shortcut would be a bug.
        let grouped = tree(&[&["A", "A", "B", "B"], &["p", "q", "r", "s"]],
                           &[1.0, 2.0, 3.0, 4.0]);
        let mixed = tree(&[&["A", "B", "A", "B"], &["p", "r", "q", "s"]],
                         &[1.0, 3.0, 2.0, 4.0]);
        let width = |df: &DataFrame, want: &str| -> f64 {
            let out = partition(df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
            let n = out.str_col(NODE_NAME).unwrap();
            let i = n.iter().position(|s| s == want).unwrap();
            col(&out, CELL_END)[i] - col(&out, CELL_START)[i]
        };
        assert_eq!(width(&grouped, "A"), 3.0);
        assert_eq!(width(&mixed, "A"), 3.0, "an interleaved table lays out the same");
    }

    #[test]
    fn the_letters_n_a_are_a_category_and_not_a_missing_value() {
        // "NA" is North America. A missing level already reaches this code as the
        // empty string, so treating the *spelling* as missing coerced real data —
        // and it took plotly's repeated-labels example, whose first column is
        // exactly `["NA", "NA", "EU", "EU"]`, to notice. Both continents must keep
        // their branch.
        let df = tree(
            &[&["NA", "NA", "EU", "EU"], &["Football", "Hockey", "Football", "Hockey"]],
            &[5.0, 3.0, 8.0, 2.0],
        );
        let out = partition(&df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        assert_eq!(n.iter().filter(|s| *s == "NA").count(), 1, "NA is a continent: {n:?}");
        assert_eq!(out.len(), 6, "two branches of two, plus the two branches");
    }

    #[test]
    fn an_interior_value_is_reported_rather_than_resolved() {
        // The one genuine ambiguity in the set — plotly spells the two readings
        // `branchvalues="total"` and `"remainder"` — so `paths` reports it and
        // `legality` refuses. Here only that it is *seen*; the wording is pinned
        // in `legality`.
        let df = tree(&[&["A", "A"], &["", "p"]], &[5.0, 5.0]);
        assert_eq!(paths(&df, &names(2)).interior, Some(vec!["A".to_string()]));
        // And a plain ragged rim is not one: `B` simply stops.
        let ok = tree(&[&["A", "B"], &["p", ""]], &[5.0, 5.0]);
        assert_eq!(paths(&ok, &names(2)).interior, None);
    }

    // -----------------------------------------------------------------------
    // partition, crossed — the mosaic
    // -----------------------------------------------------------------------

    /// The contingency table the crossed tests read, small enough to check by hand.
    /// Column totals 20 / 70, so the first column is 2/9 of the width; within it the
    /// split is 10:10, and within the second 30:40.
    fn crossed_table() -> DataFrame {
        tree(
            &[&["P", "P", "Q", "Q"], &["u", "v", "u", "v"]],
            &[10.0, 10.0, 30.0, 40.0],
        )
    }

    #[test]
    fn crossing_leaves_the_first_level_exactly_where_nesting_put_it() {
        // The claim the whole feature was built on: a mosaic's column widths are a
        // *marginal total*, and laying leaves end to end already computes those. So
        // the two readings must agree about level one and differ only below it. If
        // this ever fails, `cross` has stopped being one parameter on one layout and
        // become a second layout wearing its name.
        let df = crossed_table();
        let nested = partition(&df, &names(2), Some("amount"), "amount", "depth", false, false, MOSAIC_GAP);
        let crossed = partition(&df, &names(2), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);

        // Level one, nested: the two rows on the inner ring. Crossed: nothing is
        // emitted for it at all (it is not a leaf), so the columns are read off the
        // *leaves* that tile each one.
        let ns = col(&nested, CELL_START);
        let ne = col(&nested, CELL_END);
        let nd = col(&nested, CELL_LOWER);
        let top: Vec<(f64, f64)> = (0..nested.len()).filter(|&i| nd[i] == 1.0)
            .map(|i| (ns[i], ne[i])).collect();
        assert_eq!(top, vec![(0.0, 20.0), (20.0, 90.0)], "marginal totals, nested");

        // Crossed, the same totals share the width less one gap between the two
        // columns (`MOSAIC_GAP` of it), so each column is its total's share of
        // what is left, and the second starts a gap after the first ends.
        let cs = col(&crossed, CELL_START);
        let ce = col(&crossed, CELL_END);
        let mut cols: Vec<(f64, f64)> = (0..crossed.len()).map(|i| (cs[i], ce[i])).collect();
        cols.dedup();
        let gap = MOSAIC_GAP * 90.0;
        let room = 90.0 - gap;
        let want = [(0.0, 20.0 / 90.0 * room), (20.0 / 90.0 * room + gap, 90.0)];
        assert_eq!(cols.len(), 2, "{cols:?}");
        for (got, want) in cols.iter().zip(want) {
            assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9,
                "the marginal totals, less the gap: got {cols:?}, want {want:?}");
        }
    }

    #[test]
    fn a_crossed_cell_is_its_share_of_its_own_column() {
        // The other half of the mosaic: height is *conditional*. Both columns fill
        // 0..1 whatever they weigh, which is what makes two columns of wildly
        // different totals comparable at all — and is why the second axis cannot run
        // in the measure's units the way the first does.
        let out = partition(&crossed_table(), &names(2), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let (lo, hi) = (col(&out, CELL_LOWER), col(&out, CELL_UPPER));
        let (s, n) = (col(&out, CELL_START), out.str_col(NODE_NAME).unwrap());

        // Each column's height less the second level's gap, half the first's.
        let gap = MOSAIC_GAP / 2.0;
        let room = 1.0 - gap;
        assert_eq!(out.len(), 4, "four leaves, and only the leaves");
        for (i, name) in n.iter().enumerate() {
            let (want_lo, want_hi) = match (s[i] == 0.0, name.as_str()) {
                (true, "u")  => (0.0, 0.5 * room),          // 10 of P's 20
                (true, "v")  => (0.5 * room + gap, 1.0),
                (false, "u") => (0.0, 30.0 / 70.0 * room),  // 30 of Q's 70
                (false, "v") => (30.0 / 70.0 * room + gap, 1.0),
                _ => unreachable!("unexpected node {name}"),
            };
            assert!((lo[i] - want_lo).abs() < 1e-9 && (hi[i] - want_hi).abs() < 1e-9,
                "`{name}` in the column at {}: got {}..{}, want {want_lo}..{want_hi}",
                s[i], lo[i], hi[i]);
        }
    }

    #[test]
    fn a_shallower_crossed_partition_lands_its_columns_in_the_same_places() {
        // The property the labeling idiom rests on, carried over from the sunburst:
        // `text * partition(a, cross = TRUE)` under `zone * partition(a, b, cross =
        // TRUE)` names the columns without filtering anything, because a column's
        // width is decided by the leaves under it and naming fewer levels does not
        // move them.
        let df = crossed_table();
        let deep = partition(&df, &names(2), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let shallow = partition(&df, &names(1), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let (ds, de) = (col(&deep, CELL_START), col(&deep, CELL_END));
        let (ss, se) = (col(&shallow, CELL_START), col(&shallow, CELL_END));

        assert_eq!(shallow.len(), 2, "one node per column");
        for i in 0..shallow.len() {
            assert!((0..deep.len()).any(|j| (ds[j] - ss[i]).abs() < 1e-9
                                         && (de[j] - se[i]).abs() < 1e-9),
                "the column at {}..{} has no cell tiling it", ss[i], se[i]);
        }
        // A single level fills the height, which is the spine plot — and the reason
        // the root's height is 1 rather than the total.
        let (lo, hi) = (col(&shallow, CELL_LOWER), col(&shallow, CELL_UPPER));
        assert!(lo.iter().all(|v| *v == 0.0) && hi.iter().all(|v| *v == 1.0));
    }

    #[test]
    fn a_ragged_branch_crossed_is_drawn_where_it_stops() {
        // A branch that ends early is a leaf at *its* depth, not a missing cell on
        // the last one — so it fills its whole column rather than vanishing. The
        // nested reading shows the same rows as a short ring; here it is the
        // difference between a mosaic that tiles the panel and one with a hole in it.
        let df = tree(&[&["A", "B", "B"], &["", "p", "q"]], &[4.0, 3.0, 1.0]);
        let out = partition(&df, &names(2), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let (lo, hi) = (col(&out, CELL_LOWER), col(&out, CELL_UPPER));

        assert_eq!(n.len(), 3, "A itself, plus B's two children: {n:?}");
        let a = n.iter().position(|s| s == "A").unwrap();
        assert_eq!((lo[a], hi[a]), (0.0, 1.0), "`A` stops at level one and fills its column");

        // And the whole panel is tiled but for the gaps: `A` and `B` share the
        // width less one first-level gap, and `B`'s height loses one second-level
        // gap between `p` and `q`. No hole where a missing cell would be.
        let (s, e) = (col(&out, CELL_START), col(&out, CELL_END));
        let mut area = 0.0;
        for i in 0..n.len() {
            area += (e[i] - s[i]) * (hi[i] - lo[i]);
        }
        let half = (8.0 - MOSAIC_GAP * 8.0) / 2.0;
        let want = half + half * (1.0 - MOSAIC_GAP / 2.0);
        assert!((area - want).abs() < 1e-9, "the cells tile 8 by 1 less the gaps: got {area}, want {want}");
    }

    /// **Turned, the layout is the same one transposed** (2026-11-19): the weight
    /// runs down `y` from the top, so the first branch is the top row, and the other
    /// axis becomes `x` unchanged. Every cell is today's cell, mirrored.
    #[test]
    fn a_turned_partition_is_the_same_layout_transposed_from_the_top() {
        for cross in [false, true] {
            let df = crossed_table();
            let flat = partition(&df, &names(2), Some("amount"), "amount", "depth", cross, false, MOSAIC_GAP);
            let turned = partition(&df, &names(2), Some("amount"), "amount", "depth", cross, true, MOSAIC_GAP);
            assert_eq!(flat.len(), turned.len());
            let total = 90.0;
            let (fs, fe, fl, fu) = (col(&flat, CELL_START), col(&flat, CELL_END),
                                    col(&flat, CELL_LOWER), col(&flat, CELL_UPPER));
            let (ts, te, tl, tu) = (col(&turned, CELL_START), col(&turned, CELL_END),
                                    col(&turned, CELL_LOWER), col(&turned, CELL_UPPER));
            for i in 0..flat.len() {
                assert!((ts[i] - fl[i]).abs() < 1e-9 && (te[i] - fu[i]).abs() < 1e-9,
                        "x is the old y (cross {cross}, row {i})");
                assert!((tl[i] - (total - fe[i])).abs() < 1e-9 && (tu[i] - (total - fs[i])).abs() < 1e-9,
                        "y is the old x read from the top (cross {cross}, row {i})");
            }
            // The weight's center is under the weight's name either way.
            let (fm, tm) = (col(&flat, "amount"), col(&turned, "amount"));
            for i in 0..flat.len() {
                assert!((tm[i] - (total - fm[i])).abs() < 1e-9);
            }
        }
    }

    /// **Each level's gap is half the one above it** (2026-11-18), so the
    /// outline of a first-level group is the widest channel on the panel and the
    /// levels are told apart without color: `MOSAIC_GAP` of the total between the
    /// columns, half of it (of the height) between the bands, a quarter between
    /// the third level's parts.
    #[test]
    fn a_crossed_partition_leaves_a_narrower_gap_at_each_level() {
        let df = tree(
            &[&["P", "P", "P", "P", "Q", "Q", "Q", "Q"],
              &["u", "u", "v", "v", "u", "u", "v", "v"],
              &["m", "n", "m", "n", "m", "n", "m", "n"]],
            &[1.0; 8],
        );
        let out = partition(&df, &names(3), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let (s, e) = (col(&out, CELL_START), col(&out, CELL_END));
        let (lo, hi) = (col(&out, CELL_LOWER), col(&out, CELL_UPPER));
        let lvl = |k: usize| out.str_col(&format!("l{k}")).unwrap().clone();
        let (l0, l1) = (lvl(0), lvl(1));
        let find = |a: &str, b: &str, c: &str| (0..out.len())
            .find(|&i| l0[i] == a && l1[i] == b && n[i] == c).unwrap();
        // Level one, across: P's right edge to Q's left edge.
        let gap1 = s[find("Q", "u", "m")] - e[find("P", "u", "n")];
        // Level two, down: P's `u` band to its `v` band.
        let gap2 = lo[find("P", "v", "m")] - hi[find("P", "u", "m")];
        // Level three, across again: `m` to `n` within P's `u` band.
        let gap3 = s[find("P", "u", "n")] - e[find("P", "u", "m")];
        assert!((gap1 - MOSAIC_GAP * 8.0).abs() < 1e-9, "first level: {gap1}");
        assert!((gap2 - MOSAIC_GAP / 2.0).abs() < 1e-9, "second level: {gap2}");
        assert!((gap3 - MOSAIC_GAP / 4.0 * 8.0).abs() < 1e-9, "third level: {gap3}");
    }

    /// A stated gap is the first level's share of the whole length, halved at each
    /// level after as the default is (ruled 2026-12-22). None leaves the cells
    /// touching, and one too wide for a split is held to half its length.
    #[test]
    fn a_stated_gap_is_the_first_levels_and_none_leaves_the_cells_touching() {
        let df = tree(&[&["P", "P", "Q", "Q"], &["u", "v", "u", "v"]], &[1.0; 4]);
        let cells = |gap: f64| {
            let out = partition(&df, &names(2), Some("amount"), "amount", "depth", true, false, gap);
            // Rows: P·u, P·v, Q·u, Q·v.
            (col(&out, CELL_START)[2] - col(&out, CELL_END)[0],
             col(&out, CELL_LOWER)[1] - col(&out, CELL_UPPER)[0],
             col(&out, CELL_END)[0] - col(&out, CELL_START)[0])
        };
        for (gap, across, down, width) in
            [(0.0, 0.0, 0.0, 2.0), (0.1, 0.4, 0.05, 1.8), (0.9, 2.0, 0.45, 1.0)]
        {
            let got = cells(gap);
            assert!((got.0 - across).abs() < 1e-9 && (got.1 - down).abs() < 1e-9
                && (got.2 - width).abs() < 1e-9, "gap {gap}: {got:?}");
        }
    }

    /// **An empty part takes no gap.** A combination with no weight draws nothing,
    /// and a gap kept for it would read as a part that is not there: the Titanic's
    /// children had no crew, and their panel ended in a channel of white.
    #[test]
    fn an_empty_crossed_part_takes_no_gap() {
        let df = tree(&[&["P", "Q", "R"], &["u", "u", "u"]], &[10.0, 0.0, 10.0]);
        let out = partition(&df, &names(1), Some("amount"), "amount", "depth", true, false, MOSAIC_GAP);
        let n = out.str_col(NODE_NAME).unwrap();
        let (s, e) = (col(&out, CELL_START), col(&out, CELL_END));
        let at = |k: &str| n.iter().position(|x| x == k).unwrap();
        let gap = MOSAIC_GAP * 20.0;
        assert!((s[at("R")] - e[at("P")] - gap).abs() < 1e-9,
            "one gap between P and R, not two: {} to {}", e[at("P")], s[at("R")]);
        assert!((e[at("Q")] - s[at("Q")]).abs() < 1e-12, "Q has no width");
        assert!((e[at("R")] - 20.0).abs() < 1e-9, "and R still ends at the total");
    }

    /// `smooth_band` is `smooth`'s line with a band around it: two rows at each of
    /// `smooth`'s points, the low then the high, with the fit as their center, and
    /// the center is `smooth`'s own value to the bit. A higher level is a wider band.
    #[test]
    fn a_smooth_band_is_smooths_line_with_a_band_that_widens_with_its_level() {
        let xs: Vec<f64> = (0..40).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|x| (x / 6.0).sin() * 3.0 + (x * 7.0 % 5.0)).collect();
        let df = DataFrame::new().with_float("x", xs).with_float("y", ys);
        let line = smooth(&df, "x", "y", DEFAULT_FIT_PLACES, None);
        let band = smooth_band(&df, "x", "y", None);
        let (lx, ly) = (col(&line, "x"), col(&line, "y"));
        let (bx, by, bc) = (col(&band, "x"), col(&band, "y"), col(&band, "center"));
        assert_eq!(bx.len(), 2 * lx.len(), "two rows per point");
        for i in 0..lx.len() {
            assert_eq!(bx[2 * i], lx[i]);
            assert_eq!(bc[2 * i].to_bits(), ly[i].to_bits(), "the center is smooth's line");
            assert!(by[2 * i] < bc[2 * i] && bc[2 * i] < by[2 * i + 1],
                "low < fit < high at point {i}");
        }
        let wide = smooth_band(&df, "x", "y", Some(&ConfidenceSpec { level: Some(0.99), places: None, span: None }));
        let wy = col(&wide, "y");
        for i in 0..lx.len() {
            assert!(wy[2 * i + 1] - wy[2 * i] > by[2 * i + 1] - by[2 * i], "99% is wider");
        }
    }

    /// **`span` is the share of the rows each local fit reads** (spec §5, `smooth`).
    /// The default is 0.75, so `smooth(span = 0.75)` is the bare curve to the bit. A
    /// smaller span follows the rows more closely: over a zigzag, its curve moves
    /// farther from the straight trend than the default's. A band given its line's
    /// span is centered on that line.
    #[test]
    fn a_span_sets_how_closely_the_curve_follows_the_rows() {
        let xs: Vec<f64> = (0..60).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|x| x / 10.0 + (x / 3.0).sin() * 2.0).collect();
        let df = DataFrame::new().with_float("x", xs.clone()).with_float("y", ys);
        let at = |span: f64| smooth(&df, "x", "y", DEFAULT_FIT_PLACES, Some(span));
        let bits = |f: &DataFrame| col(f, "y").iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&at(crate::ir::DEFAULT_SPAN)), bits(&at(0.75)), "the default is 0.75");
        // How far a curve wanders from the straight trend y = x / 10.
        let wander = |f: &DataFrame| col(f, "x").iter().zip(col(f, "y").iter())
            .map(|(x, y)| (y - x / 10.0).abs()).sum::<f64>();
        assert!(wander(&at(0.2)) > 2.0 * wander(&at(0.75)),
            "a small span follows the zigzag: {} against {}", wander(&at(0.2)), wander(&at(0.75)));
        // Smoother is less bending: how much the curve's slope changes from place to
        // place. A local parabola over every row still bends near the ends, so how far
        // it strays from the trend is no measure of it.
        let bend = |f: &DataFrame| col(f, "y").windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).sum::<f64>();
        assert!(bend(&at(1.0)) < bend(&at(0.75)) && bend(&at(0.75)) < bend(&at(0.2)),
            "a larger span bends less: {} {} {}", bend(&at(1.0)), bend(&at(0.75)), bend(&at(0.2)));

        let band = smooth_band(&df, "x", "y",
            Some(&ConfidenceSpec { level: None, places: None, span: Some(0.2) }));
        let line = at(0.2);
        let (bc, ly) = (col(&band, "center"), col(&line, "y"));
        for i in 0..ly.len() {
            assert_eq!(bc[2 * i].to_bits(), ly[i].to_bits(), "the band's center is its line");
        }
    }

    /// The window is `⌊n · span⌋`, the rule R's `loess()` uses: 106 of 142 rows at
    /// the default. The smallest a fit takes is 3 for a curve and 5 for a band, and
    /// the default widens to it, so it never turns away a group with enough rows.
    #[test]
    fn a_loess_window_is_the_span_of_the_rows_rounded_down() {
        assert_eq!(loess_window(142, 0.75), 106);
        assert_eq!(loess_window(24, 0.05), 1);
        assert_eq!(loess_window(24, 0.13), 3);
        assert_eq!(loess_min_window(&Transform::Smooth), 3);
        assert_eq!(loess_min_window(&Transform::SmoothBand), 5);
        assert_eq!(loess_fit_window(&Transform::Smooth, 3, 0.75), 3);
        assert_eq!(loess_fit_window(&Transform::SmoothBand, 5, 0.75), 5);
        assert_eq!(loess_fit_window(&Transform::Smooth, 142, 0.75), 106);
        let run = |n: usize| (0..n).map(|i| i as f64).collect::<Vec<f64>>();
        assert_eq!(least_span(&Transform::Smooth, &run(24)), 0.13);
        assert_eq!(least_span(&Transform::SmoothBand, &run(12)), 0.42);
        assert_eq!(fit_min_rows(&Transform::Smooth), 3);
        assert_eq!(fit_min_rows(&Transform::SmoothBand), 5);
    }

    /// **`smooth` is R's `loess()`** (ruled 2026-12-02): at the default span, on R's
    /// `cars` table, its curve is `predict(loess(dist ~ speed, cars, surface =
    /// "direct"))`, and its band's half-width is R's exact standard error times
    /// Student's t on the residual degrees of freedom, `one.delta`. Reference values
    /// computed in R 4 with `statistics = "exact"`, at speeds 4 to 25.
    #[test]
    fn smooth_and_its_band_are_r_loess() {
        let speed = [4.0, 4.0, 7.0, 7.0, 8.0, 9.0, 10.0, 10.0, 10.0, 11.0, 11.0, 12.0, 12.0, 12.0,
            12.0, 13.0, 13.0, 13.0, 13.0, 14.0, 14.0, 14.0, 14.0, 15.0, 15.0, 15.0, 16.0, 16.0, 17.0,
            17.0, 17.0, 18.0, 18.0, 18.0, 18.0, 19.0, 19.0, 19.0, 20.0, 20.0, 20.0, 20.0, 20.0, 22.0,
            23.0, 24.0, 24.0, 24.0, 24.0, 25.0];
        let dist = [2.0, 10.0, 4.0, 22.0, 16.0, 10.0, 18.0, 26.0, 34.0, 17.0, 28.0, 14.0, 20.0, 24.0,
            28.0, 26.0, 34.0, 34.0, 46.0, 26.0, 36.0, 60.0, 80.0, 20.0, 26.0, 54.0, 32.0, 40.0, 32.0,
            40.0, 50.0, 42.0, 56.0, 76.0, 84.0, 36.0, 46.0, 68.0, 32.0, 48.0, 52.0, 56.0, 64.0, 66.0,
            54.0, 70.0, 92.0, 93.0, 120.0, 85.0];
        let r_fit = [5.8870567520, 7.7410058296, 9.9265956153, 12.4424238030, 15.2810822240,
            18.4257115108, 21.8653153729, 25.7134128742, 29.3503858819, 33.2306603492,
            37.1679351832, 41.2052261978, 45.7815438881, 48.3558889751, 50.0671477860,
            51.9867021666, 56.4452633533, 62.0254039683, 68.5693129092, 76.1931111236,
            85.0533636525, 95.3005225129];
        let r_half = [19.9164271105, 15.2326329744, 11.9974673416, 10.0907007679, 9.1605553588,
            8.7006826390, 8.2934612026, 7.9320193024, 7.4896852363, 7.6120509330, 8.2464977335,
            9.4916536575, 8.8563898876, 8.1340036757, 8.4241771599, 8.0710750397, 8.1777643167,
            8.1216599268, 8.2120686233, 9.2302003990, 11.9841464540, 16.7243077038];
        let df = xy(&speed, &dist);
        // 22 places from 4 to 25 are the whole speeds.
        let line = smooth(&df, "x", "y", 22, None);
        for (i, (got, want)) in col(&line, "y").iter().zip(r_fit).enumerate() {
            assert!((got - want).abs() < 1e-6, "speed {}: {got} against R's {want}", 4 + i);
        }
        // A written span reads the same share of the rows as R's `span =`: at 0.3 the
        // window is 15 of the 50 rows, and where its weighted rows hold fewer than three
        // speeds R and gog fall back alike (35 at speed 13 is the mean of its rows).
        let r_03 = [6.1386565156, 7.7251884881, 9.6334345636, 11.9699834525, 14.1624352726,
            19.8268919506, 23.3321142604, 21.9234942604, 21.5000000000, 35.0000000000,
            50.5000000000, 33.3333333333, 36.0000000000, 40.6666666667, 64.5000000000,
            50.0000000000, 49.5122581730, 55.7930936586, 55.8075854267, 74.2752764621,
            86.1080937847, 96.6676580081];
        let r_1 = [4.0591255194, 6.9500999302, 9.9549613509, 13.0611314468, 16.2557652676,
            19.5264767327, 22.8635637116, 26.2654159733, 29.7421898948, 33.3496748587,
            37.1950859161, 40.2269610618, 42.8947010210, 46.4100488368, 50.4720790215,
            54.9643827302, 59.8328689718, 65.0679905058, 70.6922296570, 76.7372231570,
            83.2400473316, 90.2420353899];
        for (span, want) in [(0.3, r_03), (1.0, r_1)] {
            let line = smooth(&df, "x", "y", 22, Some(span));
            for (i, (got, want)) in col(&line, "y").iter().zip(want).enumerate() {
                assert!((got - want).abs() < 1e-6, "span {span}, speed {}: {got} against R's {want}", 4 + i);
            }
        }
        let band = smooth_band(&df, "x", "y",
            Some(&ConfidenceSpec { level: None, places: Some(22), span: None }));
        let (ys, ctr) = (col(&band, "y"), col(&band, "center"));
        for (i, want) in r_half.iter().enumerate() {
            let half = (ys[2 * i + 1] - ys[2 * i]) / 2.0;
            assert!((half - want).abs() < 1e-4, "speed {}: half-width {half} against R's {want}", 4 + i);
            assert!((ctr[2 * i] - r_fit[i]).abs() < 1e-6, "the band's center is the curve");
        }
    }

    /// A window whose weighted rows cannot carry a parabola fits a line through them,
    /// so the thinnest group that drew before still draws, and on a straight trend it
    /// is that trend.
    #[test]
    fn a_window_too_thin_for_a_parabola_fits_a_line() {
        let out = smooth(&xy(&[0.0, 1.0, 2.0], &[1.0, 3.0, 5.0]), "x", "y", 5, None);
        for (x, y) in col(&out, "x").iter().zip(col(&out, "y")) {
            assert!((y - (2.0 * x + 1.0)).abs() < 1e-9, "x {x}: {y}");
        }
    }

    /// Below five rows every local fit passes through its own two points, so the band
    /// had no residual to measure and was drawn at zero width. Below five it draws
    /// nothing now, as `smooth` does below three, and from five it has a width.
    #[test]
    fn a_band_is_drawn_from_five_rows_and_has_a_width_there() {
        let frame = |n: usize| {
            let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
            let ys: Vec<f64> = xs.iter().map(|x| x + if (*x as usize) % 2 == 0 { 0.8 } else { -0.8 }).collect();
            DataFrame::new().with_float("x", xs).with_float("y", ys)
        };
        for n in [3, 4] {
            let out = smooth_band(&frame(n), "x", "y", None);
            assert_eq!(out.len(), 0, "{n} rows: no band");
            assert!(out.float_col("center").is_some(), "{n} rows: the band's columns, empty");
        }
        let out = smooth_band(&frame(5), "x", "y", None);
        let y = col(&out, "y");
        assert!(y.chunks(2).all(|p| p[1] - p[0] > 0.0), "every point has a width");
    }

    /// `straight` is R's `lm(y ~ x)`, and `straight_band` is `predict(..., interval =
    /// "confidence")`: the reference values below are R's, at the two ends of the grid,
    /// where the band is widest. The line runs on `smooth`'s 100 points across the rows'
    /// range, and the band's center is the line to the bit.
    #[test]
    fn straight_is_the_least_squares_line_and_its_band_is_the_mean_interval() {
        let df = DataFrame::new()
            .with_float("x", vec![1.0, 2.0, 3.0, 4.0, 5.0, 7.0])
            .with_float("y", vec![2.1, 3.9, 6.2, 7.8, 10.1, 14.2]);
        let line = straight(&df, "x", "y", DEFAULT_FIT_PLACES);
        let (lx, ly) = (col(&line, "x"), col(&line, "y"));
        assert_eq!(lx.len(), 100, "smooth's grid");
        assert_eq!((lx[0], lx[99]), (1.0, 7.0), "from the smallest x to the largest");
        let close = |a: f64, b: f64, tol: f64| (a - b).abs() < tol;
        assert!(close(ly[0], 1.9928571428571411, 1e-12), "the fit at 1: {}", ly[0]);
        assert!(close(ly[99], 14.1214285714285701, 1e-12), "the fit at 7: {}", ly[99]);
        let slope = (ly[99] - ly[0]) / (lx[99] - lx[0]);
        assert!(close(slope, 2.021428571428571352, 1e-12), "R's slope: {slope}");
        // Straight: every point is on the line through the two ends.
        for i in 0..100 {
            assert!(close(ly[i], ly[0] + slope * (lx[i] - lx[0]), 1e-9), "point {i} off the line");
        }

        let band = straight_band(&df, "x", "y", None);
        let (bx, by, bc) = (col(&band, "x"), col(&band, "y"), col(&band, "center"));
        assert_eq!(bx.len(), 200, "two rows per point");
        for i in 0..100 {
            assert_eq!(bx[2 * i], lx[i]);
            assert_eq!(bc[2 * i].to_bits(), ly[i].to_bits(), "the center is straight's line");
        }
        for (i, lo, hi) in [(0, 1.6568274525002098, 2.3288868332140726),
                            (99, 13.7290304327038779, 14.5138267101532623)] {
            assert!(close(by[2 * i], lo, 1e-6) && close(by[2 * i + 1], hi, 1e-6),
                "95% at point {i}: {} {} against R's {lo} {hi}", by[2 * i], by[2 * i + 1]);
        }
        let wide = straight_band(&df, "x", "y", Some(&ConfidenceSpec { level: Some(0.99), places: None, span: None }));
        let wy = col(&wide, "y");
        for (i, lo, hi) in [(0, 1.4356292793934198, 2.5500850063208622),
                            (99, 13.4707266163827377, 14.7721305264744025)] {
            assert!(close(wy[2 * i], lo, 1e-6) && close(wy[2 * i + 1], hi, 1e-6),
                "99% at point {i}: {} {} against R's {lo} {hi}", wy[2 * i], wy[2 * i + 1]);
        }
        // Narrowest at the mean of x, as the mean interval is.
        let width = |i: usize| by[2 * i + 1] - by[2 * i];
        let mid = (0..100).min_by(|&a, &b| width(a).partial_cmp(&width(b)).unwrap()).unwrap();
        assert!((lx[mid] - 11.0 / 3.0).abs() < 0.07, "narrowest near x-bar: {}", lx[mid]);
    }

    /// A line needs two rows and two different `x`; its band needs three rows, since
    /// its width is measured on n - 2 degrees of freedom. Short of either, the group
    /// draws nothing: no rows, under the fit's own columns, never its own rows passed
    /// off as a fit. Rows that lie exactly on a line give a band of zero width, which
    /// is true of them.
    #[test]
    fn straight_needs_two_x_values_and_its_band_three_rows() {
        // Three rows at 5.4 average to 5.4000000000000004, so the arithmetic alone
        // finds a spread in `x` and fits an enormous slope. The values are compared.
        let lincoln = DataFrame::new().with_float("x", vec![5.4, 5.4, 5.4]).with_float("y", vec![17.0, 18.0, 17.0]);
        assert_eq!(straight(&lincoln, "x", "y", DEFAULT_FIT_PLACES).len(), 0, "rounding is not a slope");
        let frame = |xs: Vec<f64>, ys: Vec<f64>| DataFrame::new().with_float("x", xs).with_float("y", ys);
        let one_x = frame(vec![2.0, 2.0, 2.0], vec![1.0, 2.0, 3.0]);
        let none = straight(&one_x, "x", "y", DEFAULT_FIT_PLACES);
        assert_eq!(none.len(), 0, "one x: no slope, no line");
        assert!(none.float_col("y").is_some(), "the fit's columns, empty");
        assert_eq!(straight_band(&one_x, "x", "y", None).len(), 0);
        let two = frame(vec![1.0, 2.0], vec![1.0, 3.0]);
        assert_eq!(straight(&two, "x", "y", DEFAULT_FIT_PLACES).len(), 100, "two rows draw a line");
        assert_eq!(straight_band(&two, "x", "y", None).len(), 0,
            "two rows have no degree of freedom left for a band");
        let exact = frame(vec![1.0, 2.0, 3.0], vec![1.0, 3.0, 5.0]);
        let band = straight_band(&exact, "x", "y", None);
        let y = col(&band, "y");
        assert!(y.chunks(2).all(|p| (p[1] - p[0]).abs() < 1e-9), "collinear rows: zero width");
        assert_eq!(distinct_x(&[2.0, 2.0]), 1);
        assert_eq!(distinct_x(&[2.0, 2.5, 2.0]), 2);
        assert_eq!(distinct_x(&[2.0, 2.5, 2.0, 1.0, 9.0]), 3);
    }

    /// **A fit that reads one value of `x` at a time is a staircase, and is not
    /// drawn** (ruled 2026-12-22). Two values of `x` always give one, at any span and
    /// with any number of rows; more values give one when the window is no wider than
    /// one value's rows and its nearest neighbor's. The answer agrees with the curve:
    /// where `no_fit` accepts, some local slope is not zero.
    #[test]
    fn a_fit_that_reads_one_value_of_x_at_a_time_is_not_drawn() {
        // `each` rows at every one of `values` different `x`, on the line y = x.
        let table = |each: &[usize]| -> Vec<f64> {
            each.iter().enumerate().flat_map(|(v, &n)| vec![v as f64; n]).collect()
        };
        // The curve itself, fitted whatever `no_fit` says. On this line a fit with a
        // slope gives `x` back, and a staircase gives only the tables' own values.
        let drawn = |xs: &[f64], span: f64| -> Vec<f64> {
            let pts: Vec<(f64, f64)> = xs.iter().map(|&x| (x, x)).collect();
            let window = loess_fit_window(&Transform::Smooth, xs.len(), span);
            // An odd count of steps, so no place falls halfway between two values, where
            // both are the farthest and the fit is the mean of the window.
            (0..=21).map(|i| {
                let at = xs[0] + (xs[xs.len() - 1] - xs[0]) * i as f64 / 21.0;
                let mut near: Vec<(f64, usize)> = xs.iter().enumerate().map(|(i, x)| ((x - at).abs(), i)).collect();
                near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                local_fit(&pts, &mut near[..window].iter().map(|&(_, i)| i), at, near[window - 1].0).0
            }).collect()
        };
        let stairs = |xs: &[f64], span: f64| drawn(xs, span).iter().all(|y| (y - y.round()).abs() < 1e-9);

        for t in [Transform::Smooth, Transform::SmoothBand] {
            for span in [None, Some(0.5), Some(1.0)] {
                assert_eq!(no_fit(&t, &table(&[8, 8]), span), Some(NoFit::TwoX), "{t:?} {span:?}");
            }
            assert_eq!(no_fit(&t, &table(&[8, 8, 8]), None), None, "{t:?}: three values draw");
            assert_eq!(no_fit(&t, &table(&[8, 8, 8]), Some(0.5)), Some(NoFit::Flat), "{t:?}");
            assert_eq!(no_fit(&t, &table(&[1, 1, 1, 1, 1]), None), None, "{t:?}: one row each draws");
        }
        assert_eq!(no_fit(&Transform::Straight, &table(&[8, 8]), None), None, "a line needs two");
        assert_eq!(no_fit(&Transform::StraightBand, &table(&[8, 8]), None), None);
        // 0.67 of 24 rows is 16, one value and its neighbor; 0.71 is 17, a row more.
        assert_eq!(least_span(&Transform::Smooth, &table(&[8, 8, 8])), 0.71);
        // One value holding most of the rows defeats the default span too.
        assert_eq!(no_fit(&Transform::Smooth, &table(&[5, 90, 5]), None), Some(NoFit::Flat));
        assert_eq!(least_span(&Transform::Smooth, &table(&[5, 90, 5])), 0.96);

        for (each, span) in [(vec![8, 8, 8], 0.5), (vec![8, 8, 8], 0.71), (vec![8, 8, 8], 0.75),
                             (vec![5, 90, 5], 0.75), (vec![5, 90, 5], 0.96), (vec![20; 12], 0.1),
                             (vec![20; 12], 0.2), (vec![1; 12], 0.25), (vec![3, 9, 4, 20], 0.4)] {
            let xs = table(&each);
            assert_eq!(no_fit(&Transform::Smooth, &xs, Some(span)).is_some(), stairs(&xs, span),
                       "{each:?} at {span}: {:?}", drawn(&xs, span));
        }
    }

    #[test]
    fn a_partition_read_as_proportion_is_its_measure_axis_over_the_total() {
        // `partition * proportion` divides the measure axis and nothing else: the
        // widths become shares of the whole, in both readings, and a crossed cell's
        // height was already a share of its column and does not move.
        let df = crossed_table();
        for cross in [false, true] {
            let nodes = partition(&df, &names(2), Some("amount"), "amount", "depth", cross, false, MOSAIC_GAP);
            let shares = partition_shares(&nodes, "amount", false);
            for field in [CELL_START, CELL_END, "amount"] {
                let (before, after) = (col(&nodes, field), col(&shares, field));
                for i in 0..before.len() {
                    assert!((after[i] - before[i] / 90.0).abs() < 1e-12,
                        "cross = {cross}: `{field}` row {i} is {} of 90, got {}",
                        before[i], after[i]);
                }
            }
            assert_eq!(col(&nodes, CELL_LOWER), col(&shares, CELL_LOWER), "cross = {cross}");
            assert_eq!(col(&nodes, CELL_UPPER), col(&shares, CELL_UPPER), "cross = {cross}");
        }
        // And the partition measures no cells, so nothing reads the pair as a tile
        // plot, and neither does any whole-picture layout.
        for t in [Transform::Partition, Transform::Flow, Transform::Layout, Transform::Cluster] {
            assert_eq!(cell_measure(&[t.clone(), Transform::Proportion]), None, "{t:?}");
        }
    }

    /// **A pile in the cube is keyed by its cell** (2026-11-29): two groups in the cell
    /// `(p, u)` pile, the lone group in `(p, v)` stands on the floor, though both share
    /// `x`. A cut axis keys by the cell's near edge, so two cells of one bin row stay
    /// apart, and the key column the pile used is gone from the frame afterwards.
    #[test]
    fn a_pile_in_the_cube_is_keyed_by_its_cell() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_str("a", s(&["p", "p", "p"]))
            .with_str("b", s(&["u", "u", "v"]))
            .with_str("g", s(&["one", "two", "two"]))
            .with_float("n", vec![2.0, 3.0, 4.0]);
        let out = stack_cells(&df, "a", "b", "n", &["g"], None);
        assert_eq!(out.float_col(STACK_BASE).unwrap(), &vec![0.0, 2.0, 0.0]);
        assert_eq!(out.float_col("n").unwrap(), &vec![2.0, 5.0, 4.0]);
        assert_eq!(out.column_names().count(), df.column_names().count() + 1, "only the foot is added");

        let cut = DataFrame::new()
            .with_float(CELL_START, vec![0.0, 0.0, 1.0])
            .with_float(CELL_LOWER, vec![0.0, 0.0, 0.0])
            .with_str("g", s(&["one", "two", "two"]))
            .with_float("count", vec![1.0, 1.0, 1.0]);
        let out = stack_cells(&cut, "x", "y", "count", &["g"], None);
        assert_eq!(out.float_col(STACK_BASE).unwrap(), &vec![0.0, 1.0, 0.0]);
    }

    /// A pile split by two columns stacks every combination, the first column
    /// outermost, and each part keeps both columns for the mark to read.
    #[test]
    fn a_pile_split_by_two_columns_stacks_every_combination_in_order() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_str("k", s(&["A", "A", "A", "A"]))
            .with_str("c", s(&["q", "p", "q", "p"]))
            .with_str("g", s(&["b", "a", "a", "b"]))
            .with_float("v", vec![4.0, 1.0, 3.0, 2.0]);
        let out = super::apply(&df, &[Transform::Sum, Transform::Stack], "k", "v",
                               None, None, None, None, None, None, None, None, None, None, None, None,
                               &["c", "g"]);
        let (c, g) = (out.str_col("c").unwrap(), out.str_col("g").unwrap());
        let (top, base) = (out.float_col("v").unwrap(), out.float_col(STACK_BASE).unwrap());
        let row = |cv: &str, gv: &str| (0..out.len()).find(|&i| c[i] == cv && g[i] == gv).unwrap();
        // First appearance orders each column (q before p, b before a), so the
        // pile from the bottom is (q,b) 4, (q,a) 3, (p,b) 2, (p,a) 1.
        for ((cv, gv), (b, t)) in [(("q", "b"), (0.0, 4.0)), (("q", "a"), (4.0, 7.0)),
                                   (("p", "b"), (7.0, 9.0)), (("p", "a"), (9.0, 10.0))] {
            let i = row(cv, gv);
            assert_eq!((base[i], top[i]), (b, t), "({cv},{gv})");
        }
        assert_eq!(split_rank(&out, &["c", "g"]).map(|r| r.len()), Some(4));
        assert_eq!(split_rank(&out, &[]), None, "nothing splits: no ranks");
    }

    /// **`cumulative` adds each position to the ones before it, in the axis's order,
    /// within each split** (spec §5, 2026-10-11). The rows arrive out of order and
    /// two groups interleave; the total walks each group left to right, keeps the
    /// measure's own column, and with `share` ends every group at 1.
    #[test]
    fn cumulative_runs_a_total_per_group_in_the_axis_order() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_float("t", vec![3.0, 1.0, 2.0, 1.0, 3.0, 2.0])
            .with_str("g", s(&["a", "a", "a", "b", "b", "b"]))
            .with_float("v", vec![30.0, 10.0, 20.0, 1.0, 3.0, 2.0]);
        let run = |share: bool| super::apply(&df, &[Transform::Cumulative], "t", "v",
            None, None, None, None, None, None, None, None, None, None,
            share.then_some(&CumulativeSpec { share: Some(true), ..Default::default() }), None, &["g"]);
        let out = run(false);
        let (t, g) = (out.float_col("t").unwrap(), out.str_col("g").unwrap());
        let total = out.float_col(CELL_CUMULATIVE).unwrap();
        let at = |gv: &str, tv: f64| total[(0..out.len()).find(|&i| g[i] == gv && t[i] == tv).unwrap()];
        assert_eq!([at("a", 1.0), at("a", 2.0), at("a", 3.0)], [10.0, 30.0, 60.0]);
        assert_eq!([at("b", 1.0), at("b", 2.0), at("b", 3.0)], [1.0, 3.0, 6.0]);
        // The measure keeps each row's own value.
        assert_eq!(out.float_col("v").unwrap().iter().sum::<f64>(), 66.0);
        let shared = run(true);
        let total = shared.float_col(CELL_CUMULATIVE).unwrap();
        let last = |gv: &str| total[(0..shared.len())
            .find(|&i| shared.str_col("g").unwrap()[i] == gv && shared.float_col("t").unwrap()[i] == 3.0)
            .unwrap()];
        assert_eq!((last("a"), last("b")), (1.0, 1.0), "every group ends at 1");
    }

    /// **`start_from = "previous"` is the waterfall** (2026-11-06): each row's foot is
    /// the total before it, in its own group, written where a pile's foot goes; the
    /// total and the row's own value are as they were. `direction` names each row
    /// an increase or a decrease on both readings, unless the table has its own.
    #[test]
    fn cumulative_from_the_previous_total_writes_each_rows_foot() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_levels("item", s(&["Tax", "Revenue", "Costs"]), s(&["Revenue", "Costs", "Tax"]))
            .with_float("amount", vec![-20.0, 500.0, -290.0]);
        let run = |spec: Option<&CumulativeSpec>| super::apply(&df, &[Transform::Cumulative],
            "item", "amount", None, None, None, None, None, None, None, None, None, None, spec, None, &[]);
        let previous = CumulativeSpec { start_from: Some("previous".into()), ..Default::default() };
        let out = run(Some(&previous));
        assert_eq!(out.float_col(CELL_CUMULATIVE).unwrap(), &vec![190.0, 500.0, 210.0]);
        assert_eq!(out.float_col(STACK_BASE).unwrap(), &vec![210.0, 0.0, 500.0]);
        assert_eq!(out.float_col("amount").unwrap(), &vec![-20.0, 500.0, -290.0]);
        assert_eq!(out.str_col(DIRECTION).unwrap(), &s(&["decrease", "increase", "decrease"]));
        assert_eq!(out.levels(DIRECTION).unwrap().to_vec(), s(&DIRECTIONS));
        // Unset, nothing is written where a foot goes, and the direction is the same.
        let plain = run(None);
        assert!(plain.float_col(STACK_BASE).is_none());
        assert_eq!(plain.str_col(DIRECTION), out.str_col(DIRECTION));
        // As shares, the foot ends at the same scale as the total.
        let shared = run(Some(&CumulativeSpec { share: Some(true), start_from: Some("previous".into()), total: None }));
        assert_eq!(shared.float_col(STACK_BASE).unwrap()[2], 500.0 / 190.0);
        // `total = true` closes it: one more row, named `total`, from zero to the
        // final total, after the last category, one in each group.
        let closing = CumulativeSpec { start_from: Some("previous".into()), total: Some(true), ..Default::default() };
        let closed = run(Some(&closing));
        assert_eq!(closed.len(), 4);
        assert_eq!(closed.str_col("item").unwrap()[3], TOTAL_CATEGORY);
        assert_eq!(closed.float_col(STACK_BASE).unwrap()[3], 0.0);
        assert_eq!(closed.float_col(CELL_CUMULATIVE).unwrap()[3], 190.0);
        assert_eq!(closed.float_col("amount").unwrap()[3], 190.0);
        assert_eq!(closed.str_col(DIRECTION).unwrap()[3], "total");
        assert_eq!(crate::data::categories_across(&[&closed], "item").last().map(String::as_str),
                   Some(TOTAL_CATEGORY));
        let two = DataFrame::new()
            .with_str("item", s(&["a", "b", "a", "b"]))
            .with_str("g", s(&["p", "p", "q", "q"]))
            .with_float("amount", vec![10.0, -4.0, 3.0, 2.0]);
        let both = super::apply(&two, &[Transform::Cumulative], "item", "amount", None, None, None,
            None, None, None, None, None, None, None, Some(&closing), None, &["g"]);
        let ends: Vec<(String, f64)> = (0..both.len())
            .filter(|&i| both.str_col("item").unwrap()[i] == TOTAL_CATEGORY)
            .map(|i| (both.str_col("g").unwrap()[i].clone(), both.float_col(CELL_CUMULATIVE).unwrap()[i]))
            .collect();
        assert_eq!(ends, vec![("p".to_string(), 6.0), ("q".to_string(), 5.0)]);
        // A table's own `direction` is the table's.
        let own = df.clone().with_str(DIRECTION, s(&["x", "y", "z"]));
        let kept = super::apply(&own, &[Transform::Cumulative], "item", "amount", None, None, None,
            None, None, None, None, None, None, None, None, None, &[]);
        assert_eq!(kept.str_col(DIRECTION).unwrap(), &s(&["x", "y", "z"]));
    }

    /// A group with no rows at a position still has a total there: the total so far,
    /// or zero before its first row (2026-10-14). Found where a stacked running sum
    /// stood one group on zero in a bin the group below it lacked.
    #[test]
    fn cumulative_gives_every_group_a_total_at_every_position() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_float("t", vec![1.0, 2.0, 2.0, 3.0])
            .with_str("g", s(&["a", "a", "b", "b"]))
            .with_str("panel", s(&["p", "p", "p", "p"]))
            .with_float("v", vec![10.0, 20.0, 2.0, 3.0]);
        let out = super::apply(&df, &[Transform::Cumulative], "t", "v",
            None, None, None, None, None, None, None, None, None, None, None, None, &["g"]);
        let (t, g) = (out.float_col("t").unwrap(), out.str_col("g").unwrap());
        let total = out.float_col(CELL_CUMULATIVE).unwrap();
        let at = |gv: &str, tv: f64| (0..out.len()).find(|&i| g[i] == gv && t[i] == tv)
            .map(|i| total[i]);
        assert_eq!(out.len(), 6, "each group gains the one position it lacked");
        assert_eq!([at("a", 1.0), at("a", 2.0), at("a", 3.0)], [Some(10.0), Some(30.0), Some(30.0)],
            "`a` carries its total past its last row");
        assert_eq!([at("b", 1.0), at("b", 2.0), at("b", 3.0)], [Some(0.0), Some(2.0), Some(5.0)],
            "`b` is zero before its first row");
        // A carried row measured nothing, and keeps what is constant in its group.
        let added = (4..6).collect::<Vec<_>>();
        assert!(added.iter().all(|&i| out.float_col("v").unwrap()[i].is_nan()));
        assert!(added.iter().all(|&i| out.str_col("panel").unwrap()[i] == "p"));
        // With one group, or every group at every position, nothing is added.
        let full = super::apply(&df.take_rows(&[0, 1]), &[Transform::Cumulative], "t", "v",
            None, None, None, None, None, None, None, None, None, None, None, None, &["g"]);
        assert_eq!(full.len(), 2);
    }

    /// A category axis is added up in its declared order, a missing value adds
    /// nothing and stays missing, and `y(cumulative)` keeps the tally under its own
    /// name before the total takes the axis's column.
    #[test]
    fn cumulative_follows_declared_levels_and_keeps_the_tally() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_levels("k", s(&["low", "high", "mid", "low"]), s(&["low", "mid", "high"]))
            .with_float("v", vec![1.0, 100.0, 10.0, f64::NAN]);
        let out = super::apply(&df, &[Transform::Cumulative], "k", "v", None, None, None,
            None, None, None, None, None, None, None, None, None, &[]);
        let total = out.float_col(CELL_CUMULATIVE).unwrap();
        // Declared low, mid, high: the rows' own order would put high before mid.
        assert_eq!((total[0], total[2], total[1]), (1.0, 11.0, 111.0));
        assert!(total[3].is_nan(), "a missing value adds nothing and has no total");

        let rows = DataFrame::new().with_str("k", s(&["a", "b", "b", "c", "c", "c"]));
        let out = super::apply(&rows, &[Transform::Count, Transform::Cumulative], "k",
            CELL_CUMULATIVE, None, None, None, None, None, None, None, None, None, None, None, None, &[]);
        assert_eq!(out.float_col(CELL_COUNT).unwrap(), &vec![1.0, 2.0, 3.0]);
        assert_eq!(out.float_col(CELL_CUMULATIVE).unwrap(), &vec![1.0, 3.0, 6.0]);
    }

    /// **`places` is how many places each reading computes**, and nothing else
    /// moves: the curve's ends, the violin's blocks, the field's mesh and the fit's
    /// range are where they were, only sampled more or less finely. A fit and its
    /// band read the same count, so `ribbon * smooth_band + line * smooth` still
    /// meet at every place.
    #[test]
    fn places_sets_how_many_points_each_reading_computes() {
        let at = |n: usize| DensitySpec { places: Some(n), ..Default::default() };
        let xs: Vec<f64> = (0..40).map(|i| (i as f64 * 0.37).sin() * 3.0 + i as f64 * 0.1).collect();
        let curve = |spec: Option<&DensitySpec>| density(&DataFrame::new().with_float("x", xs.clone()), "x", "d", spec);
        let (plain, twelve) = (curve(None), curve(Some(&at(12))));
        assert_eq!(plain.len(), DEFAULT_CURVE_PLACES);
        assert_eq!(twelve.len(), 12);
        let ends = |f: &DataFrame| { let c = col(f, "x"); (c[0], c[c.len() - 1]) };
        assert_eq!(ends(&plain), ends(&twelve), "the same range, sampled more coarsely");

        assert_eq!(violin(Some(&at(16))).len(), 3 * 16, "sixteen places in each of three violins");

        let cells = density2d_cells(&two_modes(), "x", "y", Some(&at(32)));
        assert_eq!(cells.len(), 31 * 31, "a 32-place grid is 31 cells a side");

        let ys: Vec<f64> = xs.iter().enumerate().map(|(i, x)| x * 0.5 + (i % 3) as f64).collect();
        let pts: Vec<f64> = (0..40).map(|i| i as f64).collect();
        let df = xy(&pts, &ys);
        assert_eq!(smooth(&df, "x", "y", 10, None).len(), 10);
        assert_eq!(straight(&df, "x", "y", 7).len(), 7);
        let band = |f: fn(&DataFrame, &str, &str, Option<&ConfidenceSpec>) -> DataFrame, n: usize| {
            f(&df, "x", "y", Some(&ConfidenceSpec { level: None, places: Some(n), span: None }))
        };
        assert_eq!(band(smooth_band, 10).len(), 2 * 10, "a low and a high at each place");
        assert_eq!(band(straight_band, 7).len(), 2 * 7);
        assert_eq!(col(&band(smooth_band, 10), "x").iter().step_by(2).copied().collect::<Vec<_>>(),
                   *col(&smooth(&df, "x", "y", 10, None), "x"), "the band is computed where its line is");
    }

    // -----------------------------------------------------------------------
    // The earth's surface (ruled 2026-12-04): a cut reads coordinates, a size
    // reads the surface.
    // -----------------------------------------------------------------------

    const EARTH: Surface = Surface::Sphere { lat_limit: 90.0 };

    /// A cell near the pole covers less ground, so the same count there is a
    /// higher density. Checked against the area worked out by hand.
    #[test]
    fn a_density_over_bins_on_the_earth_divides_by_each_cells_own_area() {
        let df = DataFrame::new()
            .with_float("lon", vec![5.0, 5.0, 5.0, 5.0, 5.0, 5.0])
            .with_float("lat", vec![5.0, 5.0, 5.0, 5.0, 65.0, 65.0]);
        let spec = BinSpec { width: Some(10.0), ..Default::default() };
        let cells = bin2d_density(&df, "lon", "lat", Some(&spec), BinCut::default(), EARTH);
        let lat = cells.float_col(CELL_LOWER).unwrap();
        let dense = cells.float_col(FIELD_DENSITY).unwrap();
        // Ten degrees by ten: 10 × (sin 10° − sin 0°) and 10 × (sin 70° − sin 60°),
        // in square degrees.
        let deg = std::f64::consts::PI / 180.0;
        let area = |lo: f64, hi: f64| 10.0 * ((hi * deg).sin() - (lo * deg).sin()) / deg;
        for (i, &lo) in lat.iter().enumerate() {
            let count = if lo == 0.0 { 4.0 } else { 2.0 };
            let want = count / (6.0 * area(lo, lo + 10.0));
            assert!((dense[i] - want).abs() < 1e-12, "cell at {lo}°: {} for {want}", dense[i]);
        }
        assert_eq!(cells.len(), 2, "two cells hold rows");
        assert!(cells.float_col(CELL_COUNT).is_none(), "the cells hold densities, not counts");
        // At the equator a square degree of the earth is a square degree of the plane.
        assert!((area_of_earth(0.0, 1.0, 0.0, 1.0) - 1.0).abs() < 1e-4);
        assert_eq!(area_of_earth(0.0, 10.0, 90.0, 100.0), 0.0, "past the pole is no ground");
    }

    /// The kernel on the earth is a density: its cells, each times its own area of
    /// the earth, add up to the one whole the rows are.
    #[test]
    fn the_earths_kernel_estimate_adds_up_to_one() {
        let lon: Vec<f64> = (0..60).map(|i| 170.0 + (i % 10) as f64 * 0.8).collect();
        let lat: Vec<f64> = (0..60).map(|i| -40.0 + (i / 10) as f64 * 1.5).collect();
        let df = DataFrame::new().with_float("lon", lon).with_float("lat", lat);
        let cells = super::density2d_cells(&df, "lon", "lat", None, Smoothing::default(), EARTH);
        let (x0, x1, y0, y1, d) = (
            cells.float_col(CELL_START).unwrap(), cells.float_col(CELL_END).unwrap(),
            cells.float_col(CELL_LOWER).unwrap(), cells.float_col(CELL_UPPER).unwrap(),
            cells.float_col(FIELD_DENSITY).unwrap(),
        );
        let whole: f64 = (0..d.len()).map(|i| d[i] * area_of_earth(x0[i], x1[i], y0[i], y1[i])).sum();
        assert!((whole - 1.0).abs() < 0.02, "the estimate adds up to {whole}");
    }

    /// Near the equator the earth is nearly flat, so the kernel there gives the
    /// plane's number for the same width: the unit is a square degree in both.
    #[test]
    fn at_the_equator_the_earths_kernel_matches_the_planes() {
        let lon: Vec<f64> = (0..40).map(|i| (i % 8) as f64 * 0.1).collect();
        let lat: Vec<f64> = (0..40).map(|i| -0.25 + (i / 8) as f64 * 0.1).collect();
        let df = DataFrame::new().with_float("lon", lon).with_float("lat", lat);
        let width = Smoothing { x: Some(0.3), y: Some(0.3) };
        let peak = |surface| super::density2d_cells(&df, "lon", "lat", None, width, surface)
            .float_col(FIELD_DENSITY).unwrap().iter().copied().fold(0.0, f64::max);
        let (flat, earth) = (peak(Surface::Plane), peak(EARTH));
        assert!((earth / flat - 1.0).abs() < 0.01, "the plane's peak {flat}, the earth's {earth}");
    }

    /// The earth has no edge at 180°: rows on both sides of it are one crowd, and
    /// the estimate is highest on the meridian between them.
    #[test]
    fn the_earths_kernel_reads_across_the_180th_meridian() {
        // Three rows just west of 180°, one just east, and one far away so the
        // lattice spans the whole turn.
        let lon = vec![179.0, 179.5, 178.5, -179.0, 0.0];
        let lat = vec![0.0, 1.0, -1.0, 0.0, 0.0];
        let df = DataFrame::new().with_float("lon", lon).with_float("lat", lat);
        let width = Smoothing { x: Some(2.0), y: Some(2.0) };
        let cells = super::density2d_contour(&df, "lon", "lat", None, width, EARTH);
        assert!(!cells.is_empty());
        let field = kde2d_sphere(df.float_col("lon").unwrap(), df.float_col("lat").unwrap(),
            None, width, 90.0).expect("a field");
        assert!((field.x(field.nx - 1) - field.x(0) - 360.0).abs() < 1e-9, "the lattice spans the turn");
        // Its two edges are one meridian, so they hold one value at every latitude.
        for j in 0..field.ny {
            let (west, east) = (field.at(0, j), field.at(field.nx - 1, j));
            assert!((west - east).abs() <= 1e-9 * west.max(east).max(1e-300),
                "at {}°, {west} on one edge and {east} on the other", field.y(j));
        }
        // And the crowd there is the highest ground.
        let mid = (0..field.ny).min_by(|&a, &b| field.y(a).abs().total_cmp(&field.y(b).abs())).unwrap();
        assert!(field.at(0, mid) >= field.max() * 0.9, "the crowd at 180° is the peak");
    }

    /// One length on the earth: the shared smoothing is the same on both axes.
    #[test]
    fn on_the_earth_a_group_has_one_smoothing_length() {
        let df = DataFrame::new()
            .with_float("lon", (0..20).map(|i| i as f64).collect())
            .with_float("lat", (0..20).map(|i| (i % 5) as f64).collect());
        let (hx, hy) = density2d_own_bandwidths(&df, "lon", "lat", &[], EARTH);
        assert_eq!(hx.len(), 1);
        assert_eq!(hx, hy, "one length, given for both axes");
    }

    // ---- contour: the level sets of a measured field (spec §5, ruled 2026-12-10) ----

    /// A table of `v(x, y)` measured at every crossing of `xs` and `ys`, less `holes`.
    fn measured(xs: &[f64], ys: &[f64], holes: &[(f64, f64)], v: impl Fn(f64, f64) -> f64) -> DataFrame {
        let (mut cx, mut cy, mut cv) = (Vec::new(), Vec::new(), Vec::new());
        for &y in ys {
            for &x in xs {
                if holes.contains(&(x, y)) { continue; }
                cx.push(x); cy.push(y); cv.push(v(x, y));
            }
        }
        DataFrame::new().with_float("x", cx).with_float("y", cy).with_float("v", cv)
    }

    /// Each line's vertices, by ring, in order.
    fn lines(df: &DataFrame) -> Vec<(f64, Vec<(f64, f64)>)> {
        let (x, y, r, l) = (df.float_col("x").unwrap(), df.float_col("y").unwrap(),
            df.float_col(FIELD_RING).unwrap(), df.float_col(FIELD_LEVEL).unwrap());
        let mut out: Vec<(f64, f64, Vec<(f64, f64)>)> = Vec::new();
        for i in 0..x.len() {
            match out.last_mut() {
                Some((ring, _, pts)) if *ring == r[i] => pts.push((x[i], y[i])),
                _ => out.push((r[i], l[i], vec![(x[i], y[i])])),
            }
        }
        out.into_iter().map(|(_, l, p)| (l, p)).collect()
    }

    #[test]
    fn measured_levels_are_round_numbers_strictly_inside_the_range() {
        assert_eq!(measured_levels(94.0, 193.0, 6), vec![100.0, 120.0, 140.0, 160.0, 180.0]);
        assert_eq!(measured_levels(94.0, 193.0, 10), (10..=19).map(|k| k as f64 * 10.0).collect::<Vec<_>>());
        // Written as the digits a reader types, not as their binary neighbors.
        assert_eq!(measured_levels(0.0, 1.0, 5), vec![0.2, 0.4, 0.6, 0.8]);
        // The ends are never levels: a line at the lowest value would enclose everything.
        assert_eq!(measured_levels(0.0, 100.0, 4), vec![20.0, 40.0, 60.0, 80.0]);
        assert!(measured_levels(5.0, 5.0, 6).is_empty(), "a flat field has no level");
        assert!(measured_levels(f64::NAN, 1.0, 6).is_empty());
    }

    #[test]
    fn a_cone_is_traced_in_rings_at_their_radii() {
        let grid: Vec<f64> = (-20..=20).map(|k| k as f64 * 0.25).collect();
        let df = measured(&grid, &grid, &[], |x, y| (x * x + y * y).sqrt());
        let out = measured_contour(&df, "x", "y", "v", None, false);
        let ls = lines(&out);
        assert!(!ls.is_empty());
        // Rings of radius 5 and more leave the grid (it reaches 5 along an axis),
        // and are arcs ending at its border.
        for (level, pts) in ls.iter().filter(|(l, _)| *l < 5.0) {
            assert_eq!(pts.first(), pts.last(), "a ring inside the grid closes ({level})");
        }
        for (level, pts) in &ls {
            for &(x, y) in pts {
                let r = (x * x + y * y).sqrt();
                assert!((r - level).abs() < 0.05, "level {level}: vertex at radius {r}");
            }
        }
        // The value rides in the measure's own column, beside the level.
        assert_eq!(out.float_col("v"), out.float_col(FIELD_LEVEL));
    }

    #[test]
    fn uneven_spacing_is_traced_where_the_rows_are() {
        let df = measured(&[0.0, 1.0, 3.0, 7.0], &[0.0, 1.0, 2.0], &[], |x, _| x);
        let out = measured_contour(&df, "x", "y", "v", None, false);
        let ls = lines(&out);
        let two = ls.iter().find(|(l, _)| *l == 2.0).expect("a line at 2");
        assert!(two.1.iter().all(|&(x, _)| (x - 2.0).abs() < 1e-12), "{:?}", two.1);
        // One line per level: an open line comes out whole, not in two pieces.
        let levels: Vec<f64> = ls.iter().map(|(l, _)| *l).collect();
        let mut distinct = levels.clone();
        distinct.dedup();
        assert_eq!(levels, distinct, "each level is one line: {levels:?}");
    }

    #[test]
    fn a_hole_leaves_the_line_open() {
        let grid: Vec<f64> = (0..8).map(f64::from).collect();
        let whole = measured(&grid, &grid, &[], |x, y| (x - 3.5).powi(2) + (y - 3.5).powi(2));
        let holed = measured(&grid, &grid, &[(6.0, 3.0)], |x, y| (x - 3.5).powi(2) + (y - 3.5).powi(2));
        let closed = |df: &DataFrame| lines(&measured_contour(df, "x", "y", "v", None, false))
            .iter().filter(|(_, p)| p.first() == p.last()).count();
        assert!(closed(&holed) < closed(&whole), "a ring through the missing crossing opens");
    }

    #[test]
    fn a_value_at_the_level_counts_as_inside_it() {
        // Whole numbers on round levels, as a survey records them: a diagonal ramp
        // puts grid points exactly on every level. Each level is still one line
        // through those points, not pieces meeting at them, and no point makes a
        // line of its own.
        let grid: Vec<f64> = (0..5).map(f64::from).collect();
        let df = measured(&grid, &grid, &[], |x, y| x + y);
        let ls = lines(&measured_contour(&df, "x", "y", "v", Some(&crate::ir::ContourSpec { levels: Some(3), ..Default::default() }), false));
        assert_eq!(ls.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![2.0, 4.0, 6.0], "{ls:?}");
        for (level, pts) in &ls {
            assert!(pts.iter().all(|&(x, y)| (x + y - level).abs() < 1e-6), "{level}: {pts:?}");
        }
        for (_, pts) in &ls {
            let len: f64 = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
            assert!(len > 1e-6, "no line of no length");
        }
    }

    #[test]
    fn named_values_are_traced_as_named() {
        // `contour(at = )` (ruled 2026-12-12): one line at each value named, in
        // order whatever order they were written in, and none at a round number.
        let grid: Vec<f64> = (0..6).map(f64::from).collect();
        let df = measured(&grid, &grid, &[], |x, y| x + y);
        let at = crate::ir::ContourSpec { at: Some(vec![7.0, 2.5]), ..Default::default() };
        let ls = lines(&measured_contour(&df, "x", "y", "v", Some(&at), false));
        assert_eq!(ls.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![2.5, 7.0], "{ls:?}");
        for (level, pts) in &ls {
            assert!(pts.iter().all(|&(x, y)| (x + y - level).abs() < 1e-6), "{level}: {pts:?}");
        }
        // As bands, the lowest still starts at the lowest value, so they cover the grid.
        let bands = lines(&measured_contour(&df, "x", "y", "v", Some(&at), true));
        let mut starts: Vec<f64> = bands.iter().map(|(l, _)| *l).collect();
        starts.dedup();
        assert_eq!(starts, vec![0.0, 2.5, 7.0], "{bands:?}");
    }

    #[test]
    fn a_band_closes_along_the_border_and_a_line_does_not() {
        // A slope: every level set runs off the grid.
        let grid: Vec<f64> = (0..6).map(f64::from).collect();
        let df = measured(&grid, &grid, &[], |x, y| x + y);
        let open = lines(&measured_contour(&df, "x", "y", "v", None, false));
        assert!(open.iter().all(|(_, p)| p.first() != p.last()), "a line ends at the border");
        let closed = lines(&measured_contour(&df, "x", "y", "v", None, true));
        assert!(closed.iter().all(|(_, p)| p.first() == p.last()), "a band is a closed ring");
        // The lowest band starts at the lowest value, so the bands cover the grid.
        let (first, ring) = &closed[0];
        assert_eq!(*first, 0.0, "{closed:?}");
        for corner in [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0), (5.0, 5.0)] {
            assert!(ring.contains(&corner), "the lowest band reaches {corner:?}: {ring:?}");
        }
        assert!(open.iter().all(|(l, _)| *l > 0.0), "a line is never drawn at the lowest value");
        for (_, p) in &closed {
            assert!(p.iter().all(|&(x, y)| (0.0..=5.0).contains(&x) && (0.0..=5.0).contains(&y)),
                "the closing run lies on the border, not outside it");
        }
    }

    #[test]
    fn every_band_leaves_the_same_hole_where_the_table_has_a_gap() {
        // A slope with one crossing missing in the middle, above every level. Each
        // band goes around the gap, and every band must go around it on the same
        // line, through the measured crossings beside it. Read as a low value, the
        // gap pulled each level's edge a different distance into the cells around
        // it, and each lower band showed as a thin strip around the hole.
        let grid: Vec<f64> = (0..9).map(f64::from).collect();
        let df = measured(&grid, &grid, &[(4.0, 4.0)], |x, y| 100.0 + x + y);
        let bands = lines(&measured_contour(&df, "x", "y", "v", None, true));
        let near = |&(x, y): &(f64, f64)| (x - 4.0).abs() <= 1.0 && (y - 4.0).abs() <= 1.0;
        let mut holes: Vec<(f64, Vec<(f64, f64)>)> = Vec::new();
        for (level, pts) in &bands {
            let mut ring: Vec<(f64, f64)> = pts.iter().copied().filter(near).collect();
            if ring.is_empty() { continue; }
            ring.sort_by(|a, b| a.partial_cmp(b).unwrap());
            ring.dedup();
            holes.push((*level, ring));
        }
        // Every level below the crossings around the gap (106 and up) goes around
        // it, through those crossings. A higher level is a contour line that only
        // passes near the gap.
        let below: Vec<_> = holes.iter().filter(|(l, _)| *l < 106.0).collect();
        assert!(below.len() >= 2, "{holes:?}");
        for (level, ring) in &below {
            assert!(ring.iter().all(|&(x, y)| x.fract() == 0.0 && y.fract() == 0.0),
                "level {level}: the hole's edge runs through measured crossings: {ring:?}");
            assert_eq!(ring, &below[0].1, "level {level} cuts a hole of its own");
        }
    }
}
