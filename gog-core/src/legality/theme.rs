//! The theme: the page's own settings, apart from the ink.

use super::*;

// ---------------------------------------------------------------------------
// Theme — the page, not the ink (spec §7)
//
// The bindings validate too, so that a caller is told at the line they wrote.
// This exists anyway, and for the reason §14 gives: a rule implemented in a
// binding is a rule the other three get wrong. There are four of them now, and
// a fifth would inherit this check by construction and the bindings' by copying.
// ---------------------------------------------------------------------------

pub(super) fn check_theme(out: &mut Vec<Diagnostic>, spec: &PlotSpec) {
    const GRID: &[&str] = &["both", "x", "y", "none"];

    if let Some(name) = spec.theme.preset.as_deref() {
        if !crate::ir::THEME_PRESETS.contains(&name) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(\"{name}\")` is not a theme. gog has {}. A theme is a \
                     named preset you can then adjust — `theme(\"minimal\", ratio = 1)`.",
                    or_list(&crate::ir::THEME_PRESETS.iter()
                        .map(|s| format!("`{s}`")).collect::<Vec<_>>())
                ),
            });
        }
    }

    if let Some(grid) = spec.theme.grid.as_deref() {
        if !GRID.contains(&grid) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(grid = \"{grid}\")` is not a gridline setting. gog has {} \
                     — named by the *axis* whose ticks they mark, so `\"x\"` keeps the \
                     lines that run up from the x axis and drops the rest.",
                    or_list(&GRID.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>())
                ),
            });
        }
    }

    if let Some(place) = spec.theme.axis_label.as_deref() {
        const PLACE: &[&str] = &["end", "beside"];
        if !PLACE.contains(&place) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(axis_label = \"{place}\")` is not a place for an axis's \
                     name. gog has {} — `\"end\"` puts each name at its axis's far end, \
                     horizontal, and `\"beside\"` centers it along the axis, turning the \
                     y name through 90 degrees.",
                    or_list(&PLACE.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>())
                ),
            });
        }
    }

    // A side, and nothing else. `none` is the likeliest other word, so the
    // refusal names where leaving a key out is written: on the channel it decodes.
    if let Some(side) = spec.theme.legend.as_deref() {
        const SIDE: &[&str] = &["right", "left", "top", "bottom"];
        if !SIDE.contains(&side) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(legend = \"{side}\")` is not a side of the plot. gog has {} \
                     — `\"bottom\"` lays the keys in a row under the plot. To leave a legend \
                     out, set `legend` to false on the channel it decodes, such as `color`.",
                    or_list(&SIDE.iter().map(|s| format!("`\"{s}\"`")).collect::<Vec<_>>())
                ),
            });
        }
    }

    if let Some(frame) = spec.theme.frame.as_deref() {
        const FRAME: &[&str] = &["full", "axes", "none"];
        if !FRAME.contains(&frame) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(frame = \"{frame}\")` is not a way to bound a panel. gog has \
                     {} — `\"full\"` closes the axis lines into a rectangle, which is the \
                     look a journal usually asks for and what `theme(\"bw\")` sets.",
                    or_list(&FRAME.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>())
                ),
            });
        }
    }

    // The strip band's fill, on `background`'s validator and for its reason: one
    // color vocabulary across the four bindings, `"transparent"` included free.
    if let Some(strip) = spec.theme.strip.as_deref() {
        if !crate::color::is_valid_color(strip) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(strip = \"{strip}\")` is not a color. gog takes CSS color \
                     names, hex, and the functional forms. The strip is the band above a \
                     panel naming the level it holds — `theme(\"bw\")` sets it white, which \
                     is what a printed figure usually wants."
                ),
            });
        }
    }

    if let Some(ink) = spec.theme.strip_text.as_deref() {
        if !crate::color::is_valid_color(ink) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(strip_text = \"{ink}\")` is not a color. gog takes CSS \
                     color names, hex, and the functional forms. It is the ink of the \
                     strip's label; leave it out and gog picks the one that reads on the \
                     band, so `theme(strip = \"black\")` already gives white type."
                ),
            });
        }
    }

    if let Some(background) = spec.theme.background.as_deref() {
        // The same validator `style()` and `palette()` use, which is what keeps
        // one color vocabulary across the four bindings (spec §7).
        if !crate::color::is_valid_color(background) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(background = \"{background}\")` is not a color. gog takes \
                     CSS color names, hex, and the functional forms — and `\"transparent\"`, \
                     which is what a figure destined for a journal's own page usually wants."
                ),
            });
        }
    }

    if let Some(crate::ir::Ratio::Named(word)) = &spec.theme.ratio {
        if word != crate::ir::RATIO_UNITS {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(ratio = \"{word}\")` is not a shape a panel can have. The one \
                     word `ratio` takes is `\"units\"`, which draws one unit on `x` as long as \
                     one unit on `y`. Otherwise it is a number, the panel's width divided by \
                     its height: `ratio = 1` is a square."
                ),
            });
        }
    }
    if let Some(ratio) = spec.theme.shape() {
        if !(ratio.is_finite() && ratio > 0.0) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(ratio = {ratio})` is not a shape a panel can have — it is \
                     the panel's width divided by its height, so it must be a positive \
                     number. `ratio = 1` is a square."
                ),
            });
        }
    }

    // **A panel's size, and the two things it cannot be stated beside** (ruled
    // 2026-12-21). The image is what is left once the panels are sized, so a plot
    // states the panel's size or the image's along each side, never both; and
    // `ratio` with both panel sizes says the shape three times.
    for (name, value) in [("panel_width", spec.theme.panel_width),
                          ("panel_height", spec.theme.panel_height)] {
        if let Some(v) = value {
            if !(v.is_finite() && v >= MIN_PANEL_SIZE) {
                out.push(Diagnostic {
                    kind: DiagnosticKind::Illegal,
                    message: format!(
                        "gog: `theme({name} = {v})` is not a size. It is how many pixels each \
                         panel takes, so it must be at least {MIN_PANEL_SIZE}."
                    ),
                });
            }
        }
    }
    for (panel, image, stated) in [
        ("panel_width", "width", spec.theme.panel_width.is_some() && spec.theme.width.is_some()),
        ("panel_height", "height", spec.theme.panel_height.is_some() && spec.theme.height.is_some()),
    ] {
        if stated {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme({image} = )` sizes the whole image and `theme({panel} = )` each \
                     panel inside it, and one plot cannot keep both: the image is what is left \
                     around the panels. Keep `{panel}` when the panels of plots set side by \
                     side must match, or `{image}` when the image must fit a space."
                ),
            });
        }
    }
    if spec.theme.ratio.is_some() && spec.theme.panel_width.is_some()
        && spec.theme.panel_height.is_some()
    {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `theme(ratio = )` sets the panel's shape, its width divided by its \
                      height, and `panel_width` and `panel_height` already give both. Keep two \
                      of the three: with `ratio`, one panel size gives the other."
                .to_string(),
        });
    }

    if let Some(angle) = spec.theme.tick_angle {
        if !angle.is_finite() || angle.abs() > 90.0 {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(tick_angle = {angle})` is not an angle a tick label can \
                     be read at — it turns the x labels between -90 and 90 degrees. \
                     Names that do not fit side by side are turned without it, so state \
                     an angle only to choose one, such as `tick_angle = 45`."
                ),
            });
        }
    }

    // A type scale is stated in **pixels**, like every other size in the grammar,
    // and the floor is here to catch the one mistake that unit invites: reading
    // `font_size` as a multiplier and writing `1.5`. Nothing above the floor is
    // refused — a 40px axis label is ugly, not malformed, and Law 8 says never to
    // forbid the ugly-but-legal.
    if let Some(size) = spec.theme.font_size {
        if !(size.is_finite() && size >= MIN_FONT_SIZE) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `theme(font_size = {size})` is not a type size — it is how many \
                     pixels a tick label is, not a multiplier, so it must be at least \
                     {MIN_FONT_SIZE}. The default is {}, and the axis names and the title \
                     are derived from it, so one number sets the whole plot's text.",
                    crate::render::svg::FONT_BASE
                ),
            });
        }
    }

    // A size has to be a size, and a page's size is checked by the same function
    // for the same reason the two dimensions share one loop.
    // A plot alone has no plots beside it, so the space between them has nothing
    // to measure. Refused with the page it belongs on.
    if spec.theme.gap.is_some() {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: "gog: `theme(gap = )` is the space between the plots of an \
                      arrangement, and this `theme()` belongs to one plot. The engine spaces a \
                      plot's own panels, a facet's included. Write it on the arrangement: \
                      `(a | b) + theme(gap = 8)`."
                .to_string(),
        });
    }
    check_theme_size(
        out,
        &spec.theme,
        "the plot",
        "On its own it sizes the image; composed into an arrangement it sizes the cell, \
         which is how a marginal plot says it is thin.",
    );
}

/// **`theme(ratio = "units")` needs a unit on both axes, and the same kind** (ruled
/// 2026-12-22). One unit on `x` is drawn as long as one on `y`, which says something
/// only where both axes measure in lengths on the plane: numbers with numbers, times
/// with times, and two log axes, whose unit is a factor. Everything else is refused
/// with the number form, `ratio = 1`, which shapes a panel whatever its axes hold.
///
/// A freed axis is refused because each panel would need a shape of its own, and the
/// panels of a facet have one. `map()` refuses every `ratio` already
/// (`check_map`), since its projection sets both.
pub(super) fn check_equal_units(
    out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>,
) {
    if !spec.theme.equal_units() {
        return;
    }
    const SAYS: &str = "gog: `theme(ratio = \"units\")` draws one unit on `x` as long as one \
                        unit on `y`";
    const SQUARE: &str = "To set the panel's shape without the units, give `ratio` a number: \
                          `ratio = 1` is a square.";
    let mut refuse = |why: String, fix: &str| out.push(Diagnostic {
        kind: DiagnosticKind::Illegal,
        message: format!("{SAYS}, and {why}. {fix}"),
    });
    // The space the renderer draws in, so a bare `z`, which makes a cube with no
    // `space()` written, is answered as the cube it is.
    let space = match space_of(spec) {
        SpaceKind::Flat => None,
        SpaceKind::Map => return,
        SpaceKind::Space => Some("in the cube both are the floor's sides, seen at an angle"),
        SpaceKind::Polar => Some("in `polar()` one is an angle and the other a radius"),
        SpaceKind::Globe => Some("on a `globe()` both are degrees on the sphere"),
        SpaceKind::Nest => Some("a `nest()` packing has no axes"),
        SpaceKind::Network => Some("a network's positions are the layout's, which are not measured"),
    };
    if let Some(why) = space {
        refuse(why.to_string(), "Drop `ratio`.");
        return;
    }
    let laid_out = spec.layers.iter().flat_map(|l| &l.transforms).find(|t| matches!(t,
        Transform::Partition | Transform::Flow | Transform::Cluster | Transform::Layout));
    if let Some(t) = laid_out {
        refuse(format!("`{}` lays the plot out itself, so its axes do not share a unit",
                       transform_name(t)), SQUARE);
        return;
    }
    let frame = |layer: &Layer| layer.data.as_ref().or(spec.data.as_ref()).and_then(|t| data.get(t));
    // A category on either axis is said first: it settles the question by itself.
    let category = |ch: &Channel| spec.layers.iter().find_map(|layer| {
        let def = spec.position_for(layer, ch)?;
        (def.scale == Some(ScaleType::Category)
            || frame(layer).is_some_and(|d| actual_type(d, &def.field) == Some(VarType::Discrete)))
            .then(|| def.field.clone())
    });
    for ch in [Channel::X, Channel::Y] {
        if let Some(field) = category(&ch) {
            refuse(format!("`{}({field})` holds categories, which have no unit", channel_name(&ch)), SQUARE);
            return;
        }
    }
    // What each axis measures, as the sentence writes it. An axis no column is bound
    // to holds the statistic's own answer, a count or a share, which is a number.
    let reads = |ch: Channel| -> Option<&'static str> {
        let mut measured = false;
        for layer in &spec.layers {
            let df = frame(layer);
            let dated = |field: &str| df.is_some_and(|d| d.time_unit(field).is_some());
            let on = |ch: &Channel| spec.position_for(layer, ch).map(|d| d.field.as_str());
            // `bounds()` holds its axis by two columns: the first pair on the measure,
            // `start` and `end` on the other. A zone over dates on `y` measures along `x`.
            let time = |ch: Channel| on(&ch).is_some_and(dated);
            let turned = layer.mark == Mark::Zone && layer.bounds.is_some()
                && zone_axes_orient(false, false, time(Channel::X), time(Channel::Y)) == Orient::Horizontal;
            let measure = if turned { Channel::X } else { super::scales::synth_axis(spec, layer, df) };
            let ends = layer.bounds.as_ref().and_then(|b| if measure == ch { b.lower.as_deref() }
                                                          else { b.start.as_deref() });
            for field in on(&ch).into_iter().chain(ends) {
                measured = true;
                if dated(field) {
                    return Some("time");
                }
            }
            measured |= measure == ch && !layer.transforms.is_empty();
        }
        measured.then_some("numbers")
    };
    let (x, y) = match (reads(Channel::X), reads(Channel::Y)) {
        (Some(x), Some(y)) => (x, y),
        (x, _) => {
            let c = if x.is_none() { "x" } else { "y" };
            refuse(format!("nothing is measured on `{c}` here"), SQUARE);
            return;
        }
    };
    if x != y {
        refuse(format!("here `x` measures {x} and `y` {y}, so the two have no unit in common"), SQUARE);
        return;
    }
    let scale = |ch: Channel| crate::scale::warp_of(spec.axis_def(&ch));
    let power = |w: Option<crate::scale::Warp>| matches!(w, Some(crate::scale::Warp::Power(_)));
    let (wx, wy) = (scale(Channel::X), scale(Channel::Y));
    if power(wx) || power(wy) {
        let c = if power(wx) { "x" } else { "y" };
        refuse(format!("on the power scale of `{c}` a unit is drawn shorter as the values grow, so it \
                        has no one length"),
               "Leave `scale` out on that axis, or give `ratio` a number: `ratio = 1` is a square.");
        return;
    }
    if wx.is_some() != wy.is_some() {
        let c = if wx.is_some() { "x" } else { "y" };
        refuse(format!("only `{c}` is on a log scale, where equal steps are factors and not \
                        differences"),
               "Give both axes `scale = \"log\"`, or neither, or give `ratio` a number: \
                `ratio = 1` is a square.");
        return;
    }
    let freed = [Channel::X, Channel::Y].into_iter().find(|ch| spec.axis_def(ch).is_some_and(|d| d.free));
    if let Some(ch) = freed {
        refuse(format!("`{}(free = )` gives each panel a range of its own, so each would need a \
                        shape of its own", channel_name(&ch)),
               "Drop `free`, so the panels share one range, or drop `ratio`.");
    }
}

/// The smallest plot worth drawing, in pixels. Below this there is no room for a
/// panel once the margins have taken theirs, so the answer is a refusal with the
/// number in it rather than an empty rectangle.
pub(super) const MIN_PLOT_SIZE: f64 = 40.0;

/// The smallest panel `theme(panel_width =, panel_height =)` takes, in pixels:
/// below it a panel holds no tick and no mark a reader can make out.
pub(crate) const MIN_PANEL_SIZE: f64 = 20.0;

/// The smallest type size that is still type, in pixels. Its job is less to rule
/// out tiny text than to catch `theme(font_size = 1.5)` — the reading in which
/// the number is a multiplier rather than a measurement.
pub(super) const MIN_FONT_SIZE: f64 = 4.0;
