//! The `rule` mark — one position from the data, the other extent from the panel.
//!
//! Every other mark in this directory reads two positions and draws between
//! them. This one reads *one* and asks the panel for the rest, which is what
//! makes it both the reference line and the rug: those differ only in how far it
//! reaches (`style(reach = )`), not in what it is. A rug stands at the start of
//! the axis it crosses (`"edge"`) or at its end (`"far_edge"`).
//!
//! The whole file turns on one sentence — **a rule spans the axis it does not
//! name, whole** — and the polar readings are that sentence unchanged rather
//! than cases added to it. Spanning the radial axis whole is a spoke from the
//! center to the rim; spanning the angular axis whole is a ring all the way
//! round. Neither needed a decision here, which is the test spec §4 sets for a
//! Law 7 relaxation.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer};
use crate::legality::{rule_axis, rule_slot};
use crate::render::palette::PALETTE_GOG;
use crate::render::pattern::{pattern_dasharray, PatternMap};
use crate::render::polar::Polar;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::{Layout, Whole};

/// How far an `"edge"` rule reaches across the axis it does not name, as a
/// fraction of that axis's own length, and the pixel bounds it is held between.
///
/// Derived rather than a parameter, on `nudge`'s precedent (spec §7): a rug tick
/// is "short compared with the panel", and the panel is the only thing that can
/// say how long that is. The clamp keeps a tick visible in a small facet panel
/// and stops it becoming a second plot in a large one.
const EDGE_FRAC: f64 = 0.035;
const EDGE_MIN: f64 = 4.0;
const EDGE_MAX: f64 = 14.0;

/// How many segments approximate a partial ring. Only the `"edge"` arc needs
/// sampling — a full ring is an SVG `<circle>`, which is exact.
const ARC_STEPS: usize = 24;

/// How many segments draw a meridian on an Equal Earth map, the count the panel's
/// own curved gridlines use.
const MERIDIAN_STEPS: usize = 48;

fn edge_len(axis_px: f64) -> f64 {
    (axis_px.abs() * EDGE_FRAC).clamp(EDGE_MIN, EDGE_MAX)
}

/// How far a rule crosses the axis it does not name, read once from
/// `style(reach = )` (the values are `REACHES`, which the legality check holds a
/// sentence to before it reaches here).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reach {
    /// All the way across: a reference line. The default.
    Panel,
    /// A short tick at the start of the crossed axis: the bottom for a rule on
    /// `x`, the left for one on `y`; in `polar()`, the center and the turn's start.
    Edge,
    /// The same tick at the crossed axis's end: the top, the right; in `polar()`,
    /// the rim and the turn's end.
    FarEdge,
}

impl Reach {
    fn of(reach: Option<&str>) -> Reach {
        match reach {
            Some("edge") => Reach::Edge,
            Some("far_edge") => Reach::FarEdge,
            _ => Reach::Panel,
        }
    }
}

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: rule
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_rule(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        // The whole plot spec's positions: which of the two this layer's table
        // answers is what places the rule, so the axis cannot be decided here.
        spec: &crate::ir::PlotSpec,
        cat_x: Option<&[String]>,
        cat_y: Option<&[String]>,
        color_map: &HashMap<String, String>,
        clip: &str,
        polar: Option<&Polar>,
        // Globe: the sentence unchanged again. A rule *holds* one coordinate and
        // spans the axis it does not name, whole — and holding a longitude
        // across every latitude is a **meridian** (a great semicircle, pole to
        // pole), holding a latitude across every longitude a **parallel** (a
        // small circle all the way round). Polar's spoke and ring, one space
        // over, cut at the limb like everything on the sphere.
        globe: Option<&crate::render::globe::Globe>,
        // Map: the frame arrives projected, which places a parallel exactly where
        // parallels are straight (a latitude sets a height alone) and a meridian at
        // one `x`. Under Equal Earth a meridian bends toward the poles, and on a map
        // of a region both bend, so each is drawn through the projection, the way
        // `write_grid` draws the panel's own lines.
        map: Option<&crate::render::geo::Geo>,
    ) {
        // `rule_axis` is the single statement of Law 7's second relaxation, and
        // the renderer asks it rather than re-deriving it — the same discipline
        // that keeps `slot_orient` from being re-read per mark. `None` means the
        // layer was refused by `check_rule`, so there is nothing to draw.
        let Some(axis) = rule_axis(spec, df, layer) else { return };
        let on_x = axis == Channel::X;

        // The *axis* name, not the layer's own column name: by the time a frame
        // reaches a mark it has been resolved onto the shared axis, so a layer
        // that named its own column is already reading under this one (spec §8,
        // and `resolve_positions` in `render::svg`).
        // A tally with that axis left unwritten writes its count under the empty
        // name, as every mark's measure column is named after its axis.
        let field = spec.axis_def(&axis).map_or("", |c| c.field.as_str());
        let cats = if on_x { cat_x } else { cat_y };
        let Some(vals) = super::positions(df, field, cats) else { return };

        let scale = if on_x { xs } else { ys };

        let st = &layer.style;
        // Each row is its own stroke, so its width and its opacity come from the
        // row, as its color and its dash do (`StrokeRows`).
        let each = super::StrokeRows::resolve(layer, df, whole, 1.5, 0.9);
        let set_color = super::set_color(layer);
        let dash_attr = pattern_dasharray(st.pattern.as_deref());
        let reach = Reach::of(st.reach.as_deref());

        // Color and dash are per *row* here, not per series: a rule has nothing
        // to connect, so each row is already its own segment and needs no
        // grouping pass at all. That absence is the mark's shape showing through
        // — `write_line` and `write_path` both open with one.
        let pattern_map = PatternMap::resolve(layer, df, whole);
        let color_field = layer.encodings.get(&Channel::Color).map(|c| c.field.as_str());
        let color_vals = color_field.and_then(|f| df.str_col(f));
        let cat_order = color_field.map(|f| crate::data::categories_across(&[df], f));

        // **Beside a category the rule spans the category's slot** (ruled
        // 2026-12-21), as wide as a bar standing there and narrowed by `dodge`
        // as a bar is: `rule * mean + x(species) + y(petal_length)` is a dash at
        // each species' mean. Flat only; `check_rule` refuses the slot elsewhere.
        let slots = rule_slot(spec, df, layer)
            .filter(|_| polar.is_none() && globe.is_none() && map.is_none())
            .and_then(|ch| {
                let field = spec.axis_def(&ch)?.field.as_str();
                let across_x = ch == Channel::X;
                let at = super::positions(df, field, if across_x { cat_x } else { cat_y })?;
                let (px, scale) = if across_x { (l.w(), xs) } else { (l.h(), ys) };
                let thick = super::bar_thickness_svg(&at, at.len(), px, scale, false);
                Some((at, thick, super::Dodge::resolve(layer, df, field)))
            });
        // The pixel extent of the dash on `row`, across the slot it stands in.
        let across = |row: usize| -> Option<(f64, f64)> {
            let (at, thick, dodge) = slots.as_ref()?;
            let p = *at.get(row)?;
            if !p.is_finite() {
                return None;
            }
            let c = if on_x { l.map_y(p, ys.0, ys.1) } else { l.map_x(p, xs.0, xs.1) }
                + dodge.as_ref().map_or(0.0, |d| d.offset_at(row, *thick));
            let half = thick * dodge.as_ref().map_or(1.0, |d| d.width_frac()) / 2.0;
            Some((c - half, c + half))
        };

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        let gone = super::left_out(df);
        for (row, &v) in vals.iter().enumerate() {
            if !v.is_finite() || gone(row) {
                continue;
            }
            let stroke = match (&set_color, &color_vals, &cat_order) {
                (Some(c), _, _) => c.clone(),
                (None, Some(cv), Some(order)) => {
                    let key = cv.get(row).map(String::as_str).unwrap_or("");
                    color_map.get(key).cloned().unwrap_or_else(|| {
                        let i = order.iter().position(|c| c == key).unwrap_or(0);
                        PALETTE_GOG[i % PALETTE_GOG.len()].to_string()
                    })
                }
                _ => PALETTE_GOG[0].to_string(),
            };
            let dash = pattern_map
                .as_ref()
                .map(|pm| pattern_dasharray(Some(pm.dash(pm.cat_at(row)))))
                .unwrap_or(dash_attr);
            let (stroke_w, stroke_o) = (each.width(row), each.opacity(row));
            let stroke_attrs = format!(
                r##"fill="none" stroke="{stroke}" stroke-width="{stroke_w}" stroke-opacity="{stroke_o:.3}"{dash} stroke-linecap="round""##
            );

            if let Some(g) = globe {
                // A held latitude past a pole is not a place, so there is no
                // parallel to draw; `check_globe` has already counted and said
                // it, and the meridian reading wraps like any bearing.
                if !on_x && v.abs() > 90.0 {
                    continue;
                }
                let runs = if on_x { g.held_meridian(v) } else { g.held_parallel(v) };
                for run in runs {
                    let points: String = run.iter()
                        .map(|(px, py)| format!("{px:.2},{py:.2}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    writeln!(svg, r##"    <polyline points="{points}" {stroke_attrs}/>"##)
                        .unwrap();
                }
                continue;
            }

            // **On a map of a region every rule is a curve** (ruled 2026-12-23), drawn
            // from the degree its row holds: the frame's own where it has one position,
            // and otherwise read back from the place its row was projected to.
            if let Some(geo) = map.filter(|g| !g.straight_parallels()) {
                let at = |ch: Channel| spec.axis_def(&ch).and_then(|d| df.float_col(&d.field))
                    .and_then(|c| c.get(row).copied());
                let degree = match (df.float_col(crate::render::geo::HELD_DEGREES), at(Channel::X), at(Channel::Y)) {
                    (Some(held), ..) => held.get(row).copied(),
                    (None, Some(x), Some(y)) => geo.place(x, y).map(|p| if on_x { p.0 } else { p.1 }),
                    _ => None,
                };
                let Some(degree) = degree.filter(|d| d.is_finite()) else { continue };
                let shown = geo.reach(xs, ys);
                let strokes = if on_x { geo.meridian(degree, shown, xs, ys) } else { geo.parallel(degree, shown, xs, ys) };
                for stroke in strokes {
                    let mut px: Vec<(f64, f64)> = stroke.iter()
                        .map(|p| (l.map_x(p.0, xs.0, xs.1), l.map_y(p.1, ys.0, ys.1))).collect();
                    // An edge tick follows its own line in from the panel's edge, and a
                    // line that does not meet that edge has none there.
                    if reach != Reach::Panel {
                        let (edge, side) = match (on_x, reach) {
                            (true, Reach::Edge) => (l.y1, edge_len(l.h())),
                            (true, _) => (l.y0, edge_len(l.h())),
                            (false, Reach::Edge) => (l.x0, edge_len(l.w())),
                            (false, _) => (l.x1, edge_len(l.w())),
                        };
                        let depth = |p: &(f64, f64)| ((if on_x { p.1 } else { p.0 }) - edge).abs();
                        if depth(&px[0]) > 0.01 { px.reverse(); }
                        if depth(&px[0]) > 0.01 { continue; }
                        let stop = px.iter().position(|p| depth(p) >= side).unwrap_or(px.len() - 1);
                        if stop > 0 {
                            let (a, b) = (px[stop - 1], px[stop]);
                            let t = ((side - depth(&a)) / (depth(&b) - depth(&a)).max(1e-9)).clamp(0.0, 1.0);
                            px.truncate(stop);
                            px.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
                        }
                    }
                    let points: Vec<String> = px.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect();
                    writeln!(svg, r##"    <polyline points="{}" {stroke_attrs}/>"##, points.join(" ")).unwrap();
                }
                continue;
            }

            // **A meridian on an Equal Earth map is a curve.** It was drawn straight
            // up through the place its row was projected to, so it met the true
            // meridian at that one latitude and missed it everywhere else: at
            // 90°E it sat well right of the points at 60° and 80°. The longitude is
            // recovered at the row's own latitude (the equator for a table with no
            // latitude column, where `project_frame` placed it), and the curve runs
            // between the latitudes at the panel's bottom and top edges.
            if let Some(geo) = map.filter(|g| on_x && !g.straight_meridians()) {
                let lat = spec.axis_def(&Channel::Y)
                    .and_then(|d| df.float_col(&d.field))
                    .and_then(|ys| ys.get(row).copied())
                    .filter(|y| y.is_finite())
                    .map_or(0.0, |y| geo.lat_at_y(y));
                let lon = geo.lon_at(v, lat);
                let (south, north) = (geo.lat_at_y(ys.0.min(ys.1)), geo.lat_at_y(ys.0.max(ys.1)));
                let at = |lat: f64| {
                    let (px, py) = geo.project(lon, lat);
                    (l.map_x(px, xs.0, xs.1), l.map_y(py, ys.0, ys.1))
                };
                if reach == Reach::Edge {
                    // A rug tick stands where the meridian meets the bottom edge.
                    let (px, _) = at(south);
                    writeln!(svg,
                        r##"    <line x1="{px:.2}" y1="{:.2}" x2="{px:.2}" y2="{:.2}" {stroke_attrs}/>"##,
                        l.y1, l.y1 - edge_len(l.h())
                    ).unwrap();
                } else if reach == Reach::FarEdge {
                    // And at the far edge, where it meets the top.
                    let (px, _) = at(north);
                    writeln!(svg,
                        r##"    <line x1="{px:.2}" y1="{:.2}" x2="{px:.2}" y2="{:.2}" {stroke_attrs}/>"##,
                        l.y0, l.y0 + edge_len(l.h())
                    ).unwrap();
                } else {
                    let points: Vec<String> = (0..=MERIDIAN_STEPS)
                        .map(|k| at(south + (north - south) * k as f64 / MERIDIAN_STEPS as f64))
                        .map(|(px, py)| format!("{px:.2},{py:.2}"))
                        .collect();
                    writeln!(svg, r##"    <polyline points="{}" {stroke_attrs}/>"##, points.join(" "))
                        .unwrap();
                }
                continue;
            }

            let u = unit_norm(v, scale);
            match polar {
                // Bent, the sentence reads as the two shapes a circle has. On the
                // angular axis the rule spans the radius whole — a spoke; on the
                // radial axis it spans the turn whole — a ring.
                Some(p) => {
                    if on_x {
                        let theta = p.angle(u);
                        // "The start of the other axis" is the center, which is
                        // where a flat x-rule's ticks sit on the bottom edge, and
                        // its end is the rim, where they sit on the top. The same
                        // rule, bent.
                        let (inner, outer) = match reach {
                            Reach::Panel => (0.0, p.r_max),
                            Reach::Edge => (0.0, edge_len(p.r_max)),
                            Reach::FarEdge => (p.r_max - edge_len(p.r_max), p.r_max),
                        };
                        let (x0, y0) = p.polar_px(theta, inner);
                        let (x1, y1) = p.polar_px(theta, outer);
                        writeln!(svg,
                            r##"    <line x1="{x0:.2}" y1="{y0:.2}" x2="{x1:.2}" y2="{y1:.2}" {stroke_attrs}/>"##
                        ).unwrap();
                    } else {
                        let r = p.radius(u);
                        if reach != Reach::Panel {
                            // A stub of the turn, sampled: the arc is the one
                            // shape here that is not a straight line or a whole
                            // circle, and a few segments draw it exactly enough.
                            // It stands at the turn's start, or at its end.
                            let sweep = edge_len(p.r_max) / p.r_max.max(1e-9);
                            let from = if reach == Reach::FarEdge { 1.0 - sweep } else { 0.0 };
                            let pts: Vec<String> = (0..=ARC_STEPS)
                                .map(|i| {
                                    let t = i as f64 / ARC_STEPS as f64;
                                    let (px, py) = p.polar_px(p.angle(from + t * sweep), r);
                                    format!("{px:.2},{py:.2}")
                                })
                                .collect();
                            writeln!(svg,
                                r##"    <polyline points="{}" {stroke_attrs}/>"##,
                                pts.join(" ")
                            ).unwrap();
                        } else {
                            writeln!(svg,
                                r##"    <circle cx="{:.2}" cy="{:.2}" r="{r:.2}" {stroke_attrs}/>"##,
                                p.cx, p.cy
                            ).unwrap();
                        }
                    }
                }
                // Flat: a straight line across the panel, or a tick standing on
                // the start of the axis it crosses — the bottom for a rule on x,
                // the left for one on y — or on its end, the top or the right.
                None if slots.is_some() => {
                    let Some((a, b)) = across(row) else { continue };
                    if on_x {
                        let px = l.map_x(v, xs.0, xs.1);
                        writeln!(svg,
                            r##"    <line x1="{px:.2}" y1="{a:.2}" x2="{px:.2}" y2="{b:.2}" {stroke_attrs}/>"##
                        ).unwrap();
                    } else {
                        let py = l.map_y(v, ys.0, ys.1);
                        writeln!(svg,
                            r##"    <line x1="{a:.2}" y1="{py:.2}" x2="{b:.2}" y2="{py:.2}" {stroke_attrs}/>"##
                        ).unwrap();
                    }
                }
                None => {
                    if on_x {
                        let px = l.map_x(v, xs.0, xs.1);
                        let (y0, y1) = match reach {
                            Reach::Panel => (l.y1, l.y0),
                            Reach::Edge => (l.y1, l.y1 - edge_len(l.h())),
                            Reach::FarEdge => (l.y0, l.y0 + edge_len(l.h())),
                        };
                        writeln!(svg,
                            r##"    <line x1="{px:.2}" y1="{y0:.2}" x2="{px:.2}" y2="{y1:.2}" {stroke_attrs}/>"##
                        ).unwrap();
                    } else {
                        let py = l.map_y(v, ys.0, ys.1);
                        let (x0, x1) = match reach {
                            Reach::Panel => (l.x0, l.x1),
                            Reach::Edge => (l.x0, l.x0 + edge_len(l.w())),
                            Reach::FarEdge => (l.x1, l.x1 - edge_len(l.w())),
                        };
                        writeln!(svg,
                            r##"    <line x1="{x0:.2}" y1="{py:.2}" x2="{x1:.2}" y2="{py:.2}" {stroke_attrs}/>"##
                        ).unwrap();
                    }
                }
            }
        }

        writeln!(svg, "  </g>").unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_legal_reach_is_read_and_anything_else_is_the_panel() {
        // `REACHES` is the list the legality check holds a sentence to, so a
        // value added there and not here would draw as a reference line.
        let read: Vec<Reach> = crate::legality::REACHES.iter().map(|r| Reach::of(Some(r))).collect();
        assert_eq!(read, [Reach::Panel, Reach::Edge, Reach::FarEdge]);
        assert_eq!(Reach::of(None), Reach::Panel);
    }

    #[test]
    fn an_edge_reach_is_a_short_fraction_of_the_axis_held_between_two_bounds() {
        // The derived length tracks the panel between the clamps, and stops
        // tracking it outside them — a tick stays visible in a small facet and
        // never becomes a second plot in a large one.
        assert!(edge_len(200.0) > edge_len(150.0), "it tracks the panel between the bounds");
        assert_eq!(edge_len(10.0), EDGE_MIN, "a tiny panel still shows a tick");
        assert_eq!(edge_len(10_000.0), EDGE_MAX, "a huge panel does not grow a second plot");
        assert!(edge_len(300.0) < 300.0 * 0.1, "a rug is short compared with the panel");
    }
}
