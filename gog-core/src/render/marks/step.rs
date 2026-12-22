//! The `step` mark — `line`'s staircase twin; a histogram silhouette when binned.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, Transform};
use crate::render::palette::PALETTE_GOG;
use crate::render::pattern::{pattern_dasharray, PatternMap};
use crate::render::polar::Polar;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::{Layout, Whole};

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: step
    // -----------------------------------------------------------------------

    /// `write_line`'s staircase twin: one stroke per group, but the path holds
    /// each value until it changes instead of slanting between points.
    ///
    /// Three shapes, chosen by what the domain holds:
    /// - **`step * bin`** (a histogram) traces the silhouette: flat across each
    ///   bin at its count, vertical between bins, dropping to the baseline at both
    ///   ends so it sits on the axis. Bin edges come from the center spacing. A
    ///   running total (`* cumulative`) drops only at its lowest end: its last
    ///   tread is the total, which does not fall back to zero.
    /// - **a category on the domain** outlines the categories' slots, the same way:
    ///   each value flat across its own slot, and down to the baseline where the
    ///   slots end (ruled 2026-12-21).
    /// - **plain `step`** (a CDF, a survival curve, a rate) holds `y` from one x
    ///   to the next, then jumps — no baseline; the value steps where it changes.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_step(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        // The domain's categories — `line`'s row, so `step`'s too (Law 2). A
        // categorical staircase holds each category's value across its own slot.
        cat_x: Option<&[String]>,
        // **Turned**, as `line`: the category is on `y`, and the staircase is read
        // down the page. The corners below are (domain, measure); only the flat
        // mapping knows which is x. Polar never sees a turned step (refused).
        cat_y: Option<&[String]>,
        turned: bool,
        ext_base: f64,
        color_map: &HashMap<String, String>,
        // The sequential ramp, for the other reading of `color`: a measure along
        // the staircase rather than a category naming the series (`StrokeRamp`).
        ramp: &[String],
        clip: &str,
        // Polar: a **tread** holds one value across a span of angle, which is an arc
        // at constant radius; a **riser** changes the value at one angle, which is
        // exactly the radius. So the staircase alternates `hold_to` and `line_to`,
        // and the tread is the segment this whole space was waiting on — a tread
        // drawn as a chord would cut inside the value it is holding, which is the
        // silent wrongness §12 forbids and the reason `step` was refused here.
        polar: Option<&Polar>,
    ) {
        // `x_vals` is the domain and `y_vals` the measure, whichever axis each is on.
        let (d_field, m_field, d_cats) = if turned { (y_field, x_field, cat_y) } else { (x_field, y_field, cat_x) };
        let Some(x_vals) = super::positions(df, d_field, d_cats) else { return };
        let Some(y_vals) = df.float_col(m_field) else { return };
        let y_vals = &*super::placed(df, y_vals.as_slice().into());
        let n = x_vals.len().min(y_vals.len());
        if n == 0 { return; }

        // The silhouette shape needs bin edges, and `bin` is refused on a
        // categorical axis (`check_distribution_axis`), so the two outlines never
        // meet: a categorical step is always `outline_slots`, below.
        let is_hist = layer.transforms.iter().any(|t| matches!(t, Transform::Bin));
        // **A running total keeps its total at the right** (ruled 2026-12-12). The
        // ogive, `step * bin * cumulative`, rises from the baseline at its first
        // edge like any silhouette, but its last tread is every row counted, so it
        // ends there rather than dropping back to zero, which read as the count
        // falling to nothing past the last bin.
        let holds_total = layer.transforms.iter().any(|t| matches!(t, Transform::Cumulative));

        // Same grouping precedence as `write_line`: `color` splits and colors;
        // a bare `group` splits without coloring; a mapped `pattern` splits and
        // dashes (spec §5), so `pattern(g)` alone draws one staircase per category.
        let pattern_map = PatternMap::resolve(layer, df, whole);
        // `line`'s split, unchanged: a measured color varies along the staircase
        // and does not group it; only a categorical one does.
        let ramp_color = super::StrokeRamp::resolve(layer, df, whole, ramp);
        let color_field = layer.encodings.get(&Channel::Color)
            .map(|c| c.field.as_str())
            .filter(|_| ramp_color.is_none());
        let group_field = color_field
            .or_else(|| layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()))
            .or_else(|| pattern_map.as_ref().map(|pm| pm.field()));

        // A width and an opacity, set or mapped, as on `line`: a mapped one changes
        // along the staircase, each tread its own row's value and each riser the
        // mean of the two rows it joins (spec §6, decided 2026-11-13). A slightly
        // thinner default than `line`'s 2.0, because a step is usually read as an
        // outline.
        let st = &layer.style;
        let stroke_rows = super::StrokeRows::resolve(layer, df, whole, 1.5, 1.0);
        let mode = super::stroke_mode(&stroke_rows, ramp_color.is_some(), false);
        let stroke_w = stroke_rows.width(0);
        let stroke_o = stroke_rows.set_opacity();
        let set_color = super::set_color(layer);

        // Where the histogram silhouette meets the axis at its two ends. Kept in
        // *data* units, because the vertices below are: a staircase's corners are
        // the two axes' own values, and which page they land on is the coordinate
        // space's business rather than the builder's (`place`).
        let base_v = crate::render::clamp_in(ext_base, if turned { xs } else { ys });

        // The stepped point string for one group's rows, or `None` if too few to
        // draw. Sorts by x, then builds the silhouette (binned) or the
        // hold-until-change path (plain).
        // Each output point carries the **source row whose value it expresses**,
        // because a staircase's points are derived rather than one-per-row: a
        // row contributes both the corner where its value starts and the corner
        // where it ends. A measured color needs that provenance, and it makes
        // the reading exact — a tread joins one row to itself and so shows that
        // row's own color, while a riser joins two rows and blends between
        // them, which is what a riser *is*.
        // A staircase holds each value until the next row, so a missing `y` (or
        // one the scale cannot place) would hold the value before it across a
        // stretch nothing was measured in. It ends the staircase there instead,
        // and the next row starts another, as it breaks a `line`. A row with no
        // `x` has no place and drops out.
        // The order a staircase is read in, which is the order it holds each value
        // forward in. Upright, left to right. **Turned, top to bottom**: a categorical
        // `y` puts its first category at the top, at the highest position, so the
        // staircase walks the positions down, holding each category's value until
        // the next one below it, in the categories' own order.
        let along = |a: &usize, c: &usize| {
            let o = x_vals[*a].partial_cmp(&x_vals[*c]).unwrap_or(std::cmp::Ordering::Equal);
            if turned { o.reverse() } else { o }
        };
        let held = |b: Vec<usize>| -> Vec<Vec<usize>> {
            let mut b: Vec<usize> = b.into_iter().filter(|&i| x_vals[i].is_finite()).collect();
            b.sort_by(along);
            super::runs(&b, |i| y_vals[i].is_finite())
        };
        let path_for = |idxs: &mut Vec<usize>| -> Option<(Vec<(f64, f64)>, Vec<usize>)> {
            idxs.retain(|&i| x_vals[i].is_finite() && y_vals[i].is_finite());
            idxs.sort_by(along);
            // Bins are contiguous and equal-width, so the width is the center spacing
            // and the edges are center ± half. A bin alone between two that the limits
            // left out has no neighbor to measure from, so the spacing is every bin's.
            let half = match idxs.as_slice() {
                [a, b, ..] => (x_vals[*b] - x_vals[*a]) / 2.0,
                [_] if is_hist => {
                    let every: Vec<f64> = x_vals.iter().copied().filter(|v| v.is_finite()).collect();
                    let half = super::smallest_step(&every)? / 2.0;
                    if turned { -half } else { half }
                }
                _ => return None,
            };

            let mut pts: Vec<(f64, f64)> = Vec::new();
            let mut rows: Vec<usize> = Vec::new();
            if is_hist {
                // The total is at the highest value: the last edge drawn upright,
                // the first on its side, which is read top to bottom.
                let (drop_first, drop_last) = (!(holds_total && turned), !(holds_total && !turned));
                if drop_first {
                    pts.push((x_vals[idxs[0]] - half, base_v));
                    rows.push(idxs[0]);
                }
                for &i in idxs.iter() {
                    pts.push((x_vals[i] - half, y_vals[i]));
                    rows.push(i);
                    pts.push((x_vals[i] + half, y_vals[i]));
                    rows.push(i);
                }
                if drop_last {
                    let last = *idxs.last().unwrap();
                    pts.push((x_vals[last] + half, base_v));
                    rows.push(last);
                }
            } else {
                // Hold y from one x to the next, then jump (steps-post): the
                // value *was* y until the next x, so a straight slant would draw
                // a change that never happened.
                for (k, &i) in idxs.iter().enumerate() {
                    if k > 0 {
                        pts.push((x_vals[i], y_vals[idxs[k - 1]]));
                        rows.push(idxs[k - 1]);
                    }
                    pts.push((x_vals[i], y_vals[i]));
                    rows.push(i);
                }
            }
            Some((pts, rows))
        };

        // **Over categories a staircase outlines their slots** (ruled 2026-12-21), as
        // `step * bin` outlines its bins: each value is held across its own slot,
        // edge to edge, and the outline drops to the baseline where the slots end.
        // Held from one slot's center to the next, every value stood half a slot off
        // the bar of the same sentence, and the last category had no tread at all.
        //
        // A slot with no row ends the outline and the next one starts another, as it
        // leaves a gap between bars. A `bounds` or `range` pair floats between its two
        // values, so its boundaries touch no baseline.
        let slots = d_cats.is_some() && df.float_col(d_field).is_none();
        let outline_slots = |b: Vec<usize>, pair: bool| -> Vec<(Vec<(f64, f64)>, Vec<usize>)> {
            let mut idxs: Vec<usize> = b.into_iter()
                .filter(|&i| x_vals[i].is_finite() && y_vals[i].is_finite()).collect();
            idxs.sort_by(along);
            // One entry per slot: its place, and its rows in the table's order.
            let mut filled: Vec<(f64, Vec<usize>)> = Vec::new();
            for i in idxs {
                match filled.last_mut() {
                    Some((at, held)) if *at == x_vals[i] => held.push(i),
                    _ => filled.push((x_vals[i], vec![i])),
                }
            }
            // Slots side by side share one outline.
            let mut runs: Vec<Vec<(f64, Vec<usize>)>> = Vec::new();
            for slot in filled {
                match runs.last_mut() {
                    Some(run) if run.last().is_some_and(|(at, _)| (at - slot.0).abs() < 1.5) =>
                        run.push(slot),
                    _ => runs.push(vec![slot]),
                }
            }
            // Round a circle the last slot is beside the first (spec §15). An outline
            // that fills every slot closes on itself and needs no baseline, and one
            // that reaches both ends of the turn runs on through the seam, its first
            // slots carried a turn further so that the arc is drawn forwards.
            let ends = d_cats.map_or(0.0, |c| c.len() as f64) - 1.0;
            let round = polar.is_some_and(|p| p.wraps())
                && runs.first().is_some_and(|r| r[0].0 == 0.0)
                && runs.last().and_then(|r| r.last()).is_some_and(|(at, _)| *at == ends);
            let closed = round && runs.len() == 1;
            if round && !closed {
                let head = runs.remove(0);
                if let Some(tail) = runs.last_mut() {
                    tail.extend(head.into_iter().map(|(at, held)| (at + (xs.1 - xs.0), held)));
                }
            }
            // Half a slot in the direction the staircase is read.
            let half = if turned { -0.5 } else { 0.5 };
            let last_run = runs.len().saturating_sub(1);
            runs.iter().enumerate().map(|(r, run)| {
                let (mut pts, mut rows) = (Vec::new(), Vec::new());
                let mut put = |at: f64, v: f64, i: usize| { pts.push((at, v)); rows.push(i); };
                let stands = !closed && !pair;
                let (start, first) = (run[0].0 - half, run[0].1[0]);
                if stands { put(start, base_v, first); }
                let (mut end, mut last) = (start, first);
                for (at, held) in run {
                    // Rows that share a slot are all passed through at its near edge,
                    // in the table's order, and the last of them is the one held.
                    for &i in held {
                        put(at - half, y_vals[i], i);
                        last = i;
                    }
                    end = at + half;
                    put(end, y_vals[last], last);
                }
                if closed {
                    // The jump from the last category's value back to the first's.
                    put(end, y_vals[first], first);
                } else if stands && !(holds_total && r == last_run) {
                    put(end, base_v, last);
                }
                (pts, rows)
            }).collect()
        };

        // Miter joins and butt caps keep the corners square — a staircase, not
        // the rounded polyline `line` draws. A dash rides here too (paint, not
        // geometry); `""` when solid/unset leaves the staircase unchanged.
        // The setting's dash is the default; a mapped `pattern` overrides it per
        // group, so the dash is written on each polyline, not baked into the shared
        // attributes.
        let dash_attr = pattern_dasharray(st.pattern.as_deref());
        let attrs_at = |o: f64| format!(
            r#"fill="none" stroke-width="{stroke_w}" stroke-opacity="{o:.3}" stroke-linejoin="miter" stroke-linecap="butt""#
        );
        let stroke_attrs = attrs_at(stroke_o);
        // A measured color under a set opacity below 1: the runs are drawn opaque
        // inside one group that fades the staircase, so where two runs meet the
        // corner is not painted twice.
        let faded = match mode { super::StrokeMode::Faded(o) => Some(o), _ => None };
        let run_attrs = attrs_at(if faded.is_some() { 1.0 } else { stroke_o });
        let look = crate::render::stroke::Look {
            start: crate::render::stroke::Cap::Butt,
            end: crate::render::stroke::Cap::Butt,
            join: crate::render::stroke::Join::Miter,
        };
        // A staircase drawn as tiles: the page points, the stair segment each of
        // their segments lies on, and that segment's ink.
        let write_tiled = |svg: &mut String, page: &[(f64, f64)], src: &[usize], rows: &[usize],
                           stroke: &str, dash: &str, seam: f64, group: Option<f64>| {
            let ink = |j: usize| {
                let k = src[j];
                super::Ink {
                    color: match &ramp_color {
                        Some(rc) => rc.segment(rows[k], rows[k + 1]),
                        None => stroke.to_string(),
                    },
                    width: stroke_rows.segment_width(rows[k], rows[k + 1]),
                    opacity: if group.is_some() { 1.0 } else { stroke_rows.segment_opacity(rows[k], rows[k + 1]) },
                }
            };
            if let Some(o) = group { writeln!(svg, r#"    <g opacity="{o:.3}">"#).unwrap(); }
            super::write_tiled_runs(svg, page, &ink, look, seam, dash, 0.0);
            if group.is_some() { writeln!(svg, "    </g>").unwrap(); }
        };

        // One staircase, either as the single polyline it has always been or —
        // when `color` maps a measure — as one element per tread and riser.
        // The vertices arrive in data units, so each writer maps them itself. Every
        // segment this builder emits is axis-aligned — a tread or a riser, never
        // both — which is what lets the polar writer identify a tread by its equal
        // radii: it is reading the staircase's own structure back, not guessing
        // that two data values happened to coincide (`Polar::hold_to`).
        let is_tread = |a: (f64, f64), b: (f64, f64)| (a.1 - b.1).abs() < 1e-12;
        let write_stair = |svg: &mut String, pts: &[(f64, f64)], rows: &[usize],
                           stroke: &str, dash: &str| {
            if let Some(p) = polar {
                let norm = |v: (f64, f64)| (unit_norm(v.0, xs), unit_norm(v.1, ys));
                if let super::StrokeMode::Tiled { seam, group } = mode {
                    // A tread is an arc, which a tile cannot be, so it is cut into
                    // chords that stray from the arc by under a tenth of a pixel.
                    let reach = (0..pts.len() - 1)
                        .map(|k| stroke_rows.segment_width(rows[k], rows[k + 1]) / 2.0)
                        .fold(0.0_f64, f64::max);
                    let (u_first, v_first) = norm(pts[0]);
                    let mut page = vec![p.at(u_first, v_first)];
                    let mut src: Vec<usize> = Vec::new();
                    for k in 0..pts.len() - 1 {
                        let ((u0, v0), (u1, v1)) = (norm(pts[k]), norm(pts[k + 1]));
                        let more = if is_tread(pts[k], pts[k + 1]) {
                            p.hold_points(u0, u1, v0, reach, 0.1)
                        } else {
                            vec![p.at(u1, v1)]
                        };
                        for q in more {
                            page.push(q);
                            src.push(k);
                        }
                    }
                    write_tiled(svg, &page, &src, rows, stroke, dash, seam, group);
                    return;
                }
                if let Some(rc) = &ramp_color {
                    if let Some(f) = faded { writeln!(svg, r#"    <g opacity="{f:.3}">"#).unwrap(); }
                    // A run of one color is one `<path>`, the rule
                    // `write_ramped_runs` keeps on the flat plane, and a run of one
                    // tread or riser is written as it always was.
                    let mut run = 0.0;
                    let mut k = 0;
                    while k + 1 < pts.len() {
                        let c = rc.segment(rows[k], rows[k + 1]);
                        let off = if dash.is_empty() { String::new() }
                                  else { format!(r#" stroke-dashoffset="{run:.2}""#) };
                        let mut d = String::new();
                        let (u_start, v_start) = norm(pts[k]);
                        p.move_to(&mut d, u_start, v_start);
                        let mut j = k;
                        loop {
                            let (w0, w1) = (pts[j], pts[j + 1]);
                            let ((u0, v0), (u1, v1)) = (norm(w0), norm(w1));
                            if is_tread(w0, w1) { p.hold_to(&mut d, u0, u1, v0); }
                            else { p.line_to(&mut d, u1, v1); }
                            // A tread's length is its **arc**, not the chord under it —
                            // the dash phase advances along the ink, and using the chord
                            // would let the pattern drift backwards round the circle.
                            run += if is_tread(w0, w1) {
                                p.radius(v0) * ((u1 - u0).abs() * std::f64::consts::TAU)
                            } else {
                                super::seg_len(p.at(u0, v0), p.at(u1, v1))
                            };
                            j += 1;
                            if j + 1 >= pts.len() || rc.segment(rows[j], rows[j + 1]) != c { break; }
                        }
                        writeln!(svg, r#"    <path d="{d}" stroke="{c}"{dash}{off} {run_attrs}/>"#).unwrap();
                        k = j;
                    }
                    if faded.is_some() { writeln!(svg, "    </g>").unwrap(); }
                    return;
                }
                let mut d = String::new();
                let (u_first, v_first) = norm(pts[0]);
                p.move_to(&mut d, u_first, v_first);
                // A staircase closed on a wrapped angle ends where it began. Its
                // closing jump is written as `Z`, which draws the same straight
                // line and joins it to the first tread with the square corner every
                // other jump has; two butt ends meeting there left a notch.
                let closes = p.wraps() && pts.len() > 2 && {
                    let (a, b) = (norm(pts[0]), norm(pts[pts.len() - 1]));
                    let (pa, pb) = (p.at(a.0, a.1), p.at(b.0, b.1));
                    (pa.0 - pb.0).hypot(pa.1 - pb.1) < 1e-6
                };
                for w in pts.windows(2).take(pts.len() - 1 - usize::from(closes)) {
                    let ((u0, v0), (u1, v1)) = (norm(w[0]), norm(w[1]));
                    if is_tread(w[0], w[1]) { p.hold_to(&mut d, u0, u1, v0); }
                    else { p.line_to(&mut d, u1, v1); }
                }
                // Every command above ends in a space, so the `Z` needs none.
                if closes { d.push('Z'); }
                writeln!(svg, r#"    <path d="{d}" stroke="{stroke}"{dash} {stroke_attrs}/>"#).unwrap();
                return;
            }
            let px: Vec<(f64, f64)> = pts.iter()
                .map(|&(d, m)| if turned {
                    (l.map_x(m, xs.0, xs.1), l.map_y(d, ys.0, ys.1))
                } else {
                    (l.map_x(d, xs.0, xs.1), l.map_y(m, ys.0, ys.1))
                })
                .collect();
            if let super::StrokeMode::Tiled { seam, group } = mode {
                let src: Vec<usize> = (0..px.len().saturating_sub(1)).collect();
                write_tiled(svg, &px, &src, rows, stroke, dash, seam, group);
                return;
            }
            if let Some(rc) = &ramp_color {
                // Butt caps and mitered corners, not the round ones a slanted
                // stroke takes: a staircase's corners are square, and rounding them
                // would round off the very thing that makes it a step.
                if let Some(f) = faded { writeln!(svg, r#"    <g opacity="{f:.3}">"#).unwrap(); }
                super::write_ramped_runs(svg, &px, &|k| rc.segment(rows[k], rows[k + 1]),
                    stroke_w, if faded.is_some() { 1.0 } else { stroke_o }, dash, 0.0, "butt", "miter");
                if faded.is_some() { writeln!(svg, "    </g>").unwrap(); }
                return;
            }
            let points = px.iter().map(|(x, y)| format!("{x:.2},{y:.2}"))
                .collect::<Vec<_>>().join(" ");
            writeln!(svg, r#"    <polyline points="{points}" stroke="{stroke}"{dash} {stroke_attrs}/>"#).unwrap();
        };

        // A pair transform turns a step into the *two boundary staircases* of a
        // band — the stepped counterpart to `line * range`, and to a `ribbon`
        // filling the pair (control limits, a stepped envelope). The rows arrive
        // low-then-high per x, so each group splits into a low locus and a high one.
        let is_pair = layer.transforms.iter().any(|t| matches!(
            t, Transform::Range | Transform::Confidence | Transform::Deviation | Transform::StandardError
               | Transform::SmoothBand | Transform::StraightBand
               | Transform::Bounds));
        let boundaries = |ordered: Vec<usize>| -> Vec<Vec<usize>> {
            if is_pair {
                vec![
                    ordered.iter().step_by(2).copied().collect(),
                    ordered.iter().skip(1).step_by(2).copied().collect(),
                ]
            } else {
                vec![ordered]
            }
        };

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        if group_field.is_some() {
            // Every channel that splits, splits — see `marks::split_series`.
            let Some(parts) = super::split_series(
                df, n, color_field,
                layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()),
                pattern_map.as_ref().map(|pm| pm.field()),
            ) else {
                writeln!(svg, "  </g>").unwrap();
                return;
            };
            let mut series_of = vec![usize::MAX; n];
            for (si, p) in parts.iter().enumerate() {
                for &r in &p.rows { series_of[r] = si; }
            }

            for (gi, part) in parts.iter().enumerate() {
                let ordered: Vec<usize> = part.rows.clone();
                let stroke: &str = if let Some(c) = &set_color {
                    c
                } else if color_field.is_some() {
                    color_map.get(part.color_key.as_str()).map(String::as_str).unwrap_or(PALETTE_GOG[gi % PALETTE_GOG.len()])
                } else {
                    PALETTE_GOG[0]
                };
                // A mapped `pattern` dashes this series by its category; else the setting.
                let dash = pattern_map.as_ref()
                    .and_then(|pm| ordered.first().map(|&r| pattern_dasharray(Some(pm.dash(pm.cat_at(r))))))
                    .unwrap_or(dash_attr);
                for b in boundaries(ordered) {
                    if slots {
                        for (pts, rows) in outline_slots(b, is_pair) {
                            write_stair(svg, &pts, &rows, stroke, dash);
                        }
                        continue;
                    }
                    for mut r in held(b) {
                        if let Some((pts, rows)) = path_for(&mut r) {
                            write_stair(svg, &pts, &rows, stroke, dash);
                        }
                    }
                }
            }
        } else {
            let stroke = set_color.as_deref().unwrap_or(PALETTE_GOG[0]);
            for b in boundaries((0..n).collect()) {
                if slots {
                    for (pts, rows) in outline_slots(b, is_pair) {
                        write_stair(svg, &pts, &rows, stroke, dash_attr);
                    }
                    continue;
                }
                for mut r in held(b) {
                    if let Some((pts, rows)) = path_for(&mut r) {
                        write_stair(svg, &pts, &rows, stroke, dash_attr);
                    }
                }
            }
        }

        writeln!(svg, "  </g>").unwrap();
    }
}
