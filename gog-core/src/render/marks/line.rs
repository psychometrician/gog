//! The `line` mark — one polyline per series, in the order of its domain.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, Transform};
use crate::render::palette::PALETTE_GOG;
use crate::render::pattern::{pattern_dasharray, PatternMap};
use crate::render::polar::Polar;
use crate::render::svg::SvgRenderer;
use crate::render::{Layout, Whole};

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: line
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_line(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        // The domain's categories, when x carries them. A line is read along x,
        // so a category is simply a place on that reading — the vertex order,
        // the sort and the stroke are the numeric line's, unchanged.
        cat_x: Option<&[String]>,
        // **Turned**: the category is on `y`, so `y` is the domain and the line is
        // read down the page (`legality::path_orient`). Everything below is written
        // in domain and measure; only `at` knows which is x, as in the violin.
        cat_y: Option<&[String]>,
        turned: bool,
        color_map: &HashMap<String, String>,
        // The sequential ramp, for the other reading of `color`: a measure along
        // the stroke rather than a category naming the series (`StrokeRamp`).
        ramp: &[String],
        clip: &str,
        // Polar: the same series, read round the circle instead of across the
        // page — Wilkinson's polar time series (§9.1.6.4). The vertices move; the
        // grouping, the colors and the dash do not.
        polar: Option<&Polar>,
    ) {
        // `x_vals` is the domain and `y_vals` the measure, whichever axis each is on.
        let (d_field, m_field, d_cats) = if turned { (y_field, x_field, cat_y) } else { (x_field, y_field, cat_x) };
        let Some(x_vals) = super::positions(df, d_field, d_cats) else { return };
        // The measure stays numeric: a line traces a quantity along the domain.
        let Some(y_vals) = df.float_col(m_field) else { return };
        let y_vals = &*super::placed(df, y_vals.as_slice().into());
        let at = |d: f64, m: f64| if turned {
            super::place(l, polar, m, d, xs, ys)
        } else {
            super::place(l, polar, d, m, xs, ys)
        };
        let n = x_vals.len().min(y_vals.len());
        if n < 2 { return; }

        // Grouping: color takes priority (it also colors the lines), then group,
        // then a mapped `pattern` — so `pattern(g)` on its own draws one dashed line
        // per category (spec §5), a color-free way to tell series apart.
        let pattern_map = PatternMap::resolve(layer, df, whole);
        // A *measured* color varies along the stroke and so does not split it
        // into series; only a categorical one does. `group` still splits either
        // way, which is what lets a ramped route be drawn once per group.
        let ramp_color = super::StrokeRamp::resolve(layer, df, whole, ramp);
        let color_field = layer.encodings.get(&Channel::Color)
            .map(|c| c.field.as_str())
            .filter(|_| ramp_color.is_none());
        let group_field = color_field
            .or_else(|| layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()))
            .or_else(|| pattern_map.as_ref().map(|pm| pm.field()));

        // A pair transform (`range`/`confidence`/`bounds`) turns a `line` into the
        // *two boundary curves* of a band — the unfilled counterpart to a `ribbon`
        // filling the same pair. The rows arrive low-then-high per x, and the line
        // splits them into a low locus and a high locus rather than connecting them
        // in one zigzag.
        let is_pair = layer.transforms.iter().any(|t| matches!(
            t, Transform::Range | Transform::Confidence | Transform::Deviation | Transform::StandardError
               | Transform::SmoothBand | Transform::StraightBand
               | Transform::Bounds));

        // Rows that share an `x` and are joined into one stroke are said by
        // `legality::check_joined_rows`, once, before anything draws: it counts the
        // rows at one `x` within a panel and a moment, where this counted every row
        // of a panel and so warned on each single series of more than five points.

        // A width and an opacity, set for the layer or mapped from a column. A
        // mapped one changes along the stroke run by run, read at the mean of the
        // two rows each segment joins, as a measured color is (spec §6, decided
        // 2026-11-13); `stroke_mode` says how such a stroke is written.
        let st = &layer.style;
        let rows = super::StrokeRows::resolve(layer, df, whole, 2.0, 1.0);
        let mode = super::stroke_mode(&rows, ramp_color.is_some(), false);
        let stroke_w = rows.width(0);
        let stroke_o = rows.set_opacity();
        let set_color = super::set_color(layer);
        // A dashed/dotted stroke — paint, so it rides here beside width and opacity.
        // The round linecap turns the dotted pattern into round dots. `""` (solid or
        // unset) adds no attribute, so a plain line is byte-for-byte unchanged.
        let dash_attr = pattern_dasharray(st.pattern.as_deref());

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        // Turn a group's rows into the polyline(s) to stroke, in x order. Normally
        // one series; a pair transform splits it into two — the low boundary (rows
        // at even positions, the pair-rows arriving low-then-high) and the high —
        // each a curve of its own. A row with no `x` has no place and drops out; a
        // row whose `y` is missing, or one the scale cannot place, **breaks** the
        // line there rather than being joined across (`marks::runs`).
        let by_x = |b: &[usize]| -> Vec<Vec<usize>> {
            let mut b: Vec<usize> = b.iter().copied().filter(|&i| x_vals[i].is_finite()).collect();
            b.sort_by(|&a, &c| x_vals[a].partial_cmp(&x_vals[c]).unwrap_or(std::cmp::Ordering::Equal));
            let mut cut = super::runs(&b, |i| y_vals[i].is_finite());
            // A wrapped angular domain has no repeated endpoint to close on, so
            // the last vertex is joined back to the first — the radar's closing
            // segment. Flat, and on a measured angle, this is a no-op. A broken
            // line has no loop to close.
            if let [whole] = cut.as_mut_slice() {
                if whole.len() == b.len() { super::close_if_wrapped(whole, polar); }
            }
            cut
        };
        let mut series: Vec<(Vec<usize>, String, &'static str)> = Vec::new();
        let mut add = |ordered: Vec<usize>, stroke: String, dash: &'static str| {
            if is_pair {
                let lo: Vec<usize> = ordered.iter().step_by(2).copied().collect();
                let hi: Vec<usize> = ordered.iter().skip(1).step_by(2).copied().collect();
                for run in by_x(&lo).into_iter().chain(by_x(&hi)) {
                    series.push((run, stroke.clone(), dash));
                }
            } else {
                for run in by_x(&ordered) {
                    series.push((run, stroke.clone(), dash));
                }
            }
        };

        if group_field.is_some() {
            // Every channel that splits, splits — see `marks::split_series`. Binding
            // `color` beside `group` used to discard the `group`, which drew one
            // series where the sentence asked for one per combination.
            let Some(parts) = super::split_series(
                df, n, color_field,
                layer.encodings.get(&Channel::Group).map(|c| c.field.as_str()),
                pattern_map.as_ref().map(|pm| pm.field()),
            ) else {
                writeln!(svg, "  </g>").unwrap();
                return;
            };
            for (gi, part) in parts.iter().enumerate() {
                // Rows for this series, in original (pair) order.
                let ordered: Vec<usize> = part.rows.clone();
                // A set color wins; else the series' hue (`color`), else the
                // default — `group` separates series without inventing a color.
                let stroke = if let Some(c) = &set_color {
                    c.clone()
                } else if color_field.is_some() {
                    color_map.get(part.color_key.as_str()).cloned()
                        .unwrap_or_else(|| PALETTE_GOG[gi % PALETTE_GOG.len()].to_string())
                } else {
                    PALETTE_GOG[0].to_string()
                };
                // A mapped `pattern` dashes each series by its category (any of its
                // rows); else the layer's `style(pattern = )` setting, or none.
                let dash = pattern_map.as_ref()
                    .and_then(|pm| ordered.first().map(|&r| pattern_dasharray(Some(pm.dash(pm.cat_at(r))))))
                    .unwrap_or(dash_attr);
                add(ordered, stroke, dash);
            }
        } else {
            add((0..n).collect(), set_color.clone().unwrap_or_else(|| PALETTE_GOG[0].to_string()), dash_attr);
        }

        for (idxs, stroke, dash) in &series {
            if idxs.len() < 2 { continue; }
            // In polar the vertices ride round the circle, and no explicit closing
            // segment is needed: the angular axis is periodic and fitted flush, so
            // a series that spans the whole range has its last vertex on top of
            // its first and the curve closes itself (Wilkinson §9.1.6 aligns the
            // scale minimum with 0 radians and the maximum with 2π).
            // A measured color cannot ride one `<polyline>` — an element takes
            // one `stroke` — so the stroke is emitted segment by segment, each
            // carrying the ramp color of the rows it joins and the running dash
            // phase. Every other line keeps the single polyline below, byte for
            // byte, so this reading costs the ordinary one nothing.
            if let super::StrokeMode::Tiled { seam, group } = mode {
                let pts: Vec<(f64, f64)> = idxs.iter()
                    .map(|&i| at(x_vals[i], y_vals[i]))
                    .collect();
                let ink = |k: usize| super::Ink {
                    color: match &ramp_color {
                        Some(rc) => rc.segment(idxs[k], idxs[k + 1]),
                        None => stroke.clone(),
                    },
                    width: rows.segment_width(idxs[k], idxs[k + 1]),
                    opacity: if group.is_some() { 1.0 } else { rows.segment_opacity(idxs[k], idxs[k + 1]) },
                };
                let look = crate::render::stroke::Look {
                    start: crate::render::stroke::Cap::Round,
                    end: crate::render::stroke::Cap::Round,
                    join: crate::render::stroke::Join::Round,
                };
                if let Some(o) = group { writeln!(svg, r#"    <g opacity="{o:.3}">"#).unwrap(); }
                super::write_tiled_runs(svg, &pts, &ink, look, seam, dash, 0.0);
                if group.is_some() { writeln!(svg, "    </g>").unwrap(); }
                continue;
            }
            if let Some(rc) = &ramp_color {
                let pts: Vec<(f64, f64)> = idxs.iter()
                    .map(|&i| at(x_vals[i], y_vals[i]))
                    .collect();
                // Under a set opacity below 1, the runs are drawn opaque inside one
                // group that fades the series, so their caps are not painted twice.
                let (o, faded) = match mode {
                    super::StrokeMode::Faded(o) => (1.0, Some(o)),
                    _ => (stroke_o, None),
                };
                if let Some(f) = faded { writeln!(svg, r#"    <g opacity="{f:.3}">"#).unwrap(); }
                super::write_ramped_runs(svg, &pts, &|k| rc.segment(idxs[k], idxs[k + 1]),
                    stroke_w, o, dash, 0.0, "round", "round");
                if faded.is_some() { writeln!(svg, "    </g>").unwrap(); }
                continue;
            }
            let points: String = idxs.iter()
                .map(|&i| {
                    let (px, py) = at(x_vals[i], y_vals[i]);
                    format!("{px:.2},{py:.2}")
                })
                .collect::<Vec<_>>()
                .join(" ");
            writeln!(svg,
                r##"    <polyline points="{points}" fill="none" stroke="{stroke}" stroke-width="{stroke_w}" stroke-opacity="{stroke_o:.3}"{dash} stroke-linejoin="round" stroke-linecap="round"/>"##
            ).unwrap();
        }

        writeln!(svg, "  </g>").unwrap();
    }
}
