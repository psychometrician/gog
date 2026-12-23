//! The map's plane: which degrees a map shows, where its middle is, and where each
//! row lands on it.
//!
//! `render::geo` holds the projections and the cutting, which know nothing of a plot.
//! This file asks them the plot's questions in order: what the layers cover, what
//! `limits` states, which projection that makes, what of each shape the panel shows,
//! and where the degree ticks meet its edges.

use super::*;
use crate::render::geo::{self, Geo};

/// A map after its frames were projected, and what the fit and the ticks need of it.
pub(super) struct MapPlane {
    pub(super) geo: Geo,
    /// The longitudes and the latitudes the layers cover inside `limits`, in degrees.
    /// The first may run past 180 on a map of a region (`geo::stretch`).
    pub(super) lon: (f64, f64),
    pub(super) lat: (f64, f64),
    /// The degrees the map is of: the stated ends, and the layers' own where an end is
    /// left open.
    pub(super) shown: ((f64, f64), (f64, f64)),
    /// The stated domain in projected units, an open end left open for the fit
    /// (`Geo::project_domain`).
    pub(super) domain: ((Option<f64>, Option<f64>), (Option<f64>, Option<f64>)),
    /// What the two axes are fitted to: the projected extent of everything inside
    /// `limits`. A shape cut at the panel's edge keeps a little past it, which the fit
    /// may not see.
    pub(super) fit: DataFrame,
    /// The southern and the northern end of a map whose frame is the earth's own edge
    /// (`lay_out`), or `None` for one drawn in a rectangle.
    pub(super) earth: Option<(f64, f64)>,
}

/// Project every frame of a map in place, and say what was made of it.
///
/// **The map space, in one place.** Longitude and latitude become positions
/// on the flat page here, before anything is fitted, so the ranges the caller fits
/// are the *projected* ranges, the panel comes out the shape of the map,
/// and every reader downstream (the ticks, the marks, the legends) works on ordinary
/// numbers and is never told a projection happened. The degree extents are read
/// *before* the projection and kept, because a reader is owed ticks in degrees and
/// they cannot be recovered afterwards.
///
/// `None` when no layer holds a longitude or a latitude.
pub(super) fn lay_out(
    spec: &PlotSpec, view: &crate::ir::MapView, frames: &mut [Vec<DataFrame>],
    x_field: &str, y_field: &str, remarks: &mut Vec<Diagnostic>,
) -> Option<MapPlane> {
    let stated = (scale::domain_of(spec.axis_def(&Channel::X)), scale::domain_of(spec.axis_def(&Channel::Y)));
    let any_stated = [stated.0 .0, stated.0 .1, stated.1 .0, stated.1 .1].iter().any(Option::is_some);
    // The shapes `limits` cuts rather than leaves out (`legality::traces_a_shape`).
    let shapes: Vec<bool> = spec.layers.iter()
        .map(|l| any_stated && crate::legality::traces_a_shape(spec, l)).collect();
    let series: Vec<Vec<String>> = spec.layers.iter().map(|l| path_series(l, frames)).collect();
    let open = |(lo, hi): (Option<f64>, Option<f64>)| (lo.unwrap_or(f64::NEG_INFINITY), hi.unwrap_or(f64::INFINITY));
    let fields = (x_field, y_field);

    // In a stated window a shape is counted in one turn, cut where that turn ends. The map
    // of a region has no such edge, and its panel may show more than its window, so
    // there the shapes are cut to what the panel shows and only measured this way.
    let window = crate::legality::longitude_turn(spec);
    let region = matches!(stated.0, (Some(w), Some(e)) if geo::is_region(view, (w, e)));
    let counted = |li: usize, df: &DataFrame, turn: (f64, f64)| {
        let strokes: Vec<&str> = series.get(li).into_iter().flatten().map(String::as_str).collect();
        let Some(layer) = spec.layers.get(li) else { return df.clone() };
        let of = match region_field(spec, layer) {
            _ if layer.mark == Mark::Path => geo::Around::Paths(&strokes),
            _ if layer.mark == Mark::Zone && df.float_col(crate::transform::FIELD_RING).is_some() => geo::Around::Rings,
            Some(g) => geo::Around::Regions(g),
            None => geo::Around::Places,
        };
        geo::once_around(df, x_field, y_field, of, turn)
    };
    if let Some(turn) = window.filter(|_| !region) {
        for (li, df) in frames.iter_mut().flat_map(|p| p.iter_mut().enumerate()) {
            *df = counted(li, df, turn);
        }
    }

    // What lies inside the stated degrees: every row but a shape's, whose rows outside
    // them were kept for the cut.
    let inner: Vec<Vec<Option<DataFrame>>> = frames.iter().map(|p| p.iter().enumerate().map(|(li, df)| {
        shapes.get(li).copied().unwrap_or(false)
            .then(|| {
                let df = window.map_or_else(|| df.clone(), |turn| counted(li, df, turn));
                within(cut(spec, &series[li], li, &df, fields, open(stated.0), open(stated.1), false).df,
                    x_field, y_field, stated)
            })
    }).collect()).collect();
    let seen = |p: usize, li: usize| inner[p][li].as_ref().unwrap_or(&frames[p][li]);

    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut lat_span = (f64::INFINITY, f64::NEG_INFINITY);
    for p in 0..frames.len() {
        for li in 0..frames[p].len() {
            let df = seen(p, li);
            spans.extend(longitudes(spec.layers.get(li), df, x_field, y_field, series.get(li)));
            for &v in df.float_col(y_field).into_iter().flatten().filter(|v| v.is_finite()) {
                lat_span = (lat_span.0.min(v), lat_span.1.max(v));
            }
        }
    }
    let raw = spans.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| (a.min(s.0), b.max(s.1)));
    // A stated end is a number on the table's own count, so only a stretch the rows
    // choose alone is read the short way around.
    let lon_span = match (stated.0, view.preserve) {
        ((None, None), crate::ir::Preserve::Area) => geo::stretch(&spans),
        _ => (raw.0 <= raw.1).then_some(raw),
    };
    let lat_span = (lat_span.0 <= lat_span.1).then_some(lat_span);
    if lon_span.is_none() && lat_span.is_none() {
        return None;
    }
    // **A map with no longitude spans the world** (and with no latitude, the
    // world's height): a lone `rule + y(lat)` read nothing on `x`, so the
    // panel had no width and drew as a sliver (ruled 2026-10-13, the mark ×
    // space grid). A position the data fills keeps its own extent, and a stated
    // `limits` still decides.
    let world = |stated: (Option<f64>, Option<f64>), empty: bool, (lo, hi): (f64, f64)| match empty {
        true => (stated.0.or(Some(lo)), stated.1.or(Some(hi))),
        false => stated,
    };
    let box_x = world(stated.0, lon_span.is_none(), (-180.0, 180.0));
    let box_y = world(stated.1, lat_span.is_none(), (-90.0, 90.0));
    let (lon, lat) = (lon_span.unwrap_or((-180.0, 180.0)), lat_span.unwrap_or((-90.0, 90.0)));
    let ends = |b: (Option<f64>, Option<f64>), d: (f64, f64)| (b.0.unwrap_or(d.0), b.1.unwrap_or(d.1));
    let geo = Geo::new(view, ends(box_x, lon), ends(box_y, lat));
    // **A map of the world shows the whole earth, inside the earth's own edge** (ruled
    // 2026-12-23). Fitted to its data, it was a rectangle cut through the oceans, and
    // two of its curved meridians made an oval that looked like the edge and was not.
    // Stated latitudes cut the top and the bottom, whose parallels are straight. A
    // stated longitude asks for a part of the world, which is drawn in a rectangle,
    // unless it states a whole turn, which chooses the middle of the map.
    let turned = matches!(stated.0, (Some(w), Some(e)) if e - w >= 360.0 - 1e-9);
    let earth = (geo.is_world() && (stated.0 == (None, None) || turned))
        .then(|| (box_y.0.unwrap_or(-90.0).max(-90.0), box_y.1.unwrap_or(90.0).min(90.0)))
        .filter(|(s, n)| s < n);
    let (box_x, box_y) = match earth {
        Some((s, n)) => {
            let middle = geo.middle().0;
            ((Some(middle - 180.0), Some(middle + 180.0)), (Some(s), Some(n)))
        }
        None => (box_x, box_y),
    };
    let domain = geo.project_domain(box_x, box_y, lon, lat);

    // What the axes are fitted to, read off the frames inside the box.
    let mut extent = [(f64::INFINITY, f64::NEG_INFINITY); 2];
    let mut widen = |df: &DataFrame| for (e, f) in extent.iter_mut().zip([x_field, y_field]) {
        for &v in df.float_col(f).into_iter().flatten().filter(|v| v.is_finite()) {
            *e = (e.0.min(v), e.1.max(v));
        }
    };
    for df in inner.iter().flatten().flatten() {
        widen(&geo::project_frame(df, &geo, x_field, y_field));
    }

    // The degrees the panel shows, with room past them so that no cut edge is seen. A
    // stated end is the panel's own edge. An open one is fitted after this, with a
    // margin and room for labels, so it is given half the panel.
    let show = any_stated.then(|| {
        let all = |(lo, hi): (f64, f64)| (Some(lo), Some(hi));
        let whole = geo.project_domain(all(ends(box_x, lon)), all(ends(box_y, lat)), lon, lat);
        let side = |stated: (Option<f64>, Option<f64>), whole: (Option<f64>, Option<f64>)| {
            let (lo, hi) = (whole.0.unwrap_or(-4.0), whole.1.unwrap_or(4.0));
            let w = (hi - lo).max(1e-9);
            let past = |end: Option<f64>| w * if end.is_some() { 0.02 } else { 0.5 };
            (lo - past(stated.0), hi + past(stated.1))
        };
        geo.reach(side(domain.0, whole.0), side(domain.1, whole.1))
    });
    // Counted over every panel and every moment, so a layer is reported once.
    let mut names: Vec<[std::collections::HashSet<String>; 2]> = vec![Default::default(); spec.layers.len()];
    for (p, layers) in frames.iter_mut().enumerate() {
        for (li, df) in layers.iter_mut().enumerate() {
            let shape = inner[p][li].is_some();
            // A path is cut where it crosses the seam, in degrees, before
            // anything is projected (`geo::cut_at_seam`); its strokes split
            // by a categorical color, a group or a pattern, as it draws them.
            // On the whole earth every row is first counted within the map's one turn
            // (`geo::once_around`), as it was above in a stated window.
            let turn = window.or(earth.map(|_| (geo.middle().0 - 180.0, geo.middle().0 + 180.0)));
            if let (Some(turn), None) = (turn, window) {
                *df = counted(li, df, turn);
            }
            if geo.has_seam() && spec.layers.get(li).is_some_and(|l| l.mark == Mark::Path) {
                let strokes: Vec<&str> = series[li].iter().map(String::as_str).collect();
                *df = geo::cut_at_seam(df, x_field, y_field, &strokes, turn);
            }
            if let (Some((lon, lat)), true) = (show, shape) {
                let cut = cut(spec, &series[li], li, df, fields, lon, lat, !geo.has_seam());
                *df = cut.df;
                names[li][0].extend(cut.all);
            }
            *df = geo::project_frame(df, &geo, x_field, y_field);
            if shape {
                // Read at the panel's own edge, and not in the room past it. A shape the
                // panel does not show leaves the table too, or a continent off the map
                // had its line in the legend and stretched the color scale.
                let on = cut(spec, &series[li], li, df, fields, open(domain.0), open(domain.1), false).kept;
                let here: Vec<bool> = (0..df.len()).map(|i| on.contains(&shape_name(spec, &series[li], li, df, i))).collect();
                *df = df.keep_rows(&here);
                names[li][1].extend(on);
            } else {
                widen(df);
            }
            // Read after the extents, so a map of names alone still holds the outlines.
            if let Some((l, g)) = spec.layers.get(li).and_then(|l| Some((l, spec.names_regions(l)?))) {
                *df = geo::name_places(df, l, x_field, y_field, g, false);
            }
        }
    }
    for (layer, [all, kept]) in spec.layers.iter().zip(&names) {
        note_left_out(layer, all.len(), all.len() - kept.len(), remarks);
    }
    let fit = [x_field, y_field].iter().zip(extent).filter(|(_, e)| e.0 <= e.1)
        .fold(DataFrame::new(), |df, (f, e)| df.with_float(*f, vec![e.0, e.1]));
    let shown = (ends(box_x, lon), ends(box_y, lat));
    Some(MapPlane { geo, lon, lat, shown, domain, fit, earth })
}

/// Cut one layer's shapes to a box, by what its mark draws.
#[allow(clippy::too_many_arguments)]
fn cut(
    spec: &PlotSpec, series: &[String], li: usize, df: &DataFrame, (x_field, y_field): (&str, &str),
    across: (f64, f64), up: (f64, f64), turns: bool,
) -> geo::CutShapes {
    let layer = &spec.layers[li];
    match region_field(spec, layer) {
        Some(g) => geo::regions_in_box(df, x_field, y_field, g, across, up, turns),
        None => {
            let series: Vec<&str> = series.iter().map(String::as_str).collect();
            geo::paths_in_box(df, x_field, y_field, &series, across, up, turns)
        }
    }
}

/// The column whose values are the regions a layer fills or names.
fn region_field<'a>(spec: &'a PlotSpec, layer: &'a Layer) -> Option<&'a str> {
    match layer.mark {
        Mark::Zone => layer.encodings.get(&Channel::Group).map(|g| g.field.as_str()),
        _ => spec.names_regions(layer),
    }
}

/// The shape row `i` belongs to, named as `cut` names it.
fn shape_name(spec: &PlotSpec, series: &[String], li: usize, df: &DataFrame, i: usize) -> String {
    let layer = &spec.layers[li];
    match region_field(spec, layer) {
        Some(g) => df.str_col(g).and_then(|c| c.get(i).cloned()).unwrap_or_default(),
        None => {
            let series: Vec<&str> = series.iter().map(String::as_str).collect();
            geo::series_key(df, &series, i).join(" ")
        }
    }
}

/// The columns that split a path into strokes, as `cut_at_seam` reads them: the ones it is
/// drawn by, and the number of a density's or a contour's ring. Two rings of one level a
/// half turn apart were joined across the seam.
fn path_series(layer: &Layer, frames: &[Vec<DataFrame>]) -> Vec<String> {
    [Channel::Color, Channel::Group, Channel::Pattern].iter()
        .filter_map(|ch| layer.encodings.get(ch).map(|c| c.field.clone()))
        .filter(|f| frames.iter().flatten().any(|df| df.str_col(f).is_some()))
        .chain(frames.iter().flatten().any(|df| df.float_col(crate::transform::FIELD_RING).is_some())
            .then(|| crate::transform::FIELD_RING.to_string()))
        .collect()
}

/// A cut path keeps the first point past the box on each side; the fit reads the ones
/// inside it.
fn within(
    df: DataFrame, x_field: &str, y_field: &str,
    stated: ((Option<f64>, Option<f64>), (Option<f64>, Option<f64>)),
) -> DataFrame {
    let (Some(x), Some(y)) = (df.float_col(x_field), df.float_col(y_field)) else { return df };
    // Rounding may leave a point the cut put on the edge a hair past it.
    let holds = |(lo, hi): (Option<f64>, Option<f64>), v: f64|
        lo.map_or(true, |l| v >= l - 1e-9) && hi.map_or(true, |h| v <= h + 1e-9);
    let keep: Vec<bool> = x.iter().zip(y).map(|(&x, &y)| holds(stated.0, x) && holds(stated.1, y)).collect();
    df.keep_rows(&keep)
}

/// The stretches of longitude a frame covers, for `geo::stretch`: a point covers its
/// own, and a ring or a run of a path covers everything between its two ends.
fn longitudes(
    layer: Option<&Layer>, df: &DataFrame, x_field: &str, y_field: &str, series: Option<&Vec<String>>,
) -> Vec<(f64, f64)> {
    let Some(x) = df.float_col(x_field) else { return Vec::new() };
    let ends = |v: &[f64]| v.iter().filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    let points = || x.iter().filter(|v| v.is_finite()).map(|&v| (v, v)).collect::<Vec<_>>();
    let Some(layer) = layer else { return points() };
    let runs = |same: &dyn Fn(usize, usize) -> bool| -> Vec<(usize, usize)> {
        let (mut out, mut from) = (Vec::new(), 0);
        for i in 1..=x.len() {
            if i == x.len() || !same(i - 1, i) {
                out.push((from, i));
                from = i;
            }
        }
        out
    };
    let cells = df.float_col(crate::transform::FIELD_RING);
    let group = layer.encodings.get(&Channel::Group).and_then(|g| df.str_col(&g.field));
    match (&layer.mark, cells, group, df.float_col(y_field)) {
        (Mark::Zone, Some(ring), _, _) => runs(&|a, b| ring[a] == ring[b]).into_iter()
            .map(|(a, b)| ends(&x[a..b])).collect(),
        (Mark::Zone, None, Some(g), Some(y)) => runs(&|a, b| g.get(a) == g.get(b)).into_iter()
            .flat_map(|(a, b)| {
                let at: Vec<(f64, f64)> = (a..b).map(|i| (x[i], y.get(i).copied().unwrap_or(f64::NAN)))
                    .filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
                let lons: Vec<f64> = at.iter().map(|p| p.0).collect();
                geo::rings(&at).0.into_iter().map(|(i, j)| ends(&lons[i..=j])).collect::<Vec<_>>()
            }).collect(),
        (Mark::Path, ..) => {
            let names: Vec<&Vec<String>> = series.into_iter().flatten().filter_map(|f| df.str_col(f)).collect();
            let one = |a: usize, b: usize| names.iter().all(|c| c.get(a) == c.get(b))
                && cells.map_or(true, |ring| ring.get(a) == ring.get(b));
            // A step of more than half a turn is taken the short way, across the seam,
            // and a whole turn is a line all the way around.
            let short = |a: usize, b: usize| { let d = (x[b] - x[a]).abs(); d > 180.0 && d < 360.0 };
            let mut out: Vec<(f64, f64)> = runs(&|a, b| one(a, b) && x[a].is_finite() && x[b].is_finite() && !short(a, b))
                .into_iter().map(|(a, b)| ends(&x[a..b])).collect();
            out.extend((1..x.len()).filter(|&i| one(i - 1, i) && short(i - 1, i))
                .map(|i| (x[i].max(x[i - 1]), x[i].min(x[i - 1]) + 360.0)));
            out
        }
        _ => points(),
    }
}

/// Say how many of a layer's shapes lie outside the map `limits` leaves (spec §12:
/// nothing is left out in silence). A shape cut at the edge is on the map, where the
/// reader sees it end, so it is not counted.
fn note_left_out(layer: &Layer, all: usize, gone: usize, remarks: &mut Vec<Diagnostic>) {
    if gone == 0 {
        return;
    }
    let (what, named) = match layer.mark {
        Mark::Zone | Mark::Text => ("regions", layer.encodings.get(&Channel::Group).map(|d| d.field.clone())),
        _ => ("paths", None),
    };
    let by = named.map_or(String::new(), |g| format!(" of `{g}`"));
    let note = Diagnostic {
        kind: crate::legality::DiagnosticKind::Assumption,
        message: format!(
            "gog: `limits` leaves {gone} of {all} {what}{by} outside the map, so they are not \
             drawn. One that crosses the map's edge is drawn up to it. Widen the limits to \
             show more."),
    };
    // Said once of regions that one layer fills and another names.
    if !remarks.iter().any(|r| r.message == note.message) {
        remarks.push(note);
    }
}

/// A map's degree lines: its projection, the degrees each set is drawn at, and what
/// the panel shows.
pub(super) struct Graticule {
    pub(super) geo: Geo,
    pub(super) lons: Vec<f64>,
    /// The parallels, on a map where they bend. Elsewhere they are the straight lines
    /// the `y` ticks already place.
    pub(super) lats: Vec<f64>,
    /// The latitudes at the panel's bottom and top, where parallels are straight.
    pub(super) edge: (f64, f64),
    /// The ends of a map framed by the earth's own edge (`MapPlane::earth`).
    pub(super) earth: Option<(f64, f64)>,
    /// Whether the plot states its longitude ticks, which are then all written.
    pub(super) listed: bool,
}

/// A degree as a map writes it: `100°W`, `50°N`, and `0°` for the equator and the prime
/// meridian (ruled 2026-12-23). A minus sign is the table's way of saying west or south.
/// A longitude is counted within half a turn of 0 whichever count the table uses, so 190
/// is `170°W`; 180 is both east and west, and takes no letter.
pub(super) fn degree_label(v: f64, step: f64, lon: bool) -> String {
    let v = if lon { half_turn(v) } else { v };
    let number = crate::render::ticks::format_tick(v.abs(), step);
    format!("{number}{}", degree_sign(v, lon, number.parse() == Ok(0.0)))
}

/// A longitude between -180 and 180.
fn half_turn(v: f64) -> f64 {
    if (-180.0..=180.0).contains(&v) { v } else { v - 360.0 * (v / 360.0).round() }
}

fn degree_sign(v: f64, lon: bool, zero: bool) -> &'static str {
    match (lon, v < 0.0) {
        _ if zero || (lon && v.abs() == 180.0) => "°",
        (true, true) => "°W",
        (true, false) => "°E",
        (false, true) => "°S",
        (false, false) => "°N",
    }
}

/// The labels of a stated list of ticks, at one number of decimal places.
pub(super) fn stated_degrees(at: &[f64], lon: bool) -> TickSpec {
    let at: Vec<f64> = at.iter().map(|&v| if lon { half_turn(v) } else { v }).collect();
    let mut spec = crate::render::ticks::stated_ticks_at(&at.iter().map(|v| v.abs()).collect::<Vec<_>>(), None, false);
    for (label, &v) in spec.labels.iter_mut().zip(&at) {
        match v == 0.0 {
            true => *label = "0°".to_string(),
            false => label.push_str(degree_sign(v, lon, false)),
        }
    }
    spec
}

/// The step between a map's ticks, in degrees. Ten degrees and less is read in tens as
/// any other number is, and a wider step divides the turn: 30, 60 or 90, where a plain
/// axis would step by 50 or 100.
fn degree_step(picked: f64, (lo, hi): (f64, f64), n: usize) -> f64 {
    match picked > 20.0 {
        false => picked,
        true => [30.0, 60.0].into_iter().find(|s| (hi - lo) / s <= n as f64 + 1e-9).unwrap_or(90.0),
    }
}

/// Round ticks between two degrees, on a map whose lines are straight at its edges.
pub(super) fn degree_ticks((lo, hi): (f64, f64), n: usize, lon: bool) -> TickSpec {
    let picked = crate::render::ticks::nice_ticks_within(lo, hi, n, Some((lo, hi)));
    let step = degree_step(picked.step, (lo, hi), n);
    let values: Vec<f64> = match step == picked.step {
        true => picked.values,
        false => ((lo / step - 1e-9).ceil() as i64..=(hi / step + 1e-9).floor() as i64).map(|k| k as f64 * step).collect(),
    };
    let labels = values.iter().map(|&v| degree_label(v, step, lon)).collect();
    TickSpec { values, labels, step, widened: picked.widened }
}

/// The ticks of a map framed by the earth's own edge, and its degree lines: one every
/// 30 degrees unless the plot says otherwise. Each longitude is numbered where its line
/// meets the bottom of the earth, and each latitude where its line meets the left side.
pub(super) fn earth_ticks(
    plane: &MapPlane, ends: (f64, f64),
    counts: (Option<usize>, Option<usize>), stated: (Option<Vec<f64>>, Option<Vec<f64>>),
) -> (TickSpec, TickSpec, Graticule) {
    let geo = plane.geo;
    let middle = geo.middle().0;
    let listed = stated.0.is_some();
    let set = |(lo, hi): (f64, f64), n: Option<usize>, stated: Option<Vec<f64>>, lon: bool| -> (Vec<f64>, Vec<String>) {
        let inside = |v: f64| v >= lo - 1e-9 && v <= hi + 1e-9;
        if let Some(at) = stated {
            let near = |v: f64| if lon && !inside(v) { v - 360.0 * ((v - middle) / 360.0).round() } else { v };
            return at.iter().map(|&v| near(v)).zip(stated_degrees(&at, lon).labels).filter(|(v, _)| inside(*v)).unzip();
        }
        let step = n.map_or(30.0, |n| {
            degree_step(crate::render::ticks::nice_ticks_within(lo, hi, n, Some((lo, hi))).step, (lo, hi), n)
        });
        // The edge itself is drawn as the frame, and the poles are its ends.
        let (a, b) = ((lo / step - 1e-9).ceil() as i64, (hi / step + 1e-9).floor() as i64);
        (a..=b).map(|k| k as f64 * step).filter(|v| *v > lo + 1e-9 && *v < hi - 1e-9)
            .map(|v| (v, degree_label(v, step, lon))).unzip()
    };
    let (lons, across) = set((middle - 180.0, middle + 180.0), counts.0, stated.0, true);
    let (lats, up) = set(ends, counts.1, stated.1, false);
    let place = crate::render::ticks::ticks_with_labels;
    let x = place(lons.iter().map(|&v| geo.project(v, ends.0).0).collect(), across);
    let y = place(lats.iter().map(|&v| geo.project(middle, v).1).collect(), up);
    (x, y, Graticule { geo, lons, lats, edge: ends, earth: Some(ends), listed })
}

/// The ticks of a map of a region, and its degree lines.
///
/// Both sets of lines bend, so each number is written where its line meets the
/// panel's bottom edge, or its left one, and a line that meets neither is drawn
/// without a number. The step is chosen over the degrees the map is of, as on every
/// map, and the lines are drawn at that step over the whole panel, whose corners show
/// more degrees than that.
pub(super) fn region_ticks(
    plane: &MapPlane, xs: (f64, f64), ys: (f64, f64),
    counts: (usize, usize), stated: (Option<Vec<f64>>, Option<Vec<f64>>),
) -> (TickSpec, TickSpec, Graticule) {
    let geo = plane.geo;
    let reach = geo.reach(xs, ys);
    let near = |v: f64| v - 360.0 * ((v - (reach.0 .0 + reach.0 .1) / 2.0) / 360.0).round();
    let set = |shown: (f64, f64), over: (f64, f64), n: usize, stated: Option<Vec<f64>>, lon: bool| {
        let listed = stated.is_some();
        let (lines, numbers) = match stated {
            Some(at) => {
                let t = stated_degrees(&at, lon);
                (at.iter().map(|&v| if lon { near(v) } else { v }).collect(), t)
            }
            None => {
                let picked = crate::render::ticks::nice_ticks_within(shown.0, shown.1, n, Some(shown));
                let step = degree_step(picked.step, shown, n);
                let (a, b) = ((over.0 / step - 1e-9).ceil() as i64, (over.1 / step + 1e-9).floor() as i64);
                // Once around: 180 degrees west is 180 degrees east.
                let b = if lon && (b - a) as f64 * step >= 360.0 - 1e-9 { b - 1 } else { b };
                let lines: Vec<f64> = (a..=b).map(|k| k as f64 * step)
                    .filter(|v| lon || v.abs() < 90.0).collect();
                let labels = lines.iter().map(|&v| degree_label(v, step, lon)).collect();
                let t = TickSpec { values: lines.clone(), labels, step, widened: picked.widened };
                (lines, t)
            }
        };
        // Where each line meets its edge, the first time.
        let mut met_at: Vec<(f64, f64, String)> = Vec::new();
        for (&v, label) in lines.iter().zip(&numbers.labels) {
            let strokes = if lon { geo.meridian(v, reach, xs, ys) } else { geo.parallel(v, reach, xs, ys) };
            let (wide, edge) = if lon { (ys.1 - ys.0, ys.0) } else { (xs.1 - xs.0, xs.0) };
            let met = strokes.iter().flat_map(|s| [s[0], s[s.len() - 1]])
                .find(|p| ((if lon { p.1 } else { p.0 }) - edge).abs() <= 1e-9 * wide.abs());
            if let Some(p) = met {
                met_at.push((if lon { p.0 } else { p.1 }, v, label.clone()));
            }
        }
        // **Lines crowd toward a corner the earth curves away from**, so their numbers
        // would run together there. The one nearest the map's middle is kept first, and
        // each other one only where it has room beside those. A stated list is written
        // whole, as on every other axis.
        if !listed {
            let (room, middle) = if lon { (0.07 * (xs.1 - xs.0), geo.middle().0) } else { (0.05 * (ys.1 - ys.0), geo.middle().1) };
            let mut order: Vec<usize> = (0..met_at.len()).collect();
            order.sort_by(|&a, &b| (met_at[a].1 - middle).abs().total_cmp(&(met_at[b].1 - middle).abs()));
            let mut kept: Vec<usize> = Vec::new();
            for i in order {
                if kept.iter().all(|&k| (met_at[k].0 - met_at[i].0).abs() >= room) {
                    kept.push(i);
                }
            }
            kept.sort_unstable();
            met_at = kept.into_iter().map(|i| met_at[i].clone()).collect();
        }
        let (values, labels): (Vec<f64>, Vec<String>) = met_at.into_iter().map(|(at, _, l)| (at, l)).unzip();
        let spec = TickSpec {
            widened: numbers.widened.map(|w| crate::render::ticks::Widening {
                asked: format!("{}°", w.asked), drawn: format!("{}°", w.drawn),
            }),
            ..crate::render::ticks::ticks_with_labels(values, labels)
        };
        (spec, lines)
    };
    let (x, lons) = set(plane.shown.0, reach.0, counts.0, stated.0, true);
    let (y, lats) = set(plane.shown.1, reach.1, counts.1, stated.1, false);
    (x, y, Graticule { geo, lons, lats, edge: (0.0, 0.0), earth: None, listed: false })
}
