//! The hand-drawn look, `theme(sketch = true)`: every line and outline drawn again
//! with a black pen that drifts a little, and every word written by hand.
//!
//! **One pass over the finished drawing, not a pen in each mark's writer.** The pass
//! reads the shapes the renderer wrote and writes each one again, so every mark in
//! every space is drawn by the same hand, and a mark added later is too, without
//! being taught to (Law 2). It redraws lines as lines (ruled 2026-12-22): until then
//! a filter moved the finished picture's pixels, which left a rough edge at any zoom
//! and turned a dot into a blob.
//!
//! **The drift is a field over the page, not a path's own.** Two things that touch (a
//! bar and the axis it stands on, a tick and its axis, two countries at a border) are
//! moved alike where they touch, and still do. No value moves: a dot keeps its
//! `cx` and `cy` and is carried by a `translate`, so the brush and the hover read the
//! places the plot would have had, and the ink is never more than four pixels away.

use std::fmt::Write;

use crate::ir::THEME_FRAME_COLOR;
use super::lettering;
use crate::render::text::estimate_text_width;

/// The pen.
const INK: &str = "#1a1a1a";
/// The pen on a dark panel.
const CHALK: &str = "#ffffff";

/// How far the pen strays either way, and over how long: a tremor, and a slow drift.
/// Chosen by drawing three pairs beside the comic this look is known from; a shorter
/// wave reads as shaking, and a longer one as a ruler held badly.
const DRIFT: [(f64, f64); 2] = [(0.8, 26.0), (2.6, 110.0)];

/// The longest straight piece drawn before the pen is moved again, in pixels.
const STEP: f64 = 9.0;

/// The width of a frame's line.
const FRAME: f64 = 3.0;

/// The outline of a layer's shapes, by how thick most of what it paints is: a pen for
/// bars, one for countries and tiles, one for counties, and none for a surface of
/// thousands of faces, which would be all outline. One pen for a layer, so a map is
/// not outlined in the west and bare in the east.
const NIBS: [(f64, f64); 3] = [(9.0, 2.6), (4.5, 1.6), (3.0, 0.9)];

/// What the pass needs to know that the drawing does not say.
pub(super) struct Paper {
    /// The color the panel is painted, which the pen has to be read on.
    pub(super) panel: String,
    /// The color of the band that names a facet, or the frame of a play.
    pub(super) strip: String,
    /// The border colors the author wrote with `style(border_color = )`. Every other
    /// outline is gog's own, and the pen takes it over.
    pub(super) borders: Vec<String>,
    /// The widths written with `style(border_size = )`, which the pen keeps to, drawn
    /// as much thicker as every other line.
    pub(super) border_sizes: Vec<f64>,
}

/// How far a word is lifted, as a share of its size. The letters' feet are a little
/// under the line they stand on, and their capitals are lower than a typeface's, so
/// a word centered on a bar or a tick would sit low.
const LIFT: f64 = 0.09;

type Point = (f64, f64);

/// One stroke of a shape: its corners, and whether it closes.
struct Stroke {
    at: Vec<Point>,
    closed: bool,
}

// ---------------------------------------------------------------------------
// The drift
// ---------------------------------------------------------------------------

/// A number from -1 to 1 for one corner of the noise's grid, the same on every
/// machine.
fn corner(x: i64, y: i64, seed: u64) -> f64 {
    let mut n = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ seed.wrapping_mul(0x1656_67b1_9e37_79f9);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^= n >> 31;
    (n >> 40) as f64 / ((1u64 << 24) - 1) as f64 * 2.0 - 1.0
}

fn noise(x: f64, y: f64, wave: f64, seed: u64) -> f64 {
    let (x, y) = (x / wave, y / wave);
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - ix), ease(y - iy));
    let (ix, iy) = (ix as i64, iy as i64);
    let row = |j: i64| corner(ix, j, seed) * (1.0 - u) + corner(ix + 1, j, seed) * u;
    row(iy) * (1.0 - v) + row(iy + 1) * v
}

/// How far the pen is off at one place on the page.
fn drift(x: f64, y: f64) -> Point {
    let along = |axis: u64| DRIFT.iter().enumerate()
        .map(|(k, &(far, wave))| far * noise(x, y, wave, axis * 10 + k as u64 + 1))
        .sum::<f64>();
    (along(0), along(1))
}

fn moved((x, y): Point) -> Point {
    if !(x.is_finite() && y.is_finite()) {
        return (x, y);
    }
    let (dx, dy) = drift(x, y);
    (x + dx, y + dy)
}

/// The strokes drawn by the hand, as a path. A long straight piece is drawn through
/// several places the pen drifts to, as one smooth curve; a corner stays a corner.
fn drawn(strokes: &[Stroke]) -> String {
    let mut d = String::new();
    for s in strokes {
        let Some(&first) = s.at.first() else { continue };
        let (x, y) = moved(first);
        write!(d, "M{x:.1} {y:.1}").unwrap();
        let back = s.closed.then_some(first);
        let mut from = first;
        for &to in s.at.iter().skip(1).chain(back.iter()) {
            let n = ((to.0 - from.0).hypot(to.1 - from.1) / STEP).ceil();
            let n = if n.is_finite() { n.clamp(1.0, 2000.0) as usize } else { 1 };
            if n > 1 {
                let place = |k: usize| {
                    let t = k as f64 / n as f64;
                    moved((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t))
                };
                let mut here = place(1);
                let start = moved(from);
                write!(d, "L{:.1} {:.1}", (start.0 + here.0) / 2.0, (start.1 + here.1) / 2.0).unwrap();
                for k in 2..=n {
                    let next = place(k);
                    write!(d, "Q{:.1} {:.1} {:.1} {:.1}", here.0, here.1,
                           (here.0 + next.0) / 2.0, (here.1 + next.1) / 2.0).unwrap();
                    here = next;
                }
            }
            let (x, y) = moved(to);
            write!(d, "L{x:.1} {y:.1}").unwrap();
            from = to;
        }
        if s.closed {
            d.push('Z');
        }
    }
    d
}

// ---------------------------------------------------------------------------
// Reading a shape
// ---------------------------------------------------------------------------

/// The value of one attribute, as written.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = tag[from..].find(name).map(|i| i + from) {
        let end = at + name.len();
        if tag[..at].ends_with(' ') && tag[end..].starts_with("=\"") {
            return tag[end + 2..].split('"').next();
        }
        from = end;
    }
    None
}

fn number(tag: &str, name: &str) -> Option<f64> {
    attr(tag, name)?.parse().ok()
}

/// The tag with one attribute set, in place where it is written already.
fn set(tag: &mut String, name: &str, value: &str) {
    if let Some(old) = attr(tag, name) {
        // `old` borrows from `tag`, so its place is found before it is replaced.
        let at = old.as_ptr() as usize - tag.as_ptr() as usize;
        let len = old.len();
        tag.replace_range(at..at + len, value);
        return;
    }
    let close = tag.trim_end().len() - if tag.trim_end().ends_with("/>") { 2 } else { 1 };
    tag.insert_str(close, &format!(" {name}=\"{value}\""));
}

/// The numbers in a list of coordinates.
fn numbers(text: &str) -> Vec<f64> {
    text.split([' ', ',']).filter_map(|w| w.trim().parse().ok()).collect()
}

fn pairs(v: &[f64]) -> Vec<Point> {
    v.chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

/// The places along an SVG arc from `from` to `to`, about 4 px apart.
fn arc(from: Point, v: &[f64], to: Point) -> Vec<Point> {
    let (mut rx, mut ry) = (v[0].abs(), v[1].abs());
    if rx <= 0.0 || ry <= 0.0 || from == to {
        return vec![to];
    }
    // The endpoint form turned into a center and two angles (SVG 1.1, F.6.5).
    let (s, c) = v[2].to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x1, y1) = (c * dx + s * dy, c * dy - s * dx);
    let over = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    if over > 1.0 {
        rx *= over.sqrt();
        ry *= over.sqrt();
    }
    let below = (rx * y1).powi(2) + (ry * x1).powi(2);
    let k = (((rx * ry).powi(2) - below) / below).max(0.0).sqrt() * if v[3] == v[4] { -1.0 } else { 1.0 };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (c * cx1 - s * cy1 + (from.0 + to.0) / 2.0, s * cx1 + c * cy1 + (from.1 + to.1) / 2.0);
    let t0 = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx);
    let t1 = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx);
    let full = std::f64::consts::TAU;
    let turn = match (v[4] != 0.0, t1 - t0) {
        (true, d) if d < 0.0 => d + full,
        (false, d) if d > 0.0 => d - full,
        (_, d) => d,
    };
    let n = (turn.abs() * rx.max(ry) / 4.0).ceil().clamp(2.0, 2000.0) as usize;
    (1..=n).map(|i| {
        if i == n {
            return to;
        }
        let (st, ct) = (t0 + turn * i as f64 / n as f64).sin_cos();
        (cx + rx * ct * c - ry * st * s, cy + rx * ct * s + ry * st * c)
    }).collect()
}

/// A path's strokes. `None` for a command the renderer does not write, and the path
/// is then left as it is.
fn path(d: &str) -> Option<Vec<Stroke>> {
    let mut words: Vec<(char, Vec<f64>)> = Vec::new();
    let mut from = 0;
    let marks: Vec<usize> = d.char_indices().filter(|(_, c)| c.is_ascii_alphabetic() && *c != 'e')
        .map(|(i, _)| i).chain([d.len()]).collect();
    for &at in &marks {
        if at > from {
            words.push((d[from..].chars().next()?, numbers(&d[from + 1..at])));
        }
        from = at;
    }
    let mut out: Vec<Stroke> = Vec::new();
    let mut at: Vec<Point> = Vec::new();
    let mut pen = (0.0, 0.0);
    fn end(at: &mut Vec<Point>, closed: bool, out: &mut Vec<Stroke>) {
        if at.len() > 1 {
            out.push(Stroke { at: std::mem::take(at), closed });
        }
        at.clear();
    }
    let bezier = |p: &[Point]| -> Vec<Point> {
        let n = (((p[0].0 - p[p.len() - 1].0).hypot(p[0].1 - p[p.len() - 1].1) / 5.0).ceil()).clamp(6.0, 400.0) as usize;
        (1..=n).map(|i| {
            let t = i as f64 / n as f64;
            let mut q = p.to_vec();
            while q.len() > 1 {
                q = q.windows(2).map(|w| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)).collect();
            }
            q[0]
        }).collect()
    };
    for (c, v) in &words {
        // Nothing follows a closing but a new start; a line after one starts there.
        if at.is_empty() && !matches!(c, 'M' | 'Z' | 'z') {
            at.push(pen);
        }
        match c {
            'M' => {
                end(&mut at, false, &mut out);
                at = pairs(v);
            }
            'L' => at.extend(pairs(v)),
            'H' => at.extend(v.iter().map(|&x| (x, pen.1))),
            'V' => at.extend(v.iter().map(|&y| (pen.0, y))),
            'Q' | 'C' => {
                for p in v.chunks_exact(if *c == 'Q' { 4 } else { 6 }) {
                    let mut p = pairs(p);
                    p.insert(0, *at.last()?);
                    at.extend(bezier(&p));
                }
            }
            'A' => for a in v.chunks_exact(7) {
                at.extend(arc(*at.last()?, a, (a[5], a[6])));
            },
            'Z' | 'z' => {
                pen = at.first().copied().unwrap_or(pen);
                end(&mut at, true, &mut out);
                continue;
            }
            _ => return None,
        }
        pen = *at.last()?;
    }
    end(&mut at, false, &mut out);
    for s in out.iter_mut().filter(|s| s.closed) {
        s.at = without_returns(&s.at);
    }
    Some(out)
}

/// A shape's corners without the parts of its edge that go out and come back the same
/// way. The band between two neighbors on a circle has one: it holds no color, so it
/// is seen only once the edge is drawn, as a line across the band.
fn without_returns(at: &[Point]) -> Vec<Point> {
    let near = |a: &Point, b: &Point| (a.0 - b.0).hypot(a.1 - b.1) < 0.02;
    let mut kept: Vec<Point> = Vec::with_capacity(at.len());
    for p in at {
        if kept.len() > 1 && near(&kept[kept.len() - 2], p) {
            kept.pop();
        } else if !kept.last().is_some_and(|k| near(k, p)) {
            kept.push(*p);
        }
    }
    if kept.len() < 3 { at.to_vec() } else { kept }
}

/// What a shape's tag draws, and the attributes that said it.
fn strokes(name: &str, tag: &str) -> Option<(Vec<Stroke>, &'static [&'static str])> {
    let n = |k: &str| number(tag, k);
    let one = |at: Vec<Point>, closed: bool| vec![Stroke { at, closed }];
    Some(match name {
        "rect" => {
            let (x, y, w, h) = (n("x").unwrap_or(0.0), n("y").unwrap_or(0.0), n("width")?, n("height")?);
            (one(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true), &["x", "y", "width", "height", "rx"])
        }
        "line" => (one(vec![(n("x1")?, n("y1")?), (n("x2")?, n("y2")?)], false), &["x1", "y1", "x2", "y2"]),
        "polyline" | "polygon" =>
            (one(pairs(&numbers(attr(tag, "points")?)), name == "polygon"), &["points"]),
        "path" => (path(attr(tag, "d")?)?, &["d"]),
        "circle" => {
            let (cx, cy, r) = (n("cx")?, n("cy")?, n("r")?);
            let turns = (r * 1.2).ceil().clamp(16.0, 400.0) as usize;
            (one((0..turns).map(|k| {
                let (s, c) = (k as f64 / turns as f64 * std::f64::consts::TAU).sin_cos();
                (cx + r * c, cy + r * s)
            }).collect(), true), &["cx", "cy", "r"])
        }
        _ => return None,
    })
}

/// The tag of a shape as a path, `d` in place of the attributes that placed it.
fn as_path(tag: &str, name: &str, gone: &[&str], d: &str) -> String {
    let mut out = tag.to_string();
    for key in gone {
        if let Some(old) = attr(&out, key) {
            let at = old.as_ptr() as usize - out.as_ptr() as usize;
            let end = at + old.len() + 1;
            out.replace_range(at - key.len() - 3..end, "");
        }
    }
    if name == "line" {
        // A line has no inside, and a path is filled unless it says otherwise.
        set(&mut out, "fill", "none");
    }
    out.replacen(&format!("<{name}"), &format!("<path d=\"{d}\""), 1)
        .replace(" shape-rendering=\"crispEdges\"", "")
}

/// The smallest box around the strokes: left, top, right, bottom.
fn around(strokes: &[Stroke]) -> [f64; 4] {
    strokes.iter().flat_map(|s| &s.at).fold(
        [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
        |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
}

/// How thick a shape is, and its area. The first is twice the area over the edge: half
/// the width of a long bar, the radius of a dot, and very little for a coastline with
/// many bays.
fn thickness(strokes: &[Stroke]) -> (f64, f64) {
    let (mut area, mut edge) = (0.0, 0.0);
    for s in strokes {
        for (i, a) in s.at.iter().enumerate() {
            let b = s.at[(i + 1) % s.at.len()];
            area += a.0 * b.1 - b.0 * a.1;
            edge += (b.0 - a.0).hypot(b.1 - a.1);
        }
    }
    (if edge > 0.0 { area.abs() / edge } else { 0.0 }, area.abs() / 2.0)
}

// ---------------------------------------------------------------------------
// Drawing it again
// ---------------------------------------------------------------------------

/// What a group hands to what is inside it.
#[derive(Clone, Default)]
struct Inherited {
    /// The line the group opens on, which tells one layer from another.
    group: usize,
    fill: Option<String>,
    stroke: Option<String>,
    width: Option<f64>,
    size: Option<f64>,
    anchor: Option<String>,
    /// Inside a panel, where the marks are.
    marks: bool,
}

impl Inherited {
    fn under(&self, tag: &str) -> Inherited {
        let own = |k: &str| attr(tag, k).map(str::to_string);
        Inherited {
            group: self.group,
            fill: own("fill").or_else(|| self.fill.clone()),
            stroke: own("stroke").or_else(|| self.stroke.clone()),
            width: number(tag, "stroke-width").or(self.width),
            size: number(tag, "font-size").or(self.size),
            anchor: own("text-anchor").or_else(|| self.anchor.clone()),
            marks: self.marks || tag.contains("clip-path="),
        }
    }
}

/// The grays gog writes words and frames in, which the pen replaces.
fn is_gray(color: &str) -> bool {
    [THEME_FRAME_COLOR, "#3c3c46", "#28283a", "#0f0f19", "#9a9aa4"].contains(&color)
}

/// A line drawn with the pen instead of the width it had: about twice as wide while
/// it is thin, and never more than 1.8 px wider, so widths that show an amount keep
/// their order and most of their distance.
fn penned(width: f64) -> f64 {
    width + (width * 0.9).min(1.8)
}

/// The tag's name, where a line of the drawing starts with one.
fn name_of(line: &str) -> &str {
    line.trim_start().strip_prefix('<').unwrap_or("").split([' ', '>', '/']).next().unwrap_or("")
}

/// The drawing, by hand. It works on the renderer's own output, one element to a
/// line, the form `namespace_ids` relies on too.
pub(super) fn sketch(svg: &str, paper: &Paper) -> String {
    let lines: Vec<&str> = svg.lines().collect();
    let ink = match crate::color::better_ink(&paper.panel, INK, CHALK) {
        Some(CHALK) => CHALK,
        _ => INK,
    };
    let on_a_shape = strokes_on_their_own_color(&lines, paper);
    let layers = layers(&lines);
    let nibs = nibs(&lines, &layers);
    let crowded = crowded(&lines, &layers);
    let page = lines.first().map_or((0.0, 0.0), |l|
        (number(l, "width").unwrap_or(0.0), number(l, "height").unwrap_or(0.0)));
    let mut out = String::with_capacity(svg.len() * 2);
    let mut above: Vec<Inherited> = vec![Inherited::default()];
    let mut inside_definition: Option<String> = None;
    for (i, line) in lines.iter().enumerate() {
        let now = above.last().cloned().unwrap_or_default();
        let name = name_of(line);
        if let Some(close) = &inside_definition {
            out.push_str(line);
            if line.contains(close.as_str()) {
                inside_definition = None;
            }
        } else if name == "clipPath" || (name == "defs" && line.contains("<clipPath")) {
            // The panel's edge drifts with its frame, so a mark cut there meets it.
            out.push_str(&edge(line));
        } else if ["defs", "pattern", "linearGradient"].contains(&name) {
            let close = format!("</{name}>");
            if !line.contains(&close) {
                inside_definition = Some(close);
            }
            out.push_str(line);
        } else if name == "g" {
            let own = Inherited { group: i, ..now.under(line) };
            out.push_str(&group(line));
            for _ in 0..line.matches("<g ").count() + line.matches("<g>").count() {
                above.push(own.clone());
            }
            for _ in 0..line.matches("</g>").count() {
                above.pop();
            }
        } else if name == "text" {
            out.push_str(&words(line, &now, page));
        } else if i > 0 && line.trim_start().starts_with("<rect width=") {
            // The canvas is the picture's paper, and its edges are the image's own.
            out.push_str(line);
        } else if let Some((s, gone)) = strokes(name, line) {
            let nib = nibs.get(&now.group).copied().unwrap_or(0.0);
            let crowded = crowded.contains(&layer_of(&layers, now.group));
            out.push_str(&shape(line, name, &s, gone, &now, paper, ink, on_a_shape[i], nib, crowded));
        } else {
            for _ in 0..line.matches("</g>").count() {
                if above.len() > 1 {
                    above.pop();
                }
            }
            out.push_str(line);
        }
        out.push('\n');
    }
    if !svg.ends_with('\n') {
        out.pop();
    }
    out
}

/// A definition of a panel's edge, `<clipPath …><rect …/></clipPath>`.
fn edge(line: &str) -> String {
    for name in ["rect", "circle", "polygon"] {
        let Some(at) = line.find(&format!("<{name} ")) else { continue };
        let Some(end) = line[at..].find("/>").map(|e| at + e + 2) else { continue };
        if let Some((s, gone)) = strokes(name, &line[at..end]) {
            let bent = as_path(&line[at..end], name, gone, &drawn(&s));
            return format!("{}{bent}{}", &line[..at], &line[end..]);
        }
    }
    line.to_string()
}

/// A group's own tag: a frame's gray becomes the pen's black, and its width the
/// pen's.
fn group(line: &str) -> String {
    let mut out = line.to_string();
    if attr(line, "fill").is_some_and(is_gray) {
        set(&mut out, "fill", INK);
    }
    match (attr(line, "stroke"), number(line, "stroke-width")) {
        (Some(c), w) if is_gray(c) => {
            set(&mut out, "stroke", INK);
            // A frame is 1.5 px wide and a tick 1, and the pen has one nib.
            set(&mut out, "stroke-width", &format!("{:.1}", w.map_or(FRAME, |w| FRAME.min(w * 3.0))));
            set(&mut out, "stroke-linecap", "round");
        }
        _ => {}
    }
    out
}

/// How far a word is carried, by the place it is written at: as far as the strip, the
/// box or the tick it names, or it would stand off its own band. Less near the image's
/// edge, where a word that moved out would be cut.
fn carried((x, y): Point, page: Point) -> Point {
    let (dx, dy) = drift(x, y);
    let room = |at: f64, size: f64| (at.min(size - at) / 24.0).clamp(0.0, 1.0);
    (dx * room(x, page.0), dy * room(y, page.1))
}

/// One line of words, by hand.
fn words(line: &str, now: &Inherited, page: Point) -> String {
    let (indent, rest) = line.split_at(line.len() - line.trim_start().len());
    let Some((open, body)) = rest.split_once('>') else { return line.to_string() };
    let open = format!("{open}>");
    let own = now.under(&open);
    // Its lines, each with its place: the `<tspan>`s of a title on two lines, or the
    // text itself.
    let spans: Vec<(String, &str)> = match body.contains("<tspan") {
        false => vec![(open.clone(), body.split('<').next().unwrap_or(""))],
        true => body.split("<tspan").skip(1).filter_map(|s| {
            let (tag, words) = s.split_once('>')?;
            Some((format!("<tspan{tag}>"), words.split('<').next()?))
        }).collect(),
    };
    let size = own.size.unwrap_or(13.0);
    let mut out = String::new();
    for (k, (tag, text)) in spans.iter().enumerate() {
        let words = unescaped(text);
        let Some((wide, d)) = lettering::write(&words) else {
            // Not in the hand's alphabet: the reader's own font, in the pen's black.
            let mut kept = line.to_string();
            if attr(&open, "fill").is_some_and(is_gray) {
                kept = kept.replacen(&format!("fill=\"{}\"", attr(&open, "fill").unwrap()), &format!("fill=\"{INK}\""), 1);
            }
            if let (Some(x), Some(y)) = (number(tag, "x"), number(tag, "y")) {
                let (dx, dy) = carried((x, y), page);
                // Written in front of a turn the word already has.
                kept = match attr(&open, "transform") {
                    Some(turn) => kept.replacen(turn, &format!("translate({dx:.1} {dy:.1}) {turn}"), 1),
                    None => kept.replacen("<text", &format!("<text transform=\"translate({dx:.1} {dy:.1})\""), 1),
                };
            }
            return kept;
        };
        if d.is_empty() {
            continue;
        }
        let scale = size / lettering::EM;
        // The layout kept room for the word at a typeface's width. A hand writes a
        // little closer where its own letters would be wider.
        let room = estimate_text_width(&words, size);
        let narrow = (room / (wide * scale)).min(1.0);
        let wide = wide * narrow;
        let (Some(x), Some(y)) = (number(tag, "x"), number(tag, "y")) else { return line.to_string() };
        let (dx, dy) = carried((x, y), page);
        let y = y + number(tag, "dy").or_else(|| number(&open, "dy")).unwrap_or(0.0) - LIFT * size;
        let x = x - wide * scale * match own.anchor.as_deref() {
            Some("middle") => 0.5,
            Some("end") => 1.0,
            _ => 0.0,
        };
        if k > 0 && !out.is_empty() {
            out.push('\n');
        }
        write!(out, "{indent}<path d=\"{d}\" transform=\"").unwrap();
        // Carried on the page, and so before it is turned.
        let (x, y) = match attr(&open, "transform") {
            Some(turn) => {
                write!(out, "translate({dx:.1} {dy:.1}) {turn} ").unwrap();
                (x, y)
            }
            None => (x + dx, y + dy),
        };
        write!(out, "translate({x:.1} {y:.1}) scale({:.5} {scale:.5})\"", scale * narrow).unwrap();
        // The outline's own fill, and a halo's width in the units it is scaled by.
        if let Some(fill) = attr(&open, "fill") {
            write!(out, " fill=\"{}\"", if is_gray(fill) { INK } else { fill }).unwrap();
        }
        if let Some(o) = attr(&open, "fill-opacity") {
            write!(out, " fill-opacity=\"{o}\"").unwrap();
        }
        if own.stroke.as_deref().is_some_and(|s| s != "none") {
            write!(out, " stroke-width=\"{:.0}\"", own.width.unwrap_or(1.0) / scale).unwrap();
        }
        out.push_str("/>");
    }
    out
}

fn unescaped(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// One of the symbols `shape()` draws, or a square of its size: moved whole and not
/// bent, since a dot the pen drew badly is still round, and its place is read back
/// from the attributes that hold it.
fn is_symbol(name: &str, tag: &str, s: &[Stroke]) -> bool {
    let [x0, y0, x1, y1] = around(s);
    let (w, h) = (x1 - x0, y1 - y0);
    match name {
        "circle" => true,
        "rect" => (w - h).abs() < 0.02 && w <= 30.0,
        "polygon" => w <= 30.0 && h <= 30.0 && s[0].at.len() <= 20,
        // The cross: `M x1,cy H x2 M cx,y1 V y2`.
        "path" => w <= 30.0 && h <= 30.0
            && attr(tag, "d").is_some_and(|d| d.contains('H') && d.contains('V') && !d.contains('Z')),
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn shape(line: &str, name: &str, s: &[Stroke], gone: &[&str], now: &Inherited, paper: &Paper,
         ink: &str, on_a_shape: bool, layer: f64, crowded: bool) -> String {
    let own = now.under(line);
    let symbol = own.marks && is_symbol(name, line, s);
    let mut out = match symbol {
        true => {
            let [x0, y0, x1, y1] = around(s);
            let (dx, dy) = drift((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let mut kept = line.to_string();
            set(&mut kept, "transform", &format!("translate({dx:.1} {dy:.1})"));
            kept
        }
        false => as_path(line, name, gone, &drawn(s)),
    };
    let painted = |c: Option<&str>| c.is_some_and(|c| !crate::color::paints_nothing(c));
    let (stroke, width) = (own.stroke.as_deref(), own.width.unwrap_or(1.0));
    let written = |c: &str| paper.borders.iter().any(|b| b == c);
    // A panel's paper, a strip's band and a key's card are the page, not a mark; a
    // mark, and the swatch that names it, say how solid they are.
    let filled = s.iter().any(|s| s.closed) && painted(own.fill.as_deref())
        && (own.marks || attr(line, "fill-opacity").is_some());
    let sized = attr(line, "stroke-width").is_some() && paper.border_sizes.iter().any(|b| (b - width).abs() < 0.006);
    if filled && symbol && crowded && !stroke.is_some_and(written) && !sized {
        // Dots on dots are left as they are: outlined, a thousand of them are one
        // black patch, and solid, they no longer show where they pile up.
    } else if filled {
        let solid = number(line, "fill-opacity").unwrap_or(1.0);
        // The default is a little short of solid, so that dots piled up show; a pen
        // fills a shape in. An opacity that was asked for is kept.
        let asked = (solid - crate::render::encode::OPACITY_DEFAULT).abs() >= 1e-6;
        if !asked {
            set(&mut out, "fill-opacity", "1");
        }
        let nib = if symbol || name == "circle" {
            let [x0, y0, x1, y1] = around(s);
            ((x1 - x0).max(y1 - y0) * 0.15).min(1.8)
        } else if own.marks {
            // An island among countries, thinner than the pen would leave to see.
            layer.min((thickness(s).0 * 0.45).max(0.4))
        } else {
            // A key's swatch.
            1.6
        };
        if stroke.is_some_and(written) {
            set(&mut out, "stroke-width", &format!("{:.1}", penned(width)));
        } else if sized && width > 0.0 {
            set(&mut out, "stroke", ink);
            set(&mut out, "stroke-width", &format!("{:.1}", penned(width)));
        } else if nib >= if symbol { 0.6 } else { 0.4 } {
            set(&mut out, "stroke", ink);
            set(&mut out, "stroke-width", &format!("{nib:.1}"));
            // A pale dot has a pale outline, or the outlines would add up to black
            // where the opacity was asked for to show how many there are.
            set(&mut out, "stroke-opacity", &if symbol && asked { solid.to_string() } else { "1".into() });
        }
    } else if name == "rect" && !own.marks && painted(Some(&paper.strip))
        && attr(line, "fill") == Some(paper.strip.as_str()) && attr(line, "stroke").is_none() {
        set(&mut out, "stroke", INK);
        set(&mut out, "stroke-width", "1.6");
    } else if painted(stroke) {
        let c = stroke.unwrap();
        // The key's card and the line under its name; a gridline is a group's.
        if attr(line, "stroke") == Some("#d2d2da") {
            set(&mut out, "stroke", INK);
            set(&mut out, "stroke-width", if name == "line" { "1.4" } else { "2.2" });
        } else if is_gray(c) && attr(line, "stroke").is_some() {
            set(&mut out, "stroke", INK);
            set(&mut out, "stroke-width", &format!("{:.1}", FRAME.min(width * 3.0)));
        } else if attr(line, "stroke-width").is_some() {
            if on_a_shape {
                set(&mut out, "stroke", ink);
            }
            let wide = penned(width);
            set(&mut out, "stroke-width", &format!("{wide:.1}"));
            if let Some(dash) = attr(line, "stroke-dasharray") {
                // The gaps grow with the line, or its own width would close them.
                let longer: Vec<String> = numbers(dash).iter()
                    .map(|v| format!("{:.1}", v * wide / width.max(0.1))).collect();
                set(&mut out, "stroke-dasharray", &longer.join(" "));
            }
        }
    }
    if own.stroke.is_some() && attr(&out, "stroke-linejoin").is_none() {
        set(&mut out, "stroke-linejoin", "round");
    }
    out
}

/// Is a place inside the strokes, by the even-odd rule a hole is drawn with?
fn inside(s: &[Stroke], (x, y): Point) -> bool {
    let mut within = false;
    for s in s {
        for (i, a) in s.at.iter().enumerate() {
            let b = s.at[(i + 1) % s.at.len()];
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                within = !within;
            }
        }
    }
    within
}

/// Each line of the drawing beside the line its group opens on.
fn grouped<'a>(lines: &[&'a str]) -> Vec<(usize, &'a str)> {
    let mut open = vec![0];
    lines.iter().enumerate().map(|(i, line)| {
        if name_of(line) == "g" {
            open.push(i);
        }
        let mine = open.last().copied().unwrap_or(0);
        if line.contains("</g>") && open.len() > 1 {
            open.pop();
        }
        (mine, *line)
    }).collect()
}

/// The layer each group belongs to, by the line the group opens on.
type Layers = std::collections::HashMap<usize, usize>;

/// A group's layer. A group outside every layer, such as a key's, is one of its own.
fn layer_of(layers: &Layers, group: usize) -> Result<usize, usize> {
    layers.get(&group).copied().ok_or(group)
}

/// Every group's layer. A layer is written
/// once in every panel and every frame, and once more for the rows a brush dims, always
/// in the same order, so its place in that order is its name.
fn layers(lines: &[&str]) -> Layers {
    let mut of = std::collections::HashMap::new();
    // What each open group is: its layer, the count to go back to when it closes, and
    // whether it is a frame.
    let mut open: Vec<(Option<usize>, Option<usize>, bool)> = Vec::new();
    let (mut next, mut panel, mut frames) = (0, None, None);
    for (i, line) in lines.iter().enumerate() {
        if name_of(line) == "g" {
            let within = open.last().and_then(|o| o.0);
            let clip = attr(line, "clip-path");
            let frame = attr(line, "display").is_some();
            let mut back = None;
            if clip.is_some() && clip != panel {
                // A panel whose first layer is in a frame has none that stands still.
                (next, panel, frames) = (0, clip, open.iter().any(|o| o.2).then_some(0));
            } else if frame {
                // Every frame starts from the layer after those that stand still.
                next = *frames.get_or_insert(next);
            } else if attr(line, "opacity").is_some() {
                back = Some(next);
            }
            let mine = within.or_else(|| clip.map(|_| { next += 1; next - 1 }));
            if let Some(layer) = mine {
                of.insert(i, layer);
            }
            for _ in 0..line.matches("<g ").count() + line.matches("<g>").count() {
                open.push((mine, back, frame));
            }
        }
        for _ in 0..line.matches("</g>").count() {
            if let Some((_, Some(back), _)) = open.pop() {
                next = back;
            }
        }
    }
    of
}

/// How many dots may stand on a dot, their centers inside it, before it is hidden.
const ON_ONE: usize = 3;

/// The layers whose dots are hidden by one another: more than half of them have more
/// than [`ON_ONE`] others on them. Dots are counted against those drawn with them, in
/// one panel and one frame.
fn crowded(lines: &[&str], layers: &Layers) -> std::collections::HashSet<Result<usize, usize>> {
    use std::collections::HashMap;
    let mut dots: HashMap<usize, Vec<[f64; 3]>> = HashMap::new();
    for (group, line) in grouped(lines) {
        let name = name_of(line);
        if !layers.contains_key(&group) || attr(line, "fill-opacity").is_none() {
            continue;
        }
        if name == "circle" {
            if let (Some(x), Some(y), Some(r)) = (number(line, "cx"), number(line, "cy"), number(line, "r")) {
                dots.entry(group).or_default().push([x, y, r]);
            }
        } else if let Some((s, _)) = strokes(name, line).filter(|(s, _)| is_symbol(name, line, s)) {
            let [x0, y0, x1, y1] = around(&s);
            dots.entry(group).or_default().push([(x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0]);
        }
    }
    // Each layer's dots, and how many of them are hidden.
    let mut counts: HashMap<Result<usize, usize>, (usize, usize)> = HashMap::new();
    for (group, dots) in &dots {
        let side = dots.iter().map(|d| d[2]).fold(0.5, f64::max);
        let cell = |d: &[f64; 3]| ((d[0] / side).floor() as i64, (d[1] / side).floor() as i64);
        let mut near: HashMap<(i64, i64), Vec<&[f64; 3]>> = HashMap::new();
        for d in dots {
            near.entry(cell(d)).or_default().push(d);
        }
        let hidden = dots.iter().filter(|d| {
            let (a, b) = cell(d);
            // The dot itself is one of those found.
            (-1..=1).flat_map(|i| (-1..=1).map(move |j| (a + i, b + j)))
                .filter_map(|c| near.get(&c)).flatten()
                .filter(|o| (o[0] - d[0]).hypot(o[1] - d[1]) < (o[2] + d[2]) / 2.0)
                .nth(ON_ONE + 1).is_some()
        }).count();
        let count = counts.entry(layer_of(layers, *group)).or_default();
        *count = (count.0 + dots.len(), count.1 + hidden);
    }
    counts.into_iter().filter(|(_, (all, hidden))| hidden * 2 > *all).map(|(layer, _)| layer).collect()
}

/// The pen each layer's shapes are outlined with, by the line its group opens on.
fn nibs(lines: &[&str], layers: &Layers) -> std::collections::HashMap<usize, f64> {
    let layer = |group: usize| layer_of(layers, group);
    let mut thick: std::collections::HashMap<Result<usize, usize>, Vec<(f64, f64)>> = std::collections::HashMap::new();
    let mut groups: Vec<usize> = Vec::new();
    for (group, line) in grouped(lines) {
        let name = name_of(line);
        if !["rect", "polygon", "path"].contains(&name) || attr(line, "fill").map_or(true, crate::color::paints_nothing) {
            continue;
        }
        if let Some((s, _)) = strokes(name, line).filter(|(s, _)| s.iter().any(|s| s.closed)) {
            thick.entry(layer(group)).or_default().push(thickness(&s));
            if groups.last() != Some(&group) {
                groups.push(group);
            }
        }
    }
    let pens: std::collections::HashMap<_, f64> = thick.into_iter().map(|(layer, mut t)| {
        // The middle by area, or a map's small islands would choose for its countries.
        t.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = t.iter().map(|t| t.1).sum::<f64>() / 2.0;
        let mut so_far = 0.0;
        let middle = t.iter().find(|t| { so_far += t.1; so_far >= half }).map_or(0.0, |t| t.0);
        (layer, NIBS.iter().find(|(least, _)| middle >= *least).map_or(0.0, |(_, nib)| *nib))
    }).collect();
    groups.into_iter().map(|g| (g, pens[&layer(g)])).collect()
}

/// Which strokes are drawn in the color of a shape they stand on: a box's median and
/// whiskers, an error bar on its own bar, a mean across its own ribbon. The pen fills
/// the shape in, and such a line would be lost in it, so the pen draws the line too.
fn strokes_on_their_own_color(lines: &[&str], paper: &Paper) -> Vec<bool> {
    let mut inked = vec![false; lines.len()];
    let filled = |line: &str| number(line, "fill-opacity")
        .is_some_and(|o| (o - crate::render::encode::OPACITY_DEFAULT).abs() < 1e-6);
    // The shapes filled in, by color, and the strokes in one of those colors.
    let mut shapes: std::collections::HashMap<&str, Vec<([f64; 4], Vec<Stroke>)>> = std::collections::HashMap::new();
    let colors: std::collections::HashSet<&str> = lines.iter()
        .filter(|l| attr(l, "fill").map_or(name_of(l) == "line", |f| f == "none"))
        .filter_map(|l| attr(l, "stroke")).collect();
    let mut found: Vec<(usize, &str, [f64; 4], Vec<Stroke>)> = Vec::new();
    // The color of the shape just written in this layer, whose own lines follow it.
    let mut before: Option<(usize, &str)> = None;
    for (i, (group, line)) in grouped(lines).into_iter().enumerate() {
        let name = name_of(line);
        if !["rect", "polygon", "path", "line", "polyline"].contains(&name) {
            before = before.filter(|b| b.0 == group && name == "circle");
            continue;
        }
        let fill = attr(line, "fill").filter(|f| *f != "none");
        match (fill, attr(line, "stroke")) {
            // A shape whose outline the pen takes over takes its own lines with it,
            // hatched or pale as it may be. A border that was asked for keeps both.
            (Some(fill), outline) => {
                before = outline.filter(|o| !paper.borders.iter().any(|b| b == o)).map(|o| (group, o));
                if filled(line) && colors.contains(fill) {
                    if let Some((s, _)) = strokes(name, line) {
                        shapes.entry(fill).or_default().push((around(&s), s));
                    }
                }
            }
            (None, Some(c)) if colors.contains(c) => {
                inked[i] = before == Some((group, c));
                if let Some((s, _)) = strokes(name, line) {
                    found.push((i, c, around(&s), s));
                }
            }
            _ => {}
        }
    }
    let touch = |a: &[f64; 4], b: &[f64; 4]| a[0] <= b[2] + 1.0 && b[0] <= a[2] + 1.0
        && a[1] <= b[3] + 1.0 && b[1] <= a[3] + 1.0;
    // A plot of very many shapes has no line a reader tells from another.
    if found.len().saturating_mul(shapes.values().map(Vec::len).max().unwrap_or(0)) > 1_000_000 {
        return inked;
    }
    for (i, c, b, s) in &found {
        // Up to forty places along it, and it stands on the shapes when a good part do.
        let places: Vec<Point> = s.iter().flat_map(|s| s.at.windows(2))
            .flat_map(|w| [0.1, 0.5, 0.9].map(|t| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)))
            .collect();
        let places: Vec<&Point> = places.iter().step_by(places.len() / 40 + 1).collect();
        let near: Vec<&Vec<Stroke>> = shapes.get(c).into_iter().flatten()
            .filter(|(a, _)| touch(a, b)).map(|(_, s)| s).collect();
        let on = places.iter().filter(|p| near.iter().any(|s| inside(s, ***p))).count();
        inked[*i] |= on * 3 >= places.len().max(1);
    }
    // An error bar's far cap touches the bar's line and not the shape; they are
    // written together, and one pen draws them all.
    for _ in 0..3 {
        for k in 0..found.len() {
            if inked[found[k].0] || name_of(lines[found[k].0]) != "line" {
                continue;
            }
            let near = k.saturating_sub(4)..(k + 5).min(found.len());
            inked[found[k].0] = near.into_iter().any(|j| j != k && inked[found[j].0]
                && found[j].1 == found[k].1 && touch(&found[j].2, &found[k].2));
        }
    }
    inked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper() -> Paper {
        Paper { panel: "white".into(), strip: "#e4e4ec".into(), borders: Vec::new(), border_sizes: Vec::new() }
    }

    /// `marks` in a panel's group, drawn by hand, a line of the drawing to a line.
    fn by_hand(marks: &str, paper: &Paper) -> Vec<String> {
        sketch(&format!("<svg>\n<g clip-path=\"url(#c)\">\n{marks}\n</g>\n</svg>"), paper)
            .lines().skip(2).take_while(|l| *l != "</g>").map(str::to_string).collect()
    }

    /// Dots of radius 4 on a square grid, `apart` pixels from one to the next.
    fn dots(apart: f64, opacity: &str) -> String {
        (0..100).map(|i| format!(
            "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"4\" fill=\"steelblue\" fill-opacity=\"{opacity}\"/>",
            100.0 + (i % 10) as f64 * apart, 100.0 + (i / 10) as f64 * apart)).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn dots_that_hide_one_another_are_left_as_they_are() {
        for (apart, outlined) in [(12.0, true), (1.0, false)] {
            let drawn = by_hand(&dots(apart, "0.820"), &paper());
            assert_eq!(drawn.len(), 100);
            for dot in &drawn {
                assert_eq!(attr(dot, "stroke").is_some(), outlined, "{apart} px apart: {dot}");
                assert_eq!(attr(dot, "fill-opacity"), Some(if outlined { "1" } else { "0.820" }), "{dot}");
            }
        }
    }

    #[test]
    fn a_pale_dot_has_a_pale_outline_and_a_pale_bar_a_solid_one() {
        let dot = &by_hand(&dots(12.0, "0.200"), &paper())[0];
        assert_eq!((attr(dot, "fill-opacity"), attr(dot, "stroke-opacity")), (Some("0.200"), Some("0.2")), "{dot}");
        let bar = &by_hand(r#"<rect x="100" y="100" width="60" height="200" fill="steelblue" fill-opacity="0.200"/>"#, &paper())[0];
        assert_eq!((attr(bar, "fill-opacity"), attr(bar, "stroke-opacity")), (Some("0.200"), Some("1")), "{bar}");
    }

    #[test]
    fn a_layer_has_one_pen_in_every_panel_and_every_frame() {
        let bar = |w: f64| format!(r#"<rect x="100" y="100" width="{w}" height="200" fill="steelblue" fill-opacity="0.820"/>"#);
        let layer = |clip: &str, w: f64| format!("<g clip-path=\"url(#{clip})\">\n{}\n</g>", bar(w));
        let pens = |marks: &str| -> Vec<String> {
            sketch(&format!("<svg width=\"800\" height=\"600\">\n{marks}\n</svg>"), &paper()).lines()
                .filter(|l| l.starts_with("<path")).map(|l| attr(l, "stroke-width").unwrap_or("none").to_string()).collect()
        };
        // A bar 4 px wide has a thinner pen of its own, and here it has its layer's.
        assert_eq!(pens(&layer("a", 4.0)), ["0.9"]);
        assert_eq!(pens(&format!("{}\n{}", layer("a", 60.0), layer("b", 4.0)))[0], "2.6");
        assert!(pens(&format!("{}\n{}", layer("a", 60.0), layer("b", 4.0)))[1].parse::<f64>().unwrap() > 1.4);
        let frame = |w: f64| format!("<g display=\"none\">\n{}\n</g>", layer("a", w));
        assert!(pens(&format!("{}\n{}", frame(60.0), frame(4.0)))[1].parse::<f64>().unwrap() > 1.4);
        // Two layers in one panel are two, each with its own.
        assert_eq!(pens(&format!("{}\n{}", layer("a", 60.0), layer("a", 4.0))), ["2.6", "0.9"]);
        // The rows a brush dims are the same layer as those it keeps.
        let dimmed = format!("<g opacity=\"0.150\">\n{}\n</g>\n{}", layer("a", 60.0), layer("a", 4.0));
        assert!(pens(&dimmed)[1].parse::<f64>().unwrap() > 1.4);
    }

    #[test]
    fn an_edge_that_returns_on_itself_is_not_drawn() {
        // The band from one slot to its neighbor on a circle, as the renderer writes it.
        let band = "M 335.05 461.79 A 147.22 147.22 0 0 1 283.08 455.11 Q 327.53 314.76 386.07 449.84 \
                    A 147.22 147.22 0 0 1 335.05 461.79 Q 327.53 314.76 335.05 461.79 Z";
        let s = path(band).unwrap();
        // It ran up the middle of the band from the slots, and no corner is left there.
        assert!(!s[0].at.iter().any(|p| (325.0..340.0).contains(&p.0) && (395.0..455.0).contains(&p.1)), "{:?}", s[0].at);
        assert!(s[0].at.len() > 20);
        // A line of the data that goes out and back is what the data say.
        assert_eq!(path("M 0 0 L 50 0 L 0 0").unwrap()[0].at.len(), 3);
    }

    #[test]
    fn a_word_is_carried_with_the_band_it_names() {
        for (word, turn) in [("Asia", ""), ("Asia", " transform=\"rotate(90 300.00 200.00)\""), ("서울", ""),
                             ("서울", " transform=\"rotate(90 300.00 200.00)\"")] {
            let at = |x: f64, y: f64| {
                let svg = format!("<svg width=\"800\" height=\"600\">\n<text x=\"{x:.2}\" y=\"{y:.2}\"{turn}>{word}</text>\n</svg>");
                sketch(&svg, &paper()).lines().nth(1).unwrap().to_string()
            };
            let (dx, dy) = drift(300.0, 200.0);
            let drawn = at(300.0, 200.0);
            let moved = attr(&drawn, "transform").unwrap();
            if word == "Asia" && turn.is_empty() {
                assert!(moved.starts_with(&format!("translate({:.1} ", 300.0 + dx)), "{moved}");
            } else {
                assert!(moved.starts_with(&format!("translate({dx:.1} {dy:.1})")), "{moved}");
            }
            assert_eq!(moved.contains("rotate(90"), !turn.is_empty());
            assert_eq!(drawn.matches("transform=").count(), 1, "{drawn}");
            assert!(drawn.ends_with(if word == "Asia" { "/>" } else { "서울</text>" }), "{drawn}");
        }
        // At the image's edge it stays, or it would be cut.
        assert_eq!(carried((0.0, 300.0), (800.0, 600.0)).0, 0.0);
        assert_eq!(carried((800.0, 300.0), (800.0, 600.0)).0, 0.0);
    }

    /// The numbers of a drawn path, in pairs.
    fn places(tag: &str) -> Vec<Point> {
        pairs(&attr(tag, "d").expect(tag).split(|c: char| c.is_ascii_alphabetic() || c == ' ')
            .filter_map(|w| w.parse().ok()).collect::<Vec<f64>>())
    }

    #[test]
    fn the_pen_strays_a_little_and_never_jumps() {
        let most = DRIFT.iter().map(|d| d.0).sum::<f64>();
        let mut far = 0.0f64;
        for i in 0..200 {
            for j in 0..150 {
                let (x, y) = (i as f64 * 4.0, j as f64 * 4.0);
                let (here, near) = (drift(x, y), drift(x + 0.5, y + 0.5));
                far = far.max(here.0.abs()).max(here.1.abs());
                assert!((here.0 - near.0).hypot(here.1 - near.1) < 0.25, "a jump at {x}, {y}");
            }
        }
        assert!(far <= most && far > most / 2.0, "strays {far} of {most}");
    }

    #[test]
    fn a_line_bends_and_is_not_filled() {
        let line = r##"<line x1="10" y1="50" x2="400" y2="50" stroke="#4e79a7" stroke-width="1.5"/>"##;
        let drawn = &by_hand(line, &paper())[0];
        assert!(drawn.starts_with("<path d=\"M"), "{drawn}");
        assert_eq!(attr(drawn, "fill"), Some("none"), "or its shallow curve is filled black");
        assert_eq!(attr(drawn, "stroke-width"), Some("2.9"));
        assert_eq!(attr(drawn, "stroke"), Some("#4e79a7"), "a line keeps its color");
        let at = places(drawn);
        let (low, high) = at.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p.1), b.1.max(p.1)));
        assert!(high - low > 1.0 && low > 46.0 && high < 54.0, "{low} to {high}");
        // Every place is on the page the line was on: it starts and ends where it did.
        assert!((at[0].0 - 10.0).abs() < 3.5 && (at[at.len() - 1].0 - 400.0).abs() < 3.5, "{at:?}");
    }

    /// The brush and the hover read a dot's place from its attributes.
    #[test]
    fn a_dot_keeps_its_place_and_is_carried_by_a_translate() {
        let dot = r##"<circle cx="120.50" cy="80.25" r="4.50" fill="#4e79a7" fill-opacity="0.820"/>"##;
        let drawn = &by_hand(dot, &paper())[0];
        assert!(drawn.starts_with(r#"<circle cx="120.50" cy="80.25" r="4.50""#), "{drawn}");
        assert!(drawn.contains("transform=\"translate("), "{drawn}");
        assert_eq!((attr(drawn, "fill-opacity"), attr(drawn, "stroke")), (Some("1"), Some(INK)));
    }

    #[test]
    fn two_bars_that_touch_still_touch() {
        let bars = r##"<rect x="100" y="60" width="50" height="200" fill="#4e79a7" fill-opacity="0.820"/>
<rect x="150" y="60" width="50" height="200" fill="#4e79a7" fill-opacity="0.820"/>"##;
        let drawn = by_hand(bars, &paper());
        // The first bar's right side is the second's left side, drawn the other way.
        let (a, b) = (places(&drawn[0]), places(&drawn[1]));
        assert!(a.contains(&b[0]), "the corner they share: {:?} in {a:?}", b[0]);
    }

    #[test]
    fn an_opacity_and_a_border_that_were_asked_for_are_kept() {
        let bar = r##"<rect x="100" y="60" width="50" height="200" fill="#4e79a7" fill-opacity="0.500" stroke="navy" stroke-width="2"/>"##;
        let gogs = &by_hand(bar, &paper())[0];
        assert_eq!((attr(gogs, "fill-opacity"), attr(gogs, "stroke")), (Some("0.500"), Some(INK)));
        let asked = &by_hand(bar, &Paper { borders: vec!["navy".into()], ..paper() })[0];
        assert_eq!((attr(asked, "stroke"), attr(asked, "stroke-width")), (Some("navy"), Some("3.8")));
        // A size alone is the pen's own outline at that size.
        let sized = &by_hand(&bar.replace("stroke-width=\"2\"", "stroke-width=\"6\""), &Paper { border_sizes: vec![6.0], ..paper() })[0];
        assert_eq!((attr(sized, "stroke"), attr(sized, "stroke-width")), (Some(INK), Some("7.8")));
    }

    #[test]
    fn a_line_on_a_shape_of_its_own_color_is_drawn_with_the_pen() {
        let bar = r##"<rect x="100" y="60" width="50" height="200" fill="#4e79a7" fill-opacity="0.820"/>
</g>
<g clip-path="url(#c)">
<line x1="125" y1="40" x2="125" y2="80" stroke="#4e79a7" stroke-width="1.5"/>
<line x1="120" y1="40" x2="130" y2="40" stroke="#4e79a7" stroke-width="1.5"/>
<line x1="125" y1="40" x2="125" y2="80" stroke="orange" stroke-width="1.5"/>
<line x1="300" y1="40" x2="300" y2="80" stroke="#4e79a7" stroke-width="1.5"/>"##;
        let svg = sketch(&format!("<svg>\n<g clip-path=\"url(#c)\">\n{bar}\n</g>\n</svg>"), &paper());
        let pens: Vec<&str> = svg.lines().filter(|l| l.contains("fill=\"none\"")).filter_map(|l| attr(l, "stroke")).collect();
        assert_eq!(pens, [INK, INK, "orange", "#4e79a7"], "{svg}");
    }

    /// A box's lines go with its outline: both the pen's, hatched or pale as the box
    /// may be, or both the border that was asked for.
    #[test]
    fn a_boxs_own_lines_go_with_its_outline() {
        for fill in [r##"fill="#4e79a7" fill-opacity="0.820""##, r##"fill="#4e79a7" fill-opacity="0.400""##, r##"fill="url(#h)""##] {
            let marks = format!(r##"<rect x="100" y="60" width="50" height="200" {fill} stroke="#4e79a7" stroke-width="1.5"/>
<line x1="100" y1="120" x2="150" y2="120" stroke="#4e79a7" stroke-width="2.5"/>
<line x1="125" y1="60" x2="125" y2="20" stroke="#4e79a7" stroke-width="1.5"/>"##);
            let pen = |marks: &str, paper: &Paper| by_hand(marks, paper).iter()
                .map(|l| attr(l, "stroke").unwrap().to_string()).collect::<Vec<_>>();
            assert_eq!(pen(&marks, &paper()), [INK; 3], "{fill}");
            let bordered = marks.replace("stroke=\"#4e79a7\"", "stroke=\"navy\"");
            assert_eq!(pen(&bordered, &Paper { borders: vec!["navy".into()], ..paper() }), ["navy"; 3], "{fill}");
        }
    }

    #[test]
    fn one_layer_is_outlined_with_one_pen() {
        let tile = |x: f64, w: f64| format!(r##"<rect x="{x}" y="60" width="{w}" height="{w}" fill="tan" fill-opacity="0.820"/>"##);
        let nib = |tiles: &[String]| by_hand(&tiles.join("\n"), &paper()).iter()
            .map(|l| attr(l, "stroke-width").map(str::to_string)).collect::<Vec<_>>();
        // Bars, countries, and thousands of small faces, which an outline would cover.
        assert_eq!(nib(&[tile(0.0, 60.0), tile(60.0, 50.0)]), [Some("2.6".into()), Some("2.6".into())]);
        let small: Vec<String> = (0..9).map(|i| tile(f64::from(i) * 5.01, 5.0).replace("height=\"5\"", "height=\"5.1\"")).collect();
        assert!(nib(&small).iter().all(Option::is_none), "{:?}", nib(&small));
    }

    #[test]
    fn the_pen_is_chalk_on_a_dark_panel() {
        let bar = r##"<rect x="100" y="60" width="50" height="200" fill="#4e79a7" fill-opacity="0.820"/>"##;
        let drawn = &by_hand(bar, &Paper { panel: "#050a14".into(), ..paper() })[0];
        assert_eq!(attr(drawn, "stroke"), Some(CHALK));
    }

    #[test]
    fn a_word_is_drawn_and_never_wider_than_its_room() {
        let word = |t: &str| sketch(&format!(
            "<svg>\n<g font-size=\"16\" fill=\"#3c3c46\" text-anchor=\"middle\">\n<text x=\"200.00\" y=\"40.00\">{t}</text>\n</g>\n</svg>"), &paper());
        for t in ["Morocco", "WWW", "R&amp;D &lt;5&gt;", "Côte d'Ivoire", "Køge", "Łódź", "Straße", "−10.5", "≥ 3 × 10⁴"] {
            let svg = word(t);
            assert!(!svg.contains("<text"), "{svg}");
            let drawn = svg.lines().nth(2).unwrap();
            let scale = numbers(&drawn.split("scale(").nth(1).unwrap().replace(')', " "));
            let (wide, _) = lettering::write(&unescaped(t)).unwrap();
            assert!(wide * scale[0] <= estimate_text_width(&unescaped(t), 16.0) + 0.1, "{t}: {drawn}");
        }
        // A word the hand has no letters for keeps the reader's font, whole.
        let korean = word("서울 2007");
        assert!(korean.contains(">서울 2007</text>"), "{korean}");
        assert!(korean.contains(&format!("fill=\"{INK}\"")), "in the pen's color: {korean}");
    }

    #[test]
    fn a_title_on_two_lines_is_two_rows_of_letters() {
        let svg = sketch("<svg>\n<text x=\"9\" y=\"20\" font-size=\"16\"><tspan x=\"9\" y=\"20\">One</tspan><tspan x=\"9\" y=\"40\">Two</tspan></text>\n</svg>", &paper());
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        assert!(svg.contains("translate(9.0 18.6)") && svg.contains("translate(9.0 38.6)"), "{svg}");
    }

    #[test]
    fn every_command_the_renderer_writes_is_read() {
        let s = path("M 1 2 L 3 4 H 9 V 8 Q 1 1 2 2 C 1 1 2 2 5 5 A 4 4 0 1 0 9 9 Z M 0 0 L 1 1").unwrap();
        assert_eq!((s.len(), s[0].closed, s[1].closed), (2, true, false));
        assert_eq!(s[0].at.last(), Some(&(9.0, 9.0)), "an arc ends where it says");
        // A half turn of radius 50 is as far from its middle everywhere.
        for p in arc((0.0, 50.0), &[50.0, 50.0, 0.0, 0.0, 1.0], (100.0, 50.0)) {
            assert!(((p.0 - 50.0).hypot(p.1 - 50.0) - 50.0).abs() < 1e-6 && p.1 <= 50.0 + 1e-6, "{p:?}");
        }
        assert!(path("M 1 2 S 3 4 5 6").is_none(), "one it does not write is left alone");
    }
}
