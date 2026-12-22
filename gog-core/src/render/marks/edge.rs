//! The `edge` mark — the stroke whose two endpoints the layout supplies.
//!
//! One row is one edge, which no other stroke says: `path` chains consecutive
//! rows, `interval` spans one axis from one slot, `line` is functional on `x`.
//! Both endpoints arrive as `layout`-synthesized columns, so the writer reads
//! four columns flat and six in the cube and never sees a binding — the
//! `ymin`/`ymax` ruling holding for a second endpoint (spec §15, the network
//! entry).
//!
//! Aesthetics are a stroke's. `color` maps per row over any column the edge
//! table carries — an edge is 1:1 with its row, so nothing has to be
//! aggregated first. `size` and `opacity` map continuously, as on `interval`
//! and `rule`, the other marks that draw one stroke per row: each row is its own
//! stroke with its own value, and widening or fading by weight is how a network
//! reader keeps a dense diagram legible. `pattern` maps the same way `color`
//! does, one dash per category and one per row, which is how every other stroke
//! draws it.
//!
//! **An edge has a direction, so it takes `style(arrow = )`** (2026-09-24),
//! `path`'s setting with `path`'s three ends: `"end"` puts the head at the `to`
//! node, `"start"` at the `from` node, `"both"` at each, the order
//! `layout(from, to)` states. A head stops short of the dot a `point * layout`
//! layer draws at its node, so a node drawn on top does not hide it.
//!
//! **Rows that join the same two nodes are drawn apart** (ruled 2026-12-11). In
//! either direction they are one group, and a group of more than one is spread
//! across slots about the straight stroke: bowed by default, or straight and side
//! by side under `style(two_way = "parallel")`. A row alone between its nodes is
//! the straight stroke it always was. Drawn on top of each other, the stroke drawn
//! second hid the first, and two colors at partial opacity mixed into one the
//! legend does not hold. The slots are worked out on the page, after the cube's
//! projection, so the cube draws them at every angle it is turned to.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::DataFrame;
use crate::ir::{Channel, Layer, Mark, PlotSpec, Transform};
use crate::render::encode::{radius_at, OPACITY_DEFAULT};
use crate::render::palette::PALETTE_GOG;
use crate::render::pattern::{pattern_dasharray, PatternMap};
use crate::render::project::Scene;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::text::esc;
use crate::render::{Layout, Whole};
use crate::transform::{EDGE_X, EDGE_Y, EDGE_Z, LAYOUT_X, LAYOUT_Y, LAYOUT_Z, NODE_NAME};

/// A stroke's default width, matched to `line`'s hairline weight so a network
/// reads as connections under glyphs rather than as competing ink.
const EDGE_WIDTH: f64 = 1.5;

/// How far a curve's control point sits off its stroke's middle, per slot, as a
/// share of the stroke's length on the page. A two-way pair takes the slots -0.5
/// and 0.5, so each of its strokes bows by 0.08 of its length at the widest.
const BOW_PER_SLOT: f64 = 0.32;

/// The clear space between two parallel strokes, in px, beside the group's widest
/// stroke: neighbors are this much apart at any width `size` gives them.
const PARALLEL_AIR: f64 = 3.7;

type Pt = (f64, f64);

/// The course one stroke takes on the page, from its `from` end to its `to` end.
#[derive(Clone, Copy)]
enum Route {
    /// A straight stroke.
    Line(Pt, Pt),
    /// A quadratic curve: its start, its control point, its end.
    Bow(Pt, Pt, Pt),
}

impl Route {
    /// The same course run the other way, so one rule finds the head at either end.
    fn reversed(self) -> Route {
        match self {
            Route::Line(a, b) => Route::Line(b, a),
            Route::Bow(a, c, b) => Route::Bow(b, c, a),
        }
    }

    /// The stroke, written as `segment_svg` writes a straight one, so a straight
    /// stroke draws the bytes it always did.
    fn svg(&self, stroke: &str, width: f64, opacity: f64, dash: &str) -> String {
        match *self {
            Route::Line(a, b) => super::segment_svg(a, b, stroke, width, opacity, dash, 0.0),
            Route::Bow(a, c, b) => {
                let off = if dash.is_empty() { "" } else { r#" stroke-dashoffset="0.00""# };
                format!(
                    "    <path d=\"M{:.2},{:.2} Q{:.2},{:.2} {:.2},{:.2}\" fill=\"none\" \
                     stroke=\"{stroke}\" stroke-width=\"{width}\" stroke-opacity=\"{opacity:.3}\"\
                     {dash}{off} stroke-linecap=\"round\"/>\n",
                    a.0, a.1, c.0, c.1, b.0, b.1)
            }
        }
    }

    /// Where a head at this course's end goes: a point behind the tip along the
    /// course, and the tip, which sits where the course comes within `pull` of the
    /// node's `center`. `None` when the whole course lies within `pull`, which
    /// leaves no stroke for a head.
    fn head_at_end(&self, center: Pt, pull: f64) -> Option<(Pt, Pt)> {
        match *self {
            // A stroke that ends at the center is the one every lone row draws, and
            // it keeps the rule it always had, so its head does not move.
            Route::Line(a, b) if b == center => short_of(a, b, pull).map(|tip| (a, tip)),
            Route::Line(a, b) => {
                // A parallel stroke ends beside the center. Its tip is the point on
                // the stroke `pull` from the center: back from `b` by `t`, where
                // |b - t u - center| = pull.
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = (dx * dx + dy * dy).sqrt();
                if !len.is_finite() || len < 1e-9 {
                    return None;
                }
                let u = (dx / len, dy / len);
                let w = (b.0 - center.0, b.1 - center.1);
                let along = w.0 * u.0 + w.1 * u.1;
                let rest = w.0 * w.0 + w.1 * w.1 - pull * pull;
                let disc = along * along - rest;
                let t = if rest <= 0.0 && disc >= 0.0 { along + disc.sqrt() } else { 0.0 };
                (t < len - 1e-9).then(|| (a, (b.0 - u.0 * t, b.1 - u.1 * t)))
            }
            Route::Bow(a, c, b) => {
                let at = |t: f64| {
                    let m = 1.0 - t;
                    (m * m * a.0 + 2.0 * m * t * c.0 + t * t * b.0,
                     m * m * a.1 + 2.0 * m * t * c.1 + t * t * b.1)
                };
                let off = |p: Pt| ((p.0 - center.0).powi(2) + (p.1 - center.1).powi(2)).sqrt();
                if !(off(a) > pull) {
                    return None;
                }
                // The distance to the center falls from the start to the end, so
                // the point `pull` away is found by halving the interval.
                let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
                if off(b) < pull {
                    for _ in 0..60 {
                        let mid = (lo + hi) / 2.0;
                        if off(at(mid)) > pull { lo = mid } else { hi = mid }
                    }
                } else {
                    lo = 1.0;
                }
                let t = lo;
                let tip = at(t);
                // The head points along the curve where it sits.
                let m = 1.0 - t;
                let (tx, ty) = (2.0 * m * (c.0 - a.0) + 2.0 * t * (b.0 - c.0),
                                2.0 * m * (c.1 - a.1) + 2.0 * t * (b.1 - c.1));
                let tl = (tx * tx + ty * ty).sqrt();
                (tl.is_finite() && tl > 1e-9).then(|| ((tip.0 - tx / tl, tip.1 - ty / tl), tip))
            }
        }
    }
}

/// Each row's place among the strokes that join the same two nodes: its slot,
/// whether it runs against the pair's order, and its group's index.
///
/// The pair's order is its two names sorted, so it is the table's spelling and
/// not the layout's. In a group of `n` the slots are `i - (n - 1) / 2`, the rows
/// that run against the order first, so in a two-way pair each stroke sits on its
/// own right; a group of three keeps its middle stroke straight. A row alone has
/// slot 0, the straight stroke.
fn pair_slots(layer: &Layer, df: &DataFrame) -> Vec<(f64, bool, usize)> {
    let n = df.len();
    let mut out = vec![(0.0, false, 0); n];
    let names = layer.layout.as_ref()
        .and_then(|lay| df.str_col(&lay.from).zip(df.str_col(&lay.to)));
    let Some((from, to)) = names else { return out };
    let mut groups: Vec<Vec<(bool, usize)>> = Vec::new();
    let mut index: HashMap<(&str, &str), usize> = HashMap::new();
    for r in 0..n.min(from.len()).min(to.len()) {
        let (f, t) = (from[r].as_str(), to[r].as_str());
        let against = f > t;
        let key = if against { (t, f) } else { (f, t) };
        let g = *index.entry(key).or_insert_with(|| { groups.push(Vec::new()); groups.len() - 1 });
        groups[g].push((against, r));
    }
    for (g, rows) in groups.iter_mut().enumerate() {
        rows.sort_by_key(|&(against, r)| (!against, r));
        let mid = (rows.len() as f64 - 1.0) / 2.0;
        for (i, &(against, r)) in rows.iter().enumerate() {
            out[r] = (i as f64 - mid, against, g);
        }
    }
    out
}

/// One stroke's course between its nodes' centers `a` (from) and `b` (to), moved
/// to its slot. The side is the right-hand normal of the pair's order, so the two
/// strokes of a pair, which run opposite ways, go to opposite sides.
fn route_at(a: Pt, b: Pt, slot: f64, against: bool, parallel: bool, gap: f64) -> Route {
    let (dx, dy) = if against { (a.0 - b.0, a.1 - b.1) } else { (b.0 - a.0, b.1 - a.1) };
    let len = (dx * dx + dy * dy).sqrt();
    if slot == 0.0 || !len.is_finite() || len < 1e-9 {
        return Route::Line(a, b);
    }
    let (nx, ny) = (-dy / len, dx / len);
    if parallel {
        let (ox, oy) = (nx * slot * gap, ny * slot * gap);
        Route::Line((a.0 + ox, a.1 + oy), (b.0 + ox, b.1 + oy))
    } else {
        let k = slot * BOW_PER_SLOT * len;
        Route::Bow(a, ((a.0 + b.0) / 2.0 + nx * k, (a.1 + b.1) / 2.0 + ny * k), b)
    }
}

/// Every row's course, from its nodes' centers on the page: the slots of
/// [`pair_slots`], drawn as `style(two_way = )` says.
fn routes(layer: &Layer, df: &DataFrame, ends: &[(Pt, Pt)], widths: &[f64]) -> Vec<Route> {
    let slots = pair_slots(layer, df);
    let parallel = layer.style.two_way.as_deref() == Some("parallel");
    let mut widest: HashMap<usize, f64> = HashMap::new();
    for (r, &(_, _, g)) in slots.iter().enumerate() {
        let w = widths.get(r).copied().unwrap_or(EDGE_WIDTH);
        let at = widest.entry(g).or_insert(0.0);
        *at = at.max(w);
    }
    ends.iter().enumerate().map(|(r, &(a, b))| {
        let (slot, against, g) = slots.get(r).copied().unwrap_or((0.0, false, 0));
        let gap = widest.get(&g).copied().unwrap_or(EDGE_WIDTH) + PARALLEL_AIR;
        route_at(a, b, slot, against, parallel, gap)
    }).collect()
}

/// Which ends of an edge carry a head: `(at the from node, at the to node)`.
fn head_ends(arrow: Option<&str>) -> (bool, bool) {
    match arrow {
        Some("end") => (false, true),
        Some("start") => (true, false),
        Some("both") => (true, true),
        _ => (false, false),
    }
}

/// The point `pull` px short of `tip`, back along the segment from `from`, or
/// `None` when the segment is too short to leave any stroke for a head.
fn short_of(from: (f64, f64), tip: (f64, f64), pull: f64) -> Option<(f64, f64)> {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    (len.is_finite() && len > pull + 1e-9)
        .then(|| (tip.0 - dx / len * pull, tip.1 - dy / len * pull))
}

impl SvgRenderer {
    /// How far short of each node's center a head stops: the radius of the dot a
    /// `point * layout` layer draws there, the largest when two do, read the way
    /// the point writer reads it (a mapped `size`, a set one, or the default).
    /// A node no layer draws is only a place, and a head reaches its center.
    pub(crate) fn node_radii(
        &self, spec: &PlotSpec, eff: &[DataFrame], wholes: &[Whole<'_>],
    ) -> HashMap<String, f64> {
        let mut out: HashMap<String, f64> = HashMap::new();
        for ((layer, df), whole) in spec.layers.iter().zip(eff).zip(wholes) {
            if layer.mark != Mark::Point || !layer.transforms.contains(&Transform::Layout) {
                continue;
            }
            // A node table names its nodes in its own column.
            let key = layer.layout.as_ref()
                .filter(|sp| sp.reads_nodes())
                .map_or(NODE_NAME, |sp| sp.node.as_str());
            let Some(names) = df.str_col(key) else { continue };
            let sizes = layer.encodings.get(&Channel::Size).and_then(|c| df.measured_col(&c.field));
            let size_scale = whole.channel_scale(layer, &Channel::Size);
            let set = layer.style.size.unwrap_or(self.point_radius);
            for (i, name) in names.iter().enumerate() {
                let r = match sizes {
                    Some(col) => radius_at(size_scale.fraction(col.get(i).copied().unwrap_or(f64::NAN))),
                    None => set,
                };
                let at = out.entry(name.clone()).or_insert(0.0);
                *at = at.max(r);
            }
        }
        out
    }

    /// The heads of one edge, drawn in page coordinates along its `route`, whose
    /// nodes' centers are `a` (its `from` node) and `b` (its `to` node), in the
    /// stroke's color and a solid fill: a dash is the route's texture, and a
    /// dashed head stops reading as an arrow, which is `path`'s ruling too.
    #[allow(clippy::too_many_arguments)]
    fn write_heads(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, row: usize,
        route: Route, a: Pt, b: Pt, stroke: &str, opacity: f64, width: f64,
        radii: &HashMap<String, f64>,
    ) {
        let (at_from, at_to) = head_ends(layer.style.arrow.as_deref());
        if !(at_from || at_to) {
            return;
        }
        let Some(lay) = layer.layout.as_ref() else { return };
        let node = |col: &str| -> f64 {
            df.str_col(col)
                .and_then(|c| c.get(row))
                .and_then(|n| radii.get(n))
                .map_or(0.0, |r| r + super::HEAD_GAP)
        };
        let ends = [(at_to, route, b, node(&lay.to)), (at_from, route.reversed(), a, node(&lay.from))];
        for (wanted, course, center, pull) in ends {
            if !wanted {
                continue;
            }
            let Some((from, tip)) = course.head_at_end(center, pull) else { continue };
            if let Some(tri) = super::head_points(from, tip, width) {
                writeln!(svg,
                    r#"    <polygon points="{tri}" fill="{stroke}" fill-opacity="{opacity:.3}" stroke="none"/>"#
                ).unwrap();
            }
        }
    }

    /// One resolved stroke per row: its color, its opacity, its dash and its width.
    #[allow(clippy::type_complexity)]
    fn edge_strokes(
        &self,
        layer: &Layer,
        df: &DataFrame,
        whole: &Whole<'_>,
        color_map: &HashMap<String, String>,
    ) -> Vec<(String, f64, &'static str, f64)> {
        let st = &layer.style;
        let hue_col = layer.encodings.get(&Channel::Color)
            .and_then(|def| df.str_col(&def.field));
        let each = super::StrokeRows::resolve(layer, df, whole, EDGE_WIDTH, OPACITY_DEFAULT);
        // A mapped dash, read as `line` reads it: the category's index in the
        // column's order picks one of the five, and the legend decodes the same
        // order. It was grammar the engine did not draw, refused as Unsupported
        // after the dash-recycling note had already been printed for it.
        let dashes = PatternMap::resolve(layer, df, whole);
        let set_dash = pattern_dasharray(st.pattern.as_deref());
        let n = df.len();
        let mut paint = Vec::with_capacity(n);
        for r in 0..n {
            let stroke = hue_col
                .and_then(|c| c.get(r))
                .and_then(|v| color_map.get(v))
                .map(|s| s.as_str())
                .or(st.color.as_deref())
                .unwrap_or(PALETTE_GOG[0]);
            let dash = match &dashes {
                Some(pm) => pattern_dasharray(Some(pm.dash(pm.cat_at(r)))),
                None => set_dash,
            };
            paint.push((esc(stroke), each.opacity(r), dash, each.width(r)));
        }
        paint
    }

    /// The flat form: one `<line>` per row between the layout's two endpoints.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_edge(
        &self,
        svg: &mut String,
        layer: &Layer,
        df: &DataFrame,
        whole: &Whole<'_>,
        l: &Layout,
        xs: (f64, f64),
        ys: (f64, f64),
        color_map: &HashMap<String, String>,
        clip: &str,
        _scene: Option<&Scene>,
        radii: &HashMap<String, f64>,
    ) {
        let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
            df.float_col(LAYOUT_X), df.float_col(LAYOUT_Y),
            df.float_col(EDGE_X), df.float_col(EDGE_Y),
        ) else {
            return;
        };
        let paint = self.edge_strokes(layer, df, whole, color_map);
        let ends: Vec<(Pt, Pt)> = (0..x0.len()).map(|r| (
            (l.map_x(x0[r], xs.0, xs.1), l.map_y(y0[r], ys.0, ys.1)),
            (l.map_x(x1[r], xs.0, xs.1), l.map_y(y1[r], ys.0, ys.1)),
        )).collect();
        let widths: Vec<f64> = paint.iter().map(|p| p.3).collect();
        let courses = routes(layer, df, &ends, &widths);
        writeln!(svg, r#"  <g clip-path="url(#{clip})">"#).unwrap();
        for (r, &(a, b)) in ends.iter().enumerate() {
            let (stroke, opacity, dash, width) = &paint[r];
            svg.push_str(&courses[r].svg(stroke, *width, *opacity, dash));
            self.write_heads(svg, layer, df, r, courses[r], a, b, stroke, *opacity, *width, radii);
        }
        writeln!(svg, "  </g>").unwrap();
    }

    /// The cube form: both endpoints projected, every stroke depth-sorted by
    /// its midpoint so nearer edges paint over farther ones — the painter's
    /// rule the cube already lives by, per stroke because a segment has one
    /// usable depth where a route has many.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_edge_3d(
        &self,
        svg: &mut String,
        layer: &Layer,
        df: &DataFrame,
        whole: &Whole<'_>,
        xs: (f64, f64),
        ys: (f64, f64),
        zs: (f64, f64),
        color_map: &HashMap<String, String>,
        clip: &str,
        scene: &Scene,
        radii: &HashMap<String, f64>,
    ) {
        let (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1), Some(z1)) = (
            df.float_col(LAYOUT_X), df.float_col(LAYOUT_Y), df.float_col(LAYOUT_Z),
            df.float_col(EDGE_X), df.float_col(EDGE_Y), df.float_col(EDGE_Z),
        ) else {
            return;
        };
        let paint = self.edge_strokes(layer, df, whole, color_map);
        let projected: Vec<_> = (0..x0.len()).map(|r| (
            scene.to_screen(unit_norm(x0[r], xs), unit_norm(y0[r], ys), unit_norm(z0[r], zs)),
            scene.to_screen(unit_norm(x1[r], xs), unit_norm(y1[r], ys), unit_norm(z1[r], zs)),
        )).collect();
        let ends: Vec<(Pt, Pt)> = projected.iter().map(|(a, b)| ((a.x, a.y), (b.x, b.y))).collect();
        let widths: Vec<f64> = paint.iter().map(|p| p.3).collect();
        // The slots are taken on the page, after the projection, so a pair is
        // drawn apart at whatever angle the cube is turned to.
        let courses = routes(layer, df, &ends, &widths);
        let mut pieces: Vec<(f64, String)> = Vec::with_capacity(x0.len());
        for (r, (a, b)) in projected.iter().enumerate() {
            let (stroke, opacity, dash, width) = &paint[r];
            // The heads ride with their stroke in the depth sort, so a nearer
            // edge covers a farther edge's head as it covers its stroke.
            let mut piece = courses[r].svg(stroke, *width, *opacity, dash);
            self.write_heads(&mut piece, layer, df, r, courses[r], ends[r].0, ends[r].1, stroke,
                             *opacity, *width, radii);
            pieces.push(((a.depth + b.depth) / 2.0, piece));
        }
        // Far to near; ties break on the emit index the sort preserves.
        pieces.sort_by(|p, q| q.0.partial_cmp(&p.0).unwrap_or(std::cmp::Ordering::Equal));
        writeln!(svg, r#"  <g clip-path="url(#{clip})">"#).unwrap();
        for (_, piece) in pieces {
            svg.push_str(&piece);
        }
        writeln!(svg, "  </g>").unwrap();
    }
}
