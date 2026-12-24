//! The `text` mark — a string glyph (the `label` channel) at each (x, y), and the
//! `repel` placement that moves those glyphs off one another.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, StyleSpec, Transform};
use crate::legality::{Diagnostic, DiagnosticKind};
use crate::render::nest::Nest;
use crate::render::polar::Polar;
use crate::render::encode::{opacity_at, text_size_at};
use crate::render::ground::{self, Ground, Word};
use crate::render::svg::{SvgRenderer, AXIS_EXPAND, TEXT_FILL, TEXT_FILL_LIGHT};
use crate::render::text::{drawn_text_width, esc, estimate_cap_height, estimate_text_width, turn_attr, turn_of};
use crate::render::svg::unit_norm;
use crate::render::{hash01, Layout, Whole};

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: text
    // -----------------------------------------------------------------------

    /// A glyph mark whose glyph is a *string*: at each (x, y) it draws the value
    /// of the `label` column as text. `point`'s sibling — same per-row placement,
    /// but the glyph is data (the `label` channel) rather than one of the five
    /// shapes. `label` is the mark's minimum syllable, so `check` guarantees the
    /// encoding is present before this runs.
    ///
    /// Color resolves as a point's categorical color does: a set color wins,
    /// else the group's palette hue. A string label is drawn as-is; a numeric one
    /// is formatted. The baseline drops half a cap-height so the glyph sits
    /// centered on its point rather than resting its feet there.
    pub(crate) fn write_text(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame,
        // The layer's rows across every panel and moment, which a mapped `size` or
        // `opacity` is fitted over, as a point's is.
        whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        cat_x: Option<&[String]>, cat_y: Option<&[String]>,
        color_map: &HashMap<String, String>,
        clip: &str,
        // What the label is read against: the panel's background color, which a halo
        // takes when `border_color` is unset, and where the panel's drawing begins.
        ground: &Ground<'_>,
        // Polar: the label sits at an angle and a radius. `style(nudge = )` still
        // moves it in page directions ("up" is up the page, not outward from the
        // center) — a nudge is a constant offset on the finished glyph, and the
        // page is where the reader sees the collision it exists to fix.
        polar: Option<&Polar>,
        // Nest: when `Some`, the label names a **region** rather than sitting at a
        // coordinate, and the two positions stop being positions — `y` is the
        // measure that sizes the region and `x`, if bound at all, is the outer
        // partition. Consulted once above the row loop, as `bar`'s is and for the
        // same reason: a packing is a property of all the rows together.
        nest: Option<&Nest>,
        // Globe: the name sits at its place on the sphere's facing hemisphere,
        // `point`'s own reading one mark over. A row the view cannot see is
        // skipped here and counted by the caller; the far half of the earth is
        // what a globe is, not a drop.
        globe: Option<&crate::render::globe::Globe>,
        // The cube, with the `z` scale and column: the label sits where its place
        // projects, and the labels are drawn far to near, so a nearer one is read
        // over a farther one, as a nearer dot is drawn over a farther dot.
        scene: Option<(&crate::render::project::Scene, (f64, f64), &str)>,
        // Every dot drawn in this panel, as `(x, y, radius)` on the page — each
        // `point` layer's own rows at the size it draws them (`panel_dots`).
        // Read only under `repel`: they are what a label steps around besides
        // the other labels. Empty where no point layer draws, and then each
        // label clears its own anchor at the default dot radius, as before.
        dots: &[(f64, f64, f64)],
        // Where a label that could not be drawn is reported. A packing of many
        // shares has more regions than legible ones, so leaving the unfitted ones
        // out in silence would let a reader take the labeled cells for all of them
        // (§12). Empty in every other space, where a label always draws.
        remarks: &mut Vec<Diagnostic>,
        // How far each label's letters reach past the point it names, for the
        // renderer to give them room on the axes (`LabelInk`). Written only on the
        // flat plane, for a label drawn at its point: a repelled one is held
        // inside the panel by its placement, and no other space has an axis end
        // to widen. And, in every space, the labels the panel's edge cuts
        // (`CutLabels`), which the renderer says once for the whole plot.
        ink: &mut LabelReach,
        // The scale that placed the label's own column, when the label names a
        // position column that a log or a power scale bends (`label(v)` beside
        // `y(v, scale = "log")`). The frame holds that column as positions, so the
        // number is taken back to the data's units before it is written.
        label_warp: Option<crate::scale::Warp>,
    ) -> Crowding {
        // The strings: the label column — a string drawn as-is, a number
        // formatted (the "value on each point" case). Its presence is the mark's
        // minimum syllable, guaranteed by legality.
        let Some(label_field) = layer.encodings.get(&Channel::Label).map(|c| c.field.as_str())
            else { return Crowding::default() };
        // **`text * stack`: each label sits in its own segment, with that segment's
        // own value** (spec §5, 2026-11-03). `stack` hands every mark the span
        // `[base, top]` and writes the top into the measured column, so a label read
        // there would print the running total. The measure axis is the one that is not
        // the slot axis, as for `dodge` below.
        // `text * cumulative(start_from = "previous")` stands the same way (2026-11-06):
        // the running total writes each row's foot where a pile's goes, so a label
        // sits at the middle of its row's step. It prints its column as written, since
        // the measure's own column already holds each row's value and
        // `label(cumulative)` asks for the total.
        let stacked = layer.transforms.contains(&Transform::Stack);
        let floating = layer.transforms.contains(&Transform::Cumulative)
            && layer.cumulative.as_ref().is_some_and(|c| c.from_previous());
        let stack_base = (stacked || floating)
            .then(|| df.float_col(crate::transform::STACK_BASE)).flatten();
        // **A text that divides one slot stands in it** (2026-11-30), as the bar it
        // labels does (`divides_one_slot`): the pile has no key axis, so every label
        // is at the slot's center and only its height along the measure differs.
        // Flat that is the share-of-total column with each segment named; bent, the
        // pie with a label in each slice. The upright pile leaves `x` unbound, the
        // horizontal one `y`. Read here, before the measure is chosen, because the
        // horizontal pile measures along `x` with no category on `y` to say so.
        let one_slot = crate::legality::divides_one_slot(layer)
            && !layer.transforms.contains(&Transform::Partition);
        let upright_pile = one_slot && x_field.is_empty();
        let sideways_pile = one_slot && !upright_pile && y_field.is_empty();
        let along_y = (cat_y.is_some() && cat_x.is_none()) || sideways_pile;
        let measure_field = if along_y { x_field } else { y_field };
        // The label reads the stacked measure when it names that column, or when a
        // counting transform with no `y()` wrote the same tops under its own name
        // too (`text * count * stack + label(count)`): its numbers are then the tops.
        let reads_tops = label_field == measure_field
            || match (df.float_col(label_field), df.float_col(measure_field)) {
                (Some(l), Some(m)) => l.len() == m.len()
                    && l.iter().zip(m).all(|(a, b)| (a - b).abs() <= 1e-9 * (1.0 + b.abs())),
                _ => false,
            };
        let own_value = stack_base.filter(|_| reads_tops && stacked);
        let owned_labels: Vec<String>;
        let labels: &[String] = if let Some(s) = df.str_col(label_field) {
            s
        } else if let Some(nums) = df.float_col(label_field) {
            // A partition's `depth` is each ring's midpoint, `d + 0.5`, since the
            // same column places the ring on the radius, where a label may stand
            // by `y(depth)`; the label prints the ring's number, counting the
            // innermost as 1 (spec §8).
            let ring = layer.transforms.contains(&crate::ir::Transform::Partition)
                && label_field == crate::transform::NODE_DEPTH;
            // `label(life, decimals = 1)`, `label(population, short = TRUE)` and
            // `label(proportion, percent = TRUE)`.
            let format = crate::render::number::NumberFormat::of(layer.encodings.get(&Channel::Label));
            // A column of dates or timestamps is written as one, as a legend row
            // writes it: a label standing alone carries its whole date. The
            // number underneath is seconds since 1970, which no reader asked for.
            let unit = df.time_unit(label_field);
            // **A label writes the data's value, never its place on the axis**
            // (ruled 2026-12-19). A log or a power scale replaces its column with
            // positions before the marks read it, so `label(v)` on `y(v, scale =
            // "log")` wrote 0, 1, 2 for 1, 10, 100, and a stacked label the
            // difference of two logarithms. Each number goes back through the
            // scale that placed it, a segment's top and foot alike, before the
            // segment's own value is taken.
            let raw = |v: f64| label_warp.map_or(v, |w| w.from(v));
            owned_labels = nums.iter().enumerate()
                .map(|(i, v)| match own_value {
                    Some(base) => raw(*v) - base.get(i).map_or(0.0, |b| raw(*b)),
                    None => raw(*v),
                })
                .map(|v| if ring { v - 0.5 } else { v })
                .map(|v| match unit {
                    Some(u) if v.is_finite() => crate::time::fmt_moment(v, u),
                    _ => format.label(v),
                })
                .collect();
            &owned_labels
        } else { return Crowding::default() };

        // **The packed reading comes first, because it does not consult the axes
        // at all.** Everything below this branch is written in terms of a place on
        // two scales, and a packing has neither (spec §15) — so rather than
        // threading a third meaning through the position resolution, the region
        // case answers itself and returns.
        if let Some(nst) = nest {
            // A sentence written on its side (`x(amount) + y(group)`) has its
            // measure on `x`; the region and its size are the same either way.
            let (slot_field, weight_field, slot_cats) =
                if nst.is_turned() { (y_field, x_field, cat_y) } else { (x_field, y_field, cat_x) };
            self.write_text_nest(svg, layer, df, whole, slot_field, weight_field, slot_cats, labels,
                                 color_map, clip, ground, nst, remarks);
            return Crowding::default();
        }

        // Position: the one resolution every mark shares — `text` is `point`'s
        // sibling and places its glyph the same way, so no per-mark exception.
        // The pile's one slot is position zero, where `write_bars` stands every bar
        // of it, and the renderer fits that axis to the unit slot around it.
        let center = |m: &str| df.float_col(m).map(|c| std::borrow::Cow::Owned(vec![0.0; c.len()]));
        let x_vals = if upright_pile { center(y_field) } else { super::positions(df, x_field, cat_x) };
        let y_vals = if sideways_pile { center(x_field) } else { super::positions(df, y_field, cat_y) };
        let (Some(x_vals), Some(y_vals)) = (x_vals, y_vals) else { return Crowding::default() };

        // **`text * dodge`: each label stands over its own group's bar** (spec §5).
        // The label moves to the tile of the slot its group takes, by the bar's own
        // rule (`Dodge`, the slot measured as `bar` measures it), so the labels of
        // `bar * mean * dodge + color(era)` read `text * mean * dodge + group(era)`
        // and land over the bars they name. Moved in the scales' units, so in
        // `polar()` the move bends with the slot, as a dodged wedge's does.
        let (slot_field, slot_vals, slot_scale, slot_px) = if along_y {
            (y_field, &y_vals, ys, l.h())
        } else {
            (x_field, &x_vals, xs, l.w())
        };
        // A flat bar steps its tiles in pixels, and down the page is down the `y`
        // scale, so a label on a `y` slot steps the other way in the scale's units;
        // in a circle the bar steps in the scale's units already.
        let sign = if along_y && polar.is_none() { -1.0 } else { 1.0 };
        let moved: Option<Vec<f64>> = super::Dodge::resolve(layer, df, slot_field).map(|d| {
            let m = slot_vals.len();
            let fill = layer.transforms.contains(&Transform::Bin);
            let span = (slot_scale.1 - slot_scale.0).abs().max(1e-12);
            let slot = super::bar_thickness_svg(slot_vals, m, slot_px, slot_scale, fill) * span / slot_px;
            (0..m).map(|i| slot_vals[i] + sign * d.offset_at(i, slot)).collect()
        });
        let (x_vals, y_vals) = match moved {
            Some(v) if along_y => (x_vals, std::borrow::Cow::Owned(v)),
            Some(v) => (std::borrow::Cow::Owned(v), y_vals),
            None => (x_vals, y_vals),
        };
        // A stacked label stands at its segment's middle on the measure axis: the
        // segment's end is the foot of the one above it, so the middle is the one
        // place that is inside its own segment and no other.
        // A foot of zero on a log axis is the axis's own foot, which no finite
        // position names, so the first segment's label went unplaced and undrawn.
        // It stands at the middle of the part of its segment the panel shows, from
        // the axis's lower end to its top, as its bar is drawn from there.
        let (x_vals, y_vals) = match stack_base {
            Some(base) => {
                let mid = |tops: &[f64], scale: (f64, f64)| -> Vec<f64> {
                    let low = scale.0.min(scale.1);
                    tops.iter().enumerate()
                        .map(|(i, t)| {
                            let foot = base.get(i).copied().unwrap_or(*t);
                            let foot = if foot.is_finite() { foot } else { low.min(*t) };
                            (t + foot) / 2.0
                        })
                        .collect()
                };
                if along_y {
                    (std::borrow::Cow::Owned(mid(&x_vals, xs)), y_vals)
                } else {
                    (x_vals, std::borrow::Cow::Owned(mid(&y_vals, ys)))
                }
            }
            None => (x_vals, y_vals),
        };

        // Color: a set color wins; else the group's palette hue (category →
        // color via the shared map). A numeric ramp on text is not drawn yet —
        // legality renders `color` as discrete here, so there is no ramp path.
        let st = &layer.style;
        let set_color = super::set_color(layer);
        let group_vals = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));

        let fs = st.size.unwrap_or(self.font_md);
        let opacity = st.opacity.unwrap_or(1.0);
        let dy = estimate_cap_height(fs) / 2.0; // center the glyph on its point
        // `style(angle = )`: each label turns about the point it names.
        let turn = turn_of(st);
        // `style(background = )`: the box behind each label, and the room it takes
        // on each side of the letters at a given font size (none without a box).
        let back = Backing::of(st);
        let pad = |fs: f64| label_pad(st, fs);
        // A mapped `size` and `opacity`, row by row (`Mapped`); with neither, every
        // label is drawn at `fs` and `opacity`, as it always was.
        let mapped = Mapped::of(layer, df, whole, fs, opacity);

        // A nudge moves the label off its point, so a superposed dot is not
        // covered. The distance is derived from the font size — enough to clear a
        // default dot — never a parameter. A vertical nudge keeps the centered
        // anchor and shifts the baseline; a horizontal one anchors the glyph's
        // near edge to the point and shifts sideways. `check_nudge` has already
        // rejected any direction but these four, so `_` is the no-nudge default.
        let (anchor, ndx, ndy) = match st.nudge.as_deref() {
            Some("up")    => ("middle", 0.0, -fs),
            Some("down")  => ("middle", 0.0,  fs),
            Some("left")  => ("end",   -fs * 0.6, 0.0),
            Some("right") => ("start",  fs * 0.6, 0.0),
            _             => ("middle", 0.0, 0.0),
        };

        let n = x_vals.len().min(y_vals.len()).min(labels.len());

        // Every row that will draw, and the page position of the point it names.
        // Collected before anything is written because `repel` places the labels
        // *against one another*, so it has to see all of them before it can place
        // the first (spec §5). Without it this list is just the loop's filter.
        let mut rows: Vec<(usize, f64, f64)> = Vec::with_capacity(n);
        // How far each row sits from the viewer, in the cube; nothing elsewhere.
        let mut depth: Vec<f64> = Vec::new();
        let z_vals = scene.and_then(|(_, _, zf)| df.float_col(zf));
        let repel = layer.transforms.contains(&Transform::Repel);
        // A `partition` node that spans the whole measure axis is, in a circle, a
        // node that spans the whole turn. The middle of its angle is then the
        // bottom of the circle, which put a sunburst's root name below the center
        // of the disk it names; its middle on the page is the center itself.
        let spans = layer.transforms.contains(&Transform::Partition)
            .then(|| df.float_col(crate::transform::CELL_START)
                .zip(df.float_col(crate::transform::CELL_END)))
            .flatten();
        let whole_turn = |i: usize| spans.is_some_and(|(s, e)| {
            let tol = (xs.1 - xs.0).abs() * 1e-9;
            let (lo, hi) = (xs.0.min(xs.1), xs.0.max(xs.1));
            s.get(i).is_some_and(|v| *v <= lo + tol) && e.get(i).is_some_and(|v| *v >= hi - tol)
        });
        // Only the innermost node takes the center. A whole turn further out, as
        // the one group of a table under a root is, has the root inside it, so its
        // name at the center lay on top of the root's; it keeps the middle of its
        // angle, inside its own ring. The innermost node may itself be a ring
        // around an empty hole (`y(depth, limits = c(0, 4))` under three levels),
        // and its name at the center then sits in that hole, where nothing else is.
        let inner = layer.transforms.contains(&Transform::Partition)
            .then(|| df.float_col(crate::transform::CELL_LOWER)
                .zip(df.float_col(crate::transform::CELL_UPPER)))
            .flatten()
            .zip(polar)
            // A row left outside a stated domain has no depth, and must not read as
            // the innermost: `radius` would place a missing value at the center.
            .map(|((lo, hi), p)| lo.iter().zip(hi)
                .map(|(a, b)| if a.is_finite() && b.is_finite() {
                    p.radius(unit_norm(*a, ys)).min(p.radius(unit_norm(*b, ys)))
                } else {
                    f64::NAN
                })
                .collect::<Vec<f64>>());
        let innermost = inner.as_ref()
            .map(|r| r.iter().copied().filter(|v| v.is_finite()).fold(f64::INFINITY, f64::min));
        let disk = |i: usize| whole_turn(i) && inner.as_ref().zip(innermost)
            .is_some_and(|(r, m)| r.get(i).is_some_and(|v| *v <= m + 1e-6));
        let gone = super::left_out(df);
        for i in 0..n {
            if gone(i) || !(x_vals[i].is_finite() && y_vals[i].is_finite()) {
                continue;
            }
            // An empty label names nothing, so under `repel` it is not placed and
            // earns no leader: ggrepel's `label = ""` idiom, which keeps a point as
            // an obstacle without naming it. Its dot, drawn by its own layer, stays
            // an obstacle for the named labels. It drew a leader line to nothing.
            if repel && labels[i].trim().is_empty() {
                continue;
            }
            let (bx, by) = match (globe, scene) {
                (Some(g), _) => match g.place(x_vals[i], y_vals[i]) {
                    Some(s) => (s.x, s.y),
                    // The far hemisphere — counted and reported by the caller.
                    None => continue,
                },
                (None, Some((sc, zs, _))) => {
                    let Some(z) = z_vals.and_then(|v| v.get(i).copied()).filter(|z| z.is_finite())
                        else { continue };
                    let p = sc.to_screen(unit_norm(x_vals[i], xs), unit_norm(y_vals[i], ys),
                                         unit_norm(z, zs));
                    depth.push(p.depth);
                    (p.x, p.y)
                }
                (None, None) => match polar {
                    Some(p) if disk(i) => (p.cx, p.cy),
                    // The pie: the pile's measure runs round the circle and its one
                    // slot is the radius, as the bar's sector is drawn, so a label
                    // stands at its slice's middle angle, halfway out along the
                    // radius the slot spans.
                    Some(p) if upright_pile && p.measure_on_angle =>
                        p.at(unit_norm(y_vals[i], ys), unit_norm(x_vals[i], xs)),
                    _ => super::place(l, polar, x_vals[i], y_vals[i], xs, ys),
                },
            };
            rows.push((i, bx, by));
        }
        // Far to near, so a nearer label is drawn over a farther one: the order a
        // cube's dots are painted in, and the order `repel` then meets them in.
        if scene.is_some() {
            let mut order: Vec<usize> = (0..rows.len()).collect();
            order.sort_by(|&a, &b| depth[b].partial_cmp(&depth[a]).unwrap_or(std::cmp::Ordering::Equal));
            rows = order.into_iter().map(|k| rows[k]).collect();
        }

        // **A partition's names in polar turn, and shrink if they must, to fit
        // their sectors.** A sector a few degrees wide holds an upright name only
        // near the center, so the thin parts' names ran across their neighbors.
        // Each name is measured against its own sector three ways, upright, along
        // the radius and along the arc, and takes the first that fits. One that
        // fits none takes the way that holds most of it, and is drawn at the size
        // that fits, so every name is drawn and none crosses its sector's edge.
        // Plotly does both: `insidetextorientation = "auto"`, and inside text
        // scaled down to fit. A treemap's names shrink by the same rule
        // (`write_text_nest`); a sector's name is never left out. A name the sentence turned
        // itself (`style(angle = )`, and `angle = 0` is how to keep every name
        // upright), moved (`nudge`) or placed (`repel`) is left as it was asked,
        // and so is a whole turn: the root at the center, or a ring at the middle
        // of its angle, as before the fit existed.
        //
        // **A flat partition's names shrink to fit their cells, by the treemap's
        // rule** (ruled 2026-12-18): a name wider or taller than its cell is drawn
        // at the size that fits, measured turned when the sentence turned it. The
        // counts a mosaic prints in its narrow cells (`text * partition(…, cross =
        // TRUE) + label(n)`) ran across the neighboring cells while a treemap's and
        // a sunburst's names kept to theirs, the same name in a region drawn two
        // ways. A moved or repelled name is left as it was asked, as in polar.
        let fitted: Option<Vec<(Option<f64>, f64)>> = match (polar, spans) {
            (Some(p), Some((starts, ends))) if st.angle.is_none() && !repel && st.nudge.is_none() => {
                df.float_col(crate::transform::CELL_LOWER)
                    .zip(df.float_col(crate::transform::CELL_UPPER))
                    .map(|(lows, highs)| rows.iter().map(|&(i, bx, by)| {
                        if whole_turn(i) {
                            return (None, 1.0);
                        }
                        let wedge = Wedge {
                            t0: p.angle(unit_norm(starts[i], xs)),
                            t1: p.angle(unit_norm(ends[i], xs)),
                            r0: p.radius(unit_norm(lows[i], ys)),
                            r1: p.radius(unit_norm(highs[i], ys)),
                        };
                        let air = 4.0;
                        let fs_i = fs * mapped.share(i);
                        let (pad_x, pad_y) = pad(fs_i);
                        fit_turn(p, &wedge, bx, by,
                                 estimate_text_width(&labels[i], fs_i) + 2.0 * pad_x + air,
                                 estimate_cap_height(fs_i) + 2.0 * pad_y + air)
                    }).collect())
            }
            (None, Some((starts, ends))) if globe.is_none() && scene.is_none() && !repel
                && st.nudge.is_none() => {
                df.float_col(crate::transform::CELL_LOWER)
                    .zip(df.float_col(crate::transform::CELL_UPPER))
                    .map(|(lows, highs)| rows.iter().map(|&(i, _, _)| {
                        let (x0, y0) = super::place(l, None, starts[i], lows[i], xs, ys);
                        let (x1, y1) = super::place(l, None, ends[i], highs[i], xs, ys);
                        let fs_i = fs * mapped.share(i);
                        let (w, h) = turned(estimate_text_width(&labels[i], fs_i) + 2.0 * pad(fs_i).0,
                                            estimate_cap_height(fs_i) + 2.0 * pad(fs_i).1, turn);
                        // The treemap's margin: a pixel off each border, and never
                        // less than half the side.
                        let room = |side: f64| (side - 2.0).max(side / 2.0);
                        let fit = (room((x1 - x0).abs()) / w).min(room((y1 - y0).abs()) / h);
                        (turn, if fit.is_finite() { fit.min(1.0) } else { 1.0 })
                    }).collect())
            }
            _ => None,
        };
        let turn_at = |k: usize| fitted.as_ref().map_or(turn, |f| f[k].0);
        // The share of the layer's size each name is drawn at: 1 unless it fits
        // its sector no other way.
        let scale_at = |k: usize| fitted.as_ref().map_or(1.0, |f| f[k].1.min(1.0));

        // The fourth collision modifier. A dot's overlap is its position and a
        // label's is its *ink*, so this is the one offset that cannot be computed
        // before the glyphs have a size — and this is where they get one.
        let repelled = repel.then(|| {
            // The dots, sorted into two kinds by where they sit. A dot drawn at
            // a label's own anchor is *its* dot: it sets how far that label rests
            // off its point, at the largest radius drawn there, and a sized dot
            // is cleared at the size it has. An anchor with no dot under it (a
            // line's end, a text-only plot) keeps the default radius, which is
            // what every label cleared before any dot was read. Every other dot
            // is an obstacle the label layer did not bring — an unnamed row of a
            // fuller table — and is kept once per place, at its largest radius.
            let key = |x: f64, y: f64| ((x + 0.0).to_bits(), (y + 0.0).to_bits());
            let mut widest: HashMap<(u64, u64), f64> = HashMap::new();
            for &(x, y, r) in dots {
                let at = widest.entry(key(x, y)).or_insert(r);
                *at = at.max(r);
            }
            let anchored: std::collections::HashSet<(u64, u64)> =
                rows.iter().map(|&(_, bx, by)| key(bx, by)).collect();
            let own: Vec<f64> = rows.iter()
                .map(|&(_, bx, by)| widest.get(&key(bx, by)).copied()
                    .unwrap_or(self.point_radius) + 1.0)
                .collect();
            let mut seen: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
            let others: Vec<(f64, f64, f64)> = dots.iter()
                .filter(|&&(x, y, _)| !anchored.contains(&key(x, y)) && seen.insert(key(x, y)))
                .map(|&(x, y, _)| (x, y, widest[&key(x, y)] + 1.0))
                .collect();
            let sizes: Vec<f64> = rows.iter().map(|&(i, _, _)| fs * mapped.share(i)).collect();
            place_repelled(&rows, labels, &sizes, &pad, st.nudge.as_deref(), turn, l, &own, &others)
        });
        let (repelled, crowding) = match repelled {
            Some((boxes, crowding)) => (Some(boxes), crowding),
            None => (None, Crowding::default()),
        };

        // The color the sentence chose for each label, if it chose one.
        let chosen = |i: usize| -> Option<String> {
            set_color.clone().or_else(|| group_vals?.get(i).and_then(|g| color_map.get(g).cloned()))
        };

        // A repelled label is placed by its **center**, since a box is what was
        // moved, so the group's anchor is `middle` whatever the nudge asked for —
        // the nudge is already spent, as the offset the placement started from.
        //
        // **So is a label in a box.** Its width is an estimate, and a word anchored
        // by one end puts the whole error of it at the other, so the letters sat
        // to one side of their box. Centered, they keep the same air at both ends.
        let side = match anchor { "start" => 1.0, "end" => -1.0, _ => 0.0 };
        let anchor = if repelled.is_some() || back.is_some() { "middle" } else { anchor };
        // Each label's place, found once and written twice when a halo is set:
        // every halo first, then every letter (`write_halos`).
        // A name whose sector has no room for any size of it, a share of zero, is
        // a share too small to have a region, and it is reported as a treemap's is.
        let no_room = fitted.as_ref().map_or(0, |f| f.iter().filter(|t| t.1 < 1e-3).count());
        // Each label's share of `fs`: its mapped size, times what its sector let
        // it keep. A nudge is measured in the label's own size, as it is in `fs`.
        let share_at = |k: usize| mapped.share(rows[k].0) * scale_at(k);
        let placed: Vec<(usize, f64, f64, Option<String>, &String)> = rows.iter().enumerate()
            .filter(|(k, _)| fitted.as_ref().map_or(true, |f| f[*k].1 >= 1e-3))
            .map(|(k, &(i, bx, by))| {
                let own = mapped.share(i);
                let (px, py) = match &repelled {
                    Some(boxes) => (boxes[k].cx, boxes[k].cy + dy * own),
                    // A nudge moves the box's near edge as far from the point as it
                    // moves the letters' without one, so the dot shows either way.
                    // Sideways the label runs from there along its own turn.
                    None if back.is_some() => {
                        let (pad_x, pad_y) = pad(fs * own);
                        let half = side * estimate_text_width(&labels[i], fs * own) / 2.0;
                        let (s, c) = turn.map_or((0.0, 1.0), |a| a.to_radians().sin_cos());
                        let down = if ndy == 0.0 { 0.0 } else { ndy.signum() * pad_y };
                        (bx + ndx * own + side * pad_x + half * c,
                         by + dy * share_at(k) + ndy * own + down - half * s)
                    }
                    None => (bx + ndx * own, by + dy * share_at(k) + ndy * own),
                };
                (k, px, py, chosen(i), &labels[i])
            })
            .collect();
        // The letters' reach along their line, from the point they turn about.
        let along = |w: f64| match anchor {
            "start" => (0.0, w),
            "end" => (-w, 0.0),
            _ => (-w / 2.0, w / 2.0),
        };
        let words: Vec<Word> = placed.iter().map(|(k, px, py, _, label)| {
            let fs_k = fs * share_at(*k);
            let half = estimate_cap_height(fs_k) / 2.0;
            Word {
                at: (*px, py - half), along: along(estimate_text_width(label, fs_k)), half,
                turn: turn_at(*k).unwrap_or(0.0),
            }
        }).collect();
        // **A name gives way to the name of a larger region** (ruled 2026-12-23). Names
        // stand at one size where their regions are, so in the middle of Europe they lay
        // on one another. The larger region is named first, and a name that would cover
        // one already written is left out and said. `repel` writes them all, each with a
        // line to its place.
        //
        // So is a name the edge of the map would cut: `limits` leave a strip of Spain
        // above Morocco, and half of its name. Its reach is kept, so an edge that the rows
        // set moves out to hold it, and only an edge the plot states leaves it out.
        //
        // **On a map of the world the edge is the earth's own** (ruled 2026-12-24). It
        // curves inside the panel's rectangle, so "New Zealand" ran 19 px over the line
        // around the earth while its box was inside the panel.
        let reach = |k: usize, word: &Word| {
            let (i, bx, by) = rows[k];
            let (mut left, mut right, mut up, mut down) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for (cx, cy) in word.corners(pad(fs * share_at(k))) {
                left = left.max(bx - cx);
                right = right.max(cx - bx);
                up = up.max(by - cy);
                down = down.max(cy - by);
            }
            let (air_x, air_y) = (label_air(l.w()), label_air(l.h()));
            LabelInk {
                at: (x_vals[i], y_vals[i]),
                left: left + air_x, right: right + air_x,
                up: up + air_y, down: down + air_y,
                panel: (l.w(), l.h()),
            }
        };
        let (mut covered, mut cut) = (0usize, 0usize);
        let regions = layer.encodings.get(&Channel::Group).and_then(|g| df.str_col(&g.field));
        let mut hidden: Vec<String> = Vec::new();
        let (placed, words) = match df.float_col(crate::render::geo::REGION_AREA).filter(|_| !repel) {
            Some(area) => {
                let of = |j: usize| area.get(rows[placed[j].0].0).copied().unwrap_or(0.0);
                let mut order: Vec<usize> = (0..placed.len()).collect();
                order.sort_by(|&a, &b| of(b).total_cmp(&of(a)));
                let mut taken: Vec<(f64, f64, f64, f64)> = Vec::new();
                let mut keep = vec![false; placed.len()];
                for j in order {
                    let at = words[j].corners(pad(fs * share_at(placed[j].0)));
                    let b = at.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
                        |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
                    let air = 1.5;
                    let past = globe.is_none() && (b.0 < l.x0 || b.2 > l.x1 || b.1 < l.y0 || b.3 > l.y1);
                    let off_earth = !past && globe.is_none() && ground.past_the_earth(b, air);
                    let over = !past && !off_earth && taken.iter().any(|t| b.0 < t.2 + air && t.0 < b.2 + air && b.1 < t.3 + air && t.1 < b.3 + air);
                    if past {
                        ink.ink.push(reach(placed[j].0, &words[j]));
                    }
                    if past || off_earth || over {
                        if over { covered += 1 } else { cut += 1 }
                        let i = rows[placed[j].0].0;
                        hidden.push(regions.and_then(|g| g.get(i)).unwrap_or(placed[j].4).clone());
                    } else {
                        keep[j] = true;
                        taken.push(b);
                    }
                }
                placed.into_iter().zip(words).zip(keep).filter(|(_, k)| *k).map(|(p, _)| p).unzip()
            }
            None => (placed, words),
        };
        if let Some(message) = names_left_out(&hidden, placed.len(), covered, cut) {
            remarks.push(Diagnostic { kind: DiagnosticKind::Assumption, message });
        }
        // Each label's box: its word, its size, and whether it has any words.
        let boxes_of = |inks: Option<&[String]>| -> Vec<BoxedWord> {
            placed.iter().zip(&words).enumerate()
                .filter(|(_, ((.., label), _))| !label.trim().is_empty())
                .map(|(j, ((k, ..), word))| BoxedWord {
                    word: *word, fs: fs * share_at(*k), ink: inks.map(|v| v[j].clone()),
                })
                .collect()
        };
        // The letters are read against their boxes, so the boxes are in the drawing
        // while the ink is chosen. They are then written again with their outline,
        // which takes the letters' ink when it has no color of its own.
        let unboxed = svg.len();
        if let Some(b) = &back {
            write_boxes(svg, b, Some(clip), &boxes_of(None));
        }
        let fills = default_inks(svg, st, ground,
            placed.iter().zip(&words).map(|((.., chosen, _), word)| (chosen.clone(), *word)));
        svg.truncate(unboxed);
        let boxed = back.as_ref().map(|_| boxes_of(Some(&fills)));
        let placed: Vec<(usize, f64, f64, String, &String)> = placed.into_iter().zip(fills)
            .map(|((k, px, py, _, label), fill)| (k, px, py, fill, label)).collect();

        // The leaders first, as one group, so that no connector is drawn over a
        // word. A label crosses nothing of its own — its leader stops at its own
        // border — but it can be crossed by a *neighbor's*, and the reader is
        // reading the words.
        if let Some(boxes) = &repelled {
            let mut leaders = String::new();
            for ((k, _, _, fill, _), word) in placed.iter().zip(&words) {
                if let Some((fx, fy, tx, ty)) = boxes[*k].leader() {
                    // A box is an edge to reach, so a boxed label's line ends on it,
                    // and it is read against the panel rather than the box: white
                    // letters in a dark box would have drawn it white on white.
                    let (tx, ty) = match &back {
                        Some(_) => word.nearest((fx, fy), pad(fs * share_at(*k))),
                        None => (tx, ty),
                    };
                    let ink = match &back {
                        Some(b) => b.leader_ink(fill, set_color.is_none() && group_vals.is_some(), ground.color),
                        None => fill.clone(),
                    };
                    writeln!(&mut leaders,
                        r#"    <line x1="{fx:.2}" y1="{fy:.2}" x2="{tx:.2}" y2="{ty:.2}" stroke="{}" stroke-width="0.7" stroke-opacity="{:.3}"/>"#,
                        ink, mapped.opacity(rows[*k].0) * 0.55
                    ).unwrap();
                }
            }
            if !leaders.is_empty() {
                writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
                svg.push_str(&leaders);
                writeln!(svg, "  </g>").unwrap();
            }
        }

        if let Some(message) = label_report(placed.len(), rows.len(), no_room) {
            remarks.push(Diagnostic { kind: DiagnosticKind::Assumption, message });
        }
        // A dodged or stacked label stands at its moved point, and a repelled one
        // at the middle of the box `repel` placed, so those places are written
        // down for the page (`write_row_places`).
        self.write_row_places(svg, l, df, placed.iter().map(|&(k, ..)| {
            let (i, bx, by) = rows[k];
            let at = repelled.as_ref().map_or((bx, by), |boxes| (boxes[k].cx, boxes[k].cy));
            (i, at, None)
        }));
        // The letters' reach past each point, measured on the glyph as written
        // here: its anchor, its baseline, its size and its turn.
        if polar.is_none() && globe.is_none() && scene.is_none() && repelled.is_none() {
            ink.ink.extend(placed.iter().zip(&words).map(|((k, ..), word)| reach(*k, word)));
        }
        // The panel's edge cuts whatever runs past it, so what it cuts is written
        // down: the letters, at the widths a font draws them.
        for ((k, _, _, _, label), word) in placed.iter().zip(&words) {
            let size = fs * share_at(*k);
            ink.cut.note(label, &Word { along: along(drawn_text_width(label, size)), ..*word }, size, l, polar);
        }
        if let (Some(b), Some(boxed)) = (&back, &boxed) {
            write_boxes(svg, b, Some(clip), boxed);
        }
        write_halos(svg, st, ground.color, clip, fs, anchor, dy,
                    placed.iter().map(|(k, x, y, _, l)| (*x, *y, l.as_str(), turn_at(*k), share_at(*k))));
        writeln!(svg,
            r##"  <g clip-path="url(#{clip})" font-family="system-ui,sans-serif" font-size="{fs}" text-anchor="{anchor}">"##
        ).unwrap();
        for (k, px, py, fill, label) in &placed {
            // A shrunk or a sized name carries its own size, and its baseline drops
            // by its own half cap height, so it stays centered on the point it names.
            let sc = share_at(*k);
            writeln!(svg,
                r#"    <text x="{px:.2}" y="{py:.2}"{}{} fill="{fill}" fill-opacity="{:.3}">{}</text>"#,
                turn_attr(turn_at(*k), *px, py - dy * sc), size_attr(fs, sc),
                mapped.opacity(rows[*k].0), esc(label)
            ).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();
        crowding
    }

    // -----------------------------------------------------------------------
    // Mark: text, in `nest` — the name inside its own region
    // -----------------------------------------------------------------------

    /// A label at the centroid of the region its row was packed into — what makes
    /// a treemap readable once the split is too wide for a legend to decode (spec
    /// §15).
    ///
    /// **The cells come from the space, not from here.** `Nest::regions` is the
    /// one answer to *which rectangle does this row get*, and `bar` asks it the
    /// same question with the same two columns, so a label cannot land in a cell
    /// its bar did not draw. That is the whole reason the packing moved down into
    /// `nest.rs`: two marks computing it separately is two marks that can disagree,
    /// and a name sitting a pixel outside its own rectangle is worse than no name,
    /// because nothing on the page says which region it belongs to.
    ///
    /// **A label that does not fit is not drawn, and is counted.** A packing puts
    /// many shares on one panel and most of them are smaller than a word; printing
    /// the ones that fit and saying nothing about the rest would let a reader take
    /// the labeled cells for all of them, which is §12's silent drop wearing a
    /// typographic excuse. So the layer reports its tally, once, as an Assumption:
    /// the plot drew, and the reader is told what is missing from it. This is the
    /// rule `repel` already carries for the same failure in the plane (spec §5).
    #[allow(clippy::too_many_arguments)]
    fn write_text_nest(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        x_field: &str, y_field: &str, cat_x: Option<&[String]>,
        labels: &[String],
        color_map: &HashMap<String, String>,
        clip: &str,
        ground: &Ground<'_>,
        nest: &Nest,
        remarks: &mut Vec<Diagnostic>,
    ) {
        // The measure is read raw, exactly as the bar's is: this space has no
        // position to map through, and the share a region reports is arithmetic on
        // the values themselves (which is why `check_nest` refuses a log scale).
        let Some(weights) = df.float_col(y_field) else { return };
        // The outer partition, when one is bound. A one-level packing has a single
        // slot and every row stands in it — the same degenerate reading `bar` takes,
        // and what Law 7's third relaxation exists to allow (`legality::positions`).
        let slots = if x_field.is_empty() {
            std::borrow::Cow::Owned(vec![0.0; weights.len()])
        } else {
            let Some(p) = super::positions(df, x_field, cat_x) else { return };
            p
        };

        let n = slots.len().min(weights.len()).min(labels.len());
        if n == 0 { return; }
        let (cells, _) = nest.regions(&slots[..n], &weights[..n]);

        let st = &layer.style;
        let set_color = super::set_color(layer);
        let group_vals = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));
        let fs = st.size.unwrap_or(self.font_md);
        let opacity = st.opacity.unwrap_or(1.0);
        let dy = estimate_cap_height(fs) / 2.0;
        let turn = turn_of(st);
        let mapped = Mapped::of(layer, df, whole, fs, opacity);

        // `style(nudge = )` is not read here, and the anchor is always `middle`. A
        // nudge steps a label off the point it would otherwise cover, and a region
        // has no dot underneath to clear — so honoring one would shove the name at
        // its own border for no reason. It is **refused** in `check_nest` rather
        // than ignored here, which is what keeps this line from being the
        // accept-and-drop §12 forbids: nothing reaches this function carrying one.
        let mut no_room = 0usize;
        let mut placed: Vec<(f64, f64, f64, Option<String>, &String, f64)> = Vec::new();
        for i in 0..n {
            let c = cells[i];
            let label = &labels[i];
            // A region with no area at all is a share too small to have a region,
            // which the bar does not draw either. Its name has nowhere to go, and
            // it is the one name left out, counted and reported below.
            if !(c.w >= 0.5 && c.h >= 0.5) {
                no_room += 1;
                continue;
            }
            // Does the name fit the rectangle that carries it? Width against the
            // ink the string will actually take, height against the cap height,
            // the two numbers the glyph is placed by, asked of the region rather
            // than of the panel. The one-pixel margin keeps a label off its own
            // border, which is where the reader looks to find the region's edge.
            // A turned name is measured turned: `angle = 90` is how a long name
            // fits a tall, narrow cell, so the fit has to ask the turned extent.
            //
            // **A name that does not fit is drawn smaller, at the size that fits**,
            // the rule a sunburst's names follow, and plotly's for both charts. It
            // was left out and reported until 2026-10-05, when the sunburst took
            // shrinking and one rule for a name in a region was asked for: the
            // book's treemap of 142 countries named 25 of them, and now names them
            // all, the smallest too small to read until the plot is zoomed.
            // A mapped size is the size the name is fitted at, and shrunk from.
            let own = mapped.share(i);
            let (pad_x, pad_y) = label_pad(st, fs * own);
            let (w, h) = turned(estimate_text_width(label, fs * own) + 2.0 * pad_x,
                                estimate_cap_height(fs * own) + 2.0 * pad_y, turn);
            let room = |side: f64| (side - 2.0).max(side / 2.0);
            let sc = own * (room(c.w) / w).min(room(c.h) / h).min(1.0);
            let fill = set_color.clone()
                .or_else(|| group_vals?.get(i).and_then(|g| color_map.get(g).cloned()));
            placed.push((c.x + c.w / 2.0, c.y + c.h / 2.0 + dy * sc, sc, fill, label, mapped.opacity(i)));
        }
        let drawn = placed.len();
        let words: Vec<Word> = placed.iter().map(|(x, y, sc, _, label, _)| {
            let (w, half) = (estimate_text_width(label, fs * sc), estimate_cap_height(fs * sc) / 2.0);
            Word { at: (*x, y - half), along: (-w / 2.0, w / 2.0), half, turn: turn.unwrap_or(0.0) }
        }).collect();
        // The boxes first, as in the plane: read under the letters, then written
        // with their outline.
        let back = Backing::of(st);
        let boxes_of = |inks: Option<&[String]>| -> Vec<BoxedWord> {
            placed.iter().zip(&words).enumerate()
                .filter(|(_, ((.., label, _), _))| !label.trim().is_empty())
                .map(|(j, ((_, _, sc, ..), word))| BoxedWord {
                    word: *word, fs: fs * sc, ink: inks.map(|v| v[j].clone()),
                })
                .collect()
        };
        let unboxed = svg.len();
        if let Some(b) = &back {
            write_boxes(svg, b, Some(clip), &boxes_of(None));
        }
        let fills = default_inks(svg, st, ground,
            placed.iter().zip(&words).map(|((_, _, _, chosen, ..), word)| (chosen.clone(), *word)));
        svg.truncate(unboxed);
        if let Some(b) = &back {
            write_boxes(svg, b, Some(clip), &boxes_of(Some(&fills)));
        }
        write_halos(svg, st, ground.color, clip, fs, "middle", dy,
                    placed.iter().map(|(x, y, sc, _, l, _)| (*x, *y, l.as_str(), turn, *sc)));
        writeln!(svg,
            r##"  <g clip-path="url(#{clip})" font-family="system-ui,sans-serif" font-size="{fs}" text-anchor="middle">"##
        ).unwrap();
        for ((x, y, sc, _, label, op), fill) in placed.iter().zip(&fills) {
            writeln!(svg,
                r#"    <text x="{x:.2}" y="{y:.2}"{}{} fill="{fill}" fill-opacity="{op:.3}">{}</text>"#,
                turn_attr(turn, *x, y - dy * sc), size_attr(fs, *sc), esc(label)
            ).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();

        // **The drawn count leads, and it is the reason this sentence is shaped the
        // way it is.** Reporting only what was left out made the reader subtract,
        // and the subtraction was wrong wherever a share was too small to have a
        // region: the book's own treemap said *116 of 142 were left out* over a
        // plot carrying 25 names, because the 142nd was in neither number. Naming
        // what was drawn leaves nothing to work out.
        if let Some(message) = label_report(drawn, n, no_room) {
            remarks.push(Diagnostic { kind: DiagnosticKind::Assumption, message });
        }
    }
}

/// The sentence that accounts for the labels a map had no room for, or `None` when every
/// region has one. The larger regions left out are named first, up to six.
fn names_left_out(hidden: &[String], drawn: usize, covered: usize, cut: usize) -> Option<String> {
    let (k, all) = (hidden.len(), hidden.len() + drawn);
    if k == 0 {
        return None;
    }
    let mut named: Vec<String> = hidden.iter().take(6).map(|n| format!("`{n}`")).collect();
    if k > 6 {
        named.push(format!("{} more", k - 6));
    }
    let list = match named.as_slice() {
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
        [] => String::new(),
    };
    let why = match (covered, cut) {
        (_, 0) => "cover the label of a larger region",
        (0, _) => "run past the edge of the map",
        _ => "cover the label of a larger region or run past the edge of the map",
    };
    let fix = match covered {
        0 => "or write `limits` on `x` and `y` that reach further.",
        _ => "make the plot larger with `theme(width = )`, or write every label, moved off \
              the others, with `text * repel`.",
    };
    Some(format!(
        "gog: {k} of {all} regions have no label, since each label would {why}: {list}. \
         Write the labels smaller with `style(size = )`, {fix}"
    ))
}

/// The sentence that accounts for the names with no region to be drawn in, or
/// `None` when every name was drawn. A treemap's and a sunburst's names are both
/// drawn smaller when they do not fit, so the one name left out is a share too
/// small to have a region at all, and its fixes are the ones that give a share
/// room: fewer categories, or a larger plot. A smaller `style(size = )` cannot.
fn label_report(drawn: usize, n: usize, no_room: usize) -> Option<String> {
    let why = match no_room {
        0 => return None,
        1 => "one share is too small to have a region at all".to_string(),
        k => format!("{k} shares are too small to have a region at all"),
    };
    Some(format!(
        "gog: {drawn} of {n} labels are drawn — {why}. Fewer categories or a larger plot \
         (`theme(width =, height =)`) gives every share room."
    ))
}

// ---------------------------------------------------------------------------
// `repel` — the placement that moves labels off one another
//
// The fourth collision modifier (spec §5), and the only one that runs here rather
// than in `transform.rs`. `dodge`, `stack` and `jitter` all resolve marks that
// share a *position*, which is a fact about the data; a label is as wide as the
// word it draws, so two labels collide at positions their points never shared, and
// the collision does not exist until the glyphs have a size. This file is where
// they get one, so this is where the offset is computed.
// ---------------------------------------------------------------------------

/// The air left around a label's ink, as a fraction of the font size: what keeps
/// two separated labels from ending up shoulder to shoulder with no gap at all.
/// Derived from the size, the way the nudge's distance is — a knob for it would be
/// a second, quieter way of saying `style(size = )`.
const REPEL_PAD_X: f64 = 0.30;
const REPEL_PAD_Y: f64 = 0.40;

/// How much of an overlap one pass undoes. Less than all of it, because a label in
/// a crowd is pushed by several neighbors at once and each one is answering a
/// picture that is about to change; taking half the correction each time lets the
/// whole panel settle instead of two labels trading places forever.
const REPEL_RELAX: f64 = 0.5;

/// How hard a label is pulled back toward its own point while the crowd is being
/// sorted out. It fades to nothing over the first part of the run, so the last
/// passes are pure separation and the result is settled rather than mid-argument.
const REPEL_PULL: f64 = 0.08;

/// How far a label that is still colliding is shaken each early pass, as a fraction
/// of the font size, fading out with the pull.
///
/// Separation alone gets stuck: a label squeezed between two neighbors is pushed
/// both ways at once and goes nowhere, even when there is free room one step
/// around either of them. The shake is what lets it out of that pocket. It is
/// applied only to a label that ran into *another label* on the pass before —
/// resting contact with its own dot is the intended steady state, not a jam, and
/// shaking it reintroduced the instability the shake exists to escape. The
/// direction is *hashed*, seeded from the row and the pass — the plot is shaken
/// the same way every time it is drawn, which is the whole difference between
/// annealing and a picture that changes when nobody changed anything.
const REPEL_KICK: f64 = 0.25;

/// One label's ink, as the rectangle the placement moves.
struct LabelBox {
    /// Half the padded ink — what two labels are kept out of each other by.
    hw: f64,
    hh: f64,
    /// Where the label is now: the center of that rectangle.
    cx: f64,
    cy: f64,
    /// The point the label names: the foot of its leader line, and an obstacle to
    /// every label, its own included. What a label rests *beside* rather than on.
    ax: f64,
    ay: f64,
    /// What the pull drags the label toward while the crowd is sorted out. With a
    /// nudge it is the nudged offset — the side the writer named. With none it is
    /// the **anchor itself**: the pull draws the label in, the dot pushes it back
    /// out, and the two settle just clear of the dot on whichever side the crowd
    /// leaves room. Nothing here says "above" — the resting side is found, not
    /// chosen. (It used to be the initial above-the-dot offset, which dragged
    /// every label back to the top of its dot each pass — half of the upward
    /// bias a reader measured at 24 of 26 labels; [`parting_dir`] tells the
    /// other half.)
    tx: f64,
    ty: f64,
    /// The label's font size, which its air, its shake and its leader are
    /// measured in.
    fs: f64,
}

impl LabelBox {
    /// Does this box overlap another? Two rectangles, so both axes have to.
    ///
    /// `shrink` takes the air back off first. The placement works with the padded
    /// box, because two words a hair apart are two words nobody can read; the
    /// *report* at the end is about ink, because a reader told that labels overlap
    /// will look for the ones that touch and has been misled if none does.
    fn hits(&self, o: &LabelBox, shrink: (f64, f64)) -> bool {
        (o.cx - self.cx).abs() < self.hw + o.hw - shrink.0
            && (o.cy - self.cy).abs() < self.hh + o.hh - shrink.1
    }

    /// The connector back to the point, when the label has left it: from the point
    /// to the nearest place on the label's own border.
    ///
    /// A label that only took its resting step off the dot needs none — the eye
    /// pairs a word with the dot beside it, and a line from every label is a panel
    /// full of lines. So it draws once the label is more than a line of text from
    /// its point, which is the distance at which a word stops looking attached to
    /// anything.
    fn leader(&self) -> Option<(f64, f64, f64, f64)> {
        let ex = self.ax.clamp(self.cx - self.hw, self.cx + self.hw);
        let ey = self.ay.clamp(self.cy - self.hh, self.cy + self.hh);
        let gap = ((ex - self.ax).powi(2) + (ey - self.ay).powi(2)).sqrt();
        (gap > self.fs).then_some((self.ax, self.ay, ex, ey))
    }
}

/// Which way two overlapping things part: along the line between their centers,
/// as a unit vector.
///
/// The center line rather than the axis of least overlap, on purpose. The
/// axis-aligned escape is the smaller move for one pass, but it can only ever
/// send a label straight up, down, left or right — and for words, wider than
/// they are tall, that axis is almost always vertical, so a crowd stacked into
/// a column and the column re-formed every pass whatever the spring did.
/// Along the center line a squeezed label slides *around* its neighbor
/// instead, and the crowd settles on whichever sides have room.
///
/// Two centers at the *identical* pixel have no line between them, and that is
/// the one place the placement could have reached for a random number: it
/// hashes the two rows and their coordinates instead, `jitter`'s rule, so a
/// tie parts the same way every time the same table is drawn. One
/// specification is one picture (spec §5).
fn parting_dir(dx: f64, dy: f64, i: usize, j: usize, a: f64, b: f64) -> (f64, f64) {
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > 1e-9 {
        return (dx / dist, dy / dist);
    }
    let seed = (i as u64)
        .wrapping_mul(0x9E3779B97F4A7C15)
        ^ (j as u64).rotate_left(23)
        ^ a.to_bits().rotate_left(17)
        ^ b.to_bits().rotate_left(43);
    let angle = hash01(seed) * std::f64::consts::TAU;
    (angle.cos(), angle.sin())
}

/// Move the labels that overlap until they do not — `text * repel`, whole.
///
/// **What it moves them off.** Two things: the other labels' ink, and every dot
/// drawn in the panel, each at the radius it is drawn at. In the ordinary
/// `point + text` sentence the labels share `x`, `y` and the table with the dots,
/// so every dot is some label's anchor and `others` is empty. It is not empty when
/// the label layer names only a few rows of a fuller table, and those unnamed dots
/// are the ones a label would otherwise land on.
///
/// **How.** Each pass nudges every overlapping pair apart along the line between
/// their centers ([`parting_dir`]), by the least the overlap requires. Half the
/// correction is taken at a time ([`REPEL_RELAX`]) because each label is being
/// pushed by several neighbors at once. A pull toward the label's own point
/// ([`REPEL_PULL`]) runs alongside and fades out, so the run ends in pure
/// separation and settles. The pull and the dot's push are one mechanism: the
/// pull draws the label in, the dot holds it out, and the label comes to rest
/// just clear of its dot on **whichever side has the least competing pressure**
/// — no side is preferred. It was not always so: the spring once targeted the
/// label's *initial* above-the-dot offset rather than the point, and the escape
/// ran along the axis of least overlap, which for words is nearly always
/// vertical — together they put 24 of 26 labels above their point on a fixture
/// where ggrepel spreads them to every side. A reader measured the bias,
/// diagnosed both mechanisms and prototyped the fix.
///
/// **Nothing is dropped, and nothing is silent** (§12). Every label draws: the
/// panel is clamped against, so none is pushed out of the picture and clipped away.
/// Past some density there is no overlap-free arrangement at all, and then the
/// layer says how many labels are still touching rather than leaving the reader to
/// notice. That the placement gets a fixed budget rather than unlimited passes
/// changes nothing about this — whatever the budget did not finish is counted by
/// the same line.
fn place_repelled(
    rows: &[(usize, f64, f64)],
    labels: &[String],
    // Each row's font size, in the order of `rows`: the layer's, or a mapped one.
    sizes: &[f64],
    // How far a label's box reaches past its letters on each side, at a font size:
    // the ink `style(background = )` adds, and nothing without one.
    pad: &dyn Fn(f64) -> (f64, f64),
    nudge: Option<&str>,
    // `style(angle = )`: the box a label is moved by is its *turned* extent, so a
    // word turned upright is kept apart by its height on the page, not its width.
    turn: Option<f64>,
    l: &Layout,
    // One clearance per entry of `rows`, in the same order: a dot sized by a
    // channel is cleared at the radius it actually has, not the default —
    // found by a network whose hub labels struck through their `size(degree)`
    // dots while every small node's name rested clear.
    dots: &[f64],
    // The dots no label names, as `(x, y, clearance)`: the rest of a fuller
    // table under a label layer that names only a few of its rows. A label
    // steps off them exactly as it steps off another label's anchor.
    others: &[(f64, f64, f64)],
) -> (Vec<LabelBox>, Crowding) {
    let mut bs: Vec<LabelBox> = rows
        .iter()
        .enumerate()
        .map(|(bi, &(i, ax, ay))| {
            let fs = sizes[bi];
            let (pad_x, pad_y) = pad(fs);
            let (w, h) = turned(estimate_text_width(&labels[i], fs) + 2.0 * pad_x,
                                estimate_cap_height(fs) + 2.0 * pad_y, turn);
            let hh = (h + fs * REPEL_PAD_Y) / 2.0;
            // The nudge, restated as an offset of the label's *center*. The glyph
            // itself is anchored by its near edge when nudged sideways, so the
            // conversion carries the half-width — the same label in the same place,
            // described the way a box has to be described.
            //
            // **With no nudge the label still starts off its dot**, and this is
            // where a repelled label parts company with a plain one. A plain label
            // is centered on its point, dot and all, because it was put there
            // deliberately; a repelled label is being placed *for* the reader, and
            // a word with a dot in the middle of it is the thing the reader was
            // trying to see. The start is just clear of the dot — above it, which
            // keeps a lone label's rest stable and predictable — but the start is
            // *only* a start: where the label rests is decided by the pull and
            // the crowd, not by this offset.
            let (nx, ny) = match nudge {
                Some("up") => (0.0, -(fs + pad_y)),
                Some("down") => (0.0, fs + pad_y),
                Some("left") => (-(fs * 0.6 + w / 2.0), 0.0),
                Some("right") => (fs * 0.6 + w / 2.0, 0.0),
                _ => (0.0, -(dots[bi] + hh)),
            };
            // The pull's target: the nudged offset when a nudge named a side, the
            // anchor itself when none did — direction-free, the dot's own push
            // supplying the clearance.
            let (tx, ty) = if nudge.is_some() { (ax + nx, ay + ny) } else { (ax, ay) };
            LabelBox {
                hw: (w + fs * REPEL_PAD_X) / 2.0,
                hh,
                cx: ax + nx, cy: ay + ny,
                ax, ay,
                tx, ty,
                fs,
            }
        })
        .collect();

    let n = bs.len();
    let unnamed = others.len();
    // The placement is quadratic in the labels and iterative, so it is given a
    // budget rather than a fixed number of passes: a panel of twenty names is
    // solved thoroughly, and one of two thousand is not allowed to cost a reader a
    // second of waiting. The budget can only cost quality, never honesty — what it
    // leaves touching is reported below exactly as an impossible packing is. The
    // unnamed dots are paid for the same way: each pass checks every label against
    // every one of them, so a few names over a hundred thousand dots is given
    // fewer passes rather than a longer wait.
    let iters = if n < 2 { 0 } else { (40_000_000.0 / (n * (n + unnamed)) as f64) as usize };
    let iters = iters.clamp(if n < 2 { 0 } else { 24 }, 240);
    let anneal = (iters * 3 / 5).max(1);

    // Which labels ran into something on the pass before. Only those are shaken:
    // a label standing on its own is where it should be, and moving it would be
    // annealing the part of the picture that was already right.
    let mut bumped = vec![false; n];

    for it in 0..iters {
        if it < anneal {
            let cool = 1.0 - it as f64 / anneal as f64;
            let pull = REPEL_PULL * cool;
            for (i, b) in bs.iter_mut().enumerate() {
                let kick = b.fs * REPEL_KICK * cool;
                b.cx += (b.tx - b.cx) * pull;
                b.cy += (b.ty - b.cy) * pull;
                if bumped[i] {
                    let seed = (i as u64)
                        .wrapping_mul(0x9E3779B97F4A7C15)
                        ^ (it as u64).rotate_left(31)
                        ^ b.ax.to_bits().rotate_left(17)
                        ^ b.ay.to_bits().rotate_left(43);
                    let angle = hash01(seed) * std::f64::consts::TAU;
                    b.cx += angle.cos() * kick;
                    b.cy += angle.sin() * kick;
                }
            }
        }
        bumped.fill(false);
        let mut moved = false;

        // Label against label. The overlap is a fact about the boxes; the escape
        // runs along the line between their centers, half each way.
        for i in 0..n {
            for j in (i + 1)..n {
                let (dx, dy) = (bs[j].cx - bs[i].cx, bs[j].cy - bs[i].cy);
                let ox = (bs[i].hw + bs[j].hw) - dx.abs();
                let oy = (bs[i].hh + bs[j].hh) - dy.abs();
                if ox <= 0.0 || oy <= 0.0 {
                    continue;
                }
                moved = true;
                bumped[i] = true;
                bumped[j] = true;
                let (ux, uy) = parting_dir(dx, dy, i, j, bs[i].ax, bs[j].ax);
                let m = ox.min(oy) * 0.5 * REPEL_RELAX;
                bs[i].cx -= ux * m;
                bs[i].cy -= uy * m;
                bs[j].cx += ux * m;
                bs[j].cy += uy * m;
            }
        }

        // Label against the points — every one of them, its own included. Against
        // its *own* dot this is half of the resting mechanism: the pull drags the
        // label toward the point, this push holds it out, and the two settle at
        // clearance on whichever side the crowd leaves free. Against the *other*
        // dots it stops a crowd from shoving a label onto a point it does not
        // name. The point does not move, so the label takes the whole correction
        // rather than half of it.
        //
        // **Only while there is still room to look for.** Once the pull has faded
        // the placement stops asking labels to clear the dots, because the two
        // constraints can deadlock: a word with another word above it and its own
        // dot below is pushed both ways at once and stays where it is, overlapping.
        // When it comes to a choice the words win, since a word over a dot is
        // readable and two words over each other are not.
        for i in 0..(if it < anneal { n } else { 0 }) {
            // The named dots first, in row order, then the unnamed ones: with no
            // unnamed dot this is the loop it always was, pass for pass.
            //
            // **An unnamed dot moves a label only while the label is beside its
            // own point.** Once a label is a line of text away, where it would
            // earn a leader, the dots nobody named stop pushing it. Without this
            // a solid cloud has no free room anywhere inside it, so every label
            // over it was pushed out to the cloud's edge, with a leader across
            // the whole cloud; a word over a dot it does not name is still
            // readable, which is the reason words already beat dots above.
            let reach = if unnamed > 0 && bs[i].leader().is_some() { n } else { n + unnamed };
            for k in 0..reach {
                let (ax, ay, clear) = if k < n {
                    (bs[k].ax, bs[k].ay, dots[k])
                } else {
                    others[k - n]
                };
                let (dx, dy) = (bs[i].cx - ax, bs[i].cy - ay);
                let ox = (bs[i].hw + clear) - dx.abs();
                let oy = (bs[i].hh + clear) - dy.abs();
                if ox <= 0.0 || oy <= 0.0 {
                    continue;
                }
                moved = true;
                let (ux, uy) = parting_dir(dx, dy, i, k, bs[i].ax, ax);
                let m = ox.min(oy) * REPEL_RELAX;
                bs[i].cx += ux * m;
                bs[i].cy += uy * m;
            }
        }

        clamp_into_panel(&mut bs, l);
        // Settled: the pull is spent and the last pass moved nothing.
        if !moved && it >= anneal {
            break;
        }
    }
    clamp_into_panel(&mut bs, l);

    // What is still touching — the *ink*, with the air taken back off, so the count
    // names labels a reader can see running into each other. Returned rather than
    // said: the renderer says it once for the layer, naming the panels, as an
    // Assumption (the plot drew, and every label is on it, §12).
    // The air of the two labels, each at its own size.
    let shrink = |i: usize, j: usize| {
        let fs = (bs[i].fs + bs[j].fs) / 2.0;
        (fs * REPEL_PAD_X, fs * REPEL_PAD_Y)
    };
    let stuck = (0..n).filter(|&i| (0..n).any(|j| j != i && bs[i].hits(&bs[j], shrink(i, j)))).count();
    (bs, Crowding { stuck, labels: n })
}


/// How far one label's letters reach past the point it names, in pixels, each way,
/// and where that point is on the two scales.
///
/// **The axes are fitted before any letter has a size**, in the data's units,
/// while a label's reach is in the font's. So a label at the edge of the data ran
/// past the panel and was cut by it: a sideways mean nudged right, "80.7", lost
/// its last digit. The renderer reads these after drawing, widens each free end
/// of a numeric axis just enough to hold the letters, and draws again
/// (`svg::room_for_labels`). Measured here, where the glyph is placed, so the
/// room and the drawing cannot disagree about where a label is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelInk {
    /// The point the label names, in the scales' own units.
    pub(crate) at: (f64, f64),
    /// The letters' reach past the point toward each side of the page.
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) up: f64,
    pub(crate) down: f64,
    /// The panel's width and height, which turn a reach in pixels into one in
    /// the scale's units.
    pub(crate) panel: (f64, f64),
}

/// What one drawing of a layer's labels hands the renderer: how far each reaches
/// past its point, and which ones the panel's edge cuts.
#[derive(Debug, Default)]
pub(crate) struct LabelReach {
    pub(crate) ink: Vec<LabelInk>,
    pub(crate) cut: CutLabels,
}

/// The labels whose letters the panel's edge cuts, over every panel and moment,
/// each named once.
///
/// **A name cut short reads as another name, so it is said** (ruled 2026-12-22):
/// "Busan Metropolitan City" printed as "Bu" with no message. An axis makes room
/// for its labels (`svg::room_for_labels`), and four kinds are left without any: a
/// label longer than the share an axis gives, one past an end stated with
/// `limits`, one on a category's outer slot, and one in a space whose panel has no
/// axis to widen.
#[derive(Debug, Default)]
pub(crate) struct CutLabels {
    names: Vec<String>,
    /// Whether any runs past the left, right, top and bottom edge. Round a circle
    /// the one edge is the rim, where the radius ends, and it is the top's.
    past: [bool; 4],
}

/// What stands at one side of the panel, for a label that ran past it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Edge {
    /// An end of a numeric axis that the data chose.
    Open,
    /// An end that stays where it is: stated with `limits`, or a bar's baseline.
    Held,
    /// No numeric axis: a category's outer slot, a freed axis, or another space.
    Bare,
}

impl CutLabels {
    /// How far past the edge letters have to run to be cut, as a share of their
    /// size: about half a letter. Less than that is inside the error of a width
    /// read without the font, and a word that lost it still reads.
    const PAST: f64 = 0.25;

    fn note(&mut self, label: &str, word: &Word, size: f64, l: &Layout, polar: Option<&Polar>) {
        if label.trim().is_empty() {
            return;
        }
        let by = Self::PAST * size;
        let mut past = [false; 4];
        for (x, y) in word.corners((0.0, 0.0)) {
            if let Some(p) = polar {
                past[2] |= (x - p.cx).hypot(y - p.cy) > p.r_max + crate::render::polar::RIM_CLIP + by;
                continue;
            }
            past[0] |= x < l.x0 - by;
            past[1] |= x > l.x1 + by;
            past[2] |= y < l.y0 - by;
            past[3] |= y > l.y1 + by;
        }
        if past == [false; 4] {
            return;
        }
        for (all, one) in self.past.iter_mut().zip(past) {
            *all |= one;
        }
        if !self.names.iter().any(|n| n == label) {
            self.names.push(label.to_string());
        }
    }

    /// The Assumption the plot owes its reader. `edges` is what stands at the left,
    /// right, top and bottom of the panel, and `round` a circle's, whose one end is
    /// the radius's and whose size is held by the shorter side.
    ///
    /// **Each way out is offered only where it works.** At an end that is held, a
    /// label over a value the end stands at is past the edge at any size, so only a
    /// further end holds it. Where the data chose the end, the axis would have made
    /// room for a shorter label, so smaller letters, a larger plot and stated ends
    /// all do. Where no numeric axis ends, there is no end to state. A plot in an
    /// arrangement (`composed`) has a share of its size, so the arrangement grows.
    pub(crate) fn remark(&self, edges: [Edge; 4], round: bool, composed: bool) -> Option<Diagnostic> {
        let quoted: Vec<String> = self.names.iter().take(3).map(|n| format!("\"{n}\"")).collect();
        let named = match (self.names.len(), quoted.as_slice()) {
            (0, _) => return None,
            (1, _) => format!("the label {} runs past the edge of its panel and is cut there", quoted[0]),
            (n @ 2..=3, [init @ .., last]) => format!(
                "{n} labels run past the edge of their panel and are cut there: {} and {last}", init.join(", ")),
            (n, _) => format!(
                "{n} labels run past the edge of their panel and are cut there: {} and {} more",
                quoted.join(", "), n - 3),
        };
        let them = if self.names.len() == 1 { "it" } else { "them" };
        // The two axes, each with whether a label ran past an end of this kind.
        let cut = |kind: Edge| [0, 2].map(|a| (a..a + 2).any(|i| self.past[i] && edges[i] == kind));
        let (held, open, bare) = (cut(Edge::Held), cut(Edge::Open), cut(Edge::Bare));
        let limits = |on: [bool; 2]| match on {
            [true, true] => Some("`limits` on `x` and `y` that reach further"),
            [true, false] => Some("`limits` on `x` that reach further"),
            [false, true] => Some("`limits` on `y` that reach further"),
            [false, false] => None,
        };
        let whole = if composed { "arrangement" } else { "plot" };
        let larger = match [open[0] || bare[0], open[1] || bare[1]] {
            [false, false] => None,
            _ if round => Some(format!("a larger {whole} (`theme(width =, height = )`)")),
            [true, false] => Some(format!("a wider {whole} (`theme(width = )`)")),
            [false, true] => Some(format!("a taller {whole} (`theme(height = )`)")),
            [true, true] => Some(format!("a larger {whole} (`theme(width =, height = )`)")),
        };
        let small = "smaller letters (`style(size = )`)";
        let ways = match (limits(held), larger) {
            (Some(l), None) => format!("write {l}"),
            (Some(l), Some(larger)) => format!("write {l}, and use {small} or {larger}"),
            (None, larger) => {
                let larger = larger.unwrap_or_default();
                match limits(open) {
                    Some(l) => format!("use {small}, {larger}, or {l}"),
                    None => format!("use {small} or {larger}"),
                }
            }
        };
        Some(Diagnostic {
            kind: DiagnosticKind::Assumption,
            message: format!("gog: {named}. To print the whole of {them}, {ways}."),
        })
    }
}

/// The clear space kept between a label and the panel's edge, in pixels, so the
/// letters given room do not touch the frame. The least a label keeps
/// ([`label_air`]), and what a large dot at the edge keeps.
pub(crate) const LABEL_AIR: f64 = 3.0;

/// The clear space a label's letters keep from the panel's edge, in pixels, along
/// a panel `len` pixels long: half the margin the axis leaves past its data, and
/// never less than [`LABEL_AIR`].
///
/// An axis breathes past its data by [`AXIS_EXPAND`] of the data's span at each
/// end, which is `AXIS_EXPAND / (1 + 2 AXIS_EXPAND)` of the panel. A label whose
/// letters reach past that margin moves the axis's end (`room_for_labels`), and
/// with 3 pixels of air it then sat against the frame: a star nudged up above a
/// group's highest point touched the top of the panel while the point below it
/// had 24 pixels (ruled 2026-12-21). Half the data's margin keeps the letters
/// clear of the frame. A 13 px label centered on a point at the edge reaches
/// less than that past it on a panel longer than 206 px, so there it moves no
/// axis, as before; on a shorter panel it now moves the end a little, as it
/// already did below 169 px.
pub(crate) fn label_air(len: f64) -> f64 {
    let margin = len * AXIS_EXPAND / (1.0 + 2.0 * AXIS_EXPAND);
    (margin / 2.0).max(LABEL_AIR)
}

/// What `repel` could not separate in one drawing of a layer: how many labels
/// still overlap another, of how many it placed.
///
/// **Returned to the renderer rather than said here**, because only the renderer
/// knows which panel and which moment this was. Said by each drawing, a faceted
/// plot printed one line per panel with nothing to tell the lines apart; the
/// renderer keeps each panel's most crowded moment and says one line per layer,
/// naming the panels ([`Crowding::remark`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Crowding {
    pub(crate) stuck: usize,
    pub(crate) labels: usize,
}

impl Crowding {
    /// Two drawings of one moment, such as a selection's two passes, which draw
    /// different rows of the one layer.
    pub(crate) fn add(&mut self, other: Crowding) {
        self.stuck += other.stuck;
        self.labels += other.labels;
    }

    /// The Assumption one layer's crowding owes its reader, from each panel's most
    /// crowded moment: `(the panel's name, what repel left there)`, `None` for the
    /// plot's one panel. `panels` is how many the plot has, `moments` how many it
    /// plays.
    pub(crate) fn remark(crowded: &[(Option<String>, Crowding)], panels: usize, moments: usize)
        -> Option<Diagnostic> {
        let when = if moments > 1 { ", at the most crowded moment" } else { "" };
        let rest = "Every label was drawn, so none is missing; they are crowded. A larger plot \
                    (`theme(width =, height =)`), a smaller `style(size = )`, or fewer rows in the \
                    layer separates them.";
        let message = match crowded {
            [] => return None,
            [(None, c)] => format!(
                "gog: {} of {} labels still overlap another one after `repel` moved them{when} — \
                 there is no arrangement of this many words that fits this panel. {rest}",
                c.stuck, c.labels
            ),
            _ => {
                let each: Vec<String> = crowded.iter()
                    .map(|(name, c)| format!("`{}` ({} of {})",
                        name.as_deref().unwrap_or("?"), c.stuck, c.labels))
                    .collect();
                let listed = match each.as_slice() {
                    [one] => one.clone(),
                    [init @ .., last] => format!("{} and {last}", init.join(", ")),
                    [] => String::new(),
                };
                format!(
                    "gog: labels still overlap another one after `repel` moved them{when}, in {} \
                     of {panels} panels: {listed}. There is no arrangement of that many words \
                     that fits those panels. {rest}",
                    crowded.len()
                )
            }
        };
        Some(Diagnostic { kind: DiagnosticKind::Assumption, message })
    }
}

/// Hold every label inside the panel. The glyphs are clipped to it, so a label
/// pushed past the edge would be cut in half or vanish — which is the silent drop
/// (§12) arriving by way of the placement rather than the data. A label too wide
/// for the panel it is in has nowhere to be but the middle.
fn clamp_into_panel(bs: &mut [LabelBox], l: &Layout) {
    for b in bs.iter_mut() {
        let (lo, hi) = (l.x0 + b.hw, l.x1 - b.hw);
        b.cx = if lo <= hi { b.cx.clamp(lo, hi) } else { (l.x0 + l.x1) / 2.0 };
        let (lo, hi) = (l.y0 + b.hh, l.y1 - b.hh);
        b.cy = if lo <= hi { b.cy.clamp(lo, hi) } else { (l.y0 + l.y1) / 2.0 };
    }
}

/// `style(border_color =, border_size =)` on `text` — the halo: each label's
/// outline stroked around its letters, so a name reads clearly over lines,
/// contours or dense points. **Every halo is drawn before any letter**, as one
/// group beneath the letters' group. A stroke painted under each label on its
/// own (`paint-order`, as the cube's frame labels do) lets a later label's halo
/// erase an earlier neighbor's letters wherever two overlap, which drops a name
/// with no message (§12); drawn as one layer under all the letters, a halo
/// clears the marks beneath the text and never another label. The inner half
/// of each stroke lies under its own letter, so half the width shows. Either
/// setting alone works, as on every mark that takes a border: an unset color is
/// the panel's background color (`ground`, the halo the cube's frame labels wear), an unset
/// width 3. A width of 0 draws none, and a set border draws solid, as a bar's
/// does, so `opacity` fades the letters and not the ground cleared around them.
fn write_halos<'a>(
    svg: &mut String, st: &StyleSpec, ground: &str, clip: &str, fs: f64, anchor: &str,
    // The letters' baseline drop, and with each label its turn and the share of
    // `fs` it is drawn at, so each halo turns about the same point as the label
    // it clears ground for, and at the same size.
    dy: f64,
    labels: impl Iterator<Item = (f64, f64, &'a str, Option<f64>, f64)>,
) {
    let Some((w, c)) = halo(st, ground) else { return };
    let c = esc(c);
    writeln!(svg,
        r##"  <g clip-path="url(#{clip})" font-family="system-ui,sans-serif" font-size="{fs}" text-anchor="{anchor}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linejoin="round">"##
    ).unwrap();
    for (x, y, label, turn, sc) in labels {
        writeln!(svg, r#"    <text x="{x:.2}" y="{y:.2}"{}{}>{}</text>"#,
            turn_attr(turn, x, y - dy * sc), size_attr(fs, sc), esc(label)).unwrap();
    }
    writeln!(svg, "  </g>").unwrap();
}

/// The air between a label's letters and the edge of its box, on each side, as a
/// share of the font size: more along the line than across it, since the letters'
/// tails already reach below the cap height the box is measured from.
const BOX_PAD: (f64, f64) = (0.40, 0.30);

/// The radius of a box's corners, as a share of the font size.
const BOX_ROUND: f64 = 0.22;

/// `style(background = )` on `text`: the filled box drawn behind each label (spec
/// §4, ruled 2026-12-22), and its outline.
///
/// `border_color` and `border_size` draw the outline here. Without a box they draw
/// the halo round the letters, so a border goes round the label either way. An
/// unset width is 1, as on every filled mark, and an unset color is the label's own
/// ink: the panel's color, which a bar's outline takes, would be no line at all
/// round a white box on a white panel. With neither set there is no outline.
pub(crate) struct Backing<'a> {
    fill: &'a str,
    edge: Option<(Option<&'a str>, f64)>,
}

/// One label's box: the word it stands behind, at its own size, and the letters'
/// ink, which an outline with no color takes. No ink draws no outline.
pub(crate) struct BoxedWord {
    pub(crate) word: Word,
    pub(crate) fs: f64,
    pub(crate) ink: Option<String>,
}

impl<'a> Backing<'a> {
    pub(crate) fn of(st: &'a StyleSpec) -> Option<Self> {
        let fill = st.background.as_deref()?;
        let edge = (st.border_color.is_some() || st.border_size.is_some())
            .then(|| (st.border_color.as_deref(), st.border_size.unwrap_or(1.0)))
            .filter(|(_, w)| *w > 0.0);
        Some(Backing { fill, edge })
    }

    /// The color of the line from a repelled label's box to its point: the outline's,
    /// the label's own when a column colors it, or else the default ink that reads on
    /// the panel.
    fn leader_ink(&self, letters: &str, mapped: bool, panel: &str) -> String {
        match self.edge {
            Some((Some(c), _)) => esc(c),
            _ if mapped => letters.to_string(),
            _ => crate::color::better_ink(panel, TEXT_FILL, TEXT_FILL_LIGHT).unwrap_or(TEXT_FILL).to_string(),
        }
    }
}

/// How far a label's box reaches past its letters on each side at font size `fs`,
/// its outline's outer half included: what `repel` keeps apart, a region has to
/// hold and an axis has to leave room for. Zero without a box.
pub(crate) fn label_pad(st: &StyleSpec, fs: f64) -> (f64, f64) {
    Backing::of(st).map_or((0.0, 0.0), |b| {
        let line = b.edge.map_or(0.0, |(_, w)| w / 2.0);
        (fs * BOX_PAD.0 + line, fs * BOX_PAD.1 + line)
    })
}

/// A layer's boxes, as one group beneath its letters' group. **Every box is drawn
/// before any letter**, the halo's rule (`write_halos`): a box written with its own
/// label would cover the letters of the label before it wherever two overlap, and a
/// name would be gone with no message (§12). A box draws solid, so `opacity` fades
/// the letters and not the ground behind them; a fill with an alpha of its own
/// (`"#ffffffb3"`) is how to let the marks beneath show.
pub(crate) fn write_boxes(svg: &mut String, b: &Backing<'_>, clip: Option<&str>, boxes: &[BoxedWord]) {
    if boxes.is_empty() {
        return;
    }
    match clip {
        Some(clip) => writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap(),
        None => writeln!(svg, "  <g>").unwrap(),
    }
    let fill = esc(b.fill);
    for w in boxes {
        let edge = match (b.edge, &w.ink) {
            (Some((c, width)), Some(ink)) =>
                format!(r#" stroke="{}" stroke-width="{width}""#, c.map_or_else(|| ink.clone(), esc)),
            _ => String::new(),
        };
        writeln!(svg, r#"    <path d="{}" fill="{fill}"{edge}/>"#,
            w.word.box_path((w.fs * BOX_PAD.0, w.fs * BOX_PAD.1), w.fs * BOX_ROUND)).unwrap();
    }
    writeln!(svg, "  </g>").unwrap();
}

/// Each label's color: the one the sentence chose, or else the default ink that is
/// easier to read on what is under the label, dark or white (ruled 2026-12-22).
///
/// One dark default was printed on every ground, so a number on a heatmap's darkest
/// cells could not be read. A halo is the ground of its own letters, so with one
/// drawn its color decides. A default ink never overrides a color somebody wrote.
fn default_inks(
    drawn: &str, st: &StyleSpec, ground: &Ground<'_>,
    labels: impl Iterator<Item = (Option<String>, Word)>,
) -> Vec<String> {
    let (chosen, words): (Vec<Option<String>>, Vec<Word>) = labels.unzip();
    if chosen.iter().all(Option::is_some) {
        return chosen.into_iter().flatten().collect();
    }
    let inks = match halo(st, ground.color) {
        Some((_, color)) => {
            let ink = crate::color::better_ink(color, TEXT_FILL, TEXT_FILL_LIGHT).unwrap_or(TEXT_FILL);
            vec![ink; words.len()]
        }
        None => ground::inks(&drawn[ground.from..], &words, TEXT_FILL, TEXT_FILL_LIGHT),
    };
    chosen.into_iter().zip(inks).map(|(c, ink)| c.unwrap_or_else(|| ink.to_string())).collect()
}

/// The halo these settings draw, as its width and its color, or `None` for none.
/// With a box behind the label (`style(background = )`) the same settings draw the
/// box's outline ([`Backing`]), and the letters have no halo.
pub(crate) fn halo<'a>(st: &'a StyleSpec, ground: &'a str) -> Option<(f64, &'a str)> {
    if st.background.is_some() || st.border_color.is_none() && st.border_size.is_none() {
        return None;
    }
    let w = st.border_size.unwrap_or(3.0);
    (w > 0.0).then(|| (w, st.border_color.as_deref().unwrap_or(ground)))
}

/// A label's own `font-size`, when it is drawn at another size than its layer's
/// `fs`: smaller to fit the region it names, or at a mapped `size`. Empty at the
/// layer's size, so a name that fits writes the bytes it always did.
fn size_attr(fs: f64, sc: f64) -> String {
    if (sc - 1.0).abs() > 1e-3 { format!(r#" font-size="{:.1}""#, fs * sc) } else { String::new() }
}

/// A `text` layer's mapped `size` and `opacity`, read row by row: a size as a share
/// of the layer's `fs`, so every rule written in terms of `fs` (the nudge's
/// distance, the halo, the room `repel` keeps, a sector's fit) is read at the
/// label's own size by multiplying, and an opacity as the `fill-opacity` the
/// letters are drawn at. Each channel's fraction comes from the layer's whole,
/// as a point's does, so a label is as large in every panel and moment as its
/// value makes it.
struct Mapped<'a> {
    size: Option<(&'a [f64], crate::scale::ChannelScale)>,
    opacity: Option<(&'a [f64], crate::scale::ChannelScale)>,
    fs: f64,
    set_opacity: f64,
}

impl<'a> Mapped<'a> {
    fn of(layer: &Layer, df: &'a DataFrame, whole: &Whole<'_>, fs: f64, set_opacity: f64) -> Self {
        let read = |c: Channel| layer.encodings.get(&c)
            .and_then(|d| df.measured_col(&d.field))
            .map(|col| (col.as_slice(), whole.channel_scale(layer, &c)));
        Mapped { size: read(Channel::Size), opacity: read(Channel::Opacity), fs, set_opacity }
    }

    /// Row `i`'s size as a share of `fs`: 1 unless `size` is mapped.
    fn share(&self, i: usize) -> f64 {
        match &self.size {
            Some((col, sc)) => text_size_at(sc.fraction(col.get(i).copied().unwrap_or(f64::NAN))) / self.fs,
            None => 1.0,
        }
    }

    /// Row `i`'s opacity: the mapped one, or the layer's set one.
    fn opacity(&self, i: usize) -> f64 {
        match &self.opacity {
            Some((col, sc)) => opacity_at(sc.fraction(col.get(i).copied().unwrap_or(f64::NAN))),
            None => self.set_opacity,
        }
    }
}


/// A partition node's sector in polar: two angles, clockwise from twelve o'clock in
/// radians as [`Polar::angle`] gives them, and two radii in pixels.
struct Wedge {
    t0: f64,
    t1: f64,
    r0: f64,
    r1: f64,
}

impl Wedge {
    /// Is this page point inside the sector?
    fn holds(&self, p: &Polar, x: f64, y: f64) -> bool {
        let (dx, dy) = (x - p.cx, y - p.cy);
        let r = dx.hypot(dy);
        let (r_in, r_out) = (self.r0.min(self.r1), self.r0.max(self.r1));
        if r < r_in - 1e-9 || r > r_out + 1e-9 {
            return false;
        }
        let span = (self.t1 - self.t0).abs();
        if span >= std::f64::consts::TAU - 1e-9 {
            return true;
        }
        let t = dx.atan2(-dy);
        (t - self.t0.min(self.t1)).rem_euclid(std::f64::consts::TAU) <= span + 1e-9
    }
}

/// The turn, in degrees counterclockwise as `style(angle = )` reads, that fits a
/// `w` by `h` name best inside its sector, or `None` to stand upright, with the
/// share of its size that fits that way (1 when the whole name fits).
///
/// Three ways are tried, the three a published sunburst uses: upright, along the
/// radius, and along the arc. Each is scored by the largest share of the name's
/// size that fits, its box's corners and the middles of its sides all inside the
/// sector, the middles because a straight side can dip across the inner arc
/// between two corners that clear it. Upright wins whenever it fits, so a
/// sunburst whose names all fit draws the bytes it drew before; otherwise the way
/// with the larger share wins, the radius on a tie, since a thin sector is long
/// along its radius, and the caller draws the name at that share of its size. A
/// turned name never reads upside down: its turn is kept between a quarter turn
/// either way.
fn fit_turn(p: &Polar, wedge: &Wedge, bx: f64, by: f64, w: f64, h: f64) -> (Option<f64>, f64) {
    let theta = (bx - p.cx).atan2(-(by - p.cy)).to_degrees();
    let readable = |a: f64| {
        let a = a.rem_euclid(180.0);
        if a > 90.0 { a - 180.0 } else { a }
    };
    let fits = |a: f64, s: f64| {
        let (sin, cos) = a.to_radians().sin_cos();
        let (hw, hh) = (w * s / 2.0, h * s / 2.0);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0),
         (0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
            .iter()
            .all(|(ox, oy)| {
                let (x, y) = (ox * hw, oy * hh);
                wedge.holds(p, bx + x * cos + y * sin, by - x * sin + y * cos)
            })
    };
    let share = |a: f64| {
        if fits(a, 1.0) {
            return 1.0;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..20 {
            let mid = (lo + hi) / 2.0;
            if fits(a, mid) { lo = mid } else { hi = mid }
        }
        lo
    };
    let upright = share(0.0);
    if upright >= 1.0 {
        return (None, 1.0);
    }
    let (radial, tangent) = (readable(90.0 - theta), readable(-theta));
    let (along_radius, along_arc) = (share(radial), share(tangent));
    let best = if along_radius >= along_arc { (radial, along_radius) } else { (tangent, along_arc) };
    if best.1 > upright && best.0.abs() > 1e-9 { (Some(best.0), best.1) } else { (None, upright) }
}

/// The width and height on the page of a `w` by `h` label turned by `turn`
/// degrees: the box the turned glyph fills, which is what a fit test and `repel`
/// have to ask about once the word no longer runs across.
fn turned(w: f64, h: f64, turn: Option<f64>) -> (f64, f64) {
    match turn {
        Some(a) => {
            let (s, c) = a.to_radians().sin_cos();
            (w * c.abs() + h * s.abs(), w * s.abs() + h * c.abs())
        }
        None => (w, h),
    }
}

#[cfg(test)]
mod tests {
    use super::label_report;
    use crate::render::number::label_number;

    /// The short form: three significant digits before the axis's letters, the
    /// places `decimals` gives when it is set, and the next unit when rounding
    /// reaches a thousand. Without `short`, `decimals` and the default are as
    /// they were.
    #[test]
    fn a_label_writes_a_large_number_short_when_asked() {
        let short = |v: f64| label_number(v, None, true);
        assert_eq!(short(3_811_953_827.0), "3.81B");
        assert_eq!(short(586_098_529.0), "586M");
        assert_eq!(short(24_549_947.0), "24.5M");
        assert_eq!(short(929_539_692.0), "930M");
        assert_eq!(short(52.0), "52");
        assert_eq!(short(70.72848), "70.7");
        assert_eq!(short(-2_500.0), "-2.5K");
        assert_eq!(short(999_999.0), "1M", "rounding to a thousand takes the next unit");
        assert_eq!(short(1.5e13), "15T");
        assert_eq!(short(0.0), "0");
        assert_eq!(label_number(3_811_953_827.0, Some(1), true), "3.8B");
        assert_eq!(label_number(586_098_529.0, Some(1), true), "586.1M");
        assert_eq!(label_number(3_811_953_827.0, Some(0), true), "4B");
        assert_eq!(label_number(3_811_953_827.0, None, false), "3811953827");
        assert_eq!(label_number(77.0, Some(1), false), "77.0");
        assert_eq!(label_number(-0.04, Some(1), false), "0.0");
        assert_eq!(label_number(f64::NAN, None, true), "");
    }

    /// Every name drawn: nothing to say.
    #[test]
    fn a_packing_with_every_name_drawn_says_nothing() {
        assert_eq!(label_report(5, 5, 0), None);
    }

    /// A share with no region is the one name left out, said in the right number,
    /// and the advice is what gives a share room: a smaller text size cannot.
    #[test]
    fn the_label_report_names_shares_with_no_region() {
        let one = label_report(2, 3, 1).unwrap();
        assert!(one.contains("2 of 3 labels are drawn — one share is too small to have a region at all."),
                "{one}");
        let many = label_report(140, 142, 2).unwrap();
        assert!(many.contains("2 shares are too small to have a region at all."), "{many}");
        for said in [&one, &many] {
            assert!(!said.contains("style(size"), "a smaller name cannot make room: {said}");
            assert!(!said.contains("do not fit"), "a name that does not fit is drawn smaller: {said}");
        }
    }
}
