//! The `bar` mark — a rectangle from the baseline to each value.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, Transform};
use crate::render::palette::{ramp_at, PALETTE_GOG};
use crate::render::encode::{opacity_at, OPACITY_DEFAULT};
use crate::render::pattern::{FillTexture, PatternMap};
use crate::render::nest::Nest;
use crate::render::polar::Polar;
use crate::render::project::Scene;
use crate::render::svg::{unit_norm, SvgRenderer, OVERLAY_FILL, OVERLAY_OUTLINE_W, PANEL_BG};
use crate::render::text::esc;
use crate::render::{Layout, Whole};
use super::{bar_thickness_svg, Dodge};

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: bar
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_bars(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame,
        // Which of `df`'s rows to draw, when a selection draws them in two passes.
        // Everything a bar is measured by (its thickness, its dodge, whether bars
        // overlay) is read from all of `df`, so the two passes agree on how wide a
        // bar is; only the drawing skips the rows the other pass draws.
        keep: Option<&[bool]>,
        whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        cat_x: Option<&[String]>, cat_y: Option<&[String]>,
        horizontal: bool,
        // Where the bars are measured from, in scale units: zero on a linear
        // axis, negative infinity on a log one (clamped to the axis foot).
        ext_base: f64,
        color_map: &HashMap<String, String>,
        // The sequential ramp a numeric `color` reads (ruled 2026-12-03): one color
        // per bar, the way a zone's cell or a point takes one.
        ramp: &[String],
        clip: &str,
        // Polar: when `Some`, the position axis is bent into a circle and every
        // bar becomes an annular sector — a wedge of the rose. Nothing above the
        // final geometry changes, which is the point: the split, the dodge, the
        // stack, the border and the hatch are all the same bar's, whichever space
        // it is drawn in (Law 2).
        polar: Option<&Polar>,
        // The panel's background color: the derived edge that parts touching
        // bars, packed cells and a group-only pile is drawn in it, so the edge
        // reads as a gap in the ink. A background that paints nothing leaves
        // the default panel color, since a gap of nothing cannot be drawn.
        ground: &str,
        // Nest: when `Some`, the panel is packed with regions and every bar becomes
        // one of them — its measure read as an **area** rather than as a length
        // (spec §15). This is the one space that cannot be asked where a coordinate
        // lands, so unlike `polar` it is consulted **once, above the row loop**: the
        // packing is a property of all the rows together, not of any one of them.
        nest: Option<&Nest>,
    ) {
        let panel_bg = if crate::color::paints_nothing(ground) { PANEL_BG } else { ground };
        // Read the two axes by *role* rather than by name. Everything below is
        // written once, in terms of position and extent; only the final mapping
        // back to screen coordinates knows which is x and which is y.
        let (pos_field, ext_field) = if horizontal { (y_field, x_field) } else { (x_field, y_field) };
        let pos_cats = if horizontal { cat_y } else { cat_x };

        let Some(ext_col) = df.float_col(ext_field) else { return };

        // Positions: a numeric column directly, or a string column → category index.
        // Or none at all: a bar whose split *is* its segmentation has one slot and
        // every element stands in it (spec §15). That is the share-of-total column
        // flat, and the pie in polar, and it is the same code either way — only
        // where the slot lands on the page differs.
        let pos_vals = if pos_field.is_empty() {
            std::borrow::Cow::Owned(vec![0.0; ext_col.len()])
        } else {
            let Some(p) = super::positions(df, pos_field, pos_cats) else { return };
            p
        };
        let ext_vals = ext_col;

        let n = pos_vals.len().min(ext_vals.len());
        if n == 0 { return; }

        // A `bar * bin` is a histogram: its bars fill their bins and touch. Any
        // other bar — categorical, or a summary like `count`/`mean` — keeps the
        // gap that reads as "separate categories".
        let is_hist = layer.transforms.iter().any(|t| matches!(t, Transform::Bin));

        // The scale of whichever axis holds the positions, and its pixel length.
        let (pos_scale, pos_px) = if horizontal { (ys, l.h()) } else { (xs, l.w()) };
        // How wide a bar's slot is. In the plane that is a count of pixels; bent
        // into a circle it is a fraction of the *turn*, since there is no fixed
        // pixel width to a wedge. Same slot and the same 80%-of-it / fill-the-bin
        // rule either way — only the unit it is measured in changes, and the
        // dodge offsets below inherit whichever it is.
        let pos_span = (pos_scale.1 - pos_scale.0).abs().max(1e-12);
        // The share of its slot `bar_thickness_svg` gives a bar, which a written
        // `gap` replaces: a histogram's bins touch, a category leaves a fifth.
        let slot_fill = if is_hist { 1.0 } else { 0.80 };
        let bar_thickness = match polar {
            None => bar_thickness_svg(&pos_vals, n, pos_px, pos_scale, is_hist),
            Some(_) => bar_thickness_svg(&pos_vals, n, pos_px, pos_scale, is_hist) * pos_span / pos_px,
        };
        // Dodge sets a color split side by side within each slot (§5): the
        // position center shifts and the bar narrows to `1/G` of the slot.
        let dodge = Dodge::resolve(layer, df, pos_field);
        // Stack piles that split along the *measure* axis instead (§5): each bar's
        // foot is the cumulative height of the groups below it, carried per row in
        // `stack_base` by the transform. Full-width and, like a dodged bar, solid —
        // the pile resolves the overlap, so there is no translucent fill to see through.
        let stacked = layer.transforms.iter().any(|t| matches!(t, Transform::Stack));
        // **A running total from the previous one is a waterfall** (spec §5,
        // 2026-11-06): `cumulative(start_from = "previous")` writes each row's foot,
        // the total before it, where a pile's goes, and the bar stands on it.
        let floating = layer.transforms.contains(&Transform::Cumulative)
            && layer.cumulative.as_ref().is_some_and(|c| c.from_previous());
        let base_col = if stacked || floating { df.float_col(crate::transform::STACK_BASE) } else { None };
        // **Inside a pile, every segment that holds a value is drawn** (ruled
        // 2026-10-13). A bar standing alone under half a pixel is skipped,
        // which leaves only empty space where nothing legible would be. In a pile
        // the segments above keep their places, so a skipped one left a gap in the
        // column that read as a boundary the data does not have: `gm_eras`
        // population piled by country showed white lines where the small countries
        // sit. Drawn at its true length, never raised to a floor, which would grow
        // the pile past its total and move the axis. A zero is still skipped, since
        // it leaves no gap.
        let too_short = |len: f64, least: f64| if stacked || floating { !(len > 0.0) } else { len < least };
        let color_labels = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));
        let color_vals = layer.encodings.get(&Channel::Color).and_then(|c| df.measured_col(&c.field));
        let color_scale = whole.channel_scale(layer, &Channel::Color);
        let stops: Vec<&str> = ramp.iter().map(String::as_str).collect();
        let opacity_vals = layer.encodings.get(&Channel::Opacity).and_then(|c| df.measured_col(&c.field));
        let op_scale = whole.channel_scale(layer, &Channel::Opacity);

        let st = &layer.style;
        let default_color = super::set_color(layer).unwrap_or_else(|| PALETTE_GOG[0].to_string());
        // `pattern` on a fill is a hatch texture (spec §4/§5), two ways: the
        // `style(pattern = )` *setting* fixes one for the layer, the `pattern(col)`
        // *channel* maps one per category. `solid`/unset is the identity, so an
        // ordinary bar is byte-for-byte unchanged. The legality check refuses map
        // and set together, so at most one is present per bar.
        let mut tex = FillTexture::new();
        let pattern_map = PatternMap::resolve(layer, df, whole);

        // Bars *overlay* when two of them share a position. Every bar of a
        // color-split histogram does, because the groups bin on shared edges: it
        // is three histograms drawn in place, one per species. Drawn opaque, the
        // last species would bury the rest; so an overlaid bar gets a translucent
        // fill and a solid outline in its own hue — the "step" silhouette that
        // stays legible where the fills pile up. A plain histogram's bars only
        // *touch* (distinct centers, no repeat), so it keeps its panel-color
        // hairline, and a bar colored by its own position (one bar per slot)
        // never triggers this and draws solid as before.
        // A dodge or a stack separates the groups — side by side, or piled up — so
        // the bar draws solid; only a true overlay (same position, neither offset)
        // needs the translucent fill. A stack shares the position axis exactly (that
        // is what it piles), so without this guard it would read as an overlay.
        // A packing separates the groups for the third time, and more completely
        // than either: a dodge and a stack move bars that would collide, and a
        // packing makes the collision impossible by giving each its own region. So
        // it joins the same guard — without it, a treemap with no domain axis would
        // read as one overlay (every row at slot 0) and paint every cell see-through.
        // The parts of a pile that only `group` splits: one fill for all of them.
        let parts_alike = stacked && layer.encodings.contains_key(&Channel::Group)
            && color_labels.is_none() && pattern_map.is_none();
        let overlaid = dodge.is_none() && !stacked && nest.is_none() && color_labels.is_some() && {
            let p = &pos_vals[..n];
            (1..n).any(|i| p[..i].iter().any(|&q| (q - p[i]).abs() < 1e-9))
        };

        // A set opacity answers the see-through question itself; otherwise an
        // overlaid fill is faint by default and a solid bar keeps its usual weight.
        let default_opacity = st.opacity.unwrap_or(if overlaid { OVERLAY_FILL } else { OPACITY_DEFAULT });

        // `style(border_color =, border_size =)` — the bar's outline, a setting
        // (spec §5). Either alone works; a set border draws solid and overrides
        // whichever of color/width was given, the derived edge below filling the
        // rest. Computed once here — it is the same for every bar in the layer.
        let border_edge = st.border_color.as_deref().map(esc);
        let has_border = border_edge.is_some() || st.border_size.is_some();

        // **The packing, resolved once for the whole layer** — and resolved by the
        // space rather than here, because `text` draws the same regions and the two
        // marks must not be able to disagree about where one is (`Nest::regions`).
        //
        // The measure is read raw rather than through `map_y`, because a position
        // is what this space does not have. That is also why `check_nest` refuses a
        // log scale on it: a scale that changes what a value means without changing
        // its share of the total would be accepted and then do nothing here.
        let cells = nest.map(|nst| nst.regions(&pos_vals[..n], &ext_vals[..n]));

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
        // Each bar drawn on the plane, for `write_row_places` below.
        let mut drawn: Vec<(usize, (f64, f64), Option<[f64; 4]>)> = Vec::new();
        let gone = super::left_out(df);
        for i in 0..n {
            if keep.is_some_and(|k| !k.get(i).copied().unwrap_or(false)) || gone(i) {
                continue;
            }
            let ramped: String;
            let color: &str = if let Some(labels) = color_labels {
                let lbl = labels.get(i).map(String::as_str).unwrap_or("");
                color_map.get(lbl).map(String::as_str).unwrap_or(&default_color)
            } else if let Some(vals) = color_vals {
                ramped = ramp_at(&stops, color_scale.fraction(vals.get(i).copied().unwrap_or(f64::NAN)));
                &ramped
            } else {
                &default_color
            };

            let o = match opacity_vals {
                Some(col) => opacity_at(op_scale.fraction(col.get(i).copied().unwrap_or(f64::NAN))),
                None => default_opacity,
            };

            // A bar runs from the zero baseline to its value, in whichever
            // direction the value sits. `lo`/`hi` are already in screen pixels,
            // so a negative bar needs no special case.
            // Dodge shifts the position center and narrows the bar; un-dodged, the
            // offset is 0 and the thickness is the full slot.
            let d_off = dodge.as_ref().map_or(0.0, |d| d.offset_at(i, bar_thickness));
            // **The air beside a bar is a share of its own place** (`style(gap = )`,
            // ruled 2026-10-09): its slot when it stands alone, its tile of the group
            // when dodged. Unset, the share is the one the slot already leaves, a
            // fifth beside a category and none beside a bin, at both levels: until
            // 2026-10-09 a dodged bar filled its whole tile, so one color's bars
            // merged into one stepped block per category.
            let default_gap = 1.0 - slot_fill;
            let d_thick = match &dodge {
                Some(d) => bar_thickness * d.width_frac()
                    * (1.0 - layer.style.gap.unwrap_or(default_gap)),
                None => match layer.style.gap {
                    Some(g) => bar_thickness / slot_fill * (1.0 - g),
                    None => bar_thickness,
                },
            };
            // Un-stacked, every bar is measured from the shared baseline; stacked,
            // from its own foot — the cumulative height of the groups beneath it.
            let row_base = base_col.and_then(|b| b.get(i).copied()).unwrap_or(ext_base);

            // The bar as four numbers on its two axes: the edges of the slot it
            // stands in, and the two ends of what it measures. Both spaces read
            // the same four; only the shape they are turned into differs — a
            // rectangle in the plane, a wedge of the ring in polar. The offsets
            // are pixels on the flat path and scale units on the polar one (see
            // `bar_thickness` above), so each branch does its own arithmetic.
            // The packed reading comes first because it is the one that does not
            // consult the two axes at all: the cell was decided above, from every
            // row at once, and there is no slot edge or measured end left to turn
            // into anything.
            if let Some((cells, _)) = &cells {
                let c = cells[i];
                // Nothing legible: a region under half a pixel on either side. The
                // same threshold the other two branches use, and the same reason —
                // a share this small has no drawable region, and drawing it would
                // put a hairline border where there is nothing to border.
                if c.w < 0.5 || c.h < 0.5 { continue; }
                let geom = format!(
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}""#,
                    c.x, c.y, c.w, c.h);
                // A packed region's edge is not decoration: adjacent cells are the
                // reader's only cue for where one share ends and the next begins, so
                // the derived edge is the panel color, as a touching histogram
                // bar's is, for exactly the same reason. `style(border_color =,
                // border_size = )` overrides it like anywhere else (Law 2).
                let (edge, edge_w) = if has_border {
                    (border_edge.as_deref().unwrap_or(panel_bg), st.border_size.unwrap_or(1.0))
                } else {
                    (panel_bg, 1.0)
                };
                let stroke_attrs = if edge_w > 0.0 {
                    format!(r#" stroke="{edge}" stroke-width="{edge_w}" stroke-opacity="1""#)
                } else {
                    r#" stroke="none""#.to_string()
                };
                let texture = pattern_map.as_ref().map(|pm| pm.fill_texture(pm.cat_at(i))).or(st.pattern.as_deref());
                let fill = tex.fill(svg, texture, color);
                writeln!(svg,
                    r#"    {geom} fill="{fill}" fill-opacity="{o:.3}"{stroke_attrs}/>"#
                ).unwrap();
                continue;
            }

            let geom = match polar {
                Some(p) => {
                    let (ext_scale, pos_ax_scale) = if horizontal { (xs, ys) } else { (ys, xs) };
                    let e0 = unit_norm(crate::render::clamp_in(row_base, ext_scale), ext_scale);
                    let e1 = unit_norm(ext_vals[i], ext_scale);
                    if !e0.is_finite() || !e1.is_finite() { continue; }
                    let d = if p.measure_on_angle {
                        // The pie: the measure runs *round* the circle and the
                        // radius is the constant that sets the pie's size
                        // (Wilkinson's `polar.theta`). Stacked, each slice runs
                        // from the cumulative total below it to its own top, so
                        // the slices lay end to end and the last one closes the
                        // circle — the whole turn is the total, which is why a pie
                        // reads as shares without being told to.
                        if too_short((e1 - e0).abs() * p.r_max, 0.25) { continue; }
                        p.sector(e0, e1, 0.0, 1.0)
                    } else {
                        let s0 = unit_norm(pos_vals[i] + d_off - d_thick / 2.0, pos_ax_scale);
                        let s1 = unit_norm(pos_vals[i] + d_off + d_thick / 2.0, pos_ax_scale);
                        if !s0.is_finite() || !s1.is_finite() { continue; }
                        // Nothing to show: a wedge whose measured end is under half
                        // a pixel from where it started, unless it is one of a pile's
                        // (`too_short`). The radius is what that length is in pixels,
                        // whichever axis the measure sits on.
                        if too_short((e1 - e0).abs() * p.r_max, 0.5) { continue; }
                        // A horizontal bar measures along the angle and stands on
                        // the radius; an upright one the other way about — the same
                        // swap the flat branch makes, one space further out.
                        if horizontal { p.sector(e0, e1, s0, s1) } else { p.sector(s0, s1, e0, e1) }
                    };
                    format!(r#"<path d="{d}""#)
                }
                None => {
                    // **A bar is at least one pixel thick** (2026-10-13, found walking
                    // the grids). Its thickness is the closest gap between two
                    // positions, so on an uneven number axis one near pair thins every
                    // bar: `bar + x(gdp) + y(life)` drew 142 bars 0.00 px wide, a plot
                    // with nothing in it and nothing said. At a pixel each is a needle
                    // standing at its own value.
                    let t = d_thick.max(1.0);
                    let (rect_x, rect_y, w, h) = if horizontal {
                        let base = l.map_x(crate::render::clamp_in(row_base, xs), xs.0, xs.1);
                        let tip  = l.map_x(ext_vals[i], xs.0, xs.1);
                        let cy   = l.map_y(pos_vals[i], ys.0, ys.1) + d_off;
                        (base.min(tip), cy - t / 2.0, (tip - base).abs(), t)
                    } else {
                        let base = l.map_y(crate::render::clamp_in(row_base, ys), ys.0, ys.1);
                        let tip  = l.map_y(ext_vals[i], ys.0, ys.1);
                        let cx   = l.map_x(pos_vals[i], xs.0, xs.1) + d_off;
                        (cx - t / 2.0, base.min(tip), t, (base - tip).abs())
                    };
                    // A bar whose value a log scale cannot place has no height to draw.
                    if ![rect_x, rect_y, w, h].iter().all(|v| v.is_finite()) { continue; }
                    if too_short(if horizontal { w } else { h }, 0.5) { continue; }
                    // A dodged or stacked bar's place, for the page: the middle of
                    // its end away from the foot, as an unmoved bar's is, and the
                    // rectangle a pointer anywhere on the bar finds it by.
                    if self.places.borrow().is_some() {
                        let tip = if horizontal {
                            (l.map_x(ext_vals[i], xs.0, xs.1), rect_y + h / 2.0)
                        } else {
                            (rect_x + w / 2.0, l.map_y(ext_vals[i], ys.0, ys.1))
                        };
                        drawn.push((i, tip, Some([rect_x, rect_y, w, h])));
                    }
                    format!(r#"<rect x="{rect_x:.2}" y="{rect_y:.2}" width="{w:.2}" height="{h:.2}""#)
                }
            };

            // The engine's derived edge for this bar kind: an overlaid bar is
            // outlined in its own color so the series stays readable through the
            // stack; a touching histogram bar needs a hairline in the panel color
            // to part it from its neighbor; a categorical bar, sitting in its own
            // gap, keeps a faint self-colored edge.
            //
            // **A pile split by `group` alone takes the histogram's hairline**
            // (2026-10-09). Its parts touch and share one fill, so the faint
            // self-colored edge left them unreadable: `bar * count * stack +
            // group(era)` drew one solid bar per slot, a split nobody could see.
            let (derived_edge, derived_w, derived_o) = if overlaid {
                (color, OVERLAY_OUTLINE_W, 1.0)
            } else if is_hist || parts_alike {
                (panel_bg, 1.0, 1.0)
            } else {
                (color, 0.5, 0.5)
            };
            // A set border overrides color and/or width and draws solid; the
            // derived edge fills whichever half the caller left unset.
            let (edge, edge_w, edge_o) = if has_border {
                (border_edge.as_deref().unwrap_or(derived_edge), st.border_size.unwrap_or(derived_w), 1.0)
            } else {
                (derived_edge, derived_w, derived_o)
            };
            // `border_size = 0` means no outline — the fills overlap with nothing
            // drawn between them. Draw no stroke rather than a zero-width one.
            let stroke_attrs = if edge_w > 0.0 {
                format!(r#" stroke="{edge}" stroke-width="{edge_w}" stroke-opacity="{edge_o}""#)
            } else {
                r#" stroke="none""#.to_string()
            };
            // A textured bar swaps its solid fill for a hatch tile in the same
            // color (emitted once per hue into `svg` just before this rect); a
            // solid bar gets its color back unchanged. The channel picks the
            // texture by this row's category; else the setting's fixed one.
            let texture = pattern_map.as_ref().map(|pm| pm.fill_texture(pm.cat_at(i))).or(st.pattern.as_deref());
            let fill = tex.fill(svg, texture, color);
            writeln!(svg,
                r#"    {geom} fill="{fill}" fill-opacity="{o:.3}"{stroke_attrs}/>"#
            ).unwrap();
        }

        // **The outer partition, traced last so it reads as the coarser split.**
        // A two-level packing draws every cell the same weight, and a reader with
        // no axis and no strip has nothing to tell a group boundary from a member
        // boundary — so the outer regions get the same edge three times as wide,
        // which is the gutter a treemap is normally read by.
        //
        // The domain axis in this space **splits without encoding**, exactly as the
        // `group` channel does (spec §5), and that is why this is a heavier line and
        // not a label: `group` earns no guide either. A `text` layer names the
        // *cells* it has rows for, so naming these outer regions in place means
        // giving `text` a table with one row per group — the second-table route, and
        // `facet`'s strips are the other. Drawn only when there is more than one
        // region, so a one-level treemap is byte-identical to before this existed.
        if let Some((_, regions)) = &cells {
            if regions.len() > 1 {
                let (edge, w) = if has_border {
                    (border_edge.as_deref().unwrap_or(panel_bg), st.border_size.unwrap_or(1.0) * 3.0)
                } else {
                    (panel_bg, 3.0)
                };
                if w > 0.0 {
                    for r in regions.iter().filter(|r| r.w >= 0.5 && r.h >= 0.5) {
                        writeln!(svg,
                            r#"    <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="none" stroke="{edge}" stroke-width="{w}"/>"#,
                            r.x, r.y, r.w, r.h).unwrap();
                    }
                }
            }
        }
        writeln!(svg, "  </g>").unwrap();
        self.write_row_places(svg, l, df, drawn);
    }

    // -----------------------------------------------------------------------
    // Mark: bar, in `space` — the 3-D histogram
    // -----------------------------------------------------------------------

    /// A column standing on the floor of the cube: the same bar, with a *footprint*
    /// where the flat one has a slot width (spec §5/§15).
    ///
    /// **The four numbers became six, and nothing else changed.** The flat writer
    /// above reads a bar as the edges of the slot it stands in plus the two ends of
    /// what it measures, and turns those into a rectangle or a wedge. In the cube it
    /// is two pairs of footprint edges plus the same two ends, turned into a box —
    /// the third reading of one description, which is why this is a second geometry
    /// rather than a second mark.
    ///
    /// **Where the footprint comes from is `zone`'s question, answered `zone`'s way.**
    /// A 3-D bar's floor is a cell, so it inherits the extent descriptions §5 already
    /// names: `bin` **cuts** the edges and publishes them, a **categorical** axis
    /// bounds its own slot and publishes nothing (`build_axis` put category *k* at *k*
    /// over `-0.5 ..= n-0.5`). Read one axis at a time, so a mixed floor — cut on one,
    /// slotted on the other — falls out with no branch of its own, exactly as it did
    /// for the mixed mesh.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_bars_3d(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame,
        xs: (f64, f64), ys: (f64, f64), zs: (f64, f64),
        x_field: &str, y_field: &str, z_field: &str,
        cat_x: Option<&[String]>, cat_y: Option<&[String]>,
        color_map: &HashMap<String, String>,
        // A numeric `color` gives each column one color from the ramp (ruled
        // 2026-12-03), which the faces then shade as they shade a palette color.
        whole: &Whole<'_>,
        ramp: &[String],
        clip: &str,
        scene: &Scene,
        z_base: f64,
    ) {
        let Some(z_col) = df.float_col(z_field) else { return };

        // Each axis's two edges, in data units. A cut mesh published them; a
        // category owns `[k-½, k+½]` and the scale already holds it. Asked per axis
        // rather than per layer — the sentence the mixed mesh turned into a rule.
        //
        // **A cut axis touches and a slotted one leaves air**, which is the flat rule
        // read one dimension up rather than a new one. `bar_thickness_svg` fills a
        // whole bin (a histogram's bins are adjacent intervals — Wilkinson: "there
        // cannot be gaps between bars") and four fifths of a category's slot, where
        // the empty fifth is what *says* the categories are separate rather than a
        // divided continuum. A `zone` takes the whole slot in either case because its
        // extent is constitutive — the region a category owns — and a bar's is not:
        // it merely stands there. Per axis, so a mixed floor is contiguous along the
        // cut and gapped along the slots, which is what each axis separately means.
        // The footprint is `cell_edges`, shared with the other two slot marks so one
        // floor cannot be computed three ways (see `marks::cell_edges`).
        // A written `gap` replaces both shares, the slot's and the cell's, as it
        // does flat: the same air beside a column whichever way its floor was made.
        let slot_fill = layer.style.gap.map_or(0.80, |g| 1.0 - g);
        let cut_fill = layer.style.gap.map_or(1.0, |g| 1.0 - g);
        let edges = (
            super::cell_edges(df, (crate::transform::CELL_START, crate::transform::CELL_END),
                x_field, cat_x, slot_fill, cut_fill),
            super::cell_edges(df, (crate::transform::CELL_LOWER, crate::transform::CELL_UPPER),
                y_field, cat_y, slot_fill, cut_fill),
        );
        // **A floor axis that owns no cell stands a spike** (ruled 2026-12-12): a
        // number or a date nothing cut is a point, so the bar there is a line at its
        // place, the globe's spike in the cube. A width would have to come from the
        // gaps between unrelated rows, which is why it is not a thin column.
        let (Some((mut x0s, mut x1s)), Some((mut y0s, mut y1s))) = edges else {
            self.write_spikes_3d(svg, layer, df, whole, xs, ys, zs, x_field, y_field, z_field,
                cat_x, cat_y, color_map, ramp, clip, scene, z_base);
            return;
        };
        super::dodge_floor(layer, df, x_field, y_field, (&mut x0s, &mut x1s), (&mut y0s, &mut y1s));

        let n = z_col.len().min(x0s.len()).min(y0s.len());
        if n == 0 { return; }

        let color_labels = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));
        let color_vals = layer.encodings.get(&Channel::Color).and_then(|c| df.measured_col(&c.field));
        let color_scale = whole.channel_scale(layer, &Channel::Color);
        let stops: Vec<&str> = ramp.iter().map(String::as_str).collect();
        let st = &layer.style;
        let default_color = super::set_color(layer).unwrap_or_else(|| PALETTE_GOG[0].to_string());
        let o = st.opacity.unwrap_or(1.0);

        // The floor the columns stand on, in scale units: zero, or on a log `z`
        // the bottom of the axis, where `NEG_INFINITY` clamps.
        let base = unit_norm(crate::render::clamp_in(z_base, zs), zs);
        // **A piled bar stands on the group below it** (2026-11-29): `stack_cells`
        // wrote each piece's foot, and its top is the measure column, as flat.
        let feet = layer.transforms.contains(&Transform::Stack)
            .then(|| df.float_col(crate::transform::STACK_BASE)).flatten();
        let foot = |i: usize| match feet {
            Some(f) => unit_norm(crate::render::clamp_in(f[i], zs), zs),
            None => base,
        };

        // Far foot first — `floor_order`, shared with the other two slot marks for
        // the reason the footprint is (see `marks::floor_order`). The pieces of one
        // pile share a footprint, so they tie there, and the tie is settled by how
        // high each piece sits: from above, the lower piece first, so the one
        // standing on it covers its top; from below, the other way.
        let mut order = super::floor_order(n, &x0s, &x1s, &y0s, &y1s, xs, ys, base, scene);
        if feet.is_some() {
            let depth = |i: usize| {
                let (cx, cy) = ((x0s[i] + x1s[i]) / 2.0, (y0s[i] + y1s[i]) / 2.0);
                let (lo, hi) = (foot(i), unit_norm(z_col[i], zs));
                (scene.to_screen(unit_norm(cx, xs), unit_norm(cy, ys), base).depth,
                 scene.to_screen(unit_norm(cx, xs), unit_norm(cy, ys), (lo + hi) / 2.0).depth)
            };
            order.sort_by(|&a, &b| {
                let ((fa, ha), (fb, hb)) = (depth(a), depth(b));
                fb.partial_cmp(&fa).unwrap_or(std::cmp::Ordering::Equal)
                    .then(hb.partial_cmp(&ha).unwrap_or(std::cmp::Ordering::Equal))
            });
        }

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
        let gone = super::left_out(df);
        for i in order {
            if gone(i) { continue }
            let ramped: String;
            let color: &str = match (color_labels, color_vals) {
                (Some(labels), _) => {
                    let lbl = labels.get(i).map(String::as_str).unwrap_or("");
                    color_map.get(lbl).map(String::as_str).unwrap_or(&default_color)
                }
                (None, Some(vals)) => {
                    ramped = ramp_at(&stops, color_scale.fraction(vals.get(i).copied().unwrap_or(f64::NAN)));
                    &ramped
                }
                (None, None) => &default_color,
            };
            let top = unit_norm(z_col[i], zs);
            let (nx0, nx1) = (unit_norm(x0s[i], xs), unit_norm(x1s[i], xs));
            let (ny0, ny1) = (unit_norm(y0s[i], ys), unit_norm(y1s[i], ys));
            // The column itself is `write_solid`, shared with `box`'s body: the two
            // are the same shape and differ only in where their two ends come from —
            // a baseline and a value here, two quartiles there.
            super::write_solid(svg, scene, (nx0, nx1), (ny0, ny1), (foot(i), top), color, o, &layer.style);
        }
        writeln!(svg, "  </g>").unwrap();
    }

    /// A `bar` in the cube on a floor axis that owns no cell: a **spike**, a line
    /// standing at the row's place from the base to its value (ruled 2026-12-12).
    ///
    /// The globe's spike read in the cube: a number on the floor is a point, as a
    /// longitude and a latitude are, so the bar has a place and no footprint. A
    /// category on the other axis puts it at its slot's center. Width and opacity
    /// are the stroke's (`StrokeRows`), so `size` and `opacity` set or map them
    /// row by row, as on every mark drawn one stroke per row; the color is the
    /// column's, as for a solid bar. Painted far foot first, the cube's rule.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_spikes_3d(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        xs: (f64, f64), ys: (f64, f64), zs: (f64, f64),
        x_field: &str, y_field: &str, z_field: &str,
        cat_x: Option<&[String]>, cat_y: Option<&[String]>,
        color_map: &HashMap<String, String>,
        ramp: &[String],
        clip: &str,
        scene: &Scene,
        z_base: f64,
    ) {
        let (Some(z_col), Some(mut px), Some(mut py)) = (
            df.float_col(z_field),
            super::floor_places(df, x_field, cat_x),
            super::floor_places(df, y_field, cat_y),
        ) else { return };
        // **A dodged spike stands at its strip's center** (ruled 2026-12-12): the axis
        // `along` names owns cells (`legality::check_along`), so its slot is divided as
        // a solid's is, and the spike, having no width, stands in the middle of its part.
        if let Some(along) = layer.dodge.as_ref().and_then(|d| d.along.as_deref()) {
            let (field, cats, cut, places) = match along {
                "y" => (y_field, cat_y, (crate::transform::CELL_LOWER, crate::transform::CELL_UPPER), &mut py),
                _ => (x_field, cat_x, (crate::transform::CELL_START, crate::transform::CELL_END), &mut px),
            };
            if let Some((mut lo, mut hi)) = super::cell_edges(df, cut, field, cats, 0.80, 1.0) {
                let mut none = (Vec::new(), Vec::new());
                if along == "y" {
                    super::dodge_floor(layer, df, x_field, y_field, (&mut none.0, &mut none.1), (&mut lo, &mut hi));
                } else {
                    super::dodge_floor(layer, df, x_field, y_field, (&mut lo, &mut hi), (&mut none.0, &mut none.1));
                }
                for (i, p) in places.iter_mut().enumerate() {
                    if let (Some(a), Some(b)) = (lo.get(i), hi.get(i)) { *p = (a + b) / 2.0; }
                }
            }
        }
        let n = z_col.len().min(px.len()).min(py.len());
        if n == 0 { return; }
        let base = unit_norm(crate::render::clamp_in(z_base, zs), zs);
        let each = super::StrokeRows::resolve(layer, df, whole, SPIKE_WIDTH, SPIKE_OPACITY);
        let paint = SpikeColor::resolve(layer, df, whole, color_map, ramp);
        let order = super::floor_order(n, &px, &px, &py, &py, xs, ys, base, scene);

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
        let gone = super::left_out(df);
        for i in order {
            let (nx, ny, top) = (unit_norm(px[i], xs), unit_norm(py[i], ys), unit_norm(z_col[i], zs));
            if gone(i) || ![nx, ny, top].iter().all(|v| v.is_finite()) { continue; }
            let a = scene.to_screen(nx, ny, base);
            let b = scene.to_screen(nx, ny, top);
            writeln!(svg,
                r##"    <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="{}" stroke-opacity="{:.3}" stroke-linecap="round"/>"##,
                a.x, a.y, b.x, b.y, paint.at(i), each.width(i), each.opacity(i)
            ).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();
    }

    /// A `bar` on the globe: a **spike** standing at its place, measuring from
    /// the surface out along the radius — the one direction the sphere has
    /// that its flattening does not, and the cube's own `z` reading
    /// transplanted. `z` names the measure; the baseline is the surface, so a
    /// spike's length is its value against the fitted top, and a value below
    /// the surface is not drawn (the caller counts and says so). The sphere
    /// itself is the clip: a spike just behind the horizon still peeks over
    /// the limb when it is tall enough (`Globe::spike`), which is what keeps
    /// the rim honest at a turned view. Painted far to near by the base —
    /// spikes sort by their footprint, the cube's rule.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_bars_globe(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        x_field: &str, y_field: &str, z_field: &str, zs: (f64, f64),
        color_map: &HashMap<String, String>,
        ramp: &[String],
        clip: &str,
        globe: &crate::render::globe::Globe,
    ) {
        let (Some(lons), Some(lats), Some(vals)) = (
            df.float_col(x_field),
            df.float_col(y_field),
            df.float_col(z_field),
        ) else {
            return;
        };
        let n = lons.len().min(lats.len()).min(vals.len());
        // The fitted top of the measure; the baseline is the surface, so the
        // fraction is the value against the top rather than against the range's
        // own floor — a spike twice another's value is twice as long.
        let top = zs.1.max(zs.0);
        if !(top > 0.0) {
            return;
        }

        // A spike's width and opacity are a stroke's, set or mapped row by row, and
        // shared with the cube's spike (ruled 2026-12-12).
        let each = super::StrokeRows::resolve(layer, df, whole, SPIKE_WIDTH, SPIKE_OPACITY);
        let paint = SpikeColor::resolve(layer, df, whole, color_map, ramp);

        // Every visible spike, far foot first.
        let mut pieces: Vec<(f64, usize, (f64, f64), (f64, f64))> = Vec::new();
        let gone = super::left_out(df);
        for i in 0..n {
            let v = vals[i];
            if gone(i) || !(lons[i].is_finite() && lats[i].is_finite() && v.is_finite()) || v < 0.0 {
                continue;
            }
            let h = crate::render::globe::SPIKE_MAX * (v / top).min(1.0);
            if let Some((from, tip, depth)) = globe.spike(lons[i], lats[i], h) {
                pieces.push((depth, i, from, tip));
            }
        }
        pieces.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
        for (_, i, from, tip) in pieces {
            writeln!(svg,
                r##"    <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="{}" stroke-opacity="{:.3}" stroke-linecap="round"/>"##,
                from.0, from.1, tip.0, tip.1, paint.at(i), each.width(i), each.opacity(i)
            ).unwrap();
        }
        writeln!(svg, "  </g>").unwrap();
    }
}

/// A spike's width and opacity when nothing sets or maps them, on the globe and in
/// the cube alike: a line wide enough to read against a turned sphere.
const SPIKE_WIDTH: f64 = 2.5;
const SPIKE_OPACITY: f64 = 0.9;

/// The color of each spike: the category's, the ramp's for a number, the set color,
/// or the first of the palette. One reading for the globe's spike and the cube's.
struct SpikeColor<'a> {
    labels: Option<&'a [String]>,
    values: Option<&'a [f64]>,
    scale: crate::scale::ChannelScale,
    stops: Vec<&'a str>,
    set: Option<String>,
    color_map: &'a HashMap<String, String>,
}

impl<'a> SpikeColor<'a> {
    fn resolve(
        layer: &Layer, df: &'a DataFrame, whole: &Whole<'_>,
        color_map: &'a HashMap<String, String>, ramp: &'a [String],
    ) -> Self {
        let on = layer.encodings.get(&Channel::Color);
        SpikeColor {
            labels: on.and_then(|c| df.str_col(&c.field)).map(Vec::as_slice),
            values: on.and_then(|c| df.measured_col(&c.field)).map(Vec::as_slice),
            scale: whole.channel_scale(layer, &Channel::Color),
            stops: ramp.iter().map(String::as_str).collect(),
            set: super::set_color(layer),
            color_map,
        }
    }

    fn at(&self, i: usize) -> String {
        if let Some(labels) = self.labels {
            let lbl = labels.get(i).map(String::as_str).unwrap_or("");
            return self.color_map.get(lbl).cloned().unwrap_or_else(|| PALETTE_GOG[0].to_string());
        }
        if let Some(vals) = self.values {
            return ramp_at(&self.stops, self.scale.fraction(vals.get(i).copied().unwrap_or(f64::NAN)));
        }
        self.set.clone().unwrap_or_else(|| PALETTE_GOG[0].to_string())
    }
}
