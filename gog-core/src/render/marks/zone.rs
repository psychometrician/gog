//! The `zone` mark — a filled rectangle in data space, the highlighted area.
//!
//! `rule`'s sibling one dimension up, and the file reads like it: a rule takes
//! one position and spans the axis it does not name, and a zone takes a *pair*
//! and spans the axis it is not given a pair for. Both ask the panel for what the
//! data did not say, which is the one thing `ribbon * bounds` cannot do — a
//! ribbon is bounded by its data, so it stops at the numbers given.
//!
//! **One row is one rectangle.** No pair-rows, no grouping pass: a zone's four
//! sides are four columns on a single row, so the whole mark is a loop over rows
//! emitting a `<rect>` — or, in polar, the annular sector a rectangle bends into.
//! That is why `rule`'s payoff carries over — one table of recessions draws every
//! band at once.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer};
use crate::render::palette::{ramp_at, LAND, NEUTRAL, PALETTE_GOG};
use crate::render::pattern::{FillTexture, PatternMap};
use crate::scale;
use crate::render::polar::Polar;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::{Layout, Whole};

/// A zone is background: it is drawn under the data, so it defaults translucent
/// rather than making the caller remember to say so. Matched to the overlaid-fill
/// convention the split bar and ribbon already use.
const ZONE_OPACITY: f64 = 0.20;

use super::border_edge;

/// How opaque each band of a category is when a category splits a density's
/// bands (ruled 2026-12-11): light enough that two categories' bands show through
/// each other, and that six stacked bands reach about nine tenths at the peak.
const SPLIT_BAND_OPACITY: f64 = 0.3;

impl SvgRenderer {
    // -----------------------------------------------------------------------
    // Mark: zone
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_zone(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        // The plot's own position columns. A *bounded* zone never reads them — its
        // sides are its own four columns — but a **level set** publishes its boundary
        // as vertices, and vertices ride the position columns like any other mark's.
        x_field: &str, y_field: &str,
        cat_x: Option<&[String]>,
        cat_y: Option<&[String]>,
        // Which axes are calendars, `(x, y)`: a date gives a zone a slot where no
        // axis holds a category (`legality::zone_axes_orient`).
        time: (bool, bool),
        color_map: &HashMap<String, String>,
        // The sequential stops a numeric `color` reads. A zone is the one fill
        // with enough area to decode a continuous scale from — which is exactly
        // what a heatmap does with it.
        ramp: &[String],
        clip: &str,
        // Polar: a rectangle bent is an **annular sector**, two arcs joined by two
        // radii, which `Polar::sector` has drawn since `bar` became a rose. A zone
        // that spans an axis then reaches the whole turn, and a sector spanning the
        // whole turn is an annulus — handled where the arc is written, because an
        // `A` across a full turn has coincident ends and draws nothing.
        polar: Option<&Polar>,
        // Globe: a boundary rides to `write_zone_regions` and the cells a cut makes
        // to `write_zone_bands`, each ring clipped at the limb there (ruled
        // 2026-12-05). `bounds` is refused on the globe, as on a map.
        globe: Option<&crate::render::globe::Globe>,
        // The cube, for a zone on its floor (`zone * floor`, ruled 2026-12-10), the
        // only way a zone enters one: every corner and vertex is projected at the
        // bottom face. The caller clips the layer to the floor's outline, so the
        // geometry here is the flat one, bent onto the floor.
        scene: Option<&crate::render::project::Scene>,
    ) {
        // **Two questions, not one** — the distinction the tile plot forced, and the
        // one this file used to conflate under a single `binned` flag.
        //
        // *Was my measurement made for me?* `bin`, `density`, `count` and
        // `proportion` all invent their own measure, which on this mark goes to
        // `color`. Asked below, where the fill is chosen, by `cell_measure`.
        //
        // *Were my sides cut for me?* Only `bin` and `density` cut them — they hand
        // over an extent description in synthesized columns (four edges, or a center
        // and a half-extent, or a ring's vertices). A **tally** cuts nothing: its
        // cells are the categories, and a category's extent is its slot, which the
        // *axis* holds and no column carries. That is this flag, and every use of it
        // below is a place that used to be wrong about the tally.
        //
        // Both asked of `transform`/`legality` rather than of `Bin` by name, for the
        // reason the refusal lists are generated — a hand-written list beside a
        // generated one always loses, and this one already lost once when `zone`
        // learned to `bin`.
        // `Flat` is this mark's answer in every space, not a stand-in for one we
        // could not reach: a zone measures by color wherever it stands, so it cuts
        // both positions whatever the coordinate. (It still refuses the cube; since
        // 2026-07-26 it draws in polar, where the answer is the same one again.)
        // `publishes_cells` rather than `reads_a_field`, since 2026-07-27: a
        // **partition** publishes the same four edges without cutting a plane, so
        // the narrower predicate answered `false` and this mark went looking for
        // `bounds` columns that were never named. Nothing else here changed — the
        // sides arrive as `cell_bounds()` exactly as a mesh's do, which is the
        // evidence that a partition really is the rectangular extent description
        // and not a fifth kind of cell.
        let cut = crate::legality::publishes_cells(
            &layer.mark, &layer.transforms, crate::legality::SpaceKind::Flat);

        // **The third extent description**, and the contract §5 wrote holding a third
        // time. A rectangular mesh publishes four edges; a hexagonal one publishes a
        // center and a half-extent; a *level set* publishes neither, because its
        // boundary is a curve — so it publishes the curve, as one row per vertex
        // tagged with the ring it belongs to. Rectangularity was never this mark's
        // identity (§5): `zone` is the region mark, and here the region is whatever
        // shape the density turned out to have.
        //
        // Drawn **outermost band first**: a density's level sets are *nested* by
        // construction, so each inner band paints over the one containing it. A
        // level set can still have a hole — a crater, points scattered on a circle,
        // is high on the ring and low in the middle — so each level is drawn as one
        // region with its rings under `fill-rule="evenodd"`, the choropleth's rule,
        // and the band below shows through the middle (`write_zone_bands`).
        // **The choropleth**, and it is asked before the mesh questions because it
        // answers them differently: a boundary is neither a cut nor a slot, it is
        // an extent the data drew. `group` is what says which rows are one region,
        // and `legality` has already refused this binding anywhere a boundary
        // cannot be read — so reaching here means the sides really are a coastline.
        // **Unless the rows are rings** (ruled 2026-12-11): over a density's or a
        // contour's levels a `group` split the estimate, and its rings are bands,
        // filled below like any others.
        let ringed = cut && df.float_col(crate::transform::FIELD_RING).is_some();
        if let Some(g) = layer.encodings.get(&Channel::Group).map(|d| d.field.clone())
            .filter(|_| !ringed)
        {
            self.write_zone_regions(
                svg, layer, df, whole, l, xs, ys, x_field, y_field, &g, color_map, ramp, clip,
                polar, globe, scene);
            return;
        }
        // **A cell on a map arrives as a ring too** (ruled 2026-12-04): cut in degrees
        // and bent by the projection, so it is filled the way a band is, colored by
        // what it measured rather than by a level (`geo::cells_to_rings`).
        if let Some(rings) = cut.then(|| df.float_col(crate::transform::FIELD_RING)).flatten() {
            self.write_zone_bands(svg, layer, df, whole, l, xs, ys, x_field, y_field, rings, ramp,
                color_map, clip, polar, globe, scene);
            return;
        }

        let synthesized;
        let spec = match layer.bounds.as_ref() {
            Some(s) => Some(s),
            None if cut => {
                synthesized = crate::transform::cell_bounds();
                Some(&synthesized)
            }
            None => None,
        };

        // **The mark asks the tiling what its cells look like**, rather than
        // assuming four sides — the whole reason the 2-D bin's output was split
        // into a center plus an extent. A hexagon has no edges to name, so it
        // arrives as a center (already on `x`/`y`) and a half-width/half-height
        // pair, and the six vertices follow from those.
        let hex = cut
            .then(|| Some((
                df.float_col(crate::transform::CELL_X)?,
                df.float_col(crate::transform::CELL_Y)?,
                df.float_col(crate::transform::CELL_DX)?,
                df.float_col(crate::transform::CELL_DY)?,
            )))
            .flatten();

        // Each side, in data units, or `None` where the panel supplies it. The
        // two axes are resolved by the same closure with different mappers, so
        // "bounded on x, panel on y" and its mirror cannot drift apart.
        let side = |pair: Option<(&str, &str)>, cats: Option<&[String]>| {
            let (a, b) = pair?;
            let lo = super::positions(df, a, cats)?.into_owned();
            let hi = super::positions(df, b, cats)?.into_owned();
            Some((lo, hi))
        };

        // **The fourth extent description, and it publishes no columns.** A
        // categorical position bounds its axis all by itself: `build_axis` puts
        // category *k* at *k* over a range of `-0.5 ..= n-0.5`, so the slot *k* owns
        // is exactly `[k-½, k+½]` and every fact about it is already in the scale.
        // A rectangular mesh publishes four edges and a hexagonal one a center and a
        // half-extent because nothing else knows where those cells are; a slot needs
        // no such column, and asking the transform to emit one would be storing a
        // number the axis had already fixed.
        //
        // The **whole** slot, where a categorical `bar` takes 80% of it — and the
        // difference is not a style choice. A bar's thickness is arbitrary, so the
        // 20% of air is free to say "these categories are separate". A zone's extent
        // is *constitutive*: the region a category owns is its slot, and drawing four
        // fifths of it would draw a rectangle that is not the thing it names. So the
        // cells touch, exactly as a cut mesh's do, and for the same reason.
        //
        // **Unless the width means nothing**, and `style(gap = )` says so (2026-11-06):
        // a candle body or a schedule bar leaves that share of its slot empty, half on
        // each side, as a bar does. Unset it is 0, the cell.
        let air = layer.style.gap.unwrap_or(0.0) / 2.0;
        let space = if scene.is_some() {
            crate::legality::SpaceKind::Space
        } else if globe.is_some() {
            crate::legality::SpaceKind::Globe
        } else if polar.is_some() {
            crate::legality::SpaceKind::Polar
        } else {
            crate::legality::SpaceKind::Flat
        };
        let slot = |field: &str, cats: Option<&[String]>, span: (f64, f64)| -> Option<(Vec<f64>, Vec<f64>)> {
            // A *number* is a point and owns no slot, unless it is a grid's (below).
            // Tested on the column rather than on the axis, because a categorical
            // axis may still be handed a numeric column by another layer.
            //
            // **A date owns one** (2026-11-07): the smallest step between this
            // zone's dates, the slot a `bar` over the same dates takes, so a candle
            // body over trading days is a day wide less its `gap`, and a weekend
            // stays empty. A date has clear boundaries, and nothing differs within
            // one. A category's step is 1, its slot's width.
            //
            // **And so does a number on an evenly spaced grid** (ruled 2026-12-12): on
            // a plain zone in a flat plot or `polar()`, the gap between two lines, read
            // as a date's is. `legality::zone_number_slot` has refused the table whose
            // values are not a grid, so only the smallest gap is read here, per panel.
            let p = super::positions(df, field, cats)?;
            let step = if df.str_col(field).is_some() {
                1.0
            } else if df.time_unit(field).is_some()
                || crate::legality::zone_number_may_slot(layer, df, field, space)
            {
                // One date or one line leaves no step to read, and takes a fifth of
                // the axis, as one bar does.
                super::smallest_step(&p).unwrap_or(0.2 * (span.1 - span.0).abs())
            } else {
                return None;
            };
            let half = step * (0.5 - air);
            Some((p.iter().map(|v| v - half).collect(), p.iter().map(|v| v + half).collect()))
        };

        // A named pair wins over the slot on the same axis: it is the more specific
        // request, and the slot was never one (Law 5). `zone * bounds(start = "Mar",
        // end = "Jun")` shades from one named category to another, and always did.
        //
        // **The extent description is per axis**, and that sentence is the whole of
        // the mixed mesh. This used to suppress the slot for the entire layer
        // whenever anything had been cut (`&& !cut`), which stated an assumption
        // nobody had made a rule of: that a layer's two axes describe their extents
        // the *same* way. They need not — `zone * bin + x(<number>) + y(<category>)`
        // cuts the axis with a width to cut and leaves the other to its slots, so an
        // axis the mesh did not publish falls through here exactly as an unbinned one
        // does. What keeps that honest rather than lax is `slot` itself: it refuses a
        // *numeric* column, so a continuous axis the mesh failed to cut cannot quietly
        // come out one category wide.
        // **Which axis each named pair bounds is read off the bindings**, never
        // assumed — `legality::zone_orient`, and the same question `bar`, `box` and
        // `interval` ask (§6, and why there is no `flip` atom). `bounds` names a
        // *measure* pair and a *domain* pair, so on a categorical `y` the measure is
        // `x` and the two pairs change places. Assuming otherwise is what drew
        // `zone * bounds(lo, hi) + y(stage)` off the panel; the whole story is on
        // `zone_orient`, together with the second place that had to agree with this
        // one (`build_axis`'s `zone_sides`).
        //
        // A **mesh's** synthesized sides are exempt and stay where the transform put
        // them: `cell_bounds()` publishes the edges each axis was *cut* on, already
        // assigned to an axis, where a `bounds` the sentence wrote is a pair of
        // semantic pairs that says nothing about the screen. So the swap is asked of
        // `layer.bounds` rather than of `spec`, which is the two of them merged.
        let turned = layer.bounds.is_some()
            && crate::legality::zone_axes_orient(cat_x.is_some(), cat_y.is_some(), time.0, time.1)
                == crate::legality::Orient::Horizontal;
        let (x_pair, y_pair) = if turned {
            (spec.and_then(|s| s.measure()), spec.and_then(|s| s.domain()))
        } else {
            (spec.and_then(|s| s.domain()), spec.and_then(|s| s.measure()))
        };
        let x_ext = side(x_pair, cat_x).or_else(|| slot(x_field, cat_x, xs));
        let y_ext = side(y_pair, cat_y).or_else(|| slot(y_field, cat_y, ys));
        if hex.is_none() && x_ext.is_none() && y_ext.is_none() {
            return; // refused by `check_zone_extent`; nothing to draw
        }

        // **Does this zone tile the panel, or sit on top of it?** The question the
        // opacity and the antialiasing both turn on, and the honest form of it is
        // *did every axis get its extent from a mesh* — cut out of the data, or the
        // slot a category owns. A rectangle someone **named** is background whatever
        // else is true of it, which is why a highlight band colored by category
        // stays translucent and a confusion matrix does not; and an axis with no
        // extent at all is spanning the panel, which is a highlight too.
        //
        // Asked of the two axes rather than of the layer, for the reason above: a
        // mixed mesh is cut on one and slotted on the other, and both of those are a
        // mesh. The one thing still asked of the layer is whether the sides were
        // *named*, since a bounded zone is a rectangle someone chose however
        // completely its columns cover the panel.
        let tiles = layer.bounds.is_none() && (hex.is_some() || (x_ext.is_some() && y_ext.is_some()));

        let n = match hex {
            Some((cxs, ..)) => cxs.len(),
            None => [x_ext.as_ref().map(|(v, _)| v.len()), y_ext.as_ref().map(|(v, _)| v.len())]
                .into_iter().flatten().min().unwrap_or(0),
        };

        let st = &layer.style;
        let set_color = super::set_color(layer);
        // A zone is translucent because it is *background* — drawn under the data,
        // so the data has to show through. A **tiling** zone *is* the data, and there
        // is nothing behind it to see; 20% would only wash the ramp out. Read off
        // the bindings like everything else, and stated once here.
        let opacity = st.opacity.unwrap_or(if tiles { 1.0 } else { ZONE_OPACITY });
        // `style(border_color =, border_size =)` — the frame round each region. The
        // mark joined the closed-glyph fills for the mosaic (spec §4, the settable
        // rule), and this is the whole of what that cost: one attribute, computed
        // once for the layer as a `bar` computes its own, and written by all three
        // geometries so `rect`, `sector` and `hexagon` cannot disagree (Law 2).
        //
        // Either alone works, on `bar`'s precedent: a color with no width takes a
        // hairline, and a width with no color takes the panel background, which is
        // the white gutter a mosaic and a treemap are both read by. `border_size = 0`
        // is how you say *no* edge after asking for one.
        let edge = border_edge(st);
        let pattern_map = PatternMap::resolve(layer, df, whole);
        // The cells' measure is what the transform just made — a count or a density —
        // so `color` needs no binding, the same courtesy `bar * bin` does for `y`.
        // Naming it out loud (`color(count)`, `color(density)`) resolves to the
        // identical column; `check_field` refuses any other, so nothing else arrives.
        let color_field = layer.encodings.get(&Channel::Color).map(|c| c.field.as_str())
            .or(crate::transform::cell_measure(&layer.transforms));
        let color_vals = color_field.and_then(|f| df.str_col(f));
        let color_nums = color_field.and_then(|f| df.measured_col(f));
        let cat_order = color_field.map(|f| crate::data::categories_across(&[df], f));
        let color_scale = match (color_field, color_nums) {
            (Some(f), Some(_)) => whole.scale(&Channel::Color, f, layer.encodings.get(&Channel::Color)),
            _ => scale::ChannelScale::unbound(),
        };
        let mut tex = FillTexture::new();

        // **A tiled cell turns antialiasing off**, and that is a correctness fix rather
        // than a polish one. Two abutting rectangles are antialiased independently, so
        // the pixel their shared edge falls in is covered partly by each and keeps a
        // few percent of the panel showing through — which at 63 cells across drew a
        // visible lattice over an estimated heatmap. That is the eye reading the mesh's
        // own alignment as structure in the data, precisely the artifact Wilkinson
        // gives as the reason hexagonal binning exists, and it is invisible on a pale
        // ramp but obvious on a dark one like `viridis`. Snapping the edges to whole
        // pixels removes it without moving anything: a cell is still exactly where the
        // mesh cut it, and the alternative (growing each cell so neighbors lap) buys
        // the same result by making the geometry lie.
        //
        // Only where cells abut, and only for *rectangles*. A bounded `zone` is a
        // rectangle someone chose, whose edge is a place in the data and should be
        // drawn as smoothly as any other; a hexagon's edges are diagonal, where
        // snapping to pixels is what *causes* jaggedness rather than curing it. The
        // tile plot is in scope for the same reason the cut mesh is — its cells share
        // every internal edge — which is why this asks `tiles` and not `cut`.
        let crisp = if tiles && scene.is_none() { r#" shape-rendering="crispEdges""# } else { "" };
        // On the floor a cell is a parallelogram, whose edges are diagonal, so it
        // cannot snap to pixels. Tiles are sealed instead, as `write_zone_bands`
        // seals abutting cells: stroked in their own fill, half a pixel wide.
        let seal = tiles && scene.is_some() && edge == r#"stroke="none""# && opacity >= 1.0;

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        // A hexagon's outline, in page pixels, from a center and a half-extent.
        // **Pointy-top**: a vertex straight up and straight down, shoulders at
        // half that height on each side — Carr's orientation, and every hexbin
        // since. Written once here rather than inline so the six vertices and
        // the `dy/2` shoulder appear in exactly one place.
        let hexagon = |cx: f64, cy: f64, dx: f64, dy: f64| -> String {
            let (px, py) = (l.map_x(cx, xs.0, xs.1), l.map_y(cy, ys.0, ys.1));
            // Half-extents become pixel offsets through the same mapping, as a
            // *difference* — the axis may be log-scaled, where a length in data
            // units is not a length in pixels anywhere but at its own position.
            let ex = (l.map_x(cx + dx, xs.0, xs.1) - px).abs();
            let ey = (l.map_y(cy + dy, ys.0, ys.1) - py).abs();
            [(0.0, -ey), (ex, -ey / 2.0), (ex, ey / 2.0),
             (0.0, ey), (-ex, ey / 2.0), (-ex, -ey / 2.0)]
                .iter()
                .map(|(ox, oy)| format!("{:.2},{:.2}", px + ox, py + oy))
                .collect::<Vec<_>>()
                .join(" ")
        };

        let gone = super::left_out(df);
        for row in 0..n {
            if gone(row) {
                continue;
            }
            // Where the data does not bound an axis, the panel does — the whole
            // point of the mark. `l.x0`/`l.y0` are the panel's own edges, so the
            // rectangle reaches them exactly rather than to a padded data value.
            let (x0, x1) = match &x_ext {
                Some((lo, hi)) => (
                    l.map_x(lo[row], xs.0, xs.1),
                    l.map_x(hi[row], xs.0, xs.1),
                ),
                None => (l.x0, l.x1),
            };
            let (y0, y1) = match &y_ext {
                Some((lo, hi)) => (
                    l.map_y(lo[row], ys.0, ys.1),
                    l.map_y(hi[row], ys.0, ys.1),
                ),
                None => (l.y1, l.y0),
            };
            // The same two extents in scale units rather than pixels, which is what
            // a sector is described by. An unbounded axis spans it whole: the turn
            // for the angle, center-to-rim for the radius — the polar reading of
            // "the panel bounds what the data does not".
            let (u0, u1) = match &x_ext {
                Some((lo, hi)) => (unit_norm(lo[row], xs), unit_norm(hi[row], xs)),
                None => (0.0, 1.0),
            };
            let (v0, v1) = match &y_ext {
                Some((lo, hi)) => (unit_norm(lo[row], ys), unit_norm(hi[row], ys)),
                None => (0.0, 1.0),
            };
            if hex.is_none() && polar.is_none() && scene.is_none()
                && ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
                continue;
            }
            if hex.is_none() && (polar.is_some() || scene.is_some())
                && ![u0, u1, v0, v1].iter().all(|v| v.is_finite()) {
                continue;
            }
            // A rectangle given its corners in either order is the same
            // rectangle: SVG needs a non-negative width, so normalize rather than
            // demand the caller put the smaller number first.
            //
            // **The edges are rounded, and the width is their difference.** The
            // file carries two decimals, and rounding the corner and the width
            // separately let a cell end at 172.66 and its neighbor start at 172.67.
            // Under `crispEdges` that hundredth of a pixel rounds to a whole one at
            // some zoom levels, and a heatmap showed a white column at 112%. With
            // each edge rounded once, a cell's right edge is printed as exactly its
            // neighbor's left edge.
            let hundredth = |v: f64| (v * 100.0).round() / 100.0;
            let (rx, rw) = (hundredth(x0.min(x1)), hundredth(x0.max(x1)) - hundredth(x0.min(x1)));
            let (ry, rh) = (hundredth(y0.min(y1)), hundredth(y0.max(y1)) - hundredth(y0.min(y1)));

            let base = match (&set_color, &color_vals, &cat_order, &color_nums) {
                (Some(c), _, _, _) => c.clone(),
                // A `partition` node above the colored level holds every value
                // below it and has none of its own: neutral, and no palette color.
                (None, Some(cv), Some(_), _)
                    if cv.get(row).map_or(true, |k| k.is_empty()) => NEUTRAL.to_string(),
                (None, Some(cv), Some(order), _) => {
                    let key = cv.get(row).map(String::as_str).unwrap_or("");
                    color_map.get(key).cloned().unwrap_or_else(|| {
                        let i = order.iter().position(|c| c == key).unwrap_or(0);
                        PALETTE_GOG[i % PALETTE_GOG.len()].to_string()
                    })
                }
                // A numeric `color` reads off the ramp, the way `point`'s does.
                (None, None, _, Some(nums)) => {
                    let f = color_scale.fraction(nums.get(row).copied().unwrap_or(f64::NAN));
                    ramp_at(&ramp.iter().map(String::as_str).collect::<Vec<_>>(), f)
                }
                _ => PALETTE_GOG[0].to_string(),
            };
            let texture = pattern_map.as_ref().map(|pm| pm.fill_texture(pm.cat_at(row)))
                .or(st.pattern.as_deref());
            let fill = tex.fill(svg, texture, &base);

            // On the cube's floor: the same cell, its corners in unit coordinates,
            // projected at the bottom face.
            if let Some(sc) = scene {
                let corners: Vec<(f64, f64)> = match hex {
                    Some((cxs, cys, dxs, dys)) => {
                        let (cx, cy) = (unit_norm(cxs[row], xs), unit_norm(cys[row], ys));
                        // Half-extents as unit *differences*, for the reason the flat
                        // hexagon reads them as pixel differences: a log axis.
                        let ex = (unit_norm(cxs[row] + dxs[row], xs) - cx).abs();
                        let ey = (unit_norm(cys[row] + dys[row], ys) - cy).abs();
                        [(0.0, ey), (ex, ey / 2.0), (ex, -ey / 2.0),
                         (0.0, -ey), (-ex, -ey / 2.0), (-ex, ey / 2.0)]
                            .iter().map(|(ox, oy)| (cx + ox, cy + oy)).collect()
                    }
                    None => vec![(u0, v0), (u1, v0), (u1, v1), (u0, v1)],
                };
                let pts = corners.iter()
                    .map(|&(u, v)| { let p = sc.to_screen(u, v, 0.0); format!("{:.2},{:.2}", p.x, p.y) })
                    .collect::<Vec<_>>()
                    .join(" ");
                if pts.contains("NaN") || pts.contains("inf") {
                    continue;
                }
                let stroke = if seal {
                    format!(r#"stroke="{fill}" stroke-width="0.5" stroke-linejoin="round""#)
                } else {
                    edge.clone()
                };
                writeln!(svg,
                    r##"    <polygon points="{pts}" fill="{fill}" fill-opacity="{opacity:.3}" {stroke}/>"##
                ).unwrap();
                continue;
            }
            match (hex, polar) {
                // A hexagonal mesh has no polar reading, and `check_polar` refuses
                // the sentence before this is reached — so this arm exists to make
                // the refusal's promise true in code rather than to draw anything.
                (Some(_), Some(_)) => continue,
                (Some((cxs, cys, dxs, dys)), None) => {
                    let pts = hexagon(cxs[row], cys[row], dxs[row], dys[row]);
                    if pts.contains("NaN") || pts.contains("inf") {
                        continue;
                    }
                    writeln!(svg,
                        r##"    <polygon points="{pts}" fill="{fill}" fill-opacity="{opacity:.3}" {edge}/>"##
                    ).unwrap();
                }
                // The wedge. No `crisp` here: `shape-rendering="crispEdges"` snaps
                // to the pixel grid, which is a rectilinear hint — it would leave a
                // curved seam between two abutting cells more ragged, not less.
                (None, Some(p)) => {
                    let d = p.sector(u0, u1, v0, v1);
                    if d.contains("NaN") || d.contains("inf") {
                        continue;
                    }
                    writeln!(svg,
                        r##"    <path d="{d}" fill="{fill}" fill-opacity="{opacity:.3}" {edge}/>"##
                    ).unwrap();
                }
                (None, None) => {
                    writeln!(svg,
                        r##"    <rect x="{rx:.2}" y="{ry:.2}" width="{rw:.2}" height="{rh:.2}" fill="{fill}" fill-opacity="{opacity:.3}" {edge}{crisp}/>"##
                    ).unwrap();
                }
            }
        }

        writeln!(svg, "  </g>").unwrap();
    }

    /// Fill the traced level sets — the filled contour, and what a `zone` draws a
    /// banded field as.
    ///
    /// `path * density(levels = k)` and `zone * density(levels = k)` run the **same**
    /// transform and differ only here: one strokes each ring, the other fills it. So a
    /// band's edge is exactly the curve the contour would have drawn, to the pixel,
    /// which is the property that makes the two readings worth having as one sentence
    /// with two marks rather than two unrelated features.
    ///
    /// The rows arrive in **ascending level order**, so emitting them in order paints
    /// the outermost band first and each inner one over it.
    ///
    /// **One region per level, not one polygon per ring.** Every ring cut at one
    /// level is a subpath of one `<path>` under `fill-rule="evenodd"`, which makes a
    /// ring inside another a hole rather than a patch. Filled one ring at a time, a
    /// crater's inner ring painted the middle in the ring's own color, so the dip
    /// read as the highest band while `path * density` drew the field falling there.
    /// An island inside a hole comes out filled again, as even-odd counts it.
    ///
    /// **A map's cells are drawn here too** (ruled 2026-12-04). A cell cut in degrees is
    /// a ring once the projection bends it, so it arrives with no level and is colored
    /// by what it measured: the count, the density, or the column `color` names. Cells
    /// never overlap, so a ring is a region of its own, and consecutive cells holding
    /// one value share a `<path>`.
    #[allow(clippy::too_many_arguments)]
    fn write_zone_bands(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        rings: &[f64],
        ramp: &[String],
        color_map: &HashMap<String, String>,
        clip: &str,
        // A band's boundary is a *curve through the data's own vertices*, so it
        // bends the way `path * density` does — the same rows, stroked there and
        // filled here, must not part company about where the ring runs.
        polar: Option<&Polar>,
        // Globe: a cell's ring is clipped against the facing hemisphere and re-closed
        // along the limb, as a country's is in `write_zone_regions` (ruled 2026-12-05).
        globe: Option<&crate::render::globe::Globe>,
        // The cube's floor (`zone * floor`): every vertex projected at the bottom face.
        scene: Option<&crate::render::project::Scene>,
    ) {
        let (Some(vx), Some(vy)) = (df.float_col(x_field), df.float_col(y_field)) else { return };
        let n = vx.len().min(vy.len()).min(rings.len());
        if n < 3 { return; }

        let st = &layer.style;
        let set_color = super::set_color(layer);
        // **A category's bands are its own color, each one see-through** (ruled
        // 2026-12-11). A category on `color` splits the estimate (`field_split`), and
        // under its legend a band cannot also carry the level ramp: that would be two
        // columns on one key. So each category's bands take its color, and each band
        // is drawn at `SPLIT_BAND_OPACITY`, so the color deepens where a category's
        // bands stack toward its peak, and two categories that overlap stay visible
        // through each other. `style(opacity = )` still sets it.
        let split_ink = layer.encodings.get(&Channel::Color)
            .and_then(|c| df.str_col(&c.field))
            .filter(|_| df.float_col(crate::transform::FIELD_LEVEL).is_some());
        let opacity = st.opacity
            .unwrap_or(if split_ink.is_some() { SPLIT_BAND_OPACITY } else { 1.0 });
        // The same border the cells take, on the same terms. A filled contour's
        // region is as closed as a cell's, and Law 2 will not have a setting mean
        // something on one of this mark's readings and nothing on another.
        let edge = border_edge(st);
        // The band's color is the level it was cut at, off the same sequential ramp
        // the cells read — unbound, the courtesy every two-dimensional reading does
        // for `color` (`check_field` refuses any other field). A cell has no level,
        // and is colored by what it measured, as a rectangle cell is.
        let color_field = match df.float_col(crate::transform::FIELD_LEVEL) {
            Some(_) => Some(crate::transform::FIELD_LEVEL),
            None => layer.encodings.get(&Channel::Color).map(|c| c.field.as_str())
                .or(crate::transform::cell_measure(&layer.transforms)),
        };
        let nums = color_field.and_then(|f| df.measured_col(f));
        let cats = color_field.and_then(|f| df.str_col(f));
        let scale = match (color_field, nums) {
            (Some(f), Some(_)) => whole.scale(&Channel::Color, f, layer.encodings.get(&Channel::Color)),
            _ => scale::ChannelScale::unbound(),
        };
        let stops: Vec<&str> = ramp.iter().map(String::as_str).collect();

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        // One ring per run of a ring id. Runs rather than a grouping, for
        // `write_path`'s reason: the transform emits each ring's vertices consecutively,
        // and a `group` split leaves each group's rows contiguous while restarting the
        // numbering, so a run can never straddle two groups. Consecutive rings cut at
        // one level are gathered into that level's region; without a level column,
        // each ring is a region of its own.
        //
        // **A split's groups are kept apart by their index, not by the ring id**
        // (ruled 2026-12-11): the numbering restarts in each group, so one group's
        // last ring and the next one's first could share an id, and two groups'
        // rings at one level would be one evenodd region, a hole where they
        // overlap. A group change ends a ring and a band both.
        let groups = super::split_index(layer, df);
        let group_at = |r: usize| groups.get(r).copied().unwrap_or(0);
        // **Cells that abut are sealed with a hairline of their own color.** Two
        // neighboring paths are antialiased apart, so the pixel their shared edge
        // crosses keeps a little of the panel and the mesh reads as a lattice of thin
        // light lines. A rectangle cell avoids it by snapping to whole pixels, which
        // a bent edge cannot do, so each cell is stroked in its fill, half a pixel
        // wide: it moves no edge more than a quarter of a pixel. Not under a border,
        // which draws its own edge, nor under a fill one can see through, where the
        // overlap would show; and never on bands, which are nested and do not abut.
        let seal = df.float_col(crate::transform::FIELD_LEVEL).is_none()
            && edge == r#"stroke="none""# && opacity >= 1.0;
        let flush = |svg: &mut String, band: &mut String, fill: &str| {
            if !band.is_empty() {
                let stroke = if seal {
                    format!(r#"stroke="{fill}" stroke-width="0.5" stroke-linejoin="round""#)
                } else {
                    edge.clone()
                };
                writeln!(svg,
                    r##"    <path d="{}" fill-rule="evenodd" fill="{fill}" fill-opacity="{opacity:.3}" {stroke}/>"##,
                    band.trim_end()
                ).unwrap();
                band.clear();
            }
        };
        let gone = super::left_out(df);
        let mut band = String::new();
        let mut band_fill = String::new();
        let mut band_level: Option<String> = None;
        let mut band_group: Option<usize> = None;
        let mut start = 0usize;
        for i in 0..=n {
            let ends = i == n
                || (i > start && (rings[i] != rings[start] || group_at(i) != group_at(start)));
            if !ends { continue; }
            let raw = (start..i).filter(|&r| vx[r].is_finite() && vy[r].is_finite() && !gone(r));
            // Flat and polar place vertex by vertex. The globe clips the whole ring
            // first, since a ring cut by the horizon is re-closed along the limb
            // before it is a shape, and a ring wholly behind the sphere draws nothing.
            let (loops, disk): (Vec<Vec<(f64, f64)>>, bool) = match globe {
                Some(g) => g.clip_ring(&raw.map(|r| (vx[r], vy[r])).collect::<Vec<_>>()),
                None => (vec![raw.map(|r| on_page(l, polar, scene, vx[r], vy[r], xs, ys)).collect()], false),
            };
            start = i;
            let loops: Vec<Vec<(f64, f64)>> = loops.into_iter()
                .filter(|lp| lp.len() >= 3 && lp.iter().all(|(x, y)| x.is_finite() && y.is_finite()))
                .collect();
            if loops.is_empty() && !disk {
                continue;
            }
            // What this ring is colored by: its level, or its cell's measure. Rings
            // of one level, or neighboring cells of one value, share a region.
            let value = nums.and_then(|v| v.get(i - 1).copied());
            let key = match (value, cats) {
                (Some(v), _) => Some(v.to_bits().to_string()),
                (None, Some(c)) => c.get(i - 1).cloned(),
                (None, None) => None,
            };
            let group = Some(group_at(i - 1));
            if key.is_none() || key != band_level || group != band_group {
                flush(svg, &mut band, &band_fill);
                band_level = key.clone();
                band_group = group;
                band_fill = match (&set_color, value, &key) {
                    (Some(c), _, _) => c.clone(),
                    (None, Some(_), _) if split_ink.is_some() => split_ink
                        .and_then(|c| c.get(i - 1))
                        .and_then(|k| color_map.get(k)).cloned()
                        .unwrap_or_else(|| PALETTE_GOG[0].to_string()),
                    (None, Some(v), _) => ramp_at(&stops, scale.fraction(v)),
                    (None, None, Some(k)) => color_map.get(k).cloned()
                        .unwrap_or_else(|| PALETTE_GOG[0].to_string()),
                    (None, None, None) => ramp_at(&stops, 0.5),
                };
            }
            for lp in &loops {
                for (k, (x, y)) in lp.iter().enumerate() {
                    let cmd = if k == 0 { 'M' } else { 'L' };
                    write!(band, "{cmd}{x:.2},{y:.2} ").unwrap();
                }
                band.push_str("Z ");
            }
            // A ring that surrounds the view whole: its visible extent is the disk.
            if let (true, Some(g)) = (disk, globe) {
                band.push_str(&g.disk_subpath());
            }
        }
        flush(svg, &mut band, &band_fill);

        writeln!(svg, "  </g>").unwrap();
    }

    /// One filled region per `group`, its sides supplied by a **boundary** — the
    /// choropleth.
    ///
    /// This is a zone's fifth source of sides, beside a category's slot, `bounds`,
    /// `bin` and `density`, and it is the one that arrives as *many rows, one
    /// shape*. Rectangularity was never this mark's identity; the extent
    /// description was, and a coastline is an extent description a pair per axis
    /// cannot write down.
    ///
    /// **Rings are split at closure, and holes cost no vocabulary.** A boundary
    /// closes each ring on the vertex it started from, so a region's rows divide
    /// into rings without a second grouping column to say where one ends. Every
    /// ring of one region then goes into a single `<path>` under
    /// `fill-rule="evenodd"`, which is what makes an interior ring a **hole**
    /// rather than a patch painted over its container: Lesotho inside South
    /// Africa comes out empty for South Africa's own fill to be absent from, and
    /// Lesotho's own region fills it, whichever order the two are drawn in.
    /// Draw-order-dependent overpainting is exactly what this avoids, and it is
    /// why the rings are gathered rather than emitted one polygon at a time.
    ///
    /// `evenodd` is chosen *here*, in the renderer, and never encoded upstream:
    /// the IR says which rings belong to one region, and which fill rule expresses
    /// that is one backend's mechanism (Law 9), the same footing as `path`'s
    /// arrowhead being an explicit polygon rather than an SVG `<marker>`.
    #[allow(clippy::too_many_arguments)]
    fn write_zone_regions(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        l: &Layout, xs: (f64, f64), ys: (f64, f64),
        x_field: &str, y_field: &str,
        group_field: &str,
        color_map: &HashMap<String, String>,
        ramp: &[String],
        clip: &str,
        polar: Option<&Polar>,
        // Globe: each ring is clipped against the facing hemisphere and
        // re-closed along the limb, so a half-visible country stays a fillable
        // region — the one genuinely new piece of geometry the sphere asked
        // for (`Globe::clip_ring`). Everything else — the runs, the closure
        // rule, one even-odd `<path>` per region — is this function unchanged.
        globe: Option<&crate::render::globe::Globe>,
        // The cube's floor (`zone * floor`): every vertex projected at the bottom face.
        scene: Option<&crate::render::project::Scene>,
    ) {
        let (Some(vx), Some(vy)) = (df.float_col(x_field), df.float_col(y_field)) else { return };
        let Some(groups) = df.str_col(group_field) else { return };
        let n = vx.len().min(vy.len()).min(groups.len());
        if n < 3 { return; }

        let st = &layer.style;
        let set_color = super::set_color(layer);
        // A region **is** the data here, the way a heatmap's cells are, so it is
        // opaque: there is nothing behind it to see through, and washing the ramp
        // out would only make the value harder to read.
        let opacity = st.opacity.unwrap_or(1.0);
        let edge = border_edge(st);
        // **Regions that meet are sealed as cells are** (ruled 2026-12-04). Two
        // countries share a border, and each fill is antialiased along it, so the
        // pixels the border crosses keep a little of the panel: a choropleth read
        // as a map of thin light lines between neighbors. Each region is stroked in
        // its own fill, half a pixel wide, which moves no edge more than a quarter
        // of a pixel and also closes the slivers where two simplified outlines
        // miss each other by less than that. The cells' seal, for the cells'
        // reasons: not under a border, which draws its own edge, and not under a
        // fill one can see through, where the overlap would show.
        let seal = edge == r#"stroke="none""# && opacity >= 1.0;

        let color_field = layer.encodings.get(&Channel::Color).map(|d| d.field.as_str());
        let color_vals = color_field.and_then(|f| df.str_col(f));
        let color_nums = color_field.and_then(|f| df.measured_col(f));
        let color_scale = whole.channel_scale(layer, &Channel::Color);
        let stops: Vec<&str> = ramp.iter().map(String::as_str).collect();
        // **A region takes its hatch as a tile does** (2026-10-14, found walking
        // channels against spaces): `pattern(continent)` on a choropleth drew the
        // legend's swatches and filled every country solid, and `style(pattern = )`
        // the same. A region is a fill like any other, so the texture is the tile
        // writer's, chosen by the region's first row.
        let pattern_map = PatternMap::resolve(layer, df, whole);
        let mut tex = FillTexture::new();

        writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();

        // A region is a run of one group value. Runs rather than a grouping, for
        // `write_zone_bands`' reason: a boundary lists a region's vertices
        // consecutively, so a run can never straddle two regions.
        let mut start = 0usize;
        for i in 0..=n {
            let ends = i == n || (i > start && groups[i] != groups[start]);
            if !ends {
                continue;
            }
            let (from, to) = (start, i);
            start = i;

            // Split this region's vertices into rings at closure, and place each.
            // Rings are gathered **raw** and placed per space: flat and polar
            // place vertex by vertex, the globe clips each whole ring against
            // the facing hemisphere first, because a cut ring must be re-closed
            // along the limb before it is a shape at all.
            let mut d = String::new();
            let mut want_disk = false;
            let flush = |ring: &[(f64, f64)], d: &mut String, want_disk: &mut bool| {
                if ring.len() >= 3 {
                    match globe {
                        Some(g) => {
                            let (loops, disk) = g.clip_ring(ring);
                            *want_disk |= disk;
                            for lp in loops {
                                for (k, (x, y)) in lp.iter().enumerate() {
                                    let cmd = if k == 0 { 'M' } else { 'L' };
                                    write!(d, "{cmd}{x:.2},{y:.2} ").unwrap();
                                }
                                d.push_str("Z ");
                            }
                        }
                        None => {
                            for (k, &(rx, ry)) in ring.iter().enumerate() {
                                let (x, y) = on_page(l, polar, scene, rx, ry, xs, ys);
                                let cmd = if k == 0 { 'M' } else { 'L' };
                                write!(d, "{cmd}{x:.2},{y:.2} ").unwrap();
                            }
                            d.push_str("Z ");
                        }
                    }
                }
            };
            // The closing vertex repeats the opening one, which is what ends a ring
            // (`geo::rings`). It is kept in the path so the fill closes on
            // the vertex the data gave rather than on one SVG inferred. A boundary
            // whose last ring never closed is drawn rather than dropped:
            // `legality` has already reported it, and showing the shape a reader
            // described is better than showing them nothing.
            let at: Vec<(f64, f64)> = (from..to).map(|r| (vx[r], vy[r]))
                .filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
            for (a, b) in crate::render::geo::rings(&at).0 {
                flush(&at[a..=b], &mut d, &mut want_disk);
            }
            if want_disk {
                // A ring that surrounds this view whole: its visible extent is
                // the entire disk, and even-odd carves the region's other rings
                // out of it.
                if let Some(g) = globe {
                    d.push_str(&g.disk_subpath());
                }
            }
            if d.is_empty() || d.contains("NaN") || d.contains("inf") {
                continue;
            }

            // A region's color is the first value its rows hold. One with none is plain
            // land, which the legend keys as "no data" (`ir::PlotSpec::row_needs`).
            let colored = (from..to).find(|&r| match (&color_vals, &color_nums) {
                (Some(cv), _) => cv.get(r).is_some_and(|v| v != crate::data::NO_CATEGORY),
                (None, Some(nums)) => nums.get(r).is_some_and(|v| v.is_finite()),
                (None, None) => true,
            });
            let fill = match (&set_color, &color_vals, &color_nums) {
                (Some(c), _, _) => c.clone(),
                (None, Some(_), _) | (None, _, Some(_)) if colored.is_none() => LAND.to_string(),
                (None, Some(cv), _) if cv.get(from).map_or(true, |k| k.is_empty()) => {
                    NEUTRAL.to_string()
                }
                (None, Some(cv), _) => {
                    let key = cv.get(colored.unwrap_or(from)).map(String::as_str).unwrap_or("");
                    color_map
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| PALETTE_GOG[0].to_string())
                }
                (None, None, Some(nums)) => {
                    let f = color_scale.fraction(nums.get(colored.unwrap_or(from)).copied().unwrap_or(f64::NAN));
                    ramp_at(&stops, f)
                }
                _ => PALETTE_GOG[0].to_string(),
            };
            let texture = pattern_map.as_ref().map(|pm| pm.fill_texture(pm.cat_at(from)))
                .or(st.pattern.as_deref());
            // A hatch is sealed by nothing: its tile is not one color to stroke in,
            // and a fill of `none` has no edge to close.
            let stroke = if seal && texture.is_none() && fill != "none" {
                format!(r#"stroke="{fill}" stroke-width="0.5" stroke-linejoin="round""#)
            } else {
                edge.clone()
            };
            let fill = tex.fill(svg, texture, &fill);
            writeln!(svg,
                r##"    <path d="{}" fill-rule="evenodd" fill="{fill}" fill-opacity="{opacity:.3}" {stroke}/>"##,
                d.trim_end()
            ).unwrap();
        }

        writeln!(svg, "  </g>").unwrap();
    }
}

/// Where a zone's vertex lands on the page: on the cube's floor when the layer lies
/// there (`zone * floor`), otherwise where `place` puts it, flat or polar.
fn on_page(
    l: &Layout, polar: Option<&Polar>, scene: Option<&crate::render::project::Scene>,
    x: f64, y: f64, xs: (f64, f64), ys: (f64, f64),
) -> (f64, f64) {
    match scene {
        Some(sc) => {
            let p = sc.to_screen(unit_norm(x, xs), unit_norm(y, ys), 0.0);
            (p.x, p.y)
        }
        None => super::place(l, polar, x, y, xs, ys),
    }
}
