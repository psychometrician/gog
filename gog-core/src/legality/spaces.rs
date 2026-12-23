//! What each coordinate space asks of the layers drawn in it: the cube, polar,
//! nest, map, globe and network.

use super::*;

/// **The network cube is written `space()`** (decided 2026-11-12). `network()` is
/// the flat network and `space()` the cube, for a layout as for a `z`, so a viewing
/// angle only ever sets the view and never the dimension, as it does in `space()`
/// and `globe()`. This reverses the 2026-08-17 ruling that a stated angle on
/// `network()` states the cube: an angle switched 2-D to 3-D in that one space
/// and nowhere else.
///
/// The engine still draws the cube as the network space with a view, so a `space()`
/// that a `layout` feeds is read as that, here, before any check or drawing asks
/// the space. Every network rule then holds in the cube unchanged: the three
/// readers, no bound position, no brush, no numbers on the box. `None` leaves the
/// sentence as written.
pub(crate) fn network_in_space(spec: &PlotSpec) -> Option<PlotSpec> {
    let CoordSpace::Space(v) = &spec.coord else { return None };
    if !spec.layers.iter().any(|l| l.transforms.contains(&Transform::Layout)) {
        return None;
    }
    let mut placed = spec.clone();
    placed.coord = CoordSpace::Network(crate::ir::NetworkView { turn: Some(v.turn), tilt: Some(v.tilt) });
    Some(placed)
}

/// An angle written on `network()` itself: the cube's old spelling, refused toward
/// `space()` with the same angles. Asked of the sentence as written, before
/// [`network_in_space`] gives the cube that inner form.
pub(super) fn check_network_angle(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    let CoordSpace::Network(v) = &spec.coord else { return };
    if !v.cube() {
        return;
    }
    let deg = |d: f64| if d.fract() == 0.0 { format!("{d:.0}") } else { format!("{d}") };
    let said = [("turn", v.turn), ("tilt", v.tilt)].iter()
        .filter_map(|(n, a)| a.map(|a| format!("{n} = {}", deg(a))))
        .collect::<Vec<_>>().join(", ");
    let view = v.view();
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: `network()` draws the network flat, and takes no viewing angle. A \
             network in three directions is drawn in the cube, as any plot is: write \
             `space(turn = {}, tilt = {})` in place of `network({said})`.",
            deg(view.turn), deg(view.tilt),
        ),
    });
}

/// The network space's own gate, `check_nest`'s shape one space over: what may
/// stand in it, and what it has none of to name.
pub(super) fn check_network(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    if !matches!(spec.coord, CoordSpace::Network(_)) {
        return;
    }

    // A space no layout feeds is a room with nothing in it — the syllable is
    // the mark, its layout, and the space together.
    if !spec.layers.iter().any(|l| l.transforms.contains(&Transform::Layout)) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `network()` draws what a `layout` places, and nothing \
                      here carries one. Compose the syllable: `edge * layout(from, \
                      to) + network()`, with `point * layout(...)` for the nodes \
                      and `text * layout(...) + label(name)` for their names."
                .to_string(),
        });
        return;
    }

    // The marks that stand here are the layout's three readers; everything else
    // reads a domain, a measure, or an extent along axes this space does not have.
    // A layer that carries `layout` on a mark with no reading for it is refused by
    // `check_layout`, which names the same three marks, so it is not said twice.
    for layer in &spec.layers {
        if !mark_draws_in_space(&layer.mark, SpaceKind::Network)
            && !layer.transforms.contains(&Transform::Layout)
        {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{}` is not drawn in `network()` — it reads an axis, \
                     and this space has none. The layout's readers are `edge`, \
                     `point` and `text`.",
                    mark_name(&layer.mark),
                ),
            });
        }
    }

    // Names in the cube are drawn (2026-10-09). They were refused as unbuilt while
    // the 3-D pass had no text writer; it has one now, the same one every cube
    // uses, so a name stands at its node there as on the flat page.

    // The axes are not there to be named — `nest`'s rule, for `nest`'s reason.
    for (label, atom) in [
        (&spec.x_axis.label, "x_label"),
        (&spec.y_axis.label, "y_label"),
        (&spec.z_axis.label, "z_label"),
    ] {
        if label.is_some() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{atom}()` names an axis, and a network has none — its \
                     positions are the layout's, and a name under them would be \
                     read as a promise that the direction measures something. \
                     Remove it; `title()` still names the plot."
                ),
            });
        }
    }

    // A brush names a range of data, and a network's positions are not data.
    if !spec.brush.is_empty() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `brush()` selects by a range of the data's own axes, and \
                      a network's positions are the layout's — a rectangle over \
                      them names nothing a reader can mean. Select by a column \
                      instead, upstream, and color what you selected."
                .to_string(),
        });
    }
}

// ---------------------------------------------------------------------------
// Coord — a space the engine cannot draw in at all
//
// `check_space`, `check_polar` and `check_nest` each gate one *built* space, and
// every one of them asks its question per layer: which marks stand in the cube,
// which mark a packing has no position to give. None of them can answer the
// question one level up — *is this space drawn at all?* — and for the two spaces
// where the answer is no, nothing asked it.
//
// So `map` and `globe` were accepted and drawn flat, in complete silence.
// `space_of` reported them correctly, `mark_draws_in_space` answered `false` for
// all thirteen marks, and the renderer reads neither: it laid out ordinary axes
// and drew the plot as though the atom had never been written. That is the
// accept-and-drop §12 forbids, and it is a failure no test could have caught,
// because the assertion that would have caught it was the missing function
// itself. `mark_draws_in_space`'s doc comment has named `check_coord` as one of
// its two readers since the day it was written; `check_coord` did not exist.
//
// The question is put to the rule table rather than to a list of two names, so
// this stops firing for a space the moment one mark draws there and the
// per-layer gates take over. That is what has to happen when a space lands one
// mark at a time.
// ---------------------------------------------------------------------------

pub(super) fn check_coord(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    let space = space_of(spec);
    if ALL_MARKS.iter().any(|m| mark_draws_in_space(m, space)) {
        return;
    }
    let s = space_name(space);
    // The direction is per space, because what a reader should do next differs.
    // Dropping the atom is the answer in both cases, but only one of them can say
    // what the flat plot will then show — and saying it is the point: that flat
    // plot is exactly what the engine drew here without being asked.
    let direction = match space {
        SpaceKind::Map => format!(
            "Drop `{s}()` to draw the plot flat, with longitude across and latitude up."
        ),
        _ => format!("Drop `{s}()` to draw the plot flat."),
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Unsupported,
        message: format!(
            "gog: `{s}()` is valid grammar, but this engine does not draw it: no mark \
             is drawn in that space. {direction}"
        ),
    });
}

// ---------------------------------------------------------------------------
// Space — the 3-D coordinate
//
// `z` makes a plot 3-D (spec §15): binding it is the trigger, the way
// orientation is read off the bindings. Which marks stand in the cube is
// `rule_for(_, Z).renders`; a mark whose cell is blank keeps `renders: None`, so
// the per-channel loop already refuses it with direction. What is left to catch
// here is what that loop cannot see: a viewing angle with no third dimension, a
// non-linear z, and `smooth` in a space with no domain to run along — each
// refused or reported rather than half-drawn (§12), never silently dropped.
//
// **A facet is not on that list, and the reason is worth keeping.** It was, for
// as long as the cube existed: `check_space` refused `z` with a facet as "not
// drawn yet — per-panel projection that is not built". That was never true. The
// 3-D branch has sat inside `for panel in &grid.panels` for as long as facets
// and cubes have coexisted, projecting a `Scene` from each panel's own rect, and
// the proof was already shipping — a *synthesized*-z histogram
// (`bar * bin + x + y + space() | facet(g)`) reached the renderer past this
// function's early return on `axis_def(Z)` and drew one cube per panel under
// `GOG_STRICT=1`, while the bound-z sentence beside it was refused. One
// partition, two answers: the Law 2 break was the gate, not the drawing.
// ---------------------------------------------------------------------------

/// A viewing angle without a third dimension: legal, but it projects nothing.
///
/// **Every direction here draws, whatever the plot's marks are.** It said "Add
/// `z(<column>)`" as if the plot's own mark took one, and `line`, `step`, `area`,
/// `ribbon` and a cluster tree refuse it, while `rule`, `zone` and `text` do not
/// draw it yet, so a reader following it could hit a second wall; and its one
/// example, `bar * bin`, is refused over two categories. So the message offers the
/// flat plot first, since that is what was drawn, then `z` on a mark that takes
/// one, which a floor summary on a `bar` needs, and the transform that stands a
/// count up on each kind of floor.
///
/// **Asked only of a plot that draws** (`check` calls it after every gate, and only
/// when nothing was refused), since "so it is drawn flat" is otherwise false.
pub(super) fn note_space_drawn_flat(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    if matches!(spec.coord, CoordSpace::Space(_)) && space_of(spec) != SpaceKind::Space
        && !spec.layers.iter().any(placed_by_the_graph)
    {
        out.push(Diagnostic {
            kind: DiagnosticKind::Assumption,
            message: "gog: `space(...)` sets a 3-D viewing angle, but nothing in this plot has \
                      a third dimension, so it is drawn flat. To draw it flat on purpose, drop \
                      `space()`. To draw it in the cube, add `z(<column>)` to a mark that \
                      takes one, such as `point` or `bar`, or use a transform that draws a \
                      count along `z`: `bar * bin` over two numbers, `bar * count` over two \
                      categories."
                .to_string(),
        });
    }
}

/// **In a cube whose height is computed, every layer stands at that height or is
/// refused** (ruled 2026-12-06). With a bound `z`, a layer whose table lacks the
/// column is refused like any missing column, in the plane and in the cube alike.
/// A computed height (a density sheet, raised bands, a 3-D histogram) names no
/// column a layer could lack, so nothing asked, and the renderer, which draws a
/// layer at the height's column only when its rows carry one, dropped every other
/// layer without a word: contours or points beside a sheet, borders beside raised
/// bands, the bands themselves beside a smooth sheet.
///
/// **Refused, not drawn on the floor.** Drawing a layer with no height at the
/// bottom of `z` was tried and shown: it gives a third meaning to a missing
/// position (a `point` with no `y` is refused, a `rule` spans the axis it does not
/// name), it would let a computed height accept what a bound one refuses, and the
/// cube paints layer by layer, so points beside a histogram showed through every
/// bar or hid under every one. The direction is the one a second kind of number on
/// an axis already gets: a plot of its own, below the cube. The floor is still
/// there to be asked for by name: `* floor` lays a layer on it (ruled 2026-12-10),
/// and this refusal offers that sentence wherever a trial `check()` accepts it.
///
/// A layer carries the height when it computes the same column, when its
/// transform writes that column (a density's contour lines carry the level a
/// raised band stands at, and are drawn at it), or when its table holds a column
/// of that name.
pub(super) fn check_cube_height(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>,
) {
    if space_of(spec) != SpaceKind::Space || spec.axis_def(&Channel::Z).is_some() {
        return;
    }
    let Some((maker, height)) = spec.layers.iter()
        .find_map(|l| computed_height(l).map(|h| (l, h)))
    else {
        return;
    };
    // The same kind of number is what `check_one_measure_per_axis` lets through:
    // two kinds on one axis are refused there, with its own direction.
    let kind = |h: &str| match h {
        crate::transform::CELL_SHARE => "shares",
        crate::transform::FIELD_DENSITY | crate::transform::FIELD_LEVEL => "density",
        _ => "counts",
    };
    // The `box` a `box` mark carries is its own and never written, so the chain
    // names the mark once (found by the offer sweep, 2026-12-20: `point + box *
    // count` in the cube was told that `box * count * box` draws counts).
    let chain = |l: &Layer| {
        std::iter::once(mark_name(&l.mark).to_string())
            .chain(l.transforms.iter()
                .filter(|t| !(l.mark == Mark::Box && **t == Transform::Box))
                .map(|t| match (t, l.density.as_ref().and_then(|d| d.levels)) {
                (Transform::Density, Some(n)) => format!("density(levels = {n})"),
                _ => transform_name(t).to_string(),
            }))
            .collect::<Vec<_>>()
            .join(" * ")
    };
    let made = chain(maker);
    let draws = if banded_surface(maker) {
        "raises each band of a density to its level on `z`".to_string()
    } else {
        let what = match kind(height) {
            "shares" => "shares",
            "density" => "density estimates",
            _ => "counts",
        };
        format!("draws {what} on `z`")
    };
    for (li, layer) in spec.layers.iter().enumerate() {
        // A floor layer needs no height: it lies at the bottom of the cube (spec
        // §15, ruled 2026-12-10).
        if std::ptr::eq(layer, maker) || layer.on_floor() {
            continue;
        }
        let this = chain(layer);
        // The floor is offered only where the sentence with `* floor` added draws,
        // so a `bar` (which already has its place on the floor) is never sent there.
        let floor_way = {
            let mut trial = spec.clone();
            trial.layers[li].transforms.push(Transform::Floor);
            trial_draws(&trial, data)
        };
        let own_plot = if floor_way {
            format!("Lay it on the cube's floor with `{this} * floor`, or draw it in a plot of \
                     its own, below the cube: `(…) / (…)`.")
        } else {
            "Draw it in a plot of its own, below the cube: `(…) / (…)`.".to_string()
        };
        match computed_height(layer) {
            Some(h) if h == height => continue,
            Some(h) if kind(h) != kind(height) => continue,
            Some(_) => {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Unsupported,
                    message: format!(
                        "gog: `{made}` {draws}, and `{this}` computes a height of its own \
                         there. The two in one cube are valid grammar, but this engine does not \
                         draw them together. Give each its own plot, the second below the \
                         first: `(…) / (…)`."
                    ),
                });
                continue;
            }
            None => {}
        }
        let table = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n));
        let carries = field_measure(layer) == Some(height)
            || table.is_some_and(|df| df.float_col(height).is_some());
        let m = mark_name(&layer.mark);
        let message = if !carries {
            format!(
                "gog: `{this}` has no height in this cube. `{made}` {draws}, computed from \
                 its own rows, and `{this}` computes no height and names no `z`. {own_plot}"
            )
        } else if rule_for(&layer.mark, &Channel::Z).renders.is_none() {
            format!(
                "gog: `{this}` stands at the height `{made}` computes, but `{m}` is not drawn \
                 in a cube. {own_plot}"
            )
        } else {
            continue;
        };
        out.push(Diagnostic {
            kind: if carries { z_refusal_kind(&layer.mark) } else { DiagnosticKind::Illegal },
            message,
        });
    }
}

/// **`* floor` lays a layer on the cube's floor, and is refused wherever that place
/// does not exist** (spec §15, ruled 2026-12-10). A word that did nothing would be a
/// silent letter (Law 2), so each case below is refused with the way out, never
/// ignored:
///
/// - a floor layer whose own `z` differs from the axis, which it would discard (one
///   the axis takes is shared, as any position is);
/// - a mark that cannot lie flat (`mark_takes_transform`), each told what it is
///   instead: a `bar`, `box` or `interval` already has its place on the floor, a flat
///   `surface` is `zone`'s colored floor, a `line` or `step` is `path` in a cube, a
///   flat `area` or `ribbon` is a `zone`;
/// - a layer whose transform computes its own axes (`partition`, `flow`, `layout`)
///   or orders them (`cluster`), so that it has no place on the plot's `x` and `y`
///   (the chain grid's `matrix::floor_conflict` publishes the same pairs);
/// - a plot where every layer is on the floor, flat or in a cube: nothing is drawn
///   above the floor, so one layer leaves it or the plot is drawn flat;
/// - a plot with no cube: said once for the plot, since one fix serves every floor
///   layer: another layer needs a height;
/// - a space with no floor (`polar`, `nest`, `map`, `globe`, `network`).
pub(super) fn check_floor(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>,
) {
    let floors: Vec<usize> = spec.layers.iter().enumerate()
        .filter(|(_, l)| l.on_floor()).map(|(i, _)| i).collect();
    if floors.is_empty() {
        return;
    }
    // As the reader wrote it: a `box` carries its summary as a transform of its
    // own, which the sentence never spells.
    let chain = |l: &Layer| {
        std::iter::once(mark_name(&l.mark).to_string())
            .chain(l.transforms.iter().filter(|t| **t != Transform::Box)
                .map(|t| transform_name(t).to_string()))
            .collect::<Vec<_>>()
            .join(" * ")
    };
    let mut layers_ok = true;
    for &li in &floors {
        let layer = &spec.layers[li];
        let this = chain(layer);
        let m = mark_name(&layer.mark);
        // A `z` on a floor layer is shared like any position (ruled 2026-12-10):
        // when no layer that stands names one, it is the plot's height, and the
        // layers that stand read it. Only a `z` that differs from the axis is this
        // layer's own, and the floor layer reads none, so it would be discarded.
        // Removing `* floor` is offered only where the layer then draws at it.
        if let (Some(def), Some(axis)) = (layer.encodings.get(&Channel::Z), spec.axis_def(&Channel::Z)) {
            let field = &def.field;
            if *field != axis.field {
                let standing = {
                    let mut trial = spec.clone();
                    trial.layers[li].transforms.retain(|t| *t != Transform::Floor);
                    trial_draws(&trial, data)
                };
                let other = if standing {
                    format!(", or remove `* floor` to draw the layer at `{field}`")
                } else {
                    String::new()
                };
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{this}` lies on the cube's floor, and it names a height of its \
                         own, `z({field})`, where the plot's height is `z({})`. A layer on the \
                         floor has no height, so `z({field})` would be discarded. Remove it from \
                         this layer{other}.",
                        axis.field
                    ),
                });
                layers_ok = false;
                continue;
            }
        }
        // A rule on the floor is owed, not ruled out, so it is not told it "cannot lie"
        // there: an Unsupported refusal says the sentence is valid grammar (ruled
        // 2026-12-16), and the rest of this message reads as a rule of the grammar.
        if layer.mark == Mark::Rule
            && mark_takes_transform(&layer.mark, &Transform::Floor) == TransformLegality::None
        {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `{this}` is valid grammar, but this engine does not draw a `rule` on \
                     the cube's floor: `floor` lays down a `point`, a `path`, a `text` or a \
                     `zone`, and not a `rule`. Draw the line as a `path * floor` through \
                     its two ends."
                ),
            });
            layers_ok = false;
            continue;
        }
        if mark_takes_transform(&layer.mark, &Transform::Floor) == TransformLegality::None {
            let (kind, why) = match layer.mark {
                Mark::Bar | Mark::Box | Mark::Interval => (DiagnosticKind::Illegal, format!(
                    "{} `{m}` already has its place on the floor and measures along `z`. \
                     Remove `* floor`.", capital_article(m))),
                // `color(count)`, the column `bin` writes: the value the rows carry
                // is refused on a zone the cells cut (ruled 2026-12-13, from the
                // 0.6.6 test round, where "with a `color()`" left the reader to guess).
                // `color(density)` beside it, and both for a filled region too (ruled
                // 2026-12-21, from the 0.6.7 test round): a `color()` written for the
                // whole plot reaches the zone, which has nowhere to put it.
                Mark::Surface => (DiagnosticKind::Illegal,
                    "A sheet laid flat is a colored floor, which `zone` draws: \
                     `zone * density * floor + color(density)`, or \
                     `zone * bin * floor + color(count)`.".to_string()),
                Mark::Line | Mark::Step => (DiagnosticKind::Illegal, format!(
                    "A `{m}` reads a domain left to right, and a cube has none, on its floor \
                     as anywhere else in it. `path * floor` joins the rows in the order they \
                     come.")),
                Mark::Area | Mark::Ribbon => (DiagnosticKind::Illegal,
                    "A filled region on the floor is a `zone`: \
                     `zone * density * floor + color(density)`, or \
                     `zone * bin * floor + color(count)`.".to_string()),
                _ => (DiagnosticKind::Illegal, format!(
                    "{} `{m}` has no place on the cube's floor. Remove `* floor`.",
                    capital_article(m))),
            };
            out.push(Diagnostic {
                kind,
                message: format!(
                    "gog: `{this}` cannot lie on the cube's floor. `floor` takes only a mark \
                     that can lie flat: `point`, `path`, `text` or `zone`. {why}"
                ),
            });
            layers_ok = false;
            continue;
        }
        // The chain grid's `floor` pair rule (`matrix::floor_conflict`), stated for
        // the sentence: on any mark that takes one of these four.
        {
            if let Some(t) = layer.transforms.iter().find(|t| matches!(t,
                Transform::Partition | Transform::Flow | Transform::Layout | Transform::Cluster))
            {
                let t = transform_name(t);
                let does = if t == "cluster" {
                    "orders the categories on its axes by how alike they are"
                } else {
                    "computes its own axes"
                };
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{this}` lies on the cube's floor, and `{t}` {does}, so \
                         its cells have no position on the plot's `x` and `y`. Draw it as a \
                         plot of its own: `(…) / (…)`."
                    ),
                });
                layers_ok = false;
            }
        }
    }
    if !layers_ok {
        return;
    }
    let first = chain(&spec.layers[floors[0]]);
    let space = space_of(spec);
    let message = match space {
        // Asked before the cube is accepted: a `z()` bound for the whole plot is
        // still no layer standing, since a floor layer leaves the height aside.
        // Every layer is named, so a reader with two floor layers is not left to
        // find the second; and the way back to a flat plot removes only what the
        // sentence wrote, a bound `z`, a `space()`, or both.
        SpaceKind::Space | SpaceKind::Flat if floors.len() == spec.layers.len() => {
            let mut wrote = vec!["`* floor`".to_string()];
            if let Some(z) = spec.axis_def(&Channel::Z) {
                wrote.push(format!("`z({})`", z.field));
            }
            if matches!(spec.coord, CoordSpace::Space(_)) {
                wrote.push("`space()`".to_string());
            }
            let last = wrote.pop().unwrap_or_default();
            let removing = if wrote.is_empty() { last } else {
                format!("{} and {last}", wrote.join(", "))
            };
            format!(
                "gog: every layer of this plot lies on the floor ({}), so the cube has \
                 nothing above its floor. Remove `* floor` from one layer so that it is \
                 drawn at its height (it needs a `z()`), or draw the plot flat by removing \
                 {removing}.",
                floors.iter().map(|&i| format!("`{}`", chain(&spec.layers[i])))
                    .collect::<Vec<_>>().join(", ")
            )
        }
        SpaceKind::Space => return,
        // Every layer on the floor was answered above, so one is not on it here.
        SpaceKind::Flat => {
            let other = spec.layers.iter().find(|l| !l.on_floor())
                .map(|l| mark_name(&l.mark)).unwrap_or("point");
            format!(
                "gog: `{first}` lays a layer on the cube's floor, and this plot has no cube. \
                 A cube needs a height: add `z(<column>)`, and the `{other}` layer is drawn \
                 at it. Or remove `* floor` to draw the layer flat."
            )
        }
        SpaceKind::Globe => format!(
            "gog: `{first}` lays a layer on a cube's floor, and `globe()` has none. On a \
             globe a layer with no `z` already lies on the surface: remove `* floor`."
        ),
        other => format!(
            "gog: `{first}` lays a layer on a cube's floor, and `{}()` has none. Remove \
             `* floor`.",
            space_name(other)
        ),
    };
    out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
}

/// What an offered `bar` in the cube takes so that the groups of this layer do not
/// stand inside one another: the `* dodge(along = "x")` to add to its chain, and the
/// words that say what it does. Both empty where the bars draw without it, and `None`
/// where they draw with neither, as a density's do, which takes no `dodge`.
///
/// **A split the layer carries stays in the offer** (ruled 2026-12-21, from the 0.6.7
/// test round). Under `color(glider)`, `bar * bin * mean` stood the gliders' solids
/// inside one another in each cell and was refused in its turn, wherever a message
/// offered it. Side by side and not piled, since a pile of means adds averages up.
pub(super) fn side_by_side_in_cells(
    spec: &PlotSpec, data: &HashMap<String, DataFrame>, li: usize, chain: &[Transform],
) -> Option<(&'static str, &'static str)> {
    let mut bars = Layer { mark: Mark::Bar, ..spec.layers[li].clone() };
    bars.transforms = chain.to_vec();
    bars.encodings.retain(|ch, _| rule_for(&Mark::Bar, ch).obligation != Obligation::Cannot);
    bars.style = Default::default();
    // A summary needs its column, which the offer writes as `z(<column>)`, and a tally
    // names none, so its offer leaves the reader's out and keeps `space()`.
    let mut base = spec.clone();
    if !crate::transform::has_reduction(chain) {
        bars.encodings.remove(&Channel::Z);
        base.z = None;
        if !matches!(base.coord, CoordSpace::Space(_)) {
            base.coord = CoordSpace::Space(crate::ir::SpaceView::default());
        }
    } else if spec.position_for(&bars, &Channel::Z).is_none() {
        if let Some(column) = a_number_for(spec, data, &bars) {
            bars.encodings.insert(Channel::Z, ChannelDef::field(column));
        }
    }
    let draws = |l: Layer| {
        let mut trial = base.clone();
        trial.layers[li] = l;
        trial_draws(&trial, data)
    };
    if draws(bars.clone()) {
        return Some(("", ""));
    }
    draws(bars.transform(Transform::Dodge).dodge_along("x"))
        .then_some((" * dodge(along = \"x\")", ", with the groups side by side"))
}

pub(super) fn check_space(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    // Whether this plot has a third dimension at all — asked of `space_of`, the one
    // source the renderer's own `is_3d` reads, so the report and the picture cannot
    // disagree. They *did* for one build: this check tested `axis_def(Z)` directly,
    // which the 3-D histogram fails (it binds no `z`; `bin` synthesizes the count
    // onto it), so a correctly projected plot was told it had been drawn flat.
    let projects = space_of(spec) == SpaceKind::Space;

    // **`tilt` is an elevation, and elevation has ends.** `turn` is a compass
    // bearing, so 5000° genuinely *is* 320° and wraps silently under §12's omission
    // rule — the intent is unambiguous, so there is nothing to ask about. Elevation
    // is not periodic in any useful sense: past 90 the eye crosses over the top,
    // the scene hangs upside down, and the three axis names pile onto one corner.
    // There is no sensible value out there to wrap *to*, so this refuses.
    //
    // ±90 was already the range in two places and reachable from neither a
    // sentence nor a check: `interactive.js` clamps the drag to it, pinned by a
    // test that drags past the stop. So a reader dragging was protected and a
    // reader *writing* was not, and `space(tilt = -400)` drew 3081 bytes of
    // nonsense without a word. Law 8: well-formedness is enforced hard.
    if let CoordSpace::Space(view) = &spec.coord {
        let t = view.tilt;
        if !t.is_finite() || t.abs() > 90.0 {
            // A number that is not a number has no nearest view, so the suggestion
            // is the default rather than a clamp — `NaN.clamp(-90, 90)` is `NaN`,
            // and a refusal that recommends `space(tilt = NaN)` is no direction.
            let nearest = if t.is_finite() {
                t.clamp(-90.0, 90.0)
            } else {
                // Read off the IR's own default rather than repeated here, so the
                // suggestion cannot drift from the view a bare `space()` gives.
                crate::ir::SpaceView::default().tilt
            };
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `space(tilt = {t})` is outside -90 to 90, which is where an \
                     elevation lives. At 90 the camera looks straight down at the floor \
                     and at -90 straight up from underneath; past either the scene turns \
                     over. Use `space(tilt = {nearest})` for the nearest view, or \
                     `space(turn = )` to swing around the plot instead — a bearing wraps \
                     and an elevation does not."
                ),
            });
        }
    }

    // **`smooth` has no two-dimensional form, so it is refused in the cube rather
    // than run one-dimensionally.** It is the one value statistic that *fits* rather
    // than reduces — a curve of one column against another — and a curve needs a
    // domain to run along. A floor has no left to right, which is precisely why
    // `line`, `step` and `area` cannot stand in the cube either (`rule_for` on
    // `Mark::Path`): what they read *along* an axis, the cube does not offer.
    //
    // Left to run, it grouped by `x` and wrote to `y`, so the plot came out with one
    // column per *row* piled at each slot and a height that was whichever row painted
    // last. Nothing was reported, because every part of it is individually legal; the
    // plot was simply not the plot asked for. That is the §12 sin outright, and it is
    // also a Law-2 break — the same transform on the same mark meaning one thing flat
    // and another in space is a silent letter.
    //
    // **The five that reduce a named column were refused here beside it, and are now
    // the two-dimensional group-by** (spec §5). They group by the positions the mark
    // does *not* measure with, which on a floor is the pair, and reduce the column
    // named on the one it does — `z`. `check_pair_summary` owns them: it asks that `z`
    // named a column, rather than asking the plot to give up.
    //
    // **`point` is asked too, though it cuts no floor.** A smoothed point is the
    // fitted curve drawn as dots, and in the cube it has the same want of a domain:
    // the fit came back with `x` and `y` and no `z`, so every dot lost its third
    // position and the plot was an empty cube with a 0 to 1 axis, in silence. Since
    // 2026-11-29 a point reads the floor as a bar does (`cuts_both_positions`), so
    // the direction names the point's own summary, one dot per cell.
    if projects {
        for (li, layer) in spec.layers.iter().enumerate() {
            let cuts = cuts_both_positions(&layer.mark, SpaceKind::Space);
            if !cuts && layer.mark != Mark::Point {
                continue;
            }
            let Some(sm) = layer.transforms.iter().find(|t| match t {
                Transform::Smooth | Transform::Straight => true,
                // A band on a point is refused wherever it stands, since a point
                // draws one value and a band is a span, so it is said there, once.
                Transform::SmoothBand | Transform::StraightBand => cuts && layer.mark != Mark::Point,
                _ => false,
            }) else {
                continue;
            };
            let s = transform_name(sm);
            let shape = crate::transform::fit_shape(sm);
            let line = transform_name(&crate::transform::line_of(sm));
            // `smooth`'s sentence keeps its verb; a straight line is fitted, not smoothed.
            let verb = if line == "smooth" { "Smooth" } else { "Fit" };
            // Only a `point` and a `bar` draw a reduction over two categories in the
            // cube (ruled 2026-12-16): `interval`, `box`, `path` and `zone` were each
            // offered `<mark> * mean + … + z(<column>) + space()`, and each refused it.
            let reducer = if matches!(layer.mark, Mark::Point | Mark::Bar) {
                mark_name(&layer.mark)
            } else {
                "bar"
            };
            let m = mark_name(&layer.mark);
            // Over a position that carries numbers, the floor has cells only once `bin`
            // cuts them (ruled 2026-12-20, from the 0.6.7 test round): a fit on
            // `thermals`' `east` and `north` was offered `bar * mean`, which is refused
            // because a number owns no cell, while `bar * bin * mean` draws.
            let numeric = layer.data.as_ref().or(spec.data.as_ref())
                .and_then(|name| data.get(name))
                .is_some_and(|df| [Channel::X, Channel::Y].iter().any(|ch| {
                    spec.position_for(layer, ch).is_some_and(|d| df.float_col(&d.field).is_some())
                }));
            let mut chain = vec![Transform::Mean];
            if numeric {
                chain.insert(0, Transform::Bin);
            }
            let (dodge, beside) = match reducer {
                "bar" => side_by_side_in_cells(spec, data, li, &chain).unwrap_or_default(),
                _ => ("", ""),
            };
            let chain = format!("{reducer} * {}mean{dodge}", if numeric { "bin * " } else { "" });
            let summary = if numeric {
                format!("To summarize a column within each cell of the floor instead, `bin` \
                         cuts the floor into cells and the six reductions (`sum`, `mean`, \
                         `median`, `max`, `min`, `quantile`) read them: \
                         `{chain} + x(<a>) + y(<b>) + z(<column>) + space()`{beside}.")
            } else {
                format!("To summarize a column within each pair of categories instead, the \
                         six reductions (`sum`, `mean`, `median`, `max`, `min`, `quantile`) \
                         do read a floor: \
                         `{chain} + x(<a>) + y(<b>) + z(<column>) + space()`{beside}.")
            };
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{m} * {s}` fits a {shape} of one column against another, and a \
                     {shape} needs a domain to run along — the cube's floor is a *pair* of \
                     positions with no left to right, which is why `line` and `area` cannot \
                     be drawn here either. {verb} on the plane, where there is a domain: \
                     `line * {line} + x(<a>) + y(<b>)`. {summary}"
                ),
            });
        }
    }

    // **What the cube does not draw yet, said rather than dropped** (2026-10-14,
    // found walking transforms against spaces). Each of these was accepted and drew
    // the plot without it, or drew nothing: `bar * dodge` and `bar * stack` drew the
    // plain bars, solid inside one another; `point * jitter` drew the points
    // unmoved; `point * mean + x(continent) + y(era) + z(life)` drew every row, and
    // over two numbers an empty cube with a 0 to 1 axis; `point * bin + x(life) +
    // space()` put the count on two axes; and `path * density + z(year)` drew no
    // line at all. A point was refused here too, as having two readings of the floor
    // (a dot for each cell, or a pile of dots). Since 2026-11-29 it takes the first,
    // the reading `point * mean` has flat, and its pile stays refused as `stack`
    // above. A text still has no `z` to stand a summary on.
    if projects {
        for (li, layer) in spec.layers.iter().enumerate() {
            let m = mark_name(&layer.mark);
            let z = spec.position_for(layer, &Channel::Z).map(|d| d.field.as_str());
            if let Some(o) = layer.transforms.iter()
                .find(|t| matches!(t, Transform::Dodge | Transform::Stack | Transform::Jitter))
            {
                // **A bar piles in the cube** (built 2026-11-29): each cell's groups
                // stand one on another along `z`, the axis the bar measures, so
                // nothing moves across the floor (`transform::stack_cells`). A pile
                // moved off the floor is `check_baseline`'s, which refuses a baseline
                // in every space but the plane.
                //
                // A point's swarm is said by `check_swarm`, and a mark that does not
                // take the offset is refused by its own check. Nor is it said of a mark
                // the cube rules out (a line, a step, an area, a ribbon): its own
                // refusal says why, and this one would call the sentence valid.
                //
                // **A point spreads in the cube, and a cell divides along a named
                // axis** (ruled 2026-12-12). `jitter` moves a point along every
                // categorical position axis, flat or not, so the floor's two
                // categories spread it both ways inside its cell, as two flat
                // categories do. `dodge` tiles a slot in one direction, and a cell has
                // two, so it draws once `dodge(along = )` names one (`check_along`)
                // and a bare one asks for it.
                let along = layer.dodge.as_ref().is_some_and(|d| d.along.is_some());
                let table = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n));
                if *o == Transform::Dodge && along {
                    // `check_along` says the rest.
                } else if *o == Transform::Dodge
                    && matches!(layer.mark, Mark::Bar | Mark::Box | Mark::Interval)
                    && super::positions::z_refusal_kind(&layer.mark) != DiagnosticKind::Illegal
                    && !super::spaces::floor_axes_with_cells(spec, table, layer).is_empty()
                {
                    // **Each direction offered is one that draws** (ruled 2026-12-13, from
                    // the 0.6.6 test round). On `titanic`, `bar * dodge` was offered
                    // `bar * dodge(along = "x")`, and every strip there holds more than
                    // one row, which `check_cube_cells` refuses toward a summary. So each
                    // direction is tried against that check, and one that crowds is
                    // offered with `sum`, the summary that refusal names first.
                    let mut summed = false;
                    let ways: Vec<String> = super::spaces::floor_axes_with_cells(spec, table, layer)
                        .into_iter()
                        .map(|a| {
                            let mut trial = layer.clone();
                            trial.dodge = Some(crate::ir::DodgeSpec { along: Some(a.to_string()) });
                            let crowds = table.is_some_and(|df| {
                                let mut scratch = Vec::new();
                                check_cube_cells(&mut scratch, spec, df, &trial);
                                !scratch.is_empty()
                            });
                            if crowds {
                                summed = true;
                                let at = trial.transforms.iter()
                                    .position(|t| *t == Transform::Dodge)
                                    .unwrap_or(trial.transforms.len());
                                trial.transforms.insert(at, Transform::Sum);
                            }
                            format!("`{}`", super::collision::dodge_chain(&trial, Some(a)))
                        })
                        .collect();
                    let ways = match ways.as_slice() {
                        [one] => format!("Write {one}: the other axis holds numbers nothing \
                                          cuts, which give a mark a point and no width there."),
                        _ => format!("Write {} to set the groups side by side along `x`, or {} \
                                      along `y`.", ways[0], ways[1]),
                    };
                    let ways = if summed {
                        format!("{ways} A cell holds more than one row of a group, so the rows \
                                 are summed into one bar for each; `mean` summarizes them too.")
                    } else {
                        ways
                    };
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `{}` in a cube does not say which way to set the \
                             groups side by side: a cell of the floor has two directions, \
                             along `x` and along `y`. {ways}",
                            super::collision::dodge_chain(layer, None)
                        ),
                    });
                    continue;
                } else if !(layer.mark == Mark::Bar && *o == Transform::Stack)
                    && !(layer.mark == Mark::Point && matches!(o, Transform::Dodge | Transform::Jitter))
                    && mark_takes_transform(&layer.mark, o) != TransformLegality::None
                    && super::positions::z_refusal_kind(&layer.mark) != DiagnosticKind::Illegal
                {
                    let o = transform_name(o);
                    // A spike stands at a point, where a summary is refused toward
                    // `bin`, so it is not offered there (ruled 2026-12-12).
                    let summarize = if layer.mark == Mark::Bar && !bar_is_spike(spec, table, layer) {
                        " To draw one bar for each cell instead, summarize the rows: \
                         `bar * sum` or `bar * mean`."
                    } else {
                        ""
                    };
                    // The way out drops the arrangement, and the split it arranges with
                    // it, or a facet keeps a sentence the cube refuses (ruled 2026-12-07,
                    // from the 0.6.5 test round, as the globe's pile says).
                    let split = [Channel::Color, Channel::Group, Channel::Pattern, Channel::Shape]
                        .into_iter()
                        .find_map(|ch| layer.encodings.get(&ch).map(|d| (ch, d.field.clone())));
                    let way = match split {
                        Some((ch, f)) => format!(
                            "Drop `* {o}` and `{}({f})`. To show each `{f}`, give it its own \
                             cube with `| facet({f})`, or its own frame with `play({f})`.",
                            channel_name(&ch)
                        ),
                        None => format!(
                            "Drop `* {o}`. To compare groups, give each its own cube with \
                             `| facet(<column>)`, or its own frame with `play(<column>)`."
                        ),
                    };
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Unsupported,
                        message: format!(
                            "gog: `{m} * {o}` in `space()` is valid grammar, but this engine \
                             does not draw it: `{o}` arranges the marks that share a slot on \
                             the page, and in the cube a slot is a cell of the floor seen at \
                             an angle. {way}{summarize}"
                        ),
                    });
                    continue;
                }
            }
            if layer.mark == Mark::Text {
                if let Some(t) = layer.transforms.iter().find(|t| matches!(t,
                    Transform::Bin | Transform::Count | Transform::Density | Transform::Proportion
                        | Transform::Sum | Transform::Mean | Transform::Median
                        | Transform::Max | Transform::Min | Transform::Quantile))
                {
                    let bars = side_by_side_in_cells(spec, data, li, std::slice::from_ref(t));
                    let t = transform_name(t);
                    let reads = crate::transform::has_reduction(&layer.transforms);
                    let column = if reads { " + z(<column>)" } else { "" };
                    // A split bar that draws neither way is not offered; the dot is.
                    let split = [Channel::Color, Channel::Group].iter()
                        .any(|ch| layer.encodings.contains_key(ch));
                    let bar = if bars.is_none() && split {
                        String::new()
                    } else {
                        let (dodge, beside) = bars.unwrap_or_default();
                        format!(", and `bar * {t}{dodge} + x(<a>) + y(<b>){column} + space()` \
                                 as a bar{beside}")
                    };
                    // No flat offer (ruled 2026-12-07): "drop `z()` and `space()`"
                    // left a `text * mean` whose measured column had no axis, and a
                    // `label` naming a column the mean replaces, so it was refused flat.
                    // The two forms offered here both draw in the cube, and both are
                    // whole sentences (ruled 2026-12-18): `bar * {t}` alone kept the
                    // reader's `label()`, which a bar refuses.
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Unsupported,
                        message: format!(
                            "gog: `{m} * {t}` in `space()` is valid grammar, but this engine \
                             does not draw it: in the cube a statistic summarizes the rows in \
                             each cell of the floor and draws the answer along `z`, and of \
                             the marks the cube draws, `bar`, `point`, `box` and `interval` \
                             read the floor that way. `point * {t} + x(<a>) + y(<b>){column} + \
                             space()` draws it as a dot in each cell{bar}."
                        ),
                    });
                    continue;
                }
            }
            // **A hatch on a solid in the cube** (2026-10-14, found walking channels
            // against spaces): `pattern(era)` on a cube's bar or box drew the legend's
            // swatches and every solid plain. The surface refuses the hatch for the
            // reason that holds here: a tile is a texture in screen space, and each
            // projected face is foreshortened differently, so one tile would read as
            // a different density on every face.
            // A spike is a line, not a solid, and `check_spike` says so.
            let table = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n));
            if matches!(layer.mark, Mark::Bar | Mark::Box)
                && (layer.encodings.contains_key(&Channel::Pattern) || layer.style.pattern.is_some())
                && !bar_is_spike(spec, table, layer)
            {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `pattern` textures a fill, and a `{m}` in `space()` is a solid \
                         whose faces the projection foreshortens differently, so one hatch \
                         tile would read as a different line spacing on every face: a texture \
                         that changes with the viewing angle, not with the data. To tell the \
                         groups apart in the cube, use `color(<column>)`."
                    ),
                });
                continue;
            }
            if layer.mark == Mark::Path && layer.transforms.contains(&Transform::Density) {
                if let Some(col) = z {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Illegal,
                        message: format!(
                            "gog: `path * density` draws contour lines of `x` against `y`, \
                             and `z({col})` names a column it never reads: a contour is a \
                             level of the estimate, not a height. Drop `z({col})` to draw \
                             the contours."
                        ),
                    });
                }
            }
        }
    }

    // A label for an axis that is not drawn. The mirror of the `space()`-with-no-`z`
    // case above, and reported for the same reason: `z_label` is an override for a
    // thing the plot does not have, so accepting it silently would be the §12 drop.
    // Guidance rather than a refusal — the plot is fine, the label is inert.
    if spec.z_axis.label.is_some() && !projects {
        out.push(Diagnostic {
            kind: DiagnosticKind::Assumption,
            message: "gog: `z_label()` names the third axis, but nothing is bound to `z`, \
                      so there is no third axis to label — the label is ignored. Add \
                      `z(<column>)`, or use `x_label()`/`y_label()` for the axes this \
                      plot has."
                .to_string(),
        });
    }

    // **A log `z` draws** (2026-11-12). It was refused here from M8a as unbuilt,
    // since a log `z` would have been scaled nowhere and placed on a linear cube
    // edge. The cube now takes the logarithm of the column and ticks its third
    // edge on the log scheme, as `x` and `y` do, so `scale = "log"` means the same
    // on every channel that measures (Law 2). What a log refuses on any axis, a
    // text column, a date or a value at or below zero, `legality::scales` says
    // for `z` as for the other two.
    //
    // A facet is *not* checked here. A cube crossed with a facet is one cube per
    // panel, each projected from its own rectangle, and the renderer has always
    // drawn it that way — see this section's header for why the refusal that used
    // to sit here was a stale gate rather than a missing feature.
}

// ---------------------------------------------------------------------------
// Polar — the plane bent into a circle
//
// `polar()` is asked for outright rather than triggered by a binding, because
// unlike `z` it adds no dimension: it re-reads the two the plot already has (`x`
// as the angle, `y` as the radius — Wilkinson §9.1.6). So the trigger is the
// atom, and what has to be checked is which marks the engine can draw once the
// plane is bent, plus the one contradiction the space cannot hold.
// ---------------------------------------------------------------------------

pub(super) fn check_polar(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    if !matches!(spec.coord, CoordSpace::Polar(_)) {
        return;
    }

    // A circle and a cube are two different spaces, and a plot sits in one. The
    // cylindrical coordinate that would hold both (Wilkinson §9.3.3) is not built,
    // so this is refused with direction rather than one of the two silently winning.
    if spec.axis_def(&Channel::Z).is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a plot is drawn in one coordinate space, and `polar()` with `z(...)` \
                      asks for two — a circle and a cube. Drop `z(...)` to keep the polar plot, \
                      or drop `polar()` to keep the 3-D one."
                .to_string(),
        });
    }

    for layer in &spec.layers {
        let mark = &layer.mark;
        // **A hexagonal mesh has no polar reading**, and this is `bin(tiling = )`'s
        // third refusal on the same one sentence: a tiling partitions a *plane*.
        // The first two are a one-dimensional bin (no plane to cut) and a
        // categorical axis (slots are an order, not a distance); this is the third
        // way a plane can fail to be there — bent into a circle, the cell a mesh
        // would tile is a **sector**, and a hexagon bent is not a hexagon. Its six
        // sides are equal only against a metric the space no longer has, since a
        // step in angle at the rim is a longer step than the same one at the
        // center, which is the defect `hex` exists to fix arriving from the other
        // side. `rect` survives because a rectangle bent is a sector and the mark
        // draws one.
        if let Some(tiling) = layer.bin.as_ref().and_then(|b| b.tiling.as_deref()) {
            if tiling != "rect" && TILINGS.contains(&tiling) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `bin(tiling = \"{tiling}\")` partitions a *plane*, and `polar()` \
                         bends the plane into a circle — where a cell is a sector, and a \
                         hexagon's six equal sides are equal against a distance the space no \
                         longer has (a step of angle is longer at the rim than at the center). \
                         Drop the tiling for `rect`, whose cells are the sectors a bent \
                         rectangle already is, or drop `polar()` to cut a flat plane."
                    ),
                });
            }
        }
        // `surface` is the only mark that reaches this and does not bend, and its
        // refusal is not a polar one: a sheet through three positions has no
        // reading in a space with two, which is the same sentence `check_surface`
        // gives for the plane and which names both routes into the cube. Saying it
        // twice helps nobody — the rule this loop already applies to `is_drawable`.
        //
        // Kept as a loop over the grid rather than deleted, for the reason
        // `is_drawable` is kept now that every mark draws: it is the forcing
        // function for the *next* mark, which will otherwise reach this space with
        // no message at all.
        if !is_drawable(mark)
            || matches!(mark, Mark::Surface)
            || mark_draws_in_space(mark, SpaceKind::Polar)
            || placed_by_the_graph(layer)
        {
            continue;
        }
        let m = mark_name(mark);
        // Direction toward the marks that *do* bend — never a bare "not supported"
        // (§12) — read off `mark_draws_in_space` rather than typed out. The typed
        // list had already gone stale twice in one day, `path` and then `rule` both
        // learning to bend while it still said "bar, point, line, area or text",
        // which is the same hand-written-list drift as `check_pattern`'s `_` arm.
        let drawn: Vec<String> = ALL_MARKS.iter()
            .filter(|m| mark_draws_in_space(m, SpaceKind::Polar))
            .map(|m| format!("`{}`", mark_name(m)))
            .collect();
        out.push(Diagnostic {
            kind: DiagnosticKind::Unsupported,
            message: format!(
                "gog: `{m}` in `polar()` is valid grammar, but this engine does not draw it. \
                 Drop `polar()` to draw it flat, or use {}.",
                or_list(&drawn)
            ),
        });
    }
}

// ---------------------------------------------------------------------------
// Nest — the panel packed with regions
//
// `nest()` is asked for outright, like `polar()` and for the same reason: it
// adds no dimension, it re-reads the ones the plot has. What it re-reads them
// *as* is the difference. Polar keeps both positions and bends them; nest keeps
// only the **measure**, turns it into an area, and spends the domain axis on the
// outer partition — so a plot in this space has no coordinate at all, and every
// refusal below is one consequence of that single fact (spec §15).
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Map — the sphere on the page (spec §15)
//
// **Every refusal here was a silent drop the moment the space started drawing**,
// and that is the lesson worth keeping rather than the list. While no mark stood
// in `map`, `check_coord` refused the whole space and nothing else had to be
// asked. Giving it four marks turned one gate into five questions, all of which
// the engine answered by drawing something wrong and saying nothing: a `bar` came
// out placed at a longitude with nothing to measure along, a bound `z` was
// ignored, a category was silently unplottable, Mercator quietly relocated
// anything past its cut, and `theme(ratio = )` fought the projection for the
// panel's shape.
//
// A space owes its refusals on the day it draws, not afterwards.
// ---------------------------------------------------------------------------

/// `group` on a `zone` says *these rows are one region*, which only a boundary
/// can mean. Every other source of a zone's sides — a category's slot, `bounds`,
/// `bin`, `density` — describes **one row's** rectangle, so there is nothing for a
/// grouping to gather and accepting it would be accepting a word that changes
/// nothing (§12).
///
/// This is what lets the rule table say `Can` for the pair without Law 2 being
/// bent: the table states the pair is legal, and the sentence that cannot read a
/// boundary refuses in its own words rather than the table quietly meaning two
/// different things in two places.
pub(super) fn check_zone_group(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    // The two geographic spaces read a boundary the same way: `group` names the
    // region each vertex belongs to, on the flattened sphere and on the sphere
    // itself alike.
    let in_map = matches!(spec.coord, CoordSpace::Map(_) | CoordSpace::Globe(_));
    for layer in &spec.layers {
        if layer.mark != Mark::Zone {
            continue;
        }
        let group = layer.encodings.get(&Channel::Group).map(|d| d.field.as_str());
        match (in_map, group) {
            // A boundary with nothing to say which rows belong to which region.
            // Refused rather than guessed at: one region per table would draw the
            // whole world as a single shape, which looks like a plot and is not one.
            // **A zone with a transform is a field of cells, not a boundary** (2026-10-14,
            // found walking transforms against spaces): `zone * bin + x(lon) + y(lat) +
            // map()` was told it lacked a `group`, which answers a question it never
            // asked.
            //
            // **And a field of cells draws on a map** (ruled 2026-12-04), **and on the
            // globe** (ruled 2026-12-05): `bin` and `density` cut the same cells of
            // longitude and latitude as on a flat plot, and the space bends each one as
            // it bends a border (`render::geo::cells_to_rings`, `Globe::clip_ring`). A
            // cut is the coordinates' and the same in every space; a cell's area and a
            // kernel's reach are the earth's (`transform::Surface`). What is left here
            // is a zone transform that cuts nothing, which has no cells to draw in
            // either space. The two answer in one set of words, the space's name aside.
            (true, None) if earth_refuses_chain(spec, layer) => {
                let first = &layer.transforms[0];
                let t = transform_name(first);
                let (word, on) = geo_names(spec);
                // The way to the summary the reader asked for, as `bar`'s is below.
                let summary = if crate::transform::has_reduction(std::slice::from_ref(first)) {
                    format!(", and `zone * bin * {t} + color(<column>)` measures the column there")
                } else {
                    String::new()
                };
                // The flat plot is offered only where it draws. Longitude and latitude
                // are numbers, so a tally of them is refused there too.
                let mut flat = spec.clone();
                flat.coord = CoordSpace::default();
                flat.layers = vec![layer.clone()];
                let flat = match trial_draws(&flat, data) {
                    true => format!(" To draw `zone * {t}` flat, drop `{word}()`."),
                    false => String::new(),
                };
                out.push(Diagnostic {
                    kind: DiagnosticKind::Unsupported,
                    message: format!(
                        "gog: `zone * {t}` on a `{word}()` is valid grammar, but this engine does \
                         not draw it: {on} a zone's sides come from a boundary, or from \
                         the cells `bin` and `density` cut from longitude and latitude, and \
                         `{t}` cuts none. `zone * bin + x(<lon>) + y(<lat>) + {word}()` counts \
                         the rows in each cell{summary}.{flat}"
                    ),
                });
            }
            // With a cut the cells draw, and a transform no zone takes is refused as one.
            (true, None) if !layer.transforms.is_empty() => {}
            (true, None) => {
                let (_, on) = geo_names(spec);
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: a `zone` {on} is a region bounded by a coastline, and \
                         nothing here says which rows are one region — a boundary arrives as \
                         many rows per shape, unlike every other zone, whose sides are its \
                         own row's. Add `group(<column>)` naming the region each vertex \
                         belongs to. To count the rows in cells of longitude and latitude \
                         instead, write `zone * bin`."
                    ),
                });
            }
            // The transforms named are the ones the grid requires of a zone, read off
            // `mark_takes_transform` as the grid is: typed out, the list named four of
            // the seven and left out `count`, `proportion`, `partition` and `flow`.
            // **Rings take a group** (ruled 2026-12-11): `zone * density(levels = )`
            // and `zone * contour` run the estimate once per group and fill each
            // group's bands, as `path` traces each group's lines and `surface` raises
            // each group's plateaus. The bands' sides come from the transform, so
            // the group says only whose rows they are.
            (false, Some(_)) if field_geometry(layer) == Some(FieldGeometry::Rings) => {}
            // **Cells do not**: each holds one measurement of one place, and the
            // groups' cells would lie on one grid. Named apart from the case below,
            // which lists `bin` and `density` among a zone's sources of sides and so
            // read as a contradiction on a layer that had one.
            (false, Some(g)) if cuts_into_cells(&layer.transforms) => {
                let chain = std::iter::once("zone")
                    .chain(layer.transforms.iter().map(transform_name))
                    .collect::<Vec<_>>().join(" * ");
                let levels = if layer.transforms.contains(&Transform::Density)
                    && !layer.transforms.contains(&Transform::Bin)
                {
                    format!(" `zone * density(levels = 6) + group({g})` fills each group's \
                             contour bands instead.")
                } else {
                    String::new()
                };
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{chain}` cuts the rows into cells, and each cell holds one \
                         measurement of one place, so `group({g})` cannot split it: each \
                         group's cells would lie on the same grid. To draw the cells once for \
                         each value of `{g}`, write `| facet({g})`.{levels}"
                    ),
                });
            }
            (false, Some(g)) => {
                let sides: Vec<&str> = USER_TRANSFORMS.iter()
                    .filter(|t| mark_takes_transform(&Mark::Zone, t) == TransformLegality::Required)
                    .map(transform_name)
                    .collect();
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `group({g})` gathers many rows into one region, and a `zone` here \
                         never takes its sides from a group of rows. They come from the slots \
                         a position owns (a category, a date, or numbers that are evenly \
                         spaced), or from one of the transforms that give a zone its sides: \
                         {}. Drop `group({g})`, or add `map()` or `globe()` if `{g}` names \
                         regions on a boundary.",
                        code_list(&sides)
                    ),
                });
            }
            // **Cells and a boundary are two sources of sides, and a zone takes one**
            // (ruled 2026-12-04). `zone * bin + group(g) + map()` drew a few filled
            // shapes from the rows read as vertices, under a note about rings that
            // never close, and exited 0. A cut takes each cell's sides from the rows'
            // own positions; `group` says the rows are the corners of regions. The
            // globe cuts cells too since 2026-12-05, so it answers here in the same
            // words.
            (true, Some(g)) if cuts_into_cells(&layer.transforms) =>
            {
                let chain = std::iter::once("zone")
                    .chain(layer.transforms.iter().map(transform_name))
                    .collect::<Vec<_>>().join(" * ");
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{chain}` cuts the rows into cells, and `group({g})` says the rows \
                         are the corners of regions on a boundary: a `zone` takes its sides \
                         from one of the two. Drop `group({g})` to draw the cells. To draw them \
                         once for each value of `{g}`, write `| facet({g})`. A boundary under the \
                         cells is a layer of its own, from the table that holds it."
                    ),
                });
            }
            // **A ring that never closes.** A boundary closes each ring on the vertex
            // it started from, and that closure is what divides a region's rows into
            // rings — so an unclosed one silently merges two shapes into a shape that
            // is neither. Reported rather than drawn quietly, and reported rather than
            // dropped, since the region is still mostly right.
            (true, Some(g)) => {
                let Some(df) = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n))
                else { continue };
                let (Some(xf), Some(yf)) = (spec.axis_def(&Channel::X), spec.axis_def(&Channel::Y))
                else { continue };
                let (Some(vx), Some(vy), Some(gs)) =
                    (df.float_col(xf.field.as_str()), df.float_col(yf.field.as_str()), df.str_col(g))
                else { continue };
                let n = vx.len().min(vy.len()).min(gs.len());
                // Divided by the renderer's own rule, so the count is of the regions it
                // had to guess at (`render::geo::rings`).
                let mut open = 0usize;
                let mut start = 0usize;
                for i in 0..=n {
                    if i < n && (i == start || gs[i] == gs[start]) {
                        continue;
                    }
                    let at: Vec<(f64, f64)> = (start..i).map(|r| (vx[r], vy[r]))
                        .filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
                    if !crate::render::geo::rings(&at).1 {
                        open += 1;
                    }
                    start = i;
                }
                if open > 0 {
                    out.push(Diagnostic {
                        kind: DiagnosticKind::Assumption,
                        message: format!(
                            "gog: {open} region(s) end with a ring that never returns to where \
                             it started, so where one ring stops and the next begins had to be \
                             guessed. A boundary repeats each ring's first point as its last. \
                             Close the rings in `{g}`, or expect an island to be joined to the \
                             mainland."
                        ),
                    });
                }
            }
            (false, None) => {}
        }
    }
}

/// **`text + group(country)` on a map or a globe writes one label for each region**
/// (ruled 2026-12-23; `PlotSpec::names_regions`), so its rows must be outlines, and each
/// outline must hold one label. Refused where neither is so: a table with one row for
/// each country has its labels placed already, and a column that changes along an
/// outline has no one value to write inside it.
pub(super) fn check_region_names(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    for layer in &spec.layers {
        let Some(g) = spec.names_regions(layer) else { continue };
        let Some(df) = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n)) else { continue };
        let at = |c: Channel| spec.position_for(layer, &c).and_then(|d| df.float_col(&d.field));
        let (Some(xs), Some(ys), Some(gs)) = (at(Channel::X), at(Channel::Y), df.str_col(g)) else { continue };
        let n = xs.len().min(ys.len()).min(gs.len());
        let runs = {
            let mut runs: Vec<(usize, usize)> = Vec::new();
            for i in 0..n {
                match runs.last_mut() {
                    Some(r) if gs[r.0] == gs[i] => r.1 = i + 1,
                    _ => runs.push((i, i + 1)),
                }
            }
            runs
        };
        let outline = |&(a, b): &(usize, usize)| {
            let at: Vec<(f64, f64)> = (a..b).map(|r| (xs[r], ys[r]))
                .filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
            let (rings, _) = crate::render::geo::rings(&at);
            rings.iter().any(|&(i, j)| j >= i + 3 && at[i] == at[j])
        };
        if n > 0 && !runs.iter().any(outline) {
            let (word, _) = geo_names(spec);
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `text + group({g})` on a `{word}()` writes one label inside each region, \
                     and the rows of `{g}` here are not the outline of one: an outline is a \
                     row for each corner, and repeats its first corner as its last. Drop \
                     `group({g})` to write a label at every row, or name the regions from \
                     the table that holds their outlines."
                ),
            });
            continue;
        }
        for (channel, def) in &layer.encodings {
            if matches!(channel, Channel::X | Channel::Y | Channel::Group | Channel::Play) {
                continue;
            }
            let same = |a: usize, b: usize| match (df.str_col(&def.field), df.float_col(&def.field)) {
                (Some(c), _) => c.get(a) == c.get(b),
                (None, Some(c)) => c[a] == c[b] || (c[a].is_nan() && c[b].is_nan()),
                (None, None) => true,
            };
            let split = runs.iter().find(|&&(a, b)| (a + 1..b).any(|r| !same(a, r)
                && !frame_changes(spec, layer, df, a, r)));
            if let Some(&(a, _)) = split {
                let c = channel_name(channel);
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `text + group({g})` writes one label inside each region, and \
                         `{field}` changes along the outline of `{region}`, so `{c}({field})` \
                         has no one value there. Map a column that holds one value for each \
                         `{g}`, or drop `group({g})` to write a label at every row.",
                        field = def.field, region = gs[a],
                    ),
                });
                break;
            }
        }
    }
}

/// Whether two rows of a table are drawn in different panels or at different moments.
fn frame_changes(spec: &PlotSpec, layer: &Layer, df: &DataFrame, a: usize, b: usize) -> bool {
    let facets = spec.facet.iter().flat_map(|f| f.col.iter().chain(f.row.iter()));
    facets.chain(layer.encodings.get(&Channel::Play).map(|d| &d.field)).any(|f| {
        df.str_col(f).is_some_and(|c| c.get(a) != c.get(b))
            || df.float_col(f).is_some_and(|c| c.get(a) != c.get(b))
    })
}

/// Does this chain cut the plane into cells of its own, from the rows' positions?
/// A `bin` or a `density` does, whether the cells then hold a tally or a summary
/// of a named column (`zone * bin * mean`). The layouts place their rectangles
/// themselves, and a summary alone (`zone * mean + group(country)`) fills a region
/// the boundary already drew, so neither counts.
/// **Is this layer's chain the earth's to refuse?** (ruled 2026-12-22) A `zone` on
/// a map or a globe, and a globe's spike, stand in a cell that `bin` or `density`
/// cut, or at a place the table gives. Any other transform leaves them nowhere to
/// stand, whatever its columns hold, so that is the one thing worth saying.
///
/// The checks of the plane ran as well and spoke first: `zone * count + x(lon) +
/// y(lat) + map()` was told that a number owns no cell, then that a map draws no
/// `count`, and the summaries were told to put a category on both positions, which
/// a map refuses. They stand down where this answers ([`check_zone_group`],
/// [`check_globe`]).
///
/// A transform the mark takes in no space is the mark's to refuse, so it is not
/// answered here: `zone * smooth` on a map was called valid grammar.
pub(super) fn earth_refuses_chain(spec: &PlotSpec, layer: &Layer) -> bool {
    let stands = match (&spec.coord, &layer.mark) {
        (CoordSpace::Map(_) | CoordSpace::Globe(_), Mark::Zone) =>
            !layer.encodings.contains_key(&Channel::Group),
        (CoordSpace::Globe(_), Mark::Bar) => true,
        _ => false,
    };
    stands && !layer.transforms.is_empty() && !cuts_into_cells(&layer.transforms)
        && layer.transforms.iter().all(|t| mark_takes_transform(&layer.mark, t) != TransformLegality::None)
}

/// The geographic space's word and the phrase a sentence places a zone in: the
/// map and the globe refuse in one set of words, and only these differ.
fn geo_names(spec: &PlotSpec) -> (&'static str, &'static str) {
    match spec.coord {
        CoordSpace::Globe(_) => ("globe", "on the globe"),
        _ => ("map", "on a map"),
    }
}

pub(super) fn cuts_into_cells(transforms: &[Transform]) -> bool {
    transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Density))
        && !transforms.iter().any(|t| matches!(t,
            Transform::Partition | Transform::Flow | Transform::Layout | Transform::Cluster))
}

// ---------------------------------------------------------------------------
// Globe — the sphere viewed, and the refusals it owes on the day it draws
//
// `map`'s fact decides this space too: longitude and latitude spend both
// positions on the place, so the column is `map`'s. What differs is that the
// column is being built out mark by mark, so a blank is one of two different
// sentences — a mark `map` draws is *owed* here (designed, not drawn yet),
// while a mark that measures along an axis is *ruled out* for `map`'s one
// reason. The split is derived from the rule table rather than typed, so it
// shrinks by itself as the owed marks land and cannot go stale in between.
// ---------------------------------------------------------------------------

pub(super) fn check_globe(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    let CoordSpace::Globe(view) = &spec.coord else { return };
    check_measure_on_a_place(out, spec, "globe");
    // **A spike has no fill and no slot** (2026-10-14, found walking channels and
    // settings against spaces): a globe's bar is drawn as a line standing out from
    // the sphere, so `pattern(continent)` drew the legend's swatches and plain
    // spikes, and `style(border_color =, border_size =, gap =)` changed nothing.
    // Asked by `check_spike` since 2026-12-12, which the cube's spike shares, and
    // which also lets `size` set or map the spike's width.
    for layer in &spec.layers {
        let table = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n));
        check_spike(out, spec, table, layer);
    }

    // **`z` here is the radius, and `bar` is what reads it** — a spike standing
    // at its place, measuring outward from the surface: the cube's own `z`
    // reading transplanted onto the one direction the sphere has that its
    // flattening does not. (Wilkinson's §9.3.1, one sentence past the constant
    // radius the earlier ruling cited: spherical coordinates with a varying
    // radius are for "bundles of vectors at a common origin".) Bound with no
    // bar to read it, `z` would be accepted and ignored — the drop §12
    // forbids — so that is refused with both readers named.
    let has_bar = spec.layers.iter().any(|l| l.mark == Mark::Bar);
    if spec.axis_def(&Channel::Z).is_some() && !has_bar {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `z(...)` on a globe is the radius, and only a `bar` reads it — a \
                      spike drawn at its place, measuring outward from the surface. Add a \
                      `bar` layer to raise spikes, drop `z(...)` to keep the marks drawn on \
                      the sphere, or drop `globe()` for the cube, where every position mark \
                      reads `z`."
                .to_string(),
        });
    }

    // A `bar` here is the spike, and a spike needs its measure named: a column on
    // `z`, or the measure a cut makes for it.
    //
    // **A cut on the globe is the map's cut, and a spike stands in each cell**
    // (ruled 2026-12-05). `bar * bin` cuts the same cells of longitude and latitude
    // as `zone * bin` does on a map, and raises one spike at each cell's center,
    // measuring the count, or `* density` per area of the earth, or a summary of
    // the column on `z` (`bar * bin * mean`). The cube's 3-D histogram, on the one
    // direction the sphere has to spare. A transform that cuts nothing has no cell
    // to stand in.
    //
    // **A spike is one line, so it holds one measure** (ruled 2026-12-05). The cube
    // piles the groups of a cell into one bar with `* stack`. Spikes stacked by
    // depth were drawn from the side, turned, tilted and zoomed, and in none of
    // those views could the pieces be told apart: a line 2.5 pixels wide has no
    // room for a color change to read. So a split and a pile are both refused
    // here, toward the two forms that draw each group whole: a globe for each, or
    // a frame for each.
    for layer in &spec.layers {
        if layer.mark != Mark::Bar {
            continue;
        }
        let hex = layer.bin.as_ref().and_then(|b| b.tiling.as_deref()) == Some("hex");
        let piled = layer.transforms.iter().find(|t| matches!(t, Transform::Stack | Transform::Dodge));
        let table = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n));
        let split = split_fields_of(layer).into_iter()
            .find(|f| table.is_some_and(|df| df.str_col(f).is_some()));
        if hex {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: "gog: `bin(tiling = \"hex\")` on a `globe()` is valid grammar, but this \
                          engine does not draw it: a hexagon cut from degrees of longitude and \
                          latitude follows no line of the earth, and the earth's own hexagons \
                          come from a geodesic grid, which is not built. Drop `tiling` to cut \
                          the globe into cells of longitude and latitude, or drop `globe()` to \
                          draw the hexagons flat."
                    .to_string(),
            });
        } else if let Some(t) = piled {
            let t = transform_name(t);
            let each = split.map_or_else(|| "<column>".to_string(), str::to_string);
            let chain = std::iter::once("bar")
                .chain(layer.transforms.iter().map(transform_name))
                .collect::<Vec<_>>().join(" * ");
            // The split goes with the pile (ruled 2026-12-07): a spike split by
            // a column is refused too, so "drop the pile" alone led to a second
            // refusal. The channel is named as the reader wrote it.
            let drop = match split.and_then(|f| {
                [Channel::Color, Channel::Group, Channel::Pattern, Channel::Shape]
                    .into_iter()
                    .find(|ch| layer.encodings.get(ch).is_some_and(|d| d.field == f))
            }) {
                Some(ch) => format!("Drop `* {t}` and `{}({each})`", channel_name(&ch)),
                None => format!("Drop `* {t}`"),
            };
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{chain}` on a `globe()` would cut each spike into the groups' \
                     pieces, and a spike is a line too thin to show its pieces separately. \
                     {drop}. To show each `{each}`, give it its own globe with \
                     `| facet({each})`, or its own frame with `play({each})`."
                ),
            });
        } else if earth_refuses_chain(spec, layer) {
            let first = &layer.transforms[0];
            let t = transform_name(first);
            // A summary is offered its own cut; any other transform is not, since
            // `bar * bin * smooth` is refused too and a direction must draw.
            let summary = if crate::transform::has_reduction(std::slice::from_ref(first)) {
                format!(", and `bar * bin * {t} + z(<column>)` measures the column there")
            } else {
                String::new()
            };
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: format!(
                    "gog: `bar * {t}` on a `globe()` is valid grammar, but this engine does \
                     not draw it: a spike on the globe stands at a row's place, or in a cell \
                     that `bin` cuts from longitude and latitude, and `{t}` cuts none. \
                     `bar * bin + x(<lon>) + y(<lat>)` raises a spike for the rows in each \
                     cell{summary}."
                ),
            });
        } else if let (true, Some(g)) = (!layer.transforms.is_empty(), split) {
            let chain = std::iter::once("bar")
                .chain(layer.transforms.iter().map(transform_name))
                .collect::<Vec<_>>().join(" * ");
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{chain}` on a `globe()` raises one spike in each cell, and \
                     `{g}` would split it into a spike for each value, all on one line, \
                     where the longest hides the rest. To show each `{g}`, give it its own \
                     globe with `| facet({g})`, or its own frame with `play({g})`."
                ),
            });
        } else if layer.transforms.is_empty() && spec.axis_def(&Channel::Z).is_none() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: "gog: a `bar` on the globe is drawn at its place and measures along \
                          the radius — the one axis the sphere has to spare — and nothing \
                          names its measure. Bind `z(<column>)` to raise a spike per row, or \
                          carry the quantity on `point + size(<column>)`."
                    .to_string(),
            });
        }
    }

    // A spike measures straight from the surface to its value against the
    // fitted top, so a globe has no axis on `z` to bound, tick or free.
    // **Its scale is another matter** (ruled 2026-12-06, reversing 2026-08-17's
    // "`z` takes no `scale`"): a power scale says how a value becomes a length,
    // which needs no drawn axis, and the cube and a flat plot already read the
    // same binding. The surface stands for zero, and zero to a positive power
    // is zero, so every spike keeps its foot. A log scale has no zero to stand
    // there, and a date or a category is not a length, so those are refused
    // with the power scale named. The log refusal offers no column of
    // logarithms: bound to a spike, it puts zero at a value of 1, and the
    // spikes of a population all come out within a factor of two.
    if let Some(def) = spec.axis_def(&Channel::Z) {
        let axis_part = if def.limits.is_some() {
            Some("limits")
        } else if def.tick_count.is_some() {
            Some("tick_count")
        } else if def.ticks.is_some() {
            Some("ticks")
        } else if def.free {
            Some("free")
        } else {
            None
        };
        // A date column is read as time with no `scale` written (ruled
        // 2026-12-06), so the refusal of `scale = "time"` asks the column as
        // well as the binding: unasked, a date drew a spike as long as its days
        // since 1970.
        let holds_dates = def.scale.is_none()
            && spec.layers.iter().filter(|l| l.mark == Mark::Bar).any(|l| {
                let field = l.encodings.get(&Channel::Z).map_or(&def.field, |d| &d.field);
                l.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n))
                    .is_some_and(|df| df.time_unit(field).is_some())
            });
        let message = match (def.scale.as_ref(), axis_part) {
            _ if holds_dates => Some(format!(
                "gog: `z({})` holds dates, and a date cannot shape a spike on the globe: \
                 a spike's length is a quantity measured from the surface, and a date is \
                 not one. Bind a number to `z`. A spike takes the default scale, or \
                 `scale = \"power\"` with an `exponent`.",
                def.field
            )),
            (Some(ScaleType::Log), _) => Some(
                "gog: `z(<column>, scale = \"log\")` cannot shape a spike on the globe: a \
                 spike measures from the surface, which stands for zero, and a log scale has \
                 no zero. Set `scale = \"power\"` with an `exponent` instead: `exponent = 0.5` \
                 is the square root."
                    .to_string(),
            ),
            (Some(s @ (ScaleType::Time | ScaleType::Category)), _) => {
                let (name, what) = if *s == ScaleType::Time {
                    ("time", "a date")
                } else {
                    ("category", "a category")
                };
                Some(format!(
                    "gog: `z(<column>, scale = \"{name}\")` cannot shape a spike on the \
                     globe: a spike's length is a quantity measured from the surface, and \
                     {what} is not one. Bind a number to `z`. A spike takes the default \
                     scale, or `scale = \"power\"` with an `exponent`."
                ))
            }
            (_, Some(param)) => Some(format!(
                "gog: `z(<column>, {param} = )` shapes an axis, and a `globe()` plot draws \
                 none — a spike measures straight from the surface to its value against \
                 the fitted top. Leave `{param}` out. To change how a value becomes a \
                 spike's length, set `scale = \"power\"` with an `exponent`: \
                 `exponent = 0.5` is the square root."
            )),
            _ => None,
        };
        if let Some(message) = message {
            out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
        }
    }

    // **`tilt` is a latitude, and latitude has ends** — `check_space`'s
    // elevation ruling, one space over, with the same asymmetry: `turn` is a
    // longitude and wraps at any value, so only `tilt` refuses.
    let t = view.tilt;
    if !t.is_finite() || t.abs() > 90.0 {
        let nearest = if t.is_finite() {
            t.clamp(-90.0, 90.0)
        } else {
            crate::ir::GlobeView::default().tilt
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `globe(tilt = {t})` is outside -90 to 90, which is where a latitude \
                 lives. At 90 the view faces straight down on the north pole and at -90 on \
                 the south; there is no place past either. Use `globe(tilt = {nearest})` for \
                 the nearest view, or `globe(turn = )` to swing around the earth instead — a \
                 longitude wraps and a latitude does not."
            ),
        });
    }

    // The marks, split by the rule table: owed (map draws it, this space not
    // yet) against ruled out (it measures along an axis neither space has).
    for layer in &spec.layers {
        let mark = &layer.mark;
        if !is_drawable(mark) || mark_draws_in_space(mark, SpaceKind::Globe)
            || placed_by_the_graph(layer)
        {
            continue;
        }
        let m = mark_name(mark);
        let drawn: Vec<String> = ALL_MARKS
            .iter()
            .filter(|m| mark_draws_in_space(m, SpaceKind::Globe))
            .map(|m| format!("`{}`", mark_name(m)))
            .collect();
        // The first branch is valid grammar the engine does not draw; the second is
        // the space's own rule, the map's, and Illegal (2026-09-29).
        let (kind, message) = if mark_draws_in_space(mark, SpaceKind::Map) {
            // Designed and owed: the spec's staged build order, said honestly
            // rather than worn as a ruling.
            (DiagnosticKind::Unsupported, format!(
                "gog: `{m}` on `globe()` is valid grammar, but this engine does not draw it. \
                 Use {}, drop `globe()` to draw `{m}` flat, or use `map()`, which draws it on \
                 the flattened sphere.",
                or_list(&drawn)
            ))
        } else {
            (DiagnosticKind::Illegal, format!(
                "gog: `{m}` measures along an axis, and a `globe()` plot has none to spare — \
                 longitude and latitude use both. Drop `globe()` to draw `{m}` flat, or use \
                 {}. To carry a quantity on the globe, put it on a channel that is not a \
                 position: `point + size(<column>)` sizes each place by it, and \
                 `color(<column>)` shades it.",
                or_list(&drawn)
            ))
        };
        out.push(Diagnostic { kind, message });
    }

    // A place is two numbers — the column-type question is legality's, the
    // ruling the binned-category bug settled, and `check_map`'s own check one
    // space over.
    for (channel, axis) in [(Channel::X, "x"), (Channel::Y, "y")] {
        let Some(def) = spec.axis_def(&channel) else { continue };
        let field = def.field.as_str();
        let categorical = spec
            .layers
            .iter()
            .filter_map(|l| l.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n)))
            .any(|df| df.float_col(field).is_none() && df.str_col(field).is_some());
        if categorical {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{axis}({field})` is a category, and a `globe()` position is a \
                     place — `x` is longitude and `y` is latitude, both in degrees. A \
                     category has neither. Give the globe the coordinates and put `{field}` \
                     on a channel that decodes it: `color({field})`."
                ),
            });
        }
    }

    // **A globe draws no axes, so nothing may shape or name one.** Accepting an
    // axis parameter here and ignoring it would be the silent drop §12 forbids —
    // degrees are already placed on the sphere, and what is *seen* is chosen by
    // the view, not by a domain.
    for (channel, axis) in [(Channel::X, "x"), (Channel::Y, "y")] {
        let Some(def) = spec.axis_def(&channel) else { continue };
        let param = if def.limits.is_some() {
            Some("limits")
        } else if def.scale.is_some() {
            Some("scale")
        } else if def.tick_count.is_some() {
            Some("tick_count")
        } else if def.ticks.is_some() {
            Some("ticks")
        } else if def.free {
            Some("free")
        } else {
            None
        };
        if let Some(param) = param {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{axis}(<column>, {param} = )` shapes an axis, and a `globe()` plot \
                     draws none — a position here is a place on the sphere, already in \
                     degrees. Drop `{param}`; the view chooses what is seen: `globe(turn =, \
                     tilt = )` faces a place, and looking closer is a zoom, which is a view."
                ),
            });
        }
    }
    if spec.x_axis.label.is_some() || spec.y_axis.label.is_some()
        || spec.z_axis.label.is_some()
    {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: an axis label names an axis, and a `globe()` plot draws none — a \
                      sphere has no straight side to write one along, and the graticule is the \
                      reference instead. Drop it; `title()` still names the plot."
                .to_string(),
        });
    }

    // **`zone` on the sphere takes its sides from a boundary, or from the cells a
    // cut makes** (ruled 2026-12-05, the map's ruling of 2026-12-04 carried to the
    // sphere). `zone * bin` and `zone * density` cut the same cells of longitude and
    // latitude as on a flat plot and on a map, and the globe bends each edge onto
    // the sphere as it bends a coastline (`Globe::clip_ring`). A cell's area and a
    // kernel's reach are the earth's (`transform::Surface`). The rest is the map's
    // and answered with it, in `check_zone_group`; only the hexagon is said here,
    // since the map says its own in `check_map`.
    for layer in &spec.layers {
        if layer.mark == Mark::Zone
            && layer.bin.as_ref().and_then(|b| b.tiling.as_deref()) == Some("hex")
        {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: "gog: `bin(tiling = \"hex\")` on a `globe()` is valid grammar, but this \
                          engine does not draw it: a hexagon cut from degrees of longitude and \
                          latitude follows no line of the earth, and the earth's own hexagons \
                          come from a geodesic grid, which is not built. Drop `tiling` to cut \
                          the globe into cells of longitude and latitude, or drop `globe()` to \
                          draw the hexagons flat."
                    .to_string(),
            });
        }
    }

    // The rug stands its ticks on an axis edge, and a globe has no axes — a
    // rule's reading here is the whole meridian or parallel. Refused rather
    // than drawn whole in silence, since the sentence asked for something
    // shorter than what it would get.
    for layer in &spec.layers {
        let reach = layer.style.reach.as_deref();
        if let (Mark::Rule, Some(r @ ("edge" | "far_edge"))) = (&layer.mark, reach) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `style(reach = \"{r}\")` draws a rule's ticks on an axis \
                     edge, and a `globe()` plot has no axes — a rule here is the whole \
                     meridian or parallel it holds. Drop `reach` to draw it whole, or \
                     drop `globe()` for the flat rug."
                ),
            });
        }
    }

    check_latitude(out, spec, data, "globe");
    check_longitude(out, spec, data, "globe");
}

/// **A latitude beyond ±90 is no place on the earth, on a map or on a globe**
/// (ruled 2026-12-05). `map()` drew such a row with no word, and `globe()` said
/// the rows were left undrawn while it drew them. Both now refuse, in the same
/// words, because the value is never a place: it is a column in meters from a
/// projected map, or longitude bound to `y`. The first value is named, since
/// 3900000 says "meters" where a count of rows cannot. Each layer's own table and
/// `y` column is read once, however many layers share it. Longitude is not
/// checked: 0 to 360 is a common way to write it, and 190 is -170 on the sphere.
fn check_latitude(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
    space: &str,
) {
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for layer in &spec.layers {
        let Some(table) = layer.data.as_deref().or(spec.data.as_deref()) else { continue };
        let Some(def) = layer.encodings.get(&Channel::Y).or_else(|| spec.position(&Channel::Y))
        else {
            continue;
        };
        let field = def.field.as_str();
        if seen.contains(&(table, field)) {
            continue;
        }
        seen.push((table, field));
        let Some(col) = data.get(table).and_then(|df| df.float_col(field)) else { continue };
        let mut beyond = col.iter().copied().filter(|v| v.is_finite() && v.abs() > 90.0);
        let Some(first) = beyond.next() else { continue };
        let n = 1 + beyond.count();
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: on a `{space}()` plot `y` is latitude, which runs from -90 at the South \
                 Pole to 90 at the North Pole. `{field}` is beyond that in {n} row(s) of \
                 `{table}` (the first is {first}), and no place on the earth is there. If \
                 longitude is bound to `y`, swap `x` and `y`; if `{field}` holds meters from a \
                 projected map, convert the table to longitude and latitude in degrees first. \
                 If `{field}` is not a place, drop `{space}()`."
            ),
        });
    }
}

/// **A longitude beyond a whole turn is no place on the earth either** (ruled
/// 2026-12-16). Latitude is checked above and longitude was left alone, so
/// `point + x(gdp) + y(life) + map()` drew nothing and blamed the plot's height
/// ("the panel would be 1 px tall"), and `globe()` drew `gdp` as a longitude
/// wound many times around the sphere. The bound is a whole turn either way,
/// not 180: 0 to 360 is a common way to write longitude, and a track that crosses
/// the date line may run on past -180 or 180, so only a value no convention
/// writes is refused. Each layer's own table and `x` column is read once, as
/// `check_latitude` reads `y`.
fn check_longitude(
    out: &mut Vec<Diagnostic>,
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
    space: &str,
) {
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for layer in &spec.layers {
        let Some(table) = layer.data.as_deref().or(spec.data.as_deref()) else { continue };
        let Some(def) = layer.encodings.get(&Channel::X).or_else(|| spec.position(&Channel::X))
        else {
            continue;
        };
        let field = def.field.as_str();
        if seen.contains(&(table, field)) {
            continue;
        }
        seen.push((table, field));
        let Some(col) = data.get(table).and_then(|df| df.float_col(field)) else { continue };
        let mut beyond = col.iter().copied().filter(|v| v.is_finite() && v.abs() > 360.0);
        let Some(first) = beyond.next() else { continue };
        let n = 1 + beyond.count();
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: on a `{space}()` plot `x` is longitude, which goes once around the \
                 earth, from -180 to 180 or from 0 to 360. `{field}` is beyond a whole turn \
                 in {n} row(s) of `{table}` (the first is {first}), and no place on the earth \
                 is written that way. If `{field}` holds meters from a projected map, convert \
                 the table to longitude and latitude in degrees first. If `{field}` is not \
                 a place, drop `{space}()`."
            ),
        });
    }
}

/// **A count is not a latitude** (2026-10-14, found walking transforms against
/// spaces). On a map or a globe both positions are the place, so a point or a label
/// whose transform writes its own measurement put it on latitude: `point * count +
/// x(lon) + map()` drew each longitude's count of rows as degrees north, on a panel
/// a few degrees tall, and `globe()` the same near the equator. `cumulative` is
/// refused here for the same reason in its own words. A reduction keeps the column's
/// own degrees, and `path * density` writes a contour level rather than a position,
/// so both still draw.
fn check_measure_on_a_place(out: &mut Vec<Diagnostic>, spec: &PlotSpec, space: &str) {
    for layer in &spec.layers {
        if !matches!(layer.mark, Mark::Point | Mark::Text)
            || !synthesizes_measure(&layer.mark, &layer.transforms)
        {
            continue;
        }
        let m = mark_name(&layer.mark);
        let chain = std::iter::once(m).chain(layer.transforms.iter().map(transform_name))
            .collect::<Vec<_>>().join(" * ");
        // A map draws the rows' cells since 2026-12-04, so it offers them first.
        let gather = if space == "map" {
            "`zone * bin + x(<lon>) + y(<lat>) + map()` counts the rows in each cell of the \
             map, and `path * density` draws where they gather as contour lines"
                .to_string()
        } else {
            format!("`path * density + x(<lon>) + y(<lat>) + {space}()` draws it as contour lines")
        };
        // Flat, the measurement takes `y`, so the latitude bound there goes too
        // (ruled 2026-12-07): "drop the space" alone kept a `y` the flat chain
        // refuses as a column it never reads.
        let flat = match spec.position_for(layer, &Channel::Y) {
            Some(d) => format!("Drop `{space}()` and `y({})`", d.field),
            None => format!("Drop `{space}()`"),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{chain}` writes its own measurement on a position, and a `{space}()` \
                 plot spends both positions on the place: `x` is longitude and `y` is \
                 latitude, so the measurement would be drawn as degrees. {flat} to draw \
                 `{chain}` flat. To show where rows gather on the {space}, {gather}."
            ),
        });
    }
}

pub(super) fn check_map(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    let CoordSpace::Map(view) = &spec.coord else { return };
    check_measure_on_a_place(out, spec, "map");
    check_latitude(out, spec, data, "map");
    check_longitude(out, spec, data, "map");

    // **A map and a cube are two spaces, and a plot is drawn in one** —
    // `check_polar`'s ruling and `check_nest`'s, restated because the reason is
    // the same and not a shared implementation. Longitude and latitude have
    // already spent both positions; a third is not a deeper map, it is a
    // different one.
    if spec.axis_def(&Channel::Z).is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a plot is drawn in one coordinate space, and `map()` with `z(...)` \
                      asks for two — a map and a cube. Drop `z(...)` to keep the map, or drop \
                      `map()` to keep the 3-D plot. To carry a third number on a map, put it \
                      on a channel that is not a position: `size(<column>)` or \
                      `color(<column>)`."
                .to_string(),
        });
    }

    // **Both positions are spent on the place**, so a mark that measures along an
    // axis has none left. The direction is the one cartography already uses: the
    // quantity moves to a refining channel, which is the proportional-symbol map.
    for layer in &spec.layers {
        let mark = &layer.mark;
        if !is_drawable(mark) || mark_draws_in_space(mark, SpaceKind::Map)
            || placed_by_the_graph(layer)
        {
            continue;
        }
        let m = mark_name(mark);
        let drawn: Vec<String> = ALL_MARKS
            .iter()
            .filter(|m| mark_draws_in_space(m, SpaceKind::Map))
            .map(|m| format!("`{}`", mark_name(m)))
            .collect();
        // `zone` used to be answered here separately, as *owed* rather than ruled
        // out. It draws now — the choropleth, its sides supplied by a boundary — so
        // the branch went with it and every mark left in this loop is refused for
        // the one reason.
        let why = format!(
            "`{m}` measures along an axis, and a `map()` plot has none to spare — \
             longitude and latitude use both"
        );
        // A rule of the space, Illegal since 2026-09-29: both positions are the
        // place, so a mark that measures along one has nothing to measure on.
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: {why}. Drop `map()` to draw `{m}` flat, or use {}. To carry a quantity \
                 on a map, put it on a channel that is not a position: \
                 `point + size(<column>)` sizes each place by it, and `color(<column>)` \
                 shades it.",
                or_list(&drawn)
            ),
        });
    }

    // **The panel's shape belongs to the projection here.** Refused rather than
    // silently overridden: the renderer takes the panel's proportions from the
    // projected extent whatever this says, so accepting the setting would mean
    // accepting a number and ignoring it, which is the one thing §12 forbids.
    if spec.theme.ratio.is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `theme(ratio = )` shapes a panel, and a `map()` panel is shaped by \
                      the projection — an equal-area map stretched to fit a box is no longer \
                      equal-area, though it still looks like a map. Drop it. To change how much \
                      room the plot takes, use `theme(width =, height =)`."
                .to_string(),
        });
    }
    // The same fact for the panel's two sizes (ruled 2026-12-21): one of them
    // sizes the map, and the projection gives the other.
    if spec.theme.panel_width.is_some() && spec.theme.panel_height.is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a `map()` panel is shaped by the projection, so it takes one of \
                      `theme(panel_width = )` and `theme(panel_height = )`, and the projection \
                      gives the other. Keep one."
                .to_string(),
        });
    }

    // **A hexagon cut in degrees is no hexagon on the earth** (ruled 2026-12-04).
    // A rectangle cut in degrees is still a cell of the earth, bounded by two
    // parallels and two meridians, and the projection bends it as it bends a
    // border. Hexagons in degrees follow no line of the earth, and they do not
    // cover equal ground either. The sphere's own honeycomb is a geodesic grid,
    // which is not built, so the tiling is refused rather than drawn as hexagons
    // of the plane of degrees.
    for layer in &spec.layers {
        if layer.mark == Mark::Zone
            && layer.bin.as_ref().and_then(|b| b.tiling.as_deref()) == Some("hex")
        {
            out.push(Diagnostic {
                kind: DiagnosticKind::Unsupported,
                message: "gog: `bin(tiling = \"hex\")` on a `map()` is valid grammar, but this \
                          engine does not draw it: a hexagon cut from degrees of longitude and \
                          latitude follows no line of the earth, and the earth's own hexagons \
                          come from a geodesic grid, which is not built. Drop `tiling` to cut \
                          the map into cells of longitude and latitude, or drop `map()` to \
                          draw the hexagons flat."
                    .to_string(),
            });
        }
    }

    // **A map's positions are degrees on the earth, so nothing may warp them**
    // (ruled 2026-12-04). The projection decides how degrees are spaced; a log
    // scale on top of it placed 10° where 1° belongs under an axis still reading
    // degrees, with no word said. The globe refuses the same parameter for the
    // same reason. Stated `limits` stay: they choose which degrees the panel
    // shows, which moves nothing. A cut on a map is made in the degrees the rows
    // hold, so a warped axis would also have cut the cells in warped degrees.
    for (channel, axis) in [(Channel::X, "x"), (Channel::Y, "y")] {
        let Some(def) = spec.axis_def(&channel) else { continue };
        if def.scale.is_some() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{axis}(<column>, scale = )` warps an axis, and a `map()` position \
                     is a place on the earth, in degrees: a log scale would draw 10° where 1° \
                     belongs. Drop `scale`; the projection decides how the degrees are \
                     spaced, through `map(preserve = \"area\")` or `map(preserve = \"angle\")`."
                ),
            });
        }
    }

    // A place is two numbers. A category has no longitude, so this is a question
    // about the column's *type*, which makes it legality rather than something a
    // transform should discover — the ruling the binned-category bug settled.
    for (channel, axis) in [(Channel::X, "x"), (Channel::Y, "y")] {
        let Some(def) = spec.axis_def(&channel) else { continue };
        let field = def.field.as_str();
        let categorical = spec
            .layers
            .iter()
            .filter_map(|l| l.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n)))
            .any(|df| df.float_col(field).is_none() && df.str_col(field).is_some());
        if categorical {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{axis}({field})` is a category, and a `map()` position is a place — \
                     `x` is longitude and `y` is latitude, both in degrees. A category has \
                     neither. Give the map the coordinates and put `{field}` on a channel that \
                     decodes it: `color({field})`."
                ),
            });
        }
    }

    // **Mercator has a latitude it cannot draw past, and a clamped row is a moved
    // row.** Reported as an Assumption rather than applied in silence: a plot that
    // quietly relocated a place would be the silent drop, and one that dropped the
    // row would misreport how many places there are.
    if let Some(limit) = crate::render::geo::lat_limit(view) {
        let Some(def) = spec.axis_def(&Channel::Y) else { return };
        let field = def.field.as_str();
        let beyond = spec
            .layers
            .iter()
            .filter_map(|l| l.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n)))
            .flat_map(|df| df.float_col(field).into_iter().flatten())
            // A row beyond ±90 is refused above, so it is not counted twice.
            .filter(|v| v.is_finite() && v.abs() > limit && v.abs() <= 90.0)
            .count();
        if beyond > 0 {
            out.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: format!(
                    "gog: `map(preserve = \"angle\")` sends the poles infinitely far away, so it \
                     stops at {limit:.2}° — {beyond} row(s) beyond that were drawn at the edge \
                     rather than where they belong. Use `map(preserve = \"area\")`, which reaches \
                     both poles, or leave those rows out on purpose."
                ),
            });
        }
    }
}

pub(super) fn check_nest(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    if !matches!(spec.coord, CoordSpace::Nest) {
        return;
    }

    // **The layers of a packing play together** (2026-10-14, found walking channels
    // against spaces). A `text` names the regions the `bar` packs, and each layer
    // packs the rows it is handed, so a `play()` written after one mark packed that
    // layer from one frame's rows and the other from every row: in the Asia frame the
    // names of Asian countries were drawn inside Europe's and Africa's regions. A
    // `play()` the whole plot shares packs every layer from the same frame.
    if !spec.channels.contains_key(&Channel::Play) {
        let plays: Vec<&Layer> = spec.layers.iter()
            .filter(|l| l.encodings.contains_key(&Channel::Play)).collect();
        if let Some(first) = plays.first() {
            if plays.len() < spec.layers.len() {
                let col = &first.encodings[&Channel::Play].field;
                let m = mark_name(&first.mark);
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `play({col})` is written after the `{m}`, so in `nest()` that \
                         layer would be packed from one frame's rows while the others are \
                         packed from every row, and their regions would not line up. Write \
                         `play({col})` before the marks, so that every layer plays the same \
                         frames."
                    ),
                });
            }
        }
    }

    // **A packing already draws shares** (2026-10-14, found walking transforms
    // against spaces): each region's area is its share of the panel, so `proportion`
    // on a bar here divides by the total and draws the same regions. A word that
    // changes nothing is said, as `count * proportion` is; the plot is the one asked
    // for, so it is a note.
    for layer in &spec.layers {
        if layer.mark == Mark::Bar && layer.transforms.contains(&Transform::Proportion) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: "gog: `proportion` on a `bar` in `nest()` draws the same regions as \
                          without it: a packing already sizes each region by its share of \
                          the whole. Drop it. To print each share, a `text * proportion` \
                          layer reads it."
                    .to_string(),
            });
        }
    }

    // A packing and a cube are two spaces, and a plot sits in one — `check_polar`'s
    // ruling, restated because the reason is the same one and not a shared
    // implementation. A nested space *could* one day pack boxes into a box; that is
    // a different space and would be asked for differently.
    if spec.axis_def(&Channel::Z).is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a plot is drawn in one coordinate space, and `nest()` with `z(...)` \
                      asks for two — a packing and a cube. Drop `z(...)` to keep the packed \
                      plot, or drop `nest()` to keep the 3-D one."
                .to_string(),
        });
    }

    // **The axes are not there to be named.** A label names an axis, and this
    // space has none: the two directions of a packing carry no variable, and
    // Wilkinson is explicit that they can be reordered without changing anything
    // the plot means (§13.3.4.1). Refused rather than accepted-and-dropped, which
    // is the one thing no feature may do (§12) — and refused rather than *drawn*,
    // which would be worse: a label is read as a promise that the direction under
    // it measures something.
    for (label, atom) in [(&spec.x_axis.label, "x_label"), (&spec.y_axis.label, "y_label")] {
        if label.is_some() {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{atom}()` names an axis, and a `nest()` plot has none — its two \
                     directions carry no variable and can be reordered without changing what \
                     the plot says. Use `title()` for the plot's own name, and the color \
                     legend to say what the regions are."
                ),
            });
        }
    }

    for layer in &spec.layers {
        // **A collision modifier has nothing to modify here**, and this is the
        // sharpest way the space differs from every other one. `dodge`, `stack` and
        // `jitter` answer "two marks landed in the same place" (spec §5) — a
        // question that presupposes *places*. A packing gives every piece its own
        // region by construction, so the overlap those three resolve cannot occur,
        // and accepting one would mean accepting a word that changes nothing.
        //
        // This is where the build diverged from the design, which had read the
        // treemap as the pie's sentence with the space swapped — `bar * count *
        // stack + color(g) + polar()` becoming the same with `nest()`. The pie needs
        // `stack` because polar *is* a map of the plane: two wedges at the same
        // angle genuinely overlap, and stacking is what lays them end to end. Nest
        // is not a map of the plane, so it has to resolve the collision itself, and
        // once it does, `stack` is a word with no work. Recorded in §15.
        if let Some(t) = [Transform::Stack, Transform::Dodge, Transform::Jitter]
            .into_iter()
            .find(|t| layer.transforms.contains(t))
        {
            let n = transform_name(&t);
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{n}` decides what happens when two marks land in the same place, and \
                     in a `nest()` plot none can: the packing gives every piece its own region, \
                     which is what makes the areas add up to the panel. Drop `{n}`; the shares \
                     are the same without it. `{n}` works on a flat plot, in `polar()` and \
                     in `space()`."
                ),
            });
        }

        // **And repel has nothing to move apart.** The fourth offset is refused
        // here for a reason of its own, which is why it is not a fifth name in the
        // list above. Its collision is *ink* rather than a place, and a packing
        // resolves that one too: a name is drawn inside the region it names, at the
        // size that fits, and regions do not overlap, so neither can two names. What
        // is left is a share too small to have a region at all, which no move can
        // help, and moving a name out of its own rectangle would break the only thing
        // saying which region it belongs to. That share is reported instead (§12).
        if layer.transforms.contains(&Transform::Repel) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: "gog: `repel` moves labels that overlap one another, and in a `nest()` \
                          plot none can — each name is drawn inside its own region, smaller when \
                          it does not fit at full size, and the regions do not overlap. A name \
                          moved outside its own rectangle would no longer say which region it \
                          belongs to. Drop `repel`. A name is left out only when its share is too \
                          small to have a region at all, and the plot reports how many. A larger \
                          plot (`theme(width =, height =)`) gives the small regions room for \
                          larger names."
                    .to_string(),
            });
        }

        // **A nudge has nothing to move away from here.** The setting exists so a
        // label can step off the point it would otherwise cover (spec §7), and a
        // packed label sits in a region with no dot under it — so honoring it would
        // push the name toward its own border for no reason, and ignoring it would
        // be the accept-and-drop §12 forbids. Refused, with what a reader might
        // have wanted instead.
        if layer.style.nudge.is_some() && matches!(layer.mark, Mark::Text) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: "gog: `style(nudge = )` moves a label off the point it would cover, \
                          and a `nest()` label covers no point — it is written at the center of its \
                          own region, which is the only place that says which region it names. \
                          Drop it. A name that does not fit its region is already drawn smaller; \
                          a larger plot (`theme(width =, height =)`) gives the small regions \
                          room for larger names."
                    .to_string(),
            });
        }

        let mark = &layer.mark;
        if !is_drawable(mark) || mark_draws_in_space(mark, SpaceKind::Nest)
            || placed_by_the_graph(layer)
        {
            continue;
        }
        let m = mark_name(mark);
        let drawn: Vec<String> = ALL_MARKS.iter()
            .filter(|m| mark_draws_in_space(m, SpaceKind::Nest))
            .map(|m| format!("`{}`", mark_name(m)))
            .collect();
        // One sentence now, where there were two. The second was `text`'s, held
        // apart because it was *owed* rather than refused; it drew on 2026-07-27 and
        // the branch went with it. What is left is one verdict with one reason: a
        // packing has no positions, so a mark placed by one cannot be drawn here —
        // a rule of the space, and Illegal since 2026-09-29.
        let (kind, why) = (
            DiagnosticKind::Illegal,
            format!("`{m}` is placed by a position, and a packing has none to give it — its \
                     two directions are not axes, and two neighboring regions are not near \
                     each other in the data (Wilkinson §13.3.4.1)"),
        );
        out.push(Diagnostic {
            kind,
            message: format!(
                "gog: {why}. Drop `nest()` to draw `{m}` flat, or use {}.",
                or_list(&drawn)
            ),
        });
    }

    // **Something has to be the area.** A bar in this space is its measure and
    // nothing else — there is no slot for it to stand in and no baseline to stand
    // on — so a sentence that names no measure and synthesizes none has nothing to
    // pack. Flat, the same sentence draws a row of bars of no height, which is
    // empty but not wrong; here it is the whole plot.
    let has_measure = spec.axis_def(&Channel::X).is_some()
        || spec.axis_def(&Channel::Y).is_some()
        || spec.layers.iter().any(|l| synthesizes_measure(&l.mark, &l.transforms));
    if !has_measure && !spec.layers.is_empty() && !spec.layers.iter().any(placed_by_the_graph) {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: a `nest()` plot packs each row's measure into an area, and this one \
                      has no measure — nothing says how big a region should be. Give it a \
                      value to size the regions by (`y(revenue)`), or count the rows \
                      (`bar * count + color(region)`)."
                .to_string(),
        });
    }

    // **A log scale would be accepted and do nothing**, which is the silent drop
    // §12 forbids, so it is refused here. A region's size is its *share of the
    // total*, and a share is arithmetic on the raw values: re-spacing them changes
    // what a distance means, and a packing has no distances. Flat, `scale = "log"`
    // moves a bar's tip; here there is no tip to move, so the plot would be
    // byte-identical with the scale and without it — `zone * density(levels = )`'s
    // defect exactly (§18), caught this time before it shipped.
    for ch in [Channel::X, Channel::Y] {
        let Some(enc) = spec.axis_def(&ch) else { continue };
        if let Some(s @ (ScaleType::Log | ScaleType::Power)) = enc.scale.as_ref() {
            let s = if *s == ScaleType::Log { "log" } else { "power" };
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{}(scale = \"{s}\")` with `nest()` — a packed region's size is its \
                     **share of the total**, which is arithmetic on the values themselves, so a \
                     {s} scale would change nothing about the picture. Drop the scale, or drop \
                     `nest()` to read the values against a {s} axis.",
                    channel_name(&ch)
                ),
            });
        }
    }

    // **One packing for every layer.** Each layer packs its own rows, so a summed
    // layer and a plain one beside it pack two different sets of regions over the
    // same rectangle: `bar * sum + color(continent) + text + label(continent)`
    // drew five continent regions and packed the text's 142 rows on its own, and
    // 26 of the 37 names that fit sat inside another continent's region, with only
    // a note that some names were too wide. The host language sums the table, and
    // both layers then pack one row per region, which is how a treemap is labeled.
    let packs = |l: &&Layer| is_drawable(&l.mark) && mark_draws_in_space(&l.mark, SpaceKind::Nest);
    let summed: Vec<&Layer> = spec.layers.iter().filter(packs)
        .filter(|l| crate::transform::has_reduction(&l.transforms)).collect();
    let plain: Vec<&Layer> = spec.layers.iter().filter(packs)
        .filter(|l| !crate::transform::has_reduction(&l.transforms)).collect();
    if let (Some(s), Some(p)) = (summed.first(), plain.first()) {
        let reduction = s.transforms.iter().find(|t| crate::transform::is_reduction(t))
            .map(transform_name).unwrap_or("sum");
        let (sm, pm) = (mark_name(&s.mark), mark_name(&p.mark));
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: in a `nest()` plot every layer packs its own rows, and here `{sm} * \
                 {reduction}` packs one region per group while `{pm}` packs every row of its \
                 table, so the two lay out different regions over the same rectangle and the \
                 `{pm}` pieces land in regions of the other packing. Summarize the table in \
                 the host language first and draw both layers from it without `{reduction}`, \
                 so both pack one row per region."
            ),
        });
    }

    // **Nor would the furniture of an axis.** Gridlines, turned tick labels, the
    // place an axis's name goes and the lines that bound a panel all belong to
    // axes, and a packing has none, so each of these was accepted and drew the
    // same bytes as the sentence without it: `x_label()`'s case, one level down.
    // Read off what was written rather than the resolved theme, so a preset that
    // fills one in (`theme("minimal")` sets `grid`) is not refused for it.
    for (name, stated, what) in [
        ("grid", spec.theme.grid.is_some(), "draws lines across the panel at an axis's ticks"),
        ("tick_angle", spec.theme.tick_angle.is_some(), "turns an axis's tick labels"),
        ("axis_label", spec.theme.axis_label.is_some(), "places an axis's name"),
        ("frame", spec.theme.frame.is_some(), "draws the lines that bound the panel"),
    ] {
        if stated {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme({name} = )` {what}, and a `nest()` plot has no axes — its two \
                     directions carry no variable and can be reordered without changing what \
                     the plot says. Drop it; the packing is drawn the same without it."
                ),
            });
        }
    }

    // A count of ticks asks for ticks, which the same absence rules out.
    let positions = |ch: Channel| -> Vec<&ChannelDef> {
        let plot = if ch == Channel::X { spec.x.as_ref() } else { spec.y.as_ref() };
        plot.into_iter().chain(spec.layers.iter().filter_map(move |l| l.encodings.get(&ch))).collect()
    };
    for ch in [Channel::X, Channel::Y] {
        let c = channel_name(&ch);
        for def in positions(ch.clone()) {
            if def.ticks.is_some() {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({}, ticks = …)` places ticks along an axis, and a `nest()` \
                         plot has no axes — its regions are read by their areas, not against \
                         a scale. Drop `ticks`.",
                        def.field
                    ),
                });
            }
            if let Some(n) = def.tick_count.map(crate::ir::count::shown) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{c}({}, tick_count = {n})` asks for ticks along an axis, and a \
                         `nest()` plot has no axes — its regions are read by their areas, not \
                         against a scale. Drop `tick_count`.",
                        def.field
                    ),
                });
            }
        }
    }

    // **A domain under a summary bounds nothing.** Without one, `limits` leaves out
    // the rows it excludes, and says so. Under `bar * sum` a region's size is its
    // group's total as a share of the whole, so no axis is fitted for a domain to
    // bound and no row is left out: the plot was byte for byte the one without it,
    // for every range tried.
    for layer in &spec.layers {
        let Some(reduced) = layer.transforms.iter().find(|t| crate::transform::is_reduction(t)) else {
            continue;
        };
        for ch in [Channel::X, Channel::Y] {
            let Some(def) = spec.position_for(layer, &ch) else { continue };
            if def.limits.is_none() {
                continue;
            }
            let (c, m, r) = (channel_name(&ch), mark_name(&layer.mark), transform_name(reduced));
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `{c}({}, limits = …)` states the range an axis covers, and under `{m} * \
                     {r}` in a `nest()` there is none to bound — each region's size is its \
                     group's {r} as a share of the whole. Drop `limits`, or leave rows out of \
                     the table before `data()`.",
                    def.field
                ),
            });
        }
    }

    // **An area cannot be negative**, and unlike the rulings above this one is
    // about the data rather than the sentence, so it is asked here where the
    // frames are in hand. A length can run below a baseline and read as a loss; an
    // area has no direction to run in, so a negative measure has no packing — and
    // silently dropping those rows would draw a plot whose regions no longer sum
    // to the whole, which is the one thing the reader of a treemap is entitled to.
    for layer in &spec.layers {
        let Some(df) = layer.data.as_ref().or(spec.data.as_ref()).and_then(|n| data.get(n))
        else { continue };
        for ch in [Channel::X, Channel::Y] {
            let Some(enc) = spec.axis_def(&ch) else { continue };
            let Some(col) = df.float_col(&enc.field) else { continue };
            if col.iter().any(|v| v.is_finite() && *v < 0.0) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `{}` has negative values, and a `nest()` plot turns a measure into \
                         an **area**, which cannot be negative. Flat, a bar below the baseline \
                         reads as a loss; a region has no direction to run in. Filter or offset \
                         the column, or draw it flat where the sign is readable.",
                        enc.field
                    ),
                });
                break;
            }
        }
    }
}

/// The floor positions of a solid in the cube that own no cell: a number or a
/// date that nothing cut.
///
/// A `bar`, `box` or `interval` in the cube stands on a footprint, and
/// `render::marks::cell_edges` finds one in two places only: the slot a category
/// owns, and the edges a `bin` or `density` published when it cut the axis. Only
/// a `bar` takes a cut there (`box` takes no transform but `dodge`, and an
/// `interval`'s pair publishes no edges), so a number or a date on the floor of
/// any of the three, uncut, has no footprint, and the solid is not drawn.
pub(super) fn uncut_floor(spec: &PlotSpec, df: &DataFrame, layer: &Layer) -> Vec<(Channel, String)> {
    if layer.mark == Mark::Bar
        && layer.transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Density))
    {
        return Vec::new();
    }
    [Channel::X, Channel::Y].into_iter()
        .filter_map(|ch| {
            let d = spec.position_for(layer, &ch)?;
            (df.float_col(&d.field).is_some() && df.str_col(&d.field).is_none())
                .then(|| (ch, d.field.clone()))
        })
        .collect()
}

/// The floor axes of the cube whose column owns cells, `"x"` then `"y"`: a category,
/// or a number `bin` cut (ruled 2026-12-12). These are the directions
/// `dodge(along = )` can divide a cell along, so a message offers only these. Without
/// the table every bound axis counts, as `uncut_floor` cannot be asked.
pub(super) fn floor_axes_with_cells(spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer) -> Vec<&'static str> {
    let loose: Vec<Channel> = df.map(|df| uncut_floor(spec, df, layer).into_iter().map(|(c, _)| c).collect())
        .unwrap_or_default();
    [(Channel::X, "x"), (Channel::Y, "y")].into_iter()
        .filter(|(ch, _)| spec.position_for(layer, ch).is_some() && !loose.contains(ch))
        .map(|(_, a)| a)
        .collect()
}

/// **A solid in the cube needs a cell of the floor to stand on** (ruled
/// 2026-12-11, found by the MATLAB sweep, spec §19.5). `bar + x(a) + y(b) + z(h)`
/// over two numeric columns drew the cube and nothing in it, with nothing said,
/// and so did a `box` or an `interval` with a number or a date on its floor, and
/// `interval * bounds` on any floor. That is the silent drop §12 forbids.
///
/// Unsupported, not Illegal: the sentence means something. Flat, a bar, a box and
/// a whisker all stand at a number, and on the globe the same `bar + z` stands a
/// spike at each place. The cube has no footprint for a point, and its whisker
/// reads its two ends only from a transform that computes them. The directions
/// each draw: a category's slot (the column stored as text), `bin` for a bar, and
/// `point` for the rows at their places. A reduction or a tally on a numeric floor
/// is already refused toward `bin` by `check_pair_summary` and the chain check, so
/// it is not said twice.
pub(super) fn check_cube_footprint(out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: &DataFrame, layer: &Layer) {
    if space_of(spec) != SpaceKind::Space
        || !matches!(layer.mark, Mark::Bar | Mark::Box | Mark::Interval)
    {
        return;
    }
    if layer.mark == Mark::Interval && layer.transforms.contains(&Transform::Bounds) {
        let (lo, hi) = layer.bounds.as_ref()
            .map(|b| (b.lower.as_deref().unwrap_or("<low>"), b.upper.as_deref().unwrap_or("<high>")))
            .unwrap_or(("<low>", "<high>"));
        let x = spec.position_for(layer, &Channel::X).map(|d| d.field.as_str());
        let y = spec.position_for(layer, &Channel::Y).map(|d| d.field.as_str());
        // A facet names its panels, so it is offered only on a column of categories;
        // on numbers or dates it was refused in turn (ruled 2026-12-13). A number or
        // a date that is not split goes on `opacity`, which an `interval` takes for
        // numbers (its `color` takes categories).
        let cat = |f: &str| df.str_col(f).is_some();
        let flat = match (x, y) {
            (Some(x), Some(y)) if cat(y) => format!(
                "Draw the whiskers flat, one panel for each `{y}`: \
                 `interval * bounds({lo}, {hi}) + x({x}) | facet({y})`."),
            (Some(x), Some(y)) if cat(x) => format!(
                "Draw the whiskers flat, one panel for each `{x}`: \
                 `interval * bounds({lo}, {hi}) + x({y}) | facet({x})`."),
            (Some(x), Some(y)) => format!(
                "Draw the whiskers flat, with `{y}` as their opacity: \
                 `interval * bounds({lo}, {hi}) + x({x}) + opacity({y})`."),
            (Some(a), None) | (None, Some(a)) => format!(
                "Draw the whiskers flat: `interval * bounds({lo}, {hi}) + x({a})`."),
            (None, None) => format!(
                "Draw the whiskers flat: `interval * bounds({lo}, {hi}) + x(<column>)`."),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Unsupported,
            message: format!(
                "gog: `interval * bounds` in the cube is valid grammar, but this engine does \
                 not draw it: in the cube a whisker spans `z`, and this engine computes that \
                 span with `range`, `confidence` or `deviation`, never from two columns you \
                 name. {flat}"
            ),
        });
        return;
    }
    let loose = uncut_floor(spec, df, layer);
    if loose.is_empty() {
        return;
    }
    let tallies = layer.transforms.iter()
        .any(|t| matches!(t, Transform::Count | Transform::Proportion));
    if (crate::transform::has_reduction(&layer.transforms) || tallies)
        && loose.iter().all(|(_, f)| actual_type(df, f) == Some(VarType::Continuous))
    {
        return;
    }
    // **A bar there is a spike, and a whisker stands at the point** (ruled
    // 2026-12-12). The globe already stood a spike at each place; the cube does
    // the same, and an `interval`'s pair is computed over the rows at each exact
    // point. What a spike cannot carry is `check_spike`'s.
    // A whisker that also cuts the floor is still refused: its pair publishes no
    // cell edges, so the cut would be dropped and the whisker stood at each point.
    let cuts = layer.transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Density));
    if layer.mark == Mark::Bar
        || (layer.mark == Mark::Interval && !cuts
            && crate::transform::pairs_a_column(&layer.transforms))
    {
        return;
    }
    // **A whisker that cuts the floor says so, and is offered the whisker without
    // the cut** (ruled 2026-12-13). The message below ignored the `bin` and offered
    // the column stored as text, where `bin` over a category is refused.
    if layer.mark == Mark::Interval && cuts && crate::transform::pairs_a_column(&layer.transforms) {
        let cut = layer.transforms.iter()
            .find(|t| matches!(t, Transform::Bin | Transform::Density))
            .map_or("bin", transform_name);
        let asked = std::iter::once("interval")
            .chain(layer.transforms.iter().map(transform_name))
            .collect::<Vec<_>>().join(" * ");
        let chain = std::iter::once("interval")
            .chain(layer.transforms.iter()
                .filter(|t| !matches!(t, Transform::Bin | Transform::Density))
                .map(transform_name))
            .collect::<Vec<_>>().join(" * ");
        let positions = [Channel::X, Channel::Y, Channel::Z].iter()
            .filter_map(|ch| spec.position_for(layer, ch)
                .map(|d| format!("{}({})", channel_name(ch), d.field)))
            .collect::<Vec<_>>().join(" + ");
        out.push(Diagnostic {
            kind: DiagnosticKind::Unsupported,
            message: format!(
                "gog: `{asked}` in the cube is valid grammar, but this engine does not \
                 draw it: on a floor of numbers or dates it stands a whisker at each place, \
                 and it does not cut the floor into cells for one. Drop `{cut}` for one \
                 whisker at each place: `{chain} + {positions}`."
            ),
        });
        return;
    }
    let (a, m) = match layer.mark { Mark::Interval => ("an", "interval"), Mark::Box => ("a", "box"), _ => ("a", "bar") };
    let what = |f: &str| if df.time_unit(f).is_some() { "dates" } else { "numbers" };
    let held = if loose.len() == 2 && what(&loose[0].1) == what(&loose[1].1) {
        format!("`{}({})` and `{}({})` hold {}", channel_name(&loose[0].0), loose[0].1,
            channel_name(&loose[1].0), loose[1].1, what(&loose[0].1))
    } else {
        loose.iter()
            .map(|(ch, f)| format!("`{}({f})` holds {}", channel_name(ch), what(f)))
            .collect::<Vec<_>>().join(" and ")
    };
    let cols = loose.iter().map(|(_, f)| format!("`{f}`")).collect::<Vec<_>>().join(" and ");
    let solid = match layer.mark { Mark::Interval => "whisker", _ => "box" };
    out.push(Diagnostic {
        kind: DiagnosticKind::Unsupported,
        message: format!(
            "gog: {a} `{m}` in the cube needs a cell of the floor, and {held}, which own \
             no cell there, so no {solid} would be drawn. This is valid grammar, but this \
             engine does not draw it. To give each value a cell of its own, store {cols} \
             as text. To draw each row at its own place, use `point`."
        ),
    });
}

/// Is this `bar` drawn as a **spike**, a line standing at its place, rather than a
/// solid? Always on the globe, and in the cube when a floor position holds numbers
/// or dates that nothing cut into cells (ruled 2026-12-12). A spike has a width of
/// its own, so it is the one bar that takes `size`; a solid is as wide as its slot
/// or its cell. The legend reads this too, to key a spike's width as a line.
pub fn bar_is_spike(spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer) -> bool {
    if layer.mark != Mark::Bar {
        return false;
    }
    match space_of(spec) {
        SpaceKind::Globe => true,
        SpaceKind::Space => df.is_some_and(|df| !uncut_floor(spec, df, layer).is_empty()),
        _ => false,
    }
}

/// Where a spike stands, said once for both refusals that name it.
fn spike_place(spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer) -> String {
    if space_of(spec) == SpaceKind::Globe {
        return "on a globe".to_string();
    }
    let loose = df.map(|df| uncut_floor(spec, df, layer)).unwrap_or_default();
    let what = |f: &str| match df.is_some_and(|df| df.time_unit(f).is_some()) {
        true => "dates",
        false => "numbers",
    };
    match loose.as_slice() {
        [(c, f)] => format!("in the cube on a floor where `{}({f})` holds {}", channel_name(c), what(f)),
        [(c1, f1), (c2, f2)] if what(f1) == what(f2) => format!(
            "in the cube on a floor where `{}({f1})` and `{}({f2})` hold {}",
            channel_name(c1), channel_name(c2), what(f1)),
        [(c1, f1), (c2, f2)] => format!(
            "in the cube on a floor where `{}({f1})` holds {} and `{}({f2})` holds {}",
            channel_name(c1), what(f1), channel_name(c2), what(f2)),
        _ => "in the cube".to_string(),
    }
}

/// **What a spike can and cannot carry** (ruled 2026-12-12). A `bar` drawn as a
/// spike is a line: it takes a width, set with `style(size = )` or mapped with
/// `size`, and it has no fill to texture or border, no slot to leave a gap in, and
/// no room to show a pile's pieces. A bar drawn as a solid has no width of its own,
/// so `size` there is refused toward where a bar is a spike. One check for the globe
/// and the cube, so the two spikes cannot take different settings (Law 2).
pub(super) fn check_spike(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: Option<&DataFrame>, layer: &Layer,
) {
    if layer.mark != Mark::Bar {
        return;
    }
    let spike = bar_is_spike(spec, df, layer);
    let sized = layer.encodings.get(&Channel::Size).map(|d| format!("`size({})`", d.field))
        .or_else(|| layer.style.size.map(|v| format!("`style(size = {v})`")));
    if !spike {
        // In the cube, whether the floor owns cells is a fact about the rows, so a
        // cube with no frame to read says nothing here.
        let unknown = space_of(spec) == SpaceKind::Space && df.is_none();
        if let (Some(what), false) = (sized, unknown) {
            let other = layer.encodings.get(&Channel::Size).map(|d| {
                let free: Vec<String> = [Channel::Opacity, Channel::Color].into_iter()
                    .filter(|ch| !layer.encodings.contains_key(ch))
                    .map(|ch| format!("`{}({})`", channel_name(&ch), d.field))
                    .collect();
                match free.is_empty() {
                    true => String::new(),
                    false => format!(" To show `{}` on each bar, use {} instead.",
                        d.field, free.join(" or ")),
                }
            }).unwrap_or_default();
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: {what} gives a `bar` a line width, and a bar is a line only where it \
                     is a spike: on a globe, and in the cube when a floor position holds \
                     numbers or dates that own no cell. Here it is a solid, as wide as its \
                     slot or cell. Remove {what}; `style(gap = )` sets how much of the slot \
                     each bar leaves empty.{other}"
                ),
            });
        }
        return;
    }
    let st = &layer.style;
    let mut asked: Vec<&str> = Vec::new();
    if layer.encodings.contains_key(&Channel::Pattern) { asked.push("pattern()"); }
    if st.pattern.is_some() { asked.push("style(pattern = )"); }
    if st.border_color.is_some() { asked.push("style(border_color = )"); }
    if st.border_size.is_some() { asked.push("style(border_size = )"); }
    if st.gap.is_some() { asked.push("style(gap = )"); }
    if !asked.is_empty() {
        let list = asked.iter().map(|a| format!("`{a}`")).collect::<Vec<_>>().join(", ");
        // The globe's wording, kept as it was written for it.
        let line = match space_of(spec) {
            SpaceKind::Globe => "a line drawn outward from the sphere".to_string(),
            _ => "a line standing at its place".to_string(),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: a `bar` {} is a spike, {line}, \
                 so it has no fill to texture or border and no slot to leave a gap in, and \
                 {list} would change nothing. Drop it. To tell the groups apart, use \
                 `color(<column>)`.",
                spike_place(spec, df, layer)
            ),
        });
    }
    // The cube's pile, refused as the globe's is (`check_globe`): the globe also cuts
    // cells, which a pile there would split, so its own refusal stays where it was.
    if space_of(spec) == SpaceKind::Space && layer.transforms.contains(&Transform::Stack) {
        let split = split_fields_of(layer).into_iter()
            .find(|f| df.is_some_and(|df| df.str_col(f).is_some()));
        let each = split.map_or_else(|| "<column>".to_string(), str::to_string);
        let chain = std::iter::once("bar")
            .chain(layer.transforms.iter().map(transform_name))
            .collect::<Vec<_>>().join(" * ");
        let drop = match split.and_then(|f| {
            [Channel::Color, Channel::Group, Channel::Pattern, Channel::Shape]
                .into_iter()
                .find(|ch| layer.encodings.get(ch).is_some_and(|d| d.field == f))
        }) {
            Some(ch) => format!("Drop `* stack` and `{}({each})`", channel_name(&ch)),
            None => "Drop `* stack`".to_string(),
        };
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `{chain}` {} would cut each spike into the groups' pieces, and a \
                 spike is a line too thin to show its pieces separately. {drop}. To show \
                 each `{each}`, give it its own cube with `| facet({each})`, or its own \
                 frame with `play({each})`.",
                spike_place(spec, df, layer)
            ),
        });
    }
}

/// **A cell of the cube's floor holds one solid** (2026-10-14, found walking
/// transforms against spaces). A bar, box or interval stands in a cell as a solid,
/// and two solids in one cell are drawn inside one another, so only the largest
/// shows. Flat, the same overlap draws see-through (the overlay rule), and `dodge`
/// sets the groups side by side; in the cube neither is drawn, so
/// `bar + x(food) + y(nutrient) + z(amount) + color(method)` showed one method per
/// cell and hid two, in silence. Refused, counting the cells, toward the ways that
/// draw: a statistic for one bar per cell, a facet or a frame for each group.
///
/// What shares a cell is a row for a plain bar, and a group (a combination of the
/// splitting columns) for a mark that summarizes its rows first. A facet panel and a
/// `play` frame are part of the cell, as in `check_zone_cells`. On a floor that `bin`
/// or `density` cuts, a cell is known only by its category positions, so a split is
/// asked of those: `bar * bin + x(life) + y(continent) + color(continent)` holds one
/// continent in each cell and draws, where `color(continent)` over two numbers puts
/// every continent in every bin.
pub(super) fn check_cube_cells(out: &mut Vec<Diagnostic>, spec: &PlotSpec, df: &DataFrame, layer: &Layer) {
    // **A dodged cell holds one solid in each strip** (ruled 2026-12-12): with
    // `dodge(along = )` the groups stand side by side, so what must be alone is a
    // group in its cell, and two rows of one group would stand inside one another in
    // the same strip. A bare `dodge` in the cube is refused before this matters.
    let dodged = layer.transforms.contains(&Transform::Dodge)
        && layer.dodge.as_ref().is_some_and(|d| d.along.is_some());
    if space_of(spec) != SpaceKind::Space
        || !matches!(layer.mark, Mark::Bar | Mark::Box | Mark::Interval)
        || layer.transforms.iter().any(|t| matches!(t, Transform::Stack | Transform::Jitter))
        || (layer.transforms.contains(&Transform::Dodge) && !dodged)
    {
        return;
    }
    // A floor with no cells draws no solid at all, and `check_cube_footprint` says
    // so. Counted here too, its rows were sent to a summary that draws nothing.
    if !uncut_floor(spec, df, layer).is_empty()
        || (layer.mark == Mark::Interval && layer.transforms.contains(&Transform::Bounds))
    {
        return;
    }
    let field = |ch: Channel| spec.position_for(layer, &ch).map(|d| d.field.as_str());
    let (Some(xf), Some(yf)) = (field(Channel::X), field(Channel::Y)) else { return };
    let splits: Vec<&str> = split_fields_of(layer).into_iter()
        .filter(|f| df.str_col(f).is_some())
        .collect();
    let summarizes = layer.mark != Mark::Bar
        || layer.transforms.iter().any(|t| !matches!(t, Transform::Dodge));
    let cuts = layer.transforms.iter().any(|t| matches!(t, Transform::Bin | Transform::Density));
    if cuts {
        if splits.is_empty() { return }
    }
    // A summary leaves one row per group in each cell, so a dodged one fills its
    // strips one solid each; only a plain dodged bar can crowd a strip.
    if dodged && summarizes {
        return;
    }
    let text = |f: &str, r: usize| -> String {
        df.str_col(f).and_then(|c| c.get(r).cloned())
            .or_else(|| df.float_col(f).and_then(|c| c.get(r)).map(|v| v.to_string()))
            .unwrap_or_default()
    };
    let mut keys: Vec<&str> = if cuts {
        [xf, yf].into_iter().filter(|f| df.str_col(f).is_some()).collect()
    } else {
        vec![xf, yf]
    };
    if let Some(f) = &spec.facet {
        keys.extend(f.col.as_deref());
        keys.extend(f.row.as_deref());
    }
    if let Some(p) = layer.encodings.get(&Channel::Play) {
        keys.push(p.field.as_str());
    }
    if dodged {
        keys.extend(splits.iter().copied());
    }
    type Cell = (std::collections::HashSet<Vec<String>>, Vec<std::collections::HashSet<String>>);
    let mut cells: HashMap<Vec<String>, Cell> = HashMap::new();
    for r in 0..df.len() {
        let key: Vec<String> = keys.iter().map(|k| text(k, r)).collect();
        let unit: Vec<String> = if summarizes {
            splits.iter().map(|s| text(s, r)).collect()
        } else {
            vec![r.to_string()]
        };
        let cell = cells.entry(key)
            .or_insert_with(|| (Default::default(), vec![Default::default(); splits.len()]));
        cell.0.insert(unit);
        for (k, s) in splits.iter().enumerate() {
            cell.1[k].insert(text(s, r));
        }
    }
    let crowded = cells.values().filter(|c| c.0.len() > 1).count();
    if crowded == 0 {
        return;
    }
    if dodged {
        let a = layer.dodge.as_ref().and_then(|d| d.along.as_deref()).unwrap_or("x");
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `bar * dodge(along = \"{a}\")` stands one bar for each group in each \
                 cell of the floor, and {crowded} of its {} strips hold more than one row, so \
                 those bars would be drawn inside one another and only the largest would \
                 show. To draw one bar for each group, summarize the rows: \
                 `bar * sum * dodge(along = \"{a}\")` or `bar * mean * dodge(along = \"{a}\")`.",
                cells.len()
            ),
        });
        return;
    }
    // **The column the message names is one that splits a cell** (2026-11-29). It
    // was the layer's first split column, so `color(survived) + pattern(sex)` over a
    // floor of `class` and `survived` said "to show each `survived`, give it its own
    // cube", naming the column the floor already places, while `sex` was what put
    // two solids in each cell. A split column the cell's own positions fix varies in
    // no cell, so it is passed over.
    let splitting: Option<&str> = splits.iter().enumerate()
        .find(|(k, _)| cells.values().any(|c| c.0.len() > 1 && c.1[*k].len() > 1))
        .map(|(_, s)| *s);
    let m = mark_name(&layer.mark);
    let unit = if summarizes { "group" } else { "row" };
    // **A split offered as the fix is checked to clear every cell** (ruled
    // 2026-12-07). On `titanic`, `bar + color(survived) + pattern(sex)` over a
    // floor of `class` and `survived` was told `| facet(sex)`, and each cell of
    // each cube still held two rows, one for each `age`. So the cells are counted
    // again with the offered column among the keys, and where some cell still
    // holds more than one, the offer summarizes the rows as well.
    let cleared_by = |s: &str| -> bool {
        let mut seen: HashMap<Vec<String>, std::collections::HashSet<Vec<String>>> =
            HashMap::new();
        for r in 0..df.len() {
            let mut key: Vec<String> = keys.iter().map(|k| text(k, r)).collect();
            key.push(text(s, r));
            let unit: Vec<String> = if summarizes {
                splits.iter().map(|sp| text(sp, r)).collect()
            } else {
                vec![r.to_string()]
            };
            seen.entry(key).or_default().insert(unit);
        }
        seen.values().all(|u| u.len() <= 1)
    };
    let mut ways: Vec<String> = Vec::new();
    if let Some(s) = splitting {
        // A bar can pile the groups in one column since `stack` was built in the
        // cube; a box or an interval has nothing to pile.
        let colored = layer.encodings.get(&Channel::Color).is_some_and(|e| e.field == s);
        let pile = match (layer.mark == Mark::Bar, colored) {
            (true, true) => " To pile them in one bar in each cell, add `* stack`.".to_string(),
            (true, false) => format!(
                " To pile them in one bar in each cell, add `* stack` and `color({s})`."),
            _ => String::new(),
        };
        // **Or side by side** (ruled 2026-12-12): `dodge(along = )` gives each group
        // a strip of the cell, offered where it clears every strip, as the facet is.
        let axes = floor_axes_with_cells(spec, Some(df), layer);
        let side = if (summarizes || cleared_by(s)) && axes.len() == 2 {
            format!(" To set them side by side in each cell, add `* dodge(along = \"x\")` \
                     or `* dodge(along = \"y\")`.")
        } else {
            String::new()
        };
        let pile = format!("{pile}{side}");
        if cleared_by(s) || summarizes || layer.mark != Mark::Bar {
            ways.push(format!("To show each `{s}`, give it its own cube with `| facet({s})`, \
                               or its own frame with `play({s})`.{pile}"));
        } else {
            ways.push(format!("To show each `{s}`, give it its own cube with `| facet({s})`, \
                               or its own frame with `play({s})`, and summarize the rows left \
                               in each cell with `bar * sum` or `bar * mean`.{pile}"));
        }
    }
    if !summarizes {
        ways.push(match splitting {
            Some(s) => format!("To draw one bar for each cell, leave out the split by `{s}` \
                                and summarize the rows: `bar * sum` or `bar * mean`."),
            None => "To draw one bar for each cell, summarize the rows: `bar * sum` or \
                     `bar * mean`.".to_string(),
        });
    }
    let place = if cuts && crowded == cells.len() && keys.is_empty() {
        "the floor's cells".to_string()
    } else {
        format!("{} of its {} cells", crowded, cells.len())
    };
    out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!(
            "gog: a `{m}` in `space()` draws one solid in each cell of the floor, and \
             {place} hold more than one {unit}, so the solids would be drawn inside one \
             another and only the largest in each cell would show. {}",
            ways.join(" ")
        ),
    });
}
