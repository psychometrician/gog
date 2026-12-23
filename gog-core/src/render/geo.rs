//! The `map` coordinate space — the sphere flattened onto the page.
//!
//! Wilkinson files cartography under ch. 13 §13.3.1.3, "Mapping the Sphere to 2D
//! Euclidean Space", the same section family as the nested space `nest` came
//! from. What makes this the cheapest of the four spaces to build is that it is
//! an ordinary *coordinate transform*: longitude and latitude go in, projected
//! positions come out, and everything downstream — extent fitting, ticks, the
//! marks, the legends — is the flat renderer doing exactly what it always does.
//! `polar` bends the normalized plane and `space` projects a cube, so both have
//! to be understood by the code that draws. This does not. A mark learns nothing.
//!
//! **Two projections, named by what they preserve** (spec §15). A projection
//! family behind one parameter is allowed here for the reason `scale = "log"` is
//! allowed and `smooth(method = )` is refused: each value is *one orthogonal
//! meaning* rather than a different thing wearing one name. Preserving area and
//! preserving angle are the two things a flattened sphere can do and cannot do
//! at once — Tissot's theorem — so the parameter names the choice a reader
//! actually makes, not the cartographer whose name the formula carries.
//!
//! Neither projection takes a further parameter, which is the constraint that
//! chose them. Albers is the usual equal-area answer for a single country and it
//! needs two standard parallels; a knob on a knob is the enumeration §5 exists to
//! stop, so it is out and stays out.
//!
//! **An equal-area map is centered on what it shows** (ruled 2026-12-23). Any flat
//! map bends shapes more the farther a place is from its middle, and the middle was
//! always longitude 0: a map of Korea leaned to the right, and a map of the United
//! States leaned to the left. So a map of up to half the way around the earth is
//! drawn by [`lambert`] about the middle of its own window, which needs no
//! parameter, since the window is the answer. A wider one is a map of the world and
//! stays in Equal Earth. Half is measured rather than chosen: over windows of every
//! width, the first bends shapes less on average up to 180 degrees of longitude,
//! and the second bends them less past it.

use crate::ir::{MapView, Preserve};

/// Degrees to radians.
const RAD: f64 = std::f64::consts::PI / 180.0;

/// The latitude where Mercator is cut off, in degrees.
///
/// Mercator sends the poles to infinity, so it must stop somewhere, and the
/// number is not arbitrary: at this latitude the projected `y` reaches ±π, which
/// is exactly half the ±π..π that longitude spans, so the world comes out square.
/// It is the same cut every web map makes, for the same reason.
///
/// A row beyond it is **clamped and reported**, never dropped and never silently
/// moved — a plot that quietly relocated Svalbard would be the silent drop §12
/// forbids, and one that dropped it would misreport *n*.
pub(crate) const MERCATOR_LIMIT: f64 = 85.051_128_779_806_59;

/// Equal Earth's four polynomial coefficients and the constant that authalically
/// squashes latitude, from Šavrič, Patterson & Jenny (2018).
const A1: f64 = 1.340_264;
const A2: f64 = -0.081_106;
const A3: f64 = 0.000_893;
const A4: f64 = 0.003_796;
/// √3⁄2 — the authalic factor, `sin θ = M sin φ`, which is what makes the
/// projection exactly equal-area before the polynomial reshapes it.
const M: f64 = 0.866_025_403_784_438_6;

/// The widest stretch of longitude, in degrees, that is a region rather than a map
/// of the world: half the way around the earth (the module's note says why).
const REGION_WIDTH: f64 = 180.0;

/// Which of the three formulas a map is drawn by.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Flat {
    /// Equal Earth, the equal-area map of the world.
    World,
    /// Lambert's azimuthal map, the equal-area map of anything smaller.
    Region,
    /// Mercator, the map that keeps angles, whatever it shows.
    Angle,
}

/// One plot's projection: how a (longitude, latitude) pair in degrees becomes a
/// position on the flat page.
///
/// Built once per plot and shared, the way `Polar` and `project::Scene` are, so
/// a point, the path through it and a label beside it cannot disagree about where
/// a place is, and neither can two panels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Geo {
    flat: Flat,
    /// The middle of the map, in degrees. The latitude is read by a region alone.
    lon0: f64,
    lat0: f64,
}

/// The middle of the turn a stretch of longitude is counted in: 0 for -180 to 180, 180
/// for 0 to 360, and its own middle for any other within one turn.
fn turn_middle((west, east): (f64, f64)) -> f64 {
    match east - west <= 360.0 {
        _ if west >= -180.0 && east <= 180.0 => 0.0,
        _ if west >= 0.0 && east <= 360.0 => 180.0,
        true => (west + east) / 2.0,
        false => 0.0,
    }
}

/// The turn a map's longitudes are counted in where `limits` states both ends.
///
/// **A stated window is a part of the earth, not a range of the column** (ruled
/// 2026-12-23). -178 and 182 are one place, so a map from 163 to 195 holds a row at
/// -178, and one from -30 to 330 holds the Americas of a table that counts from -180.
/// Read on the table's own count, those were left out, and the message asked for wider
/// limits than the whole earth. An open end says nothing about the count, so it is read
/// on the table's.
pub(crate) fn window_turn(limits: (Option<f64>, Option<f64>)) -> Option<(f64, f64)> {
    let (Some(west), Some(east)) = limits else { return None };
    (west < east && east - west <= 360.0 + 1e-9).then(|| {
        let middle = turn_middle((west, east));
        (middle - 180.0, middle + 180.0)
    })
}

/// A longitude counted within a turn of 360 degrees.
pub(crate) fn within_turn(lon: f64, turn: (f64, f64)) -> f64 {
    match lon >= turn.0 && lon <= turn.1 {
        true => lon,
        false => lon - 360.0 * ((lon - (turn.0 + turn.1) / 2.0) / 360.0).round(),
    }
}

/// Whether the equal-area map of this stretch of longitude is one of a region.
pub(crate) fn is_region(view: &MapView, (west, east): (f64, f64)) -> bool {
    matches!(view.preserve, Preserve::Area) && east - west <= REGION_WIDTH
}

/// The latitude past which a map cannot draw, which is Mercator's cut and nothing
/// else's: both equal-area maps reach the poles.
pub(crate) fn lat_limit(view: &MapView) -> Option<f64> {
    match view.preserve {
        Preserve::Area => None,
        Preserve::Angle => Some(MERCATOR_LIMIT),
    }
}

impl Geo {
    /// The projection for a map that shows `lon` by `lat`, each a low and a high end
    /// in degrees.
    ///
    /// **A map of the world is centered on the middle of the count its table uses**: on
    /// 0 degrees for longitudes from -180 to 180, on 180 for 0 to 360, and on the middle
    /// of the values for a table that starts anywhere else, as one cut in the Atlantic
    /// does. A world table's shapes are cut at the seam opposite that middle, so no other
    /// place keeps them whole. The first form centered every table on 0, so a world
    /// counted from 0 to 360 was drawn out to twice the width the projection is defined
    /// for, and everything past 180 leaned.
    pub(crate) fn new(view: &MapView, lon: (f64, f64), lat: (f64, f64)) -> Self {
        let (flat, lon0, lat0) = match view.preserve {
            Preserve::Angle => (Flat::Angle, 0.0, 0.0),
            Preserve::Area if is_region(view, lon) => (
                Flat::Region,
                (lon.0 + lon.1) / 2.0,
                ((lat.0 + lat.1) / 2.0).clamp(-90.0, 90.0),
            ),
            Preserve::Area => (Flat::World, turn_middle(lon), 0.0),
        };
        Geo { flat, lon0, lat0 }
    }

    /// Where a place lands, in projected units.
    ///
    /// The units are the unit sphere's rather than the page's, and that is
    /// deliberate: the caller fits the panel to the projected extent, so only the
    /// **ratio** between the two axes has to be right, and it is. Returning
    /// pixels here would put the layout inside the projection, where two
    /// different callers could disagree about it.
    pub(crate) fn project(&self, lon: f64, lat: f64) -> (f64, f64) {
        match self.flat {
            Flat::World => equal_earth(lon - self.lon0, lat),
            Flat::Region => lambert(lon - self.lon0, lat, self.lat0),
            Flat::Angle => mercator(lon, lat),
        }
    }

    /// The place a projected position stands for, or `None` past the edge of the
    /// earth. The longitude is counted from the map's middle, so it is within half a
    /// turn of it and may run past 180.
    pub(crate) fn place(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        match self.flat {
            Flat::Region => {
                let r = x.hypot(y);
                if r > 2.0 {
                    return None;
                }
                if r < 1e-12 {
                    return Some((self.lon0, self.lat0));
                }
                let (sin_c, cos_c) = (2.0 * (r / 2.0).asin()).sin_cos();
                let (sin0, cos0) = (self.lat0 * RAD).sin_cos();
                let lat = (cos_c * sin0 + y * sin_c * cos0 / r).clamp(-1.0, 1.0).asin();
                let lon = (x * sin_c).atan2(r * cos0 * cos_c - y * sin0 * sin_c);
                Some((self.lon0 + lon / RAD, lat / RAD))
            }
            Flat::World | Flat::Angle => {
                let lat = self.lat_at_y(y);
                let lon = self.lon_at(x, lat);
                (self.flat == Flat::Angle || (lon - self.lon0).abs() <= 180.0).then_some((lon, lat))
            }
        }
    }

    /// The middle of the map, as (longitude, latitude).
    pub(crate) fn middle(&self) -> (f64, f64) {
        (self.lon0, self.lat0)
    }

    /// Whether this projection has a latitude it cannot draw past ([`lat_limit`]).
    pub(crate) fn limit(&self) -> Option<f64> {
        (self.flat == Flat::Angle).then_some(MERCATOR_LIMIT)
    }

    /// The latitude a projected `y` stands for on a map whose parallels are straight:
    /// a panel's edges are projected numbers, and a meridian is drawn and ticked
    /// between the latitudes at those edges. Such a map places `y` by
    /// latitude alone and raises it with latitude, so halving the interval finds it;
    /// fifty halvings leave it far below a pixel. Clamped to the drawable range.
    pub(crate) fn lat_at_y(&self, y: f64) -> f64 {
        let cap = self.limit().unwrap_or(90.0);
        let (mut lo, mut hi) = (-cap, cap);
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if self.project(self.lon0, mid).1 < y { lo = mid } else { hi = mid }
        }
        (lo + hi) / 2.0
    }

    /// The longitude a projected `x` stands for at a given latitude, on a map whose
    /// parallels are straight, the inverse a
    /// meridian `rule` needs: its frame reaches the mark already projected, at the
    /// latitude its row was placed at, and the curve is drawn from the longitude.
    /// Such a map places `x` in proportion to longitude along one parallel,
    /// so the inverse is one division.
    pub(crate) fn lon_at(&self, x: f64, lat: f64) -> f64 {
        let per_degree = self.project(self.lon0 + 1.0, lat).0;
        self.lon0 + if per_degree.abs() < 1e-12 { 0.0 } else { x / per_degree }
    }

    /// Whether a meridian is a straight line on the page: under Mercator a
    /// longitude has one `x` at every latitude, and on an equal-area map it bends.
    pub(crate) fn straight_meridians(&self) -> bool {
        self.flat == Flat::Angle
    }

    /// Whether a parallel is a straight line on the page. It is on a map of the world
    /// and under Mercator, and bends around the pole on a map of a region.
    pub(crate) fn straight_parallels(&self) -> bool {
        self.flat != Flat::Region
    }

    /// Whether this is the equal-area map of the world, whose edge is the earth's own.
    pub(crate) fn is_world(&self) -> bool {
        self.flat == Flat::World
    }

    /// The edge of a map of the world between two parallels, as one closed ring in
    /// projected units: up the meridian half a turn west of the middle, along the
    /// northern parallel, down the one half a turn east, and back.
    pub(crate) fn edge(&self, (south, north): (f64, f64)) -> Vec<(f64, f64)> {
        let up = (0..=LINE_STEPS).map(|k| south + (north - south) * k as f64 / LINE_STEPS as f64);
        let west = up.clone().map(|lat| self.project(self.lon0 - 180.0, lat));
        west.chain(up.rev().map(|lat| self.project(self.lon0 + 180.0, lat))).collect()
    }

    /// Whether the map has a seam: a meridian that is both its left and its right
    /// edge. A region has none, since it reaches at most half the way around.
    pub(crate) fn has_seam(&self) -> bool {
        self.flat != Flat::Region
    }

    /// The degrees a panel's rectangle shows, as (west, east) and (south, north).
    ///
    /// Read off the rectangle's own edge, since neither coordinate has a high or a low
    /// inside it but at a pole. A rectangle that holds a pole shows every longitude,
    /// and so does one that reaches past the edge of the earth.
    pub(crate) fn reach(&self, xs: (f64, f64), ys: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        const STEPS: usize = 48;
        let turn = (self.lon0 - 180.0, self.lon0 + 180.0);
        let (mut lon, mut lat) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
        for k in 0..=STEPS {
            let t = k as f64 / STEPS as f64;
            let (x, y) = (xs.0 + (xs.1 - xs.0) * t, ys.0 + (ys.1 - ys.0) * t);
            for at in [(x, ys.0), (x, ys.1), (xs.0, y), (xs.1, y)] {
                match self.place(at.0, at.1) {
                    Some((l, p)) => {
                        lon = (lon.0.min(l), lon.1.max(l));
                        lat = (lat.0.min(p), lat.1.max(p));
                    }
                    None if self.flat == Flat::Region => return (turn, (-90.0, 90.0)),
                    None => lon = if at.0 < 0.0 { (turn.0, lon.1.max(turn.0)) } else { (lon.0.min(turn.1), turn.1) },
                }
            }
        }
        if self.flat == Flat::Region {
            for pole in [-90.0, 90.0] {
                let (x, y) = self.project(self.lon0, pole);
                if x > xs.0 && x < xs.1 && y > ys.0 && y < ys.1 {
                    lon = turn;
                    lat = (lat.0.min(pole), lat.1.max(pole));
                }
            }
        }
        (lon, lat)
    }

    /// The meridian at `lon`, as the strokes of it inside a panel, in projected units.
    /// `reach` is what the panel shows ([`Geo::reach`]), so the curve is sampled as
    /// finely across a town as across a continent.
    pub(crate) fn meridian(
        &self, lon: f64, reach: ((f64, f64), (f64, f64)), xs: (f64, f64), ys: (f64, f64),
    ) -> Vec<Vec<(f64, f64)>> {
        let (s, n) = reach.1;
        let line = (0..=LINE_STEPS).map(|k| self.project(lon, s + (n - s) * k as f64 / LINE_STEPS as f64));
        inside(&line.collect::<Vec<_>>(), xs, ys)
    }

    /// The parallel at `lat`, by [`Geo::meridian`]'s rule.
    pub(crate) fn parallel(
        &self, lat: f64, reach: ((f64, f64), (f64, f64)), xs: (f64, f64), ys: (f64, f64),
    ) -> Vec<Vec<(f64, f64)>> {
        let (w, e) = reach.0;
        let line = (0..=LINE_STEPS).map(|k| self.project(w + (e - w) * k as f64 / LINE_STEPS as f64, lat));
        inside(&line.collect::<Vec<_>>(), xs, ys)
    }

    /// The projected span of a domain stated in degrees (spec §10).
    ///
    /// `limits` on a map is written in degrees and the panel is fitted in projected
    /// units, so the stated box has to be projected before it can bound the panel.
    /// It was not: `x(lon, limits = c(-12, 40))` handed -12..40 to an axis whose
    /// whole world spans about ±2.7, so every mark collapsed toward one point and
    /// the tick labels piled up on it, drawn without a word.
    ///
    /// A latitude alone places `y` on a map whose parallels are straight, so a stated
    /// latitude is projected directly there. A longitude's `x` also depends on the
    /// latitude under Equal Earth, whose meridians bend inward toward the poles, so
    /// each stated end takes its outermost `x` across the latitudes the panel covers:
    /// the stated ones, or the data's where an end is left open. An open end stays
    /// open, for the data to fill as it does on every other axis.
    ///
    /// On a map of a region both lines bend, so a stated end is the outermost
    /// place of the whole box, `data_lon` and `data_lat` filling the open ends.
    pub(crate) fn project_domain(
        &self,
        lon: (Option<f64>, Option<f64>),
        lat: (Option<f64>, Option<f64>),
        data_lon: (f64, f64),
        data_lat: (f64, f64),
    ) -> ((Option<f64>, Option<f64>), (Option<f64>, Option<f64>)) {
        if self.flat == Flat::Region {
            const STEPS: usize = 64;
            let (w, e) = (lon.0.unwrap_or(data_lon.0), lon.1.unwrap_or(data_lon.1));
            let (s, n) = (lat.0.unwrap_or(data_lat.0).clamp(-90.0, 90.0),
                          lat.1.unwrap_or(data_lat.1).clamp(-90.0, 90.0));
            let edge: Vec<(f64, f64)> = (0..=STEPS).flat_map(|k| {
                let t = k as f64 / STEPS as f64;
                let (l, p) = (w + (e - w) * t, s + (n - s) * t);
                [(l, s), (l, n), (w, p), (e, p)]
            }).map(|(l, p)| self.project(l, p)).collect();
            let ends = |of: fn(&(f64, f64)) -> f64| edge.iter().map(of)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
            let (x, y) = (ends(|p| p.0), ends(|p| p.1));
            return ((lon.0.map(|_| x.0), lon.1.map(|_| x.1)), (lat.0.map(|_| y.0), lat.1.map(|_| y.1)));
        }
        let cap = self.limit().unwrap_or(90.0);
        let south = lat.0.unwrap_or(data_lat.0).clamp(-cap, cap);
        let north = lat.1.unwrap_or(data_lat.1).clamp(-cap, cap);
        // A meridian is widest where it meets the equator, so the equator is
        // sampled whenever the band crosses it.
        let mut band: Vec<f64> =
            (0..=64).map(|i| south + (north - south) * i as f64 / 64.0).collect();
        if south < 0.0 && north > 0.0 {
            band.push(0.0);
        }
        let west = lon.0.map(|l| {
            band.iter().map(|&p| self.project(l, p).0).fold(f64::INFINITY, f64::min)
        });
        let east = lon.1.map(|l| {
            band.iter().map(|&p| self.project(l, p).0).fold(f64::NEG_INFINITY, f64::max)
        });
        let y = |l: Option<f64>| l.map(|v| self.project(self.lon0, v.clamp(-cap, cap)).1);
        ((west, east), (y(lat.0), y(lat.1)))
    }
}

/// **Equal Earth** (Šavrič, Patterson & Jenny 2018) — equal-area, and the default.
///
/// A choropleth is read by area: a reader compares how much ink a region has, so
/// a projection that inflates Greenland tells them something false about the
/// number in it. That is why the equal-area member is the default rather than the
/// famous one.
///
/// Equal Earth rather than Mollweide or Lambert cylindrical, which are equally
/// parameter-free and equally exact: it was designed, in 2018, specifically
/// because the older equal-area projections look wrong enough that people refuse
/// to use them and go back to a projection that lies about area. Being correct
/// and being used are not separable properties for a default.
fn equal_earth(lon: f64, lat: f64) -> (f64, f64) {
    let lam = lon * RAD;
    // The authalic latitude: this is the step that makes the map equal-area. The
    // polynomial below only redistributes what this has already made correct.
    let sin_theta = (M * (lat * RAD).sin()).clamp(-1.0, 1.0);
    let theta = sin_theta.asin();

    let t2 = theta * theta;
    let t6 = t2 * t2 * t2;

    // The x denominator is dy/dθ, which is what keeps the two axes in proportion —
    // spacing the parallels by the polynomial while spacing the meridians by its
    // slope is the whole trick, and getting it wrong would silently stop the map
    // being equal-area while still looking like one.
    let dy = A1 + 3.0 * A2 * t2 + t6 * (7.0 * A3 + 9.0 * A4 * t2);
    let x = lam * theta.cos() / (M * dy);
    let y = theta * (A1 + A2 * t2 + t6 * (A3 + A4 * t2));
    (x, y)
}

/// **Lambert's azimuthal equal-area map** about (0, `lat0`), the map of a region.
///
/// Areas stay true everywhere, as in Equal Earth, and shapes are true at the middle
/// and bend slowly away from it: 30 degrees out, a square is 7 percent longer than it
/// is wide. The two numbers it needs are the middle of the map, which the window
/// gives, so the reader is asked for nothing.
///
/// The place opposite the middle is drawn as the whole rim, so it has no position. It
/// is put on the rim, where it is outside every panel, rather than at the middle,
/// where the formula's zero times infinity would leave it.
fn lambert(lon: f64, lat: f64, lat0: f64) -> (f64, f64) {
    let (sin_l, cos_l) = (lon * RAD).sin_cos();
    let (sin_p, cos_p) = (lat * RAD).sin_cos();
    let (sin_0, cos_0) = (lat0 * RAD).sin_cos();
    let toward = 1.0 + sin_0 * sin_p + cos_0 * cos_p * cos_l;
    if toward < 1e-12 {
        return (2.0, 0.0);
    }
    let k = (2.0 / toward).sqrt();
    (k * cos_p * sin_l, k * (cos_0 * sin_p - sin_0 * cos_p * cos_l))
}

/// **Mercator** — conformal, and what `preserve = "angle"` means.
///
/// Every small shape keeps its true form, which is why it is the projection of
/// navigation and of every web map. The price is area, and it is not a small
/// price: Greenland arrives the size of Africa while being fourteen times
/// smaller. Law 8 is why this is offered at all rather than being refused as bad
/// taste — the ugly-but-legal is never forbidden — and it is why a choropleth
/// drawn in it earns a warning rather than a refusal.
fn mercator(lon: f64, lat: f64) -> (f64, f64) {
    let lam = lon * RAD;
    let phi = lat.clamp(-MERCATOR_LIMIT, MERCATOR_LIMIT) * RAD;
    let y = (std::f64::consts::FRAC_PI_4 + phi / 2.0).tan().ln();
    (lam, y)
}

/// Replace a frame's two position columns with their projected values.
///
/// **This is where the map space happens, and it is the whole of it.** Doing it
/// to the *data*, once, before anything is fitted, is what buys the rest for
/// free: the extent is then the projected extent, so the panel is the shape of
/// the map; the ticks, the marks, the brush rectangle and the legends all read
/// projected numbers and none of them has to be told. Compare `polar`, which
/// every mark has to ask where a coordinate lands, and `space`, which routes the
/// marks through a projector and depth-sorts them.
///
/// The pair is projected together rather than a column at a time, and that is not
/// an optimization: Equal Earth's `x` depends on latitude, so a longitude column
/// has no projected value of its own. Any pseudocylindrical projection is coupled
/// this way, which is why the two columns are read and written as one step.
///
/// **A frame with one of the two columns is a `rule`'s, and it is projected on the
/// axis it names.** It was returned unchanged, so a rule's raw degrees landed in a
/// projected panel: `rule + y(lat)` over a table holding only `lat = 45` stretched
/// the panel to 45 and collapsed the map to a 58-pixel sliver, in silence. Latitude
/// 0 was the one value that worked, because it projects to 0. Both projections set
/// a height from latitude alone, so a latitude alone is a parallel, placed exactly.
/// A longitude alone is read at the equator, which is where a two-column rule at
/// that longitude is placed too, or at the middle latitude on a map of a region. A
/// frame with neither column is returned unchanged: a position that is not a number is refused in `legality`
/// before the renderer is reached, because a category has no longitude.
pub(crate) fn project_frame(
    df: &crate::data::DataFrame,
    geo: &Geo,
    x_field: &str,
    y_field: &str,
) -> crate::data::DataFrame {
    let (lon, lat) = match (df.float_col(x_field), df.float_col(y_field)) {
        (Some(lon), Some(lat)) => (lon, lat),
        (None, Some(lat)) => {
            let ys = lat.iter().map(|&l| geo.project(geo.lon0, l).1).collect();
            return held(df, geo, y_field).with_float(y_field, ys);
        }
        (Some(lon), None) => {
            let xs = lon.iter().map(|&l| geo.project(l, geo.lat0).0).collect();
            return held(df, geo, x_field).with_float(x_field, xs);
        }
        (None, None) => return df.clone(),
    };
    let n = lon.len().min(lat.len());
    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);
    for i in 0..n {
        let (x, y) = geo.project(lon[i], lat[i]);
        xs.push(x);
        ys.push(y);
    }
    df.clone().with_float(x_field, xs).with_float(y_field, ys)
}

/// The column a one-column frame keeps its degrees in on a map of a region.
///
/// A rule there is a curve, drawn from the degree it holds, and the one projected
/// number its frame carries is not enough to find it again: `x` alone names a
/// longitude only beside a latitude. On the other maps the marks invert it.
pub(crate) const HELD_DEGREES: &str = "gog:held_degrees";

fn held(df: &crate::data::DataFrame, geo: &Geo, field: &str) -> crate::data::DataFrame {
    match df.float_col(field).filter(|_| geo.flat == Flat::Region) {
        Some(degrees) => df.clone().with_float(HELD_DEGREES, degrees.clone()),
        None => df.clone(),
    }
}

/// The longest step, in degrees, a cell's edge is drawn in once it is projected.
/// Under `preserve = "area"` a meridian bends toward the poles, and on a map of a
/// region a parallel bends around them, so an edge is sampled at least this often to
/// follow it. Two degrees is finer than a pixel on a world map at ordinary sizes.
const CELL_EDGE_STEP: f64 = 2.0;

/// **A cell cut in degrees becomes a ring, before it is projected** (ruled
/// 2026-12-04). `zone * bin` and `zone * density` cut the same cells on a map as on a
/// flat plot, equal steps of longitude and latitude, and the projection bends each one
/// as it bends a border: a cell's four edges are a stretch of two parallels and two
/// meridians, which is a rectangle only under Mercator.
///
/// So each row of four edges becomes one closed ring of vertices in degrees, its
/// edges sampled every [`CELL_EDGE_STEP`] degrees or closer, numbered by
/// [`FIELD_RING`](crate::transform::FIELD_RING) the way a traced level set is, so
/// `zone` fills it as it fills a band. Every other column rides along on each vertex:
/// what the cell measured, and the columns that split, facet and play the layer. The
/// four edge columns are dropped, since they are degrees and every number downstream
/// of the projection is a projected one. A latitude past a pole is not a place, so an
/// edge stops at ±90.
pub(crate) fn cells_to_rings(
    df: &crate::data::DataFrame,
    lon_field: &str,
    lat_field: &str,
) -> crate::data::DataFrame {
    use crate::transform::{CELL_END, CELL_LOWER, CELL_START, CELL_UPPER, FIELD_RING};
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        df.float_col(CELL_START), df.float_col(CELL_END),
        df.float_col(CELL_LOWER), df.float_col(CELL_UPPER),
    ) else {
        return df.clone();
    };
    let n = x0.len().min(x1.len()).min(y0.len()).min(y1.len());
    let (mut idx, mut lons, mut lats, mut ring) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut rings = 0.0_f64;
    for i in 0..n {
        let (w, e) = (x0[i].min(x1[i]), x0[i].max(x1[i]));
        let (s, nn) = (y0[i].min(y1[i]).clamp(-90.0, 90.0), y0[i].max(y1[i]).clamp(-90.0, 90.0));
        if ![w, e, s, nn].iter().all(|v| v.is_finite()) || !(e > w) || !(nn > s) {
            continue;
        }
        let steps = |a: f64, b: f64| ((b - a) / CELL_EDGE_STEP).ceil().max(1.0) as usize;
        let (k_lon, k_lat) = (steps(w, e), steps(s, nn));
        let mut corner: Vec<(f64, f64)> = Vec::with_capacity(2 * (k_lon + k_lat) + 1);
        // South edge west to east, east edge up, north edge back, west edge down.
        for k in 0..k_lon { corner.push((w + (e - w) * k as f64 / k_lon as f64, s)); }
        for k in 0..k_lat { corner.push((e, s + (nn - s) * k as f64 / k_lat as f64)); }
        for k in 0..k_lon { corner.push((e - (e - w) * k as f64 / k_lon as f64, nn)); }
        for k in 0..k_lat { corner.push((w, nn - (nn - s) * k as f64 / k_lat as f64)); }
        corner.push((w, s));
        rings += 1.0;
        for (lon, lat) in corner {
            idx.push(i);
            lons.push(lon);
            lats.push(lat);
            ring.push(rings);
        }
    }
    df.take_rows(&idx)
        .without_col(CELL_START).without_col(CELL_END)
        .without_col(CELL_LOWER).without_col(CELL_UPPER)
        .with_float(lon_field, lons)
        .with_float(lat_field, lats)
        .with_float(FIELD_RING, ring)
}

/// How many chords a meridian or a parallel is drawn in across a panel.
const LINE_STEPS: usize = 64;

/// The strokes of a line inside a rectangle, each ending exactly where it meets the
/// edge.
pub(crate) fn inside(line: &[(f64, f64)], xs: (f64, f64), ys: (f64, f64)) -> Vec<Vec<(f64, f64)>> {
    let mut strokes: Vec<Vec<(f64, f64)>> = Vec::new();
    for w in line.windows(2) {
        let Some((t0, t1)) = crossing(w[0], w[1], xs, ys) else { continue };
        let at = |t: f64| if t == 0.0 { w[0] } else if t == 1.0 { w[1] } else {
            (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)
        };
        // A segment that starts inside continues the stroke the last one left open.
        match strokes.last_mut().filter(|s| t0 == 0.0 && s.last() == Some(&w[0])) {
            Some(open) => open.push(at(t1)),
            None => strokes.push(vec![at(t0), at(t1)]),
        }
    }
    strokes.retain(|s| s.windows(2).any(|p| p[0] != p[1]));
    strokes
}

/// The part of the segment from `a` to `b` inside a rectangle, as two fractions of
/// its length (Liang and Barsky's rule), or `None` when none of it is.
fn crossing(a: (f64, f64), b: (f64, f64), xs: (f64, f64), ys: (f64, f64)) -> Option<(f64, f64)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (step, room) in [(-dx, a.0 - xs.0), (dx, xs.1 - a.0), (-dy, a.1 - ys.0), (dy, ys.1 - a.1)] {
        if !step.is_finite() || !room.is_finite() && !(room > 0.0) {
            return None;
        }
        if step == 0.0 {
            if room < 0.0 { return None; }
        } else if step < 0.0 {
            t0 = t0.max(room / step);
        } else {
            t1 = t1.min(room / step);
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// **Where each ring of a region ends** (spec §8's boundary convention: a ring repeats
/// its first point as its last). `at` holds one region's vertices in the table's
/// order; the answer is one (first, last) pair of positions in it per ring, and
/// whether every ring closed.
///
/// **A ring may pass through its own first point before it ends** (ruled 2026-12-23).
/// Two parts of a county that meet at one corner are one ring through that corner
/// twice, and a ring that was ended at the first return left the rest to begin a ring
/// that never closed: 11 counties of `us_counties` drew a false edge under a note
/// that their rings were open. So a return ends the ring only where what follows can
/// be divided into closed rings too, read from the region's end backward, and the
/// first such return is taken.
///
/// Where no division closes every ring, the first return ends each ring, as before,
/// and the last one is left open for the caller to report.
pub(crate) fn rings(at: &[(f64, f64)]) -> (Vec<(usize, usize)>, bool) {
    let n = at.len();
    // For each vertex, the next one at the same place.
    let mut seen: std::collections::HashMap<(u64, u64), usize> = std::collections::HashMap::new();
    let mut next = vec![usize::MAX; n];
    // -0.0 and 0.0 are one place and two bit patterns.
    let key = |(x, y): (f64, f64)| ((x + 0.0).to_bits(), (y + 0.0).to_bits());
    // `ends[i]` is where the ring starting at `i` ends, if the rest closes too.
    let mut ends = vec![usize::MAX; n + 1];
    let closes = |ends: &[usize], i: usize| i == n || ends[i] != usize::MAX;
    for i in (0..n).rev() {
        if let Some(j) = seen.insert(key(at[i]), i) {
            next[i] = j;
        }
        let mut j = next[i];
        while j != usize::MAX {
            if j >= i + 2 && closes(&ends, j + 1) {
                ends[i] = j;
                break;
            }
            j = next[j];
        }
    }
    let whole = closes(&ends, 0);
    let (mut out, mut i) = (Vec::new(), 0);
    while i < n {
        let mut end = if whole { ends[i] } else { next[i] };
        while !whole && end != usize::MAX && end < i + 2 {
            end = next[end];
        }
        let end = if end == usize::MAX { n - 1 } else { end };
        out.push((i, end));
        i = end + 1;
    }
    (out, whole)
}

/// The column [`name_places`] keeps each region's area in: a name yields to the name of
/// a larger region (`TextRegions`). Named so that no table's own column meets it.
pub(crate) const REGION_AREA: &str = "gog:region_area";

/// **One row for each region, at the place its name fits best** (ruled 2026-12-23), for
/// a `text` that names regions (`PlotSpec::names_regions`).
///
/// The place is the middle of the largest ellipse that fits inside the region, twice as
/// wide as it is tall, since a name is wider than it is tall. The middle of a region's
/// corners is not used: it falls in the sea off a coast that bends, and Alaska pulls
/// the United States' name to the north.
///
/// The frame's positions are a map's, already projected, or a globe's degrees
/// (`degrees`), which are laid flat about each region's own middle first. A region with
/// no value to write, or none for its color or its size, is left without a name.
pub(crate) fn name_places(
    df: &crate::data::DataFrame, layer: &crate::ir::Layer, x_field: &str, y_field: &str,
    group_field: &str, degrees: bool,
) -> crate::data::DataFrame {
    use crate::ir::Channel;
    let mapped: Vec<&str> = layer.encodings.iter()
        .filter(|(c, _)| !matches!(c, Channel::X | Channel::Y | Channel::Group | Channel::Play))
        .map(|(_, d)| d.field.as_str()).collect();
    let blank = |r: usize| mapped.iter().any(|f| match (df.str_col(f), df.measured_col(f)) {
        (Some(c), _) => c.get(r).map_or(true, |v| v == crate::data::NO_CATEGORY),
        (None, Some(c)) => c.get(r).map_or(true, |v| !v.is_finite()),
        (None, None) => false,
    });
    let (Some(xs), Some(ys), Some(groups)) =
        (df.float_col(x_field), df.float_col(y_field), df.str_col(group_field))
    else {
        return df.clone();
    };
    let n = xs.len().min(ys.len()).min(groups.len());
    let (mut idx, mut at_x, mut at_y, mut areas) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut start = 0usize;
    for i in 1..=n {
        if i < n && groups[i] == groups[start] {
            continue;
        }
        let at: Vec<(f64, f64)> = (start..i).map(|r| (xs[r], ys[r]))
            .filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
        let geo = degrees.then(|| {
            let turned: Vec<(f64, f64)> = rings(&at).0.iter()
                .map(|&(a, b)| at[a..=b].iter().fold((f64::INFINITY, f64::NEG_INFINITY),
                    |(lo, hi), p| (lo.min(p.0), hi.max(p.0)))).collect();
            let up = at.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
            Geo::new(&MapView::default(), stretch(&turned).unwrap_or((-180.0, 180.0)), up)
        });
        let flat: Vec<(f64, f64)> = match &geo {
            Some(g) => at.iter().map(|p| g.project(p.0, p.1)).collect(),
            None => at,
        };
        let place = widest(&flat).and_then(|(p, area)| match &geo {
            Some(g) => g.place(p.0, p.1).map(|p| (p, area)),
            None => Some((p, area)),
        });
        if let Some(((x, y), area)) = place.filter(|_| !blank(start)) {
            idx.push(start);
            at_x.push(x);
            at_y.push(y);
            areas.push(area);
        }
        start = i;
    }
    df.take_rows(&idx).with_float(x_field, at_x).with_float(y_field, at_y).with_float(REGION_AREA, areas)
}

/// Where a name fits best inside a region's rings, and the area of its largest ring:
/// the point farthest from every side, with the width read at half its length. Found by
/// dividing the box into quarters and keeping those that may hold a farther point.
fn widest(at: &[(f64, f64)]) -> Option<((f64, f64), f64)> {
    let at: Vec<(f64, f64)> = at.iter().map(|p| (p.0 / 2.0, p.1)).collect();
    let rings: Vec<&[(f64, f64)]> = rings(&at).0.into_iter().filter(|(a, b)| b - a >= 2).map(|(a, b)| &at[a..=b]).collect();
    let area = |r: &[(f64, f64)]| (0..r.len()).map(|i| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        a.0 * b.1 - b.0 * a.1
    }).sum::<f64>().abs() / 2.0;
    let (main, size) = rings.iter().map(|r| (*r, area(r))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    // How far inside the region a point is, or below zero outside it. The holes count.
    let depth = |x: f64, y: f64| {
        let (mut inside, mut near) = (false, f64::INFINITY);
        for r in &rings {
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    inside = !inside;
                }
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = dx * dx + dy * dy;
                let t = if len > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
                near = near.min((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2));
            }
        }
        if inside { near.sqrt() } else { -near.sqrt() }
    };
    let span = |f: fn(&(f64, f64)) -> f64| main.iter().map(f)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let ((x0, x1), (y0, y1)) = (span(|p| p.0), span(|p| p.1));
    let side = (x1 - x0).min(y1 - y0);
    if !(side > 0.0) {
        return None;
    }
    let fine = (x1 - x0).max(y1 - y0) / 100.0;
    let half = side / 2.0;
    let mut cells: Vec<(f64, f64, f64, f64)> = Vec::new();
    let cell = |x: f64, y: f64, h: f64| (x, y, h, depth(x, y));
    let (nx, ny) = (((x1 - x0) / side).ceil().min(200.0) as usize, ((y1 - y0) / side).ceil().min(200.0) as usize);
    for i in 0..nx {
        for j in 0..ny {
            cells.push(cell(x0 + side * i as f64 + half, y0 + side * j as f64 + half, half));
        }
    }
    let mut best = cell((x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0);
    // The farthest a point of a cell can be inside the region.
    let most = |c: &(f64, f64, f64, f64)| c.3 + c.2 * std::f64::consts::SQRT_2;
    while let Some(k) = (0..cells.len()).max_by(|&a, &b| most(&cells[a]).total_cmp(&most(&cells[b]))) {
        let c = cells.swap_remove(k);
        if c.3 > best.3 {
            best = c;
        }
        if most(&c) - best.3 <= fine {
            break;
        }
        let h = c.2 / 2.0;
        for (sx, sy) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
            cells.push(cell(c.0 + sx, c.1 + sy, h));
        }
    }
    Some(((best.0 * 2.0, best.1), size * 2.0))
}

/// One region's or one path's vertices in degrees, each beside the row it came from.
type Vertices = Vec<(f64, f64, usize)>;

/// A ring cut to a box of degrees, closed again along the box's edge (Sutherland and
/// Hodgman's rule), or empty when none of it is inside.
///
/// A ring that enters the box twice comes back as one ring with edges lying on top of
/// each other along the box, which enclose nothing. The caller cuts to a box wider
/// than the panel, so those edges are never seen, even under a border.
fn ring_in_box(ring: &[(f64, f64, usize)], lon: (f64, f64), lat: (f64, f64)) -> Vertices {
    let mut poly: Vertices = ring.to_vec();
    if poly.len() > 1 && (poly[0].0, poly[0].1) == (poly[poly.len() - 1].0, poly[poly.len() - 1].1) {
        poly.pop();
    }
    // Each side as (which coordinate, where, which way is inside).
    for (across, at, sign) in [(true, lon.0, 1.0), (true, lon.1, -1.0), (false, lat.0, 1.0), (false, lat.1, -1.0)] {
        if poly.is_empty() || !at.is_finite() {
            continue;
        }
        let depth = |p: &(f64, f64, usize)| sign * (if across { p.0 } else { p.1 } - at);
        let mut kept: Vertices = Vec::with_capacity(poly.len() + 4);
        for i in 0..poly.len() {
            let (a, b) = (poly[(i + poly.len() - 1) % poly.len()], poly[i]);
            let (da, db) = (depth(&a), depth(&b));
            if (da < 0.0) != (db < 0.0) {
                let t = da / (da - db);
                let (x, y) = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
                kept.push(if across { (at, y, b.2) } else { (x, at, b.2) });
            }
            if db >= 0.0 {
                kept.push(b);
            }
        }
        poly = kept;
    }
    let wide = |of: fn(&(f64, f64, usize)) -> f64| {
        let (lo, hi) = poly.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        hi - lo > 0.0
    };
    // A ring that only touches the box has no area inside it.
    if poly.len() < 3 || !wide(|p| p.0) || !wide(|p| p.1) {
        return Vec::new();
    }
    poly.push(poly[0]);
    poly
}

/// What cutting a layer's shapes to a box left: the frame, the names of every shape it
/// held and the names of those with something left.
pub(crate) struct CutShapes {
    pub(crate) df: crate::data::DataFrame,
    pub(crate) all: std::collections::HashSet<String>,
    pub(crate) kept: std::collections::HashSet<String>,
}

/// **A region is cut where the map ends** (ruled 2026-12-23), so `limits` on a map
/// chooses the window and never the vertices.
///
/// The rows of a boundary are the corners of its shapes. Leaving out the ones past
/// `limits`, as a row of any other table is, joined the corners on either side: with
/// `x(lon, limits = c(-12, 42))`, Russia was one long triangle across Belarus and
/// Turkey was two pieces, under a note that counted rows. So each ring is cut to the
/// box instead, and closed again outside the panel.
///
/// Called on degrees, before `project_frame`. `turns` cuts the ring a whole turn to
/// either side as well, for a map of a region: its window may run past 180 where the
/// table starts again at -180.
pub(crate) fn regions_in_box(
    df: &crate::data::DataFrame, lon_field: &str, lat_field: &str, group_field: &str,
    lon: (f64, f64), lat: (f64, f64), turns: bool,
) -> CutShapes {
    let (mut all, mut kept) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let (Some(xs), Some(ys), Some(groups)) =
        (df.float_col(lon_field), df.float_col(lat_field), df.str_col(group_field))
    else {
        return CutShapes { df: df.clone(), all, kept };
    };
    let n = xs.len().min(ys.len()).min(groups.len());
    let (mut idx, mut lons, mut lats) = (Vec::new(), Vec::new(), Vec::new());
    let mut start = 0usize;
    for i in 0..=n {
        if i < n && (i == start || groups[i] == groups[start]) {
            continue;
        }
        if start == n {
            break;
        }
        let rows: Vec<usize> = (start..i).filter(|&r| xs[r].is_finite() && ys[r].is_finite()).collect();
        let at: Vec<(f64, f64)> = rows.iter().map(|&r| (xs[r], ys[r])).collect();
        all.insert(groups[start].clone());
        for (from, to) in rings(&at).0 {
            for turn in if turns { &[0.0, -360.0, 360.0][..] } else { &[0.0][..] } {
                let ring: Vertices = (from..=to).map(|k| (at[k].0 + turn, at[k].1, rows[k])).collect();
                let mut cut = ring_in_box(&ring, lon, lat);
                if lat.0 == f64::NEG_INFINITY && lon.0.is_finite() {
                    cut = along_seam(cut, lon);
                }
                if !cut.is_empty() {
                    kept.insert(groups[start].clone());
                }
                for (x, y, r) in cut {
                    idx.push(r);
                    lons.push(x);
                    lats.push(y);
                }
            }
        }
        start = i;
    }
    let df = df.take_rows(&idx).with_float(lon_field, lons).with_float(lat_field, lats);
    CutShapes { df, all, kept }
}

/// **A path is cut where the map ends too**, by [`regions_in_box`]'s rule: an outline
/// stopped at its last corner inside `limits`, short of the panel's edge. The path
/// keeps the first point past the box on each side, so its stroke leaves the panel,
/// and breaks at the points between, as it does at a row with no position.
///
/// The points kept past the box are marked in [`SEAM_CUT`]: an arrowhead belongs on an
/// end the map shows.
pub(crate) fn paths_in_box(
    df: &crate::data::DataFrame, lon_field: &str, lat_field: &str, series: &[&str],
    lon: (f64, f64), lat: (f64, f64), turns: bool,
) -> CutShapes {
    let (mut all, mut kept) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let (Some(xs), Some(ys)) = (df.float_col(lon_field), df.float_col(lat_field)) else {
        return CutShapes { df: df.clone(), all, kept };
    };
    let n = xs.len().min(ys.len());
    // Each path's rows in the table's order, wherever they lie in it.
    let mut order: Vec<String> = Vec::new();
    let mut paths: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..n {
        let name = series_key(df, series, i).join(" ");
        if !paths.contains_key(&name) {
            order.push(name.clone());
        }
        paths.entry(name).or_default().push(i);
    }
    let middle = (lon.0 + lon.1) / 2.0;
    let near = |v: f64| if turns && middle.is_finite() { v - 360.0 * ((v - middle) / 360.0).round() } else { v };
    // Per row: drawn, drawn past the box, and followed by a break.
    let (mut keep, mut past, mut cut) = (vec![false; n], vec![false; n], vec![false; n]);
    for name in &order {
        let rows = &paths[name];
        all.insert(name.clone());
        let within = |r: usize| xs[r].is_finite() && ys[r].is_finite()
            && (lon.0..=lon.1).contains(&near(xs[r])) && (lat.0..=lat.1).contains(&ys[r]);
        for (k, &r) in rows.iter().enumerate() {
            if within(r) {
                keep[r] = true;
                kept.insert(name.clone());
            }
            let Some(&next) = rows.get(k + 1) else { continue };
            // A segment is drawn when any of it is inside, so a long one with both ends
            // past the box still crosses the map.
            let a = (near(xs[r]), ys[r]);
            let mut b = (near(xs[next]), ys[next]);
            if turns {
                b.0 -= 360.0 * ((b.0 - a.0) / 360.0).round();
            }
            let drawn = a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()
                && crossing(a, b, lon, lat).is_some();
            if drawn {
                (keep[r], keep[next]) = (true, true);
                kept.insert(name.clone());
            } else {
                cut[r] = true;
            }
        }
        for &r in rows {
            past[r] = !within(r);
        }
    }
    let seam = df.float_col(SEAM_CUT);
    let (mut idx, mut lons, mut lats, mut marks) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        // A row with no position is the path's own break and stays one.
        let gap = !(xs[i].is_finite() && ys[i].is_finite());
        if !keep[i] && !gap {
            continue;
        }
        let was = seam.and_then(|c| c.get(i)).is_some_and(|&v| v > 0.0);
        idx.push(i);
        lons.push(xs[i]);
        lats.push(ys[i]);
        marks.push(if was || past[i] { 1.0 } else { 0.0 });
        if cut[i] && !gap {
            idx.push(i);
            lons.push(f64::NAN);
            lats.push(ys[i]);
            marks.push(1.0);
        }
    }
    let df = df.take_rows(&idx).with_float(lon_field, lons).with_float(lat_field, lats)
        .with_float(SEAM_CUT, marks);
    CutShapes { df, all, kept }
}

/// The stretch of longitude a map's rows cover, as (west, east) in degrees.
///
/// **Counted the short way around the earth.** `spans` holds one stretch per point,
/// per ring and per run of a path, in the table's own degrees. Where the rows reach
/// less than half the way around, that is the lowest and the highest of them. A
/// country on both sides of the 180th meridian holds values near -180 and near 180,
/// which read as the whole earth: Fiji, New Zealand's islands and the United States
/// with Alaska were each drawn at the two ends of a map of the world. So the widest
/// stretch that no row covers is found, and if that is at least half the way around,
/// the rows are a region and the stretch runs past 180 to hold them.
pub(crate) fn stretch(spans: &[(f64, f64)]) -> Option<(f64, f64)> {
    let ends = spans.iter().filter(|s| s.0.is_finite() && s.1.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| (a.min(s.0), b.max(s.1)));
    if !(ends.0 <= ends.1) {
        return None;
    }
    if ends.1 - ends.0 <= REGION_WIDTH {
        return Some(ends);
    }
    // Once around the circle from the first stretch's start, keeping how far the
    // stretches so far reach.
    let mut around: Vec<(f64, f64)> = spans.iter().filter(|s| s.0.is_finite() && s.1.is_finite())
        .map(|s| { let from = s.0.rem_euclid(360.0); (from, from + (s.1 - s.0)) }).collect();
    around.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut far = around.iter().map(|s| s.1 - 360.0).fold(f64::NEG_INFINITY, f64::max);
    let mut widest = (0.0_f64, 0.0_f64);
    for s in &around {
        if s.0 - far > widest.0 {
            widest = (s.0 - far, s.0);
        }
        far = far.max(s.1);
    }
    let (gap, west) = widest;
    if gap < 360.0 - REGION_WIDTH {
        return Some(ends);
    }
    // Written the way the table writes it: from -180, or from 0.
    let west = if ends.0 < 0.0 && west >= 180.0 { west - 360.0 } else { west };
    Some((west, west + 360.0 - gap))
}

/// The columns' values that name the path row `i` belongs to.
pub(crate) fn series_key(df: &crate::data::DataFrame, series: &[&str], i: usize) -> Vec<String> {
    series.iter().map(|f| match (df.str_col(f), df.float_col(f)) {
        (Some(c), _) => c.get(i).cloned().unwrap_or_default(),
        (_, Some(c)) => c.get(i).map(|v| v.to_bits().to_string()).unwrap_or_default(),
        _ => String::new(),
    }).collect()
}

/// **A path that crosses the 180th meridian is cut at the map's edge.** A flat
/// map has a seam there: its left and right edges are one meridian. Two
/// consecutive points more than 180 degrees apart in longitude are a step taken
/// the short way, across the seam, and drawn as they stood they were joined by a
/// line across the whole map: 74 of `cyclones`' 2174 storms did that (ruled
/// 2026-10-13, found walking the mark × space grid). Each such
/// step gains a point on the seam at the latitude the step crosses it, read along
/// the short way, then a break, then the same latitude on the opposite edge. A
/// path breaks its stroke at a row with no position, so the break is a row whose
/// longitude is not a number. The inserted rows copy the row they belong to, so a
/// storm keeps its color and its group. Only steps within one series are cut:
/// `series` names the columns that split the path into strokes, and two
/// consecutive rows of two different storms were never joined.
///
/// Called on degrees, before `project_frame`. A globe has no seam and draws the
/// short way already (its geodesics), and neither has a map of a region
/// (`Geo::has_seam`); boundary data ships cut at the seam, which
/// is why regions are not cut here.
///
/// **The rows it inserts are marked in [`SEAM_CUT`]**, so a path's arrowhead goes
/// only on a start or an end that is a row of the data (ruled 2026-12-06). Capped
/// like any stroke, the piece before the cut carried an `arrow = "end"` head at
/// the map's edge, and a route from Tokyo to Los Angeles seemed to end in the
/// middle of the Pacific.
pub(crate) fn cut_at_seam(
    df: &crate::data::DataFrame,
    lon_field: &str,
    lat_field: &str,
    series: &[&str],
    turn: Option<(f64, f64)>,
) -> crate::data::DataFrame {
    let (Some(lon), Some(lat)) = (df.float_col(lon_field), df.float_col(lat_field)) else {
        return df.clone();
    };
    let n = lon.len().min(lat.len());
    // **Where the seam is depends on how the table writes longitude.** Between
    // -180 and 180, the edges are -180 and 180; from 0 to 360 (the map chapter's
    // Fiji keeps counting past 180), they are 0 and 360. A table that mixes the two
    // has no one seam to name, and is left as it stands. Read before any cut: the
    // first form assumed -180..180, so 340, 350, 10, 20 was cut at ±180 at a
    // latitude no row holds, two long false strokes (found by the review). A map
    // framed by the earth's edge says where its own seam is (`turn`).
    let finite = || lon[..n].iter().copied().filter(|v| v.is_finite());
    let (lo, hi) = finite().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let (west, east) = match (turn, lo >= -180.0 && hi <= 180.0, lo >= 0.0 && hi <= 360.0) {
        (Some(turn), ..) => turn,
        (None, true, _) => (-180.0, 180.0),
        (None, false, true) => (0.0, 360.0),
        (None, false, false) => return df.clone(),
    };
    let key = |i: usize| series_key(df, series, i);
    let crossing = |i: usize| -> Option<(f64, f64)> {
        let (a, b) = (lon[i], lon[i + 1]);
        if !(a.is_finite() && b.is_finite() && lat[i].is_finite() && lat[i + 1].is_finite())
            || (b - a).abs() <= 180.0 || key(i) != key(i + 1)
        {
            return None;
        }
        // The short way: `b` moved by a whole turn toward `a`. One meridian written
        // two ways (190 and -170) is no step at all, and a seam the short way does
        // not reach is not crossed: no cut is ever extrapolated.
        let b_near = if b < a { b + 360.0 } else { b - 360.0 };
        if (b_near - a).abs() < 1e-9 {
            return None;
        }
        let seam = if b_near > a { east } else { west };
        let t = (seam - a) / (b_near - a);
        (0.0..=1.0).contains(&t).then(|| (seam, lat[i] + t * (lat[i + 1] - lat[i])))
    };
    let cuts: Vec<Option<(f64, f64)>> = (0..n.saturating_sub(1)).map(crossing).collect();
    if cuts.iter().all(Option::is_none) {
        return df.clone();
    }
    let (mut idx, mut lons, mut lats, mut cut) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        idx.push(i);
        lons.push(lon[i]);
        lats.push(lat[i]);
        cut.push(0.0);
        if let Some(Some((seam, at))) = cuts.get(i) {
            let other = if *seam == east { west } else { east };
            for (row, x) in [(i, *seam), (i, f64::NAN), (i + 1, other)] {
                idx.push(row);
                lons.push(x);
                lats.push(*at);
                cut.push(1.0);
            }
        }
    }
    df.take_rows(&idx).with_float(lon_field, lons).with_float(lat_field, lats)
        .with_float(SEAM_CUT, cut)
}

/// A ring cut at the seam, with the side the cut made sampled as finely as a cell's: the
/// seam is a meridian, and the earth's edge bends with it.
fn along_seam(ring: Vertices, turn: (f64, f64)) -> Vertices {
    let mut out: Vertices = Vec::with_capacity(ring.len());
    for (k, &p) in ring.iter().enumerate() {
        out.push(p);
        let Some(&q) = ring.get(k + 1) else { break };
        if p.0 == q.0 && (p.0 == turn.0 || p.0 == turn.1) {
            let parts = ((q.1 - p.1).abs() / CELL_EDGE_STEP).ceil() as usize;
            out.extend((1..parts).map(|i| (p.0, p.1 + (q.1 - p.1) * i as f64 / parts as f64, q.2)));
        }
    }
    out
}

/// What a layer's rows are, for [`once_around`].
pub(crate) enum Around<'a> {
    /// Places, each on its own.
    Places,
    /// Paths, split into strokes by these columns.
    Paths(&'a [&'a str]),
    /// The outlines of the regions a column names.
    Regions(&'a str),
    /// Rings numbered by [`FIELD_RING`](crate::transform::FIELD_RING): cells, and the
    /// bands of a density or a contour.
    Rings,
}

/// **On a map framed by the earth's edge, and in a stated window, every row is counted
/// within one turn** (ruled 2026-12-23). A table may count longitude past 180, or from 0 to 360 beside one
/// that counts from -180, and 185 is 175 degrees west. The projection of the world is
/// defined over one turn, so such a row was placed past the edge, off the earth. A place
/// moves by whole turns. A shape across the seam is cut there, and each piece moves.
///
/// Called on degrees. A path is left with a step across the seam, for [`cut_at_seam`].
pub(crate) fn once_around(
    df: &crate::data::DataFrame, lon_field: &str, lat_field: &str, of: Around, turn: (f64, f64),
) -> crate::data::DataFrame {
    let Some(lon) = df.float_col(lon_field) else { return df.clone() };
    if !lon.iter().any(|v| v.is_finite() && (*v < turn.0 - 1e-9 || *v > turn.1 + 1e-9)) {
        return df.clone();
    }
    let near = |v: f64| within_turn(v, turn);
    let open = (f64::NEG_INFINITY, f64::INFINITY);
    match (of, df.float_col(lat_field)) {
        (Around::Regions(group), Some(_)) =>
            regions_in_box(df, lon_field, lat_field, group, turn, open, true).df,
        (Around::Rings, Some(lat)) => {
            let Some(ring) = df.float_col(crate::transform::FIELD_RING) else { return df.clone() };
            let n = lon.len().min(lat.len()).min(ring.len());
            let (mut idx, mut lons, mut lats, mut numbers) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut from = 0;
            for i in 1..=n {
                if i < n && ring[i] == ring[from] {
                    continue;
                }
                for (k, by) in [0.0, -360.0, 360.0].into_iter().enumerate() {
                    let moved: Vertices = (from..i).map(|r| (lon[r] + by, lat[r], r)).collect();
                    for (x, y, r) in along_seam(ring_in_box(&moved, turn, open), turn) {
                        idx.push(r);
                        lons.push(x);
                        lats.push(y);
                        // Each piece is a ring of its own.
                        numbers.push(ring[from] * 3.0 + k as f64);
                    }
                }
                from = i;
            }
            df.take_rows(&idx).with_float(lon_field, lons).with_float(lat_field, lats)
                .with_float(crate::transform::FIELD_RING, numbers)
        }
        (Around::Paths(series), Some(lat)) => {
            // A step of a whole turn goes all the way around, and moved to the turn its
            // two ends are one place. So it is taken in thirds.
            let n = lon.len().min(lat.len());
            let (mut idx, mut lons, mut lats) = (Vec::new(), Vec::new(), Vec::new());
            for i in 0..n {
                idx.push(i);
                lons.push(near(lon[i]));
                lats.push(lat[i]);
                if i + 1 == n {
                    break;
                }
                let step = lon[i + 1] - lon[i];
                if step.is_finite() && step.abs() >= 360.0 && series_key(df, series, i) == series_key(df, series, i + 1) {
                    let parts = (step.abs() / 120.0).ceil() as usize;
                    for k in 1..parts {
                        let t = k as f64 / parts as f64;
                        idx.push(i);
                        lons.push(near(lon[i] + step * t));
                        lats.push(lat[i] + (lat[i + 1] - lat[i]) * t);
                    }
                }
            }
            df.take_rows(&idx).with_float(lon_field, lons).with_float(lat_field, lats)
        }
        _ => df.clone().with_float(lon_field, lon.iter().map(|&v| near(v)).collect()),
    }
}

/// The column [`cut_at_seam`] marks its inserted rows in, and [`paths_in_box`] the
/// points it keeps past the panel: 1 on a row the cut
/// made, 0 on a row of the data. Named so that no table's own column meets it.
pub(crate) const SEAM_CUT: &str = "gog:seam_cut";

#[cfg(test)]
mod tests {
    use super::*;

    const WORLD: ((f64, f64), (f64, f64)) = ((-180.0, 180.0), (-90.0, 90.0));
    fn area() -> Geo {
        Geo::new(&MapView { preserve: Preserve::Area }, WORLD.0, WORLD.1)
    }
    fn angle() -> Geo {
        Geo::new(&MapView { preserve: Preserve::Angle }, WORLD.0, WORLD.1)
    }
    /// A map of a region, by its window.
    fn region(lon: (f64, f64), lat: (f64, f64)) -> Geo {
        Geo::new(&MapView { preserve: Preserve::Area }, lon, lat)
    }

    /// Both projections send the origin to the origin. Trivial, and it is the one
    /// case where a sign error in either formula shows up immediately.
    #[test]
    fn null_island_is_the_origin_in_both_projections() {
        for g in [area(), angle()] {
            let (x, y) = g.project(0.0, 0.0);
            assert!(x.abs() < 1e-12 && y.abs() < 1e-12, "{x} {y}");
        }
    }

    /// A frame with one position column is a rule's, and it is projected on the axis
    /// it names: a latitude to the height its parallel has at any longitude, and a
    /// longitude to where the equator crosses it. It kept its raw degrees before.
    #[test]
    fn a_rule_frame_with_one_column_is_projected_on_its_axis() {
        use crate::data::DataFrame;
        for g in [area(), angle()] {
            let lats = DataFrame::new().with_float("lat", vec![45.0, -30.0]);
            let out = project_frame(&lats, &g, "lon", "lat");
            let ys = out.float_col("lat").unwrap();
            for (i, &l) in [45.0, -30.0].iter().enumerate() {
                assert_eq!(ys[i], g.project(0.0, l).1);
                assert_eq!(ys[i], g.project(120.0, l).1, "a parallel's height is the same at every longitude");
            }
            let lons = DataFrame::new().with_float("lon", vec![90.0]);
            let out = project_frame(&lons, &g, "lon", "lat");
            assert_eq!(out.float_col("lon").unwrap()[0], g.project(90.0, 0.0).0);
        }
    }

    /// Both are symmetric about the equator and the prime meridian: the northern
    /// hemisphere is the southern one flipped, and east is west mirrored. A map
    /// that failed this would be visibly wrong and the failure would be easy to
    /// mistake for the data.
    #[test]
    fn the_projections_are_symmetric_about_both_axes() {
        for g in [area(), angle()] {
            for (lon, lat) in [(30.0, 45.0), (120.0, 10.0), (170.0, 75.0)] {
                let (x, y) = g.project(lon, lat);
                let (xs, ys) = g.project(-lon, -lat);
                assert!((x + xs).abs() < 1e-12, "east/west: {x} {xs}");
                assert!((y + ys).abs() < 1e-12, "north/south: {y} {ys}");
            }
        }
    }

    /// **The property the default is named for**, checked rather than asserted.
    ///
    /// A projection is equal-area when the determinant of its Jacobian is the same
    /// everywhere. Measuring it by finite differences over a small cell at several
    /// latitudes is the honest test: it would catch a wrong coefficient or a
    /// dropped term in the `x` denominator, which is exactly the mistake that
    /// leaves a map looking plausible while no longer being equal-area.
    #[test]
    fn equal_earth_gives_every_cell_on_the_globe_the_same_area() {
        let g = area();
        let d = 0.01;
        // The area a cell *should* have shrinks as cos(latitude); the projected
        // cell's area divided by that is the constant we are checking.
        let ratio_at = |lat: f64| {
            let (x0, y0) = g.project(0.0, lat);
            let (x1, _) = g.project(d, lat);
            let (_, y1) = g.project(0.0, lat + d);
            ((x1 - x0) * (y1 - y0)).abs() / (lat * RAD).cos()
        };
        let base = ratio_at(0.0);
        for lat in [15.0, 30.0, 45.0, 60.0, 75.0] {
            let r = ratio_at(lat);
            assert!(
                (r / base - 1.0).abs() < 2e-3,
                "a cell at {lat}° covers {:.4} of what one at the equator does",
                r / base
            );
        }
    }

    /// **The property the other value is named for.** Conformal means the scale
    /// factor at a place is the same in both directions, so a small circle on the
    /// globe stays a circle instead of becoming an ellipse.
    ///
    /// The comparison has to be against distance *on the sphere*, not against
    /// degrees: a degree of longitude is only `cos(latitude)` as long as a degree
    /// of latitude, and forgetting that is the obvious way to write this test and
    /// have it fail against a correct projection — which is what happened here
    /// first.
    #[test]
    fn mercator_stretches_both_directions_equally_at_every_latitude() {
        let g = angle();
        let d = 0.001;
        for lat in [0.0, 15.0, 30.0, 45.0, 60.0, 75.0] {
            let (x0, y0) = g.project(0.0, lat);
            let (x1, _) = g.project(d, lat);
            let (_, y1) = g.project(0.0, lat + d);
            // Each projected step divided by the true distance it covers.
            let east = (x1 - x0) / (d * RAD * (lat * RAD).cos());
            let north = (y1 - y0) / (d * RAD);
            assert!(
                (east / north - 1.0).abs() < 1e-3,
                "at {lat}° the scale is {east:.6} east and {north:.6} north"
            );
        }
    }

    /// Mercator's cut is where the world becomes square: `y` reaches ±π exactly as
    /// longitude spans ±π. If this drifts, the projection is still conformal and
    /// the world is no longer square, which is the kind of change nothing else
    /// would notice.
    #[test]
    fn the_mercator_limit_is_where_the_world_comes_out_square() {
        let (_, y) = angle().project(0.0, MERCATOR_LIMIT);
        assert!((y - std::f64::consts::PI).abs() < 1e-9, "{y}");
    }

    /// Past the cut, latitude is **clamped rather than sent to infinity**. The
    /// caller reports it; what matters here is that the number stays finite, since
    /// an infinite coordinate would poison the extent and blank the whole panel.
    #[test]
    fn a_pole_in_mercator_clamps_instead_of_reaching_infinity() {
        let (_, y) = angle().project(0.0, 90.0);
        assert!(y.is_finite(), "the north pole projected to {y}");
        assert_eq!(angle().limit(), Some(MERCATOR_LIMIT));
        assert_eq!(area().limit(), None, "equal earth reaches the poles");
    }

    /// Equal Earth reaches the poles, and each is a **line rather than a point** —
    /// it is built on Putniņš P4′, which has pole lines by design. The line is
    /// about 59% of the equator, which is what gives the map its rounded shape
    /// without the hard shearing an ellipse has at its edges.
    ///
    /// Worth pinning, because "the poles close to a point" is the natural guess
    /// and it is wrong: a projection that did close them would be a different
    /// projection wearing this one's name.
    #[test]
    fn equal_earth_draws_the_poles_as_a_line_shorter_than_the_equator() {
        let g = area();
        let (equator, _) = g.project(180.0, 0.0);
        let (pole, _) = g.project(180.0, 90.0);
        assert!(pole > 0.0, "the pole closed to a point: {pole}");
        let share = pole / equator;
        assert!(
            (share - 0.592).abs() < 0.01,
            "the pole line is {share:.4} of the equator"
        );
    }

    /// The world is wider than it is tall, in both projections, and Equal Earth's
    /// ratio is the published 2.05:1. The panel's shape is taken from this, so a
    /// wrong ratio here is a map that is stretched on the page.
    #[test]
    fn equal_earth_lays_the_world_out_at_its_published_proportions() {
        let g = area();
        let (x, _) = g.project(180.0, 0.0);
        let (_, y) = g.project(0.0, 90.0);
        let ratio = (2.0 * x) / (2.0 * y);
        assert!((ratio - 2.05).abs() < 0.01, "the world came out {ratio:.4} : 1");
    }

    /// A domain stated in degrees is projected before it bounds the panel. Handed
    /// over as degrees, -12..40 was read as projected units, about ten times the
    /// width of the whole world, and the map collapsed toward one point.
    #[test]
    fn a_stated_box_is_projected_before_it_bounds_the_panel() {
        for g in [area(), angle()] {
            let ((west, east), (south, north)) =
                g.project_domain((Some(-12.0), Some(40.0)), (Some(34.0), Some(60.0)), (-12.0, 40.0), (34.0, 60.0));
            let (west, east, south, north) =
                (west.unwrap(), east.unwrap(), south.unwrap(), north.unwrap());
            assert!(west < east && south < north, "the box turned over: {west} {east} {south} {north}");
            assert!(west.abs() < 1.0 && east.abs() < 1.0, "x was left in degrees: {west}..{east}");
            assert_eq!(south, g.project(0.0, 34.0).1);
            assert_eq!(north, g.project(0.0, 60.0).1);
            // Meridians bend toward the poles under Equal Earth, so the box is
            // widest along its edge nearest the equator, here its southern one.
            assert!((west - g.project(-12.0, 34.0).0).abs() < 1e-12, "west edge {west}");
            assert!((east - g.project(40.0, 34.0).0).abs() < 1e-12, "east edge {east}");
        }
    }

    /// A band that crosses the equator is widest on it, and an end left open stays
    /// open for the data to fill.
    #[test]
    fn a_stated_longitude_is_widest_where_its_band_crosses_the_equator() {
        let g = area();
        let ((west, east), (south, north)) =
            g.project_domain((None, Some(40.0)), (None, None), (-20.0, 40.0), (-30.0, 30.0));
        assert_eq!(west, None);
        assert_eq!((south, north), (None, None));
        assert!((east.unwrap() - g.project(40.0, 0.0).0).abs() < 1e-12, "east edge {east:?}");
    }

    /// **A step across the seam is cut there, the short way, and only within one
    /// series.** 175 to -175 is ten degrees across the 180th meridian, so the step
    /// gains a point on each edge at the latitude it crosses, with a break between;
    /// two rows of two different series are left alone, and so is a short step.
    #[test]
    fn a_path_step_across_the_seam_is_cut_at_both_edges() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let df = crate::data::DataFrame::new()
            .with_float("lon", vec![175.0, -175.0])
            .with_float("lat", vec![0.0, 10.0])
            .with_str("g", s(&["a", "a"]));
        let cut = cut_at_seam(&df, "lon", "lat", &["g"], None);
        let lon = cut.float_col("lon").unwrap();
        let lat = cut.float_col("lat").unwrap();
        assert_eq!(cut.len(), 5);
        assert_eq!((lon[1], lat[1]), (180.0, 5.0), "the seam point, halfway along the short step");
        assert!(lon[2].is_nan(), "a break between the two edges");
        assert_eq!((lon[3], lat[3]), (-180.0, 5.0));
        assert_eq!(cut.str_col("g").unwrap(), &s(&["a", "a", "a", "a", "a"]));
        let apart = df.clone().with_str("g", s(&["a", "b"]));
        assert_eq!(cut_at_seam(&apart, "lon", "lat", &["g"], None).len(), 2, "two series are never joined");
        let short = df.clone().with_float("lon", vec![10.0, 20.0]);
        assert_eq!(cut_at_seam(&short, "lon", "lat", &["g"], None).len(), 2);
        // Longitude written from 0 to 360: the seam is at 0 and 360, so 350 to 10
        // is cut there, halfway, and never at ±180.
        let wide = df.clone().with_float("lon", vec![350.0, 10.0]);
        let cut = cut_at_seam(&wide, "lon", "lat", &["g"], None);
        let lon = cut.float_col("lon").unwrap();
        assert_eq!((lon[1], lon[3]), (360.0, 0.0));
        assert_eq!(cut.float_col("lat").unwrap()[1], 5.0);
        // A table mixing the two conventions has no one seam, and one meridian
        // written two ways is no step: neither is cut, and nothing divides by zero.
        let mixed = df.clone().with_float("lon", vec![190.0, -170.0]);
        assert_eq!(cut_at_seam(&mixed, "lon", "lat", &["g"], None).len(), 2);
    }

    /// **A cell cut in degrees is a ring the projection bends** (ruled 2026-12-04):
    /// one closed ring per cell, its edges sampled finely enough to follow a bent
    /// meridian, each vertex carrying the cell's measure; a rectangle again under
    /// Mercator, and never past a pole.
    #[test]
    fn a_cell_becomes_a_closed_ring_the_projection_bends() {
        use crate::transform::{CELL_END, CELL_LOWER, CELL_START, CELL_UPPER, FIELD_RING};
        let cells = crate::data::DataFrame::new()
            .with_float("lon", vec![15.0, 45.0])
            .with_float("lat", vec![45.0, 85.0])
            .with_float(CELL_START, vec![10.0, 40.0])
            .with_float(CELL_END, vec![20.0, 50.0])
            .with_float(CELL_LOWER, vec![40.0, 80.0])
            .with_float(CELL_UPPER, vec![50.0, 95.0])
            .with_float("count", vec![3.0, 7.0]);
        let rings = cells_to_rings(&cells, "lon", "lat");
        assert!(rings.float_col(CELL_START).is_none(), "the edges in degrees are gone");
        let (lon, lat, ring, count) = (
            rings.float_col("lon").unwrap(), rings.float_col("lat").unwrap(),
            rings.float_col(FIELD_RING).unwrap(), rings.float_col("count").unwrap(),
        );
        let first: Vec<usize> = (0..ring.len()).filter(|&i| ring[i] == 1.0).collect();
        // Ten degrees each way, in steps of two: five a side, and the corner again.
        assert_eq!(first.len(), 4 * 5 + 1);
        let (a, z) = (first[0], *first.last().unwrap());
        assert_eq!((lon[a], lat[a]), (lon[z], lat[z]), "the ring closes where it began");
        assert!(first.iter().all(|&i| count[i] == 3.0), "each vertex carries its cell's count");
        assert!(lat.iter().all(|&v| v <= 90.0), "an edge past the pole stops at it");

        // Equal Earth bends the meridian a cell's east edge runs along, Mercator
        // keeps it straight.
        let east: Vec<usize> = first.iter().copied().filter(|&i| lon[i] == 20.0).collect();
        let xs = |g: Geo| -> Vec<f64> { east.iter().map(|&i| g.project(lon[i], lat[i]).0).collect() };
        let (bent, straight) = (xs(area()), xs(angle()));
        assert!(bent.iter().any(|&x| (x - bent[0]).abs() > 1e-4), "a meridian bends under Equal Earth");
        assert!(straight.iter().all(|&x| (x - straight[0]).abs() < 1e-12), "and not under Mercator");
    }

    /// A region's map is centered on its window, and the world's on the middle of the
    /// count its table uses. Half the way around is still a region.
    #[test]
    fn a_map_is_centered_on_what_it_shows() {
        let g = region((124.0, 146.0), (33.0, 46.0));
        assert_eq!(g.middle(), (135.0, 39.5));
        let (x, y) = g.project(135.0, 39.5);
        assert!(x.abs() < 1e-12 && y.abs() < 1e-12, "the middle is the origin: {x} {y}");
        assert!(!region((-90.0, 90.0), (0.0, 10.0)).has_seam());
        for (lon, middle) in [((-90.0, 91.0), 0.0), ((-180.0, 180.0), 0.0), ((0.0, 360.0), 180.0),
                              ((20.0, 300.0), 180.0), ((-29.0, 331.0), 151.0)] {
            let g = region(lon, (-60.0, 80.0));
            assert!(g.has_seam() && g.middle().0 == middle, "{lon:?}: {:?}", g.middle());
        }
        assert_eq!(Geo::new(&MapView { preserve: Preserve::Angle }, (124.0, 146.0), (33.0, 46.0)).middle().0, 0.0,
                   "Mercator only slides sideways, so it has no middle to choose");
    }

    /// The region's map is equal-area too, checked as the world's is: a small cell on it
    /// covers its share of the globe wherever it lies.
    #[test]
    fn a_region_keeps_every_cell_its_area_wherever_its_middle_is() {
        let d = 1e-3;
        for g in [region((-125.0, -67.0), (25.0, 49.0)), region((-20.0, 50.0), (-35.0, 37.0)), region((27.0, 190.0), (41.0, 81.0))] {
            for (dl, dp) in [(0.0, 0.0), (20.0, 8.0), (-25.0, 11.0), (30.0, -12.0)] {
                let (lon, lat) = (g.middle().0 + dl, g.middle().1 + dp);
                let (o, e, n) = (g.project(lon, lat), g.project(lon + d, lat), g.project(lon, lat + d));
                let cell = ((e.0 - o.0) * (n.1 - o.1) - (e.1 - o.1) * (n.0 - o.0)).abs();
                let share = cell / (d * RAD * d * RAD * (lat * RAD).cos());
                assert!((share - 1.0).abs() < 1e-3, "{:?} at {lon},{lat}: {share}", g.middle());
            }
        }
    }

    /// A place read back from the page is the place that was drawn there, on all three
    /// maps, and there is none past the edge of the earth.
    #[test]
    fn a_projected_position_is_read_back_as_its_place() {
        for g in [area(), angle(), region((-125.0, -67.0), (25.0, 49.0)), region((160.0, 200.0), (-50.0, -5.0))] {
            for (dl, lat) in [(0.0, 0.0), (17.0, 44.0), (-31.0, -12.5), (40.0, 71.0)] {
                let lon = g.middle().0 + dl;
                let (x, y) = g.project(lon, lat);
                let (l, p) = g.place(x, y).expect("on the earth");
                assert!((l - lon).abs() < 1e-6 && (p - lat).abs() < 1e-6, "{lon},{lat} came back {l},{p}");
            }
        }
        assert_eq!(area().place(2.8, 0.0), None);
        assert_eq!(region((0.0, 10.0), (0.0, 10.0)).place(1.5, 1.5), None);
        // The place opposite the middle is the rim, and never the middle.
        let far = region((0.0, 10.0), (-5.0, 5.0)).project(185.0, 0.0);
        assert!((far.0.hypot(far.1) - 2.0).abs() < 1e-3, "{far:?}");
    }

    /// Rows on both sides of the 180th meridian are one stretch, written past 180. A
    /// table that covers the earth stays as it is written, and so does a line all the
    /// way around, whose two ends are one meridian.
    #[test]
    fn longitudes_are_counted_the_short_way_around() {
        assert_eq!(stretch(&[]), None);
        assert_eq!(stretch(&[(12.0, 12.0)]), Some((12.0, 12.0)));
        assert_eq!(stretch(&[(-12.0, 3.0), (20.0, 42.0)]), Some((-12.0, 42.0)));
        assert_eq!(stretch(&[(113.0, 153.0), (177.0, 180.0), (-180.0, -178.0)]), Some((113.0, 182.0)));
        assert_eq!(stretch(&[(127.0, 127.0), (-118.0, -118.0)]), Some((127.0, 242.0)));
        assert_eq!(stretch(&[(-171.0, -66.0), (172.0, 180.0)]), Some((172.0, 294.0)));
        assert_eq!(stretch(&[(-74.0, -74.0), (0.0, 0.0), (140.0, 140.0)]), Some((-74.0, 140.0)));
        assert_eq!(stretch(&[(-180.0, 180.0)]), Some((-180.0, 180.0)));
    }

    /// A ring that passes through its own first point is one ring, and two rings that
    /// start at one point are two. An open one is reported, and is still a ring.
    #[test]
    fn a_ring_ends_where_the_rest_still_closes() {
        let (a, b, c, d, e) = ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0));
        assert_eq!(rings(&[a, b, c, a]), (vec![(0, 3)], true));
        assert_eq!(rings(&[a, b, c, a, d, e, a]), (vec![(0, 6)], true), "a figure of eight");
        assert_eq!(rings(&[a, b, c, a, a, d, e, a]), (vec![(0, 3), (4, 7)], true));
        assert_eq!(rings(&[a, b, c, a, d, e, b, d]), (vec![(0, 3), (4, 7)], true));
        assert_eq!(rings(&[a, b, c, a, d, e]), (vec![(0, 3), (4, 5)], false));
        assert_eq!(rings(&[]), (vec![], true));
        assert_eq!(rings(&[(0.0, 0.0), b, c, (-0.0, 0.0)]).1, true, "one zero, two ways to write it");
    }

    /// A name stands in the widest part of a region: out of its hole, and on the arm of an
    /// L that is wide rather than the one that is tall.
    #[test]
    fn a_name_stands_where_it_fits_best() {
        let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 2.0), (2.0, 2.0), (2.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        let ((x, y), area) = widest(&l).unwrap();
        assert!(y > 0.5 && y < 1.5 && x > 1.5 && x < 8.5, "{x}, {y}");
        assert!((area - 36.0).abs() < 1e-9, "{area}");
        let mut holed = vec![(0.0, 0.0), (12.0, 0.0), (12.0, 6.0), (0.0, 6.0), (0.0, 0.0)];
        holed.extend([(1.0, 1.0), (8.0, 1.0), (8.0, 5.0), (1.0, 5.0), (1.0, 1.0)]);
        let ((x, _), area) = widest(&holed).unwrap();
        assert!(x > 8.0, "{x}");
        assert!((area - 72.0).abs() < 1e-9);
        assert_eq!(widest(&[(0.0, 0.0), (1.0, 1.0)]), None);
        assert_eq!(widest(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.0, 0.0)]), None);
    }

    /// A region cut to a box is closed along it, keeps its rows' other columns, and is
    /// found a whole turn away where the window runs past 180. One that only touches the
    /// box is outside it, and a box inside a region is filled.
    #[test]
    fn a_region_is_cut_at_the_box_and_closed_again() {
        use crate::data::DataFrame;
        let square = |name: &str, w: f64| {
            let xs = [w, w + 10.0, w + 10.0, w, w];
            (xs.to_vec(), vec![0.0, 0.0, 10.0, 10.0, 0.0], vec![name.to_string(); 5])
        };
        let (mut x, mut y, mut g) = (Vec::new(), Vec::new(), Vec::new());
        for (n, w) in [("in", 0.0), ("touches", -10.0), ("far", 40.0), ("over", -180.0)] {
            let (a, b, c) = square(n, w);
            x.extend(a); y.extend(b); g.extend(c);
        }
        let df = DataFrame::new().with_float("lon", x).with_float("lat", y).with_str("g", g);
        let cut = regions_in_box(&df, "lon", "lat", "g", (0.0, 4.0), (5.0, f64::INFINITY), false);
        assert_eq!((cut.all.len(), cut.kept.len()), (4, 1));
        let (lon, lat) = (cut.df.float_col("lon").unwrap(), cut.df.float_col("lat").unwrap());
        assert_eq!((lon.first(), lat.first()), (lon.last(), lat.last()), "closed");
        assert!(lon.iter().all(|v| (0.0..=4.0).contains(v)) && lat.iter().all(|v| (5.0..=10.0).contains(v)));
        assert!(cut.df.str_col("g").unwrap().iter().all(|n| n == "in"));
        let within = regions_in_box(&df, "lon", "lat", "g", (3.0, 4.0), (5.0, 6.0), false);
        assert_eq!(within.df.len(), 5, "a window inside one region is filled by it");
        let turned = regions_in_box(&df, "lon", "lat", "g", (170.0, 185.0), (0.0, 10.0), true);
        assert!(turned.kept.contains("over") && turned.df.float_col("lon").unwrap().iter().all(|&v| (180.0..=185.0).contains(&v)));
        assert!(regions_in_box(&df, "lon", "lat", "g", (170.0, 185.0), (0.0, 10.0), false).kept.is_empty());
    }

    /// A path keeps the first point past the box on each side and breaks between, and
    /// one whose every point is outside is drawn where it crosses.
    #[test]
    fn a_path_is_cut_where_it_leaves_the_box() {
        use crate::data::DataFrame;
        let df = DataFrame::new()
            .with_float("lon", vec![-9.0, -5.0, 1.0, 2.0, 6.0, 8.0, 3.0, -5.0, 5.0, 20.0, 30.0])
            .with_float("lat", vec![1.0; 11])
            .with_str("g", ["a", "a", "a", "a", "a", "a", "a", "b", "b", "c", "c"].map(String::from).to_vec());
        let cut = paths_in_box(&df, "lon", "lat", &["g"], (0.0, 4.0), (0.0, 2.0), false);
        let lon: Vec<String> = cut.df.float_col("lon").unwrap().iter().map(|v| format!("{v}")).collect();
        assert_eq!(lon, ["-5", "1", "2", "6", "NaN", "8", "3", "-5", "5"]);
        let past = cut.df.float_col(SEAM_CUT).unwrap();
        assert_eq!(past, &vec![1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0], "no arrowhead past the edge");
        assert_eq!((cut.all.len(), cut.kept.len()), (3, 2));
    }

    /// A line is cut exactly where it meets the rectangle, once for each time it is in.
    #[test]
    fn a_line_is_cut_into_the_strokes_inside_a_rectangle() {
        let line = [(-1.0, 0.5), (0.5, 0.5), (2.0, 0.5), (2.0, 0.8), (0.5, 0.8)];
        assert_eq!(inside(&line, (0.0, 1.0), (0.0, 1.0)),
                   vec![vec![(0.0, 0.5), (0.5, 0.5), (1.0, 0.5)], vec![(1.0, 0.8), (0.5, 0.8)]]);
        assert!(inside(&[(2.0, 0.0), (2.0, 1.0)], (0.0, 1.0), (0.0, 1.0)).is_empty());
        assert!(inside(&[(f64::NAN, 0.0), (0.5, 0.5)], (0.0, 1.0), (0.0, 1.0)).is_empty());
    }

    /// What a panel shows holds everything drawn in it, and a panel with a pole in it
    /// shows every longitude.
    #[test]
    fn a_panel_with_a_pole_in_it_shows_every_longitude() {
        let g = region((-12.0, 42.0), (34.0, 72.0));
        let ((w, e), (s, n)) = g.project_domain((Some(-12.0), Some(42.0)), (Some(34.0), Some(72.0)), (0.0, 0.0), (0.0, 0.0));
        let (xs, ys) = ((w.unwrap(), e.unwrap()), (s.unwrap(), n.unwrap()));
        let (lon, lat) = g.reach(xs, ys);
        assert!(lon.0 < -30.0 && lon.1 > 60.0 && lon.1 < 180.0, "the corners show more: {lon:?}");
        assert!(lat.0 < 34.0 && lat.1 > 72.0 && lat.1 < 90.0, "{lat:?}");
        let (lon, lat) = g.reach(xs, (ys.0, 1.0));
        assert_eq!((lon, lat.1), ((-165.0, 195.0), 90.0));
    }
}
