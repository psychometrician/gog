//! What is already painted under a word: the ground a label's letters are read
//! against.
//!
//! **The drawing is asked, not the marks.** A label can sit on a bar, a cell, a
//! slice, a country or a dot, and on a translucent one over another. The panel's
//! drawing so far already holds every one of those shapes with its color and its
//! opacity, so it is read back from there. A mark has nothing to report, a new mark
//! cannot be forgotten, and what is read is what the reader sees (ruled 2026-12-22).
//!
//! Only filled shapes count. A stroke is too thin to be a word's ground, and a hatch
//! is thin lines over whatever its shape stands on.

use crate::color::{paints_nothing, parse_rgb};

/// The ground under one panel's labels.
pub(crate) struct Ground<'a> {
    /// The panel's background color, which a halo takes when it names none.
    pub(crate) color: &'a str,
    /// Where this panel begins in the drawing, as a byte offset. Panels never
    /// overlap, so nothing before it can be under a label of this one.
    pub(crate) from: usize,
    /// The earth's own edge on a map of the world, as places on the page: the ground
    /// ends there, inside the panel's rectangle. `None` where the panel is the ground.
    pub(crate) earth: Option<Vec<(f64, f64)>>,
}

impl Ground<'_> {
    /// Whether a box runs past the earth's own edge, or stands within `air` of it.
    /// The earth on the page has no hollow side, so a box with its corners inside is
    /// inside.
    pub(crate) fn past_the_earth(&self, (x0, y0, x1, y1): (f64, f64, f64, f64), air: f64) -> bool {
        let Some(edge) = &self.earth else { return false };
        let inside = |x: f64, y: f64| {
            (0..edge.len()).fold(false, |within, i| {
                let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
                let crosses = (a.1 > y) != (b.1 > y)
                    && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0;
                within != crosses
            })
        };
        [(x0 - air, y0 - air), (x1 + air, y0 - air), (x1 + air, y1 + air), (x0 - air, y1 + air)]
            .into_iter().any(|(x, y)| !inside(x, y))
    }
}

/// A word as it is drawn: a box about the point it turns on.
#[derive(Clone, Copy)]
pub(crate) struct Word {
    /// The point the word turns about, which is on its middle line.
    pub(crate) at: (f64, f64),
    /// Where the letters begin and end along the line, from that point.
    pub(crate) along: (f64, f64),
    /// Half the letters' height.
    pub(crate) half: f64,
    /// The turn in degrees, counterclockwise, as `style(angle = )` writes it.
    pub(crate) turn: f64,
}

impl Word {
    /// The word written at `(x, y)` on its baseline with the given anchor, `width`
    /// long and `2 * half` tall, turned by `turn`: degrees counterclockwise and the
    /// point it turns about, which need not be on the word.
    pub(crate) fn written(
        (x, y): (f64, f64), anchor: &str, width: f64, half: f64, turn: Option<(f64, f64, f64)>,
    ) -> Word {
        let along = match anchor {
            "start" => (0.0, width),
            "end" => (-width, 0.0),
            _ => (-width / 2.0, width / 2.0),
        };
        let (a, cx, cy) = turn.unwrap_or((0.0, x, y - half));
        let (s, c) = a.to_radians().sin_cos();
        let (dx, dy) = (x - cx, y - half - cy);
        Word { at: (cx + dx * c + dy * s, cy - dx * s + dy * c), along, half, turn: a }
    }

    /// The place `x` along the line and `y` down from it, on the page.
    fn on_page(&self, x: f64, y: f64) -> (f64, f64) {
        let (s, c) = self.turn.to_radians().sin_cos();
        (self.at.0 + x * c + y * s, self.at.1 - x * s + y * c)
    }

    /// The four corners of the word's own box, grown by `pad` on each side.
    pub(crate) fn corners(&self, pad: (f64, f64)) -> [(f64, f64); 4] {
        let (a, b, h) = (self.along.0 - pad.0, self.along.1 + pad.0, self.half + pad.1);
        [(a, -h), (b, -h), (b, h), (a, h)].map(|(x, y)| self.on_page(x, y))
    }

    /// The word's box grown by `pad`, its corners rounded to radius `r`, as a path.
    /// Written already turned rather than under a `transform`, so the drawing can be
    /// read back by [`inks`], which reads places and not transforms.
    pub(crate) fn box_path(&self, pad: (f64, f64), r: f64) -> String {
        let (a, b, h) = (self.along.0 - pad.0, self.along.1 + pad.0, self.half + pad.1);
        let r = r.min(h).min((b - a) / 2.0);
        let at = |x: f64, y: f64| {
            let (px, py) = self.on_page(x, y);
            format!("{px:.2},{py:.2}")
        };
        format!(
            "M{} L{} Q{} {} L{} Q{} {} L{} Q{} {} L{} Q{} {}Z",
            at(a + r, -h), at(b - r, -h), at(b, -h), at(b, -h + r),
            at(b, h - r), at(b, h), at(b - r, h),
            at(a + r, h), at(a, h), at(a, h - r),
            at(a, -h + r), at(a, -h), at(a + r, -h),
        )
    }

    /// The place on the word's box, grown by `pad`, that is nearest to `(px, py)`.
    pub(crate) fn nearest(&self, (px, py): (f64, f64), pad: (f64, f64)) -> (f64, f64) {
        let (s, c) = self.turn.to_radians().sin_cos();
        let (dx, dy) = (px - self.at.0, py - self.at.1);
        let (x, y) = (dx * c - dy * s, dx * s + dy * c);
        let h = self.half + pad.1;
        self.on_page(x.clamp(self.along.0 - pad.0, self.along.1 + pad.0), y.clamp(-h, h))
    }

    /// Places spread over the letters, close enough together that no cell a letter
    /// could sit in falls between two of them.
    fn places(&self) -> Vec<(f64, f64)> {
        let (a, b) = self.along;
        let n = ((b - a) / self.half.max(1.0)).ceil().clamp(4.0, 60.0) as usize;
        let mut out = Vec::with_capacity(3 * (n + 1));
        for i in 0..=n {
            // The outermost places stand just inside the letters.
            let x = a + (b - a) * (0.02 + 0.96 * i as f64 / n as f64);
            for y in [-0.8 * self.half, 0.0, 0.8 * self.half] {
                out.push(self.on_page(x, y));
            }
        }
        out
    }
}

/// The ink for each word: `dark` or `light`, whichever is clearer at the worst place
/// under that word ([`crate::color::clearer_ink`]). So a label half off its bar
/// keeps the ink that reads on both halves.
pub(crate) fn inks<'a>(drawn: &str, words: &[Word], dark: &'a str, light: &'a str) -> Vec<&'a str> {
    let places: Vec<Vec<(f64, f64)>> = words.iter().map(Word::places).collect();
    let mut near = Near::of(&places);
    let (shapes, moments) = read(drawn, &mut near);
    // One reading, unless the words are drawn once over the moving layers of a
    // `play`, when each is read at every moment.
    let moments: Vec<Option<usize>> = if moments == 0 { vec![None] } else { (0..moments).map(Some).collect() };
    places.iter().zip(&near.under).map(|(places, under)| {
        let mut colors = Vec::new();
        for &moment in &moments {
            for &at in places {
                match color_at(&shapes, under, moment, at) {
                    Some(rgb) => colors.push(rgb),
                    // A color nothing here can read, such as `rgb(…)`: the default.
                    None => return dark,
                }
            }
        }
        crate::color::clearer_ink(&colors, dark, light)
    }).collect()
}

/// Which shapes lie under which words, found by place: the words are sorted into a
/// coarse grid, and a shape is held against the words of the cells it covers. A
/// drawing of 300,000 dots with 200 names would otherwise be searched whole for
/// each name.
struct Near {
    words: Vec<Box4>,
    whole: Box4,
    cells: Vec<Vec<usize>>,
    /// The shapes under each word, in drawing order.
    under: Vec<Vec<usize>>,
}

/// Cells along each side of the grid.
const SIDE: usize = 48;

impl Near {
    fn of(places: &[Vec<(f64, f64)>]) -> Near {
        let words: Vec<Box4> = places.iter().map(|p| {
            let mut b = Box4::EMPTY;
            p.iter().for_each(|&(x, y)| b.take(x, y));
            b
        }).collect();
        let mut whole = Box4::EMPTY;
        for b in &words {
            whole.take(b.0, b.2);
            whole.take(b.1, b.3);
        }
        let mut near = Near { under: vec![Vec::new(); words.len()], cells: vec![Vec::new(); SIDE * SIDE], whole, words };
        for w in 0..near.words.len() {
            let (cols, rows) = near.covers(&near.words[w]);
            for r in rows {
                for c in cols.clone() {
                    near.cells[r * SIDE + c].push(w);
                }
            }
        }
        near
    }

    /// The columns and rows of the grid a box covers.
    fn covers(&self, b: &Box4) -> (std::ops::RangeInclusive<usize>, std::ops::RangeInclusive<usize>) {
        let cell = |v: f64, lo: f64, hi: f64| {
            (((v - lo) / (hi - lo).max(1e-9) * SIDE as f64).max(0.0) as usize).min(SIDE - 1)
        };
        let Box4(l, r, t, d) = self.whole;
        (cell(b.0, l, r)..=cell(b.1, l, r), cell(b.2, t, d)..=cell(b.3, t, d))
    }

    /// Note shape `i` under every word its bounds meet, and say whether there was one.
    fn takes(&mut self, i: usize, bounds: &Box4) -> bool {
        if !bounds.meets(&self.whole) {
            return false;
        }
        let mut any = false;
        let (cols, rows) = self.covers(bounds);
        for r in rows {
            for c in cols.clone() {
                for &w in &self.cells[r * SIDE + c] {
                    // A word in several of the cells is noted once.
                    if self.under[w].last() != Some(&i) && bounds.meets(&self.words[w]) {
                        self.under[w].push(i);
                        any = true;
                    }
                }
            }
        }
        any
    }
}

/// A bounding box: left, right, top, bottom.
#[derive(Clone, Copy)]
struct Box4(f64, f64, f64, f64);

impl Box4 {
    const EMPTY: Box4 = Box4(f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    fn take(&mut self, x: f64, y: f64) {
        *self = Box4(self.0.min(x), self.1.max(x), self.2.min(y), self.3.max(y));
    }
    fn meets(&self, o: &Box4) -> bool {
        self.0 <= o.1 && o.0 <= self.1 && self.2 <= o.3 && o.2 <= self.3
    }
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        (self.0..=self.1).contains(&x) && (self.2..=self.3).contains(&y)
    }
}

enum Outline {
    Rect,
    Circle(f64, f64, f64),
    /// Closed rings, and whether they fill by the even-odd rule.
    Rings(Vec<Vec<(f64, f64)>>, bool),
}

struct Shape {
    outline: Outline,
    bounds: Box4,
    /// `None` for a color with no RGB to read.
    rgb: Option<u32>,
    alpha: f64,
    /// Which moment of a `play` it belongs to, by the order the moments are written.
    /// `None` for a shape that is on show at every moment.
    moment: Option<usize>,
}

impl Shape {
    fn holds(&self, at: (f64, f64)) -> bool {
        if !self.bounds.holds(at) {
            return false;
        }
        match &self.outline {
            Outline::Rect => true,
            Outline::Circle(cx, cy, r) => (at.0 - cx).hypot(at.1 - cy) <= *r,
            Outline::Rings(rings, even_odd) => {
                let (mut winding, mut crossings) = (0i32, 0u32);
                for ring in rings {
                    for (i, &(x1, y1)) in ring.iter().enumerate() {
                        let (x0, y0) = ring[(i + ring.len() - 1) % ring.len()];
                        if (y0 > at.1) != (y1 > at.1)
                            && at.0 < x0 + (at.1 - y0) / (y1 - y0) * (x1 - x0)
                        {
                            crossings += 1;
                            winding += if y1 > y0 { 1 } else { -1 };
                        }
                    }
                }
                if *even_odd { crossings % 2 == 1 } else { winding != 0 }
            }
        }
    }
}

/// The color on show at one place and moment: each shape there laid over the ones
/// drawn before it, on a white page.
fn color_at(shapes: &[Shape], under: &[usize], moment: Option<usize>, at: (f64, f64)) -> Option<u32> {
    let mut color = Some([255.0f64; 3]);
    for s in under.iter().filter_map(|&i| shapes.get(i)) {
        if (s.moment.is_some() && s.moment != moment) || !s.holds(at) {
            continue;
        }
        color = match (s.rgb, color) {
            (Some(rgb), under) if under.is_some() || s.alpha > 0.99 => {
                let over = [rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff].map(f64::from);
                let under = under.unwrap_or(over);
                Some([0, 1, 2].map(|k| under[k] + (over[k] - under[k]) * s.alpha))
            }
            _ => None,
        };
    }
    color.map(|c| c.iter().fold(0, |rgb, v| rgb << 8 | v.round() as u32))
}

/// Every filled shape of the drawing that lies under a word, in drawing order, and
/// how many moments of a `play` the words are drawn over.
fn read(drawn: &str, near: &mut Near) -> (Vec<Shape>, usize) {
    struct Group { first: usize, opacity: f64, moment: bool }
    let mut shapes: Vec<Shape> = Vec::new();
    let mut open: Vec<Group> = Vec::new();
    let mut count = 0usize;
    let mut rest = drawn;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let name = tag.split([' ', '/']).next().unwrap_or("");
        match name {
            // Cut by, or drawn as a texture: neither paints where it is written.
            "defs" | "clipPath" if !tag.ends_with('/') => {
                let close = format!("</{name}>");
                rest = rest.find(&close).map_or("", |i| &rest[i + close.len()..]);
            }
            "g" if !tag.ends_with('/') => open.push(Group {
                first: shapes.len(),
                opacity: number(tag, "opacity").unwrap_or(1.0),
                moment: attr(tag, "display").is_some(),
            }),
            // A closing tag begins with the slash, so its name reads as empty.
            "" if tag == "/g" => {
                if let Some(g) = open.pop() {
                    for s in &mut shapes[g.first..] {
                        s.alpha *= g.opacity;
                        if g.moment { s.moment = Some(count); }
                    }
                    count += usize::from(g.moment);
                }
            }
            "rect" | "circle" | "polygon" | "path" => {
                if let Some(s) = shape(name, tag) {
                    if near.takes(shapes.len(), &s.bounds) { shapes.push(s); }
                }
            }
            _ => {}
        }
    }
    // Words inside a moment are on show with that moment alone, and `None` leaves
    // every closed one out. A group still open holds the words too, so its opacity
    // fades both and changes neither's reading.
    if open.iter().any(|g| g.moment) {
        count = 0;
    }
    (shapes, count)
}

fn shape(name: &str, tag: &str) -> Option<Shape> {
    let fill = attr(tag, "fill")?;
    if fill.starts_with("url(") || paints_nothing(fill) {
        return None;
    }
    let mut bounds = Box4::EMPTY;
    let outline = match name {
        "rect" => {
            let (x, y) = (number(tag, "x").unwrap_or(0.0), number(tag, "y").unwrap_or(0.0));
            bounds.take(x, y);
            bounds.take(x + number(tag, "width")?, y + number(tag, "height")?);
            Outline::Rect
        }
        "circle" => {
            let (cx, cy, r) = (number(tag, "cx")?, number(tag, "cy")?, number(tag, "r")?);
            bounds.take(cx - r, cy - r);
            bounds.take(cx + r, cy + r);
            Outline::Circle(cx, cy, r)
        }
        _ => {
            let rings = if name == "polygon" {
                let v: Vec<f64> = numbers(attr(tag, "points")?);
                vec![v.chunks_exact(2).map(|p| (p[0], p[1])).collect()]
            } else {
                rings(attr(tag, "d")?)
            };
            for &(x, y) in rings.iter().flatten() {
                bounds.take(x, y);
            }
            Outline::Rings(rings, attr(tag, "fill-rule") == Some("evenodd"))
        }
    };
    Some(Shape {
        outline, bounds, rgb: parse_rgb(fill),
        alpha: number(tag, "fill-opacity").unwrap_or(1.0) * crate::color::hex_alpha(fill),
        moment: None,
    })
}

/// An attribute's value, as this renderer writes one: a space, the name, `="…"`.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let i = rest.find(name)?;
        let after = &rest[i + name.len()..];
        if rest[..i].ends_with(' ') && after.starts_with("=\"") {
            return after[2..].split('"').next();
        }
        rest = after;
    }
}

fn number(tag: &str, name: &str) -> Option<f64> {
    attr(tag, name)?.parse().ok()
}

fn numbers(s: &str) -> Vec<f64> {
    s.split([' ', ',']).filter(|w| !w.is_empty()).filter_map(|w| w.parse().ok()).collect()
}

/// A path's rings as polygons, its curves cut into short straight pieces. The marks
/// write absolute commands only.
fn rings(d: &str) -> Vec<Vec<(f64, f64)>> {
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut rest = d;
    while let Some(i) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        let command = rest.as_bytes()[i];
        rest = &rest[i + 1..];
        let end = rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let v = numbers(&rest[..end]);
        rest = &rest[end..];
        if command == b'M' {
            out.push(v.chunks_exact(2).map(|p| (p[0], p[1])).collect());
            continue;
        }
        let Some(ring) = out.last_mut() else { continue };
        let from = |ring: &Vec<(f64, f64)>| ring.last().copied().unwrap_or((0.0, 0.0));
        match command {
            b'L' => ring.extend(v.chunks_exact(2).map(|p| (p[0], p[1]))),
            b'H' => for x in v { let y = from(ring).1; ring.push((x, y)); },
            b'V' => for y in v { let x = from(ring).0; ring.push((x, y)); },
            b'Q' => for p in v.chunks_exact(4) {
                let a = from(ring);
                curve(ring, |t| {
                    let u = 1.0 - t;
                    (u * u * a.0 + 2.0 * u * t * p[0] + t * t * p[2],
                     u * u * a.1 + 2.0 * u * t * p[1] + t * t * p[3])
                });
            },
            b'C' => for p in v.chunks_exact(6) {
                let a = from(ring);
                curve(ring, |t| {
                    let u = 1.0 - t;
                    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    (b0 * a.0 + b1 * p[0] + b2 * p[2] + b3 * p[4],
                     b0 * a.1 + b1 * p[1] + b2 * p[3] + b3 * p[5])
                });
            },
            b'A' => for p in v.chunks_exact(7) { arc(ring, p) },
            _ => {}
        }
    }
    out
}

fn curve(ring: &mut Vec<(f64, f64)>, at: impl Fn(f64) -> (f64, f64)) {
    ring.extend((1..=16).map(|i| at(i as f64 / 16.0)));
}

/// A circular arc, the only kind the marks write: from the ring's last point to
/// `p[5], p[6]` at radius `p[0]`, by the large-arc and sweep flags `p[3]`, `p[4]`.
fn arc(ring: &mut Vec<(f64, f64)>, p: &[f64]) {
    let (x0, y0) = ring.last().copied().unwrap_or((0.0, 0.0));
    let (x1, y1) = (p[5], p[6]);
    let (dx, dy) = (x1 - x0, y1 - y0);
    let chord = dx.hypot(dy);
    if chord < 1e-9 || p[0] < 1e-9 {
        ring.push((x1, y1));
        return;
    }
    // A radius too short to reach is stretched until it does, as SVG says.
    let r = p[0].max(chord / 2.0);
    let (large, sweep) = (p[3] != 0.0, p[4] != 0.0);
    let off = (r * r - chord * chord / 4.0).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = ((x0 + x1) / 2.0 - dy / chord * off, (y0 + y1) / 2.0 + dx / chord * off);
    let (a, b) = ((y0 - cy).atan2(x0 - cx), (y1 - cy).atan2(x1 - cx));
    let full = std::f64::consts::TAU;
    let span = if sweep { (b - a).rem_euclid(full) } else { -(a - b).rem_euclid(full) };
    let n = (span.abs() / 0.1).ceil().max(1.0) as usize;
    ring.extend((1..=n).map(|i| {
        let t = a + span * i as f64 / n as f64;
        (cx + r * t.cos(), cy + r * t.sin())
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(x: f64, y: f64) -> Word {
        Word { at: (x, y), along: (-8.0, 8.0), half: 4.0, turn: 0.0 }
    }
    fn ink(drawn: &str, w: Word) -> &'static str {
        inks(drawn, &[w], "#28283a", "#ffffff")[0]
    }

    #[test]
    fn every_outline_the_marks_write_is_read() {
        let navy = r##"fill="navy" fill-opacity="1.000""##;
        for shape in [
            format!(r##"<rect x="0" y="0" width="100" height="100" {navy}/>"##),
            format!(r##"<circle cx="50" cy="50" r="30" {navy}/>"##),
            format!(r##"<polygon points="0,0 100,0 100,100 0,100" {navy}/>"##),
            format!(r##"<path d="M0,0 L100,0 L100,100 L0,100 Z" {navy}/>"##),
            format!(r##"<path d="M 0 0 H 100 V 100 H 0 Z" {navy}/>"##),
            format!(r##"<path d="M 0,20 C 40,0 60,0 100,20 L 100,80 C 60,100 40,100 0,80 Z" {navy}/>"##),
            format!(r##"<path d="M 0 50 Q 50 -60 100 50 Q 50 160 0 50 Z" {navy}/>"##),
            format!(r##"<path d="M 20 50 A 30 30 0 1 1 80 50 A 30 30 0 1 1 20 50 Z" {navy}/>"##),
            format!(r##"<path d="M 50 0 A 50 50 0 0 1 100 50 A 50 50 0 1 1 50 0 Z" {navy}/>"##),
        ] {
            assert_eq!(ink(&shape, word(50.0, 50.0)), "#ffffff", "{shape}");
            assert_eq!(ink(&shape, word(150.0, 50.0)), "#28283a", "{shape}");
        }
        // The hole of a ring is not painted.
        let hole = format!(r##"<path d="M0,0 L100,0 L100,100 L0,100 Z M30,30 L70,30 L70,70 L30,70 Z" fill-rule="evenodd" {navy}/>"##);
        assert_eq!(ink(&hole, word(50.0, 50.0)), "#28283a");
        assert_eq!(ink(&hole, word(50.0, 15.0)), "#ffffff");
    }

    #[test]
    fn the_worst_place_under_the_word_decides() {
        let bar = r##"<rect x="0" y="0" width="50" height="100" fill="navy"/>"##;
        assert_eq!(ink(bar, word(25.0, 50.0)), "#ffffff");
        assert_eq!(ink(bar, word(50.0, 50.0)), "#28283a", "half on the bar, half on the page");
        // Turned upright, the same word is narrow enough to stand on it.
        assert_eq!(ink(bar, Word { turn: 90.0, ..word(40.0, 50.0) }), "#ffffff");
        assert_eq!(ink(bar, word(44.0, 50.0)), "#28283a");
    }

    #[test]
    fn a_shape_is_read_as_it_shows() {
        let at = || word(50.0, 50.0);
        let rect = |fill: &str| format!(r##"<rect x="0" y="0" width="100" height="100" {fill}/>"##);
        let navy = rect(r##"fill="navy""##);
        assert_eq!(ink(&rect(r##"fill="navy" fill-opacity="0.2""##), at()), "#28283a", "translucent");
        assert_eq!(ink(&format!("{navy}{}", rect(r##"fill="white""##)), at()), "#28283a", "covered");
        for nothing in [r##"fill="none" stroke="navy""##, r##"fill="url(#hatch)""##, r##"fill="#00000000""##, ""] {
            assert_eq!(ink(&rect(nothing), at()), "#28283a", "{nothing}");
        }
        assert_eq!(ink(&rect(r##"fill="rgb(0,0,80)""##), at()), "#28283a", "a color not read");
        assert_eq!(ink(&format!(r##"<clipPath id="c">{navy}</clipPath>"##), at()), "#28283a");
        assert_eq!(ink(&format!(r##"<g opacity="0.150">{navy}</g>"##), at()), "#28283a", "a faded pass");
        assert_eq!(ink(&format!(r##"<g opacity="0.150">{navy}"##), at()), "#ffffff", "faded together");
    }

    #[test]
    fn a_word_over_a_play_reads_at_every_moment_it_is_on_show() {
        let frame = |shown: &str, fill: &str| format!(
            r##"<g display="{shown}"><rect x="0" y="0" width="100" height="100" fill="{fill}"/></g>"##);
        let at = || word(50.0, 50.0);
        let (dark, pale) = (frame("inline", "navy"), frame("none", "white"));
        assert_eq!(ink(&format!("{dark}{}", frame("none", "navy")), at()), "#ffffff");
        assert_eq!(ink(&format!("{dark}{pale}"), at()), "#28283a", "one label over both");
        // Inside a moment, the other moments are not on show.
        let inside = format!(r##"{pale}<g display="none"><rect x="0" y="0" width="100" height="100" fill="navy"/>"##);
        assert_eq!(ink(&inside, at()), "#ffffff");
    }
}
