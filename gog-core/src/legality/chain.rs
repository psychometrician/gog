//! How transforms compose on one layer, and what each one needs of the column it
//! reads.

use super::*;

/// The **two-dimensional group-by** (spec §5): the five reductions read over a *pair*
/// of keys, on the marks whose measurement is not either of them.
///
/// A value statistic groups by every position the mark does **not** measure with, and
/// reduces the column named on the one it does — writing the answer back into it,
/// because a reduction is *in place*. That is §5's subtraction read a second time, and
/// nothing about it is new except running it where the remainder is two:
///
/// | mark | positions | measures with | groups by | reduces |
/// |---|---|---|---|---|
/// | `bar`, flat | x, y | `y` | x | y |
/// | `bar`, `space` | x, y, z | `z` | **x, y** | z |
/// | `zone` | x, y | `color` | **x, y** | color |
///
/// So this check asks the three things the pair reading needs and the one-key reading
/// got for free from `slot_orient`: that the **measure channel names a column** (there
/// is no `y` to fall back on when the measurement rides `color`), that the column is
/// **numeric** (it is reduced, not counted), and that **both positions are
/// categorical** (a cell is a slot a category owns — a number is a point, and there is
/// nothing to cut here, since these five measure without cutting).
///
/// Data-aware, so it sits in the df-gated block beside `check_zone_extent`, which
/// defers its own "where are the sides?" refusal to this one for the reason a tally
/// does: a transform that measures into cells it did not cut can only mean slots, and
/// two refusals for one mistake is worse than the right one.
pub(super) fn check_pair_summary(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>, df: &DataFrame,
    li: usize, layer: &Layer,
) {
    let space = space_of(spec);
    // Not a two-dimensional reading, or not one of the five — the one-key form, which
    // `check_slot_shape` and `check_summary` between them already judge.
    if !cuts_both_positions(&layer.mark, space) {
        return;
    }
    let Some(reduction) = layer.transforms.iter().find(|t| {
        crate::transform::has_reduction(std::slice::from_ref(*t))
    }) else { return };
    // **A mark that refuses the transform has already said so**, in words about
    // itself (`check_marks_that_take_no_transform`). Asking the group-by's questions
    // after that answered a sentence the reader had been told to rewrite: `path *
    // mean` printed a second refusal asking for a `color()` to reduce, and directed
    // the reader to `path * count`, which is refused too. One mistake, one refusal.
    if mark_takes_transform(&layer.mark, reduction) == TransformLegality::None {
        return;
    }
    let (m, t) = (mark_name(&layer.mark), transform_name(reduction));
    // Which channel this mark measures with, so the message names the binding the
    // reader must write rather than a generic "the measure". `Some` because
    // `cuts_both_positions` is true above.
    let Some(ch) = measure_channel(&layer.mark, space) else { return };
    let c = channel_name(&ch);
    // **Counting instead is offered as a sentence that draws** (ruled 2026-12-16).
    // It was `{m} * count + x(<a>) + y(<b>)` for every mark: a `surface` takes no
    // `count` (it counts by cutting, `surface * bin`), a reduction over `bin` counts
    // by dropping the reduction, and in the cube the count is the height, so with
    // `z` left out the sentence keeps `space()`; without it `point * count` over two
    // categories is read flat, as a count on `y`, and refused.
    let counting = {
        let counts = if layer.transforms.contains(&Transform::Bin)
            || mark_takes_transform(&layer.mark, &Transform::Count) == TransformLegality::None
        {
            "bin"
        } else {
            "count"
        };
        let cube = if ch == Channel::Z { " + space()" } else { "" };
        format!("`{m} * {counts} + x(<a>) + y(<b>){cube}`")
    };

    // 0a. A **bounded** zone is one rectangle per row, its sides named by its own
    //     four columns — not a mesh, so there are no cells to group into. That
    //     refusal moved to `check_chain_jobs` on 2026-07-31, sentence intact, because
    //     sitting here it was **mis-scoped**: this whole function is gated on
    //     `cuts_both_positions` above, so `interval * bounds(lo, hi) * mean` never
    //     reached it and drew in silence — the identical mistake this file already
    //     records at 0b, where the composition rule lived inside the two-dimensional
    //     group-by and every one-key reading walked past it.
    if layer.transforms.contains(&Transform::Bounds) {
        return;
    }

    // 0b. Two transforms cannot both be the cell's measurement — unless one of them
    //    is only describing an **extent**, which is `check_chain_jobs`'s
    //    question and is asked of every mark in every dimension rather than here.
    //    This check ran that refusal until 2026-07-26, which is why the same mistake
    //    was fatal on a `zone` and silent on a `bar`: the refusal lived inside the
    //    *two-dimensional* group-by, and the one-key reading never reached it.
    //
    //    `bin` deliberately falls through to the three questions below. Composed, it
    //    supplies the cells and this statistic supplies their measurement — so the
    //    column still has to be named (1) and still has to be a number (2), and only
    //    the *both positions categorical* question (3) is answered differently,
    //    because a cut axis owns cells too.
    if crate::transform::measures_cells(&layer.transforms)
        && !layer.transforms.contains(&Transform::Bin)
    {
        return;
    }

    // 1. The column to reduce. On the plane a value statistic never had to ask: `y`
    //    is required by every mark that takes one. Here the measurement rides a
    //    channel that is optional — `color` on a zone, `z` on a bar — and accepting
    //    the layer without it would reduce nothing and draw an empty mesh, which is
    //    the §12 drop.
    let Some(field) = measure_field(spec, layer) else {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {t}` reduces a column within each cell, but nothing says which \
                 column — `{m}` measures by `{c}`, and no `{c}()` is bound. Name it: \
                 `{m} * {t} + x(<a>) + y(<b>) + {c}(<column>)`. To count the rows in each \
                 cell instead of reducing a column, write {counting}, which needs no such \
                 binding."
            ),
        });
        return;
    };

    // 2. It has to be a number, because it is reduced rather than counted. A legality
    //    question about a column's type, so it is asked here and fatally (spec §12).
    if df.float_col(field).is_none() && !df.is_empty() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {t}` reduces `{c}({field})` within each cell, and `{field}` is \
                 not a continuous column — there is no {t} of a category. Name the column you \
                 want summarized, or count the rows in each cell instead, without \
                 `{c}({field})`: {counting}."
            ),
        });
        return;
    }

    // 3. Every position must own a cell, because these five **measure without
    //    cutting**: they answer *what is in this cell*, never *where are my cells*.
    //    A category arrives already cut — it owns its slot — and a number does not.
    //    So a continuous axis needs something to cut it, and since 2026-07-26 there
    //    is a transform that does: composed with `bin`, these five keep the
    //    measurement and `bin` keeps the cut (spec §5). Asking whether the layer
    //    cuts rather than listing the marks is what makes the summary heatmap and
    //    the confusion matrix one sentence read on two kinds of axis.
    if layer.transforms.contains(&Transform::Bin) {
        return;
    }
    let loose: Vec<String> = [Channel::X, Channel::Y].into_iter()
        .filter_map(|ch| spec.position_for(layer, &ch).map(|d| (ch, d)))
        .filter(|(_, d)| actual_type(df, &d.field) == Some(VarType::Continuous))
        .map(|(ch, d)| format!("{}({})", channel_name(&ch), d.field))
        .collect();
    if !loose.is_empty() {
        // **A date or a grid's numbers key a zone's cells, as categories do (ruled
        // 2026-12-12).** A plain zone draws a cell per year, so a summary groups
        // its rows by year as well (`transform::agg2d`); only a number whose values
        // are not evenly spaced is a point with no cell.
        let flat_zone = layer.mark == Mark::Zone
            && matches!(space_of(spec), SpaceKind::Flat | SpaceKind::Polar);
        let gridded = flat_zone
            && [Channel::X, Channel::Y].iter()
                .filter_map(|ch| spec.position_for(layer, ch))
                .filter(|d| actual_type(df, &d.field) == Some(VarType::Continuous))
                .all(|d| zone_number_keys(layer, df, &d.field, space_of(spec)));
        if gridded {
            return;
        }
        // Where a date or a grid would have owned the cell, the message names all
        // three owners, and says why these numbers are none of them.
        let (owner, numbers) = if flat_zone {
            ("the cell its axes own (a category, a date or an evenly spaced number owns one)",
             "numbers that are not evenly spaced")
        } else {
            ("the cell each pair of categories owns", "numbers")
        };
        // **A surface's floor is numbers, so it has one way out, not two.** It
        // refuses a category on either position, and the message offered "put a
        // category on both positions" to it as well, a sentence a surface refuses
        // (found 2026-10-22 while drawing every mark's transforms in the book).
        // On a flat or polar zone the first fix names all three owners, as the
        // opening clause does (ruled 2026-12-12); "a category" alone sent a reader
        // past the date or grid that would have drawn.
        let either = if layer.mark == Mark::Surface {
            "Cut the numeric axes into cells first"
        } else if flat_zone {
            "Either put a column that owns cells on both positions, or cut the continuous \
             axis into cells first"
        } else {
            "Either put a category on both positions, or cut the continuous axis into cells first"
        };
        let (dodge, beside) = match (&layer.mark, space) {
            (Mark::Bar, SpaceKind::Space) =>
                side_by_side_in_cells(spec, data, li, &[Transform::Bin, reduction.clone()])
                    .unwrap_or_default(),
            _ => ("", ""),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {t}` summarizes `{field}` inside {owner}, and `{}` {} \
                 {numbers} — such a number is a point, so it owns no cell to summarize \
                 into. {either}: `{m} * bin * {t}{dodge} + x(<a>) + \
                 y(<b>) + {c}({field})` bins where your data lives and {t}s `{field}` \
                 inside each cell{beside}.",
                loose.join("` and `"),
                if loose.len() > 1 { "both carry" } else { "carries" },
            ),
        });
    }
}

/// **Two transforms that do the same job contradict** (spec §5) — asked of every
/// mark, in every dimension, because the answer is a fact about the transforms
/// rather than about the geometry reading them.
///
/// There are four jobs, and the book names three of them before this check does:
/// a transform says **where the cells are**, says **what is in them**, says **what
/// scale the answer is read on**, or says **where the marks sit**. The frame holds
/// one of each per cell. So a second transform doing a job the first already did is
/// a request the engine can only answer by throwing one of the two away, and
/// throwing one away in silence is the drop §12 forbids.
///
/// `transform::job_conflict` finds the pair; everything below is what to *say* about
/// it. The split is the point: a transform's job is a fact about frames, which is
/// that module's subject, while a refusal is a sentence addressed to a person.
///
/// **Why this is one rule and not four lists.** It was four lists. Three checks each
/// enumerated the family it knew — the five reductions here, `[bin, count, density]`
/// here, `bounds` against a cut over in the zone's own check — and every transform
/// outside those families composed with everything, silently. `range * confidence`
/// drew exactly `confidence`; `sum * range` drew exactly `range`; `smooth * mean`
/// drew exactly `smooth`; `dodge * stack` drew groups both side by side *and* piled.
/// A survey on 2026-07-31 found that of 582 two-transform chains that drew, only 271
/// had every transform doing something. None of those were decisions. They were the
/// cost of a rule written three times instead of once, and a fourth family was going
/// to be forgotten in exactly the same way.
///
/// **The messages stay per-pair.** A generic sentence per job is the fallback, not
/// the goal — a refusal that does not say what to do instead is a §12 failure one
/// level down. Every message names what would have been discarded, which is what
/// makes the refusal appealable: a reader who has a reading in mind can see the plot
/// the engine declined to draw and say so.
///
/// A transform can supply two different things, and §5's division of the nine value
/// statistics into *the four that invent a measurement* and *the five that reduce a
/// named one* hid the second question: which of them also says **where the cells
/// are**. Only `bin` gives its measurement up. It **cuts**, and its tally is a
/// by-product of the cut rather than the cut itself, so it can hand the measurement
/// over and still have something left to contribute — and it hands it only to a
/// transform that was handed a *column*, which is why `bar * bin * mean` composes and
/// `bar * bin * count` does not. The others cannot:
///
/// - `count` and `proportion` tally into cells the **positions** already own (the
///   fourth extent description — a category owns its slot), so taking their
///   measurement away leaves nothing at all.
/// - a `density` cell is a **sample point of an estimate**, which exists *between*
///   the data points rather than partitioning rows, so there are no rows inside one
///   to reduce. It is the same property that makes `bandwidth` a length and `bin`'s
///   width a boundary.
///
/// **Why this is a check and not a renderer branch.** Until 2026-07-26 all four
/// compositions ran, and in one dimension every one of them silently dropped the
/// statistic: `bin` overwrote the named column with its own tally, the reduction then
/// averaged a single count per cell and handed it back unchanged, and the axis was
/// relabeled to the column nobody had read. A histogram under an axis reading
/// `Life`. That is the silent drop §12 forbids, arriving through a *composition*
/// rather than through a binding, and it was invisible to every test because the plot
/// rendered and exited 0.
/// `contour` beside another transform that measures or cuts: one field for one set
/// of lines (spec §5, ruled 2026-12-10). Each direction is a sentence that draws.
///
/// **A layer on the floor keeps `* floor` in what it is told** (ruled 2026-12-13,
/// from the 0.6.6 test round): `path * contour * bin * floor` was named without its
/// `floor` and offered `zone * bin * mean`, which the cube refuses as a slab, where
/// `zone * bin * mean * floor` draws.
fn contour_chain_message(spec: &PlotSpec, layer: &Layer, other: &Transform) -> String {
    let m = mark_name(&layer.mark);
    let o = transform_name(other);
    let f = if layer.transforms.contains(&Transform::Floor) { " * floor" } else { "" };
    // The chain as the reader wrote it, in their order.
    let written = super::collision::dodge_chain(layer, None);
    let value = if space_of(spec) == SpaceKind::Space { "z(<column>)" } else { "color(<column>)" };
    match other {
        Transform::Density => format!(
            "gog: `{written}` asks for two fields at once. `density` estimates a \
             field from where the rows are crowded, and `contour` traces a field the table \
             measured. Keep one: `{m} * density(levels = 6){f}` draws the levels of the rows' \
             density, and `{m} * contour{f} + {value}` the levels of the value you name."),
        Transform::Bin => format!(
            "gog: `{written}` cuts the rows into cells, and `contour` reads the grid \
             the table already holds, so the two describe the cells twice. Keep `{m} * \
             contour{f} + {value}` for rows on a grid; for scattered rows, `zone * bin * \
             mean{f} + x(<a>) + y(<b>) + color(<column>)` paints each cell by the mean of the \
             rows in it."),
        _ => format!(
            "gog: `{written}` measures each line twice: `contour` cuts the value each \
             row carries at round numbers, so `{o}` has nothing left to compute. Drop `{o}`: \
             `{m} * contour{f} + {value}`."),
    }
}

pub(super) fn check_chain_jobs(out: &mut Vec<Diagnostic>, spec: &PlotSpec, layer: &Layer, mark_refused: bool) {
    use crate::transform::{JobContext, job_conflict};
    let ts = &layer.transforms;
    let m = mark_name(&layer.mark);

    // **No early return merely because the mark does not take a transform.**
    // Deferring on that alone assumed a refusal that does not always exist:
    // `mark_takes_transform(interval, mean)` is `None`, but the only check that spoke
    // up was the *minimum syllable* one — and `interval * bounds * mean` satisfies
    // the syllable, so `mean` went through unrefused and unread. The grid says `none`
    // and the engine drew it anyway. An extra sentence costs a reader one confused
    // moment; a silent drop costs them a wrong plot they believe.
    //
    // So this check stands down only where the refusal **was printed**
    // (`mark_refused`, read off this layer's own diagnostics) and the conflict
    // involves a transform the mark refuses. `box * mean` is the case that forced
    // it: `check_box` says to drop `mean`, and the chain then paired `mean` with the
    // box's own summary and offered `box * mean` or `box * box`, both refused.
    let ctx = JobContext {
        measures_by_color: has_no_measure_axis(&layer.mark),
        stack_shares: layer.stack.as_ref().is_some_and(|s| s.share.unwrap_or(false)),
        // Read off the chain by `job_conflict` itself.
        cut: false,
    };
    let Some((a, b, job)) = job_conflict(ts, ctx) else {
        // **A transform that changes nothing is still a transform nobody read.** Two
        // that do different jobs compose, but one of them can still turn out to be a
        // no-op — and saying so is the same duty as the refusals above, one step
        // softer. It is a warning rather than a refusal because the plot drawn is
        // exactly the plot asked for: nothing was discarded, one atom was simply not
        // needed. Refusing it would forbid the ugly-but-legal (Law 8).
        //
        // The list is short on purpose and grows only as a case is understood well
        // enough to say why in one sentence. A no-op nobody can explain is a refusal,
        // not a warning — a plot that quietly means something other than it says is
        // the more expensive mistake, and a refusal can be relaxed later while a
        // drawing people have built on cannot be taken back.
        if ts.contains(&Transform::Count) && ts.contains(&Transform::Proportion) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: format!(
                    "gog: `{m} * count * proportion` draws the same plot as \
                     `{m} * proportion` — a share is a share *of* a tally, so \
                     `proportion` already counts the rows and `count` adds nothing. \
                     Drop it, or keep `{m} * count` on its own to read the tallies \
                     themselves rather than their shares."
                ),
            });
        }
        return;
    };
    if mark_refused
        && [&a, &b].iter().any(|t| mark_takes_transform(&layer.mark, t) == TransformLegality::None)
    {
        return;
    }
    let (an, bn) = (transform_name(&a), transform_name(&b));

    // Which binding names the column, so the way out is a sentence the reader can
    // type. A mark that reads over two positions measures with a channel the reader
    // has to bind (`color` on a zone, `z` in the cube); a one-key mark measures along
    // its own y, which `check_summary` already requires by name, so naming it twice
    // would be the restating-a-rule-from-elsewhere defect the refusal audit found.
    let bind = measure_channel(&layer.mark, space_of(spec))
        .map(|ch| format!(" + {}(<column>)", channel_name(&ch)))
        .unwrap_or_default();

    // A running total beside a division is said with the layer in view: whether it
    // adds up a column it names decides which sentences draw (`cumulative.rs`).
    // A whole-picture layout claims the scale job too, and is refused in its own terms
    // (`chain_message`): the running-total sentence spoke of a `stack` asked for
    // shares that `text * flow * cumulative` never wrote (2026-10-13).
    let lays_out = [&a, &b].iter().any(|t| is_whole_picture(t));
    // Two `dodge`s with a direction offer the chain with one, keeping its
    // statistic and its `along`, since a bare `dodge` is refused in the cube
    // (ruled 2026-12-12).
    let along = layer.dodge.as_ref().and_then(|d| d.along.as_deref());
    let message = match (job, [&a, &b].contains(&&Transform::Cumulative)) {
        _ if a == Transform::Dodge && b == Transform::Dodge && along.is_some() => {
            let mut one = layer.clone();
            if let Some(i) = one.transforms.iter().rposition(|t| *t == Transform::Dodge) {
                one.transforms.remove(i);
            }
            format!(
                "gog: `{m} * dodge * dodge` names `dodge` twice. Each transform does its job \
                 once, so one of the two would be discarded. Keep one: `{}`.",
                super::collision::dodge_chain(&one, along)
            )
        }
        _ if [&a, &b].contains(&&Transform::Contour) =>
            contour_chain_message(spec, layer, if a == Transform::Contour { &b } else { &a }),
        (Job::Scale, _) if [&a, &b].contains(&&Transform::Density) =>
            density_scale_message(m, if a == Transform::Density { &b } else { &a }, ts),
        (Job::Scale, true) if !lays_out => cumulative_scale_message(spec, layer),
        _ => chain_message(&layer.mark, m, job, (&a, an), (&b, bn), &bind, ts),
    };
    out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
}

/// **A density over bins beside a second rescaling** (ruled 2026-12-02). After `bin`,
/// `density` divides the tally into rows per unit of the axis, so `proportion`,
/// `cumulative` or a sharing `stack` would rescale the same tally a second time, and a
/// bin holds one number. Each way out is a sentence that draws.
fn density_scale_message(m: &str, other: &Transform, ts: &[Transform]) -> String {
    let chain = std::iter::once(m.to_string())
        .chain(ts.iter().map(|t| transform_name(t).to_string()))
        .collect::<Vec<_>>().join(" * ");
    let (does, keep) = match other {
        Transform::Proportion => (
            "`proportion` divides it by all the rows, into shares of the whole plot",
            format!("`{m} * bin * proportion` for each bin's share of the rows"),
        ),
        Transform::Cumulative => (
            "`cumulative` adds the bins up from left to right",
            format!("`{m} * bin * cumulative`, with its `share` set to true, for the share \
                     of rows up to each bin"),
        ),
        _ => (
            "the `stack` asked for shares divides each pile into shares of one",
            format!("`{m} * bin * stack`, with its `share` set to true, for each group's \
                     share of every pile"),
        ),
    };
    format!(
        "gog: `{chain}` rescales the bins' counts twice. After `bin`, `density` divides \
         each count by the number of rows and the bin's width, and {does}. A bin holds one number, \
         so one of the two would be discarded. Keep whichever you meant: \
         `{m} * bin * density` for a histogram drawn as a density, or {keep}."
    )
}

/// **A density over bins reads the bins' counts** (ruled 2026-12-02), so it is
/// refused beside a statistic that measures a column in the bins instead, and on a
/// mark that piles the groups' densities.
///
/// With `mean`, each bin holds the mean of a column and no count is left for
/// `density` to divide: the chain passes [`check_chain_jobs`], because `bin` gives
/// its measure up to `mean` and `density` only rescales, and drew the means divided
/// by nothing anyone wrote. A pile is refused because each group's bars have an area
/// of 1: a pile of three groups has an area of 3, and its height is not a density of
/// anything. A refusal rather than a pile, since one is reversible and the other is
/// a drawing people build on.
pub(super) fn check_density_over_bins(out: &mut Vec<Diagnostic>, layer: &Layer) {
    let ts = &layer.transforms;
    if !(ts.contains(&Transform::Bin) && ts.contains(&Transform::Density)) { return }
    let m = mark_name(&layer.mark);
    if let Some(s) = ts.iter().find(|t| reads_a_column(t)) {
        let s = transform_name(s);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * bin * density * {s}` asks two things of each bin. `density` \
                 divides the bin's count by the number of rows and the bin's width, and `{s}` \
                 measures a column in the bin instead, so no count is left to divide. \
                 Keep whichever you meant: `{m} * bin * density` for a histogram drawn as a \
                 density, or `{m} * bin * {s}` for the {s} in each bin."
            ),
        });
        return;
    }
    let shares = layer.stack.as_ref().is_some_and(|s| s.share.unwrap_or(false));
    if ts.contains(&Transform::Stack) && !shares {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * bin * density * stack` piles the groups' densities, and each \
                 group's bars have an area of 1, so a pile of several groups is not a \
                 density of anything. To compare the groups' densities, overlay them: \
                 `{m} * bin * density + color(<group>) + style(opacity = 0.5)`, or set \
                 them side by side: `{m} * bin * density * dodge`. For each group's share \
                 of all the rows, piled, write `{m} * bin * proportion * stack`."
            ),
        });
    }
}

/// What to say about a pair of transforms that do the same job.
///
/// Ordered most specific first: the pairs that earned their own sentence keep it, and
/// the per-job fallback catches the rest. The fallback is what makes this a rule — a
/// transform added next year collides correctly on the day it arrives instead of
/// composing silently until somebody notices, which is what happened to the six that
/// were outside every check until 2026-07-31.
pub(super) fn chain_message(
    mark: &Mark,
    m: &str,
    job: Job,
    (ta, a): (&Transform, &str),
    (tb, b): (&Transform, &str),
    bind: &str,
    // The layer's whole chain, for the one message that has to offer a sentence
    // with a transform it does not name in its head (`Job::Scale`, below).
    ts: &[Transform],
) -> String {
    use crate::transform::is_reduction;
    let has = |t: &Transform| ta == t || tb == t;
    // The transform that is *not* the one a bespoke message names.
    let other = |t: &Transform| if ta == t { b } else { a };

    // **One transform written twice** is the same job asked for twice, and every
    // sentence below was written for two different transforms: `mean * mean` was
    // offered "`bar * mean` or `bar * mean`", `count`, `bin` and `density` the same
    // twice over, and `proportion * proportion` was told about
    // `stack(share = TRUE)`, which it never wrote.
    if ta == tb {
        return format!(
            "gog: `{m} * {a} * {a}` names `{a}` twice. Each transform does its job once, \
             so one of the two would be discarded. Keep one: `{m} * {a}`."
        );
    }

    // **The three whole-picture layouts are refused in their own terms.** Each
    // claims every job (`transform::jobs`), so a second transform collides with it
    // on whichever job that one fills, and the per-job sentences below then
    // describe cells and piles a layout does not have: `flow * proportion` was told
    // that `flow` divides the measurement into shares of the whole plot, `flow *
    // mean` that its cells are the slots the positions own, `layout * jitter` that
    // it decides where colliding groups go.
    if let Some(t) = [Transform::Flow, Transform::Layout, Transform::Cluster]
        .iter()
        .find(|t| has(t))
    {
        let l = transform_name(t);
        let o = other(t);
        return format!(
            "gog: `{m} * {a} * {b}` gives `{l}` a second transform, and `{l}` takes none \
             — it places every mark in the picture and measures what it places, so there \
             is nothing left for `{o}` to compute or move, and one of the two would be \
             discarded. Keep `{m} * {l}(...)` on its own. To show a value computed from \
             the same rows, compute it where your data lives and give it a layer of its \
             own."
        );
    }

    // `smooth` fits a curve of one column against another, and LOESS already averages
    // locally along that curve — so cutting the domain into cells first buys it
    // nothing it was not doing, and the sentence reads as two answers to one
    // question. (In two dimensions §5 refuses it a different way, on a floor having
    // no left to right; here there is a domain, and the redundancy is what rules.)
    // `smooth * proportion` is refused too but not here: a normalizer asks no second
    // question, so its reason is its own and `check_share_composition` gives it.
    // `smooth_band` is `smooth`'s fit with its band, and collides for the same reason.
    if let Some(sm) = [Transform::Smooth, Transform::SmoothBand, Transform::Straight,
                       Transform::StraightBand].iter().find(|t| has(t)) {
        let s = transform_name(sm);
        let o = other(sm);
        let shape = crate::transform::fit_shape(sm);
        let did = if is_reduction(if ta == sm { tb } else { ta }) {
            format!("reducing them with `{o}` as well")
        } else {
            "cutting them into cells first".to_string()
        };
        // A smooth averages along its curve, so a cut or a reduction before it repeats
        // what it does; a straight line summarizes every row at once, so one before it
        // changes which rows count how much, and still answers the same question.
        let why = if crate::transform::line_of(sm) == Transform::Straight {
            format!("fits one line through all the rows, which already says what `y` is \
                     at each `x`, so {did} asks it a second time")
        } else {
            format!("fits a curve through the rows and already averages locally as it \
                     goes, so {did} changes nothing it was not doing")
        };
        return format!(
            "gog: `{m} * {a} * {b}` asks one question twice — `{s}` {why}. Keep \
             whichever you meant: `{m} * {s} + x(<a>) + y(<b>)` for the fitted \
             {shape}, or `{m} * {o}` for the shape `{o}` measures. For a summary per \
             cell rather than a fitted {shape}, name the statistic: \
             `{m} * bin * mean + x(<a>) + y(<b>)`."
        );
    }

    // **`bin` gives its tally only to a transform that reduces a column**, and
    // `bounds` reduces nothing: it draws each row's own low and high. Cut first, the
    // rows of one bin all landed at its center, one pair over another, under an axis
    // still titled `Count` (2026-10-13, found walking the chain grid). On a `zone`
    // `bounds` names the sides instead, and the sentence below says so.
    if job == Job::Measure && has(&Transform::Bin) && has(&Transform::Bounds)
        && !has_no_measure_axis(mark)
    {
        return format!(
            "gog: `{m} * {a} * {b}` cuts the axis into bins, and `bounds` has nothing to \
             measure in them — it draws each row's own low and high rather than reducing \
             the rows of a bin, so every row would be drawn at its bin's center, one over \
             another. Keep whichever you meant: `{m} * bounds(...)` for each row's own \
             span, or `{m} * bin * range + x(<measure>) + y(<column>)` for the span of a \
             column within each bin."
        );
    }

    // A `zone` names its own sides. Named *and* cut says where they are twice, and
    // the two would disagree the moment the mesh moved.
    // The measure is asked first (`job_conflict`), and on a zone `bounds` reduces
    // nothing a cut could hand its tally to, so `zone * bin * bounds` arrives as the
    // measure job. A reduction beside `bounds` keeps the sentence below.
    if (job == Job::Extent || (job == Job::Measure && has(&Transform::Bin)))
        && has(&Transform::Bounds) && has_no_measure_axis(mark)
    {
        let t = other(&Transform::Bounds);
        return format!(
            "gog: `zone * {a} * {b}` says where the sides are twice — `bounds` names \
             them from columns you have, `{t}` cuts them from the data. Keep whichever \
             you meant: `zone * bounds(...)` to shade a rectangle you chose, \
             `zone * {t}` to tile the panel with measured cells."
        );
    }

    // A **bounded** zone is one rectangle per row, its sides named by its own four
    // columns — not a mesh, so there are no cells to group into. A reduction needs
    // cells the *positions* make, which is the extent description `bounds` replaces
    // rather than supplies. Said in `bounds`' own terms, because the reader who wrote
    // it was shading a region they chose, not summarizing.
    //
    // This sentence was mis-scoped rather than missing until 2026-07-31: it lived
    // behind `cuts_both_positions` in `check_pair_summary`, so `interval * bounds *
    // mean` never reached it and drew in silence. The identical mistake, and the
    // identical fix, that this file already records for the composition rule at large.
    if has(&Transform::Bounds) && (is_reduction(ta) || is_reduction(tb)) {
        let t = other(&Transform::Bounds);
        let c = measure_channel(mark, SpaceKind::Flat).map(|ch| channel_name(&ch)).unwrap_or("y");
        return format!(
            "gog: `{m} * {a} * {b}` says what this rectangle is twice — `bounds` names \
             its sides from columns you hold, one rectangle per row, and `{t}` \
             summarizes a column within the cells your *positions* make. Keep whichever \
             you meant: `{m} * bounds(...)` to shade a region you chose, or \
             `{m} * {t} + x(<a>) + y(<b>) + {c}(<column>)` to summarize one within every \
             cell two categories cross. To shade a band the data computed, \
             `ribbon * range + x(<a>) + y(<measure>)` spans a statistic."
        );
    }

    match job {
        // Two members of the aggregation family each reduce *the column you named*,
        // and a cell still holds one number. Neither was handed a different column to
        // give way to, so the tie `bin` breaks has nothing to break here.
        Job::Measure if is_reduction(ta) && is_reduction(tb) => format!(
            "gog: `{m} * {a} * {b}` measures each cell twice — `{a}` and `{b}` both \
             reduce the column you named, and a cell holds one number, so there is no \
             reading that keeps both. Keep whichever you meant: `{m} * {a}` or \
             `{m} * {b}`. To show two summaries of one column, draw them as two \
             layers: `{m} * {a} + {m} * {b}`."
        ),
        // Two transforms that each invent their own measurement from the rows, with
        // neither side handed a column, so the tie cannot be broken the way the one
        // below is.
        Job::Measure if !reads_a_column(ta) && !reads_a_column(tb) => format!(
            "gog: `{m} * {a} * {b}` measures each cell twice — `{a}` and `{b}` each \
             invent their own measurement from the rows, and neither was handed a \
             column to give way to, so there is no reading that keeps both. Keep \
             whichever you meant: `{m} * {a}` or `{m} * {b}`. To cut an axis into \
             cells and measure something else inside them, the second transform has \
             to be one you hand a column: `{m} * bin * mean + x(<measure>) + \
             y(<column>)`. To read either as shares of the whole rather than as \
             counts, `proportion` rescales whichever you keep: `{m} * {a} * proportion`."
        ),
        // One that supplies no extent, against one that was handed a column. Each
        // synthesizer gets its own reason, because they are not refused for the same
        // one — and a message that restates a rule from elsewhere instead of this one
        // is the defect the 2026-07-26 refusal audit went looking for.
        Job::Measure if !reads_a_column(ta) || !reads_a_column(tb) => {
            let (o, t) = if reads_a_column(ta) { (b, a) } else { (a, b) };
            let why = if has(&Transform::Density) {
                format!(
                    "a `density` cell is a point where the estimate was sampled, not a bucket \
                     holding rows — the estimate exists *between* your observations — so there \
                     is nothing inside one for `{t}` to reduce"
                )
            } else {
                format!(
                    "`{o}` supplies only a measurement: its cells are the slots the positions \
                     already own, so with `{t}` measuring them too the cell is measured twice \
                     and `{o}` has nothing left to contribute"
                )
            };
            format!(
                "gog: `{m} * {a} * {b}` measures each cell twice — {why}. Keep whichever you \
                 meant: `{m} * {o}` to measure what `{o}` computes, or `{m} * {t}{bind}` to \
                 reduce the column you name. To cut a continuous axis into cells and reduce a \
                 column inside each, `bin` is the transform that cuts without keeping the \
                 measurement: `{m} * bin * {t} + x(<measure>)`."
            )
        }
        // Both were handed a column. The pair transforms land here, and until
        // 2026-07-31 nothing looked: `interval * range * confidence` drew exactly
        // `interval * confidence`, and reversed, exactly `interval * range`.
        Job::Measure => format!(
            "gog: `{m} * {a} * {b}` measures each cell twice — `{a}` and `{b}` both \
             reduce the column you named, and a cell holds one answer, so drawing \
             both would mean drawing one of them and discarding the other. Keep \
             whichever you meant: `{m} * {a}` or `{m} * {b}`. To show both, draw them \
             as two layers: `{m} * {a} + {m} * {b}`."
        ),
        Job::Extent => format!(
            "gog: `{m} * {a} * {b}` says where the cells are twice — `{a}` and `{b}` \
             each carve the panel their own way, and the marks are drawn in one set of cells, \
             so one of the two would be discarded. Keep whichever you meant: \
             `{m} * {a}` or `{m} * {b}`. To measure something inside cells one of them \
             cuts, name a statistic instead: `{m} * {a} * mean{bind}`."
        ),
        // Two transforms fill this job, `proportion` and `stack(share = TRUE)`, and
        // each divides by a different total, so each is named by what it divides by
        // rather than by where it sits in the sentence: read by position, `bar *
        // stack(share = TRUE) * proportion` gave the whole plot to `stack`. `stack`
        // is named with its argument in all three places, because it fills this job
        // only when filling piles; plain `stack` divides nothing, and a reader who
        // kept `stack` as told drew counts. Each way out is a sentence that draws:
        // `proportion` was also the tally when nothing else measured, so the pile's
        // share has to count in its place.
        Job::Scale => {
            let (a, b) = (a.to_string(), b.to_string());
            // What made the measurement, kept in both sentences in the order written:
            // `bin * mean` as much as `sum`.
            let before: String = ts.iter()
                .filter(|t| {
                    let j = crate::transform::jobs(t, crate::transform::JobContext::default());
                    j.measure || j.extent
                })
                .map(|t| format!(" * {}", transform_name(t)))
                .collect();
            let tally = if before.is_empty() { " * count" } else { before.as_str() };
            format!(
                "gog: `{m} * {a} * {b}`, with the `stack` asked for shares (its `share` \
                 set to true), rescales the measurement twice — `proportion` divides it \
                 into shares of the whole plot and the `stack` into shares of each pile, \
                 and dividing twice does not read as shares of anything. Keep whichever \
                 you meant: `{m}{before} * proportion * stack` for shares of the whole \
                 plot, piled, or `{m}{tally} * stack` with its `share` set to true for \
                 shares within each pile."
            )
        }
        // Only an offset the mark takes is offered: `line * stack * jitter` offered
        // `line * jitter`, which the jitter check refuses (found 2026-12-04), and a
        // message never suggests a sentence the next check refuses.
        Job::Position => {
            let takes = |t: &Transform| mark_takes_transform(mark, t) != TransformLegality::None;
            let keep = match (takes(ta), takes(tb)) {
                (true, true) => format!(
                    " Keep whichever you meant: `{m} * {a}` or `{m} * {b}`. To show both \
                     readings, draw them as two plots side by side rather than as one layer."),
                (true, false) => format!(" A `{m}` does not take `{b}`, so keep `{m} * {a}`."),
                (false, true) => format!(" A `{m}` does not take `{a}`, so keep `{m} * {b}`."),
                (false, false) => String::new(),
            };
            format!(
                "gog: `{m} * {a} * {b}` arranges the same marks twice — `{a}` and `{b}` \
                 each decide where colliding groups go, and a mark is drawn in one place, so \
                 one of the two would be discarded.{keep}"
            )
        }
    }
}

/// Does this transform lay out the whole picture — `flow`, `layout`, `cluster`? Each
/// claims every job, so any second transform is refused against it
/// (`chain_message`), and the checks of a second transform's own needs stand aside
/// rather than ask for something that would only meet that refusal.
pub(super) fn is_whole_picture(t: &Transform) -> bool {
    matches!(t, Transform::Flow | Transform::Layout | Transform::Cluster)
}

/// Was this transform handed a column to measure, rather than inventing its own
/// number from the rows? The distinction the measure job turns on — see
/// [`crate::transform::Jobs::reads_a_column`].
pub(super) fn reads_a_column(t: &Transform) -> bool {
    crate::transform::jobs(t, crate::transform::JobContext::default()).reads_a_column
}


/// What a **normalizer** cannot rescale (spec §5).
///
/// `proportion` divides the measurement present by its total, which means it needs
/// the measurement to *be* a total's worth of parts: one number per cell, summing to
/// something a share is a share of. Three kinds of transform fail that, each for its
/// own reason, and each says so in its own words — a message that restates a rule
/// from elsewhere is the defect the 2026-07-26 refusal audit went looking for.
///
/// The five value statistics and `bin`/`count` are all absent from this list, which
/// is the point: `bar * bin * proportion` is the relative-frequency histogram and
/// `bar * sum * proportion` is each slot's share of a summed column. A normalizer
/// composes with everything that leaves one number per cell behind it (Law 1).
pub(super) fn check_share_composition(out: &mut Vec<Diagnostic>, layer: &Layer) {
    let ts = &layer.transforms;
    if !ts.contains(&Transform::Proportion) { return }
    // A `box` takes no transform, and `check_box` refuses `proportion` with the
    // sentence that draws. Asked here too, the box's own summary was paired with
    // the share as "`box * box * proportion` cannot take a share of a span", a
    // second refusal of a sentence nobody wrote.
    if layer.mark == Mark::Box { return }
    let m = mark_name(&layer.mark);

    // 1. A density is already normalized — it integrates to 1 by construction — and
    //    its cells are sample points rather than parts of a whole, so the sum of its
    //    heights is not a quantity anything is a share *of*. Dividing by it would
    //    hand back a number with no reading at all. Over bins the two are two
    //    rescalings of one tally, which `check_chain_jobs` refuses.
    if crate::transform::density_over_bins(ts) { return }
    if ts.contains(&Transform::Density) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * density * proportion` has nothing to normalize — a density \
                 already integrates to 1, and its cells are points where the estimate was \
                 sampled rather than parts of a whole, so the sum of its heights is not a \
                 quantity anything is a share of. For the estimated shape, \
                 `{m} * density + x(<measure>)`; for shares of the rows themselves, cut them \
                 into cells first: `bar * bin * proportion + x(<measure>)` is the same curve's \
                 histogram, read as fractions."
            ),
        });
        return;
    }

    // 1b. A measured field's levels are round numbers of the value the rows carry,
    //     not parts of a whole, so a share of their sum has no reading, for the
    //     reason a density's has none (ruled 2026-12-10). Without this the zone's
    //     bands drew with every level divided by the sum of the grid's heights.
    if ts.contains(&Transform::Contour) {
        // The contour alone is offered on a mark that draws one (ruled
        // 2026-12-14): `line * contour * proportion` was told `line * contour`,
        // which a line refuses, so a mark with no reading of `contour` is
        // offered the path, as its own refusal says.
        let drawn = if mark_takes_transform(&layer.mark, &Transform::Contour)
            == TransformLegality::None { "path" } else { m };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * contour * proportion` has nothing to divide — the levels of a \
                 contour are round numbers of the value the rows measure, not parts of a \
                 whole, so the sum of the grid's values is not a quantity anything is a \
                 share of. Draw the contour alone: `{drawn} * contour`. If the value you \
                 measured is already a share, `contour` traces it as it is."
            ),
        });
        return;
    }

    // 2. A fitted curve is a value *at* each x, not a part of any total. Summing the
    //    fitted values answers nothing, so there is no denominator to be found — the
    //    same absence as `density`, arrived at from the other direction (an estimate
    //    between the observations against a fit through them).
    if let Some(fit) = ts.iter().find(|t| crate::transform::is_fit(t)) {
        let (s, shape) = (transform_name(fit), crate::transform::fit_shape(fit));
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {s} * proportion` has no total to divide by — a fitted {shape} \
                 gives a value *at* each x rather than a part of a whole, so adding those \
                 values up answers nothing and a share of the sum means nothing. Keep the \
                 fit: `{m} * {s} + x(<a>) + y(<b>)`. If the column you are fitting is \
                 already a share, compute it in your own table and plot it as an ordinary y."
            ),
        });
        return;
    }

    // 3. A pair transform leaves **two** numbers per cell, an extent rather than a
    //    quantity, and a share of an extent is not defined — normalizing both ends
    //    separately would move them by different factors and stop the pair being one
    //    span. (`bounds` reshapes two columns you already have, and lands here for the
    //    same reason it lands anywhere: what it supplies is a pair.)
    if let Some(p) = ts.iter().find(|t| is_pair_transform(t)) {
        let p = transform_name(p);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {p} * proportion` cannot take a share of a span — `{p}` leaves \
                 two numbers per cell, a low and a high, and an extent has no total it is a \
                 part of. For a single value per cell read as a share, name the statistic \
                 that makes one: `bar * mean * proportion + x(<a>) + y(<column>)`."
            ),
        });
    }
}

/// `bounds` supplies a *pre-computed* low/high pair (`bounds(lower, upper)`), so it
/// belongs to the marks that draw such a pair: `ribbon` fills it, `interval` draws a
/// whisker across it, `line`/`step` trace its two boundaries (the unfilled band), and
/// `zone` shades the region between them. On any other mark it names nothing to draw.
/// The refusal names all five, and a test holds it to the shared table. And because it *reshapes* rather than
/// computes, its two columns must actually exist and be numeric — a data-aware check,
/// so it sits in the df-gated block beside `check_jitter`.
pub(super) fn check_bounds(out: &mut Vec<Diagnostic>, df: &DataFrame, layer: &Layer) {
    if !layer.transforms.contains(&Transform::Bounds) {
        return;
    }
    // 1. A mark that draws a low/high pair — the four band marks and `zone`, read off
    //    the shared table (bounds is a pair transform, so `None` marks the rest).
    if mark_takes_transform(&layer.mark, &Transform::Bounds) == TransformLegality::None {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `bounds` supplies a pre-computed low/high pair, which five marks draw — \
                 `ribbon` fills it, `interval` whiskers it, `line`/`step` trace its two \
                 boundaries, `zone` shades the region between them — but `{}` is none of \
                 those. For a single value per group, a summary like `mean` is the transform \
                 you want.",
                mark_name(&layer.mark),
            ),
        });
        return;
    }
    // 2. Which pairs this mark needs. A band mark spans the *measure* axis and has
    //    no extent along the domain, so it requires `lower`/`upper` and has
    //    nothing to do with `start`/`end`. A `zone` is a rectangle and takes
    //    either pair, or both — whichever it is not given, the panel supplies,
    //    which is the whole reason the mark exists. An `interval` takes either
    //    pair too (ruled 2026-12-12): `lower`/`upper` are its whiskers along the
    //    measure axis, `start`/`end` its whiskers along the other one, and both
    //    pairs draw both, the error bars of a scatter on both axes. On two
    //    numeric axes the pair always lands on the measure axis, so before this
    //    a whisker along `x` beside a point layer could not be written at all.
    let Some(spec) = layer.bounds.as_ref() else {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: if layer.mark == Mark::Zone {
                "gog: `zone` needs at least one pair of columns to bound it — \
                 `bounds(lower, upper)` for the measure axis, `bounds(start, end)` for the \
                 domain axis, or all four for a box. The axis you leave out spans the panel."
                    .to_string()
            } else {
                "gog: `bounds` needs two column names — `bounds(lower, upper)`.".to_string()
            },
        });
        return;
    };

    let is_zone = layer.mark == Mark::Zone;
    let either_pair = is_zone || layer.mark == Mark::Interval;
    if !either_pair && (spec.start.is_some() || spec.end.is_some()) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `bounds(start, end)` bounds the other axis, and {} `{}` \
                 has no extent there — it spans the measure axis at each position. Keep \
                 `bounds(lower, upper)`, use `zone` to shade a rectangle, or use `interval` \
                 for whiskers along the other axis.",
                article(mark_name(&layer.mark)), mark_name(&layer.mark),
            ),
        });
        return;
    }
    if !is_zone && either_pair && spec.measure().is_none() && spec.domain().is_none() {
        let named: Vec<&str> = [("lower", &spec.lower), ("upper", &spec.upper),
                                ("start", &spec.start), ("end", &spec.end)]
            .iter().filter(|(_, v)| v.is_some()).map(|(k, _)| *k).collect();
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `interval` was given `{}` but not the other half of a pair. A whisker \
                 needs both of its ends: `bounds(lower, upper)` along the measure axis, \
                 `bounds(start = , end = )` along the other axis, or all four for both.",
                named.join("`, `"),
            ),
        });
        return;
    }
    if is_zone && spec.measure().is_none() && spec.domain().is_none() {
        // A half-named pair is the likely typo, and saying which half is missing
        // beats repeating the whole grammar at someone who nearly had it.
        let named: Vec<&str> = [("lower", &spec.lower), ("upper", &spec.upper),
                                ("start", &spec.start), ("end", &spec.end)]
            .iter().filter(|(_, v)| v.is_some()).map(|(k, _)| *k).collect();
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: if named.is_empty() {
                "gog: `zone` needs at least one complete pair — `bounds(lower, upper)` bounds it \
                 on the measure axis, `bounds(start, end)` on the domain axis, and all four make \
                 a box. The axis you leave out spans the panel.".to_string()
            } else {
                format!(
                    "gog: `zone` was given `{}` but not the other half of any pair. A rectangle \
                     needs both ends of a side: `bounds(lower, upper)`, `bounds(start, end)`, or \
                     all four.",
                    named.join("`, `"),
                )
            },
        });
        return;
    }
    if !either_pair && spec.measure().is_none() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `bounds` needs two column names — `bounds(lower, upper)`.".to_string(),
        });
        return;
    }

    // 3. Every named column must exist and be numeric — it reshapes, never computes.
    for col in [&spec.lower, &spec.upper, &spec.start, &spec.end].into_iter().flatten() {
        if df.float_col(col).is_none() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `bounds` reads a pre-computed continuous column, and `{col}` is not one in \
                     the data. Check the name, or compute the bound first — gog draws it, it does \
                     not fit the model."
                ),
            });
        }
    }
}

/// **A whisker along the other axis** (ruled 2026-12-12): an `interval`'s
/// `bounds(start = , end = )` runs along the axis its slots stand on, at each row's
/// place on the measure axis, which the plot's orientation names. Three sentences
/// have nothing to draw it with, and each drew an empty panel or moved the whisker
/// off its row before this check: the slots' axis holding categories (no number
/// lies between two of them), no column on the measure axis (no place to stand at),
/// and `dodge` (it moves a whisker within its slot, and this whisker runs through
/// the slots, so it would stand where no row is). The cube refuses
/// `interval * bounds` whole, so it is left out.
pub(super) fn check_interval_across(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>,
    df: &DataFrame, layer: &Layer,
) {
    if layer.mark != Mark::Interval || !layer.transforms.contains(&Transform::Bounds) {
        return;
    }
    let Some((start, end)) = layer.bounds.as_ref().and_then(|b| b.domain()) else { return };
    if space_of(spec) == SpaceKind::Space {
        return;
    }
    let turned = plot_orient(spec, data) == Orient::Horizontal;
    let (slot_ch, measure_ch) = if turned { (Channel::Y, Channel::X) } else { (Channel::X, Channel::Y) };
    let (slot, measure) = (channel_name(&slot_ch), channel_name(&measure_ch));
    let pair = format!("bounds(start = {start}, end = {end})");
    // **Categories on the slots' axis are asked first** (ruled 2026-12-13, from the
    // 0.6.6 test round): asked after `dodge`, "Leave out `dodge`" led to this
    // refusal. Its fix leaves out `dodge` too when nothing splits the layer, since
    // the whisker it offers would then have no groups to set side by side.
    let dodged = layer.transforms.contains(&Transform::Dodge);
    if let Some(cd) = spec.position_for(layer, &slot_ch) {
        if df.str_col(&cd.field).is_some() && df.time_unit(&cd.field).is_none() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{pair}` draws a whisker along `{slot}`, from one number to another, \
                     and `{slot}({f})` holds categories, which have no numbers between them. \
                     {fix}",
                    f = cd.field,
                    // The fix names the sentence's own columns: its first pair when it
                    // has one, else the second written first, which then reads the
                    // measure axis. Both draw.
                    fix = {
                        let fix = match layer.bounds.as_ref().and_then(|b| b.measure()) {
                            Some((lo, hi)) => format!(
                                "Leave out `start` and `end`: `bounds({lo}, {hi})` draws a whisker \
                                 along `{measure}` at each category of `{f}`.", f = cd.field),
                            None => format!(
                                "Write the pair first, `bounds({start}, {end})`, for a whisker \
                                 along `{measure}` at each category of `{f}`.", f = cd.field),
                        };
                        if dodged && super::collision::splits_of(spec, layer, Some(df)).is_empty() {
                            format!("{fix} Leave out `dodge` as well: nothing splits this layer \
                                     into groups to set side by side.")
                        } else {
                            fix
                        }
                    },
                ),
            });
            return;
        }
    }
    if dodged {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `dodge` sets whiskers side by side within a slot on `{slot}`, and \
                 `{pair}` draws a whisker along `{slot}`, through the slots, so it would be \
                 moved to a place no row holds. Leave out `dodge`, or give each group a panel \
                 of its own with `| facet()`."
            ),
        });
        return;
    }
    if spec.position_for(layer, &measure_ch).is_none() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{pair}` draws a whisker along `{slot}`, at each row's place on \
                 `{measure}`, and this layer has no `{measure}`. Bind one, \
                 `+ {measure}(<column>)`, or write the pair first, `bounds({start}, {end})`, \
                 for a whisker along `{measure}` at each `{slot}`."
            ),
        });
    }
}

/// The distributional transforms — `bin`, `density`, `smooth` — describe how values
/// are spread *along* an axis, so the axis they read must carry a number.
///
/// This question was answered in `transform.rs` for several sessions, one `eprintln!`
/// per transform, and answering it *there* made it unrefusable: the transform stage
/// runs after the legality gate, so it could only warn and then hand the renderer
/// something to draw. `bin` and `density` returned an empty frame, which drew an empty
/// panel with fabricated 0..1 axes; `smooth` returned its input unchanged, which drew
/// the raw scatter as if it were the fitted curve — the worse of the two, because it
/// looks finished. Either way a binding was accepted and silently dropped, which §12
/// forbids outright, and `writing.qmd` documented the `bin` case as a refusal that
/// never happened. It is a legality question, so it is asked here, once, and fatally.
///
/// Which axis is read is *relational*, the way `slot_orient` is: a vertical `bar * bin`
/// cuts `x`, a horizontal one cuts `y`. `smooth` reads **both** — it fits `y` against
/// `x` — so both must be numeric. Data-aware, so it sits in the df-gated block.
/// The columns a statistic, a `dodge` and a `stack` run *within*: empty for the
/// whole frame.
///
/// **Every channel that splits, splits** — `color`, `group`, `pattern` and `shape`,
/// in that order and without repeats — which is the rule `marks::split_series`
/// already stated for drawing a series. Stated once here because a rule about which
/// channels split a statistic has to be the same rule in the check and in the draw,
/// or a refusal describes a partition the renderer does not use.
///
/// This returned **one** column until 2026-09-23, `color` else `group`, and every
/// other split was merged away before the mark saw it. `pattern(era)` under
/// `interval * range` drew solid whiskers beneath a legend keyed by era, `shape`
/// under `point * mean` drew circles only, and `color` beside `group` under
/// `line * mean` drew an empty panel. Only a column of text splits in the end; the
/// transform stage passes over a numeric one, which is a ramp.
/// The channels that split a mark's rows into groups **and that this mark takes**:
/// [`split_fields_of`]'s four, less the ones `rule_for` refuses here. A `bar` takes
/// `color`, `pattern` and `group` and refuses `shape`, so advice or a relaxation
/// that named `shape` for a bar named a channel the same sentence would then refuse.
/// Read off the rule table, so a mark that gains a splitting channel is advised it
/// without anyone coming here.
pub(crate) fn splitting_channels(mark: &Mark) -> Vec<Channel> {
    [Channel::Color, Channel::Pattern, Channel::Group, Channel::Shape]
        .into_iter()
        .filter(|ch| rule_for(mark, ch).obligation != Obligation::Cannot)
        .collect()
}

pub(crate) fn split_fields_of(layer: &Layer) -> Vec<&str> {
    let mut fields: Vec<&str> = Vec::new();
    for ch in [Channel::Color, Channel::Group, Channel::Pattern, Channel::Shape] {
        if let Some(d) = layer.encodings.get(&ch) {
            if !fields.contains(&d.field.as_str()) {
                fields.push(d.field.as_str());
            }
        }
    }
    fields
}

/// `smooth` needs enough rows to fit a curve, and it needs them in every cell.
///
/// **This is the third road to the same failure §12 has now recorded twice.** The
/// minimum was never missing: `transform::smooth` returns the frame unchanged below
/// three rows, exactly as it does for a categorical axis. But *that* case is refused
/// upstream, so returning the input is only ever the `GOG_STRICT=0` fallback, while
/// this one had no gate at all — so the raw rows reached the page as the fitted
/// curve. A two-row group drew a two-vertex polyline and a ten-row group drew a
/// hundred-vertex one, side by side in the same picture, and nothing said which was
/// a fit. It is the worse half of the pair the transform's own comment names: the
/// scatter drawn as the curve *looks finished*.
///
/// **Counted per cell, because that is what the transform sees.** A statistic runs
/// inside each group, and faceting splits before any of it, so six rows can pass a
/// whole-frame count while all three of its panels fail. Both splits are read the
/// way the renderer reads them.
///
/// **Refused only when no cell can be fitted** (ruled 2026-12-02). A faceted
/// `line * straight` over `mpg` was refused whole because 4 of its 32 panels hold
/// one value of `displ`, throwing away 28 fits that exist. Each cell is now asked [`crate::transform::no_fit`], the answer
/// the transform reads too: a cell that cannot be fitted draws no fit, and a note
/// names every such cell by every column that makes it ([`note_unfitted`]). When
/// none is left to draw, the sentence asks for a fit and gets none anywhere, and it
/// is refused as before, in the same words.
///
/// **Counted over the rows the drawing fits** (ruled 2026-12-22): the ones a stated
/// `limits` keeps, in each panel, in each frame of a `play`. Counted over the whole
/// table, `x(year, limits = c(2000, 2010))` left a fit two years and no message, and
/// a frame of a sequence was never counted at all.
pub(super) fn check_smooth_rows(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    df: &DataFrame,
    layer: &Layer,
) {
    if !layer.transforms.iter().any(|t| crate::transform::is_fitted(t)) {
        return;
    }
    // A categorical axis is `check_distribution_axis`'s refusal, and it has just
    // run. Counting rows for a fit that was already declined would be a second
    // refusal for one mistake, which §12 forbids as plainly as silence.
    let axis_type = |c: &Channel| {
        spec.position_for(layer, c)
            .and_then(|e| actual_type(df, &e.field))
    };
    if [Channel::X, Channel::Y]
        .iter()
        .any(|c| axis_type(c) == Some(VarType::Discrete))
    {
        return;
    }

    // The partition, in the renderer's own terms: the two facet columns, the
    // splitting channel, and the moments of a `play`. A key that names no column
    // contributes nothing, so an unfaceted, ungrouped plot is one cell — the whole
    // frame — which is the same code, degenerate, exactly as `transform::apply`
    // treats it.
    let mut keys: Vec<&str> = spec
        .facet
        .as_ref()
        .into_iter()
        .flat_map(|f| [f.col.as_deref(), f.row.as_deref()])
        .flatten()
        .chain(split_fields_of(layer))
        .filter(|k| df.str_col(k).is_some())
        .collect();
    let play = layer.encodings.get(&Channel::Play).or(spec.channels.get(&Channel::Play))
        .map(|d| d.field.as_str())
        .filter(|p| !keys.contains(p) && (df.str_col(p).is_some() || df.float_col(p).is_some()));
    keys.extend(play);
    // A number or a date that plays is named as its frame is labeled.
    let moments: HashMap<u64, String> = play.filter(|p| df.float_col(p).is_some())
        .map(|p| crate::data::frames_across(&[df], p)).unwrap_or_default().into_iter()
        .filter_map(|f| match f.key {
            crate::data::FrameKey::Float(v) => Some((v.to_bits(), f.label)),
            crate::data::FrameKey::Str(_) => None,
        })
        .collect();

    // The rows a stated `limits` leaves out are read by no fit. When it leaves out
    // every row, `check_limit_rows` has refused the plot already.
    let limits = super::scales::limit_cut(spec, layer, df);
    let within = !limits.is_empty();
    let rows = df.len();
    // Each cell's values of `x`, cells in the order their first row comes. With no
    // `x` column to read, each row stands for a value of its own, so only the rows
    // are counted.
    let xs = spec.position_for(layer, &Channel::X).and_then(|d| df.float_col(&d.field));
    let mut order: Vec<Vec<String>> = Vec::new();
    let mut cells: HashMap<Vec<String>, Vec<f64>> = HashMap::new();
    for r in (0..rows).filter(|&r| limits.keep.get(r).copied().unwrap_or(true)) {
        // A row with no moment is in no frame.
        let Some(cell) = keys
            .iter()
            .map(|k| match (df.str_col(k), df.float_col(k)) {
                (Some(c), _) => Some(c.get(r).cloned().unwrap_or_default()),
                (None, Some(c)) => c.get(r).and_then(|v| moments.get(&v.to_bits()).cloned()),
                _ => Some(String::new()),
            })
            .collect::<Option<Vec<String>>>() else { continue };
        if !cells.contains_key(&cell) {
            order.push(cell.clone());
        }
        let x = xs.and_then(|c| c.get(r).copied()).unwrap_or(r as f64);
        cells.entry(cell).or_default().push(x);
    }

    // The same answer the transform reads (`transform::no_fit`), so the note, the
    // refusal and the drawing agree about which fits exist. It is read from the
    // transform the reader wrote, which also names it in the message: the band
    // needs more rows than its curve.
    let fit = layer.transforms.iter()
        .find(|t| crate::transform::is_fitted(t))
        .cloned()
        .unwrap_or(Transform::Smooth);
    let min_rows = crate::transform::fit_min_rows(&fit);
    let span = written_span(layer, &fit);
    let turned: Vec<Unfitted> = order.iter()
        .filter_map(|c| {
            let xs = &cells[c];
            crate::transform::no_fit(&fit, xs, span)
                .map(|why| Unfitted {
                    cell: c.clone(), why,
                    span: match why {
                        crate::transform::NoFit::Flat | crate::transform::NoFit::Window =>
                            crate::transform::least_span(&fit, xs),
                        _ => 0.0,
                    },
                })
        })
        .collect();
    if turned.is_empty() {
        return;
    }
    if turned.len() < order.len() {
        note_unfitted(out, spec, layer, &fit, &keys, play, &turned, order.len(), span);
        return;
    }
    // No cell can be fitted: the refusals, in the words they had before.
    let smallest = cells.values().map(Vec::len).min().unwrap_or(rows);
    if smallest >= min_rows {
        use crate::transform::NoFit;
        let any = |why: NoFit| turned.iter().any(|t| t.why == why);
        if any(NoFit::Window) {
            let least = turned.iter().map(|t| t.span).fold(0.0, f64::max);
            refuse_window(out, layer, &fit, smallest, least, &keys, within);
            return;
        }
        // One refusal, for the cells nearest to a fit: a wider span draws the ones
        // with three values of `x`, a line the ones with two, and nothing the ones
        // with one.
        if any(NoFit::Flat) {
            let flat = turned.iter().filter(|t| t.why == NoFit::Flat).map(|t| &cells[&t.cell][..]);
            refuse_flat(out, spec, layer, &fit, &keys, &flat.collect::<Vec<_>>(), span);
        } else if any(NoFit::TwoX) {
            refuse_two_x(out, spec, layer, &fit, &keys, &cells, within);
        } else {
            refuse_one_x(out, spec, layer, &fit, &keys, within);
        }
        return;
    }
    let name = transform_name(&fit);
    let shape = crate::transform::fit_shape(&fit);
    let reads = if crate::transform::is_fit_band(&fit) {
        format!("fits a {shape} through the rows and measures how far they fall from it, \
                 which needs at least")
    } else {
        format!("fits a {shape} through the rows and needs at least")
    };

    // Two sentences rather than one clause, so the count never has to agree with a
    // verb: *needs at least 3* and *has 2* are both true of any number. And name the
    // split that is too thin, because the fix depends on it — a reader with both a
    // facet and a color would otherwise have to guess which one to give up.
    //
    // Between the two minimums the curve can still be drawn without its band, which
    // is the nearer fix, so it is the one offered there.
    let line = crate::transform::line_of(&fit);
    let line_name = transform_name(&line);
    let curve_min = crate::transform::fit_min_rows(&line);
    let curve_alone = crate::transform::is_fit_band(&fit) && smallest >= curve_min;
    // Dropping the split is no fix when the rows together have too few values of `x`.
    let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()).unwrap_or("x");
    let all: Vec<f64> = cells.values().flatten().copied().collect();
    let together = crate::transform::no_fit(&fit, &all, None);
    let (found, fix) = if keys.is_empty() {
        (
            inside(within, &format!("this data has {smallest}.")),
            if curve_alone {
                format!("`line * {line_name}` draws the {shape} without its band, and needs \
                         only {curve_min}.")
            } else {
                format!("Plot what you have with `point` and no transform, which draws the \
                         rows as rows rather than as a {shape} through them.")
            },
        )
    } else {
        (
            inside(within, &format!(
                "split by {}, the smallest group has {smallest}.",
                or_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>())
            )),
            if together == Some(crate::transform::NoFit::TwoX) {
                format!("Together the rows have two values of `{x}`, which cannot show a \
                         curve either. {}", straight_instead(&fit, &cells))
            } else if together == Some(crate::transform::NoFit::OneX) {
                format!("Together the rows have one value of `{x}`, which cannot show a \
                         {shape} either. Plot what you have with `point` and no transform.")
            } else if curve_alone {
                format!("Drop the split so the fit reads the rows together, or draw the \
                         {shape} without its band with `line * {line_name}`, which needs \
                         only {curve_min}.")
            } else {
                format!("Drop the split so the fit reads the rows together, or plot what you \
                         have with `point` and no transform, which draws the rows as rows \
                         rather than as a {shape} through them.")
            },
        )
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!("gog: `{name}` {reads} {min_rows} of them. {found} {fix}"),
    });
}

/// **A span must leave every local fit enough rows** (spec §5, `smooth`). Each local
/// fit of a LOESS curve reads the `⌊n · span⌋` nearest rows of its group, R's rule
/// ([`crate::transform::loess_window`]), and that window must be at least what the
/// default span gives the fewest rows the fit accepts
/// ([`crate::transform::loess_min_window`]): 3 for a curve, 5 for its band. A
/// smaller window was widened in silence before `span` could be written, which
/// would now draw a different span from the one asked for, so it is refused, with
/// the smallest span that works on these rows. Only a span that was written is
/// asked about: the default always clears it once the row count does.
///
/// `least` is the smallest span that draws every one of these cells: rows enough in
/// each window, and more than one value of `x` ([`crate::transform::least_span`]),
/// so the span this names is never refused in its turn.
fn refuse_window(out: &mut Vec<Diagnostic>, layer: &Layer, fit: &Transform,
                 smallest: usize, least: f64, keys: &[&str], within: bool) {
    let Some(span) = written_span(layer, fit) else { return };
    let window = crate::transform::loess_window(smallest, span);
    let need = crate::transform::loess_min_window(fit);
    let name = transform_name(fit);
    let shape = crate::transform::fit_shape(fit);
    let piece = if crate::transform::is_fit_band(fit) {
        format!("a band around a {shape}")
    } else {
        format!("a {shape}")
    };
    let whose = if keys.is_empty() && within {
        format!("the {smallest} rows inside the limits")
    } else if keys.is_empty() {
        format!("the table's {smallest} rows")
    } else {
        format!(
            "the smallest group's {smallest} rows (split by {})",
            or_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>())
        )
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `{name}(span = {span})` leaves each local fit too few rows. A span is a \
             share of the rows: {span} of {whose}, rounded down, is {window}, and each local \
             fit of {piece} needs at least {need}. Give a span of at least {least}, or \
             leave `span` out for the default, {}.",
            crate::ir::DEFAULT_SPAN
        ),
    });
}

/// One cell a fit turns down, and why: the cell's values in `keys` order.
struct Unfitted {
    cell: Vec<String>,
    why: crate::transform::NoFit,
    /// The smallest span that would fit it, when the span is what turned it down.
    span: f64,
}

/// The `span` the reader wrote on a LOESS fit, the only one a window is asked about:
/// the default always clears it once the row count does.
fn written_span(layer: &Layer, fit: &Transform) -> Option<f64> {
    match fit {
        Transform::Smooth => layer.smooth.as_ref().and_then(|f| f.span),
        Transform::SmoothBand => layer.smooth_band.as_ref().and_then(|c| c.span),
        _ => None,
    }
}

/// **A fit needs two different `x` values** (spec §5, `straight` and `smooth`).
/// Over a single `x` a least-squares line has no slope and a curve has no length:
/// the fit has a mean and no direction, and drawing a point or a vertical stroke in
/// its place would be a picture of a fit that does not exist. Refused here only when
/// no cell has two; a cell among others that do is [`note_unfitted`]'s.
fn refuse_one_x(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    layer: &Layer,
    fit: &Transform,
    keys: &[&str],
    within: bool,
) {
    let name = transform_name(fit);
    let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()).unwrap_or("x");
    let found = inside(within, &if keys.is_empty() {
        format!("every row has the same `{x}`.")
    } else {
        format!(
            "split by {}, every group has one value of `{x}`.",
            or_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>()),
        )
    });
    let reads = match crate::transform::line_of(fit) == Transform::Straight {
        true => "fits a line through the rows, and a line needs two different values of `x` \
                 to have a slope.",
        false => "fits a curve across the rows' values of `x`, and needs two different ones.",
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `{name}` {reads} {found} Plot what you have with `point` and no \
             transform, or summarize it with `point * mean`."
        ),
    });
}

/// What was found in the rows, as a sentence. Rows a `limits` left out were not
/// counted, and the count is said to be of the rest, or it contradicts the table.
fn inside(within: bool, found: &str) -> String {
    let lead = if within { "inside the limits, " } else { "" };
    let said = format!("{lead}{found}");
    said[..1].to_uppercase() + &said[1..]
}

/// The fit for rows with two values of `x`: the least-squares line or its band,
/// whichever these cells have the rows for. A band of a line needs three rows and the
/// line itself two, so a cell of two rows is offered the line alone, and where every
/// cell has one row the split goes too.
fn straight_instead(fit: &Transform, cells: &HashMap<Vec<String>, Vec<f64>>) -> String {
    let fits = |t: &Transform| cells.values().any(|xs| crate::transform::no_fit(t, xs, None).is_none());
    let band = crate::transform::is_fit_band(fit);
    let offer = if band && fits(&Transform::StraightBand) {
        "Write `straight_band` in place of `smooth_band` to draw the band of a line"
    } else if band && fits(&Transform::Straight) {
        "Write `line * straight` to draw a line without a band"
    } else if fits(&Transform::Straight) {
        "Write `straight` in place of `smooth` to draw a line"
    } else if band {
        "Drop the split and write `straight_band` in place of `smooth_band` to draw the \
         band of a line"
    } else {
        "Drop the split and write `straight` in place of `smooth` to draw a line"
    };
    format!("{offer}, or summarize the rows with `point * mean`.")
}

/// **A curve needs three different `x` values** (spec §5, ruled 2026-12-22). Over two,
/// every local fit reads the rows of one, so the curve was two flat lines at their
/// means with a jump halfway, which is neither the rows' trend nor a curve. A line
/// through the two is, so that is the direction.
fn refuse_two_x(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    layer: &Layer,
    fit: &Transform,
    keys: &[&str],
    cells: &HashMap<Vec<String>, Vec<f64>>,
    within: bool,
) {
    let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()).unwrap_or("x");
    let every = cells.values().all(|xs| crate::transform::distinct_x(xs) == 2);
    let found = inside(within, &if keys.is_empty() {
        format!("the rows have two values of `{x}`.")
    } else {
        format!(
            "split by {}, {} of `{x}`.",
            or_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>()),
            if every { "every group has two values" } else { "no group has more than two values" },
        )
    });
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `{}` {TWO_X}. {found} {}",
            transform_name(fit), straight_instead(fit, cells)
        ),
    });
}

/// Why a curve is not fitted over two values of `x`, in the refusal and the note.
const TWO_X: &str = "fits a curve across the rows' values of `x`, and needs three different \
                     ones, because two cannot show a curve";

/// **A span must reach more than one value of `x`** (ruled 2026-12-22). A span is a
/// share of the rows, so over a column with few values, such as a survey's years, a
/// small one can hold rows enough and still read a single value, and the curve is a
/// staircase through the values' means.
fn refuse_flat(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    layer: &Layer,
    fit: &Transform,
    keys: &[&str],
    flat: &[&[f64]],
    span: Option<f64>,
) {
    let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()).unwrap_or("x");
    let split = if keys.is_empty() {
        String::new()
    } else {
        format!(
            " in every group (split by {})",
            or_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>())
        )
    };
    // The default is offered only where it draws every one of these groups.
    let default = span.is_some()
        && flat.iter().all(|xs| crate::transform::no_fit(fit, xs, None).is_none());
    let or_default = match default {
        true => format!(", or leave `span` out for the default, {}", crate::ir::DEFAULT_SPAN),
        false => String::new(),
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: {} leaves each local fit one value of `{x}` to read{split}, so the curve \
             would be a staircase. A span is a share of the rows, and here many rows share \
             each value of `{x}`. Give a span of at least {}{or_default}.",
            span_written(fit, span), widest_span(fit, flat)
        ),
    });
}

/// The fit as it was written, with the span it draws at.
fn span_written(fit: &Transform, span: Option<f64>) -> String {
    match span {
        Some(s) => format!("`{}(span = {s})`", transform_name(fit)),
        None => format!("`{}`, at its default span of {},", transform_name(fit),
                        crate::ir::DEFAULT_SPAN),
    }
}

/// The smallest span that fits a curve with a slope in every one of these groups.
fn widest_span(fit: &Transform, groups: &[&[f64]]) -> f64 {
    groups.iter().map(|xs| crate::transform::least_span(fit, xs)).fold(0.0, f64::max)
}

/// **The cells a fit is not drawn in, said by name** (ruled 2026-12-02). The fit is
/// drawn in every cell [`crate::transform::no_fit`] accepts and in no other, so this
/// is an Assumption rather than a refusal: the sentence draws, and here is what it
/// left out and why. One note for each reason, since each has its own fix.
///
/// **Each cell is named by every column that makes it**, or a reader cannot tell
/// which panel or group a name means. The names follow the ones a path gives the
/// series it leaves out: a panel as `` `col / row` ``, a group as `` `value` ``, and
/// a group inside a panel as `` `value` (panel `col / row`) ``. A frame of a `play`
/// is named the same way. Up to four are named; past four, three are named and the
/// rest counted.
#[allow(clippy::too_many_arguments)]
fn note_unfitted(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    layer: &Layer,
    fit: &Transform,
    keys: &[&str],
    play: Option<&str>,
    turned: &[Unfitted],
    cells: usize,
    span: Option<f64>,
) {
    use crate::transform::NoFit;
    let facet: Vec<&str> = spec.facet.as_ref().into_iter()
        .flat_map(|f| [f.col.as_deref(), f.row.as_deref()])
        .flatten()
        .collect();
    let split = keys.iter().any(|k| !facet.contains(k) && Some(*k) != play);
    let (one, many) = match (split, keys.iter().any(|k| facet.contains(k))) {
        (true, _) => ("group", "groups"),
        (false, true) => ("panel", "panels"),
        (false, false) => ("frame", "frames"),
    };
    let name_of = |cell: &[String]| -> String {
        let (mut series, mut panel, mut frame) = (Vec::new(), Vec::new(), Vec::new());
        for (k, v) in keys.iter().zip(cell) {
            if facet.contains(k) { &mut panel } else if Some(*k) == play { &mut frame } else { &mut series }
                .push(v.as_str());
        }
        // The first of the three that is there is the name, and the rest say where.
        let mut parts = [("", series.join(", ")), ("panel ", panel.join(" / ")), ("frame ", frame.join(""))]
            .into_iter().filter(|(_, v)| !v.is_empty());
        let name = parts.next().map(|(_, v)| format!("`{v}`")).unwrap_or_default();
        let place: Vec<String> = parts.map(|(what, v)| format!("{what}`{v}`")).collect();
        if place.is_empty() { name } else { format!("{name} ({})", place.join(", ")) }
    };
    let name = transform_name(fit);
    let noun = match crate::transform::is_fit_band(fit) {
        true => "band",
        false => crate::transform::fit_shape(fit),
    };
    let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()).unwrap_or("x");
    let drawn = cells - turned.len();
    let rest = match drawn {
        1 => format!("The other {one} is drawn."),
        n => format!("The other {n} are drawn."),
    };
    let together = format!(
        "Without the split by {}, one {noun} reads all the rows.",
        and_list(&keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>())
    );
    for why in [NoFit::Rows, NoFit::OneX, NoFit::TwoX, NoFit::Window, NoFit::Flat] {
        let these: Vec<&Unfitted> = turned.iter().filter(|t| t.why == why).collect();
        if these.is_empty() {
            continue;
        }
        // Every name up to four; past that, three and a count, so the count is never
        // "1 more" where the name would have fit.
        const SHOWN: usize = 3;
        let shown = if these.len() <= SHOWN + 1 { these.len() } else { SHOWN };
        let mut listed: Vec<String> = these.iter().take(shown).map(|t| name_of(&t.cell)).collect();
        if these.len() > shown {
            listed.push(format!("{} more", these.len() - shown));
        }
        let list = and_list(&listed);
        let k = these.len();
        let (which, get, they, them) = match k {
            1 => (format!("the {one}"), "gets", "it", "it"),
            _ => (format!("the {k} {many}"), "get", "they", "them"),
        };
        let message = match why {
            NoFit::Rows => format!(
                "gog: `{name}` needs at least {} rows to fit its {noun}, so {which} with fewer \
                 {get} no {noun}: {list}. {rest} {together}",
                crate::transform::fit_min_rows(fit)
            ),
            NoFit::OneX => {
                let reads = match crate::transform::line_of(fit) == Transform::Straight {
                    true => "fits a line through the rows, and a line needs two different \
                             values of `x` to have a slope",
                    false => "fits a curve across the rows' values of `x`, and needs two \
                              different ones",
                };
                format!("gog: `{name}` {reads}, so {which} where every row has one value of \
                         `{x}` {get} no {noun}: {list}. {rest} {together}")
            }
            NoFit::TwoX => {
                let line = if crate::transform::is_fit_band(fit) { "straight_band" } else { "straight" };
                format!("gog: `{name}` {TWO_X}, so {which} where the rows have two values of \
                         `{x}` {get} no {noun}: {list}. {rest} `{line}` in place of `{name}` \
                         draws in {them} too.")
            }
            NoFit::Flat => {
                let least = these.iter().map(|t| t.span).fold(0.0, f64::max);
                format!("gog: {} leaves each local fit one value of `{x}` to read in {which} \
                         with the fewest values, so {they} {get} no {noun}: {list}. {rest} A \
                         span of at least {least} fits {them} too.", span_written(fit, span))
            }
            NoFit::Window => {
                let span = span.unwrap_or(crate::ir::DEFAULT_SPAN);
                let least = these.iter().map(|t| t.span).fold(0.0, f64::max);
                format!("gog: `{name}(span = {span})` leaves each local fit too few rows in \
                         {which} with the fewest rows, so {they} {get} no {noun}: {list}. \
                         {rest} A span of at least {least} fits {them} too.")
            }
        };
        out.push(Diagnostic { kind: DiagnosticKind::Assumption, message });
    }
}

pub(super) fn check_distribution_axis(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
    df: &DataFrame,
    li: usize,
    layer: &Layer,
) {
    let xd = spec.position_for(layer, &Channel::X);
    let yd = spec.position_for(layer, &Channel::Y);
    let xt = xd.and_then(|c| actual_type(df, &c.field));
    let yt = yd.and_then(|c| actual_type(df, &c.field));
    // How many axes this layer's transform is read over — the dimensionality rule,
    // which needs the space now that a `bar` cuts one axis flat and two in the cube.
    let both = cuts_both_positions(&layer.mark, space_of(spec));

    // The axis a synthesizing transform *writes* to is the measured one; it reads
    // the other. For a bar, orientation decides which — the same call `check` makes
    // to pick `synth_axis` (`reads_orientation`), so the two can never disagree
    // about the key axis. It asked `is_slot_mark` until 2026-10-11, so a counting
    // `text`, and then a counting `point`, read their key off `x` here and off `y`
    // there: `point * bin * stack + x(gdp) + y(region)` lost the refusal a bar gets,
    // that `bin` cannot cut a category.
    let (xf, yf) = (xd.map_or("", |c| c.field.as_str()), yd.map_or("", |c| c.field.as_str()));
    let key = if orients(spec, layer, df) && layer_orient(layer, df, xf, yf) == Orient::Horizontal {
        Channel::Y
    } else {
        Channel::X
    };
    let named = |ch: &Channel| -> Option<(String, VarType)> {
        let cd = match ch {
            Channel::Y => yd?,
            _ => xd?,
        };
        let t = if matches!(ch, Channel::Y) { yt } else { xt }?;
        Some((format!("{}({})", channel_name(ch), cd.field), t))
    };

    // Does a transform outside `mine` measure the cells? A tally only tallies when
    // nothing else in the chain does: beside another measurement `proportion` is a
    // normalizer of it, and `count` beside one is a contradiction `check_chain_jobs`
    // has already refused. Either way the tally's question about the axes is not
    // being asked, and answering it anyway printed a refusal of `zone * proportion`
    // under `zone * density * proportion`, once per axis, after the sentence's own.
    let measured_by_other = |mine: &[Transform]| {
        layer.transforms.iter().any(|u| {
            !mine.contains(u)
                && crate::transform::jobs(u, crate::transform::JobContext::default()).measure
        })
    };

    for t in &layer.transforms {
        // A mark that refuses the transform outright has said so in its own words
        // (`check_marks_that_take_no_transform`), and what the transform would have
        // asked of the axes is moot. Answering it anyway told a `path * count` reader
        // about `zone * count`, in a sentence with no `zone` in it.
        // **`bin` keys a pair on a span mark** (`interval * bin * range`): legal by
        // the chain though the grid's cell for the mark alone says none, so the axis
        // it cuts is asked of it too (ruled 2026-12-13). Skipped, a category under
        // `interval * bin * range` drew an empty panel with no message, where every
        // other mark refuses `bin` over a category.
        // A ribbon in the cube is refused whole, toward `path` (`z_refusal`), so a
        // `bin` there is left to that refusal: offering `ribbon * range` sent the
        // reader to it (ruled 2026-12-13, from the 0.6.6 test round).
        let keys_a_pair = *t == Transform::Bin
            && matches!(layer.mark, Mark::Interval | Mark::Ribbon)
            && !(layer.mark == Mark::Ribbon && space_of(spec) == SpaceKind::Space)
            && layer.transforms.iter().any(super::matrix::is_pair_transform);
        if mark_takes_transform(&layer.mark, t) == TransformLegality::None && !keys_a_pair {
            continue;
        }
        // Which axes this transform reads, and **which type it refuses there**.
        //
        // The second half is new with the tile plot, and it is what makes the pair
        // `bin`/`count` one rule rather than two: *`bin` cuts, `count` tallies.* A
        // cutting transform needs room to cut, so it refuses a category; a tallying
        // one needs cells that already exist, so it refuses a number. Same axis, same
        // question, opposite answers — and stating the polarity here keeps both in the
        // one function that asks a position's type.
        let (required, refuses): (&[Channel], VarType) = match t {
            Transform::Smooth | Transform::SmoothBand | Transform::Straight
            | Transform::StraightBand => (&[Channel::X, Channel::Y], VarType::Discrete),
            // A **field** is a quantity that exists between the data points, so it
            // needs two axes with somewhere to spread and refuses a category on
            // either. Asked of `has_no_measure_axis` rather than of a mark name, so
            // the `zone` heatmap and the `path` contour cannot answer it differently.
            // Two categories leave `bin` nothing to cut, which `bin` says itself.
            Transform::Density if both && layer.transforms.contains(&Transform::Bin)
                && (xt, yt) == (Some(VarType::Discrete), Some(VarType::Discrete)) => continue,
            Transform::Density if both => {
                (&[Channel::X, Channel::Y], VarType::Discrete)
            }
            // A **cut** asks for less, and the difference is the mixed mesh. `bin`
            // does not need two continuous axes, it needs *something to cut*: it cuts
            // the axis with a width and leaves alone the one that arrives already
            // cut, because a category is a cell. So it refuses only where **neither**
            // axis can be cut — where there is no bin to make and the transform the
            // user wanted is `count` (spec §5).
            //
            // Why `density` is not the same case, since the two are otherwise one
            // rule: a tally over a product mesh is **joint**, so every cell holds the
            // same kind of measurement and the ramp compares them honestly. A density
            // per category would be **conditional** — each slot's estimate integrating
            // to 1 on its own — so the cells would not be comparable across slots and
            // the color scale would say they were. That is the *which margin
            // normalizes* question the 100% stacked bar asks, and it is not answered
            // by giving one transform two meanings depending on the types it was
            // handed.
            Transform::Bin
                if both
                    && (xt, yt) == (Some(VarType::Discrete), Some(VarType::Discrete)) =>
            {
                (&[Channel::X, Channel::Y], VarType::Discrete)
            }
            Transform::Bin if both => continue,
            // The **violin**: a category is one slot, and a slot is exactly what this
            // reading spreads the estimate *across* rather than along. So the type
            // that refuses `density` everywhere else is the one that selects this
            // reading, which is why the exemption is asked of `slot_density` rather
            // than written out again here — the fourth reading of one transform, on
            // the pattern `path`/`zone` set (spec §5).
            Transform::Density if slot_density(spec, layer, Some(df)).is_some() => continue,
            // Over bins, `bin` owns the key axis and says so itself; a second refusal
            // of the same category would read as a second problem.
            Transform::Density if layer.transforms.contains(&Transform::Bin) => continue,
            Transform::Bin | Transform::Density => (std::slice::from_ref(&key), VarType::Discrete),
            // A cut supplies the cells, so the tally has somewhere to land and the
            // axis's own type stops mattering — the same exemption `check_pair_summary`
            // gives the five value statistics, and for the identical reason. Without
            // it `zone * bin * proportion` was refused *as* `zone * proportion`, quoting
            // a continuous `x` and advising the `bin` the sentence already had.
            Transform::Count | Transform::Proportion
                if layer.transforms.contains(&Transform::Bin) => continue,
            Transform::Count if measured_by_other(&[Transform::Count, Transform::Proportion]) => continue,
            Transform::Proportion if measured_by_other(&[Transform::Proportion]) => continue,
            // The tally read in two dimensions — the tile plot. Its cells are the
            // categories, so *both* axes must have them, and a continuous position is
            // the mistake here rather than a categorical one. On a mark that has a
            // measure axis `count` is unconstrained (a `bar` tallies distinct numbers
            // happily), so this fires only where the tally is also the extent.
            Transform::Count | Transform::Proportion if both => {
                (&[Channel::X, Channel::Y], VarType::Continuous)
            }
            _ => continue,
        };
        // **Every axis at fault, in one refusal.** This loop used to push a message
        // per axis, so a sentence with both positions wrong printed the same paragraph
        // twice, each copy naming one binding and ending "and so is the other one". A
        // paragraph printed twice reads as two problems, and there is one (§12).
        let faults: Vec<(String, String)> = required.iter()
            .filter_map(|ch| named(ch))
            .filter(|(_, vt)| *vt == refuses)
            .map(|(binding, _)| {
                let field = binding.split_once('(')
                    .map_or("<column>", |(_, f)| f.trim_end_matches(')'))
                    .to_string();
                (binding, field)
            })
            .collect();
        // A date or a grid's numbers key a zone's cells for a tally, as they do
        // for a plain zone (ruled 2026-12-12), so only the other numbers are faults.
        let mut faults = faults;
        if matches!(t, Transform::Count | Transform::Proportion) {
            faults.retain(|(_, f)| !zone_number_keys(layer, df, f, space_of(spec)));
        }
        let Some((_, first_field)) = faults.first() else { continue };
        let binding = faults.iter().map(|(b, _)| b.as_str()).collect::<Vec<_>>().join("` and `");
        let is = if faults.len() > 1 { "are both" } else { "is" };
        let m = mark_name(&layer.mark);
        let message = match t {
            // A zone bins to *make* its cells, and a category's cell exists already
            // — so the direction is `count`, the transform that tallies into cells
            // rather than cutting them. The one-dimensional pair says the same thing
            // (`bar * bin` against `bar * count`); this is that sentence with both
            // axes in it.
            //
            // It fires only where **both** axes are categorical, since the mixed mesh
            // is legal: one category left for `bin` to work around is a plot, and two
            // is nothing to cut at all.
            Transform::Bin if layer.mark == Mark::Zone => format!(
                "gog: `zone * bin` cuts an axis into cells, and there is no axis here it can \
                 cut — `{binding}` {is} categorical. A category is one slot, with no width to \
                 cut. To tally rows into the cells two categorical axes already make, `count` \
                 is the transform that does it: `zone * count + x(<a>) + y(<b>)` draws a cell \
                 per pair, colored by how many rows fell there. (With *one* categorical axis \
                 `zone * bin` draws the mixed mesh — the continuous axis cut into cells, one \
                 row of them per category.)"
            ),
            // The mirror, and the reason it reads as one rule: a tally needs cells that
            // exist, a cut makes them. Naming `bin` back is the whole fix. The mark is
            // the sentence's own: a 3-D `bar` reads its tally over two axes as well.
            // On a flat or polar zone a date or a grid's numbers make cells too
            // (ruled 2026-12-12), so the message names all three and says why these
            // numbers are none of them.
            Transform::Count | Transform::Proportion
                if layer.mark == Mark::Zone
                    && matches!(space_of(spec), SpaceKind::Flat | SpaceKind::Polar) => format!(
                "gog: `zone * {}` tallies rows into the cells the axes already make (a \
                 category, a date or an evenly spaced number makes them), and `{binding}` \
                 {is} continuous, with values that are not evenly spaced — such a number is \
                 a point, and a point owns no cell. To cut a continuous axis into cells \
                 first, `bin` is the transform that does it: `zone * bin` counts the rows in \
                 each, which is the heatmap.",
                transform_name(t),
            ),
            Transform::Count | Transform::Proportion => {
                let (dodge, beside) = match (&layer.mark, space_of(spec)) {
                    (Mark::Bar, SpaceKind::Space) =>
                        side_by_side_in_cells(spec, data, li, &[Transform::Bin])
                            .unwrap_or_default(),
                    _ => ("", ""),
                };
                format!(
                    "gog: `{m} * {}` tallies rows into the cells that two *categorical* axes \
                     already make, and `{binding}` {is} continuous — a number is a point, and a \
                     point owns no cell. To cut a continuous axis into cells first, `bin` is the \
                     transform that does it: `{m} * bin{dodge}` counts the rows in each{}{beside}.",
                    transform_name(t),
                    if layer.mark == Mark::Zone { ", which is the heatmap" } else { " cell" },
                )
            }
            // The same sentence for a field, whose plane is the two axes rather than a
            // mesh cut across them: an estimate needs somewhere to spread, and a
            // category is one slot with no room to spread in.
            // **The mixed mesh, as a density** (ruled 2026-12-02). Each cell would be
            // its count divided by the rows and the cell's area, and a category's slot
            // has no area; divided within each category instead, the cells would be
            // conditional densities under one color scale, the reason given above.
            Transform::Density if both && layer.transforms.contains(&Transform::Bin) => format!(
                "gog: `{m} * bin * density` divides each cell's count by the number of rows \
                 and the cell's area, and `{binding}` {is} categorical: a category is one slot, with \
                 no width, so its cells have no area. To compare how a number is spread in \
                 each `{first_field}`, draw one histogram per group: \
                 `bar * bin * density + x(<measure>) + color({first_field})`. To count the \
                 rows in each cell, `{m} * bin` draws the mixed mesh."
            ),
            Transform::Density if both => format!(
                "gog: `{m} * density` estimates a density over the *plane*, and `{binding}` \
                 {is} categorical — a category is one slot, with no interval for the estimate \
                 to spread along. Both axes must be continuous. To compare one continuous \
                 distribution across categories, `line * density + color({first_field})` \
                 draws a curve per group."
            ),
            // On a span mark the category already groups the rows the pair is
            // computed over, so the way out is the chain without `bin`, which draws
            // one span for each category (ruled 2026-12-13); `{m} * count` would be
            // refused.
            Transform::Bin if keys_a_pair => {
                let chain = std::iter::once(m)
                    .chain(layer.transforms.iter().filter(|u| **u != Transform::Bin).map(transform_name))
                    .collect::<Vec<_>>().join(" * ");
                let positions = [Channel::X, Channel::Y, Channel::Z].iter()
                    .filter_map(|ch| spec.position_for(layer, ch)
                        .map(|d| format!("{}({})", channel_name(ch), d.field)))
                    .collect::<Vec<_>>().join(" + ");
                let each = if space_of(spec) == SpaceKind::Space {
                    "one whisker in each cell of the floor"
                } else {
                    "one span for each category"
                };
                format!(
                    "gog: `bin` cuts a continuous axis into intervals, and `{binding}` {is} \
                     categorical — a category is one slot, with no width to cut. A category \
                     already groups the rows, so drop `bin`: `{chain} + {positions}` draws \
                     {each}."
                )
            }
            // With a number on the other position, the sentence most likely meant a
            // histogram of that number for each category, which is a split, not a
            // key. Said for every mark that reads its orientation, as the point's
            // refusal said it before a counting point could lie on its side.
            Transform::Bin => {
                let other = if key == Channel::Y { Channel::X } else { Channel::Y };
                let split = match named(&other) {
                    Some((kept, VarType::Continuous)) => format!(
                        " To cut `{}` into bins for each `{first_field}`, keep `{kept}` and \
                         write `color({first_field})` in place of `{binding}`.",
                        kept.split_once('(').map_or("", |(_, f)| f.trim_end_matches(')'))
                    ),
                    _ => String::new(),
                };
                format!(
                    "gog: `bin` cuts a continuous axis into intervals, and `{binding}` {is} \
                     categorical — a category is one slot, with no width to cut. To tally rows \
                     per category, `count` is the transform that does it: `{m} * count`.{}{split}",
                    lone_series_note(spec, data, li, &[Transform::Count])
                )
            }
            // **A number on the other axis is the violin's sentence**, written on a
            // mark that cannot draw it: the four that can were let through above by
            // `slot_density`. "No number line" would be false here, with `life` on
            // it, so the refusal names the reading and the marks that draw it. This
            // is also the only paragraph: `synth_axis_names_a_column` stands aside,
            // since `density` does read the number.
            Transform::Density if !takes_slot_reading(&layer.mark) && matches!(
                named(&if key == Channel::Y { Channel::X } else { Channel::Y }),
                Some((_, VarType::Continuous))
            ) => {
                let other = if key == Channel::Y { Channel::X } else { Channel::Y };
                let (num_binding, _) = named(&other).expect("matched just above");
                let num = num_binding.split_once('(')
                    .map_or("", |(_, f)| f.trim_end_matches(')'));
                let (on_x, on_y) = if key == Channel::X { (first_field.as_str(), num) }
                    else { (num, first_field.as_str()) };
                let bindings = if key == Channel::X { format!("`{binding}` and `{num_binding}`") }
                    else { format!("`{num_binding}` and `{binding}`") };
                format!(
                    "gog: `{m} * density` with {bindings} asks for a violin: how `{num}` is \
                     spread within each `{first_field}`, drawn across each category's slot. \
                     A `{m}` cannot draw it, because it draws a separate mark at each place \
                     the curve was estimated. Only a mark that draws one connected curve can: \
                     `ribbon` fills the violin, `area` fills half of it, and `line` or `step` \
                     draws that half unfilled. For one violin per `{first_field}`, write \
                     `ribbon * density + x({on_x}) + y({on_y})`; for one curve per \
                     `{first_field}`, `line * density + x({num}) + color({first_field})`."
                )
            }
            // The share is tried with the reader's other bindings (ruled 2026-12-21): a
            // `text` has its `label` and a `point` its `shape`, which no bar takes, so
            // there the reader's own mark is offered where it draws the share.
            Transform::Density => {
                let draws = |mark: Mark| {
                    let mut trial = spec.clone();
                    let l = &mut trial.layers[li];
                    if mark == Mark::Text {
                        l.encodings.insert(Channel::Label, ChannelDef::field(crate::transform::CELL_SHARE));
                    }
                    l.mark = mark;
                    l.transforms = vec![Transform::Proportion];
                    trial_draws(&trial, data)
                };
                let share = match &layer.mark {
                    Mark::Bar => "`bar * proportion`".to_string(),
                    mark if draws(Mark::Bar) || !draws(mark.clone()) => "`bar * proportion`".to_string(),
                    Mark::Text => "`text * proportion`, with `label(proportion)` to print each share".to_string(),
                    _ => format!("`{m} * proportion`"),
                };
                format!(
                    "gog: `density` estimates a continuous distribution, and `{binding}` {is} \
                     categorical — there is no number line for the curve to spread along. For \
                     the share of rows in each category, that is {share}."
                )
            }
            // The band's direction is the band per category, as the line's is the
            // value per category: `smooth_band` is to `smooth` what `confidence` is
            // to `mean`, so the pair answers the pair.
            // Written as a whole sentence in the reader's positions (ruled
            // 2026-12-18): the bare chain kept a numeric `color`, which an
            // `interval` refuses. Over two categories the measure is named.
            Transform::SmoothBand | Transform::StraightBand => {
                let at = |ch: &Channel, d: Option<&ChannelDef>| d.map_or(
                    format!("{}(<measure>)", channel_name(ch)),
                    |d| format!("{}({})", channel_name(ch), d.field));
                let ys = if faults.len() > 1 { "y(<measure>)".to_string() } else { at(&Channel::Y, yd) };
                format!(
                    "gog: `{}` fits a {} of `y` against `x`, and `{binding}` {is} \
                     categorical — a fit needs a number line to run along. For a typical \
                     value per category and how precisely it is known, `interval * \
                     confidence + {} + {ys}` says it directly.",
                    transform_name(t), crate::transform::fit_shape(t), at(&Channel::X, xd),
                )
            }
            // Over two categories a mean has no measure to read either, so the
            // sentence names one (ruled 2026-12-18): `point * mean` was refused in
            // turn for its two categorical axes.
            _ if faults.len() > 1 => format!(
                "gog: `{}` fits a {} of `y` against `x`, and `{binding}` {is} \
                 categorical — a fit needs a number line to run along. For a typical value \
                 of a measure in each `{first_field}`, `bar * mean + x({first_field}) + \
                 y(<measure>)` says it directly.",
                transform_name(t), crate::transform::fit_shape(t),
            ),
            _ => format!(
                "gog: `{}` fits a {} of `y` against `x`, and `{binding}` {is} \
                 categorical — a fit needs a number line to run along. For a typical value \
                 per category, `bar * mean` (or `point * mean`) says it directly.",
                transform_name(t), crate::transform::fit_shape(t),
            ),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message,
        });
    }
}

/// A plain-number `bin(width = )` cannot cut a time axis, because the number does
/// not say its unit (spec §5).
///
/// Every binding sends a moment as seconds since 1970, so `bin(width = 7)` on a
/// column of dates cut bins seven *seconds* wide: twenty days drew 19 bars each 0
/// pixels across, an empty panel with a count axis and no message, and ten years
/// of dates held 45 million bins and 1.3 GB of memory to draw it. The reader meant
/// days, very likely, and a number cannot say so: an R `Date` counts days, a
/// JavaScript `Date` milliseconds, the engine seconds. So the width is refused,
/// with the count as the direction, since `bin(30)` divides the range and needs no
/// unit at all. The same units trap is why a time axis's `limits` are written in
/// dates and converted by the binding (§10); a width written as a duration, each
/// language's own, is the way out that is not built.
pub(super) fn check_bin_width_on_time(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    df: &DataFrame,
    layer: &Layer,
) {
    if !layer.transforms.contains(&Transform::Bin) { return; }
    // `bins` wins when both arrive, so only a width the layout would use is asked.
    let Some(BinSpec { width: Some(width), bins: None, .. }) = &layer.bin else { return };

    let xd = spec.position_for(layer, &Channel::X);
    let yd = spec.position_for(layer, &Channel::Y);
    let (xf, yf) = (xd.map_or("", |c| c.field.as_str()), yd.map_or("", |c| c.field.as_str()));
    // The axes the cut is made on, decided as `check_distribution_axis` decides
    // them: both in two dimensions, otherwise the key, which a layer on its side
    // reads off `y`.
    let cut: &[Channel] = if cuts_both_positions(&layer.mark, space_of(spec)) {
        &[Channel::X, Channel::Y]
    } else if orients(spec, layer, df) && layer_orient(layer, df, xf, yf) == Orient::Horizontal {
        &[Channel::Y]
    } else {
        &[Channel::X]
    };
    let Some((binding, unit)) = cut.iter().find_map(|ch| {
        let cd = if matches!(ch, Channel::Y) { yd? } else { xd? };
        let unit = df.time_unit(&cd.field)?;
        Some((format!("{}({})", channel_name(ch), cd.field), unit))
    }) else { return };
    let holds = match unit {
        crate::time::TimeUnit::Day => "dates",
        crate::time::TimeUnit::Second => "times",
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `bin(width = {width})` does not say what unit {width} is in, and `{binding}` \
             holds {holds}. gog measures time in seconds, so these bins would be {width} \
             seconds wide. Give the number of bins instead, such as `bin(30)`."
        ),
    });
}

/// The pair transforms `range`/`confidence` produce a low/high pair, which only
/// the *span* marks draw (`interval` whiskers it, `ribbon` fills it, `line`/`step`
/// trace its two boundaries). Composed onto a *locus* mark — `point`, `bar`,
/// `area` — they used to render nonsense (two points or bars per group, or a
/// region wanting to be a ribbon): a silent Law-1 gap the Mark × Transform grid
/// surfaced, and `mark_takes_transform` records as `None`. Refused here with
/// direction toward the mark whose geometry the pair actually wants. The other
/// `None` marks are refused by a check that already owns them, so this handles
/// only these three: `box` by `check_box`, `text` by the `label` requirement,
/// `bounds` on any mark by `check_bounds`; `interval`/`ribbon`/`line`/`step` take
/// the pair legally.
pub(super) fn check_pair_transform_marks(out: &mut Vec<Diagnostic>, layer: &Layer) {
    if !matches!(layer.mark, Mark::Point | Mark::Bar | Mark::Area) {
        return;
    }
    for t in &layer.transforms {
        // The **computed** pair transforms: the class, less the one that
        // reshapes. `bounds` on these marks is `check_bounds`'s, so only a pair
        // this layer computed reaches a locus mark unrefused, which is the gap
        // this closes. Written as the class rather than as its members so a
        // fourth computed pair joins without an edit here — `deviation` had to
        // be added by hand, and that is the shape this file keeps paying for.
        if !is_pair_transform(t) || *t == Transform::Bounds {
            continue;
        }
        let fix = match layer.mark {
            Mark::Area =>
                "To fill the space between a low and a high boundary, that is `ribbon`; \
                 an `area` fills to a baseline at 0 and draws one value per x",
            _ =>
                "The span marks draw a low/high pair — `interval` whiskers it, `ribbon` \
                 fills it. For a single summary value per group, a statistic like `mean` \
                 is what a point or bar draws",
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{}` produces a low value and a high one per group, but `{}` draws a \
                 single value at each x, not a span. {fix}.",
                transform_name(t),
                mark_name(&layer.mark),
            ),
        });
    }
}

/// The transforms that refuse a mark in their own check, with the marks that draw
/// them named: `bounds` (`check_bounds`), `partition`, `flow` and `layout`. A
/// general refusal beside theirs only repeats the mistake with a worse direction.
pub(super) fn refuses_marks_itself(t: &Transform) -> bool {
    matches!(t, Transform::Bounds | Transform::Partition | Transform::Flow | Transform::Layout
        | Transform::Cluster | Transform::Cumulative | Transform::Floor | Transform::Contour)
}

pub(super) fn check_marks_that_take_no_transform(
    out: &mut Vec<Diagnostic>,
    layer: &Layer,
    trial: Option<(&PlotSpec, &HashMap<String, DataFrame>, usize)>,
) {
    if !matches!(
        layer.mark,
        Mark::Path | Mark::Rule | Mark::Text | Mark::Zone | Mark::Surface
    ) {
        return;
    }
    let refused: Vec<&Transform> = layer.transforms.iter()
        .filter(|t| !is_collision_modifier(t))
        // What a mark *does* take is asked of the shared table, never typed out
        // here. This filter used to name `zone`'s one transform by hand, and a
        // hand-maintained list beside a generated one always loses: the moment
        // `zone` learned to `bin`, the list still said `bounds` and the refusal
        // fired on a plot the grid advertised as legal. Same failure as the polar
        // fallback's, which is why that one is generated now too.
        .filter(|t| mark_takes_transform(&layer.mark, t) == TransformLegality::None)
        // `proportion` beside a `partition` divides the partition's measure axis by
        // its total and replaces no rows, so the label a node carries is still
        // there to draw. Refused here, `text * partition(…) * proportion` could not
        // name the nodes its own `zone` layer drew as shares.
        .filter(|t| !(**t == Transform::Proportion
            && layer.transforms.contains(&Transform::Partition)))
        .collect();
    // **The four transforms that refuse a mark in their own check are left to it**
    // (`check_bounds`, `check_partition`, `check_flow`, `check_layout`), each of
    // which names the marks that draw it. Refused here as well, every one of these
    // marks printed two refusals for one mistake, and some arms gave the wrong
    // reason: a path was told "Use `line * flow`", which a line refuses too, and a
    // text that `bounds` "replaces those rows with one summary per key". What is
    // left here is the statistics, and for a path, `line` is their mark.
    let refused: Vec<&Transform> =
        refused.into_iter().filter(|t| !refuses_marks_itself(t)).collect();
    // **Beside `contour`, a second measurement is the chain's mistake, not the
    // mark's** (ruled 2026-12-13). `path * contour * bin` was told "Use `line * bin`",
    // which the same channels refuse; `check_chain_jobs` says what `zone` and
    // `surface` are told, to keep `path * contour` and drop the other, and it speaks
    // only when nothing here has.
    // Every statistic is left out beside `contour`, not only those `job_conflict`
    // pairs with it (ruled 2026-12-13, from the 0.6.6 test round): `path * contour *
    // proportion` was told "Use `line * proportion`", which drops the contour the
    // reader asked for, while `check_proportion` says to draw the contour alone.
    let refused: Vec<&Transform> = if layer.transforms.contains(&Transform::Contour) {
        Vec::new()
    } else {
        refused
    };
    let names: Vec<&str> = refused.iter().map(|t| transform_name(t)).collect();
    if names.is_empty() {
        return;
    }
    let listed = names.join("`, `");
    let message = match layer.mark {
        Mark::Path => format!(
            "gog: `path` strokes the rows in the order the table gives them, and `{listed}` \
             replaces those rows with one summary per key — after which the order is \
             the keys' and the path is a `line`. {}",
            path_statistic_offer(layer, &refused, &listed, trial),
        ),
        // A rule takes the statistics that give one value per group (ruled
        // 2026-12-21), so the refusal names them, and offers the same statistic on a
        // `line` only once a trial has drawn it.
        Mark::Rule => format!(
            "gog: a `rule` marks one value: each row's, or each group's from a statistic that \
             gives one, `mean`, `median`, `sum`, `max`, `min`, `quantile` or `count`. `{listed}` \
             gives no single value to mark. {}",
            rule_statistic_offer(layer, &refused, trial),
        ),
        // **A zone and a surface say why, per transform, and name what they take
        // from the table the grid is generated from.** Both arms were one fixed
        // sentence whatever was refused: the zone's called `bounds` refused though
        // `zone * bounds` draws, its list of what a zone takes had drifted four
        // transforms short, and `layout` was never named; the surface's explained
        // five of the thirteen it refuses. `cell_refusal_reason` gives one clause
        // per family written, and `cell_mark_takes` reads `mark_takes_transform`.
        // The band is offered as a whole sentence (ruled 2026-12-18): `ribbon *
        // range` alone kept the reader's numeric `color`, which a ribbon refuses.
        Mark::Zone => {
            let (tiles, reduces) = cell_mark_takes(&layer.mark);
            format!(
                "gog: a `zone` fills each cell with one value, read as its color. {}. \
                 A zone takes {tiles}, and {reduces} reduce the column `color` names in \
                 every cell: `zone * mean + x(<a>) + y(<b>) + color(<column>)`. To shade a \
                 band the data computed, `ribbon * range + x(<a>) + y(<measure>)` spans a \
                 statistic.",
                cell_refusal_reasons(&refused),
            )
        }
        // Over two categories a surface has no floor to tile, so its catalogue
        // leads nowhere for this table, and the bar is written in the reader's
        // own positions (ruled 2026-12-18): `surface * smooth + x(class) +
        // y(sex)` was offered `surface * density`, which two categories refuse.
        // A tally the reader wrote is kept, and anything else becomes a mean of
        // the column on `z`.
        Mark::Surface if categories_on_the_floor(layer, trial).is_some() => {
            let (x, y, z) = categories_on_the_floor(layer, trial).expect("matched just above");
            let tally = refused.iter().find(|t| matches!(t, Transform::Count | Transform::Proportion));
            let bar = match (tally, z) {
                (Some(t), _) => format!(
                    "`bar * {} + x({x}) + y({y}) + space()` draws one bar in each cell, as tall \
                     as its {}", transform_name(t),
                    if **t == Transform::Count { "count" } else { "share of the rows" }),
                (None, Some(z)) => format!(
                    "`bar * mean + x({x}) + y({y}) + z({z}) + space()` draws one bar in each \
                     cell, as tall as the mean of `{z}`"),
                (None, None) => format!(
                    "`bar * mean + x({x}) + y({y}) + z(<column>) + space()` draws one bar in \
                     each cell, as tall as the mean of the column on `z`"),
            };
            format!(
                "gog: a `surface` is a sheet over a floor whose cells tile without gaps. \
                 {}. Over categories, `bar` is the mark: {bar}.",
                cell_refusal_reasons(&refused),
            )
        }
        Mark::Surface => {
            let (tiles, reduces) = cell_mark_takes(&layer.mark);
            format!(
                "gog: a `surface` is a sheet over a floor whose cells tile without gaps. \
                 {}. {tiles} tile a floor, and {reduces} reduce a column inside the cells \
                 `bin` cuts: `surface * bin * mean + x(<a>) + y(<b>) + z(<column>)`, while \
                 `surface * density + x(<a>) + y(<b>) + space()` estimates the field. Over \
                 categories, `bar` is the mark: each bar is drawn in its own cell and claims \
                 nothing in between.",
                cell_refusal_reasons(&refused),
            )
        }
        // **A text prints a summary now** (spec §8, the rows rule), so "one summary
        // per key, which has no label to draw" stopped being the reason: it is
        // exactly what `text * mean + label(life)` prints. What is left here is a
        // fitted curve, whose points are its own, and a pair, which is two numbers
        // where a label prints one; each is said as itself.
        _ if refused.iter().any(|t| crate::transform::is_fitted(t)) => format!(
            "gog: `text` prints one label at each place, and `{listed}` fits a {shape} at \
             points of its own, which hold no value of your table to print. To print a \
             summary of each group instead, write `text * mean + label(<column>)`, with \
             the column the summary reads.",
            shape = refused.iter().find(|t| crate::transform::is_fitted(t))
                .map_or("curve", |t| crate::transform::fit_shape(t)),
        ),
        _ => {
            let range = refused.iter().any(|t| **t == Transform::Range);
            let instead = if range {
                "To print the high, write `text * max`, and for the low, `text * min`, each \
                 with the column it reads."
            } else {
                "To print one of them, compute it where your data lives and give `text` \
                 that table."
            };
            format!(
                "gog: `text` prints one label at each place, and `{listed}` gives each group a \
                 low and a high value, two numbers where a label prints one. {instead}"
            )
        }
    };
    out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
}

/// What a `path` given a statistic is offered: a sentence that draws where the
/// reader's stood, found by a trial `check()` of each form in turn (ruled
/// 2026-12-14). It keeps the reader's whole chain, `* floor` included: the
/// offer was `line * <first statistic>`, which in a cube dropped the `* floor`
/// and was refused, and on a flat plot left a bound `y()` unread and was
/// refused for that. So the forms are:
/// - `line` with the chain as written, where a line draws;
/// - with a bound `y()`, `mean` read from it in each bin or slot (`line * bin
///   * mean`, `line * mean` for a count), as the line's own refusal offers;
/// - where no line draws (a cube has no left to right), the path without the
///   statistic, which joins the rows in the order they come.
///
/// With no plot to try them in (`trial` is `None`), the first is said.
/// The surface's two positions, when both hold categories in the layer's own
/// table, with the column on `z` if one is named.
fn categories_on_the_floor(
    layer: &Layer,
    trial: Option<(&PlotSpec, &HashMap<String, DataFrame>, usize)>,
) -> Option<(String, String, Option<String>)> {
    let (spec, data, _) = trial?;
    let df = layer.data.as_ref().or(spec.data.as_ref()).and_then(|name| data.get(name))?;
    let field = |ch: &Channel| spec.position_for(layer, ch).map(|d| d.field.clone());
    let (x, y) = (field(&Channel::X)?, field(&Channel::Y)?);
    if df.str_col(&x).is_none() || df.str_col(&y).is_none() {
        return None;
    }
    Some((x, y, field(&Channel::Z)))
}

/// The offer after a rule refuses a statistic: the same chain on a `line`, when a
/// trial draws it, else the table of values a rule's position always is.
fn rule_statistic_offer(
    layer: &Layer,
    refused: &[&Transform],
    trial: Option<(&PlotSpec, &HashMap<String, DataFrame>, usize)>,
) -> String {
    let table = "Compute the values where your data lives and give the rule a table of them, \
                 one row per line.".to_string();
    let Some((spec, data, li)) = trial else { return table };
    let mut line = layer.clone();
    line.mark = Mark::Line;
    line.style.reach = None;
    let mut t = spec.clone();
    t.layers[li] = line.clone();
    if !refused.is_empty() && trial_draws(&t, data) {
        return format!("`{}` draws it.", dodge_chain(&line, None));
    }
    table
}

fn path_statistic_offer(
    layer: &Layer,
    refused: &[&Transform],
    listed: &str,
    trial: Option<(&PlotSpec, &HashMap<String, DataFrame>, usize)>,
) -> String {
    let mut line = layer.clone();
    line.mark = Mark::Line;
    let plain = format!("Use `{}`, which sorts by `x` and is the mark a statistic is drawn on.",
        dodge_chain(&line, None));
    let Some((spec, data, li)) = trial else { return plain };
    // A `quantile` with no probability is refused on its own, in a message that asks
    // for one (ruled 2026-12-20, from the 0.6.7 test round). Left in the trial, that
    // refusal sank every offer here, so `path * quantile + x(east)` was told "Use
    // `line * quantile`" without the `y()` it also needs. The trial is given the
    // middle probability, and the offer is judged on the rest of the sentence.
    let with = |l: &Layer| {
        let mut t = spec.clone();
        let mut l = l.clone();
        if l.transforms.contains(&Transform::Quantile) {
            let q = l.quantile.get_or_insert_with(Default::default);
            if q.p.is_none() {
                q.p = Some(0.5);
            }
        }
        t.layers[li] = l;
        t
    };
    let draws = |l: &Layer| trial_draws_but_for_the_fit(&with(l), data);
    // **A split that leaves each series one position** (ruled 2026-12-21, from the
    // 0.6.7 test round): `path * mean + x(continent) + color(continent)` was sent to
    // a `line` that joins nothing. The layer is asked by itself, so a `point` beside
    // it, which would keep the plot from being empty, does not hide it.
    if let Some(way) = instead_of_lone_series(&with(&line), data, li, "") {
        return way;
    }
    if draws(&line) {
        return plain;
    }
    // A statistic that reads `y` in a sentence that names none (ruled 2026-12-18):
    // `path * mean + x(continent)` was told "Use `line * mean`", which is refused for
    // the same missing `y()`. So the offer names the axis, once a numeric column of
    // the layer's own table on `y` is tried and draws, as a reader would fill it.
    if spec.position_for(layer, &Channel::Y).is_none() {
        if let Some(column) = a_number_for(spec, data, layer) {
            let mut with_y = line.clone();
            with_y.encodings.insert(Channel::Y, ChannelDef::field(column));
            if let Some(way) = instead_of_lone_series(&with(&with_y), data, li, " + y(<column>)") {
                return format!("{way} `{listed}` reads the column on `y`, and this plot names none.");
            }
            if draws(&with_y) {
                return format!("Use `{} + y(<column>)`, which sorts by `x` and is the mark a \
                                statistic is drawn on. `{listed}` reads the column on `y`, and \
                                this plot names none.", dodge_chain(&line, None));
            }
        }
    }
    // A count drawn on `y` leaves the reader's `y()` unread: `mean` reads it.
    if let Some(y) = spec.position_for(layer, &Channel::Y).map(|d| d.field.clone()) {
        if !crate::transform::has_reduction(&line.transforms) {
            let mut mean = line.clone();
            let place = if let Some(i) = mean.transforms.iter().position(|t| *t == Transform::Bin) {
                mean.transforms.insert(i + 1, Transform::Mean);
                Some("in each bin")
            } else if let Some(i) = mean.transforms.iter().position(|t| *t == Transform::Count) {
                mean.transforms[i] = Transform::Mean;
                Some("in each slot")
            } else {
                None
            };
            if let Some(place) = place.filter(|_| draws(&mean)) {
                return format!("Use `{}`, which sorts by `x` and averages `{y}` {place}: a `line` \
                                is the mark a statistic is drawn on.", dodge_chain(&mean, None));
            }
        }
    }
    let mut kept = layer.clone();
    kept.transforms.retain(|t| !refused.contains(&t));
    if draws(&kept) {
        let here = if space_of(spec) == SpaceKind::Space { "in a cube" } else { "here" };
        return format!("No `line` is drawn {here}, so leave out `{listed}`: `{}` joins the rows \
                        in the order they come.", dodge_chain(&kept, None));
    }
    plain
}

/// The statistics that still need a position axis even when the bar does not.
/// `count` and the aggregations answer "one value for these rows", which is
/// meaningful with nothing to group by; `bin`, `density` and `smooth` describe how
/// values are *distributed along* an axis, so with no axis there is nothing for
/// them to say. Refused with direction rather than quietly returning the input.
pub(super) fn check_keyless_statistic(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer,
) {
    if !is_one_pile(spec, layer, df) {
        return;
    }
    for t in &layer.transforms {
        let needs_axis = matches!(t, Transform::Bin | Transform::Density)
            || crate::transform::is_fitted(t);
        if !needs_axis {
            continue;
        }
        let n = transform_name(t);
        let m = mark_name(&layer.mark);
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{n}` describes how values are spread along an axis, and this `{m}` has \
                 no `x()` to spread them along. Add `x(<column>)` to draw the distribution, \
                 or use `count`/`sum` for one value per group."
            ),
        });
    }
    // A pair transform has the same problem one level up: it produces a low and a
    // high *per position*, and there is no position here.
    if layer.transforms.iter().any(is_pair_transform) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a pair transform gives a low and a high at each position, and this \
                      `bar` has no `x()` to place them at. Add `x(<column>)`, or drop the pair transform."
                .to_string(),
        });
    }
}
