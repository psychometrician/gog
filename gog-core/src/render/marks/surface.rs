//! The `surface` mark — a sheet through the samples, and the last mark in the
//! kernel to gain a renderer (2026-07-26, spec §15).
//!
//! **A surface is a mesh of faces between its rows, where a 3-D `bar` stands a
//! column on a cell.** That one difference is the whole file. A bar reads two pairs
//! of footprint edges off the table and turns them into a solid; a surface reads its
//! rows as *nodes* and draws the quads between adjacent ones, so what it needs from
//! the data is not an extent but an **adjacency** — which `data::Lattice` recovers
//! from the two position columns rather than asking anyone to declare.
//!
//! Everything else it inherits. The projector, the depth sort and the per-face
//! shading are `bar.rs`'s, one geometry over: a bar's six faces have three distinct
//! normals and get three shades, a surface's have a continuum and get a continuum.
use std::collections::HashMap;
use std::fmt::Write;
use crate::data::{DataFrame, Lattice};
use crate::ir::{Channel, Layer};
use crate::render::encode::opacity_at;
use crate::render::palette::{ramp_at, shade, PALETTE_GOG};
use crate::render::project;
use crate::render::svg::{unit_norm, SvgRenderer};
use crate::render::text::esc;
use crate::scale;
use crate::render::Whole;

/// How dark a vertical face gets, with a level one left alone.
///
/// **Shaded by slope, which is a property of the surface and not of the camera** —
/// the invariant `palette::shade` was written for, generalized from three normals to
/// a continuum. A light fixed in screen space would re-shade the mesh as
/// `space(turn = )` swung it, so the same sheet would change color when the reader
/// turned it; keyed to the face's own tilt, turning the cube rearranges the faces and
/// leaves every shade alone.
///
/// The value is the 3-D bar's side-face shade, so a cliff on a sheet and the side of
/// a column read the same, and a plateau matches a bar's top at `0.00`.
const SLOPE_DIM: f64 = 0.30;

/// The seam hairline a face carries when no `border_color` overrides it, in px.
/// Antialiasing leaves a pale gap between two abutting polygons; the same job the
/// 3-D bar does between its own faces, with the opposite sign to the histogram's
/// separator (there the bars must be parted, here the faces must not be).
const SEAM: f64 = 0.5;

/// One face of the sheet, in the unit cube, with the depth it sorts by and the shade
/// its slope earns.
///
/// At module scope because **both floors produce one** — a lid over a cut cell and a
/// quad between four nodes are the same thing by the time they are painted, and two
/// paint loops would be two chances to disagree about the ramp, the seam or the sort.
struct Face {
    /// Projected corners, counter-clockwise seen from above.
    pts: [project::Screen; 4],
    depth: f64,
    /// The table row whose value the face takes — for a lid its own cell, for a
    /// mesh quad the corner at the lattice crossing `(i, j)` that names it. Still the
    /// whole answer for a **categorical** color, which cannot be averaged: a face
    /// belongs to one series or another, never to the mean of two.
    row: usize,
    /// The four rows a **mesh quad** spans, when the face's value is not simply its
    /// row's. `None` for a lid and a riser, each of which owns exactly one cell's
    /// number; `Some(the four corners)` for a quad, which owns none of them.
    ///
    /// Held as the rows rather than as one averaged number so that **every** measured
    /// channel reads the same face the same way. `color` and `opacity` both want the
    /// field at the face's center, and each reads a different column to find it; a
    /// mean stored here would have served whichever channel was written first and left
    /// the other to invent its own reading, which is the per-mark exception one level
    /// down. `face_value` is the one place the question is answered.
    corners: Option<[usize; 4]>,
    dim: f64,
}

/// A measured channel's value for one face: the field at the face's center.
///
/// **A quad takes the mean of its four corners**, because the face interpolates
/// bilinearly between them and a bilinear patch at its center is exactly their mean.
/// So a ramp and the height agree at every face's center, which is the whole of what
/// "the height, said twice" claims. Reading one named corner instead was off by half a
/// cell everywhere, and *discarded data*: a face is named by its low corner, so on an
/// `nx` by `ny` lattice the last row and the last column were read by nothing at all —
/// four congruent faces given three values, a difference the data did not have.
///
/// A lid and a riser have no such question. Each owns exactly one cell's number, so
/// each reads its own row.
fn face_value(f: &Face, vals: &[f64]) -> f64 {
    let Some(corners) = f.corners else {
        return vals.get(f.row).copied().unwrap_or(f64::NAN);
    };
    let (mut sum, mut k) = (0.0, 0.0);
    for &r in corners.iter() {
        if let Some(v) = vals.get(r).copied().filter(|v| v.is_finite()) {
            sum += v;
            k += 1.0;
        }
    }
    if k > 0.0 { sum / k } else { f64::NAN }
}

/// Everything a face needs to choose its fill, gathered once so the paint loop can be
/// shared without a nine-argument signature.
struct Paint<'a> {
    labels: Option<&'a [String]>,
    vals: Option<&'a [f64]>,
    scale: scale::ChannelScale,
    map: &'a HashMap<String, String>,
    ramp: &'a [String],
    default_color: &'a str,
    /// The `opacity` column, when one is mapped — read per face exactly as the ramp is.
    fade: Option<&'a [f64]>,
    fade_scale: scale::ChannelScale,
    /// What every face takes when no column is mapped: `style(opacity = )`, or opaque.
    opacity: f64,
    mesh_color: Option<&'a str>,
    mesh_width: f64,
}

/// Sort the sheet back to front and write it.
///
/// **No back-face culling, unlike the bar**, and the reason is that a sheet is not a
/// solid: a box is convex so a face turned away from the camera is hidden by one facing
/// it and drawing it is wasted bytes, while a surface has an underside a reader is
/// entitled to see from below (`space(tilt = -20)`). Painter's order is then exact
/// rather than approximate — neither a height field over a lattice nor a floor of
/// disjoint footprints has cyclic overlap to break a sort.
fn paint_faces(svg: &mut String, faces: &mut [Face], clip: &str, p: &Paint) {
    faces.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));

    let mesh_width = p.mesh_width;
    writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
    for f in faces.iter() {
        let ramped: String;
        let color: &str = if let Some(labels) = p.labels {
            let lbl = labels.get(f.row).map(String::as_str).unwrap_or("");
            p.map.get(lbl).map(String::as_str).unwrap_or(p.default_color)
        } else if let Some(vals) = p.vals {
            // **The ramp lands per face**, which is what a mesh can do and a region
            // cannot: an `area` has one interior and would need a gradient fill, a face
            // is already small enough to hold one value (spec §15).
            //
            // *Which* one value is `face_value`'s question, and the answer is the
            // face's own center rather than a corner it happens to be named after.
            let frac = p.scale.fraction(face_value(f, vals));
            ramped = ramp_at(&p.ramp.iter().map(String::as_str).collect::<Vec<_>>(), frac);
            &ramped
        } else {
            p.default_color
        };
        // **A mapped opacity reads the same face the ramp does** — one column over, and
        // through `face_value` for the same reason. The sheet then fades where its
        // evidence thins, and the depth sort above is what makes that legible: faces
        // are painted back to front, so a translucent near face composites over the far
        // ones already down, which is what a reader means by seeing through it.
        let o = match p.fade {
            Some(vals) => opacity_at(p.fade_scale.fraction(face_value(f, vals))),
            None => p.opacity,
        };
        let fill = shade(color, f.dim);
        let stroke = p.mesh_color.unwrap_or(&fill);
        let d: String = f.pts.iter().enumerate()
            .map(|(k, s)| format!("{}{:.2},{:.2}", if k == 0 { "M" } else { "L" }, s.x, s.y))
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(svg,
            r#"    <path d="{d} Z" fill="{fill}" fill-opacity="{o:.3}" stroke="{stroke}" stroke-width="{mesh_width}"/>"#
        ).unwrap();
    }
    writeln!(svg, "  </g>").unwrap();
}

/// A face's fill and its opacity, read as [`paint_faces`] reads them.
fn fill_of(p: &Paint, row: usize, value: f64) -> String {
    if let Some(labels) = p.labels {
        let lbl = labels.get(row).map(String::as_str).unwrap_or("");
        return p.map.get(lbl).cloned().unwrap_or_else(|| p.default_color.to_string());
    }
    if p.vals.is_some() {
        let frac = p.scale.fraction(value);
        return ramp_at(&p.ramp.iter().map(String::as_str).collect::<Vec<_>>(), frac);
    }
    p.default_color.to_string()
}

/// The rings of a raised-band reading and the order to raise them in.
///
/// `runs` holds one ring per run of a ring id **within one group** (a split restarts
/// the numbering, so the group is what keeps two groups' rings apart). `steps` holds
/// every `(level, level below, group)`, ascending by level: each group stands on its
/// own ladder, so a wall drops to the level below it in its own estimate, `None` for
/// its lowest (ruled 2026-12-11, when a category began to split the estimate). One
/// group reads exactly as the whole frame did.
struct Terraces {
    runs: Vec<(usize, Vec<(f64, f64)>)>,
    steps: Vec<(f64, Option<f64>, usize)>,
}

fn terraces(
    (x, y, rings, levels): (&[f64], &[f64], &[f64], &[f64]),
    groups: &[usize],
    open_loops: bool,
) -> Terraces {
    let n = x.len().min(y.len()).min(rings.len()).min(levels.len());
    let group_at = |r: usize| groups.get(r).copied().unwrap_or(0);
    let mut runs: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
    let mut start = 0;
    for i in 1..=n {
        if i < n && rings[i] == rings[start] && group_at(i) == group_at(start) { continue; }
        let mut pts: Vec<(f64, f64)> = (start..i)
            .map(|r| (x[r], y[r]))
            .filter(|(a, b)| a.is_finite() && b.is_finite())
            .collect();
        // A closed ring repeats its first vertex; the globe's cut walks it as a loop.
        if open_loops && pts.len() > 1 && pts.first() == pts.last() { pts.pop(); }
        if pts.len() >= 3 && levels[start].is_finite() {
            runs.push((start, pts));
        }
        start = i;
    }
    let mut ladders: HashMap<usize, Vec<f64>> = HashMap::new();
    for (r, _) in &runs {
        ladders.entry(group_at(*r)).or_default().push(levels[*r]);
    }
    let mut steps: Vec<(f64, Option<f64>, usize)> = Vec::new();
    for (g, cuts) in ladders.iter_mut() {
        cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        cuts.dedup();
        for (k, &cut) in cuts.iter().enumerate() {
            steps.push((cut, k.checked_sub(1).map(|j| cuts[j]), *g));
        }
    }
    steps.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.2.cmp(&b.2)));
    Terraces { runs, steps }
}

/// **The raised bands** (ruled 2026-12-06): `surface * density(levels = )` in the
/// cube. The rows are the traced contours, one run per ring, each carrying the level
/// it was cut at, exactly what `zone` fills and `path` strokes. Each level's rings
/// bound one flat terrace at that height, and a wall stands on every contour from
/// the level below (the floor, for the lowest) up to its own. So every edge of the
/// mountain is a contour, and the steps are the bands.
///
/// **Painted level by level, walls before their terrace.** A stack of nested flat
/// terraces seen from above has no cyclic overlap: a terrace hides only what is
/// lower than it, so ascending order is exact, and inside one level a wall is either
/// in front of its terrace (drawn first, and below it on the page) or behind it and
/// covered by it. Seen from below the order reverses. Walls of one level are sorted
/// back to front among themselves, for two peaks that reach the same level.
fn paint_terraces(
    svg: &mut String,
    (x, y, rings, levels): (&[f64], &[f64], &[f64], &[f64]),
    groups: &[usize],
    (xs, ys, zs): ((f64, f64), (f64, f64), (f64, f64)),
    clip: &str, scene: &project::Scene, p: &Paint,
) {
    // One run of a ring id is one ring, as `zone` reads them.
    let Terraces { runs, steps: ladder } = terraces((x, y, rings, levels), groups, false);
    let group_at = |r: usize| groups.get(r).copied().unwrap_or(0);
    let floor = crate::render::clamp_in(0.0, zs);
    let at = |a: f64, b: f64, z: f64| scene.to_screen(unit_norm(a, xs), unit_norm(b, ys), unit_norm(z, zs));
    let point = |s: project::Screen| format!("{:.2},{:.2}", s.x, s.y);
    let w = p.mesh_width;

    let mut steps: Vec<Vec<String>> = Vec::new();
    for &(cut, below, g) in &ladder {
        let below = below.unwrap_or(floor);
        let mut walls: Vec<(f64, String)> = Vec::new();
        let mut top = String::new();
        let mut top_fill = None;
        for (row, pts) in runs.iter().filter(|(r, _)| levels[*r] == cut && group_at(*r) == g) {
            let fill = fill_of(p, *row, cut);
            let side = shade(&fill, SLOPE_DIM);
            let side_stroke = p.mesh_color.map(str::to_string).unwrap_or_else(|| side.clone());
            // A closed ring repeats its first vertex last, so its last wall closes it.
            for pair in pts.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let q = [at(a.0, a.1, below), at(b.0, b.1, below), at(b.0, b.1, cut), at(a.0, a.1, cut)];
                if q.iter().any(|s| !s.x.is_finite() || !s.y.is_finite()) { continue; }
                let depth = q.iter().map(|s| s.depth).sum::<f64>() / 4.0;
                walls.push((depth, format!(
                    r#"    <path d="M{} L{} L{} L{} Z" fill="{side}" fill-opacity="{o:.3}" stroke="{side_stroke}" stroke-width="{w}"/>"#,
                    point(q[0]), point(q[1]), point(q[2]), point(q[3]), o = p.opacity,
                )));
            }
            let d: Vec<String> = pts.iter().enumerate()
                .map(|(i, &(a, b))| format!("{}{}", if i == 0 { "M" } else { "L" }, point(at(a, b, cut))))
                .collect();
            top.push_str(&d.join(" "));
            top.push_str(" Z ");
            top_fill.get_or_insert(fill);
        }
        walls.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut step: Vec<String> = walls.into_iter().map(|(_, s)| s).collect();
        if let Some(fill) = top_fill {
            let stroke = p.mesh_color.map(str::to_string).unwrap_or_else(|| fill.clone());
            step.push(format!(
                r#"    <path d="{}" fill-rule="evenodd" fill="{fill}" fill-opacity="{o:.3}" stroke="{stroke}" stroke-width="{w}" stroke-linejoin="round"/>"#,
                top.trim_end(), o = p.opacity,
            ));
        }
        steps.push(step);
    }
    if scene.from_below() {
        steps.reverse();
        for s in steps.iter_mut() { s.reverse(); }
    }
    writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
    for line in steps.iter().flatten() {
        writeln!(svg, "{line}").unwrap();
    }
    writeln!(svg, "  </g>").unwrap();
}

/// One ring cut to the facing hemisphere, as `(lon, lat)` vertices, each marked
/// `true` when the edge leaving it runs along the horizon rather than along the
/// contour. A raised band that crosses the horizon is drawn up to it; a wall stands
/// only on the contour's own edges, never on the cut.
fn facing_part(g: &crate::render::globe::Globe, ring: &[(f64, f64)]) -> Vec<((f64, f64), bool)> {
    let w = |p: (f64, f64)| g.lifted(p.0, p.1, 1.0).2;
    if ring.iter().all(|&p| w(p) >= 0.0) {
        return ring.iter().map(|&p| (p, false)).collect();
    }
    let n = ring.len();
    let mut out: Vec<((f64, f64), bool)> = Vec::new();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let (wa, wb) = (w(a), w(b));
        let cross = |t: f64| (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
        match (wa >= 0.0, wb >= 0.0) {
            (true, true) => out.push((a, false)),
            // Leaving the facing side: the edge from the crossing runs along the
            // horizon until the ring comes back.
            (true, false) => {
                out.push((a, false));
                out.push((cross(wa / (wa - wb)), true));
            }
            (false, true) => out.push((cross(wa / (wa - wb)), false)),
            (false, false) => {}
        }
    }
    out
}

/// **The raised bands on a globe** (ruled 2026-12-06): the cube's terraces, with the
/// height along the radius as a spike's is. A band at level `v` stands at `1 + h`
/// sphere radii, `h` the spike's own fraction of the ceiling, so a band and a spike
/// of the same value reach the same height. Painted as in the cube, level by level
/// with each level's walls before its terrace: seen from outside, a terrace hides
/// only what is lower than it. Only the facing hemisphere is drawn.
fn paint_terraces_globe(
    svg: &mut String,
    (x, y, rings, levels): (&[f64], &[f64], &[f64], &[f64]),
    top: f64,
    groups: &[usize],
    clip: &str, g: &crate::render::globe::Globe, p: &Paint,
) {
    let Terraces { runs, steps: ladder } = terraces((x, y, rings, levels), groups, true);
    let group_at = |r: usize| groups.get(r).copied().unwrap_or(0);
    let rho = |v: f64| 1.0 + crate::render::globe::SPIKE_MAX
        * if top > 0.0 { (v / top).clamp(0.0, 1.0) } else { 0.0 };
    let w_px = p.mesh_width;

    writeln!(svg, r##"  <g clip-path="url(#{clip})">"##).unwrap();
    for &(cut, below, group) in &ladder {
        let (lo, hi) = (below.map_or(1.0, rho), rho(cut));
        let mut walls: Vec<(f64, String)> = Vec::new();
        let mut top_d = String::new();
        let mut top_fill = None;
        for (row, pts) in runs.iter().filter(|(r, _)| levels[*r] == cut && group_at(*r) == group) {
            let part = facing_part(g, pts);
            if part.len() < 3 { continue; }
            let fill = fill_of(p, *row, cut);
            let side = shade(&fill, SLOPE_DIM);
            let side_stroke = p.mesh_color.map(str::to_string).unwrap_or_else(|| side.clone());
            let m = part.len();
            for i in 0..m {
                let ((a, along), (b, _)) = (part[i], part[(i + 1) % m]);
                if along { continue; }
                let (ax0, ay0, wa) = g.lifted(a.0, a.1, lo);
                let (bx0, by0, wb) = g.lifted(b.0, b.1, lo);
                let (bx1, by1, _) = g.lifted(b.0, b.1, hi);
                let (ax1, ay1, _) = g.lifted(a.0, a.1, hi);
                walls.push(((wa + wb) / 2.0, format!(
                    r#"    <path d="M{ax0:.2},{ay0:.2} L{bx0:.2},{by0:.2} L{bx1:.2},{by1:.2} L{ax1:.2},{ay1:.2} Z" fill="{side}" fill-opacity="{o:.3}" stroke="{side_stroke}" stroke-width="{w_px}"/>"#,
                    o = p.opacity,
                )));
            }
            let d: Vec<String> = part.iter().enumerate().map(|(i, &((a, b), _))| {
                let (sx, sy, _) = g.lifted(a, b, hi);
                format!("{}{sx:.2},{sy:.2}", if i == 0 { "M" } else { "L" })
            }).collect();
            top_d.push_str(&d.join(" "));
            top_d.push_str(" Z ");
            top_fill.get_or_insert(fill);
        }
        // Farther first: a smaller `w` is nearer the horizon.
        walls.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, line) in walls { writeln!(svg, "{line}").unwrap(); }
        if let Some(fill) = top_fill {
            let stroke = p.mesh_color.map(str::to_string).unwrap_or_else(|| fill.clone());
            writeln!(svg,
                r#"    <path d="{}" fill-rule="evenodd" fill="{fill}" fill-opacity="{o:.3}" stroke="{stroke}" stroke-width="{w_px}" stroke-linejoin="round"/>"#,
                top_d.trim_end(), o = p.opacity,
            ).unwrap();
        }
    }
    writeln!(svg, "  </g>").unwrap();
}

impl SvgRenderer {
    /// The raised bands on a globe: [`paint_terraces_globe`], with the fill read as
    /// the cube's terraces read it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_surface_globe(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        x_field: &str, y_field: &str, zs: (f64, f64),
        color_map: &HashMap<String, String>, ramp: &[String], clip: &str,
        g: &crate::render::globe::Globe,
    ) {
        let (Some(x_col), Some(y_col), Some(rings), Some(levels)) = (
            df.float_col(x_field), df.float_col(y_field),
            df.float_col(crate::transform::FIELD_RING), df.float_col(crate::transform::FIELD_LEVEL),
        ) else { return };
        let levels = &*super::placed(df, levels.as_slice().into());
        let mapped = layer.encodings.contains_key(&Channel::Color);
        let color_labels = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));
        let st = &layer.style;
        let default_color = super::set_color(layer).unwrap_or_else(|| PALETTE_GOG[0].to_string());
        let mesh_color = st.border_color.as_deref().map(esc);
        let paint = Paint {
            labels: color_labels.map(|c| &c[..]),
            vals: match mapped {
                false if crate::legality::one_ink(layer) => None,
                false => Some(levels),
                true => layer.encodings.get(&Channel::Color).and_then(|c| df.measured_col(&c.field)).map(|c| &c[..]),
            },
            scale: match mapped {
                false => whole.scale(&Channel::Color, crate::transform::FIELD_LEVEL, None),
                true => whole.channel_scale(layer, &Channel::Color),
            },
            map: color_map,
            ramp,
            default_color: &default_color,
            fade: None,
            fade_scale: scale::ChannelScale::unbound(),
            opacity: st.opacity.unwrap_or(1.0),
            mesh_color: mesh_color.as_deref(),
            mesh_width: st.border_size.unwrap_or(SEAM),
        };
        paint_terraces_globe(svg, (x_col, y_col, rings, levels), zs.1.max(zs.0),
            &super::split_index(layer, df), clip, g, &paint);
    }

    // -----------------------------------------------------------------------
    // Mark: surface — the sheet, in `space`
    // -----------------------------------------------------------------------

    /// The mesh, projected and painted back to front.
    ///
    /// Takes no `Layout`: like `write_bars_3d`, every number it reads is in data
    /// units and the projector turns them into pixels. It takes no `polar` either —
    /// a surface draws in exactly one space (`mark_draws_in_space`), which makes it
    /// the only mark writer with no second coordinate to carry.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write_surface(
        &self, svg: &mut String, layer: &Layer, df: &DataFrame, whole: &Whole<'_>,
        xs: (f64, f64), ys: (f64, f64), zs: (f64, f64),
        x_field: &str, y_field: &str, z_field: &str,
        color_map: &HashMap<String, String>,
        ramp: &[String],
        clip: &str,
        scene: &project::Scene,
    ) {
        // The height, always numeric. The two floor positions are read differently
        // depending on which floor this layer was handed, below — but a categorical
        // one is refused in `rule_for` and never arrives either way, so `positions`
        // is not needed: there is no category to map to a slot.
        let Some(z_col) = df.float_col(z_field) else { return };
        let z_col = &*super::placed(df, z_col.as_slice().into());

        let color_labels = layer.encodings.get(&Channel::Color).and_then(|c| df.str_col(&c.field));
        // A raised band is colored by its level when no column is mapped, as the
        // same bands are on a `zone` and their contours on a `path`: the reading
        // that cut the field into levels colors by them on every mark.
        let banded = crate::legality::banded_surface(layer);
        // A set color paints every plateau that one ink (`legality::one_ink`).
        let level_color = banded && !layer.encodings.contains_key(&Channel::Color)
            && !crate::legality::one_ink(layer);
        let color_vals = match level_color {
            true => df.float_col(crate::transform::FIELD_LEVEL),
            false => layer.encodings.get(&Channel::Color).and_then(|c| df.measured_col(&c.field)),
        };
        let color_scale = match level_color {
            true => whole.scale(&Channel::Color, crate::transform::FIELD_LEVEL, None),
            false => whole.channel_scale(layer, &Channel::Color),
        };
        // The fade, read exactly as the ramp is — `bar`'s two lines, one mark over.
        let fade_vals = layer.encodings.get(&Channel::Opacity).and_then(|c| df.measured_col(&c.field));
        let fade_scale = whole.channel_scale(layer, &Channel::Opacity);
        // A `group` split colors nothing: it separates one sheet's faces from
        // another's, each sheet its own lattice (`sheets`, below), and the depth sort
        // then interleaves every face of every sheet. Two sheets therefore thread
        // through each other rather than one landing wholly in front — `path`'s
        // per-segment ruling, whose reason (an element has a near end and a far end,
        // so it cannot sort whole) is a face's reason too. Until 2026-10-13 this
        // comment said the split happened upstream and nothing did it: the one lattice
        // over every row let a second sheet overwrite the first at each crossing, so
        // `group` drew one sheet and said nothing.
        let group_keys = layer.encodings.get(&Channel::Group).and_then(|c| df.str_col(&c.field));
        let sheets = |n: usize| crate::data::split_rows(group_keys.map(|k| &k[..]), n);
        let st = &layer.style;
        let default_color = super::set_color(layer).unwrap_or_else(|| PALETTE_GOG[0].to_string());
        let o = st.opacity.unwrap_or(1.0);
        // The mesh lines, and the reading that made `border_*` worth spanning to this
        // mark (spec §4/§15): the seam hairline each face already carried, handed to
        // the caller. By default the hairline is the face's own fill, which is what
        // makes the sheet seamless; `border_size = 0` removes it and lets the pale
        // antialiasing gaps between faces show, and a `border_color` turns it into
        // visible mesh lines.
        let mesh_color = st.border_color.as_deref().map(esc);
        let mesh_width = st.border_size.unwrap_or(SEAM);

        // Every face is built before anything is written, because the whole sheet
        // sorts together.
        let paint = Paint {
            labels: color_labels.map(|c| &c[..]),
            vals: color_vals.map(|c| &c[..]),
            scale: color_scale,
            map: color_map,
            ramp,
            default_color: &default_color,
            fade: fade_vals.map(|c| &c[..]),
            fade_scale,
            opacity: o,
            mesh_color: mesh_color.as_deref(),
            mesh_width,
        };
        let mut faces: Vec<Face> = Vec::new();

        if banded {
            let (Some(x_col), Some(y_col), Some(rings)) = (
                df.float_col(x_field), df.float_col(y_field), df.float_col(crate::transform::FIELD_RING),
            ) else { return };
            paint_terraces(svg, (x_col, y_col, rings, z_col), &super::split_index(layer, df),
                (xs, ys, zs), clip, scene, &paint);
            return;
        }

        // **Which floor was this layer handed?** The one question that divides the two
        // geometries a surface draws (spec §15), and it is read off the data rather
        // than declared: a transform that *cut* the plane published the four edge
        // columns, and `cell_edges` is the same reader the three slot marks use. A bare
        // pair of numeric positions published none, so the rows are **nodes**.
        //
        // *Cut cells → a lid each.* A cut cell asserts one value across its whole
        // extent and nothing beyond it, so the honest geometry is flat across the cell
        // with a step at the boundary. The lid is exactly the top face of the 3-D
        // `bar` that would stand on the same cell — which is why it takes that face's
        // `0.00` shade and, below, that mark's footprint sort.
        //
        // *Nodes → the mesh between them.* The founding reading: a face spans each
        // block of four adjacent samples and asserts every value between them.
        let cut = super::cell_edges(
            df, (crate::transform::CELL_START, crate::transform::CELL_END), x_field, None, 1.0, 1.0,
        )
        .zip(super::cell_edges(
            df, (crate::transform::CELL_LOWER, crate::transform::CELL_UPPER), y_field, None, 1.0, 1.0,
        ));

        if let Some(((x0s, x1s), (y0s, y1s))) = cut {
            // The floor the footprints are sorted at. Any constant z would order them
            // the same — that is what makes it a *floor* sort — and this is the one
            // `write_bars_3d` uses, so a terraced sheet and the histogram of the same
            // table occlude in the same order.
            let base = unit_norm(crate::render::clamp_in(0.0, zs), zs);
            let n = z_col.len().min(x0s.len()).min(y0s.len());
            // **Sorted by footprint, not by a face's own depth** (spec §15). A lid
            // floats at its cell's height, so its own mean depth would let a tall far
            // cell claim to be nearer than a short near one — the error the 3-D bar's
            // rule exists to prevent, and a lid inherits it because a lid *is* that
            // bar's top. Reading the depth at the floor is `floor_order` expressed as a
            // key, so the shared sort does the work for both floors at once.
            let foot = |x: f64, y: f64| {
                scene.to_screen(unit_norm(x, xs), unit_norm(y, ys), base).depth
            };
            let quad = |c: [(f64, f64, f64); 4]| -> Option<[project::Screen; 4]> {
                let n: Vec<_> = c.iter()
                    .map(|&(a, b, d)| (unit_norm(a, xs), unit_norm(b, ys), unit_norm(d, zs)))
                    .collect();
                n.iter().all(|t| t.0.is_finite() && t.1.is_finite() && t.2.is_finite()).then(|| {
                    [
                        scene.to_screen(n[0].0, n[0].1, n[0].2),
                        scene.to_screen(n[1].0, n[1].1, n[1].2),
                        scene.to_screen(n[2].0, n[2].1, n[2].2),
                        scene.to_screen(n[3].0, n[3].1, n[3].2),
                    ]
                })
            };

            // The lids: one per cell, counter-clockwise seen from above, which is
            // `write_solid`'s top face corner for corner — one shape described once.
            for i in 0..n {
                let (z, x0, x1, y0, y1) = (z_col[i], x0s[i], x1s[i], y0s[i], y1s[i]);
                let Some(pts) = quad([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]) else {
                    continue;
                };
                faces.push(Face {
                    pts,
                    depth: foot((x0 + x1) / 2.0, (y0 + y1) / 2.0),
                    row: i,
                    // A lid *is* its cell, so the row's own number is exact and there
                    // is nothing to average — the cut floor never had the mesh's
                    // problem, because a cut cell owns a value where a quad only spans
                    // four of them.
                    corners: None,
                    // A lid is level by construction, so it takes the color undimmed —
                    // `SLOPE_DIM * (1 - 1)`, the plateau end of the same continuum a
                    // sloped face samples further along.
                    dim: 0.0,
                });
            }

            // **The risers, and without them this is not a sheet.** Lids alone are
            // disconnected tiles floating at their own heights: the eye gets confetti
            // rather than relief, and the claim this whole geometry rests on — that a
            // cut floor tiles without gaps — would be true only in plan view. The riser
            // is the face of the *step*, and it stands on the boundary line two cells
            // share, which has zero width and so asserts nothing about any area. It is
            // exactly what a jump discontinuity looks like.
            //
            // *Why this is still not the bar's wall.* A riser spans the **difference**
            // between two neighbors, where a column spans the whole way from the
            // baseline. On a smooth field the steps are small, so the sheet reads from
            // any angle the reader turns it to — which is the entire reason a terraced
            // surface beats a 3-D histogram for a field that varies gently.
            //
            // Cells are indexed by their lower corner, so the same `Lattice` that
            // recovers a node mesh recovers the cell grid — neighbors are lattice
            // neighbors, and a missing cell simply has none.
            for rows in sheets(n) {
                let Some(grid) = Lattice::of_rows(&x0s[..n], &y0s[..n], &rows) else { continue };
                let (nx, ny) = (grid.xs.len(), grid.ys.len());
                // Each shared edge is visited **once**, from the cell on its low side,
                // so a riser is never drawn twice into the same plane.
                for j in 0..ny {
                    for i in 0..nx {
                        let Some(a) = grid.at(i, j) else { continue };
                        if a >= n { continue; }
                        for (di, dj) in [(1usize, 0usize), (0, 1)] {
                            let (Some(ii), Some(jj)) = (i.checked_add(di), j.checked_add(dj))
                            else { continue };
                            if ii >= nx || jj >= ny { continue }
                            let Some(b) = grid.at(ii, jj) else { continue };
                            if b >= n { continue; }
                            let (za, zb) = (z_col[a], z_col[b]);
                            let (lo, hi) = (za.min(zb), za.max(zb));
                            if !(hi - lo).is_finite() || (hi - lo).abs() < 1e-12 { continue }
                            // The taller neighbor owns the face, exactly as a bar owns
                            // its own side wall — so `color` follows the plateau the
                            // step descends *from*, and a cutoff split colors the riser
                            // with the cell a reader reads it as belonging to.
                            let owner = if za >= zb { a } else { b };
                            let (pts, cx, cy) = if dj == 0 {
                                let xb = x1s[a];
                                (quad([(xb, y0s[a], lo), (xb, y1s[a], lo),
                                       (xb, y1s[a], hi), (xb, y0s[a], hi)]),
                                 xb, (y0s[a] + y1s[a]) / 2.0)
                            } else {
                                let yb = y1s[a];
                                (quad([(x0s[a], yb, lo), (x1s[a], yb, lo),
                                       (x1s[a], yb, hi), (x0s[a], yb, hi)]),
                                 (x0s[a] + x1s[a]) / 2.0, yb)
                            };
                            let Some(pts) = pts else { continue };
                            faces.push(Face {
                                pts,
                                depth: foot(cx, cy),
                                row: owner,
                                // The taller neighbor's own value, deliberately, for
                                // the reason just above: a riser is the step's face and
                                // belongs to the plateau it descends from. Averaging
                                // the two would paint it a height neither cell has.
                                corners: None,
                                // Vertical, so the far end of the same continuum the
                                // lid sits at zero of — a bar's side-face shade.
                                dim: SLOPE_DIM,
                            });
                        }
                    }
                }
            }
            paint_faces(svg, &mut faces, clip, &paint);
            return;
        }

        let (Some(x_col), Some(y_col)) = (df.float_col(x_field), df.float_col(y_field)) else {
            return;
        };
        let node = |r: usize| -> Option<(f64, f64, f64)> {
            let (nx, ny, nz) = (
                unit_norm(*x_col.get(r)?, xs),
                unit_norm(*y_col.get(r)?, ys),
                unit_norm(*z_col.get(r)?, zs),
            );
            (nx.is_finite() && ny.is_finite() && nz.is_finite()).then_some((nx, ny, nz))
        };

        let lattices: Vec<Lattice> = sheets(x_col.len().min(y_col.len())).iter()
            .filter_map(|rows| Lattice::of_rows(x_col, y_col, rows))
            .collect();
        for corners in lattices.iter().flat_map(Lattice::faces) {
            // A corner a log scale cannot place leaves the face undrawable. Dropping
            // the face rather than the sheet is the same choice `write_points` makes
            // per glyph, and `warn_unplaceable` reports the values once.
            let Some(n) = corners.iter().map(|&r| node(r)).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let pts = [
                scene.to_screen(n[0].0, n[0].1, n[0].2),
                scene.to_screen(n[1].0, n[1].1, n[1].2),
                scene.to_screen(n[2].0, n[2].1, n[2].2),
                scene.to_screen(n[3].0, n[3].1, n[3].2),
            ];
            // The face's normal from its two diagonals, which handles the ordinary
            // case of a quad whose four heights are not coplanar — the cross product
            // of the diagonals is the average normal, where picking one pair of edges
            // would report the tilt of one corner.
            let (d1, d2) = (
                (n[2].0 - n[0].0, n[2].1 - n[0].1, n[2].2 - n[0].2),
                (n[3].0 - n[1].0, n[3].1 - n[1].1, n[3].2 - n[1].2),
            );
            let cross = (
                d1.1 * d2.2 - d1.2 * d2.1,
                d1.2 * d2.0 - d1.0 * d2.2,
                d1.0 * d2.1 - d1.1 * d2.0,
            );
            let len = (cross.0 * cross.0 + cross.1 * cross.1 + cross.2 * cross.2).sqrt();
            // A degenerate face (zero area) has no normal; read it as level rather
            // than dividing by zero. It draws as a line and shows nothing either way.
            let level = if len > 0.0 { (cross.2 / len).abs() } else { 1.0 };
            faces.push(Face {
                pts,
                depth: pts.iter().map(|p| p.depth).sum::<f64>() / 4.0,
                row: corners[0],
                // **A measured channel is read at the face's center, which is the mean
                // of these four** — the same argument the normal above makes, one
                // attribute over: picking one pair of edges would report the tilt of one
                // corner, and picking `corners[0]` reported the *value* at one corner.
                // `face_value` carries the reading and the reason for it.
                corners: Some(corners),
                // Level face → the color itself, vertical → `SLOPE_DIM`. The
                // continuum a bar's three fixed shades are three samples of.
                dim: SLOPE_DIM * (1.0 - level),
            });
        }

        paint_faces(svg, &mut faces, clip, &paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Each group raises its terraces on its own ladder** (ruled 2026-12-11): a
    /// wall drops to the level below it in its own estimate, the floor for its
    /// lowest, never to another group's level. Read off the whole frame, `b`'s
    /// lowest wall stood on `a`'s 1.0 and `a`'s top wall on `b`'s 1.5.
    #[test]
    fn each_group_raises_its_terraces_on_its_own_ladder() {
        let tri = |c: f64| [(c, 0.0), (c + 1.0, 0.0), (c, 1.0), (c, 0.0)];
        let (mut x, mut y, mut rings, mut levels, mut groups) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        // `b`'s ring numbering restarts at 0, as a split's does.
        for (g, ladder) in [(0usize, [1.0, 2.0]), (1, [1.5, 3.0])] {
            for (id, level) in ladder.iter().enumerate() {
                for (a, b) in tri(g as f64 * 5.0) {
                    x.push(a);
                    y.push(b);
                    rings.push(id as f64);
                    levels.push(*level);
                    groups.push(g);
                }
            }
        }
        let t = terraces((&x, &y, &rings, &levels), &groups, false);
        assert_eq!(t.runs.len(), 4, "one ring per run within a group");
        assert_eq!(t.steps, vec![(1.0, None, 0), (1.5, None, 1), (2.0, Some(1.0), 0), (3.0, Some(1.5), 1)]);
        // One estimate reads as the whole frame did.
        let one = terraces((&x[..8], &y[..8], &rings[..8], &levels[..8]), &[], false);
        assert_eq!(one.steps, vec![(1.0, None, 0), (2.0, Some(1.0), 0)]);
    }
}
