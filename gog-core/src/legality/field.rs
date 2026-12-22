//! A two-dimensional field: the mesh a layer cuts both positions into, and the
//! measure its cells hold.

use super::*;

/// Does this layer read a **field** — a continuous plane, cut or estimated?
///
/// [`measures_cells`]'s narrower half, and the distinction the tile plot forced: a
/// field is a quantity that exists *between* the data points, so it needs two axes
/// with somewhere to spread. A tally into categorical slots is not one, and the
/// checks that guard a field's own vocabulary (`bandwidth`, `levels`, "both axes must
/// be continuous") must not fire on it.
///
/// **The mixed mesh sits inside this and is the reason to read the name carefully.**
/// `zone * bin` over one continuous axis and one categorical is a field in *one*
/// dimension per slot, and it answers `true` — correctly, because what both callers
/// actually want to know is whether a transform published an extent description for
/// the axes it cut. The one check that reads this as "two continuous axes" is
/// `check_density_params`, which is only reachable with a `density` in the layer, and
/// a mixed `density` is refused fatally upstream.
/// **The dimensionality half, so it takes the space** ([`cuts_both_positions`]): a
/// 3-D `bar`'s floor is cut into cells by the same `bin` that cuts a `zone`'s plane,
/// and publishes the same extent description, so the mark writer reads the same four
/// edge columns. That is the whole of what this predicate is for, and it is why the
/// 3-D histogram needed no second code path to find its footprint.
pub fn reads_a_field(mark: &Mark, transforms: &[Transform], space: SpaceKind) -> bool {
    cuts_both_positions(mark, space)
        && transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Density | Transform::Contour))
}

/// Did a transform hand this layer the **four edges of its cells**, rather than
/// leaving the mark to find them on the axes or in named columns?
///
/// [`reads_a_field`] answers a narrower question — *was a plane cut and measured*
/// — and a partition cut a **tree**, so it publishes the same four columns for a
/// different reason and has no field anywhere. Both callers need the wider
/// question: `zone` to know its sides were made for it, and `svg`'s axis fit to
/// know the extents live in columns rather than in the bound ones.
///
/// One function because the file that reads it says why: a hand-written list
/// beside a generated one always loses, and this one already lost once when
/// `zone` learned to `bin`.
pub fn publishes_cells(mark: &Mark, transforms: &[Transform], space: SpaceKind) -> bool {
    reads_a_field(mark, transforms, space)
        || transforms.contains(&Transform::Partition)
        || transforms.contains(&Transform::Flow)
}

/// Which geometry a two-dimensional reading draws the field as.
///
/// The `step` ruling, in the one place that decides it: **the mark chooses the
/// geometry, the transform stays constant.** A field is a field; what differs is
/// whether it is shown as the mesh it was sampled on or as the shape of its own
/// level sets. Asked here rather than in `transform.rs`, which stays free of marks,
/// and in one function so the router, the two mark writers, the legend and the
/// legality checks cannot disagree about what a layer is drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldGeometry {
    /// One filled rectangle per cell of the mesh — the heatmap, counted or estimated.
    Cells,
    /// The traced level sets: `path` strokes their boundaries (the contour), `zone`
    /// fills them (the filled contour).
    Rings,
}

/// The geometry this layer draws, or `None` if it is not a two-dimensional reading.
///
/// **`levels` is what discretizes a field**, and it means the same thing to both
/// marks: *cut it into this many levels*. A `path` has only one thing it can do with
/// them — trace the boundaries — so it is always `Rings`. A `zone` can do either, and
/// the parameter is the request: without it the field stays continuous and is painted
/// cell by cell; with it the field becomes bands, and a band is bounded by exactly
/// the curve `path` would have drawn. That is why one number serves both marks
/// instead of one of them needing a second name.
pub fn field_geometry(layer: &Layer) -> Option<FieldGeometry> {
    if banded_surface(layer) || traces_a_measure(layer) {
        return Some(FieldGeometry::Rings);
    }
    if !measures_cells(&layer.mark, &layer.transforms) {
        return None;
    }
    let banded = layer.density.as_ref().is_some_and(|d| d.levels.is_some());
    Some(match layer.mark {
        Mark::Path => FieldGeometry::Rings,
        _ if banded && layer.transforms.contains(&Transform::Density) => FieldGeometry::Rings,
        _ => FieldGeometry::Cells,
    })
}

/// Is this a **raised level set**: `surface * density(levels = )` in the cube?
///
/// The field is cut into the bands `zone` fills, and each band is lifted to the
/// level it was cut at (ruled 2026-12-06). The sheet is then a stepped mountain
/// whose every edge is a contour: a terrace per band, and a wall along each
/// contour from the band below to the band above. The measurement still goes into
/// the height, as on every surface, so it is the `level` column the cube's third
/// axis reads, where the unbanded sheet reads `density`.
pub fn banded_surface(layer: &Layer) -> bool {
    layer.mark == Mark::Surface
        && ((layer.transforms.contains(&Transform::Density)
            && layer.density.as_ref().is_some_and(|d| d.levels.is_some()))
            || layer.transforms.contains(&Transform::Contour))
}

/// Does this layer cut a **measured** field into levels (`contour`), on a mark that
/// strokes or fills them? Always rings: a contour is levels by definition, so unlike
/// a density there is no unbanded reading of it for a `zone` to paint as cells.
pub fn traces_a_measure(layer: &Layer) -> bool {
    matches!(layer.mark, Mark::Path | Mark::Zone) && layer.transforms.contains(&Transform::Contour)
}

/// The column a `contour` reads its field from: the plot's `z` in a cube, the
/// layer's `color` in a plane (spec §5, ruled 2026-12-10). The channel a reader
/// already writes for a measure in each space, so `zone * bin * mean +
/// color(elevation)` and `path * contour + color(elevation)` name it the same way.
///
/// In a cube the plot's `z` is read directly rather than through
/// [`PlotSpec::position_for`], because a layer on the floor reads no `z` for its
/// *height* and still needs it as the *value* it traces: `path * contour * floor`
/// draws the sheet's contour lines on the floor.
pub fn contour_measure<'a>(spec: &'a PlotSpec, layer: &'a Layer) -> Option<&'a str> {
    // Moved here off `color` by the renderer when the lines are one color.
    if let Some(m) = layer.contour.as_ref().and_then(|c| c.measure.as_deref()) {
        return Some(m);
    }
    if space_of(spec) == SpaceKind::Space {
        layer.encodings.get(&Channel::Z).or_else(|| spec.axis_def(&Channel::Z))
            .map(|d| d.field.as_str())
    } else {
        binding_of(spec, layer, &Channel::Color).map(|d| d.field.as_str())
    }
}

/// Does `style(color = )` paint this layer's levels one color? Lines and plateaus
/// show each level by where they run or how high they stand, so color is free to
/// be a single ink: `path * contour` and `path * density` draw every line in it,
/// `surface * contour` and `surface * density(levels = )` every plateau, and no
/// level legend is drawn (ruled 2026-12-10). A `zone`'s bands show their levels
/// by color alone, so one color would paint them as one rectangle and hide the
/// value: there a set color stays refused.
pub fn one_ink(layer: &Layer) -> bool {
    layer.style.color.is_some()
        && matches!(layer.mark, Mark::Path | Mark::Surface)
        && field_geometry(layer) == Some(FieldGeometry::Rings)
}

/// Is `color` this layer's **value** rather than its paint: a flat contour whose
/// lines are one color? Its `color()` names what to trace, and paints nothing.
pub fn color_is_only_the_value(spec: &PlotSpec, layer: &Layer) -> bool {
    one_ink(layer) && layer.transforms.contains(&Transform::Contour) && space_of(spec) != SpaceKind::Space
}

/// The column this layer's color shows by itself: [`field_measure`], unless a set
/// color paints the layer one ink ([`one_ink`]). Asked by everything that decides
/// how a layer is colored and keyed; [`field_measure`] still answers what the
/// reading measured, for the axes and the columns a sentence may name.
pub fn color_measure(layer: &Layer) -> Option<&'static str> {
    if one_ink(layer) { None } else { field_measure(layer) }
}

/// The column a ring layer's levels are values of: what `contour` traced, or what
/// the reading measured in each cell before it was cut (a `density`, a count).
/// `None` for a layer that draws no rings.
pub fn levels_measure<'a>(spec: &'a PlotSpec, layer: &'a Layer) -> Option<&'a str> {
    if field_geometry(layer) != Some(FieldGeometry::Rings) {
        return None;
    }
    if layer.transforms.contains(&Transform::Contour) {
        return contour_measure(spec, layer);
    }
    crate::transform::cell_measure(&layer.transforms)
}

/// **Which column a layer's `channel` is read by on the plot's one legend**, and
/// which column of its rows holds the values: `(legend column, value column)`.
///
/// A bound channel answers its own column twice. An unbound `color` answers what its
/// reading colors by ([`color_measure`]), and a ring's level is a value of the
/// column it was cut from ([`levels_measure`]), so the legend column is that one
/// while the values stay in `level`. `path * contour * floor` under a sheet colored
/// by `elevation` is read by the sheet's `elevation` legend, and its lines take the
/// colors that legend gives their heights (ruled 2026-12-10).
pub fn legend_reading<'a>(
    spec: &'a PlotSpec, layer: &'a Layer, channel: &Channel,
) -> Option<(&'a str, &'a str)> {
    if let Some(def) = layer.encodings.get(channel) {
        return Some((def.field.as_str(), def.field.as_str()));
    }
    if *channel != Channel::Color {
        return None;
    }
    match color_measure(layer)? {
        crate::transform::FIELD_LEVEL => Some((
            levels_measure(spec, layer).unwrap_or(crate::transform::FIELD_LEVEL),
            crate::transform::FIELD_LEVEL,
        )),
        m => Some((m, m)),
    }
}

/// The renderer's copy of a sentence whose flat contour is one color: its `color`
/// binding names the value to trace, not a paint, so it moves onto the contour
/// itself ([`contour_measure`] reads it there). Every stage after it then sees what
/// is drawn, a layer with a set color and no color mapping, so no stage needs its
/// own exception (ruled 2026-12-10).
pub fn move_contour_values(spec: &mut PlotSpec) {
    if space_of(spec) == SpaceKind::Space {
        return;
    }
    for layer in spec.layers.iter_mut() {
        if one_ink(layer) && layer.transforms.contains(&Transform::Contour) {
            if let Some(def) = layer.encodings.remove(&Channel::Color) {
                layer.contour.get_or_insert_with(Default::default).measure = Some(def.field);
            }
        }
    }
}

/// Which column this reading measured itself by — the one `color` titles itself from
/// and the one a user may name out loud.
///
/// Follows the geometry rather than the mark: rings are measured by the `level` they
/// were cut at whoever draws them, cells by what was tallied or estimated in each.
pub fn field_measure(layer: &Layer) -> Option<&'static str> {
    match field_geometry(layer)? {
        FieldGeometry::Rings => Some(crate::transform::FIELD_LEVEL),
        FieldGeometry::Cells => crate::transform::cell_measure(&layer.transforms),
    }
}

/// The **two-dimensional readings** — `zone * bin`, `zone * density`, `zone * count`,
/// `path * density` — and the two things every one of them needs that a *bounded*
/// zone or a plain path does not.
///
/// One function for all of them because the requirement is not a property of the mark
/// or of the transform but of the *reading*: measuring per cell is what makes both
/// positions compulsory and what spends the measurement on a synthesized column.
/// Written per mark it would be four copies, and the copy that drifted would be
/// the one nobody had a plot for.
///
/// **Both positions.** A bounded zone may name neither axis and still draw: it
/// spans the panel where it is not given a pair, which is the mark's whole point.
/// A cell reading is the opposite case — it has nothing to measure into until both
/// axes name a column. So `x` and `y` stop being optional here, and their absence is
/// refused rather than drawn as an empty panel (the silent-drop §12 forbids, and the
/// failure `area` once had).
///
/// **A color it did not compute.** The measure *is* the count, or the density, or
/// the share, or the level: the transform replaces every row with rows of its own, so
/// any other column the user might have colored by no longer exists downstream.
/// Binding one is not a preference the engine can honor and quietly ignore — it is a
/// request for a column that is gone, so it is refused, and the refusal names the
/// bindings that do mean something.
pub(super) fn check_field(out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer) {
    if !measures_cells(&layer.mark, &layer.transforms) {
        return;
    }
    // A measured field reads `color` as its input in a plane, which this check
    // would refuse as a binding the estimate replaced; `check_contour` asks
    // contour's own questions.
    if layer.transforms.contains(&Transform::Contour) {
        return;
    }
    // A transform the mark does not take is refused on its own, toward the mark
    // that takes it. Read here as a field, `path * count` was also told it traces
    // the density's contours and to write `path * count + x(<column>) +
    // y(<column>)`, a sentence refused in turn.
    if layer.transforms.iter().any(|t| !is_collision_modifier(t)
        && mark_takes_transform(&layer.mark, t) == TransformLegality::None)
    {
        return;
    }
    // A *reduction* composed alongside is the doubly-measured cell, and
    // `check_pair_summary` says so in both transforms' names. Deferred rather than
    // said twice: this message would tell the reader their `color` binding has
    // nothing to read, when in fact it is the binding their `mean` needs and the
    // `count` beside it is the part to drop. One mistake, one refusal — the same
    // deference `check_zone_extent` already makes to the same check.
    if crate::transform::has_reduction(&layer.transforms) {
        return;
    }
    let m = mark_name(&layer.mark);
    // The transform to name back, in the order the reading is decided: a cut beats a
    // tally when both are somehow present, because the cut is what made the cells.
    let t = match &layer.transforms {
        ts if ts.contains(&Transform::Bin) => "bin",
        ts if ts.contains(&Transform::Density) => "density",
        ts if ts.contains(&Transform::Count) => "count",
        _ => "proportion",
    };
    // What this reading draws, and what its measurement is called — both read off
    // `field_geometry`, the one function that decides it, so a message here cannot
    // describe a plot the renderer does not draw.
    let rings = field_geometry(layer) == Some(FieldGeometry::Rings);
    let measure = field_measure(layer).unwrap_or("");
    let shape = match (rings, layer.mark == Mark::Path, t) {
        (true, true, _) => "traces the density's contours",
        (true, false, _) => "fills the density's contour bands",
        // The tally's cells are not cut, they are the categories — so it needs both
        // axes for the reason a cut does, arrived at from the other side.
        (_, _, "count" | "proportion") => "fills the cell where each pair of categories crosses",
        _ => "cuts both axes into cells",
    };

    // Resolved per layer: a zone naming its own columns for the shared axes has
    // both, even with nothing bound at the plot level (spec §8).
    let missing: Vec<&str> = [("x", Channel::X), ("y", Channel::Y)]
        .into_iter()
        .filter(|(_, ch)| spec.position_for(layer, ch).is_none())
        .map(|(n, _)| n)
        .collect();
    if !missing.is_empty() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{m} * {t}` {shape}, so it needs both axes — this plot has \
                 no `{}()`. Write `{m} * {t} + x(<column>) + y(<column>)`.",
                missing.join("()` and no `"),
            ),
        });
    }

    if let Some(def) = layer.encodings.get(&Channel::Color) {
        // **A category on rings splits the estimate** (ruled 2026-12-11), as it
        // splits a line, a one-variable density and a flow (Law 2): `path`, `zone`
        // and `surface` over a density's levels run it once per category, and a
        // `color(species)` written before the marks reaches them as it reaches every
        // mark that can map it (§8). Cells keep refusing it: a cell is one
        // measurement of one place, and a category would put several in it.
        let category = df.and_then(|d| actual_type(d, &def.field)) == Some(VarType::Discrete);
        if def.field != measure && !(rings && category) {
            let did = match (rings, t) {
                (true, _) => "already measures each band by the density it was cut at",
                (_, "bin" | "count") => "already measures each cell by how many rows fell in it",
                (_, "proportion") => "already measures each cell by its share of the rows",
                _ => "already measures each cell by the density it estimated there",
            };
            // On rings only a number reaches here, since a category splits them
            // (above); a number is not a category to split by or facet on, so a ring
            // layer is offered nothing more than the message's own two ways.
            // **A number is not a category to facet on.** Offered for every zone
            // until 2026-10-02, the facet sent `zone * bin + color(life)` to
            // `| life`, refused in turn. A number on `color` is a column the reader
            // wanted each cell colored by, which is a summary of the cell's rows:
            // composed with the cut for `bin` and `density`, the summary heatmap,
            // and in place of the tally for `count` and `proportion`, since two
            // measurements of one cell contradict each other.
            let numeric = df.and_then(|d| actual_type(d, &def.field)) == Some(VarType::Continuous);
            let instead = if rings {
                String::new()
            } else if numeric {
                let summary = match t {
                    "count" | "proportion" => format!("{m} * mean"),
                    _ => format!("{m} * bin * mean"),
                };
                format!(" To color each cell by the mean of `{f}`, write `{summary} + \
                         color({f})`; `sum`, `median`, `max` and `min` summarize it the other \
                         ways.", f = def.field)
            } else {
                format!(" A cell holds one measurement of one place, so a category cannot \
                         split it. To compare across `{0}`, write `| facet({0})`.", def.field)
            };
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{m} * {t}` {did}, and color is where that measurement goes — so \
                     `color({})` has nothing to read: the transform replaced those rows with \
                     its own. Drop `color({})` and the measurement colors the {}, or say \
                     `color({measure})` to name it out loud.{instead}",
                    def.field,
                    def.field,
                    if rings { "bands" } else { "cells" },
                ),
            });
        }
    }
}

/// A layer's chain as written, `contour`'s count included:
/// `path * contour(levels = 8) * floor`.
fn contour_chain(layer: &Layer) -> String {
    std::iter::once(mark_name(&layer.mark).to_string())
        .chain(layer.transforms.iter().map(|t| match (t, layer.contour.as_ref()) {
            (Transform::Contour, Some(c)) if c.at.is_some() => "contour(at = ...)".to_string(),
            (Transform::Contour, Some(c)) if c.levels.is_some() =>
                format!("contour(levels = {})", c.levels.unwrap_or_default()),
            _ => transform_name(t).to_string(),
        }))
        .collect::<Vec<_>>()
        .join(" * ")
}

/// What a contour's grid check reads apart: each facet panel, frame and group, and
/// in the cube a category on `color`. One reading for the check and for an offer
/// that would send a reader to it.
fn grid_apart<'a>(spec: &'a PlotSpec, layer: &'a Layer, split_color: Option<&'a str>) -> Vec<&'a str> {
    let facet = spec.facet.as_ref();
    [
        facet.and_then(|f| f.col.as_deref()),
        facet.and_then(|f| f.row.as_deref()),
        layer.encodings.get(&Channel::Play).map(|c| c.field.as_str()),
        layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()),
        split_color,
    ].into_iter().flatten().collect()
}

/// The key of row `i` under `apart`, as the grid check splits the rows.
fn grid_key(df: &DataFrame, apart: &[&str], i: usize) -> String {
    apart.iter().map(|f| match (df.str_col(f), df.float_col(f)) {
        (Some(v), _) => v.get(i).cloned().unwrap_or_default(),
        (_, Some(v)) => v.get(i).map(|x| x.to_bits().to_string()).unwrap_or_default(),
        _ => String::new(),
    }).collect::<Vec<_>>().join("\u{1f}")
}

/// The grids the rows make over (`xf`, `yf`), one for each key of `apart`. `None`
/// when an axis is not a column of numbers in this table.
fn grids_of(df: &DataFrame, xf: &str, yf: &str, apart: &[&str]) -> Option<Vec<crate::data::Lattice>> {
    let (xc, yc) = (df.float_col(xf)?, df.float_col(yf)?);
    let n = xc.len().min(yc.len());
    let keys: Option<Vec<String>> = (!apart.is_empty())
        .then(|| (0..n).map(|i| grid_key(df, apart, i)).collect());
    Some(crate::data::split_rows(keys.as_deref(), n).iter()
        .filter_map(|rows| crate::data::Lattice::of_rows(xc, yc, rows))
        .collect())
}

/// Whether a contour over (`xf`, `yf`) would find its rows a scatter, with no
/// complete cell to trace through: the grid check's refusal, asked before it.
/// An offer of `color()` or `z()` to such a table was refused in turn (ruled
/// 2026-12-18), so the offers ask this first.
pub(super) fn contour_rows_are_a_scatter(
    spec: &PlotSpec, layer: &Layer, df: Option<&DataFrame>, xf: &str, yf: &str,
) -> bool {
    let Some(df) = df.filter(|d| !d.is_empty()) else { return false };
    grids_of(df, xf, yf, &grid_apart(spec, layer, None))
        .is_some_and(|g| !g.is_empty() && g.iter().all(|l| l.faces().is_empty()))
}

/// What to offer for scattered rows instead of a contour: an estimate of where
/// they are crowded, flat, on the cube's floor beside other layers, or as a
/// surface in the cube. `measure` is the column the reader named for the
/// contour to trace, which an estimate does not read. `axes` is written into the
/// offered sentence when the reader's names no `x()` or no `y()`.
///
/// **In the cube, the sentence offered is one that draws beside the other
/// layers** (ruled 2026-12-20, from the 0.6.7 test round). A surface beside a
/// `point` was offered `surface * density + space()` with no `z(altitude)`, which
/// takes the point's height away, and a path beside a `point * floor` was offered
/// `path * density * floor`, which leaves no layer above the floor. Each form is
/// tried in turn, where the check can try one: on the floor, which keeps the
/// height for the others; then as a sheet with no height of the measure's; then
/// flat. The first that draws is offered.
fn crowded_offer(
    spec: &PlotSpec, layer: &Layer, space: SpaceKind, measure: Option<&str>, axes: &str,
    trial: Option<(&HashMap<String, DataFrame>, usize)>,
) -> String {
    let flat_mark = if layer.mark == Mark::Zone { Mark::Zone } else { Mark::Path };
    let flat = if flat_mark == Mark::Zone { "zone * density(levels = 6)" } else { "path * density" };
    let without = |ch: &str| measure.map_or(String::new(), |m| format!(", with no `{ch}({m})`"));
    // A written `space()` asks for the cube before a `z` makes one.
    let cube = space == SpaceKind::Space || matches!(spec.coord, CoordSpace::Space(_));
    // A sheet is offered the estimated sheet, flat or not: a flat `surface` is also
    // told it needs the cube, and that message offers the same sentence.
    let sheet = || format!("`surface * density{axes} + space()` estimates a field from them{}",
                           without(if cube { "z" } else { "color" }));
    if !cube {
        return if layer.mark == Mark::Surface {
            sheet()
        } else {
            format!("`{flat}{axes}` estimates a field from them{}", without("color"))
        };
    }
    let floor = |m: &str| format!("`{m} * floor{axes}` estimates a field from them and lays it on \
                                   the cube's floor");
    let alone = spec.layers.len() == 1;
    let flat_text = format!("`{flat}{axes}` estimates a field from them in a flat plot{}", without("z"));
    // The forms in the order they are offered: (text, mark, on the floor, keeps the cube).
    let mut forms: Vec<(String, Mark, bool, bool)> = Vec::new();
    if !alone {
        let (m, text) = if layer.mark == Mark::Surface {
            (Mark::Zone, floor("zone * density(levels = 6)"))
        } else {
            (flat_mark.clone(), floor(flat))
        };
        forms.push((text, m, true, true));
    }
    if layer.mark == Mark::Surface || !alone {
        forms.push((sheet(), Mark::Surface, false, true));
    }
    forms.push((flat_text, flat_mark, false, false));
    let Some((data, li)) = trial.filter(|_| axes.is_empty()) else {
        return forms.swap_remove(0).0;
    };
    let draws = |m: &Mark, on_floor: bool, keeps_cube: bool| {
        let mut t = spec.clone();
        let Some(l) = t.layers.get_mut(li) else { return false };
        l.mark = m.clone();
        l.transforms = if on_floor { vec![Transform::Density, Transform::Floor] } else { vec![Transform::Density] };
        // A zone is offered `density(levels = 6)`, so that is what is tried (ruled
        // 2026-12-21, from the 0.6.7 test round): its cells, without the levels,
        // take no `color(<category>)` written for the whole plot, and its bands do.
        l.density = (*m == Mark::Zone)
            .then(|| crate::ir::DensitySpec { levels: Some(6), ..Default::default() });
        l.encodings.remove(&Channel::Color);
        if !on_floor {
            // The measure's height goes, from the layer and from the plot.
            l.encodings.remove(&Channel::Z);
            t.z = None;
            if !keeps_cube {
                t.coord = CoordSpace::Flat;
            } else if !matches!(t.coord, CoordSpace::Space(_)) {
                t.coord = CoordSpace::Space(Default::default());
            }
        }
        trial_draws(&t, data)
    };
    let first = forms[0].0.clone();
    forms.into_iter().find(|(_, m, f, c)| draws(m, *f, *c)).map_or(first, |(text, ..)| text)
}

/// Every way a `contour` can be written that draws nothing true (spec §5, ruled
/// 2026-12-10): a mark with no reading of a level set, a missing axis, no value to
/// trace or one that is not a number, a `color` in the cube that the lines cannot
/// carry, and rows that are not a grid. A transform beside it is
/// `check_chain_jobs`'s question, so this check steps aside for one.
pub(super) fn check_contour(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer,
    trial: Option<(&HashMap<String, DataFrame>, usize)>,
) {
    if !layer.transforms.contains(&Transform::Contour) {
        return;
    }
    let m = mark_name(&layer.mark);
    let illegal = |out: &mut Vec<Diagnostic>, message: String| {
        out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
    };
    // 1. The mark. Each direction is a mark that draws the same levels.
    //
    //    **Offered where it draws (ruled 2026-12-18).** Over a category, both were
    //    refused in turn as no grid of numbers; there the refusal names the two
    //    marks, not a sentence, and the refusal the reader meets next names the
    //    category.
    if mark_takes_transform(&layer.mark, &Transform::Contour) == TransformLegality::None {
        let as_mark = |to: Mark| {
            let draws = trial.is_none()
                || super::collision::chain_that_draws(spec, trial, |l| l.mark = to.clone()).is_some();
            draws.then(|| contour_chain(&Layer { mark: to.clone(), ..layer.clone() }))
        };
        let (lines, bands) = (as_mark(Mark::Path), as_mark(Mark::Zone));
        let instead = match (&layer.mark, lines, bands) {
            (Mark::Line | Mark::Step, Some(p), _) =>
                Some(format!("`{p}`, which strokes each line in the order it was traced")),
            (Mark::Area | Mark::Ribbon | Mark::Bar, _, Some(z)) =>
                Some(format!("`{z}`, which fills the bands between the lines")),
            (Mark::Line | Mark::Step | Mark::Area | Mark::Ribbon | Mark::Bar, _, _) => None,
            (_, Some(p), Some(z)) =>
                Some(format!("`{p}` to draw the lines, or `{z}` to fill the bands between them")),
            (_, Some(p), None) => Some(format!("`{p}` to draw the lines")),
            (_, None, Some(z)) => Some(format!("`{z}` to fill the bands")),
            (_, None, None) => None,
        };
        let use_it = instead.map_or(
            " A contour's lines are drawn by `path`, and its bands by `zone`.".to_string(),
            |i| format!(" Use {i}."));
        illegal(out, format!(
            "gog: a `{m}` has no reading of `contour`: a contour is a set of lines where a \
             measured value crosses round numbers.{use_it}"));
        return;
    }
    if layer.transforms.iter().any(|t| !matches!(t, Transform::Contour | Transform::Floor)) {
        return;
    }
    let c = contour_chain(layer);
    let space = space_of(spec);

    // 1b. The values named in `at` (ruled 2026-12-12): one way to say where the
    //     lines fall, at least one value, and each once.
    let at = layer.contour.as_ref().and_then(|s| s.at.as_deref());
    if let Some(at) = at {
        if layer.contour.as_ref().is_some_and(|s| s.levels.is_some()) {
            illegal(out, "gog: `contour()` takes `levels` or `at`, not both: `at` names the values \
                          to trace, so it already says how many lines there are. Keep one of the \
                          two.".to_string());
            return;
        }
        if at.is_empty() {
            illegal(out, "gog: `contour(at = ...)` names no value. Give one or more values of the \
                          measure to trace, or leave `at` out for about six lines at round \
                          numbers.".to_string());
            return;
        }
        let mut seen: Vec<f64> = Vec::new();
        for &v in at {
            if !v.is_finite() {
                illegal(out, "gog: `contour(at = ...)` names a value that is not a number. Give \
                              numbers in the units of the measure.".to_string());
                return;
            }
            if seen.contains(&v) {
                illegal(out, format!(
                    "gog: `contour(at = ...)` names {} twice. Each value is traced once, so \
                     name it once.", crate::render::number::fmt_label_num(v)));
                return;
            }
            seen.push(v);
        }
    }

    // What the lines are cut at, as a message names it.
    let levels = if at.is_some() { "the values named in `at`" } else { "round numbers" };

    // 2. Both axes: the grid is read over both positions.
    let missing: Vec<&str> = [("x", Channel::X), ("y", Channel::Y)]
        .into_iter()
        .filter(|(_, ch)| spec.position_for(layer, ch).is_none())
        .map(|(n, _)| n)
        .collect();
    // The sentence offered is the whole one: a layer that names no value yet is
    // offered the channel step 3 reads it from, or the offer is refused in turn
    // (ruled 2026-12-16; it named only the two axes, and `path * contour + x(<a>) +
    // y(<b>)` was then refused for its missing `color`).
    if !missing.is_empty() {
        let value = if contour_measure(spec, layer).is_some()
            || (space == SpaceKind::Globe && layer.mark == Mark::Surface)
        {
            ""
        } else if space == SpaceKind::Space || matches!(spec.coord, CoordSpace::Space(_))
            || layer.mark == Mark::Surface
        {
            // A surface outside a globe is drawn only in the cube, where the value
            // is the height.
            " + z(<value>)"
        } else {
            " + color(<value>)"
        };
        // **Rows that make no grid over any pair of columns are offered the estimate**
        // (ruled 2026-12-20, from the 0.6.7 test round). `path * contour + x(east)`
        // over a scatter was told to write both axes, and the contour that sentence
        // asks for is refused in turn because the rows are a scatter. The pairs tried
        // are the numeric columns, with the axis the reader named, leaving out the
        // value to trace.
        let measure = contour_measure(spec, layer);
        let named = [Channel::X, Channel::Y].iter()
            .find_map(|ch| spec.position_for(layer, ch)).map(|d| d.field.as_str());
        let scattered = df.filter(|d| !d.is_empty()).is_some_and(|df| {
            let nums: Vec<&str> = df.column_names()
                .filter(|f| df.float_col(f).is_some() && Some(*f) != measure)
                .collect();
            let pairs: Vec<(&str, &str)> = match named {
                Some(n) => nums.iter().filter(|f| **f != n).map(|f| (n, *f)).collect(),
                None => nums.iter().enumerate()
                    .flat_map(|(i, a)| nums[i + 1..].iter().map(move |b| (*a, *b))).collect(),
            };
            !pairs.is_empty() && named.map_or(true, |n| df.float_col(n).is_some())
                && pairs.iter().all(|(a, b)| contour_rows_are_a_scatter(spec, layer, Some(df), a, b))
        });
        if scattered {
            illegal(out, format!(
                "gog: `{c}` traces a value measured over a grid of both positions, so it needs \
                 both axes; this plot has no `{}()`. No two columns of this table make a grid, \
                 with one row at each crossing, so a contour has no cell to trace through. To \
                 trace where the rows are crowded, {}.",
                missing.join("()` and no `"),
                crowded_offer(spec, layer, space, measure, " + x(<a>) + y(<b>)", trial)));
            return;
        }
        illegal(out, format!(
            "gog: `{c}` traces a value measured over a grid of both positions, so it needs both \
             axes; this plot has no `{}()`. Write `{c} + x(<a>) + y(<b>){value}`.",
            missing.join("()` and no `")));
        return;
    }

    // 3. The grid's axes and rows, read before the value is asked for (ruled
    //    2026-12-18): a sentence told to add `color()` was then refused for a
    //    category on an axis, or for rows that make no grid. A surface on a globe
    //    that names no value is its own refusal's (below).
    let measure = contour_measure(spec, layer);
    let globe_sheet = space == SpaceKind::Globe && layer.mark == Mark::Surface;
    if let (Some(df), Some(xf), Some(yf), false) = (
        df.filter(|d| !d.is_empty()),
        spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()),
        spec.position_for(layer, &Channel::Y).map(|d| d.field.as_str()),
        measure.is_none() && globe_sheet,
    ) {
        for f in [xf, yf] {
            if df.str_col(f).is_some() {
                // The tile plot is offered only where it is one: both axes categories.
                let tiles = if df.str_col(xf).is_some() && df.str_col(yf).is_some() {
                    format!(" To show the value in each pair of categories, `zone * mean + \
                             x({xf}) + y({yf}) + color({})` colors each tile by it.",
                            measure.unwrap_or("<column>"))
                } else {
                    String::new()
                };
                illegal(out, format!(
                    "gog: `{c}` reads a grid of numbers, and `{f}` holds categories, so there is \
                     nothing between two of its values for a line to cross. Give `{f}` a numeric \
                     column.{tiles}"));
                return;
            }
        }
        if measure.is_none() && contour_rows_are_a_scatter(spec, layer, Some(df), xf, yf) {
            illegal(out, format!(
                "gog: `{c}` traces where a value the table measured at each (x, y) crosses \
                 {levels}, and the rows of this table are a scatter rather than a grid. A contour \
                 needs one row at each crossing, every `{xf}` value paired with every `{yf}` \
                 value. To trace where scattered rows are crowded, {}.",
                crowded_offer(spec, layer, space, None, "", trial)));
            return;
        }
    }

    // 4. The value to trace: `z` in a cube, `color` in a plane.
    let Some(measure) = measure else {
        // Named by what the sentence wrote: `space()` asks for a cube even before a
        // `z` makes one, and the cube's value is the height.
        let message = if space == SpaceKind::Space || matches!(spec.coord, CoordSpace::Space(_)) {
            format!("gog: `{c}` traces where a value the table measured at each (x, y) crosses \
                     {levels}, and in a cube that value is the height, which this plot does \
                     not name. Bind it: `+ z(<column>)`.")
        } else if globe_sheet {
            // A surface on a globe draws only a density's bands, and its own refusal
            // says so; offering `color()` here sent the reader to a sentence that
            // refusal then refused (ruled 2026-12-13).
            return;
        } else {
            let crowded = if layer.mark == Mark::Path { "path * density" } else { "zone * density(levels = 6)" };
            // A globe, a map and a circle hold their positions on a surface as a flat
            // plot does, so `color` names the value there too; only the words differ,
            // since "a flat plot" misnames a sphere.
            let plane = match space {
                SpaceKind::Globe => "on a `globe()`",
                SpaceKind::Map => "on a `map()`",
                SpaceKind::Polar => "in `polar()`",
                _ => "in a flat plot",
            };
            format!("gog: `{c}` traces where a value the table measured at each (x, y) crosses \
                     {levels}, and {plane} that value is named by `color`, which this \
                     layer does not bind. Write `{c} + color(<column>)`. To trace where the rows \
                     themselves are crowded instead, `{crowded}` estimates that from the rows.")
        };
        illegal(out, message);
        return;
    };

    let Some(df) = df.filter(|d| !d.is_empty()) else { return };
    let (Some(xf), Some(yf)) = (
        spec.position_for(layer, &Channel::X).map(|d| d.field.as_str()),
        spec.position_for(layer, &Channel::Y).map(|d| d.field.as_str()),
    ) else {
        return;
    };

    // 4b. A number in the value (the axes were read in 3).
    if df.str_col(measure).is_some() {
        illegal(out, format!(
            "gog: `{c}` traces where `{measure}` crosses {levels}, so it needs a number, and \
             `{measure}` holds categories. Name a numeric column to trace, or color the rows by \
             the category: `point + x({xf}) + y({yf}) + color({measure})`."));
        return;
    }
    // The column checks pass over both places a contour reads its value from: a
    // `color` that a two-dimensional reading measures with, and the `z` of a floor
    // layer, which reads no height. So the table that lacks it is named here; a
    // standing layer's `z` in the cube is the column checks' own.
    if df.float_col(measure).is_none() {
        if space != SpaceKind::Space || layer.on_floor() {
            let (ch, whose) = if space == SpaceKind::Space {
                ("z", "the plot's height")
            } else {
                ("color", "the value it traces")
            };
            illegal(out, format!(
                "gog: `{c}` reads `{measure}` as {whose}, from `{ch}({measure})`, and this \
                 layer's table has no column of that name. Check the spelling, or draw this \
                 layer from the table that holds it."));
        }
        return;
    }

    // 4b. Each value in `at` lies strictly inside the range the table measures: a
    //     line is traced where the value crosses a level, and a level at or beyond
    //     the edge of the range is crossed nowhere, so it would draw nothing.
    if let (Some(at), Some(values)) = (at, df.float_col(measure)) {
        let (lo, hi) = values.iter().copied().filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let outside: Vec<String> = at.iter().copied().filter(|v| !(*v > lo && *v < hi))
            .map(crate::render::number::fmt_label_num).collect();
        if !outside.is_empty() && lo.is_finite() {
            // Strictly between: the lowest value itself is refused, so the message says
            // "not between" rather than "outside", which 94 of a table from 94 is not.
            let (them, is) = match outside.len() {
                1 => (outside[0].clone(), "is"),
                _ => (outside.join(", "), "are"),
            };
            illegal(out, format!(
                "gog: `{c}` names {them}, which {is} not between the lowest and the highest \
                 value of `{measure}`, {} and {}. A line is drawn only where `{measure}` crosses \
                 the level, so each level must be above the lowest value and below the highest.",
                crate::render::number::fmt_label_num(lo), crate::render::number::fmt_label_num(hi)));
            return;
        }
    }

    // 5. A number on `color` in the cube: the lines are not rows of the table, so
    //    only the value they were cut at can color them. A category splits the
    //    grid into one per category instead, as it splits a density's rings
    //    (ruled 2026-12-11), so it reaches the grid check below as a group.
    let split_color = (space == SpaceKind::Space)
        .then(|| layer.encodings.get(&Channel::Color))
        .flatten()
        .filter(|def| actual_type(df, &def.field) == Some(VarType::Discrete))
        .map(|def| def.field.as_str());
    if space == SpaceKind::Space {
        if let Some(def) = layer.encodings.get(&Channel::Color) {
            if def.field != measure && def.field != crate::transform::FIELD_LEVEL
                && split_color.is_none()
            {
                // Only a number reaches here: a category splits the grid (above).
                illegal(out, format!(
                    "gog: `{c}` colors each line by the value it was cut at, a value of \
                     `{measure}`, so `color({f})` has nothing to read: the lines are not rows \
                     of the table. Write `color({measure})`, or leave color unbound.",
                    f = def.field));
                return;
            }
        }
    }

    // 6. A grid: one row at each crossing of the distinct `x` and `y` values,
    //    within each group, panel and frame, as a `surface` reads its sheet.
    let (Some(xc), Some(yc)) = (df.float_col(xf), df.float_col(yf)) else { return };
    let n = xc.len().min(yc.len());
    let apart = grid_apart(spec, layer, split_color);
    let key = |i: usize| grid_key(df, &apart, i);
    let Some(grids) = grids_of(df, xf, yf, &apart) else { return };
    if grids.is_empty() {
        return;
    }
    if grids.iter().all(|l| l.faces().is_empty()) {
        // The offer is a sentence that draws where this one stood (ruled
        // 2026-12-14). A density reads no measured value, so the measure's
        // binding goes. In a cube beside other layers, the estimate lies on
        // the floor, as the reader's own `* floor` asked; a layer alone in a
        // cube draws flat, since a cube of floor layers only is refused.
        let crowded = crowded_offer(spec, layer, space, Some(measure), "", trial);
        illegal(out, format!(
            "gog: `{c}` found no complete cell to trace a line through: the rows of this table \
             are a scatter rather than a grid. A contour needs one row at each crossing, every \
             `{xf}` value paired with every `{yf}` value. To trace where scattered rows are \
             crowded, {crowded}."));
        return;
    }
    let collided: usize = grids.iter().map(|l| l.collided).sum();
    if collided > 0 {
        let within = layer.encodings.get(&Channel::Group)
            .map_or(String::new(), |g| format!(" within one `{}`", g.field));
        // A category that separates the rows into whole grids is named, as a
        // `surface` names the one that separates its sheets.
        let separator = df.column_names()
            .filter(|f| !apart.contains(f) && *f != xf && *f != yf && df.str_col(f).is_some())
            .find(|f| {
                let ks: Vec<String> = (0..n).map(|i| format!("{}\u{1e}{}", key(i),
                    df.str_col(f).and_then(|v| v.get(i)).cloned().unwrap_or_default())).collect();
                crate::data::split_rows(Some(&ks), n).iter()
                    .filter_map(|rows| crate::data::Lattice::of_rows(xc, yc, rows))
                    .all(|l| l.collided == 0)
            });
        let split = match separator {
            Some(f) if layer.mark == Mark::Path =>
                format!("If they are separate grids, `group({f})` traces one set of lines for each `{f}`."),
            Some(f) => format!("If they are separate grids, facet on them: `| {f}`."),
            None => "Keep one row for each crossing.".to_string(),
        };
        illegal(out, format!(
            "gog: `{c}` found {collided} {} at a (`{xf}`, `{yf}`) crossing that another row{within} \
             already holds. A contour reads one value at each crossing, so {} would not be \
             traced. {split}",
            if collided == 1 { "row" } else { "rows" },
            if collided == 1 { "it" } else { "they" }));
        return;
    }
    let (crossings, filled) = grids.iter().map(|l| l.fill())
        .fold((0, 0), |(a, b), (a1, b1)| (a + a1, b + b1));
    if filled < crossings {
        // A line stops at a gap; a band or a terrace goes around it.
        let around = if layer.mark == Mark::Path {
            "its lines stop at the gaps: a line crosses only a cell whose four corners were \
             measured"
        } else {
            "its bands go around the gaps: a band covers only a cell whose four corners were \
             measured"
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Assumption,
            message: format!(
                "gog: `{c}` has {filled} of {crossings} crossings filled, so {around}. That is a \
                 true picture of a grid with gaps; if you expected a whole grid, check that \
                 `{xf}` and `{yf}` repeat exactly across rows rather than to a rounded value."),
        });
    }
}
