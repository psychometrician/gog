//! The `path` mark — one stroke per series, through the rows **in data order**.
//!
//! Deliberately built as `write_line`'s twin, and the diff is the point: the
//! line's `by_x` closure sorts each series' indices before stroking them, and
//! this file has no such closure. Everything else — the grouping precedence, the
//! colors, the dash, the polar placement — is shared code called the same way,
//! because a path and a line differ in *vertex order* and in nothing else.
//!
//! What that one difference buys is a **direction**, which is what an arrowhead
//! needs and what a line cannot supply (its last vertex is wherever the domain
//! ends). So `style(arrow = )` lives here, and the head is drawn as an explicit
//! polygon rather than an SVG `<marker>`: a marker is one backend's mechanism
//! (Law 9), and a def-per-color is machinery this does not need.
//!
//! It also buys the **third dimension**, and for the same reason: an order is not
//! a property of any axis, so it means what it meant when the plane becomes a
//! cube, while a line's sort-by-`x` does not (`legality::rule_for` states it).
//! `path` is the only stroke that draws in `space`.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer};
use crate::render::palette::PALETTE_GOG;
use crate::render::pattern::{pattern_dasharray, PatternMap};
use crate::render::polar::Polar;
use crate::render::project;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::{Layout, Whole};

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: path
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_path(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        // Either axis may carry categories — a path's two positions are the same
        // kind of thing (`rule_for`), so unlike `line` it reads both.
        cat_x: Option<&[String]>,
        cat_y: Option<&[String]>,
        color_map: &HashMap<String, String>,
        // The sequential ramp, for the other reading of `color`: a measure along
        // the route rather than a category naming the series (`StrokeRamp`).
        ramp: &[String],
        clip: &str,
        // 3-D: when `scene` is `Some`, the vertices are normalized into the unit
        // cube, projected, and the *segments* depth-sorted. When `None` this is
        // the ordinary flat route and `zs`/`z_field` go unread.
        zs: (f64, f64), z_field: &str,
        scene: Option<&project::Scene>,
        // Polar: the vertices ride round the circle and the route becomes a
        // spiral. No closing segment — see `mark_draws_in_space`. The two spaces
        // are exclusive (`check_polar` refuses `polar()` with a `z`), so at most
        // one of `scene`/`polar` is ever `Some`.
        polar: Option<&Polar>,
        // Globe: the route runs along **great circles** — a joined segment is
        // what its endpoints assert lies between them, and on a sphere that is
        // the geodesic (Wilkinson §13.1.7) — resampled, culled to the facing
        // hemisphere, and cut where it crosses the limb. Exclusive with both
        // other spaces (`check_globe`), so at most one of the three is `Some`.
        globe: Option<&crate::render::globe::Globe>,
    ) {
        // A cluster's elbow vertices sit at *slot* positions the transform
        // computed — leaf k at k, a merge midway between its children — which
        // are fractions no category lookup can produce. So on a frame that
        // publishes them, the leaf axis reads the published coordinate; the
        // column itself stays categorical and the axis keeps its labels.
        let cluster_at = df.float_col(crate::transform::CLUSTER_AT).is_some();
        let x_key = if cluster_at
            && df.float_col(x_field).is_none() && df.str_col(x_field).is_some()
            { crate::transform::CLUSTER_AT } else { x_field };
        let y_key = if cluster_at
            && df.float_col(y_field).is_none() && df.str_col(y_field).is_some()
            { crate::transform::CLUSTER_AT } else { y_field };
        let Some(x_vals) = super::positions(df, x_key, cat_x) else { return };
        let Some(y_vals) = super::positions(df, y_key, cat_y) else { return };
        // The published coordinate counts slots in the leaf column's level
        // order, and a categorical **y** axis draws its slots reversed (first
        // category at the top). Reversal is affine, so reflecting the
        // coordinate lands every vertex — leaves and midpoints alike — on the
        // slot its leaf label already occupies.
        let y_vals: std::borrow::Cow<'_, [f64]> =
            if y_key == crate::transform::CLUSTER_AT {
                let n = cat_y.map(<[String]>::len).unwrap_or(0) as f64;
                std::borrow::Cow::Owned(
                    y_vals.iter().map(|v| (n - 1.0) - v).collect())
            } else {
                y_vals
            };
        let y_vals = super::placed(df, y_vals);
        // `z` is continuous-only on a path (`rule_for`), so unlike x and y it has
        // no category branch to resolve.
        let z_vals: &[f64] = match scene {
            None => &[],
            Some(_) => df.float_col(z_field).map(Vec::as_slice).unwrap_or(&[]),
        };
        let n = if scene.is_some() {
            x_vals.len().min(y_vals.len()).min(z_vals.len())
        } else {
            x_vals.len().min(y_vals.len())
        };
        if n < 2 { return; }

        // Grouping: color first (it also colors the strokes), then `group`, then
        // a mapped `pattern` — `write_line`'s precedence, unchanged, so a split
        // path and a split line separate on the same rule.
        let pattern_map = PatternMap::resolve(layer, df, whole);
        // A *measured* color varies along the route and so does not split it
        // into series; only a categorical one does. `group` still splits either
        // way, so one ramped route per glider is `color(altitude) + group(glider)`.
        // A contour measures itself by the level it was cut at, and nothing binds it
        // — the same courtesy `zone * bin` does for `color` and `bar * bin` for `y`.
        // So an unbound `path * density` reads its own synthesized column off the
        // ramp, which is what makes the color bar beside it true. Only a reading that
        // wrote `level` may: a plain path over a table that happens to hold a numeric
        // `level` column was ramped by it with no `color()` written and no key, a
        // column read for what it was called (spec §8, the column rules' fourth).
        let reads_its_level =
            crate::legality::color_measure(layer) == Some(crate::transform::FIELD_LEVEL);
        let ramp_color = super::StrokeRamp::resolve(layer, df, whole, ramp).or_else(|| {
            (reads_its_level && layer.encodings.get(&Channel::Color).is_none()).then(|| {
                super::StrokeRamp::of(df, whole, crate::transform::FIELD_LEVEL, ramp, None)
            }).flatten()
        });
        let color_field = layer.encodings.get(&Channel::Color)
            .map(|c| c.field.as_str())
            .filter(|_| ramp_color.is_none());
        let group_field = color_field
            .or_else(|| layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()))
            .or_else(|| pattern_map.as_ref().map(|pm| pm.field()));

        // No zigzag warning here, and that absence is the mark's whole point. On a
        // `line`, many ungrouped rows connected in x order are usually an accident
        // worth reporting; on a `path`, connecting the rows in the order given *is*
        // what was asked for, so the same shape is the intent rather than the bug.
        let st = &layer.style;
        // A width and an opacity, set or mapped. A mapped one changes along the
        // route run by run, as a measured color does (spec §6, decided 2026-11-13);
        // `stroke_mode` says how such a route is written, flat and in the cube.
        let stroke_rows = super::StrokeRows::resolve(layer, df, whole, 2.0, 1.0);
        let mode = super::stroke_mode(&stroke_rows, ramp_color.is_some(), scene.is_some());
        let stroke_w = stroke_rows.width(0);
        let stroke_o = stroke_rows.set_opacity();
        let set_color = super::set_color(layer);
        let round = crate::render::stroke::Look {
            start: crate::render::stroke::Cap::Round,
            end: crate::render::stroke::Cap::Round,
            join: crate::render::stroke::Join::Round,
        };
        // The ink of the segment joining two rows of a series, and of the row an
        // arrowhead's tip sits on (its own value, as its color already is).
        let ink_of = |a: usize, b: usize, stroke: &str, group: Option<f64>| super::Ink {
            color: match &ramp_color {
                Some(rc) => rc.segment(a, b),
                None => stroke.to_string(),
            },
            width: stroke_rows.segment_width(a, b),
            opacity: if group.is_some() { 1.0 } else { stroke_rows.segment_opacity(a, b) },
        };
        let dash_attr = pattern_dasharray(st.pattern.as_deref());
        let arrow = st.arrow.as_deref();

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        // One series per group, each in the table's own row order; nothing is
        // sorted. A row with a missing position, or one no scale can place,
        // **breaks** the route there: the rows before it and the rows after it
        // are two strokes, not one joined across a place nobody recorded
        // (`marks::runs`, and `svg::with_breaks`, which puts such a row back).
        let mut series: Vec<(Vec<usize>, String, &'static str)> = Vec::new();
        let keep = |b: &[usize]| super::runs(b, |i| {
            x_vals[i].is_finite() && y_vals[i].is_finite()
                && (scene.is_none() || z_vals[i].is_finite())
        });

        if group_field.is_some() {
            let Some(parts) = super::split_series(
                df, n, color_field,
                layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()),
                pattern_map.as_ref().map(|pm| pm.field()),
            ) else {
                writeln!(svg, "  </g>").unwrap();
                return;
            };
            for (gi, part) in parts.iter().enumerate() {
                let stroke = if let Some(c) = &set_color {
                    c.clone()
                } else if color_field.is_some() {
                    color_map.get(part.color_key.as_str()).cloned()
                        .unwrap_or_else(|| PALETTE_GOG[gi % PALETTE_GOG.len()].to_string())
                } else {
                    PALETTE_GOG[0].to_string()
                };
                let dash = pattern_map.as_ref()
                    .and_then(|pm| part.rows.first().map(|&r| pattern_dasharray(Some(pm.dash(pm.cat_at(r))))))
                    .unwrap_or(dash_attr);
                for run in keep(&part.rows) {
                    series.push((run, stroke.clone(), dash));
                }
            }
        } else {
            let idxs: Vec<usize> = (0..n).collect();
            for run in keep(&idxs) {
                series.push((
                    run,
                    set_color.clone().unwrap_or_else(|| PALETTE_GOG[0].to_string()),
                    dash_attr,
                ));
            }
        }

        // A contour's **rings** break the stroke, and neither `color` nor `group`
        // can do it: one level often encloses two separate modes, so two rings share
        // a level, and joining them into one polyline would draw a segment straight
        // across the valley between them. So the ring is what ends a stroke and the
        // level is what colors it — two questions, two columns (spec §5).
        //
        // Read as *runs* rather than as a grouping, because the transform emits each
        // ring's vertices consecutively and in traversal order. That keeps it right
        // underneath a `color`/`group` split too: each group's rows are already
        // contiguous, so splitting runs inside a series never reaches across one.
        // A cluster's **merges** break the stroke the same way, under their own
        // column: a contour ring and a merge are different facts, but each is
        // the thing that ends a run.
        let run_col = df.float_col(crate::transform::FIELD_RING)
            .or_else(|| df.float_col(crate::transform::CLUSTER_MERGE));
        let series = match run_col {
            None => series,
            Some(ring) => series.into_iter().flat_map(|(idxs, stroke, dash)| {
                let mut out: Vec<(Vec<usize>, String, &'static str)> = Vec::new();
                for i in idxs {
                    let continues = out.last()
                        .and_then(|(prev, ..)| prev.last().copied())
                        .is_some_and(|p| ring.get(p) == ring.get(i));
                    match out.last_mut() {
                        Some(run) if continues => run.0.push(i),
                        _ => out.push((vec![i], stroke.clone(), dash)),
                    }
                }
                out
            }).collect(),
        };

        // The 3-D branch. A stroke that runs through the cube has no single depth
        // to sort by — its far end and its near end are different distances from
        // the camera — so the unit that can be ordered is the **segment**, and the
        // segments of every series are ordered *together*. Sorting per series
        // instead would put one whole route in front of another, which is exactly
        // wrong for two coils that thread through each other: the correct picture
        // has them interleaving, each hiding the other where it passes in front.
        if let Some(sc) = scene {
            let mut pieces: Vec<(f64, String)> = Vec::new();
            for (idxs, stroke, dash) in &series {
                if idxs.len() < 2 { continue; }
                let pts: Vec<(f64, f64, f64)> = idxs.iter().map(|&i| {
                    let p = sc.to_screen(
                        unit_norm(x_vals[i], xs),
                        unit_norm(y_vals[i], ys),
                        unit_norm(z_vals[i], zs),
                    );
                    (p.x, p.y, p.depth)
                }).collect();

                // A route whose width or opacity changes along it, or that is drawn
                // under a set opacity below 1, is tiled: each segment is still its
                // own piece for the depth sort, and neighbors meet on a shared edge
                // instead of overlapping caps that would bead at every vertex.
                if let super::StrokeMode::Tiled { seam, .. } = mode {
                    let last = pts.len() - 1;
                    let tip = |r: usize| ink_of(idxs[r], idxs[r], stroke, None);
                    let (mut route, mut look, mut first) = (pts.clone(), round, 0usize);
                    if matches!(arrow, Some("start") | Some("both")) {
                        let (r, cut) = trim3(&route, false, super::head_depth(tip(0).width));
                        route = r;
                        first = cut;
                        look.start = crate::render::stroke::Cap::Butt;
                    }
                    if matches!(arrow, Some("end") | Some("both")) {
                        route = trim3(&route, true, super::head_depth(tip(last).width)).0;
                        look.end = crate::render::stroke::Cap::Butt;
                    }
                    let ink = |j: usize| {
                        let k = (first + j).min(last - 1);
                        ink_of(idxs[k], idxs[k + 1], stroke, None)
                    };
                    pieces.extend(super::tiled_pieces(&route, &ink, look, seam, dash));
                    let ends: &[((f64, f64, f64), (f64, f64, f64), usize)] = &match arrow {
                        Some("end")   => vec![(pts[last - 1], pts[last], last)],
                        Some("start") => vec![(pts[1], pts[0], 0)],
                        Some("both")  => vec![(pts[last - 1], pts[last], last), (pts[1], pts[0], 0)],
                        _ => vec![],
                    };
                    for &(from, tip_at, tip_row) in ends {
                        let t = tip(tip_row);
                        if let Some(tri) = super::head_points((from.0, from.1), (tip_at.0, tip_at.1), t.width) {
                            pieces.push((tip_at.2, format!(
                                "    <polygon points=\"{tri}\" fill=\"{}\" \
                                 fill-opacity=\"{:.3}\" stroke=\"none\"/>\n", t.color, t.opacity)));
                        }
                    }
                    continue;
                }

                // Each segment is its own element, so the dash phase is carried
                // along the route by `segment_svg` — the same writer the flat
                // ramped stroke uses, because the two need the same thing for
                // the same reason.
                let mut run = 0.0_f64;
                for (k, w) in pts.windows(2).enumerate() {
                    let (a, b) = (w[0], w[1]);
                    if !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) {
                        continue;
                    }
                    // A measured color is read off the segment; a categorical
                    // one (or none) is the series' single hue.
                    let c = match &ramp_color {
                        Some(rc) => rc.segment(idxs[k], idxs[k + 1]),
                        None => stroke.clone(),
                    };
                    pieces.push((
                        (a.2 + b.2) / 2.0,
                        super::segment_svg((a.0, a.1), (b.0, b.1), &c,
                            stroke_w, stroke_o, dash, run),
                    ));
                    run += super::seg_len((a.0, a.1), (b.0, b.1));
                }

                // A head sorts in at its tip's depth like any other piece, so an
                // arrow that ends at the back of the cube is covered by whatever
                // passes in front of it — the same rule as the stroke it caps.
                let last = pts.len() - 1;
                // Each end carries the row its tip sits on, so a ramped route's
                // head takes the color of the value it ends at rather than a
                // hue the stroke never shows there.
                let ends: &[((f64, f64, f64), (f64, f64, f64), usize)] = &match arrow {
                    Some("end")   => vec![(pts[last - 1], pts[last], last)],
                    Some("start") => vec![(pts[1], pts[0], 0)],
                    Some("both")  => vec![(pts[last - 1], pts[last], last), (pts[1], pts[0], 0)],
                    _ => vec![],
                };
                for &(from, tip, tip_row) in ends {
                    if let Some(tri) = super::head_points((from.0, from.1), (tip.0, tip.1), stroke_w) {
                        let c = match &ramp_color {
                            Some(rc) => rc.segment(idxs[tip_row], idxs[tip_row]),
                            None => stroke.clone(),
                        };
                        pieces.push((tip.2, format!(
                            "    <polygon points=\"{tri}\" fill=\"{c}\" \
                             fill-opacity=\"{stroke_o:.3}\" stroke=\"none\"/>\n")));
                    }
                }
            }
            // Far to near: a larger depth is farther from the camera, so painting
            // descending leaves the nearest piece on top.
            pieces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            for (_, piece) in &pieces {
                svg.push_str(piece);
            }
            writeln!(svg, "  </g>").unwrap();
            return;
        }

        // The globe branch. Each pair of consecutive rows becomes a geodesic,
        // resampled on the sphere and culled to the facing hemisphere, so a
        // route bends the way the surface does and stops at the limb instead of
        // shortcutting across the page. The dash phase keeps accumulating over
        // what is drawn, so the route's texture continues where it re-emerges.
        if let Some(g) = globe {
            for (idxs, stroke, dash) in &series {
                if idxs.len() < 2 { continue; }
                // Every sample, tagged with the pair it belongs to so a ramped
                // route colors each piece by the rows it joins.
                let mut tagged: Vec<(f64, f64, usize)> =
                    vec![(x_vals[idxs[0]], y_vals[idxs[0]], 0)];
                for k in 0..idxs.len() - 1 {
                    let a = (x_vals[idxs[k]], y_vals[idxs[k]]);
                    let b = (x_vals[idxs[k + 1]], y_vals[idxs[k + 1]]);
                    for s in crate::render::globe::geodesic(a, b) {
                        tagged.push((s.0, s.1, k));
                    }
                }
                // Cull and split at the limb: a chain ends where the sphere
                // hides the route. (A geodesic between two visible places stays
                // visible — a hemisphere is geodesically convex — so a cut only
                // happens where a route genuinely goes behind.)
                let mut chains: Vec<Vec<(f64, f64, usize)>> = Vec::new();
                let mut open = false;
                for &(lon, lat, k) in &tagged {
                    match g.place(lon, lat) {
                        Some(s) => {
                            if !open {
                                chains.push(Vec::new());
                                open = true;
                            }
                            chains.last_mut().unwrap().push((s.x, s.y, k));
                        }
                        None => open = false,
                    }
                }
                let mut run = 0.0_f64;
                // A tiled route, or a faded one, is grouped per series so the group
                // fades every chain of it and its heads together.
                let group = match mode {
                    super::StrokeMode::Tiled { group, .. } => group,
                    super::StrokeMode::Faded(o) => Some(o),
                    super::StrokeMode::Plain => None,
                };
                if let Some(o) = group { writeln!(svg, r#"    <g opacity="{o:.3}">"#).unwrap(); }
                for chain in &chains {
                    if chain.len() < 2 { continue; }
                    if let super::StrokeMode::Tiled { seam, group } = mode {
                        let pts: Vec<(f64, f64)> = chain.iter().map(|&(x, y, _)| (x, y)).collect();
                        let ink = |j: usize| {
                            let k = chain[j + 1].2.min(idxs.len() - 2);
                            ink_of(idxs[k], idxs[k + 1], stroke, group)
                        };
                        run = super::write_tiled_runs(svg, &pts, &ink, round, seam, dash, run);
                        continue;
                    }
                    if let Some(rc) = &ramp_color {
                        // A geodesic is resampled into many short pieces of one
                        // pair's color, so its runs are long even where the ramp
                        // changes at every row.
                        let pts: Vec<(f64, f64)> = chain.iter().map(|&(x, y, _)| (x, y)).collect();
                        let color_of = |j: usize| {
                            let k = chain[j + 1].2.min(idxs.len() - 2);
                            rc.segment(idxs[k], idxs[k + 1])
                        };
                        run = super::write_ramped_runs(svg, &pts, &color_of,
                            stroke_w, if group.is_some() { 1.0 } else { stroke_o }, dash, run, "round", "round");
                    } else {
                        let points: String = chain.iter()
                            .map(|(px, py, _)| format!("{px:.2},{py:.2}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        writeln!(svg,
                            r##"    <polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="{stroke_w}" stroke-opacity="{stroke_o:.3}"{dash} stroke-linejoin="round" stroke-linecap="round"/>"##
                        ).unwrap();
                        for w in chain.windows(2) {
                            run += super::seg_len((w[0].0, w[0].1), (w[1].0, w[1].1));
                        }
                    }
                }
                // A head is drawn only when the end it caps is visible: an
                // arrow pointing at a place behind the sphere would name a
                // direction the reader cannot check.
                let head_at = |chain_pts: &[(f64, f64, usize)], row: usize| {
                    let m = chain_pts.len();
                    (m >= 2).then(|| {
                        let (from, tip) = (chain_pts[m - 2], chain_pts[m - 1]);
                        (from, tip, row)
                    })
                };
                let mut heads: Vec<((f64, f64, usize), (f64, f64, usize), usize)> = Vec::new();
                let last_visible = g.front(x_vals[idxs[idxs.len() - 1]], y_vals[idxs[idxs.len() - 1]]);
                let first_visible = g.front(x_vals[idxs[0]], y_vals[idxs[0]]);
                if matches!(arrow, Some("end") | Some("both")) && last_visible {
                    if let Some(h) = chains.last().and_then(|c| head_at(c, idxs.len() - 1)) {
                        heads.push(h);
                    }
                }
                if matches!(arrow, Some("start") | Some("both")) && first_visible {
                    if let Some(c) = chains.first() {
                        if c.len() >= 2 {
                            heads.push((c[1], c[0], 0));
                        }
                    }
                }
                for (from, tip, tip_row) in heads {
                    let t = ink_of(idxs[tip_row], idxs[tip_row], stroke, group);
                    let w = if matches!(mode, super::StrokeMode::Tiled { .. }) { t.width } else { stroke_w };
                    if let Some(tri) = super::head_points((from.0, from.1), (tip.0, tip.1), w) {
                        let o = if matches!(mode, super::StrokeMode::Tiled { .. }) || group.is_some() { t.opacity } else { stroke_o };
                        writeln!(svg,
                            r##"    <polygon points="{tri}" fill="{}" fill-opacity="{o:.3}" stroke="none"/>"##, t.color
                        ).unwrap();
                    }
                }
                if group.is_some() { writeln!(svg, "    </g>").unwrap(); }
            }
            writeln!(svg, "  </g>").unwrap();
            return;
        }

        // A head marks a start or an end that comes from the data, so an end the
        // map's seam cut made carries none (ruled 2026-12-06, `geo::SEAM_CUT`).
        let seam_cut = df.float_col(crate::render::geo::SEAM_CUT);
        let from_data = |row: usize| !seam_cut.is_some_and(|c| c.get(row).is_some_and(|&v| v > 0.0));
        for (idxs, stroke, dash) in &series {
            if idxs.len() < 2 { continue; }
            let head_start = matches!(arrow, Some("start") | Some("both")) && from_data(idxs[0]);
            let head_end = matches!(arrow, Some("end") | Some("both")) && from_data(idxs[idxs.len() - 1]);
            let heads = |pts: &[(f64, f64)], last: usize| -> Vec<((f64, f64), (f64, f64), usize)> {
                let mut ends = Vec::new();
                if head_end { ends.push((pts[last - 1], pts[last], last)); }
                if head_start { ends.push((pts[1], pts[0], 0)); }
                ends
            };
            // **A cluster tree bends into the circle** (2026-11-28). Each segment
            // of an elbow holds one coordinate: a join's bar holds its distance,
            // a riser its leaf's slot. In `polar()` the one that holds the radius
            // is an arc, the rule a step's tread follows (§15: a held value is an
            // arc, an interpolated one a chord), cut into chords within 0.1 px
            // so every writer below draws it as it draws any route. Which held
            // span bends is read off the structure the transform wrote, never
            // guessed from two rows that happen to share a value, so an ordinary
            // path keeps its chords. `seg_of` names the row segment each drawn
            // segment belongs to, for the color, the width and the heads.
            let mut pts: Vec<(f64, f64)> = vec![super::place(l, polar, x_vals[idxs[0]], y_vals[idxs[0]], xs, ys)];
            let mut seg_of: Vec<usize> = Vec::with_capacity(idxs.len());
            for k in 0..idxs.len() - 1 {
                let (a, b) = (idxs[k], idxs[k + 1]);
                let held = polar.filter(|_| cluster_at
                    && (y_vals[a] - y_vals[b]).abs() < 1e-12
                    && (x_vals[a] - x_vals[b]).abs() > 1e-12);
                match held {
                    Some(p) => {
                        let arc = p.hold_points(unit_norm(x_vals[a], xs), unit_norm(x_vals[b], xs),
                            unit_norm(y_vals[a], ys), stroke_w, 0.1);
                        seg_of.extend(std::iter::repeat(k).take(arc.len()));
                        pts.extend(arc);
                    }
                    None => {
                        pts.push(super::place(l, polar, x_vals[b], y_vals[b], xs, ys));
                        seg_of.push(k);
                    }
                }
            }
            // The row a drawn point ends: the first point is the first row's, and
            // every other closes a segment of the row segment `seg_of` names.
            let row_of = |pi: usize| if pi == 0 { 0 } else { seg_of[pi - 1] + 1 };
            let last = pts.len() - 1;
            // A route whose width or opacity changes along it is tiled. An arrowed
            // end stops at the head's base, so the head and the stroke share an
            // edge instead of painting the end twice.
            if let super::StrokeMode::Tiled { seam, group } = mode {
                let tip = |r: usize| ink_of(idxs[row_of(r)], idxs[row_of(r)], stroke, group);
                let (mut route, mut look, mut first) = (pts.clone(), round, 0usize);
                if head_start {
                    route = crate::render::stroke::trim(&route, false, super::head_depth(tip(0).width));
                    first = pts.len() - route.len();
                    look.start = crate::render::stroke::Cap::Butt;
                }
                if head_end {
                    route = crate::render::stroke::trim(&route, true, super::head_depth(tip(last).width));
                    look.end = crate::render::stroke::Cap::Butt;
                }
                let ink = |j: usize| {
                    let k = seg_of[(first + j).min(last - 1)];
                    ink_of(idxs[k], idxs[k + 1], stroke, group)
                };
                if let Some(o) = group { writeln!(svg, r#"    <g opacity="{o:.3}">"#).unwrap(); }
                super::write_tiled_runs(svg, &route, &ink, look, seam, dash, 0.0);
                for (from, tip_at, tip_row) in heads(&pts, last) {
                    let t = tip(tip_row);
                    if let Some(tri) = super::head_points(from, tip_at, t.width) {
                        writeln!(svg,
                            r##"    <polygon points="{tri}" fill="{}" fill-opacity="{:.3}" stroke="none"/>"##,
                            t.color, t.opacity
                        ).unwrap();
                    }
                }
                if group.is_some() { writeln!(svg, "    </g>").unwrap(); }
                continue;
            }
            // A measured color cannot ride one `<polyline>` — an element takes
            // one `stroke` — so the route is emitted segment by segment, each
            // carrying the ramp color of the rows it joins. A categorical route
            // keeps the single polyline, byte for byte. Under a set opacity below
            // 1, the runs and the heads are drawn opaque inside one group that
            // fades the route, so nothing is painted twice.
            let faded = match mode { super::StrokeMode::Faded(o) => Some(o), _ => None };
            if let Some(f) = faded { writeln!(svg, r#"    <g opacity="{f:.3}">"#).unwrap(); }
            let stroke_o = if faded.is_some() { 1.0 } else { stroke_o };
            if let Some(rc) = &ramp_color {
                super::write_ramped_runs(svg, &pts, &|k| rc.segment(idxs[seg_of[k]], idxs[seg_of[k] + 1]),
                    stroke_w, stroke_o, dash, 0.0, "round", "round");
            } else {
            let points: String = pts.iter()
                .map(|(px, py)| format!("{px:.2},{py:.2}"))
                .collect::<Vec<_>>()
                .join(" ");
            writeln!(svg,
                r##"    <polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="{stroke_w}" stroke-opacity="{stroke_o:.3}"{dash} stroke-linejoin="round" stroke-linecap="round"/>"##
            ).unwrap();
            }

            // The heads, drawn after the stroke so they sit on top of it. A dashed
            // path gets a solid head: the dash is the *route's* texture, and a head
            // chopped into dashes stops reading as an arrow.
            for (from, tip, tip_row) in heads(&pts, last) {
                if let Some(tri) = super::head_points(from, tip, stroke_w) {
                    // A ramped route's head takes the color of the value it ends
                    // at, so the arrow agrees with the stroke it caps.
                    let c = match &ramp_color {
                        Some(rc) => rc.segment(idxs[row_of(tip_row)], idxs[row_of(tip_row)]),
                        None => stroke.clone(),
                    };
                    writeln!(svg,
                        r##"    <polygon points="{tri}" fill="{c}" fill-opacity="{stroke_o:.3}" stroke="none"/>"##
                    ).unwrap();
                }
            }
            if faded.is_some() { writeln!(svg, "    </g>").unwrap(); }
        }

        writeln!(svg, "  </g>").unwrap();
    }
}

/// A route in the cube with `by` pixels taken off one end, its trimmed point's
/// depth read off the segment it lies on, and how many points went from the
/// start, so the caller can find each remaining segment's rows.
fn trim3(pts: &[(f64, f64, f64)], at_end: bool, by: f64) -> (Vec<(f64, f64, f64)>, usize) {
    let flat: Vec<(f64, f64)> = pts.iter().map(|p| (p.0, p.1)).collect();
    let cut = crate::render::stroke::trim(&flat, at_end, by);
    let (n, len) = (cut.len(), pts.len());
    if n < 2 || len < 2 {
        return (pts.to_vec(), 0);
    }
    // The moved point lies on the segment it was cut from: the last one kept
    // when trimming the end, the first one kept when trimming the start.
    let depth_on = |q: (f64, f64), a: (f64, f64, f64), b: (f64, f64, f64)| {
        let l = super::seg_len((a.0, a.1), (b.0, b.1));
        let t = if l > 1e-12 { super::seg_len((a.0, a.1), q) / l } else { 0.0 };
        a.2 + (b.2 - a.2) * t
    };
    let removed = len - n;
    let out: Vec<(f64, f64, f64)> = if at_end {
        let (a, b) = (pts[n - 2], pts[n - 1]);
        cut.iter().enumerate()
            .map(|(i, &q)| if i + 1 < n { pts[i] } else { (q.0, q.1, depth_on(q, a, b)) })
            .collect()
    } else {
        let (a, b) = (pts[removed], pts[(removed + 1).min(len - 1)]);
        cut.iter().enumerate()
            .map(|(i, &q)| if i > 0 { pts[removed + i] } else { (q.0, q.1, depth_on(q, a, b)) })
            .collect()
    };
    (out, if at_end { 0 } else { removed })
}


#[cfg(test)]
mod tests {
    use crate::render::marks::head_points;

    #[test]
    fn a_head_points_along_the_last_segment_not_along_the_axes() {
        // Traveling due east on the page: the tip stays put and both barbs fall
        // *behind* it, symmetrically above and below the line of travel.
        let tri = head_points((0.0, 0.0), (100.0, 0.0), 2.0).unwrap();
        let nums: Vec<f64> = tri.replace(',', " ").split_whitespace()
            .map(|s| s.parse().unwrap()).collect();
        assert_eq!((nums[0], nums[1]), (100.0, 0.0), "the tip is the last vertex");
        assert!(nums[2] < 100.0 && nums[4] < 100.0, "both barbs sit behind the tip");
        assert!((nums[3] + nums[5]).abs() < 1e-9, "the barbs straddle the line of travel");
    }

    #[test]
    fn a_head_turns_with_the_path_rather_than_keeping_a_fixed_orientation() {
        // The same head, aimed north instead of east: the barbs now straddle the
        // *vertical*, which is what "the arrow points where the data went" means.
        let tri = head_points((0.0, 100.0), (0.0, 0.0), 2.0).unwrap();
        let nums: Vec<f64> = tri.replace(',', " ").split_whitespace()
            .map(|s| s.parse().unwrap()).collect();
        assert_eq!((nums[0], nums[1]), (0.0, 0.0));
        assert!(nums[3] > 0.0 && nums[5] > 0.0, "both barbs sit below a north-pointing tip");
        assert!((nums[2] + nums[4]).abs() < 1e-9, "the barbs straddle the line of travel");
    }

    #[test]
    fn a_zero_length_last_segment_has_no_direction_so_no_head_is_drawn() {
        // Two identical rows: nothing to point along, and guessing would be worse
        // than the bare stroke.
        assert!(head_points((5.0, 5.0), (5.0, 5.0), 2.0).is_none());
    }

    #[test]
    fn a_thicker_stroke_gets_a_proportionally_longer_head_down_to_a_floor() {
        let reach = |w: f64| {
            let tri = head_points((0.0, 0.0), (100.0, 0.0), w).unwrap();
            let nums: Vec<f64> = tri.replace(',', " ").split_whitespace()
                .map(|s| s.parse().unwrap()).collect();
            100.0 - nums[2]
        };
        assert!(reach(6.0) > reach(2.0), "a thick path earns a bigger head");
        assert!((reach(0.1) - reach(1.0)).abs() < 1e-9, "below the floor the head stops shrinking");
    }
}
