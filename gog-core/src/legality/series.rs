//! The series a stroke draws, and how many positions each one holds.
//!
//! A `line`, `area`, `step`, `path` or `ribbon` runs through its positions, so a
//! series that holds one draws nothing. **The drawing owns that refusal**
//! (`render::svg::series`), because the series it draws are the rows one panel
//! keeps at one moment. A trial of an offered sentence has to know the answer
//! before anything is drawn (ruled 2026-12-21, from the 0.6.7 test round):
//! `path * mean + x(continent) + color(continent)` was offered `line * mean +
//! y(<column>)`, which passed its trial and was then refused by the drawing. So the
//! count of one cell is here, and the drawing and the trial both read it.

use super::*;

/// Whether a layer reads its rows two at a time, as the low and high ends of one
/// position: a `ribbon`, and a `line` or `step` drawing a pair transform's two
/// boundary curves.
pub(crate) fn reads_pairs(layer: &Layer) -> bool {
    layer.mark == Mark::Ribbon
        || (matches!(layer.mark, Mark::Line | Mark::Step)
            && layer.transforms.iter().any(is_pair_transform))
}

/// Whether this layer's series need two positions each: the path family, read as a
/// path. A layer cut by its own domain column has its refusal already, and the
/// hierarchy, flow, network and cluster readings lay their rows out in ways of
/// their own.
pub(crate) fn strokes_series(
    spec: &PlotSpec, layer: &Layer, data: &HashMap<String, DataFrame>,
) -> bool {
    let path = matches!(layer.mark,
        Mark::Line | Mark::Area | Mark::Step | Mark::Path | Mark::Ribbon);
    let laid_out = layer.transforms.iter().any(|t| matches!(t,
        Transform::Partition | Transform::Flow | Transform::Layout | Transform::Cluster));
    // One category is a slot, and a `step` outlines its slots, so it needs no second.
    let df = layer.data.as_ref().or(spec.data.as_ref()).and_then(|name| data.get(name));
    path && !laid_out && outlined_slots(spec, layer, df).is_none()
        && !splits_its_domain(spec, layer, data)
}

/// The layer that draws a lone position of this one, with the layer's own
/// transforms: a `point`, or for a pair of ends, the whisker an `interval` draws.
fn alone_layer(layer: &Layer) -> Layer {
    let mut l = layer.clone();
    l.mark = if reads_pairs(layer) { Mark::Interval } else { Mark::Point };
    l.transforms.retain(|t| *t != Transform::Stack);
    l
}

/// [`alone_layer`], as a sentence writes it: `point * mean`.
pub(crate) fn alone(layer: &Layer) -> String {
    dodge_chain(&alone_layer(layer), None)
}

/// The series of one cell, each with the number of positions it holds, in the
/// order the table first shows them. A cell is this layer's rows in one panel at
/// one moment, after its transforms.
///
/// `None` when the cell cannot be read with certainty: a violin, which is drawn
/// along its slot by a routine of its own, a position column that is not there, or
/// a split that is not text. The channels that split the rows are added to
/// `splits` as the sentence writes them.
pub(crate) fn positions_by_series(
    spec: &PlotSpec, layer: &Layer, df: &DataFrame, x_field: &str, y_field: &str,
    splits: &mut Vec<String>,
) -> Option<Vec<(String, usize)>> {
    let (series, ok) = series_of(spec, layer, df, x_field, y_field, splits)?;
    let pairs = reads_pairs(layer);
    Some(series.into_iter().map(|(key, rows)| {
        let positions = if pairs {
            rows.chunks_exact(2).filter(|p| ok[p[0]] && ok[p[1]]).count()
        } else {
            rows.iter().filter(|&&i| ok[i]).count()
        };
        (key, positions)
    }).collect())
}

/// How many values of one cell a stroke joins to nothing: a value with a break on
/// each side of it, where a row is missing or a limit left one out, or an end of the
/// series on one side and a break on the other. A series that holds one position in
/// all is not counted here, since [`positions_by_series`] names it.
///
/// Read in the order the stroke joins its rows: a `path` down the table, any other
/// along its domain, whose categories stand in the order `cats` gives. A `step * bin`
/// closes each bin's outline on its own, so a lone one draws and none is counted.
pub(crate) fn lone_positions(
    spec: &PlotSpec, layer: &Layer, df: &DataFrame, x_field: &str, y_field: &str,
    cats: (Option<&[String]>, Option<&[String]>),
) -> usize {
    if layer.mark == Mark::Step && layer.transforms.contains(&Transform::Bin) {
        return 0;
    }
    let Some((series, ok)) = series_of(spec, layer, df, x_field, y_field, &mut Vec::new()) else { return 0 };
    let turned = path_turned(spec, layer, df);
    let (domain, slots) = if turned { (y_field, cats.1) } else { (x_field, cats.0) };
    let place = |i: usize| -> f64 {
        if let Some(v) = df.float_col(domain) {
            return v[i];
        }
        df.str_col(domain).zip(slots)
            .and_then(|(c, s)| s.iter().position(|k| *k == c[i]))
            .map_or(f64::NAN, |k| k as f64)
    };
    let step = if reads_pairs(layer) { 2 } else { 1 };
    series.into_iter().map(|(_, rows)| {
        // One entry per position: where it is, and whether the stroke has it.
        let mut at: Vec<(f64, bool)> = rows.chunks_exact(step)
            .map(|p| (if layer.mark == Mark::Path { 0.0 } else { place(p[0]) }, p.iter().all(|&i| ok[i])))
            .filter(|(p, _)| p.is_finite())
            .collect();
        at.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let has = |k: Option<usize>| k.and_then(|k| at.get(k)).is_some_and(|&(_, drawn)| drawn);
        match at.iter().filter(|p| p.1).count() {
            0 | 1 => 0,
            _ => (0..at.len()).filter(|&k| {
                at[k].1 && !has(k.checked_sub(1)) && !has(Some(k + 1))
            }).count(),
        }
    }).sum()
}

/// The rows of each series of one cell, in the order the table first shows them, and
/// which rows have a place: a finite number or a category at each position, on a row
/// no limit left out.
#[allow(clippy::type_complexity)]
fn series_of(
    spec: &PlotSpec, layer: &Layer, df: &DataFrame, x_field: &str, y_field: &str,
    splits: &mut Vec<String>,
) -> Option<(Vec<(String, Vec<usize>)>, Vec<bool>)> {
    if slot_density(spec, layer, Some(df)).is_some() {
        return None;
    }
    // A row has a place when its number is finite, or when it names a category.
    let placed = |field: &str| -> Option<Vec<bool>> {
        if let Some(v) = df.float_col(field) {
            return Some(v.iter().map(|v| v.is_finite()).collect());
        }
        df.str_col(field).map(|s| vec![true; s.len()])
    };
    let (xs, ys) = (placed(x_field)?, placed(y_field)?);
    // Every channel that splits, splits, as `marks::split_series` reads them: a
    // categorical `color`, `group` and a mapped `pattern`. A measured color is a
    // ramp along the stroke and splits nothing.
    let mut fields: Vec<&str> = Vec::new();
    for ch in [Channel::Color, Channel::Group, Channel::Pattern] {
        let Some(d) = layer.encodings.get(&ch) else { continue };
        if df.str_col(&d.field).is_none() {
            if ch == Channel::Color { continue }
            return None;
        }
        let written = format!("`{}({})`", channel_name(&ch), d.field);
        if !splits.contains(&written) { splits.push(written) }
        if !fields.contains(&d.field.as_str()) { fields.push(&d.field) }
    }
    let cols: Vec<&Vec<String>> = fields.iter().filter_map(|f| df.str_col(f)).collect();

    // The rows of each series, in the order the table first shows each one.
    let n = xs.len().min(ys.len());
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut series: Vec<(String, Vec<usize>)> = Vec::new();
    for i in 0..n {
        let key = cols.iter()
            .map(|c| c.get(i).map_or("", String::as_str))
            .collect::<Vec<_>>()
            .join(", ");
        match index.get(&key) {
            Some(&at) => series[at].1.push(i),
            None => {
                index.insert(key.clone(), series.len());
                series.push((key, vec![i]));
            }
        }
    }
    let left_out = df.float_col(crate::data::LEFT_OUT);
    let ok = (0..n).map(|i| {
        xs[i] && ys[i] && !left_out.is_some_and(|m| m.get(i).is_some_and(|&v| v != 0.0))
    }).collect();
    Some((series, ok))
}

/// Every split that cuts this layer's rows, as the sentence writes it: the
/// channels a count saw, the facet, and `play` on a layer that plays.
pub(crate) fn written_splits(spec: &PlotSpec, layer: &Layer, channels: &[String]) -> Vec<String> {
    let mut out = channels.to_vec();
    if let Some(f) = &spec.facet {
        out.extend(f.col.as_ref().map(|c| format!("`| facet({c})`")));
        out.extend(f.row.as_ref().map(|r| format!("`/ facet({r})`")));
    }
    out.extend(layer.encodings.get(&Channel::Play).map(|d| format!("`play({})`", d.field)));
    out
}

/// The splits that leave **every** series of layer `li` one position, so that the
/// layer would draw nothing: an empty list when nothing splits it and it holds one.
/// `None` when a series holds two, and wherever the count is in doubt, since only a
/// layer that surely draws nothing costs a sentence its offer.
///
/// Read from the layer's own transforms, applied to the rows of each panel at each
/// moment as the drawing applies them. A cut, a fit and an estimate write positions
/// of their own, so a layer with one is not asked. `spec` is read after its scopes
/// are resolved, each layer holding its own channels.
pub(super) fn one_position_each(
    spec: &PlotSpec, data: &HashMap<String, DataFrame>, li: usize,
) -> Option<Vec<String>> {
    let layer = spec.layers.get(li)?;
    let writes_its_own = layer.transforms.iter().any(|t| {
        matches!(t, Transform::Bin | Transform::Density | Transform::Contour)
            || crate::transform::is_fitted(t)
    });
    if writes_its_own || !strokes_series(spec, layer, data) {
        return None;
    }
    let df = layer.data.as_ref().or(spec.data.as_ref()).and_then(|name| data.get(name))?;
    // A collision modifier moves a position and keeps it, so none is applied.
    let ts: Vec<Transform> = layer.transforms.iter()
        .filter(|t| !is_collision_modifier(t) && **t != Transform::Floor).cloned().collect();
    let (key, out) = layer_axes(spec, data, layer, df);
    // The measure a stroke is drawn at: a running total's own column, which has a
    // value at every position of every group, where the column it adds up has none on
    // a position the group had no row for; else the column on the axis, or for a
    // tally with none named, the tally's.
    let totals = crate::transform::accumulates(&ts).then_some(crate::transform::CELL_CUMULATIVE);
    let measures = [totals, Some(out), crate::transform::cell_measure(&ts)];
    let mut splits = Vec::new();
    for cell in cells_of(spec, layer, df) {
        let rows = cell.map(|idx| df.take_rows(&idx));
        let frame = apply_to(rows.as_ref().unwrap_or(df), layer, &ts, key, out, &split_fields_of(layer));
        let has = |f: &str| frame.float_col(f).is_some() || frame.str_col(f).is_some();
        let y = measures.iter().flatten().copied().find(|m| has(m))?;
        let series = positions_by_series(spec, layer, &frame, key, y, &mut splits)?;
        if series.is_empty() || series.iter().any(|(_, n)| *n != 1) {
            return None;
        }
    }
    Some(written_splits(spec, layer, &splits))
}

/// The rows of each panel at each moment this layer is drawn in, by index; `None`
/// for the one cell of a layer nothing cuts, which is its whole table. A column the
/// table does not have cuts nothing: that layer is drawn whole in every panel.
fn cells_of(spec: &PlotSpec, layer: &Layer, df: &DataFrame) -> Vec<Option<Vec<usize>>> {
    let facet = spec.facet.as_ref();
    let panels: Vec<&Vec<String>> = [facet.and_then(|f| f.col.as_deref()), facet.and_then(|f| f.row.as_deref())]
        .into_iter().flatten().filter_map(|c| df.str_col(c)).collect();
    let play = layer.encodings.get(&Channel::Play).map(|d| d.field.as_str());
    let (named, numbered) = (play.and_then(|p| df.str_col(p)), play.and_then(|p| df.float_col(p)));
    if panels.is_empty() && named.is_none() && numbered.is_none() {
        return vec![None];
    }
    let mut at: HashMap<(Vec<&str>, Option<&str>, u64), usize> = HashMap::new();
    let mut cells: Vec<Option<Vec<usize>>> = Vec::new();
    for r in 0..df.len() {
        // A missing moment is in no frame.
        let moment = match numbered.map(|c| c[r]) {
            Some(v) if !v.is_finite() => continue,
            Some(v) => v.to_bits(),
            None => 0,
        };
        let cell = (panels.iter().map(|c| c[r].as_str()).collect(), named.map(|c| c[r].as_str()), moment);
        let next = cells.len();
        let i = *at.entry(cell).or_insert(next);
        if i == next {
            cells.push(Some(Vec::new()));
        }
        if let Some(rows) = cells[i].as_mut() {
            rows.push(r);
        }
    }
    cells
}

/// Whether the drawing would refuse this sentence because no layer of it draws a
/// thing: every layer strokes its rows, and every series holds one position. A
/// trial asks it of a sentence nothing else refuses.
pub(crate) fn draws_no_series(spec: &PlotSpec, data: &HashMap<String, DataFrame>) -> bool {
    !spec.layers.is_empty()
        && (0..spec.layers.len()).all(|li| one_position_each(spec, data, li).is_some())
}

/// What to write where a stroke would draw nothing, because each of its series
/// holds one position: the mark that draws a position on its own, where a trial
/// draws it, else the same stroke without the channels that split it. `trial` is the
/// sentence with the stroke in it, every position it needs filled in; `with` is what
/// the offer adds to the chain (`` + y(<column>)``), for a position the reader has
/// not named. `None` when the stroke draws, or when neither way does.
pub(super) fn instead_of_lone_series(
    trial: &PlotSpec, data: &HashMap<String, DataFrame>, li: usize, with: &str,
) -> Option<String> {
    let splits = one_position_each(trial, data, li).filter(|s| !s.is_empty())?;
    let layer = &trial.layers[li];
    let m = mark_name(&layer.mark);
    let lead = format!("Split by {}, each `{m}` would then hold one position and draw nothing",
                       and_list(&splits));
    let mut dot = trial.clone();
    dot.layers[li] = alone_layer(layer);
    if trial_draws(&dot, data) {
        return Some(format!("{lead}, so use `{}{with}`, which draws each position on its own.",
                            alone(layer)));
    }
    let mut whole = trial.clone();
    let mut left_out = Vec::new();
    for ch in [Channel::Color, Channel::Group, Channel::Pattern] {
        if let Some(d) = whole.layers[li].encodings.remove(&ch) {
            whole.channels.remove(&ch);
            left_out.push(format!("`{}({})`", channel_name(&ch), d.field));
        }
    }
    (!left_out.is_empty() && trial_draws(&whole, data)).then(|| {
        format!("{lead}, so use `{}{with}` and leave out {}.", dodge_chain(layer, None),
                and_list(&left_out))
    })
}

/// What to add where a message offers this layer's own mark under another chain, and
/// each series of it would hold one position: [`instead_of_lone_series`]'s sentence,
/// led by a space, or nothing.
pub(super) fn lone_series_note(
    spec: &PlotSpec, data: &HashMap<String, DataFrame>, li: usize, chain: &[Transform],
) -> String {
    let mut trial = spec.clone();
    trial.layers[li].transforms = chain.to_vec();
    instead_of_lone_series(&trial, data, li, "").map_or(String::new(), |way| format!(" {way}"))
}

/// A column of numbers for a position a sentence leaves out, from the layer's own
/// table and not already on another position: what a reader would write where an
/// offer says `y(<column>)`, so that the offer can be tried.
pub(super) fn a_number_for(
    spec: &PlotSpec, data: &HashMap<String, DataFrame>, layer: &Layer,
) -> Option<String> {
    let df = layer.data.as_ref().or(spec.data.as_ref()).and_then(|name| data.get(name))?;
    let used: Vec<&str> = [Channel::X, Channel::Y, Channel::Z].iter()
        .filter_map(|ch| spec.position_for(layer, ch).map(|d| d.field.as_str())).collect();
    df.column_names()
        .find(|c| df.float_col(c).is_some() && !used.contains(c))
        .map(str::to_string)
}
