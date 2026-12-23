//! Scales: what a channel's stated domain, ticks, legend and axis may say.

use super::*;

// ---------------------------------------------------------------------------
// Scales
//
// A scale is a property of a binding, not an atom, so it is checked here beside
// the binding rather than in a table of its own. What can go wrong is different
// in kind from what goes wrong with a channel: a mapping is judged against the
// column's *type*, a scale against its *values*. `log` is the first thing in
// gog that a perfectly well-typed column can still fail.
// ---------------------------------------------------------------------------

/// Does this channel run along a scale at all?
///
/// Every channel that can carry a *continuous* column does, and for the same
/// reason: a scale answers "how far along?", which is a question only a
/// magnitude has. `shape` and `group` take a categorical column, where the
/// answer is "which one?" — there is no distance between circle and square for
/// a logarithm to compress.
pub(super) fn reads_a_scale(channel: &Channel) -> bool {
    matches!(
        channel,
        Channel::X | Channel::Y | Channel::Z | Channel::Color | Channel::Size | Channel::Opacity
    )
}

/// Why a channel [`reads_a_scale`] leaves out has no scale, said by `scale` and
/// `limits`, with what to do instead where there is something (the consistency
/// audit's F6). Every one of them was told it "distinguishes categories rather
/// than measuring them", which is false of `label(gold)`, a number printed as
/// text, and of `play(year)`, whose values are frames.
fn why_no_scale(c: &str, channel: &Channel) -> (String, &'static str) {
    match channel {
        Channel::Label => (
            "`label` prints each value as text rather than measuring it".into(),
            " To print fewer labels, filter the table first.",
        ),
        Channel::Play => (
            "`play` shows each value as a frame of its own rather than measuring it".into(),
            " To show fewer frames, filter the table first.",
        ),
        _ => (format!("`{c}` distinguishes categories rather than measuring them"), ""),
    }
}

/// Where a channel prints a column's numbers, for `decimals`, `short` and
/// `percent` (the consistency audit's F6, widened 2026-10-15). `label` prints
/// them as text, the three positions on an axis and `color`, `size` and
/// `opacity` in a key: there a stated format is written. `play` prints them in
/// its strip, which does not take a format yet. `group`, `shape` and `pattern`
/// print no number at all, so a format there means nothing.
enum Printed {
    Here,
    NotYet(String),
    Nothing(String),
}

fn where_numbers_print(c: &str, channel: &Channel) -> Printed {
    match channel {
        Channel::Label | Channel::X | Channel::Y | Channel::Z
        | Channel::Color | Channel::Size | Channel::Opacity => Printed::Here,
        Channel::Play =>
            Printed::NotYet("`play` names each frame in its strip, which chooses how to write it".into()),
        _ => Printed::Nothing(format!("`{c}` tells categories apart and prints no numbers")),
    }
}

/// Which axis a synthesizing transform writes to.
///
/// Orientation decides it: `bar * count + x(cat)` invents y, `bar * count +
/// y(cat)` invents x. True of every slot mark, not just `bar` — `interval *
/// bounds(lo, hi) + y(cat)` is the horizontal error bar whose extents are the
/// two named columns, so the axis it invents is x.
///
/// **In the cube the answer is `z`, and orientation never comes up.** A mark
/// that cuts both positions there has spent `x` and `y` on the two edges of its
/// footprint, so the axis left to write a tally to is the third one — which is
/// why there is no 3-D counterpart of the horizontal bar. The flat reading is
/// unchanged: which of `x`/`y` measures is a property of the pair, and
/// `slot_orient` reads it off the bindings.
///
/// `pub` since scale limits arrived (spec §10): a stated domain filters rows
/// *before* the statistics on the axis they group by and judges the computed
/// values on the axis they write, which is the same distinction `check_scale`
/// draws with `values_are_the_input`. Two copies of this `match` would be two
/// answers to one question, and this file records what that costs.
pub fn synth_axis(spec: &PlotSpec, layer: &Layer, df: Option<&DataFrame>) -> Channel {
    match (&layer.mark, df) {
        // A partition writes its depth (nested) or its cells' shares (crossed) to the
        // position its weight is not on, read off the bindings by the one rule both
        // its marks share (`partition_turned`), so a zone and its labels agree, and
        // a weight bound to `y` is a column like any other: checked, and cut by its
        // `limits`, as a weight on `x` always was.
        (_, _) if layer.transforms.contains(&Transform::Partition) => {
            match super::partition_turned(spec, layer) {
                true => Channel::X,
                false => Channel::Y,
            }
        }
        // A cluster tree writes the merge distance to the position its leaf
        // axis does not hold — read off the bindings, the `slot_orient` rule:
        // leaves on `x` grow the tree up `y`, leaves on `y` grow it along `x`.
        // A position naming `distance` is the tree's own and holds no leaves
        // (spec §8, a written column is a column): `x(distance) + y(<leaves>)`
        // lies the tree down, and `y(distance)` alone binds no leaf axis.
        (Mark::Path, _) if layer.transforms.contains(&Transform::Cluster) => {
            let names = |ch: &Channel, distance: bool| spec.position_for(layer, ch)
                .is_some_and(|d| (d.field == crate::transform::CLUSTER_DISTANCE) == distance);
            if names(&Channel::X, true)
                || (names(&Channel::Y, false) && !names(&Channel::X, false))
            {
                Channel::X
            } else {
                Channel::Y
            }
        }
        // A rule's tally is placed by the axis its key is not on (ruled 2026-12-21),
        // which `rule_axis` states for the renderer too.
        (Mark::Rule, Some(df)) if layer.transforms.contains(&Transform::Count) =>
            super::rule_axis(spec, df, layer).unwrap_or(Channel::Y),
        (m, _) if cuts_both_positions(m, space_of(spec)) && !has_no_measure_axis(m) => Channel::Z,
        // A bar that is one pile has no key axis, so its measure is on `y`: the rule
        // the plot's orientation states first (`is_one_pile`), asked here too so
        // the two cannot disagree about which axis the tally writes. They did, for a
        // `y` naming a column under a tally: the orientation drew one pile while this
        // sent the column to `slot_orient` as a key, so it was never checked and only
        // titled the pile's axis. That `y` is a key now in both, and the bar lies on
        // its side. A text that labels the pile is one pile too (`divides_one_slot`),
        // so the shares it prints are written to the axis the bar's are.
        (_, _) if is_one_pile(spec, layer, df) => Channel::Y,
        (_, _) if is_one_pile_sideways(spec, layer, df) => Channel::X,
        (_, Some(df)) if orients(spec, layer, df) => {
            let field = |ch: Channel| spec.position_for(layer, &ch).map_or("", |c| c.field.as_str());
            match layer_orient(layer, df, field(Channel::X), field(Channel::Y)) {
                Orient::Horizontal => Channel::X,
                Orient::Vertical => Channel::Y,
            }
        }
        _ => Channel::Y,
    }
}

/// What a layer's stated domains keep, and what they cut (spec §10).
///
/// One authority for the question, because the renderer filters on it and
/// `check_limits` reports on it: a count that disagreed with the rows actually
/// dropped would be the silent-drop failure wearing a diagnostic.
pub struct LimitCut {
    /// One entry per row of the frame this was computed against.
    pub keep: Vec<bool>,
    /// `(channel, column, excluded)` for every stated domain that cut something.
    pub cuts: Vec<(Channel, String, usize)>,
    /// Beside each entry of `cuts`, the rows it cut: a joined mark breaks at a row its
    /// measure's limits cut, and not at one its domain's did (`svg::cut_rows`).
    pub gone: Vec<Vec<bool>>,
    pub total: usize,
}

impl LimitCut {
    /// Nothing stated, or nothing outside it — the overwhelmingly common case.
    pub fn is_empty(&self) -> bool {
        self.cuts.is_empty()
    }
    /// Every row cut: an empty panel with fabricated axes unless someone refuses.
    pub fn takes_everything(&self) -> bool {
        !self.cuts.is_empty() && !self.keep.iter().any(|&k| k)
    }
}

/// Apply this layer's stated domains to a frame.
///
/// Only the bindings whose **values are the input** take part: on the axis a
/// transform writes there is no column yet to filter, and the limit judges the
/// computed values instead (§10's ordering rule, which a limit inherits from
/// being a scale property rather than restating).
pub fn limit_cut(spec: &PlotSpec, layer: &Layer, df: &DataFrame) -> LimitCut {
    limit_cut_except(spec, layer, df, [false; 2], [false; 2])
}

/// Whether a layer's rows are the corners of shapes on a map: the regions of a
/// boundary, or a path.
///
/// **`limits` on a map's positions chooses the window, and such a layer is cut at its
/// edge rather than losing rows** (ruled 2026-12-23; `render::geo::regions_in_box`).
/// Everywhere else a row outside `limits` is an observation the reader asked to leave
/// out. A corner is not one: without it the corners on either side were joined, and
/// the country was another shape. A layer that places its rows, a `point` or a `text`,
/// still leaves out the ones outside, and says so.
///
/// Its other channels are judged as before, so `color(v, limits = )` leaves out rows.
/// A path with a transform is drawn from rows the transform read, which `limits`
/// chooses first (spec §10).
pub fn traces_a_shape(spec: &PlotSpec, layer: &Layer) -> bool {
    matches!(spec.coord, crate::ir::CoordSpace::Map(_)) && match layer.mark {
        Mark::Zone => layer.encodings.contains_key(&Channel::Group)
            && !super::spaces::cuts_into_cells(&layer.transforms)
            && super::field_geometry(layer).is_none(),
        Mark::Path => layer.transforms.is_empty(),
        // A label that names a region stands in the part of it the map shows.
        Mark::Text => spec.names_regions(layer).is_some(),
        _ => false,
    }
}

/// The turn a map's longitudes are counted in, where its `limits` state both ends
/// (`render::geo::window_turn`). The row filter and the renderer both read it, so a row
/// is kept by the count it is drawn on.
pub fn longitude_turn(spec: &PlotSpec) -> Option<(f64, f64)> {
    matches!(spec.coord, crate::ir::CoordSpace::Map(_)).then(|| crate::render::geo::window_turn(
        crate::scale::domain_of(spec.axis_def(&Channel::X)))).flatten()
}

/// [`limit_cut`], leaving out the ends a page wrote on `x` and `y`.
///
/// **A page's end is a layout, not a claim about the data** (`Fit::shared_domain_x`).
/// A page lines its plots up by writing one range into each plot's `limits`, and a
/// `limits` both sets the scale and selects rows. The bin cut and a density's
/// support already ignore the page's ends; the row filter did not, so a range the
/// page took from two histograms' bin centers, inside their own rows, dropped the
/// rows past it with no message: `bar * bin + x(life)` beside itself counted 140
/// of 142 countries, and drawn alone, 142 (found 2026-11-03). Only the ends the
/// author stated select rows here, which is what the user was told by
/// `check_limit_rows` before the page wrote anything.
pub fn limit_cut_except(
    spec: &PlotSpec, layer: &Layer, df: &DataFrame, page_x: [bool; 2], page_y: [bool; 2],
) -> LimitCut {
    let total = df.len();
    let mut keep = vec![true; total];
    let mut cuts = Vec::new();
    let mut gone = Vec::new();
    let synth = synth_axis(spec, layer, Some(df));
    // **A layer read over two positions writes neither of them** (ruled 2026-12-04).
    // `zone * bin * mean + x(table) + y(depth)` groups by both columns and paints its
    // answer on `color`, so `y`'s values are input as much as `x`'s. `synth_axis`
    // still answers `y` for a flat zone, its fallback, and taking that answer here
    // kept the rows a `y` limit excludes: they were binned, their cells hidden past
    // the axis, and their means still set the key's range, with no note.
    let two_d = super::measure::reads_two_dimensions(&layer.mark, &layer.transforms, space_of(spec));

    let shapes = traces_a_shape(spec, layer);

    for channel in ALL_CHANNELS {
        if !reads_a_scale(&channel) || (shapes && matches!(channel, Channel::X | Channel::Y)) {
            continue;
        }
        // The axis a statistic writes: its values do not exist yet.
        if !layer.transforms.is_empty() && channel == synth
            && !(two_d && matches!(channel, Channel::X | Channel::Y))
        {
            continue;
        }
        let Some(def) = binding_of(spec, layer, &channel) else { continue };
        if !crate::scale::has_limits(Some(def)) {
            continue;
        }
        // `outside = "end"` keeps a row past the limits, drawn as the end it passed.
        if def.keeps_outside() && matches!(channel, Channel::Color | Channel::Size | Channel::Opacity) {
            continue;
        }
        // **Nor does a channel that reads what the statistic writes** (ruled
        // 2026-12-22): `zone * mean + color(price, limits = …)` paints the means,
        // so the limits judge the means, as `y`'s judge a bar's. Cutting the rows
        // first took the mean of whatever was left, and a cell whose mean is 40
        // was painted as 20.
        if reads_a_computed_value(spec, layer, Some(df), &channel) {
            continue;
        }
        let Some(col) = df.float_col(&def.field) else { continue };
        let page = match channel {
            Channel::X => page_x,
            Channel::Y => page_y,
            _ => [false; 2],
        };
        let (lo, hi) = crate::scale::domain_of(Some(def));
        let (lo, hi) = (lo.filter(|_| !page[0]), hi.filter(|_| !page[1]));
        let turn = longitude_turn(spec).filter(|_| channel == Channel::X);
        let inside = |v: f64| crate::scale::within_domain(lo, hi,
            turn.map_or(v, |t| crate::render::geo::within_turn(v, t)));
        // Counted per binding rather than per row, so two domains cutting the
        // same row each say so — the reader needs to know which limit did it,
        // and the totals are reported separately from the rows kept.
        let mut mine = vec![false; total];
        for (i, &v) in col.iter().enumerate().take(keep.len()) {
            if !inside(v) {
                keep[i] = false;
                mine[i] = true;
            }
        }
        let cut = mine.iter().filter(|&&g| g).count();
        if cut > 0 {
            cuts.push((channel, def.field.clone(), cut));
            gone.push(mine);
        }
    }
    LimitCut { keep, cuts, gone, total }
}

/// Does `channel` read a number this layer's own transform writes, on a channel
/// that is not a position?
///
/// Two ways it can. The transform makes the number under a name of its own
/// (`color(count)` under `zone * count`, `names_a_written_column`), or it reduces
/// the column the channel names, in place (`color(price)` under `zone * mean`, and
/// `size(life)` beside `y(life)` under `point * mean`). Either way the number does
/// not exist until the transform has run, so a `limits` on the channel judges the
/// answer and never the rows behind it: §10's ordering rule, which `y` on a bar
/// already followed.
///
/// Asked by the row filter above, which leaves such a channel out, and by the
/// renderer, which judges it after the transform. One predicate, so no channel is
/// judged twice or not at all.
pub fn reads_a_computed_value(
    spec: &PlotSpec, layer: &Layer, df: Option<&DataFrame>, channel: &Channel,
) -> bool {
    if layer.transforms.is_empty() || matches!(channel, Channel::X | Channel::Y | Channel::Z) {
        return false;
    }
    let Some(field) = binding_of(spec, layer, channel).map(|d| d.field.as_str()) else { return false };
    if super::columns::names_a_written_column(spec, layer, df, channel, field) {
        return true;
    }
    if !layer.transforms.iter().any(|t| super::chain::reads_a_column(t) || crate::transform::is_fitted(t)) {
        return false;
    }
    let reduced = match super::measure::reads_two_dimensions(&layer.mark, &layer.transforms, space_of(spec)) {
        true => super::measure::measure_field(spec, layer),
        false => spec.position_for(layer, &synth_axis(spec, layer, df)).map(|d| d.field.as_str()),
    };
    reduced == Some(field)
}

/// The binding for a channel, wherever it lives — on the layer or the plot.
///
/// Positions resolve through `position_for` (the layer's own column, else the
/// axis's), so the two kinds of channel answer the same question the same way.
pub(super) fn binding_of<'a>(spec: &'a PlotSpec, layer: &'a Layer, channel: &Channel) -> Option<&'a ChannelDef> {
    match channel {
        Channel::X | Channel::Y | Channel::Z => spec.position_for(layer, channel),
        other => layer.encodings.get(other),
    }
}

/// Check a scale override against the column it is applied to.
///
/// `values_are_the_input` is false on the axis a transform *writes*. The raw
/// column is not what gets scaled there, so its values say nothing about whether
/// the result can be placed: `bar * sum + y(profit, scale = "log")` is well
/// formed over negative profits that sum to a positive total, and refusing it on
/// the raw column would be a false alarm. What actually failed to place is
/// reported by the renderer, which is the only stage that can see it.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_scale(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    df: &DataFrame,
    actual: VarType,
    channel: &Channel,
    values_are_the_input: bool,
) {
    let scaled_channel = reads_a_scale(channel);
    // Nothing said about scaling — the overwhelmingly common case.
    if def.scale.is_none() && def.base.is_none() && def.exponent.is_none() {
        return;
    }

    // A categorical channel has no "how far along?" for a scale to answer.
    if !scaled_channel {
        let (why, _) = why_no_scale(c, channel);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{what}` on `{c}({field})`: {why}, so there is no scale for it to run \
                 along. Drop `{what}`.",
                what = match (def.scale.is_some(), def.base.is_some(), def.exponent.is_some()) {
                    (true, true, _) => "scale` and `base",
                    (true, _, true) => "scale` and `exponent",
                    (false, true, _) => "base",
                    (false, _, true) => "exponent",
                    _ => "scale",
                }
            ),
        });
        return;
    }

    // A base belongs to a logarithm and to nothing else. There is no base of a
    // linear scale, so `base = 2` without one is a request the engine cannot
    // honor in any way — silently ignoring it is the outcome forbidden here.
    if def.base.is_some() && def.scale != Some(ScaleType::Log) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, base = …)` has no scale to be the base of. A base belongs to \
                 a logarithm — add `scale = \"log\"`, or remove the base."
            ),
        });
        return;
    }

    // An exponent belongs to a power scale by the same rule (ruled 2026-12-02).
    if def.exponent.is_some() && def.scale != Some(ScaleType::Power) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, exponent = …)` has no scale to be the exponent of. An \
                 exponent belongs to a power scale — add `scale = \"power\"`, or remove the \
                 exponent."
            ),
        });
        return;
    }

    match def.scale.as_ref().unwrap_or(&ScaleType::Linear) {
        // The default. Saying it out loud is allowed and means nothing extra —
        // except on a date column, where "linear" would mean *un*-dating the
        // axis into raw epoch seconds. Honoring that silently would draw an
        // axis labeled 1.7B; ignoring it silently is forbidden outright.
        ScaleType::Linear => {
            if df.time_unit(field).is_some() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"linear\")` — `{field}` is a date column, \
                         and a date always reads as a calendar. If you truly want raw epoch \
                         numbers, store the column as numbers before plotting."
                    ),
                });
            }
        }

        // The time scale comes from the column's type, like `category` does: a
        // date column is already temporal, so saying so is allowed and means
        // nothing extra. On anything else it is unanswerable — the engine
        // cannot know whether 20656 is a day, a second, or a year.
        ScaleType::Time => {
            // A name only the transform writes (`y(count)`) is no column to store as
            // dates, so the one direction is to remove the scale (2026-12-22).
            if !values_are_the_input && actual_type(df, field).is_none() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"time\")` — `{c}` carries what the \
                         transform computed, which is not a date. Remove the scale."
                    ),
                });
            } else if df.time_unit(field).is_none() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"time\")` — `{field}` is not a date column, \
                         and a number alone does not say what moment it is. Store it as dates, \
                         or as date-times, before plotting; gog reads the calendar from the \
                         column's type."
                    ),
                });
            }
        }

        // The one scale whose refusal cannot be written once, because what
        // *removing it* leaves behind depends on the column underneath. On text
        // it leaves the categorical axis you already had, so "remove it" is the
        // whole answer. On a number it leaves the **continuous** axis the caller
        // was trying to escape, so the same sentence sends them in a circle —
        // which is what it did until 2026-07-28, having been written for the text
        // column and then handed to everyone. §12 asks a diagnostic to say what to
        // do, and a direction that does not lead anywhere fails that test as
        // squarely as no direction at all.
        //
        // **On a text column it is now allowed and means nothing extra** (ruled
        // 2026-07-28), which is the allowance `linear` has on a number and `time`
        // has on a date. It was a refusal until then, and that was a Law-2
        // exception hiding in plain sight: three scales chosen from the column's
        // type, two of them sayable out loud, one refused. The comment on the
        // `Time` arm above even names the parallel — *"the time scale comes from
        // the column's type, like `category` does"* — and the code then broke it
        // two arms later.
        //
        // **On anything else it is Illegal rather than Unsupported**, and that is
        // a ruling and not an inability (spec §18). A scale refines *how* a
        // measured column is placed; **which kind of axis you get is the column's
        // type**, and every other cell of this match already enforces exactly
        // that: `log` on text, `linear` on a date, `time` on a number. Category on
        // a number is the fourth cell of that table and was the only one filed as
        // "not built yet". Two further reasons, both in §18: a category position
        // is a *rank over the whole column*, which is transform-shaped rather than
        // scale-shaped (§10 opens by drawing that very line); and nothing is lost,
        // since one slot per distinct value is a text column and cutting a number
        // into ranges is `bin`.
        //
        // **Each direction names one edit that renders**, which is the lesson of
        // the 2026-07-28 surface refusal. Converting the column is only half the
        // edit — a reader who does exactly that and keeps `scale = "category"`
        // used to land in the text branch and be refused a second time, for a new
        // reason, having done what they were told. That trap is gone now that text
        // is allowed, but the directions still say it, because they should read
        // the same whichever way that ruling later goes.
        ScaleType::Category => {
            // The axis a transform writes does not carry this column's values, so
            // the column's type says nothing about what lands there — and advice
            // about converting it would be advice about the wrong numbers.
            if !values_are_the_input {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"category\")` — `{c}` carries what the \
                         transform computed, not `{field}`, and a computed number has no \
                         distinct values to give slots to. Remove the scale."
                    ),
                });
            } else if df.time_unit(field).is_some() {
                // A date carries a distinct moment per row, so one slot per
                // distinct value is one slot per row. The column has to be
                // coarsened to the period actually meant before it is a category
                // at all — the sentence `facet` gives a date column.
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"category\")` — `{field}` is a date column, \
                         and one slot per distinct moment is one slot per row. Format it as the \
                         period you mean, the year or the month, and drop the scale: a text \
                         column gets a categorical axis from its type."
                    ),
                });
            } else if actual == VarType::Continuous {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"category\")` — a scale says how a measured \
                         column is placed; whether an axis measures at all is the column's type. \
                         Removing the scale alone would leave the continuous axis you were trying \
                         to escape. Store `{field}` as a categorical column before plotting, and \
                         drop the scale. To cut the numbers into ranges instead, use `bin`."
                    ),
                });
            }
        }

        // **A power scale is the log scale's sibling** (ruled 2026-12-02): each
        // value placed at its power, the square root at `exponent = 0.5`. It asks
        // the questions the log arm below asks, in the same order, and differs in
        // two answers. Its one parameter has no default, since no single power is
        // the obvious one the way base 10 is, so it is required. And zero has a
        // place, which is what a square root of a count has over a logarithm; only
        // the values below zero have none.
        ScaleType::Power => {
            match def.exponent {
                None => {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{c}({field}, scale = \"power\")` needs an exponent to raise \
                             each value to. Write it beside the scale: `exponent = 0.5` for a \
                             square root, `exponent = 2` for a square."
                        ),
                    });
                    return;
                }
                Some(p) if !p.is_finite() || p <= 0.0 => {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{c}({field}, exponent = {p})` is not an exponent a power \
                             scale can use — it must be a number greater than 0, or the axis \
                             would run backwards or collapse to one point. Use 0.5 for a square \
                             root, or 2 for a square."
                        ),
                    });
                    return;
                }
                Some(_) => {}
            }
            if actual == VarType::Discrete {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"power\")` needs a continuous column to \
                         raise to a power, but `{field}` is categorical. A categorical column \
                         already gets a categorical axis — remove `scale = \"power\"`."
                    ),
                });
                return;
            }
            if df.time_unit(field).is_some() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"power\")` — `{field}` is a date column, \
                         and a moment in time has no power: the calendar's zero is an arbitrary \
                         origin. Put the power scale on the measured axis instead, or remove \
                         the scale."
                    ),
                });
                return;
            }
            if !values_are_the_input {
                return;
            }
            let warp = crate::scale::Warp::Power(def.exponent.unwrap_or(1.0));
            if let Some(u) = crate::scale::unplaceable_by(df, field, warp).filter(|_| !low_end_holds(def)) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"power\")` has no place for {} of {} rows — \
                         a power scale places values from zero up, and `{field}` reaches {}. \
                         Filter those rows before plotting, or use a linear scale.",
                        u.count, u.total, u.smallest,
                    ),
                });
            }
        }

        ScaleType::Log => {
            // log base 1 is a division by zero and a base at or below zero has
            // no logarithm at all. `scale::log_base` falls back to 10 so the
            // renderer cannot emit infinities, but falling back silently would
            // draw a picture nobody asked for.
            if let Some(b) = def.base {
                if !b.is_finite() || b <= 1.0 {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{c}({field}, base = {b})` is not a base a logarithm can have — \
                             it must be greater than 1. Use 10 (the default), 2 for doublings, \
                             or `exp(1)` for e-foldings."
                        ),
                    });
                    return;
                }
            }
            if actual == VarType::Discrete {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"log\")` needs a continuous column to \
                         take the logarithm of, but `{field}` is categorical. A categorical column \
                         already gets a categorical axis — remove `scale = \"log\"`."
                    ),
                });
                return;
            }
            // A moment in time is a point on an interval scale: its zero —
            // the epoch — is an arbitrary convention, and a logarithm measured
            // from an arbitrary zero measures nothing.
            if df.time_unit(field).is_some() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"log\")` — `{field}` is a date column, and \
                         a moment in time has no logarithm: the calendar's zero is an arbitrary \
                         origin. Log the measured axis instead, or remove the scale."
                    ),
                });
                return;
            }
            if !values_are_the_input {
                return;
            }
            if let Some(u) = crate::scale::unplaceable(df, field).filter(|_| !low_end_holds(def)) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({field}, scale = \"log\")` has no place for {} of {} rows — a \
                         logarithm is undefined at zero and below, and `{field}` reaches {}. \
                         Filter those rows before plotting, or use a linear scale.",
                        u.count, u.total, u.smallest,
                    ),
                });
            }
        }
    }
}

/// Check a stated domain against the channel and column it is stated on (§10).
///
/// The row-counting half is `check_limit_rows`, which needs the frame and the
/// whole layer; this half needs only the binding, and answers the three
/// questions that make a domain meaningless before any row is read.
/// **`tick_count` reaches a narrower set than `limits`, and the line between them
/// is the point** (spec §10). Both describe the scale, so both ride the binding —
/// but `limits` states a **domain**, which every magnitude channel has, while this
/// states how many ticks an **axis** gets, and only the three positions draw one.
///
/// A legend is not a short axis. It names three rows structurally, both ends and
/// the middle, and on a log scale that middle is the geometric mean √(min·max)
/// rather than the midpoint — so its rows are derived from the scale's shape, not
/// chosen. A denser color bar is a real and drawable thing; it is a property of
/// the *legend*, which is furniture, so it would arrive through `theme()` and not
/// here. Refused with that direction rather than accepted and ignored.
/// `decimals` rounds the numbers a channel prints: `label(life, decimals = 1)`,
/// `y(rate, decimals = 1)`.
///
/// Printed by a label, an axis and a key (`Printed::Here`). Refused where no
/// number is printed, on a column of text, which has no number to round, and
/// past ten places, which is a mistake about the number rather than a style.
/// Where the numbers are written another way, a log axis, a date or a map, is
/// [`check_number_place`]'s.
pub(super) fn check_decimals(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: Option<VarType>,
    channel: &Channel,
) {
    let Some(d) = def.decimals else { return };
    match where_numbers_print(c, channel) {
        Printed::Here => {}
        Printed::NotYet(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `{c}({field}, decimals = {d})` is valid grammar, but this engine \
                     does not round the numbers `{c}` prints: {why}. Leave `decimals` \
                     out."
                ),
            });
            return;
        }
        Printed::Nothing(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{c}({field}, decimals = {d})`: {why}, so there is nothing to \
                     round. Leave `decimals` out."
                ),
            });
            return;
        }
    }
    if actual == Some(VarType::Discrete) || def.scale == Some(ScaleType::Category) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, decimals = {d})`: `{field}` is read as categories, \
                 names rather than numbers, so there is no number to round. Leave \
                 `decimals` out. If its values are numbers, make the column numeric in the \
                 host language first."
            ),
        });
        return;
    }
    if d > 10 {
        let d = if d == u32::MAX { "…".to_string() } else { d.to_string() };
        let carried = if d == "…" { "that many".to_string() } else { d.clone() };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, decimals = {d})`: a measurement does not carry {carried} \
                 decimal places. Write a number from 0 to 10."
            ),
        });
    }
}

/// `short` writes a large number short, with K, M, B or T:
/// `label(population, short = TRUE)` prints 3.81B, and on an axis each tick
/// takes its own letter.
///
/// Judged as `decimals` is, and for its reasons. Only a `short` asked for is
/// judged. Set to false it is the default, and there is nothing to drop.
pub(super) fn check_short(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: Option<VarType>,
    channel: &Channel,
) {
    if def.short != Some(true) {
        return;
    }
    match where_numbers_print(c, channel) {
        Printed::Here => {}
        Printed::NotYet(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `{c}({field})` with `short` set to true is valid grammar, but this \
                     engine does not write the numbers `{c}` prints short: {why}. Leave \
                     `short` out."
                ),
            });
            return;
        }
        Printed::Nothing(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{c}({field})` with `short` set to true: {why}, so there is no \
                     number to write short. Leave `short` out."
                ),
            });
            return;
        }
    }
    if actual == Some(VarType::Discrete) || def.scale == Some(ScaleType::Category) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field})` with `short` set to true: `{field}` is read as \
                 categories, names rather than numbers, so there is no number to write \
                 short. Leave `short` out. If its values are numbers, make the column \
                 numeric in the host language first."
            ),
        });
    }
}

/// `percent` writes a number as a percent: `y(proportion, percent = TRUE)`
/// prints 0.25 as 25% (ruled 2026-10-15). Judged as `short` is, and refused
/// beside `short`, since the two are two ways to write one number.
pub(super) fn check_percent(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: Option<VarType>,
    channel: &Channel,
) {
    if def.percent != Some(true) {
        return;
    }
    match where_numbers_print(c, channel) {
        Printed::Here => {}
        Printed::NotYet(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `{c}({field})` with `percent` set to true is valid grammar, but \
                     this engine does not write the numbers `{c}` prints as percents: \
                     {why}. Leave `percent` out."
                ),
            });
            return;
        }
        Printed::Nothing(why) => {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{c}({field})` with `percent` set to true: {why}, so there is no \
                     number to write as a percent. Leave `percent` out."
                ),
            });
            return;
        }
    }
    if actual == Some(VarType::Discrete) || def.scale == Some(ScaleType::Category) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field})` with `percent` set to true: `{field}` is read as \
                 categories, names rather than numbers, so there is no number to write as \
                 a percent. Leave `percent` out. If its values are numbers, make the column \
                 numeric in the host language first."
            ),
        });
        return;
    }
    if def.short == Some(true) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field})` asks for both `short` and `percent`, two ways to write \
                 one number. Keep one of them."
            ),
        });
    }
}

/// Where a stated format cannot be written, though the channel prints numbers:
/// a date, a log axis, an axis or a key left out, a map's degrees, a space with
/// no axis, and a partition's ring number. Asked once per binding, so the three
/// arguments share one message.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_number_place(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    layer: &Layer,
    def: &ChannelDef,
    c: &str,
    field: &str,
    channel: &Channel,
    is_time: bool,
) {
    let (decimals, short, percent) =
        (def.decimals, def.short == Some(true), def.percent == Some(true));
    if decimals.is_none() && !short && !percent {
        return;
    }
    if !matches!(where_numbers_print(c, channel), Printed::Here) {
        return;
    }
    let mut asked: Vec<String> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    if let Some(d) = decimals {
        asked.push(format!("`decimals = {d}`"));
        names.push("`decimals`");
    }
    if short {
        asked.push("`short` set to true".into());
        names.push("`short`");
    }
    if percent {
        asked.push("`percent` set to true".into());
        names.push("`percent`");
    }
    let asked = asked.join(" and ");
    let names = names.join(" and ");
    let position = matches!(channel, Channel::X | Channel::Y | Channel::Z);
    let key = matches!(channel, Channel::Color | Channel::Size | Channel::Opacity);
    let refuse = |out: &mut Vec<Diagnostic>, kind: DiagnosticKind, why: String| {
        out.push(Diagnostic {
            kind,
            message: format!("gog: `{c}({field})` with {asked}: {why} Leave {names} out."),
        });
    };

    if is_time {
        refuse(out, DiagnosticKind::Illegal, format!(
            "`{field}` holds dates, and a date is written as a date, so there is no number \
             to write this way."));
        return;
    }
    if position {
        match spec.coord {
            CoordSpace::Map(_) if *channel != Channel::Z => {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Unsupported,
                    message: format!(
                        "gog: `{c}({field})` with {asked} is valid grammar, but this engine \
                         does not write a map's axes another way: a map writes them in \
                         degrees. Leave {names} out."
                    ),
                });
                return;
            }
            CoordSpace::Globe(_) | CoordSpace::Nest | CoordSpace::Network(_) => {
                refuse(out, DiagnosticKind::Illegal,
                    "this space draws no axis, so it prints no numbers to write.".into());
                return;
            }
            _ => {}
        }
        if def.scale == Some(ScaleType::Log) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `{c}({field})` with {asked} is valid grammar, but this engine does \
                     not write a log axis's numbers another way: a log axis writes them as \
                     the powers of its base or the quantities they name. Leave {names} out, or \
                     draw the axis on a linear scale."
                ),
            });
            return;
        }
        if writes_no_numbers(layer) {
            let why = match layer.transforms.contains(&Transform::Partition) {
                true => "a partition draws its axes without numbers",
                false => "a flow with `same_places` or `layered` set to true draws no axis",
            };
            refuse(out, DiagnosticKind::Illegal,
                format!("{why}, so there is no number to write this way."));
            return;
        }
        if def.axis == Some(false) {
            refuse(out, DiagnosticKind::Illegal,
                "its axis is left out (`axis` set to false), so it prints no numbers.".into());
            return;
        }
    }
    if key && def.legend == Some(false) {
        refuse(out, DiagnosticKind::Illegal,
            "its key is left out (`legend` set to false), so it prints no numbers.".into());
        return;
    }
    if (short || percent)
        && field == crate::transform::NODE_DEPTH
        && layer.transforms.contains(&Transform::Partition)
    {
        refuse(out, DiagnosticKind::Illegal,
            "a ring's number is its level in the hierarchy, 1 for the top, not an amount, \
             so it is not written short or as a percent.".into());
    }
}

///
/// Not asked of a layer whose axes carry no numbers, as [`check_ticks`] is not: every
/// tick there is refused whatever it is (`refuse_ticks`), and one answer is enough.
pub(super) fn check_tick_count(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: VarType,
    channel: &Channel,
    layer: &crate::ir::Layer,
) {
    let Some(n) = def.tick_count.filter(|_| !writes_no_numbers(layer)) else { return };

    if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `tick_count` on `{c}({field})`: `{c}` has no axis, so there are no \
                 ticks to count. Put `tick_count` on a position, `x`, `y` or `z`, or drop it."
            ),
        });
        return;
    }

    // A category axis has one slot per level: the levels *are* the ticks, so a
    // count would have to invent or hide one. `order()` is the atom for choosing
    // which appear in what sequence, and filtering is the atom for choosing which
    // appear at all — the same two directions `limits` gives on a category.
    if actual == VarType::Discrete {
        let n = crate::ir::count::shown(n);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, tick_count = {n})` — `{field}` is text, and a categorical \
                 axis has one tick per category, so the count is the data's rather than \
                 yours. To label only some of them, list their names as `ticks`. To change \
                 which categories appear, filter the table before plotting; to change their \
                 order, use `order({field})`."
            ),
        });
        return;
    }

    // Two is the fewest that describes an axis: one tick shows a position and no
    // direction, and zero is an axis with no scale on it. Reported rather than
    // clamped, because a `tick_count = 1` is a mistake about what a tick is and
    // silently drawing five would leave the caller believing otherwise.
    if n < 2 {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, tick_count = {n})` — an axis needs at least two ticks to \
                 show a direction as well as a place. Ask for 2 or more, or leave \
                 `tick_count` off for the default of 5."
            ),
        });
    }
    // **A count too large to hold is refused**, as `bin`'s and `density`'s are: the
    // wire reads one as `usize::MAX`, and the axis drew with a note that printed
    // 18446744073709551615 ticks. A count that fits is honored up to the axis's own
    // most and said in a note, as before, so nothing that drew stops drawing.
    if n == usize::MAX {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, tick_count = …)` is a count too large to hold. An axis \
                 draws at most {} ticks, so ask for that many or fewer, or leave \
                 `tick_count` off for the default of 5.",
                crate::render::ticks::MAX_TICKS
            ),
        });
    }
}

/// `x(year, ticks = c(1952, 1972, 1992, 2007))`: the tick positions the caller
/// chooses (ruled 2026-12-03). Judged here for what the binding states; a tick the
/// fitted axis does not reach is refused where the axis is drawn, since only the
/// drawing knows how far a fitted axis runs past its data.
pub(super) fn check_ticks(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: VarType,
    channel: &Channel,
    layer: &crate::ir::Layer,
) {
    let Some(stated) = def.ticks.as_ref().filter(|_| !writes_no_numbers(layer)) else { return };
    let mut refuse = |message: String| out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });

    // The channels `tick_count` reaches, for its reason: only a position draws an
    // axis, and a legend names its rows by the scale's ends and middle.
    if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
        refuse(format!(
            "gog: `ticks` on `{c}({field})`: `{c}` has no axis, so there are no ticks to \
             place. Put `ticks` on a position, `x`, `y` or `z`, or drop it."));
        return;
    }
    // On a categorical axis the list names the categories to label (ruled
    // 2026-12-22). Where the ticks go is still the data's: each category keeps its
    // place, and the list says which of them are written. Whether each name is on
    // the axis is asked where the axis is drawn, since layers with tables of their
    // own can each hold some of its categories.
    let at = match (stated, actual == VarType::Discrete) {
        (crate::ir::Ticks::At(at), false) => at,
        (crate::ir::Ticks::Names(names), true) => {
            let mut sorted = names.clone();
            sorted.sort();
            if let Some(w) = sorted.windows(2).find(|w| w[0] == w[1]) {
                refuse(format!(
                    "gog: `{c}({field}, ticks = …)` names \"{}\" twice. One category takes one \
                     tick, so leave the second one out.", w[0]));
            }
            return;
        }
        (crate::ir::Ticks::At(_), true) => {
            refuse(format!(
                "gog: `{c}({field}, ticks = …)` — `{field}` is text, so the ticks of its axis \
                 are its categories. List the names of the categories to label, as text. To \
                 change their order, use `order({field})` or declare the order of the \
                 categories; to change which appear, filter the table before plotting."));
            return;
        }
        (crate::ir::Ticks::Names(_), false) => {
            refuse(format!(
                "gog: `{c}({field}, ticks = …)` lists text, and `{field}` is not a column of \
                 text, so its ticks are places on the axis: numbers, or dates on a date axis. \
                 Names are for a categorical axis."));
            return;
        }
    };
    if def.tick_count.is_some() {
        refuse(format!(
            "gog: `{c}({field})` states both `ticks` and `tick_count`. `tick_count` sets \
             a target number of ticks on round numbers, and `ticks` lists their exact \
             places, so the two answer one question. Keep one of them."));
    }
    if def.free {
        refuse(format!(
            "gog: `{c}({field}, ticks = …)` with `free` — a freed axis is fitted to each \
             panel's own rows, and one list of ticks cannot fall inside every panel's \
             range. Drop `free`, or drop `ticks` and let each panel choose its own."));
    }
    if at.iter().any(|v| !v.is_finite()) {
        refuse(format!(
            "gog: `{c}({field}, ticks = …)` holds a missing value. Every tick is a place \
             on the axis, so leave the missing one out."));
        return;
    }
    if at.len() < 2 {
        refuse(format!(
            "gog: `{c}({field}, ticks = …)` states one tick, and an axis needs at least two \
             to show a direction as well as a place. State two or more, or leave `ticks` \
             off."));
        return;
    }
    if at.len() > crate::render::ticks::MAX_TICKS {
        refuse(format!(
            "gog: `{c}({field}, ticks = …)` states {} ticks, and an axis draws at most {}. \
             State fewer.",
            at.len(), crate::render::ticks::MAX_TICKS));
    }
    let mut sorted = at.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if let Some(w) = sorted.windows(2).find(|w| w[0] == w[1]) {
        refuse(format!(
            "gog: `{c}({field}, ticks = …)` states the tick at {} twice. One place takes one \
             tick, so leave the second one out.",
            crate::render::number::fmt_label_num(w[0])));
    }
    match crate::scale::warp_of(Some(def)) {
        Some(crate::scale::Warp::Log(_)) if sorted[0] <= 0.0 => refuse(format!(
            "gog: `{c}({field}, scale = \"log\", ticks = …)` puts a tick at {}, and a \
             logarithm is undefined at zero and below, so a log axis has no place for \
             it. Leave it out, or use a linear scale.",
            crate::render::number::fmt_label_num(sorted[0]))),
        Some(crate::scale::Warp::Power(_)) if sorted[0] < 0.0 => refuse(format!(
            "gog: `{c}({field}, scale = \"power\", ticks = …)` puts a tick at {}, and a \
             power scale starts at zero, so it has no place below it. Leave it out.",
            crate::render::number::fmt_label_num(sorted[0]))),
        _ => {}
    }
}

/// Whether a value with no place on a log or a power scale is drawn as the stated
/// low end: `outside = "end"` under a stated low end, which every such value is
/// below.
fn low_end_holds(def: &ChannelDef) -> bool {
    def.keeps_outside() && crate::scale::domain_of(Some(def)).0.is_some()
}

/// The second way to draw a value past the limits, offered by the two notes that
/// say one was left out, on the channels that have it.
pub fn or_at_the_end(channel: &str) -> &'static str {
    match channel {
        "color" => ", or set `outside` to \"end\" to paint them in the color of the end they passed",
        "size" => ", or set `outside` to \"end\" to draw them at the size of the end they passed",
        "opacity" => ", or set `outside` to \"end\" to draw them at the opacity of the end they passed",
        _ => "",
    }
}

/// `outside`, what becomes of a value past a channel's `limits` (ruled 2026-12-22).
///
/// Three refusals. It belongs on the channels that measure and are not positions: a
/// mark drawn at an axis's end shows a value it does not have, which a reader
/// cannot tell from a value that is there. It needs `limits`, since without them no
/// value is outside. And a category has no range to be outside of.
pub(super) fn check_outside(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    let kind = |layer: Option<&Layer>, field: &str| {
        layer.and_then(|l| l.data.as_ref()).or(spec.data.as_ref())
            .and_then(|name| data.get(name))
            .and_then(|df| actual_type(df, field))
    };
    let plot = [(Channel::X, &spec.x), (Channel::Y, &spec.y), (Channel::Z, &spec.z)];
    let written = plot.iter().filter_map(|(c, d)| d.as_ref().map(|d| (None, c, d)))
        .chain(spec.layers.iter().flat_map(|l| l.encodings.iter().map(move |(c, d)| (Some(l), c, d))));
    let mut messages: Vec<String> = Vec::new();
    for (layer, channel, def) in written {
        if def.outside.is_none() { continue }
        let (c, field) = (channel_name(channel), &def.field);
        let stated = matches!(def.limits, Some([Some(_), _]) | Some([_, Some(_)]));
        let message = if matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            format!(
                "gog: `outside` on `{c}({field})`: a mark drawn at the end of an axis would show \
                 a value it does not have. `outside` belongs on a `color`, `size` or `opacity` \
                 that measures a number. Drop `outside`, and widen the `limits` of `{c}` to draw \
                 the values past them."
            )
        } else if !reads_a_scale(channel) {
            let (why, instead) = why_no_scale(c, channel);
            format!(
                "gog: `outside` on `{c}({field})`: {why}, so there is no range along it for a \
                 value to be outside of. Drop `outside`.{instead}"
            )
        } else if kind(layer, field) == Some(VarType::Discrete) {
            format!(
                "gog: `outside` on `{c}({field})`: `{field}` is text, and a category has no range \
                 to be outside of. Drop `outside`."
            )
        } else if !stated {
            format!(
                "gog: `outside` on `{c}({field})` says what becomes of a value outside the \
                 `limits`, and `{c}` has none, so no value is outside. Write the two ends as \
                 `limits`, or drop `outside`."
            )
        } else {
            continue;
        };
        messages.push(message);
    }
    messages.sort();
    messages.dedup();
    out.extend(messages.into_iter().map(|message| Diagnostic { kind: DiagnosticKind::Illegal, message }));
}

/// `levels` and `at`, a color scale in classes (ruled 2026-12-23).
///
/// A class is a stretch of a measured scale that takes one color, so there has to be
/// a scale, and its legend has to be able to show the classes. That is `color` on
/// numbers or dates. On an axis there is nothing to cut, since each mark stands at
/// its own value, and `bin` is the word for putting values in intervals there. A
/// `size` and an `opacity` do measure, so classes are lawful on them; their legends
/// draw three sample marks and have no way to show a cut, so they are refused as not
/// drawn rather than as wrong.
pub(super) fn check_classes(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    use crate::render::ticks::MAX_TICKS as MOST;
    let kind = |layer: Option<&Layer>, field: &str| {
        layer.and_then(|l| l.data.as_ref()).or(spec.data.as_ref())
            .and_then(|name| data.get(name))
            .and_then(|df| actual_type(df, field))
    };
    let plot = [(Channel::X, &spec.x), (Channel::Y, &spec.y), (Channel::Z, &spec.z)];
    let written = plot.iter().filter_map(|(c, d)| d.as_ref().map(|d| (None, c, d)))
        .chain(spec.layers.iter().flat_map(|l| l.encodings.iter().map(move |(c, d)| (Some(l), c, d))));
    let mut found: Vec<(DiagnosticKind, String)> = Vec::new();
    for (layer, channel, def) in written {
        let word = match (def.levels, &def.at) {
            (None, None) => continue,
            (Some(_), _) => "levels",
            (None, Some(_)) => "at",
        };
        let (c, field) = (channel_name(channel), &def.field);
        let message = if matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            format!(
                "gog: `{word}` on `{c}({field})`: an axis places each value where it is, so \
                 there is no color to cut into classes. `{word}` belongs on a `color` that \
                 measures a number. Drop `{word}`. To group the values of `{field}` along the \
                 axis, use `bin`, as in `bar * bin`."
            )
        } else if matches!(channel, Channel::Size | Channel::Opacity) {
            found.push((DiagnosticKind::Unsupported, format!(
                "gog: `{word}` on `{c}({field})` is valid grammar, but only `color` is drawn in \
                 classes, because its legend can show where they are cut. Drop `{word}`, or map \
                 `{field}` to `color` instead."
            )));
            continue;
        } else if !reads_a_scale(channel) {
            let (why, instead) = why_no_scale(c, channel);
            format!(
                "gog: `{word}` on `{c}({field})`: {why}, so there is no range along it to cut \
                 into classes. Drop `{word}`.{instead}"
            )
        } else if kind(layer, field) == Some(VarType::Discrete) {
            format!(
                "gog: `{word}` on `{c}({field})`: `{field}` is text, and each category already \
                 has a color of its own, so there is no range to cut into classes. Drop `{word}`."
            )
        } else if def.levels.is_some() && def.at.is_some() {
            format!(
                "gog: `{c}({field})` takes `levels` or `at`, not both: `at` names the values to \
                 cut the colors at, so it already says how many classes there are. Keep one of \
                 the two."
            )
        } else if let Some(n) = def.levels {
            if n < 2 {
                format!(
                    "gog: `{c}({field}, levels = {n})` asks for {}, and it takes two or more \
                     classes to tell one value from another. Write `levels = 2` or more, or leave \
                     `levels` out for a smooth ramp.",
                    if n == 0 { "no class" } else { "one class" }
                )
            } else if n > MOST {
                format!(
                    "gog: `{c}({field}, levels = {n})` asks for {n} classes, and a legend shows at \
                     most {MOST}. Ask for fewer, or leave `levels` out for a smooth ramp."
                )
            } else {
                continue;
            }
        } else {
            let mut at = def.at.clone().unwrap_or_default();
            at.sort_by(|a, b| a.total_cmp(b));
            let (lo, hi) = crate::scale::domain_of(Some(def));
            // A cut on a column of dates is named as the date it is.
            let unit = layer.and_then(|l| l.data.as_ref()).or(spec.data.as_ref())
                .and_then(|name| data.get(name)).and_then(|df| df.time_unit(field));
            let num = |v: f64| match unit {
                Some(unit) => crate::time::fmt_moment(v, unit),
                None => crate::render::number::fmt_label_num(v),
            };
            let past = at.iter().copied()
                .find(|&v| lo.is_some_and(|l| v <= l) || hi.is_some_and(|h| v >= h));
            if at.is_empty() {
                format!(
                    "gog: `{c}({field}, at = …)` names no value. Give one or more values of \
                     `{field}` to cut the colors at, or write `levels` for cuts at round numbers."
                )
            } else if at.iter().any(|v| !v.is_finite()) {
                format!(
                    "gog: `{c}({field}, at = …)` names a value that is not a number. Give numbers \
                     in the units of `{field}`."
                )
            } else if at.len() >= MOST {
                format!(
                    "gog: `{c}({field}, at = …)` cuts the colors into {} classes, and a legend \
                     shows at most {MOST}. Name fewer values.",
                    at.len() + 1
                )
            } else if let Some(w) = at.windows(2).find(|w| w[0] == w[1]) {
                format!(
                    "gog: `{c}({field}, at = …)` names {} twice. The colors are cut once at each \
                     value, so name it once.",
                    num(w[0])
                )
            } else if matches!(crate::scale::warp_of(Some(def)), Some(crate::scale::Warp::Log(_))) && at[0] <= 0.0 {
                format!(
                    "gog: `{c}({field}, scale = \"log\", at = …)` cuts the colors at {}, and a \
                     logarithm is undefined at zero and below, so no value can be under that cut. \
                     Leave it out.",
                    num(at[0])
                )
            } else if let Some(v) = past {
                let (side, end, below) = match lo {
                    Some(l) if v <= l => ("low", l, "below"),
                    _ => ("high", hi.unwrap_or(f64::NAN), "above"),
                };
                format!(
                    "gog: `{c}({field}, at = …)` cuts the colors at {}, and the {side} end of \
                     `limits` is {}, so the class {below} that cut can hold no value. Move the cut \
                     inside the limits, or leave it out.",
                    num(v), num(end)
                )
            } else {
                continue;
            }
        };
        found.push((DiagnosticKind::Illegal, message));
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found.dedup_by(|a, b| a.1 == b.1);
    out.extend(found.into_iter().map(|(kind, message)| Diagnostic { kind, message }));
}

pub(super) fn check_limits(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: VarType,
    channel: &Channel,
) {
    let scaled_channel = reads_a_scale(channel);
    let Some([lo, hi]) = def.limits else { return };
    if lo.is_none() && hi.is_none() {
        // `limits = c(NA, NA)` says nothing, which is what saying nothing says.
        return;
    }

    // Same reason a scale is refused there: `shape` and `group` answer *which
    // one?*, and there is no distance between a circle and a square for a
    // domain to be an interval of.
    if !scaled_channel {
        let (why, instead) = why_no_scale(c, channel);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `limits` on `{c}({field})`: {why}, so there is no range along it for \
                 limits to cut. Drop `limits`.{instead}"
            ),
        });
        return;
    }

    // ggplot2 gives discrete limits a second meaning — select and reorder the
    // categories — which is one word doing two jobs, told apart only by the
    // column's type. gog has an atom for that job already, so this points at it
    // rather than growing the word (spec §10, §13).
    if actual == VarType::Discrete {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field}, limits = …)` — `{field}` is text, and a category has no \
                 range to lie inside. To choose which categories appear, filter the table \
                 before plotting; to change the order they appear in, use `order({field})`."
            ),
        });
        return;
    }

    // A pair that runs backwards or has no width is refused by `check_reverse`,
    // which reads every binding as written, an axis a transform writes included.
    // Nothing more is judged of it here.
    if let (Some(l), Some(h)) = (lo, hi) {
        if !(l < h) { return; }
    }

    // A logarithm is undefined at zero and below, so an end there is an end the
    // axis cannot reach. Refused for the same reason a base ≤ 1 is: falling back
    // silently would draw a range nobody asked for.
    // A power scale's axis starts at zero, so an end below it is refused by the
    // same rule.
    if matches!(def.scale.as_ref(), Some(ScaleType::Power)) {
        for (which, end) in [("lower", lo), ("upper", hi)] {
            if let Some(v) = end {
                if v < 0.0 {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{c}({field}, scale = \"power\", limits = …)` puts its {which} \
                             end at {v}, and a power scale places values from zero up. Use 0 or \
                             a larger end."
                        ),
                    });
                    return;
                }
            }
        }
    }
    if matches!(def.scale.as_ref(), Some(ScaleType::Log)) {
        for (which, end) in [("lower", lo), ("upper", hi)] {
            if let Some(v) = end {
                if v <= 0.0 {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{c}({field}, scale = \"log\", limits = …)` puts its {which} end \
                             at {v}, and a logarithm is undefined at zero and below. Use a \
                             positive end — on a log axis the bottom is a small number, never 0."
                        ),
                    });
                    return;
                }
            }
        }
    }
}

/// What a layer's stated domains actually cut, said out loud (§10, §12).
///
/// The rule is not *never drop a row* but *never drop one in silence*, and a
/// limit is the one place where dropping is the instruction rather than a
/// surprise — which is why this is an Assumption where the same condition under
/// `scale = "log"` is a refusal. Taking **every** row is the exception: that is
/// an empty panel with fabricated axes, the failure §12 has been burned by three
/// times, so it is fatal and names the range the column actually has.
pub(super) fn check_limit_rows(out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: &DataFrame, layer: &Layer) {
    check_shapes_in_window(out, spec, df, layer);
    let cut = limit_cut(spec, layer, df);
    if cut.is_empty() {
        return;
    }
    let fatal = cut.takes_everything();
    for (channel, field, excluded) in &cut.cuts {
        let c = channel_name(channel);
        let def = binding_of(spec, layer, channel);
        // The guarded read: a malformed pair cut nothing, so it is not reported
        // on here — `check_limits` has already named it as the typo it is.
        let (lo, hi) = crate::scale::domain_of(def);
        // A temporal domain is quoted back as dates. The caller wrote
        // `as.Date("2024-03-01")`; answering with 1709251200 tells them nothing
        // they can act on, which is the whole of what §12 asks a message for.
        // `fmt_moment` is the same one the legends use, and says so.
        let unit = df.time_unit(field);
        let end = |v: Option<f64>| match (v, unit) {
            (Some(v), Some(u)) => crate::time::fmt_moment(v, u),
            (Some(v), None) => format!("{v}"),
            (None, _) => "…".to_string(),
        };
        let shown = format!("[{}, {}]", end(lo), end(hi));
        if fatal {
            let span = df.float_col(field).map(|col| {
                let mn = col.iter().copied().filter(|v| v.is_finite()).fold(f64::INFINITY, f64::min);
                let mx = col.iter().copied().filter(|v| v.is_finite()).fold(f64::NEG_INFINITY, f64::max);
                format!("{} to {}", end(Some(mn)), end(Some(mx)))
            });
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{c}({field}, limits = …)` leaves no rows at all — {} does not meet \
                     {shown}, so the panel would be empty with axes drawn over nothing. Widen \
                     the limits, or remove them.",
                    span.map(|s| format!("`{field}` runs {s}, which"))
                        .unwrap_or_else(|| format!("`{field}`")),
                ),
            });
        } else {
            out.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: format!(
                    "gog: `{c}({field}, limits = …)` excludes {excluded} of {} rows, which fall \
                     outside {shown}. Stating limits is what removes them — widen the limits if \
                     they should be drawn{}.",
                    cut.total,
                    or_at_the_end(c),
                ),
            });
        }
    }
}

/// A map's window that no shape of a layer reaches (ruled 2026-12-23), refused as a
/// domain that leaves no rows is. The shapes themselves are asked and not their
/// corners, so a window inside one county draws that county.
///
/// How many shapes a window leaves out is counted where they are cut, and said there
/// (`svg::plane`).
fn check_shapes_in_window(out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: &DataFrame, layer: &Layer) {
    if !traces_a_shape(spec, layer) {
        return;
    }
    let (Some(x), Some(y)) = (spec.position_for(layer, &Channel::X), spec.position_for(layer, &Channel::Y))
    else { return };
    let (lon, lat) = (crate::scale::domain_of(Some(x)), crate::scale::domain_of(Some(y)));
    if [lon.0, lon.1, lat.0, lat.1].iter().all(Option::is_none) || df.is_empty() {
        return;
    }
    let open = |(lo, hi): (Option<f64>, Option<f64>)| (lo.unwrap_or(f64::NEG_INFINITY), hi.unwrap_or(f64::INFINITY));
    let turn = longitude_turn(spec);
    let counted = |of: crate::render::geo::Around| match turn {
        Some(turn) => crate::render::geo::once_around(df, &x.field, &y.field, of, turn),
        None => df.clone(),
    };
    let (what, shapes) = match layer.encodings.get(&Channel::Group).filter(|_| layer.mark != Mark::Path) {
        Some(g) => ("region", crate::render::geo::regions_in_box(
            &counted(crate::render::geo::Around::Regions(&g.field)), &x.field, &y.field, &g.field, open(lon), open(lat), false)),
        None => {
            let series: Vec<&str> = [Channel::Color, Channel::Group, Channel::Pattern].iter()
                .filter_map(|ch| layer.encodings.get(ch).map(|d| d.field.as_str()))
                .filter(|f| df.str_col(f).is_some()).collect();
            ("path", crate::render::geo::paths_in_box(&counted(crate::render::geo::Around::Paths(&series)),
                &x.field, &y.field, &series, open(lon), open(lat), false))
        }
    };
    if shapes.all.is_empty() || !shapes.kept.is_empty() {
        return;
    }
    let end = |v: Option<f64>| v.map_or("…".to_string(), |v| format!("{v}"));
    let covers = |field: &str| df.float_col(field).map(|col| {
        let (lo, hi) = col.iter().filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
        format!("`{field}` runs {lo} to {hi}")
    }).unwrap_or_default();
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `limits` leaves no {what} on the map: none reaches the window \
             [{}, {}] by [{}, {}], so the panel would be empty with axes drawn over nothing. \
             {} and {}. Widen the limits, or remove them.",
            end(lon.0), end(lon.1), end(lat.0), end(lat.1), covers(&x.field), covers(&y.field)),
    });
}

/// Report where a plot-scoped channel lands, when it does not land everywhere.
///
/// Plot scope reaches only the marks that have the feature, which is what makes
/// `size(population) + line + point` usable at all. But a binding that quietly
/// applies to some layers and not others is exactly the kind of silence the
/// grammar refuses, so the skip is said out loud: an Assumption when it still
/// reaches something, and Illegal when it reaches nothing.
/// Does this channel earn a key? The five that `render::legend` draws one for,
/// and only those: the line §2 draws between an aesthetic channel and `group`.
pub(super) fn earns_a_key(channel: &Channel) -> bool {
    matches!(
        channel,
        Channel::Color | Channel::Size | Channel::Shape | Channel::Pattern | Channel::Opacity
    )
}

/// `legend = ` — whether a channel's key is drawn (spec §10, "A legend turned off").
///
/// Two refusals, and neither needs a table, so this reads the sentence as written,
/// before scopes are resolved: a plot-scoped binding copied into three layers is
/// one statement and is answered once.
///
/// **On a channel with no key there is nothing to turn off**, and accepting the
/// word there would be accepting it and dropping it. A position is read from its
/// axis; `group` splits without encoding, which is exactly what makes it earn no
/// key; `label` is read where it is written; and a `play` sequence names each
/// frame in its strip. Each gets its own reason, and all four the same direction.
///
/// **Two bindings of one channel that disagree are refused rather than ranked.**
/// The key is the channel's, one for the plot, so `legend = FALSE` on one binding
/// already leaves it out and saying nothing elsewhere does not bring it back. An
/// explicit `legend = TRUE` beside it is the one case where the sentence says two
/// things about one key, and picking either would silently overrule the other.
pub(super) fn check_legend(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    let mut written: Vec<(&Channel, &ChannelDef)> = Vec::new();
    for (channel, def) in [(&Channel::X, &spec.x), (&Channel::Y, &spec.y), (&Channel::Z, &spec.z)] {
        if let Some(def) = def {
            written.push((channel, def));
        }
    }
    written.extend(spec.channels.iter());
    for layer in &spec.layers {
        written.extend(layer.encodings.iter());
    }

    // Collected and sorted before they are pushed: the bindings sit in hash maps,
    // and two runs of one sentence must print one message in one order.
    let mut messages: Vec<String> = Vec::new();
    for (channel, def) in &written {
        if def.legend.is_none() { continue }
        if earns_a_key(channel) {
            continue;
        }
        let c = channel_name(channel);
        let field = &def.field;
        let why = match channel {
            Channel::X | Channel::Y | Channel::Z => format!(
                "`{c}` is read off its axis, so there is no legend to show or leave out."
            ),
            Channel::Group => "`group` splits the rows without encoding anything, which is \
                 why it never draws a legend."
                .to_string(),
            Channel::Label => "`label` is the text a `text` mark writes, read where it is \
                 written, so it draws no legend."
                .to_string(),
            Channel::Play => "`play` names each frame in the strip above the panel as it \
                 shows it, so it draws no legend."
                .to_string(),
            _ => format!("`{c}` draws no legend."),
        };
        messages.push(format!(
            "gog: `{c}({field})` is given `legend` — {why} `legend` belongs on the five \
             channels that draw one: `color`, `size`, `shape`, `pattern` and `opacity`."
        ));
    }

    // **Per column** (ruled 2026-12-12): a plot draws a legend for each column, so
    // two columns may each keep or leave out their own, and only two bindings of
    // one column that disagree say two things about one legend.
    for channel in [Channel::Color, Channel::Size, Channel::Shape, Channel::Pattern, Channel::Opacity] {
        for (c0, hide) in written.iter().filter(|(c, d)| **c == channel && d.legend == Some(false)) {
            let Some((_, on)) = written.iter()
                .find(|(c, d)| *c == *c0 && d.legend == Some(true) && d.field == hide.field)
            else { continue };
            let c = channel_name(&channel);
            messages.push(format!(
                "gog: `{c}({})` leaves its legend out and `{c}({})` shows it, which are \
                 opposite things, and one column has one `{c}` legend. Keep one of them.",
                hide.field, on.field,
            ));
        }
    }

    messages.sort();
    messages.dedup();
    out.extend(messages.into_iter().map(|message| Diagnostic { kind: DiagnosticKind::Illegal, message }));
}

/// The column a layer's `channel` draws a legend for, or `None`: the column its
/// binding names, or for `color` the measure it colors by
/// ([`color_column`]). A flat contour's `color` names the value to trace and
/// paints nothing, so it draws no legend.
fn legend_column<'a>(spec: &'a PlotSpec, layer: &'a Layer, channel: &Channel) -> Option<&'a str> {
    match channel {
        Channel::Color => color_column(spec, layer),
        _ => layer.encodings.get(channel).map(|d| d.field.as_str()),
    }
}

/// Does a binding of `channel` to `column` leave its legend out? One such binding
/// leaves out the column's legend ([`check_legend`] refuses one that shows it).
fn legend_hidden(spec: &PlotSpec, channel: &Channel, column: &str) -> bool {
    spec.channels.get(channel).into_iter()
        .chain(spec.layers.iter().filter_map(|l| l.encodings.get(channel)))
        .any(|d| d.field == column && d.hides_legend())
}

/// The plot's names for `channel`'s legend: one written before the marks or
/// after a facet, and one after a mark that maps nothing to `channel`, which has
/// no legend of its own to name and so names the plot's (ruled 2026-12-12).
fn plot_legend_names<'a>(spec: &'a PlotSpec, channel: &Channel) -> Vec<(&'a str, Option<&'a Layer>)> {
    spec.legend_labels.of(channel).map(|n| (n, None)).into_iter()
        .chain(spec.layers.iter()
            .filter(|l| legend_column(spec, l, channel).is_none())
            .filter_map(|l| l.legend_labels.of(channel).map(|n| (n, Some(l)))))
        .collect()
}

/// The columns `channel` draws a legend for, in layer order, leaving out those
/// whose legend `legend = FALSE` leaves out.
fn drawn_legend_columns<'a>(spec: &'a PlotSpec, channel: &Channel) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for layer in &spec.layers {
        let Some(column) = legend_column(spec, layer, channel) else { continue };
        if !out.contains(&column) && !legend_hidden(spec, channel, column) {
            out.push(column);
        }
    }
    out
}

/// **The name drawn on the legend of `column` on `channel`** (ruled 2026-12-12):
/// one written after the mark of a layer that maps `channel` to that column,
/// else the plot's, when the plot draws one legend for `channel`. The renderer
/// asks this, and [`check_legend_labels`] refuses every way it could be two
/// names or none, so the first found is the only one.
pub(crate) fn legend_name<'a>(spec: &'a PlotSpec, channel: &Channel, column: &str) -> Option<&'a str> {
    let own = spec.layers.iter()
        .filter(|l| legend_column(spec, l, channel) == Some(column))
        .find_map(|l| l.legend_labels.of(channel));
    own.or_else(|| match drawn_legend_columns(spec, channel).len() {
        0 | 1 => plot_legend_names(spec, channel).first().map(|(n, _)| *n),
        _ => None,
    })
}

/// `color_label()` and its four siblings — the name written on a legend (ruled
/// 2026-12-04), refused wherever that name could not be drawn. Read after scopes
/// are resolved, since a name written after a mark names the legend of the
/// column that layer maps, a plot-wide binding included (ruled 2026-12-12).
///
/// **A name for a legend the plot does not draw.** The word names the legend of
/// one channel, and with nothing mapped to that channel there is no legend to
/// name. `color` is the one channel a layer can earn a legend for without a
/// binding: a heatmap or a contour measures itself on `color`
/// ([`field_measure`]), and its legend takes a name like any other.
///
/// **A name beside `legend = FALSE`**, the rule `x_label()` keeps beside
/// `axis = FALSE`: the name is part of what `legend = FALSE` leaves out, so the
/// sentence asks for a name the same sentence takes away.
///
/// **A name for the whole plot over two legends.** A plot draws a legend for
/// each column (ruled 2026-12-12), so with two columns on `color` a
/// `color_label()` written before the marks names neither; it is written after
/// the mark whose legend it names.
///
/// **Two names for one legend.** One legend has one name, so two different
/// names written for it are refused, rather than one drawn and the other
/// dropped: two layers of one column, the plot's name beside a layer's, and the
/// pairs gog draws as one legend when they map one column, `color` with `shape`
/// or `pattern` and `size` with `opacity`. The same text written twice is one
/// name and draws.
///
/// Every refusal is Illegal: accepted, each name would be dropped, which §12
/// does not allow.
pub(super) fn check_legend_labels(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    if spec.legend_labels.is_empty() && spec.layers.iter().all(|l| l.legend_labels.is_empty()) {
        return;
    }
    let mut written: Vec<(&Channel, &ChannelDef)> = spec.channels.iter().collect();
    for layer in &spec.layers {
        written.extend(layer.encodings.iter());
    }
    let word = |c: &Channel| format!("{}_label", channel_name(c));
    let mut messages: Vec<String> = Vec::new();
    for channel in [Channel::Color, Channel::Size, Channel::Shape, Channel::Pattern, Channel::Opacity] {
        let c = channel_name(&channel);
        let w = word(&channel);
        let plot_names = plot_legend_names(spec, &channel);
        let layer_names: Vec<(&str, &str, &Layer)> = spec.layers.iter()
            .filter_map(|l| Some((legend_column(spec, l, &channel)?, l.legend_labels.of(&channel)?, l)))
            .collect();
        if plot_names.is_empty() && layer_names.is_empty() {
            continue;
        }
        let mapped = spec.layers.iter().any(|l| legend_column(spec, l, &channel).is_some());
        if !mapped {
            for (name, _) in &plot_names {
                messages.push(format!(
                    "gog: `{w}(\"{name}\")` names the {c} legend, and nothing in this plot is \
                     mapped to `{c}`, so there is no {c} legend to name. Map a column with \
                     `{c}(<column>)`, or drop `{w}()`."
                ));
            }
            continue;
        }
        if plot_names.len() >= 2 {
            let names: Vec<String> = plot_names.iter().map(|(n, _)| format!("`{w}(\"{n}\")`")).collect();
            messages.push(format!(
                "gog: {} each name the plot's {c} legend: a name written after a mark that maps \
                 nothing to `{c}` names the plot's, as one written before the marks does, and \
                 one legend has one name. Keep one, or write each after the mark whose legend \
                 it names.",
                and_list(&names),
            ));
            continue;
        }
        let drawn = drawn_legend_columns(spec, &channel);
        if let Some((name, _)) = plot_names.first() {
            if drawn.len() >= 2 {
                let columns: Vec<String> = drawn.iter().map(|d| format!("`{d}`")).collect();
                messages.push(format!(
                    "gog: `{w}(\"{name}\")` is written for the whole plot, and the plot draws \
                     a {c} legend for each of {}, so it names none of them. Write it after the \
                     mark whose legend it names.",
                    and_list(&columns),
                ));
                continue;
            }
        }
        // A name beside `legend = FALSE` on its column.
        let hidden_named: Vec<(&str, &str)> = layer_names.iter()
            .filter(|(column, _, _)| legend_hidden(spec, &channel, column))
            .map(|(column, name, _)| (*column, *name))
            .chain(plot_names.iter()
                .filter(|_| drawn.is_empty())
                .filter_map(|(name, _)| written.iter()
                    .find(|(ch, d)| **ch == channel && d.hides_legend())
                    .map(|(_, d)| (d.field.as_str(), *name))))
            .collect();
        if let Some((column, _)) = hidden_named.first() {
            messages.push(format!(
                "gog: `{w}()` names the {c} legend, and `{c}({column})` with its `legend` set to \
                 false leaves that legend out, its name included. Keep one of them: drop \
                 `{w}()`, or set `legend` to true to draw the legend with its name.",
            ));
            continue;
        }
        // Two names for one column's legend.
        for column in &drawn {
            let mut names: Vec<&str> = layer_names.iter()
                .filter(|(col, _, _)| col == column)
                .map(|(_, n, _)| *n)
                .collect();
            if drawn.len() == 1 {
                names.extend(plot_names.iter().map(|(n, _)| *n));
            }
            names.sort_unstable();
            names.dedup();
            if names.len() >= 2 {
                let quoted: Vec<String> = names.iter().map(|n| format!("`{w}(\"{n}\")`")).collect();
                messages.push(format!(
                    "gog: {} each name the {c} legend for `{column}`, and one legend has one \
                     name. Keep one of them, or write the same name in both.",
                    and_list(&quoted),
                ));
            }
        }
    }
    // The pairs drawn as one legend when they map one column, as
    // `render::legend::collect_legends` merges them.
    for (a, b) in [
        (Channel::Color, Channel::Shape),
        (Channel::Color, Channel::Pattern),
        (Channel::Size, Channel::Opacity),
    ] {
        let (fa, fb) = (drawn_legend_columns(spec, &a), drawn_legend_columns(spec, &b));
        for field in fa.iter().filter(|f| fb.contains(f)) {
            let (Some(na), Some(nb)) = (legend_name(spec, &a, field), legend_name(spec, &b, field)) else { continue };
            if na == nb { continue }
            let (ca, cb) = (channel_name(&a), channel_name(&b));
            messages.push(format!(
                "gog: `{ca}({field})` and `{cb}({field})` map one column, which gog draws as one \
                 legend, and `{wa}(\"{na}\")` and `{wb}(\"{nb}\")` give that legend two names. \
                 Keep one of them, or write the same name in both.",
                wa = word(&a), wb = word(&b),
            ));
        }
    }
    messages.sort();
    messages.dedup();
    out.extend(messages.into_iter().map(|message| Diagnostic { kind: DiagnosticKind::Illegal, message }));
}

/// `axis = ` — whether a position's axis is drawn (spec §10, "An axis turned off").
///
/// [`check_legend`] one guide over, read the same way: as written, before scopes
/// are resolved, so a plot-scoped binding is one statement answered once. Four
/// refusals, and the first and third are the legend's own.
///
/// **On a channel with no axis there is nothing to turn off.** Only the three
/// positions draw one. The five refining channels are read from a legend, which
/// has its own word, and `group`, `label` and `play` draw no guide that is an
/// axis.
///
/// **A space that draws no axes refuses it as well**, on the rule the globe
/// already keeps for `limits` and `tick_count`: nothing may shape or name an
/// axis that is not there. A globe, a packing and a network have none to leave
/// out, and accepting the word there would be accepting it and doing nothing.
///
/// **Two bindings of one axis that disagree are refused rather than ranked.** The
/// axis is shared by every layer, so `axis = FALSE` on one binding already leaves
/// it out; an explicit `axis = TRUE` beside it says two things about one axis.
///
/// **And an axis left out cannot be named.** The name is one of the three things
/// `axis = FALSE` removes, so `x_label()` beside it asks for ink the same sentence
/// takes away. Refused, as `nest()` refuses a name for axes it does not have,
/// rather than drawn against the request or dropped in silence.
pub(super) fn check_axis(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    let mut written: Vec<(&Channel, &ChannelDef)> = Vec::new();
    for (channel, def) in [(&Channel::X, &spec.x), (&Channel::Y, &spec.y), (&Channel::Z, &spec.z)] {
        if let Some(def) = def {
            written.push((channel, def));
        }
    }
    written.extend(spec.channels.iter());
    for layer in &spec.layers {
        written.extend(layer.encodings.iter());
    }

    let axisless = match spec.coord {
        CoordSpace::Globe(_) => Some(
            "a `globe()` plot draws none: a position there is a place on the sphere, and \
             the graticule is the reference",
        ),
        CoordSpace::Nest => Some(
            "a `nest()` packing has none: its two directions carry no variable",
        ),
        CoordSpace::Network(_) => Some(
            "a network has none: its positions are the layout's, not measurements",
        ),
        _ => None,
    };

    // Sorted before they are pushed, as `check_legend`'s are: the bindings sit in
    // hash maps, and one sentence must print one message in one order.
    let mut messages: Vec<String> = Vec::new();
    for (channel, def) in &written {
        if def.axis.is_none() { continue }
        let c = channel_name(channel);
        let field = &def.field;
        if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            let why = match channel {
                Channel::Group => "`group` splits the rows without encoding anything, so it \
                     draws no guide at all."
                    .to_string(),
                Channel::Label => "`label` is the text a `text` mark writes, read where it is \
                     written."
                    .to_string(),
                Channel::Play => "`play` names each frame in the strip above the panel."
                    .to_string(),
                _ => format!(
                    "`{c}` is read from its legend, and `{c}({field})` with its `legend` set to \
                     false is how a legend is left out."
                ),
            };
            messages.push(format!(
                "gog: `{c}({field})` is given `axis`, and `{c}` draws no axis: {why} `axis` \
                 belongs on the three positions, `x`, `y` and `z`."
            ));
            continue;
        }
        if let Some(why) = axisless {
            messages.push(format!(
                "gog: `{c}({field}, axis = )` turns an axis on or off, and {why}. Drop `axis`."
            ));
        }
    }

    for channel in [Channel::X, Channel::Y, Channel::Z] {
        let hidden = written.iter().find(|(c, d)| **c == channel && d.axis == Some(false));
        let shown = written.iter().find(|(c, d)| **c == channel && d.axis == Some(true));
        if let (Some((_, off)), Some((_, on))) = (hidden, shown) {
            let c = channel_name(&channel);
            messages.push(format!(
                "gog: `{c}({})` leaves its axis out and `{c}({})` draws it, which are \
                 opposite things, and a plot draws one `{c}` axis. Keep one of them.",
                off.field, on.field,
            ));
        }
    }

    // A space with no axes already refuses every name, in its own words.
    if axisless.is_none() {
        for (channel, label, atom) in [
            (Channel::X, &spec.x_axis.label, "x_label"),
            (Channel::Y, &spec.y_axis.label, "y_label"),
            (Channel::Z, &spec.z_axis.label, "z_label"),
        ] {
            if label.is_none() { continue }
            let Some((_, off)) = written.iter().find(|(c, d)| **c == channel && d.hides_axis())
            else { continue };
            let c = channel_name(&channel);
            messages.push(format!(
                "gog: `{atom}()` names the {c} axis, and `{c}({})` with its `axis` set to \
                 false leaves that axis out, its name included. Keep one of them: drop \
                 `{atom}()`, or set `axis` to true to draw the axis with its name.",
                off.field,
            ));
        }
    }

    messages.sort();
    messages.dedup();
    out.extend(messages.into_iter().map(|message| Diagnostic { kind: DiagnosticKind::Illegal, message }));
}

/// `reverse = TRUE`, judged on the sentence as written (ruled 2026-11-28). It
/// turns a position around, so it is refused in a space whose directions carry no
/// variable or belong to the earth, and when two bindings of one position
/// disagree. **It also turns a measured `color`, `size` or `opacity` around**
/// (ruled 2026-12-02): the scale runs from its high end to its low end, so the
/// largest value takes the ramp's first color, the smallest radius, the faintest
/// opacity. One argument flips every ramp, where other tools name a reversed twin
/// of each (`"viridis_r"`) or add an argument (`direction = -1`). It is refused on
/// the channels with no scale (`group`, `label`, `play`, `shape`, `pattern`). Here too, for every binding and
/// before any type is known, `limits` that run backwards are refused: the
/// per-binding `check_limits` never sees an axis a transform writes, so
/// `y(count, limits = c(40, 0))` drew with the pair dropped in silence.
pub(super) fn check_reverse(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    let mut written: Vec<(&Channel, &ChannelDef)> = Vec::new();
    for (channel, def) in [(&Channel::X, &spec.x), (&Channel::Y, &spec.y), (&Channel::Z, &spec.z)] {
        if let Some(def) = def {
            written.push((channel, def));
        }
    }
    written.extend(spec.channels.iter());
    for layer in &spec.layers {
        written.extend(layer.encodings.iter());
    }
    let position = |c: &Channel| matches!(c, Channel::X | Channel::Y | Channel::Z);

    let fixed = match &spec.coord {
        CoordSpace::Globe(_) => Some(
            "a `globe()` plot has no axis to turn around: a position there is a place on \
             the sphere",
        ),
        CoordSpace::Nest => Some("a `nest()` packing has no axis: its two directions carry no variable"),
        CoordSpace::Network(_) => Some(
            "a network has no axis: its positions are the layout's, not measurements",
        ),
        CoordSpace::Map(_) => Some(
            "a `map()` plot's directions belong to the earth, east to the right and north \
             up, and turning one around would mirror the coastlines",
        ),
        _ => None,
    };

    let mut messages: Vec<String> = Vec::new();
    for (channel, def) in &written {
        let c = channel_name(channel);
        let field = &def.field;
        if let Some([Some(l), Some(h)]) = def.limits {
            if !(l < h) {
                let turn = match position(channel) && l > h {
                    true => " To run the axis from high to low, keep the low end first and set \
                             `reverse` to true.",
                    false => "",
                };
                messages.push(format!(
                    "gog: the `limits` of `{c}({field})`, {l} to {h}, run backwards or have no \
                     width — the first number is the low end. Write {} to {}, or leave one end \
                     missing to let the data decide it.{turn}",
                    l.min(h), l.max(h),
                ));
            }
        }
        if def.reverse.is_none() { continue }
        let measured = matches!(channel, Channel::Color | Channel::Size | Channel::Opacity);
        if measured { continue }
        if !position(channel) {
            let why = match channel {
                Channel::Group => "`group` splits the rows and draws nothing to turn around.".to_string(),
                Channel::Label => "`label` is the text a `text` mark writes.".to_string(),
                Channel::Play => "`play` shows one frame at a time, along no axis.".to_string(),
                _ => format!("`{c}` tells categories apart and has no scale to turn around."),
            };
            messages.push(format!(
                "gog: `{c}({field})` is given `reverse`, and {why} `reverse` belongs on the \
                 three positions, `x`, `y` and `z`, and on a `color`, `size` or `opacity` that \
                 measures a number."
            ));
            continue;
        }
        if let (Some(why), true) = (fixed, def.reverses()) {
            messages.push(format!(
                "gog: `{c}({field})` with `reverse` set to true turns an axis around, and \
                 {why}. Drop `reverse`."
            ));
        }
    }

    for channel in [Channel::X, Channel::Y, Channel::Z] {
        let turned = written.iter().find(|(c, d)| **c == channel && d.reverse == Some(true));
        let kept = written.iter().find(|(c, d)| **c == channel && d.reverse == Some(false));
        if let (Some((_, on)), Some((_, off))) = (turned, kept) {
            let c = channel_name(&channel);
            messages.push(format!(
                "gog: `{c}({})` runs its axis from high to low and `{c}({})` from low to high, \
                 and a plot draws one `{c}` axis. Keep one of them.",
                on.field, off.field,
            ));
        }
    }

    messages.sort();
    messages.dedup();
    out.extend(messages.into_iter().map(|message| Diagnostic { kind: DiagnosticKind::Illegal, message }));
}

/// `reverse = TRUE` on a categorical position. Its order is a setting of its
/// own, `order()`, which sorts the categories either way; turning the axis
/// around would be a second word for the same picture. On a cluster tree's
/// leaf axis the tree decides the order, and `order()` is refused there too. On
/// a categorical `color` there is no high end to turn to: `palette()` names the
/// colors instead.
pub(super) fn check_reverse_kind(
    out: &mut Vec<Diagnostic>,
    def: &ChannelDef,
    c: &str,
    field: &str,
    actual: VarType,
    channel: &Channel,
    layer: &Layer,
) {
    if !def.reverses() { return }
    let categorical = matches!(def.scale.as_ref(), Some(ScaleType::Category))
        || (def.scale.is_none() && actual == VarType::Discrete);
    if !categorical { return }
    // A categorical color has no high end and no low end: each category takes the
    // palette's next color. Naming the colors is how one is chosen.
    if *channel == Channel::Color {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{c}({field})` with `reverse` set to true turns a scale of numbers around, \
                 and `{field}` is categorical: each category takes the palette's next color. \
                 To choose a category's color, name every category and its color in \
                 `palette()`, such as Asia as \"tomato\" and Europe as \"steelblue\"."
            ),
        });
        return;
    }
    if !matches!(channel, Channel::X | Channel::Y | Channel::Z) { return }
    let message = match layer.transforms.contains(&Transform::Cluster) {
        true => format!(
            "gog: `{c}({field})` with `reverse` set to true turns a continuous axis around, and \
             `{field}` holds the tree's leaves, whose order the tree decides. Drop `reverse`."
        ),
        false => format!(
            "gog: `{c}({field})` with `reverse` set to true turns a continuous axis around, and \
             `{field}` is a categorical axis, whose order is set with `order()`. To run its \
             categories the other way, write `order({field})` with `desc` set to true."
        ),
    };
    out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
}
