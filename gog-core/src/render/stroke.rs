//! A stroke that changes along its length, cut into pieces that meet without
//! overlapping (spec §6, decided 2026-11-13).
//!
//! An SVG element strokes with one width and one opacity, so a route whose width
//! or opacity changes along it has to be drawn as several elements. Stroked
//! separately, two neighbors overlap where they meet: their caps cover the same
//! pixels, which under partial opacity paints a darker bead at every vertex. So
//! a changing stroke is drawn as **filled tiles** instead. Each segment's tile is
//! its rectangle, cut at each end by the bisector of the turn, so two neighbors
//! share that bisector as their common edge, even when their widths differ.
//! The outer side of each turn gets its half of the join, round for a slanted
//! stroke and mitered for a staircase. Nothing is painted twice.
//!
//! Pure geometry and path text, depending on nothing, like `encode.rs`. The marks
//! say which ink each segment takes and write the result.

/// A point on the page, in pixels.
pub(crate) type P = (f64, f64);

/// How a stroke's open end is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cap {
    /// A half disc past the end, as SVG's `stroke-linecap="round"`.
    Round,
    /// Square at the end point, as `stroke-linecap="butt"`.
    Butt,
}

/// How two segments meet at a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Join {
    /// As `stroke-linejoin="round"`: `line` and `path`.
    Round,
    /// As `stroke-linejoin="miter"`, bevelled past [`MITER_LIMIT`]: `step`.
    Miter,
}

/// The ends and joints of one stroke.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub(crate) start: Cap,
    pub(crate) end: Cap,
    pub(crate) join: Join,
}

/// SVG's default `stroke-miterlimit`, which is what a staircase draws under
/// today: past this ratio of miter length to width, a corner is bevelled.
pub(crate) const MITER_LIMIT: f64 = 4.0;

const EPS: f64 = 1e-9;

fn add(a: P, b: P) -> P { (a.0 + b.0, a.1 + b.1) }
fn sub(a: P, b: P) -> P { (a.0 - b.0, a.1 - b.1) }
fn mul(a: P, k: f64) -> P { (a.0 * k, a.1 * k) }
fn dot(a: P, b: P) -> f64 { a.0 * b.0 + a.1 * b.1 }
fn cross(a: P, b: P) -> f64 { a.0 * b.1 - a.1 * b.0 }
fn norm_of(a: P) -> f64 { a.0.hypot(a.1) }
/// The left normal of a direction: the direction turned a quarter turn.
fn normal(d: P) -> P { (-d.1, d.0) }

fn unit(a: P) -> Option<P> {
    let n = norm_of(a);
    (n.is_finite() && n > EPS).then(|| (a.0 / n, a.1 / n))
}

/// Twice the signed area of a polygon (the shoelace sum).
fn area2(pts: &[P]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| cross(pts[i], pts[(i + 1) % n])).sum()
}

/// Keep the part of a convex polygon where `g · (q − o) ≤ off`
/// (Sutherland–Hodgman, one plane).
fn clip(poly: &[P], g: P, o: P, off: f64) -> Vec<P> {
    let inside = |q: P| dot(g, sub(q, o)) <= off + EPS;
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ia, ib) = (inside(a), inside(b));
        if ia {
            out.push(a);
        }
        if ia != ib {
            let (fa, fb) = (dot(g, sub(a, o)) - off, dot(g, sub(b, o)) - off);
            let t = fa / (fa - fb);
            out.push(add(a, mul(sub(b, a), t)));
        }
    }
    out
}

fn fmt_p(p: P) -> String {
    format!("{:.2} {:.2}", p.0, p.1)
}

/// A closed polygon as one subpath, wound the way every piece here winds, so a
/// run written as one `<path>` paints its union once (the nonzero rule).
fn polygon(d: &mut String, pts: &[P]) {
    if pts.len() < 3 || area2(pts).abs() < EPS {
        return;
    }
    let mut ring: Vec<P> = pts.to_vec();
    if area2(&ring) < 0.0 {
        ring.reverse();
    }
    if !d.is_empty() { d.push(' '); }
    d.push_str(&format!("M {}", fmt_p(ring[0])));
    for q in &ring[1..] {
        d.push_str(&format!(" L {}", fmt_p(*q)));
    }
    d.push_str(" Z");
}

/// The circular sector at `c` from `p1` to `p2` (both at radius `r`, less than
/// half a turn apart), wound like every other piece.
fn sector(d: &mut String, c: P, p1: P, p2: P, r: f64) {
    if r <= EPS { return; }
    let (a, b) = if area2(&[c, p1, p2]) >= 0.0 { (p1, p2) } else { (p2, p1) };
    // A sliver whose two ends round to one pixel draws nothing; say nothing.
    if area2(&[c, a, b]).abs() < EPS || norm_of(sub(a, b)) < 0.01 { return; }
    if !d.is_empty() { d.push(' '); }
    d.push_str(&format!("M {} L {} A {r:.2} {r:.2} 0 0 1 {} Z", fmt_p(c), fmt_p(a), fmt_p(b)));
}

/// The half disc of radius `r` at `c`, on the side `toward` points to, written
/// as two quarter arcs through its apex so no arc flag is ever ambiguous.
fn half_disc(d: &mut String, c: P, toward: P, r: f64) {
    if r <= EPS { return; }
    let n = normal(toward);
    let (p, apex, q) = (add(c, mul(n, r)), add(c, mul(toward, r)), sub(c, mul(n, r)));
    let (a, b) = if area2(&[p, apex, q]) >= 0.0 { (p, q) } else { (q, p) };
    if !d.is_empty() { d.push(' '); }
    d.push_str(&format!("M {} A {r:.2} {r:.2} 0 0 1 {} A {r:.2} {r:.2} 0 0 1 {} Z",
        fmt_p(a), fmt_p(apex), fmt_p(b)));
}

/// How two segments meet.
#[derive(Clone, Copy, Debug)]
enum Joint {
    /// Collinear: a square cut, and nothing to fill.
    Straight,
    /// The route doubles back on itself: no cut, since nothing honest separates
    /// two segments lying on top of each other.
    Back,
    /// A turn: `m` is the normal of the dividing line (the bisector), `u` the
    /// ray of that line on the turn's outer side, `o1`/`o2` the outer normals of
    /// the incoming and outgoing segments, `cosa` the cosine of half the turn.
    Turn { m: P, u: P, o1: P, o2: P, cosa: f64 },
}

fn joint(d1: P, d2: P) -> Joint {
    let c = cross(d1, d2);
    if c.abs() < 1e-9 {
        return if dot(d1, d2) > 0.0 { Joint::Straight } else { Joint::Back };
    }
    let Some(m) = unit(add(d1, d2)) else { return Joint::Back };
    let s = -c.signum();
    let (o1, o2) = (mul(normal(d1), s), mul(normal(d2), s));
    let Some(u) = unit(add(o1, o2)) else { return Joint::Back };
    Joint::Turn { m, u, o1, o2, cosa: dot(o1, u).max(EPS) }
}

/// The outer half of a join, belonging to one of the two segments that meet at
/// `p`: from that segment's outer offset `p + o·h` to the dividing ray `u`.
/// `other` is the other segment's outer offset point, needed for a bevel.
fn join_piece(d: &mut String, join: Join, p: P, o: P, u: P, cosa: f64, h: f64, other: P) {
    let edge = add(p, mul(o, h));
    match join {
        Join::Round => sector(d, p, edge, add(p, mul(u, h)), h),
        Join::Miter => {
            if 1.0 / cosa <= MITER_LIMIT {
                polygon(d, &[p, edge, add(p, mul(u, h / cosa))]);
            } else {
                // Bevelled, as SVG does past the limit: the straight edge between
                // the two outer corners, split where the dividing ray crosses it.
                let v = sub(other, edge);
                let den = cross(v, u);
                let t = if den.abs() > EPS {
                    let lam = -cross(sub(edge, p), u) / den;
                    dot(add(sub(edge, p), mul(v, lam)), u)
                } else {
                    h * cosa
                };
                polygon(d, &[p, edge, add(p, mul(u, t.max(0.0)))]);
            }
        }
    }
}

/// Cut a stroke through `pts` into one tile per segment.
///
/// `half(k)` is segment `k`'s half-width, from `pts[k]` to `pts[k + 1]`. `seam(k)`
/// lets segment `k` reach that far past its end cut: under full opacity it covers
/// the faint antialiasing line two tiles leave where they meet as separate
/// elements, and under partial opacity it must be 0, since it would overlap.
///
/// Returns the path data of each segment's tile, `""` for a segment of no
/// length. A route whose first and last points coincide is closed: it joins at
/// that point instead of taking two caps.
pub(crate) fn tiles(pts: &[P], half: &dyn Fn(usize) -> f64, seam: &dyn Fn(usize) -> f64, look: Look) -> Vec<String> {
    let n = pts.len();
    let mut out = vec![String::new(); n.saturating_sub(1)];
    // The segments with a length, each with its index back into `pts`.
    let segs: Vec<(usize, P, P, P)> = (0..n.saturating_sub(1))
        .filter_map(|k| {
            let (a, b) = (pts[k], pts[k + 1]);
            if !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) {
                return None;
            }
            unit(sub(b, a)).map(|d| (k, a, b, d))
        })
        .collect();
    let m = segs.len();
    if m == 0 {
        // A route of one place: a dot for a round cap, nothing for a square one.
        if n >= 2 && look.start == Cap::Round && pts[0].0.is_finite() && pts[0].1.is_finite() {
            let r = half(0);
            let mut d = String::new();
            half_disc(&mut d, pts[0], (1.0, 0.0), r);
            half_disc(&mut d, pts[0], (-1.0, 0.0), r);
            out[0] = d;
        }
        return out;
    }
    let closed = m >= 3 && norm_of(sub(pts[n - 1], pts[0])) < 1e-6;
    let prev = |i: usize| if i > 0 { Some(i - 1) } else if closed { Some(m - 1) } else { None };
    let next = |i: usize| if i + 1 < m { Some(i + 1) } else if closed { Some(0) } else { None };

    for i in 0..m {
        let (k, a, b, dir) = segs[i];
        let h = half(k).max(0.0);
        if h <= EPS { continue; }
        let nrm = normal(dir);
        let into = prev(i).map(|j| joint(segs[j].3, dir));
        let onto = next(i).map(|j| joint(dir, segs[j].3));
        // A straight continuation reaches its seam by lengthening the rectangle;
        // a turn reaches it through the cut below.
        let reach = seam(k).max(0.0);
        let b_far = if matches!(onto, Some(Joint::Straight)) { add(b, mul(dir, reach)) } else { b };
        let mut poly = vec![add(a, mul(nrm, h)), add(b_far, mul(nrm, h)), sub(b_far, mul(nrm, h)), sub(a, mul(nrm, h))];
        if let Some(Joint::Turn { m: mm, .. }) = into {
            poly = clip(&poly, mul(mm, -1.0), a, 0.0);
        }
        if let Some(Joint::Turn { m: mm, .. }) = onto {
            poly = clip(&poly, mm, b, reach);
        }
        let mut d = String::new();
        polygon(&mut d, &poly);

        // The outer halves of the joins at each end.
        if let (Some(Joint::Turn { u, o1, o2, cosa, .. }), Some(j)) = (into, prev(i)) {
            let hp = half(segs[j].0).max(0.0);
            join_piece(&mut d, look.join, a, o2, u, cosa, h, add(a, mul(o1, hp)));
        }
        if let (Some(Joint::Turn { u, o1, o2, cosa, .. }), Some(j)) = (onto, next(i)) {
            let hn = half(segs[j].0).max(0.0);
            join_piece(&mut d, look.join, b, o1, u, cosa, h, add(b, mul(o2, hn)));
        }
        // A route that doubles back gets a round join's half disc past the turn.
        if matches!(onto, Some(Joint::Back)) && look.join == Join::Round {
            half_disc(&mut d, b, dir, h);
        }
        // Caps at the two open ends.
        if into.is_none() && look.start == Cap::Round {
            half_disc(&mut d, a, mul(dir, -1.0), h);
        }
        if onto.is_none() && look.end == Cap::Round {
            half_disc(&mut d, b, dir, h);
        }
        out[k] = d;
    }
    out
}

/// One "on" stretch of a dash pattern: its points along the route, and for
/// each of its segments the index of the route segment it lies on.
pub(crate) struct Dash {
    pub(crate) pts: Vec<P>,
    pub(crate) seg: Vec<usize>,
}

/// Cut a route into the stretches a dash pattern draws, by arc length.
///
/// `lengths` alternate on and off (an odd list repeats, as SVG's does), and
/// `phase` is how far into the pattern the route starts, the same reading as
/// `stroke-dashoffset`. Returns the stretches and the phase at the route's end,
/// for a route drawn in pieces to carry on from. Each stretch is then tiled with
/// the mark's own cap, which is SVG's dash rule applied at each width.
pub(crate) fn dashes(pts: &[P], lengths: &[f64], phase: f64) -> (Vec<Dash>, f64) {
    let total: f64 = pts.windows(2).map(|w| norm_of(sub(w[1], w[0]))).filter(|l| l.is_finite()).sum();
    let mut pat: Vec<f64> = lengths.iter().copied().filter(|l| l.is_finite() && *l >= 0.0).collect();
    if pat.len() % 2 == 1 {
        pat.extend(pat.clone());
    }
    let period: f64 = pat.iter().sum();
    if pat.is_empty() || period <= EPS || pts.len() < 2 {
        let whole = Dash { pts: pts.to_vec(), seg: (0..pts.len().saturating_sub(1)).collect() };
        return (vec![whole], phase + total);
    }
    // Where in the pattern the route starts.
    // `pos < period` and the pattern sums to `period`, so this ends within a cycle.
    let mut pos = phase.rem_euclid(period);
    let mut idx = 0;
    while pos >= pat[idx] {
        pos -= pat[idx];
        idx = (idx + 1) % pat.len();
    }
    let mut rem = pat[idx] - pos;
    let mut on = idx % 2 == 0;
    let mut out: Vec<Dash> = Vec::new();
    let mut cur: Option<Dash> = on.then(|| Dash { pts: vec![pts[0]], seg: Vec::new() });
    for k in 0..pts.len() - 1 {
        let (a, b) = (pts[k], pts[k + 1]);
        let len = norm_of(sub(b, a));
        if !len.is_finite() { continue; }
        let mut t = 0.0;
        while len - t > rem {
            t += rem;
            let q = add(a, mul(sub(b, a), t / len));
            if on {
                if let Some(mut dsh) = cur.take() {
                    dsh.pts.push(q);
                    dsh.seg.push(k);
                    if dsh.pts.len() >= 2 { out.push(dsh); }
                }
            } else {
                cur = Some(Dash { pts: vec![q], seg: Vec::new() });
            }
            idx = (idx + 1) % pat.len();
            on = idx % 2 == 0;
            rem = pat[idx];
        }
        rem -= len - t;
        if on {
            if let Some(dsh) = cur.as_mut() {
                dsh.pts.push(b);
                dsh.seg.push(k);
            }
        }
    }
    if let Some(dsh) = cur {
        if dsh.pts.len() >= 2 { out.push(dsh); }
    }
    (out, phase + total)
}

/// The route with `by` pixels taken off one end, where an arrowhead's base will
/// sit. A route shorter than that keeps only its first (or last) point twice.
pub(crate) fn trim(pts: &[P], at_end: bool, by: f64) -> Vec<P> {
    if pts.len() < 2 || by <= 0.0 {
        return pts.to_vec();
    }
    let mut v: Vec<P> = if at_end { pts.to_vec() } else { pts.iter().rev().copied().collect() };
    let mut left = by;
    while v.len() >= 2 {
        let (a, b) = (v[v.len() - 2], v[v.len() - 1]);
        let len = norm_of(sub(b, a));
        if len > left {
            let q = add(b, mul(sub(a, b), left / len));
            let last = v.len() - 1;
            v[last] = q;
            break;
        }
        left -= len;
        v.pop();
        if v.len() == 1 {
            v.push(v[0]);
            break;
        }
    }
    if !at_end { v.reverse(); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK_ROUND: Look = Look { start: Cap::Round, end: Cap::Round, join: Join::Round };
    const LOOK_STEP: Look = Look { start: Cap::Butt, end: Cap::Butt, join: Join::Miter };

    /// Read a tile's path data back into its pieces, each a polygon (arcs are
    /// approximated by many points), for the coverage tests below.
    fn pieces(d: &str) -> Vec<Vec<P>> {
        let mut out: Vec<Vec<P>> = Vec::new();
        let toks: Vec<&str> = d.split_whitespace().collect();
        let mut i = 0;
        let num = |s: &str| s.parse::<f64>().unwrap();
        let mut cur: Vec<P> = Vec::new();
        while i < toks.len() {
            match toks[i] {
                "M" => {
                    if cur.len() >= 3 { out.push(std::mem::take(&mut cur)); }
                    cur = vec![(num(toks[i + 1]), num(toks[i + 2]))];
                    i += 3;
                }
                "L" => {
                    cur.push((num(toks[i + 1]), num(toks[i + 2])));
                    i += 3;
                }
                "A" => {
                    // A r r 0 0 1 x y: a clockwise (on screen) arc of under half a turn.
                    let r = num(toks[i + 1]);
                    let to = (num(toks[i + 6]), num(toks[i + 7]));
                    let from = *cur.last().unwrap();
                    if norm_of(sub(to, from)) < 1e-9 { i += 8; continue; }
                    // The center: the point at distance r from both ends, on the
                    // side that makes the sweep positive.
                    let mid = mul(add(from, to), 0.5);
                    let half = norm_of(sub(to, from)) / 2.0;
                    let back = (r * r - half * half).max(0.0).sqrt();
                    let dir = unit(sub(to, from)).unwrap();
                    let c = add(mid, mul(normal(dir), back));
                    let a0 = (from.1 - c.1).atan2(from.0 - c.0);
                    let mut a1 = (to.1 - c.1).atan2(to.0 - c.0);
                    while a1 < a0 { a1 += std::f64::consts::TAU; }
                    for s in 1..=24 {
                        let a = a0 + (a1 - a0) * s as f64 / 24.0;
                        cur.push((c.0 + r * a.cos(), c.1 + r * a.sin()));
                    }
                    i += 8;
                }
                "Z" => {
                    if cur.len() >= 3 { out.push(std::mem::take(&mut cur)); }
                    i += 1;
                }
                other => panic!("unexpected token {other} in {d}"),
            }
        }
        out
    }

    fn inside(poly: &[P], q: P) -> bool {
        // Even-odd ray test; the pieces are convex or near it.
        let mut c = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
                c = !c;
            }
        }
        c
    }

    /// How many tiles contain a point (a point in two pieces of one tile counts once).
    fn cover(tiles: &[String], q: P) -> usize {
        tiles.iter().filter(|d| pieces(d).iter().any(|p| inside(p, q))).count()
    }

    fn dist_to_route(pts: &[P], q: P) -> f64 {
        pts.windows(2).map(|w| {
            let (a, b) = (w[0], w[1]);
            let ab = sub(b, a);
            let t = (dot(sub(q, a), ab) / dot(ab, ab)).clamp(0.0, 1.0);
            norm_of(sub(q, add(a, mul(ab, t))))
        }).fold(f64::INFINITY, f64::min)
    }

    /// **No point is painted twice, and none near the route is missed**: sample a
    /// grid round a two-segment route turning by several angles, both ways, with
    /// unequal widths, and count how many tiles hold each sample.
    #[test]
    fn tiles_do_not_overlap_at_a_turn() {
        for &deg in &[30.0_f64, 90.0, 150.0, 179.0] {
            for &sign in &[1.0_f64, -1.0] {
                for &(w1, w2) in &[(6.0, 6.0), (6.0, 2.0), (1.0, 6.0)] {
                    for look in [LOOK_ROUND, LOOK_STEP] {
                        let th = (180.0 - deg).to_radians() * sign;
                        let pts = [(0.0, 0.0), (40.0, 0.0), (40.0 + 40.0 * th.cos(), 40.0 * th.sin())];
                        let ws = [w1, w2];
                        let t = tiles(&pts, &|k| ws[k] / 2.0, &|_| 0.0, look);
                        let mut y = -50.0;
                        while y <= 50.0 {
                            let mut x = -10.0;
                            while x <= 90.0 {
                                let q = (x + 0.013, y + 0.017);
                                let c = cover(&t, q);
                                assert!(c <= 1, "{deg}° {sign} {w1}/{w2} {look:?}: {q:?} in {c} tiles");
                                // Well inside the thinner half-width of the route, a point is
                                // drawn, except past a square end, which draws nothing there.
                                let past_end = look.start == Cap::Butt
                                    && (q.0 < 0.0 || norm_of(sub(q, pts[2])) < 7.0);
                                if dist_to_route(&pts, q) < w1.min(w2) / 2.0 - 0.3 && !past_end {
                                    assert_eq!(c, 1, "{deg}° {sign} {w1}/{w2} {look:?}: {q:?} left out");
                                }
                                x += 0.5;
                            }
                            y += 0.5;
                        }
                    }
                }
            }
        }
    }

    /// Two collinear segments meet on a square cut, and a straight route with no
    /// caps is exactly its two rectangles.
    #[test]
    fn a_collinear_joint_is_a_square_cut() {
        let t = tiles(&[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)], &|_| 1.0, &|_| 0.0, LOOK_STEP);
        assert_eq!(t[0], "M 0.00 -1.00 L 10.00 -1.00 L 10.00 1.00 L 0.00 1.00 Z", "{t:?}");
        assert_eq!(t[1], "M 10.00 -1.00 L 20.00 -1.00 L 20.00 1.00 L 10.00 1.00 Z", "{t:?}");
    }

    /// A seam reaches past the cut only where it is asked for.
    #[test]
    fn the_seam_reaches_past_the_cut_only_where_asked() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)];
        let t = tiles(&pts, &|_| 1.0, &|k| if k == 0 { 0.5 } else { 0.0 }, LOOK_STEP);
        assert!(t[0].contains("10.50"), "{t:?}");
        assert!(!t[1].contains("20.50"), "{t:?}");
    }

    /// A staircase's square corner keeps its corner: the miter at 90° is within
    /// the limit, so the two tiles meet on the diagonal and the outer square is filled.
    #[test]
    fn a_square_corner_keeps_its_corner() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let t = tiles(&pts, &|_| 1.0, &|_| 0.0, LOOK_STEP);
        // The outer corner of the turn, (11, -1), is drawn once.
        assert_eq!(cover(&t, (10.9, -0.9)), 1, "{t:?}");
        // Past it, nothing.
        assert_eq!(cover(&t, (11.2, -1.2)), 0, "{t:?}");
    }

    /// A very sharp turn on a staircase bevels rather than spiking to infinity.
    #[test]
    fn a_sharp_mitered_turn_bevels_past_the_limit() {
        let pts = [(0.0, 0.0), (40.0, 0.0), (0.0, 2.0)];
        let t = tiles(&pts, &|_| 2.0, &|_| 0.0, LOOK_STEP);
        for d in &t {
            for p in pieces(d) {
                for q in p {
                    assert!(q.0 < 40.0 + 2.0 * MITER_LIMIT, "no spike past the limit: {q:?}");
                }
            }
        }
    }

    /// A repeated point draws no tile and leaves no gap: its neighbors meet as if
    /// it were not there.
    #[test]
    fn a_repeated_point_draws_no_tile_and_no_gap() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (20.0, 0.0)];
        let t = tiles(&pts, &|_| 1.0, &|_| 0.0, LOOK_ROUND);
        assert_eq!(t[1], "", "{t:?}");
        assert_eq!(cover(&t, (10.0, 0.5)), 1, "{t:?}");
    }

    /// Every piece winds the same way, so a run written as one path is painted
    /// once under the nonzero rule.
    #[test]
    fn every_piece_winds_the_same_way() {
        let pts = [(0.0, 0.0), (20.0, 5.0), (25.0, 30.0), (0.0, 40.0), (-10.0, 10.0)];
        let t = tiles(&pts, &|k| 1.0 + k as f64, &|_| 0.0, LOOK_ROUND);
        for d in &t {
            for p in pieces(d) {
                assert!(area2(&p) > 0.0, "a piece winds the other way: {p:?}\n{d}");
            }
        }
    }

    /// A route whose ends meet is closed: it joins there and takes no caps.
    #[test]
    fn a_closed_route_joins_at_its_seam() {
        let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        let t = tiles(&sq, &|_| 1.0, &|_| 0.0, LOOK_ROUND);
        // Past the start, outside the square's corner region, no cap is drawn.
        assert_eq!(cover(&t, (-1.5, 0.2)), 0, "{t:?}");
        // The corner where the route closes is drawn once.
        assert_eq!(cover(&t, (-0.5, -0.5)), 1, "{t:?}");
    }

    /// A dash is cut along the route by arc length, across a vertex, and the
    /// phase carries on to the end.
    #[test]
    fn a_dash_is_cut_along_the_route_and_carries_its_phase() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let (ds, end) = dashes(&pts, &[6.0, 4.0], 0.0);
        assert!((end - 20.0).abs() < 1e-9);
        assert_eq!(ds.len(), 2, "two dashes in 20 px of a 6-on 4-off pattern");
        assert_eq!(ds[0].pts, vec![(0.0, 0.0), (6.0, 0.0)]);
        // The second dash turns the corner: 10..16 along the route.
        assert_eq!(ds[1].pts, vec![(10.0, 0.0), (10.0, 6.0)]);
        assert_eq!(ds[1].seg, vec![1]);
        // Started 3 px into the pattern, the first dash is 3 px long.
        let (ds, _) = dashes(&pts, &[6.0, 4.0], 3.0);
        assert_eq!(ds[0].pts, vec![(0.0, 0.0), (3.0, 0.0)]);
        // A dash spanning the corner keeps both segments.
        let (ds, _) = dashes(&pts, &[12.0, 4.0], 0.0);
        assert_eq!(ds[0].pts, vec![(0.0, 0.0), (10.0, 0.0), (10.0, 2.0)]);
        assert_eq!(ds[0].seg, vec![0, 1]);
    }

    /// Trimming takes length off the named end, across vertices when needed.
    #[test]
    fn trim_takes_length_off_one_end() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0)];
        assert_eq!(trim(&pts, true, 2.0), vec![(0.0, 0.0), (10.0, 0.0), (10.0, 2.0)]);
        assert_eq!(trim(&pts, true, 6.0), vec![(0.0, 0.0), (8.0, 0.0)]);
        assert_eq!(trim(&pts, false, 3.0), vec![(3.0, 0.0), (10.0, 0.0), (10.0, 4.0)]);
    }
}
