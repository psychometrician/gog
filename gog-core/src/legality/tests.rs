use super::*;
use crate::ir::{Layer, PlotSpec};

/// **A cell holds one row** (2026-10-03). Rows that share a cell of a plain
/// zone and disagree on a mapped column would be drawn one on another, the
/// last hiding the rest; refused, with the count, and toward `zone * mean`
/// for a number. Rows that agree hide nothing, rows in different panels are
/// in different cells, and a summarizing transform makes one row per cell.
#[test]
fn a_plain_zone_refuses_a_cell_whose_rows_disagree() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let t = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("a", s(&["p", "p", "q"]))
        .with_str("b", s(&["u", "u", "v"]))
        .with_str("g", s(&["one", "two", "one"]))
        .with_str("same", s(&["k", "k", "k"]))
        .with_float("v", vec![1.0, 2.0, 3.0]))]);
    let tile = |color: &str| PlotSpec::new().data("t").x("a").y("b")
        .layer(Layer::new(Mark::Zone).encode(Channel::Color, color));
    let refused = |d: &[Diagnostic]| d.iter().find(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("one opaque rectangle per row")).map(|x| x.message.clone());

    let m = refused(&check(&tile("v"), &t)).expect("a number that differs inside a cell");
    assert!(m.contains("1 of its 2 cells holds rows with different `color(v)`")
        && m.contains("1 row would be hidden") && m.contains("`zone * mean + color(v)`"), "{m}");
    let m = refused(&check(&tile("g"), &t)).expect("a category that differs inside a cell");
    assert!(m.contains("`facet(<column>)`"), "{m}");
    assert!(refused(&check(&tile("same"), &t)).is_none(), "rows that agree hide nothing");
    assert!(refused(&check(&tile("v").facet_col("g"), &t)).is_none(),
        "rows in different panels are in different cells");
    let mean = PlotSpec::new().data("t").x("a").y("b")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean).encode(Channel::Color, "v"));
    assert!(refused(&check(&mean, &t)).is_none(), "`zone * mean` draws one row per cell");
}

fn data() -> HashMap<String, DataFrame> {
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0])
        .with_float("life", vec![4.0, 5.0, 6.0])
        .with_str(
            "continent",
            vec!["Asia".into(), "Europe".into(), "Africa".into()],
        )
        // A *second* categorical column, added when the tile plot shipped: the
        // rule that a category bounds its axis cannot be stated with one, because
        // a zone on `x(continent) + y(continent)` is a diagonal degenerate case
        // rather than the plot the rule is about.
        .with_str(
            "region",
            vec!["North".into(), "South".into(), "North".into()],
        )
        // A third *numeric* column, added when the terraced sheet shipped: a
        // surface reduces a named column on `z` while both floor axes stay
        // numeric, so it is the first mark needing three distinct numbers.
        .with_float("value", vec![7.0, 8.0, 9.0]);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);
    m
}

/// [`data`] with its two numbers unevenly spaced, so they are a scatter rather than
/// the lines of a grid: `data()`'s 1, 2, 3 and 4, 5, 6 are evenly spaced, and a
/// `zone` reads such numbers as cells (ruled 2026-12-12).
fn scatter_data() -> HashMap<String, DataFrame> {
    let mut m = data();
    let df = m.remove("t").unwrap()
        .with_float("gdp", vec![1.0, 2.3, 7.0])
        .with_float("life", vec![4.0, 4.7, 9.0]);
    m.insert("t".to_string(), df);
    m
}

fn base() -> PlotSpec {
    PlotSpec::new().data("t").x("gdp").y("life")
}

/// `data()` with two rows per continent, so a split area has a region to draw for
/// each: one row per group draws none, and the overlap note is about regions drawn.
fn two_per_continent() -> HashMap<String, DataFrame> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
        .with_float("life", vec![4.0, 5.0, 6.0, 5.0, 4.0, 6.0])
        .with_str("continent", s(&["Asia", "Asia", "Europe", "Europe", "Africa", "Africa"]));
    HashMap::from([("t".to_string(), df)])
}

fn kinds(d: &[Diagnostic]) -> Vec<DiagnosticKind> {
    d.iter().map(|x| x.kind).collect()
}

// -----------------------------------------------------------------------
// Can a value be turned back into the place it was drawn?
// -----------------------------------------------------------------------

/// The page re-derives positions rather than asking the picture, so it needs
/// to be told when a mark does not stand at its own value. A collision modifier
/// moves a row's mark without merging it, and the engine writes where it went,
/// so the page finds it there (`moved`, ruled 2026-12-14); a statistic draws one
/// shape for many rows, which no place can undo.
#[test]
fn a_moved_mark_is_reported_as_moved() {
    for (mark, t, why) in [
        (Mark::Point, Transform::Jitter, "moved"),
        (Mark::Point, Transform::Dodge, "moved"),
        (Mark::Bar, Transform::Stack, "moved"),
        (Mark::Bar, Transform::Dodge, "moved"),
        (Mark::Text, Transform::Repel, "moved"),
        (Mark::Point, Transform::Mean, "summary"),
        (Mark::Point, Transform::Bin, "summary"),
        (Mark::Area, Transform::Stack, "mark"),
    ] {
        let spec = base().layer(Layer::new(mark.clone()).transform(t.clone()));
        assert_eq!(why_not_placed(&spec), Some(why), "{mark:?} * {t:?}");
    }
    // The page reads a row of the plot's own table, so a moved layer on a table
    // of its own writes no place and keeps its word.
    let own = base().layer(Layer::new(Mark::Point).transform(Transform::Jitter).data("u"));
    assert_eq!(why_not_placed(&own), Some("jitter"));
}

/// A mark that draws one shape through many rows has no single row under a
/// pointer, whatever the transforms say.
#[test]
fn a_mark_spanning_rows_is_reported_too() {
    let spec = base().layer(Layer::new(Mark::Line));
    assert_eq!(why_not_placed(&spec), Some("mark"));
}

/// An untouched mark places its rows, and so does a plot where *one* layer
/// does. A jittered cloud under a `text` layer still has the text standing at
/// each row's value, and a pointer landing there has found something real, so
/// refusing the whole plot would take away an answer that was correct.
#[test]
fn one_honest_layer_is_enough() {
    assert_eq!(why_not_placed(&base().layer(Layer::new(Mark::Point))), None);
    let mixed = base()
        .layer(Layer::new(Mark::Point).transform(Transform::Jitter))
        .layer(Layer::new(Mark::Text));
    assert_eq!(why_not_placed(&mixed), None);
}

/// The messages, for an assertion that fails readably.
fn msgs(d: &[Diagnostic]) -> Vec<String> {
    d.iter().map(|x| x.message.clone()).collect()
}

// -----------------------------------------------------------------------
// Coord — a space with no marks in it at all (spec §15)
// -----------------------------------------------------------------------

/// One minimal, otherwise-clean sentence per space, so the assertion below is
/// about the space rather than about the plot being ill-formed. `Space` binds
/// a `z` because that, not the atom, is what makes a plot three-dimensional.
fn spec_in(space: SpaceKind) -> PlotSpec {
    let s = base().layer(Layer::new(Mark::Point));
    match space {
        SpaceKind::Flat => s,
        SpaceKind::Space => {
            s.z("value").coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        }
        SpaceKind::Polar => s.coord(CoordSpace::Polar(crate::ir::PolarView::default())),
        SpaceKind::Nest => s.coord(CoordSpace::Nest),
        SpaceKind::Globe => s.coord(CoordSpace::Globe(crate::ir::GlobeView::default())),
        SpaceKind::Map => s.coord(CoordSpace::Map(crate::ir::MapView::default())),
        // The network's minimum syllable is the edge, its layout, and the
        // space — a bare point has no place here, which its own gate says.
        SpaceKind::Network => base()
            .layer(Layer::new(Mark::Edge).layout("continent", "region"))
            .coord(CoordSpace::Network(crate::ir::NetworkView::default())),
    }
}

/// The whole `Spaces:` line in one test, read off `mark_draws_in_space` rather
/// than typed out: a space no mark stands in must be refused, and a space some
/// mark stands in must not be refused *here*, its own gate owning that.
///
/// `map` and `globe` were accepted and **drawn flat** for the project's life,
/// and no test could have caught it, because the assertion that would have and
/// the function that would have were the same absence. This one flips by itself
/// the day a space gains its first mark, which is how `map` will arrive.
#[test]
fn a_space_no_mark_stands_in_is_refused_rather_than_drawn_flat() {
    for space in ALL_SPACES {
        let mut out = Vec::new();
        check_coord(&mut out, &spec_in(space));
        let drawn = ALL_MARKS.iter().any(|m| mark_draws_in_space(m, space));
        assert_eq!(
            out.is_empty(),
            drawn,
            "`{}` disagrees with the Mark × Space grid: {:?}",
            space_name(space),
            msgs(&out)
        );
    }
}

/// **No space is left undrawn** — `globe` was the last, refused here until
/// 2026-08-17, and this is the second of the two tests written to flip the
/// day a space gained its first mark (`map` flipped the first). A `point` on
/// the globe now passes the whole checker in silence, which is exactly what
/// the space-level gate stepping aside means; `check_coord` stays in the
/// file as the gate for whatever space comes next.
#[test]
fn every_space_now_draws_and_the_gate_is_silent() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let out = check(&spec, &data());
    assert!(
        out.is_empty(),
        "a `point` on the globe should draw without a word: {:?}",
        msgs(&out)
    );
}

/// The refusal a user meets in this space now comes from `check_globe`, and
/// it splits two ways the rule table decides: a mark `map` draws is **not
/// built** here (valid grammar the engine does not draw, Unsupported), and a
/// mark that measures along an axis is **ruled out** for `map`'s one reason
/// (Illegal since 2026-09-29). Both say what to write instead.
#[test]
fn a_globe_blank_says_whether_it_is_not_built_or_ruled_out() {
    // `zone` takes its sides from a boundary or from the cells a cut makes
    // (ruled 2026-12-05), as on a map; with neither, it is asked for the
    // `group` that names its regions, in the map's words.
    let owed = base()
        .layer(Layer::new(Mark::Zone))
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let out = check(&owed, &data());
    assert!(
        out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("a `zone` on the globe is a region bounded by a coastline")
            && d.message.contains("group(<column>)")),
        "`zone` without a boundary or a cut should ask for its regions: {:?}",
        msgs(&out)
    );

    let ruled = base()
        .layer(Layer::new(Mark::Line))
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let out = check(&ruled, &data());
    assert!(
        out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("measures along an axis")
            && d.message.contains("size(<column>)")),
        "`line` on the globe should be ruled out with direction: {:?}",
        msgs(&out)
    );

    // `bar` is neither: it stands here, and what it needs is its measure.
    // Without `z` the spike has nothing to stand up; with it, the whole
    // checker passes in silence.
    let bare = base()
        .layer(Layer::new(Mark::Bar))
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let out = check(&bare, &data());
    assert!(
        out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("measures along the radius")
            && d.message.contains("z(<column>)")),
        "`bar` without `z` should ask for its measure: {:?}",
        msgs(&out)
    );
    let spike = base()
        .layer(Layer::new(Mark::Bar))
        .z("value")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let out = check(&spike, &data());
    assert!(
        out.is_empty(),
        "a spike — `bar` with `z` on the globe — should draw without a word: {:?}",
        msgs(&out)
    );
}

fn map_base() -> PlotSpec {
    PlotSpec::new()
        .data("t")
        .x("gdp")
        .y("life")
        .coord(CoordSpace::Map(crate::ir::MapView::default()))
}

/// **Every one of these was a silent drop the day `map` started drawing.** A
/// space owes its refusals on the day it draws, not afterwards: while nothing
/// stood in `map`, the space-level gate answered everything, and giving it four
/// marks turned one question into five that the engine answered by drawing
/// something wrong and saying nothing.
#[test]
fn a_map_refuses_what_it_cannot_place_and_says_what_to_write_instead() {
    // A mark that measures along an axis, when both are spent on the place.
    let bars = map_base().layer(Layer::new(Mark::Bar));
    let out = check(&bars, &data());
    assert!(
        out.iter().any(|d| d.message.contains("`bar` measures along an axis")
            && d.message.contains("size(<column>)")),
        "a bar was placed on a map: {:?}", msgs(&out)
    );

    // A map and a cube are two spaces, and a plot is drawn in one.
    let cube = map_base().z("value").layer(Layer::new(Mark::Point));
    let out = check(&cube, &data());
    assert!(
        out.iter().any(|d| d.message.contains("asks for two — a map and a cube")),
        "a bound z was ignored on a map: {:?}", msgs(&out)
    );

    // A category has no longitude.
    let cats = PlotSpec::new()
        .data("t")
        .x("continent")
        .y("life")
        .coord(CoordSpace::Map(crate::ir::MapView::default()))
        .layer(Layer::new(Mark::Point));
    let out = check(&cats, &data());
    assert!(
        out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("is a category, and a `map()` position is a place")),
        "a category was accepted as a place: {:?}", msgs(&out)
    );

    // The projection owns the panel's shape, so the setting is refused rather
    // than accepted and then overridden.
    let mut squashed = map_base().layer(Layer::new(Mark::Point));
    squashed.theme.ratio = Some(1.0.into());
    let out = check(&squashed, &data());
    assert!(
        out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("`theme(ratio = )` shapes a panel")),
        "a ratio silently lost a fight with the projection: {:?}", msgs(&out)
    );
}

/// **A map's positions are degrees, so a scale on them is refused** (ruled
/// 2026-12-04). `x(a, scale = "log") + map()` drew 10° at 1° under an axis
/// still reading degrees, with no message. `limits` choose which degrees the
/// panel shows and stay legal.
#[test]
fn a_scale_on_a_map_axis_is_refused_and_limits_are_not() {
    for (spec, axis) in [
        (PlotSpec::new().data("t").x_scaled("gdp", ScaleType::Log).y("life")
            .coord(CoordSpace::Map(crate::ir::MapView::default()))
            .layer(Layer::new(Mark::Point)), "x"),
        (PlotSpec::new().data("t").x("gdp").y_scaled("life", ScaleType::Log)
            .coord(CoordSpace::Map(crate::ir::MapView::default()))
            .layer(Layer::new(Mark::Point)), "y"),
    ] {
        let out = check(&spec, &data());
        assert!(
            out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains(&format!("`{axis}(<column>, scale = )` warps an axis"))
                && d.message.contains("map(preserve = \"area\")")),
            "a scale on a map's {axis} was accepted: {:?}", msgs(&out)
        );
    }
    let limited = PlotSpec::new().data("t").x_limited("gdp", Some(0.0), Some(10.0)).y("life")
        .coord(CoordSpace::Map(crate::ir::MapView::default()))
        .layer(Layer::new(Mark::Point));
    let out = check(&limited, &data());
    assert!(
        !out.iter().any(|d| d.message.contains("warps an axis")),
        "limits on a map were taken for a scale: {:?}", msgs(&out)
    );
}

/// **`free` on a map is refused, with the way to what it is asked for** (ruled
/// 2026-12-23). Each panel stretched one projection by itself, so none was true to
/// area, and its numbers were the projection's own in place of degrees.
#[test]
fn a_freed_axis_on_a_map_is_refused() {
    let mut spec = PlotSpec::new().data("t").x("gdp").y("life").facet_col("continent")
        .coord(CoordSpace::Map(crate::ir::MapView::default())).layer(Layer::new(Mark::Point));
    assert!(!check(&spec, &data()).iter().any(|d| d.message.contains("`free`")));
    spec.x = Some(crate::ir::ChannelDef { free: true, ..crate::ir::ChannelDef::field("gdp") });
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Unsupported && d.message.contains("`free` on `x(gdp)`")
        && d.message.contains("one map for each part, side by side")), "{:?}", msgs(&out));
}

/// **A ring through its own first point is closed** (ruled 2026-12-23): two parts of a
/// county that meet at a corner are one ring, and 11 counties were reported as open.
#[test]
fn a_ring_that_touches_its_first_point_is_not_reported_open() {
    let of = |lon: Vec<f64>, lat: Vec<f64>| {
        let g = vec!["a".to_string(); lon.len()];
        let df = DataFrame::new().with_float("lon", lon).with_float("lat", lat).with_str("g", g);
        let spec = PlotSpec::new().data("t").x("lon").y("lat")
            .coord(CoordSpace::Map(crate::ir::MapView::default()))
            .layer(Layer::new(Mark::Zone).encode(Channel::Group, "g"));
        check(&spec, &HashMap::from([("t".to_string(), df)])).iter().any(|d| d.message.contains("never returns"))
    };
    assert!(!of(vec![0.0, 1.0, 1.0, 0.0, -1.0, -1.0, 0.0], vec![0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0]));
    assert!(of(vec![0.0, 1.0, 1.0, 0.0, -1.0, -1.0], vec![0.0, 0.0, 1.0, 0.0, 0.0, -1.0]));
}

/// **A latitude beyond ±90 is refused on a map and on a globe, in the same
/// words** (ruled 2026-12-05). `map()` drew such a row with no message, and
/// `globe()` said it was left undrawn while it drew it. A table in meters is
/// refused with its first value named, which is what says "meters"; ±90 itself
/// is a pole and draws; a table two layers share is counted once; and the
/// Mercator note counts only the rows a pole can hold, so no row is reported twice.
#[test]
fn a_latitude_beyond_the_poles_is_refused_on_a_map_and_a_globe() {
    let table = |lat: Vec<f64>| {
        let lon = (0..lat.len()).map(|i| i as f64 * 10.0).collect();
        let mut m = HashMap::new();
        m.insert("t".to_string(), DataFrame::new().with_float("lon", lon).with_float("lat", lat));
        m
    };
    let on = |coord: CoordSpace| {
        PlotSpec::new().data("t").x("lon").y("lat").coord(coord).layer(Layer::new(Mark::Point))
    };
    let spaces = || {
        [
            (CoordSpace::Map(crate::ir::MapView::default()), "map"),
            (CoordSpace::Globe(crate::ir::GlobeView::default()), "globe"),
        ]
    };
    let refusals = |out: &[Diagnostic]| {
        out.iter().filter(|d| d.message.contains("`y` is latitude")).cloned().collect::<Vec<_>>()
    };

    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![40.0, 95.0, -30.0]));
        assert!(
            refusals(&out).iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains(&format!("on a `{space}()` plot `y` is latitude"))
                && d.message.contains("`lat` is beyond that in 1 row(s) of `t` (the first is 95)")
                && d.message.contains(&format!("If `lat` is not a place, drop `{space}()`."))),
            "a latitude of 95 was accepted on `{space}()`: {:?}", msgs(&out)
        );
        assert!(
            !out.iter().any(|d| d.message.contains("left undrawn")),
            "`{space}()` still says the rows are left undrawn: {:?}", msgs(&out)
        );
    }
    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![3_900_000.0, 4_000_000.0, 4_100_000.0]));
        assert!(
            refusals(&out).iter().any(|d| d.message.contains("in 3 row(s) of `t`")
                && d.message.contains("(the first is 3900000)")
                && d.message.contains("holds meters from a projected map")),
            "a table in meters was not refused by name on `{space}()`: {:?}", msgs(&out)
        );
    }
    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![90.0, -90.0, 0.0]));
        assert!(
            refusals(&out).is_empty(),
            "the poles themselves were refused on `{space}()`: {:?}", msgs(&out)
        );
    }

    let two_layers = on(CoordSpace::Map(crate::ir::MapView::default()))
        .layer(Layer::new(Mark::Path));
    let out = check(&two_layers, &table(vec![95.0, 96.0]));
    assert_eq!(
        refusals(&out).len(), 1,
        "a table two layers share was reported twice: {:?}", msgs(&out)
    );

    let mercator = on(CoordSpace::Map(crate::ir::MapView {
        preserve: crate::ir::Preserve::Angle,
    }));
    let out = check(&mercator, &table(vec![95.0, 88.0, 10.0]));
    assert!(
        out.iter().any(|d| d.message.contains("stops at 85.05° — 1 row(s) beyond that")),
        "the Mercator note counted a refused row too: {:?}", msgs(&out)
    );
}

/// **A longitude beyond a whole turn is refused on a map and on a globe**
/// (ruled 2026-12-16). `x(gdp)` on a map was refused for the panel's height and
/// drew on a globe as a longitude wound round the sphere. 0 to 360 is a way to
/// write longitude and a track may run past the date line, so 359 and -200
/// still draw; 49357 and a table in meters are refused by name, with the way out
/// for a column that is no place at all.
#[test]
fn a_longitude_beyond_a_whole_turn_is_refused_on_a_map_and_a_globe() {
    let table = |lon: Vec<f64>| {
        let lat = (0..lon.len()).map(|i| i as f64 * 10.0).collect();
        let mut m = HashMap::new();
        m.insert("t".to_string(), DataFrame::new().with_float("lon", lon).with_float("lat", lat));
        m
    };
    let on = |coord: CoordSpace| {
        PlotSpec::new().data("t").x("lon").y("lat").coord(coord).layer(Layer::new(Mark::Point))
    };
    let spaces = || {
        [
            (CoordSpace::Map(crate::ir::MapView::default()), "map"),
            (CoordSpace::Globe(crate::ir::GlobeView::default()), "globe"),
        ]
    };
    let refusals = |out: &[Diagnostic]| {
        out.iter().filter(|d| d.message.contains("`x` is longitude")).cloned().collect::<Vec<_>>()
    };
    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![277.6, 49357.0, 1200.0]));
        assert!(
            refusals(&out).iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains(&format!("on a `{space}()` plot `x` is longitude"))
                && d.message.contains("`lon` is beyond a whole turn in 2 row(s) of `t` (the first is 49357)")
                && d.message.contains(&format!("If `lon` is not a place, drop `{space}()`."))),
            "a longitude of 49357 was accepted on `{space}()`: {:?}", msgs(&out)
        );
    }
    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![500_000.0, 510_000.0]));
        assert!(
            refusals(&out).iter().any(|d| d.message.contains("holds meters from a projected map")),
            "a table in meters was not refused by name on `{space}()`: {:?}", msgs(&out)
        );
    }
    for (coord, space) in spaces() {
        let out = check(&on(coord), &table(vec![359.0, -200.0, 180.0, -180.0, 0.0]));
        assert!(
            refusals(&out).is_empty(),
            "a longitude within a whole turn was refused on `{space}()`: {:?}", msgs(&out)
        );
    }
    let two_layers = on(CoordSpace::Map(crate::ir::MapView::default()))
        .layer(Layer::new(Mark::Path));
    let out = check(&two_layers, &table(vec![400.0, 401.0]));
    assert_eq!(refusals(&out).len(), 1,
        "a table two layers share was reported twice: {:?}", msgs(&out));
}

/// **A zone takes its sides from cells or from a boundary, not both** (ruled
/// 2026-12-04). `zone * bin + group(g) + map()` drew a few shapes from the rows
/// read as corners, under a note about unclosed rings, and exited 0. The
/// per-region summary `zone * mean + group(region)` is not a cut and still draws.
#[test]
fn a_cut_zone_with_a_group_on_a_map_is_refused() {
    let on_map = |layer: Layer| map_base().layer(layer);
    for (t, name) in [(vec![Transform::Bin], "zone * bin"),
                      (vec![Transform::Density], "zone * density"),
                      (vec![Transform::Bin, Transform::Mean], "zone * bin * mean")] {
        let mut layer = Layer::new(Mark::Zone).encode(Channel::Group, "region");
        for tr in t { layer = layer.transform(tr); }
        let out = check(&on_map(layer), &data());
        assert!(
            out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains(&format!("`{name}` cuts the rows into cells"))
                && d.message.contains("write `| facet(region)`")),
            "`{name} + group(region) + map()` was not refused: {:?}", msgs(&out)
        );
    }
    let summary = on_map(Layer::new(Mark::Zone).transform(Transform::Mean)
        .encode(Channel::Group, "region").encode(Channel::Color, "value"));
    let out = check(&summary, &data());
    assert!(
        !out.iter().any(|d| d.message.contains("cuts the rows into cells")),
        "a per-region summary was taken for a cut: {:?}", msgs(&out)
    );
}

/// **A map draws the cells `bin` and `density` cut** (ruled 2026-12-04), bent by
/// the projection. A zone transform that cuts nothing is still refused, in words
/// that say which ones cut, and hexagons are refused with the earth named: a
/// hexagon of degrees follows no line of it, and its own grid is not built.
#[test]
fn a_map_draws_cut_cells_and_refuses_what_cuts_none() {
    let fatal = |l: Layer| check(&map_base().layer(l), &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    let banded = {
        let mut l = Layer::new(Mark::Zone).transform(Transform::Density);
        l.density = Some(crate::ir::DensitySpec { adjust: None, bandwidth: None, levels: Some(6),
            compare: None, reach: None, places: None, support: (None, None) });
        l
    };
    for (layer, said) in [
        (Layer::new(Mark::Zone).transform(Transform::Bin), "zone * bin"),
        (Layer::new(Mark::Zone).transform(Transform::Bin).transform(Transform::Density), "zone * bin * density"),
        (Layer::new(Mark::Zone).transform(Transform::Density), "zone * density"),
        (banded, "zone * density(levels = 6)"),
        (Layer::new(Mark::Zone).transform(Transform::Bin).transform(Transform::Mean)
            .encode(Channel::Color, "value"), "zone * bin * mean"),
    ] {
        assert!(fatal(layer).is_empty(), "`{said} + map()` draws");
    }

    let counted = fatal(Layer::new(Mark::Zone).transform(Transform::Count));
    assert!(counted.iter().any(|m| m.contains("`zone * count` on a `map()` is valid grammar")
        && m.contains("`count` cuts none") && m.contains("`zone * bin + x(<lon>) + y(<lat>) + map()`")),
        "a zone transform that cuts nothing: {counted:?}");

    let mut hex = Layer::new(Mark::Zone).transform(Transform::Bin);
    hex.bin = Some(crate::ir::BinSpec { tiling: Some("hex".into()), ..Default::default() });
    let out = check(&map_base().layer(hex), &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Unsupported
        && d.message.contains("bin(tiling = \"hex\")` on a `map()`")
        && d.message.contains("geodesic grid")), "hexagons on a map: {:?}", msgs(&out));

    // A count is not a latitude, and the direction now offers the map's cells.
    let out = check(&map_base().layer(Layer::new(Mark::Point).transform(Transform::Count)), &data());
    assert!(out.iter().any(|d| d.message.contains("would be drawn as degrees")
        && d.message.contains("`zone * bin + x(<lon>) + y(<lat>) + map()` counts the rows")),
        "{:?}", msgs(&out));
}

/// **A chain the earth cannot draw is refused once** (ruled 2026-12-22). The checks
/// of the plane spoke first, about columns no fix to which would help: `zone *
/// count` on a map was told that a number owns no cell, then that a map draws no
/// `count`, and `zone * mean` was sent to put a category on a map's longitude. A
/// transform the mark takes nowhere is the mark's to refuse, and was called valid
/// grammar on a map as well.
#[test]
fn a_chain_the_earth_refuses_is_refused_once() {
    let earth = [("map", CoordSpace::Map(Default::default())), ("globe", CoordSpace::Globe(Default::default()))];
    // Rows enough for every fit, so nothing is refused for having too few.
    let rows: HashMap<String, DataFrame> = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("gdp", (0..9).map(|i| f64::from(i * i)).collect())
        .with_float("life", (0..9).map(|i| f64::from(i * 7 % 9)).collect())
        .with_float("value", (0..9).map(f64::from).collect()))]);
    let mut wrong = Vec::new();
    for (word, space) in earth {
        for mark in [Mark::Zone, Mark::Bar] {
            if word == "map" && mark == Mark::Bar {
                continue; // refused as a mark, whatever its chain
            }
            for t in USER_TRANSFORMS.iter().filter(|t| !matches!(t,
                Transform::Bin | Transform::Density | Transform::Flow | Transform::Layout | Transform::Floor
                    | Transform::Stack | Transform::Dodge | Transform::Quantile))
            {
                let layer = match t {
                    Transform::Bounds => Layer::new(mark.clone()).bounds("gdp", "life"),
                    _ => Layer::new(mark.clone()).transform(t.clone()),
                };
                let spec = PlotSpec::new().data("t").x("gdp").y("life").coord(space.clone()).layer(layer);
                let out: Vec<String> = check(&spec, &rows).into_iter()
                    .filter(|d| d.is_fatal()).map(|d| d.message).collect();
                let chain = format!("{} * {}", mark_name(&mark), transform_name(t));
                let taken = mark_takes_transform(&mark, t) != TransformLegality::None;
                if out.len() != 1 || out[0].contains("is valid grammar") != taken {
                    wrong.push(format!("`{chain} + {word}()`: {out:#?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // The way to the summary asked for, and the flat plot only where it draws.
    let on_map = |l: Layer| check(&map_base().layer(l), &rows).remove(0).message;
    let mean = on_map(Layer::new(Mark::Zone).transform(Transform::Mean).encode(Channel::Color, "value"));
    assert!(mean.contains("`zone * bin * mean + color(<column>)` measures the column there")
        && !mean.contains("flat"), "{mean}");
    let count = on_map(Layer::new(Mark::Zone).transform(Transform::Count));
    assert!(!count.contains("flat"), "two numbers own no cell in the plane either: {count}");
    let banded = PlotSpec::new().data("t").x("x").y("y").coord(CoordSpace::Map(Default::default()))
        .layer(Layer::new(Mark::Zone).transform(Transform::Contour).encode(Channel::Color, "h"));
    let banded = check(&banded, &grid_data(4, 3)).remove(0).message;
    assert!(banded.contains("To draw `zone * contour` flat, drop `map()`."), "{banded}");
    // With no transform the one source of sides left is a boundary.
    let bare = check(&map_base().layer(Layer::new(Mark::Zone)), &data());
    assert_eq!(bare.iter().filter(|d| d.is_fatal()).count(), 1, "{:?}", msgs(&bare));
}

/// **The globe draws the cells `bin` and `density` cut, and stands a spike in
/// each** (ruled 2026-12-05): the map's cut, bent onto the sphere, and the cube's
/// 3-D histogram on the radius. What cuts nothing is refused in the map's words
/// for a zone, a hexagon for the earth's reason, and each once.
#[test]
fn a_globe_draws_cut_cells_and_spikes() {
    let globe = || base().coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let fatal = |s: PlotSpec| check(&s, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    for (spec, said) in [
        (globe().layer(Layer::new(Mark::Zone).transform(Transform::Bin)), "zone * bin"),
        (globe().layer(Layer::new(Mark::Zone).transform(Transform::Density)), "zone * density"),
        (globe().layer(Layer::new(Mark::Zone).transform(Transform::Bin).transform(Transform::Mean)
            .encode(Channel::Color, "value")), "zone * bin * mean"),
        (globe().layer(Layer::new(Mark::Bar).transform(Transform::Bin)), "bar * bin"),
        (globe().layer(Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Density)),
            "bar * bin * density"),
        (globe().z("value").layer(Layer::new(Mark::Bar).transform(Transform::Bin)
            .transform(Transform::Mean)), "bar * bin * mean + z(value)"),
    ] {
        let out = fatal(spec);
        assert!(out.is_empty(), "`{said} + globe()` draws: {out:?}");
    }

    let counted = fatal(globe().layer(Layer::new(Mark::Zone).transform(Transform::Count)));
    assert!(counted.iter().any(|m| m.contains("`zone * count` on a `globe()` is valid grammar")
        && m.contains("`count` cuts none") && m.contains("`zone * bin + x(<lon>) + y(<lat>) + globe()`")),
        "a zone transform that cuts nothing: {counted:?}");

    // A fit cuts nothing, and the direction offers no `bar * bin * smooth`, which
    // is refused too; a summary is offered its own cut.
    let fitted = fatal(globe().layer(Layer::new(Mark::Bar).transform(Transform::Smooth)));
    assert!(fitted.iter().any(|m| m.contains("`bar * smooth` on a `globe()` is valid grammar")
        && m.contains("`bar * bin + x(<lon>) + y(<lat>)`") && !m.contains("bin * smooth")),
        "a spike transform that cuts nothing: {fitted:?}");
    let summed = fatal(globe().z("value").layer(Layer::new(Mark::Bar).transform(Transform::Mean)));
    assert!(summed.iter().any(|m| m.contains("`bar * bin * mean + z(<column>)`")),
        "a summary is offered its cut: {summed:?}");

    for mark in [Mark::Zone, Mark::Bar] {
        let mut hex = Layer::new(mark.clone()).transform(Transform::Bin);
        hex.bin = Some(crate::ir::BinSpec { tiling: Some("hex".into()), ..Default::default() });
        let out = fatal(globe().layer(hex));
        assert_eq!(out.len(), 1, "one refusal for a hexagon on the globe: {out:?}");
        assert!(out[0].contains("bin(tiling = \"hex\")` on a `globe()`")
            && out[0].contains("geodesic grid"), "hexagons on the globe: {out:?}");
    }

    let grouped = fatal(globe().layer(Layer::new(Mark::Zone).transform(Transform::Bin)
        .encode(Channel::Group, "region")));
    assert!(grouped.iter().any(|m| m.contains("`zone * bin` cuts the rows into cells")
        && m.contains("write `| facet(region)`")), "cells and a boundary at once: {grouped:?}");
}

/// **A message in the cube offers only what the cube draws** (ruled 2026-12-06).
/// The cube's `dodge` names a direction (ruled 2026-12-12), so `bar * jitter` there
/// is sent to `dodge(along = "x")` and to `* stack`, never to a bare `dodge`; and a
/// `text` that summarizes is not drawn there, so its label is not
/// judged by the plane's reading, which offered `label(region)` for a mean of `z`.
#[test]
fn a_message_in_the_cube_offers_only_what_the_cube_draws() {
    let fatal = |s: PlotSpec| check(&s, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    let jittered = |cube: bool| {
        let mut s = PlotSpec::new().data("t").x("continent").y("region")
            .layer(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Jitter)
                .encode(Channel::Color, "continent"));
        if cube { s.z = Some(ChannelDef::field("value")); } else { s.y = Some(ChannelDef::field("value")); }
        s
    };
    let cube = fatal(jittered(true)).join("\n");
    assert!(cube.contains("`* dodge(along = \"x\")` in place of `* jitter`")
        && cube.contains("`* stack` piles them") && !cube.contains("`dodge` sets"), "{cube}");
    let flat = fatal(jittered(false)).join("\n");
    assert!(flat.contains("`dodge` sets them side by side"), "{flat}");

    let mut text = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Text).transform(Transform::Mean).encode(Channel::Label, "value"));
    text.z = Some(ChannelDef::field("value"));
    let out = fatal(text);
    assert!(!out.is_empty() && !out.iter().any(|m| m.contains("prints each mean")), "{out:?}");
}

/// **A suggestion draws in the space it was offered in** (ruled 2026-12-07). Five
/// refusals on a map, on a globe and in the cube offered a sentence that was
/// refused in turn, and the surface's offered columns no table has. Each offer is
/// taken here and checked.
#[test]
fn a_suggestion_on_a_map_a_globe_or_in_the_cube_draws() {
    let fatal = |s: &PlotSpec, d: &HashMap<String, DataFrame>| check(s, d).into_iter()
        .filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>();
    let globe = || CoordSpace::Globe(crate::ir::GlobeView::default());
    let map = || CoordSpace::Map(crate::ir::MapView::default());

    // A pile of spikes: the split goes with the pile, and the facet it offers draws.
    let piled = base().coord(globe()).layer(Layer::new(Mark::Bar).transform(Transform::Bin)
        .transform(Transform::Stack).encode(Channel::Color, "continent"));
    let out = fatal(&piled, &data()).join("\n");
    assert!(out.contains("Drop `* stack` and `color(continent)`"), "{out}");
    let each = base().coord(globe()).layer(Layer::new(Mark::Bar).transform(Transform::Bin))
        .facet_col("continent");
    assert!(fatal(&each, &data()).is_empty(), "{:?}", fatal(&each, &data()));

    // A measurement on a place: flat, the `y` goes too, and what is left draws.
    for coord in [map(), globe()] {
        let binned = base().coord(coord).layer(Layer::new(Mark::Point).transform(Transform::Bin));
        let out = fatal(&binned, &data()).join("\n");
        assert!(out.contains("and `y(life)` to draw `point * bin` flat"), "{out}");
    }
    let flat = PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Point).transform(Transform::Bin));
    assert!(fatal(&flat, &data()).is_empty(), "{:?}", fatal(&flat, &data()));

    // A crowded cell that the offered split does not clear: the offer summarizes.
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let people = HashMap::from([("p".to_string(), DataFrame::new()
        .with_str("class", s(&["1st", "1st", "1st", "1st", "2nd", "2nd", "2nd", "2nd"]))
        .with_str("fate", s(&["Yes", "Yes", "Yes", "Yes", "No", "No", "No", "No"]))
        .with_str("sex", s(&["M", "M", "F", "F", "M", "M", "F", "F"]))
        .with_str("age", s(&["A", "C", "A", "C", "A", "C", "A", "C"]))
        .with_float("n", vec![5.0, 1.0, 4.0, 2.0, 6.0, 3.0, 7.0, 1.0]))]);
    let cube = |l: Layer| {
        let mut sp = PlotSpec::new().data("p").x("class").y("fate").layer(l);
        sp.z = Some(ChannelDef::field("n"));
        sp
    };
    let crowded = fatal(&cube(Layer::new(Mark::Bar).encode(Channel::Color, "sex")), &people).join("\n");
    assert!(crowded.contains("`| facet(sex)`")
        && crowded.contains("summarize the rows left in each cell with `bar * sum`"), "{crowded}");
    let taken = cube(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "sex"))
        .facet_col("sex");
    assert!(fatal(&taken, &people).is_empty(), "{:?}", fatal(&taken, &people));
    // Where the split does clear every cell, the offer is the split alone.
    let one_age = HashMap::from([("p".to_string(), people["p"].take_rows(&[0, 2, 4, 6]))]);
    let cleared = fatal(&cube(Layer::new(Mark::Bar).encode(Channel::Color, "sex")), &one_age).join("\n");
    assert!(cleared.contains("`| facet(sex)`") && !cleared.contains("rows left in each cell"),
        "{cleared}");

    // In the cube, `text * mean` is offered no flat form, and a point's pile only
    // the cube's own refusal.
    let mut text = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Text).transform(Transform::Mean).encode(Channel::Label, "value"));
    text.z = Some(ChannelDef::field("value"));
    let out = fatal(&text, &data()).join("\n");
    assert!(!out.is_empty() && !out.contains("flat"), "{out}");
    let mut dots = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Point).transform(Transform::Stack));
    dots.z = Some(ChannelDef::field("value"));
    let out = fatal(&dots, &data()).join("\n");
    assert!(out.contains("in `space()` is valid grammar") && !out.contains("point * count * stack")
        && !out.contains("point * bin * stack") && out.contains("Drop `* stack`."), "{out}");
    // A bare `dodge` in the cube asks which way (ruled 2026-12-12), and both
    // sentences it offers draw.
    let dodged = |along: Option<&str>| {
        let mut l = Layer::new(Mark::Box).transform(Transform::Dodge).encode(Channel::Color, "sex");
        if let Some(a) = along { l = l.dodge_along(a); }
        let mut s = PlotSpec::new().data("p").x("class").y("fate").layer(l);
        s.z = Some(ChannelDef::field("n"));
        s
    };
    let out = fatal(&dodged(None), &people).join("\n");
    assert!(out.contains("`box * dodge(along = \"x\")`") && out.contains("`box * dodge(along = \"y\")`"), "{out}");
    for a in ["x", "y"] {
        assert!(fatal(&dodged(Some(a)), &people).is_empty(), "{a}: {:?}", fatal(&dodged(Some(a)), &people));
    }
    let mut boxes = PlotSpec::new().data("p").x("class").y("fate").layer(Layer::new(Mark::Box))
        .facet_col("sex");
    boxes.z = Some(ChannelDef::field("n"));
    assert!(fatal(&boxes, &people).is_empty(), "{:?}", fatal(&boxes, &people));

    // A surface without the cube is offered the reader's own sentence.
    let mut sheet = Layer::new(Mark::Surface).transform(Transform::Density);
    sheet.density = Some(crate::ir::DensitySpec { adjust: None, bandwidth: None, levels: Some(5),
        compare: None, reach: None, places: None, support: (None, None) });
    let out = fatal(&base().layer(sheet), &data()).join("\n");
    assert!(out.contains("`surface * density(levels = 5) + x(gdp) + y(life) + space()`")
        && !out.contains("x(a)"), "{out}");
}

/// **A spike takes a power scale** (ruled 2026-12-06, reversing 2026-08-17's
/// "`z` takes no `scale`"). A power scale says how a value becomes a length and
/// needs no drawn axis; a log has no zero for the surface to stand for, and a
/// date or a category is not a length, so each of those is refused with the power
/// scale named. The parts of a drawn axis stay refused, and their message names
/// the power scale too.
#[test]
fn a_spike_on_the_globe_takes_a_power_scale_and_refuses_a_log() {
    let spiked = |z: ChannelDef| {
        let mut spec = base().coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
            .layer(Layer::new(Mark::Bar));
        spec.z = Some(z);
        spec
    };
    let fatal = |s: PlotSpec| check(&s, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    for z in [
        ChannelDef::field("value").with_scale(ScaleType::Power).with_exponent(0.5),
        ChannelDef::field("value").with_scale(ScaleType::Power).with_exponent(2.0),
        ChannelDef::field("value").with_scale(ScaleType::Linear),
    ] {
        let out = fatal(spiked(z.clone()));
        assert!(out.is_empty(), "{:?} draws on the globe: {out:?}", z.scale);
    }
    let logged = fatal(spiked(ChannelDef::field("value").with_scale(ScaleType::Log)));
    assert!(logged.len() == 1 && logged[0].contains("a log scale has no zero")
        && logged[0].contains("`scale = \"power\"`"), "a log spike: {logged:?}");
    // One direction, not two: the general check would tell a number under
    // `scale = "category"` to become a category, which the spike refuses.
    for scale in [ScaleType::Category, ScaleType::Time] {
        let out = fatal(spiked(ChannelDef::field("value").with_scale(scale.clone())));
        assert!(out.len() == 1 && out[0].contains("Bind a number to `z`"),
            "{scale:?} on a spike: {out:?}");
    }
    let mut bounded = ChannelDef::field("value");
    bounded.limits = Some([Some(0.0), None]);
    let out = fatal(spiked(bounded));
    assert!(out.len() == 1 && out[0].contains("`z(<column>, limits = )` shapes an axis")
        && out[0].contains("`scale = \"power\"`"), "limits on a spike: {out:?}");
    // A date column is read as time with no `scale` written, so it is refused as
    // `scale = "time"` is: unasked, it drew a spike as long as its days since 1970.
    let mut dated = data();
    let df = dated.get_mut("t").unwrap();
    *df = df.clone().with_time("when", vec![0.0, 86_400.0, 172_800.0], crate::time::TimeUnit::Day);
    let out = check(&spiked(ChannelDef::field("when")), &dated).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    assert!(out.len() == 1 && out[0].contains("`z(when)` holds dates")
        && out[0].contains("Bind a number to `z`"), "a date on a spike: {out:?}");
}

/// **A spike holds one measure** (ruled 2026-12-05). Pieces of a 2.5-pixel line
/// cannot be told apart from any view, so a split of a cut spike and a pile are
/// refused toward a globe or a frame for each group, and both directions draw.
/// A pile is refused once, groups or none: "add a `color()` to stack" would send
/// the reader into the refusal.
#[test]
fn a_spike_on_the_globe_is_not_split_or_piled() {
    let globe = || base().coord(CoordSpace::Globe(crate::ir::GlobeView::default()));
    let fatal = |s: PlotSpec| check(&s, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    let split = fatal(globe().layer(Layer::new(Mark::Bar).transform(Transform::Bin)
        .encode(Channel::Color, "region")));
    assert!(split.len() == 1 && split[0].contains("`bar * bin` on a `globe()` raises one spike")
        && split[0].contains("`| facet(region)`") && split[0].contains("`play(region)`"),
        "a split of a cut spike: {split:?}");
    for piled in [Transform::Stack, Transform::Dodge] {
        let name = crate::legality::transform_name(&piled);
        for colored in [true, false] {
            let mut layer = Layer::new(Mark::Bar).transform(Transform::Bin).transform(piled.clone());
            if colored { layer = layer.encode(Channel::Color, "region"); }
            let out = fatal(globe().layer(layer));
            assert!(out.len() == 1 && out[0].contains(&format!("Drop `* {name}`")),
                "`bar * bin * {name}` (colored: {colored}) on the globe: {out:?}");
        }
    }
    // The directions draw.
    let mut faceted = globe().layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    faceted.facet = Some(crate::ir::FacetSpec { col: Some("region".into()), ..Default::default() });
    assert!(fatal(faceted).is_empty(), "a globe for each group draws");
    let played = globe().layer(Layer::new(Mark::Bar).transform(Transform::Bin)
        .encode(Channel::Play, "region"));
    assert!(fatal(played).is_empty(), "a frame for each group draws");
    // A plain spike per row keeps its color: a row is one place.
    let plain = globe().z("value").layer(Layer::new(Mark::Bar).encode(Channel::Color, "region"));
    assert!(fatal(plain).is_empty(), "a colored spike per row draws");
}

/// A clamped row is a **moved** row, so Mercator's cut is reported. Neither
/// dropping it (which would misreport how many places there are) nor moving it
/// in silence is allowed.
#[test]
fn mercator_says_which_rows_it_could_not_reach() {
    let df = DataFrame::new()
        .with_float("lon", vec![0.0, 10.0])
        .with_float("lat", vec![0.0, 89.0]);
    let mut d = HashMap::new();
    d.insert("t".to_string(), df);
    let spec = PlotSpec::new()
        .data("t")
        .x("lon")
        .y("lat")
        .coord(CoordSpace::Map(crate::ir::MapView {
            preserve: crate::ir::Preserve::Angle,
        }))
        .layer(Layer::new(Mark::Point));
    let out = check(&spec, &d);
    assert!(
        out.iter().any(|x| x.kind == DiagnosticKind::Assumption
            && x.message.contains("1 row(s) beyond that")),
        "Mercator moved a place and said nothing: {:?}", msgs(&out)
    );

    // Equal Earth reaches both poles, so the same data earns no such report.
    let ok = spec.clone().coord(CoordSpace::Map(crate::ir::MapView::default()));
    let out = check(&ok, &d);
    assert!(
        !out.iter().any(|x| x.message.contains("row(s) beyond that")),
        "equal earth reported a limit it does not have: {:?}", msgs(&out)
    );
}

/// The other half of the same statement: a space that *has* marks must not be
/// refused by the space-level gate, or the refusal would outlive what it was
/// protecting and no plot in it could ever be drawn.
#[test]
fn a_space_with_marks_in_it_is_not_refused_by_the_space_gate() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .coord(CoordSpace::Map(crate::ir::MapView::default()));
    let mut out = Vec::new();
    check_coord(&mut out, &spec);
    assert!(out.is_empty(), "`map()` is still refused wholesale: {:?}", msgs(&out));
}

// -----------------------------------------------------------------------
// Brush — the selection's refusals (spec §15)
// -----------------------------------------------------------------------

/// **Brushability derives; it is not a second table.** A mark can be brushed
/// when one row is one element rather than one vertex, which is the same
/// question a per-row predicate asks. Written as a correspondence over all
/// thirteen rather than a list, so a mark added later gets its verdict without
/// anyone remembering this file exists.
///
/// **`zone` is the first place the correspondence and the property came apart**,
/// on 2026-08-01, and the property is the one that survived (`bar` and `point`
/// followed on 2026-10-09, taking `group` to split a statistic). Refusing `group`
/// was a faithful proxy for *one row is one element* while every source of a
/// zone's sides described a single row's rectangle — a category's slot,
/// `bounds`, `bin`, `density`. A **boundary** is the fifth, it arrives as many
/// rows per shape, and it needs `group` to say which rows those are. So the
/// proxy broke and the mark stayed brushable: a heatmap cell, a tile and a
/// waterfall step are each still one row.
///
/// What that leaves open, and it belongs to the selection rather than to this
/// test: **brushing a choropleth** would select some of a region's vertices,
/// which is not a thing a reader can mean. It is not reachable by accident —
/// a boundary is only read in `map()` — but it is not refused either.
#[test]
fn a_mark_can_be_brushed_exactly_when_one_row_is_one_element() {
    let brushable: Vec<&str> = ALL_MARKS.iter().filter(|m| mark_takes_selection(m))
        .map(mark_name).collect();
    assert_eq!(brushable, vec!["point", "bar", "text", "rule", "zone"],
        "the brushable set is the marks whose rows are elements");
    for m in &ALL_MARKS {
        // `zone` is exempt for the reason above: it answers both questions, and
        // which one applies is decided by where its sides came from. `bar` and
        // `point` are exempt the same way: they take `group` to split what a
        // statistic gathers, and a bare one is refused, so their rows are
        // still elements; `text` too, whose `group` also splits a `dodge`.
        // `edge` is exempt from the other side: one row, one element, and
        // still no data range for a brush to name — its positions are the
        // layout's.
        if matches!(m, Mark::Zone | Mark::Bar | Mark::Point | Mark::Text | Mark::Edge) {
            continue;
        }
        assert_eq!(mark_takes_selection(m),
            rule_for(m, &Channel::Group).obligation == Obligation::Cannot,
            "`{}` disagrees with its own `group` rule", mark_name(m));
    }
}

/// The scrub bar, refused where it is written. It selects frames rather than
/// rows inside one, every frame is already drawn, and so it moves the clock —
/// which belongs to the viewer and not to the sentence.
#[test]
fn brushing_the_played_column_is_the_scrub_bar_and_is_refused() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent")
        .brush(crate::ir::BrushDef::new("continent").levels(vec!["Asia".into()]));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("scrub bar")
        && d.message.contains("Brush a column")), "{:?}", msgs(&out));
}

/// A map is not brushed: its degrees are projected before anything is drawn,
/// so a range in degrees is no rectangle on the page. Refused, written bound,
/// bare `brush` or traced outline alike, and pointed at a flat plot of the same
/// columns, which draws.
#[test]
fn a_map_is_not_brushed_and_the_direction_draws() {
    let map = || base().layer(Layer::new(Mark::Point))
        .coord(CoordSpace::Map(crate::ir::MapView::default()));
    for spec in [
        map().brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0)),
        map().brush(crate::ir::BrushDef::new("continent").levels(vec!["Asia".into()])),
    ] {
        let out = check(&spec, &data());
        let d = out.iter().find(|d| d.message.contains("cannot select on a `map()`"))
            .unwrap_or_else(|| panic!("no refusal: {:?}", msgs(&out)));
        assert_eq!(d.kind, DiagnosticKind::Illegal);
        assert!(d.message.contains("`point + x(gdp) + y(life) + brush("), "{}", d.message);
        // One sentence: the brush's own questions are moot on a map.
        assert_eq!(out.iter().filter(|d| d.message.contains("brush")).count(), 1,
                   "{:?}", msgs(&out));
    }
    let flat = base().layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0));
    let out = check(&flat, &data());
    assert!(!out.iter().any(Diagnostic::is_fatal), "the direction is refused: {:?}", msgs(&out));
}

/// A brush with no bound selects only what a reader drags, and on a polar plot,
/// in the cube and on a globe a drag cannot select: refused there, bare or
/// named, toward a bound written in the sentence, which draws. A flat plot keeps
/// the bare brush, and a flow keeps it in polar, since a flow selects by a click.
#[test]
fn a_brush_with_no_bound_is_refused_where_a_drag_cannot_select() {
    let point = || base().layer(Layer::new(Mark::Point));
    let spaces = [
        ("On a polar plot a drag never selects",
         point().coord(CoordSpace::Polar(crate::ir::PolarView::default()))),
        ("In the cube a drag turns the plot", point().z("value")),
        ("In the cube a drag turns the plot",
         point().z("value").coord(CoordSpace::Space(crate::ir::SpaceView::default()))),
        ("On a globe a drag turns the globe",
         point().coord(CoordSpace::Globe(crate::ir::GlobeView::default()))),
    ];
    for (why, spec) in spaces {
        for (brush, direction) in [
            (crate::ir::BrushDef::positions(), "`brush(gdp, at = ...)`"),
            (crate::ir::BrushDef::new("life"), "`brush(life, at = ...)`"),
        ] {
            let out = check(&spec.clone().brush(brush), &data());
            let d = out.iter().find(|d| d.message.contains("would never select a row"))
                .unwrap_or_else(|| panic!("{why}: no refusal: {:?}", msgs(&out)));
            assert_eq!(d.kind, DiagnosticKind::Illegal);
            assert!(d.message.contains(why) && d.message.contains(direction), "{}", d.message);
        }
        for brush in [
            crate::ir::BrushDef::new("gdp").at(1.0, 2.0),
            crate::ir::BrushDef::new("continent").levels(vec!["Asia".into()]),
        ] {
            let out = check(&spec.clone().brush(brush), &data());
            assert!(!out.iter().any(|d| d.message.contains("would never select")),
                "{why}: a written bound draws: {:?}", msgs(&out));
        }
    }
    let flat = check(&point().brush(crate::ir::BrushDef::positions()), &data());
    assert!(!flat.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&flat));
    let chord = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"]))
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .brush(crate::ir::BrushDef::new("continent"));
    let out = check(&chord, &data());
    assert!(!out.iter().any(|d| d.message.contains("would never select")), "{:?}", msgs(&out));
}

/// **A plot beside one that selects joins its selection** (ruled 2026-10-16). On a
/// page, a bound-less `brush` in the cube, on a globe or on a polar plot is
/// accepted when another plot of the same table names a brush that can select:
/// the page's one selection is then its too. The lone refusal names that way out.
/// Not beside a plot of another table, and not beside a cube whose brush has no
/// bound either, since neither can start a selection.
#[test]
fn a_brush_with_no_bound_joins_a_selection_beside_it() {
    let point = || base().layer(Layer::new(Mark::Point));
    let page = |cells: Vec<PlotSpec>| Figure::Page(crate::ir::PageSpec {
        arrange: crate::ir::Arrange::Beside,
        cells: cells.into_iter().map(Into::into).collect(),
        theme: crate::ir::ThemeSpec::default(),
    });
    let refused = |f: &Figure| check_figure(f, &data()).into_iter()
        .filter(|d| d.message.contains("would never select a row")).count();
    let joining = [
        point().z("value"),
        point().coord(CoordSpace::Globe(crate::ir::GlobeView::default())),
        point().coord(CoordSpace::Polar(crate::ir::PolarView::default())),
    ];
    let partners = [
        point().brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0)),
        point().brush(crate::ir::BrushDef::positions()),
        point().brush(crate::ir::BrushDef::new("gdp")),
    ];
    for joiner in &joining {
        for brush in [crate::ir::BrushDef::positions(), crate::ir::BrushDef::new("life")] {
            let joiner = joiner.clone().brush(brush);
            let alone = check(&joiner, &data());
            assert!(alone.iter().any(|d| d.message.contains("would never select a row")
                && d.message.contains("beside a plot of the same table")), "{:?}", msgs(&alone));
            for partner in &partners {
                let f = page(vec![partner.clone(), joiner.clone()]);
                assert_eq!(refused(&f), 0, "{:?}", msgs(&check_figure(&f, &data())));
            }
            // Another table is no partner. Its axes show neither `gdp` nor
            // `life`, so no drag on it sets the joiner's brush either.
            let elsewhere = PlotSpec::new().data("other").x("value").y("value")
                .layer(Layer::new(Mark::Point))
                .brush(crate::ir::BrushDef::new("value").at(1.0, 2.0));
            assert_eq!(refused(&page(vec![elsewhere, joiner.clone()])), 1);
            assert_eq!(refused(&page(vec![joiner.clone(), joiner.clone()])), 2);
        }
    }
}

/// **A flat plot is asked the same question** (ruled 2026-10-16, E2). A brush
/// with no bound on a column none of the plot's axes shows could never select a
/// row: refused alone, with the same two ways out. Accepted beside a plot of its
/// table that can select, and when a drag on another plot of the arrangement sets
/// it, because that plot's axis shows the column. Two plots that each brush a
/// column no axis shows are refused together: neither can start a selection.
#[test]
fn a_brush_no_drag_can_set_is_refused_on_a_flat_plot_too() {
    let point = || base().layer(Layer::new(Mark::Point));
    let page = |cells: Vec<PlotSpec>| Figure::Page(crate::ir::PageSpec {
        arrange: crate::ir::Arrange::Beside,
        cells: cells.into_iter().map(Into::into).collect(),
        theme: crate::ir::ThemeSpec::default(),
    });
    let refused = |f: &Figure| check_figure(f, &data()).into_iter()
        .filter(|d| d.message.contains("would never select a row")).count();

    let unshown = point().brush(crate::ir::BrushDef::new("continent"));
    let alone = check(&unshown, &data());
    let d = alone.iter().find(|d| d.message.contains("would never select a row"))
        .unwrap_or_else(|| panic!("no refusal: {:?}", msgs(&alone)));
    assert_eq!(d.kind, DiagnosticKind::Illegal);
    assert!(d.message.contains("No axis of this plot shows `continent`")
        && d.message.contains("`brush(continent, at = ...)`")
        && d.message.contains("beside a plot of the same table"), "{}", d.message);

    // A written bound, a bare brush, and a column the plot shows all draw.
    for ok in [
        point().brush(crate::ir::BrushDef::new("continent").levels(vec!["Asia".into()])),
        point().brush(crate::ir::BrushDef::positions()),
        point().brush(crate::ir::BrushDef::new("gdp")),
    ] {
        assert!(!check(&ok, &data()).iter().any(|d| d.message.contains("would never select")));
    }

    // Beside a plot of the table that can select: accepted.
    let selecting = point().brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0));
    assert_eq!(refused(&page(vec![selecting, unshown.clone()])), 0);
    // Each brushes the column the other shows: a drag on either sets the other.
    let a = base().x("gdp").y("life").layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("value"));
    let b = base().x("value").y("life").layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("gdp"));
    assert_eq!(refused(&page(vec![a, b])), 0);
    // Both brush a column no axis shows: neither can start a selection.
    assert_eq!(refused(&page(vec![unshown.clone(), unshown])), 2);
}

/// A mark whose rows are vertices has no single row to select, and the
/// refusal names every mark that takes a selection and draws it, and no other:
/// a plain `bar` is one since 2026-10-09, and a flow's `ribbon` answers under
/// `flow`, which the list left out while the book said so. It offered `group()` as well,
/// and a grouped line is refused the same way: a group splits a shape into
/// shapes, never into rows.
#[test]
fn a_mark_whose_rows_are_vertices_cannot_be_brushed() {
    let brushed = |layer: Layer| check(&base().layer(layer)
        .brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0)), &data());
    for layer in [Layer::new(Mark::Line), Layer::new(Mark::Line).encode(Channel::Group, "continent")] {
        let out = brushed(layer);
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("one shape through many rows")
            && !d.message.contains("group()")), "{:?}", msgs(&out));
        for m in ALL_MARKS.iter().filter(|m| is_drawable(m) && mark_takes_selection(m)) {
            let drawn = selection_draws(&Layer::new((*m).clone())).is_none();
            assert_eq!(out.iter().any(|d| d.message.contains(&format!("`{}`", mark_name(m)))),
                drawn, "{} offered wrongly: {:?}", mark_name(m), msgs(&out));
        }
        // An `interval` answers only under `bounds` and a `ribbon` only under
        // `flow`, so each is offered with it, after the marks that answer alone,
        // and never bare: a bare one is refused for the line's reason.
        assert!(out.iter().any(|d| d.message
            .ends_with("`zone`, `interval * bounds` and `ribbon * flow`.")), "{:?}", msgs(&out));
    }
    let out = brushed(Layer::new(Mark::Interval));
    assert!(out.iter().any(|d| d.message.starts_with("gog: an `interval` draws")
        && d.message.contains("`interval * bounds`")), "{:?}", msgs(&out));
    // The article follows the mark: "an `area`", "an `interval`".
    let out = brushed(Layer::new(Mark::Area));
    assert!(out.iter().any(|d| d.message.starts_with("gog: an `area` draws")), "{:?}", msgs(&out));
}

/// **When no layer can answer, a message about the brushed column gives no
/// direction of its own** (2026-10-14). `bar * count + brush(count)` was told to
/// "brush a column of the table", and `bar * mean + brush(mean)` to "brush a
/// column the plot already reads", and either fix was then refused by the
/// summary. The refusal of the layer gives the one direction. Beside a layer that
/// answers, the column's own direction stays, because there it is the fix.
///
/// **Nor is it asked for a bound** (0.6.2's test round). The refusal of a brush
/// no drag can set came first on both, saying no axis shows `count` over a bar
/// whose height axis is titled `Count`, and its fix, `brush(count, at = ...)`,
/// was refused in turn. A misspelled column was told the same before it was
/// told to check the spelling.
#[test]
fn a_brush_every_column_of_which_is_refused_gets_one_direction() {
    let count = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count))
        .brush(crate::ir::BrushDef::new("count"));
    let mean = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean))
        .brush(crate::ir::BrushDef::new("mean"));
    for (spec, fact) in [(&count, "names the `count` that `bar * count` writes"),
                         (&mean, "`brush(mean)` names a column no table in this plot has.")] {
        let out = check(spec, &data());
        let m = out.iter().find(|d| d.message.contains(fact)).map(|d| d.message.clone())
            .unwrap_or_else(|| panic!("the column's fact is still stated: {:?}", msgs(&out)));
        assert!(!m.contains("Brush a column") && !m.contains("Check the spelling"), "{m}");
        assert!(out.iter().any(|d| d.message.contains("summarizes many rows into one")
            && d.message.contains("Brush the layer that draws the rows themselves")),
            "{:?}", msgs(&out));
        assert!(!out.iter().any(|d| d.message.contains("with no `at`")), "{:?}", msgs(&out));
    }
    let misspelled = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("gdpp"));
    let out = check(&misspelled, &data());
    assert!(out.iter().any(|d| d.message.contains("Check the spelling")), "{:?}", msgs(&out));
    assert!(!out.iter().any(|d| d.message.contains("with no `at`")), "{:?}", msgs(&out));
    // A point beside the summary answers the brush, so the column's own fix holds.
    let beside = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean))
        .brush(crate::ir::BrushDef::new("mean"));
    let out = check(&beside, &data());
    assert!(out.iter().any(|d| d.message.contains("Check the spelling")), "{:?}", msgs(&out));
}

/// A summarized layer beside one that draws its rows: the plot draws, and the
/// engine says which layer it left whole. An **Assumption**, not a refusal —
/// the binding still does something, so refusing it would forbid a legal
/// sentence (Law 8).
#[test]
fn a_summarized_layer_beside_a_brushable_one_is_reported_not_refused() {
    // The tally names its own axis: a column named there would be read by nothing.
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).encode(Channel::Y, "count"))
        .brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0));
    let out = check(&spec, &data());
    assert!(!out.iter().any(|d| d.is_fatal()), "the plot must still draw: {:?}", msgs(&out));
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Assumption
        && d.message.contains("drawn whole")), "{:?}", msgs(&out));
}

/// **A bound is written in the data's own units, whatever space the axis is
/// in.** A log scale rewrites its column to logarithms before the renderer
/// sees the frame, so a bound compared as written matches nothing at all —
/// every log-scaled plot in the manual drew fully dimmed, and it read as the
/// browser failing to select rather than as the engine testing the wrong
/// numbers.
#[test]
fn a_bound_is_tested_in_the_space_its_column_was_rewritten_into() {
    let df = DataFrame::new()
        .with_float("gdp", vec![100.0, 1000.0, 10000.0, 100000.0])
        .with_float("life", vec![1.0, 2.0, 3.0, 4.0]);
    let brushed = |scale: Option<ScaleType>| {
        let mut spec = base().layer(Layer::new(Mark::Point));
        let mut def = ChannelDef::field("gdp");
        def.scale = scale;
        spec.x = Some(def);
        spec.brush = vec![crate::ir::BrushDef::new("gdp").at(500.0, 50000.0)];
        // The renderer is handed a *logged* column when the axis is log.
        let seen = if spec.x.as_ref().and_then(|d| d.scale.clone()) == Some(ScaleType::Log) {
            crate::scale::log_column(&df, "gdp", 10.0)
        } else {
            df.clone()
        };
        brush_keeps(&spec, &seen).map(|k| k.iter().filter(|&&b| b).count())
    };
    assert_eq!(brushed(None), Some(2), "1000 and 10000 sit inside 500..50000");
    assert_eq!(
        brushed(Some(ScaleType::Log)),
        Some(2),
        "a log axis must select the same two rows, not none of them"
    );
}

/// The same trap, one shape up. A traced outline arrives in the data's own
/// units because that is the only space the browser can state it in, so it
/// lands in whatever space each column was rewritten into — and the two axes
/// are asked separately, because one may be logarithmic and the other not.
#[test]
fn a_traced_region_is_tested_in_the_space_its_columns_were_rewritten_into() {
    let df = DataFrame::new()
        .with_float("gdp", vec![100.0, 1000.0, 10000.0, 100000.0])
        .with_float("life", vec![1.0, 2.0, 3.0, 4.0]);
    let caught = |scale: Option<ScaleType>| {
        let mut spec = base().layer(Layer::new(Mark::Point));
        let mut def = ChannelDef::field("gdp");
        def.scale = scale.clone();
        spec.x = Some(def);
        spec.y = Some(ChannelDef::field("life"));
        // A box drawn round the two middle rows, written as four corners in
        // the columns' own units — dollars and years, never logarithms.
        spec.region = Some(crate::ir::RegionDef::new(
            "gdp", "life",
            vec![[500.0, 1.5], [50000.0, 1.5], [50000.0, 3.5], [500.0, 3.5]],
        ));
        let seen = if scale == Some(ScaleType::Log) {
            crate::scale::log_column(&df, "gdp", 10.0)
        } else {
            df.clone()
        };
        brush_keeps(&spec, &seen).map(|k| k.iter().filter(|&&b| b).count())
    };
    assert_eq!(caught(None), Some(2), "the two middle rows are inside the outline");
    assert_eq!(
        caught(Some(ScaleType::Log)),
        Some(2),
        "a log axis must catch the same two rows, not none of them"
    );
}

/// A range that does not run upward selects nothing, so it is a mistake
/// rather than an empty selection, and the message says which way to write it.
#[test]
fn a_range_that_does_not_run_upward_is_refused() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("gdp").at(9.0, 1.0));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("smaller number first")), "{:?}", msgs(&out));
}

/// Names to select on a column of numbers match no row. All four bindings
/// drew `brush(gdp, at = "low")` with nothing selected and no message.
#[test]
fn names_to_select_on_a_column_of_numbers_are_refused() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("gdp").levels(vec!["low".into()]));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`gdp` is a column of numbers")
        && d.message.contains("two numbers, the smaller first")), "{:?}", msgs(&out));
    // Names on a column of categories stay a selection.
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .brush(crate::ir::BrushDef::new("continent").levels(vec!["Asia".into()]));
    assert!(!check(&spec, &data()).iter().any(|d| d.message.contains("column of numbers")));
}

// -----------------------------------------------------------------------
// range's band — the two ends are probabilities (spec §5)
// -----------------------------------------------------------------------

#[test]
fn a_quantile_band_is_accepted() {
    // The sentence the other three are measured against, so a refusal below
    // is about the numbers rather than about the band being unsayable.
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Range).band(0.25, 0.75));
    let out = about_the_sentence(check(&spec, &data()));
    assert!(out.is_empty(), "the interquartile band was refused: {:?}", msgs(&out));
}

#[test]
fn a_band_end_outside_zero_to_one_is_refused() {
    // `quantile_sorted` clamps, so 1.5 would silently become the maximum and
    // draw a band nobody asked for. Refused here instead, where it is fatal.
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Range).band(0.5, 1.5));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("not a probability")), "{:?}", msgs(&out));
}

#[test]
fn a_band_that_runs_downward_is_refused_and_says_to_swap() {
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Range).band(0.75, 0.25));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("Swap them")), "{:?}", msgs(&out));
}

#[test]
fn a_band_with_both_ends_equal_is_pointed_at_a_reduction() {
    // One quantile twice is a number, not a span, and the direction has to
    // name the atom that draws a number rather than repeat the arithmetic.
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Range).band(0.5, 0.5));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`median`")), "{:?}", msgs(&out));
}

// -----------------------------------------------------------------------
// deviation and quantile — the family's two newest members (spec §5)
// -----------------------------------------------------------------------

/// `smooth_band` is a pair transform that fits along a numeric domain: a ribbon
/// fills it and a line traces its two edges; a bar has no pair to draw, a category
/// has no domain to fit along, and it composes with no second measurement or a
/// share. Its wire name keeps its underscore (Law 3).
#[test]
fn a_smooth_band_is_a_pair_that_fits_along_a_numeric_domain() {
    let with = |mark: Mark, ts: &[Transform]| {
        ts.iter().fold(Layer::new(mark), |l, t| l.transform(t.clone()))
    };
    // Five rows, the band's minimum: the shared table's three are too few for it.
    let mut five = HashMap::new();
    five.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0, 5.0])
        .with_float("life", vec![4.0, 6.0, 5.0, 7.0, 6.0]));
    for mark in [Mark::Ribbon, Mark::Line] {
        let d = check(&base().layer(with(mark.clone(), &[Transform::SmoothBand])), &five);
        assert!(!d.iter().any(|x| x.is_fatal()), "{mark:?} * smooth_band: {:?}", msgs(&d));
    }
    let refused = |spec: PlotSpec| check(&spec, &data()).iter().any(|x| x.is_fatal());
    assert!(refused(base().layer(with(Mark::Bar, &[Transform::SmoothBand]))), "a bar");
    assert!(refused(PlotSpec::new().data("t").x("continent").y("life")
        .layer(with(Mark::Ribbon, &[Transform::SmoothBand]))), "a category");
    // Both of the fit's refusals name the transform the reader wrote, and the
    // category one points at the band per category rather than the value.
    let category = msgs(&check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(with(Mark::Ribbon, &[Transform::SmoothBand])), &data()));
    assert!(category.iter().any(|m| m.contains("`smooth_band` fits a curve of `y` against `x`")
        && m.contains("`interval * confidence + x(continent) + y(life)`")), "{category:?}");
    let thin = msgs(&check(&base()
        .layer(with(Mark::Ribbon, &[Transform::SmoothBand]).encode(Channel::Color, "region")),
        &data()));
    assert!(thin.iter().any(|m| m.contains("`smooth_band` fits a curve through the rows")),
        "{thin:?}");
    assert!(!thin.iter().chain(&category).any(|m| m.contains("`smooth` fits")), "{thin:?}");
    let chain = check(&base().layer(with(Mark::Ribbon, &[Transform::SmoothBand, Transform::Mean])), &data());
    assert!(msgs(&chain).iter().any(|m| m.contains("`smooth_band` fits a curve")), "{:?}", msgs(&chain));
    assert!(refused(base().layer(with(Mark::Ribbon, &[Transform::SmoothBand, Transform::Proportion]))),
        "a share");
    assert_eq!(serde_json::to_string(&Transform::SmoothBand).unwrap(), r#""smooth_band""#);
}

/// `straight` is `smooth` with one fit swapped (spec §5, named 2026-10-16), so every
/// mark takes it as it takes `smooth` and its band as `smooth_band`, and each pair of
/// transforms composes with it as with `smooth`. The words in its refusals are its
/// own: a line, never a curve, and the line the band belongs to.
#[test]
fn straight_is_taken_wherever_smooth_is_and_says_line() {
    use crate::legality::matrix::{ALL_MARKS, USER_TRANSFORMS};
    for mark in ALL_MARKS.iter() {
        assert_eq!(mark_takes_transform(mark, &Transform::Straight),
                   mark_takes_transform(mark, &Transform::Smooth), "{mark:?}");
        assert_eq!(mark_takes_transform(mark, &Transform::StraightBand),
                   mark_takes_transform(mark, &Transform::SmoothBand), "{mark:?}");
    }
    let with = |mark: Mark, ts: &[Transform]| {
        ts.iter().fold(Layer::new(mark), |l, t| l.transform(t.clone()))
    };
    let fatal = |spec: PlotSpec, d: &HashMap<String, DataFrame>| check(&spec, d).iter().any(|x| x.is_fatal());
    let mut five = HashMap::new();
    five.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0, 5.0])
        .with_float("life", vec![4.0, 6.0, 5.0, 7.0, 6.0]));
    for other in USER_TRANSFORMS.iter() {
        for mark in [Mark::Line, Mark::Point, Mark::Ribbon] {
            let swap = |t: &Transform| match t {
                Transform::Smooth => Transform::Straight,
                Transform::SmoothBand => Transform::StraightBand,
                t => t.clone(),
            };
            for fit in [Transform::Smooth, Transform::SmoothBand] {
                if *other == fit { continue; }
                let a = fatal(base().layer(with(mark.clone(), &[fit.clone(), other.clone()])), &five);
                let b = fatal(base().layer(with(mark.clone(), &[swap(&fit), swap(other)])), &five);
                assert_eq!(a, b, "{mark:?} * {fit:?} * {other:?}");
            }
        }
    }
    let category = msgs(&check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(with(Mark::Line, &[Transform::Straight])), &data()));
    assert!(category.iter().any(|m| m.contains("`straight` fits a line of `y` against `x`")),
        "{category:?}");
    let thin = msgs(&check(&base()
        .layer(with(Mark::Ribbon, &[Transform::StraightBand]).encode(Channel::Color, "region")),
        &data()));
    assert!(thin.iter().any(|m| m.contains("`straight_band` fits a line through the rows")
        && m.contains("rather than as a line through them")), "{thin:?}");
    // Between the band's three rows and the line's two, the line alone is offered.
    let mut two = HashMap::new();
    two.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0])
        .with_float("life", vec![4.0, 6.0]));
    let short = msgs(&check(&base().layer(with(Mark::Ribbon, &[Transform::StraightBand])), &two));
    assert!(short.iter().any(|m| m.contains("`line * straight` draws the line without its band")),
        "{short:?}");
    assert!(!thin.iter().chain(&category).any(|m| m.contains("curve")), "{thin:?}");
    assert_eq!(serde_json::to_string(&Transform::Straight).unwrap(), r#""straight""#);
    assert_eq!(serde_json::to_string(&Transform::StraightBand).unwrap(), r#""straight_band""#);
}

/// **A fit draws on a log `y` axis** (decided 2026-11-12, reversing the refusal of
/// 2026-10-16): `straight` and `straight_band` fit the logarithms, so the line is
/// straight on the axis the reader sees. A log `x` axis draws as before.
#[test]
fn straight_draws_on_a_log_y_axis_and_on_a_log_x_axis() {
    let mut five = HashMap::new();
    five.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0, 5.0])
        .with_float("life", vec![4.0, 6.0, 5.0, 7.0, 6.0]));
    let ylog = |t: Transform| PlotSpec::new().data("t").x("gdp").y_scaled("life", ScaleType::Log)
        .layer(Layer::new(Mark::Line).transform(t));
    for t in [Transform::Straight, Transform::StraightBand, Transform::Smooth] {
        let out = check(&ylog(t.clone()), &five);
        assert!(!out.iter().any(|x| x.is_fatal()), "{t:?}: {:?}", msgs(&out));
    }
    let xlog = PlotSpec::new().data("t").x_scaled("gdp", ScaleType::Log).y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Straight));
    assert!(!check(&xlog, &five).iter().any(|x| x.is_fatal()), "{:?}", msgs(&check(&xlog, &five)));
}

/// A least-squares line has no slope over one `x`, and a curve has no length, so a
/// fit is not drawn in a group whose rows share one. **Refused only when no group is
/// left** (ruled 2026-12-02): a group among others that can be fitted is named in a
/// note, and the others are drawn.
#[test]
fn a_fit_skips_a_group_with_one_x_and_is_refused_only_when_every_group_has_one() {
    let mut flat = HashMap::new();
    flat.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![2.0, 2.0, 2.0, 4.0, 5.0, 6.0])
        .with_float("life", vec![4.0, 6.0, 5.0, 7.0, 6.0, 8.0])
        .with_str("g", vec!["a".into(), "a".into(), "a".into(), "b".into(), "b".into(), "b".into()]));
    let spec = |l: Layer| base().layer(l);
    for (t, noun) in [(Transform::Straight, "line"), (Transform::Smooth, "curve")] {
        let d = check(&spec(Layer::new(Mark::Line).transform(t.clone())
            .encode(Channel::Color, "g")), &flat);
        assert_eq!(kinds(&d), [DiagnosticKind::Assumption], "{t:?}: a note, not a refusal: {:?}", msgs(&d));
        let m = &d[0].message;
        assert!(m.contains("the group where every row has one value of `gdp` gets no ")
            && m.contains(&format!("no {noun}: `a`.")) && m.contains("The other group is drawn.")
            && m.contains("Without the split by `g`"), "{m}");
        assert!(!check(&spec(Layer::new(Mark::Line).transform(t.clone())), &flat)
            .iter().any(|x| x.is_fatal()), "together, the rows hold four values of x");
    }
    // Every group with one `x`: nothing is left to draw, and it is refused.
    let mut both = HashMap::new();
    both.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![2.0, 2.0, 5.0, 5.0])
        .with_float("life", vec![4.0, 6.0, 7.0, 6.0])
        .with_str("g", vec!["a".into(), "a".into(), "b".into(), "b".into()]));
    let d = check(&spec(Layer::new(Mark::Line).transform(Transform::Straight)
        .encode(Channel::Color, "g")), &both);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("needs two different values of `x`")
        && x.message.contains("Split by `g`, every group has one value of `gdp`.")), "{:?}", msgs(&d));
}

/// **A curve needs three values of `x`** (ruled 2026-12-22): over two, `smooth` drew
/// two flat lines and a jump. Refused with the line that does fit them, which then
/// draws; a group among others with three values is named in a note, and the others
/// are drawn. The refusal reads the rows that are fitted: the ones inside a stated
/// `limits`, in each panel, in each frame of a `play`.
#[test]
fn a_curve_needs_three_values_of_x_and_offers_the_line() {
    // Three groups over six rows of `x` each: `a` and `b` at two values, `c` at six.
    // `era` is a number that plays: era 1 holds two values of `x`, era 2 four.
    let two = [1.0, 1.0, 1.0, 2.0, 2.0, 2.0];
    let xs: Vec<f64> = two.iter().chain(&two).copied().chain((1..=6).map(f64::from)).collect();
    let g = |r: usize| ["a", "b", "c"][r / 6].to_string();
    let table = |rows: std::ops::Range<usize>| {
        let mut m = HashMap::new();
        m.insert("t".to_string(), DataFrame::new()
            .with_float("gdp", rows.clone().map(|r| xs[r]).collect())
            .with_float("life", rows.clone().map(|r| (r * 7 % 5) as f64).collect())
            .with_float("era", rows.clone().map(|r| if xs[r] <= 2.0 { 1.0 } else { 2.0 }).collect())
            .with_str("one", rows.clone().map(|r| r.to_string()).collect())
            .with_str("g", rows.map(g).collect()));
        m
    };
    let fit = |t: Transform| {
        let mark = if t == Transform::Smooth || t == Transform::Straight { Mark::Line } else { Mark::Ribbon };
        Layer::new(mark).transform(t)
    };
    let fatal = |spec: &PlotSpec, t: &HashMap<String, DataFrame>| -> String {
        let d = check(spec, t);
        let m: Vec<String> = d.iter().filter(|x| x.is_fatal()).map(|x| x.message.clone()).collect();
        assert_eq!(m.len(), 1, "one refusal: {:?}", msgs(&d));
        m[0].clone()
    };
    let draws = |spec: &PlotSpec, t: &HashMap<String, DataFrame>| {
        let d = check(spec, t);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
    };
    let ab = table(0..12);

    for (curve, line, named) in [
        (Transform::Smooth, Transform::Straight, "`straight` in place of `smooth`"),
        (Transform::SmoothBand, Transform::StraightBand, "`straight_band` in place of `smooth_band`"),
    ] {
        for split in [false, true] {
            let spec = |t: &Transform| base().layer(match split {
                true => fit(t.clone()).encode(Channel::Color, "g"),
                false => fit(t.clone()),
            });
            let m = fatal(&spec(&curve), &ab);
            assert!(m.contains("needs three different ones") && m.contains(named)
                && m.contains(if split { "Split by `g`, every group has two values of `gdp`." }
                              else { "The rows have two values of `gdp`." }), "{m}");
            draws(&spec(&line), &ab);
        }
    }

    // A group among others: said, and the rest drawn.
    let d = check(&base().layer(fit(Transform::Smooth).encode(Channel::Color, "g")), &table(0..18));
    assert_eq!(kinds(&d), [DiagnosticKind::Assumption], "{:?}", msgs(&d));
    assert!(d[0].message.contains("so the 2 groups where the rows have two values of `gdp` get no \
        curve: `a` and `b`. The other group is drawn. `straight` in place of `smooth` draws in them too."),
        "{}", d[0].message);

    // One row in each group: dropping the split is half the fix, and it says the rest.
    let m = fatal(&base().layer(fit(Transform::Smooth).encode(Channel::Group, "one")), &ab);
    assert!(m.contains("the smallest group has 1.") && m.contains("Together the rows have two values of `gdp`")
        && m.contains("Drop the split and write `straight` in place of `smooth`"), "{m}");
    draws(&base().layer(fit(Transform::Straight)), &ab);
    // Two rows in each group of a band: too few for `straight_band`, so the line alone.
    let pairs = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0]).with_float("life", vec![1.0, 3.0, 2.0, 2.0, 4.0, 1.0])
        .with_str("g", ["a", "a", "b", "b", "c", "c"].iter().map(|s| s.to_string()).collect()))]);
    let m = fatal(&base().layer(fit(Transform::SmoothBand).encode(Channel::Color, "g")), &pairs);
    assert!(m.contains("Write `line * straight` to draw a line without a band"), "{m}");
    draws(&base().layer(fit(Transform::Straight).encode(Channel::Color, "g")), &pairs);

    // `limits` leaves two values of six. It cuts the rows before the fit reads them.
    let c = table(12..18);
    let cut = |hi: f64, t: Transform| {
        let mut spec = base().layer(fit(t));
        spec.x.as_mut().unwrap().limits = Some([Some(0.0), Some(hi)]);
        spec
    };
    draws(&cut(3.0, Transform::Smooth), &c);
    let m = fatal(&cut(2.5, Transform::Smooth), &c);
    assert!(m.contains("Inside the limits, this data has 2."), "{m}");
    let m = fatal(&cut(2.5, Transform::Smooth), &table(0..18));
    assert!(m.contains("Inside the limits, the rows have two values of `gdp`."), "{m}");
    draws(&cut(2.5, Transform::Straight), &table(0..18));

    // Each frame of a `play` is a fit of its own.
    let played = |t: Transform| base().layer(fit(t).encode(Channel::Play, "era"));
    let d = check(&played(Transform::Smooth), &table(0..18));
    assert!(!d.iter().any(Diagnostic::is_fatal) && d.iter().any(|x| x.message.contains(
        "so the frame where the rows have two values of `gdp` gets no curve: `1`. The other frame is drawn.")),
        "{:?}", msgs(&d));
    let m = fatal(&played(Transform::Smooth), &ab);
    assert!(m.contains("Split by `era`, every group has two values of `gdp`."), "{m}");
    draws(&played(Transform::Straight), &ab);
}

/// **A cell is named by every column that makes it.** Faceted, a cell is a panel,
/// `col / row`; split as well, a group inside its panel. The rows a fit needs are
/// counted per cell, and a cell short of them is named the same way.
#[test]
fn a_note_about_unfitted_cells_names_each_by_every_column() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut m = HashMap::new();
    m.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 1.0, 2.0, 1.0, 2.0, 3.0, 1.0, 2.0, 3.0])
        .with_float("life", vec![1.0, 2.0, 2.0, 3.0, 1.0, 2.0, 3.0, 1.0, 2.0, 1.0, 3.0])
        .with_str("p", s(&["P", "P", "P", "P", "P", "Q", "Q", "Q", "Q", "Q", "Q"]))
        .with_str("r", s(&["R", "R", "R", "S", "S", "R", "R", "R", "S", "S", "S"]))
        .with_str("g", s(&["a", "a", "a", "a", "a", "a", "a", "a", "a", "a", "a"])));
    // Panels only: P/S has two rows, the other three have three.
    let panels = base().facet_col("p").facet_row("r")
        .layer(Layer::new(Mark::Line).transform(Transform::Smooth));
    let d = check(&panels, &m);
    assert_eq!(kinds(&d), [DiagnosticKind::Assumption], "{:?}", msgs(&d));
    assert!(d[0].message.contains("needs at least 3 rows to fit its curve, so the panel with \
             fewer gets no curve: `P / S`. The other 3 are drawn."), "{}", d[0].message);
    // Split inside the panels as well: a group, named with its panel.
    let groups = base().facet_col("p").facet_row("r")
        .layer(Layer::new(Mark::Line).transform(Transform::Smooth).encode(Channel::Color, "g"));
    let d = check(&groups, &m);
    assert!(d[0].message.contains("so the group with fewer gets no curve: `a` (panel `P / S`)."),
            "{}", d[0].message);
}

#[test]
fn a_spread_band_is_accepted() {
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Deviation).spread(2.0));
    let out = about_the_sentence(check(&spec, &data()));
    assert!(out.is_empty(), "a spread band was refused: {:?}", msgs(&out));
}

#[test]
fn a_deviation_of_zero_is_refused_toward_the_mean() {
    // A band of width zero is a point, and the sentence that draws a point
    // at the mean is `point * mean`. Refused rather than drawn flat.
    let spec = base().layer(
        Layer::new(Mark::Interval).transform(Transform::Deviation).spread(0.0));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`point * mean`")), "{:?}", msgs(&out));
}

#[test]
fn a_bare_quantile_is_refused_and_names_median() {
    // The one transform whose parameter is required rather than defaulted:
    // the only sensible default is the middle, and that is already `median`.
    let spec = base().layer(Layer::new(Mark::Bar).transform(Transform::Quantile));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`median`")), "{:?}", msgs(&out));
}

#[test]
fn a_quantile_outside_zero_to_one_is_refused() {
    let spec = base().layer(
        Layer::new(Mark::Bar).transform(Transform::Quantile).at_quantile(90.0));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("not a probability")), "{:?}", msgs(&out));
}

#[test]
fn a_quantile_away_from_the_plain_points_says_nothing() {
    let spec = base().layer(
        Layer::new(Mark::Bar).transform(Transform::Quantile).at_quantile(0.9));
    let out = about_the_sentence(check(&spec, &data()));
    assert!(out.is_empty(), "the 90th percentile earned a remark: {:?}", msgs(&out));
}

/// The ruling this atom turns on: at the three points where `quantile`
/// duplicates a plain name it **warns and draws**. Not Illegal, because a
/// generated sweep over deciles would die at 0.5; not silent, because two
/// spellings for one result is what Law 1 exists to notice.
#[test]
fn a_quantile_that_duplicates_a_plain_name_warns_and_still_draws() {
    for (p, plain) in [(0.0, "min"), (0.5, "median"), (1.0, "max")] {
        let spec = base().layer(
            Layer::new(Mark::Bar).transform(Transform::Quantile).at_quantile(p));
        let out = check(&spec, &data());
        assert!(
            out.iter().any(|d| d.kind == DiagnosticKind::Assumption
                && d.message.contains(plain)),
            "quantile({p}) did not name `{plain}`: {:?}", msgs(&out)
        );
        assert!(
            !out.iter().any(|d| d.kind == DiagnosticKind::Illegal),
            "quantile({p}) refused instead of drawing: {:?}", msgs(&out)
        );
    }
}

// -----------------------------------------------------------------------
// Nest — the packed space's own refusals (spec §15)
// -----------------------------------------------------------------------

/// The sentence that must stay clean, so every refusal below is about the
/// thing it names rather than about the space being unusable.
fn nest_base() -> PlotSpec {
    PlotSpec::new().data("t").y("gdp").coord(CoordSpace::Nest)
}

#[test]
fn a_packed_bar_with_a_measure_is_accepted() {
    let spec = nest_base()
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "continent"));
    let out = check(&spec, &data());
    assert!(out.is_empty(), "a plain treemap was refused: {:?}", msgs(&out));
}

/// Every layer of a packing packs its own rows, so a summed layer beside a
/// plain one lays out two sets of regions over one rectangle, and the labels
/// landed in other groups' regions. Without the summary both pack one row
/// per region, which is how a treemap is labeled.
#[test]
fn a_nest_refuses_layers_that_pack_different_rows() {
    let spec = nest_base()
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "continent"))
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent"));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("`bar * sum` packs one region per group")
            && d.message.contains("`text` packs every row")), "{:?}", msgs(&out));
    let labeled = nest_base()
        .layer(Layer::new(Mark::Bar).encode(Channel::Color, "continent"))
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent"));
    assert!(check(&labeled, &data()).is_empty(), "{:?}", msgs(&check(&labeled, &data())));
}

/// Five settings describe an axis, and a packing has none: each was accepted
/// and drew the same bytes as the sentence without it. A preset that fills one
/// in is not the reader's statement and is not refused.
#[test]
fn a_nest_refuses_the_settings_of_an_axis() {
    let treemap = || nest_base()
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "continent"));
    let refused = |spec: PlotSpec, said: &str| {
        let out = check(&spec, &data());
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal && d.message.contains(said)),
                "{said}: {:?}", msgs(&out));
    };
    let themed = |f: &dyn Fn(&mut ThemeSpec)| {
        let mut spec = treemap();
        f(&mut spec.theme);
        spec
    };
    refused(themed(&|t| t.grid = Some("both".into())), "`theme(grid = )`");
    refused(themed(&|t| t.tick_angle = Some(45.0)), "`theme(tick_angle = )`");
    refused(themed(&|t| t.axis_label = Some("end".into())), "`theme(axis_label = )`");
    refused(themed(&|t| t.frame = Some("full".into())), "`theme(frame = )`");
    let mut counted = treemap();
    counted.y = Some(ChannelDef { tick_count: Some(3), ..ChannelDef::field("gdp") });
    refused(counted, "`y(gdp, tick_count = 3)`");
    let mut bounded = treemap();
    bounded.y = Some(ChannelDef { limits: Some([Some(0.0), Some(10.0)]), ..ChannelDef::field("gdp") });
    refused(bounded, "under `bar * sum`");

    let preset = themed(&|t| t.preset = Some("minimal".into()));
    assert!(check(&preset, &data()).is_empty(), "a preset is not the reader's `grid`");
    // Without a summary a domain leaves rows out, which is not ignoring it.
    let mut identity = nest_base().layer(Layer::new(Mark::Bar).encode(Channel::Color, "continent"));
    identity.y = Some(ChannelDef { limits: Some([Some(0.0), Some(10.0)]), ..ChannelDef::field("gdp") });
    assert!(check(&identity, &data()).iter().all(|d| !d.message.contains("under `bar")));
}

/// A label needs no `x` here — Law 7's third relaxation, and the one this
/// space adds. Flat, `text` requires both positions; a packing places by
/// region, so the one-level treemap's label is well formed with a measure and
/// a string and nothing else.
#[test]
fn a_packed_label_needs_no_domain_axis() {
    let spec = nest_base()
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent"));
    let out = check(&spec, &data());
    assert!(out.is_empty(), "a packed label was refused: {:?}", msgs(&out));
}

/// And it still needs the **measure**, which is what the relaxation does not
/// touch: `y` is the only thing a space with no coordinates cannot pack
/// without, so dropping it is refused rather than assumed.
#[test]
fn a_packed_label_still_needs_its_measure() {
    let spec = PlotSpec::new().data("t").coord(CoordSpace::Nest)
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent"));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal && d.message.contains("`y()`")),
            "a packing with nothing to size its regions by was accepted: {:?}", msgs(&out));
}

/// `style(nudge = )` steps a label off the point it would cover, and a packed
/// label covers no point. Refused rather than ignored — accepting a setting
/// that changes nothing is the silent drop §12 forbids.
#[test]
fn a_nudge_is_refused_in_a_packed_panel() {
    let mut text = Layer::new(Mark::Text).encode(Channel::Label, "continent");
    text.style.nudge = Some("up".into());
    let spec = nest_base().layer(text);
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                            && d.message.contains("nudge")),
            "a nudge with nothing to move away from was accepted: {:?}", msgs(&out));
}

/// A packed name that does not fit is drawn smaller, so the refusals of the
/// two offsets a reader reaches for must not say names go missing or advise a
/// smaller `style(size = )`: both did, from the rule before names shrank.
#[test]
fn a_packed_panels_offset_refusals_describe_names_that_shrink() {
    let mut nudged = Layer::new(Mark::Text).encode(Channel::Label, "continent");
    nudged.style.nudge = Some("up".into());
    let repelled = Layer::new(Mark::Text).encode(Channel::Label, "continent")
        .transform(Transform::Repel);
    for (layer, word) in [(nudged, "nudge"), (repelled, "`repel`")] {
        let out = check(&nest_base().layer(layer), &data());
        let m = out.iter().find(|d| d.kind == DiagnosticKind::Illegal && d.message.contains(word))
            .map(|d| d.message.clone())
            .unwrap_or_else(|| panic!("{word} in a packed panel was accepted: {:?}", msgs(&out)));
        assert!(m.contains("smaller") && !m.contains("style(size")
                && !m.contains("missing") && !m.contains("fits more"), "{word}: {m}");
    }
}

/// The whole Mark × Space column in one test, read off `mark_draws_in_space`
/// rather than typed out — the drift `check_polar`'s comment warns about. The
/// name says "the grid" rather than "every mark but bar" because the column
/// gained `text` on 2026-07-27 and a test named after its answer goes stale
/// the moment the answer moves.
#[test]
fn only_the_marks_the_grid_lists_draw_in_a_packed_panel() {
    for m in ALL_MARKS.iter() {
        if !is_drawable(m) { continue; }
        // `edge` is refused by its own sentence in every space but the network,
        // which names `network()`; this loop stands down for it
        // (`placed_by_the_graph`), and the whole check still refuses it.
        if *m == Mark::Edge {
            let spec = nest_base().layer(Layer::new(Mark::Edge));
            assert!(check(&spec, &data()).iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains("network()")), "edge in nest must still be refused");
            continue;
        }
        let mut out = Vec::new();
        let spec = nest_base().layer(Layer::new(m.clone()));
        check_nest(&mut out, &spec, &data());
        let refused = out.iter().any(|d| d.message.contains("Drop `nest()`"));
        assert_eq!(
            !refused,
            mark_draws_in_space(m, SpaceKind::Nest),
            "{m:?} in nest: {:?}", msgs(&out)
        );
    }
}

/// A collision modifier presupposes places for marks to collide in, and a
/// packing has none. This is where the build diverged from the design (§15),
/// so it is pinned rather than left to the renderer to shrug off.
#[test]
fn a_collision_modifier_is_refused_in_a_packed_panel() {
    for t in [Transform::Stack, Transform::Dodge, Transform::Jitter] {
        let spec = nest_base().layer(
            Layer::new(Mark::Bar).transform(Transform::Sum).transform(t.clone())
                .encode(Channel::Color, "continent"));
        let out = check(&spec, &data());
        let name = transform_name(&t);
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                                && d.message.contains(name)),
                "{name} was accepted in a packed panel: {:?}", msgs(&out));
        // The direction holds for all three words: each draws flat, in `polar()`
        // and in the cube (`dodge` there with `along`, since 2026-12-12). It once
        // said "for pieces laid end to end", which is `stack`'s alone, in an idiom
        // ("at home") a translation cannot keep.
        let m = &out.iter()
            .find(|d| d.message.contains(name) && d.message.contains("`nest()` plot"))
            .unwrap_or_else(|| panic!("no nest refusal for {name}: {:?}", msgs(&out)))
            .message;
        assert!(m.contains(&format!("`{name}` works on a flat plot, in `polar()` and in `space()`"))
                && !m.contains("at home") && !m.contains('\u{2014}'), "{m}");
    }
}

#[test]
fn naming_an_axis_of_a_packed_panel_is_refused() {
    for spec in [nest_base().x_label("Wealth"), nest_base().y_label("Wealth")] {
        let spec = spec.layer(Layer::new(Mark::Bar).transform(Transform::Sum));
        let out = check(&spec, &data());
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                                && d.message.contains("names an axis")),
                "an axis label was accepted: {:?}", msgs(&out));
    }
}

/// The refusal that exists because the alternative is a *silent* one: a log
/// scale here would be accepted and change nothing on the page.
#[test]
fn a_log_scale_on_a_packed_measure_is_refused() {
    let spec = PlotSpec::new().data("t").y_scaled("gdp", ScaleType::Log)
        .coord(CoordSpace::Nest)
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.message.contains("share of the total")),
            "a log scale was accepted in a packed panel: {:?}", msgs(&out));
    // A power scale changes nothing there either (ruled 2026-12-02).
    let mut spec = PlotSpec::new().data("t").coord(CoordSpace::Nest)
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum));
    spec.y = Some(ChannelDef::field("gdp").with_scale(ScaleType::Power).with_exponent(0.5));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.message.contains("`y(scale = \"power\")` with `nest()`")),
            "a power scale was accepted in a packed panel: {:?}", msgs(&out));
}

#[test]
fn a_negative_measure_has_no_area_and_is_refused() {
    let mut d = data();
    d.insert("t".into(), DataFrame::new()
        .with_float("gdp", vec![1.0, -2.0, 3.0])
        .with_str("continent", vec!["Asia".into(), "Europe".into(), "Africa".into()]));
    let spec = nest_base().layer(Layer::new(Mark::Bar).transform(Transform::Sum));
    let out = check(&spec, &d);
    assert!(out.iter().any(|x| x.kind == DiagnosticKind::Illegal
                            && x.message.contains("cannot be negative")),
            "a negative area was accepted: {:?}", msgs(&out));
}

#[test]
fn a_packed_panel_with_nothing_to_measure_is_refused() {
    let spec = PlotSpec::new().data("t").coord(CoordSpace::Nest)
        .layer(Layer::new(Mark::Bar).encode(Channel::Color, "continent"));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.message.contains("has no measure")),
            "a packing with no measure was accepted: {:?}", msgs(&out));
}

/// `order()` sorts a categorical position axis, so a plot with none was
/// accepting it and dropping it. Found via the packed space, which is where a
/// sentence with no bound position is the *ordinary* one, and fixed for every
/// space because the rule was always `order()`'s rather than the packing's.
#[test]
fn order_needs_a_categorical_axis_to_sort() {
    let ordered = |spec: PlotSpec| {
        let mut out = Vec::new();
        check_order(&mut out, &spec.order_desc("gdp"), &data());
        out
    };
    // No categorical position anywhere: refused, in the plane and packed alike.
    for spec in [
        PlotSpec::new().data("t").y("gdp"),
        PlotSpec::new().data("t").y("gdp").coord(CoordSpace::Nest),
        PlotSpec::new().data("t").x("gdp").y("life"),
    ] {
        let out = ordered(spec);
        assert!(out.iter().any(|d| d.message.contains("nothing for it to put in order")),
                "order() with no categorical axis was accepted: {:?}", msgs(&out));
    }
    // A categorical axis is exactly what it wants, in either space.
    for spec in [
        PlotSpec::new().data("t").x("continent").y("gdp"),
        PlotSpec::new().data("t").x("continent").y("gdp").coord(CoordSpace::Nest),
    ] {
        assert!(ordered(spec).is_empty(), "order() was refused where it applies");
    }
}

/// A tally ranks by how many rows each category has, so the column `order` reads
/// is the one the tally writes (the second consistency pass). `order(count)` was
/// refused as missing from the table while `order(gdp)` drew sorted by the count
/// and never read `gdp`.
#[test]
fn order_names_the_tally_it_ranks_by() {
    let check_with = |t: Transform, key: &str| {
        let spec = PlotSpec::new().data("t").x("continent")
            .layer(Layer::new(Mark::Bar).transform(t)).order_desc(key);
        let mut out = Vec::new();
        check_order(&mut out, &spec, &data());
        out
    };
    assert!(check_with(Transform::Count, "count").is_empty());
    assert!(check_with(Transform::Proportion, "proportion").is_empty());
    let out = check_with(Transform::Count, "gdp");
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("would never read `gdp`")
        && d.message.contains("write `order(count)`")), "{:?}", msgs(&out));
    let out = check_with(Transform::Count, "proportion");
    assert!(out.iter().any(|d| d.message.contains("they hold `count`")), "{:?}", msgs(&out));
    let out = check_with(Transform::Proportion, "count");
    assert!(out.iter().any(|d| d.message.contains("they hold `proportion`")), "{:?}", msgs(&out));
    // A reduction reads the column it is given, as before.
    let spec = PlotSpec::new().data("t").x("continent").y("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean)).order_desc("gdp");
    let mut out = Vec::new();
    check_order(&mut out, &spec, &data());
    assert!(out.is_empty(), "{:?}", msgs(&out));
}

/// **A running total is drawn on the marks that draw a measure, and made of a
/// measure that adds up** (spec §5, 2026-10-11). Each refusal is the only one, names
/// `cumulative`, and points at a sentence that draws.
#[test]
fn cumulative_is_drawn_where_a_measure_is_and_adds_up_only_values() {
    let fatal = |spec: PlotSpec| -> Vec<String> {
        check(&spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    for m in [Mark::Bar, Mark::Area, Mark::Line, Mark::Step, Mark::Point] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(m.clone()).transform(Transform::Cumulative));
        assert!(fatal(spec).is_empty(), "{m:?} draws a running total");
    }
    for m in [Mark::Interval, Mark::Ribbon, Mark::Zone, Mark::Rule] {
        // A rule is placed by one column, so it is given one.
        let spec = match m {
            Mark::Rule => PlotSpec::new().data("t").y("life"),
            _ => PlotSpec::new().data("t").x("continent").y("life"),
        }.layer(Layer::new(m.clone()).transform(Transform::Cumulative));
        let refused = fatal(spec);
        assert_eq!(refused.len(), 1, "{m:?}: {refused:?}");
        assert!(refused[0].contains("`cumulative` adds each position's value")
            && refused[0].contains("`line * cumulative + x(<a>) + y(<measure>)`"), "{m:?}: {refused:?}");
    }
    for (t, says) in [
        (Transform::Density, "the curve's total is the area under it"),
        (Transform::Smooth, "the points of a fitted curve"),
        (Transform::Range, "would add up a pair"),
    ] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Line).transform(t.clone()).transform(Transform::Cumulative));
        let refused = fatal(spec);
        assert!(refused.iter().any(|m| m.contains(says)), "{t:?}: {refused:?}");
    }
    // Nothing measured and no column named: the missing `y` says what to add up.
    let spec = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Line).transform(Transform::Cumulative));
    let refused = fatal(spec);
    assert!(refused.iter().any(|m| m.contains("`cumulative` adds up, position by position")
        && m.contains("`line * bin * cumulative`")), "{refused:?}");
}

/// **`cumulative(start_from = "previous")` is the waterfall** (2026-11-06): drawn by
/// a bar and placed by a label, refused with direction where a mark draws the total
/// at one place, beside a `stack` that would give the bar a second foot, and for a
/// start it does not know. `direction` is a written category on both readings.
#[test]
fn cumulative_from_the_previous_total_draws_on_bar_and_text() {
    let fatal = |spec: PlotSpec| -> Vec<String> {
        check(&spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let from = |m: Mark, start: &str| {
        let mut l = Layer::new(m).transform(Transform::Cumulative);
        l.cumulative = Some(crate::ir::CumulativeSpec {
            start_from: Some(start.into()), ..Default::default()
        });
        l
    };
    let plot = |l: Layer| PlotSpec::new().data("t").x("continent").y("life").layer(l);
    assert!(fatal(plot(from(Mark::Bar, "previous"))).is_empty());
    assert!(fatal(plot(from(Mark::Text, "previous").encode(Channel::Label, "life"))).is_empty());
    for m in [Mark::Line, Mark::Step, Mark::Point, Mark::Area] {
        let refused = fatal(plot(from(m.clone(), "previous")));
        assert_eq!(refused.len(), 1, "{m:?}: {refused:?}");
        assert!(refused[0].contains("has no start to move")
            && refused[0].contains("`bar * cumulative(start_from = \"previous\")`"), "{m:?}: {refused:?}");
        assert!(fatal(plot(from(m.clone(), "zero"))).is_empty(), "{m:?} from zero draws");
    }
    let piled = plot(from(Mark::Bar, "previous").transform(Transform::Stack)
        .encode(Channel::Color, "country"));
    assert!(fatal(piled).iter().any(|m| m.contains("to start in two places")));
    let unknown = fatal(plot(from(Mark::Bar, "elsewhere")));
    assert!(unknown.iter().any(|m| m.contains("is not a place a running total starts from")
        && m.contains("`\"previous\"`")), "{unknown:?}");
    // `total` closes a waterfall: drawn from the previous total, on a category axis,
    // with no category of the table already called `total`.
    let closing = |m: Mark, start: &str| {
        let mut l = from(m, start);
        l.cumulative.as_mut().unwrap().total = Some(true);
        l
    };
    assert!(fatal(plot(closing(Mark::Bar, "previous"))).is_empty());
    assert!(fatal(plot(closing(Mark::Text, "previous").encode(Channel::Label, "life"))).is_empty());
    assert!(fatal(plot(closing(Mark::Bar, "zero"))).iter()
        .any(|m| m.contains("every bar already starts at zero")));
    let numbers = PlotSpec::new().data("t").x("gdp").y("life").layer(closing(Mark::Bar, "previous"));
    assert!(fatal(numbers).iter().any(|m| m.contains("there is no place for it")));
    let mut named = data();
    let t = named.remove("t").unwrap();
    let mut continents = t.str_col("continent").unwrap().clone();
    continents[0] = crate::transform::TOTAL_CATEGORY.to_string();
    named.insert("t".into(), t.with_str("continent", continents));
    let clash = check(&plot(closing(Mark::Bar, "previous")), &named);
    assert!(clash.iter().any(|d| d.is_fatal() && d.message.contains("would share one slot")), "{clash:?}");

    // The direction it writes colors a bar on both readings, and is no split.
    for start in ["previous", "zero"] {
        let colored = plot(from(Mark::Bar, start).encode(Channel::Color, crate::transform::DIRECTION));
        assert!(fatal(colored).is_empty(), "{start}");
    }
}

/// **A named palette is checked against the `direction` a running total writes**
/// (2026-11-06), as against a column of the table. The column is not in the table,
/// so the check skipped it: a closing bar left unnamed was drawn in a color nobody
/// chose, and a misspelled name colored nothing, both without a word. The levels
/// are the ones the transform's rows hold, so a level no row has needs no name.
#[test]
fn a_named_palette_is_checked_against_the_direction_cumulative_writes() {
    use crate::transform::DIRECTION;
    let statement = |amounts: Vec<f64>, own: Option<Vec<&str>>| {
        let items: Vec<String> = (0..amounts.len()).map(|i| format!("item {i}")).collect();
        let mut t = DataFrame::new()
            .with_levels("item", items.clone(), items)
            .with_float("amount", amounts);
        if let Some(own) = own {
            t = t.with_str(DIRECTION, own.into_iter().map(String::from).collect());
        }
        HashMap::from([("t".to_string(), t)])
    };
    let waterfall = |total: bool, palette: PaletteDef| {
        let mut l = Layer::new(Mark::Bar).transform(Transform::Cumulative)
            .encode(Channel::Color, DIRECTION);
        l.cumulative = Some(crate::ir::CumulativeSpec {
            start_from: Some("previous".into()), total: Some(total), ..Default::default()
        });
        let mut spec = PlotSpec::new().data("t").x("item").y("amount").layer(l);
        spec.palette = palette;
        spec
    };
    let said = |spec: &PlotSpec, tables: &HashMap<String, DataFrame>| -> Vec<String> {
        check(spec, tables).into_iter().map(|d| d.message).collect()
    };
    let mixed = statement(vec![500.0, -290.0, 15.0], None);
    let three = named(&[("increase", "seagreen"), ("decrease", "indianred"), ("total", "steelblue")]);
    let two = named(&[("increase", "seagreen"), ("decrease", "indianred")]);
    // Every level drawn has its name; `total`, declared, may be named unused.
    assert_eq!(said(&waterfall(true, three.clone()), &mixed), Vec::<String>::new());
    assert_eq!(said(&waterfall(false, two.clone()), &mixed), Vec::<String>::new());
    assert_eq!(said(&waterfall(false, three), &mixed), Vec::<String>::new());
    // A closing bar with no name, and a name that is no level.
    let unnamed = said(&waterfall(true, two), &mixed);
    assert!(unnamed.iter().any(|m| m.contains("levels of `direction` and leaves out \"total\"")), "{unnamed:?}");
    let typo = said(&waterfall(false, named(&[("increase", "seagreen"), ("decrese", "indianred")])), &mixed);
    assert!(typo.iter().any(|m| m.contains("names \"decrese\"") && m.contains("Did you mean \"decrease\"?")),
        "{typo:?}");
    // Only the levels the rows hold need a name: a table of costs draws no increase.
    let costs = statement(vec![-5.0, -3.0], None);
    assert_eq!(said(&waterfall(false, named(&[("decrease", "indianred")])), &costs), Vec::<String>::new());
    let missing = said(&waterfall(false, named(&[("increase", "seagreen")])), &costs);
    assert!(missing.iter().any(|m| m.contains("leaves out \"decrease\"")), "{missing:?}");
    // A table's own `direction` is the table's: its levels are the ones named, and
    // no note says the plot shows another column.
    let own = statement(vec![5.0, -3.0], Some(vec!["up", "down"]));
    assert_eq!(said(&waterfall(false, named(&[("up", "green"), ("down", "red")])), &own), Vec::<String>::new());
}

/// **A total runs along one axis, which the plane and the circle have and the other
/// spaces do not** (2026-10-11). In the cube it drew an empty panel with a floor
/// axis titled `Cumulative`, and in a packing it packed the totals again. Each is
/// refused once, toward the flat sentence; `polar()` still draws.
#[test]
fn cumulative_is_refused_where_no_one_axis_runs() {
    let fatal = |spec: PlotSpec| -> Vec<String> {
        check(&spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let counted = || Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Cumulative);
    for (coord, says) in [
        (CoordSpace::Space(crate::ir::SpaceView::default()), "in `space()` the floor has two positions"),
        (CoordSpace::Nest, "`nest()` packs each region by its measure"),
    ] {
        // The cube stands a bar on each pair of categories; a packing takes one.
        let spec = match coord {
            CoordSpace::Nest => PlotSpec::new().data("t").x("continent"),
            _ => PlotSpec::new().data("t").x("continent").y("region"),
        }.coord(coord).layer(counted());
        let refused = fatal(spec);
        assert!(refused.len() == 1 && refused[0].contains(says)
            && refused[0].contains("`bar * count * cumulative + x(<a>)`"), "{says}: {refused:?}");
    }
    let spec = PlotSpec::new().data("t").x("continent")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default())).layer(counted());
    assert!(fatal(spec).is_empty(), "a running count bends into a rose");
}

/// **A mark that draws no total, in a space with no axis to add along, is offered
/// the flat plot** (ruled 2026-12-18). `path * cumulative * floor` in the cube was
/// offered `line * cumulative`, which the cube refuses next, and only that second
/// refusal said to draw the total flat. Its one message now says so, and offers a
/// sentence that draws once `space()` is gone; flat, the offer is as it was.
#[test]
fn a_path_running_total_in_the_cube_is_offered_the_flat_plot() {
    let fatal = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let cube = CoordSpace::Space(crate::ir::SpaceView::default());
    for m in [Mark::Path, Mark::Zone] {
        let layer = Layer::new(m.clone()).transform(Transform::Cumulative).transform(Transform::Floor)
            .encode(Channel::X, "gdp").encode(Channel::Y, "life");
        let spec = PlotSpec::new().data("t").x("gdp").y("life").z("life").coord(cube.clone())
            .layer(Layer::new(Mark::Point)).layer(layer);
        let refused = fatal(&spec);
        assert!(refused.iter().any(|r| r.contains("has no total to draw")
            && r.contains("but not here: in `space()`")
            && r.contains("Draw the total in a flat plot, with no `space()`: \
                           `line * cumulative + x(<a>) + y(<measure>)`")), "{m:?}: {refused:?}");
    }
    // The offer, as a plot of its own, draws.
    let flat = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Cumulative));
    assert!(fatal(&flat).is_empty(), "{:?}", fatal(&flat));
    // Flat, the path is offered the line as before, with nothing about a space.
    let flat_path = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Path).transform(Transform::Cumulative));
    let refused = fatal(&flat_path);
    assert!(refused.len() == 1 && refused[0].contains("`line` sorts its rows along the axis \
        and draws the total: `line * cumulative + x(<a>) + y(<measure>)`.")
        && !refused[0].contains("not here"), "{refused:?}");
}

/// `proportion` and `cumulative` both read the measurement on a scale of their own,
/// and the running share that ends at 1 is `cumulative`'s own knob. A category axis a
/// total runs along is sorted by `order()` and the totals follow it (ruled
/// 2026-12-12); only `order(cumulative)` is refused, since the totals depend on the
/// order.
#[test]
fn cumulative_beside_a_division_or_sorted_by_its_own_totals_is_refused() {
    let spec = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Proportion).transform(Transform::Cumulative));
    let d = check(&spec, &data());
    assert!(d.iter().any(|d| d.is_fatal()
        && d.message.contains("`bar * count * cumulative` with its `share` set to true")
        && d.message.contains("drop `cumulative`: `bar * proportion`")), "{:?}", msgs(&d));
    let total = |order: &str| PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Cumulative))
        .order_desc(order);
    for sorted in ["continent", "count"] {
        let mut out = Vec::new();
        check_order(&mut out, &total(sorted), &data());
        assert!(out.is_empty(), "order({sorted}) on a running total's axis draws: {:?}", msgs(&out));
    }
    let mut out = Vec::new();
    check_order(&mut out, &total("cumulative"), &data());
    assert!(out.iter().any(|d| d.is_fatal()
        && d.message.contains("`order(cumulative)` would sort the categories of `continent` by the running totals")
        && d.message.contains("`order(count)` with `desc` set to true")), "{:?}", msgs(&out));
    // A layer that adds up a column it names is sent to sentences that draw with it:
    // no `count` before `cumulative`, and `sum` before `proportion`.
    let spec = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Cumulative).transform(Transform::Proportion));
    let d = check(&spec, &data());
    assert!(d.iter().any(|d| d.is_fatal()
        && d.message.contains("`line * cumulative * proportion`")
        && d.message.contains("write `line * cumulative` with its `share` set to true")
        && d.message.contains("drop `cumulative`: `line * sum * proportion`")), "{:?}", msgs(&d));
    // Under a running total, a group of one row is a step of one row, not a
    // summary that summarizes nothing: `count` over distinct numbers is the CDF.
    let spec = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Step).transform(Transform::Count).transform(Transform::Cumulative));
    let d = check(&spec, &data());
    assert!(d.iter().all(|d| !d.message.contains("every count is 1")), "{:?}", msgs(&d));
    // The written total is a column: `y(cumulative)` over a tally, and a label.
    let spec = PlotSpec::new().data("t").x("gdp").y("cumulative")
        .layer(Layer::new(Mark::Step).transform(Transform::Bin).transform(Transform::Cumulative));
    assert!(check(&spec, &data()).iter().all(|d| !d.is_fatal()), "{:?}", msgs(&check(&spec, &data())));
    let spec = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Text).transform(Transform::Bin).transform(Transform::Cumulative)
            .encode(Channel::Label, "cumulative"));
    assert!(check(&spec, &data()).iter().all(|d| !d.is_fatal()), "{:?}", msgs(&check(&spec, &data())));
}

/// `group`, `play` and `facet` split the table's rows, and `brush` selects them,
/// before any transform runs, so a name a transform writes is not there yet. It is
/// said so, never dropped (`play(count)` drew the plain plot) and never called a
/// misspelling (`facet(count)`, `brush(count)`).
#[test]
fn a_written_name_cannot_split_the_rows() {
    let counted = || PlotSpec::new().data("t").x("continent");
    for (spec, says) in [
        (counted().layer(Layer::new(Mark::Point).transform(Transform::Count)
            .encode(Channel::Play, "count")), "`play` cuts the table's rows into frames"),
        (counted().layer(Layer::new(Mark::Bar).transform(Transform::Count)
            .encode(Channel::Group, "count")), "`group` splits the table's rows into groups"),
        (counted().layer(Layer::new(Mark::Point).transform(Transform::Count))
            .facet_col("count"), "a facet splits the table's rows into panels"),
        (counted().layer(Layer::new(Mark::Bar).transform(Transform::Count))
            .brush(crate::ir::BrushDef::new("count")), "a brush selects the table's rows"),
    ] {
        let out = check(&spec, &data());
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("names the `count` that")
            && d.message.contains(says)), "{says}: {:?}", msgs(&out));
        assert!(!out.iter().any(|d| d.message.contains("Check the spelling")), "{:?}", msgs(&out));
    }
}

#[test]
fn a_packing_and_a_cube_are_two_spaces() {
    let spec = nest_base().z("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum));
    let out = check(&spec, &data());
    assert!(out.iter().any(|d| d.message.contains("asks for two")),
            "`nest()` with `z()` was accepted: {:?}", msgs(&out));
}

#[test]
fn clean_scatter_has_no_diagnostics() {
    let spec = base().layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).is_empty());
}

/// A transform that invents a position in the plane is not a height for the
/// cube. Each of these stood a bare `space()` in an empty cube and said nothing;
/// each is flat now, with the drawn-flat note, while the 3-D histogram and the
/// counted floor still project. Each is a plot that draws, since the note is not
/// given beside a refusal: the cluster tree is on the complete table.
#[test]
fn a_bare_space_is_flat_unless_a_tally_stands_on_z() {
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    for (spec, tables) in [
        // The zone names `y` by one of its sides: a `bounds` zone reads no other
        // continuous position, so `x(gdp)` here would be refused as unread.
        (PlotSpec::new().data("t").y("life").coord(cube())
            .layer(Layer::new(Mark::Zone).bounds("life", "value")), data()),
        (PlotSpec::new().data("t").x("gdp").coord(cube())
            .layer(Layer::new(Mark::Ribbon).bounds("life", "value")), data()),
        (tree_spec().coord(cube()), cluster_table()),
        (PlotSpec::new().data("t").x("gdp").coord(cube())
            .layer(Layer::new(Mark::Zone).partition(&["continent", "region"])), data()),
        (PlotSpec::new().data("t").coord(cube())
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), data()),
    ] {
        assert_eq!(space_of(&spec), SpaceKind::Flat, "{:?}", spec.layers[0].transforms);
        let d = check(&spec, &tables);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
            && x.message.contains("drawn flat") && x.message.contains("drop `space()`")
            && x.message.contains("to a mark that takes one")),
            "a bare space() over {:?} should be drawn flat, and said: {:?}",
            spec.layers[0].transforms, msgs(&d));
    }
    // Each way into the cube the note names draws.
    for spec in [
        base().z("value").layer(Layer::new(Mark::Point)),
        base().coord(cube()).layer(Layer::new(Mark::Bar).transform(Transform::Bin)),
        PlotSpec::new().data("t").x("continent").y("region").coord(cube())
            .layer(Layer::new(Mark::Bar).transform(Transform::Count)),
    ] {
        let d = check(&spec, &data());
        assert!(!d.iter().any(Diagnostic::is_fatal), "a direction is refused: {:?}", msgs(&d));
    }
    for spec in [
        PlotSpec::new().data("t").x("gdp").y("life").coord(cube())
            .layer(Layer::new(Mark::Bar).transform(Transform::Bin)),
        PlotSpec::new().data("t").x("continent").y("region").coord(cube())
            .layer(Layer::new(Mark::Bar).transform(Transform::Count)),
    ] {
        assert_eq!(space_of(&spec), SpaceKind::Space,
                   "a tally stands on z: {:?}", spec.layers[0].transforms);
    }
}

/// **An ask is pixels, and a page honors each one or refuses** (ruled
/// 2026-09-28). A page with no size of its own is as big as its plots ask,
/// the gaps included; a page stated at a size refuses plots it cannot hold
/// exactly; plots side by side share one height; and a plot that asked for
/// nothing is never left without room.
#[test]
fn an_ask_is_pixels_and_a_page_honors_it_or_refuses() {
    let tall = |h: f64| {
        let mut p = base().layer(Layer::new(Mark::Point));
        p.theme.height = Some(h);
        p
    };
    let free = base().layer(Layer::new(Mark::Point));
    let page = |arrange: crate::ir::Arrange, a: &PlotSpec, b: &PlotSpec, height: Option<f64>| {
        Figure::Page(crate::ir::PageSpec {
            arrange, cells: vec![a.clone().into(), b.clone().into()],
            theme: crate::ir::ThemeSpec { height, ..Default::default() },
        })
    };
    let said = |f: &Figure| msgs(&check_figure(f, &data())).join(" | ");
    let (below, beside) = (crate::ir::Arrange::Below, crate::ir::Arrange::Beside);

    // Two 300 px plots stacked: a 620 px page, no stretching and no refusal.
    let stacked = page(below.clone(), &tall(300.0), &tall(300.0), None);
    assert_eq!(stacked.ask(false), Some(620.0), "each ask plus the gap");
    assert!(said(&stacked).is_empty(), "{}", said(&stacked));
    // The same two on a page stated at 600: the gap is counted, and it cannot hold them.
    let stated = page(below.clone(), &tall(300.0), &tall(300.0), Some(600.0));
    assert!(said(&stated).contains("the 20px between them makes 620px; the arrangement has 600"),
        "{}", said(&stated));
    // Every plot asked, so the page is what to change; with one that did not,
    // the plots that asked are.
    assert!(said(&stated).contains("drop the arrangement's `theme(height = )`, or make a plot's smaller"),
        "{}", said(&stated));
    let over = page(below.clone(), &tall(700.0), &free, None);
    assert!(said(&over).contains("makes 720px; the arrangement has 600")
        && said(&over).contains("must leave room for the ones that do not"),
        "{}", said(&over));
    // A page stated larger than its plots, which all ask: it cannot be both sizes.
    let loose = page(below.clone(), &tall(100.0), &tall(100.0), Some(300.0));
    assert!(said(&loose).contains("and the arrangement states 300"), "{}", said(&loose));
    // A plot that asks for nothing is not left with no room at all.
    let squeezed = page(below.clone(), &tall(580.0), &free, None);
    assert!(said(&squeezed).contains("leaves no room for the plot that asks for no size"),
        "{}", said(&squeezed));
    // Side by side, one height: a plot's height is the page's, and two differ.
    let one = page(beside.clone(), &tall(100.0), &free, None);
    assert_eq!(one.ask(false), Some(100.0), "the page takes the one height asked");
    assert!(said(&one).is_empty(), "{}", said(&one));
    let two = page(beside.clone(), &tall(100.0), &tall(200.0), None);
    assert!(said(&two).contains("share one height, and 100px and 200px are asked for"),
        "{}", said(&two));
}

/// A shared axis lines up across a page, so a plot split into panels along it
/// and one that is not cannot share it: the histogram over a faceted scatter
/// spanned every panel and lined up with none. Both split the same way draw.
#[test]
fn a_page_refuses_a_shared_axis_split_into_panels_differently() {
    let page = |arrange: crate::ir::Arrange, a: &PlotSpec, b: &PlotSpec| {
        Figure::Page(crate::ir::PageSpec {
            arrange, cells: vec![a.clone().into(), b.clone().into()],
            theme: crate::ir::ThemeSpec::default(),
        })
    };
    let hist = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    let scatter = base().layer(Layer::new(Mark::Point));
    let faceted = scatter.clone().facet_col("continent");
    let d = check_figure(&page(crate::ir::Arrange::Below, &hist, &faceted), &data());
    let said = d.iter().find(|x| x.message.contains("split into panels differently"))
        .unwrap_or_else(|| panic!("no refusal: {:?}", msgs(&d)));
    assert_eq!(said.kind, DiagnosticKind::Illegal);
    assert!(said.message.contains("one is not split into panels, the other split into \
                                   panels by `continent`")
            && said.message.contains("`| facet(continent)` on each"), "{}", said.message);
    // Both split the same way line up one panel over each, and draw.
    let both = page(crate::ir::Arrange::Below, &hist.clone().facet_col("continent"), &faceted);
    assert!(!check_figure(&both, &data()).iter().any(|x| x.message.contains("differently")));
    // A plot beside a one-row facet shares `y` across one row, which lines up.
    let beside = page(crate::ir::Arrange::Beside, &faceted, &scatter);
    assert!(!check_figure(&beside, &data()).iter()
        .any(|x| x.message.contains("differently") && x.message.contains("the y axis")));
}

/// A column read two ways on a page is two axes, not a contradiction (ruled
/// 2026-10-08). Two plots reading `gdp` through different scales, or different
/// limits, were refused, because the page had merged them into one broken axis.
/// The page now shares only a column read the same way, so nothing is refused,
/// and the checks that ask about a shared axis (drawn or left out, split into
/// panels or not) are not asked of two plots that do not share one.
#[test]
fn a_page_reads_one_column_two_ways_without_refusing() {
    let page = |arrange: crate::ir::Arrange, a: &PlotSpec, b: &PlotSpec| {
        Figure::Page(crate::ir::PageSpec {
            arrange, cells: vec![a.clone().into(), b.clone().into()],
            theme: crate::ir::ThemeSpec::default(),
        })
    };
    let point = || Layer::new(Mark::Point);
    let lin = base().layer(point());
    let log = PlotSpec::new().data("t").x_scaled("gdp", ScaleType::Log).y("life").layer(point());
    let ylog = PlotSpec::new().data("t").x("value").y_scaled("life", ScaleType::Log).layer(point());
    let lim = PlotSpec::new().data("t").x_limited("gdp", Some(0.0), Some(2.0)).y("life").layer(point());
    for (arrange, a, b) in [
        (crate::ir::Arrange::Below, &lin, &log),
        (crate::ir::Arrange::Beside, &log, &lin),
        (crate::ir::Arrange::Beside, &ylog, &lin),
        (crate::ir::Arrange::Below, &lim, &lin),
    ] {
        let d = check_figure(&page(arrange.clone(), a, b), &data());
        assert!(!d.iter().any(Diagnostic::is_fatal), "{arrange:?}: {:?}", msgs(&d));
    }
    // Leaving out an axis the other plot draws is a contradiction only when
    // the two share it: read two ways, each plot draws or omits its own.
    let mut quiet_log = log.clone();
    quiet_log.x = quiet_log.x.map(|d| d.with_axis(false));
    let mut drawn_lin = lin.clone();
    drawn_lin.x = drawn_lin.x.map(|d| d.with_axis(true));
    let d = check_figure(&page(crate::ir::Arrange::Below, &quiet_log, &drawn_lin), &data());
    assert!(!d.iter().any(Diagnostic::is_fatal), "two axes, two answers: {:?}", msgs(&d));
    let shared = check_figure(&page(crate::ir::Arrange::Below, &quiet_log, &{
        let mut l = log.clone(); l.x = l.x.map(|d| d.with_axis(true)); l
    }), &data());
    assert!(shared.iter().any(Diagnostic::is_fatal),
            "one shared axis still cannot be both drawn and left out: {:?}", msgs(&shared));
}

/// A smoothed point in the cube lost its third position and drew an empty cube,
/// in silence. It is refused as every smooth in the cube is, and pointed at the
/// point's own floor summary, one dot per cell (since 2026-11-29).
#[test]
fn a_smoothed_point_in_the_cube_is_refused_toward_the_plane() {
    let d = check(&base().z("value")
        .layer(Layer::new(Mark::Point).transform(Transform::Smooth)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`point * smooth` fits a curve")
        && x.message.contains("`point * bin * mean + x(<a>) + y(<b>) + z(<column>) + space()`")),
        "point * smooth with z: {:?}", msgs(&d));
    let flat = check(&base().layer(Layer::new(Mark::Point).transform(Transform::Smooth)), &data());
    assert!(!flat.iter().any(Diagnostic::is_fatal), "flat point * smooth: {:?}", msgs(&flat));
    // A band on a point is refused for being a span, and not again for the cube.
    let band = check(&base().z("value")
        .layer(Layer::new(Mark::Point).transform(Transform::SmoothBand)), &data());
    assert!(band.iter().any(|x| x.message.contains("not a span"))
            && !band.iter().any(|x| x.message.contains("fits a curve of one column")),
            "point * smooth_band with z is refused as a span, once: {:?}", msgs(&band));
}

/// Law 7's second half: positions with no mark are refused, as a mark with no
/// positions always was. Each direction is read from the positions named, and
/// each is a sentence the engine draws, which the last loop proves.
#[test]
fn a_plot_with_no_mark_is_refused_and_told_which_mark_to_add() {
    let refused = |spec: PlotSpec, wanted: &str| {
        let out = check(&spec, &data());
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                    && d.message.contains("no mark") && d.message.contains(wanted)),
                "wanted a refusal naming {wanted:?}: {:?}", msgs(&out));
    };
    refused(PlotSpec::new().data("t"), "such as `point` with an `x` and a `y`");
    refused(PlotSpec::new().data("t").title("Nothing"), "such as `point`");
    refused(PlotSpec::new().data("t").channel(Channel::Color, "continent"), "such as `point`");
    refused(PlotSpec::new().data("t").x("gdp"), "`bar * bin` shows how the values of `gdp`");
    refused(PlotSpec::new().data("t").y("continent"),
            "`bar * count` counts the rows for each value of `continent`");
    refused(base(), "`x` names `gdp` and `y` names `life`, but no mark draws them");
    refused(base().z("value"), "`point` draws a dot for each row");
    refused(PlotSpec::new().data("t").z("value"), "and the `x` and `y` it needs");

    // Every direction given above draws.
    for spec in [
        base().layer(Layer::new(Mark::Point)),
        base().z("value").layer(Layer::new(Mark::Point)),
        PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Bar).transform(Transform::Bin)),
        PlotSpec::new().data("t").y("continent")
            .layer(Layer::new(Mark::Bar).transform(Transform::Count)),
    ] {
        let out = check(&spec, &data());
        assert!(!out.iter().any(Diagnostic::is_fatal), "a direction is refused: {:?}", msgs(&out));
    }
}

/// An axis holds one kind of value. Two tables that gave one position column
/// two kinds drew the numbers as categories' places, counting from 0 and off
/// the plot, with nothing said; dates read against numbers the same way.
#[test]
fn layers_that_disagree_about_an_axis_kind_are_refused() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([
        ("cats".to_string(), DataFrame::new().with_str("g", s(&["a", "b", "c"]))
            .with_float("v", vec![1.0, 2.0, 3.0])),
        ("nums".to_string(), DataFrame::new().with_float("g", vec![10.0])
            .with_float("v", vec![2.0]).with_str("t", s(&["ten"]))),
        ("pts".to_string(), DataFrame::new().with_float("g", vec![1.0, 2.0, 3.0])
            .with_float("v", vec![1.0, 2.0, 3.0])),
        ("lab".to_string(), DataFrame::new().with_str("g", s(&["b"]))
            .with_float("v", vec![2.0]).with_str("t", s(&["bee"]))),
        ("days".to_string(), DataFrame::new()
            .with_time("g", vec![0.0, 86_400.0], crate::time::TimeUnit::Day)
            .with_float("v", vec![1.0, 2.0])),
    ]);
    let refused = |spec: PlotSpec, wanted: &[&str]| {
        let out = check(&spec, &tables);
        let d = out.iter().find(|d| d.message.contains("axis is read two ways"))
            .unwrap_or_else(|| panic!("no refusal: {:?}", msgs(&out)));
        assert_eq!(d.kind, DiagnosticKind::Illegal);
        for w in wanted {
            assert!(d.message.contains(w), "wanted {w:?} in {}", d.message);
        }
    };
    // Bars over text, and a label placed at a number.
    refused(PlotSpec::new().data("cats").x("g").y("v")
                .layer(Layer::new(Mark::Bar))
                .layer(Layer::new(Mark::Text).data("nums").encode(Channel::Label, "t")),
            &["the `x` axis", "`g` holds text in `cats` (read by `bar`)",
              "`g` holds numbers in `nums` (read by `text`)"]);
    // The reverse, which sent every point off the canvas.
    refused(PlotSpec::new().data("pts").x("g").y("v")
                .layer(Layer::new(Mark::Point))
                .layer(Layer::new(Mark::Text).data("lab").encode(Channel::Label, "t")),
            &["`g` holds numbers in `pts`", "`g` holds text in `lab`"]);
    // A date read against a plain number.
    refused(PlotSpec::new().data("days").x("g").y("v")
                .layer(Layer::new(Mark::Line))
                .layer(Layer::new(Mark::Point).data("pts")),
            &["`g` holds dates in `days`", "`g` holds numbers in `pts`"]);
    // One kind in every table is one axis, and draws.
    let one_kind = PlotSpec::new().data("cats").x("g").y("v")
        .layer(Layer::new(Mark::Bar))
        .layer(Layer::new(Mark::Text).data("lab").encode(Channel::Label, "t"));
    let out = check(&one_kind, &tables);
    assert!(!out.iter().any(|d| d.message.contains("axis is read")), "{:?}", msgs(&out));
}

/// **Each column on a legend channel draws a legend of its own** (ruled
/// 2026-12-12). Until then a plot drew one legend for a channel, and a second
/// column on it was refused (ruled 2026-09-27); every sentence that refusal named
/// now draws. One column name holding two kinds in two tables is still refused:
/// it would title two legends that read it two ways.
#[test]
fn each_column_on_a_legend_channel_draws_a_legend_of_its_own() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([
        ("t".to_string(), DataFrame::new()
            .with_float("year", vec![2000.0, 2001.0, 2000.0, 2001.0])
            .with_float("life", vec![60.0, 61.0, 70.0, 71.0])
            .with_str("country", s(&["A", "A", "B", "B"]))
            .with_str("continent", s(&["Asia", "Asia", "Asia", "Asia"]))),
        ("u".to_string(), DataFrame::new()
            .with_float("year", vec![2000.0, 2001.0])
            .with_float("life", vec![60.0, 61.0])
            .with_float("country", vec![1.0, 2.0])),
    ]);
    let base = || PlotSpec::new().data("t").x("year").y("life");
    let fatal = |spec: &PlotSpec| check(spec, &tables).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    for drawn in [
        // Two columns of categories.
        base().layer(Layer::new(Mark::Point).encode(Channel::Color, "country"))
              .layer(Layer::new(Mark::Line).encode(Channel::Color, "continent")),
        // A column of numbers beside one of categories.
        base().layer(Layer::new(Mark::Line).encode(Channel::Color, "country"))
              .layer(Layer::new(Mark::Point).encode(Channel::Color, "year")),
        // A heatmap's ramp under colored points.
        base().layer(Layer::new(Mark::Zone).transform(Transform::Bin))
              .layer(Layer::new(Mark::Point).encode(Channel::Color, "country")),
        // A sibling channel, by Law 2.
        base().layer(Layer::new(Mark::Point).encode(Channel::Size, "life"))
              .layer(Layer::new(Mark::Point).encode(Channel::Size, "year")),
    ] {
        assert!(fatal(&drawn).is_empty(), "{:?}", fatal(&drawn));
    }
    // One name, two kinds: text in `t`, numbers in `u`.
    let said = fatal(&base()
        .layer(Layer::new(Mark::Point).encode(Channel::Color, "country"))
        .layer(Layer::new(Mark::Line).data("u").encode(Channel::Color, "country")))
        .join(" ");
    for w in ["`color(country)` reads `country` as text in `t` (on `point`) and as numbers \
               in `u` (on `line`)", "Give `country` one kind in every table"] {
        assert!(said.contains(w), "wanted {w:?} in {said}");
    }
}

/// **Two layers that read one number column through one legend channel state its
/// scale alike** (ruled 2026-12-10): the column is fitted over both under one key,
/// so `limits`, `scale` and `reverse` written on one binding and not the other ask
/// for a second scale the legend cannot show.
#[test]
fn two_bindings_of_one_legend_column_state_one_scale() {
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("year", vec![2000.0, 2001.0])
            .with_float("life", vec![60.0, 71.0])
            .with_str("country", vec!["A".into(), "B".into()]),
    )]);
    let refusal = |a: ChannelDef, b: ChannelDef, ch: Channel| {
        let (mut one, mut two) = (Layer::new(Mark::Point), Layer::new(Mark::Line));
        one.encodings.insert(ch.clone(), a);
        two.encodings.insert(ch, b);
        let spec = PlotSpec::new().data("t").x("year").y("life").layer(one).layer(two);
        check(&spec, &tables).into_iter().find(|d| d.message.contains("is read on one scale"))
    };
    let plain = || ChannelDef::field("life");
    let mut limited = plain();
    limited.limits = Some([Some(0.0), Some(100.0)]);
    let d = refusal(limited.clone(), plain(), Channel::Color).expect("limits on one binding only");
    assert_eq!(d.kind, DiagnosticKind::Illegal);
    for w in ["`color(life, limits = …)` on the `point`", "`color(life)` on the `line`",
              "the same `limits`, or leave it out of both"] {
        assert!(d.message.contains(w), "wanted {w:?} in {}", d.message);
    }
    let mut reversed = plain();
    reversed.reverse = Some(true);
    let d = refusal(plain(), reversed, Channel::Size).expect("reverse on one binding only");
    assert!(d.message.contains("`size(life)` is read by one legend"), "{}", d.message);
    assert!(d.message.contains("the same `reverse`"), "{}", d.message);
    // The same scale stated twice, or none, draws.
    assert!(refusal(limited.clone(), limited, Channel::Color).is_none());
    assert!(refusal(plain(), plain(), Channel::Opacity).is_none());
    // A column of categories has no range to state.
    let mut listed = ChannelDef::field("country");
    listed.limits = Some([Some(0.0), Some(1.0)]);
    assert!(refusal(listed, ChannelDef::field("country"), Channel::Color).is_none());
}

// -- the area mark ------------------------------------------------------

#[test]
fn a_plain_area_is_legal() {
    let spec = base().layer(Layer::new(Mark::Area));
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn an_area_splits_by_a_category_the_way_a_line_does() {
    // Wilkinson 8.1.5: a categorical variable on an aesthetic splits the
    // graphic. Whatever `line` answers here, `area` must answer too.
    let spec = base().layer(Layer::new(Mark::Area).encode(Channel::Color, "continent"));
    // Legal — it draws. (It also warns that the regions overlap; that is
    // `a_split_area_says_the_regions_will_overlap`, and an Assumption is
    // guidance, not a refusal.)
    assert!(check(&spec, &data()).iter().all(|d| !d.is_fatal()));
    // A *category* splits both marks alike, which is the claim above.
    // They part on the other reading of `color`, and the split is stated in
    // `a_region_refuses_the_measured_color_a_stroke_takes`: a stroke has a
    // length for a measure to vary along, a region has an interior.
    for m in [Mark::Area, Mark::Line] {
        let r = rule_for(&m, &Channel::Color);
        assert!(r.renders.is_some(), "{m:?} draws a split");
        assert!(matches!(r.accepts, VarType::Discrete | VarType::Either),
                "{m:?} takes a category on color, got {:?}", r.accepts);
    }
}

#[test]
fn a_region_refuses_the_measured_color_a_stroke_takes() {
    // Where the stroke marks and the region marks part, and why. A stroke has
    // a *length*, so a measure can vary along it and `color` reads off the
    // piece you are looking at. A region has an *interior*: coloring it by a
    // measure is a gradient fill, a different visual and a much larger job
    // than segmenting a stroke. So this is a boundary with a reason behind
    // it, not the leftover of the old discrete-only rule.
    for m in [Mark::Area, Mark::Ribbon] {
        let spec = base().layer(Layer::new(m.clone()).encode(Channel::Color, "gdp"));
        assert!(
            kinds(&check(&spec, &data())).contains(&DiagnosticKind::Illegal),
            "{m:?} should refuse a measured color"
        );
    }
}

#[test]
fn an_area_takes_opacity_as_a_setting_and_refuses_it_as_a_channel() {
    // One region, one fill. A row here is a vertex of the boundary, not a
    // region of its own, so there is nothing for a per-row opacity to vary
    // across — `line`'s reasoning, one dimension up.
    let mapped = base().layer(Layer::new(Mark::Area).encode(Channel::Opacity, "gdp"));
    assert!(kinds(&check(&mapped, &data())).contains(&DiagnosticKind::Illegal));

    let set = base().layer(Layer::new(Mark::Area).style_opacity(0.4));
    assert!(check(&set, &data()).is_empty(), "{:?}", check(&set, &data()));
}

#[test]
fn an_area_has_no_size_to_set_where_a_line_does() {
    // The one place `area` and `line` diverge, and it is not an exception
    // but a consequence: a stroke's width is free, an area's extent is
    // pinned by x, y and the baseline. Wilkinson ch. 10 — "size for area is
    // a data attribute, not an arbitrary value we may change".
    assert!(rule_for(&Mark::Line, &Channel::Size).settable);
    assert!(!rule_for(&Mark::Area, &Channel::Size).settable);

    let spec = base().layer(Layer::new(Mark::Area).style_size(6.0));
    assert!(
        !check(&spec, &data()).is_empty(),
        "setting a size on an area should be refused"
    );
}

#[test]
fn step_is_the_line_family_so_it_shares_lines_rules() {
    // `step` differs from `line` only in the renderer (right angles, not
    // slants), so every legality verdict must match — anything else would be
    // a per-mark exception the No Exceptions law forbids.
    for ch in [Channel::X, Channel::Y, Channel::Color, Channel::Group,
               Channel::Size, Channel::Opacity, Channel::Shape, Channel::Pattern, Channel::Label] {
        let (line, step) = (rule_for(&Mark::Line, &ch), rule_for(&Mark::Step, &ch));
        assert_eq!(line.obligation, step.obligation, "obligation mismatch on {ch:?}");
        assert_eq!(line.settable, step.settable, "settable mismatch on {ch:?}");
        assert_eq!(line.renders.is_some(), step.renders.is_some(), "renders mismatch on {ch:?}");
        // `accepts` too, which this test used to leave unchecked — and it is
        // the field a widening moves. `color` going `Discrete` → `Either` on
        // `line` alone would have been exactly the per-mark exception the
        // test exists to catch, and it would have passed.
        assert_eq!(line.accepts, step.accepts, "accepts mismatch on {ch:?}");
    }
    // And it draws — never refused as unbuilt like `surface`.
    let spec = base().layer(Layer::new(Mark::Step));
    assert!(check(&spec, &data()).is_empty(), "a plain step should be legal: {:?}", check(&spec, &data()));
}

#[test]
fn a_bar_takes_a_border_and_other_marks_refuse_it() {
    // `style(border_color =, border_size =)` is the outline of a filled mark.
    // A bar takes it; a stroke mark (line/step) and an area refuse with
    // direction rather than draw nothing; a bad color is Illegal.
    let ok = base().layer(Layer::new(Mark::Bar).style_border("white", 1.5));
    assert!(check(&ok, &data()).is_empty(), "a bar takes a border: {:?}", check(&ok, &data()));

    for m in [Mark::Line, Mark::Step, Mark::Area] {
        let spec = base().layer(Layer::new(m.clone()).style_border("black", 1.0));
        let d = check(&spec, &data());
        assert!(!d.is_empty(), "{m:?} must refuse a border with direction");
    }

    let bad = base().layer(Layer::new(Mark::Bar).style_border("borgundy", 1.0));
    assert_eq!(kinds(&check(&bad, &data())), vec![DiagnosticKind::Illegal],
        "a bad border color is Illegal");

    // `border_size = 0` means "no border" and is legal — a bar with a fill and
    // no outline; a negative width is not.
    let zero = base().layer(Layer::new(Mark::Bar).style_border("white", 0.0));
    assert!(check(&zero, &data()).is_empty(), "border_size = 0 is legal (no border): {:?}", check(&zero, &data()));
    let neg = base().layer(Layer::new(Mark::Bar).style_border("white", -1.0));
    assert_eq!(kinds(&check(&neg, &data())), vec![DiagnosticKind::Illegal],
        "a negative border width is refused");
}

#[test]
fn a_border_on_a_cross_is_refused_and_a_crossed_category_is_named() {
    // A cross is two strokes with no fill. Set on every point, the border drew
    // nothing and the plot was byte for byte the one without it, silently.
    let crossed = |w: f64| {
        let mut l = Layer::new(Mark::Point).style_border("red", w);
        l.style.shape = Some("cross".into());
        check(&base().layer(l), &data())
    };
    let d = crossed(2.0);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("`style(shape = \"circle\")`"), "{}", d[0].message);
    assert!(crossed(0.0).is_empty(), "a size of 0 asks for no border: {:?}", msgs(&crossed(0.0)));
    let mut circle = Layer::new(Mark::Point).style_border("red", 2.0);
    circle.style.shape = Some("circle".into());
    assert!(check(&base().layer(circle), &data()).is_empty());

    // Mapped, the fifth category draws as a cross and loses its border while the
    // rest keep theirs: legal, and said, naming the category.
    let five = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0, 5.0])
        .with_float("life", vec![4.0, 5.0, 6.0, 7.0, 8.0])
        .with_str("continent", ["Asia", "Europe", "Africa", "Americas", "Oceania"]
            .map(String::from).to_vec()))]);
    let mapped = base().layer(Layer::new(Mark::Point)
        .encode(Channel::Shape, "continent").style_border("red", 2.0));
    let d = check(&mapped, &five);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains("draws `Oceania` as a `cross`")), "{:?}", msgs(&d));
    assert!(d.iter().all(|x| !x.is_fatal()), "{:?}", msgs(&d));
    // Four categories draw no cross, and say nothing.
    let four = base().layer(Layer::new(Mark::Point)
        .encode(Channel::Shape, "continent").style_border("red", 2.0));
    assert!(check(&four, &data()).iter().all(|x| !x.message.contains("cross")));
}

#[test]
fn a_split_area_says_the_regions_will_overlap() {
    // An Assumption, not a refusal: the picture is legal, but "overlay"
    // rather than "stack" is a choice the engine made, and §12 only lets a
    // default stay silent when there is one sensible value.
    let spec = base().layer(Layer::new(Mark::Area).encode(Channel::Color, "continent"));
    let d = check(&spec, &two_per_continent());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Assumption]);
    assert!(!d[0].is_fatal(), "an overlap must never block the render");
    assert!(d[0].message.contains("opacity"), "{}", d[0].message);
}

#[test]
fn a_set_opacity_answers_the_overlap_question() {
    // The caller has already thought about it; saying so again is noise.
    let spec = base().layer(
        Layer::new(Mark::Area).encode(Channel::Color, "continent").style_opacity(0.5),
    );
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn one_region_cannot_overlap_anything() {
    let spec = base().layer(Layer::new(Mark::Area));
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn a_refusal_about_an_area_reads_as_english() {
    // Three templates hardcoded "a {mark}", which was invisible until a
    // mark began with a vowel. `area` is the first, and it made the
    // diagnostics read "a area has no size to set".
    let refusals = [
        check(
            &base().layer(Layer::new(Mark::Area).style_size(4.0)),
            &data(),
        ),
        check(
            &base().layer(Layer::new(Mark::Area).encode(Channel::Shape, "continent")),
            &data(),
        ),
        check(
            &PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Area)),
            &data(),
        ),
    ];
    for d in refusals.iter().flatten() {
        assert!(
            !d.message.contains("a area"),
            "ungrammatical refusal: {}", d.message
        );
    }
    // And the article really is being chosen, not just absent.
    let d = check(&base().layer(Layer::new(Mark::Area).style_size(4.0)), &data());
    assert!(d[0].message.contains("an area"), "{}", d[0].message);
}

// -- marks this engine cannot draw *here* --------------------------------

#[test]
fn a_mark_that_cannot_draw_is_refused_before_it_renders_nothing() {
    // The bug this closes: `area` passed the check and drew an empty panel
    // with exit 0 and no diagnostic. The per-channel `renders: None` arm
    // could not catch it — x and y are plot-scoped, so a layer carrying no
    // encodings of its own was never asked a single question.
    //
    // **The list of marks with no renderer is now empty**, `surface` having been
    // the last (2026-07-26), so it is asserted empty rather than looped over: a
    // green run has to mean *nothing in the kernel is unbuilt*, not *the loop
    // found nothing to check*, and a vacuous loop cannot tell the two apart.
    assert!(
        ALL_MARKS.iter().all(is_drawable),
        "a mark with no renderer is back — loop over it here and give it direction"
    );

    // The live form of the same failure is one space over rather than gone: a
    // `surface` draws in the cube and nowhere else, so a flat one would render an
    // empty panel exactly as `area` did. It is refused as **Illegal** and not
    // `Unsupported`, and the difference is the point — a flat sheet is not an
    // unbuilt feature, it is an incomplete syllable (Law 7), the same kind
    // `interval` gets with no range transform.
    let spec = base().layer(Layer::new(Mark::Surface));
    let diags = check(&spec, &data());
    assert_eq!(
        diags.len(), 1,
        "a flat surface should give exactly one diagnostic, got {diags:?}"
    );
    assert_eq!(diags[0].kind, DiagnosticKind::Illegal);
    assert!(
        diags[0].message.contains(mark_name(&Mark::Surface)),
        "the message must name the mark: {}", diags[0].message
    );
}

#[test]
fn a_flat_surface_is_given_both_routes_into_the_cube_and_the_flat_alternative() {
    // Law 5. Every refusal says what to do instead — and this one has three things
    // to say, because "needs `z()`" would be true and useless to a reader who
    // wanted a sheet in the plane.
    let spec = base().layer(Layer::new(Mark::Surface));
    let msg = &check(&spec, &data())[0].message;
    assert!(msg.contains("z("), "bind the height: {msg}");
    assert!(msg.contains("space()"), "or synthesize it under space(): {msg}");
    assert!(msg.contains("`zone`"), "the field in the plane is a zone's: {msg}");
}

/// A grid table and the 3-D spec that draws it as a sheet — the fixture the
/// surface checks need, since `data()`'s three rows are a line and not a mesh.
fn grid_data(nx: usize, ny: usize) -> HashMap<String, DataFrame> {
    let (mut xs, mut ys, mut hs) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..ny {
        for i in 0..nx {
            xs.push(i as f64);
            ys.push(j as f64);
            hs.push((i * j) as f64);
        }
    }
    HashMap::from([(
        "t".to_string(),
        DataFrame::new().with_float("x", xs).with_float("y", ys).with_float("h", hs),
    )])
}

fn grid_spec() -> PlotSpec {
    PlotSpec::new().data("t").x("x").y("y").z("h")
}

/// **A surface crossing stated twice is refused, not drawn as its later row.** The
/// lattice keeps one row per crossing, so two sheets over one ground drew the second
/// and dropped the first without a word. The refusal names the text column that
/// separates them into sheets, and the cut floor that averages them; with that
/// `group`, the same table draws.
#[test]
fn a_surface_crossing_stated_twice_is_refused_toward_the_sheets_or_the_cells() {
    let (mut x, mut y, mut h, mut sheet) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (name, lift) in [("low", 0.0), ("high", 3.0)] {
        for i in 0..3 {
            for j in 0..3 {
                x.push(i as f64);
                y.push(j as f64);
                h.push(i as f64 + j as f64 + lift);
                sheet.push(name.to_string());
            }
        }
    }
    let df = DataFrame::new().with_float("x", x).with_float("y", y).with_float("h", h)
        .with_str("sheet", sheet);
    let data = HashMap::from([("t".to_string(), df)]);
    let d = check(&grid_spec().layer(Layer::new(Mark::Surface)), &data);
    let m = msgs(&d).join("\n");
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal)
        && m.contains("found 9 rows at a (`x`, `y`) crossing that another row already holds")
        && m.contains("`group(sheet)` draws one for each `sheet`")
        && m.contains("`surface * bin * mean`"), "{m}");
    let d = check(&grid_spec().layer(Layer::new(Mark::Surface).encode(Channel::Group, "sheet")), &data);
    assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
    // A played table states each crossing once per frame, and frames are drawn
    // apart, so that is not a collision: `play.qmd`'s ripples was refused by the
    // first form of this check, which read every frame as one sheet.
    let d = check(&grid_spec().layer(Layer::new(Mark::Surface).encode(Channel::Play, "sheet")), &data);
    assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
}

/// **A ribbon of one-row bands is refused: it would draw nothing.** Each band runs
/// from a value to itself, and the panel came out empty under its legend, with an
/// Assumption ending "Drawn as asked". The refusal names the split to leave out
/// when leaving it out gives the bands rows to span. An `interval` still draws a
/// one-row span, its caps meeting, so it keeps the note.
#[test]
fn a_ribbon_whose_every_band_is_one_row_is_refused() {
    let data = two_per_continent();
    let base_r = || PlotSpec::new().data("t").x("gdp").y("life");
    let d = check(&base_r().layer(Layer::new(Mark::Ribbon).transform(Transform::Range)
        .encode(Channel::Color, "continent")), &data);
    let m = msgs(&d).join("\n");
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal)
        && m.contains("the ribbon would draw nothing")
        && m.contains("Leave out `color(continent)` to draw the spread across them"), "{m}");
    let d = check(&base_r().layer(Layer::new(Mark::Interval).transform(Transform::Range)
        .encode(Channel::Color, "continent")), &data);
    assert!(!d.iter().any(Diagnostic::is_fatal)
        && msgs(&d).iter().any(|x| x.contains("Drawn as asked")), "{:?}", msgs(&d));
    let d = check(&base_r().layer(Layer::new(Mark::Ribbon).transform(Transform::Range)), &data);
    assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
}

#[test]
fn surface_takes_the_three_floor_transforms_and_the_six_that_reduce_into_them() {
    // **A surface needs a floor whose cells tile without gaps, and two transforms
    // give it one** — `density` as nodes to interpolate between, `bin` as cells to
    // lay lids on. The six reductions ride `bin`, exactly as they ride it on a 3-D
    // `bar` (Law 2). Pinned across the whole row rather than sampled, so a later
    // transform cannot quietly join one.
    for t in USER_TRANSFORMS {
        let expect = match t {
            // `contour` terraces a grid the table measured (spec §5, ruled 2026-12-10).
            Transform::Density | Transform::Bin | Transform::Contour => TransformLegality::Combines,
            Transform::Sum | Transform::Mean | Transform::Median
            | Transform::Max | Transform::Min | Transform::Quantile => TransformLegality::Combines,
            _ => TransformLegality::None,
        };
        assert_eq!(mark_takes_transform(&Mark::Surface, &t), expect,
            "the grid is wrong for surface * {}", transform_name(&t));
    }
    // And what is refused still says which sentence to write instead. `smooth` is
    // the one worth checking: it is refused for a reason a cell cannot fix, so the
    // message has to name the two floors that do tile rather than apologize.
    let spec = grid_spec().layer(Layer::new(Mark::Surface).transform(Transform::Smooth));
    let msg = msgs(&check(&spec, &grid_data(4, 4))).join(" ");
    assert!(msg.contains("surface * bin"), "toward the terraced sheet: {msg}");
    assert!(msg.contains("surface * density"), "or the estimated field: {msg}");
}

#[test]
fn a_cut_floor_is_a_surface_floor_and_a_slotted_one_is_still_not() {
    // The ruling this feature turned on (spec §15). `bin` cuts adjacent cells, so
    // the lids tile into a stepped sheet and the sentence draws; a category owns a
    // *slot* that leaves air, so lids would float apart and there is no sheet.
    let cut = grid_spec()
        .layer(Layer::new(Mark::Surface).transform(Transform::Bin).transform(Transform::Mean));
    assert!(check(&cut, &grid_data(4, 4)).is_empty(),
        "a cut floor tiles: {:?}", msgs(&check(&cut, &grid_data(4, 4))));

    // A category on either position, still refused: the bare `surface * mean` this
    // rule always turned down, for the reason it always gave.
    let df = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("g", vec!["a".into(), "a".into(), "b".into(), "b".into()])
            .with_float("y", vec![0.0, 1.0, 0.0, 1.0])
            .with_float("h", vec![1.0, 2.0, 3.0, 4.0]),
    )]);
    let slotted = PlotSpec::new().data("t").x("g").y("y").z("h")
        .layer(Layer::new(Mark::Surface).transform(Transform::Mean));
    let msg = msgs(&check(&slotted, &df)).join(" ");
    assert!(!msg.is_empty(), "a slotted floor is not a sheet");
}

#[test]
fn a_scatter_cannot_be_a_surface_and_is_told_which_two_sentences_can() {
    // The empty panel this project refuses above all others, arriving as geometry:
    // *n* points in general position describe an *n*×*n* lattice with *n* nodes in
    // it and not one complete block of four. Fatal on that condition exactly —
    // there is no fraction to tune.
    let scatter = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("x", vec![0.11, 0.42, 0.77, 0.93, 0.28])
            .with_float("y", vec![0.51, 0.13, 0.88, 0.34, 0.67])
            .with_float("h", vec![1.0, 2.0, 3.0, 4.0, 5.0]),
    )]);
    let spec = grid_spec().layer(Layer::new(Mark::Surface));
    let d = check(&spec, &scatter);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("`point`"), "for a cloud: {}", d[0].message);
    assert!(d[0].message.contains("surface * density"), "to estimate: {}", d[0].message);

    // The same scatter *with* the transform is the sentence the refusal advises,
    // so it must be clean — the check asks about the reader's mesh, never about one
    // a transform is going to make. Getting this wrong refused `surface * density`
    // as a scatter, quoting the sentence that had just been written.
    let estimated = PlotSpec::new().data("t").x("x").y("y")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Surface).transform(Transform::Density));
    assert!(check(&estimated, &scatter).is_empty(), "{:?}", msgs(&check(&estimated, &scatter)));
}

#[test]
fn a_layer_may_name_its_own_measurement_on_color_whichever_channel_carries_it() {
    // **One transform, one behavior, on every mark that can draw it** (Law 2).
    // `density` publishes its estimate under the name `density`, and a reader may
    // say that name out loud on `color`. That worked on a `zone`, which measures
    // *by* color, and was refused on a `surface`, which measures up along `z` — so
    // the exemption was keyed on the mark's measure channel rather than on the
    // column, and the same sentence was legal under one mark and a misspelling
    // under another. The refusal also sent the reader after a typo that was not
    // there, which is the one thing §12 says a message must never do.
    let scatter = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("x", vec![0.11, 0.42, 0.77, 0.93, 0.28])
            .with_float("y", vec![0.51, 0.13, 0.88, 0.34, 0.67]),
    )]);
    let sheet = |color: &str| {
        PlotSpec::new().data("t").x("x").y("y")
            .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
            .layer(
                Layer::new(Mark::Surface)
                    .transform(Transform::Density)
                    .encode(Channel::Color, color),
            )
    };
    let d = check(&sheet("density"), &scatter);
    assert!(d.is_empty(), "the sheet may be ramped by its own estimate: {:?}", msgs(&d));

    // **Named, not blanket.** The exemption is for this layer's measurement alone,
    // so a misspelling of it — and any other absent column — still lands where it
    // did. Without this the check would wave every color binding through on any
    // mark that measures something, which is a wider hole than the one it closes.
    for wrong in ["denstiy", "nosuchcolumn"] {
        let d = check(&sheet(wrong), &scatter);
        assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{wrong}: {:?}", msgs(&d));
        assert!(d[0].message.contains("not in the data"), "{wrong}: {}", d[0].message);
    }

    // And the flat readings are untouched — the half that always worked, pinned so
    // widening the question cannot narrow it.
    let flat = PlotSpec::new().data("t").x("x").y("y").layer(
        Layer::new(Mark::Zone).transform(Transform::Density).encode(Channel::Color, "density"),
    );
    assert!(check(&flat, &scatter).is_empty(), "{:?}", msgs(&check(&flat, &scatter)));
}

#[test]
fn a_mark_whose_color_cannot_hold_a_number_says_so_rather_than_blaming_the_spelling() {
    // The other side of the exemption, and the reason it is gated rather than
    // general. An `area` is one region, and its color takes categories only, so
    // `color(density)` over its own estimate must stay refused: waving it through
    // would hand the renderer a binding it drops in silence, and a silently ignored
    // binding is the silent letter this grammar is built against. What it must not
    // do is call a correctly spelled word a typo. (A 3-D `bar` was this test's mark
    // until 2026-12-03, when a bar's color, flat or in the cube, took numbers: one
    // color per column. It is now the accepted half below.)
    let curve = PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Area).transform(Transform::Density)
            .encode(Channel::Color, "density"));
    let d = check(&curve, &data());
    assert!(d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    assert!(d.iter().all(|x| !x.message.contains("spelling")), "spelled right: {:?}", msgs(&d));
    assert!(d.iter().any(|x| x.message.contains("categorical")), "say what color needs: {:?}",
            msgs(&d));
    let df = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("x", vec![0.1, 0.4, 0.7, 0.9])
            .with_float("y", vec![0.5, 0.1, 0.8, 0.3]),
    )]);
    let spec = PlotSpec::new().data("t").x("x").y("y")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(
            Layer::new(Mark::Bar)
                .transform(Transform::Bin)
                .encode(Channel::Color, "count"),
        );
    let d = check(&spec, &df);
    assert!(d.iter().all(|x| !x.is_fatal()), "a column takes its count's color: {:?}", msgs(&d));
}

#[test]
fn a_grid_with_a_gap_draws_and_counts_the_crossings_it_is_missing() {
    // Legitimate and reported: a response surface can be missing a cell, so
    // refusing it would be taste enforced as legality (Law 8) — but a mesh silently
    // full of holes is how a lattice recovered from rounded coordinates would look
    // like one with a designed opening.
    let full = grid_data(4, 4);
    let df = full.get("t").unwrap();
    let (xs, ys, hs) = (
        df.float_col("x").unwrap().to_vec(),
        df.float_col("y").unwrap().to_vec(),
        df.float_col("h").unwrap().to_vec(),
    );
    let keep: Vec<usize> = (0..xs.len()).filter(|&i| i != 5).collect();
    let holed = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("x", keep.iter().map(|&i| xs[i]).collect())
            .with_float("y", keep.iter().map(|&i| ys[i]).collect())
            .with_float("h", keep.iter().map(|&i| hs[i]).collect()),
    )]);
    let d = check(&grid_spec().layer(Layer::new(Mark::Surface)), &holed);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Assumption], "{:?}", msgs(&d));
    assert!(d[0].message.contains("15 of 16"), "count both: {}", d[0].message);

    // And a whole grid says nothing at all, or the report would be noise.
    assert!(check(&grid_spec().layer(Layer::new(Mark::Surface)), &full).is_empty());
}

#[test]
fn a_surface_refuses_a_category_on_the_floor_and_names_the_bar_that_takes_one() {
    // Where the sheet parts from the 3-D bar: a face spans the gap between two
    // samples, and between two categories there is nothing to span. The refusal
    // gives the mark whose floor *may* be slotted, which is the non-obvious half.
    let mut d3 = grid_data(4, 4);
    let df = d3.remove("t").unwrap();
    let n = df.float_col("y").unwrap().len();
    d3.insert(
        "t".to_string(),
        df.with_str("cat", (0..n).map(|i| format!("g{}", i % 2)).collect()),
    );
    let spec = PlotSpec::new().data("t").x("cat").y("y").z("h")
        .layer(Layer::new(Mark::Surface));
    let d = check(&spec, &d3);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("bar * count"), "toward the 3-D bar: {}", d[0].message);

    // **And the sentence it names has to be one the reader can write.** This
    // assertion used to read `bar * bin`, pinning a direction that was *itself
    // refused* — `bin` cuts a continuous axis, so anyone who followed it hit a
    // second wall naming the same category (fixed 2026-07-28). String-matching a
    // message proves only that the words are there; building the recommended
    // spec and checking it is what proves the advice.
    let recommended = PlotSpec::new().data("t").x("cat").y("cat2")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count))
        .coord(CoordSpace::Space(crate::ir::SpaceView { turn: 30.0, tilt: 25.0 }));
    let mut d4 = grid_data(4, 4);
    let df4 = d4.remove("t").unwrap();
    let n4 = df4.float_col("y").unwrap().len();
    d4.insert("t".to_string(), df4
        .with_str("cat", (0..n4).map(|i| format!("g{}", i % 2)).collect())
        .with_str("cat2", (0..n4).map(|i| format!("h{}", i % 3)).collect()));
    assert!(check(&recommended, &d4).iter().all(|x| !x.is_fatal()),
        "the refusal's own direction must draw: {:?}", msgs(&check(&recommended, &d4)));
}

/// The banded surface, in each space it is asked of.
fn banded_surface_in(space: CoordSpace, levels: Option<usize>) -> PlotSpec {
    PlotSpec::new().data("t").x("x").y("y").coord(space).layer({
        let mut l = Layer::new(Mark::Surface).transform(Transform::Density);
        l.density = Some(crate::ir::DensitySpec {
            adjust: None, bandwidth: None, levels, compare: None, reach: None, places: None, support: (None, None),
        });
        l
    })
}

#[test]
fn levels_raise_the_bands_of_a_surface_in_the_cube_and_on_a_globe() {
    // Refused until 2026-12-06 as a band with "no axis left" to stand on. Each band
    // is a terrace raised to the level it was cut at (ruled 2026-12-06), so the
    // height still carries the measurement, in the cube and along a globe's radius.
    for space in [CoordSpace::Space(crate::ir::SpaceView::default()),
                  CoordSpace::Globe(crate::ir::GlobeView::default())] {
        let d = check(&banded_surface_in(space.clone(), Some(5)), &grid_data(6, 6));
        assert!(d.iter().all(|x| !x.is_fatal()), "{space:?}: {:?}", msgs(&d));
    }
}

#[test]
fn a_flat_surface_with_levels_is_refused_once_toward_the_space_it_needs() {
    // Four messages answered this one mistake, and two disagreed about `levels`
    // (a curve has none; a sheet has no axis for them). The density checks now
    // defer to the one that says what is missing (ruled 2026-12-06).
    let d = check(&banded_surface_in(CoordSpace::Flat, Some(5)), &grid_data(6, 6));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("needs the cube"), "{}", d[0].message);
}

#[test]
fn a_globe_draws_a_surface_only_as_raised_bands() {
    // `bar`'s precedent: the globe column draws the mark in one reading, and any
    // other is refused toward it and toward the cube (ruled 2026-12-06).
    let d = check(&banded_surface_in(CoordSpace::Globe(crate::ir::GlobeView::default()), None),
        &grid_data(6, 6));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("surface * density(levels = <n>)"), "{}", d[0].message);
    assert!(d[0].message.contains("space()"), "{}", d[0].message);
}

/// **In a cube whose height is computed, a layer stands at that height or is
/// refused** (ruled 2026-12-06). Each case here drew before with the layer left
/// out and no message. The layers that carry the height still draw: contour lines
/// beside raised bands (they stand at their levels), a second sheet of the same
/// estimate, and a layer whose table holds a column of the height's name.
#[test]
fn a_layer_with_no_height_beside_a_computed_one_is_refused() {
    let space = CoordSpace::Space(crate::ir::SpaceView::default());
    let density = |levels: Option<usize>| crate::ir::DensitySpec {
        adjust: None, bandwidth: None, levels, compare: None, reach: None, places: None, support: (None, None),
    };
    let layer = |mark: Mark, ts: &[Transform], levels: Option<usize>| {
        let mut l = Layer::new(mark);
        for t in ts { l = l.transform(t.clone()); }
        if ts.contains(&Transform::Density) { l.density = Some(density(levels)); }
        l
    };
    let sheet = |levels| layer(Mark::Surface, &[Transform::Density], levels);
    let plot = |first: Layer, second: Layer| PlotSpec::new().data("t").x("x").y("y")
        .coord(space.clone()).layer(first).layer(second);
    let mut d = grid_data(6, 6);
    let named = d["t"].clone().with_float("level", (0..36).map(|i| i as f64).collect());
    d.insert("u".to_string(), named);
    let said = |spec: &PlotSpec| check(spec, &d);
    let no_height = "has no height in this cube";

    // No height: a plain mark, a contour beside a smooth sheet, beside a histogram.
    for (first, second, who) in [
        (sheet(None), layer(Mark::Point, &[], None), "`point`"),
        (sheet(Some(5)), layer(Mark::Path, &[], None), "`path`"),
        (sheet(None), layer(Mark::Path, &[Transform::Density], Some(4)), "`path * density(levels = 4)`"),
        (layer(Mark::Bar, &[Transform::Bin], None), layer(Mark::Text, &[], None), "`text`"),
        (sheet(Some(5)), layer(Mark::Line, &[], None), "`line`"),
    ] {
        let r = said(&plot(first, second));
        let hit: Vec<&Diagnostic> = r.iter().filter(|m| m.message.contains(no_height)).collect();
        assert_eq!(hit.len(), 1, "{who}: {:?}", msgs(&r));
        assert_eq!(hit[0].kind, DiagnosticKind::Illegal);
        for part in [who, "below the cube: `(…) / (…)`"] {
            assert!(hit[0].message.contains(part), "{part:?} missing: {}", hit[0].message);
        }
    }
    // A zone carries the level but is not drawn in a cube, and says so.
    let r = said(&plot(sheet(Some(5)), layer(Mark::Zone, &[Transform::Density], Some(5))));
    assert!(r.iter().any(|m| m.is_fatal() && m.message.contains("`zone` is not drawn in a cube")),
        "{:?}", msgs(&r));
    // Two heights of one kind: a smooth sheet and raised bands, in either order.
    for (first, second) in [(sheet(None), sheet(Some(4))), (sheet(Some(4)), sheet(None))] {
        let r = said(&plot(first, second));
        assert!(r.iter().any(|m| m.kind == DiagnosticKind::Unsupported
            && m.message.contains("The two in one cube are valid grammar, but this engine \
                does not draw them together")), "{:?}", msgs(&r));
    }
    // Two kinds of number: the existing refusal, and only that one.
    let r = said(&plot(layer(Mark::Bar, &[Transform::Bin], None), sheet(None)));
    assert!(r.iter().any(|m| m.message.contains("An axis holds one kind of number")), "{:?}", msgs(&r));
    assert!(r.iter().all(|m| !m.message.contains(no_height) && !m.message.contains("in one cube")),
        "{:?}", msgs(&r));

    // Carries the height, so it draws.
    for (first, second) in [
        (sheet(Some(5)), layer(Mark::Path, &[Transform::Density], Some(5))),
        (sheet(None), sheet(None)),
        (sheet(Some(5)), { let mut l = layer(Mark::Point, &[], None); l.data = Some("u".into()); l }),
    ] {
        let r = said(&plot(first, second));
        assert!(r.iter().all(|m| !m.is_fatal()), "{:?}", msgs(&r));
    }
    // A bound `z` is asked by the column checks, not here.
    let bound = PlotSpec::new().data("t").x("x").y("y").coord(space.clone())
        .layer(layer(Mark::Point, &[], None).encode(Channel::Z, "h"))
        .layer(layer(Mark::Point, &[], None));
    assert!(said(&bound).iter().all(|m| !m.message.contains(no_height)), "{:?}", msgs(&said(&bound)));
}

#[test]
fn path_takes_only_the_field_transform_and_the_refusal_names_line() {
    // `density` and `cluster` are the **two** columns of the grid a path takes,
    // and every other is `None` — pinned across the whole row rather than a
    // sample, so a later transform cannot quietly join one. Both exceptions
    // clear the row's own bar: their output is vertices in traversal order,
    // not one summary per key — the contour's rings, the tree's elbows.
    for t in USER_TRANSFORMS {
        // `floor` moves the route to the cube's floor and keeps its rows.
        // `contour` traces a measured grid's levels, vertices in traversal order as a
        // density's are (spec §5, ruled 2026-12-10).
        let expect = if t == Transform::Density || t == Transform::Cluster || t == Transform::Floor
            || t == Transform::Contour {
            TransformLegality::Combines
        } else {
            TransformLegality::None
        };
        assert_eq!(mark_takes_transform(&Mark::Path, &t), expect,
            "the grid is wrong for path * {}", transform_name(&t));
        if expect == TransformLegality::None {
            let spec = base().layer(Layer::new(Mark::Path).transform(t.clone()));
            let d = check(&spec, &data());
            assert!(d.iter().any(|x| x.is_fatal()),
                "path * {} should be refused: {:?}", transform_name(&t), msgs(&d));
        }
    }
    // Law 5: the refusal names the mark to use instead.
    let spec = base().layer(Layer::new(Mark::Path).transform(Transform::Mean));
    assert!(check(&spec, &data())[0].message.contains("`line"),
        "path * mean should point at line: {:?}", msgs(&check(&spec, &data())));
    // And the one it takes is *not* refused — the contour, which needs both
    // positions and gets them from `base()`.
    let ok = base().layer(Layer::new(Mark::Path).transform(Transform::Density));
    assert!(!check(&ok, &data()).iter().any(|x| x.is_fatal()),
        "path * density is the contour: {:?}", msgs(&check(&ok, &data())));
}

// -----------------------------------------------------------------------
// Cluster — the tree of merges and the seriated tile plot (spec §5)
// -----------------------------------------------------------------------

/// A complete 3-leaf × 2-coordinate table, plus the numeric column a wrong
/// sentence needs. Complete on purpose: every data-fact refusal below edits
/// exactly one thing away from this.
fn cluster_table() -> HashMap<String, DataFrame> {
    let df = DataFrame::new()
        .with_str("food", vec!["rice".into(), "rice".into(),
                               "oats".into(), "oats".into(),
                               "beans".into(), "beans".into()])
        .with_str("nutrient", vec!["iron".into(), "protein".into(),
                                   "iron".into(), "protein".into(),
                                   "iron".into(), "protein".into()])
        .with_float("amount", vec![0.8, 2.7, 1.8, 3.4, 2.1, 8.5])
        .with_float("price", vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
    HashMap::from([("t".to_string(), df)])
}

fn tree_spec() -> PlotSpec {
    PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient")))
}

fn tile_spec() -> PlotSpec {
    PlotSpec::new().data("t").x("food").y("nutrient")
        .layer(Layer::new(Mark::Zone).cluster(None, Some("nutrient"))
            .encode(Channel::Color, "amount"))
}

/// **Settings on the tree's own `distance` are judged as a table column's are**
/// (2026-11-27). `distance` is written by the transform, which the
/// synthesized-axis exemption passed over, so each of these drew with no
/// message. Each now refuses, and a binding that works still draws.
#[test]
fn a_cluster_judges_the_settings_on_its_distance() {
    let fatal = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &cluster_table()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let with_y = |def: crate::ir::ChannelDef| { let mut s = tree_spec(); s.y = Some(def); s };
    let dist = || crate::ir::ChannelDef::field(crate::transform::CLUSTER_DISTANCE);
    let mut log = dist(); log.scale = Some(ScaleType::Log);
    assert!(fatal(&with_y(log)).iter().any(|m| m.contains("every leaf is at distance 0")), "log");
    for sc in [ScaleType::Time, ScaleType::Category] {
        let name = format!("{sc:?}");
        let mut d = dist(); d.scale = Some(sc);
        assert!(fatal(&with_y(d)).iter().any(|m| m.contains("has nothing to read")), "{name}");
    }
    let mut free = dist(); free.free = true;
    assert!(fatal(&with_y(free)).iter().any(|m| m.contains("one panel")), "free");
    let mut narrow = dist(); narrow.limits = Some([Some(0.0), Some(0.5)]);
    assert!(fatal(&with_y(narrow)).iter().any(|m| m.contains("leaves part of the tree outside")), "limits");
    let mut wide = dist(); wide.limits = Some([Some(0.0), Some(1000.0)]);
    let said = fatal(&with_y(wide));
    assert!(said.is_empty(), "{said:?}");
    let mut color_log = dist(); color_log.scale = Some(ScaleType::Log);
    let mut spec = tree_spec();
    spec.layers[0] = spec.layers[0].clone().encode_def(Channel::Color, color_log);
    assert!(fatal(&spec).iter().any(|m| m.contains("`color(distance, scale = \"log\")`")), "{:?}", fatal(&spec));

    // Both positions on `distance` leave no leaf axis, in one message.
    let mut both = tree_spec(); both.x = Some(dist()); both.y = Some(dist());
    let said = fatal(&both);
    assert!(said.len() == 1 && said[0].contains("both positions name `distance`"), "{said:?}");
    // No `over` with several rows per leaf names the column that indexes them.
    let bare = PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), None));
    assert!(fatal(&bare).iter().any(|m| m.contains("`cluster(amount, over = nutrient)`")), "{:?}", fatal(&bare));
    // A tile plot's `color(distance)`, in one message.
    let mut tile = tile_spec();
    tile.layers[0] = tile.layers[0].clone().encode(Channel::Color, crate::transform::CLUSTER_DISTANCE);
    let said = fatal(&tile);
    assert!(said.len() == 1 && said[0].contains("drawn by the tree itself"), "{said:?}");
}

/// The two readings draw and every sentence-fact malformation refuses with
/// its direction — the wrong mark toward the two sentences that exist, the
/// bound distance axis, the missing leaf axis, the unnamed value, the
/// profile axis naming the leaves, and the aesthetics no reading holds.
#[test]
fn a_cluster_refuses_its_sentence_malformations_with_direction() {
    // Both readings are legal as written.
    assert!(!check(&tree_spec(), &cluster_table()).iter().any(|d| d.is_fatal()),
        "the tree draws: {:?}", msgs(&check(&tree_spec(), &cluster_table())));
    assert!(!check(&tile_spec(), &cluster_table()).iter().any(|d| d.is_fatal()),
        "the seriated tile plot draws: {:?}", msgs(&check(&tile_spec(), &cluster_table())));

    // A mark with no reading, sent to the two that have one.
    let d = check(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Bar).cluster(Some("amount"), Some("nutrient"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("path * cluster") && x.message.contains("zone * cluster")),
        "bar under cluster is directed to the two readers: {:?}", msgs(&d));

    // Both positions bound: the distance axis is the tree's own, so a column of
    // the table there is refused, toward the name the tree writes.
    let d = check(&PlotSpec::new().data("t").x("food").y("amount")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("+ y(distance, limits = …)`")),
        "a table column on the distance axis is refused: {:?}", msgs(&d));

    // No position bound: the leaves have no axis.
    let d = check(&PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("leaves")),
        "no leaf axis is refused: {:?}", msgs(&d));

    // Nothing names the value.
    let d = check(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(None, Some("nutrient"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("value column")),
        "an unnamed value is refused: {:?}", msgs(&d));

    // The profile axis is the leaf axis.
    let d = check(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("food"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("its own profile")),
        "over = the leaf axis is refused: {:?}", msgs(&d));

    // The aesthetics the tree cannot split by, and the plane it stays in.
    let aesthetic_cases: [(fn(Layer) -> Layer, &str); 3] = [
        (|l| l.encode(Channel::Color, "nutrient"), "`color(distance)` sets each stroke"),
        (|l| l.encode(Channel::Group, "nutrient"), "no one value of `nutrient` belongs to it"),
        (|l| l.encode(Channel::Z, "price"), "no depth"),
    ];
    for (build, needle) in aesthetic_cases {
        let d = check(&PlotSpec::new().data("t").x("food")
            .layer(build(Layer::new(Mark::Path)
                .cluster(Some("amount"), Some("nutrient")))),
            &cluster_table());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(needle)),
            "expected `{needle}`: {:?}", msgs(&d));
    }

    // A circular tree draws (2026-11-28), with its leaves at the center or, turned
    // around, on the rim. Play and facet still wait: valid grammar, not drawn yet.
    let polar = PlotSpec::new().data("t").x("food")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient")));
    assert!(!check(&polar, &cluster_table()).iter().any(Diagnostic::is_fatal),
        "a circular tree draws: {:?}", msgs(&check(&polar, &cluster_table())));
    let mut rim = polar.clone();
    rim.y = Some(ChannelDef::field(crate::transform::CLUSTER_DISTANCE).with_reverse());
    assert!(!check(&rim, &cluster_table()).iter().any(Diagnostic::is_fatal),
        "a circular tree with its leaves on the rim draws: {:?}", msgs(&check(&rim, &cluster_table())));
    let mut faceted = tree_spec();
    faceted.facet = Some(crate::ir::FacetSpec {
        col: Some("nutrient".into()), ..Default::default()
    });
    assert!(check(&faceted, &cluster_table()).iter()
        .any(|x| x.kind == DiagnosticKind::Unsupported),
        "a faceted cluster waits: {:?}", msgs(&check(&faceted, &cluster_table())));

    // `order()` beside `cluster` is two orders for one axis; sorting the
    // profile axis of the tile plot by itself is not.
    let ordered = tree_spec().order("food");
    assert!(check(&ordered, &cluster_table()).iter().any(|x|
        x.kind == DiagnosticKind::Illegal && x.message.contains("one order")),
        "order + cluster refuses: {:?}", msgs(&check(&ordered, &cluster_table())));
    let profile_sorted = tile_spec().order_desc("nutrient");
    assert!(!check(&profile_sorted, &cluster_table()).iter().any(|d| d.is_fatal()),
        "ordering the profile axis stays legal: {:?}",
        msgs(&check(&profile_sorted, &cluster_table())));
}

/// The tile reading's own names: the profile axis must be named and be one
/// of the two positions, and a second value name must agree with `color`.
#[test]
fn a_clustered_tile_plot_names_its_profile_axis_and_agrees_with_color() {
    let d = check(&PlotSpec::new().data("t").x("food").y("nutrient")
        .layer(Layer::new(Mark::Zone).cluster(None, None)
            .encode(Channel::Color, "amount")),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("which one profiles")),
        "an unnamed profile axis is refused: {:?}", msgs(&d));

    let d = check(&PlotSpec::new().data("t").x("food").y("nutrient")
        .layer(Layer::new(Mark::Zone).cluster(None, Some("region"))
            .encode(Channel::Color, "amount")),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("neither axis")),
        "a profile axis off the plot is refused: {:?}", msgs(&d));

    let d = check(&PlotSpec::new().data("t").x("food").y("nutrient")
        .layer(Layer::new(Mark::Zone).cluster(Some("price"), Some("nutrient"))
            .encode(Channel::Color, "amount")),
        &cluster_table());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("different columns")),
        "a value disagreeing with color is refused: {:?}", msgs(&d));

    let d = check(&PlotSpec::new().data("t").x("food").y("nutrient")
        .layer(Layer::new(Mark::Zone).cluster(None, Some("nutrient"))),
        &cluster_table());
    assert!(d.iter().any(|x| x.is_fatal()),
        "no value and no color is refused: {:?}", msgs(&d));
}

/// The data facts: a column that is not there or not the right kind, a
/// numeric leaf axis, one leaf, a profile with a hole, a cell said twice —
/// each named, each with a direction that keeps the work in the data.
#[test]
fn a_cluster_refuses_its_data_malformations_by_name() {
    let refused = |spec: &PlotSpec, table: &HashMap<String, DataFrame>, needle: &str| {
        let d = check(spec, table);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(needle)),
            "expected `{needle}`: {:?}", msgs(&d));
    };

    // Unknown and mistyped columns.
    refused(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("mass"), Some("nutrient"))),
        &cluster_table(), "does not have");
    refused(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("nutrient"), None)),
        &cluster_table(), "holds categories");
    refused(&PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("price"))),
        &cluster_table(), "indexed by names");

    // A numeric leaf axis has no levels to join.
    refused(&PlotSpec::new().data("t").x("price")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient"))),
        &cluster_table(), "no levels to join");

    // One leaf joins nothing.
    let one = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("food", vec!["rice".into(), "rice".into()])
        .with_str("nutrient", vec!["iron".into(), "protein".into()])
        .with_float("amount", vec![0.8, 2.7]))]);
    refused(&tree_spec(), &one, "at least two leaves");

    // A hole in a profile, named by its pair.
    let holed = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("food", vec!["rice".into(), "rice".into(), "oats".into()])
        .with_str("nutrient", vec!["iron".into(), "protein".into(), "iron".into()])
        .with_float("amount", vec![0.8, 2.7, 1.8]))]);
    refused(&tree_spec(), &holed, "no value at `nutrient` = protein");

    // A cell said twice, named by its pair.
    let doubled = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("food", vec!["rice".into(), "rice".into(), "rice".into(),
                               "oats".into(), "oats".into()])
        .with_str("nutrient", vec!["iron".into(), "iron".into(), "protein".into(),
                                   "iron".into(), "protein".into()])
        .with_float("amount", vec![0.8, 0.9, 2.7, 1.8, 3.4]))]);
    refused(&tree_spec(), &doubled, "holds 2 rows");

    // Several rows per leaf with no profile axis named: the one implicit
    // coordinate is duplicated, so the duplicate refusal carries it.
    let unaligned = PlotSpec::new().data("t").x("food")
        .layer(Layer::new(Mark::Path).cluster(Some("amount"), None));
    refused(&unaligned, &cluster_table(), "one value");
}

#[test]
fn a_paths_positions_are_the_glyph_marks_row_not_the_line_familys() {
    // §6's role test, asserted against `point` rather than restated, so the
    // two cannot drift: a path's two axes are both *positions* (neither is a
    // domain, because nothing is sorted), which is exactly a glyph's case.
    // Compared with `line` in the same breath so the parting is explicit.
    for ch in [Channel::X, Channel::Y] {
        let p = rule_for(&Mark::Point, &ch);
        let path = rule_for(&Mark::Path, &ch);
        assert_eq!((path.obligation, path.accepts, path.renders),
                   (p.obligation, p.accepts, p.renders),
                   "path's {ch:?} must match point's");
    }
    // The parting moved from the table to the pair (2026-10-23): a category on
    // `line`'s `y` turns the profile down the page, so the two rows now match, and
    // what still differs is that a line has a domain the pair is read for
    // (`path_orient`), where a path joins rows in table order and has none.
    assert_eq!(rule_for(&Mark::Line, &Channel::Y).accepts, VarType::Either);
    assert_eq!(rule_for(&Mark::Path, &Channel::Y).accepts, VarType::Either);
    assert!(is_path_mark(&Mark::Line) && !is_path_mark(&Mark::Path));
}

#[test]
fn arrow_is_a_path_and_edge_setting_and_every_other_mark_refuses_it_with_direction() {
    // The two strokes whose ends the data chose: a `path` runs from its first
    // row to its last, an `edge` from `layout(from, to)`'s first column to its
    // second (`edge` joined 2026-09-24).
    for m in &ALL_MARKS {
        if !is_drawable(m) { continue }
        let style = StyleSpec { arrow: Some("end".into()), ..Default::default() };
        let mut layer = Layer::new(m.clone());
        layer.style = style;
        // `interval`/`ribbon` need a range transform, `text` a label — give
        // them their minimum syllable so the only thing under test is `arrow`.
        let layer = match m {
            Mark::Interval | Mark::Ribbon => layer.transform(Transform::Range),
            Mark::Text => { layer.encode(Channel::Label, "continent") }
            _ => layer,
        };
        let d = check(&base().layer(layer), &data());
        let refused = d.iter().any(|x| x.message.contains("`style(arrow = )`"));
        assert_eq!(refused, !matches!(m, Mark::Path | Mark::Edge),
            "{m:?} arrow: refused={refused}, but only path and edge take it: {:?}", msgs(&d));
        if refused {
            assert!(d.iter().any(|x| x.message.contains("Use `path`")),
                "{m:?}: the refusal must give direction: {:?}", msgs(&d));
            // It names both marks that carry a head, not `path` alone.
            assert!(d.iter().any(|x| x.message.contains("a setting of `path` and `edge`")),
                "{m:?}: the refusal must name every mark that takes `arrow`: {:?}", msgs(&d));
        }
    }
}

#[test]
fn an_arrow_end_that_is_not_an_end_is_refused_with_the_three_that_are() {
    let mut layer = Layer::new(Mark::Path);
    layer.style = StyleSpec { arrow: Some("head".into()), ..Default::default() };
    let d = check(&base().layer(layer), &data());
    assert!(d.iter().any(|x| x.message.contains("is not an end")
                             && x.message.contains("\"both\"")),
        "an unknown end must be refused with the legal ones: {:?}", msgs(&d));
    // And each legal one passes.
    for end in ARROW_ENDS {
        let mut layer = Layer::new(Mark::Path);
        layer.style = StyleSpec { arrow: Some(end.into()), ..Default::default() };
        assert!(check(&base().layer(layer), &data()).is_empty(), "{end} should be legal");
    }
}

/// **`style(two_way = )` is an `edge` setting** (ruled 2026-12-11): how the rows
/// that join the same two nodes are drawn apart. Every other mark refuses it, and
/// the refusal says what the setting is for and which mark carries it.
#[test]
fn two_way_is_an_edge_setting_and_every_other_mark_refuses_it_with_direction() {
    for m in &ALL_MARKS {
        if !is_drawable(m) { continue }
        let mut layer = Layer::new(m.clone());
        layer.style = StyleSpec { two_way: Some("parallel".into()), ..Default::default() };
        let layer = match m {
            Mark::Interval | Mark::Ribbon => layer.transform(Transform::Range),
            Mark::Text => layer.encode(Channel::Label, "continent"),
            _ => layer,
        };
        let d = check(&base().layer(layer), &data());
        let refused = d.iter().any(|x| x.message.contains("`style(two_way = )`"));
        assert_eq!(refused, !matches!(m, Mark::Edge),
            "{m:?} two_way: refused={refused}, but only edge takes it: {:?}", msgs(&d));
        if refused {
            assert!(d.iter().any(|x| x.message.contains("edge * layout(<from>, <to>) + network()")),
                "{m:?}: the refusal must give direction: {:?}", msgs(&d));
        }
    }
}

/// A `two_way` that is not one of the two ways is refused, naming both; each of
/// the two passes. No value draws the strokes on top of each other.
#[test]
fn a_two_way_that_is_not_a_way_is_refused_with_the_two_that_are() {
    let graph = |way: &str| {
        let mut edge = Layer::new(Mark::Edge).layout("continent", "region");
        edge.style = StyleSpec { two_way: Some(way.into()), ..Default::default() };
        PlotSpec::new().data("t").layer(edge)
            .coord(CoordSpace::Network(crate::ir::NetworkView::default()))
    };
    for way in ["straight", "overlap"] {
        let d = check(&graph(way), &data());
        assert!(d.iter().any(|x| x.message.contains("is not a way to draw two strokes apart")
                                 && x.message.contains("\"curved\"")
                                 && x.message.contains("\"parallel\"")),
            "{way} must be refused with the two ways: {:?}", msgs(&d));
    }
    for way in TWO_WAYS {
        let d = check(&graph(way), &data());
        assert!(!d.iter().any(|x| x.message.contains("two_way")), "{way} should be legal: {:?}", msgs(&d));
    }
}

#[test]
fn a_path_has_no_border_because_a_stroke_has_no_border() {
    // The settable rule: `border_*` spans the closed-glyph fills, and a path
    // is a stroke — the same answer `line` gives, which is the point.
    let mut layer = Layer::new(Mark::Path);
    layer.style = StyleSpec { border_color: Some("black".into()), ..Default::default() };
    let d = check(&base().layer(layer), &data());
    assert!(d.iter().any(|x| x.message.contains("has no separate border")),
        "path should refuse a border: {:?}", msgs(&d));
}

#[test]
fn a_path_draws_and_is_no_longer_refused() {
    // The other half of the change above: `path` used to be refused with a
    // direction toward `line`, and that refusal is now the mark itself.
    let spec = base().layer(Layer::new(Mark::Path));
    assert!(check(&spec, &data()).is_empty(), "{:?}", check(&spec, &data()));
}

// -- scales -----------------------------------------------------------

#[test]
fn a_log_scale_over_positive_numbers_is_fine() {
    let spec = PlotSpec::new().data("t")
        .x_scaled("gdp", ScaleType::Log).y("life")
        .layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn a_logarithm_of_text_is_illegal() {
    let spec = PlotSpec::new().data("t")
        .x_scaled("continent", ScaleType::Log).y("life")
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("is categorical"), "{}", d[0].message);
}

#[test]
fn a_log_scale_names_the_rows_it_cannot_place() {
    let df = DataFrame::new()
        .with_float("v", vec![1.0, 0.0, -4.0, 100.0])
        .with_float("y", vec![1.0, 2.0, 3.0, 4.0]);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);

    let spec = PlotSpec::new().data("t")
        .x_scaled("v", ScaleType::Log).y("y")
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &m);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    // Directional: says how many, how bad, and what to do about it.
    assert!(d[0].message.contains("2 of 4"), "{}", d[0].message);
    assert!(d[0].message.contains("-4"), "{}", d[0].message);
}

/// **A power scale asks the log scale's questions** (ruled 2026-12-02): an
/// exponent it cannot do without, one greater than zero, a column of numbers,
/// and values it can place. Zero is one of them; a value below zero is not.
#[test]
fn a_power_scale_needs_its_exponent_and_numbers_from_zero_up() {
    let df = DataFrame::new()
        .with_float("v", vec![0.0, 4.0, -9.0, 100.0])
        .with_float("n", vec![0.0, 1.0, 4.0, 9.0])
        .with_float("y", vec![1.0, 2.0, 3.0, 4.0])
        .with_str("c", vec!["a".into(), "b".into(), "c".into(), "d".into()]);
    let m = HashMap::from([("t".to_string(), df)]);
    let with = |def: ChannelDef| {
        let mut spec = PlotSpec::new().data("t").y("y");
        spec.x = Some(def);
        check(&spec.layer(Layer::new(Mark::Point)), &m)
    };
    let pow = |f: &str| ChannelDef::field(f).with_scale(ScaleType::Power);

    // Zero and above: drawn.
    assert!(with(pow("n").with_exponent(0.5)).is_empty());
    assert!(with(pow("n").with_exponent(2.0)).is_empty());
    let refused = |d: Vec<Diagnostic>, says: &str| {
        assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
        assert!(d[0].message.contains(says), "{}", d[0].message);
    };
    refused(with(pow("n")), "needs an exponent");
    refused(with(pow("n").with_exponent(0.0)), "greater than 0");
    refused(with(pow("n").with_exponent(-1.0)), "greater than 0");
    refused(with(ChannelDef::field("n").with_exponent(0.5)), "add `scale = \"power\"`");
    refused(with(ChannelDef::field("n").with_scale(ScaleType::Log).with_exponent(0.5)),
            "no scale to be the exponent of");
    refused(with(pow("n").with_exponent(0.5).with_base(2.0)), "base belongs to");
    refused(with(pow("c").with_exponent(0.5)), "is categorical");
    let d = with(pow("v").with_exponent(0.5));
    refused(d.clone(), "1 of 4");
    assert!(d[0].message.contains("-9"), "{}", d[0].message);
    refused(with(pow("n").with_exponent(0.5).with_limits(Some(-1.0), None)),
            "places values from zero up");
    assert!(with(pow("n").with_exponent(0.5).with_limits(Some(0.0), None)).is_empty());
}

#[test]
fn a_transforms_output_axis_is_not_judged_on_its_raw_column() {
    // `bar * sum` over profits that are individually negative but sum to a
    // positive total is well formed. Refusing it on the raw column would be
    // a false alarm — the values that get scaled do not exist yet.
    let df = DataFrame::new()
        .with_str("cat", vec!["a".into(), "a".into()])
        .with_float("profit", vec![-50.0, 150.0]);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);

    let spec = PlotSpec::new().data("t")
        .x("cat").y_scaled("profit", ScaleType::Log)
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum));
    assert!(check(&spec, &m).is_empty());
}

#[test]
fn a_transforms_key_axis_is_judged_on_its_raw_column() {
    // The other side of the same rule: `bin` groups by x *before* the scale
    // is irrelevant — the raw column is exactly what gets logged, so a
    // non-positive value there is knowable in advance.
    let df = DataFrame::new().with_float("v", vec![1.0, -1.0, 10.0]);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);

    let spec = PlotSpec::new().data("t")
        .x_scaled("v", ScaleType::Log)
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    let d = check(&spec, &m);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
}

/// The third of the three scales the **column's type** chooses, and now the
/// third that may be said out loud for nothing. `linear` on a number and
/// `time` on a date have had this allowance and a test apiece since they
/// shipped; `category` on text was refused until 2026-07-28, which made it the
/// Law-2 exception the other two tests were quietly measuring against.
#[test]
fn a_text_column_needs_no_category_scale_said_out_loud() {
    let spec = PlotSpec::new().data("t")
        .x_scaled("continent", ScaleType::Category).y("life")
        .layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).is_empty());
}

/// **Not Unsupported.** Until 2026-07-28 this said "not yet", promising a
/// feature §18 has now ruled out: a scale says *how* a measured column is
/// placed, and whether an axis measures at all is the column's type — the rule
/// `log`-on-text, `linear`-on-a-date and `time`-on-a-number already enforce.
/// One direction per column type, each asserted on what it tells the caller to
/// **do** (§12), because the kind is the half a `kinds()` assertion can see and
/// the direction is the half it cannot.
#[test]
fn the_category_refusal_gives_each_column_type_its_own_direction() {
    let refusal = |field: &str, frames| {
        let spec = PlotSpec::new().data("t")
            .x_scaled(field, ScaleType::Category).y("life")
            .layer(Layer::new(Mark::Point));
        let d = check(&spec, frames);
        assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{field}");
        d[0].message.clone()
    };

    let frames = data();

    // Number: removing it hands back the continuous axis the caller was
    // escaping, so the message must not say to — it must say `factor`.
    let number = refusal("gdp", &frames);
    assert!(number.contains("Store `gdp` as a categorical column") && !number.contains("factor("),
        "{number}");
    assert!(
        !number.contains("a text column already gets"),
        "the number branch must not repeat the text column's advice: {number}"
    );

    // A date is not a category yet either, and "make it a factor" is not the
    // sentence — one slot per distinct moment is one slot per row.
    let mut dated_life = dated();
    let df = dated_life.remove("t").unwrap().with_float("life", vec![4.0, 5.0, 6.0]);
    dated_life.insert("t".to_string(), df);
    let date = refusal("day", &dated_life);
    assert!(date.contains("one slot per row"), "{date}");
    assert!(!date.contains("factor(day)"), "{date}");

    // Both directions end in "drop the scale", so **follow one exactly** and
    // the plot must draw. String-matching a direction proves the words are
    // present and nothing about whether they are advice — the upgrade the
    // surface refusal's entry asked every `*_with_direction` test to make.
    for m in [&number, &date] {
        assert!(m.contains("drop the scale"), "{m}");
    }
    let converted = DataFrame::new()
        .with_str("gdp", vec!["1".into(), "2".into(), "3".into()])
        .with_float("life", vec![4.0, 5.0, 6.0]);
    let mut after = HashMap::new();
    after.insert("t".to_string(), converted);
    let followed = PlotSpec::new().data("t")
        .x("gdp").y("life")
        .layer(Layer::new(Mark::Point));
    assert!(
        check(&followed, &after).is_empty(),
        "doing what the refusal says must render: {:?}",
        check(&followed, &after)
    );

    // The axis a transform **writes** gets a fourth sentence, and needs one:
    // the column's type is not what lands there, so "make `life` text" would
    // be advice about the wrong numbers — and following it would break the
    // summary that produced them. This is the same distinction `check_scale`
    // draws for `log`, one arm over.
    let synth = PlotSpec::new().data("t")
        .x("continent").y_scaled("life", ScaleType::Category)
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean));
    let d = check(&synth, &frames);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("the transform computed"), "{}", d[0].message);
    assert!(!d[0].message.contains("factor(life)"), "{}", d[0].message);
}

// -- time -------------------------------------------------------------

fn dated() -> HashMap<String, DataFrame> {
    let df = DataFrame::new()
        .with_time("day", vec![0.0, 86_400.0, 172_800.0], crate::time::TimeUnit::Day)
        .with_float("sales", vec![3.0, 5.0, 4.0]);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);
    m
}

/// A plain-number width does not say its unit, and a time axis is measured in
/// seconds: `bin(width = 7)` on dates cut bins seven seconds wide, an empty
/// panel of 0-pixel bars. Refused wherever the cut lands on the time axis, with
/// the count as the direction; a count, a bare `bin` and a width on a number
/// all still draw.
#[test]
fn a_plain_width_cannot_cut_a_time_axis() {
    let frames = || {
        let mut m = dated();
        let df = m.remove("t").unwrap()
            .with_time("when", vec![3_600.0, 90_000.0, 176_400.0], crate::time::TimeUnit::Second);
        m.insert("t".to_string(), df);
        m
    };
    let binned = |mark: Mark, bins: Option<usize>, width: Option<f64>| {
        let mut l = Layer::new(mark).transform(Transform::Bin);
        l.bin = Some(crate::ir::BinSpec { bins, width, tiling: None });
        l
    };
    let refused = |spec: PlotSpec| -> Option<String> {
        check(&spec, &frames()).into_iter()
            .find(|d| d.kind == DiagnosticKind::Illegal && d.message.contains("does not say what unit"))
            .map(|d| d.message)
    };

    let m = refused(PlotSpec::new().data("t").x("day").layer(binned(Mark::Bar, None, Some(7.0))))
        .expect("a width on dates is refused");
    assert!(m.contains("`bin(width = 7)`") && m.contains("`x(day)` holds dates")
        && m.contains("7 seconds wide") && m.contains("`bin(30)`"), "{m}");
    let m = refused(PlotSpec::new().data("t").x("when").layer(binned(Mark::Bar, None, Some(3600.0))))
        .expect("a width on timestamps is refused too");
    assert!(m.contains("`x(when)` holds times"), "{m}");
    // Wherever the cut lands: the key of a bar on its side, and either axis of a mesh.
    assert!(refused(PlotSpec::new().data("t").y("day").layer(binned(Mark::Bar, None, Some(7.0)))).is_some());
    assert!(refused(PlotSpec::new().data("t").x("day").y("sales")
        .layer(binned(Mark::Zone, None, Some(7.0)))).is_some());

    // What still draws: a count, `bins` winning over a width, and a width on a number.
    for spec in [
        PlotSpec::new().data("t").x("day").layer(binned(Mark::Bar, Some(30), None)),
        PlotSpec::new().data("t").x("day").layer(binned(Mark::Bar, None, None)),
        PlotSpec::new().data("t").x("day").layer(binned(Mark::Bar, Some(30), Some(7.0))),
        PlotSpec::new().data("t").x("sales").layer(binned(Mark::Bar, None, Some(1.0))),
    ] {
        let d = check(&spec, &frames());
        assert!(!d.iter().any(|x| x.message.contains("does not say what unit")), "{:?}", msgs(&d));
    }
}

#[test]
fn a_date_column_needs_no_scale_said_out_loud() {
    // The time scale comes from the column's type, like `category` does.
    let spec = PlotSpec::new().data("t")
        .x("day").y("sales")
        .layer(Layer::new(Mark::Line));
    assert!(check(&spec, &dated()).is_empty());
}

#[test]
fn saying_time_on_a_date_column_costs_nothing() {
    // Same allowance `linear` gets on a number: true, and means nothing extra.
    let spec = PlotSpec::new().data("t")
        .x_scaled("day", ScaleType::Time).y("sales")
        .layer(Layer::new(Mark::Line));
    assert!(check(&spec, &dated()).is_empty());
}

#[test]
fn a_time_scale_on_a_plain_number_is_illegal_with_direction() {
    // The engine cannot know whether 20656 is a day, a second, or a year —
    // the calendar comes from the column's type, and the message says how
    // to give it one.
    let spec = PlotSpec::new().data("t")
        .x_scaled("sales", ScaleType::Time).y("sales")
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &dated());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("Store it as dates") && !d[0].message.contains("as.Date"),
        "{}", d[0].message);
}

#[test]
fn a_moment_in_time_has_no_logarithm() {
    let spec = PlotSpec::new().data("t")
        .x_scaled("day", ScaleType::Log).y("sales")
        .layer(Layer::new(Mark::Line));
    let d = check(&spec, &dated());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("date"), "{}", d[0].message);
}

#[test]
fn linear_cannot_quietly_undate_an_axis() {
    // `scale = "linear"` on a date would mean raw epoch seconds. Honoring
    // it silently draws an axis labeled 1.7B; refusing says what to do.
    let spec = PlotSpec::new().data("t")
        .x_scaled("day", ScaleType::Linear).y("sales")
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &dated());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("store the column as numbers")
        && !d[0].message.contains("as.numeric"), "{}", d[0].message);
}

#[test]
fn a_bar_cannot_measure_a_date() {
    // A bar's length is an amount; a moment is a point. Against a category the
    // category is the slot, so the date would be the length, and is refused.
    let mut t = dated();
    let df = t.remove("t").unwrap()
        .with_str("shop", ["a", "b", "c"].map(String::from).to_vec());
    t.insert("t".to_string(), df);
    let sideways = PlotSpec::new().data("t")
        .x("day").y("shop")
        .layer(Layer::new(Mark::Bar));
    let d = check(&sideways, &t);
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("amount"), "{}", d[0].message);
}

/// **A date against a number is the slot, as a category is** (the consistency
/// audit's F7). `bar + x(sales) + y(day)` stood upright, made the date its length,
/// and was refused with the direction to move the date to `x`; the date's side
/// now decides the direction, so it lies on its side. Two numbers stay upright.
#[test]
fn a_date_against_a_number_is_where_the_bars_sit() {
    let df = &dated()["t"];
    assert_eq!(columns_orient(df, "sales", "day"), Orient::Horizontal);
    assert_eq!(columns_orient(df, "day", "sales"), Orient::Vertical);
    assert_eq!(columns_orient(df, "sales", "sales"), Orient::Vertical);
    let sideways = PlotSpec::new().data("t").x("sales").y("day").layer(Layer::new(Mark::Bar));
    assert!(check(&sideways, &dated()).is_empty(), "{:?}", msgs(&check(&sideways, &dated())));
    // A summary on its side groups by the date, as it does by a category.
    let mean = PlotSpec::new().data("t").x("sales").y("day")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean));
    assert!(check(&mean, &dated()).is_empty(), "{:?}", msgs(&check(&mean, &dated())));
}

#[test]
fn bars_may_sit_on_dates_and_measure_numbers() {
    // The position axis is exactly where a date belongs.
    let spec = PlotSpec::new().data("t")
        .x("day").y("sales")
        .layer(Layer::new(Mark::Bar));
    assert!(check(&spec, &dated()).is_empty());
}

#[test]
fn saying_linear_out_loud_costs_nothing() {
    let spec = PlotSpec::new().data("t")
        .x_scaled("gdp", ScaleType::Linear).y("life")
        .layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn every_channel_that_measures_can_take_a_scale() {
    // Orthogonality: a scale answers "how far along?", so it belongs to
    // every channel that carries a magnitude, not only the axes.
    for ch in [Channel::Color, Channel::Size, Channel::Opacity] {
        let spec = base().layer(
            Layer::new(Mark::Point).encode_scaled(ch.clone(), "gdp", ScaleType::Log),
        );
        assert!(check(&spec, &data()).is_empty(), "{ch:?} should accept a log scale");
    }
}

#[test]
fn a_channel_that_only_distinguishes_cannot_take_a_scale() {
    // `shape` answers "which one?", and there is no distance between circle
    // and square for a logarithm to compress.
    let spec = base().layer(
        Layer::new(Mark::Point)
            .encode_scaled(Channel::Shape, "continent", ScaleType::Log),
    );
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("distinguishes categories"), "{}", d[0].message);
}

#[test]
fn a_log_color_still_needs_a_numeric_column() {
    let spec = base().layer(
        Layer::new(Mark::Point)
            .encode_scaled(Channel::Color, "continent", ScaleType::Log),
    );
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("is categorical"), "{}", d[0].message);
}

#[test]
fn size_on_categorical_is_illegal() {
    let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Size, "continent"));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("needs a continuous"));
    // The message must be directional, not merely a complaint, and name only
    // what a point takes: it offered `pattern`, which a point refuses.
    assert!(d[0].message.contains("Use `color` or `shape` to distinguish categories"),
        "{}", d[0].message);
}

/// **A transform that refuses a mark in its own check is refused once.** Each
/// of `path`, `rule`, `text`, `zone` and `surface` answered `bounds`,
/// `partition`, `flow` and `layout` in its own arm as well, so `surface *
/// bounds` printed two refusals of `bounds`, and a `text` was told that `bounds`
/// "replaces those rows with one summary per key".
#[test]
fn a_transform_that_refuses_a_mark_itself_is_refused_once() {
    for mark in [Mark::Path, Mark::Rule, Mark::Text, Mark::Zone, Mark::Surface] {
        for t in USER_TRANSFORMS.iter().filter(|t| refuses_marks_itself(t)) {
            if mark_takes_transform(&mark, t) != TransformLegality::None { continue }
            let d = check(&PlotSpec::new().data("t").x("gdp").y("life").z("value")
                .layer(Layer::new(mark.clone()).transform(t.clone())), &data());
            let n = transform_name(t);
            let naming: Vec<_> = d.iter()
                .filter(|x| x.is_fatal() && x.message.contains(&format!("`{n}`"))).collect();
            assert_eq!(naming.len(), 1, "{mark:?} {t:?}: {:?}", msgs(&d));
        }
    }
}

/// **A path is sent to `line` only with a statistic.** `path * flow`, `path *
/// layout` and `path * partition` were told "Use `line * <t>`", which a line
/// refuses too, beside each transform's own refusal; `path * bounds` got two
/// refusals as well. `path * count` was also read as a field and told to write
/// `path * count + x(<column>) + y(<column>)`, a sentence refused in turn.
#[test]
fn a_path_is_sent_to_line_only_with_a_statistic() {
    let net = CoordSpace::Network(crate::ir::NetworkView::default());
    for (spec, owner) in [
        (PlotSpec::new().data("t").layer(Layer::new(Mark::Path).flow(&["continent", "region"])),
         "`flow` lays"),
        (PlotSpec::new().data("t").coord(net)
            .layer(Layer::new(Mark::Path).layout("continent", "region")), "`layout` places"),
        (PlotSpec::new().data("t").y("gdp")
            .layer(Layer::new(Mark::Path).partition(&["continent", "region"])), "`partition` divides"),
        (PlotSpec::new().data("t").x("continent")
            .layer(Layer::new(Mark::Path).bounds("life", "value")), "`bounds` supplies"),
    ] {
        let d = check(&spec, &data());
        assert_eq!(d.len(), 1, "{owner}: {:?}", msgs(&d));
        assert!(d[0].message.contains(owner) && !d[0].message.contains("Use `line *"),
            "{:?}", d[0]);
    }
    // With a `y()` bound, `line * count` would leave it unread, so the mean reads
    // it (ruled 2026-12-14).
    for (spec, offer) in [
        (PlotSpec::new().data("t").x("continent").layer(Layer::new(Mark::Path).transform(Transform::Count)),
         "Use `line * count`"),
        (PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Path).transform(Transform::Count)),
         "Use `line * mean`"),
    ] {
        let d = check(&spec, &data());
        assert_eq!(d.len(), 1, "{:?}", msgs(&d));
        assert!(d[0].message.contains(offer), "{:?}", d[0]);
    }
}

/// **A flow in `polar()` is refused once, in words true of every layer.** The
/// refusal said "the bands bent round a rim" for a `zone`, which draws the
/// stages' slots, and a `text`, which draws their names, once per layer.
#[test]
fn a_flow_in_polar_is_refused_once_for_every_layer() {
    let polar = || CoordSpace::Polar(crate::ir::PolarView::default());
    let flow = |m: Mark| Layer::new(m).flow(&["continent", "region"]);
    let spec = PlotSpec::new().data("t").coord(polar())
        .layer(flow(Mark::Ribbon)).layer(flow(Mark::Zone));
    let d = check(&spec, &data());
    let said: Vec<_> = d.iter().filter(|x| x.message.contains("chord diagram")).collect();
    assert_eq!(said.len(), 1, "{:?}", msgs(&d));
    assert!(said[0].message.contains("a flow bent round a rim")
        && !said[0].message.contains("bands"), "{:?}", said[0]);
}

/// **A brush on a flow names a column every band holds one value of**
/// (2026-10-03). A stage passes, and so does a column of categories that
/// colors the bands, since it splits each band into parts that hold one value
/// each. A column of categories that is neither would cut across the bands,
/// and a number cannot split one at all, so both are refused with what to
/// brush instead. Bare `brush` passes on a flow with no bound count: the
/// reader names the column by clicking one of its slots.
#[test]
fn a_brush_on_a_flow_names_a_stage_or_a_column_that_splits_its_bands() {
    let flow = |m: Mark| Layer::new(m).flow(&["continent", "region"]);
    let flows = || PlotSpec::new().data("t").y("gdp")
        .layer(flow(Mark::Ribbon)).layer(flow(Mark::Zone));
    let unsupported = |spec: &PlotSpec| check(spec, &data()).into_iter()
        .filter(|x| x.message.contains("on a flow")).collect::<Vec<_>>();

    let stage = flows().brush(crate::ir::BrushDef::new("region").levels(vec!["North".into()]));
    let d = check(&stage, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "a stage is brushed: {:?}", msgs(&d));
    assert!(d.iter().all(|x| !x.message.contains("drawn whole")),
        "every flow layer answers, so none is reported left whole: {:?}", msgs(&d));

    let mut colored = flows();
    colored.layers[0] = flow(Mark::Ribbon).encode(Channel::Color, "continent");
    let split = colored.brush(crate::ir::BrushDef::new("continent"));
    assert!(unsupported(&split).is_empty(), "a coloring column is brushed too");

    let measured = flows().brush(crate::ir::BrushDef::new("life").at(4.0, 5.0));
    let said = unsupported(&measured);
    assert_eq!(said.len(), 1, "{:?}", msgs(&check(&measured, &data())));
    assert_eq!(said[0].kind, DiagnosticKind::Unsupported);
    assert!(said[0].message.contains("`life` measures")
        && said[0].message.contains("brush(continent, at = ...)")
        && !said[0].message.contains("`color` or `pattern`"),
        "a number is told to brush a stage, never to color the bands: {:?}", said[0]);

    let other = Layer::new(Mark::Ribbon).flow(&["continent", "continent2"]);
    let mut d = data();
    let t = d.remove("t").unwrap();
    let t = t.with_str("continent2", vec!["x".into(), "y".into(), "x".into()]);
    d.insert("t".to_string(), t);
    let across = PlotSpec::new().data("t").y("gdp").layer(other)
        .brush(crate::ir::BrushDef::new("region").levels(vec!["North".into()]));
    let said: Vec<_> = check(&across, &d).into_iter()
        .filter(|x| x.message.contains("on a flow")).collect();
    assert_eq!(said.len(), 1, "a column of categories that is not a stage: {said:?}");
    assert!(said[0].message.contains("map `region` to the `ribbon` layer's `color` or `pattern`"),
        "{:?}", said[0]);

    let tally = PlotSpec::new().data("t").layer(flow(Mark::Ribbon)).brush(crate::ir::BrushDef::positions());
    let d = check(&tally, &data());
    assert!(!d.iter().any(|x| x.is_fatal()),
        "a bare brush on a flow needs no bound position: {:?}", msgs(&d));
}

/// **A shared flow draws in `polar()`, and a stage flow there points at it**
/// (2026-10-03). Bent, a stage flow keeps a ring or an angle per stage, a
/// circular alluvial, so it refuses as unbuilt and names `same_places = TRUE` for two
/// columns that name one set of places; a shared flow's one axis bends into the
/// ring, the chord diagram. A shared flow joins two columns, and a third is
/// refused. A brush on the flow's own `name` passes, though no table has it.
/// **A flow refuses what it drew wrong, and its advice draws** (2026-11-26, found
/// by the Flow chapter's fact check). A log scale on the amount drew the linear
/// picture under impossible ticks; layers naming other stages drew a stage with no
/// bands; a shared flow whose columns declare two orders dropped one; `order()`
/// advised binding a category, which a flow refuses; and `polar()` advised a
/// chord diagram of columns that name no place in common.
#[test]
fn a_flows_weight_is_a_column_and_count_is_the_row_count_on_either_axis() {
    // A flow's `y` names its weight, so a misspelled one is refused as `x`'s
    // always was, instead of drawing every row as 1 (ruled 2026-11-26). `count`,
    // on a table with no such column, is the number of rows on each path, so
    // `x(count)` runs a flow of one row per person from top to bottom.
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let table = HashMap::from([(
        "f".to_string(),
        DataFrame::new()
            .with_str("from", names(&["a", "a", "b", "c"]))
            .with_str("to", names(&["b", "c", "c", "a"]))
            .with_float("n", vec![1.0, 2.0, 3.0, 4.0]),
    )]);
    let fatal = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &table).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let flow = |m: Mark| Layer::new(m).flow(&["from", "to"]);
    for spec in [
        PlotSpec::new().data("f").y("nn").layer(flow(Mark::Ribbon)),
        PlotSpec::new().data("f").x("nn").layer(flow(Mark::Ribbon)),
        PlotSpec::new().data("f").y("nn").layer(flow(Mark::Zone)).layer(flow(Mark::Text)),
    ] {
        assert!(fatal(&spec).iter().any(|m| m.contains("`nn`") && m.contains("not in the data")),
            "{:?}", fatal(&spec));
    }
    for spec in [
        PlotSpec::new().data("f").y("n").layer(flow(Mark::Ribbon)),
        PlotSpec::new().data("f").x("n").layer(flow(Mark::Ribbon)),
        PlotSpec::new().data("f").y("count").layer(flow(Mark::Ribbon)).layer(flow(Mark::Zone)),
        PlotSpec::new().data("f").x("count").layer(flow(Mark::Ribbon)).layer(flow(Mark::Zone)),
    ] {
        assert!(fatal(&spec).is_empty(), "{:?}", fatal(&spec));
    }
    let down = PlotSpec::new().data("f").x("count").layer(flow(Mark::Ribbon));
    assert!(super::flow_runs_down(&down, &down.layers[0]));

    // Off the axes that `count` is no misspelling: each use says where it belongs,
    // in one message.
    let named = PlotSpec::new().data("f")
        .layer(flow(Mark::Zone)).layer(flow(Mark::Text).encode(Channel::Label, "count"));
    let said = fatal(&named);
    assert!(said.iter().any(|m| m.contains("write `label(name)`, not `label(count)`")), "{said:?}");
    assert!(!said.iter().any(|m| m.contains("Check the spelling")), "{said:?}");
    let painted = PlotSpec::new().data("f").layer(flow(Mark::Ribbon).encode(Channel::Color, "count"));
    let said = fatal(&painted);
    assert!(said.len() == 1 && said[0].contains("names the number of rows on each path"), "{said:?}");
}

#[test]
fn a_flow_refuses_a_log_amount_other_stages_and_two_shared_orders() {
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let table = HashMap::from([(
        "f".to_string(),
        DataFrame::new()
            .with_str("from", names(&["a", "a", "b", "c"]))
            .with_str("to", names(&["b", "c", "c", "a"]))
            .with_str("kind", names(&["p", "q", "p", "q"]))
            .with_float("n", vec![1.0, 2.0, 3.0, 4.0]),
    )]);
    let fatal = |spec: &PlotSpec, data: &HashMap<String, DataFrame>| -> Vec<String> {
        check(spec, data).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let stage = |m: Mark, s: &[&str]| Layer::new(m).flow(s);

    // A log scale on the amount, on either axis.
    let log = PlotSpec::new().data("f").y_scaled("n", ScaleType::Log)
        .layer(stage(Mark::Ribbon, &["from", "to"]));
    assert!(fatal(&log, &table).iter().any(|m| m.contains("cannot read a running total")),
        "{:?}", fatal(&log, &table));
    // A power scale, by the same argument (ruled 2026-12-02).
    let mut power = PlotSpec::new().data("f").layer(stage(Mark::Ribbon, &["from", "to"]));
    power.y = Some(ChannelDef::field("n").with_scale(ScaleType::Power).with_exponent(0.5));
    assert!(fatal(&power, &table).iter().any(|m| m.contains("A power scale cannot read a running total")),
        "{:?}", fatal(&power, &table));

    // Layers that name other stages, or the same stages in another order.
    for other in [&["from", "kind"][..], &["to", "from"][..]] {
        let mixed = PlotSpec::new().data("f").y("n")
            .layer(stage(Mark::Ribbon, &["from", "to"])).layer(stage(Mark::Zone, other));
        assert!(fatal(&mixed, &table).iter().any(|m| m.contains("share one computation")),
            "{other:?}: {:?}", fatal(&mixed, &table));
    }
    let same = PlotSpec::new().data("f").y("n")
        .layer(stage(Mark::Ribbon, &["from", "to"])).layer(stage(Mark::Zone, &["from", "to"]));
    assert!(fatal(&same, &table).is_empty(), "{:?}", fatal(&same, &table));

    // `order()` under a flow names the declaration and nothing a flow refuses.
    let ordered = PlotSpec::new().data("f").y("n").order("kind")
        .layer(stage(Mark::Ribbon, &["from", "to"]));
    let said = fatal(&ordered, &table);
    assert!(said.iter().any(|m| m.contains("a flow has none") && m.contains("declare")
        && !m.contains("Bind a category")), "{said:?}");

    // `polar()` offers the chord diagram with these columns, which share places.
    let bent = PlotSpec::new().data("f").y("n").coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(stage(Mark::Ribbon, &["from", "to"]));
    assert!(msgs(&check(&bent, &table)).iter()
        .any(|m| m.contains("`from` and `to` name one set of places")), "{:?}", msgs(&check(&bent, &table)));

    // A shared flow whose two columns declare different orders.
    let abc = names(&["a", "b", "c"]);
    let cba = names(&["c", "b", "a"]);
    let declared = HashMap::from([(
        "f".to_string(),
        DataFrame::new()
            .with_levels("from", names(&["a", "a", "b", "c"]), abc.clone())
            .with_levels("to", names(&["b", "c", "c", "a"]), cba)
            .with_float("n", vec![1.0, 2.0, 3.0, 4.0]),
    )]);
    let mut shared = Layer::new(Mark::Ribbon).flow(&["from", "to"]);
    shared.flow.as_mut().unwrap().same_places = true;
    let two = PlotSpec::new().data("f").x("n").layer(shared.clone());
    assert!(fatal(&two, &declared).iter().any(|m| m.contains("declare different orders")),
        "{:?}", fatal(&two, &declared));
    let one = HashMap::from([(
        "f".to_string(),
        DataFrame::new()
            .with_levels("from", names(&["a", "a", "b", "c"]), abc.clone())
            .with_levels("to", names(&["b", "c", "c", "a"]), abc)
            .with_float("n", vec![1.0, 2.0, 3.0, 4.0]),
    )]);
    assert!(fatal(&two, &one).is_empty(), "one order on both draws: {:?}", fatal(&two, &one));
}

#[test]
fn a_shared_flow_draws_in_polar_and_joins_two_columns() {
    let polar = || CoordSpace::Polar(crate::ir::PolarView::default());
    let shared = |m: Mark| Layer::new(m).flow_shared("continent", "region");
    let chord = PlotSpec::new().data("t").y("gdp").coord(polar())
        .layer(shared(Mark::Ribbon)).layer(shared(Mark::Zone));
    let d = check(&chord, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "the chord diagram draws: {:?}", msgs(&d));

    let stage = PlotSpec::new().data("t").y("gdp").coord(polar())
        .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"]));
    let said = msgs(&check(&stage, &data()));
    // `continent` and `region` name no place in common, so the chord diagram is
    // offered in general terms, never as `flow(continent, region)` with `same_places`
    // (2026-11-26: that advice drew a ring of unrelated places).
    assert!(said.iter().any(|m| m.contains("a ring for each stage")
        && m.contains("needs two columns that name one set of places")
        && !m.contains("`flow(continent, region)` with `same_places`")), "{said:?}");

    let mut three = Layer::new(Mark::Ribbon).flow(&["continent", "region", "life"]);
    three.flow.as_mut().unwrap().same_places = true;
    let said = msgs(&check(&PlotSpec::new().data("t").y("gdp").layer(three), &data()));
    assert!(said.iter().any(|m| m.contains("between two columns only")), "{said:?}");

    let named = PlotSpec::new().data("t").y("gdp").layer(shared(Mark::Ribbon))
        .brush(crate::ir::BrushDef::new("name").levels(vec!["Asia".into()]));
    let d = check(&named, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "a brush on `name`: {:?}", msgs(&d));
}

/// **A shared or layered flow's names are not moved, so `repel` there is
/// refused** (ruled 2026-10-04 for the shared flow; the layered flow drew the
/// same bytes too). A stage flow's names sit in their slots,
/// where `repel` moves them, so it stays legal there.
#[test]
fn repel_on_a_shared_or_layered_flows_names_is_refused() {
    let names = |l: Layer| l.transform(Transform::Repel).encode(Channel::Label, "name");
    let arcs = PlotSpec::new().data("t").y("gdp")
        .layer(Layer::new(Mark::Zone).flow_shared("continent", "region"))
        .layer(names(Layer::new(Mark::Text).flow_shared("continent", "region")));
    let said = msgs(&check(&arcs, &data()));
    assert!(said.iter().any(|m| m.contains("the names of a flow with `same_places` set to true are not moved")
        && m.contains("`theme(width = )`") && m.contains("`polar()`")), "{said:?}");

    // A layered flow's names stand beside their slots, placed the same way.
    let layered = |m: Mark| {
        let mut l = Layer::new(m).flow(&["continent", "region"]);
        l.flow.as_mut().unwrap().layered = true;
        l
    };
    let sankey = PlotSpec::new().data("t").y("gdp")
        .layer(layered(Mark::Zone)).layer(names(layered(Mark::Text)));
    let said = msgs(&check(&sankey, &data()));
    assert!(said.iter().any(|m| m.contains("the names of a flow with `layered` set to true are not moved")
        && m.contains("`theme(height = )`")), "{said:?}");

    let stages = PlotSpec::new().data("t").y("gdp")
        .layer(Layer::new(Mark::Zone).flow(&["continent", "region"]))
        .layer(names(Layer::new(Mark::Text).flow(&["continent", "region"])));
    let said = msgs(&check(&stages, &data()));
    assert!(!said.iter().any(|m| m.contains("names are not moved")), "{said:?}");
}

/// **`style(nudge = )` on those names is refused too** (2026-12-22): it asks for the same
/// move by hand, and drew the same picture. A stage flow's names it does move.
#[test]
fn nudge_on_a_shared_or_layered_flows_names_is_refused() {
    let says = |l: fn(Mark) -> Layer, polar: bool| {
        let mut names = l(Mark::Text).encode(Channel::Label, "name");
        names.style.nudge = Some("up".into());
        let spec = PlotSpec::new().data("t").y("gdp").layer(l(Mark::Zone)).layer(names);
        let spec = if polar { spec.coord(crate::ir::CoordSpace::Polar(Default::default())) } else { spec };
        msgs(&check(&spec, &data())).into_iter().filter(|m| m.contains("nudge")).collect::<Vec<_>>()
    };
    let shared: fn(Mark) -> Layer = |m| Layer::new(m).flow_shared("continent", "region");
    let layered: fn(Mark) -> Layer = |m| Layer::new(m).flow_layered("continent", "region");
    for polar in [false, true] {
        let said = says(shared, polar);
        assert!(said.len() == 1 && said[0].contains("`style(angle = )`"), "{said:?}");
    }
    let said = says(layered, false);
    assert!(said.len() == 1 && said[0].contains("`style(background = \"white\")`"), "{said:?}");
    let said = says(|m| Layer::new(m).flow(&["continent", "region"]), false);
    assert!(said.is_empty(), "a stage flow's names move: {said:?}");
}

/// **A shared or layered flow draws no axis, so naming one or setting its ticks is
/// refused** (2026-12-22, from the ruling of 2026-10-03 that neither axis carries a name
/// or a number). `x_label()` reached only the plot's spoken name, `tick_count`
/// nothing. A stage flow has both axes and takes all three.
#[test]
fn naming_an_axis_a_flow_does_not_draw_is_refused() {
    use crate::ir::ChannelDef;
    let shared: fn(Mark) -> Layer = |m| Layer::new(m).flow_shared("continent", "region");
    let layered: fn(Mark) -> Layer = |m| Layer::new(m).flow_layered("continent", "region");
    let stages: fn(Mark) -> Layer = |m| Layer::new(m).flow(&["continent", "region"]);
    for (l, refused) in [(shared, true), (layered, true), (stages, false)] {
        // Two layers, one message each: the plot says it once.
        let plain = || PlotSpec::new().data("t").y("gdp").layer(l(Mark::Ribbon)).layer(l(Mark::Zone));
        let mut counted = plain();
        counted.y = Some(ChannelDef::field("gdp").with_tick_count(3));
        // One answer for stated ticks: offering `tick_count` would send the reader to
        // a word refused here too.
        if refused {
            let mut placed = PlotSpec::new().data("t").layer(l(Mark::Ribbon));
            placed.x = Some(ChannelDef::field("gdp").with_ticks(vec![1.0, 2.0]));
            let said: Vec<String> = msgs(&check(&placed, &data())).into_iter()
                .filter(|m| m.contains("ticks = ")).collect();
            assert!(said.len() == 1 && said[0].contains("Drop `ticks`"), "{said:?}");
        }
        for (word, spec) in [
            ("x_label", plain().x_label("Billions")), ("y_label", plain().y_label("Billions")),
            ("tick_count", counted),
        ] {
            let said: Vec<String> = msgs(&check(&spec, &data())).into_iter()
                .filter(|m| m.contains("draws no axis")).collect();
            assert_eq!(said.len(), usize::from(refused), "{word}: {said:?}");
            assert!(said.iter().all(|m| m.contains(&format!("Drop `{word}"))), "{said:?}");
        }
        assert!(!check(&plain().title("Trade"), &data()).iter().any(|d| d.is_fatal()));
    }
}

/// **A layered flow is the Sankey diagram, between two columns, drawn flat**
/// (2026-10-03). It draws with a brush on `name`, and with `same_places = TRUE`
/// beside it (2026-11-27: its columns name the same places too); a third column
/// and `polar()` are refused, and links that form a cycle are refused with the
/// cycle named and the shared flow offered.
#[test]
fn a_layered_flow_is_flat_between_two_columns_and_has_no_cycle() {
    let layered = |m: Mark| Layer::new(m).flow_layered("continent", "region");
    let sankey = PlotSpec::new().data("t").y("gdp").layer(layered(Mark::Ribbon)).layer(layered(Mark::Zone))
        .brush(crate::ir::BrushDef::new("name").levels(vec!["Asia".into()]));
    let d = check(&sankey, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "the Sankey diagram draws: {:?}", msgs(&d));

    let mut both = layered(Mark::Ribbon);
    both.flow.as_mut().unwrap().same_places = true;
    let d = check(&PlotSpec::new().data("t").y("gdp").layer(both.clone()), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "same_places beside layered draws: {:?}", msgs(&d));
    assert!(both.flow_is_layered() && !both.flow_is_shared(), "it is the layered flow");
    // The two layers of one Sankey may say it differently and still agree (2f).
    let mixed = PlotSpec::new().data("t").y("gdp").layer(both).layer(layered(Mark::Zone));
    let d = check(&mixed, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));

    let mut three = Layer::new(Mark::Ribbon).flow(&["continent", "region", "life"]);
    three.flow.as_mut().unwrap().layered = true;
    let said = msgs(&check(&PlotSpec::new().data("t").y("gdp").layer(three), &data()));
    assert!(said.iter().any(|m| m.contains("`layered` set to true and 3 columns")), "{said:?}");

    let bent = PlotSpec::new().data("t").y("gdp").layer(layered(Mark::Ribbon))
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()));
    let said = msgs(&check(&bent, &data()));
    assert!(said.iter().any(|m| m.contains("a flow with `layered` set to true in `polar()`")), "{said:?}");

    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let ring = HashMap::from([("r".to_string(), DataFrame::new()
        .with_str("a", s(&["A", "B", "C"])).with_str("b", s(&["B", "C", "A"]))
        .with_float("n", vec![1.0, 2.0, 3.0]))]);
    let looped = PlotSpec::new().data("r").y("n")
        .layer(Layer::new(Mark::Ribbon).flow_layered("a", "b"));
    let d = check(&looped, &ring);
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("A → B → C → A")
        && x.message.contains("Set `same_places` to true in place of `layered`: `flow(a, b)`")),
        "{:?}", msgs(&d));
}

/// **A transform written twice is told so once.** The pair sentences were written
/// for two different transforms: `mean * mean` was offered "`bar * mean` or `bar *
/// mean`", and `proportion * proportion` was told about `stack(share = TRUE)`.
#[test]
fn a_transform_written_twice_is_told_so_once() {
    for (mark, t) in [
        (Mark::Bar, Transform::Mean), (Mark::Bar, Transform::Sum), (Mark::Bar, Transform::Count),
        (Mark::Bar, Transform::Bin), (Mark::Area, Transform::Density),
        (Mark::Bar, Transform::Proportion), (Mark::Interval, Transform::Range),
    ] {
        let layer = Layer::new(mark.clone()).transform(t.clone()).transform(t.clone());
        let d = check(&PlotSpec::new().data("t").x("continent").y("life").layer(layer), &data());
        let n = transform_name(&t);
        let said: Vec<_> = d.iter().filter(|x| x.message.contains(&format!("names `{n}` twice")))
            .collect();
        assert_eq!(said.len(), 1, "{t:?}: {:?}", msgs(&d));
        assert!(said[0].message.ends_with(&format!("Keep one: `{} * {n}`.", mark_name(&mark))),
            "{:?}", said[0]);
        assert!(d.iter().all(|x| !x.message.contains("stack(share = TRUE)")
            && !x.message.contains(&format!("or `{} * {n}`", mark_name(&mark)))),
            "{t:?}: {:?}", msgs(&d));
    }
}

/// **No message the engine writes spells R's `TRUE` or `FALSE`.** The engine
/// speaks to four languages and those two words are R's alone, so a Python,
/// Julia or JavaScript reader told to write `same_places = TRUE` is told to write R.
/// 0.4.0 put such settings into words ("with its `share` set to true"), and
/// 0.5.0's flow and axis messages brought the spelling back in nine places,
/// found only by asking every new refusal in all four bindings. A message is
/// built in many places, so this reads the source rather than the messages: every
/// line outside comments and outside each file's tests, in every crate. A module's
/// own `tests.rs` is tests from its first line, so it is not read at all.
///
/// R's vector, `c(...)`, is R's alone in the same way (ruled 2026-12-14): the
/// refusal of `reverse` on a categorical color offered `palette(c(name =
/// "tomato", …))` to every reader from 0.6.5, and the test bed's column for it
/// was read past three times. So code quoted in a message, `` `c( `` or `(c(`,
/// is refused here too.
#[test]
fn no_engine_message_spells_r_true_or_false() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_name().is_some_and(|n| n != "tests.rs")
            {
                out.push(path);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "../gog-cli/src", "../gog-wasm/src"] {
        walk(&root.join(dir), &mut files);
    }
    assert!(files.len() > 20, "the walk found {} files; it is looking in the wrong place",
        files.len());
    let word = |line: &str, w: &str| line.match_indices(w).any(|(i, _)| {
        let before = line[..i].chars().last();
        let after = line[i + w.len()..].chars().next();
        let joins = |c: char| c.is_alphanumeric() || c == '_';
        !before.is_some_and(joins) && !after.is_some_and(joins)
    });
    let mut found = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (n, line) in text.lines().enumerate() {
            // A file's tests begin at its unindented `#[cfg(test)]`; an indented
            // one marks a single helper and the scan reads on past it.
            if line.starts_with("#[cfg(test)]") {
                break;
            }
            let code = line.trim_start();
            if !code.starts_with("//") && (word(code, "TRUE") || word(code, "FALSE")
                || code.contains("`c(") || code.contains("(c("))
            {
                found.push(format!("{}:{}: {code}", file.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "an engine message spells R's TRUE, FALSE or c(...); say the \
        setting in words, as in \"with its `share` set to true\", and name values in \
        words, as in \"such as Asia as \\\"tomato\\\"\":\n{}", found.join("\n"));
}

/// **Every Unsupported refusal says the sentence is valid grammar** (ruled
/// 2026-12-16). The kernel card and the design laws tell a reader that this is
/// how the two kinds of refusal are told apart, and 11 of the 48 Unsupported
/// messages did not say it: `play(year, decimals = 1)` read "gog does not round
/// the numbers `play` prints yet", and `rule * floor` opened "cannot lie on the
/// cube's floor", in the words of a rule of the grammar. Read from the source, as
/// the test above reads it, because most of these messages are built where no
/// test reaches: each place that builds a diagnostic of that kind is followed to
/// the end of its statement, or back to the `let message` it pushes by name.
/// Nor does one promise a schedule, which §12 ruled out on 2026-09-28: the
/// eleven reworded ones first ended in "yet", and the guard reads for it.
#[test]
fn every_unsupported_message_says_valid_grammar() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_name().is_some_and(|n| n != "tests.rs")
            {
                out.push(path);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "../gog-cli/src", "../gog-wasm/src"] {
        walk(&root.join(dir), &mut files);
    }
    let (mut sites, mut found) = (0usize, Vec::new());
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        let lines: Vec<&str> =
            text.lines().take_while(|l| !l.starts_with("#[cfg(test)]")).collect();
        for (i, line) in lines.iter().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") || !code.contains("DiagnosticKind::Unsupported") {
                continue;
            }
            // A comparison or a pattern names the kind and builds nothing.
            if code.contains("matches!") || code.contains("==") || code.contains("!=") {
                continue;
            }
            // `z_refusal_kind` chooses the kind and `z_refusal` words it: asserted
            // below, mark by mark.
            if code == "_ => DiagnosticKind::Unsupported," {
                continue;
            }
            sites += 1;
            let mut said = String::new();
            for l in &lines[i..] {
                said.push_str(l);
                said.push('\n');
                let t = l.trim_end();
                if t.ends_with(';') || t.ends_with("),") {
                    break;
                }
            }
            if said.contains("message })") || said.contains(" message }") {
                if let Some(start) = lines[..i].iter().rposition(|l| l.contains("let message =")) {
                    said = lines[start..i].join("\n");
                }
            }
            if !said.contains("valid grammar") {
                found.push(format!("{}:{}: {}", file.display(), i + 1, code));
            }
            // Nor does it promise a schedule (§12, ruled 2026-09-28): "yet", "for
            // now" and "until then" read as a date the engine has not set.
            let words = said.replace(['\\', '\n'], " ");
            let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
            for promise in [" yet", "for now", "until then", "Until then"] {
                if words.contains(promise) {
                    found.push(format!("{}:{}: says \"{}\"", file.display(), i + 1,
                        promise.trim()));
                }
            }
        }
    }
    assert!(sites > 40, "the scan found {sites} Unsupported diagnostics; it is reading the \
        wrong place");
    for m in crate::legality::matrix::ALL_MARKS.iter() {
        if z_refusal_kind(m) == DiagnosticKind::Unsupported {
            let msg = z_refusal(m, "h");
            if !msg.contains("valid grammar") || msg.contains(" yet") {
                found.push(format!("z_refusal({m:?}): {msg}"));
            }
        }
    }
    assert!(found.is_empty(), "an Unsupported refusal does not say the sentence is valid \
        grammar, which is how a reader tells it from an Illegal one, or it promises a \
        schedule:\n{}", found.join("\n"));
}

/// **A zone's ● cells are the ways it learns its sides, and a tally is not one**
/// (ruled 2026-12-16). `count` and `proportion` were `Required` on `zone`, so the
/// combinations grid gave them the ● its legend reads as "one way to give it its
/// sides", and the `group` refusal listed them among the transforms that give a
/// zone its sides, while `zone * count` over two uneven numbers is refused for
/// having no cells. They count into the positions' cells, as `sum` does.
#[test]
fn a_zone_takes_its_sides_from_what_cuts_or_names_them_not_from_a_tally() {
    use crate::legality::matrix::USER_TRANSFORMS;
    let sides: Vec<&str> = USER_TRANSFORMS.iter()
        .filter(|t| mark_takes_transform(&Mark::Zone, t) == TransformLegality::Required)
        .map(transform_name)
        .collect();
    assert_eq!(sides, ["bin", "density", "contour", "bounds", "partition", "flow"]);
    for t in [Transform::Count, Transform::Proportion, Transform::Sum, Transform::Mean] {
        assert_eq!(mark_takes_transform(&Mark::Zone, &t), TransformLegality::Combines, "{t:?}");
    }
    let grouped = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).encode(Channel::Group, "region"));
    let d = check(&grouped, &data());
    let m = d.iter().find(|x| x.message.contains("never takes its sides from a group of rows"))
        .unwrap_or_else(|| panic!("no group refusal: {:?}", msgs(&d)));
    assert!(m.message.contains("`bin`, `density`, `contour`, `bounds`, `partition` and `flow`")
        && !m.message.contains("`count`") && !m.message.contains("`proportion`"),
        "{}", m.message);
}

/// **A channel a mark does not have is refused toward the marks that do.** The
/// mapping refusal and its `style()` sibling said "use a mark that has one" and
/// named none. The list is read off `rule_for`, and no refused pair ends on an
/// empty one.
#[test]
fn a_missing_feature_is_refused_toward_the_marks_that_have_it() {
    for m in ALL_MARKS.iter().filter(|m| is_drawable(m)) {
        for c in &ALL_CHANNELS {
            let r = rule_for(m, c);
            if r.obligation == Obligation::Cannot {
                assert!(!marks_that_take(c, true).is_empty(), "{m:?} {c:?}: nothing maps it");
            }
            if !r.settable && matches!(c, Channel::Color | Channel::Size | Channel::Shape
                | Channel::Pattern | Channel::Opacity) {
                assert!(!marks_that_take(c, false).is_empty(), "{m:?} {c:?}: nothing sets it");
            }
        }
    }
    let d = check(&base().layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
        .encode(Channel::Pattern, "continent")), &scatter_data());
    // Only the marks that would draw these rows with a pattern are named
    // (2026-11-12): an interval and a ribbon need a pair transform, a rule takes
    // one position and a zone a slot or a pair, so none of them draws `x(gdp) +
    // y(life)` as it stands (a scatter; a grid's numbers would give the zone cells).
    assert!(d.iter().any(|x| x.message.contains("cannot be bound to `text`")
        && x.message.contains("use a mark that maps it: `bar` or `box`.")), "{:?}", msgs(&d));
    // That table holds one row to a continent, where a stroke split by it draws
    // nothing (2026-12-21). With two, the strokes are named too.
    let d = check(&base().layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
        .encode(Channel::Pattern, "continent")), &two_per_continent());
    assert!(d.iter().any(|x| x.message.contains("cannot be bound to `text`")
        && ["`line`", "`area`", "`step`", "`path`"].iter().all(|m| x.message.contains(m))),
        "{:?}", msgs(&d));
    let mut sized = Layer::new(Mark::Area);
    sized.style.size = Some(3.0);
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life").layer(sized), &data());
    assert!(d.iter().any(|x| x.message.contains("has no size to set. Remove it, or use a mark \
        that has one: `point`")), "{:?}", msgs(&d));
    // A bar's size is a spike's width, so it is not offered where a bar is a solid.
    assert!(!d.iter().any(|x| x.message.contains("`bar`")), "{:?}", msgs(&d));
}

/// **`play` on an `edge` is ◌, and the network's refusal is its one message.** An
/// edge is drawn under a layout or not at all, and a played layout is not built,
/// so the grid's ✅ promised a picture the gate always refused. The rule says ◌
/// now, and the general "would have no visual effect … remove it" stays out of
/// the way of the facet the network points to. A `point` still plays where it has
/// no layout, so its cell keeps ✅.
#[test]
fn play_on_an_edge_is_valid_grammar_the_engine_does_not_draw() {
    let r = rule_for(&Mark::Edge, &Channel::Play);
    assert!(r.obligation == Obligation::Can && r.renders.is_none(), "{r:?}");
    assert!(rule_for(&Mark::Point, &Channel::Play).renders.is_some());
    let spec = base().coord(CoordSpace::Network(crate::ir::NetworkView::default()))
        .layer(Layer::new(Mark::Edge).layout("continent", "region").encode(Channel::Play, "continent"));
    let d = check(&spec, &data());
    let m = msgs(&d);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Unsupported
        && x.message.contains("`play` under `layout` is valid grammar")
        && x.message.contains("`| facet()`")), "{m:?}");
    assert!(!m.iter().any(|x| x.contains("would have no visual effect")), "{m:?}");
}

/// **A graph-placed layer's bound position is refused by the graph alone.** An
/// `edge` bound to `x` was also told it "has no x feature" and sent to every
/// flat mark that maps `x`, beside the network's own refusal of the position.
#[test]
fn a_graph_placed_position_is_refused_by_the_graph_alone() {
    let net = || CoordSpace::Network(crate::ir::NetworkView::default());
    for (coord, layer) in [
        (net(), Layer::new(Mark::Edge).layout("continent", "region")),
        (net(), Layer::new(Mark::Edge)),
        (CoordSpace::Flat, Layer::new(Mark::Edge)),
        (CoordSpace::Flat, Layer::new(Mark::Edge).layout("continent", "region")),
    ] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life").coord(coord.clone())
            .layer(layer.clone());
        let d = check(&spec, &data());
        assert!(d.iter().any(Diagnostic::is_fatal), "{coord:?} {:?} drew", layer.transforms);
        assert!(d.iter().all(|x| !x.message.contains("cannot be bound to `edge`")),
            "{coord:?} {:?}: {:?}", layer.transforms, msgs(&d));
    }
}

/// **Every channel a type refusal offers takes that column on that mark.** The
/// hint was keyed on the channel alone: a numeric `pattern` on a `bar` was
/// offered `size` and `color`, both refused there, and `bar + color(<measure>)`
/// was offered nothing though `opacity` draws it. Checked over every drawable
/// mark and every aesthetic, by following each offer.
#[test]
fn every_channel_a_type_refusal_offers_draws() {
    let aesthetics = [Channel::Color, Channel::Size, Channel::Shape, Channel::Pattern,
                      Channel::Opacity];
    let column = |t: VarType| if t == VarType::Continuous { "gdp" } else { "continent" };
    let spec = |m: &Mark, c: &Channel, field: &str| {
        let mut base = PlotSpec::new().data("t").x("continent").y("life");
        if *m == Mark::Surface {
            base = PlotSpec::new().data("t").x("gdp").y("life").z("value");
        }
        base.layer(Layer::new(m.clone()).encode(c.clone(), field))
    };
    let mut offered = 0;
    for m in ALL_MARKS.iter().filter(|m| is_drawable(m) && **m != Mark::Edge) {
        for c in &aesthetics {
            for t in [VarType::Continuous, VarType::Discrete] {
                let r = rule_for(m, c);
                if r.obligation == Obligation::Cannot || r.accepts.accepts(t) {
                    continue;
                }
                for other in channels_that_carry(m, c, t) {
                    let ch = aesthetics.iter().find(|a| channel_name(a) == other).unwrap();
                    let d = check(&spec(m, ch, column(t)), &data());
                    assert!(d.iter().all(|x| !x.message.contains(&format!("`{other}(")) ||
                        !x.is_fatal()),
                        "{m:?}: `{}` refused {t:?} and offered `{other}`, refused too: {:?}",
                        channel_name(c), msgs(&d));
                    offered += 1;
                }
            }
        }
    }
    assert!(offered > 10, "the offers were exercised: {offered}");
    // The two recorded cases, whole. A bar's color takes numbers since 2026-12-03,
    // so the numeric case is a whisker's, whose color still takes categories only.
    let whisker = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Interval).transform(Transform::Range)
            .encode(Channel::Color, "gdp")), &data());
    assert!(whisker.iter().any(|x| x.message.contains(
        "Use `size` or `opacity` to show a continuous column")), "{:?}", msgs(&whisker));
    let bar = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).encode(Channel::Color, "gdp")), &data());
    assert!(bar.iter().all(|x| !x.is_fatal()), "a bar takes a numeric color: {:?}", msgs(&bar));
    let text = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
            .encode(Channel::Size, "continent")), &data());
    assert!(text.iter().any(|x| x.message.contains("Use `color` to distinguish categories")),
        "{:?}", msgs(&text));
}

/// **A numeric `color` splits nothing, so it gives `stack` and `dodge` no groups**
/// (ruled 2026-12-03, when a bar's color began to take numbers). Counted as a
/// split, `bar * count * stack + color(count)` would pass and pile nothing; the
/// refusal says why there are no groups and asks for a categorical column. With
/// a categorical color beside it, the pile has its groups.
#[test]
fn a_numeric_color_gives_stack_and_dodge_no_groups() {
    let counted = |offset: Transform, color: &str| PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).transform(offset)
            .encode(Channel::Color, color));
    for (offset, word) in [(Transform::Stack, "stack"), (Transform::Dodge, "dodge")] {
        let d = check(&counted(offset.clone(), "count"), &data());
        assert!(d.iter().any(|x| x.is_fatal()
            && x.message.contains(&format!("`bar * {word}` has no groups"))
            && x.message.contains("`color(count)` maps numbers, which give each `bar` one \
                color from the ramp and split nothing")
            && x.message.contains("`color(region)`")), "{word}: {:?}", msgs(&d));
        // A table's numeric column is judged by the table.
        let d = check(&PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(Mark::Bar).transform(Transform::Mean).transform(offset.clone())
                .encode(Channel::Color, "life")), &data());
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("maps numbers")),
                "{word}: {:?}", msgs(&d));
        let d = check(&counted(offset, "region"), &data());
        assert!(d.iter().all(|x| !x.is_fatal()), "{word}: {:?}", msgs(&d));
    }
}

#[test]
fn size_on_bar_is_illegal() {
    let spec = base().layer(Layer::new(Mark::Bar).encode(Channel::Size, "gdp"));
    assert_eq!(kinds(&check(&spec, &data())), vec![DiagnosticKind::Illegal]);
}

#[test]
fn opacity_spans_the_marks_with_parts_small_enough_to_hold_one_value() {
    // **The class, named mark by mark**, because the rule was never "regions refuse
    // it, glyphs take it": it is whether the mark has *parts* a per-row number can
    // land on. A `point` is one part per row and a `bar` one column per row, an
    // `edge`, an `interval` drawn from your own rows and a `rule` one stroke per
    // row (decided 2026-11-12), and a `surface` is a mesh of faces — small enough
    // to each hold one value, which is the same reading that lets a mesh take a
    // measured color where an `area` cannot.
    //
    // This test read `opacity_renders_on_point_and_bar` and named two marks, which
    // is how `surface` sat outside it while sitting inside the class: the sheet
    // could be moved from one side to the other and the assertion stayed green
    // either way. That is `border_spans_*`'s lesson, one channel over, and the
    // drift guard below is the half a hand-written list cannot be.
    // What a caller meets for one mark: the diagnostics that mention `opacity`,
    // and nothing else. Keyed on the message rather than on an empty list so that
    // every mark can be walked under one `base()` — a `surface` wants the cube and
    // an `edge` a layout, and their own minimum-syllable complaints are not what
    // is under test here. The column is numeric, so the categorical refusal cannot
    // fire and confuse the reading.
    let fade = |m: &Mark| -> Vec<DiagnosticKind> {
        let layer = Layer::new(m.clone()).encode(Channel::Opacity, "gdp");
        let layer = match m {
            Mark::Ribbon => layer.transform(Transform::Range),
            // A whisker drawn from rows of your own: `range` would replace the
            // rows, and the column check refuses that with a message of its own.
            Mark::Interval => {
                let mut l = layer.transform(Transform::Bounds);
                l.bounds = Some(crate::ir::BoundsSpec {
                    lower: Some("gdp".into()), upper: Some("life".into()), ..Default::default()
                });
                l
            }
            Mark::Text => layer.encode(Channel::Label, "continent"),
            _ => layer,
        };
        let spec = match m {
            Mark::Interval => PlotSpec::new().data("t").x("continent").layer(layer),
            Mark::Rule => PlotSpec::new().data("t").x("gdp").layer(layer),
            _ => base().layer(layer),
        };
        check(&spec, &data()).into_iter()
            .filter(|d| d.message.contains("`opacity`"))
            .map(|d| d.kind).collect()
    };

    // The strokes drawn through many rows join them: their opacity changes along
    // the stroke, segment by segment, as a measured color does (decided 2026-11-13).
    for m in [Mark::Point, Mark::Bar, Mark::Edge, Mark::Interval, Mark::Rule, Mark::Surface,
              Mark::Line, Mark::Step, Mark::Path] {
        assert!(fade(&m).is_empty(),
            "{m:?} has parts to fade, so a mapped opacity draws with no complaint");
    }
    // One region: a row is a *vertex of the boundary* rather than a part of its
    // own, and a region has no length to change along, so there is nothing for a
    // per-row value to vary across. Every one of these still takes
    // `style(opacity = )`, which is the whole of what `SET_ONLY` means.
    for m in [Mark::Area, Mark::Box, Mark::Ribbon, Mark::Zone] {
        assert!(fade(&m).contains(&DiagnosticKind::Illegal),
            "{m:?} refuses a mapped opacity with direction, met {:?}", fade(&m));
        assert!(rule_for(&m, &Channel::Opacity).settable,
            "{m:?} still takes a set opacity");
    }

    // And the drift guard the two lists cannot be: walk **every** mark and require
    // the diagnostic a caller actually meets to agree with what `rule_for` says —
    // which is what the book's generated grid prints and what `--rules` dumps. A
    // mark named in neither list above is invisible to both assertions.
    for m in &ALL_MARKS {
        let r = rule_for(m, &Channel::Opacity);
        let met = fade(m);
        let want = match (r.obligation, r.renders) {
            (Obligation::Cannot, _) => Some(DiagnosticKind::Illegal),
            (_, None) => Some(DiagnosticKind::Unsupported),
            (_, Some(_)) => None,
        };
        match want {
            None => assert!(met.is_empty(),
                "{m:?} renders a mapped opacity, so nothing should be said: {met:?}"),
            Some(k) => assert!(met.contains(&k),
                "{m:?} is {:?}/{:?} in the table, so a caller should meet {k:?}, met {met:?}",
                r.obligation, r.renders),
        }
    }
}

#[test]
fn size_and_opacity_on_a_line_give_the_same_verdict() {
    // Both change along the stroke (decided 2026-11-13), and they must give the
    // same answer here: differing would be a per-channel special case. A
    // measure draws with nothing fatal; a category is refused by both, since a
    // category on a stroke splits the series, which `color`, `group` and
    // `pattern` do.
    for ch in [Channel::Size, Channel::Opacity] {
        let measure = check(&base().layer(Layer::new(Mark::Line).encode(ch.clone(), "gdp")), &data());
        assert!(measure.iter().all(|d| !d.is_fatal()), "{ch:?}(gdp) on a line: {:?}", msgs(&measure));
        let category = check(&base().layer(Layer::new(Mark::Line).encode(ch.clone(), "continent")), &data());
        assert!(kinds(&category).contains(&DiagnosticKind::Illegal),
            "{ch:?}(continent) on a line is a category: {:?}", msgs(&category));
    }
}

#[test]
fn opacity_on_a_categorical_column_is_illegal() {
    let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Opacity, "continent"));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("needs a continuous"));
}

#[test]
fn categorical_x_works_for_both_point_and_bar() {
    // A categorical x is a strip plot for `point` and a category axis for
    // `bar`. Both must be accepted — gating it to one mark was a per-mark
    // special case, i.e. a Law of No Exceptions violation.
    for mark in [Mark::Point, Mark::Bar] {
        let spec = PlotSpec::new()
            .data("t")
            .x("continent")
            .y("life")
            .layer(Layer::new(mark.clone()));
        assert!(
            check(&spec, &data()).is_empty(),
            "categorical x should be legal for {:?}",
            mark
        );
    }
}

#[test]
fn categorical_y_works_for_both_point_and_bar() {
    // The mirror of the x case: a categorical y is a horizontal strip plot
    // for `point` and a horizontal category axis for `bar`. `point` refusing
    // it while `bar` accepted it was the same per-mark asymmetry categorical
    // x had — Law 2 (No Exceptions). `line` still refuses (its own test).
    for mark in [Mark::Point, Mark::Bar] {
        let spec = PlotSpec::new()
            .data("t")
            .x("life")
            .y("continent")
            .layer(Layer::new(mark.clone()));
        assert!(
            check(&spec, &data()).is_empty(),
            "categorical y should be legal for {:?}",
            mark
        );
    }
}

#[test]
fn synthesized_y_names_an_output_column_not_an_input() {
    // `bar * bin + x(height) + y(count)` — `count` is the name the transform
    // writes its output to, so it must not be checked against input columns.
    let spec = PlotSpec::new()
        .data("t")
        .x("gdp")
        .y("count")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    assert!(check(&spec, &data()).is_empty());
}

/// A **composed** `proportion` synthesizes nothing, so its `y` is an input name
/// and a misspelling of it must still be caught.
///
/// Found by a reader looking at a plot, which is twice in three sessions for
/// this corner. `bar * sum * proportion + x(continent) + y(pop)` — `pop` having
/// been renamed `population` in the book's own data — drew an **empty panel on
/// fabricated 0..1 axes**, exactly the failure `synthesizes_measure`'s doc
/// comment warns about, because `proportion` was still on its list of
/// inventors. The pair is what makes it obvious: dropping `proportion` from the
/// sentence refused correctly, and a word that measures nothing cannot turn a
/// misspelling into a legal name.
#[test]
fn a_composed_proportion_still_checks_the_column_it_rescales() {
    let missing = |ts: Vec<Transform>| {
        let mut layer = Layer::new(Mark::Bar);
        for t in ts { layer = layer.transform(t); }
        check(&PlotSpec::new().data("t").x("continent").y("nosuchcolumn").layer(layer), &data())
    };
    for ts in [
        vec![Transform::Sum],
        vec![Transform::Sum, Transform::Proportion],
        vec![Transform::Mean, Transform::Proportion],
    ] {
        let d = missing(ts.clone());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                    && x.message.contains("not in the data")),
            "`bar * {}` + y(nosuchcolumn) must refuse: {:?}",
            ts.iter().map(transform_name).collect::<Vec<_>>().join(" * "), msgs(&d));
    }
    // …and a *bare* `proportion` still names its own output, which is the
    // reading that put it on the inventors' list in the first place. Since
    // 2026-10-09 that name is the measure's, `proportion`, and no other.
    let bare = |y: &str| check(&PlotSpec::new().data("t").x("continent").y(y)
        .layer(Layer::new(Mark::Bar).transform(Transform::Proportion)), &data());
    assert!(bare("proportion").is_empty(), "`bar * proportion + y(proportion)` draws");
    assert!(bare("nosuchcolumn").iter().any(|x| x.message.contains("Write `y(proportion)`")),
        "{:?}", msgs(&bare("nosuchcolumn")));
}

#[test]
fn missing_y_is_illegal_unless_a_transform_synthesizes_it() {
    let spec = PlotSpec::new()
        .data("t")
        .x("gdp")
        .layer(Layer::new(Mark::Point));
    assert_eq!(kinds(&check(&spec, &data())), vec![DiagnosticKind::Illegal]);

    let spec = PlotSpec::new()
        .data("t")
        .x("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    assert!(about_the_sentence(check(&spec, &data())).is_empty());
}

#[test]
fn a_color_passed_to_the_color_channel_points_at_style() {
    // `color("red")` is the natural first guess for setting a constant.
    // The quotes survive deparsing, so gog can tell a value from a column
    // name and say so, instead of sending the reader hunting for a typo.
    let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "\"red\""));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains(r#"style(color = "red")"#), "got: {}", d[0].message);
    assert!(!d[0].message.contains("spelling"), "got: {}", d[0].message);
}

#[test]
fn a_quoted_column_name_is_told_to_drop_the_quotes() {
    // Law 4: columns are bare names. Quoting one is a habit from other
    // R packages, not a typo, so the message names the real fix.
    let spec = PlotSpec::new()
        .data("t")
        .x("\"gdp\"")
        .y("life")
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("x(gdp)"), "got: {}", d[0].message);
}

#[test]
fn unknown_column_is_illegal() {
    let spec = PlotSpec::new()
        .data("t")
        .x("gdp")
        .y("lifeExp") // real column is `life`
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("not in the data"));
}

#[test]
fn color_on_point_takes_either_column_type() {
    // Was the last `accepts`/`renders` gap: `color` on `point` was declared
    // to take either type and drew only categories. A numeric column now
    // takes the sequential ramp.
    for field in ["gdp", "continent"] {
        let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, field));
        assert!(
            check(&spec, &data()).is_empty(),
            "color({field}) should render: {:?}",
            check(&spec, &data())
        );
    }
}

#[test]
fn a_stroke_takes_a_measured_color_width_and_opacity_alike() {
    // One rule for the three properties of one stroke (decided 2026-11-13,
    // reversing the 2026-07-25 split that let a measure vary only the color):
    // on every stroke drawn through many rows, a measure on `color`, `size` or
    // `opacity` changes along the stroke, and each still takes a setting.
    for m in [Mark::Line, Mark::Step, Mark::Path] {
        for ch in [Channel::Color, Channel::Size, Channel::Opacity] {
            let d = check(&base().layer(Layer::new(m.clone()).encode(ch.clone(), "gdp")), &data());
            assert!(d.iter().all(|x| !x.is_fatal()),
                "{m:?} should take a measured {ch:?}: {:?}", msgs(&d));
            assert!(rule_for(&m, &ch).settable, "{m:?} still takes a set {ch:?}");
        }
    }
}

#[test]
fn a_palette_with_nothing_to_color_is_refused_rather_than_dropped() {
    // It rendered byte for byte identically to the same sentence without it,
    // which is the silent drop §12 forbids and which the manual's Design Laws
    // chapter promises never happens in as many words. Inert for every other
    // channel too, measured rather than assumed, so there is no reading under
    // which the sentence means something.
    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.palette = PaletteDef::Named("okabe".into());
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("color(<column>)"), "name the fix: {}", d[0].message);
    assert!(d[0].message.contains("style(color"), "and the setting: {}", d[0].message);

    // A bound `color` is all it takes, from either scope — a plot-scoped one
    // reaches the layer, so the palette has something to hand out.
    let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
    spec.palette = PaletteDef::Named("okabe".into());
    assert!(check(&spec, &data()).is_empty(), "{:?}", msgs(&check(&spec, &data())));

    // And the default palette says nothing, since every plot carries one.
    let plain = base().layer(Layer::new(Mark::Point));
    assert!(check(&plain, &data()).is_empty(), "{:?}", msgs(&check(&plain, &data())));
}

#[test]
fn a_palette_must_match_the_kind_of_column_it_colors() {
    // A palette is chosen for a column. Asking for the wrong kind is a
    // mistake worth naming, not something to silently resolve either way.
    let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "gdp"));
    spec.palette = PaletteDef::Named("okabe".into());
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("one color per category"), "got: {}", d[0].message);
    assert!(d[0].message.contains("viridis"), "should name the ramps: {}", d[0].message);

    let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
    spec.palette = PaletteDef::Named("viridis".into());
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("sequential ramp"), "got: {}", d[0].message);
}

#[test]
fn the_gray_refusal_names_the_channel_the_mark_takes() {
    // `gray` on categories is a print figure, and the refusal names the channel
    // that separates them without color. It named `pattern` on a point plot,
    // which a point refuses; the point's own answer is `shape`.
    let gray = |layers: Vec<Layer>| {
        let mut spec = base();
        for l in layers {
            spec = spec.layer(l.encode(Channel::Color, "continent"));
        }
        spec.palette = PaletteDef::Named("gray".into());
        let d = check(&spec, &data());
        d.iter().find(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("`palette(\"gray\")` is a sequential ramp"))
            .unwrap_or_else(|| panic!("the gray refusal: {:?}", msgs(&d)))
            .message.clone()
    };
    let point = gray(vec![Layer::new(Mark::Point)]);
    assert!(point.contains("`shape(<column>)`") && !point.contains("pattern("), "{point}");
    let line = gray(vec![Layer::new(Mark::Line)]);
    assert!(line.contains("`pattern(<column>)`") && !line.contains("shape("), "{line}");
    // Two marks wanting two channels are each named.
    let both = gray(vec![Layer::new(Mark::Line), Layer::new(Mark::Point)]);
    assert!(both.contains("`pattern(<column>)` on the `line` layer")
        && both.contains("`shape(<column>)` on the `point` layer"), "{both}");
    // A mark with neither gets no print sentence rather than a wrong one.
    let text = gray(vec![Layer::new(Mark::Text).encode(Channel::Label, "continent")]);
    assert!(!text.contains("black and white"), "{text}");
}

#[test]
fn the_ramps_are_accepted_for_the_column_they_suit() {
    for (field, pal) in [("gdp", "blue"), ("gdp", "viridis"), ("continent", "gog")] {
        let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, field));
        spec.palette = PaletteDef::Named(pal.into());
        assert!(check(&spec, &data()).is_empty(), "{pal} should suit {field}");
    }
}

#[test]
fn an_unset_palette_suits_either_column_type() {
    // `Auto` exists so "said nothing" and "asked for the categorical
    // palette" can differ: the first picks a ramp, the second is an error.
    for field in ["gdp", "continent"] {
        let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, field));
        assert!(matches!(spec.palette, PaletteDef::Auto));
        assert!(check(&spec, &data()).is_empty(), "auto should suit {field}");
    }
}

// -- a color bound to a level by name (spec §10) ---------------------

fn named(pairs: &[(&str, &str)]) -> PaletteDef {
    PaletteDef::Levels(LevelColors(
        pairs.iter().map(|(l, c)| (l.to_string(), c.to_string())).collect(),
    ))
}

fn palette_on(field: &str, palette: PaletteDef) -> Vec<Diagnostic> {
    let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, field));
    spec.palette = palette;
    check(&spec, &data())
}

#[test]
fn a_named_palette_that_names_every_level_is_accepted_in_any_order() {
    // The column meets them Asia, Europe, Africa; the names arrive in another
    // order, which is the whole reason to write them.
    let d = palette_on("continent", named(&[
        ("Africa", "seagreen"), ("Europe", "steelblue"), ("Asia", "tomato"),
    ]));
    assert!(d.is_empty(), "{:?}", msgs(&d));
}

#[test]
fn a_name_that_is_no_level_is_refused_with_the_levels_and_the_near_miss() {
    // The typo this rule exists for: it used to color Asia with some other
    // color and say nothing.
    let d = palette_on("continent", named(&[
        ("Asai", "tomato"), ("Europe", "steelblue"), ("Africa", "seagreen"),
    ]));
    // One refusal, not two: the misspelling also leaves Asia without a name,
    // and saying so as well would send the reader to add a second entry.
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    let m = &d[0].message;
    assert!(m.contains("names \"Asai\"") && m.contains("`continent` has no category called that"), "{m}");
    assert!(m.contains("Did you mean \"Asia\"?"), "the near miss is named: {m}");
    assert!(m.contains("\"Asia\", \"Europe\", and \"Africa\""), "the levels, in the column's order: {m}");

    // A name nowhere near a level gets the list and no guess.
    let d = palette_on("continent", named(&[
        ("Antarctica", "white"), ("Asia", "tomato"), ("Europe", "steelblue"), ("Africa", "seagreen"),
    ]));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(!d[0].message.contains("Did you mean"), "{}", d[0].message);

    // And a near miss is only suggested when that level is still unnamed:
    // pointing at a level that already has its color would have the reader
    // write it twice.
    let d = palette_on("continent", named(&[
        ("Asia", "tomato"), ("Asai", "red"), ("Europe", "steelblue"), ("Africa", "seagreen"),
    ]));
    assert!(!d[0].message.contains("Did you mean"), "{}", d[0].message);
}

#[test]
fn a_drawn_level_left_unnamed_is_refused_by_name() {
    let d = palette_on("continent", named(&[("Asia", "tomato"), ("Europe", "steelblue")]));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    let m = &d[0].message;
    assert!(m.contains("leaves out \"Africa\""), "{m}");
    assert!(m.contains("without names"), "the other way out is named too: {m}");

    let d = palette_on("continent", named(&[("Asia", "tomato")]));
    assert!(d[0].message.contains("leaves out \"Europe\" and \"Africa\""), "{}", d[0].message);
}

#[test]
fn a_declared_level_with_no_rows_may_be_named_and_need_not_be() {
    // A factor's levels are the column's levels whether or not a row carries
    // one, so naming Oceania is not a typo; and an undrawn level needs no
    // color, since nothing is drawn in it.
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0])
        .with_float("life", vec![3.0, 4.0])
        .with_levels(
            "continent",
            vec!["Asia".into(), "Europe".into()],
            vec!["Europe".into(), "Asia".into(), "Oceania".into()],
        );
    let tables: HashMap<String, DataFrame> = [("t".to_string(), df)].into_iter().collect();
    for pairs in [
        &[("Asia", "tomato"), ("Europe", "steelblue"), ("Oceania", "orchid")][..],
        &[("Asia", "tomato"), ("Europe", "steelblue")][..],
    ] {
        let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
        spec.palette = named(pairs);
        let d = check(&spec, &tables);
        assert!(d.is_empty(), "{pairs:?}: {:?}", msgs(&d));
    }
}

#[test]
fn a_named_palette_on_a_number_is_refused_toward_a_ramp() {
    let d = palette_on("gdp", named(&[("Asia", "tomato")]));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    let m = &d[0].message;
    assert!(m.contains("`gdp`") && m.contains("numbers have no levels"), "{m}");
    assert!(m.contains("such as \"white\" and \"navy\"") && m.contains("viridis")
        && !m.contains("c("), "{m}");
}

#[test]
fn a_named_palette_refuses_a_name_given_twice_and_a_color_that_is_not_one() {
    let d = palette_on("continent", named(&[
        ("Asia", "tomato"), ("Europe", "steelblue"), ("Africa", "seagreen"), ("Asia", "red"),
    ]));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("names \"Asia\" twice, as \"tomato\" or \"red\""),
        "{}", d[0].message);

    let d = palette_on("continent", named(&[
        ("Asia", "tomatoe"), ("Europe", "steelblue"), ("Africa", "seagreen"),
    ]));
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    let m = &d[0].message;
    assert!(m.contains("gives \"Asia\" the color \"tomatoe\"") && m.contains("\"tomato\""), "{m}");

    let d = palette_on("continent", PaletteDef::Levels(LevelColors::default()));
    assert!(d[0].message.contains("was given no colors"), "{:?}", msgs(&d));
}

#[test]
fn a_named_palette_with_nothing_to_color_says_so_like_any_palette() {
    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.palette = named(&[("Asia", "tomato")]);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("nothing here maps `color`"), "{}", d[0].message);
}

#[test]
fn a_named_palette_reads_a_network_s_node_names() {
    // `color(name)` under `layout` colors each node by a name the layout
    // invents from the two endpoint columns, so the table has no `name`
    // column for the levels to be read from. The nodes of this one are Asia,
    // North, Europe, South and Africa.
    let net = CoordSpace::Network(crate::ir::NetworkView::default());
    let check_with = |pairs: &[(&str, &str)]| {
        let mut l = Layer::new(Mark::Point).layout("continent", "region");
        l.encodings.insert(Channel::Color, ChannelDef::field("name"));
        let mut spec = PlotSpec::new().data("t").coord(net.clone()).layer(l);
        spec.palette = named(pairs);
        check(&spec, &data())
    };
    let all = [("Asia", "tomato"), ("North", "gray"), ("Europe", "steelblue"),
               ("South", "gray"), ("Africa", "seagreen")];
    assert!(check_with(&all).is_empty(), "{:?}", msgs(&check_with(&all)));
    let d = check_with(&all[..4]);
    assert!(d.iter().any(|x| x.message.contains("leaves out \"Africa\"")), "{:?}", msgs(&d));
    let d = check_with(&[("Nroth", "gray")]);
    assert!(d.iter().any(|x| x.message.contains("Did you mean \"North\"?")), "{:?}", msgs(&d));
}

// -- a legend turned off (spec §10) ------------------------------------

#[test]
fn a_key_channel_takes_legend_and_says_nothing_about_it() {
    // The author's statement, not an assumption the engine made, so no
    // diagnostic of any kind — Assumption included.
    for (channel, field) in [
        (Channel::Color, "continent"), (Channel::Size, "gdp"), (Channel::Shape, "continent"),
        (Channel::Opacity, "gdp"),
    ] {
        let layer = Layer::new(Mark::Point)
            .encode_def(channel.clone(), ChannelDef::field(field).with_legend(false));
        let d = check(&base().layer(layer), &data());
        assert!(d.is_empty(), "{channel:?}: {:?}", msgs(&d));
    }
    let layer = Layer::new(Mark::Bar).transform(Transform::Count)
        .encode_def(Channel::Pattern, ChannelDef::field("continent").with_legend(false));
    let d = check(&PlotSpec::new().data("t").x("continent").layer(layer), &data());
    assert!(d.is_empty(), "pattern: {:?}", msgs(&d));
}

/// `color_label()` and its siblings (ruled 2026-12-04): a name is refused where
/// the legend it names is not drawn, and two names for one merged legend are
/// refused; a name for a legend that is drawn says nothing.
#[test]
fn a_legend_name_needs_its_legend_drawn_and_one_name_per_legend() {
    let fatal = |spec: &PlotSpec, t: &HashMap<String, DataFrame>| -> Vec<String> {
        check(spec, t).into_iter()
            .filter(|d| d.kind == DiagnosticKind::Illegal).map(|d| d.message).collect()
    };
    let t = data();
    let point = |ch: Channel, f: &str| base().layer(Layer::new(Mark::Point).encode(ch, f));

    // A drawn legend takes a name, and says nothing about it; an empty name too.
    for (ch, f) in [(Channel::Color, "continent"), (Channel::Size, "gdp"),
                    (Channel::Shape, "continent"), (Channel::Opacity, "gdp")] {
        for name in ["Region", ""] {
            let d = check(&point(ch.clone(), f).legend_label(ch.clone(), name), &t);
            assert!(d.is_empty(), "{ch:?} {name:?}: {:?}", msgs(&d));
        }
    }
    let bars = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).encode(Channel::Pattern, "region"));
    assert!(check(&bars.clone().legend_label(Channel::Pattern, "Half"), &t).is_empty());

    // Nothing maps the channel, so there is no legend to name.
    let none = fatal(&base().layer(Layer::new(Mark::Point)).legend_label(Channel::Color, "Region"), &t);
    assert!(none.len() == 1
        && none[0].contains("`color_label(\"Region\")` names the color legend, and nothing in \
                             this plot is mapped to `color`")
        && none[0].contains("Map a column with `color(<column>)`, or drop `color_label()`."), "{none:?}");
    let set = fatal(&base().layer(Layer::new(Mark::Point)).legend_label(Channel::Size, "Big"), &t);
    assert!(set.len() == 1 && set[0].contains("no size legend to name"), "{set:?}");
    // A heatmap measures itself on `color` with no binding, and its legend is named.
    let heat = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin));
    let heat_d = check(&heat.clone().legend_label(Channel::Color, "Countries"), &t);
    assert!(heat_d.iter().all(|d| d.kind != DiagnosticKind::Illegal), "{:?}", msgs(&heat_d));

    // Beside `legend = FALSE`, the rule `x_label()` keeps beside `axis = FALSE`.
    let off = base().layer(Layer::new(Mark::Point)
        .encode_def(Channel::Color, ChannelDef::field("continent").with_legend(false)))
        .legend_label(Channel::Color, "Region");
    let off = fatal(&off, &t);
    assert!(off.len() == 1
        && off[0].contains("`color(continent)` with its `legend` set to false leaves that legend \
                            out, its name included")
        && off[0].contains("drop `color_label()`, or set `legend` to true"), "{off:?}");

    // One column on two channels is one legend, and one legend has one name.
    let both = base().layer(Layer::new(Mark::Point)
        .encode(Channel::Color, "continent").encode(Channel::Shape, "continent"));
    let two = fatal(&both.clone().legend_label(Channel::Color, "Region")
        .legend_label(Channel::Shape, "Continent"), &t);
    assert!(two.len() == 1
        && two[0].contains("`color(continent)` and `shape(continent)` map one column, which gog \
                            draws as one legend")
        && two[0].contains("`color_label(\"Region\")` and `shape_label(\"Continent\")` give that \
                            legend two names"), "{two:?}");
    assert!(fatal(&both.clone().legend_label(Channel::Color, "Region")
        .legend_label(Channel::Shape, "Region"), &t).is_empty(), "the same name twice is one name");
    let sized = base().layer(Layer::new(Mark::Point)
        .encode(Channel::Size, "gdp").encode(Channel::Opacity, "gdp"));
    let s2 = fatal(&sized.legend_label(Channel::Size, "GDP").legend_label(Channel::Opacity, "Wealth"), &t);
    assert!(s2.len() == 1 && s2[0].contains("`size(gdp)` and `opacity(gdp)` map one column"), "{s2:?}");
    // Two columns draw two legends, each with its own name.
    let apart = base().layer(Layer::new(Mark::Point)
        .encode(Channel::Color, "continent").encode(Channel::Shape, "region"))
        .legend_label(Channel::Color, "Continent").legend_label(Channel::Shape, "Half");
    assert!(fatal(&apart, &t).is_empty());
}

/// A plot that names no legend carries no `legend_labels` key, so an engine
/// that predates the words still reads it; one that names a legend round-trips.
#[test]
fn a_legend_name_is_on_the_wire_only_when_written() {
    let plain = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
    assert!(!serde_json::to_string(&plain).unwrap().contains("legend_labels"));
    let named = plain.legend_label(Channel::Color, "Region").legend_label(Channel::Opacity, "");
    let json = serde_json::to_string(&named).unwrap();
    assert!(json.contains(r#""legend_labels":{"color":"Region","opacity":""}"#), "{json}");
    let back: PlotSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(back.legend_labels, named.legend_labels);
    // A channel that draws no legend has no slot, so the wire refuses it.
    let bad = json.replace(r#""color":"Region""#, r#""x":"Region""#);
    assert!(serde_json::from_str::<PlotSpec>(&bad).is_err());
}

#[test]
fn legend_on_a_channel_that_draws_no_key_is_refused_with_direction() {
    let tail = "`legend` belongs on the five channels that draw one: `color`, `size`, \
                `shape`, `pattern` and `opacity`.";
    let refused = |spec: PlotSpec, why: &str| {
        let d = check(&spec, &data());
        let hit = d.iter().find(|x| x.kind == DiagnosticKind::Illegal && x.message.contains(tail))
            .unwrap_or_else(|| panic!("no legend refusal: {:?}", msgs(&d)));
        assert!(hit.message.contains(why), "{}", hit.message);
    };
    let off = |f: &str| ChannelDef::field(f).with_legend(false);

    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.x = Some(off("gdp"));
    refused(spec, "`x(gdp)` is given `legend` — `x` is read off its axis");
    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.y = Some(ChannelDef::field("life").with_legend(true));
    refused(spec, "`y(life)` is given `legend`");
    refused(base().layer(Layer::new(Mark::Line).encode_def(Channel::Group, off("continent"))),
        "`group` splits the rows without encoding anything");
    refused(base().layer(Layer::new(Mark::Text).encode_def(Channel::Label, off("continent"))),
        "`label` is the text a `text` mark writes");
    refused(base().layer(Layer::new(Mark::Point).encode_def(Channel::Play, off("continent"))),
        "`play` names each frame");
}

#[test]
fn a_plot_scoped_refusal_is_said_once_however_many_layers_it_reaches() {
    let mut spec = base().layer(Layer::new(Mark::Point)).layer(Layer::new(Mark::Line));
    spec.x = Some(ChannelDef::field("gdp").with_legend(false));
    let d = check(&spec, &data());
    assert_eq!(d.iter().filter(|x| x.message.contains("`x(gdp)` is given `legend`")).count(), 1,
        "{:?}", msgs(&d));
}

#[test]
fn two_bindings_that_disagree_about_one_key_are_refused() {
    let on = ChannelDef::field("continent").with_legend(true);
    let off = ChannelDef::field("continent").with_legend(false);
    let spec = base()
        .layer(Layer::new(Mark::Point).encode_def(Channel::Color, off.clone()))
        .layer(Layer::new(Mark::Line).encode_def(Channel::Color, on));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("leaves its legend out")
        && x.message.contains("shows it, which are opposite things")
        && x.message.contains("one `color` legend")), "{:?}", msgs(&d));

    // Saying nothing beside `FALSE` is not a disagreement: the key is the
    // channel's, and one binding has said what to do with it.
    let spec = base()
        .layer(Layer::new(Mark::Point).encode_def(Channel::Color, off))
        .layer(Layer::new(Mark::Line).encode(Channel::Color, "continent"));
    let d = check(&spec, &data());
    assert!(d.is_empty(), "{:?}", msgs(&d));
}

// -- an axis turned off (spec §10) -------------------------------------

#[test]
fn a_position_takes_axis_and_says_nothing_about_it() {
    // The author's statement, as `legend = FALSE` is: no diagnostic of any
    // kind, in every space that draws axes.
    for coord in [
        CoordSpace::Flat,
        CoordSpace::Polar(crate::ir::PolarView::default()),
        CoordSpace::Map(crate::ir::MapView::default()),
    ] {
        let mut spec = base().layer(Layer::new(Mark::Point)).coord(coord.clone());
        spec.x = Some(ChannelDef::field("gdp").with_axis(false));
        spec.y = Some(ChannelDef::field("life").with_axis(false));
        let d = check(&spec, &data());
        assert!(d.is_empty(), "{coord:?}: {:?}", msgs(&d));
    }
    let mut cube = base().z("value").layer(Layer::new(Mark::Point));
    cube.z = Some(ChannelDef::field("value").with_axis(false));
    let d = check(&cube, &data());
    assert!(d.is_empty(), "z: {:?}", msgs(&d));
}

#[test]
fn axis_on_a_channel_that_draws_none_is_refused_with_direction() {
    let tail = "`axis` belongs on the three positions, `x`, `y` and `z`.";
    let refused = |spec: PlotSpec, why: &str| {
        let d = check(&spec, &data());
        let hit = d.iter().find(|x| x.kind == DiagnosticKind::Illegal && x.message.contains(tail))
            .unwrap_or_else(|| panic!("no axis refusal: {:?}", msgs(&d)));
        assert!(hit.message.contains(why), "{}", hit.message);
    };
    let off = |f: &str| ChannelDef::field(f).with_axis(false);
    refused(base().layer(Layer::new(Mark::Point).encode_def(Channel::Color, off("continent"))),
        "`color(continent)` with its `legend` set to false is how a legend is left out");
    refused(base().layer(Layer::new(Mark::Point).encode_def(Channel::Size, off("gdp"))),
        "`size` is read from its legend");
    refused(base().layer(Layer::new(Mark::Line).encode_def(Channel::Group, off("continent"))),
        "`group` splits the rows without encoding anything");
    refused(base().layer(Layer::new(Mark::Text).encode_def(Channel::Label, off("continent"))),
        "`label` is the text a `text` mark writes");
    refused(base().layer(Layer::new(Mark::Point).encode_def(Channel::Play, off("continent"))),
        "`play` names each frame");
}

#[test]
fn axis_in_a_space_with_no_axes_is_refused() {
    for (coord, why) in [
        (CoordSpace::Globe(crate::ir::GlobeView::default()), "a `globe()` plot draws none"),
        (CoordSpace::Nest, "a `nest()` packing has none"),
    ] {
        let mut spec = base().layer(Layer::new(Mark::Point)).coord(coord);
        spec.x = Some(ChannelDef::field("gdp").with_axis(false));
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("`x(gdp, axis = )` turns an axis on or off")
            && x.message.contains(why) && x.message.contains("Drop `axis`.")),
            "{why}: {:?}", msgs(&d));
    }
}

#[test]
fn two_bindings_that_disagree_about_one_axis_are_refused() {
    let spec = base()
        .layer(Layer::new(Mark::Point).encode_def(Channel::X, ChannelDef::field("gdp").with_axis(false)))
        .layer(Layer::new(Mark::Line).encode_def(Channel::X, ChannelDef::field("gdp").with_axis(true)));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`x(gdp)` leaves its axis out and `x(gdp)` draws it")
        && x.message.contains("a plot draws one `x` axis")), "{:?}", msgs(&d));

    // Saying nothing beside `FALSE` is not a disagreement: the axis is shared,
    // and one binding has said what to do with it.
    let spec = base()
        .layer(Layer::new(Mark::Point).encode_def(Channel::X, ChannelDef::field("gdp").with_axis(false)))
        .layer(Layer::new(Mark::Line));
    let d = check(&spec, &data());
    assert!(d.is_empty(), "{:?}", msgs(&d));
}

#[test]
fn an_axis_left_out_cannot_be_named() {
    let mut spec = base().layer(Layer::new(Mark::Point)).x_label("GDP per person");
    spec.x = Some(ChannelDef::field("gdp").with_axis(false));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`x_label()` names the x axis, and `x(gdp)` with its `axis` set \
                               to false leaves")
        && x.message.contains("drop `x_label()`, or set `axis` to true")), "{:?}", msgs(&d));
    // The other axis keeps its name.
    let mut spec = base().layer(Layer::new(Mark::Point)).y_label("Life expectancy");
    spec.x = Some(ChannelDef::field("gdp").with_axis(false));
    let d = check(&spec, &data());
    assert!(d.is_empty(), "{:?}", msgs(&d));
}

#[test]
fn a_page_refuses_one_shared_axis_both_drawn_and_left_out() {
    let page = |a: &PlotSpec, b: &PlotSpec| {
        Figure::Page(crate::ir::PageSpec {
            arrange: crate::ir::Arrange::Below, cells: vec![a.clone().into(), b.clone().into()],
            theme: crate::ir::ThemeSpec::default(),
        })
    };
    let with = |shown: Option<bool>| {
        let mut s = base().layer(Layer::new(Mark::Point));
        s.x = Some(ChannelDef { axis: shown, ..ChannelDef::field("gdp") });
        s
    };
    let d = check_figure(&page(&with(Some(false)), &with(Some(true))), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`gdp` is on the x axis of two plots in this arrangement")
        && x.message.contains("one leaves the axis out")), "{:?}", msgs(&d));
    // One plot leaving it out beside one that says nothing is the page's
    // reading of one axis, and draws.
    for (a, b) in [(with(Some(false)), with(None)), (with(None), with(Some(false)))] {
        let d = check_figure(&page(&a, &b), &data());
        assert!(d.is_empty(), "{:?}", msgs(&d));
    }
}

// -- orientation -----------------------------------------------------

#[test]
fn orientation_is_read_off_the_bound_types() {
    use Orient::*;
    use VarType::{Continuous, Discrete};
    let cases = [
        // (x, y, expected, why)
        (Some(Discrete), Some(Continuous), Vertical, "categories on x"),
        (Some(Continuous), Some(Discrete), Horizontal, "categories on y"),
        (Some(Continuous), Some(Continuous), Vertical, "neither: keep the default"),
        (Some(Discrete), Some(Discrete), Vertical, "illegal; reported separately"),
        // A synthesizing transform fills the axis with no column of its own,
        // and what it writes is what the bars measure.
        (Some(Discrete), None, Vertical, "`bar * count + x(cat)`"),
        (None, Some(Discrete), Horizontal, "`bar * count + y(cat)`"),
        (Some(Continuous), None, Vertical, "`bar * bin + x(height)`"),
        (None, Some(Continuous), Horizontal, "`bar * bin + y(height)`"),
        (None, None, Vertical, "nothing bound"),
    ];
    for (x, y, want, why) in cases {
        assert_eq!(slot_orient(x, y), want, "{why}: ({x:?}, {y:?})");
    }
}

#[test]
fn two_categorical_axes_leave_nothing_to_measure() {
    let spec = PlotSpec::new()
        .data("t")
        .x("continent")
        .y("continent")
        .layer(Layer::new(Mark::Bar));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal));
    assert!(
        d[0].message.contains("nothing for it to measure"),
        "got: {}", d[0].message
    );
    // Directional: names the way to get a number out of two categories.
    assert!(d[0].message.contains("bar * count"));
}

/// The relational rule is the *family's*, not one mark's. Every slot mark
/// relaxes `y` to Either (so a category there is the horizontal form), which
/// means every one of them also has to refuse the pair that measures nothing —
/// otherwise the relaxation opens a hole in exactly the marks it widened.
/// Written against the family list so a fourth slot mark cannot skip it.
#[test]
fn every_slot_mark_refuses_two_categorical_axes() {
    for mark in [Mark::Bar, Mark::Box, Mark::Interval] {
        let mut layer = Layer::new(mark.clone());
        // `interval`'s minimum syllable includes a pair transform; without one
        // its own refusal would fire and mask the one under test.
        if mark == Mark::Interval {
            layer = layer.transform(Transform::Range);
        }
        let spec = PlotSpec::new().data("t").x("continent").y("continent").layer(layer);
        let d = check(&spec, &data());
        let m = mark_name(&mark);
        assert!(
            d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("categorical columns on both axes")
                && x.message.contains(m)),
            "`{m}` accepted two categorical axes: {:?}",
            d.iter().map(|x| &x.message).collect::<Vec<_>>()
        );
        // A default box's whiskers stop at the fences, so it does not draw the
        // five-number summary; only `whiskers = "range"` does.
        if mark == Mark::Box {
            assert!(d.iter().any(|x| x.message.contains("the column whose quartiles the box draws"))
                && !d.iter().any(|x| x.message.contains("five-number")),
                "{:?}", d.iter().map(|x| &x.message).collect::<Vec<_>>());
        }
    }
}

/// **Every way to count two categories that the refusal offers draws.** It said
/// "use `bar * count`", which kept the second category on `y`, where a count
/// draws, and was refused for it. Each sentence it names now is checked here.
#[test]
fn a_bar_over_two_categories_is_offered_counts_that_draw() {
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Bar)), &data());
    let said = &d.iter().find(|x| x.message.contains("categorical columns on both axes"))
        .expect("refused").message;
    assert!(said.contains("`bar * count + x(continent)`")
        && said.contains("`bar * count + x(region)`")
        && said.contains("`bar * count + x(continent) + y(region) + space()`"), "{said}");
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    let count = || Layer::new(Mark::Bar).transform(Transform::Count);
    for spec in [
        PlotSpec::new().data("t").x("continent").layer(count()),
        PlotSpec::new().data("t").x("region").layer(count()),
        PlotSpec::new().data("t").x("continent")
            .layer(count().encode(Channel::Color, "region")),
        PlotSpec::new().data("t").x("continent").y("region").coord(cube()).layer(count()),
    ] {
        let d = check(&spec, &data());
        assert!(!d.iter().any(Diagnostic::is_fatal), "a direction is refused: {:?}", msgs(&d));
    }
    // One column on both axes has no pairs: the count is of that column alone.
    let d = check(&PlotSpec::new().data("t").x("continent").y("continent")
        .layer(Layer::new(Mark::Bar)), &data());
    assert!(d[0].message.contains("`bar * count + x(continent)` draws one bar for each")
        && !d[0].message.contains("space()"), "{:?}", d[0]);
}

/// **A tally is not short of a measure**, so two categories under one are refused
/// by the column named where it draws, not as a bar with nothing to measure: that
/// refusal told `bar * count` to use `bar * count`. Over every slot mark and every
/// transform that makes the measure, something still refuses.
#[test]
fn a_tally_over_two_categories_is_not_told_it_measures_nothing() {
    for mark in [Mark::Bar, Mark::Box, Mark::Interval] {
        for layer in [
            Layer::new(mark.clone()).transform(Transform::Count),
            Layer::new(mark.clone()).transform(Transform::Proportion),
            Layer::new(mark.clone()).transform(Transform::Bin),
            Layer::new(mark.clone()).transform(Transform::Density),
            Layer::new(mark.clone()).bounds("life", "value"),
            Layer::new(mark.clone()).partition(&["continent", "region"]),
            Layer::new(mark.clone()).flow(&["continent", "region"]),
        ] {
            let spec = PlotSpec::new().data("t").x("continent").y("region").layer(layer.clone());
            let d = check(&spec, &data());
            assert!(d.iter().any(Diagnostic::is_fatal), "{mark:?} {:?} drew", layer.transforms);
            // A `box` refuses `bin`, and its own summary reads a column, so there
            // the `bin` makes no measure: two categories really are short of one,
            // and saying so beside the refusal of `bin` is the reader's next fix.
            let box_bin = mark == Mark::Box && layer.transforms == [Transform::Bin];
            assert!(box_bin || d.iter().all(|x| !x.message.contains("nothing for it to")),
                "{mark:?} {:?}: {:?}", layer.transforms, msgs(&d));
        }
    }
    // The count's own refusal offers the cube, where both columns stay put.
    for t in [Transform::Count, Transform::Proportion] {
        let d = check(&PlotSpec::new().data("t").x("continent").y("region")
            .layer(Layer::new(Mark::Bar).transform(t.clone())), &data());
        assert_eq!(d.len(), 1, "{t:?}: {:?}", msgs(&d));
        assert!(d[0].message.contains("`+ space()` draws one bar on each pair"), "{:?}", d[0]);
    }
}

/// **A floor summary with no `z` is asked for `z`.** In a written `space()` the two
/// categories are the floor, so the refusal names the one position missing; told
/// that one axis must be a number and to count instead, `bar * mean` was sent
/// away from the plot it was one word short of. The note that the plot "is drawn
/// flat" is not printed beside it, since nothing is drawn.
#[test]
fn a_floor_summary_with_no_z_is_asked_for_z() {
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    for layer in [
        Layer::new(Mark::Bar).transform(Transform::Mean),
        Layer::new(Mark::Bar),
        Layer::new(Mark::Box),
        Layer::new(Mark::Interval).transform(Transform::Range),
    ] {
        let spec = PlotSpec::new().data("t").x("continent").y("region").coord(cube())
            .layer(layer.clone());
        let d = check(&spec, &data());
        assert_eq!(d.len(), 1, "{:?}: {:?}", layer.mark, msgs(&d));
        assert!(d[0].message.contains("add `z(<column>)`")
            && !d[0].message.contains("One axis must be a number"), "{:?}", d[0]);
        // What it asks for draws.
        let asked = PlotSpec::new().data("t").x("continent").y("region").z("value")
            .coord(cube()).layer(layer.clone());
        assert!(!check(&asked, &data()).iter().any(Diagnostic::is_fatal),
            "{:?}: {:?}", layer.mark, msgs(&check(&asked, &data())));
    }
    // Only a bare bar is offered the count, which draws too; a summary keeps its own.
    let bare = check(&PlotSpec::new().data("t").x("continent").y("region").coord(cube())
        .layer(Layer::new(Mark::Bar)), &data());
    assert!(bare[0].message.contains("`bar * count` draws the count along `z`"), "{bare:?}");
    let mean = check(&PlotSpec::new().data("t").x("continent").y("region").coord(cube())
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean)), &data());
    assert!(!mean[0].message.contains("bar * count"), "{mean:?}");
}

/// The Law-2 parity the horizontal box/interval work closed: a slot mark's two
/// axes have the **same role** — one holds the slots, the other the measure —
/// so any one of them accepting a category on `x` but refusing it on `y` is a
/// gap, not a design. (A *path* is exempt and deliberately absent here: its `x`
/// is permanently the domain and its `y` the measure, different roles, spec §6.)
#[test]
fn a_slot_marks_two_position_axes_carry_the_same_rule() {
    for mark in [Mark::Bar, Mark::Box, Mark::Interval] {
        let (x, y) = (rule_for(&mark, &Channel::X), rule_for(&mark, &Channel::Y));
        let m = mark_name(&mark);
        assert_eq!(x.obligation, y.obligation, "`{m}`: x and y disagree on obligation");
        assert_eq!(x.accepts, y.accepts, "`{m}`: x and y disagree on accepted type");
        assert_eq!(x.renders, y.renders, "`{m}`: x and y disagree on what renders");
    }
}

/// A horizontal box/whisker end to end: a category on `y`, the measure on `x`,
/// and no diagnostic at all. The mirror of the upright form, which is the whole
/// claim — `slot_orient` reads the pair, and there is no `flip` to write.
#[test]
fn a_category_on_y_is_the_horizontal_box_and_whisker() {
    let cases = [
        (Mark::Box, None),
        (Mark::Interval, Some(Transform::Range)),
        (Mark::Interval, Some(Transform::Confidence)),
    ];
    for (mark, t) in cases {
        let mut layer = Layer::new(mark.clone());
        if let Some(t) = t { layer = layer.transform(t); }
        let spec = PlotSpec::new().data("t").x("gdp").y("continent").layer(layer);
        let d = check(&spec, &data());
        assert!(
            d.is_empty(),
            "`{}` refused a category on y: {:?}",
            mark_name(&mark),
            d.iter().map(|x| &x.message).collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_horizontal_bar_may_omit_the_axis_its_transform_writes() {
    // `bar * count + y(cat)` invents x, exactly as `+ x(cat)` invents y.
    // Requiring `x()` here would be a vertical-only assumption.
    let spec = PlotSpec::new()
        .data("t")
        .y("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    assert!(check(&spec, &data()).is_empty(), "{:?}", check(&spec, &data()));

    let spec = PlotSpec::new()
        .data("t")
        .x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn a_categorical_y_turns_bar_and_the_line_family_alike() {
    // A category on `y` lays a bar on its side, and since 2026-10-23 it turns a
    // `line`, `step`, `area` or `ribbon` the same way: the profile runs down the
    // page. Until then the line was refused here, "a line has no notion of
    // sitting on a category"; since then the profile goes both ways, as the dot
    // plot does.
    assert!(check(
        &PlotSpec::new().data("t").x("gdp").y("continent").layer(Layer::new(Mark::Bar)),
        &data()
    ).is_empty());
    for m in [Mark::Line, Mark::Step, Mark::Area] {
        let d = check(
            &PlotSpec::new().data("t").x("gdp").y("continent").layer(Layer::new(m.clone())),
            &data(),
        );
        assert!(!d.iter().any(|d| d.is_fatal()), "{m:?} with a category on y must draw: {d:?}");
    }
    // A category on both axes still has nothing to trace.
    let d = check(
        &PlotSpec::new().data("t").x("continent").y("continent").layer(Layer::new(Mark::Line)),
        &data(),
    );
    assert!(d.iter().any(|d| d.is_fatal() && d.message.contains("nothing for it to trace")), "{d:?}");
}

/// The vertical profile's refusals and its axis (2026-10-23). In polar it is
/// refused toward the radar, the same profile with the category on `x`.
#[test]
fn a_turned_profile_is_refused_in_polar_toward_the_radar() {
    let spec = PlotSpec::new().data("t").x("life").y("continent")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(Layer::new(Mark::Line).transform(Transform::Mean));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("does not bend into `polar()`")
        && x.message.contains("`line * mean + x(continent) + y(life) + polar()`")), "{d:?}");
    // Upright, the radar draws.
    let radar = PlotSpec::new().data("t").x("continent").y("life")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(Layer::new(Mark::Line).transform(Transform::Mean));
    assert!(!check(&radar, &data()).iter().any(|x| x.is_fatal()));
}

/// Only a category turns a path: a date on `y` keeps a line upright, though it
/// lays a bar on its side, so the two in one plot are refused rather than read
/// one axis two ways (ruled 2026-10-23).
#[test]
fn a_date_on_y_keeps_a_line_upright_and_a_bar_beside_it_is_refused() {
    let t = HashMap::from([("t".to_string(), DataFrame::new()
        .with_time("day", vec![0.0, 86_400.0, 172_800.0], crate::time::TimeUnit::Day)
        .with_float("orders", vec![3.0, 5.0, 4.0]))]);
    let line = PlotSpec::new().data("t").x("orders").y("day").layer(Layer::new(Mark::Line));
    assert!(!check(&line, &t).iter().any(|d| d.is_fatal()));
    assert!(!path_turned(&line, &line.layers[0], &t["t"]));
    let both = PlotSpec::new().data("t").x("orders").y("day")
        .layer(Layer::new(Mark::Bar)).layer(Layer::new(Mark::Line));
    let d = check(&both, &t);
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("One plot is read in one direction")
        && x.message.contains("a date on `y` draws a bar horizontally")
        && !x.message.contains("stand") && !x.message.contains("on its side")
        && x.message.contains("`line` still joins its points in order of `x(orders)`")
        && x.message.contains("only a category turns `line`")
        && x.message.contains("Put the date on `x` for both layers")
        && x.message.contains("use `path`, which joins the rows in the order the table holds them")
        && x.message.contains("keep the table sorted by `day`")), "{d:?}");
    // The fix the message offers draws: `path` keeps no direction of its own.
    let path = PlotSpec::new().data("t").x("orders").y("day")
        .layer(Layer::new(Mark::Bar)).layer(Layer::new(Mark::Path));
    assert!(!check(&path, &t).iter().any(|x| x.is_fatal()), "{:?}", check(&path, &t));
    // An area offers no `path`, which is a stroke and not a fill.
    let area = PlotSpec::new().data("t").x("orders").y("day")
        .layer(Layer::new(Mark::Bar)).layer(Layer::new(Mark::Area));
    let d = check(&area, &t);
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("`area` still runs in order of `x(orders)`")
        && !x.message.contains("`path`")), "{d:?}");
}

/// A tally on a turned path writes the axis the path measures along, `x`, as a
/// tally on a bar lying down does; and the domain split names `y`.
#[test]
fn a_turned_path_counts_along_x_and_its_domain_is_y() {
    let count = PlotSpec::new().data("t").y("continent")
        .layer(Layer::new(Mark::Line).transform(Transform::Count));
    assert!(!check(&count, &data()).iter().any(|x| x.is_fatal()));
    assert_eq!(synth_axis(&count, &count.layers[0], Some(&data()["t"])), Channel::X);
    let mean = PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Line).transform(Transform::Mean));
    assert_eq!(synth_axis(&mean, &mean.layers[0], Some(&data()["t"])), Channel::X);
    let played = PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Line).encode(Channel::Play, "continent"));
    let d = check(&played, &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("reads a function along `y`")), "{d:?}");
    // `smooth` still needs a number line on its domain.
    let fit = PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Line).transform(Transform::Smooth));
    assert!(check(&fit, &data()).iter().any(|x| x.is_fatal()));
}

// -- channel scope ---------------------------------------------------

#[test]
fn a_plot_scoped_channel_reaches_every_layer_that_accepts_it() {
    let spec = base()
        .channel(Channel::Color, "continent")
        .layer(Layer::new(Mark::Line))
        .layer(Layer::new(Mark::Point));
    let r = resolve_scopes(&spec);
    for layer in &r.layers {
        assert_eq!(
            layer.encodings.get(&Channel::Color).map(|c| c.field.as_str()),
            Some("continent"),
            "{:?} should have picked up the plot-scoped color",
            layer.mark
        );
    }
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn a_layer_binding_beats_the_plot_scoped_one() {
    // Nearest wins — the same rule that governs `data()`.
    let spec = base()
        .channel(Channel::Color, "continent")
        .layer(Layer::new(Mark::Point).encode(Channel::Color, "country"));
    let r = resolve_scopes(&spec);
    assert_eq!(
        r.layers[0].encodings[&Channel::Color].field,
        "country"
    );
}

#[test]
fn a_plot_scoped_channel_skips_marks_without_the_feature() {
    // This is the case the old backward broadcast could not express: `size`
    // belongs to the points, and the box beside them takes one size for the
    // whole layer. (A `line` was this test's mark until 2026-11-13, when a line's
    // width began to change along it.)
    let spec = PlotSpec::new().data("t").x("continent").y("life")
        .channel(Channel::Size, "gdp")
        .layer(Layer::new(Mark::Box))
        .layer(Layer::new(Mark::Point));
    let r = resolve_scopes(&spec);
    assert!(!r.layers[0].encodings.contains_key(&Channel::Size), "box must be skipped");
    assert!(r.layers[1].encodings.contains_key(&Channel::Size), "point must take it");

    // Skipping is reported, never silent — but it still renders.
    let d = check(&spec, &data());
    assert!(d.iter().all(|x| !x.is_fatal()), "{:?}", msgs(&d));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains("`point`") && x.message.contains("`box`")), "{:?}", msgs(&d));
}

/// A plot-wide `size` now reaches a line, whose width changes along it.
#[test]
fn a_plot_scoped_size_reaches_a_line() {
    let spec = base()
        .channel(Channel::Size, "gdp")
        .layer(Layer::new(Mark::Line))
        .layer(Layer::new(Mark::Point));
    let r = resolve_scopes(&spec);
    assert!(r.layers[0].encodings.contains_key(&Channel::Size), "line takes it");
    assert!(r.layers[1].encodings.contains_key(&Channel::Size), "point takes it");
    assert!(check(&spec, &data()).iter().all(|d| !d.is_fatal()));
}

/// **A whole-plot `group` passes over a mark it cannot split, when another mark
/// takes it** (ruled 2026-12-03). `group(continent) + point + line` drew nothing:
/// the plot's `group` was copied onto the points, which have no statistic or
/// `dodge` to split, and refused there. It now reaches the line alone, with a note,
/// and the sentence draws as `line + group(continent) + point` does. With no other
/// mark to take it the point's own refusal stands, and a point that summarizes
/// still takes it.
#[test]
fn a_plot_scoped_group_passes_over_a_mark_it_cannot_split() {
    let line_and = |second: Layer| base().channel(Channel::Group, "continent")
        .layer(second).layer(Layer::new(Mark::Line));
    for mark in [Mark::Point, Mark::Text, Mark::Bar] {
        let mut layer = Layer::new(mark.clone());
        if mark == Mark::Text {
            layer = layer.encode(Channel::Label, "continent");
        }
        let spec = line_and(layer);
        let r = resolve_scopes(&spec);
        assert!(!r.layers[0].encodings.contains_key(&Channel::Group), "{mark:?} is passed over");
        assert_eq!(r.layers[1].encodings[&Channel::Group].field, "continent", "the line takes it");
        assert!(!resolve_scopes(&r).layers[0].encodings.contains_key(&Channel::Group),
                "resolving twice gives the same layers");
        let d = check(&spec, &data());
        assert!(d.iter().all(|x| !x.is_fatal()), "{mark:?}: {:?}", msgs(&d));
        let name = mark_name(&mark);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
            && x.message.contains("so it applies to `line`")
            && x.message.contains(&format!("`{name}` already draws each row on its own, \
                with nothing for `group` to split"))), "{mark:?}: {:?}", msgs(&d));
    }
    // Alone, the point keeps the binding and its refusal toward `color` or `shape`.
    let alone = base().channel(Channel::Group, "continent").layer(Layer::new(Mark::Point));
    let d = check(&alone, &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("`group` on a `point`")),
            "{:?}", msgs(&d));
    // A point that summarizes splits by the group, so it takes it, with no note.
    let mean = line_and(Layer::new(Mark::Point).transform(Transform::Mean));
    assert_eq!(resolve_scopes(&mean).layers[0].encodings[&Channel::Group].field, "continent");
    // The line names another column, so nothing takes the plot's: the point keeps it.
    let other = base().channel(Channel::Group, "continent").layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Line).encode(Channel::Group, "region"));
    assert_eq!(resolve_scopes(&other).layers[0].encodings[&Channel::Group].field, "continent");
}

#[test]
fn a_plot_scoped_channel_no_mark_accepts_is_illegal() {
    let spec = PlotSpec::new().data("t").x("continent").y("life")
        .channel(Channel::Size, "gdp")
        .layer(Layer::new(Mark::Box));
    let d = check(&spec, &data());
    let ill: Vec<&Diagnostic> = d.iter().filter(|x| x.kind == DiagnosticKind::Illegal).collect();
    assert_eq!(ill.len(), 1, "{:?}", msgs(&d));
    // The reason and direction the binding gets after the mark (F5): a box sets one
    // size, after it, and the marks that map it are named, those that would draw
    // when added (2026-11-12). `text` needs a label and `interval` a pair, so
    // neither is offered; `point` is.
    assert!(ill[0].message.contains("no mark here takes it: `box` takes one size for the whole \
        layer, not one per row") && ill[0].message.contains("`style(size = )` after `box`")
        && ill[0].message.contains("add a mark that maps `size`: `point`")
        && !ill[0].message.contains("`interval`"), "{}", ill[0].message);
    // A mark with no such feature is sent to the marks that map it, with no `style()`.
    let d = check(&base().channel(Channel::Shape, "continent").layer(Layer::new(Mark::Bar)), &data());
    assert!(d[0].message.contains("`bar` has no shape feature. Remove the `continent` mapping \
        from `shape`, or add a mark that maps it: `point`.") && !d[0].message.contains("style("),
        "{}", d[0].message);
}

/// A plot-wide channel every mark overrides reaches nothing: it drew byte for
/// byte as the sentence without it, and beside a `line` the note said it
/// applied to the points, which were sized by their own column.
#[test]
fn a_plot_scoped_channel_every_mark_overrides_is_illegal() {
    for lead in [None, Some(Mark::Box)] {
        let mut spec = PlotSpec::new().data("t").x("continent").y("life").channel(Channel::Size, "gdp");
        if let Some(m) = lead {
            spec = spec.layer(Layer::new(m));
        }
        let spec = spec.layer(Layer::new(Mark::Point).encode(Channel::Size, "life"));
        let d = check(&spec, &data());
        let ill: Vec<&Diagnostic> = d.iter().filter(|x| x.kind == DiagnosticKind::Illegal).collect();
        assert_eq!(ill.len(), 1, "{d:?}");
        assert!(ill[0].message.contains("`point` maps `size(life)`")
                && ill[0].message.contains("reaches none of them"), "{}", ill[0].message);
    }
    // One mark that keeps the plot's column is enough for it to apply.
    let spec = base().channel(Channel::Size, "gdp")
        .layer(Layer::new(Mark::Point).encode(Channel::Size, "gdp"))
        .layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).iter().all(|d| !d.message.contains("reaches none")));
}

/// **A zone that reads its positions checks their columns.** Only a zone whose
/// sides are named by `bounds`, or a plain one over a slot, is spared the
/// missing-column check; a density, a bin, a tally or a partition reads `x` and
/// `y` like any other mark. Spared, `zone * density + y(petal_width)` over a
/// table without the column drew an empty panel in silence.
#[test]
fn a_zone_that_reads_its_positions_checks_their_columns() {
    let refused = |spec: PlotSpec, field: &str| {
        let d = check(&spec, &data());
        d.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains(&format!("({field})` refers to a column that is not in the data")))
    };
    for t in [Transform::Density, Transform::Bin] {
        let spec = PlotSpec::new().data("t").x("gdp").y("lif").layer(Layer::new(Mark::Zone).transform(t.clone()));
        assert!(refused(spec, "lif"), "{t:?}");
    }
    let tally = PlotSpec::new().data("t").x("continent").y("regio")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count));
    assert!(refused(tally, "regio"));
    let sunburst = PlotSpec::new().data("t").x("gdpp")
        .layer(Layer::new(Mark::Zone).transform(Transform::Partition).partition(&["continent"]));
    assert!(refused(sunburst, "gdpp"));

    // A zone named by `bounds` reads its own columns: the plot's `x` is absent
    // from its table by design, and nothing is reported missing.
    let mut data = data();
    data.insert("bands".into(), DataFrame::new()
        .with_float("start", vec![1.5]).with_float("end", vec![2.5]));
    let mut band = Layer::new(Mark::Zone).transform(Transform::Bounds).data("bands");
    band.bounds = Some(crate::ir::BoundsSpec {
        start: Some("start".into()), end: Some("end".into()), ..Default::default()
    });
    let spec = base().layer(Layer::new(Mark::Point)).layer(band);
    let d = check(&spec, &data);
    assert!(d.iter().all(|d| !d.message.contains("refers to a column")), "{d:?}");
}

/// **A position every layer passes by is refused** (2026-11-06). A `bounds` zone
/// reads a position only as a categorical axis's slots, and a `rule` reads one
/// position, so a plot of nothing else drew an axis nothing was placed on, in
/// silence. One layer reading the position is enough, a categorical position is
/// read as slots, and a sentence refused for something else is not told twice.
#[test]
fn a_position_no_layer_reads_is_refused() {
    let mut data = data();
    data.insert("band".into(), DataFrame::new()
        .with_float("score", vec![0.0, 1.0, 2.0])
        .with_float("lo", vec![0.0, 0.5, 1.0])
        .with_float("hi", vec![1.0, 1.5, 2.0])
        .with_str("stage", vec!["a".into(), "b".into(), "c".into()]));
    let zone = |lower: bool| {
        let mut l = Layer::new(Mark::Zone).transform(Transform::Bounds);
        l.bounds = Some(if lower {
            crate::ir::BoundsSpec { lower: Some("lo".into()), upper: Some("hi".into()), ..Default::default() }
        } else {
            crate::ir::BoundsSpec { start: Some("lo".into()), end: Some("hi".into()), ..Default::default() }
        });
        l
    };
    let unread = |d: &[Diagnostic], what: &str| d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains(&format!("no layer reads `{what}`")));

    // The zone's own table holds `score`, and neither pair reads it.
    for lower in [true, false] {
        let d = check(&PlotSpec::new().data("band").layer(zone(lower).encode(Channel::X, "score")), &data);
        assert!(unread(&d, "x(score)"), "{d:?}");
        assert!(d.iter().any(|x| x.message.contains("and `score` is none of these")), "{d:?}");
    }
    // One of its own sides is read: it gives that axis its settings.
    let side = PlotSpec::new().data("band").layer(zone(true).encode(Channel::Y, "lo"));
    assert!(!unread(&check(&side, &data), "y(lo)"), "a side of the zone is read");
    // The plot's `x` and `y`, which no table of the zone's holds.
    let alone = PlotSpec::new().data("t").x("gdp").y("life").layer(zone(true).data("band"));
    let d = check(&alone, &data);
    assert!(unread(&d, "x(gdp)") && unread(&d, "y(life)"), "{d:?}");
    assert!(d.iter().any(|x| x.message.contains("its table, `band`, has no column `gdp`")), "{d:?}");
    // A point reading them is enough.
    let read = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(zone(true).data("band")).layer(Layer::new(Mark::Point));
    assert!(!unread(&check(&read, &data), "x(gdp)"), "a point reads the plot's x");
    // A categorical position is read as slots: the funnel.
    let funnel = PlotSpec::new().data("band").layer(zone(true).encode(Channel::Y, "stage"));
    assert!(!unread(&check(&funnel, &data), "y(stage)"), "a categorical y is read as slots");
    // Said only of a sentence nothing else refused.
    let mut styled = zone(true).encode(Channel::X, "score");
    styled.style.size = Some(3.0);
    let d = check(&PlotSpec::new().data("band").layer(styled), &data);
    assert!(d.iter().any(Diagnostic::is_fatal) && !unread(&d, "x(score)"), "{d:?}");
}

/// **A zone's and a surface's transform refusals are read off the table.** The
/// zone's was one fixed sentence that called `bounds` refused though `zone *
/// bounds` draws, with a list of what a zone takes that had drifted four short;
/// the surface's explained five of the thirteen it refuses. Every refused
/// transform is named with its own reason now, `quantile` on a surface alone
/// falling through to the plain one, which no reason on record explains.
#[test]
fn a_cell_marks_transform_refusal_says_why_and_lists_the_table() {
    let msg = |mark: Mark, t: Transform| {
        let mut out = Vec::new();
        check_marks_that_take_no_transform(&mut out, &Layer::new(mark).transform(t), None);
        out.pop().map(|d| d.message).unwrap_or_default()
    };
    for t in USER_TRANSFORMS.iter().filter(|t| !is_collision_modifier(t)) {
        for mark in [Mark::Zone, Mark::Surface] {
            if mark_takes_transform(&mark, t) != TransformLegality::None { continue }
            let m = msg(mark.clone(), t.clone());
            // The four that refuse a mark in their own check are left to it, and
            // the whole check still refuses them by name.
            if refuses_marks_itself(t) {
                assert!(m.is_empty(), "{mark:?} {t:?} is its own check's: {m}");
                let d = check(&PlotSpec::new().data("t").x("gdp").y("life").z("value")
                    .layer(Layer::new(mark.clone()).transform(t.clone())), &data());
                assert!(d.iter().any(|x| x.is_fatal()
                    && x.message.contains(&format!("`{}`", transform_name(t)))),
                    "{mark:?} {t:?}: {:?}", msgs(&d));
                continue;
            }
            assert!(m.contains(&format!("`{}`", transform_name(t))), "{mark:?} {t:?}: {m}");
            if *t != Transform::Quantile {
                assert!(!m.contains("is not among"), "{mark:?} {t:?} has no reason: {m}");
            }
        }
    }
    let zone = msg(Mark::Zone, Transform::Smooth);
    for t in ["bin", "density", "bounds", "partition", "flow", "cluster", "quantile"] {
        assert!(zone.contains(&format!("`{t}`")), "a zone takes `{t}`: {zone}");
    }
    assert!(msg(Mark::Surface, Transform::Count).contains("`bin`, `density` and `contour` tile a floor"));
}

/// **A refused transform is not followed by a missing `y`.** `cluster` on a mark
/// that does not take it is refused with the two marks that do; the missing-`y`
/// refusal beside it said "Add `y(<column>)`", and adding one only reached
/// another refusal. Every mark that must have a `y` printed it.
#[test]
fn a_refused_transform_is_not_followed_by_a_missing_y() {
    for m in [Mark::Line, Mark::Step, Mark::Area, Mark::Point, Mark::Bar] {
        let mut l = Layer::new(m.clone()).transform(Transform::Cluster);
        l.cluster = Some(crate::ir::ClusterSpec {
            value: Some("gdp".into()), over: Some("region".into()), ..Default::default()
        });
        let d = check(&PlotSpec::new().data("t").x("continent").layer(l), &data());
        assert!(d.iter().any(|d| d.message.contains("`cluster` joins the closest leaves")),
            "{m:?}: the transform's own refusal: {d:?}");
        assert!(d.iter().all(|d| !d.message.contains("but none is set")), "{m:?}: {d:?}");
    }
}

/// **`cluster` on `text` is refused once, by its own check.** The text check
/// that speaks for statistics also spoke for `cluster`, first, with a pair
/// transform's reason ("gives each group a low and a high value"), and then
/// `check_cluster` gave the right one. Found 2026-10-22 drawing every mark's
/// transforms in the book.
#[test]
fn cluster_on_text_is_refused_once_by_its_own_check() {
    let mut l = Layer::new(Mark::Text).transform(Transform::Cluster)
        .encode(Channel::Label, "continent");
    l.cluster = Some(crate::ir::ClusterSpec {
        value: Some("gdp".into()), over: Some("region".into()), ..Default::default()
    });
    let d = check(&PlotSpec::new().data("t").x("continent").layer(l), &data());
    let fatal: Vec<&Diagnostic> = d.iter().filter(|x| x.is_fatal()).collect();
    assert_eq!(fatal.len(), 1, "one mistake, one refusal: {:?}", msgs(&d));
    assert!(fatal[0].message.contains("`cluster` joins the closest leaves"), "{:?}", msgs(&d));
    assert!(d.iter().all(|x| !x.message.contains("a low and a high")), "{:?}", msgs(&d));
}

/// **A surface is offered only the remedy it takes.** A summary over two numbers
/// was told "Either put a category on both positions, or cut the numeric axis
/// into cells first", and a surface refuses a category on either position.
#[test]
fn a_surface_summary_over_numbers_is_offered_only_bin() {
    let spec = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Surface).transform(Transform::Mean)
            .encode(Channel::Z, "life"));
    let d = check(&spec, &data());
    let hit = d.iter().find(|x| x.message.contains("owns no cell to summarize into"));
    let Some(hit) = hit else { panic!("a surface summary over numbers drew: {:?}", msgs(&d)) };
    assert!(!hit.message.contains("category on both positions"), "{}", hit.message);
    assert!(hit.message.contains("`surface * bin * mean"), "{}", hit.message);
}

/// **A layer the graph places is refused once outside the network, and the one
/// refusal names it.** An `edge` or a `layout` has positions only in
/// `network()`, and its own refusal says so. The checks for other spaces added a
/// second remedy that failed: "Drop `polar()` to draw it flat", "Drop `nest()`",
/// the `space()` note's "drawn flat", and a `map()`'s missing `x` and `y`.
#[test]
fn a_layer_the_graph_places_is_refused_once_outside_the_network() {
    let spaces = [
        CoordSpace::Polar(crate::ir::PolarView::default()),
        CoordSpace::Nest,
        CoordSpace::Space(crate::ir::SpaceView::default()),
        CoordSpace::Map(crate::ir::MapView::default()),
    ];
    for coord in spaces {
        // A layout draws in `space()` too, as the network cube (2026-11-12), so
        // there only the edge with no layout is refused.
        let in_the_cube = matches!(coord, CoordSpace::Space(_));
        for layer in [Layer::new(Mark::Edge), Layer::new(Mark::Edge).layout("continent", "region"),
                      Layer::new(Mark::Point).layout("continent", "region")] {
            if in_the_cube && layer.layout.is_some() {
                continue;
            }
            let spec = PlotSpec::new().data("t").coord(coord.clone()).layer(layer.clone());
            let out = check(&spec, &data());
            assert!(out.iter().any(|d| d.message.contains("network()")),
                "{coord:?} {:?}: the layer's own refusal: {:?}", layer.mark, msgs(&out));
            assert_eq!(out.len(), 1, "{coord:?} {:?}: one refusal: {:?}", layer.mark, msgs(&out));
        }
    }
}

#[test]
fn order_no_longer_changes_meaning() {
    // The defect this replaced: `set_channel` reached backwards, so the same
    // atoms in a different order produced different plots. Binding forward
    // only, a layer written after the channel is unaffected by it.
    let a = resolve_scopes(
        &base()
            .layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"))
            .layer(Layer::new(Mark::Line)),
    );
    let b = resolve_scopes(
        &base()
            .layer(Layer::new(Mark::Line))
            .layer(Layer::new(Mark::Point).encode(Channel::Color, "continent")),
    );
    let colored = |s: &PlotSpec| {
        s.layers
            .iter()
            .filter(|l| l.encodings.contains_key(&Channel::Color))
            .map(|l| format!("{:?}", l.mark))
            .collect::<Vec<_>>()
    };
    assert_eq!(colored(&a), vec!["Point"]);
    assert_eq!(colored(&b), vec!["Point"]);
}

#[test]
fn resolving_twice_changes_nothing() {
    // `check` and the renderer both resolve on entry; that must be safe.
    let spec = base()
        .channel(Channel::Color, "continent")
        .layer(Layer::new(Mark::Point));
    let once = resolve_scopes(&spec);
    let twice = resolve_scopes(&once);
    assert_eq!(
        format!("{:?}", once.layers[0].encodings),
        format!("{:?}", twice.layers[0].encodings)
    );
}

// -- set vs map ------------------------------------------------------

#[test]
fn a_constant_is_settable_exactly_where_a_column_is_not_mappable() {
    // The whole point of the distinction. A region is filled once, so its
    // `opacity` cannot vary per row — yet that same one region has an opacity,
    // so setting it is fine. (A line was this test's mark until 2026-11-13, when
    // its width and opacity began to change along it.)
    let mapped = check(&base().layer(Layer::new(Mark::Area).encode(Channel::Opacity, "gdp")), &data());
    assert_eq!(kinds(&mapped), vec![DiagnosticKind::Illegal], "opacity must not be mappable on area");
    let set = check(&base().layer(Layer::new(Mark::Area).style_opacity(0.4)), &data());
    assert!(set.iter().all(|d| !d.is_fatal()), "style must be accepted on area: {set:?}");
    let set = check(&base().layer(Layer::new(Mark::Line).style_opacity(0.4).style_size(6.0)), &data());
    assert!(set.is_empty(), "a line still takes both settings: {set:?}");
}

#[test]
fn a_set_only_refusal_names_the_setting_a_plain_one_does_not() {
    // The two halves of `Cannot`, told apart by what the reader is handed.
    // `opacity` on an area is `SET_ONLY`, so the refusal has somewhere to send
    // them; `shape` on a bar is `CANNOT`, and inventing a `style()` there
    // would be the second wall §12 warns about — a direction the engine
    // itself refuses.
    let set_only = check(
        &base().layer(Layer::new(Mark::Area).encode(Channel::Opacity, "gdp")),
        &data(),
    );
    let msg = &set_only[0].message;
    assert!(msg.contains("style(opacity = )"), "must hand over the setting: {msg}");
    assert!(msg.contains("not one per row"), "must say why mapping fails: {msg}");
    assert!(!msg.contains("has no opacity feature"), "an area does have an opacity: {msg}");

    let none = check(
        &base().layer(Layer::new(Mark::Bar).encode(Channel::Shape, "continent")),
        &data(),
    );
    let msg = &none[0].message;
    assert!(msg.contains("has no shape feature"), "a bar has none: {msg}");
    assert!(!msg.contains("style("), "nothing to set on a bar either: {msg}");
}

#[test]
fn every_set_only_refusal_offers_its_setting() {
    // The whole class rather than one example, generated from the rule table
    // so a mark added later joins the check by existing. Five pairs today,
    // every one of them `size` or `opacity` on a region or a box. It was sixteen
    // until `edge`, `interval` and `rule`, which draw one stroke per row, began to
    // map both (2026-11-12), and eleven until `line`, `step` and `path` did,
    // along the stroke (2026-11-13).
    let mut seen = 0;
    for m in ALL_MARKS.iter() {
        for c in ALL_CHANNELS.iter() {
            let r = rule_for(m, c);
            if r.obligation != Obligation::Cannot || !r.settable {
                continue;
            }
            seen += 1;
            let name = channel_name(c);
            let d = check(
                &base().layer(Layer::new(m.clone()).encode(c.clone(), "gdp")),
                &data(),
            );
            // Match on the channel under test: a mark can refuse more than
            // one binding at a time, and `edge` refuses the base spec's `x`
            // before it ever reaches `size`.
            let wanted = format!("`{name}` cannot be bound");
            let msg = d
                .iter()
                .find(|d| d.message.contains(&wanted))
                .map(|d| d.message.clone())
                .unwrap_or_else(|| panic!("{name} on {} must refuse", mark_name(m)));
            assert!(
                msg.contains(&format!("style({name} = )")),
                "{name} on {}: {msg}",
                mark_name(m)
            );
        }
    }
    assert!(seen >= 5, "expected the set-only class, found {seen}");
}

#[test]
fn setting_a_feature_the_mark_does_not_have_is_illegal() {
    // `shape` on bar is Cannot for a different reason than `opacity` on
    // line: a bar has no glyph at all, so there is nothing to set either.
    let d = check(
        &base().layer(Layer::new(Mark::Bar).style_shape("square")),
        &data(),
    );
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("has no shape to set"));
}

#[test]
fn mapping_and_setting_the_same_feature_is_illegal() {
    // Honoring one would mean silently dropping the other.
    let d = check(
        &base().layer(
            Layer::new(Mark::Point)
                .encode(Channel::Color, "continent")
                .style_color("red"),
        ),
        &data(),
    );
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("one layer cannot do both"));
}

/// **A color the reading fills by itself is a mapping too** (spec §8, the column
/// rules' third). Every two-dimensional reading measures with `color` unbound, and
/// a set color beside it is the contradiction a written mapping is refused for:
/// drawn, a heatmap painted every cell the set color under a legend that still
/// decoded the count, and a contour dropped the setting without a word.
#[test]
fn a_set_color_over_a_color_the_reading_fills_is_illegal() {
    let readings = [
        (Layer::new(Mark::Zone).transform(Transform::Bin), "count"),
        (Layer::new(Mark::Zone).transform(Transform::Density), "density"),
        (banded_zone(), "level"),
    ];
    for (layer, measure) in readings {
        let d = check(&base().layer(layer.style_color("black")), &data());
        let said = msgs(&d);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(&format!("maps color to its `{measure}` by itself"))
            && x.message.contains("one layer cannot do both")), "{measure}: {said:?}");
    }
    // Bands are levels, so their refusal names the lines that can be one color.
    let d = check(&base().layer(banded_zone().style_color("black")), &data());
    assert!(msgs(&d).iter().any(|m| m.contains("write `path * density` with `style(color = \"black\")`")),
        "{:?}", msgs(&d));
    // The tile plot fills color the same way, over two categories.
    let tiles = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count).style_color("black"));
    assert!(msgs(&check(&tiles, &data())).iter()
        .any(|m| m.contains("maps color to its `count` by itself")));
    // Opacity is not filled by the reading, so setting it is still a setting.
    let mut faded = Layer::new(Mark::Zone).transform(Transform::Bin);
    faded.style.opacity = Some(0.5);
    let d = check(&base().layer(faded), &data());
    assert!(!d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
}

/// A `zone` banded by its density's levels.
fn banded_zone() -> Layer {
    let mut z = Layer::new(Mark::Zone).transform(Transform::Density);
    z.density = Some(crate::ir::DensitySpec { levels: Some(4), ..Default::default() });
    z
}

/// **A contour with an axis missing is offered the whole sentence, once**
/// (ruled 2026-12-16). The offer named only the two axes, so `path * contour +
/// x(<a>) + y(<b>)` was refused in turn for the value it traces, which a flat plot
/// names with `color` and a cube with `z`; and the general missing-`y` refusal
/// said beside it that `contour` "reads the column named there". Each offer,
/// filled with a grid's columns, draws.
#[test]
fn a_contour_missing_an_axis_is_offered_a_sentence_that_draws() {
    let d = grid_data(6, 6);
    let fatal = |s: &PlotSpec| check(s, &d).into_iter().filter(|m| m.is_fatal())
        .map(|m| m.message).collect::<Vec<_>>();
    for (mark, name) in [(Mark::Path, "path"), (Mark::Zone, "zone")] {
        let said = fatal(&PlotSpec::new().data("t").x("x")
            .layer(Layer::new(mark.clone()).transform(Transform::Contour)));
        assert_eq!(said.len(), 1, "one refusal for one mistake: {said:?}");
        assert!(said[0].contains(&format!(
            "Write `{name} * contour + x(<a>) + y(<b>) + color(<value>)`.")), "{}", said[0]);
        let offered = PlotSpec::new().data("t").x("x").y("y")
            .layer(Layer::new(mark.clone()).transform(Transform::Contour)
                .encode(Channel::Color, "h"));
        assert!(fatal(&offered).is_empty(), "{name}: the offer is refused: {:?}",
            fatal(&offered));
    }
    let said = fatal(&PlotSpec::new().data("t").x("x").coord(cube())
        .layer(Layer::new(Mark::Path).transform(Transform::Contour)));
    assert!(said.iter().any(|m| m.contains("Write `path * contour + x(<a>) + y(<b>) + z(<value>)`.")),
        "{said:?}");
    let offered = grid_spec().coord(cube())
        .layer(Layer::new(Mark::Path).transform(Transform::Contour));
    assert!(fatal(&offered).is_empty(), "the cube's offer is refused: {:?}", fatal(&offered));
    // A layer that names its value is offered the axes alone.
    let said = fatal(&PlotSpec::new().data("t").x("x")
        .layer(Layer::new(Mark::Path).transform(Transform::Contour).encode(Channel::Color, "h")));
    assert!(said.iter().any(|m| m.contains("Write `path * contour + x(<a>) + y(<b>)`.")),
        "{said:?}");
    // A flat surface is sent to the cube, and a contour or a reduction there reads
    // the height, so the offer binds it: the flat value's column when there is one.
    let said = fatal(&PlotSpec::new().data("t").x("x")
        .layer(Layer::new(Mark::Surface).transform(Transform::Contour)));
    assert!(said.iter().any(|m| m.contains("Write `surface * contour + x(<a>) + y(<b>) + z(<value>)`.")),
        "{said:?}");
    let said = fatal(&PlotSpec::new().data("t").x("x").y("y")
        .layer(Layer::new(Mark::Surface).transform(Transform::Contour).encode(Channel::Color, "h")));
    assert!(said.iter().any(|m| m.contains("`surface * contour + x(x) + y(y) + z(h) + space()`")),
        "{said:?}");
    let offered = grid_spec().coord(cube())
        .layer(Layer::new(Mark::Surface).transform(Transform::Contour));
    assert!(fatal(&offered).is_empty(), "the surface's offer is refused: {:?}", fatal(&offered));
}

/// **`contour(at = )` names the values to trace** (ruled 2026-12-12), in the
/// measure's own units: given alone, at least one, each once, and each strictly
/// inside the range the table measures, since a level at or past its edge is
/// crossed nowhere and would draw nothing.
#[test]
fn contour_at_names_values_inside_the_range_once_and_alone() {
    let d = grid_data(6, 6); // h = x * y, from 0 to 25
    let with = |levels: Option<usize>, at: Vec<f64>| {
        let mut l = Layer::new(Mark::Path).transform(Transform::Contour).encode(Channel::Color, "h");
        l.contour = Some(crate::ir::ContourSpec { levels, at: Some(at), ..Default::default() });
        PlotSpec::new().data("t").x("x").y("y").layer(l)
    };
    let fatal = |s: &PlotSpec| check(s, &d).into_iter()
        .filter(|m| m.is_fatal()).map(|m| m.message).collect::<Vec<_>>().join(" ");
    assert_eq!(fatal(&with(None, vec![4.0, 12.5])), "", "two values inside the range draw");
    // In the cube the height names the value.
    let mut cube_layer = Layer::new(Mark::Path).transform(Transform::Contour);
    cube_layer.contour = Some(crate::ir::ContourSpec { at: Some(vec![4.0]), ..Default::default() });
    let cubed = grid_spec().coord(cube()).layer(Layer::new(Mark::Surface)).layer(cube_layer);
    assert_eq!(fatal(&cubed), "", "in the cube");
    let both = fatal(&with(Some(3), vec![4.0]));
    assert!(both.contains("takes `levels` or `at`, not both"), "{both}");
    let none = fatal(&with(None, vec![]));
    assert!(none.contains("names no value") && none.contains("leave `at` out"), "{none}");
    let nan = fatal(&with(None, vec![f64::NAN]));
    assert!(nan.contains("not a number"), "{nan}");
    let twice = fatal(&with(None, vec![4.0, 4.0]));
    assert!(twice.contains("names 4 twice"), "{twice}");
    let outside = fatal(&with(None, vec![4.0, 30.0]));
    assert!(outside.contains("names 30, which is not between the lowest and the highest value \
        of `h`, 0 and 25"), "{outside}");
    // The lowest value is crossed nowhere: a value there counts as at or above it.
    let edge = fatal(&with(None, vec![0.0, 25.0]));
    assert!(edge.contains("names 0, 25, which are not between"), "{edge}");
}

/// **Lines and plateaus take one color** (ruled 2026-12-10). A level shows itself
/// by where its line runs or how high its plateau stands, so `style(color = )`
/// paints every one that ink: on `path * density`, on `path * contour` beside the
/// `color()` that names its value, in the cube, and on the floor. A `zone`'s bands
/// show their level only by color, so there the pair stays refused, toward the
/// lines.
#[test]
fn lines_and_plateaus_of_levels_take_one_color() {
    let d = grid_data(6, 6);
    let fatal = |s: &PlotSpec, d: &HashMap<String, DataFrame>| check(s, d).into_iter()
        .filter(|m| m.is_fatal()).map(|m| m.message).collect::<Vec<_>>();
    let contour = |m: Mark| Layer::new(m).transform(Transform::Contour).style_color("black");
    // Flat: the color names the value, the setting paints the lines.
    let flat = PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path).encode(Channel::Color, "h"));
    assert!(fatal(&flat, &d).is_empty(), "{:?}", fatal(&flat, &d));
    // The same with `color` written once for the whole plot.
    let mut plot_wide = PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path));
    plot_wide.channels.insert(Channel::Color, crate::ir::ChannelDef::field("h"));
    assert!(fatal(&plot_wide, &d).is_empty(), "{:?}", fatal(&plot_wide, &d));
    // In the cube, on the floor, terraced.
    for layer in [contour(Mark::Path), contour(Mark::Path).transform(Transform::Floor), contour(Mark::Surface)] {
        let spec = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
            .layer(Layer::new(Mark::Surface)).layer(layer);
        assert!(fatal(&spec, &d).is_empty(), "{:?}", fatal(&spec, &d));
    }
    // A density's lines, flat.
    let dens = base().layer(Layer::new(Mark::Path).transform(Transform::Density).style_color("black"));
    assert!(fatal(&dens, &data()).is_empty(), "{:?}", fatal(&dens, &data()));
    // A zone's bands are refused, toward the lines.
    let bands = PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Zone).encode(Channel::Color, "h"));
    let r = fatal(&bands, &d);
    assert!(r.iter().any(|m| m.contains("only by their colors") && m.contains("write `path * contour`")), "{r:?}");
    // One color leaves nothing for a palette to hand out.
    let mut pal = flat.clone();
    pal.palette = PaletteDef::Named("viridis".into());
    assert!(fatal(&pal, &d).iter().any(|m| m.contains("`palette()` chooses the colors")), "{:?}", fatal(&pal, &d));
}

/// **A channel reads the rows the mark draws** (spec §8, the column rules' fourth).
/// A name the transform writes means the transform's column even when the table
/// holds one by that name, since the transform replaced the rows; `count` and
/// `name` are ordinary names in a table, so this draws, with a note that says which
/// column was read. Before, the measure axis refused it while every other channel
/// took the transform's column without a word.
#[test]
fn a_written_name_the_table_also_holds_draws_with_a_note() {
    let counted = || {
        let mut m = data();
        let t = m.remove("t").unwrap().with_float("count", vec![5.0, 6.0, 7.0])
            .with_str("name", vec!["p".into(), "q".into(), "r".into()])
            .with_float("degree", vec![99.0, 99.0, 99.0]);
        m.insert("t".to_string(), t);
        m
    };
    let note = |d: &[Diagnostic], name: &str| d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains(&format!("names the `{name}` that"))
        && x.message.contains(&format!("not your table's `{name}` column")));
    // On the measure axis, with the direction a table of tallies needs.
    let bars = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).encode(Channel::Y, "count"));
    let d = check(&bars, &counted());
    assert!(note(&d, "count") && !d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
    assert!(msgs(&d).iter().any(|m| m.contains("write `bar * sum + y(count)`")), "{:?}", msgs(&d));
    // On the color a heatmap fills.
    let cells = base().layer(Layer::new(Mark::Zone).transform(Transform::Bin).encode(Channel::Color, "count"));
    let d = check(&cells, &counted());
    assert!(note(&d, "count") && !d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
    // On the columns a layout publishes about its nodes.
    let net = || CoordSpace::Network(crate::ir::NetworkView::default());
    let nodes = PlotSpec::new().data("t").coord(net())
        .layer(Layer::new(Mark::Point).layout("continent", "region").encode(Channel::Size, "degree"))
        .layer(Layer::new(Mark::Text).layout("continent", "region").encode(Channel::Label, "name"));
    let d = check(&nodes, &counted());
    assert!(note(&d, "degree") && note(&d, "name"), "{:?}", msgs(&d));
    // On the ring axis a partition writes.
    let mut deep = counted();
    let t = deep.remove("t").unwrap().with_float("depth", vec![99.0, 99.0, 99.0]);
    deep.insert("t".to_string(), t);
    let rings = PlotSpec::new().data("t").x("gdp").y("depth")
        .layer(Layer::new(Mark::Zone).partition(&["continent"]));
    let d = check(&rings, &deep);
    assert!(note(&d, "depth"), "{:?}", msgs(&d));
    // A label nobody wrote is filled by the reading, and clashes with nothing.
    let unnamed = PlotSpec::new().data("t").coord(net())
        .layer(Layer::new(Mark::Text).layout("continent", "region"));
    let d = check(&unnamed, &counted());
    assert!(!d.iter().any(|x| x.message.contains("not your table's")), "{:?}", msgs(&d));
    // Without a clash there is nothing to say.
    let d = check(&bars, &data());
    assert!(!d.iter().any(|x| x.message.contains("not your table's")), "{:?}", msgs(&d));
}

/// **The one refusal under the fourth column rule is a real collision**: another
/// channel reads the table's column of the same name, so it is carried into the
/// drawn rows beside the written one, and one name would mean two columns.
#[test]
fn a_written_name_that_another_channel_reads_from_the_table_is_illegal() {
    let mut m = data();
    let t = m.remove("t").unwrap().with_str("count", vec!["low".into(), "high".into(), "low".into()]);
    m.insert("t".to_string(), t);
    let both = PlotSpec::new().data("t").x("count")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count).encode(Channel::Y, "count"));
    let d = check(&both, &m);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`x(count)` reads your table's `count` column")
        && x.message.contains("one name would mean two columns")
        && x.message.contains("leave `y()` out")), "{:?}", msgs(&d));
    // The table's column as the category alone is no collision: the tally goes on `y`.
    let one = PlotSpec::new().data("t").x("count")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    let d = check(&one, &m);
    assert!(!d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
}

/// **`short` writes a large number short** (spec §10), judged as `decimals` is:
/// drawn on a label, an axis and a key (since 2026-10-15), refused on a column of
/// text, and nothing to judge when it is set to false.
#[test]
fn short_writes_a_labels_numbers_and_nothing_else() {
    let labeled = |field: &str, short: bool| PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Text).encode_def(Channel::Label,
            ChannelDef { short: Some(short), ..ChannelDef::field(field) }));
    let d = check(&labeled("life", true), &data());
    assert!(!d.iter().any(|x| x.is_fatal() || x.message.contains("short")), "{:?}", msgs(&d));
    let d = check(&labeled("continent", true), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`continent` is read as categories")
        && x.message.contains("no number to write short")), "{:?}", msgs(&d));
    assert!(!check(&labeled("continent", false), &data()).iter().any(|x| x.is_fatal()));
    let mut spec = PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Point));
    spec.x = Some(ChannelDef { short: Some(true), ..ChannelDef::field("gdp") });
    let d = check(&spec, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "an axis writes its numbers short: {:?}", msgs(&d));
}

/// **`decimals` rounds what a label prints** (spec §10): a reader cannot round a
/// mean gog computes, so the binding carries the places. Only `label` prints a
/// column's numbers as text of its own, a column of text has none to round
/// (a written one included), and more places than a measurement carries is a
/// mistake about the number.
#[test]
fn decimals_round_a_labels_numbers_and_nothing_else() {
    let labeled = |field: &str, d: u32| PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Text).encode_def(Channel::Label,
            ChannelDef { decimals: Some(d), ..ChannelDef::field(field) }));
    let d = check(&labeled("life", 1), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    let d = check(&labeled("continent", 1), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`continent` is read as categories, names rather than numbers")), "{:?}", msgs(&d));
    let d = check(&labeled("life", 12), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("Write a number from 0 to 10")), "{:?}", msgs(&d));
    // A written name of text: a partition's `name`.
    let d = check(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Text).partition(&["continent", "region"])
            .encode_def(Channel::Label, ChannelDef { decimals: Some(1), ..ChannelDef::field("name") })), &data());
    assert!(d.iter().any(|x| x.message.contains("`name` is read as categories")), "{:?}", msgs(&d));
    // On an axis: drawn since 2026-10-15.
    let mut spec = PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Point));
    spec.x = Some(ChannelDef { decimals: Some(1), ..ChannelDef::field("gdp") });
    let d = check(&spec, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "an axis rounds its numbers: {:?}", msgs(&d));
}

/// **A stated format is written where a number is printed, and refused where it
/// cannot be** (2026-10-15). `percent` and `short` are two ways to write one
/// number; a log axis writes powers (not yet another way); a date is written as
/// a date; an axis or a key left out prints nothing; a map writes degrees; a
/// space with no axis prints none; `play`'s strip does not take a format yet;
/// and two layers cannot write one axis two ways.
#[test]
fn a_number_format_is_refused_where_it_cannot_be_written() {
    let axis = |def: ChannelDef| {
        let mut spec = PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Point));
        spec.x = Some(def);
        msgs(&check(&spec, &data()))
    };
    let pct = |d: ChannelDef| ChannelDef { percent: Some(true), ..d };
    assert!(axis(pct(ChannelDef::field("gdp"))).iter().all(|m| !m.contains("percent")));
    assert!(axis(ChannelDef { short: Some(true), ..pct(ChannelDef::field("gdp")) }).iter()
        .any(|m| m.contains("asks for both `short` and `percent`")));
    assert!(axis(ChannelDef { scale: Some(ScaleType::Log), ..pct(ChannelDef::field("gdp")) }).iter()
        .any(|m| m.contains("is valid grammar, but this engine does not write a log axis's \
            numbers another way: a log axis writes them as the powers of its base")));
    assert!(axis(ChannelDef { axis: Some(false), ..pct(ChannelDef::field("gdp")) }).iter()
        .any(|m| m.contains("its axis is left out")));
    let keyed = |def: ChannelDef| msgs(&check(&base().layer(
        Layer::new(Mark::Point).encode_def(Channel::Color, def)), &data()));
    assert!(keyed(pct(ChannelDef::field("life"))).iter().all(|m| !m.contains("percent")));
    assert!(keyed(ChannelDef { legend: Some(false), ..pct(ChannelDef::field("life")) }).iter()
        .any(|m| m.contains("its key is left out")));
    let played = msgs(&check(&base().layer(Layer::new(Mark::Point).encode_def(Channel::Play,
        pct(ChannelDef::field("life")))), &data()));
    assert!(played.iter().any(|m| m.contains("is valid grammar, but this engine does not write \
        the numbers `play` prints as percents")), "{played:?}");
    let mut two = base().layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Line).encode_def(Channel::X, pct(ChannelDef::field("gdp"))));
    two.x = Some(ChannelDef::field("gdp"));
    assert!(msgs(&check(&two, &data())).iter().any(|m| m.contains("writes the numbers of the x axis \
        its own way")));
}

/// **A text prints a summary** (spec §8, the rows rule). `text * mean + label(life)`
/// was refused as "no label to draw", which the rows rule made the wrong reason:
/// the summary's rows hold `life`, reduced in place, and the key. A label those rows
/// do not hold is refused toward the two they do, a missing label is told which
/// prints the summary, and a text that summarizes reads its orientation as a bar.
#[test]
fn a_text_prints_the_summary_its_rows_hold() {
    for t in [Transform::Sum, Transform::Mean, Transform::Median, Transform::Max,
              Transform::Min, Transform::Quantile] {
        assert_eq!(mark_takes_transform(&Mark::Text, &t), TransformLegality::Combines, "{t:?}");
    }
    for t in [Transform::Smooth, Transform::Range] {
        assert_eq!(mark_takes_transform(&Mark::Text, &t), TransformLegality::None, "{t:?}");
    }
    // Refused for what each is, not as "one summary per key", which a text prints.
    let refusal = |t: Transform| check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Text).transform(t).encode(Channel::Label, "life")), &data())
        .into_iter().filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>().join(" ");
    let m = refusal(Transform::Smooth);
    assert!(m.contains("fits a curve at points of its own") && m.contains("`text * mean"), "{m}");
    let m = refusal(Transform::Range);
    assert!(m.contains("a low and a high value") && m.contains("`text * max`"), "{m}");
    assert!(!m.contains("one summary per key"), "{m}");
    let mean = |label: Option<&str>| {
        let l = Layer::new(Mark::Text).transform(Transform::Mean);
        PlotSpec::new().data("t").x("continent").y("life")
            .layer(match label { Some(f) => l.encode(Channel::Label, f), None => l })
    };
    for ok in ["life", "continent"] {
        let d = check(&mean(Some(ok)), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "label({ok}): {:?}", msgs(&d));
    }
    let d = check(&mean(Some("region")), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("which have no `region`")
        && x.message.contains("`label(life)` prints each mean")
        && x.message.contains("`label(continent)` names each one")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("no label to draw")), "{:?}", msgs(&d));
    let d = check(&mean(None), &data());
    assert!(d.iter().any(|x| x.message.contains(
        "`label(life)` prints the mean that `text * mean` computes")), "{:?}", msgs(&d));

    // On its side, beside horizontal bars: grouped by the category on `y`.
    let sideways = Layer::new(Mark::Text).transform(Transform::Mean).encode(Channel::Label, "life");
    assert!(reads_orientation(&sideways));
    assert!(!reads_orientation(&Layer::new(Mark::Text)));
    let d = check(&PlotSpec::new().data("t").x("life").y("continent").layer(sideways), &data());
    assert!(!d.iter().any(|x| x.is_fatal() || x.message.contains("every group holds")), "{:?}", msgs(&d));
    let d = check(&PlotSpec::new().data("t").y("continent")
        .layer(Layer::new(Mark::Text).transform(Transform::Count).encode(Channel::Label, "count")), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "sideways count labels: {:?}", msgs(&d));
}

/// **A point that counts reads its orientation as a text that counts does.** The
/// dot stands where the label is printed, so `point * count + y(continent)` and
/// the sideways dot plot lie on their side; they were refused for naming `y`.
/// A plain point is a scatter and still reads no orientation.
#[test]
fn a_counting_point_reads_its_orientation_as_a_text_does() {
    assert!(!reads_orientation(&Layer::new(Mark::Point)));
    for (t, axis) in [(Transform::Count, "continent"), (Transform::Proportion, "continent"),
                      (Transform::Bin, "life"), (Transform::Density, "life")] {
        let point = Layer::new(Mark::Point).transform(t.clone());
        assert!(reads_orientation(&point), "{t:?}");
        let d = check(&PlotSpec::new().data("t").y(axis).layer(point), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "point * {t:?} + y({axis}): {:?}", msgs(&d));
    }
    let dots = |t: Transform, axis: &str| check(&PlotSpec::new().data("t").y(axis)
        .layer(Layer::new(Mark::Point).transform(t).transform(Transform::Stack)), &data());
    for (t, axis) in [(Transform::Count, "continent"), (Transform::Bin, "life")] {
        let d = dots(t.clone(), axis);
        assert!(!d.iter().any(|x| x.is_fatal()), "point * {t:?} * stack on its side: {:?}", msgs(&d));
    }
}

/// **A count the chain turned into a share is not a misspelling** (rule 1). `bin`
/// writes `count` and `proportion` replaces it, so `label(count)` was told to check
/// its spelling. It is told what replaced the count, with each direction only where
/// it draws: `color` on a `bar` draws neither number and is sent to `opacity`.
#[test]
fn a_count_turned_into_a_share_is_named_not_called_a_misspelling() {
    let refusal = |spec: PlotSpec| check(&spec, &data()).into_iter()
        .filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>().join(" ");
    let shares = |l: Layer| l.transform(Transform::Bin).transform(Transform::Proportion);
    let m = refusal(PlotSpec::new().data("t").x("life")
        .layer(shares(Layer::new(Mark::Text)).encode(Channel::Label, "count")));
    assert!(m.contains("`label(count)` names the `count` that `bin` writes")
        && m.contains("hold `proportion` and no `count`")
        && m.contains("`label(proportion)` reads the share")
        && m.contains("To read the counts, drop `proportion`.")
        && !m.contains("Check the spelling"), "{m}");
    // Beside a second layer of shares, the counts take `proportion` off both.
    let m = refusal(PlotSpec::new().data("t").x("life").layer(shares(Layer::new(Mark::Bar)))
        .layer(shares(Layer::new(Mark::Text)).encode(Channel::Label, "count")));
    assert!(m.contains("drop `proportion` from every layer that has it"), "{m}");
    let m = refusal(PlotSpec::new().data("t").x("life")
        .layer(shares(Layer::new(Mark::Bar)).encode(Channel::Color, "count")));
    // A bar's color reads numbers since 2026-12-03, so it is sent to the share.
    assert!(m.contains("`color(proportion)` reads the share"), "{m}");
    // `proportion` alone counts the rows too, and writes only the share.
    let m = refusal(PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Point).transform(Transform::Proportion).encode(Channel::Size, "count")));
    assert!(m.contains("`size(count)` names a count")
        && m.contains("derive the layer by `count`: `point * count`"), "{m}");
    // A misspelling is still one.
    let m = refusal(PlotSpec::new().data("t").x("life")
        .layer(Layer::new(Mark::Text).transform(Transform::Bin).encode(Channel::Label, "cuont")));
    assert!(m.contains("Check the spelling of `cuont`"), "{m}");
}

/// **An argument refused on a channel gives that channel's own reason** (the
/// consistency audit's F6). `decimals` and `short` told every channel but `label`
/// that it prints its numbers on an axis or a key, and `limits` and `scale` told
/// `label` and `play` that they distinguish categories. Each kind now says what
/// it does: an axis or a key chooses its own numbers, a category channel prints
/// none (refused as meaningless, not as not built), a label prints text, and a
/// play shows frames.
#[test]
fn an_argument_refused_on_a_channel_gives_that_channels_reason() {
    let said = |ch: Channel, field: &str, edit: fn(ChannelDef) -> ChannelDef| -> Vec<Diagnostic> {
        let mut layer = Layer::new(if ch == Channel::Label { Mark::Text } else { Mark::Point });
        layer.encodings.insert(ch.clone(), edit(ChannelDef::field(field)));
        check(&base().layer(layer), &data()).into_iter()
            .filter(|d| d.is_fatal() && (d.message.contains("decimals") || d.message.contains("short")
                || d.message.contains("`limits` on") || d.message.contains("`scale` on")))
            .collect()
    };
    let decimals = |d: ChannelDef| ChannelDef { decimals: Some(1), ..d };
    assert!(said(Channel::Color, "life", decimals).is_empty(), "a key rounds its numbers");
    let d = said(Channel::Shape, "continent", decimals);
    assert!(d[0].kind == DiagnosticKind::Illegal
        && d[0].message.contains("`shape` tells categories apart and prints no numbers, so there \
            is nothing to round"), "{d:?}");
    let d = said(Channel::Shape, "continent", |d| ChannelDef { short: Some(true), ..d });
    assert!(d[0].message.contains("so there is no number to write short"), "{d:?}");
    let d = said(Channel::Label, "life", |d| ChannelDef { limits: Some([Some(4.0), Some(5.0)]), ..d });
    assert!(d[0].message.contains("`label` prints each value as text rather than measuring it")
        && d[0].message.contains("To print fewer labels, filter the table first."), "{d:?}");
    assert!(!d[0].message.contains("distinguishes categories"), "{d:?}");
    let d = said(Channel::Play, "life", |d| ChannelDef { scale: Some(ScaleType::Log), ..d });
    assert!(d[0].message.contains("`play` shows each value as a frame of its own"), "{d:?}");
    let d = said(Channel::Shape, "continent", |d| ChannelDef { limits: Some([Some(1.0), Some(2.0)]), ..d });
    assert!(d[0].message.contains("`shape` distinguishes categories rather than measuring them"),
            "{d:?}");
}

/// **One pile can be horizontal** (the consistency audit's F8). `y` left out and a
/// statistic reading `x` makes one horizontal pile, as `y` alone makes one upright
/// pile; it was refused for its missing `y`. A tally's `x` stays its key, and with
/// no split there is nothing to divide, so the position is required again.
#[test]
fn one_pile_can_be_horizontal() {
    let pile = |l: Layer, x: Option<&str>| {
        let s = PlotSpec::new().data("t");
        let s = match x { Some(f) => s.x(f), None => s };
        s.layer(l)
    };
    let summed = Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Stack)
        .encode(Channel::Color, "continent");
    let spec = pile(summed.clone(), Some("gdp"));
    assert!(is_one_pile_sideways(&spec, &spec.layers[0], data().get("t")));
    assert!(check(&spec, &data()).is_empty(), "{:?}", msgs(&check(&spec, &data())));
    assert_eq!(plot_orient(&spec, &data()), Orient::Horizontal);
    // A tally's `x` is its key: bars per category, upright.
    let counted = Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Stack)
        .encode(Channel::Color, "region");
    let spec = pile(counted, Some("continent"));
    assert!(!is_one_pile_sideways(&spec, &spec.layers[0], data().get("t")));
    assert_eq!(plot_orient(&spec, &data()), Orient::Vertical);
    // In polar one pile is a pie only along `y`: the horizontal form is refused,
    // toward the pie.
    let polar = pile(summed.clone(), Some("gdp")).coord(CoordSpace::Polar(Default::default()));
    let d = check(&polar, &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("write `y(gdp)` in place of `x(gdp)`")),
            "{:?}", msgs(&d));
    // No split, nothing to divide: `y` is required again.
    let bare = Layer::new(Mark::Bar).transform(Transform::Sum);
    let d = check(&pile(bare, Some("gdp")), &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("`y()`")), "{:?}", msgs(&d));
}

/// **A statistic short of its column offers counting only where counting
/// draws** (2026-10-14). The hint beside "`line * mean` needs `y()`" sent `line *
/// mean + x(continent) + color(continent)` to `line * count`, whose one-row series
/// draw nothing, and `bar * bin * mean + x(continent)` to drop `mean`, leaving a
/// `bin` that cuts no category. A sweep of 672 sentences found 82 such
/// suggestions. Each is now checked alone in the plot first, as the
/// missing-position hint is, and a series mark is offered the count only when some
/// series holds two slots.
#[test]
fn a_statistic_short_of_its_column_offers_only_a_count_that_draws() {
    let d = data();
    let said = |spec: &PlotSpec| msgs(&check(spec, &d)).join(" / ");
    let mean = |mark: Mark| Layer::new(mark).transform(Transform::Mean);
    // Unsplit, the line runs through every slot, so the count is offered.
    let m = said(&PlotSpec::new().data("t").x("continent").layer(mean(Mark::Line)));
    assert!(m.contains("`line * mean` needs `y()`") && m.contains("write `line * count`."), "{m}");
    // Split by the slot's own column, each series holds one slot: no count, and
    // the direction says that `y()` alone would still draw nothing (the 0.6.1
    // round's A32), offering the mark that draws each position on its own.
    let m = said(&PlotSpec::new().data("t").x("continent")
        .layer(mean(Mark::Line).encode(Channel::Color, "continent")));
    assert!(m.contains("`line * mean` needs `y()`") && !m.contains("count the rows")
        && m.contains("Split by `color(continent)`, each `line` would then hold one position")
        && m.contains("use `point * mean`"), "{m}");
    // A split whose series cross several slots says nothing of the kind.
    let m = said(&PlotSpec::new().data("t").x("continent")
        .layer(mean(Mark::Line).encode(Channel::Color, "region")));
    assert!(m.contains("`line * mean` needs `y()`") && !m.contains("Split by"), "{m}");
    // A bin over a category is refused, so dropping the summary is not offered.
    let m = said(&PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean)));
    assert!(m.contains("needs `y()`") && !m.contains("drop `mean`"), "{m}");
    // Over numbers it still is.
    let m = said(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean)));
    assert!(m.contains("drop `mean`: `bar * bin`."), "{m}");
    // A text is offered the count with the label that prints it.
    let m = said(&PlotSpec::new().data("t").x("continent").layer(mean(Mark::Text)));
    assert!(m.contains("write `text * count`, and print each count with `label(count)`."), "{m}");
}

/// **A box's own summary is never spoken** (2026-10-14). The `box` mark carries
/// the `box` statistic without the reader typing it, and two messages named it
/// anyway: "`box * box` needs `y()`" for a box with no measure, and "`box * box *
/// proportion` cannot take a share of a span" beside the box's own refusal of
/// `proportion`. A sweep of 2,160 box sentences found 122 such messages.
#[test]
fn a_box_s_own_summary_is_not_spoken() {
    let d = data();
    let said = |spec: &PlotSpec| msgs(&check(spec, &d)).join(" / ");
    let m = said(&PlotSpec::new().data("t").x("continent").layer(Layer::new(Mark::Box)));
    assert!(m.contains("gog: `box` needs `y()`") && !m.contains("box * box"), "{m}");
    let m = said(&PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Box)));
    assert!(m.contains("gog: `box` needs `x()`") && !m.contains("box * box"), "{m}");
    let m = said(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Box).transform(Transform::Proportion)));
    assert!(m.contains("so the only transform it takes is `dodge`, but `proportion` was added")
        && !m.contains("box * box") && !m.contains("share of a span"), "{m}");
    // The share's other refusals stand down too: one offered `box * density`,
    // which the box refuses in turn.
    let m = said(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Box).transform(Transform::Density).transform(Transform::Proportion)));
    assert!(m.contains("so the only transform it takes is `dodge`, but `density`, `proportion` were added")
        && !m.contains("box * density +"), "{m}");
}

/// **A pile's measure is a number, so a text column is its key.** With no
/// statistic, `bar * stack + x(continent) + color(continent)` read `continent` as
/// the length of one horizontal pile, found nothing to add up, and drew an empty
/// panel in silence; `y(continent)` drew the upright one empty. Read as keys, both
/// are short of their measure, and the refusal names the count that draws.
#[test]
fn a_text_column_alone_is_a_key_and_not_a_pile() {
    let d = data();
    let df = d.get("t");
    let stacked = Layer::new(Mark::Bar).transform(Transform::Stack)
        .encode(Channel::Color, "continent");
    let flat = PlotSpec::new().data("t").x("continent").layer(stacked.clone());
    assert!(!is_one_pile_sideways(&flat, &flat.layers[0], df));
    let out = check(&flat, &d);
    assert!(out.iter().any(|x| x.is_fatal() && x.message.contains("`bar` needs `y()`")
        && x.message.contains("write `bar * count * stack`")), "{:?}", msgs(&out));
    let upright = PlotSpec::new().data("t").y("continent").layer(stacked);
    assert!(!is_one_pile(&upright, &upright.layers[0], df));
    let out = check(&upright, &d);
    assert!(out.iter().any(|x| x.is_fatal() && x.message.contains("`bar` needs `x()`")
        && x.message.contains("write `bar * count * stack`")), "{:?}", msgs(&out));
    // A text names no count until it is told to print one.
    let words = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "region"));
    let out = check(&words, &d);
    assert!(out.iter().any(|x| x.message.contains("print each count with `label(count)`")),
            "{:?}", msgs(&out));
    // The count is offered only where it draws: not to a stack with nothing to
    // pile, which `bar * count * stack` would refuse too, and not to a line,
    // whose counted series the renderer may find one row long.
    let unsplit = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack));
    let out = check(&unsplit, &d);
    assert!(out.iter().any(|x| x.message.contains("`bar` needs `y()`")), "{:?}", msgs(&out));
    assert!(!out.iter().any(|x| x.message.contains("count the rows")), "{:?}", msgs(&out));
    let line = PlotSpec::new().data("t").x("continent").layer(Layer::new(Mark::Line));
    let out = check(&line, &d);
    assert!(out.iter().any(|x| x.message.contains("`line` needs `y()`")), "{:?}", msgs(&out));
    assert!(!out.iter().any(|x| x.message.contains("count the rows")), "{:?}", msgs(&out));
    // A number alone is still the measure of one pile.
    let summed = PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Bar)
        .transform(Transform::Stack).encode(Channel::Color, "continent"));
    assert!(is_one_pile_sideways(&summed, &summed.layers[0], df));
}

/// **After `sum * proportion`, the column `sum` read still holds the sums** (ruled
/// 2026-10-11, building the feature a refusal had set aside the same day). The
/// shares are `proportion`, so `label(life)` beside them prints each sum, and
/// `label(proportion)` each share; neither is refused.
#[test]
fn a_statistics_column_beside_its_shares_holds_the_statistic() {
    let shares = |l: Layer| l.transform(Transform::Sum).transform(Transform::Proportion);
    for label in ["life", "proportion"] {
        let d = check(&PlotSpec::new().data("t").x("continent").y("life")
            .layer(shares(Layer::new(Mark::Text)).encode(Channel::Label, label)), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "label({label}): {:?}", msgs(&d));
    }
}

/// **A share named where the chain only counts is not a misspelling** (the mirror
/// of F4): `text * count + label(proportion)` is told the rows hold `count`, with
/// `label(count)` and the chain that writes shares.
#[test]
fn a_share_named_where_the_chain_only_counts_is_said_so() {
    let refusal = |spec: PlotSpec| check(&spec, &data()).into_iter()
        .filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>().join(" ");
    let m = refusal(PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Text).transform(Transform::Count).encode(Channel::Label, "proportion")));
    assert!(m.contains("`label(proportion)` names the share that `proportion` writes")
        && m.contains("`label(count)` reads the count")
        && m.contains("write `text * proportion`")
        && !m.contains("Check the spelling"), "{m}");
    let m = refusal(PlotSpec::new().data("t").x("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Bin).encode(Channel::Size, "proportion")));
    assert!(m.contains("write `point * bin * proportion`"), "{m}");
}

/// **The labels of dodged bars stand over their own bars** (spec §5; ruled
/// 2026-10-10). `text * dodge` was refused ("a label's width is its word, not a
/// slot"), and `group` on `text` with it, so `bar * mean * dodge + color(era)` could
/// not be labeled. A text now dodges as a bar does, given a split, and `group`
/// splits a text that dodges or summarizes without coloring its labels.
#[test]
fn a_dodged_text_labels_dodged_bars() {
    assert_eq!(mark_takes_transform(&Mark::Text, &Transform::Dodge), TransformLegality::Combines);
    let refused = |l: Layer| check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean).transform(Transform::Dodge)
            .encode(Channel::Color, "region"))
        .layer(l), &data())
        .into_iter().filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>().join(" ");
    let labels = || Layer::new(Mark::Text).transform(Transform::Mean).transform(Transform::Dodge)
        .encode(Channel::Label, "life");
    assert_eq!(refused(labels().encode(Channel::Group, "region")), "");
    assert_eq!(refused(labels().encode(Channel::Color, "region")), "");
    // The split's own column is on the summary's rows, so it can be printed.
    assert_eq!(refused(labels().encode(Channel::Group, "region").encode(Channel::Label, "region")), "");
    let m = refused(labels());
    assert!(m.contains("`text * dodge` has no groups to set side by side")
        && m.contains("`color(region)` or `group(region)`"), "{m}");
    // `group` with nothing to act on: toward `dodge` beside bars, toward `color` on a scatter.
    let m = refused(Layer::new(Mark::Text).encode(Channel::Label, "life").encode(Channel::Group, "region"));
    assert!(m.contains("over its own bar") && m.contains("`text * mean * dodge`"), "{m}");
    let d = check(&base().layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
        .encode(Channel::Group, "continent")), &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("no categorical axis")
        && x.message.contains("map `continent` to `color`")), "{:?}", msgs(&d));
}

/// **The labels of stacked bars sit in their own segments** (spec §5, 2026-11-03).
/// `text * stack` was refused ("a label has no measured height to accumulate"), so
/// `bar * sum * stack + color(era)` could not be labeled, and the refusal sent the
/// reader to `repel`, which moves labels apart and labels no segment. A text now
/// stacks as a bar does, given a split, and `group` splits it without coloring it.
#[test]
fn a_stacked_text_labels_stacked_bars() {
    assert_eq!(mark_takes_transform(&Mark::Text, &Transform::Stack), TransformLegality::Combines);
    let refused = |l: Layer| check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Stack)
            .encode(Channel::Color, "region"))
        .layer(l), &data())
        .into_iter().filter(|x| x.is_fatal()).map(|x| x.message).collect::<Vec<_>>().join(" ");
    let labels = || Layer::new(Mark::Text).transform(Transform::Sum).transform(Transform::Stack)
        .encode(Channel::Label, "life");
    assert_eq!(refused(labels().encode(Channel::Group, "region")), "");
    assert_eq!(refused(labels().encode(Channel::Color, "region")), "");
    let m = refused(labels());
    assert!(m.contains("`text * stack` has no groups to pile up")
        && m.contains("`color(region)` (or `group(region)`)"), "{m}");
    assert!(!m.contains("repel"), "a stacked label is not sent to `repel`: {m}");
}

/// **A centered stack takes a pile of one** (2026-11-06): the funnel, `bar * sum *
/// stack(baseline = "center") + y(stage)`, drawn from a plain table. Refused as "no
/// groups to pile up", its only way through was `group(<the slot's own column>)`, which
/// the group check calls a split that changes nothing. Centering moves even a pile of
/// one; the floor and the wiggle keep the refusal, since a lone pile on the floor is a
/// plain bar and a lone band has no neighbors to keep flat.
#[test]
fn a_centered_stack_takes_a_pile_of_one() {
    let funnel = |baseline: &str, mark: Mark| {
        let is_text = mark == Mark::Text;
        let mut l = Layer::new(mark).transform(Transform::Sum).transform(Transform::Stack);
        if is_text {
            l = l.encode(Channel::Label, "life");
        }
        l.stack = Some(crate::ir::StackSpec { share: None, baseline: Some(baseline.into()) });
        PlotSpec::new().data("t").y("continent").x("life").layer(l)
    };
    let fatal = |s: PlotSpec| check(&s, &data()).into_iter().filter(|x| x.is_fatal())
        .map(|x| x.message).collect::<Vec<_>>().join(" ");
    for mark in [Mark::Bar, Mark::Text] {
        assert_eq!(fatal(funnel("center", mark.clone())), "", "{mark:?} centered with no split");
        for b in ["zero", "wiggle"] {
            let m = fatal(funnel(b, mark.clone()));
            assert!(m.contains("has no groups to pile up")
                && m.contains("write `stack(baseline = \"center\")`"), "{mark:?} {b}: {m}");
        }
    }
}

/// **A number of your table is refused on rows a transform replaced** (spec §8, the
/// column rules' fourth; ruled 2026-10-10). `point * count + size(gdp)` was drawn
/// with `size` dropped and a `gdp` legend beside it, the key decoding sizes no point
/// had. What still reaches those rows keeps drawing: a category the transform groups
/// by, the column the statistic reads, a reading's own measuring column, and the
/// columns `group` and `play` split by before the transform runs.
#[test]
fn a_number_of_your_table_is_refused_on_rows_a_transform_replaced() {
    let refusal = |spec: PlotSpec| {
        check(&spec, &data()).into_iter()
            .find(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("names a column of your table"))
            .map(|x| x.message)
    };
    let by = |x: &str| PlotSpec::new().data("t").x(x);

    let m = refusal(by("continent").layer(Layer::new(Mark::Point).transform(Transform::Count)
        .encode(Channel::Size, "gdp"))).expect("a tally's rows have no gdp");
    assert!(m.contains("`point * count` replaces your rows with its own, one for each \
        `continent`, which have no `gdp`"), "{m}");
    assert!(m.contains("one row for each `continent`, holding its count and a summary of `gdp`. \
        Draw that table with `point`, without `count`, and put the count on `y`.")
        && m.contains("leave `size(gdp)` out"), "{m}");

    let m = refusal(by("continent").y("life").layer(Layer::new(Mark::Bar).transform(Transform::Mean)
        .encode(Channel::Opacity, "gdp"))).expect("a mean's rows have no gdp");
    assert!(m.contains("`bar * mean` replaces your rows") && m.contains("holding the mean of `life`"), "{m}");
    let m = refusal(by("life").layer(Layer::new(Mark::Point).transform(Transform::Bin)
        .encode(Channel::Color, "gdp"))).expect("a bin's rows have no gdp");
    assert!(m.contains("one for each bin"), "{m}");
    let m = refusal(by("gdp").y("life").layer(Layer::new(Mark::Point).transform(Transform::Smooth)
        .encode(Channel::Size, "value"))).expect("a fitted curve's points have no value");
    assert!(m.contains("the points of the curve it fits") && m.contains("a layer of their own"), "{m}");
    // A low and a high value cannot be redrawn by the mark alone, so the direction is
    // the reader's own rows in a layer beside it.
    let m = refusal(by("continent").y("life").layer(Layer::new(Mark::Line).transform(Transform::Range)
        .encode(Channel::Color, "gdp"))).expect("a range's rows have no gdp");
    assert!(m.contains("a low and a high value for each `continent`") && m.contains("a layer of their own"), "{m}");
    // A transform the mark does not take is refused on its own, and only so.
    let d = check(&by("continent").y("life").layer(Layer::new(Mark::Bar).transform(Transform::Range)
        .encode(Channel::Opacity, "gdp")), &data());
    assert!(d.iter().any(|x| x.message.contains("`range` produces a low value")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("names a column of your table")), "{:?}", msgs(&d));
    let m = refusal(PlotSpec::new().data("t").layer(Layer::new(Mark::Bar).transform(Transform::Count)
        .encode(Channel::Opacity, "gdp"))).expect("one row in all has no gdp");
    assert!(m.contains("with a single row, which has no `gdp`"), "{m}");
    // A category beside the number is a key, and the message names it with the axis.
    let m = refusal(by("continent").y("life").layer(Layer::new(Mark::Point).transform(Transform::Mean)
        .encode(Channel::Color, "region").encode(Channel::Size, "gdp"))).expect("still no gdp");
    assert!(m.contains("one for each `continent` and `region`"), "{m}");

    // Still drawn.
    for spec in [
        // A category is carried: the transform counts within it.
        by("continent").layer(Layer::new(Mark::Point).transform(Transform::Count)
            .encode(Channel::Color, "region")),
        // The column the statistic reads holds each mean, on any channel.
        by("continent").y("life").layer(Layer::new(Mark::Point).transform(Transform::Mean)
            .encode(Channel::Size, "life")),
        // A reading that measures with color reads its column there.
        by("continent").y("region").layer(Layer::new(Mark::Zone).transform(Transform::Mean)
            .encode(Channel::Color, "gdp")),
        // No transform, no replaced rows.
        by("gdp").y("life").layer(Layer::new(Mark::Point).encode(Channel::Size, "value")),
    ] {
        let d = check(&spec, &data());
        assert!(!d.iter().any(|x| x.message.contains("names a column of your table")), "{:?}", msgs(&d));
    }
    // `play` cuts the rows into frames before the transform runs.
    let played = by("continent").y("life").layer(Layer::new(Mark::Point).transform(Transform::Mean))
        .channel(Channel::Play, "value");
    assert!(refusal(played).is_none());

    // A written name over a table column of that name keeps its one note, for
    // however many channels say it, and no longer sends the reader to rename it.
    let mut own = data();
    let tab = own.remove("t").unwrap().with_float("count", vec![7.0, 8.0, 9.0]);
    own.insert("t".to_string(), tab);
    let d = check(&by("continent").layer(Layer::new(Mark::Point).transform(Transform::Count)
        .encode(Channel::Y, "count").encode(Channel::Size, "count")), &own);
    let notes: Vec<_> = d.iter().filter(|x| x.message.contains("not your table's")).collect();
    assert_eq!(notes.len(), 1, "{:?}", msgs(&d));
    assert_eq!(notes[0].kind, DiagnosticKind::Assumption);
    assert!(notes[0].message.contains("`y(count)` and `size(count)` name the `count`"), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    let d = check(&by("continent").layer(Layer::new(Mark::Point).transform(Transform::Count)
        .encode(Channel::Size, "count")), &own);
    assert!(d.iter().any(|x| x.message.contains("summarize it into a table of its own")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("rename it")), "{:?}", msgs(&d));
}

/// **A column a transform writes is a column** (spec §8, the column rules' first).
/// Named on a channel it was not drawn on, it was refused as "not in the data. Check
/// the spelling", which sent the reader after a typo that was not there. A tally's
/// measure is drawn on every aesthetic that draws a number now (the renderer writes
/// it under its own name), the wrong kind gets the channel's type refusal, a pair
/// not drawn yet is refused as not built, and a real misspelling is still one.
#[test]
fn a_pair_transforms_middle_value_is_refused_toward_the_layer_that_computes_it() {
    // A pair transform's middle value is kept for the dot an `interval` draws and
    // is not a column a sentence names (ruled 2026-11-20): each one is a statistic
    // another layer computes, so the refusal names that layer, and says no "yet".
    for (t, layer) in [(Transform::Confidence, "`line * mean` joins them"),
                       (Transform::Deviation, "`line * mean` joins them"),
                       (Transform::SmoothBand, "`line * smooth`"),
                       (Transform::StraightBand, "`line * straight`")] {
        let d = check(&PlotSpec::new().data("t").x("gdp").y("center")
            .layer(Layer::new(Mark::Line).transform(t.clone())), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("`y(center)` is not a column a sentence can name")
            && x.message.contains(layer)), "{t:?}: {:?}", msgs(&d));
        assert!(!d.iter().any(|x| x.message.contains("yet")), "{t:?}: {:?}", msgs(&d));
    }
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Text).transform(Transform::Confidence)
            .encode(Channel::Label, "center")), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`label(center)` is not a column a sentence can name")
        && x.message.contains("`text * mean` with `label()`")), "{:?}", msgs(&d));
    // `order()` by it is refused the same way, toward the measured column.
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Interval).transform(Transform::Confidence))
        .order("center"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`order(center)` is not a column a sentence can name")
        && x.message.contains("`order(life)` ranks each category by the same value")),
        "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("yet")), "{:?}", msgs(&d));
    // Turned on its side, the measure is on `x`, and so are the channel and the column.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("continent")
        .layer(Layer::new(Mark::Interval).transform(Transform::Confidence))
        .order("center"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`order(gdp)` ranks each category by the same value")),
        "{:?}", msgs(&d));
    let d = check(&PlotSpec::new().data("t").x("center").y("gdp")
        .layer(Layer::new(Mark::Line).transform(Transform::Confidence)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`x(center)` is not a column a sentence can name")),
        "{:?}", msgs(&d));
}

#[test]
fn a_written_column_is_judged_by_its_channel_not_called_missing() {
    let one = |spec: PlotSpec| {
        let d = check(&spec, &data());
        assert!(!d.iter().any(|x| x.message.contains("not in the data")), "{:?}", msgs(&d));
        d
    };
    let counted = |mark: Mark| Layer::new(mark).transform(Transform::Count);

    // Drawn: a point sized by its tally, and the count written on each bar.
    let d = one(PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Point).encode(Channel::Size, "count")));
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    let d = one(PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Bar))
        .layer(counted(Mark::Text).encode(Channel::Label, "count")));
    assert!(!d.iter().any(|x| x.is_fatal()), "count labels draw: {:?}", msgs(&d));

    // A counting text with no label is told which label prints the count, and a
    // label its summary rows do not hold is refused toward the two that they do.
    for t in [Transform::Count, Transform::Bin, Transform::Proportion, Transform::Density] {
        assert_eq!(mark_takes_transform(&Mark::Text, &t), TransformLegality::Combines, "{t:?}");
    }
    let d = check(&PlotSpec::new().data("t").x("continent").layer(counted(Mark::Text)), &data());
    assert!(d.iter().any(|x| x.message.contains("`label(count)` prints the count")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("no label to draw")), "{:?}", msgs(&d));
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Text).encode(Channel::Label, "region")), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("which have no `region`")
        && x.message.contains("`label(count)` prints each count")
        && x.message.contains("`label(continent)` names each one")), "{:?}", msgs(&d));

    // A table holding a `count` of its own: the tally is still the one on the rows
    // the point draws, and the message says which `count` was read.
    let mut own = data();
    let tab = own.remove("t").unwrap().with_float("count", vec![7.0, 8.0, 9.0]);
    own.insert("t".to_string(), tab);
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Point).encode(Channel::Size, "count")), &own);
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains("not your table's `count` column")), "{:?}", msgs(&d));

    // The wrong kind: the channel's own type refusal. A label's color takes
    // categories only; a bar's takes the count since 2026-12-03.
    let d = one(PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Text).encode(Channel::Label, "count").encode(Channel::Color, "count")));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("names the `count` that `text * count` writes, a continuous")
        && x.message.contains("needs a categorical (text) column")), "{:?}", msgs(&d));
    let d = one(PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Bar).encode(Channel::Color, "count")));
    assert!(!d.iter().any(|x| x.is_fatal()), "a bar's color takes its count: {:?}", msgs(&d));

    // A sunburst giving each node a color of its own is refused, settled (ruled
    // 2026-11-20), toward the colorings worth having: the first level, the last,
    // and the ring. No "yet", since nothing is owed.
    let d = one(PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Zone).partition(&["continent", "region"])
            .encode(Channel::Color, "name")));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`color(name)` would give every node of `zone * partition`")
        && x.message.contains("`color(continent)` gives each branch its own color")
        && x.message.contains("`color(region)` each part at the last level")
        && x.message.contains("by the ring, with `color(depth)`")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("yet")), "{:?}", msgs(&d));
    // Drawn: a sunburst colored by its ring, and a ring's number printed on it.
    for (mark, ch) in [(Mark::Zone, Channel::Color), (Mark::Text, Channel::Label)] {
        let d = one(PlotSpec::new().data("t").x("gdp")
            .layer(Layer::new(mark).partition(&["continent", "region"]).encode(ch, "depth")));
        assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    }

    // A node's column asked of the links between nodes.
    let net = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Edge).layout("continent", "region").encode(Channel::Color, "degree"))
        .coord(CoordSpace::Network(crate::ir::NetworkView::default()));
    let d = one(net);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("an `edge` draws the links between the nodes")), "{:?}", msgs(&d));

    // A slot takes its paint from `style()`, whatever the column, its own name
    // included (ruled 2026-11-20), and the refusal is said once; a band, which
    // crosses every stage, has no one name.
    let slots = |mark: Mark| PlotSpec::new().data("t")
        .layer(Layer::new(mark).flow(&["continent", "region"]).encode(Channel::Color, "name"));
    let d = one(slots(Mark::Zone));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`color()` does not combine with `zone` under `flow`")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("names the `name`")), "{:?}", msgs(&d));
    let d = one(slots(Mark::Ribbon));
    assert!(d.iter().any(|x| x.message.contains("a `ribbon` draws the bands")), "{:?}", msgs(&d));

    // A misspelling is still one.
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(counted(Mark::Point).encode(Channel::Size, "cuont")), &data());
    assert!(d.iter().any(|x| x.message.contains("`size(cuont)` refers to a column that is not \
        in the data")), "{:?}", msgs(&d));
}

/// **A cluster tree's distance axis takes its name**, `distance`, the column the
/// tree writes, like `y(count)` under a tally: said out loud, and the place to give
/// that axis its settings. Either orientation, and the tree's other aesthetics keep
/// their refusal except for the tree's own column, which is not drawn there yet.
#[test]
fn a_cluster_tree_takes_its_distance_axis_by_name() {
    let tree = || Layer::new(Mark::Path).cluster(Some("amount"), Some("nutrient"));
    for spec in [
        PlotSpec::new().data("t").x("food").y("distance").layer(tree()),
        PlotSpec::new().data("t").x("distance").y("food").layer(tree()),
    ] {
        let d = check(&spec, &cluster_table());
        assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    }
    let sideways = PlotSpec::new().data("t").x("distance").y("food").layer(tree());
    assert_eq!(synth_axis(&sideways, &sideways.layers[0], cluster_table().get("t")), Channel::X);
    // The distance axis alone binds no leaves, and says so once.
    let d = check(&PlotSpec::new().data("t").y("distance").layer(tree()), &cluster_table());
    assert!(d.iter().any(|x| x.message.contains("nothing here binds one")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.kind == DiagnosticKind::Unsupported
        || x.message.contains("names ``")), "{:?}", msgs(&d));

    let colored = |field: &str| check(&PlotSpec::new().data("t").x("food")
        .layer(tree().encode(Channel::Color, field)), &cluster_table());
    // Drawn: every vertex of the strokes holds the distance it is drawn at.
    let d = colored("distance");
    assert!(!d.iter().any(|x| x.is_fatal() || x.kind == DiagnosticKind::Unsupported), "{:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("has nothing to read")), "{:?}", msgs(&d));
    let d = colored("price");
    assert!(d.iter().any(|x| x.message.contains("has nothing to read")), "{:?}", msgs(&d));
}

/// Growing a *which one?* vocabulary and warning past it are one piece of
/// work, so the test asserts them together: the limit the warning names is
/// the length of the array the renderer cycles over, never a literal.
#[test]
fn a_which_one_channel_says_when_its_vocabulary_starts_over() {
    let n = SHAPE_NAMES.len();
    let many: Vec<String> = (0..n + 3).map(|i| format!("c{i}")).collect();
    let df = DataFrame::new()
        .with_float("gdp", (0..many.len()).map(|i| i as f64).collect())
        .with_float("life", (0..many.len()).map(|i| i as f64).collect())
        .with_str("many", many);
    let mut data = HashMap::new();
    data.insert("t".to_string(), df);

    let spec = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Shape, "many");
    let d = check(&spec, &data);
    let hit = d.iter().find(|d| d.message.contains("starts over"))
        .expect("a column past the vocabulary should be reported");
    assert_eq!(hit.kind, DiagnosticKind::Assumption, "legal, and it draws");
    assert!(hit.message.contains(&format!("{} glyphs", n)), "{}", hit.message);
    assert!(hit.message.contains(&format!("{} categories", n + 3)), "{}", hit.message);
    // §12: a diagnostic says what to do, not only what happened.
    assert!(hit.message.contains("color(many)"), "{}", hit.message);
}

/// The silent half of the same rule. A column that fits draws every category
/// its own kind, so there is nothing to say and nothing is said.
#[test]
fn a_which_one_channel_is_silent_while_its_vocabulary_lasts() {
    let n = SHAPE_NAMES.len();
    let fits: Vec<String> = (0..n).map(|i| format!("c{i}")).collect();
    let df = DataFrame::new()
        .with_float("gdp", (0..n).map(|i| i as f64).collect())
        .with_float("life", (0..n).map(|i| i as f64).collect())
        .with_str("fits", fits);
    let mut data = HashMap::new();
    data.insert("t".to_string(), df);
    let spec = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Shape, "fits");
    let d = check(&spec, &data);
    assert!(!d.iter().any(|d| d.message.contains("starts over")), "{:?}", msgs(&d));
}

#[test]
fn a_set_value_is_checked_because_no_data_can_check_it() {
    let cases: Vec<(Layer, &str)> = vec![
        (Layer::new(Mark::Point).style_color("stelblue"), "steelblue"),
        (Layer::new(Mark::Point).style_opacity(3.0), "outside 0–1"),
        (Layer::new(Mark::Point).style_size(0.0), "positive"),
        // `star` joined the vocabulary, so the unknown-name case needs a
        // name that is still absent — a plausible glyph, not a typo.
        (Layer::new(Mark::Point).style_shape("hexagon"), "circle, square"),
    ];
    for (layer, expect) in cases {
        let d = check(&base().layer(layer), &data());
        assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
        assert!(
            d[0].message.contains(expect),
            "message should contain {expect:?}, got: {}",
            d[0].message
        );
    }
}


#[test]
fn an_r_color_name_says_which_vocabulary_is_in_force() {
    // `gray80` is an R name, not a CSS one, and it is the first thing an R
    // user reaches for. Suggesting plain "gray" would be a different shade,
    // so the message has to explain the vocabulary instead.
    let d = check(
        &base().layer(Layer::new(Mark::Point).style_color("gray80")),
        &data(),
    );
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("R color name"), "got: {}", d[0].message);
    assert!(d[0].message.contains("lightgray"), "got: {}", d[0].message);
    assert!(!d[0].message.contains("Did you mean"), "got: {}", d[0].message);

    assert_eq!(numbered_shade("gray50"), Some("gray"));
    assert_eq!(numbered_shade("gray100"), Some("gray"));
    // gog writes American spellings, but CSS defines both, so both are
    // still *accepted* from a user and the advice follows the spelling
    // they typed rather than correcting it to ours.
    assert_eq!(numbered_shade("grey80"), Some("grey"));
    // Not every trailing digit is a shade number.
    assert_eq!(numbered_shade("steelblue"), None);
    assert_eq!(numbered_shade("12345"), None);
}

#[test]
fn a_suggested_color_is_always_a_real_one() {
    // CSS has `lightsteelblue` but no `darksteelblue`. A suggestion that
    // fails when the reader retries it is worse than offering none.
    for bad in ["gray80", "gray50", "steelblue3", "orchid4", "tomato2"] {
        let d = check(
            &base().layer(Layer::new(Mark::Point).style_color(bad)),
            &data(),
        );
        assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
        for quoted in d[0].message.split('"').skip(1).step_by(2) {
            // The message echoes the offending value back; skip that and
            // the hex example, and check what remains — the suggestions.
            if quoted == bad || quoted.starts_with('#') {
                continue;
            }
            assert!(
                is_valid_color(quoted),
                "suggested {quoted:?} for {bad:?}, which is not a color: {}",
                d[0].message
            );
        }
    }
}

#[test]
fn suggestion_lists_read_as_a_sentence() {
    let s = |v: &[&str]| or_list(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(s(&["a"]), "a");
    assert_eq!(s(&["a", "b"]), "a or b");
    assert_eq!(s(&["a", "b", "c"]), "a, b, or c");
}


// -- palette ---------------------------------------------------------

#[test]
fn a_color_name_as_a_palette_is_refused_not_silently_ignored() {
    // Was: `palette("red")` fell through to the default palette and the
    // plot rendered in the wrong colors with nothing said.
    let spec = base()
        .layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
    let mut spec = spec;
    spec.palette = PaletteDef::Named("red".into());
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    // Directional: names *every* real palette and points at `style()`.
    // Driven off the list rather than spelled out, so a name added to the
    // vocabulary and left out of the message fails here — a refusal that
    // recites two thirds of the options is how a reader concludes the third
    // does not exist.
    for name in CATEGORICAL_PALETTES {
        assert!(
            d[0].message.contains(name),
            "the refusal omits `{name}`: {}",
            d[0].message
        );
    }
    assert!(d[0].message.contains("style(color = \"red\")"));
}

#[test]
fn a_misspelt_palette_color_is_refused() {
    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.palette = PaletteDef::Custom(vec!["red".into(), "stelblue".into()]);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("steelblue"));
}

#[test]
fn the_named_palettes_and_css_color_lists_still_pass() {
    // The layers bind `color` because this test is about the palette's *name*
    // being valid, and a palette with nothing to color is now its own refusal
    // (`a_palette_with_nothing_to_color_is_refused_rather_than_dropped`). Without
    // the binding this would pass or fail for the wrong reason.
    let colored = || base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
    for name in ["gog", "okabe"] {
        let mut spec = colored();
        spec.palette = PaletteDef::Named(name.into());
        assert!(check(&spec, &data()).is_empty(), "{name} should be a palette");
    }
    let mut spec = colored();
    spec.palette = PaletteDef::Custom(vec!["red".into(), "#4e79a7".into()]);
    assert!(check(&spec, &data()).is_empty());
}

#[test]
fn what_renders_can_also_be_set() {
    // Regularity: if the engine can draw a feature *varying* per row, it can
    // certainly draw it fixed. Only the five style-eligible features are in
    // scope — `x`/`y`/`z` are position, and `group` partitions rather than
    // decorates, so neither is style.
    let marks = [Mark::Point, Mark::Line, Mark::Area, Mark::Bar];
    let features = [Channel::Color, Channel::Size, Channel::Shape, Channel::Opacity, Channel::Pattern];
    for m in &marks {
        for c in &features {
            let r = rule_for(m, c);
            if r.renders.is_some() {
                assert!(r.settable, "{m:?}/{c:?} renders when mapped but is not settable");
            }
        }
    }
    for c in [Channel::X, Channel::Y, Channel::Z, Channel::Group, Channel::Label, Channel::Play] {
        for m in &marks {
            assert!(!rule_for(m, &c).settable, "{m:?}/{c:?} must not be settable");
        }
    }
}

// --- facets ------------------------------------------------------------

#[test]
fn facet_by_a_category_column_is_legal() {
    let spec = base().layer(Layer::new(Mark::Point)).facet_col("continent");
    assert!(check(&spec, &data()).is_empty());
}

/// `tilt` has ends and `turn` does not, and the pair is the point of the test.
///
/// A bearing is periodic, so 5000 is 320 and there is nothing to ask about; an
/// elevation is not, so past 90 the scene hangs upside down and there is no
/// value out there to wrap to. Refusing both alike would teach a rule the
/// grammar does not have, so both halves are asserted together — the range that
/// refuses, and the range that must stay silent.
#[test]
fn a_tilt_past_the_poles_is_illegal_and_a_turn_past_one_lap_is_not() {
    let cube = |view: crate::ir::SpaceView| {
        base().z("value").coord(CoordSpace::Space(view)).layer(Layer::new(Mark::Point))
    };
    let view = |turn, tilt| crate::ir::SpaceView { turn, tilt };

    // The ends are *in* range, which is where the drag clamp already stops.
    for tilt in [0.0, 25.0, 90.0, -90.0] {
        let d = check(&cube(view(30.0, tilt)), &data());
        assert!(d.is_empty(), "tilt {tilt} should be legal: {:?}", msgs(&d));
    }

    // And past them it is refused, with the nearest view named.
    for (tilt, nearest) in [(95.0, "90"), (180.0, "90"), (-400.0, "-90")] {
        let d = check(&cube(view(30.0, tilt)), &data());
        assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "tilt {tilt}");
        assert!(d[0].message.contains(&format!("space(tilt = {nearest})")),
                "tilt {tilt} should point at {nearest}: {}", d[0].message);
        // The direction has to distinguish the two angles, or a reader reads it
        // as "angles are capped" and stops writing `turn` past 360 as well.
        assert!(d[0].message.contains("space(turn = )"),
                "tilt {tilt} should offer the bearing: {}", d[0].message);
    }

    // A number that is not a number cannot be clamped to a nearest view, so the
    // suggestion is the default. `NaN.clamp()` is `NaN`, and a refusal reading
    // `space(tilt = NaN)` is not direction.
    let d = check(&cube(view(30.0, f64::NAN)), &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    // It still echoes what was written, which is how a reader recognizes their
    // own mistake — so `NaN` is expected *before* the fix and forbidden inside
    // it. Asserting on the whole message cannot tell those apart, so this reads
    // the suggestion clause alone.
    let fix = d[0].message.split("Use ").nth(1).unwrap_or("");
    assert!(!fix.contains("NaN"), "no NaN in the fix: {fix}");
    assert!(fix.starts_with(&format!("`space(tilt = {})`",
                                    crate::ir::SpaceView::default().tilt)),
            "should offer the default: {fix}");

    // The other half: a bearing wraps, so no lap count is ever refused.
    for turn in [0.0, 360.0, -360.0, 720.0, -720.0, 5000.0, -5000.0] {
        let d = check(&cube(view(turn, 25.0)), &data());
        assert!(d.is_empty(), "turn {turn} should be legal: {:?}", msgs(&d));
    }
}

/// A fit needs rows, and it needs them in the cell the fit actually runs in.
///
/// The whole-frame count is the easy half. The one that mattered is the split:
/// six rows pass any frame-level minimum while all three of their groups fail,
/// and before this the picture drew three two-vertex polylines that looked like
/// fitted curves beside hundred-vertex ones that were.
#[test]
fn smooth_needs_three_rows_in_every_cell_it_fits() {
    let frame = |n: usize| {
        let mut m = HashMap::new();
        let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
        m.insert("t".to_string(), DataFrame::new()
            .with_float("gdp", xs.clone())
            .with_float("life", xs));
        m
    };
    let fit = || base().layer(Layer::new(Mark::Line).transform(Transform::Smooth));

    for n in [1, 2] {
        let d = check(&fit(), &frame(n));
        assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{n} rows");
        assert!(d[0].message.contains("at least 3"), "{}", d[0].message);
        assert!(d[0].message.contains(&format!("has {n}.")),
                "should name the count it found: {}", d[0].message);
        // Unsplit, there is no split to drop, so it must not advise dropping one.
        assert!(!d[0].message.contains("Drop the split"), "{}", d[0].message);
    }
    assert!(check(&fit(), &frame(3)).is_empty(), "3 rows is a fit");

    // Split thin: enough rows in the frame, never enough in a group.
    let mut split = HashMap::new();
    split.insert("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
        .with_float("life", vec![1.0, 2.0, 2.0, 1.0, 1.0, 3.0])
        .with_str("g", ["a", "a", "b", "b", "c", "c"].iter().map(|s| s.to_string()).collect()));
    let grouped = base().layer(
        Layer::new(Mark::Line).transform(Transform::Smooth).encode(Channel::Group, "g"));
    let d = check(&grouped, &split);
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("`g`"), "should name the split: {}", d[0].message);
    assert!(d[0].message.contains("Drop the split"), "{}", d[0].message);

    // Faceting splits before any of it, so a panel is a cell too.
    let faceted = base()
        .facet_col("g")
        .layer(Layer::new(Mark::Line).transform(Transform::Smooth));
    let d = check(&faceted, &split);
    assert!(d.iter().any(|x| x.message.contains("at least 3")),
            "a thin panel is a thin cell: {:?}", msgs(&d));

    // A categorical axis is the *other* check's refusal, and asking twice for one
    // mistake is what §12 forbids as plainly as saying nothing.
    let mut worded = HashMap::new();
    worded.insert("t".to_string(), DataFrame::new()
        .with_str("gdp", ["a", "b"].iter().map(|s| s.to_string()).collect())
        .with_float("life", vec![1.0, 2.0]));
    let d = check(&fit(), &worded);
    assert_eq!(d.iter().filter(|x| x.message.contains("at least 3")).count(), 0,
               "one mistake, one refusal: {:?}", msgs(&d));
}

/// The band needs five rows where its curve needs three, because below five every
/// local fit passes through its own two points and leaves no residual to measure
/// the band's width from. Between the two minimums the refusal offers the curve
/// alone, which is the nearer fix; below both it offers the rows as rows.
#[test]
fn a_band_needs_five_rows_where_its_curve_needs_three() {
    let frame = |n: usize| {
        let mut m = HashMap::new();
        let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
        m.insert("t".to_string(), DataFrame::new()
            .with_float("gdp", xs.clone())
            .with_float("life", xs));
        m
    };
    let band = || base().layer(Layer::new(Mark::Ribbon).transform(Transform::SmoothBand));
    for n in [3, 4] {
        let d = check(&band(), &frame(n));
        assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{n} rows: {:?}", msgs(&d));
        let m = &d[0].message;
        assert!(m.starts_with("gog: `smooth_band` fits a curve") && m.contains("at least 5")
            && m.contains(&format!("has {n}.")) && m.contains("`line * smooth`"), "{m}");
        assert!(check(&base().layer(Layer::new(Mark::Line).transform(Transform::Smooth)),
            &frame(n)).is_empty(), "the curve alone draws from {n}");
    }
    let d = check(&band(), &frame(2));
    assert!(d[0].message.contains("with `point` and no transform")
        && !d[0].message.contains("`line * smooth`"), "{}", d[0].message);
    assert!(check(&band(), &frame(5)).is_empty(), "5 rows is a band");
}

#[test]
fn facet_by_a_number_column_is_illegal_with_direction() {
    let spec = base().layer(Layer::new(Mark::Point)).facet_col("gdp");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    // Cutting is offered first; text is offered with the panels it would draw
    // counted, since a column like `population` holds a value for every row.
    // A named group is said as what to make, a column of text, since no one
    // example name ("small and large") fits every column, years among them.
    assert!(d[0].message.contains("Cut `gdp` into named groups first, with each row's \
             group name in a column of text")
        && d[0].message.contains("store it as text for one panel per value \
             (it holds 3 different values, so that is 3 panels)")
        && !d[0].message.contains("small and large")
        && !d[0].message.contains("factor("), "{}", d[0].message);
}

#[test]
fn facet_by_a_date_column_is_illegal_with_direction() {
    let mut m = data();
    let df = m.get_mut("t").unwrap();
    *df = df.clone().with_time("when", vec![0.0, 86400.0, 172800.0], crate::time::TimeUnit::Day);
    let spec = base().layer(Layer::new(Mark::Point)).facet_col("when");
    let d = check(&spec, &m);
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("period"), "{}", d[0].message);
}

#[test]
fn facet_by_a_missing_column_is_illegal() {
    let spec = base().layer(Layer::new(Mark::Point)).facet_row("contnent");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("spelling"), "{}", d[0].message);
}

#[test]
fn the_same_column_on_both_facet_axes_is_illegal() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .facet_col("continent")
        .facet_row("continent");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
}

/// `wrap` shapes a *line* of panels, so it needs a line. A crossing has
/// already fixed the rectangle with two columns, and a count beside it could
/// only be a second, contradicting statement of the same shape.
#[test]
fn wrapping_a_crossed_facet_is_illegal_with_direction() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .facet_col("continent")
        .facet_row("country")
        .facet_wrap(3);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("Drop `wrap`"), "{}", d[0].message);
}

// --- nested facets: `facet(g, within = k)` --------------------------------
//
// The fixture's continents each sit in one region (Asia and Africa North,
// Europe South), so continent nests in region, and region does not nest in
// continent: North occurs with two of them.

#[test]
fn a_facet_nested_in_the_column_it_belongs_to_is_legal() {
    let spec = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_within("region");
    assert!(check(&spec, &data()).is_empty(), "{:?}", msgs(&check(&spec, &data())));
    let down = base().layer(Layer::new(Mark::Point))
        .facet_row("continent").facet_within("region");
    assert!(check(&down, &data()).is_empty(), "{:?}", msgs(&check(&down, &data())));
}

/// A value under two outer values has no one group to sit in, and the message
/// names it with both, then offers the crossing, which draws every pair.
#[test]
fn a_value_under_two_outer_values_cannot_nest_and_is_offered_the_crossing() {
    let spec = base().layer(Layer::new(Mark::Point))
        .facet_col("region").facet_within("continent");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    let m = &d[0].message;
    assert!(m.contains("the value `North` of `region` occurs with two values of `continent`, `Asia` and `Africa`"), "{m}");
    assert!(m.contains("| facet(region) / facet(continent)"), "{m}");
}

#[test]
fn nesting_a_crossing_is_illegal_with_direction() {
    let spec = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_row("value").facet_within("region");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("already cross into a grid")
        && d[0].message.contains("| facet(continent, within = region)"), "{}", d[0].message);
}

#[test]
fn nesting_and_wrapping_together_is_illegal_with_direction() {
    let spec = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_within("region").facet_wrap(2);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("Keep one"), "{}", d[0].message);
}

#[test]
fn nesting_a_column_in_itself_is_illegal_with_direction() {
    let spec = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_within("continent");
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("nests `continent` in itself"), "{}", d[0].message);
}

#[test]
fn nesting_in_a_number_or_a_missing_column_is_illegal_with_direction() {
    let number = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_within("value");
    let d = check(&number, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("needs a categorical column"), "{}", d[0].message);
    let missing = base().layer(Layer::new(Mark::Point))
        .facet_col("continent").facet_within("regoin");
    let d = check(&missing, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("Check the spelling of `regoin`"), "{}", d[0].message);
}

#[test]
fn wrapping_nothing_is_illegal_with_direction() {
    let spec = base().layer(Layer::new(Mark::Point)).facet_wrap(3);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("no \nfacet") || d[0].message.contains("no facet"),
            "{}", d[0].message);
}

#[test]
fn wrapping_after_no_panels_is_illegal_with_direction() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .facet_col("continent")
        .facet_wrap(0);
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), [DiagnosticKind::Illegal]);
    assert!(d[0].message.contains("wrap = 4"), "{}", d[0].message);
}

// --- free scales -------------------------------------------------------

/// The three positions draw an axis and nothing else does. `limits` reaches
/// all six magnitude channels because each has a domain; a legend is one key
/// for the whole plot, so a per-panel color scale would decode nothing.
#[test]
fn freeing_a_channel_that_is_not_a_position_is_illegal_with_direction() {
    let mut spec = base().layer(Layer::new(Mark::Point)).facet_col("continent");
    spec.channels.insert(Channel::Color,
                         ChannelDef::field("continent").with_free());
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                         && x.message.contains("Write `free` on a position")),
            "{d:?}");
    // No binding's spelling of the flag: all four bindings meet this sentence.
    assert!(d.iter().all(|x| !x.message.contains("free = TRUE")), "{d:?}");
}

#[test]
fn freeing_a_scale_with_no_panels_is_illegal_with_direction() {
    let mut spec = base().layer(Layer::new(Mark::Point));
    spec.y = spec.y.map(|c| c.with_free());
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.message.contains("has one panel")), "{d:?}");
}

/// The argument this one has to make is longer than "you cannot", because
/// the caller is imagining panels and has frames. §16: a frame replaces the
/// one before it, so a scale refitted per frame moves the axis under the data.
#[test]
fn freeing_a_scale_over_frames_rather_than_panels_is_illegal_with_direction() {
    let mut spec = base().layer(
        Layer::new(Mark::Point).encode(Channel::Play, "continent"));
    spec.y = spec.y.map(|c| c.with_free());
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.message.contains("motion would be the scale's")),
            "{d:?}");
}

/// A stated domain *is* a fixed scale, so the two together ask the axis to be
/// two things.
#[test]
fn freeing_a_scale_that_states_its_domain_is_illegal_with_direction() {
    let mut spec = base().layer(Layer::new(Mark::Point)).facet_col("continent");
    spec.y = spec.y.map(|c| ChannelDef { limits: Some([Some(0.0), Some(9e9)]), ..c }
                        .with_free());
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.message.contains("one scale per panel")), "{d:?}");
}

/// A count larger than the level list is not an error — it is a line that
/// never reaches its turn, which is the unwrapped picture.
#[test]
fn wrapping_wider_than_the_ribbon_is_legal() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .facet_col("continent")
        .facet_wrap(99);
    assert!(check(&spec, &data()).is_empty());
}

// --- play --------------------------------------------------------------

/// The whole channel, in one assertion: legal on every mark, either column
/// type, and drawn on every mark but one. A frame is a subset of the rows and
/// there is no geometry that cannot draw a subset, so any other mark missing
/// from the drawn ones would be the Law-1 exception, not a special case.
///
/// The one is `edge`, and it is debt rather than design: an edge is drawn under a
/// layout or not at all, and a played layout is not built yet (`graph.rs`, which
/// refuses it toward `| facet()`). So its cell is ◌, valid grammar not drawn. This
/// test asserted it drawn until 2026-10-13, while the gate refused every such
/// sentence; walking the mark × channel grid found it.
#[test]
fn play_is_legal_on_every_mark_and_drawn_on_all_but_the_edge() {
    for m in &ALL_MARKS {
        let r = rule_for(m, &Channel::Play);
        assert_eq!(r.obligation, Obligation::Can, "{m:?} refuses play");
        assert_eq!(r.accepts, VarType::Either, "{m:?} narrows what play accepts");
        let drawn = if *m == Mark::Edge { None } else { Some(VarType::Either) };
        assert_eq!(r.renders, drawn, "{m:?}: play drawn is {:?}", r.renders);
        assert!(!r.settable, "{m:?}: a moment is not something to set");
    }
}

/// A number is welcome where `facet` refuses one, and the reason is the cost
/// function rather than the type: panels compete for page area, frames for
/// time. This is the pair of `facet_by_a_number_column_is_illegal`.
#[test]
fn play_by_a_number_column_is_legal_where_facet_refuses_one() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "gdp");
    assert!(check(&spec, &data()).is_empty());
}

/// **Legal, not silent**, and the difference is the whole of what this test
/// now says. `continent` here carries no stated levels, so the sequence runs
/// in the order the rows arrive and §12 says so as an Assumption. The plot
/// still draws, which is what "legal" means and what this asserts.
#[test]
fn play_by_a_category_column_is_legal_too() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent");
    let d = check(&spec, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "must still draw: {:?}", msgs(&d));
}

/// One column names the panels or names the moments, never both — drawn, it
/// would leave every panel but one empty in every frame.
#[test]
fn one_column_cannot_name_both_the_panels_and_the_moments() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent")
        .facet_col("continent");
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("name the frames")), "{d:?}");
}

/// A sequence claims an order, so a column that states none is told so.
///
/// **Warned rather than refused, and the book is the reason.** `play.qmd`
/// draws this very plot live, so a reader can watch the points jump between
/// frames and read why the jumps mean nothing. A refusal would leave the
/// chapter asserting that failure instead of showing it.
#[test]
fn a_played_column_with_no_stated_order_says_so() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent");
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains("no stated order")), "{:?}", msgs(&d));
    // §12: an Assumption renders. A refusal here would take the book's own
    // teaching plot off the page.
    assert!(!d.iter().any(|x| x.is_fatal()), "must still draw: {:?}", msgs(&d));
}

/// **A mark's article follows its name**, in the two refusals that wrote "a" in
/// front of any mark: `interval * density` read "a interval needs two
/// boundaries", and an `area` faceted by its own `x` "a area needs at least two
/// positions".
#[test]
fn a_marks_article_follows_its_name() {
    let d = check(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Interval).transform(Transform::Density)), &data());
    assert!(d.iter().any(|x| x.message.contains("and an interval needs two boundaries")),
        "{:?}", msgs(&d));
    let mut spec = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Area));
    spec.facet = Some(crate::ir::FacetSpec { col: Some("gdp".into()), ..Default::default() });
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.message.contains("and an area needs at least two positions")),
        "{:?}", msgs(&d));
    assert!(d.iter().all(|x| !x.message.contains(" a area")), "{:?}", msgs(&d));
}

/// **A line cut into panels by its own `x` is refused once, for that.** On a
/// number column the facet's type refusal followed, saying to make the column
/// text, and a line cut by its own `x` holds one position per panel either way.
/// A `point`, which reads no domain, keeps the type refusal.
#[test]
fn a_line_faceted_by_its_own_x_is_refused_once() {
    let faceted = |mark: Mark| {
        let mut spec = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(mark));
        spec.facet = Some(crate::ir::FacetSpec { col: Some("gdp".into()), ..Default::default() });
        check(&spec, &data())
    };
    for mark in [Mark::Line, Mark::Step, Mark::Area] {
        let d = faceted(mark.clone());
        assert_eq!(d.len(), 1, "{mark:?}: {:?}", msgs(&d));
        assert!(d[0].message.contains("both cuts the plot into panels and supplies `x`"),
            "{mark:?}: {:?}", d[0]);
    }
    let d = faceted(Mark::Point);
    assert!(d.iter().any(|x| x.message.contains("splits on a continuous column")), "{:?}", msgs(&d));
}

/// **A network's notes about its table are said once, name it, and can be
/// followed.** Checked per layer, the self-loop refusal printed once for each
/// of a network's edges, nodes and names, and the missing-endpoint note too. The
/// self-loop refusal offered to carry the fact "as a node's own column", and a
/// node has only its `name` and its `degree`.
#[test]
fn a_networks_table_notes_are_said_once_and_name_the_table() {
    let net = || CoordSpace::Network(crate::ir::NetworkView::default());
    let three = || PlotSpec::new().data("t").coord(net())
        .layer(Layer::new(Mark::Edge).layout("a", "b"))
        .layer(Layer::new(Mark::Point).layout("a", "b"))
        .layer(Layer::new(Mark::Text).layout("a", "b").encode(Channel::Label, "name"));
    let table = |a: [&str; 3], b: [&str; 3]| HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("a", a.iter().map(|s| s.to_string()).collect())
        .with_str("b", b.iter().map(|s| s.to_string()).collect()))]);
    let looped = check(&three(), &table(["u", "v", "w"], ["v", "v", "u"]));
    let said: Vec<_> = looped.iter().filter(|d| d.message.contains("connect a node to itself"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", msgs(&looped));
    assert!(said[0].message.contains("1 row(s) of `t` connect")
        && !said[0].message.contains("own column"), "{:?}", said[0]);
    let gapped = check(&three(), &table(["u", "", "w"], ["v", "w", "u"]));
    let said: Vec<_> = gapped.iter().filter(|d| d.message.contains("missing an endpoint"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", msgs(&gapped));
    assert!(said[0].message.contains("1 of 3 row(s) of `t` are missing"), "{:?}", said[0]);
}

/// **A brush on a network is refused by the network alone.** It was first told
/// that an `edge` draws one shape through many rows and to split it with
/// `group()`, which an edge refuses, and a `point * layout` was told to brush
/// the layer that draws the rows themselves, which a network has none of.
#[test]
fn a_brush_on_a_network_is_refused_by_the_network_alone() {
    let net = || CoordSpace::Network(crate::ir::NetworkView::default());
    for brush in [crate::ir::BrushDef::positions(), crate::ir::BrushDef::new("continent")] {
        for layers in [vec![Mark::Edge], vec![Mark::Point], vec![Mark::Edge, Mark::Point]] {
            let mut spec = PlotSpec::new().data("t").coord(net()).brush(brush.clone());
            for m in &layers {
                spec = spec.layer(Layer::new(m.clone()).layout("continent", "region"));
            }
            let d = check(&spec, &data());
            assert_eq!(d.len(), 1, "{layers:?}: {:?}", msgs(&d));
            assert!(d[0].message.contains("a network's positions are the layout's"), "{:?}", d[0]);
        }
    }
}

/// **A `ribbon` with `z` hears only the cube.** It was first told to add a range
/// transform, and `ribbon * range + … + z(<column>)` was then refused by the cube
/// alone. An `interval` does stand in the cube, so it is still asked for its range.
#[test]
fn a_ribbon_with_z_hears_only_the_cube() {
    let raised = |layer: Layer| check(&PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(layer), &data());
    for layer in [Layer::new(Mark::Ribbon), Layer::new(Mark::Ribbon).transform(Transform::Range)] {
        let d = raised(layer.clone());
        assert_eq!(d.len(), 1, "{:?}: {:?}", layer.transforms, msgs(&d));
        assert!(d[0].message.contains("a cube has no left to right"), "{:?}", d[0]);
    }
    let d = raised(Layer::new(Mark::Interval));
    assert!(d.iter().any(|x| x.message.contains("produces those extents")), "{:?}", msgs(&d));
    // On a floor of two categories: `y(life)` here was a number, which owns no cell
    // of the floor, and that sentence drew an empty cube (refused since 2026-12-11).
    assert!(!check(&PlotSpec::new().data("t").x("continent").y("region").z("value")
        .layer(Layer::new(Mark::Interval).transform(Transform::Range)), &data())
        .iter().any(Diagnostic::is_fatal), "interval * range stands in the cube");
}

/// **A `ribbon * range` offer names the column it spans as a measure.** A zone
/// refused `range` offered `ribbon * range + x(<a>) + y(<b>)`, and a category
/// fits `<b>` as well as a number does, while `range` spans only numbers
/// (ruled 2026-12-20, as a running total's `y(<measure>)` was).
#[test]
fn a_ribbon_range_offer_names_a_measure() {
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Range)), &data());
    assert!(d.iter().any(|m| m.message.contains("`ribbon * range + x(<a>) + y(<measure>)`")),
        "{:?}", msgs(&d));
    assert!(!d.iter().any(|m| m.message.contains("y(<b>)` spans")), "{:?}", msgs(&d));
}

/// **A span mark in a space that never draws it hears only the space.** On a
/// `map()` or a `globe()` an `interval` or a `ribbon` was told first to add a
/// range transform, and `interval * range` was then refused by the space.
#[test]
fn a_span_mark_in_a_space_that_never_draws_it_hears_only_the_space() {
    for coord in [
        CoordSpace::Polar(crate::ir::PolarView::default()),
        CoordSpace::Nest,
        CoordSpace::Map(crate::ir::MapView::default()),
        CoordSpace::Globe(crate::ir::GlobeView::default()),
        CoordSpace::Network(crate::ir::NetworkView::default()),
    ] {
        for mark in [Mark::Interval, Mark::Ribbon] {
            let spec = PlotSpec::new().data("t").x("gdp").y("life").coord(coord.clone())
                .layer(Layer::new(mark.clone()));
            let d = check(&spec, &data());
            assert!(d.iter().any(Diagnostic::is_fatal), "{coord:?} {mark:?} drew");
            let drawn_there = mark_draws_in_space(&mark, space_of(&spec));
            let asked = d.iter().any(|x| x.message.contains("produces those extents"));
            assert_eq!(asked, drawn_there, "{coord:?} {mark:?}: {:?}", msgs(&d));
        }
    }
}

/// **Three globe refusals say what the globe chapter says.** An axis label: a
/// sphere has no straight side, where "no edge" contradicted the disk's edge. A
/// `z` with no spike: the marks drawn on the sphere, where "the surface marks"
/// read as the `surface` mark. A `tilt` past a pole: `turn` is a longitude,
/// where "a bearing" was the chapter's one use of the word.
#[test]
fn the_globe_refusals_use_the_globe_chapters_words() {
    let globe = || PlotSpec::new().data("t").x("gdp").y("life")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
        .layer(Layer::new(Mark::Point));
    let said = |spec: PlotSpec| msgs(&check(&spec, &data())).join("\n");
    let labeled = said(globe().x_label("GDP"));
    assert!(labeled.contains("no straight side to write one along")
        && !labeled.contains("no edge"), "{labeled}");
    let raised = said(globe().z("value"));
    assert!(raised.contains("to keep the marks drawn on the sphere")
        && !raised.contains("surface marks"), "{raised}");
    let tilted = said(PlotSpec::new().data("t").x("gdp").y("life")
        .coord(CoordSpace::Globe(crate::ir::GlobeView { tilt: 100.0, ..Default::default() }))
        .layer(Layer::new(Mark::Point)));
    assert!(tilted.contains("a longitude wraps and a latitude does not")
        && !tilted.contains("bearing"), "{tilted}");
}

/// **A log `z` draws in the cube, and every other space keeps its own refusal**
/// (2026-11-12). The cube refused a log `z` as unbuilt until then. Every other
/// space refuses a bound `z` in its own words, and a globe refuses its `scale`.
#[test]
fn a_log_z_draws_in_the_cube_and_other_spaces_keep_their_refusals() {
    let log_z = || PlotSpec::new().data("t").x("gdp").y("life")
        .z_scaled("value", ScaleType::Log).layer(Layer::new(Mark::Point));
    for spec in [log_z(), log_z().coord(CoordSpace::Space(crate::ir::SpaceView::default()))] {
        let d = check(&spec, &data());
        assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
    }
    for coord in [
        CoordSpace::Polar(crate::ir::PolarView::default()),
        CoordSpace::Nest,
        CoordSpace::Map(crate::ir::MapView::default()),
        CoordSpace::Globe(crate::ir::GlobeView::default()),
    ] {
        let d = check(&log_z().coord(coord.clone()), &data());
        assert!(d.iter().any(Diagnostic::is_fatal), "{coord:?} drew: {:?}", msgs(&d));
        assert!(d.iter().all(|x| !x.message.contains("log `z`-axis")), "{coord:?}: {:?}", msgs(&d));
    }
    // Under `layout` the space is the network's, which refuses `z` itself.
    let d = check(&PlotSpec::new().data("t").z_scaled("value", ScaleType::Log)
        .coord(CoordSpace::Network(crate::ir::NetworkView::default()))
        .layer(Layer::new(Mark::Point).layout("continent", "region")), &data());
    assert!(d.iter().any(Diagnostic::is_fatal)
        && d.iter().all(|x| !x.message.contains("log `z`-axis")), "{:?}", msgs(&d));
}

/// **A direction to declare an order names how in every language.** Both
/// messages that ask for one said "set the column's factor levels", R's word,
/// printed as well to Python, Julia and JavaScript, which declare it each with
/// their own categorical type, or, in JavaScript, which has none, `ordered()`.
#[test]
fn asking_for_a_declared_order_names_all_four_languages() {
    let played = check(&base().layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent"), &data());
    let mut sorted = Vec::new();
    check_order(&mut sorted, &PlotSpec::new().data("t").y("gdp").order_desc("gdp"), &data());
    for said in [msgs(&played), msgs(&sorted)] {
        let said = said.join("\n");
        assert!(said.contains("declare the column's levels") || said.contains("Declare the column's levels"),
            "{said}");
        assert!(said.contains("a factor in R, a pandas `Categorical` or polars `Enum` in Python, \
                               a `CategoricalArray` in Julia, `ordered()` in JavaScript")
            && !said.contains("factor levels"), "{said}");
    }
}

/// **The test is a stated order, not a column type**, which is the trap this
/// pins. An ordered category is exactly what a sequence wants, so a factor
/// must stay silent where a bare text column does not.
#[test]
fn a_played_factor_says_nothing_because_its_order_was_chosen() {
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0])
        .with_float("life", vec![4.0, 5.0, 6.0])
        .with_levels(
            "continent",
            vec!["Asia".into(), "Europe".into(), "Africa".into()],
            vec!["Africa".into(), "Asia".into(), "Europe".into()],
        );
    let mut d2 = HashMap::new();
    d2.insert("t".to_string(), df);
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "continent");
    let d = check(&spec, &d2);
    assert!(!d.iter().any(|x| x.message.contains("no stated order")),
        "a stated order must not be second-guessed: {:?}", msgs(&d));
}

/// And a number needs no levels: its order is in the values.
#[test]
fn a_played_number_says_nothing_about_order() {
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .channel(Channel::Play, "gdp");
    let d = check(&spec, &data());
    assert!(!d.iter().any(|x| x.message.contains("no stated order")), "{:?}", msgs(&d));
}

/// A long sequence is legal — Law 8 does not forbid the ugly — but the loop
/// length is a default the caller did not choose, so §12 says it out loud.
#[test]
fn a_long_sequence_says_how_long_it_will_loop_for() {
    let years: Vec<f64> = (0..40).map(|i| 1950.0 + i as f64).collect();
    let n = years.len();
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0; n])
        .with_float("life", vec![2.0; n])
        .with_float("year", years);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);
    let spec = base().layer(Layer::new(Mark::Point)).channel(Channel::Play, "year");
    let d = check(&spec, &m);
    assert_eq!(kinds(&d), [DiagnosticKind::Assumption], "it draws, and it remarks");
    assert!(d[0].message.contains("40 frames"), "{}", d[0].message);
    assert!(d[0].message.contains("speed"), "and gives the direction: {}", d[0].message);
}

/// And the pace it names has to be faster than the one already written.
///
/// It was the constant 4 for the life of the diagnostic, so a sequence
/// already running at 6 was told to "run it faster with `speed = 4`" — the
/// message asking for half the pace it was reading, under a plot whose
/// author had taken its advice once. Found while writing the play chapter,
/// where the sentence on the page sets `speed = 3` and the note under it
/// named a number that had nothing to do with it.
#[test]
fn the_pace_it_suggests_is_never_slower_than_the_one_already_written() {
    let years: Vec<f64> = (0..170).map(|i| i as f64).collect();
    let n = years.len();
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0; n])
        .with_float("life", vec![2.0; n])
        .with_float("year", years);
    let mut m = HashMap::new();
    m.insert("t".to_string(), df);

    let at = |speed: f64| {
        let spec = base().layer(
            Layer::new(Mark::Point)
                .encode_def(Channel::Play, ChannelDef::field("year").with_speed(speed)),
        );
        check(&spec, &m)
            .into_iter()
            .find(|x| x.kind == DiagnosticKind::Assumption)
            .expect("a long sequence still remarks")
            .message
    };

    // Slower than it needs to be, so it says how much faster: 170 frames
    // over the 30 that pass without remark is six.
    let slow = at(3.0);
    assert!(slow.contains("speed = 6"), "{slow}");

    // At that pace or past it, no pace is offered, because the only one
    // that would help is the one already written. What is left is the other
    // way out, and §12 requires that something be left.
    for already_fast in [6.0, 8.0] {
        let msg = at(already_fast);
        assert!(!msg.contains("speed ="), "no backwards direction: {msg}");
        assert!(msg.contains("a column with fewer values"), "still says what to do: {msg}");
    }
}

/// A short one says nothing: §12's rule is that an unambiguous default is
/// used silently, and a decade at the normal pace is what anyone writing
/// `play(year)` already expects.
#[test]
fn a_short_sequence_is_drawn_without_remark() {
    let spec = base().layer(Layer::new(Mark::Point)).channel(Channel::Play, "gdp");
    assert!(check(&spec, &data()).is_empty());
}

/// `speed` is the narrowest binding parameter: `limits` needs a domain,
/// `tick_count` an axis, and this a duration — which only `play` has.
#[test]
fn speed_on_a_channel_that_does_not_spend_time_is_illegal() {
    let spec = base().layer(
        Layer::new(Mark::Point)
            .encode_def(Channel::Color, ChannelDef::field("continent").with_speed(2.0)),
    );
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("no pace to set")), "{d:?}");
}

#[test]
fn a_speed_of_zero_or_less_is_not_a_pace() {
    for bad in [0.0, -2.0] {
        let spec = base().layer(
            Layer::new(Mark::Point)
                .encode_def(Channel::Play, ChannelDef::field("gdp").with_speed(bad)),
        );
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal),
            "speed = {bad} should be refused: {d:?}");
    }
}

#[test]
fn a_positive_speed_on_play_is_accepted() {
    let spec = base().layer(
        Layer::new(Mark::Point)
            .encode_def(Channel::Play, ChannelDef::field("gdp").with_speed(2.0)),
    );
    assert!(check(&spec, &data()).is_empty());
}

/// The reader-found defect, and the one this whole section nearly shipped:
/// `line + x(year) + play(year)` drew axes, a legend and a frame strip
/// around an **empty panel**, exit 0. Cut the plot by the column that
/// supplies `x` and every frame holds one position, so a function has
/// nothing to read between.
#[test]
fn a_domain_reading_mark_cannot_be_cut_by_the_column_that_supplies_its_x() {
    for mark in [Mark::Line, Mark::Step, Mark::Area, Mark::Ribbon] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(mark.clone()).encode(Channel::Play, "gdp"));
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("reads a function along `x`")),
            "{mark:?} should refuse: {d:?}");
    }
}

/// The same defect through the older door. `facet` has had it since
/// faceting shipped, and catching only the door `play` opened would be the
/// per-feature exception Law 1 exists to catch — the two are one partition
/// asked twice (§11).
#[test]
fn the_same_is_true_of_a_facet_on_the_column_that_supplies_x() {
    for spec in [
        base().layer(Layer::new(Mark::Line)).facet_col("gdp"),
        base().layer(Layer::new(Mark::Line)).facet_row("gdp"),
    ] {
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("reads a function along `x`")), "{d:?}");
    }
}

/// A mark that places each row on its own has no domain to lose, so the same
/// sentence is legal — Law 8 forbids nothing that can be drawn. `path` is
/// here too: it connects in the *table's* order and never promised a domain.
#[test]
fn a_mark_that_needs_no_domain_may_be_cut_by_its_own_x() {
    for mark in [Mark::Point, Mark::Bar, Mark::Path] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(mark.clone()).encode(Channel::Play, "gdp"));
        let d = check(&spec, &data());
        assert!(!d.iter().any(|x| x.message.contains("reads a function along `x`")),
            "{mark:?} has no domain to lose: {d:?}");
    }
}

/// And the ordinary sentence stays legal: it is the *same column* on both
/// that is refused, not `play` beside a position.
#[test]
fn play_on_a_different_column_from_x_is_untouched() {
    let spec = base()
        .layer(Layer::new(Mark::Line))
        .channel(Channel::Play, "continent");
    let d = check(&spec, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "must still draw: {:?}", msgs(&d));
}

/// `play` measures nothing, so it runs along no scale — the same answer
/// `shape` and `group` get, and it needed no new code to be true.
#[test]
fn play_reads_no_scale() {
    assert!(!reads_a_scale(&Channel::Play));
    let spec = base().layer(
        Layer::new(Mark::Point)
            .encode_def(Channel::Play, ChannelDef::field("gdp").with_scale(ScaleType::Log)),
    );
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{d:?}");
}

#[test]
fn a_layer_whose_table_lacks_the_facet_column_is_an_assumption() {
    // A second table with no `continent` column: its layer is drawn in
    // every panel, and that chosen default is said out loud, non-fatally.
    let mut m = data();
    m.insert(
        "ref".to_string(),
        DataFrame::new()
            .with_float("gdp", vec![1.0, 2.0])
            .with_float("life", vec![5.0, 5.0]),
    );
    let mut line = Layer::new(Mark::Line);
    line.data = Some("ref".to_string());
    let spec = base()
        .layer(Layer::new(Mark::Point))
        .layer(line)
        .facet_col("continent");
    let d = check(&spec, &m);
    assert_eq!(kinds(&d), [DiagnosticKind::Assumption]);
    assert!(d[0].message.contains("every panel"), "{}", d[0].message);
}

/// Every atom a refusal **names** must be one a reader can actually write.
///
/// `book/check_refusals.R` proves a documented refusal still refuses. Nothing
/// proved anything about the sentence it points *at* — and a refusal's direction
/// is the half of §12 that does the teaching. A direction naming a word the
/// kernel does not have is the `total`-transform prose bug
/// (`book/check_vocabulary.R`) one layer down: in the engine's own text, where
/// no book check can reach it, because a message is a Rust string and not a
/// chunk.
///
/// **What this cannot do, stated so nobody reads it as more than it is.** It
/// checks a direction's *vocabulary*, never its *quality*. Whether the plot a
/// message names is better than the plot it declines is a judgment no test
/// makes: `surface * bin` spent months directing readers to `bar * bin +
/// space()`, whose walls occlude the relief the sheet exists to show, with every
/// check in this file green (spec §15). That gap is open by construction.
#[test]
fn every_atom_named_in_a_refusal_is_one_the_kernel_has() {
    // The kernel's vocabulary, generated from the four lists the book's grids
    // and `rules_matrix` are generated from — so a new atom joins this check by
    // *existing* rather than by being remembered here.
    let mut known: std::collections::HashSet<String> = ALL_MARKS.iter()
        .map(|m| mark_name(m).to_string())
        .chain(ALL_CHANNELS.iter().map(|c| channel_name(c).to_string()))
        .chain(USER_TRANSFORMS.iter().map(|t| transform_name(t).to_string()))
        .chain(ALL_SETTINGS.iter().map(|s| setting_name(*s).to_string()))
        .collect();
    // The plot-level words. These are the **binding** surface rather than the
    // kernel — coordinate spaces, the table, the guides, the page — and the
    // engine has no list of them to generate from, since it receives them as
    // fields on `PlotSpec` rather than as atoms. Hand-written on purpose and
    // deliberately short: if it grows past a glance it wants generating, which
    // is `CONTRIBUTING.md`'s rule about a hand-written list beside a generated
    // one, and this is the list that would lose.
    known.extend(["space", "polar", "nest", "flat", "globe", "map", "network",
                  "data", "facet", "style", "palette", "theme", "title", "subtitle", "caption",
                  "x_label", "y_label", "z_label", "color_label", "size_label",
                  "shape_label", "pattern_label", "opacity_label", "render_svg"]
                 .iter().map(|s| s.to_string()));

    // Every word used as an **atom** in a fragment: at paren depth 0, so the
    // arguments are skipped. A word inside `(...)` is a column name, a value or
    // a parameter (`x(life)`, `bin(width = 5)`, `style(color = "red")`), none of
    // which this check has any business ruling on.
    let atoms_in = |frag: &str| -> Vec<String> {
        let (b, mut out, mut depth, mut i) = (frag.as_bytes(), Vec::new(), 0i32, 0usize);
        while i < b.len() {
            match b[i] {
                b'(' => { depth += 1; i += 1 }
                b')' => { depth -= 1; i += 1 }
                c if (c.is_ascii_lowercase() || c == b'_') && depth == 0 => {
                    let s = i;
                    while i < b.len()
                        && (b[i].is_ascii_lowercase() || b[i] == b'_' || b[i].is_ascii_digit())
                    { i += 1 }
                    out.push(frag[s..i].to_string());
                }
                _ => i += 1,
            }
        }
        out
    };

    // A *direction* is a sentence, and a sentence has an operator in it. That
    // filter is what separates `bar * bin + x(<a>)` from the bare references a
    // message also backticks (`count`, `hex`, `GOG_STRICT=0`), which name a
    // thing rather than recommend a plot.
    let sentences = |msg: &str| -> Vec<String> {
        msg.split('`').skip(1).step_by(2)
            .filter(|f| f.contains(" + ") || f.contains(" * "))
            .map(|f| f.to_string())
            .collect()
    };

    let d = data();
    let mut checked = 0usize;
    let mut bad: Vec<String> = Vec::new();
    let note = |msg: &str, ctx: &str, bad: &mut Vec<String>, checked: &mut usize| {
        for frag in sentences(msg) {
            *checked += 1;
            for word in atoms_in(&frag) {
                if !known.contains(&word) {
                    bad.push(format!("{ctx}: `{frag}` names `{word}`, which is not an atom"));
                }
            }
        }
    };

    // The two enumerable surfaces: every mark against every channel, and every
    // mark against every transform. Both numeric and categorical columns, since
    // which one a message refuses on decides which message it writes.
    for m in &ALL_MARKS {
        for c in &ALL_CHANNELS {
            for col in ["gdp", "continent"] {
                let spec = PlotSpec::new().data("t").x("gdp").y("life")
                    .layer(Layer::new(m.clone()).encode(c.clone(), col));
                let ctx = format!("{m:?}/{c:?}/{col}");
                for diag in check(&spec, &d) {
                    note(&diag.message, &ctx, &mut bad, &mut checked);
                }
            }
        }
        for t in USER_TRANSFORMS {
            let spec = PlotSpec::new().data("t").x("gdp").y("life")
                .layer(Layer::new(m.clone()).transform(t.clone()));
            let ctx = format!("{m:?}*{}", transform_name(&t));
            for diag in check(&spec, &d) {
                note(&diag.message, &ctx, &mut bad, &mut checked);
            }
        }
    }

    // 526 directed sentences at the time of writing, from ~450 refused pairs.
    // The floor is a scan-broke guard, not a target.
    assert!(checked > 400, "only {checked} directed sentences reached — the scan broke");
    assert!(bad.is_empty(), "{} bad direction(s) out of {checked}:\n{}",
            bad.len(), bad.join("\n"));
}

#[test]
fn every_mark_channel_pair_has_a_rule() {
    // Guards the Law of No Exceptions: no (mark, channel) pair may be
    // undefined. If a mark or channel is added, this forces a decision.
    // One shared list with the generated grid and `rules_matrix`, so the
    // book's grid, this guard, and the JSON dump cannot disagree.
    for m in &ALL_MARKS {
        for c in &ALL_CHANNELS {
            let r = rule_for(m, c);
            // A rule may not promise to render a type it does not accept.
            if let Some(renders) = r.renders {
                assert!(
                    r.accepts.accepts(renders) || r.accepts == VarType::Either,
                    "{:?}/{:?}: renders {:?} but only accepts {:?}",
                    m, c, renders, r.accepts
                );
            }
        }
    }
}

#[test]
fn rules_matrix_is_the_whole_table_and_invents_nothing() {
    // The `gog-cli --rules` dump the book's grid is generated from. It must
    // be `rule_for` iterated in full — every mark × every channel, no more,
    // no less — and speak only the wire vocabulary the book maps to glyphs.
    let m = rules_matrix();
    assert_eq!(m.marks.len(), ALL_MARKS.len());
    assert_eq!(m.channels.len(), ALL_CHANNELS.len());
    assert_eq!(m.cells.len(), ALL_MARKS.len() * ALL_CHANNELS.len());
    for cell in &m.cells {
        assert!(
            matches!(cell.obligation, "must" | "can" | "cannot"),
            "unknown obligation {:?}", cell.obligation
        );
        assert!(matches!(cell.accepts, "continuous" | "discrete" | "either"));
        if let Some(r) = cell.renders {
            assert!(matches!(r, "continuous" | "discrete" | "either"));
        }
    }
    // The four corners the book's five-state glyph mapping is pinned to:
    // a required position, a set-only region opacity, a reserved (grammar-legal
    // but undrawn) cell, and an absent feature. If any of these flips, the
    // grid's legend would mislabel a column of cells.
    let cell = |mk: &str, ch: &str| {
        m.cells.iter().find(|c| c.mark == mk && c.channel == ch).unwrap()
    };
    assert_eq!(cell("point", "x").obligation, "must"); // ● required
    // A line's width was this corner until 2026-11-13, when it began to change
    // along the stroke; an area's opacity is filled once and stays set-only.
    let sz = cell("area", "opacity");
    assert_eq!(sz.obligation, "cannot"); // cannot map…
    assert!(sz.settable); // …but ○ set-only
    let lw = cell("line", "size");
    assert_eq!(lw.obligation, "can"); // ✅ a line's width maps now
    assert!(lw.settable);
    // The reserved cell was `bar`/`z` until the 3-D histogram drew it (spec
    // §5/§15), which is this guard working rather than a fixture going stale:
    // the glyph mapping had to be re-pinned to a cell that is still undrawn.
    // `line`/`z` is the one with the sharpest reason behind it — a line reads a
    // domain left to right and the cube has no left to right, so the space curve
    // is `path`'s — which makes it the right example for "grammar-legal, not
    // drawn" rather than merely the next one along.
    //
    // `line`/`z` is ruled out now, and dumped as `cannot` (spec §15), and
    // `text`/`z` was the reserved example until labels drew in the cube
    // (2026-10-09). So it is `rule`/`z`, which waits on occlusion: the grammar
    // allows it and this engine does not draw it.
    assert_eq!(cell("rule", "z").obligation, "can"); // grammar-legal…
    assert!(cell("rule", "z").renders.is_none()); // …but ◌ not drawn
    assert!(cell("text", "z").renders.is_some(), "text should draw in the cube");
    for ch in ["size", "opacity"] {
        assert!(cell("text", ch).renders.is_some(), "text should draw a mapped {ch}");
    }
    for mk in ["line", "step", "area", "ribbon"] {
        assert_eq!(cell(mk, "z").obligation, "cannot", "{mk}: ruled out, so —");
    }
    // And the cell that moved is pinned from the other side, so a regression
    // that quietly un-draws it fails here too.
    assert!(cell("bar", "z").renders.is_some(), "bar should draw in the cube");
    let pat = cell("point", "pattern");
    assert_eq!(pat.obligation, "cannot"); // — absent
    assert!(!pat.settable);
}

#[test]
fn settings_grid_agrees_with_the_style_checks() {
    // `mark_takes_setting` is the one source the generated Mark × Setting grid
    // reads. For the five style-only settings (the channel-backed five come
    // straight from `rule_for(_).settable`, which `check_style` gates on
    // identically) it is written separately from the `check_*` functions that
    // enforce them, so the two are pinned together here: the grid can never
    // promise a setting the engine refuses, nor hide one it allows.
    let border = || StyleSpec { border_color: Some("black".into()), border_size: Some(1.0), ..Default::default() };
    let caps   = || StyleSpec { caps: Some(true), ..Default::default() };
    let center = || StyleSpec { center: Some(true), ..Default::default() };
    let nudge  = || StyleSpec { nudge: Some("up".into()), ..Default::default() };
    let angle  = || StyleSpec { angle: Some(90.0), ..Default::default() };
    let background = || StyleSpec { background: Some("white".into()), ..Default::default() };
    type Check = fn(&mut Vec<Diagnostic>, &Mark, &StyleSpec);
    // A plain layer, with no transform: the grid speaks for the mark itself.
    let plain_border: Check = |out, m, s| check_border(out, m, s, &[], None);
    let cases: [(Setting, fn() -> StyleSpec, Check); 7] = [
        (Setting::BorderColor, border, plain_border),
        (Setting::BorderSize,  border, plain_border),
        (Setting::Caps,        caps,   check_caps),
        (Setting::Center,      center, check_center),
        (Setting::Nudge,       nudge,  check_nudge),
        (Setting::Angle,       angle,  check_angle),
        (Setting::Background,  background, check_background),
    ];
    for m in &ALL_MARKS {
        if !is_drawable(m) { continue; } // path/surface are refused before these run
        for &(setting, style, check) in &cases {
            let mut out = Vec::new();
            check(&mut out, m, &style());
            let engine_allows = out.is_empty();
            assert_eq!(
                mark_takes_setting(m, setting), engine_allows,
                "{:?}/{}: table says {}, engine allows {}",
                m, setting_name(setting), mark_takes_setting(m, setting), engine_allows
            );
        }
    }
}

#[test]
fn settings_matrix_covers_every_setting_and_mark() {
    // The `settings` block of the dump the Setting grid is generated from.
    let mtx = rules_matrix();
    assert_eq!(mtx.settings.len(), ALL_SETTINGS.len());
    assert_eq!(mtx.setting_cells.len(), ALL_SETTINGS.len() * ALL_MARKS.len());
    let sc = |s: &str, m: &str| {
        mtx.setting_cells.iter().find(|c| c.setting == s && c.mark == m).unwrap().settable
    };
    // Corners: color on every mark; size set-only on a line but pinned on a bar;
    // border on the three fills only; caps on interval alone; nudge on text alone.
    assert!(sc("color", "point") && sc("color", "ribbon"));
    // A bar sets the width of its spike (2026-12-12); an area has no width.
    assert!(sc("size", "line") && sc("size", "bar") && !sc("size", "area"));
    assert!(sc("border_color", "bar") && sc("border_color", "box") && sc("border_color", "point"));
    assert!(!sc("border_color", "line") && !sc("border_color", "area"));
    assert!(sc("caps", "interval") && !sc("caps", "point"));
    assert!(sc("nudge", "text") && !sc("nudge", "line"));
    assert!(sc("angle", "text") && !sc("angle", "point") && !sc("angle", "bar"));
    assert!(sc("background", "text") && !sc("background", "point") && !sc("background", "zone"));
}

/// `style(background = )` paints the box behind a label (ruled 2026-12-22), so it is
/// `text`'s alone. Its value is a color that paints, unless the box has an outline,
/// which then draws a frame round the label.
#[test]
fn a_background_is_a_text_setting_that_paints_something() {
    let with = |mark: Mark, st: StyleSpec| {
        let mut layer = Layer::new(mark);
        if layer.mark == Mark::Text { layer = layer.encode(Channel::Label, "continent"); }
        layer.style = st;
        msgs(&check(&base().layer(layer), &data())).join("\n")
    };
    let bg = |c: &str| StyleSpec { background: Some(c.into()), ..Default::default() };
    for c in ["white", "#ffffffb3", "rgb(1, 2, 3)"] {
        assert_eq!(with(Mark::Text, bg(c)), "", "{c}");
    }
    let said = with(Mark::Point, bg("white"));
    assert!(said.contains("a `point` has no label") && said.contains("`theme(background = )`"), "{said}");
    assert!(with(Mark::Text, bg("whte")).contains("is not a color. Did you mean \"white\"?"));
    for c in ["transparent", "none", "#ffffff00"] {
        assert!(with(Mark::Text, bg(c)).contains("nothing would be drawn behind the labels"), "{c}");
        let framed = StyleSpec { border_size: Some(1.0), ..bg(c) };
        assert_eq!(with(Mark::Text, framed), "", "{c} with an outline is a frame");
        let no_line = StyleSpec { border_color: Some("red".into()), border_size: Some(0.0), ..bg(c) };
        assert!(with(Mark::Text, no_line).contains("nothing would be drawn"), "{c}");
        let unseen = StyleSpec { border_color: Some("none".into()), ..bg(c) };
        assert!(with(Mark::Text, unseen).contains("nothing would be drawn"), "{c}");
    }
}

/// `style(angle = )` turns a label, so it is `text`'s alone, and a value that is
/// not a number of degrees is refused rather than drawn as upright.
#[test]
fn angle_is_a_text_setting_and_a_number_of_degrees() {
    let with = |mark: Mark, a: f64| {
        let mut layer = Layer::new(mark);
        if layer.mark == Mark::Text { layer = layer.encode(Channel::Label, "continent"); }
        layer.style.angle = Some(a);
        check(&base().layer(layer), &data())
    };
    let d = with(Mark::Text, 90.0);
    assert!(d.is_empty(), "{:?}", msgs(&d));
    let d = with(Mark::Point, 90.0);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`style(angle = )` is a `text` setting")
        && x.message.contains("a `point` has no label to turn")), "{:?}", msgs(&d));
    let d = with(Mark::Text, f64::NAN);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("needs a number of degrees")), "{:?}", msgs(&d));
}

#[test]
fn dodge_needs_a_width_bearing_mark_and_refuses_the_rest_with_direction() {
    // A collision modifier combines with the marks whose geometry it was
    // defined for (Law 1 read correctly). `dodge` subdivides a *width*, and on a
    // point it sets the points apart across their slot, the beeswarm; a
    // continuous mark is refused, with the offset that *does* fit named in the
    // message.
    let split = |m: Mark, x: &str| {
        PlotSpec::new().data("t").x(x).y("life")
            .layer(Layer::new(m).transform(Transform::Dodge).encode(Channel::Color, "continent"))
    };

    // A point swarms: `point * dodge` over a category is the beeswarm, drawn,
    // not refused toward `jitter`, as it once was.
    let d = check(&split(Mark::Point, "continent"), &data());
    assert!(
        !d.iter().any(|x| x.is_fatal()),
        "point * dodge over a category should draw the beeswarm: {:?}",
        d.iter().map(|x| &x.message).collect::<Vec<_>>()
    );

    // A filled area is offset by accumulating, so its refusal points at `stack`.
    // A line's refusal says why a thin stroke needs no dodge, and points at
    // `area * stack` for piling the groups as bands; `line * stack` draws only the
    // bands' tops (2026-12-04). Both directions draw.
    let d = check(&split(Mark::Area, "gdp"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("accumulating* (`stack`)")), "{:?}", msgs(&d));
    // Two rows to a continent, so each band has a width: with one, the bands draw
    // nothing and are not offered (2026-12-21).
    let d = check(&split(Mark::Line, "gdp"), &two_per_continent());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("cross rather than cover each other")
        && x.message.contains("`area * stack`")
        && !x.message.contains("(`stack`)")), "{:?}", msgs(&d));
    for m in [Mark::Line, Mark::Area] {
        let stacked = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(m.clone()).transform(Transform::Stack)
                .encode(Channel::Color, "continent")), &data());
        assert!(!stacked.iter().any(Diagnostic::is_fatal),
            "{m:?} * stack draws: {:?}", msgs(&stacked));
    }

    // A filled band has no width to subdivide, and no baseline to stack — its
    // honest overlap answer is transparency, so the refusal points at opacity.
    let d = check(&split(Mark::Ribbon, "gdp"), &data());
    assert!(
        d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("opacity")),
        "ribbon * dodge should be refused toward opacity: {:?}",
        d.iter().map(|x| &x.message).collect::<Vec<_>>()
    );
}

/// `point * dodge` — the beeswarm (spec §5). Legal with no split, because a
/// point's own rows are what collide, and data-aware about its axes: the swarm
/// moves along a category and keeps the other axis true, so exactly one of the
/// two positions must be a category.
#[test]
fn a_swarm_needs_exactly_one_category_axis() {
    let swarm = |x: &str, y: &str| PlotSpec::new().data("t").x(x).y(y)
        .layer(Layer::new(Mark::Point).transform(Transform::Dodge));
    let fatal = |spec: &PlotSpec| check(spec, &data()).into_iter()
        .filter(Diagnostic::is_fatal).map(|d| d.message).collect::<Vec<_>>();
    // One category, on either axis: drawn, with no split asked for.
    for (x, y) in [("continent", "life"), ("life", "continent")] {
        assert!(fatal(&swarm(x, y)).is_empty(), "x({x}) + y({y}): {:?}", fatal(&swarm(x, y)));
    }
    // Two numbers: no slot to swarm in, and the direction is opacity.
    let d = fatal(&swarm("gdp", "life"));
    assert!(d.iter().any(|m| m.contains("no slot to swarm in") && m.contains("opacity")), "{d:?}");
    // Two categories: no measurement to keep true.
    let d = fatal(&swarm("continent", "region"));
    assert!(d.iter().any(|m| m.contains("both `x` and `y` are categories")), "{d:?}");
}

/// Where the swarm is not drawn yet it says so, as Unsupported, rather than
/// drawing the points unmoved: accepted and dropped is §12's forbidden case.
#[test]
fn a_swarm_is_unsupported_in_the_disc_and_the_cube() {
    let layer = || Layer::new(Mark::Point).transform(Transform::Dodge);
    let polar = PlotSpec::new().data("t").x("continent").y("life")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default())).layer(layer());
    let cube = PlotSpec::new().data("t").x("continent").y("life").z("value")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default())).layer(layer());
    for (name, spec) in [("polar", polar), ("space", cube)] {
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Unsupported
                                && x.message.contains("point * dodge")),
                "{name}: {:?}", d.iter().map(|x| &x.message).collect::<Vec<_>>());
    }
}

/// A swarm is placed by its neighbors, so a pass holding half of them would
/// be a different swarm: under a brush it is drawn whole, as `jitter` is.
#[test]
fn a_swarm_does_not_answer_a_selection() {
    let swarm = Layer::new(Mark::Point).transform(Transform::Dodge);
    assert!(selection_draws(&swarm).is_some_and(|why| why.contains("swarmed")));
    assert!(!layer_answers_selection(&swarm));
    // The bars `dodge` has always served are drawn: a bar is measured on the
    // whole share and each pass draws its side of it (2026-10-09), where a
    // swarm's points would themselves move.
    assert!(selection_draws(&Layer::new(Mark::Bar).transform(Transform::Dodge)).is_none());
    assert!(layer_answers_selection(&Layer::new(Mark::Bar).transform(Transform::Dodge)));
}

/// **Two reductions in one layer are refused, on every mark and for every pair.**
///
/// Filed 2026-07-30 as a silent drop and fixed the same day. `bar * sum * mean`
/// used to render byte-identical to `bar * sum`, and `bar * mean * sum`
/// byte-identical to `bar * mean`: `transform::reduces_column` is a `find_map`, so
/// whichever was written first won and the other vanished with no warning and no
/// refusal. That is the silent drop §12 forbids, and it also made false the rule
/// the book states in three places — that the order of transforms never matters.
///
/// Every pair on every mark is named rather than a sample, because the defect was
/// uniform across all of them and a sample is what missed it the first time: the
/// sweep that reported "no counterexamples" had used a *continuous* `x`, where
/// nothing reduces per category and both orders therefore agreed. The fixture
/// here is categorical for that reason.
#[test]
fn two_reductions_in_one_layer_are_refused() {
    let family = [Transform::Sum, Transform::Mean, Transform::Median,
                  Transform::Max, Transform::Min];
    let marks = [Mark::Bar, Mark::Point, Mark::Line, Mark::Area];
    let cat = || PlotSpec::new().data("t").x("continent").y("life");

    let mut pairs = 0;
    for m in &marks {
        for (i, a) in family.iter().enumerate() {
            for b in family.iter().skip(i + 1) {
                for (first, second) in [(a, b), (b, a)] {
                    let d = check(
                        &cat().layer(Layer::new(m.clone())
                            .transform(first.clone())
                            .transform(second.clone())),
                        &data(),
                    );
                    assert!(
                        d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                            && x.message.contains("measures each cell twice")),
                        "{m:?} * {first:?} * {second:?} must refuse, not silently keep one: {:?}",
                        d.iter().map(|x| &x.message).collect::<Vec<_>>()
                    );
                    pairs += 1;
                }
            }
        }
    }
    assert_eq!(pairs, 80, "10 pairs, both orders, four marks");

    // And one reduction on its own is untouched — the fix must not widen into the
    // ordinary summary, which is most of what the aggregation family is for.
    for m in &marks {
        for t in &family {
            let d = check(&cat().layer(Layer::new(m.clone()).transform(t.clone())), &data());
            assert!(
                !d.iter().any(|x| x.message.contains("measures each cell twice")),
                "{m:?} * {t:?} alone must stay legal: {:?}",
                d.iter().map(|x| &x.message).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn dodge_needs_a_split_but_then_composes_cleanly() {
    let cat = || PlotSpec::new().data("t").x("continent").y("life");

    // No color/group: nothing to set beside anything — refused toward adding it.
    let d = check(&cat().layer(Layer::new(Mark::Bar).transform(Transform::Dodge)), &data());
    assert!(
        d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("color")),
        "bar * dodge with no split should ask for color(): {:?}",
        d.iter().map(|x| &x.message).collect::<Vec<_>>()
    );

    // With a split, dodge composes with a box's *own* summary and stays silent —
    // it is a position modifier, orthogonal to the statistic `box` carries.
    let d = check(
        &cat().layer(Layer::new(Mark::Box).transform(Transform::Dodge).encode(Channel::Color, "continent")),
        &data(),
    );
    assert!(d.is_empty(), "box * dodge + color should be legal: {:?}",
        d.iter().map(|x| &x.message).collect::<Vec<_>>());

    // dodge does not satisfy interval's range requirement — a separate law.
    let d = check(
        &cat().layer(Layer::new(Mark::Interval).transform(Transform::Dodge).encode(Channel::Color, "continent")),
        &data(),
    );
    assert!(
        d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("range")),
        "interval * dodge without a range transform still needs range"
    );

    // interval * range * dodge + color is the whole, legal expression.
    let d = check(
        &cat().layer(Layer::new(Mark::Interval).transform(Transform::Range).transform(Transform::Dodge).encode(Channel::Color, "continent")),
        &data(),
    );
    assert!(d.is_empty(), "interval * range * dodge + color should be legal: {:?}",
        d.iter().map(|x| &x.message).collect::<Vec<_>>());
}

#[test]
fn stack_needs_an_accumulating_mark_and_refuses_the_rest_with_direction() {
    // `stack`'s geometry is accumulation, so it is legal on the marks that can
    // accumulate — bar/area by length, line/step as each band's top, `point` by
    // piling dots — and every other
    // mark is refused with the offset that *does* fit named, the mirror of the
    // dodge division.
    let split = |m: Mark, x: &str, extra: &[Transform]| {
        let mut layer = Layer::new(m);
        for t in extra { layer = layer.transform(t.clone()); }
        layer = layer.transform(Transform::Stack).encode(Channel::Color, "continent");
        PlotSpec::new().data("t").x(x).y("life").layer(layer)
    };
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // A line or a step traces the top of each band (ruled 2026-12-04), so the edge
    // of a stacked area can be drawn: nothing about the pile is refused.
    for m in [Mark::Line, Mark::Step] {
        let d = check(&split(m.clone(), "gdp", &[]), &data());
        assert!(!d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("stack")),
            "{m:?} * stack should pile: {:?}", msgs(&d));
    }

    // A width-bearing mark subdivides its slot instead — points at dodge.
    let d = check(&split(Mark::Box, "continent", &[]), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("dodge")),
        "box * stack should be refused toward dodge: {:?}", msgs(&d));
    let d = check(&split(Mark::Interval, "continent", &[Transform::Range]), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("dodge")),
        "interval * range * stack should be refused toward dodge: {:?}", msgs(&d));

    // A ribbon already spans a low to a high — no baseline height to pile —
    // so it is refused toward transparency, not toward another offset.
    let d = check(&split(Mark::Ribbon, "gdp", &[Transform::Range]), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("opacity")),
        "ribbon * range * stack should be refused toward opacity: {:?}", msgs(&d));

    // A path joins its rows in table order, so it has no position to pile at; the
    // refusal sends it to the band and to the line that edges it.
    let d = check(&split(Mark::Path, "gdp", &[]), &two_per_continent());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("area * stack") && x.message.contains("line * stack")),
        "path * stack should be refused toward area * stack and line * stack: {:?}", msgs(&d));
}

/// **A pile of lines meets the refusals a pile of areas does, said of a line**
/// (ruled 2026-12-04). Opening `line * stack` let a line reach checks worded for
/// bars and areas: each one here was found by drawing the sentence.
#[test]
fn a_stacked_line_is_refused_in_a_line_s_own_words() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let illegal = |d: &[Diagnostic]| d.iter().filter(|x| x.kind == DiagnosticKind::Illegal)
        .map(|x| x.message.clone()).collect::<Vec<_>>().join("\n");

    // No split: asked for one, and offered no funnel, since a centered line of one
    // is half its value above the axis. An area keeps the offer.
    for m in [Mark::Line, Mark::Step] {
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(m.clone()).transform(Transform::Stack));
        let said = illegal(&check(&spec, &data()));
        assert!(said.contains("no groups to pile up"), "{m:?}: {said}");
        assert!(!said.contains("funnel"), "{m:?} is offered no funnel: {said}");
    }
    let area = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Area).transform(Transform::Stack));
    assert!(illegal(&check(&area, &data())).contains("funnel"), "an area keeps the offer");

    // Mixed signs: what reads backwards is the gap between two lines, not a block,
    // and without the pile a line runs through its own values.
    let signed = HashMap::from([("p".to_string(), DataFrame::new()
        .with_str("q", vec!["Q1".into(), "Q1".into()])
        .with_str("kind", vec!["sales".into(), "returns".into()])
        .with_float("v", vec![5.0, -3.0]))]);
    let line = PlotSpec::new().data("p").x("q").y("v")
        .layer(Layer::new(Mark::Line).transform(Transform::Stack).encode(Channel::Color, "kind"));
    let said = illegal(&check(&line, &signed));
    assert!(said.contains("disagree in sign") && said.contains("the line going the other way")
            && said.contains("runs through its own values") && !said.contains("block"),
        "a mixed pile of lines is said of lines: {said}");

    // Two offsets: only the one the mark takes is offered. A line does not take
    // `jitter`, so `line * jitter` is never the way out; a point takes both.
    let jittered = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Line)
        .transform(Transform::Stack).transform(Transform::Jitter).encode(Channel::Color, "continent"));
    let said = illegal(&check(&jittered, &data()));
    assert!(said.contains("keep `line * stack`") && !said.contains("`line * jitter`"),
        "a refused offset is not offered: {said}");
    let point = PlotSpec::new().data("t").x("continent").layer(Layer::new(Mark::Point)
        .transform(Transform::Count).transform(Transform::Stack).transform(Transform::Dodge));
    assert!(illegal(&check(&point, &data())).contains("`point * stack` or `point * dodge`"),
        "a point takes both offsets, and both are offered: {:?}", msgs(&check(&point, &data())));

    // In the cube a line is ruled out, and only that is said: not "valid grammar
    // this engine does not draw".
    let cube = PlotSpec::new().data("t").x("gdp").y("life").z("life")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Line).transform(Transform::Stack).encode(Channel::Color, "continent"));
    let d = check(&cube, &data());
    assert!(!d.iter().any(|x| x.message.contains("valid grammar")),
        "a line in the cube is refused once, as a line: {:?}", msgs(&d));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("path")),
        "and sent to `path`: {:?}", msgs(&d));

    // A pair gives a pile no one height (ruled 2026-12-04): `line * range * stack`
    // piled each group's span on the one below. Refused once, with the sentence
    // that draws, and the grid says the same of every pair transform.
    let banded = {
        let mut d = data();
        let t = d.remove("t").unwrap()
            .with_float("lo", vec![3.0, 4.0, 5.0]).with_float("hi", vec![5.0, 6.0, 7.0]);
        d.insert("t".to_string(), t);
        d
    };
    for m in [Mark::Line, Mark::Step] {
        for p in [Transform::Range, Transform::Confidence, Transform::Deviation, Transform::Bounds] {
            let mut layer = Layer::new(m.clone()).transform(p.clone()).transform(Transform::Stack)
                .encode(Channel::Color, "continent");
            if p == Transform::Bounds {
                layer.bounds = Some(crate::ir::BoundsSpec {
                    lower: Some("lo".into()), upper: Some("hi".into()), ..Default::default()
                });
            }
            let d = check(&PlotSpec::new().data("t").x("gdp").y("life").layer(layer), &banded);
            let refused: Vec<_> = d.iter().filter(|x| x.kind == DiagnosticKind::Illegal).collect();
            let (mn, pn) = (mark_name(&m), transform_name(&p));
            assert_eq!(refused.len(), 1, "{mn} * {pn} * stack is refused once: {:?}", msgs(&d));
            assert!(refused[0].message.contains("no one height")
                    && refused[0].message.contains(&format!("Drop `stack`: `{mn} * {pn}`")),
                "{mn} * {pn} * stack: {:?}", msgs(&d));
        }
    }
    // A ribbon refuses `stack` itself, so the pair is not said a second time.
    let ribbon = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Ribbon)
        .transform(Transform::Range).transform(Transform::Stack).encode(Channel::Color, "continent"));
    let d = check(&ribbon, &data());
    assert!(!d.iter().any(|x| x.message.contains("no one height")), "{:?}", msgs(&d));
    let mtx = rules_matrix();
    for p in ["range", "confidence", "deviation", "bounds"] {
        let cell = mtx.chain_cells.iter().find(|c| c.a == p && c.b == "stack").unwrap();
        assert!(!cell.legal && cell.job == Some("pile"), "{p} * stack in the grid");
    }
}

#[test]
fn the_dot_plot_needs_a_tally_to_pile_and_needs_no_split() {
    // `point * stack` is the dot plot (spec §5): one dot per observation, piled
    // along the measure axis. A point has no height, so what it accumulates is
    // rows — which makes its second condition a *counting transform* where
    // bar/area want a `color` split, and it needs no split at all.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let dot = |extra: &[Transform]| {
        let mut layer = Layer::new(Mark::Point);
        for t in extra { layer = layer.transform(t.clone()); }
        PlotSpec::new().data("t").x("gdp").layer(layer.transform(Transform::Stack))
    };

    // The two sentences that draw one: a continuous axis cut into intervals, and
    // a categorical one tallied. Neither names a color.
    let d = check(&dot(&[Transform::Bin]), &data());
    assert!(d.is_empty(), "`point * bin * stack` is the dot plot and needs no split: {:?}", msgs(&d));
    let cat = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Point).transform(Transform::Count).transform(Transform::Stack));
    assert!(check(&cat, &data()).is_empty(),
        "`point * count * stack` piles dots per category: {:?}", msgs(&check(&cat, &data())));

    // Nothing counts the rows: refused toward the transform that would, naming
    // both readings rather than guessing which axis the user meant.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Stack)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("bin") && x.message.contains("count")),
        "`point * stack` alone should name bin and count: {:?}", msgs(&d));

    // A statistic that is *not* a tally is refused for the same reason: a pile of
    // 3.7 dots means nothing, and rounding it would invent data.
    for t in [Transform::Mean, Transform::Proportion, Transform::Density] {
        let d = check(&dot(&[t.clone()]), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("counts")),
            "`point * {t:?} * stack` should be refused toward a counting transform: {:?}", msgs(&d));
    }

    // Nor is a reduction after the cut: `bin` hands it the measure, so the pile would
    // be of its value. Found walking the chains of three and four (2026-10-13),
    // where `point * bin * mean * stack` piled one bin's mean as 31307 dots.
    let reduced = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Point)
        .transform(Transform::Bin).transform(Transform::Mean).transform(Transform::Stack));
    let d = check(&reduced, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("`mean` measures each bin instead of counting its rows")),
        "`point * bin * mean * stack` is refused: {:?}", msgs(&d));
    // Nor a running count, which counts every earlier row again in each later bin:
    // the pile drew one group's dots and lost the other's.
    let d = check(&dot(&[Transform::Bin, Transform::Cumulative]), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("would draw each row many times")),
        "`point * bin * cumulative * stack` is refused: {:?}", msgs(&d));
}

#[test]
fn stack_needs_a_split_and_retires_the_area_overlap_assumption() {
    let cat = || PlotSpec::new().data("t");
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // No color/group: nothing to pile — refused toward adding the split.
    let d = check(&cat().x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("color")),
        "bar * stack with no split should ask for color(): {:?}", msgs(&d));

    // bar * stack + color is the whole, legal expression.
    let d = check(&cat().x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack).encode(Channel::Color, "continent")), &data());
    assert!(d.is_empty(), "bar * stack + color should be legal: {:?}", msgs(&d));

    // A split area overlaps, and un-stacked that is an Assumption...
    let plain = check(&cat().x("gdp").y("life")
        .layer(Layer::new(Mark::Area).encode(Channel::Color, "continent")), &two_per_continent());
    assert_eq!(kinds(&plain), [DiagnosticKind::Assumption], "a split area still warns when not stacked");

    // ...but `stack` resolves the overlap outright, so the warning is gone —
    // the forcing case this build was written against (spec §5).
    let stacked = check(&cat().x("gdp").y("life")
        .layer(Layer::new(Mark::Area).transform(Transform::Stack).encode(Channel::Color, "continent")), &two_per_continent());
    assert!(stacked.is_empty(), "area * stack + color resolves the overlap and should be silent: {:?}", msgs(&stacked));
}

#[test]
fn a_pile_whose_members_disagree_in_sign_is_refused_and_one_that_agrees_is_not() {
    // `stack`'s third condition, and the only one that reads the numbers. All four
    // cases are asserted together because the refusal is easy to get *too wide*:
    // "no negatives" would forbid three plots that are perfectly well formed, which
    // is Law 8 (never forbid the ugly-but-legal), and a `sum` that comes out
    // positive from mixed rows is the one a raw-column check gets wrong.
    let pile = |ts: &[Transform], key: Vec<String>, g: Vec<String>, v: Vec<f64>| {
        let mut data = HashMap::new();
        data.insert("p".to_string(), DataFrame::new()
            .with_str("q", key).with_str("kind", g).with_float("v", v));
        let mut layer = Layer::new(Mark::Bar).encode(Channel::Color, "kind");
        for t in ts { layer = layer.transform(t.clone()); }
        check(&PlotSpec::new().data("p").x("q").y("v").layer(layer), &data)
    };
    let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let st = [Transform::Stack];

    // Mixed at one position: refused, and the message has to carry the position and
    // both numbers, since "some values are negative" is not something a reader can
    // act on without re-reading the whole table.
    let d = pile(&st, s(&["Q1", "Q1"]), s(&["sales", "returns"]), vec![5.0, -3.0]);
    let m = d.iter().find(|x| x.kind == DiagnosticKind::Illegal)
        .map(|x| x.message.clone()).unwrap_or_default();
    assert!(m.contains("disagree in sign"), "a mixed pile is refused: {:?}", msgs(&d));
    assert!(m.contains("Q1") && m.contains("sales") && m.contains("returns")
            && m.contains('5') && m.contains("-3"),
        "the refusal names the position, both groups and both numbers: {m}");
    assert!(m.contains("dodge"), "and points a bar at the offset that keeps a baseline: {m}");

    // All-positive and all-negative are both piles that agree, and both stay legal:
    // one grows up from zero, the other down, and the arithmetic is the same.
    for v in [vec![5.0, 3.0], vec![-5.0, -3.0]] {
        let d = pile(&st, s(&["Q1", "Q1"]), s(&["a", "b"]), v.clone());
        assert!(d.is_empty(), "a pile that agrees is legal ({v:?}): {:?}", msgs(&d));
    }

    // Piles at *different* positions may point different ways — each is read on its
    // own. Refusing the column rather than the pile would lose this one.
    let d = pile(&st, s(&["Q1", "Q1", "Q2", "Q2"]), s(&["a", "b", "a", "b"]),
                 vec![5.0, 3.0, -5.0, -3.0]);
    assert!(d.is_empty(), "two piles may point opposite ways: {:?}", msgs(&d));

    // And the case that decides *where* the question is asked: raw rows of mixed
    // sign whose `sum` comes out positive in every cell. The pile is made of the
    // sums, so this is legal — a check that read the bound column instead of running
    // the transforms would refuse it, which is why `check_stack_piles` runs them.
    let d = pile(&[Transform::Sum, Transform::Stack],
                 s(&["Q1", "Q1", "Q1", "Q1"]), s(&["a", "a", "b", "b"]),
                 vec![10.0, -2.0, 8.0, -1.0]);
    assert!(d.is_empty(), "mixed rows summing to positive cells are legal: {:?}", msgs(&d));
}

#[test]
fn a_pile_holds_one_value_for_each_group_at_a_position() {
    // Found walking the marks × transforms grid (2026-10-13): two rows of one group
    // at a position were each drawn from the group's foot, over one another, while
    // the group above was lifted by both. The refusal names the pile, and offers a
    // statistic and a split by the column that tells the rows apart.
    let table = |panel: Vec<String>| {
        let mut data = HashMap::new();
        data.insert("p".to_string(), DataFrame::new()
            .with_str("q", s(&["Q1", "Q1", "Q1", "Q1"]))
            .with_str("kind", s(&["a", "a", "b", "b"]))
            .with_str("shop", s(&["north", "south", "north", "south"]))
            .with_str("year", panel)
            .with_float("v", vec![1.0, 2.0, 3.0, 4.0]));
        data
    };
    fn s(xs: &[&str]) -> Vec<String> { xs.iter().map(|x| x.to_string()).collect() }
    let one_year = table(s(&["2024", "2024", "2024", "2024"]));
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let piled = |mark: Mark, ts: &[Transform]| {
        let mut layer = Layer::new(mark).encode(Channel::Color, "kind");
        for t in ts { layer = layer.transform(t.clone()); }
        PlotSpec::new().data("p").x("q").y("v").layer(layer)
    };

    for mark in [Mark::Bar, Mark::Area] {
        let d = check(&piled(mark.clone(), &[Transform::Stack]), &one_year);
        let m = d.iter().find(|x| x.kind == DiagnosticKind::Illegal)
            .map(|x| x.message.clone()).unwrap_or_default();
        assert!(m.contains("one value for each group") && m.contains("`q = Q1`")
                && m.contains("2 rows have `kind = a`"),
            "{mark:?}: two rows of one group at a position are refused, named: {:?}", msgs(&d));
        // A band needs two positions in each series, and here every series has
        // one, so neither way out is offered on an area.
        assert_eq!(m.contains("* sum * stack`") && m.contains("`+ group(shop)`"), mark == Mark::Bar,
            "{mark:?}: the refusal offers a statistic and the column that names each row: {m}");
    }
    // With two positions in each series, the area is offered both.
    let mut two: HashMap<String, DataFrame> = HashMap::new();
    two.insert("p".to_string(), DataFrame::new()
        .with_str("q", s(&["Q1", "Q1", "Q2", "Q2", "Q1", "Q1", "Q2", "Q2"]))
        .with_str("kind", s(&["a", "a", "a", "a", "b", "b", "b", "b"]))
        .with_str("shop", s(&["n", "s", "n", "s", "n", "s", "n", "s"]))
        .with_float("v", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]));
    let m = msgs(&check(&piled(Mark::Area, &[Transform::Stack]), &two)).join(" ");
    assert!(m.contains("`area * sum * stack`") && m.contains("`+ group(shop)`"), "{m}");
    // Every mark that piles groups holds one value for each: a line, a step and
    // a text piled the rows as a bar would have.
    for (mark, name) in [(Mark::Line, "line"), (Mark::Step, "step")] {
        let m = msgs(&check(&piled(mark.clone(), &[Transform::Stack]), &two)).join(" ");
        assert!(m.contains(&format!("`{name} * stack` piles one value for each group"))
            && m.contains(&format!("`{name} * sum * stack`")) && m.contains("`+ group(shop)`"), "{m}");
        assert!(check(&piled(mark, &[Transform::Sum, Transform::Stack]), &two).is_empty());
    }
    let labels = piled(Mark::Text, &[Transform::Stack]);
    let labels = PlotSpec { layers: vec![labels.layers[0].clone().encode(Channel::Label, "shop")], ..labels };
    let m = msgs(&check(&labels, &two)).join(" ");
    assert!(m.contains("`text * stack` piles one value for each group") && m.contains("`+ group(shop)`"), "{m}");

    // Both ways out draw.
    let d = check(&piled(Mark::Bar, &[Transform::Sum, Transform::Stack]), &one_year);
    assert!(d.is_empty(), "a statistic leaves one value for each group: {:?}", msgs(&d));
    let split = piled(Mark::Bar, &[Transform::Stack]);
    let mut split_layer = split.layers[0].clone();
    split_layer = split_layer.encode(Channel::Group, "shop");
    let d = check(&PlotSpec::new().data("p").x("q").y("v").layer(split_layer), &one_year);
    assert!(d.is_empty(), "a split that names each row piles every row: {:?}", msgs(&d));

    // A panel draws its own piles, so rows in two panels never share one.
    let by_year = table(s(&["2023", "2024", "2023", "2024"]));
    let d = check(&piled(Mark::Bar, &[Transform::Stack]).facet_col("year"), &by_year);
    assert!(!d.iter().any(|x| x.message.contains("one value for each group")),
        "rows in different panels are different piles: {:?}", msgs(&d));

    // And a pile with no position axis is one pile: the renderer stands it upright,
    // and the check reads it the same way (it once read the measure as the key).
    let d = check(&PlotSpec::new().data("p").y("v")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack).encode(Channel::Color, "kind")),
        &one_year);
    assert!(d.iter().any(|x| x.message.contains("in its one pile 2 rows have `kind = a`")),
        "a pile with no position axis is checked as one pile: {:?}", msgs(&d));
}

#[test]
fn jitter_is_point_only_and_refuses_the_rest_with_direction() {
    // The third offset's mark is `point` alone; every other mark is refused
    // toward the offset its geometry wants — the width marks at `dodge`.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let jit = |m: Mark, x: &str, extra: &[Transform]| {
        let mut layer = Layer::new(m);
        for t in extra { layer = layer.transform(t.clone()); }
        PlotSpec::new().data("t").x(x).y("life").layer(layer.transform(Transform::Jitter))
    };

    // A width-bearing mark subdivides its slot — the refusal names dodge.
    for m in [Mark::Bar, Mark::Box] {
        let d = check(&jit(m.clone(), "continent", &[]), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("dodge")),
            "{m:?} * jitter should be refused toward dodge: {:?}", msgs(&d));
    }

    // A connected path or filled region is one shape, not a cloud of points —
    // refused, not toward an offset (none fits) but with that reason stated.
    for m in [Mark::Line, Mark::Area, Mark::Step, Mark::Ribbon] {
        let d = check(&jit(m.clone(), "gdp", &[]), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("not a")),
            "{m:?} * jitter should be refused as a connected shape: {:?}", msgs(&d));
    }
}

#[test]
fn jitter_needs_a_categorical_band_but_no_split() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // The documented strip plot: categorical x, continuous y — legal, and note
    // it needs *no* color split, unlike dodge/stack (it spreads coincident
    // points, which needs no grouping).
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Jitter)), &data());
    assert!(d.is_empty(), "point * jitter + x(cat) + y(val) should be legal with no split: {:?}", msgs(&d));

    // The horizontal strip — the category on y — is equally legal.
    let d = check(&PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Point).transform(Transform::Jitter)), &data());
    assert!(d.is_empty(), "point * jitter + x(val) + y(cat) should be legal: {:?}", msgs(&d));

    // Both axes continuous: no band to spread within, and jitter must not move a
    // measured value — refused toward opacity, the honest tool.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Jitter)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("opacity")),
        "point * jitter on two continuous axes should be refused toward opacity: {:?}", msgs(&d));
}

#[test]
fn repel_is_text_only_and_refuses_the_rest_toward_the_offset_that_fits() {
    // The fourth offset's mark is `text` alone, because ink is what it moves and
    // a label is the only glyph made of ink. Every other mark is refused toward
    // the offset its own geometry wants, which is the same shape as the other
    // three refusals and the reason the four read as one family (spec §5).
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let rep = |m: Mark, extra: &[Transform]| {
        let mut layer = Layer::new(m);
        for t in extra { layer = layer.transform(t.clone()); }
        PlotSpec::new().data("t").x("continent").y("life").layer(layer.transform(Transform::Repel))
    };

    // The one that is legal: a label crowd on a scatter.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
            .transform(Transform::Repel)), &data());
    assert!(d.is_empty(), "text * repel should be legal: {:?}", msgs(&d));

    // A dot's overlap is its position, so the refusal names jitter.
    let d = check(&rep(Mark::Point, &[]), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("jitter")),
        "point * repel should be refused toward jitter: {:?}", msgs(&d));

    // A width-bearing mark subdivides its slot — the refusal names dodge.
    for m in [Mark::Bar, Mark::Box, Mark::Interval] {
        let d = check(&rep(m.clone(), &[Transform::Range]), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("dodge")),
            "{m:?} * repel should be refused toward dodge: {:?}", msgs(&d));
    }

    // A path or a filled band is one shape rather than a crowd of small ones.
    // `stack` is offered only to a mark that takes it, `area` alone of these:
    // `ribbon` was offered it beside a pair transform and refused it.
    for m in [Mark::Line, Mark::Step, Mark::Area, Mark::Ribbon] {
        let extra: &[Transform] = if m == Mark::Ribbon { &[Transform::Range] } else { &[] };
        let d = check(&rep(m.clone(), extra), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("one shape")),
            "{m:?} * repel should be refused as one shape: {:?}", msgs(&d));
        let offers_stack = d.iter().any(|x| x.message.contains("`stack`"));
        let takes_stack = mark_takes_transform(&m, &Transform::Stack) != TransformLegality::None;
        assert_eq!(offers_stack, takes_stack,
            "{m:?} * repel offers `stack`: {offers_stack}, takes it: {takes_stack}: {:?}", msgs(&d));
        assert!(mark_takes_setting(&m, Setting::Opacity),
            "{m:?} * repel offers `style(opacity = )`, which it does not take");
    }
}

/// The path/region family's position rule, asserted across all four marks at
/// once so it cannot become a per-mark answer: **the domain takes either type,
/// the measure takes only numbers.**
///
/// `x` is the axis the path is read along, and a category is a place to read a
/// value at — the profile plot, and the radar in polar. `y` is the quantity the
/// path traces and the region closes on; a mean of category names is not one.
/// This is why the family's two positions do not share a row where `point`'s and
/// `text`'s do: a glyph's axes are the same kind of thing, a path's are not.
#[test]
fn the_path_family_reads_a_category_on_either_axis_as_its_domain() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    // `ribbon` cannot be bare — its minimum syllable includes a pair transform
    // — and `area` refuses one (it draws a value per x, not a span), so each
    // mark is asked in its own smallest legal form.
    let layer = |m: Mark| match m {
        Mark::Ribbon => Layer::new(Mark::Ribbon).transform(Transform::Range),
        other => Layer::new(other),
    };

    for m in [Mark::Line, Mark::Step, Mark::Area, Mark::Ribbon] {
        assert_eq!(rule_for(&m, &Channel::X).accepts, VarType::Either,
            "{m:?} must take a category on the domain");
        // Either type on `y` too: which axis is the domain is read off the pair
        // (`path_orient`, 2026-10-23), as a bar's slot axis is.
        assert_eq!(rule_for(&m, &Channel::Y).accepts, VarType::Either,
            "{m:?} must take a category on y, as a turned profile");

        // The domain: legal, and legal for the same reason on every one of them.
        let d = check(&PlotSpec::new().data("t").x("continent").y("life")
            .layer(layer(m.clone())), &data());
        assert!(d.is_empty(), "{m:?} + x(category) should be legal: {:?}", msgs(&d));

        // Turned: the category on `y` is the domain and the profile runs down
        // the page, legal for the same reason on every one of them (Law 2).
        let d = check(&PlotSpec::new().data("t").x("gdp").y("continent")
            .layer(layer(m.clone())), &data());
        assert!(!d.iter().any(|x| x.is_fatal()),
            "{m:?} + y(category) should draw, turned: {:?}", msgs(&d));
        assert!(is_path_mark(&m) && path_orient(Some(VarType::Continuous),
            Some(VarType::Discrete)) == Orient::Horizontal);

        // Two categories leave nothing to measure, on every one of them.
        let d = check(&PlotSpec::new().data("t").x("continent").y("continent")
            .layer(layer(m.clone())), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("categorical columns on both axes")),
            "{m:?} with a category on both axes should be refused: {:?}", msgs(&d));
    }

    // And the refusals that make the relaxation safe: a transform that needs a
    // number line still says so on the domain, now that the rule table no
    // longer says it for them (`check_distribution_axis`, spec §12).
    //
    // **`density` is asked with the measure unbound, and that is the point rather
    // than a convenience.** With both positions bound it is the *violin* (spec
    // §5) — the category says which rows each estimate is made from and `y` is
    // what it spreads along — so the sentence this loop used to refuse is now a
    // plot. What is still refused is the category with nothing beside it, which
    // is the case the refusal was always really about: no number line anywhere.
    for (t, atom, measure) in [(Transform::Bin, "count", true),
                               (Transform::Density, "proportion", false),
                               (Transform::Smooth, "mean", true)] {
        let spec = PlotSpec::new().data("t").x("continent");
        let spec = if measure { spec.y("life") } else { spec };
        let d = check(&spec.layer(Layer::new(Mark::Line).transform(t.clone())), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains(atom)),
            "line * {t:?} + x(category) should still be refused toward {atom}: {:?}", msgs(&d));
    }
}

#[test]
fn a_ribbon_needs_a_range_transform_and_otherwise_mirrors_area() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // Its channel row *is* `area`'s — color splits, opacity is set-only, size
    // cannot be set, shape/label are refused. Asserted against `area` directly
    // so the "mirrors area" claim cannot drift as either row changes.
    for c in [Channel::X, Channel::Y, Channel::Z, Channel::Color, Channel::Size,
              Channel::Shape, Channel::Pattern, Channel::Opacity, Channel::Group, Channel::Label, Channel::Play] {
        assert_eq!(rule_for(&Mark::Ribbon, &c).renders, rule_for(&Mark::Area, &c).renders,
            "ribbon and area must agree on {c:?}.renders");
        assert_eq!(rule_for(&Mark::Ribbon, &c).settable, rule_for(&Mark::Area, &c).settable,
            "ribbon and area must agree on {c:?}.settable");
    }

    // But where `area` stands alone (it closes on the baseline 0), a `ribbon`
    // floats between two extents like `interval`, so it needs a range transform —
    // refused with direction without one (its minimum syllable, §6/§7).
    let d = check(&base().layer(Layer::new(Mark::Ribbon)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("range")),
        "a bare ribbon should be refused toward a range transform: {:?}", msgs(&d));

    // With `range` or `confidence` it is the whole legal expression.
    for t in [Transform::Range, Transform::Confidence, Transform::Deviation] {
        let d = about_the_sentence(
            check(&base().layer(Layer::new(Mark::Ribbon).transform(t.clone())), &data()));
        assert!(d.is_empty(), "ribbon * {t:?} + x + y should be legal: {:?}", msgs(&d));
    }

    // And like `area`, a categorical x is *accepted*: a band across categories
    // is the spread profile, the filled counterpart to one `interval` whisker
    // per category. This used to be refused, on the reasoning that a band has
    // no gap to fill between categories — which was true of `area` in exactly
    // the same way, so once `area` took the domain the refusal was `interval`
    // is the tidier chart, enforced as legality. Law 8 puts that judgment back
    // where it belongs, with the reader.
    let cat_x = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Range));
    assert!(check(&cat_x, &data()).is_empty(),
        "a ribbon on a categorical x should be legal, like an area: {:?}",
        msgs(&check(&cat_x, &data())));
}

#[test]
fn bounds_supplies_a_precomputed_pair_for_the_span_marks() {
    let mut data = HashMap::new();
    data.insert("t".to_string(), DataFrame::new()
        .with_float("x",  vec![1.0, 2.0, 3.0])
        .with_float("lo", vec![1.0, 2.0, 3.0])
        .with_float("hi", vec![4.0, 5.0, 6.0]));
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let spec = |m: Mark| PlotSpec::new().data("t").x("x").layer(Layer::new(m).bounds("lo", "hi"));

    // `bounds` is legal on all four band marks (ribbon fills the pair, interval
    // whiskers it, line/step trace its two boundaries) with no `y()` — it
    // synthesizes the extents from the two named columns (like `count`).
    for m in [Mark::Ribbon, Mark::Interval, Mark::Line, Mark::Step] {
        let d = check(&spec(m.clone()), &data);
        assert!(d.is_empty(), "{m:?} * bounds + x should be legal: {:?}", msgs(&d));
    }

    // Any other mark draws no low/high pair, so `bounds` is refused there —
    // toward every mark that does, read off the shared table: the message
    // named four of the five until `zone` was found missing from it.
    let d = check(&spec(Mark::Bar), &data);
    let refusal = d.iter().find(|x| x.kind == DiagnosticKind::Illegal)
        .map(|x| x.message.clone()).unwrap_or_default();
    for m in &ALL_MARKS {
        if mark_takes_transform(m, &Transform::Bounds) != TransformLegality::None {
            assert!(refusal.contains(&format!("`{}`", mark_name(m)))
                || refusal.contains(&format!("/`{}`", mark_name(m)))
                || refusal.contains(&format!("`{}`/", mark_name(m))),
                "the refusal leaves out `{}`: {refusal}", mark_name(m));
        }
    }

    // It reshapes, never computes, so a named column that is not in the data is
    // refused with direction rather than silently drawing nothing.
    let bad = PlotSpec::new().data("t").x("x")
        .layer(Layer::new(Mark::Ribbon).bounds("lo", "nope"));
    assert!(check(&bad, &data).iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("nope")),
        "a missing bounds column should be refused: {:?}", msgs(&check(&bad, &data)));
}

/// **An `interval` takes `bounds(start = , end = )` as a whisker along the other axis**
/// (ruled 2026-12-12), and the sentences with nothing to draw it are refused with direction:
/// half a pair, a category on the slots' axis, no place on the measure axis, and
/// `dodge`. A band mark still refuses the pair, now pointing at `interval` as well.
#[test]
fn an_interval_draws_start_and_end_along_the_other_axis() {
    let mut data = HashMap::new();
    data.insert("t".to_string(), DataFrame::new()
        .with_float("a", vec![1.0, 2.0, 3.0])
        .with_float("b", vec![4.0, 5.0, 6.0])
        .with_float("lo", vec![0.5, 1.5, 2.5])
        .with_float("hi", vec![1.5, 2.5, 3.5])
        .with_str("g", vec!["p".into(), "q".into(), "r".into()]));
    let whisker = |lower: bool, start: bool| {
        let mut l = Layer::new(Mark::Interval).transform(Transform::Bounds);
        l.bounds = Some(crate::ir::BoundsSpec {
            lower: lower.then(|| "lo".into()), upper: lower.then(|| "hi".into()),
            start: start.then(|| "lo".into()), end: start.then(|| "hi".into()),
        });
        l
    };
    let fatal = |spec: &PlotSpec| check(spec, &data).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    let both = PlotSpec::new().data("t").x("a").y("b");
    // The other pair alone, and both pairs, on two numeric axes.
    for (lower, start) in [(false, true), (true, true), (true, false)] {
        let f = fatal(&both.clone().layer(whisker(lower, start)));
        assert!(f.is_empty(), "lower {lower}, start {start}: {f:?}");
    }
    // Half a pair names the half.
    let mut half = whisker(false, false);
    half.bounds = Some(crate::ir::BoundsSpec { start: Some("lo".into()), ..Default::default() });
    let f = fatal(&both.clone().layer(half));
    assert!(f.len() == 1 && f[0].contains("was given `start` but not the other half"), "{f:?}");
    // A category on the slots' axis has no numbers between its slots.
    // Its fix names the sentence's own columns: the first pair when there is one,
    // else the second written first.
    let f = fatal(&PlotSpec::new().data("t").x("g").y("b").layer(whisker(false, true)));
    assert!(f.len() == 1 && f[0].contains("`x(g)` holds categories")
        && f[0].contains("Write the pair first, `bounds(lo, hi)`, for a whisker along `y`"), "{f:?}");
    let f = fatal(&PlotSpec::new().data("t").x("g").y("b").layer(whisker(true, true)));
    assert!(f.len() == 1 && f[0].contains("Leave out `start` and `end`: `bounds(lo, hi)` draws a \
        whisker along `y` at each category of `g`"), "{f:?}");
    // No place on the measure axis, read off the plot's orientation each way.
    let f = fatal(&PlotSpec::new().data("t").x("a").layer(whisker(false, true)));
    assert!(f.len() == 1 && f[0].contains("whisker along `x`, at each row's place on `y`, and \
        this layer has no `y`"), "{f:?}");
    let f = fatal(&PlotSpec::new().data("t").y("b").layer(whisker(false, true)));
    assert!(f.len() == 1 && f[0].contains("this layer has no `x`")
        && f[0].contains("`bounds(lo, hi)`, for a whisker along `x`"), "{f:?}");
    // `dodge` would move a whisker along `x` to a place no row holds.
    let f = fatal(&both.clone()
        .layer(whisker(true, true).transform(Transform::Dodge).encode(Channel::Color, "g")));
    assert!(f.iter().any(|m| m.contains("`dodge` sets whiskers side by side")), "{f:?}");
    // A band mark still has no extent on the other axis.
    let mut band = Layer::new(Mark::Ribbon).transform(Transform::Bounds);
    band.bounds = whisker(true, true).bounds;
    let f = fatal(&both.clone().layer(band));
    assert!(f.iter().any(|m| m.contains("use `zone` to shade a rectangle, or use `interval` \
        for whiskers along the other axis")), "{f:?}");
    // In the cube a whisker's span is computed, never named.
    let f = fatal(&both.clone().z("b").layer(whisker(true, true)));
    assert!(f.iter().any(|m| m.contains("`interval * bounds` in the cube")), "{f:?}");
}

/// A bare `interval` or `ribbon` is told to add a pair transform, and both of the
/// sentences it is shown must pass `check()` themselves. The `bounds` form once
/// left out `x()`, so the fix the message offered was refused in turn.
#[test]
fn a_bare_span_mark_suggests_only_sentences_the_engine_accepts() {
    let mut data = HashMap::new();
    // Two rows to each `t` and `group`, so `range` has a low and a high to span.
    data.insert("t".to_string(), DataFrame::new()
        .with_str("group", vec!["a".into(), "a".into(), "b".into(), "b".into()])
        .with_float("t",     vec![1.0, 1.0, 2.0, 2.0])
        .with_float("value", vec![2.0, 3.0, 4.0, 5.0])
        .with_float("lo",    vec![1.0, 2.0, 3.0, 4.0])
        .with_float("hi",    vec![4.0, 5.0, 6.0, 7.0]));
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    // The offers write placeholders (2026-12-21): `x(group)` read as a column the
    // reader's table does not have.
    for (m, x, slot) in [(Mark::Interval, "group", "<category>"), (Mark::Ribbon, "t", "<a>")] {
        let name = mark_name(&m);
        let bare = PlotSpec::new().data("t").x(x).y("value").layer(Layer::new(m.clone()));
        let d = check(&bare, &data);
        let refusal = d.iter().find(|x| x.message.contains("nothing here produces"))
            .map(|x| x.message.clone())
            .unwrap_or_else(|| panic!("a bare `{name}` should be refused: {:?}", msgs(&d)));
        let range = format!("`{name} * range + x({slot}) + y(<measure>)`");
        let bounds = format!("`{name} * bounds(<low>, <high>) + x({slot})`");
        assert!(refusal.contains(&range) && refusal.contains(&bounds),
            "the refusal should offer {range} and {bounds}: {refusal}");

        let ranged = PlotSpec::new().data("t").x(x).y("value")
            .layer(Layer::new(m.clone()).transform(Transform::Range));
        let bounded = PlotSpec::new().data("t").x(x)
            .layer(Layer::new(m.clone()).bounds("lo", "hi"));
        for (sentence, spec) in [(&range, ranged), (&bounds, bounded)] {
            let d = check(&spec, &data);
            assert!(!d.iter().any(|x| x.kind == DiagnosticKind::Illegal),
                "{sentence} is offered as the fix but refused: {:?}", msgs(&d));
        }
    }
}

/// `bin`/`density`/`smooth` describe a spread *along* an axis, so the axis they
/// read must carry a number — and the refusal must be **fatal**, which is the
/// whole point of this test. The three used to warn from `transform.rs` and then
/// hand the renderer something anyway: `bin`/`density` an empty frame (an empty
/// panel with fabricated 0..1 axes), `smooth` its input unchanged (the raw
/// scatter drawn as if it were the fit). `writing.qmd` documented the `bin` case
/// as a refusal for several sessions while it quietly drew that empty panel.
#[test]
fn a_distributional_transform_needs_a_numeric_axis_and_refuses_fatally() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // Each of the three is refused on a categorical key axis, fatally, and points
    // at the atom that *does* answer the categorical question. With `life` on `y`,
    // a `bar * density` is the violin's sentence, so it points at the mark that
    // draws one; with no number at all it points at `proportion`, below.
    for (t, mark, toward) in [
        (Transform::Bin, Mark::Bar, "count"),
        (Transform::Density, Mark::Bar, "ribbon * density"),
        (Transform::Smooth, Mark::Point, "mean"),
    ] {
        let spec = PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(mark.clone()).transform(t.clone()));
        let d = check(&spec, &data());
        assert!(
            d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("continent")
                && x.message.contains(toward)),
            "{mark:?} * {t:?} on a categorical x must be Illegal and point at `{toward}`: {:?}",
            msgs(&d)
        );
    }
    // A category and no number: there is no number line anywhere, and the share of
    // rows in each category is the question a category answers.
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Density)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("no number line") && x.message.contains("bar * proportion")),
        "`bar * density + x(continent)` must be Illegal and point at `proportion`: {:?}", msgs(&d));

    // The same three on a numeric axis stay legal — the refusal must not have
    // swallowed the histogram, the density curve or the LOESS fit.
    // `bin` and `density` bind no `y`: they draw their own number there, and a
    // column named on it would be refused as read by nothing.
    for (t, mark, y) in [
        (Transform::Bin, Mark::Bar, None),
        (Transform::Density, Mark::Area, None),
        (Transform::Smooth, Mark::Point, Some("life")),
    ] {
        let spec = PlotSpec::new().data("t").x("gdp");
        let spec = match y { Some(y) => spec.y(y), None => spec };
        let d = check(&spec.layer(Layer::new(mark.clone()).transform(t.clone())), &data());
        assert!(d.is_empty(), "{mark:?} * {t:?} on numeric axes must stay legal: {:?}", msgs(&d));
    }

    // Which axis is read is *relational*, not fixed to x: a horizontal bar cuts
    // `y`, so a categorical y is refused there — and a categorical *x* is not,
    // because on a horizontal bar x is the measure the transform writes.
    let horiz = |axis_cat: bool| {
        let s = PlotSpec::new().data("t");
        let s = if axis_cat { s.y("continent") } else { s.y("life") };
        s.layer(Layer::new(Mark::Bar).transform(Transform::Bin))
    };
    let d = check(&horiz(true), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("y(continent)")),
        "a horizontal `bar * bin` must refuse a categorical y, naming it: {:?}", msgs(&d));
    let d = check(&horiz(false), &data());
    assert!(d.is_empty(), "`bar * bin + y(life)` is the histogram on its side: {:?}", msgs(&d));

    // `smooth` fits y against x, so it needs *both* axes numeric — a categorical
    // y is refused even when x is fine. This is what makes it not just "check x".
    let d = check(&PlotSpec::new().data("t").x("gdp").y("continent")
        .layer(Layer::new(Mark::Point).transform(Transform::Smooth)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("y(continent)")),
        "`smooth` must refuse a categorical y as well as a categorical x: {:?}", msgs(&d));
}

// The Mark × Transform grid (spec §5): `mark_takes_transform` is the one source
// the generated grid reads. These pin it to the engine so the grid can never
// promise a combination the engine refuses, nor hide one it allows — the
// transform analog of `settings_grid_agrees_with_the_style_checks`.

#[test]
fn transform_grid_agrees_with_the_dedicated_checks() {
    // The four transforms with a dedicated mark-check now read `mark_takes_transform`
    // for the mark half, so they agree by construction; calling each in isolation —
    // with its *secondary* condition satisfied (a split for dodge/stack, a
    // categorical axis for jitter, existing columns for bounds) — proves the
    // consultation is wired and stays wired.
    let df = DataFrame::new()
        .with_float("gdp", vec![1.0, 2.0, 3.0])
        .with_float("life", vec![4.0, 5.0, 6.0])
        .with_float("lo", vec![1.0, 2.0, 3.0])
        .with_float("hi", vec![4.0, 5.0, 6.0])
        .with_str("continent", vec!["Asia".into(), "Europe".into(), "Africa".into()]);
    let cat_x = PlotSpec::new().data("t").x("continent").y("life");

    for m in &ALL_MARKS {
        if !is_drawable(m) {
            continue; // path/surface are refused before any transform check runs
        }
        let split = |t: Transform| {
            Layer::new(m.clone()).transform(t).encode(Channel::Color, "continent")
        };
        let expect = |t: Transform| mark_takes_transform(m, &t) != TransformLegality::None;

        let mut out = Vec::new();
        check_dodge(&mut out, &cat_x, None, &split(Transform::Dodge), None);
        assert_eq!(out.is_empty(), expect(Transform::Dodge), "{m:?} dodge: {out:?}");

        // `stack`'s secondary condition is not the same sentence for every mark,
        // because what a mark piles differs: bar/area pile a split's measured
        // heights, `point` piles the rows a tally counted (spec §5). Each gets
        // its own satisfied form, or the point row would fail here for the
        // secondary condition while the grid is asking about the mark.
        let mut out = Vec::new();
        let stack_layer = match m {
            Mark::Point => split(Transform::Stack).transform(Transform::Count),
            _ => split(Transform::Stack),
        };
        check_stack(&mut out, &cat_x, None, &stack_layer, None);
        assert_eq!(out.is_empty(), expect(Transform::Stack), "{m:?} stack: {out:?}");

        let mut out = Vec::new();
        let jl = Layer::new(m.clone()).transform(Transform::Jitter);
        check_jitter(&mut out, &cat_x, &df, &jl, None);
        assert_eq!(out.is_empty(), expect(Transform::Jitter), "{m:?} jitter: {out:?}");

        let mut out = Vec::new();
        check_bounds(&mut out, &df, &Layer::new(m.clone()).bounds("lo", "hi"));
        assert_eq!(out.is_empty(), expect(Transform::Bounds), "{m:?} bounds: {out:?}");
    }
}

#[test]
fn transform_statistics_and_pairs_match_the_engine_off_their_marks() {
    // The value statistics and `range`/`confidence` are *not* routed through the
    // table (their refusals are emergent — `check_span_needs_range`, `check_box`,
    // the `label` requirement — plus the new gap-closing `check_pair_transform_marks`).
    // So a representative full `check()` validates the grid against the engine
    // non-circularly: a continuous x/y that every locus mark accepts, one value
    // statistic and one pair transform, across every drawable mark.
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    for m in &ALL_MARKS {
        if !is_drawable(m) {
            continue;
        }
        for t in [Transform::Mean, Transform::Range] {
            // Each mark gets a spec it could actually draw, the way the `stack`
            // row above gives `point` its own satisfied form — otherwise this
            // asks about the *positions* while the grid is answering about the
            // mark. A `zone` measures by color over a pair of categorical
            // slots, so that is what a `zone * mean` has to be handed (spec §5);
            // every other mark reads a continuous x/y.
            let spec = match m {
                Mark::Zone => PlotSpec::new().data("t").x("continent").y("region")
                    .layer(Layer::new(m.clone()).transform(t.clone())
                        .encode(Channel::Color, "life")),
                // A surface has no flat form *and* no single-transform form: it
                // measures with `z`, so a reduction needs cells to reduce into, and
                // only `bin` cuts a surface any (spec §15). So the spec it "could
                // actually draw" is the terraced sheet — the same accommodation the
                // `zone` above gets for needing two categorical slots. `bin` rides
                // along for `range` too, where it changes nothing: that refusal is
                // the pair transform's, and the grid still says `None`.
                Mark::Surface => PlotSpec::new().data("t").x("gdp").y("life").z("value")
                    .layer(Layer::new(m.clone())
                        .transform(Transform::Bin).transform(t.clone())),
                // A text prints its label, and the one a summary's rows hold is
                // the column it reduced: `text * mean + label(life)`.
                Mark::Text => PlotSpec::new().data("t").x("continent").y("life")
                    .layer(Layer::new(m.clone()).transform(t.clone())
                        .encode(Channel::Label, "life")),
                // A rule marks one value, so two numbers leave it no axis to mark;
                // beside a category it spans the slot (`rule_slot`).
                Mark::Rule => PlotSpec::new().data("t").x("continent").y("life")
                    .layer(Layer::new(m.clone()).transform(t.clone())),
                _ => PlotSpec::new().data("t").x("gdp").y("life")
                    .layer(Layer::new(m.clone()).transform(t.clone())),
            };
            // A ribbon of one-row bands is refused for its data (it would draw
            // nothing, since 2026-10-13), and `data()` gives each `gdp` one row, so
            // the ribbon is handed a table with several rows a value: the question
            // here is the mark and the transform, not the rows.
            let rows = if *m == Mark::Ribbon { two_per_continent() } else { data() };
            let refused = fatal(&check(&spec, &rows));
            let table_none = mark_takes_transform(m, &t) == TransformLegality::None;
            assert_eq!(
                refused, table_none,
                "{m:?} * {}: engine refuses={refused}, grid says none={table_none}: {:?}",
                transform_name(&t),
                check(&spec, &rows).iter().map(|x| x.message.clone()).collect::<Vec<_>>(),
            );
        }
    }
}

#[test]
fn a_pair_transform_is_refused_on_a_locus_mark_toward_the_span_mark() {
    // The Law-1 gap the grid surfaced: `range`/`confidence` draw a span, so on a
    // mark that draws one value per x they are refused — `point`/`bar` toward the
    // whisker/band marks, `area` toward `ribbon` (its filled twin). Previously
    // these rendered nonsense (two bars per group) with no word.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    for m in [Mark::Point, Mark::Bar] {
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(m.clone()).transform(Transform::Range)), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && (x.message.contains("interval") || x.message.contains("ribbon"))),
            "{m:?} * range should point at the span marks: {:?}", msgs(&d));
    }
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Area).transform(Transform::Confidence)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("ribbon")),
        "area * confidence should point at ribbon: {:?}", msgs(&d));
}

/// **The published chain grid says `—` for exactly the pairs the engine refuses.**
///
/// The book generates its Transform × Transform grid from `chain_cells`, and a
/// generated grid is only trustworthy while what it is generated *from* is the
/// same thing the caller meets. It was not, for a few hours on 2026-07-31: the
/// cells came from `job_conflict` alone, so the grid marked `proportion * smooth`
/// legal while `check_share_composition` refused it — the same over-promise a
/// hand-written legend once put on the Mark × Space column, arriving through the
/// generator instead.
///
/// Two rules reach a pair, so the grid has to read both. This walks every ordered
/// pair against `check` itself rather than against either predicate, which is what
/// makes it catch a *third* rule if one is ever added in a third place.
#[test]
fn the_published_chain_grid_matches_what_the_engine_refuses() {
    let mtx = rules_matrix();
    // `data()` with a low and a high, so `bounds` has its columns.
    let mut banded = data();
    let t = banded.remove("t").unwrap()
        .with_float("lo", vec![3.0, 4.0, 5.0]).with_float("hi", vec![5.0, 6.0, 7.0]);
    banded.insert("t".to_string(), t);
    // A mark that takes as much as possible, so a pair is judged on the pair
    // rather than on the mark: `bar` takes 12 of the 17, `line` the pair
    // transforms `bar` does not. Between them they cover every transform that
    // composes at all.
    for (mark, x, y) in [(Mark::Bar, "continent", "life"), (Mark::Line, "gdp", "life")] {
        for cell in &mtx.chain_cells {
            let (Some(a), Some(b)) = (
                USER_TRANSFORMS.iter().find(|t| transform_name(t) == cell.a),
                USER_TRANSFORMS.iter().find(|t| transform_name(t) == cell.b),
            ) else { continue };
            // Only pairs this mark actually takes can say anything about the pair.
            if mark_takes_transform(&mark, a) == TransformLegality::None
                || mark_takes_transform(&mark, b) == TransformLegality::None { continue }
            // The two transforms and nothing else: `bounds` gets its columns only when
            // it is one of the pair. Until 2026-10-13 every layer carried a third,
            // `bounds`, so a refusal here could have been about that.
            let mut layer = Layer::new(mark.clone()).transform(a.clone()).transform(b.clone());
            if [a, b].contains(&&Transform::Bounds) {
                layer.bounds = Some(crate::ir::BoundsSpec {
                    lower: Some("lo".into()), upper: Some("hi".into()), ..Default::default()
                });
            }
            let d = check(&PlotSpec::new().data("t").x(x).y(y).layer(layer), &banded);
            // Refused *as this pair*: the sentence a refusal opens with names both, and
            // it gives one of the pair reasons (a job done twice, a share or a total of
            // what is not one number, an offset with nothing to move), not a column the
            // table lacks or an axis the pair cannot sit on.
            const PAIR_REASONS: [&str; 10] = ["twice", "takes none", "a share of a span",
                "nothing to normalize", "no total to divide by", "would add up",
                "two scales at once", "do not line up", "nothing to measure in them",
                "no one height"];
            let names_pair = |m: &str| {
                let head = m.split('`').nth(1).unwrap_or("");
                let toks: Vec<&str> = head.split(" * ")
                    .map(|t| t.split('(').next().unwrap_or(t).trim()).collect();
                toks.contains(&cell.a) && toks.contains(&cell.b)
                    && PAIR_REASONS.iter().any(|r| m.contains(r))
            };
            let as_pair = d.iter().any(|x| x.kind == DiagnosticKind::Illegal && names_pair(&x.message));
            if !cell.legal {
                assert!(as_pair,
                    "the grid says `{} * {}` is refused, and the engine did not refuse the pair: {:?}",
                    cell.a, cell.b, d.iter().map(|x| &x.message).collect::<Vec<_>>());
            }
            // And the other direction, which this test did not ask until 2026-10-13:
            // a pair the grid shows composing is never refused *as a pair*. The grid
            // showed `deviation * proportion` composing while every mark refused it,
            // because the two read different lists of the span transforms.
            if cell.legal {
                assert!(!as_pair,
                    "the grid says `{} * {}` composes, and the engine refused the pair: {:?}",
                    cell.a, cell.b, d.iter().map(|x| &x.message).collect::<Vec<_>>());
            }
        }
    }
    // And the reasons the grid can give are the rules that exist: a job filled
    // twice, a share of what is not one number, a total of what is not one.
    for cell in &mtx.chain_cells {
        if let Some(j) = cell.job {
            assert!(["extent", "measure", "scale", "position", "share", "total", "collision", "pile", "band", "floor"]
                .contains(&j),
                "`{} * {}` reports an unknown reason `{j}`", cell.a, cell.b);
        }
    }
}

#[test]
fn the_chain_walk_fixes_hold() {
    // Found walking the chain grid (2026-10-13). Each is a pair that drew something
    // other than it said, or a refusal that sent the reader the wrong way.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let illegal = |d: &[Diagnostic]| d.iter().filter(|x| x.kind == DiagnosticKind::Illegal)
        .map(|x| x.message.clone()).collect::<Vec<_>>();
    let mtx = rules_matrix();
    let cell = |a: &str, b: &str| mtx.chain_cells.iter().find(|c| c.a == a && c.b == b).unwrap();

    // The grid reads the engine's list of span transforms.
    assert!(!cell("deviation", "proportion").legal && cell("deviation", "proportion").job == Some("share"));
    // An estimate gives an offset nothing to move, in the grid and in the engine.
    for e in ["density", "smooth", "smooth_band"] {
        for o in ["stack", "dodge"] {
            assert_eq!(cell(e, o).job, Some("collision"), "{e} * {o}");
        }
    }
    let d = check(&PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Area)
        .transform(Transform::Density).transform(Transform::Stack)
        .encode(Channel::Color, "continent")), &two_per_continent());
    assert!(illegal(&d).iter().any(|m| m.contains("do not line up")), "{:?}", msgs(&d));

    // `bin` gives its tally only to a transform that reduces a column.
    assert!(!cell("bin", "bounds").legal && cell("bin", "mean").legal && cell("bin", "range").legal);
    let mut banded = HashMap::new();
    banded.insert("b".to_string(), DataFrame::new()
        .with_float("s", vec![1.0, 2.0, 3.0, 4.0])
        .with_float("lo", vec![0.0, 1.0, 2.0, 3.0])
        .with_float("hi", vec![2.0, 3.0, 4.0, 5.0]));
    let d = check(&PlotSpec::new().data("b").x("s")
        .layer(Layer::new(Mark::Line).transform(Transform::Bin).transform(Transform::Bounds)
            .bounds("lo", "hi")), &banded);
    assert!(illegal(&d).iter().any(|m| m.contains("`bounds` has nothing to measure in them")),
        "{:?}", msgs(&d));

    // A whole-picture layout is the one refusal: no `stack` asked for shares that was
    // never written, and no request for a split or a count that would only meet it.
    let mut flows = HashMap::new();
    flows.insert("f".to_string(), DataFrame::new()
        .with_str("c", vec!["1st".into(), "2nd".into()])
        .with_str("s", vec!["F".into(), "M".into()])
        .with_float("n", vec![3.0, 4.0]));
    for t in [Transform::Cumulative, Transform::Dodge] {
        let d = check(&PlotSpec::new().data("f")
            .layer(Layer::new(Mark::Text).flow(&["c", "s"]).transform(t.clone())
                .encode(Channel::Label, "name")), &flows);
        let ill = illegal(&d);
        assert!(ill.iter().any(|m| m.contains("gives `flow` a second transform")), "{t:?}: {ill:?}");
        assert!(!ill.iter().any(|m| m.contains("asked for shares") || m.contains("no groups")),
            "{t:?}: one refusal for one mistake: {ill:?}");
    }

    // `jitter` needs a category band, and an axis `bin` writes is a number, so no
    // sentence draws the pair and the grid says so.
    for t in ["bin", "density", "smooth", "smooth_band"] {
        assert_eq!(cell(t, "jitter").job, Some("band"), "{t} * jitter");
    }
    let d = check(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Point).transform(Transform::Bin).transform(Transform::Jitter)), &data());
    assert!(illegal(&d).iter().any(|m| m.contains("neither axis is categorical")), "{:?}", msgs(&d));
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Point).transform(Transform::Count).transform(Transform::Jitter)), &data());
    assert!(illegal(&d).is_empty(), "a counted category keeps its band: {:?}", msgs(&d));
}

#[test]
fn transforms_matrix_covers_every_transform_and_mark() {
    // The `transforms` block of the dump the grid is generated from.
    let mtx = rules_matrix();
    assert_eq!(mtx.transforms.len(), USER_TRANSFORMS.len());
    assert_eq!(mtx.transform_cells.len(), USER_TRANSFORMS.len() * ALL_MARKS.len());
    let tc = |t: &str, m: &str| {
        mtx.transform_cells.iter().find(|c| c.transform == t && c.mark == m).unwrap().state
    };
    let cls = |t: &str| mtx.transforms.iter().find(|i| i.name == t).unwrap().class;
    // The three classes are labeled so the book can group the columns.
    assert_eq!(cls("bin"), "statistic");
    assert_eq!(cls("range"), "pair");
    assert_eq!(cls("dodge"), "collision");
    // Corners: a value statistic on a locus mark vs a span mark; the pair
    // transform required on interval/ribbon, optional on line, and the closed gap
    // on bar; and the collision trio's partition — which divides by geometry *and
    // axis*, so `point` appears under all three: `stack` for the dot plot's
    // measure axis, `jitter` for the strip plot's categorical one, and `dodge`
    // for the beeswarm's, the least distance that clears the others.
    assert_eq!(tc("bin", "bar"), "combines");
    assert_eq!(tc("bin", "interval"), "none");
    assert_eq!(tc("range", "interval"), "required");
    assert_eq!(tc("range", "ribbon"), "required");
    assert_eq!(tc("range", "line"), "combines");
    assert_eq!(tc("range", "bar"), "none");
    assert_eq!(tc("dodge", "bar"), "combines");
    assert_eq!(tc("dodge", "point"), "combines");
    assert_eq!(tc("stack", "area"), "combines");
    assert_eq!(tc("stack", "point"), "combines");
    assert_eq!(tc("stack", "box"), "none");
    assert_eq!(tc("jitter", "point"), "combines");
    assert_eq!(tc("jitter", "bar"), "none");
}

// The Mark × Space grid — the fourth face of the orthogonality matrix. Same
// two guards its three siblings have: the dump covers every pair, and the
// table the grid prints is the one the refusals enforce.

#[test]
fn spaces_matrix_covers_every_space_and_mark() {
    let mtx = rules_matrix();
    assert_eq!(mtx.spaces.len(), ALL_SPACES.len());
    assert_eq!(mtx.space_cells.len(), ALL_SPACES.len() * ALL_MARKS.len());
    let sc = |s: &str, m: &str| {
        mtx.space_cells.iter().find(|c| c.space == s && c.mark == m).unwrap().drawn
    };
    // Corners the book's glyph mapping relies on: every drawable mark in the
    // plane; only the scatter in space; the two designed-but-unbuilt spaces
    // empty throughout.
    assert!(sc("flat", "bar") && sc("flat", "box") && sc("flat", "ribbon"));
    assert!(!sc("flat", "surface"), "a sheet has no reading in the plane");
    assert!(sc("space", "point"));
    assert!(!sc("space", "line"));
    // `path` bends with the rest — its segments are strokes between placed
    // vertices, which is `line`'s geometry, so the spiral needs no arc work.
    assert!(sc("flat", "path") && sc("polar", "path"));
    // **Polar's column has exactly one blank, and it is not a polar gap.**
    // Every mark that draws flat draws bent, since 2026-07-26; `surface` is
    // absent from both for one reason, its minimum syllable including the cube.
    // Written as the whole column rather than as a list of corners, because a
    // list is what went stale twice while `path` and then `rule` learned to
    // bend — the same hand-written-list drift `check_polar`'s message fixed.
    for m in &ALL_MARKS {
        assert_eq!(
            sc("polar", mark_name(m)),
            sc("flat", mark_name(m)),
            "{m:?}: the plane and the circle must agree about which marks draw"
        );
    }
    // **The globe column, stated whole and by name: `map`'s five and two
    // more.** The sphere spends both positions on the place, so the marks
    // that place something stand on both — and the sphere alone has a
    // direction to spare, the radius, so `bar` stands here and not on the
    // flattening, and so does `surface` as raised bands (ruled 2026-12-06).
    // Exactly those two cells may separate the two columns; any other drift is
    // this assertion failing.
    for m in &ALL_MARKS {
        let drawn = matches!(m,
            Mark::Point | Mark::Text | Mark::Path | Mark::Rule | Mark::Zone | Mark::Bar
                | Mark::Surface);
        assert_eq!(sc("globe", mark_name(m)), drawn,
            "{m:?}: the globe column and the renderer disagree");
        let expect_match = !matches!(m, Mark::Bar | Mark::Surface);
        assert_eq!(sc("globe", mark_name(m)) == sc("map", mark_name(m)), expect_match,
            "{m:?}: the sphere and its flattening may differ only where the radius is");
    }
    // **The map column, stated whole.** A map is a map of the plane, so it has
    // a coordinate for everything — but longitude and latitude spend *both*
    // axes, so a mark needing one to measure along has none left. What draws is
    // what a position places and nothing else: a place, a route through places,
    // a name at a place, and the rule that spans the axis it does not name,
    // which is how the graticule is a mark rather than furniture.
    //
    // Restating the list here is the point rather than a duplication. This
    // assertion is what makes the column change on purpose — it is the one that
    // failed when `map` gained its first four marks, which is exactly the job a
    // hand-written list should do when the generated grid moves under it.
    //
    // `zone` joined them on 2026-08-01 and is the **choropleth**. It is the one
    // mark here that a position does not place: its sides come from a boundary,
    // which is the fifth extent description this mark reads and the first that
    // arrives as many rows per shape.
    for m in &ALL_MARKS {
        let draws = matches!(
            m,
            Mark::Point | Mark::Path | Mark::Text | Mark::Rule | Mark::Zone
        );
        assert_eq!(sc("map", mark_name(m)), draws,
            "{m:?}: a map draws what a position places, plus the region a \
             boundary bounds — and nothing that measures along an axis it \
             does not have");
    }
}

/// **A blank `z` cell is one of three different things**, and until 2026-07-26
/// every one of them said "not drawn yet" — including the four the spec had
/// argued *against* since M8a. A message that promises a decided refusal is
/// coming is the same defect as a book chunk claiming a refusal that stopped
/// happening, one layer down.
#[test]
fn a_blank_z_cell_says_which_of_three_things_it_is() {
    // Decided: the path/region family reads a domain, and a cube has no left to
    // right. `Illegal`, and the direction is `path` — `line` with the sort removed.
    for m in [Mark::Line, Mark::Step, Mark::Area, Mark::Ribbon] {
        assert_eq!(z_refusal_kind(&m), DiagnosticKind::Illegal, "{m:?} is a ruling, not a gap");
        let msg = z_refusal(&m, "h");
        assert!(msg.contains("no left to right"), "{m:?}: {msg}");
        assert!(msg.contains("`path`"), "{m:?} must point at the mark that does draw: {msg}");
        assert!(!msg.contains("not drawn yet") && !msg.contains("does not draw it yet"),
            "{m:?} is refused by the grammar, so it must not promise a renderer: {msg}");
    }
    // Blocked on occlusion: both are marks whose 3-D form has no footprint, so
    // painter's order cannot place them. `Unsupported` — owed, not refused.
    for m in [Mark::Rule, Mark::Zone] {
        assert_eq!(z_refusal_kind(&m), DiagnosticKind::Unsupported);
        let msg = z_refusal(&m, "h");
        assert!(msg.contains("footprint"), "{m:?} must name why it cannot be sorted: {msg}");
        // The blocker is named in plain words rather than as "occlusion", which is
        // rendering jargon this audience does not have (book law 8), and it no longer
        // cites a milestone id a reader cannot look up. Assert the meaning, not the term.
        assert!(msg.contains("what hides what"), "{m:?} must name the blocker: {msg}");
        assert!(!msg.contains("occlusion") && !msg.contains("M8a"),
            "{m:?}: a refusal a user reads must not use rendering jargon or an internal \
             milestone id: {msg}");
    }
    // And the marks that draw take no message at all.
    for m in [Mark::Point, Mark::Bar, Mark::Path, Mark::Surface, Mark::Box, Mark::Interval] {
        assert!(rule_for(&m, &Channel::Z).renders.is_some(), "{m:?} should draw in the cube");
    }
}

/// **The three slot marks stand or fall together**, which is what `is_slot_mark`
/// asserts and what `slot_orient` has said in prose since orientation was
/// decided: a bar's length, a whisker's span and a box's summary are the same
/// question asked of the same pair of axes. A cube that took one and not the
/// others would be the Law-1 gap the family exists to prevent.
#[test]
fn the_three_slot_marks_all_stand_in_the_cube() {
    for m in ALL_MARKS.iter().filter(|m| is_slot_mark(m)) {
        assert!(mark_draws_in_space(m, SpaceKind::Space),
            "{m:?} is a slot mark and must stand on the cube's floor");
        // And the dimensionality rule must agree, or `check_slot_shape` would
        // still demand a measured axis on a floor of two categories.
        assert!(cuts_both_positions(m, SpaceKind::Space),
            "{m:?} must cut the floor in the cube");
        assert_eq!(measure_channel(m, SpaceKind::Space), Some(Channel::Z),
            "{m:?} measures along `z` in the cube");
    }
}

/// **A pair is a reduction too.** `reads_two_dimensions` asked only about the
/// five single-value statistics, so a whisker in the cube fell through to the
/// one-key branch and drew one per *row* rather than one per cell.
#[test]
fn a_pair_transform_is_a_two_dimensional_reading_in_the_cube() {
    for t in [Transform::Range, Transform::Confidence, Transform::Deviation, Transform::Box] {
        assert!(crate::transform::pairs_a_column(&[t.clone()]), "{t:?} pairs a column");
        assert!(reads_two_dimensions(&Mark::Interval, &[t.clone()], SpaceKind::Space),
            "{t:?} on a whisker in the cube must group by the floor");
        // Flat, the same sequence is a *one*-dimensional reading — the whole
        // point of the subtraction is that the space decides, not the transform.
        assert!(!reads_two_dimensions(&Mark::Interval, &[t.clone()], SpaceKind::Flat),
            "{t:?} on a flat whisker groups by its slot, not by a pair");
    }
    // `bounds` names columns that already hold the pair, so there is nothing for
    // a cell to reduce and it is not one of them.
    assert!(!crate::transform::pairs_a_column(&[Transform::Bounds]));
}

/// **A hexagonal mesh has no polar reading** — `bin(tiling = )`'s third
/// refusal, and the one that arrived with the space rather than with the
/// tiling. The first two are a one-dimensional bin and a categorical axis;
/// this is the third way a plane can fail to be there. `rect` must survive,
/// because a rectangle bent is the sector the mark draws.
#[test]
fn a_hexagonal_mesh_has_no_polar_reading_and_a_rectangular_one_does() {
    let polar_bin = |tiling: &str| {
        let mut out = Vec::new();
        let mut layer = Layer::new(Mark::Zone).transform(Transform::Bin);
        layer.bin = Some(crate::ir::BinSpec { tiling: Some(tiling.into()), ..Default::default() });
        let spec = PlotSpec::new().data("t").x("a").y("b")
            .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
            .layer(layer);
        check_polar(&mut out, &spec);
        out
    };
    let hex = polar_bin("hex");
    assert_eq!(hex.len(), 1, "a hex mesh in polar must be refused exactly once");
    assert_eq!(hex[0].kind, DiagnosticKind::Illegal);
    // Direction, never a bare refusal (§12): it must name the tiling that does
    // bend and the other way out.
    assert!(hex[0].message.contains("rect"), "no direction: {}", hex[0].message);
    assert!(hex[0].message.contains("drop `polar()`"), "no second way out: {}", hex[0].message);
    assert!(polar_bin("rect").is_empty(), "a rectangle bent is a sector, which draws");
}

// -- the violin: the slot reading of `density` (spec §5) -------------------

/// `x(continent) + y(life)` — a category and a number, which is the whole
/// condition. Both marks that draw the reading, upright and lying down.
#[test]
fn a_violin_is_legal_on_both_marks_and_both_ways_round() {
    for mark in [Mark::Ribbon, Mark::Area] {
        let upright = PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(mark.clone()).transform(Transform::Density));
        let d = check(&upright, &data());
        assert!(d.is_empty(), "{mark:?} * density + x(cat) + y(num): {:?}", msgs(&d));

        // Sideways, with the category on `y` — the form with room for long
        // names. The static rule table says `y` on these marks is the measure,
        // and it is right in every other reading; the violin reads its
        // orientation off the bindings the way `bar`/`box`/`interval` do (§6),
        // which is why there is still no `flip` atom.
        let sideways = PlotSpec::new().data("t").x("life").y("continent")
            .layer(Layer::new(mark.clone()).transform(Transform::Density));
        let d = check(&sideways, &data());
        assert!(d.is_empty(), "{mark:?} * density + x(num) + y(cat): {:?}", msgs(&d));
    }
}

/// The reading is selected by the *types*, so the curve must still be refused on
/// a `ribbon` — with direction toward the binding that would make it a violin,
/// not toward `range`.
#[test]
fn a_ribbon_density_curve_is_refused_toward_the_violin() {
    let curve = PlotSpec::new().data("t").x("life")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Density));
    let d = check(&curve, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("violin")),
        "a ribbon density curve should point at the violin: {:?}", msgs(&d));
}

/// **A refusal offers no sentence that another refusal of the same mistake
/// refuses** (ruled 2026-12-16), found by drawing every mark with every transform,
/// flat and in the cube, and following each offer. Four messages offered one: a
/// fit in the cube sent `interval`, `box`, `path` and `zone` to `<mark> * mean`,
/// which only a `point` and a `bar` draw there; a running total sent flat kept its
/// `* floor`; a density on `y` alone moved the column to `x` on a mark that takes
/// no density or draws it only as a violin; and a flat surface was sent to the cube
/// with a transform it does not take or a category on an axis, `surface * floor +
/// … + space()` being offered itself.
#[test]
fn an_offer_does_not_carry_a_mistake_another_refusal_names() {
    let d = data();
    let said = |s: &PlotSpec| check(s, &d).into_iter().filter(|m| m.is_fatal())
        .map(|m| m.message).collect::<Vec<_>>();
    let draws = |s: &PlotSpec| said(s).is_empty();
    let cubed = |m: Mark, t: Transform| PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(Layer::new(m).transform(t));
    // 1. A fit in the cube is offered the reduction on a mark that draws it, over
    //    the reader's own positions: over two numbers, `bin` cuts the floor into
    //    cells first (ruled 2026-12-20; `bar * mean` over `gdp` and `life` was
    //    offered, and is refused because a number owns no cell).
    let floor_of = |x: &str, y: &str, m: Mark, t: Transform| PlotSpec::new().data("t").x(x).y(y)
        .z("value").layer(Layer::new(m).transform(t));
    for (mark, reducer) in [(Mark::Point, "point"), (Mark::Bar, "bar"), (Mark::Interval, "bar"),
                            (Mark::Box, "bar"), (Mark::Path, "bar"), (Mark::Zone, "bar")] {
        let r = if reducer == "point" { Mark::Point } else { Mark::Bar };
        let m = said(&cubed(mark.clone(), Transform::Smooth));
        assert!(m.iter().any(|x| x.contains(&format!(
            "read them: `{reducer} * bin * mean + x(<a>) + y(<b>) + z(<column>) + space()`"))),
            "{mark:?}: {m:?}");
        let offered = floor_of("gdp", "life", r.clone(), Transform::Bin).coord(cube());
        let mut offered = offered;
        offered.layers[0].transforms.push(Transform::Mean);
        assert!(draws(&offered), "{reducer}: {:?}", said(&offered));
        let m = said(&floor_of("continent", "region", mark.clone(), Transform::Smooth));
        assert!(m.iter().any(|x| x.contains(&format!(
            "do read a floor: `{reducer} * mean + x(<a>) + y(<b>) + z(<column>) + space()`"))),
            "{mark:?}: {m:?}");
        let offered = floor_of("continent", "region", r, Transform::Mean).coord(cube());
        assert!(draws(&offered), "{reducer}: {:?}", said(&offered));
    }
    // 2. A running total sent flat leaves its floor behind.
    let floored = PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(Layer::new(Mark::Point).transform(Transform::Cumulative).transform(Transform::Floor));
    let m = said(&floored);
    assert!(m.iter().any(|x| x.contains("`point * cumulative * floor` adds each position's value")
        && x.contains("Draw the running total flat, where it runs along `x`: \
            `point * cumulative + x(<a>) + y(<measure>)`")), "{m:?}");
    assert!(draws(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Cumulative))));
    // 3. A density on `y` alone is moved to `x` only where the mark draws it there.
    for mark in [Mark::Rule, Mark::Ribbon, Mark::Interval] {
        let m = said(&PlotSpec::new().data("t").y("life")
            .layer(Layer::new(mark.clone()).transform(Transform::Density)));
        assert!(!m.is_empty() && !m.iter().any(|x| x.contains("names a column it never reads")),
            "{mark:?}: {m:?}");
    }
    let m = said(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count)));
    assert!(m.iter().any(|x| x.contains("names a column it never reads")),
        "the message still speaks where it is the one: {m:?}");
    // 4. A flat surface is sent to the cube only when the cube would draw it.
    let flat = |l: Layer, x: &str| PlotSpec::new().data("t").x(x).y("life").layer(l);
    for (spec, why) in [
        (flat(Layer::new(Mark::Surface).transform(Transform::Smooth), "gdp"), "a smooth"),
        (flat(Layer::new(Mark::Surface), "continent"), "a category"),
        (flat(Layer::new(Mark::Surface).transform(Transform::Floor), "gdp").coord(cube()),
            "a floor"),
    ] {
        let m = said(&spec);
        assert!(!m.is_empty() && !m.iter().any(|x| x.contains("so it needs the cube")),
            "{why}: {m:?}");
    }
    let m = said(&flat(Layer::new(Mark::Surface).transform(Transform::Density), "gdp"));
    assert!(m.iter().any(|x| x.contains("Add `space()`: `surface * density + x(gdp) + y(life) \
        + space()`")), "{m:?}");
    // A height it reads comes from `color` only when that column holds numbers.
    let colored = |c: &str| flat(Layer::new(Mark::Surface).transform(Transform::Mean)
        .encode(Channel::Color, c), "gdp");
    let m = said(&colored("value"));
    assert!(m.iter().any(|x| x.contains("`surface * mean + x(gdp) + y(life) + z(value) + \
        space()`")), "{m:?}");
    let m = said(&colored("continent"));
    assert!(m.iter().any(|x| x.contains("`surface * mean + x(gdp) + y(life) + z(<column>) + \
        space()`")), "{m:?}");
    // 5. A density's own height named on `z` leaves it, rather than moving to `x`.
    let m = said(&cubed(Mark::Surface, Transform::Density));
    assert!(m.iter().any(|x| x.contains("leave `z` out: `surface * density + x(gdp) + \
        y(life) + space()`")), "{m:?}");
    assert!(draws(&PlotSpec::new().data("t").x("gdp").y("life").coord(cube())
        .layer(Layer::new(Mark::Surface).transform(Transform::Density))));
    // 6. A one-row note says nothing for a statistic the mark does not take.
    let m = check(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Count)), &d);
    assert!(!m.iter().any(|x| x.message.contains("every count is 1")), "{:?}", msgs(&m));
    // 7. Counting instead of reducing a category is offered as a sentence that draws.
    let reduced = |mark: Mark, ts: &[Transform], z: bool| {
        let mut l = Layer::new(mark);
        for t in ts { l = l.transform(t.clone()); }
        let base = PlotSpec::new().data("t");
        if z {
            base.x("continent").y("region").z("region").coord(cube()).layer(l)
        } else {
            base.x("continent").y("region").layer(l.encode(Channel::Color, "region"))
        }
    };
    for (spec, offer, drawn) in [
        (reduced(Mark::Zone, &[Transform::Mean], false),
            "without `color(region)`: `zone * count + x(<a>) + y(<b>)`",
            PlotSpec::new().data("t").x("continent").y("region")
                .layer(Layer::new(Mark::Zone).transform(Transform::Count))),
        (reduced(Mark::Point, &[Transform::Mean], true),
            "without `z(region)`: `point * count + x(<a>) + y(<b>) + space()`",
            PlotSpec::new().data("t").x("continent").y("region").coord(cube())
                .layer(Layer::new(Mark::Point).transform(Transform::Count))),
        (PlotSpec::new().data("t").x("gdp").y("life").z("region").coord(cube())
            .layer(Layer::new(Mark::Surface).transform(Transform::Bin).transform(Transform::Sum)),
            "without `z(region)`: `surface * bin + x(<a>) + y(<b>) + space()`",
            PlotSpec::new().data("t").x("gdp").y("life").coord(cube())
                .layer(Layer::new(Mark::Surface).transform(Transform::Bin))),
    ] {
        let m = said(&spec);
        assert!(m.iter().any(|x| x.contains(&format!("count the rows in each cell instead, {offer}"))),
            "{offer}: {m:?}");
        assert!(draws(&drawn), "{offer}: {:?}", said(&drawn));
    }
    // With no column named at all, the same offer, as an instruction.
    let m = said(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean)));
    assert!(m.iter().any(|x| x.contains("To count the rows in each cell instead of reducing a \
        column, write `zone * count + x(<a>) + y(<b>)`, which needs no such binding.")),
        "{m:?}");
}

/// **An `interval * density` is sent to the `ribbon` for the violin, and the
/// sentence it is offered draws** (ruled 2026-12-16). The message offered
/// `interval * density + x(<category>) + y(<measure>)` as the violin, and that
/// sentence, written out, was refused with the same message.
#[test]
fn an_interval_density_is_offered_the_ribbons_violin() {
    for spec in [
        PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(Mark::Interval).transform(Transform::Density)),
        PlotSpec::new().data("t").x("life")
            .layer(Layer::new(Mark::Interval).transform(Transform::Density)),
    ] {
        let d = check(&spec, &data());
        let m = d.iter().find(|x| x.message.contains("`interval * density` estimates one curve"))
            .unwrap_or_else(|| panic!("no violin refusal: {:?}", msgs(&d)));
        assert!(m.message.contains("A `ribbon` draws the estimate across a category's slot — \
            `ribbon * density + x(<category>) + y(<measure>)` is the violin"), "{}", m.message);
        assert!(!m.message.contains("`interval * density +"),
            "it offers the sentence it refuses: {}", m.message);
    }
    let offered = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Density));
    let d = check(&offered, &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "the offered violin is refused: {:?}", msgs(&d));
}

/// A category with **no measure** is not the slot reading, and must keep the
/// refusal it has always had — the estimate has nothing to spread along.
#[test]
fn a_density_over_a_bare_category_is_still_refused() {
    let d = check(&PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Area).transform(Transform::Density)), &data());
    assert!(!d.is_empty(), "`area * density + x(cat)` must still be refused");
}

/// `compare` belongs to exactly one reading, as `bandwidth` and `levels` do —
/// refused on the curve and the field, and its value checked by name so a typo
/// cannot fall through to the default and answer the other question.
#[test]
fn compare_is_refused_in_the_readings_it_cannot_mean() {
    let with = |spec: PlotSpec, how: &str| {
        let mut s = spec;
        for l in &mut s.layers {
            l.density = Some(crate::ir::DensitySpec {
                adjust: None, bandwidth: None, levels: None, compare: Some(how.into()), reach: None, places: None, support: (None, None),
            });
        }
        check(&s, &data())
    };
    // The curve — one estimate with a whole axis to itself, and no slots.
    let d = with(base().layer(Layer::new(Mark::Line).transform(Transform::Density)), "count");
    assert!(d.iter().any(|x| x.message.contains("no slots")),
        "compare on a curve should be refused: {:?}", msgs(&d));
    // The field — measured by color, with no width in it at all.
    let d = with(base().layer(Layer::new(Mark::Path).transform(Transform::Density)), "count");
    assert!(d.iter().any(|x| x.message.contains("no slots")),
        "compare on a field should be refused: {:?}", msgs(&d));
    // On the violin, both words are legal and a third is not.
    let violin = || PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Density));
    for how in [crate::ir::COMPARE_SHAPE, crate::ir::COMPARE_COUNT] {
        let d = with(violin(), how);
        assert!(d.is_empty(), "compare = {how:?} should be legal: {:?}", msgs(&d));
    }
    let d = with(violin(), "area");
    assert!(d.iter().any(|x| x.message.contains("not a reading this engine has")),
        "an unknown compare should be refused by name: {:?}", msgs(&d));
}

/// The two stroke marks joined the slot reading to close a **silent misdraw**,
/// not only to add the ridgeline's edge: `line * density + x(<measure>) +
/// y(<category>)` was legal before and drew the *pooled* curve, because a bound
/// `y` on a synthesizing transform names the output column — so the category was
/// swallowed as a name and the axis came out reading "Continent" over density
/// values. Pinned as a *plot* now rather than as the absence of a diagnostic,
/// since the old behavior raised none either.
#[test]
fn the_stroke_marks_trace_the_slot_reading_rather_than_pooling_it() {
    for mark in [Mark::Line, Mark::Step] {
        let spec = PlotSpec::new().data("t").x("life").y("continent")
            .layer(Layer::new(mark.clone()).transform(Transform::Density));
        let d = check(&spec, &data());
        assert!(d.is_empty(), "{mark:?} * density + x(num) + y(cat): {:?}", msgs(&d));
        assert_eq!(slot_density(&spec, &spec.layers[0], data().get("t")),
                   Some(Orient::Horizontal),
                   "{mark:?} must read as the slot reading, not the pooled curve");
    }
    // The curve is still the curve when there is no category to group by.
    let curve = base().layer(Layer::new(Mark::Line).transform(Transform::Density));
    assert!(slot_density(&curve, &curve.layers[0], data().get("t")).is_none());
}

/// `reach` is the fourth knob to belong to one reading, and the slot's second.
#[test]
fn reach_is_refused_where_there_are_no_slots_to_measure_it_in() {
    let with = |spec: PlotSpec, r: f64| {
        let mut s = spec;
        for l in &mut s.layers {
            l.density = Some(crate::ir::DensitySpec {
                adjust: None, bandwidth: None, levels: None, compare: None, reach: Some(r), places: None, support: (None, None),
            });
        }
        check(&s, &data())
    };
    let d = with(base().layer(Layer::new(Mark::Line).transform(Transform::Density)), 2.5);
    assert!(d.iter().any(|x| x.message.contains("no slots")),
        "reach on a curve should be refused: {:?}", msgs(&d));
    let violin = || PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Area).transform(Transform::Density));
    assert!(with(violin(), 2.5).is_empty(), "an overlapping ridge is a plot, not a mistake");
    let d = with(violin(), -1.0);
    assert!(d.iter().any(|x| x.message.contains("positive number of slots")),
        "a negative reach should be refused: {:?}", msgs(&d));
}

/// A split violin's regions stand in **separate slots**, so the warning that a
/// split `area` hides itself is false there — it fired on every colored
/// ridgeline until this was scoped.
#[test]
fn a_split_violin_raises_no_overlap_warning() {
    let spec = PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Area).transform(Transform::Density)
            .encode(Channel::Color, "continent"));
    let d = check(&spec, &data());
    assert!(d.is_empty(), "a colored ridgeline warns about nothing: {:?}", msgs(&d));
    // …while an ordinary split area, whose regions do share a domain, still does.
    let plain = base().layer(Layer::new(Mark::Area).encode(Channel::Color, "continent"));
    assert!(!check(&plain, &two_per_continent()).is_empty(),
        "the overlap warning must survive for the case it was written for");
}

/// The grid the book generates must agree that a ribbon takes `density`.
/// `book/combinations.qmd` is built from this dump on every render, so a cell
/// left saying "refused" would be the book documenting a refusal that stopped
/// happening — the failure `check_refusals.R` exists to catch one level up.
#[test]
fn the_grid_records_that_a_ribbon_takes_density() {
    assert_eq!(mark_takes_transform(&Mark::Ribbon, &Transform::Density),
               TransformLegality::Required,
               "the violin is a fourth way to satisfy a ribbon's minimum syllable");
    assert_eq!(mark_takes_transform(&Mark::Area, &Transform::Density),
               TransformLegality::Combines);
    // And no other span mark gained it: a whisker has no width to spread across.
    assert_eq!(mark_takes_transform(&Mark::Interval, &Transform::Density),
               TransformLegality::None);
}

/// `surface` is refused in polar by `check_surface` and **not** a second time
/// by `check_polar`. Pins the one exclusion in the agreement below, so that
/// removing it shows up here rather than as a doubled diagnostic in a plot.
#[test]
fn a_surface_in_polar_is_refused_once_and_names_the_cube() {
    let mut out = Vec::new();
    let spec = PlotSpec::new().data("t").x("a").y("b")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(Layer::new(Mark::Surface));
    check_polar(&mut out, &spec);
    assert!(out.is_empty(), "check_polar must not speak for a surface: {out:?}");
}

#[test]
fn space_grid_agrees_with_the_polar_refusals() {
    // The grid says which marks draw in polar; `check_polar` refuses the rest.
    // If the two ever disagree the book would promise a plot the engine will
    // not draw — the drift the generated grids exist to make impossible.
    for m in &ALL_MARKS {
        if !is_drawable(m) {
            continue; // refused earlier, by `check_mark`, with its own direction
        }
        // `surface` is the one mark that does not bend and is deliberately
        // *not* refused here: a sheet needs the cube, which is the sentence
        // `check_surface` already gives with both routes into it named, and
        // saying it twice helps nobody. So it is excluded from the agreement
        // rather than silently making it fail.
        if matches!(m, Mark::Surface) {
            continue;
        }
        // `edge` likewise: its own refusal names `network()`, and a polar one
        // beside it sent the reader to a flat `edge`, refused too.
        if *m == Mark::Edge {
            let spec = PlotSpec::new().data("t")
                .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
                .layer(Layer::new(Mark::Edge));
            let out = check(&spec, &data());
            assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains("network()")), "edge in polar must still be refused");
            assert!(out.iter().all(|d| !d.message.contains("Drop `polar()`")), "{out:?}");
            continue;
        }
        let mut out = Vec::new();
        let spec = PlotSpec::new().data("t").x("gdp").y("life")
            .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
            .layer(Layer::new(m.clone()));
        check_polar(&mut out, &spec);
        assert_eq!(
            out.is_empty(),
            mark_draws_in_space(m, SpaceKind::Polar),
            "{m:?} in polar: refusals={:?}",
            out.iter().map(|d| d.message.clone()).collect::<Vec<_>>()
        );
        // A refusal must give direction, never a bare "not supported" (§12).
        for d in &out {
            assert_eq!(d.kind, DiagnosticKind::Unsupported);
            assert!(d.message.contains("Drop `polar()`"), "no direction: {}", d.message);
        }
    }
}

#[test]
fn a_bound_z_projects_without_space_and_a_synthesized_one_needs_it() {
    // The two ways to have a third dimension, and the asymmetry between them
    // (§15). Binding `z` is the original trigger and needs no `space()` — that
    // only sets the angle — while a *synthesized* `z` needs the coordinate to say
    // where the invented measure goes, or every flat histogram would project.
    //
    // This is a regression pin, not a restatement. `space_of` used to require
    // `CoordSpace::Space` for both, so it disagreed with the renderer's own copy
    // of the test about every `z`-bound plot drawn since M8a; making the renderer
    // read `space_of` then silently flattened the glider route — a 50 KB plot
    // came out 7 KB, and it was byte-comparison against the previous build that
    // caught it rather than any test here.
    let bare_z = PlotSpec::new().data("t").x("gdp").y("life").z("pop")
        .layer(Layer::new(Mark::Point));
    assert_eq!(space_of(&bare_z), SpaceKind::Space,
        "a bound `z` projects on its own — `space()` sets the angle, not the dimension");

    let flat_hist = PlotSpec::new().data("t").x("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    assert_eq!(space_of(&flat_hist), SpaceKind::Flat,
        "a flat histogram invents a measure too — it must not project");

    let hist_3d = PlotSpec::new().data("t").x("gdp").y("life")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    assert_eq!(space_of(&hist_3d), SpaceKind::Space,
        "`space()` plus a transform that invents a measure is the 3-D histogram");
}

/// **A facet crossed with the cube is clean, and both routes into the cube
/// agree** — which is the part that was broken rather than merely missing.
///
/// `check_space` refused a *bound* `z` beside a facet as "not drawn yet", and
/// never reached that line for a *synthesized* `z`, because it early-returns
/// on `axis_def(Z)` first. So the 3-D histogram faceted drew five cubes under
/// `GOG_STRICT=1` while the scatter beside it was refused: one partition, two
/// answers, and a Law 2 break that shipped. Deleting the refusal is what makes
/// these two lines assert the same thing.
#[test]
fn a_facet_crossed_with_the_cube_is_clean() {
    let d = data();
    let bound = PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(Layer::new(Mark::Point))
        .facet_col("continent");
    assert!(msgs(&check(&bound, &d)).is_empty(),
        "a faceted cube is drawn: {:?}", msgs(&check(&bound, &d)));

    let synthesized = PlotSpec::new().data("t").x("continent").y("region")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Count))
        .facet_col("continent");
    assert!(msgs(&check(&synthesized, &d)).is_empty(),
        "and so is the faceted 3-D histogram, which always was: {:?}",
        msgs(&check(&synthesized, &d)));
}

/// `free` on `z` needed no rule of its own, and this is the assertion that
/// says so. `check_free` reads the *positions* as one family of three (Law 1),
/// so the third one has always been accepted with a facet and refused without
/// one. It was simply unreachable while the cube could not be faceted — spec
/// §11 recorded it as "accepts it and cannot yet reach it", predicting it
/// would start working with nothing added. It did.
#[test]
fn free_on_z_needs_no_second_rule() {
    let d = data();
    let free_z = |spec: PlotSpec| {
        let mut s = spec;
        s.z = s.z.map(|def| def.with_free());
        s
    };
    let with_facet = free_z(PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(Layer::new(Mark::Point))
        .facet_col("continent"));
    assert!(msgs(&check(&with_facet, &d)).is_empty(),
        "a freed z is legal beside a facet: {:?}", msgs(&check(&with_facet, &d)));

    let no_facet = free_z(PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .layer(Layer::new(Mark::Point)));
    assert!(msgs(&check(&no_facet, &d)).iter().any(|m| m.contains("free")),
        "a freed axis with no panels to free it across is refused: {:?}",
        msgs(&check(&no_facet, &d)));
}

#[test]
fn a_reduction_groups_by_the_positions_the_mark_does_not_measure_with() {
    // Spec §5's subtraction, read as the **two-dimensional group-by**: a value
    // statistic groups by every position the mark does not measure with, and
    // reduces the column named on the one it does. A flat `bar` measures with `y`,
    // so it groups by `x`; a `bar` in `space` measures with `z`, so it groups by
    // the pair; a `zone` measures with `color`, so it groups by the pair too.
    //
    // This replaces the refusal that stood here. That refusal was right about the
    // bug — left to run, `bar * mean + x + y + z + space()` grouped by `x` and
    // wrote to `y`, one column per *row* piled at each slot with a height that was
    // whichever row painted last, every part legal and nothing said — and wrong
    // about the reason, which it gave as "there is no channel left to name the
    // column". `z` names it, exactly as `y` does flat.
    let cube = |t: Transform| PlotSpec::new().data("t").x("continent").y("region").z("life")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(t));
    let tile = |t: Transform| PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(t).encode(Channel::Color, "life"));
    for t in [Transform::Mean, Transform::Sum, Transform::Median,
              Transform::Max, Transform::Min] {
        for (what, spec) in [("in the cube", cube(t.clone())), ("on a zone", tile(t.clone()))] {
            let d = check(&spec, &data());
            assert!(!d.iter().any(|x| x.is_fatal()),
                "`{} * {}` {what} must draw: {:?}",
                if what.contains("zone") { "zone" } else { "bar" }, transform_name(&t),
                d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
        }
    }

    // `smooth` is the one that stays refused, and for its own reason rather than
    // theirs: it *fits* along a domain instead of reducing, and a floor has no
    // left to right — the same thing that keeps `line` and `area` out of the cube.
    let d = check(&cube(Transform::Smooth), &data());
    let hit = d.iter().find(|x| x.message.contains("no left to right"));
    let Some(hit) = hit else {
        panic!("`bar * smooth` in space was not refused: {:?}",
               d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
    };
    assert_eq!(hit.kind, DiagnosticKind::Illegal);
    // §12: a refusal names what to do instead. Both routes, since which one the
    // reader wants depends on whether they meant to fit or to summarize.
    assert!(hit.message.contains("line * smooth"), "no flat-fit direction: {}", hit.message);
    assert!(hit.message.contains("mean"), "no reduction direction: {}", hit.message);

    // And the flat reading is untouched — the pair reading is a *widening*, so
    // one key must keep meaning what it always did.
    let flat = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean));
    assert!(!check(&flat, &data()).iter().any(|x| x.is_fatal()),
        "the flat `bar * mean` must keep drawing");
}

#[test]
fn a_pair_reduction_needs_its_measure_channel_named_and_its_cells_slotted() {
    // What the pair reading has to ask that the one-key reading got for free:
    // flat, `y` is required by the mark, so a value statistic never had to check
    // that its column was named. Here the measurement rides an **optional**
    // channel — `color` on a zone, `z` on a bar — so all three questions are live,
    // and each is fatal rather than warn-then-draw (§12).
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();

    // 1. No column to reduce, on the mark where that is reachable. A zone's
    //    `color` is optional, so `zone * mean` with nothing bound is a plot
    //    someone can write; a bar's third axis is what *puts it in the cube* at
    //    all, so `bar * mean + space()` with no `z` is a flat plot with two
    //    categorical axes and `check_slot_shape` owns it — asserted below.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean)), &data());
    let hit = d.iter().find(|x| x.message.contains("nothing says which column"));
    let Some(hit) = hit else { panic!("an unnamed column was accepted: {:?}", msgs(&d)) };
    assert_eq!(hit.kind, DiagnosticKind::Illegal);
    assert!(hit.message.contains("measures by `color`"),
        "the wrong channel was named: {}", hit.message);
    assert!(hit.message.contains("count"), "no count direction: {}", hit.message);

    // The bar's version of the same mistake, refused by the checks that already
    // owned it — and between them they still say to bind `z`, which is §12's
    // whole requirement of a refusal.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean)), &data());
    assert!(d.iter().any(|x| x.is_fatal()), "a bar measuring nothing was accepted: {:?}", msgs(&d));
    assert!(d.iter().any(|x| x.message.contains("z(<column>)")),
        "nothing pointed at the third axis: {:?}", msgs(&d));

    // 1b. Two transforms cannot both be the cell's measurement. `bin` invents one
    //     and `mean` reduces a named one, and a cell holds a single number — so
    //     composing them is refused rather than one of the two quietly winning.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count)
            .transform(Transform::Mean).encode(Channel::Color, "life")), &data());
    let hit = d.iter().find(|x| x.message.contains("measures each cell twice"));
    let Some(hit) = hit else { panic!("a doubly-measured cell was accepted: {:?}", msgs(&d)) };
    assert_eq!(hit.kind, DiagnosticKind::Illegal);
    assert!(hit.message.contains("zone * count") && hit.message.contains("color(<column>)"),
        "both ways out must be named: {}", hit.message);

    // 1c. `bin` is the exception, and it is the whole composition ruling: it
    //     supplies an *extent* rather than a measurement, so it composes. The
    //     two questions above it still apply — the column must be named and must
    //     be a number — and only *both positions categorical* is answered
    //     differently, because a cut axis owns cells too.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin)
            .transform(Transform::Mean).encode(Channel::Color, "life")), &data());
    assert!(!d.iter().any(Diagnostic::is_fatal),
        "a cut cell reduced by a named statistic is the summary heatmap: {:?}", msgs(&d));

    // 2. A column that is not a number. There is no mean of a category, and
    //    answering it in the transform would be the warn-then-draw §12 forbids.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean)
            .encode(Channel::Color, "region")), &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("not a continuous column")),
        "a categorical column was reduced: {:?}", msgs(&d));

    // 3. A continuous position. These five **measure without cutting**, so their
    //    cells can only be the slots categories own — a number is a point. The
    //    refusal says so per axis and points at binning where the data lives.
    //    (A scatter's `gdp`: the evenly spaced 1, 2, 3 of `data()` is a grid, whose
    //    refusal gives its own reason, tested with the grid.)
    let d = check(&PlotSpec::new().data("t").x("gdp").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean)
            .encode(Channel::Color, "life")), &scatter_data());
    let hit = d.iter().find(|x| x.message.contains("owns no cell to summarize into"));
    let Some(hit) = hit else { panic!("a continuous key was accepted: {:?}", msgs(&d)) };
    assert!(hit.message.contains("x(gdp)") && !hit.message.contains("y(region)"),
        "the refusal must name the axis that is loose, and only it: {}", hit.message);
    // And exactly one refusal for the one mistake: `check_zone_extent` defers to
    // this one, the way it already does for a tally.
    assert_eq!(d.iter().filter(|x| x.is_fatal()).count(), 1,
        "one mistake, one refusal: {:?}", msgs(&d));
}

#[test]
fn only_bin_gives_its_measurement_up_when_two_transforms_compose() {
    // **Which transform owns the measurement when two are composed** (spec §5).
    // The answer is *the one that was handed a column*, so a value statistic
    // always keeps it and the synthesizing transform keeps whatever else it
    // supplies — an extent for `bin`, nothing for the other three.
    //
    // Asked on a one-key mark deliberately. Until 2026-07-26 this refusal lived
    // inside the *two-dimensional* group-by, so the identical mistake was fatal
    // on a `zone` and silent on a `bar`: every one-key composition ran, dropped
    // the statistic, and relabeled the axis to the column nobody had read.
    let compose = |t: Transform| {
        check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Bar).transform(t.clone()).transform(Transform::Mean)), &data())
    };

    // `bin` composes: it cuts, and a cut is an extent description.
    let d = compose(Transform::Bin);
    assert!(!d.iter().any(Diagnostic::is_fatal),
        "`bar * bin * mean` is the binned mean profile: {:?}", msgs(&d));

    // `proportion` composes too, and for a different reason from `bin`'s: it
    // does not give a measurement up, it **rescales the one it finds**. This
    // was refused for a day, which made `bar * sum * proportion` — each slot's
    // summed column as a share of the total — a sentence gog could not say.
    let d = compose(Transform::Proportion);
    assert!(!d.iter().any(Diagnostic::is_fatal),
        "`bar * proportion * mean` reads the mean as a share: {:?}", msgs(&d));

    // The other two do not, and each is refused for **its own** reason rather
    // than a shared one — the defect the 2026-07-26 refusal audit went looking
    // for is a message restating a rule that belongs somewhere else.
    for (t, reason) in [
        (Transform::Count,      "supplies only a measurement"),
        (Transform::Density,    "not a bucket holding rows"),
    ] {
        let d = compose(t.clone());
        let hit = d.iter().find(|x| x.message.contains("measures each cell twice"));
        let Some(hit) = hit else {
            panic!("`bar * {} * mean` was accepted: {:?}", transform_name(&t), msgs(&d))
        };
        assert_eq!(hit.kind, DiagnosticKind::Illegal);
        assert!(hit.message.contains(reason),
            "`{}` must be refused for its own reason: {}", transform_name(&t), hit.message);
        // Every refusal names the way *through* as well as the two ways out —
        // §12's whole requirement, and here it is the feature this ruling built.
        assert!(hit.message.contains("bin"),
            "the refusal must point at the transform that does cut: {}", hit.message);
    }

    // Two **synthesizing** transforms are the same contradiction with neither side
    // handed a column, so there is nothing to give way.
    //
    // `proportion` was on this list for one day, and the pair that put it there —
    // `bin * proportion` — is the relative-frequency histogram, now legal and
    // asserted below. The plot that condemned it (twelve equal bars at 1/12, under
    // an axis reading `Count`) was a *sequencing* defect: run in order, `bin`
    // tallied and `proportion` then read the binned frame as its population, where
    // every cell appears exactly once. Refusing the sentence for what the
    // implementation did to it is the mistake this line records.
    //
    // `bin * density` left this list on 2026-12-02, for the same reason: over bins
    // `density` divides the tally into rows per unit, the histogram drawn as a
    // density, and is asserted in `a_density_over_bins_is_the_histogram_as_a_density`.
    for (a, b) in [
        (Transform::Bin,   Transform::Count),
        (Transform::Count, Transform::Density),
    ] {
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Bar).transform(a.clone()).transform(b.clone())), &data());
        let hit = d.iter().find(|x| x.message.contains("measures each cell twice"));
        let Some(hit) = hit else {
            panic!("`bar * {} * {}` was accepted: {:?}",
                transform_name(&a), transform_name(&b), msgs(&d))
        };
        assert_eq!(hit.kind, DiagnosticKind::Illegal);
        assert!(hit.message.contains("neither was handed a column"),
            "two invented measurements are refused for *that* reason: {}", hit.message);
    }

    // `smooth` is refused against all four, `bin` included, and for a reason none
    // of them share: it fits a curve and already averages locally as it goes, so
    // cutting the domain first buys it nothing it was not doing.
    for t in [Transform::Bin, Transform::Count, Transform::Density] {
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Line).transform(t.clone()).transform(Transform::Smooth)), &data());
        let hit = d.iter().find(|x| x.message.contains("asks one question twice"));
        let Some(hit) = hit else {
            panic!("`line * {} * smooth` was accepted: {:?}", transform_name(&t), msgs(&d))
        };
        assert_eq!(hit.kind, DiagnosticKind::Illegal);
        assert!(hit.message.contains("bin * mean"),
            "…and points at the statistic that does summarize a cell: {}", hit.message);
    }

    // **A normalizer composes with everything that leaves one number per cell.**
    // The three sentences the day-old refusal had made unsayable, and the reason
    // `proportion` had to leave the synthesizing class rather than gain an
    // exception inside it (Law 2).
    // Only the summary reads `y`; a tally draws its own number there, and a column
    // named on it would be refused as read by nothing.
    for (ts, y) in [
        (vec![Transform::Bin, Transform::Proportion], None),        // relative-frequency histogram
        (vec![Transform::Count, Transform::Proportion], None),      // the tally, spelled out
        (vec![Transform::Sum, Transform::Proportion], Some("life")), // each slot's share of a total
    ] {
        let mut layer = Layer::new(Mark::Bar);
        for t in &ts { layer = layer.transform(t.clone()); }
        let spec = PlotSpec::new().data("t").x("gdp");
        let spec = match y { Some(y) => spec.y(y), None => spec };
        let d = check(&spec.layer(layer), &data());
        assert!(!d.iter().any(Diagnostic::is_fatal),
            "`bar * {}` must draw: {:?}",
            ts.iter().map(transform_name).collect::<Vec<_>>().join(" * "), msgs(&d));
    }

    // …and refuses exactly what it cannot rescale: no total to divide by
    // (`density`, `smooth`) or two numbers per cell instead of one (the pairs).
    // Each says so in its own words rather than sharing a message.
    for (t, reason) in [
        (Transform::Density,    "already integrates to 1"),
        (Transform::Smooth,     "no total to divide by"),
        (Transform::Range,      "share of a span"),
        (Transform::Confidence, "share of a span"),
    ] {
        let mark = if matches!(t, Transform::Range | Transform::Confidence | Transform::Deviation) {
            Mark::Interval
        } else {
            Mark::Line
        };
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(mark).transform(t.clone()).transform(Transform::Proportion)),
            &data());
        let hit = d.iter().find(|x| x.message.contains(reason));
        assert!(hit.is_some_and(|h| h.kind == DiagnosticKind::Illegal),
            "`{} * proportion` must be refused for its own reason: {:?}",
            transform_name(&t), msgs(&d));
    }
}

#[test]
fn a_plot_is_drawn_in_one_space_not_two() {
    // `polar()` bends the plane the plot already has; `z` adds a dimension to
    // it. A plot is drawn in one coordinate space, so asking for both is
    // refused as a rule (Illegal since 2026-09-29, as the spec records it)
    // rather than one of the two quietly winning.
    let spec = PlotSpec::new().data("t").x("gdp").y("life").z("pop")
        .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert!(
        d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("one coordinate space")),
        "polar + z was not refused: {:?}",
        d.iter().map(|x| x.message.clone()).collect::<Vec<_>>()
    );
}

/// **An Unsupported refusal says, in those words, that the grammar allows the
/// sentence and this engine does not draw it, and no refusal promises a
/// future** (ruled 2026-09-28). The kind is never printed, so the wording
/// is how a reader tells the two kinds apart; "yet", "for now" and "wait for
/// the feature" promised a schedule. The three refusals that say a plot is
/// drawn in one coordinate space state a rule, and are Illegal.
#[test]
fn an_unsupported_refusal_says_valid_grammar_and_none_promises_a_future() {
    let unsupported = [
        base().z("value").layer(Layer::new(Mark::Zone)),
        base().layer(Layer::new(Mark::Text).encode(Channel::Label, "continent")
            .transform(Transform::Repel)).brush(crate::ir::BrushDef::new("gdp").at(1.0, 2.0)),
        PlotSpec::new().data("t").layer(Layer::new(Mark::Rule).encode(Channel::Z, "gdp")),
    ];
    let one_space = [
        CoordSpace::Polar(crate::ir::PolarView::default()),
        CoordSpace::Map(crate::ir::MapView::default()),
        CoordSpace::Nest,
    ].map(|coord| base().z("value").coord(coord).layer(Layer::new(Mark::Point)));
    // The space rules: a map or a globe spends both positions on the place, a
    // globe's `z` is its radius, and a packing has no positions at all. Rules,
    // so Illegal, and never in the Unsupported words (2026-09-29).
    let space_rules = [
        base().coord(CoordSpace::Map(crate::ir::MapView::default()))
            .layer(Layer::new(Mark::Bar)),
        base().coord(CoordSpace::Nest).layer(Layer::new(Mark::Line)),
        base().z("value").coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
            .layer(Layer::new(Mark::Point)),
        base().coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
            .layer(Layer::new(Mark::Bar)),
    ];
    for spec in &space_rules {
        let d = check(spec, &data());
        assert!(!d.is_empty(), "a space rule must refuse: {:?}", spec.coord);
        for x in &d {
            assert!(!x.message.contains("valid grammar"),
                "a rule must not call itself valid grammar: {}", x.message);
        }
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
    }
    let future = ["yet", "for now", "so far", "today", "wait for", "or wait"];
    for spec in &unsupported {
        let d = check(spec, &data());
        let u: Vec<&Diagnostic> =
            d.iter().filter(|x| x.kind == DiagnosticKind::Unsupported).collect();
        assert!(!u.is_empty(), "expected an Unsupported refusal: {:?}", msgs(&d));
        for x in u {
            assert!(x.message.contains("valid grammar") && x.message.contains("does not draw"),
                "an Unsupported refusal must say it in the shared words: {}", x.message);
        }
    }
    for spec in &one_space {
        let d = check(spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("one coordinate space")), "{:?}", msgs(&d));
    }
    for spec in unsupported.iter().chain(one_space.iter()) {
        for x in check(spec, &data()) {
            let words: Vec<&str> = x.message
                .split(|ch: char| !ch.is_alphanumeric() && ch != ' ')
                .collect();
            let text = words.join(" ");
            for f in future {
                assert!(!format!(" {text} ").contains(&format!(" {f} ")),
                    "a refusal promises a future ({f}): {}", x.message);
            }
        }
    }
}

// The one relaxation of Law 7's minimum syllable (spec §15): a `bar` whose
// split is its segmentation has one slot and needs no position axis. These pin
// both halves — that it is allowed where it means something, and refused where
// it does not, which is what keeps it a rule rather than an exception.

/// **A text stands in the pile's one slot by the bar's rule** (2026-11-30), so
/// a pie can carry its shares: `text * proportion * stack + group(g) +
/// label(proportion)` with no `x` labels each slice. The condition is the bar's,
/// read for the text's own splits, so without one the text still needs its `x`,
/// and the refusal still names it.
#[test]
fn a_text_labels_the_one_slot_by_the_bars_rule() {
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let text = |split: Option<Channel>| {
        let mut l = Layer::new(Mark::Text).transform(Transform::Count)
            .transform(Transform::Stack).encode(Channel::Label, "count");
        if let Some(ch) = split { l = l.encode(ch, "continent"); }
        l
    };
    for ch in [Channel::Group, Channel::Color] {
        assert!(divides_one_slot(&text(Some(ch.clone()))), "{ch:?} divides the text's slot");
        let spec = PlotSpec::new().data("t")
            .layer(Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Stack)
                .encode(Channel::Color, "continent"))
            .layer(text(Some(ch.clone())));
        let d = check(&spec, &data());
        assert!(!fatal(&d), "a labeled pile was refused: {:?}", msgs(&d));
        assert_eq!(synth_axis(&spec, &spec.layers[1], data().get("t")), Channel::Y,
            "the label's count is written where the bar's is");
    }
    assert!(!divides_one_slot(&text(None)));
    let d = check(&PlotSpec::new().data("t").layer(text(None)), &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("`text` needs `x()`")),
        "an unsplit text with no x must still be refused: {:?}", msgs(&d));
}

#[test]
fn a_bar_may_drop_its_position_when_a_split_divides_the_one_slot() {
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let bar = |split: bool| {
        let mut l = Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Stack);
        if split { l = l.encode(Channel::Color, "continent"); }
        PlotSpec::new().data("t").layer(l)
    };
    assert!(!fatal(&check(&bar(true), &data())), "a split bar with no x must be legal: {:?}",
        check(&bar(true), &data()).iter().map(|d| d.message.clone()).collect::<Vec<_>>());

    // Without the split there is nothing to divide the slot, so every row would
    // pile into one place with nothing to tell them apart. Still refused, and
    // the refusal still names the missing position.
    let d = check(&bar(false), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("needs `x()`")),
        "an unsplit bar with no x must still be refused: {:?}",
        d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
}

#[test]
fn exactly_four_marks_may_drop_a_position() {
    // Law 7's floor has not moved; the point of this test is that the list of
    // marks standing off it is closed and each member has a reason stated once
    // in the engine. `bar` drops `x` when a split divides its one slot
    // (`divides_one_slot`), and `text` by the same rule, to label the pile's
    // segments (2026-11-30). `rule` is *placed* by one position and spans
    // the other (`rule_axis`). `zone` is *bounded* on one axis and spans the
    // other (`check_bounds`) — the same relaxation as `rule`'s, one dimension
    // up, which is why the two arrived together rather than the second being
    // an exception the first made room for. Every other drawable mark keeps
    // both positions.
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    for m in &ALL_MARKS {
        if matches!(m, Mark::Bar | Mark::Text | Mark::Rule | Mark::Zone) || !is_drawable(m) {
            continue;
        }
        let spec = PlotSpec::new().data("t").y("life")
            .layer(Layer::new(m.clone()).encode(Channel::Color, "continent"));
        assert!(fatal(&check(&spec, &data())), "{m:?} drew with no x");
    }
    // The relaxed three really are relaxed — asserted here rather than only in
    // their own tests, so this stays a statement about the whole set.
    let mut d2 = data();
    d2.insert("z".to_string(),
        DataFrame::new().with_float("lo", vec![1.0]).with_float("hi", vec![2.0]));
    for spec in [
        PlotSpec::new().data("t").y("life").layer(
            Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "continent")),
        PlotSpec::new().data("t").y("life").layer(
            Layer::new(Mark::Text).transform(Transform::Sum).encode(Channel::Group, "continent")
                .encode(Channel::Label, "continent")),
        PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Rule)),
        // `y` names one of the zone's own sides: a position no layer reads is
        // refused (`a_position_no_layer_reads_is_refused`), and `life` is not in
        // the zone's table.
        PlotSpec::new().data("t").y("lo").layer(
            Layer::new(Mark::Zone).data("z").bounds("lo", "hi")),
    ] {
        assert!(!fatal(&check(&spec, &d2)), "a relaxed mark was refused: {:?}",
            msgs(&check(&spec, &d2)));
    }
}

// -----------------------------------------------------------------------
// Per-layer positions — one axis, its own column (spec §8)
// -----------------------------------------------------------------------

/// A second table naming its own position columns. This is the sentence spec
/// §8 asserted for several sessions while it could not run: `x(at)` resolved
/// against the *plot's* table and was refused as a missing column, so the
/// section's own worked example had to reuse the base table's names.
#[test]
fn a_second_table_may_name_its_own_position_columns() {
    let mut d = data();
    d.insert(
        "notes".to_string(),
        DataFrame::new()
            .with_float("at", vec![2.0])
            .with_float("val", vec![5.0])
            .with_str("what", vec!["here".into()]),
    );
    let spec = base().layer(Layer::new(Mark::Point)).layer(
        Layer::new(Mark::Text)
            .data("notes")
            .encode(Channel::X, "at")
            .encode(Channel::Y, "val")
            .encode(Channel::Label, "what"),
    );
    let diags = check(&spec, &d);
    assert!(
        diags.iter().all(|x| !x.is_fatal()),
        "the note table's own columns were refused: {:?}",
        msgs(&diags)
    );
}

/// The plot's column is *not* looked for in a layer that named its own —
/// which is the precise failure the defect was. A note table holds `at`, not
/// `gdp`, and asking it for `gdp` is what produced "column not in the data".
#[test]
fn the_plots_column_is_not_demanded_of_a_layer_that_named_its_own() {
    let mut d = data();
    d.insert(
        "notes".to_string(),
        DataFrame::new().with_float("at", vec![2.0]).with_float("val", vec![5.0]),
    );
    let spec = base().layer(Layer::new(Mark::Point)).layer(
        Layer::new(Mark::Point)
            .data("notes")
            .encode(Channel::X, "at")
            .encode(Channel::Y, "val"),
    );
    let diags = check(&spec, &d);
    assert!(
        !msgs(&diags).iter().any(|m| m.contains("gdp")),
        "the plot's column was demanded of the note table: {:?}",
        msgs(&diags)
    );
}

/// A layer's own position is still checked — against *its own* table. The
/// feature moves which table answers the question, never whether it is asked.
#[test]
fn a_layer_position_naming_a_missing_column_is_still_refused() {
    let mut d = data();
    d.insert("notes".to_string(), DataFrame::new().with_float("at", vec![2.0]));
    let spec = base().layer(
        Layer::new(Mark::Point).data("notes").encode(Channel::X, "nope"),
    );
    let diags = check(&spec, &d);
    assert!(
        diags.iter().any(|x| x.is_fatal()),
        "a missing column on a layer position must still be fatal"
    );
    assert!(msgs(&diags).iter().any(|m| m.contains("nope")));
}

/// One axis, its own column — **never its own scale**. The line between the
/// thing §8 owes and the thing §18 refuses is exactly one field wide, so it
/// gets its own test.
#[test]
fn a_layer_may_not_bring_its_own_scale() {
    let mut d = data();
    d.insert("notes".to_string(), DataFrame::new().with_float("at", vec![2.0]));
    let spec = base().layer(
        Layer::new(Mark::Point)
            .data("notes")
            .encode_scaled(Channel::X, "at", ScaleType::Log),
    );
    let diags = check(&spec, &d);
    assert!(
        diags.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("share one x axis")),
        "a layer's own scale is a second axis and must be refused: {:?}",
        msgs(&diags)
    );
}

/// The same column with the same scale as the axis is not a second scale, so
/// it is not refused. Guards the check against firing on a plot that merely
/// repeats itself — Law 8, never forbid the ugly-but-legal.
#[test]
fn a_layer_repeating_the_axis_scale_is_legal() {
    let mut spec = PlotSpec::new().data("t").y("life").layer(
        Layer::new(Mark::Point).encode_scaled(Channel::X, "gdp", ScaleType::Log),
    );
    spec.x = Some(ChannelDef::field("gdp").with_scale(ScaleType::Log));
    let diags = check(&spec, &data());
    assert!(
        !msgs(&diags).iter().any(|m| m.contains("share one x axis")),
        "repeating the axis's own scale is not a second scale: {:?}",
        msgs(&diags)
    );
}

/// A layer that states **nothing** inherits the axis, and inheriting is not
/// disagreeing. Until 2026-07-27 the check compared `Option` against `Option`,
/// so any plot-scoped `limits`/`scale`/`tick_count` refused *every* layer that
/// named its own position column — the sentence the diagnostic itself calls
/// fine ("`y(v)` on its own"). Found while drawing a sunburst, where the
/// radial domain is what puts the hole in the middle and a second layer is
/// what labels the rings, so the two could not be said together.
#[test]
fn a_layer_naming_its_column_inherits_the_axis_scale_properties() {
    for axis in [
        ChannelDef::field("gdp").with_limits(Some(0.0), Some(10.0)),
        ChannelDef::field("gdp").with_scale(ScaleType::Log),
        ChannelDef::field("gdp").with_tick_count(8),
    ] {
        let mut spec = PlotSpec::new().data("t").y("life").layer(
            // The layer names the column and nothing else — no scale, no
            // limits, no tick count.
            Layer::new(Mark::Point).encode(Channel::X, "gdp"),
        );
        spec.x = Some(axis.clone());
        let diags = check(&spec, &data());
        assert!(
            !msgs(&diags).iter().any(|m| m.contains("share one x axis")),
            "a layer stating no scale property of its own inherits the axis's, \
             and must not be refused for one it never asked for: axis {axis:?} \
             gave {:?}",
            msgs(&diags)
        );
    }
}

// -----------------------------------------------------------------------
// `rule` — one position from the data, the other extent from the panel
// -----------------------------------------------------------------------

/// The payoff §18 predicted when it filed the ambiguous case as "the sharpest
/// live cost of the parked per-layer position bindings": a thresholds table
/// holding *both* of the plot's columns was refused for being unreadable, and
/// a layer that says which axis it means now answers it outright.
#[test]
fn a_rule_can_say_which_axis_it_means_instead_of_being_refused() {
    let mut d = data();
    d.insert(
        "both".to_string(),
        DataFrame::new().with_float("gdp", vec![2.5]).with_float("life", vec![5.5]),
    );
    let ambiguous = base().layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Rule).data("both"));
    assert!(
        check(&ambiguous, &d).iter().any(|x| x.is_fatal()),
        "a table answering both axes still has nothing to say which is meant"
    );

    let said = base().layer(Layer::new(Mark::Point)).layer(
        Layer::new(Mark::Rule).data("both").encode(Channel::X, "gdp"),
    );
    let diags = check(&said, &d);
    assert!(
        diags.iter().all(|x| !x.is_fatal()),
        "`rule + x(gdp)` names its axis and must be accepted: {:?}",
        msgs(&diags)
    );
    assert_eq!(rule_axis(&said, &d["both"], &said.layers[1]), Some(Channel::X));
}

#[test]
fn a_rule_is_placed_by_whichever_axis_its_own_table_answers() {
    // The mark's whole claim, as one differential assertion over both axes:
    // the *same* layer, against the *same* plot, lands on x or on y purely
    // according to which position column the rule's table holds. Written as
    // one test over both so it cannot pass by describing each separately.
    let cuts = |col: &str| {
        let mut m = data();
        m.insert("cuts".to_string(), DataFrame::new().with_float(col, vec![2.5]));
        m
    };
    let spec = base().layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Rule).data("cuts"));

    for (col, want) in [("gdp", Channel::X), ("life", Channel::Y)] {
        let d = check(&spec, &cuts(col));
        assert!(d.iter().all(|x| !x.is_fatal()), "a rule over `{col}` was refused: {:?}", msgs(&d));
        let df = &cuts(col)["cuts"];
        let rule_layer = &spec.layers[1];
        assert_eq!(rule_axis(&spec, df, rule_layer), Some(want.clone()),
            "a table holding only `{col}` must place the rule on {want:?}");
    }
}

#[test]
fn a_rule_refuses_the_two_shapes_that_do_not_say_which_axis() {
    // Neither column, and both columns. The second is the one that matters:
    // it is the rug written straight over the plot's own table, it is
    // genuinely ambiguous, and guessing an axis there would teach a rule that
    // is not real — `check_slot_shape`'s refusal of a two-categorical bar,
    // one mark over.
    let spec = base().layer(Layer::new(Mark::Point)).layer(Layer::new(Mark::Rule).data("r"));
    let with = |df: DataFrame| {
        let mut m = data();
        m.insert("r".to_string(), df);
        check(&spec, &m)
    };

    let neither = with(DataFrame::new().with_float("other", vec![1.0]));
    assert!(neither.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("needs a position")),
        "a table answering neither axis must be refused: {:?}", msgs(&neither));

    let both = with(DataFrame::new().with_float("gdp", vec![1.0]).with_float("life", vec![2.0]));
    assert!(both.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("both")),
        "a table answering both axes must be refused: {:?}", msgs(&both));
    // And the refusal must direct, not just decline: the fix is a smaller
    // table, so the message has to name it.
    assert!(both.iter().any(|x| x.message.contains("its own table")),
        "the ambiguity refusal must say how to break the tie: {:?}", msgs(&both));
}

#[test]
fn the_axis_a_rule_spans_is_not_reported_as_a_missing_column() {
    // A thresholds table holding *only* the threshold is the designed form
    // (§18), so the plot's other position column is *expected* to be absent
    // from it. Reporting that as a missing column would make the ordinary
    // sentence fail — which is the bug this suppression exists to prevent.
    let mut m = data();
    m.insert("cuts".to_string(), DataFrame::new().with_float("life", vec![5.0]));
    let d = check(
        &base().layer(Layer::new(Mark::Point)).layer(Layer::new(Mark::Rule).data("cuts")),
        &m,
    );
    assert!(!d.iter().any(|x| x.message.contains("not in the data")),
        "the spanned axis must not be reported missing: {:?}", msgs(&d));
}

#[test]
fn reach_is_rule_only_and_takes_only_a_listed_value() {
    let styled = |m: Mark, v: &str| {
        let mut layer = Layer::new(m);
        layer.style.reach = Some(v.to_string());
        base().layer(layer)
    };
    // The mark half, read off `mark_takes_setting` so the grid agrees.
    let d = check(&styled(Mark::Point, "panel"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("has no such axis")),
        "reach on a two-position mark must be refused: {:?}", msgs(&d));

    // The value half, read off `REACHES`.
    for v in REACHES {
        let d = check(&styled(Mark::Rule, v), &data());
        assert!(!d.iter().any(|x| x.message.contains("is not a reach")), "`{v}` must be legal");
    }
    let d = check(&styled(Mark::Rule, "middle"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("is not a reach")
            && x.message.contains("\"far_edge\" (the same tick at the end of that axis)")),
        "an invented reach must be refused, naming all three: {:?}", msgs(&d));

    // A rug stands on an axis edge, and a globe has none: both rugs are refused
    // there, each named as written, and the whole rule is not.
    for v in REACHES {
        let d = check(&styled(Mark::Rule, v).coord(CoordSpace::Globe(crate::ir::GlobeView::default())),
                      &data());
        let refused = d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(&format!("`style(reach = \"{v}\")` draws a rule's ticks")));
        assert_eq!(refused, v != "panel", "`{v}` on a globe: {:?}", msgs(&d));
    }
}

#[test]
fn every_none_cell_of_the_transform_grid_actually_refuses() {
    // The grid is generated from `mark_takes_transform`, so a `—` cell is a
    // promise the book prints: this combination does not exist. Nothing made
    // the engine keep it. `rule * mean` was a `—` that *rendered* — two
    // warnings about a missing `x` and an empty panel — which is warn-then-
    // draw, the silent drop §12 forbids, and the same blind spot as an
    // `#| error: true` chunk that stops erroring.
    //
    // What is required is that the layer is **refused**, not that the message
    // names the transform. `interval * bin` is caught by the missing-range
    // refusal instead, and that message is the more useful one — it names
    // what the mark actually needs. The wording of each refusal is pinned by
    // the mark's own test; this one pins that a `—` cell never draws.
    let mut gaps: Vec<String> = Vec::new();
    for m in &ALL_MARKS {
        if !is_drawable(m) {
            continue;
        }
        for t in USER_TRANSFORMS {
            if mark_takes_transform(m, &t) != TransformLegality::None {
                continue;
            }
            let mut layer = Layer::new(m.clone()).transform(t.clone());
            // Give each mark the rest of its minimum syllable, so what is
            // left to complain about is the transform alone.
            if *m == Mark::Text { layer = layer.encode(Channel::Label, "continent"); }
            if is_collision_modifier(&t) { layer = layer.encode(Channel::Color, "continent"); }
            let d = check(&base().layer(layer), &data());
            if !d.iter().any(|x| x.is_fatal()) {
                gaps.push(format!("{} * {}", mark_name(m), transform_name(&t)));
            }
        }
    }
    assert!(gaps.is_empty(), "the grid says these do not exist, but nothing refuses them: {gaps:?}");
}

#[test]
fn a_zone_takes_the_transforms_that_give_it_a_cell() {
    // The mark's Mark × Transform row, pinned from both sides, and the line it
    // draws is *what each transform supplies*. `bounds` names the sides and
    // `bin`/`density` cut them and measure inside. Those read `Required` because
    // any one satisfies the mark — the same "● means one of these" the three pair
    // transforms on `interval` already mean.
    //
    // **`count` and `proportion` `Combine` with the reductions (ruled
    // 2026-12-16).** They measure into the cells the positions already own, so
    // they answer *what is in this cell* and never *where are my cells*, the
    // argument the next paragraph makes for the reductions. As `Required` they
    // sat on the grid's list of ways a zone learns its sides, and on the `group`
    // refusal's, while `zone * count` over two uneven numbers is refused for
    // having no cells.
    //
    // **The five reductions `Combine` rather than bound**, which is the
    // two-dimensional group-by (spec §5). They measure without cutting, so they
    // answer *what is in this cell* and never *where are my cells* — the
    // categorical positions answer that. Their column is named by the channel the
    // mark measures with, which for a zone is `color`: the claim they were once
    // refused under (no channel left to name it) was false on its own terms.
    //
    // **`partition` joins the first group** (2026-07-27), without qualification:
    // it names the sides the way `bounds` does, and it measures inside them the
    // way `bin` does, being the only one of the first group that does both. What
    // it adds to the row is not a new kind of cell but
    // a new *source* of the rectangular one — cut from a tree instead of from a
    // mesh or handed over column by column.
    //
    // **`flow` joins it too** (2026-08-17), `partition`'s pattern one family
    // over: it lays each stage's slots itself — sides on the slotted axis,
    // stacked intervals on the measured one — so like the others it satisfies
    // the mark on its own.
    //
    // **`cluster` `Combines` and supplies neither** (2026-08-17): a tile
    // plot's cells come from its categorical axes and its measurement from
    // `color`, and what the cluster adds is the *order* of the leaf axis's
    // slots — the seriated heatmap. First of a third kind on this row, so
    // it is pinned beside the reductions rather than folded into a group.
    for t in USER_TRANSFORMS {
        let expect = if matches!(t, Transform::Bounds | Transform::Bin | Transform::Density
                                    | Transform::Contour | Transform::Partition | Transform::Flow) {
            TransformLegality::Required
        } else if matches!(t, Transform::Count | Transform::Proportion) {
            TransformLegality::Combines
        } else if t == Transform::Cluster {
            TransformLegality::Combines
        // A region on the cube's floor (spec §15, ruled 2026-12-10).
        } else if t == Transform::Floor {
            TransformLegality::Combines
        } else if crate::transform::has_reduction(std::slice::from_ref(&t)) {
            TransformLegality::Combines
        } else {
            TransformLegality::None
        };
        assert_eq!(mark_takes_transform(&Mark::Zone, &t), expect,
            "`zone * {}` is wrong in the grid", transform_name(&t));
    }
    // The flow family's refusals, each with its direction (spec §15, the flow
    // entry). The grid row itself is pinned in the loop above; these pin the
    // sentence-level rules a reader will actually hit.
    {
        // A mark with no reading is sent to the three that have one.
        let d = check(&PlotSpec::new().data("t")
            .layer(Layer::new(Mark::Bar).flow(&["continent", "region"])), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("ribbon * flow") && x.message.contains("zone * flow")
            && x.message.contains("label(name)")),
            "a bar under flow is directed to the three readers: {:?}", msgs(&d));

        // One column has no between.
        let d = check(&PlotSpec::new().data("t")
            .layer(Layer::new(Mark::Ribbon).flow(&["continent"])), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("at least two stage columns")),
            "one stage is refused: {:?}", msgs(&d));

        // A categorical `x` has nothing left to say under a transform that
        // draws its own domain, and the refusal names both directions.
        let d = check(&PlotSpec::new().data("t").x("continent")
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("reorder `flow(...)`'s arguments")
            && x.message.contains("top to bottom")),
            "a category on x under flow is refused with direction: {:?}", msgs(&d));

        // A numeric `x` with no `y` is the count, and the flow runs top to
        // bottom (2026-10-02): orientation read off the bindings.
        let d = check(&PlotSpec::new().data("t").x("gdp")
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "x(gdp) runs the flow down: {:?}", msgs(&d));

        // The count on both axes is two weights for one path.
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("both `x(gdp)` and `y(life)` are bound")),
            "{:?}", msgs(&d));

        // A band's color from a number is refused: a band carries many rows,
        // and a number differs among them. A column of categories that is not
        // a stage splits the band instead (2026-10-03).
        let mut l = Layer::new(Mark::Ribbon).flow(&["continent", "region"]);
        l.encodings.insert(Channel::Color, ChannelDef::field("gdp"));
        let d = check(&PlotSpec::new().data("t").layer(l), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("needs a categorical")),
            "a numeric color on the bands is refused: {:?}", msgs(&d));
        assert_eq!(d.iter().filter(|x| x.is_fatal()).count(), 1, "said once: {:?}", msgs(&d));

        // A column of categories that is not a stage splits each band, so it
        // is accepted on the bands (2026-10-03).
        let three = HashMap::from([("t".to_string(), DataFrame::new()
            .with_str("a", vec!["p".into(), "p".into(), "q".into()])
            .with_str("b", vec!["u".into(), "v".into(), "u".into()])
            .with_str("c", vec!["x".into(), "y".into(), "x".into()])
            .with_float("n", vec![1.0, 2.0, 3.0]))]);
        let mut l = Layer::new(Mark::Ribbon).flow(&["a", "b"]);
        l.encodings.insert(Channel::Color, ChannelDef::field("c"));
        let d = check(&PlotSpec::new().data("t").y("n").layer(l), &three);
        assert!(!d.iter().any(|x| x.is_fatal()),
            "a color of categories splits the bands: {:?}", msgs(&d));

        // The slots take their paint from `style()`, never from a mapping.
        let mut l = Layer::new(Mark::Zone).flow(&["continent", "region"]);
        l.encodings.insert(Channel::Color, ChannelDef::field("continent"));
        let d = check(&PlotSpec::new().data("t").layer(l), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("does not combine")),
            "a mapped color on the slots is refused: {:?}", msgs(&d));

        // Polar is the chord diagram and refuses as unbuilt, not as wrong.
        let d = check(&PlotSpec::new().data("t")
            .coord(CoordSpace::Polar(crate::ir::PolarView::default()))
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Unsupported
            && x.message.contains("chord")),
            "flow in polar is unsupported toward the chord: {:?}", msgs(&d));

        // And the well-formed sentence passes with nothing bound at all:
        // the transform supplies both positions (Law 7 stands down).
        let d = check(&PlotSpec::new().data("t")
            .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"])), &data());
        assert!(d.iter().all(|x| x.kind != DiagnosticKind::Illegal
            && x.kind != DiagnosticKind::Unsupported),
            "a bare ribbon * flow is a complete syllable: {:?}", msgs(&d));

        // A stage named twice fell on the first, adjacent or not, in silence.
        for stages in [["continent", "continent", "region"], ["continent", "region", "continent"]] {
            for mark in [Mark::Zone, Mark::Ribbon, Mark::Text] {
                let d = check(&PlotSpec::new().data("t")
                    .layer(Layer::new(mark.clone()).flow(&stages)), &data());
                assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                    && x.message.contains("`continent` is named twice in `flow()`")),
                    "{mark:?} * flow{stages:?} was not refused: {:?}", msgs(&d));
            }
        }
    }

    // The network family's refusals, each with its direction (spec §15, the
    // network entry). The grid rows are pinned by the generated matrices;
    // these pin the sentence-level rules a reader will actually hit.
    {
        let net = || CoordSpace::Network(crate::ir::NetworkView::default());

        // A mark with no reading is sent to the three that have one.
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Bar).layout("continent", "region")), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("edge * layout") && x.message.contains("label(name)")),
            "a bar under layout is directed to the three readers: {:?}", msgs(&d));

        // A layout outside the network is refused toward it.
        let d = check(&PlotSpec::new().data("t")
            .layer(Layer::new(Mark::Edge).layout("continent", "region")), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("+ network()")),
            "a layout outside the space is sent to network(): {:?}", msgs(&d));

        // An edge with no layout has nothing to draw, in every space. It drew
        // an empty panel with made-up axes and said nothing.
        let bare = "an `edge` with no `layout` has nothing to draw";
        let cube = CoordSpace::Space(crate::ir::SpaceView::default());
        for coord in [CoordSpace::default(), cube] {
            let d = check(&PlotSpec::new().data("t").coord(coord.clone())
                .channel(Channel::Color, "continent")
                .layer(Layer::new(Mark::Edge)), &data());
            assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains(bare)
                && x.message.contains("edge * layout(<from>, <to>) + network()")),
                "a bare edge in {coord:?} was not refused: {:?}", msgs(&d));
        }
        // In a network no layer feeds, the network's own refusal says it, once.
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Edge)), &data());
        assert!(d.iter().any(|x| x.message.contains("nothing here carries one"))
                && !d.iter().any(|x| x.message.contains(bare)),
                "a bare edge in an unfed network is refused once: {:?}", msgs(&d));
        // In a network another layer feeds, the bare edge is still refused.
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Point).layout("continent", "region"))
            .layer(Layer::new(Mark::Edge)), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(bare)),
            "a bare edge beside a fed network was not refused: {:?}", msgs(&d));

        // A bound position has nothing left to say; the cube is the space's.
        let d = check(&PlotSpec::new().data("t").coord(net()).x("gdp")
            .layer(Layer::new(Mark::Edge).layout("continent", "region")), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("space(turn = 30, tilt = 25)")),
            "a bound x under layout is refused toward the cube: {:?}", msgs(&d));

        // The space with no layout in it spells the syllable.
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Point)), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("edge * layout(from, to) + network()")),
            "an empty network names the syllable: {:?}", msgs(&d));

        // A node aesthetic must name what a node has.
        let mut l = Layer::new(Mark::Point).layout("continent", "region");
        l.encodings.insert(Channel::Color, ChannelDef::field("gdp"));
        let d = check(&PlotSpec::new().data("t").coord(net()).layer(l), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("`name`") && x.message.contains("`degree`")),
            "a node maps only what a node has: {:?}", msgs(&d));

        // And so must its text: an edge column drew an empty `text` layer,
        // silently, because `label` was left out of the question.
        let named = |field: &str| {
            let mut l = Layer::new(Mark::Text).layout("continent", "region");
            l.encodings.insert(Channel::Label, ChannelDef::field(field));
            check(&PlotSpec::new().data("t").coord(net()).layer(l), &data())
        };
        let d = named("continent");
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("`label(continent)`")
            && x.message.contains("`label(name)`")),
            "a label naming an edge column is refused toward `name`: {:?}", msgs(&d));
        for ok in [crate::transform::NODE_NAME, crate::transform::NODE_DEGREE] {
            let d = named(ok);
            assert!(d.iter().all(|x| x.kind != DiagnosticKind::Illegal),
                "`label({ok})` names what a node has: {:?}", msgs(&d));
        }

        // A self-loop is refused with its count and its direction.
        let looped = HashMap::from([("t".to_string(), DataFrame::new()
            .with_str("continent", vec!["Asia".into(), "Asia".into()])
            .with_str("region", vec!["Asia".into(), "North".into()]))]);
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Edge).layout("continent", "region")), &looped);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("connect a node to itself")),
            "a self-loop is refused: {:?}", msgs(&d));

        // And the well-formed syllable passes with nothing bound at all.
        let d = check(&PlotSpec::new().data("t").coord(net())
            .layer(Layer::new(Mark::Edge).layout("continent", "region"))
            .layer(Layer::new(Mark::Point).layout("continent", "region")), &data());
        assert!(d.iter().all(|x| x.kind != DiagnosticKind::Illegal
            && x.kind != DiagnosticKind::Unsupported),
            "the network's minimum syllable is complete: {:?}", msgs(&d));

        // Names in the cube are drawn, by the text writer every cube uses.
        let d = check(&PlotSpec::new().data("t")
            .coord(CoordSpace::Space(crate::ir::SpaceView { turn: 30.0, tilt: 25.0 }))
            .layer(Layer::new(Mark::Edge).layout("continent", "region"))
            .layer(Layer::new(Mark::Text).layout("continent", "region")), &data());
        assert!(d.iter().all(|x| !x.is_fatal()),
            "text in the network's cube is drawn: {:?}", msgs(&d));
    }

    // **The node table** (ruled 2026-12-11): a layer reading one row per node,
    // placed by another layer's edges. Each refusal, with its direction, and the
    // well-formed sentence that draws.
    {
        let net = || CoordSpace::Network(crate::ir::NetworkView::default());
        let edges = || DataFrame::new()
            .with_str("from", vec!["Ann".into(), "Ann".into(), "Bob".into()])
            .with_str("to", vec!["Bob".into(), "Cy".into(), "Cy".into()]);
        let tables = |nodes: DataFrame| HashMap::from([
            ("links".to_string(), edges()), ("people".to_string(), nodes)]);
        let people = || DataFrame::new()
            .with_str("who", vec!["Ann".into(), "Bob".into(), "Cy".into(), "Dee".into()])
            .with_str("team", vec!["a".into(), "a".into(), "b".into(), "b".into()])
            .with_float("age", vec![30.0, 40.0, 50.0, 60.0]);
        let sentence = |node: Layer| PlotSpec::new().data("links").coord(net())
            .layer(Layer::new(Mark::Edge).layout("from", "to"))
            .layer(node.data("people"));
        let colored = || {
            let mut l = Layer::new(Mark::Point).node_layout("who");
            l.encodings.insert(Channel::Color, ChannelDef::field("team"));
            l.encodings.insert(Channel::Size, ChannelDef::field("age"));
            l
        };

        // The well-formed sentence: any column of the node table, and `degree`.
        let d = check(&sentence(colored()), &tables(people()));
        assert!(d.iter().all(|x| !x.is_fatal()), "a node table draws: {:?}", msgs(&d));
        let mut by_degree = Layer::new(Mark::Point).node_layout("who");
        by_degree.encodings.insert(Channel::Size, ChannelDef::field("degree"));
        let d = check(&sentence(by_degree), &tables(people()));
        assert!(d.iter().all(|x| !x.is_fatal()), "`degree` on a node table: {:?}", msgs(&d));
        let mut labeled = Layer::new(Mark::Text).node_layout("who");
        labeled.encodings.insert(Channel::Label, ChannelDef::field("who"));
        let d = check(&sentence(labeled), &tables(people()));
        assert!(d.iter().all(|x| !x.is_fatal()), "a node table's text: {:?}", msgs(&d));

        // `name` is not written for a node table: the key column is the name.
        let mut by_name = Layer::new(Mark::Text).node_layout("who");
        by_name.encodings.insert(Channel::Label, ChannelDef::field("name"));
        let d = check(&sentence(by_name), &tables(people()));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("write `label(who)`")),
            "`label(name)` on a node table is sent to the key: {:?}", msgs(&d));

        // An edge's name missing from the node table, listed.
        let short = DataFrame::new().with_str("who", vec!["Ann".into(), "Bob".into()]);
        let d = check(&sentence(Layer::new(Mark::Point).node_layout("who")), &tables(short));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("have no row in `people`")
            && x.message.contains("`Cy`")),
            "a name the node table lacks is refused by name: {:?}", msgs(&d));

        // A name on two rows.
        let twice = DataFrame::new().with_str("who",
            vec!["Ann".into(), "Bob".into(), "Cy".into(), "Bob".into()]);
        let d = check(&sentence(Layer::new(Mark::Point).node_layout("who")), &tables(twice));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("more than one row")
            && x.message.contains("`Bob`")),
            "a node on two rows is refused: {:?}", msgs(&d));

        // A row with no name is left out, and said.
        let blank = DataFrame::new().with_str("who",
            vec!["Ann".into(), "Bob".into(), "Cy".into(), "".into()]);
        let d = check(&sentence(Layer::new(Mark::Point).node_layout("who")), &tables(blank));
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
            && x.message.contains("1 of 4 row(s) of the node table")),
            "a row with no name is counted: {:?}", msgs(&d));

        // A `degree` of the table's own collides with the layout's.
        let d = check(&sentence(Layer::new(Mark::Point).node_layout("who")),
            &tables(people().with_float("degree", vec![1.0; 4])));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("called `degree`")),
            "a table's own `degree` is refused: {:?}", msgs(&d));

        // The key: missing, or a measurement.
        for (key, says) in [("nobody", "does not have"), ("age", "continuous column")] {
            let d = check(&sentence(Layer::new(Mark::Point).node_layout(key)), &tables(people()));
            assert!(d.iter().any(|x| x.is_fatal() && x.message.contains(says)),
                "`layout({key})`: {:?}", msgs(&d));
        }

        // No edges to place by.
        let d = check(&PlotSpec::new().data("people").coord(net())
            .layer(Layer::new(Mark::Point).node_layout("who")), &tables(people()));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("edge * layout(<from>, <to>)")
            && x.message.contains("which no layer names")),
            "a node table alone is refused toward the edges: {:?}", msgs(&d));

        // An `edge` given one column, refused once.
        let d = check(&PlotSpec::new().data("links").coord(net())
            .layer(Layer::new(Mark::Edge).node_layout("from")), &tables(people()));
        let fatal: Vec<_> = d.iter().filter(|x| x.is_fatal()).collect();
        assert!(fatal.len() == 1 && fatal[0].message.contains("an `edge` connects two"),
            "an edge on one column is refused once: {:?}", msgs(&d));

        // Two sets of edges give a node table two placements.
        let d = check(&sentence(Layer::new(Mark::Point).node_layout("who"))
            .layer(Layer::new(Mark::Edge).layout("to", "from")), &tables(people()));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("two sets of")),
            "two edge layouts beside a node table: {:?}", msgs(&d));

        // An edge table's node layer is sent to the node table for its columns.
        let mut l = Layer::new(Mark::Point).layout("from", "to");
        l.encodings.insert(Channel::Color, ChannelDef::field("from"));
        let d = check(&PlotSpec::new().data("links").coord(net()).layer(l), &tables(people()));
        assert!(d.iter().any(|x| x.is_fatal()
            && x.message.contains("point * layout(<name column>)")),
            "the old node refusal names the node table: {:?}", msgs(&d));
    }

    // A zone on two *continuous* positions with no transform has nothing to
    // bound it, and the refusal offers every route out of that. Unevenly spaced:
    // a grid's numbers are cells (ruled 2026-12-12).
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone)), &scatter_data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("bounds") && x.message.contains("bin")
        && x.message.contains("categorical position")),
        "a bare zone is told every way to give it sides: {:?}", msgs(&d));
}

/// **A flat `zone` with `group` is told every way it gets its sides**, read off
/// the grid: typed out, the list named `bounds`, `bin` and `density` and left out
/// `partition` and `flow`. A tally is not one of them (ruled 2026-12-16): `count`
/// and `proportion` count into the cells the positions own.
#[test]
fn a_flat_zone_with_group_names_every_transform_that_gives_it_sides() {
    // A zone with no transform: a cut is answered in its own words (ruled 2026-12-11).
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).encode(Channel::Group, "continent")), &data());
    let said = d.iter().find(|x| x.message.contains("`group(continent)` gathers many rows"))
        .map(|x| x.message.clone()).unwrap_or_else(|| panic!("not refused: {:?}", msgs(&d)));
    let required: Vec<_> = USER_TRANSFORMS.iter()
        .filter(|t| mark_takes_transform(&Mark::Zone, t) == TransformLegality::Required)
        .collect();
    assert_eq!(required.len(), 6, "the zone's required transforms moved: {required:?}");
    for t in required {
        assert!(said.contains(&format!("`{}`", transform_name(t))), "{} missing: {said}",
            transform_name(t));
    }
    assert!(said.contains("the slots a position owns (a category, a date, or numbers that \
        are evenly spaced)"), "{said}");
}

// -- partition ---------------------------------------------------------

/// A hierarchy table, laid out the way the book's is: two branches, one of
/// which reaches a third level and one of which does not.
fn tree_data() -> HashMap<String, DataFrame> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("group", s(&["A", "A", "B"]))
            .with_str("item", s(&["p", "q", "r"]))
            .with_str("detail", s(&["deep", "", ""]))
            .with_float("amount", vec![1.0, 2.0, 3.0])
            .with_float("gdp", vec![1.0, 2.0, 3.0]),
    )])
}
fn part(mark: Mark) -> Layer {
    Layer::new(mark).partition(&["group", "item", "detail"])
}

/// **Two readers, which is what makes it a transform.** A transform legal on
/// exactly one mark is that mark's business wearing a transform's name (§5's
/// growth test read from the other end), so the row is pinned from both sides:
/// `zone` takes the four edges and `text` the center, and every other mark is
/// refused toward them.
#[test]
fn a_partition_is_read_by_two_marks_and_refused_by_the_rest() {
    for m in &ALL_MARKS {
        let expect = match m {
            Mark::Zone => TransformLegality::Required,
            Mark::Text => TransformLegality::Combines,
            _ => TransformLegality::None,
        };
        assert_eq!(mark_takes_transform(m, &Transform::Partition), expect,
            "`{} * partition` is wrong in the grid", mark_name(m));
    }
    let d = check(&PlotSpec::new().data("t").x("amount")
        .layer(part(Mark::Bar)), &tree_data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("region")
        && x.message.contains("zone") && x.message.contains("text")),
        "a mark with no region reading is sent to the two that have one: {:?}", msgs(&d));
}

/// A negative weight has no share, region or thickness, so `partition` and
/// `flow` refuse it as `nest()` does. Both transforms clamped it to 0 and drew
/// a plot whose parts no longer summed to the table, with nothing said.
#[test]
fn a_negative_weight_is_refused_by_a_partition_and_a_flow() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("a", s(&["p", "p", "q"]))
            .with_str("b", s(&["u", "v", "u"]))
            .with_float("w", vec![3.0, -2.0, 4.0]),
    )]);
    let refused = |spec: PlotSpec, wanted: &str| {
        let out = check(&spec, &tables);
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains(wanted) && d.message.contains("has negative values")),
            "wanted {wanted:?}: {:?}", msgs(&out));
    };
    refused(PlotSpec::new().data("t").x("w").layer(Layer::new(Mark::Zone).partition(&["a", "b"])),
            "`x(w)` weighs each branch");
    refused(PlotSpec::new().data("t").y("w").layer(Layer::new(Mark::Ribbon).flow(&["a", "b"])),
            "`y(w)` weighs each path");
}

/// Rows that share an `x` are all joined there, in table order, before the
/// stroke moves on; `area` and `step` say so as `line` does, and only when it
/// happens.
#[test]
fn an_area_or_step_through_rows_at_one_x_says_it_zigzags() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("c", s(&["a", "a", "a", "b", "b"]))
            .with_float("v", vec![1.0, 3.0, 2.0, 4.0, 1.0])
            .with_str("k", s(&["p", "q", "r", "p", "q"])),
    )]);
    let said = |layer: Layer| check(&PlotSpec::new().data("t").x("c").y("v").layer(layer), &tables)
        .into_iter().find(|d| d.message.contains("before it moves to the next value"));
    for mark in [Mark::Line, Mark::Area, Mark::Step] {
        let d = said(Layer::new(mark.clone())).expect("rows at one x, joined");
        assert_eq!(d.kind, DiagnosticKind::Assumption);
        assert!(d.message.contains("up to 3 rows"), "{}", d.message);
        assert!(said(Layer::new(mark.clone()).encode(Channel::Color, "k")).is_none());
        assert!(said(Layer::new(mark).transform(Transform::Mean)).is_none());
    }
}

/// One series says nothing, however many rows it has, and neither does one
/// series per panel: the rows are counted where they are joined. `line` said it
/// on every series of more than five points, and once per panel under
/// `facet(country)`. A color of numbers ramps rather than splits, and is said.
#[test]
fn a_line_is_told_it_zigzags_only_where_rows_share_an_x() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("year", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
            .with_float("v", vec![1.0, 3.0, 2.0, 4.0, 3.0, 5.0, 2.0, 1.0, 4.0, 3.0, 5.0, 4.0])
            .with_float("w", (0..12).map(f64::from).collect())
            .with_str("country", s(&["a", "a", "a", "a", "a", "a", "b", "b", "b", "b", "b", "b"])),
    )]);
    let said = |spec: PlotSpec| check(&spec, &tables).into_iter()
        .find(|d| d.message.contains("before it moves to the next value"));
    let line = || PlotSpec::new().data("t").x("year").y("v");
    let one = PlotSpec::new().data("t").x("year").y("v")
        .layer(Layer::new(Mark::Line)).layer(Layer::new(Mark::Point));
    assert!(said(one.clone()).is_some(), "two countries' rows at each year are joined");
    let mut faceted = one;
    faceted.facet = Some(crate::ir::FacetSpec { col: Some("country".into()), ..Default::default() });
    assert!(said(faceted).is_none(), "one country per panel is one series");
    let ramped = said(line().layer(Layer::new(Mark::Line).encode(Channel::Color, "w")))
        .expect("a ramp does not split the rows");
    assert!(ramped.message.contains("`color(w)` is continuous")
            && ramped.message.contains("add `group(<field>)`"), "{}", ramped.message);
    let single: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new().with_float("year", (0..40).map(f64::from).collect())
            .with_float("v", (0..40).map(|i| f64::from(i % 7)).collect()),
    )]);
    assert!(check(&line().layer(Layer::new(Mark::Line)), &single).iter()
            .all(|d| !d.message.contains("before it moves to the next value")), "forty years of one series");
}

/// A split narrows the question rather than ending it: rows are counted within
/// each series. `color(species)` over a long table of measurements joined every
/// flower of a species at each measurement, and the note was silent because a
/// split existed (ruled 2026-10-24). A finer `group` answers it.
#[test]
fn rows_at_one_x_inside_a_series_are_said_and_name_the_split() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("m", s(&["a", "b", "a", "b", "a", "b", "a", "b"]))
            .with_float("cm", vec![1.0, 2.0, 1.5, 2.5, 3.0, 1.0, 3.5, 1.5])
            .with_str("species", s(&["s", "s", "s", "s", "v", "v", "v", "v"]))
            .with_str("flower", s(&["f1", "f1", "f2", "f2", "f3", "f3", "f4", "f4"])),
    )]);
    let said = |layer: Layer| check(&PlotSpec::new().data("t").x("m").y("cm").layer(layer), &tables)
        .into_iter().find(|d| d.message.contains("before it moves to the next value"));
    let d = said(Layer::new(Mark::Line).encode(Channel::Color, "species"))
        .expect("two flowers of one species share each measurement");
    assert_eq!(d.kind, DiagnosticKind::Assumption);
    assert!(d.message.contains("within each series `color(species)` makes, up to 2 rows of `line`")
        && d.message.contains("put the column that names the cases in `group(<field>)`")
        && !d.message.contains("nothing splits"), "{}", d.message);
    assert!(said(Layer::new(Mark::Line).encode(Channel::Color, "species")
        .encode(Channel::Group, "flower")).is_none(), "one flower per series");
    let both = said(Layer::new(Mark::Step).encode(Channel::Color, "species")
        .encode(Channel::Pattern, "species")).expect("two splits on one column are one split");
    assert!(both.message.contains("`color(species)` and `pattern(species)`")
        && both.message.contains("the outline passes through all of them"), "{}", both.message);
}

/// A rank stored as text turns a line, and each series is then joined rank by
/// rank, back and forth across the years. When each series holds one row per
/// `x`, the note names `path`, which joins the rows in table order; when a series
/// holds many rows at one `x`, it is several cases mixed and `group` stays the
/// advice. Only `line` is offered `path` (ruled 2026-10-24).
#[test]
fn a_turned_line_with_one_row_per_x_in_each_series_is_offered_path() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "ranks".to_string(),
        DataFrame::new()
            .with_float("year", vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0])
            .with_str("rank", s(&["1st", "2nd", "1st", "2nd", "1st", "2nd"]))
            .with_str("country", s(&["a", "a", "a", "b", "b", "b"])),
    ), (
        "mixed".to_string(),
        DataFrame::new()
            .with_float("cm", vec![1.0, 1.0, 2.0, 2.0])
            .with_str("m", s(&["a", "b", "a", "b"]))
            .with_str("species", s(&["s", "s", "s", "s"])),
    )]);
    let said = |table: &str, layer: Layer, x: &str, y: &str| {
        check(&PlotSpec::new().data(table).x(x).y(y).layer(layer), &tables)
            .into_iter().find(|d| d.message.contains("before it moves to the next value"))
    };
    let bump = said("ranks", Layer::new(Mark::Line).encode(Channel::Color, "country"), "year", "rank")
        .expect("each country is joined rank by rank");
    assert!(bump.message.contains("within each series `color(country)` makes")
        && bump.message.contains("`line` is read down `y` because `y(rank)` is categorical, and \
                                  each series has one row for each `x(year)`")
        && bump.message.contains("in the order the table holds them, use `path`")
        && !bump.message.contains("group(<field>)"), "{}", bump.message);
    // Turned, the rows at one rank run straight along it, in year order, so the
    // note says where they go and claims no zigzag inside the value.
    assert!(bump.message.contains("the stroke passes through all of them, in the order the table \
                                   holds them, before it moves to the next value")
        && !bump.message.contains("zigzag"), "{}", bump.message);
    let one = PlotSpec::new().data("ranks").x("year").y("rank")
        .layer(Layer::new(Mark::Line).encode(Channel::Group, "country"));
    assert!(check(&one, &tables).iter().any(|d| d.message.contains("each series has one row")),
            "a group is a split too");
    // One series alone: it has one row per year once the table holds one country.
    let single: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new().with_float("year", vec![1.0, 2.0, 3.0])
            .with_str("rank", s(&["1st", "2nd", "1st"])),
    )]);
    let alone = check(&PlotSpec::new().data("t").x("year").y("rank").layer(Layer::new(Mark::Line)), &single)
        .into_iter().find(|d| d.message.contains("before it moves to the next value")).expect("one series joined rank by rank");
    assert!(alone.message.contains("and nothing splits them")
        && alone.message.contains("and it has one row for each `x(year)`")
        && alone.message.contains("use `path`"), "{}", alone.message);
    // Several rows at one `x` inside a series are cases mixed: `group`, not `path`.
    let mixed = said("mixed", Layer::new(Mark::Line).encode(Channel::Color, "species"), "cm", "m")
        .expect("two cases share each measurement");
    assert!(mixed.message.contains("group(<field>)") && !mixed.message.contains("`path`"), "{}", mixed.message);
    // `path` replaces a line, not a staircase.
    let step = said("ranks", Layer::new(Mark::Step).encode(Channel::Color, "country"), "year", "rank")
        .expect("a step is joined rank by rank too");
    assert!(!step.message.contains("`path`"), "{}", step.message);
}

/// `bounds` draws its axis from its own two columns, so a category named on it
/// was never read, and the band drew one comb through every group. Refused, with
/// the splits that draw a band per group.
#[test]
fn a_category_on_the_axis_bounds_draws_is_refused() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("at", vec![1.0, 2.0, 1.0, 2.0])
            .with_float("zero", vec![0.0; 4])
            .with_float("height", vec![1.0, 3.0, 2.0, 1.0])
            .with_str("g", s(&["a", "a", "b", "b"])),
    )]);
    let ridge = |y: Option<&str>| {
        let mut spec = PlotSpec::new().data("t").x("at")
            .layer(Layer::new(Mark::Ribbon).bounds("zero", "height"));
        if let Some(y) = y { spec = spec.y(y); }
        check(&spec, &tables)
    };
    let out = ridge(Some("g"));
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`ribbon * bounds` draws its band")
        && d.message.contains("`group(g)`")), "{:?}", msgs(&out));
    assert!(!ridge(None).iter().any(Diagnostic::is_fatal), "{:?}", msgs(&ridge(None)));
}

/// **A partition is weighed by one position, either one** (2026-11-19). A weight on
/// `y` turns it, as a bar turns (`partition_turned`); before, it was refused toward
/// `x`. Two weights have no reading and are refused toward each; a weight on `y` in
/// `polar()` is valid grammar the engine does not draw; and a misspelled weight on
/// `y` is a missing column, as on `x`, not a silent tally.
#[test]
fn a_partition_is_weighed_by_one_position_either_one() {
    let fatal = |s: &PlotSpec| check(s, &tree_data()).into_iter().filter(Diagnostic::is_fatal)
        .collect::<Vec<_>>();
    // Either position draws, and the turn is read off the bindings.
    let across = PlotSpec::new().data("t").x("amount").layer(part(Mark::Zone));
    let down = PlotSpec::new().data("t").y("amount").layer(part(Mark::Zone));
    for s in [&across, &down] {
        assert!(fatal(s).is_empty(), "{:?}", msgs(&fatal(s)));
    }
    assert!(!partition_turned(&across, &across.layers[0]));
    assert!(partition_turned(&down, &down.layers[0]));
    // `depth` is never the weight: it names the axis the transform writes, so
    // `x(depth)` alone is a turned tally and `y(depth)` beside `x(amount)` is not.
    let tally = PlotSpec::new().data("t").x("depth").layer(part(Mark::Zone));
    assert!(fatal(&tally).is_empty() && partition_turned(&tally, &tally.layers[0]));
    let hole = PlotSpec::new().data("t").x("amount").y("depth").layer(part(Mark::Zone));
    assert!(fatal(&hole).is_empty() && !partition_turned(&hole, &hole.layers[0]));
    let turned_hole = PlotSpec::new().data("t").y("amount").x("depth").layer(part(Mark::Zone));
    assert!(fatal(&turned_hole).is_empty() && partition_turned(&turned_hole, &turned_hole.layers[0]));

    let both = PlotSpec::new().data("t").x("amount").y("amount").layer(part(Mark::Zone));
    let out = check(&both, &tree_data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("both weigh this partition")
        && d.message.contains("Keep `x(amount)`") && d.message.contains("or `y(amount)`")),
        "{:?}", msgs(&out));

    let mut bent = down.clone();
    bent.coord = crate::ir::CoordSpace::Polar(Default::default());
    let out = check(&bent, &tree_data());
    assert!(out.iter().any(|d| d.kind == DiagnosticKind::Unsupported
        && d.message.contains("weigh it on `x`: `x(amount)`")), "{:?}", msgs(&out));

    let misspelled = PlotSpec::new().data("t").y("amuont").layer(part(Mark::Zone));
    assert!(!fatal(&misspelled).is_empty(), "a misspelled weight on `y` is refused");
}

/// A partition places its own nodes, so neither position has to be named —
/// Law 7's relaxation in `rule`'s and `zone`'s *constitutive* family rather
/// than the bar's conditional one.
#[test]
fn a_partition_needs_no_position_bound() {
    let d = check(&PlotSpec::new().data("t").layer(part(Mark::Zone)), &tree_data());
    assert!(!d.iter().any(|x| x.is_fatal()),
        "a partition supplies both positions: {:?}", msgs(&d));
    // And `text` reads it too, naming each node where the same computation
    // put it — the second reader, drawn rather than merely allowed.
    let d = check(&PlotSpec::new().data("t")
        .layer(part(Mark::Text).encode(Channel::Label, "name")), &tree_data());
    assert!(!d.iter().any(|x| x.is_fatal()),
        "`text * partition + label(name)` names an output column: {:?}", msgs(&d));
}

/// `partition * proportion` is legal wherever `--rules` says it is: on both
/// readers, nested and crossed, measured or tallied. It divides the measure axis
/// by its total, so neither mark's rules may read it as a tally of cells, which
/// is what refused it as a tile plot with no `y()` and `text` as a summary.
#[test]
fn a_partition_takes_proportion_on_both_of_its_readers() {
    let levels = ["group", "item", "detail"];
    for cross in [false, true] {
        for measured in [true, false] {
            let with = |mark: Mark| {
                let l = Layer::new(mark);
                let l = if cross { l.partition_crossed(&levels) } else { l.partition(&levels) };
                l.transform(Transform::Proportion)
            };
            let spec = PlotSpec::new().data("t");
            let spec = if measured { spec.x("amount") } else { spec };
            let d = check(&spec
                .layer(with(Mark::Zone).encode(Channel::Color, "group"))
                .layer(with(Mark::Text).encode(Channel::Label, "name")), &tree_data());
            assert!(!d.iter().any(|x| x.is_fatal()),
                "cross = {cross}, measured = {measured}: {:?}", msgs(&d));
        }
    }
}

/// The two transforms that fill the scale job divide by different totals, so
/// the refusal names each by what it divides by, whichever is written first,
/// and spells `stack(share = TRUE)` out, since plain `stack` divides nothing.
/// Each way out is a sentence that draws: with nothing else measuring, the
/// pile's share has to count.
#[test]
fn proportion_beside_a_filled_pile_is_refused_toward_two_sentences_that_draw() {
    let share = |l: Layer| Layer {
        stack: Some(crate::ir::StackSpec { share: Some(true), baseline: None }),
        ..l
    };
    for (ts, head) in [
        (vec![Transform::Proportion, Transform::Stack], "`bar * proportion * stack`, with the `stack` asked for shares"),
        (vec![Transform::Stack, Transform::Proportion], "`bar * stack * proportion`, with the `stack` asked for shares"),
    ] {
        let layer = ts.iter().fold(Layer::new(Mark::Bar), |l, t| l.transform(t.clone()));
        let d = check(&PlotSpec::new().data("t").x("group")
            .layer(share(layer).encode(Channel::Color, "item")), &tree_data());
        let m = msgs(&d).join("\n");
        assert!(m.contains(head), "the head names the filled pile: {m}");
        assert!(m.contains("`proportion` divides it into shares of the whole plot \
            and the `stack` into shares of each pile"), "{m}");
        assert!(m.contains("`bar * proportion * stack` for shares of the whole plot")
            && m.contains("`bar * count * stack` with its `share` set to true for shares within each pile")
            && !m.contains("TRUE"), "the ways out draw: {m}");
    }
    // With a measurement of its own, both ways out keep it.
    let layer = Layer::new(Mark::Bar).transform(Transform::Sum)
        .transform(Transform::Proportion).transform(Transform::Stack);
    let d = check(&PlotSpec::new().data("t").x("group").y("amount")
        .layer(share(layer).encode(Channel::Color, "item")), &tree_data());
    let m = msgs(&d).join("\n");
    assert!(m.contains("`bar * sum * proportion * stack`")
        && m.contains("`bar * sum * stack` with its `share` set to true"), "{m}");
    // A cut and the summary inside it are both kept, in the order written.
    let layer = Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean)
        .transform(Transform::Proportion).transform(Transform::Stack);
    let d = check(&PlotSpec::new().data("t").x("amount").y("gdp")
        .layer(share(layer).encode(Channel::Color, "item")), &tree_data());
    let m = msgs(&d).join("\n");
    assert!(m.contains("`bar * bin * mean * proportion * stack`")
        && m.contains("`bar * bin * mean * stack` with its `share` set to true"), "{m}");
}

/// What a check says about the *sentence*, leaving out the one note that reads the
/// rows: the shared test table's `gdp` holds 1, 2 and 3, each once, so any summary
/// grouped by it is truthfully told its groups are single rows. The tests that
/// pin a sentence as legal and unremarked are about the sentence, not that table.
fn about_the_sentence(d: Vec<Diagnostic>) -> Vec<Diagnostic> {
    d.into_iter().filter(|x| !x.message.contains("every group holds a single row")).collect()
}

/// The splitting channels a mark is advised and relaxed by are the ones it takes:
/// a bar's are `color`, `pattern` and, since 2026-10-09, `group`, never `shape`,
/// which it refuses. So the `dodge` refusal names those three, and `pattern`
/// alone divides a one-slot bar as `color` does (Law 2).
#[test]
fn a_bar_is_split_and_advised_by_the_channels_it_takes() {
    assert_eq!(splitting_channels(&Mark::Bar),
               vec![Channel::Color, Channel::Pattern, Channel::Group]);
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean).transform(Transform::Dodge)), &data());
    let m = msgs(&d).join("\n");
    assert!(m.contains("Add `color(region)`, `pattern(region)`, or `group(region)`")
        && !m.contains("shape("), "{m}");
    let one_slot = |ch: Channel| Layer::new(Mark::Bar).transform(Transform::Count)
        .transform(Transform::Stack).encode(ch, "region");
    assert!(divides_one_slot(&one_slot(Channel::Pattern)), "a hatched pile has one slot");
    assert!(divides_one_slot(&one_slot(Channel::Color)));
    let d = check(&PlotSpec::new().data("t").layer(one_slot(Channel::Pattern)), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
}

/// A brush draws on a plain or a dodged bar (2026-10-09), and on a stacked
/// bar only where `stack` left the column alone: the stacked measure holds
/// each segment's running top, so a bound on it, or a drag over the
/// positions, would select by where the pile reached while the page counts
/// the table's own values. Refused in the shared Unsupported words.
#[test]
fn a_bar_is_brushed_except_on_the_measure_a_stack_piles() {
    let slots = || PlotSpec::new().data("t").x("continent").y("life");
    let at = |f: &str| crate::ir::BrushDef::new(f).at(4.0, 5.5);
    for layer in [
        Layer::new(Mark::Bar),
        Layer::new(Mark::Bar).transform(Transform::Dodge).encode(Channel::Color, "region"),
    ] {
        let d = check(&slots().layer(layer).brush(at("life")), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));
    }
    let pile = || Layer::new(Mark::Bar).transform(Transform::Stack).encode(Channel::Color, "region");
    for brush in [at("life"), crate::ir::BrushDef::new("")] {
        let d = check(&slots().layer(pile()).brush(brush), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Unsupported
            && x.message.contains("valid grammar") && x.message.contains("does not draw")
            && x.message.contains("running total") && x.message.contains("`brush(continent")),
            "{:?}", msgs(&d));
    }
    let mut on_slot = crate::ir::BrushDef::new("continent");
    on_slot.levels = Some(vec!["Asia".into()]);
    let d = check(&slots().layer(pile()).brush(on_slot), &data());
    assert!(!d.iter().any(|x| x.message.contains("running total")), "{:?}", msgs(&d));
}

/// `group` on a `bar` or a `point` splits what a statistic gathers, or what
/// `dodge` (and, on a bar, `stack`) arranges (2026-10-09). A bare one would
/// change nothing, so it is refused toward a statistic or `color`, never
/// accepted and dropped (§12). `jitter` reads no split, so it does not count.
#[test]
fn group_on_a_bar_or_a_point_splits_a_statistic_and_a_bare_one_is_refused() {
    let slots = || PlotSpec::new().data("t").x("continent").y("life");
    for layer in [
        Layer::new(Mark::Bar).transform(Transform::Mean).transform(Transform::Dodge),
        Layer::new(Mark::Bar).transform(Transform::Mean),
        Layer::new(Mark::Bar).transform(Transform::Dodge),
        Layer::new(Mark::Point).transform(Transform::Mean),
        Layer::new(Mark::Point).transform(Transform::Dodge),
    ] {
        let d = check(&slots().layer(layer.clone().encode(Channel::Group, "region")), &data());
        assert!(!d.iter().any(|x| x.is_fatal()), "{:?}: {:?}", layer.transforms, msgs(&d));
    }
    let pile = Layer::new(Mark::Bar).transform(Transform::Count).transform(Transform::Stack)
        .encode(Channel::Group, "region");
    let d = check(&PlotSpec::new().data("t").x("continent").layer(pile), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "{:?}", msgs(&d));

    // `dodge` is offered first: a table with one row per bar is the commonest way
    // here. On a scatterplot a point has no slot to dodge in, so only `color`
    // and `shape` are.
    for (layer, offers) in [
        (Layer::new(Mark::Bar), "Add `dodge` to set the bars of each `region` side by side"),
        (Layer::new(Mark::Point), "Add `dodge` to set the points of each `region`"),
        (Layer::new(Mark::Point).transform(Transform::Jitter), "`point * mean`"),
    ] {
        let d = check(&slots().layer(layer.encode(Channel::Group, "region")), &data());
        let m = msgs(&d).join("\n");
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("would change nothing")
            && x.message.contains(offers)
            && x.message.contains("map `region` to `color`")), "{m}");
        assert!(!m.contains("cannot be bound"), "the old refusal is gone: {m}");
    }
    let d = check(&base().layer(Layer::new(Mark::Point).encode(Channel::Group, "region")), &data());
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("needs a categorical axis")
        && x.message.contains("`color` or `shape`") && !x.message.contains("dodge`,")),
        "{:?}", msgs(&d));
}

/// A summary whose every group is one row draws the rows themselves and says
/// so, drawn as asked (§12's standing rule, read off the rows). It stays quiet
/// on a category, on a key whose values repeat, after a `bin`, and on a date.
#[test]
fn a_summary_of_one_row_groups_draws_the_rows_and_says_so() {
    let note = |spec: PlotSpec, d: &HashMap<String, DataFrame>| -> Vec<String> {
        check(&spec, d).into_iter()
            .filter(|x| x.kind == DiagnosticKind::Assumption
                && x.message.contains("every group holds a single row"))
            .map(|x| x.message)
            .collect()
    };
    let d = data(); // `gdp` holds 1, 2 and 3, each once
    let on = |key: &str, t: Transform| PlotSpec::new().data("t").x(key).y("life")
        .layer(Layer::new(Mark::Bar).transform(t));
    let m = note(on("gdp", Transform::Mean), &d);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("`bar * mean` groups the rows by their value of `gdp`")
        && m[0].contains("`bar * bin * mean`") && m[0].contains("Drawn as asked."), "{m:?}");
    let c = note(PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count)), &d);
    assert!(c.len() == 1 && c[0].contains("every count is 1")
        && c[0].contains("`bar * bin + x(gdp)`"), "{c:?}");

    assert!(note(on("continent", Transform::Mean), &d).is_empty(), "a category");
    let repeats = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("gdp", vec![1.0, 1.0, 2.0]).with_float("life", vec![4.0, 5.0, 6.0]))]);
    assert!(note(on("gdp", Transform::Mean), &repeats).is_empty(), "a key that repeats");
    let cut = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean));
    assert!(note(cut, &d).is_empty(), "a cut");
    let days = HashMap::from([("t".to_string(), DataFrame::new()
        .with_time("gdp", vec![0.0, 86_400.0, 172_800.0], crate::time::TimeUnit::Day)
        .with_float("life", vec![4.0, 5.0, 6.0]))]);
    assert!(note(on("gdp", Transform::Mean), &days).is_empty(), "a date");
    // A layer refused for something else has one message, the refusal. (It was
    // `line * mean + y(continent)` until a category on `y` turned the line.)
    let refused = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean).encode(Channel::Shape, "continent"));
    let all = check(&refused, &d);
    assert!(all.iter().any(|x| x.is_fatal()), "the premise: {:?}", msgs(&all));
    assert!(note(refused, &d).is_empty(), "a refused layer");
}

/// A whole-picture layout takes no second transform, and it is told so in its
/// own terms rather than in the per-job sentences, which describe cells and
/// piles a layout does not have.
#[test]
fn a_layout_beside_another_transform_is_refused_in_its_own_terms() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let d = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("a", s(&["p", "q"]))
            .with_str("b", s(&["u", "v"]))
            .with_float("n", vec![1.0, 2.0]),
    )]);
    for t in [Transform::Proportion, Transform::Mean] {
        let out = check(&PlotSpec::new().data("t").y("n")
            .layer(Layer::new(Mark::Ribbon).flow(&["a", "b"]).transform(t.clone())), &d);
        let m = msgs(&out).join("\n");
        assert!(m.contains("gives `flow` a second transform, and `flow` takes none")
            && !m.contains("shares of the whole plot") && !m.contains("measures each cell twice"),
            "{t:?}: {m}");
    }
}

/// The one genuine ambiguity, refused rather than defaulted — Law 5, and the
/// ruling `bin(30, width = 5)` set. plotly picks a side here
/// (`branchvalues="remainder"`); gog will not, because the arithmetic is the
/// accounts' and not the grammar's.
#[test]
fn an_interior_node_with_its_own_value_is_refused_with_direction() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let d = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_str("group", s(&["A", "A"]))
            .with_str("item", s(&["", "p"]))
            .with_float("amount", vec![5.0, 5.0]),
    )]);
    let out = check(&PlotSpec::new().data("t").x("amount")
        .layer(Layer::new(Mark::Zone).partition(&["group", "item"])), &d);
    assert!(out.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("value of its own")
        && x.message.contains("leaf")),
        "an interior value is refused and told where numbers belong: {:?}", msgs(&out));
}

/// A level is a **name** a branch shares; a number is what the branch is
/// weighed by. Refused here rather than by `check_distribution_axis`, whose
/// message would send the reader looking for a bin.
#[test]
fn a_numeric_level_is_refused_toward_the_measure() {
    let out = check(&PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Zone).partition(&["group", "gdp"])), &tree_data());
    assert!(out.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("is continuous") && x.message.contains("x(gdp)")),
        "a numeric level is refused toward `x()`: {:?}", msgs(&out));
}

#[test]
fn a_categorical_position_bounds_a_zone_and_a_continuous_one_does_not() {
    // Spec §5's fourth extent description, which is the whole of the tile plot:
    // **a category owns a slot, a number is a point.** Nothing else changes —
    // no transform, no channel, no new vocabulary — so the test is that one
    // sentence read off `check`, one axis at a time.
    let bare = |x: &str, y: &str| {
        check(&PlotSpec::new().data("t").x(x).y(y).layer(Layer::new(Mark::Zone)), &scatter_data())
            .iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains("nothing here says where its sides are"))
    };
    assert!(bare("gdp", "life"), "two numbers bound nothing: a point has no width");
    assert!(!bare("continent", "region"), "two categories are a mesh — the tile plot");
    // One category with the other axis **left unsaid** draws: bounded on the
    // categorical axis, spanning the panel on the other. That is `rule`'s
    // relaxation arriving a third time, the column highlight.
    let highlight = |x: Option<&str>, y: Option<&str>| {
        let mut s = PlotSpec::new().data("t");
        if let Some(x) = x { s = s.x(x) }
        if let Some(y) = y { s = s.y(y) }
        check(&s.layer(Layer::new(Mark::Zone)), &scatter_data())
    };
    assert!(highlight(Some("continent"), None).is_empty(), "a category bounds its own axis");
    assert!(highlight(None, Some("region")).is_empty(), "and so does the other one");
    // **A number bound beside the category is refused** (ruled 2026-10-02). It
    // was read for the axis and dropped from the zone, which
    // spanned the panel instead: the silent drop §12 forbids, asserted here as
    // "one of each still draws" until then.
    for (x, y, n) in [("continent", "life", "y(life)"), ("gdp", "region", "x(gdp)")] {
        let d = highlight(Some(x), Some(y));
        assert!(d.iter().any(|m| m.kind == DiagnosticKind::Illegal
            && m.message.contains(&format!("`{n}` is continuous, and on a `zone` a continuous column is a point"))
            && m.message.contains("zone * bin * mean")),
            "{x} × {y}: {:?}", msgs(&d));
    }
}

/// **A number on an evenly spaced grid bounds a zone** (ruled 2026-12-12): the
/// gap between two lines is its slot, as a date's is, so a measured grid draws one
/// cell per row (`imagesc`, `pcolor`). Only a plain zone in a flat plot or
/// `polar()` reads it; a scatter, a map and an uneven column beside a category
/// are refused, and rows that share a cell are refused toward a summary that draws.
#[test]
fn a_number_on_an_evenly_spaced_grid_bounds_a_zone() {
    let grid = |space: Option<CoordSpace>| {
        let mut s = PlotSpec::new().data("t").x("x").y("y");
        if let Some(c) = space { s = s.coord(c) }
        check(&s.layer(Layer::new(Mark::Zone).encode(Channel::Color, "h")), &grid_data(4, 3))
    };
    assert!(grid(None).is_empty(), "{:?}", msgs(&grid(None)));
    assert!(grid(Some(CoordSpace::Polar(crate::ir::PolarView::default()))).is_empty());
    let d = grid(Some(CoordSpace::Map(crate::ir::MapView::default())));
    assert!(d.iter().any(|m| m.kind == DiagnosticKind::Illegal
        && m.message.contains("nothing here says which rows are one region")), "{:?}", msgs(&d));
    // `gap` has air to set in a grid's cell, as in a category's.
    let mut gapped = Layer::new(Mark::Zone).encode(Channel::Color, "h");
    gapped.style.gap = Some(0.2);
    assert!(check(&PlotSpec::new().data("t").x("x").y("y").layer(gapped), &grid_data(4, 3)).is_empty());
    // Three values over a thousand lines are not a grid.
    let sparse = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", vec![0.0, 1.0, 1000.0]).with_float("y", vec![0.0, 0.0, 0.0])
        .with_float("h", vec![1.0, 2.0, 3.0]))]);
    let d = check(&PlotSpec::new().data("t").x("x").y("y")
        .layer(Layer::new(Mark::Zone).encode(Channel::Color, "h")), &sparse);
    assert!(d.iter().any(|m| m.kind == DiagnosticKind::Illegal), "{:?}", msgs(&d));
    // An uneven number beside a category is told why it is not a grid, and the
    // offer to store it as text counts the slots that would make.
    let d = check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Zone)), &scatter_data());
    assert!(d.iter().any(|m| m.message.contains("unless its values are evenly spaced as a grid's are")
        && m.message.contains("before plotting (it holds 3 different values, so that is 3 slots)")),
        "{:?}", msgs(&d));
    // Two rows at one crossing hide each other, and the summary the refusal offers
    // draws over the grid itself: a summary or a tally keys its cells by the grid's
    // lines, as it does by categories.
    let (xs, ys) = ([0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
    let h: Vec<f64> = (1..=8).map(f64::from).collect();
    let twice = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", xs.to_vec()).with_float("y", ys.to_vec()).with_float("h", h.clone()))]);
    let d = check(&PlotSpec::new().data("t").x("x").y("y")
        .layer(Layer::new(Mark::Zone).encode(Channel::Color, "h")), &twice);
    assert!(d.iter().any(|m| m.kind == DiagnosticKind::Illegal
        && m.message.contains("4 of its 4 cells hold rows with different `color(h)`")
        && m.message.contains("`zone * mean + color(h)` draws each cell's mean")), "{:?}", msgs(&d));
    for t in [Transform::Mean, Transform::Median, Transform::Count, Transform::Proportion] {
        let layer = Layer::new(Mark::Zone).transform(t.clone());
        let layer = if matches!(t, Transform::Count | Transform::Proportion) { layer } else { layer.encode(Channel::Color, "h") };
        let d = check(&PlotSpec::new().data("t").x("x").y("y").layer(layer), &twice);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{t:?} over a grid: {:?}", msgs(&d));
    }
    // A scatter's number is still a point, and the message names the three owners.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("continent")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean).encode(Channel::Color, "life")), &scatter_data());
    assert!(d.iter().any(|m| m.message.contains("a category, a date or an evenly spaced number owns one")
        && m.message.contains("numbers that are not evenly spaced — such a number is a point, so it owns no cell")
        && m.message.contains("Either put a column that owns cells on both positions")),
        "{:?}", msgs(&d));
    let d = check(&PlotSpec::new().data("t").x("gdp").y("continent")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count)), &scatter_data());
    assert!(d.iter().any(|m| m.message.contains("with values that are not evenly spaced — such a number is \
        a point")), "{:?}", msgs(&d));
    let text = |v: [f64; 8]| v.iter().map(|f| f.to_string()).collect::<Vec<String>>();
    let as_text = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("x", text(xs)).with_str("y", text(ys)).with_float("h", h))]);
    let d = check(&PlotSpec::new().data("t").x("x").y("y")
        .layer(Layer::new(Mark::Zone).transform(Transform::Mean).encode(Channel::Color, "h")), &as_text);
    assert!(d.is_empty(), "{:?}", msgs(&d));
}

/// **A zone's numbered side on a categorical axis is a slot, and one past every
/// slot is refused.** The band's own table holds two numbers and no category,
/// so the axis is known only across layers. Values of the other axis written as
/// `start`/`end` were placed near slot 70 of three and drawn far off the panel in
/// silence; the message names the measure pair they fit. Sides inside the slots
/// (the waterfall's `slot - 0.3`) and a side partly inside still draw.
#[test]
fn a_zone_side_past_every_slot_is_refused() {
    let with_band = |lo: f64, hi: f64| {
        let mut d = data();
        d.insert("b".to_string(),
            DataFrame::new().with_float("lo", vec![lo]).with_float("hi", vec![hi]));
        d
    };
    let sentence = |pair: fn(Layer) -> Layer| PlotSpec::new().data("t").y("continent").x("life")
        .layer(pair(Layer::new(Mark::Zone).data("b")))
        .layer(Layer::new(Mark::Point).data("t"));
    let refused = |d: &[Diagnostic]| d.iter().find(|m| m.kind == DiagnosticKind::Illegal
        && m.message.contains("would be drawn off the panel")).map(|m| m.message.clone());

    let d = check(&sentence(|l| l.span("lo", "hi")), &with_band(4.5, 5.5));
    let m = refused(&d).unwrap_or_else(|| panic!("past every slot: {:?}", msgs(&d)));
    assert!(m.contains("holds the 3 categories of `continent`")
        && m.contains("between -0.5 and 2.5")
        && m.contains("write `bounds(lo, hi)`"), "{m}");

    for (lo, hi, why) in [(0.7, 1.3, "inside the slots"), (2.0, 9.0, "partly inside")] {
        let d = check(&sentence(|l| l.span("lo", "hi")), &with_band(lo, hi));
        assert!(refused(&d).is_none(), "{why}: {:?}", msgs(&d));
    }
    // The measure pair on the continuous axis is the band that was meant.
    let d = check(&sentence(|l| l.bounds("lo", "hi")), &with_band(4.5, 5.5));
    assert!(refused(&d).is_none(), "lower/upper on x: {:?}", msgs(&d));
}

/// A plain zone reads its positions as slots, and the scale stated on one is
/// checked as it is on every mark: `scale = "category"` on a number drew bands
/// across the panel in silence, where `point` and `bar` refuse it. Said once:
/// the zone's own refusal steps aside for the scale's.
#[test]
fn a_category_scale_on_a_plain_zones_number_is_refused_as_on_every_mark() {
    let mut spec = PlotSpec::new().data("t").y("continent")
        .layer(Layer::new(Mark::Zone).encode(Channel::Color, "life"));
    spec.x = Some(ChannelDef { scale: Some(ScaleType::Category), ..ChannelDef::field("gdp") });
    let d = check(&spec, &data());
    assert!(d.iter().any(|m| m.kind == DiagnosticKind::Illegal
        && m.message.contains("`x(gdp, scale = \"category\")`")), "{:?}", msgs(&d));
    assert!(!d.iter().any(|m| m.message.contains("is a number, and on a `zone`")),
        "one mistake, one refusal: {:?}", msgs(&d));
    // A `bounds` zone reads neither position, so nothing stated on them is asked.
    let mut bounded = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bounds));
    bounded.x = Some(ChannelDef { scale: Some(ScaleType::Log), ..ChannelDef::field("gdp") });
    assert!(!check(&bounded, &data()).iter().any(|m| m.message.contains("scale = \"log\"")),
        "a bounds zone does not read its positions");
}

// -----------------------------------------------------------------------
// The two-dimensional readings — `path * density` (the contour) and
// `zone * density` (the estimated heatmap)
//
// The dimensionality is read off the mark, so these tests are about the *rule*
// rather than about two features: what makes both positions compulsory, what
// makes the measurement unbindable, and which knob means nothing in which
// reading. Written against `has_no_measure_axis` so a third such mark inherits
// them rather than needing its own copy.
// -----------------------------------------------------------------------

#[test]
fn a_field_needs_both_axes_because_it_cuts_both() {
    // A `bar * density` invents its measure and needs one axis. A field has no
    // axis to invent onto, so a missing position is refused rather than drawn as
    // an empty panel — the silent drop §12 forbids.
    for mark in [Mark::Path, Mark::Zone] {
        for spec in [
            PlotSpec::new().data("t").x("gdp"),
            PlotSpec::new().data("t").y("life"),
        ] {
            let s = spec.layer(Layer::new(mark.clone()).transform(Transform::Density));
            let d = check(&s, &data());
            assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
                && x.message.contains("both axes")),
                "{mark:?} * density with one axis must be refused: {:?}", msgs(&d));
        }
    }
    // With both, it draws.
    for mark in [Mark::Path, Mark::Zone] {
        let s = base().layer(Layer::new(mark.clone()).transform(Transform::Density));
        assert!(!check(&s, &data()).iter().any(|x| x.is_fatal()),
            "{mark:?} * density with both axes is legal: {:?}", msgs(&check(&s, &data())));
    }
}

#[test]
fn a_field_refuses_a_color_it_did_not_compute_and_names_the_one_it_did() {
    // Both positions are spoken for, so the measurement goes to `color` — and any
    // *other* column is a request for rows the transform replaced. The refusal
    // names the binding that does mean something (Law 5), which differs by
    // reading: a ring has a level, a cell has a density. On rings only a number
    // is refused, since a category splits them (ruled 2026-12-11); a cell refuses
    // both.
    for (mark, synthesized, other) in [
        (Mark::Path, crate::transform::FIELD_LEVEL, "value"),
        (Mark::Zone, crate::transform::FIELD_DENSITY, "continent"),
    ] {
        let bad = base().layer(Layer::new(mark.clone())
            .transform(Transform::Density)
            .encode(Channel::Color, other));
        let d = check(&bad, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains(synthesized)),
            "{mark:?} * density must refuse color({other}) toward `{synthesized}`: {:?}",
            msgs(&d));

        // Naming it out loud is the same plot, and must not be refused as a
        // missing column — the column exists only downstream of the transform.
        let good = base().layer(Layer::new(mark.clone())
            .transform(Transform::Density)
            .encode(Channel::Color, synthesized));
        assert!(!check(&good, &data()).iter().any(|x| x.is_fatal()),
            "color({synthesized}) says the default out loud: {:?}",
            msgs(&check(&good, &data())));
    }
}

#[test]
fn a_field_refuses_a_categorical_axis_toward_the_curve_per_group() {
    // `bin`'s refusal one transform over: an estimate needs an interval to spread
    // along, and a category is one slot. The direction is the plot the user
    // probably wanted — one density curve per category.
    let s = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Path).transform(Transform::Density));
    let d = check(&s, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("line * density")),
        "a categorical axis on a contour points at the per-group curve: {:?}", msgs(&d));
}

#[test]
fn each_density_knob_is_refused_in_the_reading_it_cannot_mean() {
    // The mirror of `bin(tiling = )`'s refusal, both halves.
    // A curve reads one axis and draws its estimate on the other, so it binds no
    // `y`; a contour and a zone read both.
    let estimated = |mark: Mark, levels: Option<usize>, bandwidth: Option<f64>| {
        let one_axis = mark == Mark::Line;
        let mut l = Layer::new(mark).transform(Transform::Density);
        l.density = Some(crate::ir::DensitySpec { adjust: None, bandwidth, levels , compare: None, reach: None, places: None, support: (None, None) });
        if one_axis { PlotSpec::new().data("t").x("gdp").layer(l) } else { base().layer(l) }
    };

    // `levels` counts iso-lines, and a curve is one line.
    let d = check(&estimated(Mark::Line, Some(8), None), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("path * density(levels")),
        "levels on a curve is refused toward the contour: {:?}", msgs(&d));

    // A `zone` **is** legal with `levels`, and the history is worth keeping because
    // the bug and the feature were the same discovery. `zone * density(levels = 4)`
    // was first accepted and ignored — byte-identical output, the silent drop §12
    // forbids. It was then briefly *refused*, which closed the drop by deleting the
    // request. What it actually means is the third reading: cut the field into
    // levels and **fill** the bands, whose edges are the very curves a `path`
    // strokes. So the parameter is answered rather than removed.
    let banded = estimated(Mark::Zone, Some(4), None);
    assert!(!check(&banded, &data()).iter().any(|x| x.is_fatal()),
        "levels on a zone fills the bands: {:?}", msgs(&check(&banded, &data())));

    // `bandwidth` is a width in one column's units, and a field has two columns
    // measuring different things — so it is refused toward the dimensionless knob.
    let d = check(&estimated(Mark::Path, None, Some(5.0)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("adjust")),
        "bandwidth on a field is refused toward adjust: {:?}", msgs(&d));

    // And each is legal in its own reading.
    for (mark, levels, bandwidth) in [
        (Mark::Line, None, Some(5.0)),
        (Mark::Path, Some(8), None),
        (Mark::Zone, Some(8), None),
    ] {
        let s = estimated(mark.clone(), levels, bandwidth);
        assert!(!check(&s, &data()).iter().any(|x| x.is_fatal()),
            "{mark:?} with its own knob is legal: {:?}", msgs(&check(&s, &data())));
    }

    // `adjust` is dimensionless, so it reaches every reading — the painted field
    // included, which is what makes the refusal above a narrowing of one knob
    // rather than of the mark.
    let mut z = Layer::new(Mark::Zone).transform(Transform::Density);
    z.density = Some(crate::ir::DensitySpec { adjust: Some(1.6), bandwidth: None, levels: None , compare: None, reach: None, places: None, support: (None, None) });
    let s = base().layer(z);
    assert!(!check(&s, &data()).iter().any(|x| x.is_fatal()),
        "adjust is legal on a painted field: {:?}", msgs(&check(&s, &data())));
}

#[test]
fn a_field_does_not_synthesize_a_measure_so_a_mistyped_axis_is_still_caught() {
    // The hole `synthesizes_measure` would have had without the mark: `density`
    // is on the synthesizing list, so asked of the transforms alone it would
    // exempt a field's `y` from the column check and draw nothing at all.
    assert!(!synthesizes_measure(&Mark::Path, &[Transform::Density]),
        "a contour binds both positions and invents neither");
    assert!(synthesizes_measure(&Mark::Line, &[Transform::Density]),
        "a curve still invents its measure");
    let s = PlotSpec::new().data("t").x("gdp").y("nosuch")
        .layer(Layer::new(Mark::Path).transform(Transform::Density));
    let d = check(&s, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("nosuch")),
        "a mistyped y on a contour is reported, not skipped: {:?}", msgs(&d));
}

#[test]
fn a_zone_may_not_have_its_sides_named_and_cut_at_once() {
    // Two extent sources disagree the moment the bin layout moves, so this is
    // refused rather than resolved by letting one quietly win.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin).bounds("lo", "hi")), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("twice")),
        "`zone * bounds * bin` says where the sides are twice: {:?}", msgs(&d));
}

#[test]
fn a_binned_zone_needs_both_axes_and_colors_by_the_count() {
    // Both positions. A *bounded* zone may name neither axis and still draw —
    // it spans the panel where it is not given a pair — so this requirement is
    // the binned reading's alone, and its absence used to be an empty panel.
    for spec in [
        PlotSpec::new().data("t").x("gdp"),
        PlotSpec::new().data("t").y("life"),
        PlotSpec::new().data("t"),
    ] {
        let d = check(&spec.layer(Layer::new(Mark::Zone).transform(Transform::Bin)), &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("cuts both axes")),
            "a binned zone missing an axis must be refused: {:?}", msgs(&d));
    }

    // The count *is* the color, so any other field names a column the
    // transform has already replaced. Refused, naming the one binding that
    // still means something.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin)
            .encode(Channel::Color, "continent")), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("color(count)")),
        "a foreign color on a binned zone is refused toward `count`: {:?}", msgs(&d));

    // And naming it out loud is legal — the long form of what the short form
    // already does (Law 5), so it must not be refused as a missing column.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin)
            .encode(Channel::Color, "count")), &data());
    assert!(!d.iter().any(|x| x.is_fatal()),
        "`color(count)` names the synthesized column: {:?}", msgs(&d));
}

/// The advice beside that refusal reads the column's type. A category is offered
/// a facet; a number is offered the summary that colors each cell by it, since
/// a facet on a number is refused in turn, which is where `zone * bin +
/// color(life)` used to send the reader.
#[test]
fn a_number_on_a_measured_zones_color_is_sent_to_a_summary_not_a_facet() {
    let refusal = |t: Transform, color: &str| {
        let d = check(&PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Zone).transform(t).encode(Channel::Color, color)), &data());
        d.into_iter().find(|x| x.message.contains("has nothing to read"))
            .unwrap_or_else(|| panic!("no refusal for color({color})"))
            .message
    };
    let binned = refusal(Transform::Bin, "value");
    assert!(binned.contains("`zone * bin * mean + color(value)`") && !binned.contains("facet"),
        "{binned}");
    let categorical = refusal(Transform::Bin, "continent");
    assert!(categorical.contains("write `| facet(continent)`")
        && categorical.contains("one measurement of one place"), "{categorical}");
    let tallied = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count)
            .encode(Channel::Color, "value")), &data());
    assert!(tallied.iter().any(|x| x.message.contains("`zone * mean + color(value)`")),
        "{:?}", msgs(&tallied));
}

#[test]
fn bin_cuts_and_count_tallies_on_a_zone_as_they_do_on_a_bar() {
    // One rule with two polarities, and the pair is what makes it a rule rather
    // than two refusals: a **cut** needs room to cut, so `bin` refuses a category;
    // a **tally** needs cells that already exist, so `count` refuses a number.
    // The same division `bar * bin` and `bar * count` have had all along, with
    // both axes in it — which is why each refusal names the *other* transform.
    //
    // Read one axis at a time, which is what the mixed mesh below turns on: a
    // `bin` refuses only where **neither** axis can be cut.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("no width to cut") && x.message.contains("zone * count")),
        "two categorical axes leave a cut nothing to cut: {:?}", msgs(&d));
    assert!(!d.iter().any(|x| x.message.contains("bar * count")),
        "and not toward a bar chart, which is a different plot: {:?}", msgs(&d));

    let d = check(&PlotSpec::new().data("t").x("gdp").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count)), &scatter_data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("owns no cell") && x.message.contains("`bin`")),
        "a continuous axis on a tile plot is refused toward the cut: {:?}", msgs(&d));

    // Both categorical is the tile plot, and nothing about it is fatal.
    let d = check(&PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Count)), &data());
    assert!(!d.iter().any(|x| x.is_fatal()), "the tile plot draws: {:?}", msgs(&d));
}

#[test]
fn one_categorical_axis_is_the_mixed_mesh_and_two_is_nothing_to_cut() {
    // The rule above read one axis at a time. A `bin` needs *something to cut*,
    // not two continuous axes — so exactly one category is legal, and it is the
    // mixed mesh: the continuous axis cut into cells, one row of them per
    // category. Both orientations, because a mesh that worked one way round and
    // not the other would be the Law-2 exception the pair exists to refuse.
    for (x, y) in [("gdp", "region"), ("region", "gdp")] {
        let d = check(&PlotSpec::new().data("t").x(x).y(y)
            .layer(Layer::new(Mark::Zone).transform(Transform::Bin)), &data());
        assert!(!d.iter().any(|x| x.is_fatal()),
            "`zone * bin + x({x}) + y({y})` is the mixed mesh: {:?}", msgs(&d));
    }

    // A **field** is not the same case and keeps needing two continuous axes: a
    // density per category is a *conditional* estimate, normalized within each
    // slot, so its cells would not be comparable across slots while the ramp
    // said they were. That is the which-margin-normalizes question, not this one.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Density)), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("Both axes must be continuous")),
        "a field still needs a plane to spread over: {:?}", msgs(&d));
}

#[test]
fn a_mixed_mesh_has_two_axes_and_still_no_plane_to_tile() {
    // A tiling partitions a *plane*, and `hex` interleaves two lattices by
    // weighting a step in y against a step in x — so it needs a distance on both
    // axes. A category's slots are an order, not a metric. `"rect"` is what the
    // mixed mesh already cuts, so only a non-rectangular tiling is refused.
    let tiled = |t: &str| {
        let mut l = Layer::new(Mark::Zone).transform(Transform::Bin);
        l.bin = Some(crate::ir::BinSpec {
            bins: None, width: None, tiling: Some(t.to_string()),
        });
        check(&PlotSpec::new().data("t").x("gdp").y("region").layer(l), &data())
    };
    let d = tiled("hex");
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("an order, not a distance")),
        "a hexagon has nothing to be regular against here: {:?}", msgs(&d));
    assert!(!tiled("rect").iter().any(|x| x.is_fatal()),
        "and rectangles are what it cuts anyway: {:?}", msgs(&tiled("rect")));
}

#[test]
fn a_tiling_is_validated_and_belongs_to_a_mark_with_a_plane() {
    let binned = |mark: Mark, tiling: &str| {
        let mut l = Layer::new(mark).transform(Transform::Bin);
        l.bin = Some(crate::ir::BinSpec {
            bins: None, width: None, tiling: Some(tiling.to_string()),
        });
        PlotSpec::new().data("t").x("gdp").y("life").layer(l)
    };

    // Every declared tiling is legal on the mark that has a plane to tile.
    for t in TILINGS {
        let d = check(&binned(Mark::Zone, t), &data());
        assert!(!d.iter().any(|x| x.is_fatal()),
            "`zone * bin(tiling = \"{t}\")` must be legal: {:?}", msgs(&d));
    }

    // An invented one is a typo, answered with the list.
    let d = check(&binned(Mark::Zone, "octagon"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("is not a tiling")),
        "an invented tiling is refused: {:?}", msgs(&d));

    // A tiling on a one-dimensional bin is not a typo, it is a reasonable
    // guess — so the refusal explains that an interval has no shape and names
    // the mark that does tile a plane.
    let d = check(&binned(Mark::Bar, "hex"), &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("interval has no shape")
        && x.message.contains("zone")),
        "a tiling on a histogram is refused toward `zone`: {:?}", msgs(&d));
}

/// **In the cube a binned bar cuts the floor, so its tiling is not an interval's**
/// (ruled 2026-12-12). `bar * bin + space()` cuts `x` and `y` into square cells,
/// and the refusal said "a `bar` bins one axis" there, refusing even `"rect"`, the
/// mesh it draws without the argument. `"rect"` now passes on every mark that
/// stands a count up from the floor; `"hex"` is grammar the engine does not draw,
/// Unsupported with the flat hexagons as the way. A floor with a categorical side
/// keeps the mixed mesh's own refusal, offering no plane.
#[test]
fn a_tiling_in_the_cube_is_answered_for_the_cells_it_cuts() {
    let cube = |mark: Mark, tiling: &str, y: &str| {
        let mut l = Layer::new(mark).transform(Transform::Bin);
        l.bin = Some(crate::ir::BinSpec {
            bins: None, width: None, tiling: Some(tiling.to_string()),
        });
        check(&PlotSpec::new().data("t").x("gdp").y(y).layer(l)
            .coord(CoordSpace::Space(crate::ir::SpaceView::default())), &data())
    };
    for mark in [Mark::Bar, Mark::Point, Mark::Surface] {
        let rect = cube(mark.clone(), "rect", "life");
        assert!(!rect.iter().any(|x| x.is_fatal()),
            "`{mark:?} * bin(tiling = \"rect\")` in the cube draws: {:?}", msgs(&rect));
        let hex = cube(mark.clone(), "hex", "life");
        assert!(hex.iter().any(|x| x.kind == DiagnosticKind::Unsupported
            && x.message.contains("square cells")
            && x.message.contains("zone * bin(tiling = \"hex\")")),
            "a hexagonal column is not drawn: {:?}", msgs(&hex));
        assert!(!hex.iter().any(|x| x.message.contains("bins one axis")),
            "and the interval reason is not given: {:?}", msgs(&hex));
    }
    let mixed = cube(Mark::Bar, "hex", "region");
    assert!(mixed.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("an order, not a distance")
        && !x.message.contains("bind continuous columns")),
        "the mixed floor keeps its own reason and offers no plane: {:?}", msgs(&mixed));
    assert!(!mixed.iter().any(|x| x.message.contains("square cells")),
        "one refusal for one mistake: {:?}", msgs(&mixed));
}

/// **Each message the 0.6.6 audit found offers a sentence that draws** (ruled
/// 2026-12-13). `bin` over a category on a span mark drew an empty panel; in the
/// cube a cut whisker was offered the column stored as text, and a `bounds`
/// whisker a facet on numbers; on a globe a contour surface was offered `color()`;
/// and `path * contour * bin` was offered `line * bin`. Each refusal is asserted,
/// and each offered sentence is checked.
/// **The 0.6.6 test round's five offers, each drawn** (ruled 2026-12-13). Each
/// refusal below offered a sentence the engine then refused, or printed beside a
/// second refusal that gave the opposite advice. Each now offers one that draws.
#[test]
fn the_test_rounds_refusals_offer_sentences_that_draw() {
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    // A bare `dodge` in the cube, where each strip holds two rows of a group: the
    // way it offers sums them, and draws; with one row a strip, no `sum`.
    for (rows, said) in [(2, "`bar * sum * dodge(along = \"x\")`"), (1, "`bar * dodge(along = \"x\")`")] {
        let (mut class, mut survived, mut sex, mut n) = (vec![], vec![], vec![], vec![]);
        for c in ["First", "Second"] { for v in ["yes", "no"] { for s in ["female", "male"] {
            for k in 0..rows {
                class.push(c.to_string()); survived.push(v.to_string());
                sex.push(s.to_string()); n.push(1.0 + k as f64);
            }
        } } }
        let d = HashMap::from([("t".to_string(), DataFrame::new().with_str("class", class)
            .with_str("survived", survived).with_str("sex", sex).with_float("n", n))]);
        let floor = PlotSpec::new().data("t").x("class").y("survived").z("n").coord(cube());
        let bare = check(&floor.clone().layer(Layer::new(Mark::Bar).transform(Transform::Dodge)
            .encode(Channel::Color, "sex")), &d);
        assert!(bare.iter().any(|m| m.is_fatal() && m.message.contains(said)),
            "{rows} rows a strip: {:?}", msgs(&bare));
        let mut offered = Layer::new(Mark::Bar);
        if rows > 1 { offered = offered.transform(Transform::Sum); }
        let offered = check(&floor.layer(offered.transform(Transform::Dodge).dodge_along("x")
            .encode(Channel::Color, "sex")), &d);
        assert!(!fatal(&offered), "and its offer draws: {:?}", msgs(&offered));
    }
    // A cut contour on the floor keeps its `floor`, in the chain named and offered.
    let g = grid_data(4, 4);
    let on_floor = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(Layer::new(Mark::Point));
    let d = check(&on_floor.clone().layer(Layer::new(Mark::Path).transform(Transform::Contour)
        .transform(Transform::Bin).transform(Transform::Floor).encode(Channel::Color, "h")), &g);
    assert!(d.iter().any(|m| m.message.contains("`path * contour * bin * floor` cuts")
        && m.message.contains("`zone * bin * mean * floor + x(<a>)")), "{:?}", msgs(&d));
    let offered = check(&on_floor.layer(Layer::new(Mark::Zone).transform(Transform::Bin)
        .transform(Transform::Mean).transform(Transform::Floor).encode(Channel::Color, "h")), &g);
    assert!(!fatal(&offered), "the cells on the floor draw: {:?}", msgs(&offered));
    // A ribbon in the cube is refused whole, toward `path`, with no `ribbon * range`.
    let d = check(&PlotSpec::new().data("t").x("gdp").y("region").z("life").coord(cube())
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Bin).transform(Transform::Range)), &data());
    assert!(d.iter().any(|m| m.message.contains("draw the ribbon's edge with `path`"))
        && !d.iter().any(|m| m.message.contains("ribbon * range")), "{:?}", msgs(&d));
    // Beside `contour`, no statistic is sent to `line`, which drops the contour.
    for t in [Transform::Proportion, Transform::Count, Transform::Mean, Transform::Bin] {
        let d = check(&PlotSpec::new().data("t").x("x").y("y").layer(Layer::new(Mark::Path)
            .transform(Transform::Contour).transform(t.clone()).encode(Channel::Color, "h")), &g);
        assert!(fatal(&d) && !d.iter().any(|m| m.message.contains("Use `line *")),
            "`path * contour * {t:?}`: {:?}", msgs(&d));
    }
    // A whisker along a category's axis with `dodge`: one refusal, which leaves out
    // both, and asks for no split to dodge.
    let mut across = Layer::new(Mark::Interval).transform(Transform::Bounds).transform(Transform::Dodge);
    across.bounds = Some(crate::ir::BoundsSpec {
        start: Some("gdp".into()), end: Some("life".into()), ..Default::default()
    });
    let d = check(&PlotSpec::new().data("t").y("continent").layer(across), &data());
    assert!(d.iter().any(|m| m.message.contains("Leave out `dodge` as well"))
        && !d.iter().any(|m| m.message.contains("groups to dodge")), "{:?}", msgs(&d));
    let offered = check(&PlotSpec::new().data("t").y("continent")
        .layer(Layer::new(Mark::Interval).bounds("gdp", "life")), &data());
    assert!(!fatal(&offered), "the whisker along `x` draws: {:?}", msgs(&offered));
    // `floor` refused on an edge says "An", and on a surface names `color(count)`.
    let d = check(&PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(Layer::new(Mark::Point)).layer(Layer::new(Mark::Surface).transform(Transform::Floor)), &g);
    assert!(d.iter().any(|m| m.message.contains("`zone * bin * floor + color(count)`")), "{:?}", msgs(&d));
}

/// **Round (b)'s offers keep the reader's chain and draw** (ruled 2026-12-14).
/// `path * bin * floor` in a cube offered `line * bin`, which drops `* floor`, and
/// a line is drawn in no cube; flat, with a bound `y()`, `line * bin` left it
/// unread. A contour over a scatter offered `path * density`, dropping `* floor`
/// in the cube and leaving the measure's `color()` or `z()` unread. Each offer
/// is drawn here where the reader's sentence stood.
#[test]
fn round_bs_offers_keep_the_readers_chain_and_draw() {
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    // A scatter: no two rows share an `x` or a `y`, so no cell is whole.
    let n = 40;
    let xs: Vec<f64> = (0..n).map(|i| ((i * 37) % 101) as f64 + 0.5).collect();
    let ys: Vec<f64> = (0..n).map(|i| ((i * 53) % 97) as f64 + 0.25).collect();
    let hs: Vec<f64> = (0..n).map(|i| ((i * 29) % 89) as f64).collect();
    let d = HashMap::from([("t".to_string(),
        DataFrame::new().with_float("x", xs).with_float("y", ys).with_float("h", hs))]);
    let said = |spec: &PlotSpec, needle: &str| {
        let m = check(spec, &d);
        assert!(m.iter().any(|x| x.is_fatal() && x.message.contains(needle)),
            "expected `{needle}`: {:?}", msgs(&m));
    };
    let draws = |spec: &PlotSpec| {
        let m = check(spec, &d);
        assert!(!fatal(&m), "expected to draw: {:?}", msgs(&m));
    };
    let in_cube = || PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(Layer::new(Mark::Point));
    let flat = || PlotSpec::new().data("t").x("x").y("y");

    // A path given a statistic in the cube: no line, so the path keeps its rows.
    said(&in_cube().layer(Layer::new(Mark::Path).transform(Transform::Bin).transform(Transform::Floor)),
        "leave out `bin`: `path * floor` joins the rows");
    draws(&in_cube().layer(Layer::new(Mark::Path).transform(Transform::Floor)));
    // Flat, with `y()` bound: the mean reads it, in each bin and in each slot.
    said(&flat().layer(Layer::new(Mark::Path).transform(Transform::Bin)), "Use `line * bin * mean`");
    draws(&flat().layer(Layer::new(Mark::Line).transform(Transform::Bin).transform(Transform::Mean)));
    said(&flat().layer(Layer::new(Mark::Path).transform(Transform::Count)), "Use `line * mean`");
    draws(&flat().layer(Layer::new(Mark::Line).transform(Transform::Mean)));
    // With no `y()`, the line takes the chain as written.
    let x_only = || PlotSpec::new().data("t").x("x");
    said(&x_only().layer(Layer::new(Mark::Path).transform(Transform::Bin)), "Use `line * bin`,");
    draws(&x_only().layer(Layer::new(Mark::Line).transform(Transform::Bin)));

    // A contour over a scatter, in the cube beside a point, keeps `* floor`.
    let contour = |m: Mark| Layer::new(m).transform(Transform::Contour);
    let density = |m: Mark| Layer::new(m).transform(Transform::Density);
    for floor in [false, true] {
        let mut l = contour(Mark::Path);
        if floor { l = l.transform(Transform::Floor); }
        said(&in_cube().layer(l), "`path * density * floor` estimates a field");
    }
    draws(&in_cube().layer(density(Mark::Path).transform(Transform::Floor)));
    // Flat, with its measure in `color`, the density reads no measure.
    said(&flat().layer(contour(Mark::Path).encode(Channel::Color, "h")),
        "`path * density` estimates a field from them, with no `color(h)`");
    draws(&flat().layer(density(Mark::Path)));
    // Alone in a cube, it draws flat; a surface keeps its cube.
    let alone = |l: Layer| PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube()).layer(l);
    said(&alone(contour(Mark::Path)), "`path * density` estimates a field from them in a flat plot");
    said(&alone(contour(Mark::Surface)), "`surface * density + space()` estimates a field");
    draws(&PlotSpec::new().data("t").x("x").y("y").coord(cube()).layer(density(Mark::Surface)));

    // A share of a contour on a `line` is offered the contour on the path, since
    // a line has no reading of `contour`; a zone keeps its own.
    let g = grid_data(4, 4);
    for (mark, offer) in [(Mark::Line, "`path * contour`"), (Mark::Zone, "`zone * contour`")] {
        let m = check(&PlotSpec::new().data("t").x("x").y("y").layer(Layer::new(mark)
            .transform(Transform::Contour).transform(Transform::Proportion)
            .encode(Channel::Color, "h")), &g);
        assert!(m.iter().any(|x| x.message.contains(&format!("Draw the contour alone: {offer}"))),
            "{:?}", msgs(&m));
    }
    let m = check(&PlotSpec::new().data("t").x("x").y("y").layer(Layer::new(Mark::Path)
        .transform(Transform::Contour).encode(Channel::Color, "h")), &g);
    assert!(!fatal(&m), "the path's contour draws: {:?}", msgs(&m));
}

#[test]
fn the_audits_refusals_offer_sentences_that_draw() {
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    // `bin` over a category, flat, on both span marks.
    for mark in [Mark::Interval, Mark::Ribbon] {
        let flat = |l: Layer| check(&PlotSpec::new().data("t").x("continent").y("life").layer(l), &data());
        let d = flat(Layer::new(mark.clone()).transform(Transform::Bin).transform(Transform::Range));
        assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("so drop `bin`")
            && x.message.contains(&format!("`{} * range + x(continent) + y(life)`", mark_name(&mark)))),
            "`{mark:?} * bin * range` over a category is refused: {:?}", msgs(&d));
        let offered = flat(Layer::new(mark.clone()).transform(Transform::Range));
        assert!(!fatal(&offered), "and the offered span draws: {:?}", msgs(&offered));
    }
    // In the cube, on a floor of two categories, and on a floor with a number.
    for (x, said) in [("continent", "one whisker in each cell of the floor"),
                      ("gdp", "Drop `bin` for one whisker at each place")] {
        let floor = PlotSpec::new().data("t").x(x).y("region").z("life").coord(cube());
        let d = check(&floor.clone().layer(Layer::new(Mark::Interval)
            .transform(Transform::Bin).transform(Transform::Range)), &data());
        assert!(d.iter().any(|m| m.is_fatal() && m.message.contains(said))
            && !d.iter().any(|m| m.message.contains("as text")),
            "a cut whisker on `x({x})` is sent to the whisker without the cut: {:?}", msgs(&d));
        let offered = check(&floor.layer(Layer::new(Mark::Interval).transform(Transform::Range)), &data());
        assert!(!fatal(&offered), "and that whisker draws: {:?}", msgs(&offered));
    }
    // `interval * bounds` in the cube: a facet only on a column of categories.
    let bounded = |x: &str, y: &str| {
        let mut l = Layer::new(Mark::Interval).transform(Transform::Bounds);
        l.bounds = Some(crate::ir::BoundsSpec {
            lower: Some("gdp".into()), upper: Some("life".into()), ..Default::default()
        });
        check(&PlotSpec::new().data("t").x(x).y(y).z("value").coord(cube()).layer(l), &data())
    };
    let numbers = bounded("value", "gdp");
    assert!(numbers.iter().any(|m| m.message.contains("+ x(value) + opacity(gdp)`"))
        && !numbers.iter().any(|m| m.message.contains("facet(")),
        "numbers on the floor are offered no facet: {:?}", msgs(&numbers));
    let mut flat = Layer::new(Mark::Interval).transform(Transform::Bounds)
        .encode(Channel::Opacity, "gdp");
    flat.bounds = Some(crate::ir::BoundsSpec {
        lower: Some("gdp".into()), upper: Some("life".into()), ..Default::default()
    });
    let offered = check(&PlotSpec::new().data("t").x("value").layer(flat), &data());
    assert!(!fatal(&offered), "and the flat whiskers draw: {:?}", msgs(&offered));
    let across = bounded("continent", "gdp");
    assert!(across.iter().any(|m| m.message.contains("+ x(gdp) | facet(continent)`")),
        "a category on `x` is the facet, and the number moves to `x`: {:?}", msgs(&across));
    // A contour surface on a globe hears only what a surface draws there.
    let globe = check(&PlotSpec::new().data("t").x("gdp").y("life").z("value")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
        .layer(Layer::new(Mark::Surface).transform(Transform::Contour)), &data());
    assert!(globe.iter().any(|m| m.message.contains("a `surface` draws one thing"))
        && !globe.iter().any(|m| m.message.contains("Write `surface * contour + color(")),
        "no `color()` the next refusal refuses: {:?}", msgs(&globe));
    // `path * contour * bin` hears the contour's message, not `line * bin`.
    let path = check(&PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Path)
        .transform(Transform::Contour).transform(Transform::Bin)
        .encode(Channel::Color, "value")), &data());
    assert!(path.iter().any(|m| m.message.contains("describe the cells twice"))
        && !path.iter().any(|m| m.message.contains("Use `line * bin`")),
        "{:?}", msgs(&path));
}

/// **A rule's statistic needs a number, and is offered one** (ruled 2026-12-21).
/// `rule * mean + x(continent)` placed a line at every row's continent and dropped
/// the `mean`; it is refused toward the sentence that names the number, and that
/// sentence draws. A statistic a rule does not take names the ones it does.
#[test]
fn a_rule_statistic_on_a_category_alone_is_offered_the_number() {
    let layer = Layer::new(Mark::Rule).transform(Transform::Mean)
        .encode(Channel::X, "continent");
    let spec = PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Point).encode(Channel::X, "continent"))
        .layer(layer);
    let said = msgs(&check(&spec, &data()));
    let m = said.iter().find(|m| m.contains("no number to compute"))
        .unwrap_or_else(|| panic!("not refused: {said:?}"));
    assert!(m.contains("`rule * mean + x(continent) + y(life)`"), "{m}");
    let offered = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Rule).transform(Transform::Mean)
            .encode(Channel::X, "continent").encode(Channel::Y, "life"));
    assert!(!check(&offered, &data()).iter().any(|d| d.is_fatal()),
        "{:?}", msgs(&check(&offered, &data())));

    let binned = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Rule).transform(Transform::Bin));
    let said = msgs(&check(&binned, &data()));
    assert!(said.iter().any(|m| m.contains("`mean`, `median`, `sum`")), "{said:?}");
}

#[test]
fn a_rule_takes_no_transform_and_no_second_position() {
    // Two facts that are the mark's definition seen from other axes of the
    // grid, both pinned so a later change cannot quietly grant them.
    // Since 2026-12-21 a rule takes the statistics that give one value per group,
    // and `dodge`, which sets a split's lines side by side in a slot. Nothing else:
    // a cut, a curve, a pair, a running sum or a share gives no one value to mark.
    for t in USER_TRANSFORMS {
        let opens = crate::transform::is_reduction(&t)
            || matches!(t, Transform::Count | Transform::Dodge);
        assert_eq!(mark_takes_transform(&Mark::Rule, &t) != TransformLegality::None, opens,
            "`rule * {}`", transform_name(&t));
    }
    // A rule has nothing to connect, so `group` is refused the way it is on
    // `point`; and it has no glyph, so `shape` is too.
    for c in [Channel::Group, Channel::Shape, Channel::Label] {
        assert_eq!(rule_for(&Mark::Rule, &c).obligation, Obligation::Cannot,
            "`{}` must be refused on a rule", channel_name(&c));
    }
}

/// A tally's `y`, split and stacked with no `x`, is the key of a bar on its side,
/// as it is unsplit: `bar * count + y(season)` lies on its side, and adding
/// `* stack + color(dir)` does not change what `y(season)` means (Law 6). The
/// one-pile relaxation used to swallow that key and title the pile's axis with it.
/// No `y`, a `y` a statistic reads, or a name the table does not hold still leaves
/// one pile.
#[test]
fn a_split_tally_with_a_key_on_y_lies_on_its_side() {
    let pile = |t: Transform, y: Option<&str>| {
        let spec = PlotSpec::new().data("t");
        let spec = match y { Some(y) => spec.y(y), None => spec };
        spec.layer(Layer::new(Mark::Bar).transform(t).transform(Transform::Stack)
            .encode(Channel::Color, "region"))
    };
    let d = data();
    let df = d.get("t");
    for (t, y) in [(Transform::Count, "continent"), (Transform::Count, "life"),
                   (Transform::Proportion, "continent"), (Transform::Bin, "life")] {
        let spec = pile(t.clone(), Some(y));
        assert!(!is_one_pile(&spec, &spec.layers[0], df), "{t:?} + y({y}) is a key");
        assert_eq!(synth_axis(&spec, &spec.layers[0], df), Channel::X,
                   "{t:?} + y({y}) is counted along x");
        let out = check(&spec, &d);
        assert!(!out.iter().any(Diagnostic::is_fatal), "{t:?} + y({y}): {:?}", msgs(&out));
    }
    for spec in [pile(Transform::Count, None), pile(Transform::Sum, Some("life")),
                 pile(Transform::Count, Some("count"))] {
        assert!(is_one_pile(&spec, &spec.layers[0], df), "{:?}", spec.layers[0].transforms);
        let out = check(&spec, &d);
        assert!(!out.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&out));
    }
}

#[test]
fn a_positionless_bar_refuses_the_statistics_that_need_an_axis() {
    // `count`/`sum` answer "one value for these rows", which means something
    // with nothing to group by. `bin`/`density`/`smooth` describe how values are
    // spread *along* an axis, and there is no axis — refused with direction
    // rather than quietly returning the input unchanged (§12).
    let fatal = |d: &[Diagnostic]| d.iter().any(|x| x.is_fatal());
    let with = |t: Transform| PlotSpec::new().data("t").y("life").layer(
        Layer::new(Mark::Bar).transform(t).encode(Channel::Color, "continent"));
    // A tally reads no column, so its one pile is written with no `y`: a column
    // named there is the key of a bar on its side (the test above).
    let tally = |t: Transform| PlotSpec::new().data("t").layer(
        Layer::new(Mark::Bar).transform(t).encode(Channel::Color, "continent"));

    for spec in [tally(Transform::Count), with(Transform::Sum), with(Transform::Mean),
                 tally(Transform::Proportion)] {
        assert!(!fatal(&check(&spec, &data())),
                "{:?} should be legal with no x", spec.layers[0].transforms);
    }
    for spec in [tally(Transform::Bin), tally(Transform::Density), with(Transform::Smooth)] {
        let d = check(&spec, &data());
        assert!(
            d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("Add `x(<column>)`")),
            "{:?} with no x should be refused with direction: {:?}",
            spec.layers[0].transforms, d.iter().map(|x| x.message.clone()).collect::<Vec<_>>()
        );
    }
}

// The settable rule (spec §4): a setting spans its geometry class with no
// per-mark gap, and is refused off it. These test the class membership directly
// through the check functions — the settable analog of
// `every_mark_channel_pair_has_a_rule`.

#[test]
fn a_halo_over_a_transparent_panel_names_its_color() {
    // An unset halo color is the panel's background, and a transparent one
    // would draw a halo of no color: accepted and invisible. Refused toward
    // `border_color`, which is the one word that fixes it.
    let data = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", vec![1.0, 2.0])
        .with_float("y", vec![1.0, 2.0])
        .with_str("name", vec!["a".into(), "b".into()]))]);
    let spec_with = |text: Layer| {
        let mut spec = PlotSpec::new().data("t").x("x").y("y")
            .layer(text.encode(Channel::Label, "name"));
        spec.theme = ThemeSpec { background: Some("transparent".into()), ..Default::default() };
        spec
    };
    let halo_refusals = |spec: &PlotSpec| check(spec, &data).into_iter()
        .filter(|d| d.kind == DiagnosticKind::Illegal && d.message.contains("halo"))
        .count();
    let mut sized = Layer::new(Mark::Text);
    sized.style.border_size = Some(3.0);
    assert_eq!(halo_refusals(&spec_with(sized)), 1, "a halo left to a transparent panel is refused");
    let named = Layer::new(Mark::Text).style_border("white", 3.0);
    assert_eq!(halo_refusals(&spec_with(named)), 0, "a halo with its color named draws");
    let mut boxed = Layer::new(Mark::Text);
    boxed.style.border_size = Some(3.0);
    boxed.style.background = Some("white".into());
    assert_eq!(halo_refusals(&spec_with(boxed)), 0, "a box's outline takes the letters' color");
}

#[test]
fn border_spans_the_closed_glyph_fills() {
    // A border rims a filled glyph — available on the closed-glyph fills (bar,
    // box, point, since 2026-07-27 `zone`, the region mark the mosaic could not
    // be read without, and since 2026-09-26 `text`, whose letters are filled
    // glyphs and take it as a halo), refused on the curve fills (edge is a
    // layered line) and the strokes. None answers `Unsupported`: the class is
    // built, not "designed but not drawn."
    //
    // `zone` was the gap this test could not see: it sat in *neither* list, so
    // moving it from one side of the class to the other left the assertion green
    // either way. Naming every mark is what makes a class membership testable —
    // the same lesson `pattern_spans_*` below records one paragraph down.
    let style = StyleSpec { border_color: Some("black".into()), border_size: Some(1.0), ..Default::default() };
    for m in [Mark::Bar, Mark::Box, Mark::Point, Mark::Zone, Mark::Text] {
        let mut out = Vec::new();
        check_border(&mut out, &m, &style, &[], None);
        assert!(out.is_empty(), "{m:?} accepts a border with no complaint: {out:?}");
    }
    for m in [Mark::Area, Mark::Ribbon, Mark::Line, Mark::Step, Mark::Interval] {
        let mut out = Vec::new();
        check_border(&mut out, &m, &style, &[], None);
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal),
            "{m:?} refuses a border with direction: {out:?}");
    }
    // Under `flow` no mark traces a band's edge (`line * flow` is refused), so a
    // ribbon's direction is the strata, which take the border.
    let mut out = Vec::new();
    check_border(&mut out, &Mark::Ribbon, &style, &[Transform::Flow], None);
    assert!(out.iter().any(|d| d.message.contains("`zone * flow(<a>, <b>)")
        && !d.message.contains("layer a `line`")), "{out:?}");

    // And the drift guard the two lists above cannot be: walk **every** mark and
    // require the class's two statements to agree. `mark_takes_setting` is what
    // `check_style` gates on and what the book's generated grid prints;
    // `check_border` is what the caller actually meets. A mark named in neither
    // hand-written list is invisible to the assertions above, which is exactly
    // how `zone` and `surface` both sat outside this test while being inside the
    // class it describes.
    for m in &ALL_MARKS {
        let mut out = Vec::new();
        check_border(&mut out, m, &style, &[], None);
        let refused = out.iter().any(|d| d.kind == DiagnosticKind::Illegal);
        assert_eq!(refused, !mark_takes_setting(m, Setting::BorderColor),
            "{m:?}: `check_border` and `mark_takes_setting` disagree about the \
             closed-glyph-fill class");
    }
}

/// **A bordered ribbon is handed the line that traces its edges, written out.** The
/// message said "layer a `line`" and left the reader to find `line * range`. It is
/// built from the ribbon's own pair transform, arguments and all, and offered only
/// when it draws; a violin's `density` is no pair and keeps the general words.
#[test]
fn a_bordered_ribbon_is_handed_the_line_that_traces_its_edges() {
    let said = |l: Layer| {
        let d = check(&base().layer(l.style_border("black", 1.0)), &data());
        let m = msgs(&d);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal), "{m:?}");
        m.join("\n")
    };
    let m = said(Layer::new(Mark::Ribbon).transform(Transform::Range));
    assert!(m.contains("add `line * range` to trace both of its edges"), "{m}");
    let m = said(Layer::new(Mark::Ribbon).transform(Transform::Range).band(0.25, 0.75));
    assert!(m.contains("`line * range(0.25, 0.75)`"), "{m}");
    let m = said(Layer::new(Mark::Ribbon).bounds("life", "value"));
    assert!(m.contains("`line * bounds(life, value)`"), "{m}");
    let m = said(Layer::new(Mark::Ribbon).transform(Transform::Density));
    assert!(m.contains("layer a `line` for a visible edge") && !m.contains("to trace both of its edges"), "{m}");
}

/// **`style(center = TRUE)` on an interval with no center is refused, not dropped.**
/// The setting hides a center the statistic computed and cannot make one, so on
/// `range` it drew no dot and said nothing. Refused with the ways to a center that
/// draw here; `bounds`, with no `y`, has none of them and is told to remove it.
/// Unset and `FALSE` still pass, and so does `TRUE` where a center exists.
#[test]
fn an_explicit_center_on_an_interval_with_none_is_refused() {
    let base_c = || PlotSpec::new().data("t").x("continent").y("life");
    let centered = |l: Layer, c: Option<bool>| {
        let mut l = l;
        l.style.center = c;
        l
    };
    let d = check(&base_c().layer(centered(Layer::new(Mark::Interval).transform(Transform::Range), Some(true))), &data());
    let m = msgs(&d).join("\n");
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal)
        && m.contains("`style(center = )` asks this interval for its center dot, but `range` computes none")
        && m.contains("`interval * confidence` or `interval * deviation`")
        && m.contains("or remove the setting and add `point * mean`"), "{m}");
    // No language's literal for true: the same words reach four spellings of it.
    assert!(!m.contains("TRUE") && !m.contains("True"), "{m}");

    let d = check(&PlotSpec::new().data("t").x("gdp")
        .layer(centered(Layer::new(Mark::Interval).bounds("life", "value"), Some(true))), &data());
    let m = msgs(&d).join("\n");
    assert!(m.contains("but `bounds(life, value)` computes none") && m.contains("Remove it."), "{m}");

    for (t, c) in [(Transform::Range, None), (Transform::Range, Some(false)),
                   (Transform::Confidence, Some(true)), (Transform::Deviation, Some(true))] {
        let d = check(&base_c().layer(centered(Layer::new(Mark::Interval).transform(t.clone()), c)), &data());
        assert!(!msgs(&d).iter().any(|x| x.contains("center dot")), "{t:?} with {c:?}: {:?}", msgs(&d));
    }
}

/// **`computes_center` is what the renderer draws.** The check asks it whether a
/// statistic has a center, and the interval draws a dot exactly where the
/// transform wrote `SPAN_CENTER`. Every pair transform is drawn and the two held
/// together, so a new statistic with a center cannot be refused for lacking one.
#[test]
fn computes_center_agrees_with_the_dots_an_interval_draws() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let df = DataFrame::new()
        .with_str("g", s(&["a", "a", "a", "b", "b", "b"]))
        .with_float("v", vec![1.0, 2.0, 4.0, 3.0, 5.0, 6.0])
        .with_float("lo", vec![0.5, 1.5, 3.5, 2.5, 4.5, 5.5])
        .with_float("hi", vec![1.5, 2.5, 4.5, 3.5, 5.5, 6.5]);
    let data = HashMap::from([("d".to_string(), df)]);
    let pairs = [Transform::Range, Transform::Confidence, Transform::Deviation,
                 Transform::Bounds, Transform::SmoothBand];
    for t in pairs.iter().filter(|t| is_pair_transform(t)) {
        let (layer, spec) = match t {
            Transform::Bounds => (Layer::new(Mark::Interval).bounds("lo", "hi"), PlotSpec::new().data("d").x("g")),
            Transform::SmoothBand => (Layer::new(Mark::Interval).transform(t.clone()),
                                      PlotSpec::new().data("d").x("v").y("hi")),
            _ => (Layer::new(Mark::Interval).transform(t.clone()), PlotSpec::new().data("d").x("g").y("v")),
        };
        let spec = spec.layer(layer);
        let said = check(&spec, &data);
        assert!(!said.iter().any(Diagnostic::is_fatal), "{t:?} must draw here: {:?}", msgs(&said));
        let svg = crate::render::svg::SvgRenderer::default().render(&spec, &data);
        assert_eq!(svg.contains("<circle"), computes_center(&[t.clone()]),
            "{t:?}: the interval drew {} center dot, and `computes_center` says otherwise",
            if svg.contains("<circle") { "a" } else { "no" });
    }
}

#[test]
fn pattern_spans_the_path_strokes_and_the_fills() {
    // `pattern` is a general texture aesthetic (spec §4), realized per geometry:
    // the dash on the path strokes, a hatch on the fills — *both built*, so no
    // member of either class answers `Unsupported` any more. Each geometry takes
    // its own values; the glyphs (`point`/`text`) have no region to texture.
    let pat = |v: &str| StyleSpec { pattern: Some(v.into()), ..Default::default() };

    // The drift guard, and the one that was missing: walk **every** mark and
    // require the two statements of the class to agree. `rule_for(_).settable`
    // is what the book's generated grid prints and what `check_style` gates
    // on; `texture_of` is what the value check reads. `path` shipped with
    // those two disagreeing — the grid promised a dash the checker refused —
    // because both this test and the checker enumerated marks by hand.
    for m in &ALL_MARKS {
        assert_eq!(
            texture_of(m).is_some(),
            rule_for(m, &Channel::Pattern).settable,
            "{m:?}: the grid and the value check disagree about `pattern`"
        );
        // And whichever class it is in, its own values are accepted and the
        // other class's are refused with direction — no mark is in a class
        // whose values it then rejects.
        let Some(kind) = texture_of(m) else { continue };
        let (mine, theirs): (&[&str], &[&str]) = match kind {
            Texture::Dash => (&STROKE_DASHES, &["hatch"]),
            Texture::Hatch => (&FILL_TEXTURES, &["dashed"]),
        };
        for v in mine {
            let mut out = Vec::new();
            check_pattern(&mut out, m, &pat(v));
            assert!(out.is_empty(), "{m:?} must accept its own {v:?}: {out:?}");
        }
        for v in theirs {
            let mut out = Vec::new();
            check_pattern(&mut out, m, &pat(v));
            assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal),
                "{m:?} must refuse the other class's {v:?}: {out:?}");
        }
    }

    // **The refusal a glyph gets must name every mark that does take a texture.**
    // It listed them by hand and had gone stale: the fills read
    // "`bar`/`box`/`area`/`ribbon`", omitting `zone`, which has taken a hatch since
    // it shipped — so the engine told a reader in its own voice that the mark they
    // might want a texture on cannot have one. Asserted against `texture_of`
    // rather than against a second typed list, which is the only version of this
    // test that cannot go stale the same way (`check_polar`'s lesson).
    for glyph in [Mark::Point, Mark::Text] {
        let mut out = Vec::new();
        check_pattern(&mut out, &glyph, &pat("hatch"));
        let msg = &out[0].message;
        for m in &ALL_MARKS {
            let Some(kind) = texture_of(m) else { continue };
            assert!(
                msg.contains(&format!("`{}`", mark_name(m))),
                "the {glyph:?} refusal omits `{}`, which takes a {kind:?}: {msg}",
                mark_name(m)
            );
        }
    }

    // Strokes take the dash values; a fill texture on a stroke is refused.
    for m in [Mark::Line, Mark::Step, Mark::Interval, Mark::Path, Mark::Rule] {
        for v in ["solid", "dashed", "dotted"] {
            let mut out = Vec::new();
            check_pattern(&mut out, &m, &pat(v));
            assert!(out.is_empty(), "{m:?} accepts the stroke pattern {v:?}: {out:?}");
        }
        let mut out = Vec::new();
        check_pattern(&mut out, &m, &pat("hatch"));
        assert!(out.iter().any(|d| d.message.contains("dotted")),
            "{m:?} refuses a fill texture on a stroke, pointing at the dashes: {out:?}");
    }

    // Fills take the hatch values — none `Unsupported`, the class is closed.
    for m in [Mark::Bar, Mark::Box, Mark::Area, Mark::Ribbon] {
        for v in FILL_TEXTURES {
            let mut out = Vec::new();
            check_pattern(&mut out, &m, &pat(v));
            assert!(out.is_empty(), "{m:?} accepts the fill texture {v:?}: {out:?}");
        }
        // A stroke's dash on a fill is refused with direction — never reserved.
        let mut out = Vec::new();
        check_pattern(&mut out, &m, &pat("dashed"));
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal && d.message.contains("hatch")),
            "{m:?} refuses a stroke dash on a fill, pointing at the textures: {out:?}");
        assert!(!out.iter().any(|d| d.kind == DiagnosticKind::Unsupported),
            "{m:?} no longer reserves the fill texture: {out:?}");
    }

    // The glyphs refuse any texture.
    for m in [Mark::Point, Mark::Text] {
        let mut out = Vec::new();
        check_pattern(&mut out, &m, &pat("hatch"));
        assert!(out.iter().any(|d| d.kind == DiagnosticKind::Illegal), "{m:?} refuses a pattern: {out:?}");
    }

    // An unknown value is refused on each geometry, each pointing at its own set.
    let mut out = Vec::new();
    check_pattern(&mut out, &Mark::Line, &pat("wiggly"));
    assert!(out.iter().any(|d| d.message.contains("dotted")), "unknown stroke pattern → the dash set: {out:?}");
    let mut out = Vec::new();
    check_pattern(&mut out, &Mark::Bar, &pat("wiggly"));
    assert!(out.iter().any(|d| d.message.contains("crosshatch")), "unknown fill pattern → the texture set: {out:?}");
}

#[test]
fn pattern_channel_maps_on_strokes_and_fills_and_refused_on_glyphs() {
    // The mapped `pattern()` channel (spec §5) — `shape`'s twin, dispatching by
    // geometry: a dash per series on the strokes, a hatch per series on the fills.
    // It renders on both classes; the glyph marks refuse it.
    for m in [Mark::Line, Mark::Step, Mark::Interval, Mark::Bar, Mark::Box, Mark::Area, Mark::Ribbon] {
        assert!(rule_for(&m, &Channel::Pattern).renders.is_some(), "{m:?} draws a mapped pattern");
    }
    for m in [Mark::Point, Mark::Text] {
        assert!(rule_for(&m, &Channel::Pattern).renders.is_none(), "{m:?} refuses a mapped pattern");
    }

    // A category maps; a numeric column is refused with direction (discrete, like shape).
    let ok = base().layer(Layer::new(Mark::Line).encode(Channel::Pattern, "continent"));
    assert!(check(&ok, &data()).is_empty(), "a line mapped by a category is legal: {:?}", check(&ok, &data()));
    let bad = base().layer(Layer::new(Mark::Line).encode(Channel::Pattern, "gdp"));
    assert!(check(&bad, &data()).iter().any(|x| x.message.contains("pattern")),
        "a numeric pattern column is refused: {:?}", check(&bad, &data()));

    // Mapping and setting the texture at once is contradictory (like color/shape).
    let both = PlotSpec::new().data("t").x("continent").y("gdp")
        .layer(Layer::new(Mark::Bar).encode(Channel::Pattern, "continent").style_pattern("hatch"));
    assert!(check(&both, &data()).iter().any(|x| x.message.contains("cannot do both")),
        "map + set pattern is refused: {:?}", check(&both, &data()));
}

// -- limits: what a stated domain refuses and what it reports (spec §10) --

/// `x(<field>, limits = …)` on the plot's x axis.
fn limited(field: &str, lo: Option<f64>, hi: Option<f64>) -> PlotSpec {
    let mut s = base();
    s.x = Some(ChannelDef::field(field).with_limits(lo, hi));
    s
}

#[test]
fn a_stated_domain_that_keeps_everything_says_nothing() {
    // gdp runs 1..3. A domain around it excludes no row, so there is nothing
    // to report — the extension direction is silent, which is what makes it
    // usable for a periodic axis.
    let spec = limited("gdp", Some(0.0), Some(10.0)).layer(Layer::new(Mark::Point));
    assert!(check(&spec, &data()).is_empty(), "{:?}", msgs(&check(&spec, &data())));
}

#[test]
fn excluded_rows_are_counted_aloud_but_still_draw() {
    // The rule is not *never drop a row* but *never drop one in silence*, and
    // here the dropping is the instruction — so it is an Assumption where the
    // same condition under `scale = "log"` is a refusal.
    let spec = limited("gdp", Some(2.0), None).layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Assumption], "{:?}", msgs(&d));
    assert!(d[0].message.contains("excludes 1 of 3 rows"), "{}", d[0].message);
}

#[test]
fn a_y_limit_on_a_plane_cut_into_cells_drops_its_rows_as_an_x_limit_does() {
    // (ruled 2026-12-04) A layer read over two positions groups by both, so `y`'s
    // values are input as much as `x`'s. The `y` limit used to be skipped as the
    // axis a statistic writes: the rows past it were binned, their cells hidden
    // past the axis, and their means set the key's range, with no note.
    let with_y_limit = |layer: Layer| {
        let mut s = base();
        s.y = Some(ChannelDef::field("life").with_limits(Some(5.0), None));
        s.layer(layer)
    };
    for (layer, what) in [
        (Layer::new(Mark::Zone).transform(Transform::Bin).transform(Transform::Mean)
            .encode(Channel::Color, "value"), "zone * bin * mean"),
        (Layer::new(Mark::Zone).transform(Transform::Bin), "zone * bin"),
        (Layer::new(Mark::Path).transform(Transform::Density), "path * density"),
    ] {
        let spec = with_y_limit(layer);
        let cut = limit_cut(&spec, &spec.layers[0], &data()["t"]);
        assert_eq!(cut.keep, vec![false, true, true], "{what} drops the row below the limit");
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.message.contains("`y(life, limits = …)` excludes 1 of 3 rows")),
            "{what} says so: {:?}", msgs(&d));
    }
    // A flat bar still measures along `y`: there the limit judges the computed
    // means, so no row is dropped before the statistic.
    let mut bar = PlotSpec::new().data("t").x("continent");
    bar.y = Some(ChannelDef::field("life").with_limits(Some(5.0), None));
    let bar = bar.layer(Layer::new(Mark::Bar).transform(Transform::Mean));
    assert!(limit_cut(&bar, &bar.layers[0], &data()["t"]).keep.iter().all(|&k| k),
        "a bar's measure axis keeps its rows");
}

#[test]
fn a_limit_on_a_computed_color_cuts_no_row_and_one_on_a_tables_column_does() {
    // (ruled 2026-12-22) The ordering rule on the channels that are not positions:
    // a mean is judged after it is computed, so the rows it reads are all kept, and
    // a column no transform touches is cut before the transform, as it always was.
    let kept = |mark: Mark, y: &str, t: Option<Transform>, channel: Channel| {
        let layer = Layer::new(mark)
            .encode_def(channel, ChannelDef::field("life").with_limits(Some(1e6), Some(2e6)));
        let layer = match t { Some(t) => layer.transform(t), None => layer };
        let s = PlotSpec::new().data("t").x("continent").y(y).layer(layer);
        limit_cut(&s, &s.layers[0], &data()["t"]).keep.iter().filter(|&&k| k).count()
    };
    for (mark, y, channel) in [(Mark::Zone, "region", Channel::Color), (Mark::Point, "life", Channel::Color),
                               (Mark::Point, "life", Channel::Size), (Mark::Point, "life", Channel::Opacity)] {
        let what = format!("{mark:?} {channel:?}");
        assert_eq!(kept(mark.clone(), y, Some(Transform::Mean), channel.clone()), 3, "{what} of a mean");
        assert_eq!(kept(mark, y, None, channel), 0, "{what} of the table's own column");
    }
}

#[test]
fn outside_needs_limits_and_a_channel_that_measures() {
    use crate::ir::Outside;
    let refused = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let end = |field: &str| ChannelDef::field(field).with_outside(Outside::End);
    let point = |channel: Channel, def: ChannelDef| PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).encode_def(channel, def));
    for channel in [Channel::Color, Channel::Size, Channel::Opacity] {
        assert!(refused(&point(channel.clone(), end("gdp").with_limits(Some(1.5), None))).is_empty(), "{channel:?}");
        let bare = refused(&point(channel.clone(), end("gdp")));
        assert!(bare.len() == 1 && bare[0].contains("so no value is outside"), "{channel:?}: {bare:?}");
    }
    let mut x = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Point));
    x.x = Some(end("gdp").with_limits(Some(0.0), Some(9.0)));
    assert!(refused(&x).iter().any(|m| m.contains("would show a value it does not have")), "{:?}", refused(&x));
    let shape = refused(&point(Channel::Shape, end("region")));
    assert!(shape.iter().any(|m| m.contains("`outside` on `shape(region)`")), "{shape:?}");
    let category = refused(&point(Channel::Color, end("region")));
    assert!(category.len() == 1 && category[0].contains("a category has no range"), "{category:?}");

    // One legend, one answer: two layers of one column agree on it.
    let two = PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).encode_def(Channel::Color, end("gdp").with_limits(Some(1.5), None)))
        .layer(Layer::new(Mark::Line).encode_def(Channel::Color, ChannelDef::field("gdp").with_limits(Some(1.5), None)));
    assert!(refused(&two).iter().any(|m| m.contains("the same `outside`")), "{:?}", refused(&two));
}

#[test]
fn a_domain_that_keeps_no_row_is_fatal() {
    // An empty panel with fabricated axes is the failure §12 has been burned
    // by three times, so this one end of the rule is a refusal.
    let spec = limited("gdp", Some(100.0), Some(200.0)).layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("leaves no rows at all"), "{}", d[0].message);
    assert!(d[0].message.contains("runs 1 to 3"), "it names the range the column has: {}", d[0].message);
}

#[test]
fn a_backwards_domain_is_refused_once_and_not_blamed_on_the_data() {
    // Both a malformed pair and an emptied frame would fire here. Only the
    // first is the caller's actual mistake, and §12 wants one diagnostic per
    // undrawable thing rather than the true-but-useless second.
    let spec = limited("gdp", Some(20.0), Some(5.0)).layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert_eq!(kinds(&d), vec![DiagnosticKind::Illegal], "{:?}", msgs(&d));
    assert!(d[0].message.contains("run backwards"), "{}", d[0].message);
    assert!(d[0].message.contains("Write 5 to 20") && !d[0].message.contains("c("),
        "it shows the fix, in words every binding reads: {}", d[0].message);
}

#[test]
fn a_category_has_no_range_to_lie_inside_and_the_refusal_names_order() {
    // ggplot2 gives discrete limits a second meaning — select and reorder.
    // gog has `order()` for that job, so the word keeps one meaning (§13).
    let mut spec = PlotSpec::new().data("t").y("gdp");
    spec.x = Some(ChannelDef::field("continent").with_limits(Some(0.0), Some(5.0)));
    let spec = spec.layer(Layer::new(Mark::Bar));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("order(continent)")), "{:?}", msgs(&d));
}

#[test]
fn limits_span_exactly_the_channels_that_read_a_scale() {
    // Law 1: a domain is a scale property, so it reaches every channel that
    // carries a magnitude and no channel that answers *which one?*.
    for c in ALL_CHANNELS {
        let takes = reads_a_scale(&c);
        let field = if takes { "gdp" } else { "continent" };
        let ftype = if takes { VarType::Continuous } else { VarType::Discrete };
        // A mark that actually *has* this channel, so the loop reaches the
        // limits check rather than refusing the binding one step earlier.
        let Some(mark) = ALL_MARKS.iter().find(|m| {
            let r = rule_for(m, &c);
            r.obligation != Obligation::Cannot && r.accepts.accepts(ftype)
        }) else { continue };
        let spec = base().layer(
            Layer::new(mark.clone()).encode_def(
                c.clone(), ChannelDef::field(field).with_limits(Some(0.0), Some(100.0))));
        let refused = check(&spec, &data()).iter().any(|x|
            x.message.contains("no range along it for limits to cut"));
        assert_eq!(refused, !takes,
            "{c:?} on {mark:?}: limits should be {} here",
            if takes { "accepted" } else { "refused" });
    }
}

#[test]
fn a_tick_count_spans_the_channels_with_an_axis_and_no_others() {
    // The line between `tick_count` and `limits`, stated as a test because it
    // is the one thing about this parameter that is easy to get wrong. Both
    // describe the scale, so both ride the binding — but `limits` states a
    // **domain**, which all six magnitude channels have, while this states how
    // many ticks an **axis** gets, and only the three positions draw one. A
    // legend names three rows structurally, so there is no count to choose.
    for c in ALL_CHANNELS {
        let position = matches!(c, Channel::X | Channel::Y | Channel::Z);
        let Some(mark) = ALL_MARKS.iter().find(|m| {
            let r = rule_for(m, &c);
            r.obligation != Obligation::Cannot && r.accepts.accepts(VarType::Continuous)
        }) else { continue };
        let spec = base().layer(
            Layer::new(mark.clone()).encode_def(
                c.clone(), ChannelDef::field("gdp").with_tick_count(8)));
        let refused = check(&spec, &data()).iter().any(|x|
            x.message.contains("has no axis, so there are no ticks to count"));
        assert_eq!(refused, !position,
            "{c:?} on {mark:?}: tick_count should be {} here",
            if position { "accepted" } else { "refused" });
    }
}

#[test]
fn stated_ticks_span_the_channels_with_an_axis_and_no_others() {
    // `ticks` reaches the channels `tick_count` reaches, for its reason: only the
    // three positions draw an axis (ruled 2026-12-03).
    for c in ALL_CHANNELS {
        let position = matches!(c, Channel::X | Channel::Y | Channel::Z);
        let Some(mark) = ALL_MARKS.iter().find(|m| {
            let r = rule_for(m, &c);
            r.obligation != Obligation::Cannot && r.accepts.accepts(VarType::Continuous)
        }) else { continue };
        let spec = base().layer(
            Layer::new(mark.clone()).encode_def(
                c.clone(), ChannelDef::field("gdp").with_ticks(vec![1.0, 2.0])));
        let refused = check(&spec, &data()).iter().any(|x|
            x.message.contains("has no axis, so there are no ticks to place"));
        assert_eq!(refused, !position,
            "{c:?} on {mark:?}: ticks should be {} here",
            if position { "accepted" } else { "refused" });
    }
}

#[test]
fn stated_ticks_are_refused_where_they_cannot_describe_an_axis() {
    let said = |def: ChannelDef| -> Vec<String> {
        let mut spec = base().layer(Layer::new(Mark::Point));
        spec.x = Some(def);
        check(&spec, &data()).into_iter().map(|d| d.message).collect()
    };
    let has = |msgs: &[String], want: &str| msgs.iter().any(|m| m.contains(want));
    assert!(has(&said(ChannelDef::field("gdp").with_ticks(vec![1.0])), "at least two"));
    assert!(has(&said(ChannelDef::field("gdp").with_ticks(vec![1.0, 1.0, 2.0])), "twice"));
    assert!(has(&said(ChannelDef::field("gdp").with_ticks(vec![1.0, 2.0]).with_tick_count(5)),
                "both `ticks` and `tick_count`"));
    assert!(has(&said(ChannelDef::field("gdp").with_scale(ScaleType::Log).with_ticks(vec![0.0, 1.0])),
                "undefined at zero"));
    assert!(has(&said(ChannelDef::field("continent").with_ticks(vec![1.0, 2.0])), "is text"));
    // Names are for a categorical axis (ruled 2026-12-22), where one is enough.
    let named = |field: &str, names: &[&str]| said(ChannelDef::field(field).with_tick_names(names));
    assert!(!has(&named("continent", &["Asia"]), "ticks"));
    assert!(has(&named("continent", &["Asia", "Asia"]), "twice"));
    assert!(has(&named("gdp", &["low"]), "is not a column of text"));
    let many: Vec<f64> = (0..30).map(|k| k as f64).collect();
    assert!(has(&said(ChannelDef::field("gdp").with_ticks(many)), "draws at most"));
    // And a list that can describe the axis is accepted.
    assert!(!has(&said(ChannelDef::field("gdp").with_ticks(vec![1.0, 2.0, 3.0])), "ticks"));
}

/// **What is stated about an axis is judged whoever writes its values** (2026-12-22).
/// The axis a transform writes skipped the checks with its missing column, so
/// `y(count, ticks = c(4, 4))` under a `bar * count` drew the default ticks in silence,
/// and a flow answered `x` and ignored `y`.
#[test]
fn a_computed_axis_and_a_flows_count_are_checked_as_a_measured_axis_is() {
    let ask = |ch: Channel, def: ChannelDef, l: Layer| -> Vec<String> {
        let mut spec = PlotSpec::new().data("t").layer(l);
        match ch { Channel::X => spec.x = Some(def), _ => spec.y = Some(def) }
        check(&spec, &data()).into_iter().filter(|d| d.is_fatal()).map(|d| d.message).collect()
    };
    let bars = || { let mut l = Layer::new(Mark::Bar); l.transforms.push(Transform::Count); l.encodings.insert(Channel::X, ChannelDef::field("continent")); l };
    let flow = || Layer::new(Mark::Ribbon).flow(&["continent", "region"]);
    let scaled = |f: &str, s: ScaleType| ChannelDef::field(f).with_scale(s);
    let freed = |f: &str| { let mut d = ChannelDef::field(f); d.free = true; d };
    for (what, field, ch, layer) in [
        ("count", "count", Channel::Y, bars as fn() -> Layer),
        ("flow on y", "gdp", Channel::Y, flow), ("flow on x", "gdp", Channel::X, flow),
    ] {
        for (def, want) in [
            (ChannelDef::field(field).with_ticks(vec![4.0, 4.0]), "twice"),
            (ChannelDef::field(field).with_ticks(vec![4.0]), "at least two"),
            (ChannelDef::field(field).with_tick_names(&["low"]), "is not a column of text"),
            (ChannelDef::field(field).with_ticks(vec![0.0, 2.0]).with_tick_count(3), "both `ticks` and `tick_count`"),
            (scaled(field, ScaleType::Category), "scale = \"category\""),
            (scaled(field, ScaleType::Time), "scale = \"time\""),
            (freed(field), "this plot has one panel"),
        ] {
            let said = ask(ch.clone(), def, layer());
            assert!(said.len() == 1 && said[0].contains(want), "{what}, {want}: {said:?}");
        }
        assert!(ask(ch.clone(), ChannelDef::field(field).with_ticks(vec![0.0, 1.0]), layer()).is_empty(), "{what}");
    }
    let said = ask(Channel::Y, scaled("count", ScaleType::Time), bars());
    assert!(said[0].contains("Remove the scale") && !said[0].contains("Store"), "{said:?}");
}

/// **A partition's axes carry no numbers, so nothing sets their ticks or their numbers**
/// (2026-12-22, from the ruling of 2026-11-18). `tick_count` was accepted and changed
/// nothing, stated `ticks` were sent to it, and `decimals` was accepted too.
#[test]
fn a_partition_takes_no_ticks_and_no_way_of_writing_numbers() {
    let text = || Layer::new(Mark::Text).partition(&["continent", "region"]);
    for cross in [false, true] {
        for (def, word) in [
            (ChannelDef::field("gdp").with_tick_count(3), "tick_count"),
            (ChannelDef::field("gdp").with_tick_count(1), "tick_count"),
            (ChannelDef::field("gdp").with_ticks(vec![1.0, 2.0]), "ticks"),
            (ChannelDef::field("gdp").with_ticks(vec![1.0]), "ticks"),
        ] {
            let mut zone = Layer::new(Mark::Zone).partition(&["continent", "region"]);
            zone.partition.as_mut().unwrap().cross = cross;
            // Two layers, one message: the plot says it once.
            let mut spec = PlotSpec::new().data("t").layer(zone);
            if !cross { spec = spec.layer(text().encode(Channel::Label, "name")); }
            spec.x = Some(def);
            let said: Vec<String> = check(&spec, &data()).into_iter()
                .filter(|d| d.is_fatal()).map(|d| d.message).collect();
            assert!(said.len() == 1 && said[0].contains("a partition draws its axes without numbers")
                && said[0].ends_with(&format!("Drop `{word}`.")), "{said:?}");
        }
    }
    let mut spec = PlotSpec::new().data("t").layer(Layer::new(Mark::Zone).partition(&["continent", "region"]));
    let mut def = ChannelDef::field("gdp");
    def.decimals = Some(2);
    spec.x = Some(def);
    let said = msgs(&check(&spec, &data()));
    assert!(said.iter().any(|m| m.contains("without numbers") && m.contains("Leave `decimals` out")), "{said:?}");
    let mut spec = PlotSpec::new().data("t").layer(Layer::new(Mark::Ribbon).flow_shared("continent", "region"));
    let mut def = ChannelDef::field("gdp");
    def.percent = Some(true);
    spec.x = Some(def);
    let said = msgs(&check(&spec, &data()));
    assert!(said.iter().any(|m| m.contains("draws no axis") && m.contains("Leave `percent` out")), "{said:?}");
}

#[test]
fn a_misspelled_category_is_answered_only_with_a_close_one() {
    let known: Vec<String> = ["Asia", "Cuba", "Mali", "Norway", "Rwanda"].map(String::from).to_vec();
    let near = |name: &str| super::near_category(name, known.iter());
    for (name, meant) in [("Asai", "Asia"), ("asia", "Asia"), ("Cubaa", "Cuba"), ("Norwey", "Norway"), ("Ruanada", "Rwanda")] {
        assert_eq!(near(name), format!(" Did you mean \"{meant}\"?"), "{name}");
    }
    for name in ["USA", "Mars", "Oslo"] { assert_eq!(near(name), "", "{name}") }
}

#[test]
fn a_tick_count_under_two_is_refused_rather_than_clamped() {
    // One tick shows a place and no direction; zero is an axis with no scale
    // on it. Reported rather than quietly replaced by the default, because
    // `tick_count = 1` is a mistake about what a tick is, and drawing five
    // would leave the caller believing otherwise.
    for n in [0usize, 1] {
        let mut spec = base();
        spec.x = Some(ChannelDef::field("gdp").with_tick_count(n));
        let spec = spec.layer(Layer::new(Mark::Point));
        let d = check(&spec, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
            && x.message.contains("at least two ticks")),
            "tick_count = {n} was accepted: {:?}", msgs(&d));
    }
}

/// **A tick count too large to hold is refused** (2026-11-12): the wire reads
/// `1e20` as `usize::MAX`, and the axis drew with a note printing that number. A
/// count that fits still draws, up to the axis's most, with its note.
#[test]
fn a_tick_count_too_large_to_hold_is_refused_and_one_that_fits_draws() {
    let at = |n: usize| {
        let mut spec = base();
        spec.x = Some(ChannelDef::field("gdp").with_tick_count(n));
        check(&spec.layer(Layer::new(Mark::Point)), &data())
    };
    let d = at(usize::MAX);
    assert!(d.iter().any(|x| x.is_fatal() && x.message.contains("too large to hold")
        && x.message.contains("at most 26 ticks")), "{:?}", msgs(&d));
    assert!(at(40).iter().all(|x| !x.is_fatal()), "{:?}", msgs(&at(40)));
}

#[test]
fn a_categorical_axis_takes_its_tick_count_from_the_data() {
    // The levels *are* the ticks, so a count would have to invent or hide
    // one. Directed at the two atoms that do the jobs a caller might be
    // reaching for, exactly as a categorical `limits` is.
    let mut spec = base();
    spec.x = Some(ChannelDef::field("continent").with_tick_count(3));
    let spec = spec.layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("one tick per category")
        && x.message.contains("order(continent)")), "{:?}", msgs(&d));
}

#[test]
fn a_layer_may_not_state_its_own_tick_count() {
    // Third parameter through the plot-scoped-scale door, and the mildest:
    // two layers asking for different counts is one axis asked to carry two
    // sets of ticks, and whichever came first would win silently.
    let mut spec = base();
    spec.x = Some(ChannelDef::field("gdp").with_tick_count(4));
    let spec = spec.layer(
        Layer::new(Mark::Point).encode_def(
            Channel::X, ChannelDef::field("gdp").with_tick_count(9)));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("its own tick count")), "{:?}", msgs(&d));
}

#[test]
fn a_layer_may_not_state_its_own_domain() {
    // One axis, one domain — a layer stating its own is the same two
    // coordinate spaces in one panel that a per-layer *scale* would be.
    let spec = limited("gdp", Some(0.0), Some(10.0)).layer(
        Layer::new(Mark::Point).encode_def(
            Channel::X, ChannelDef::field("gdp").with_limits(Some(0.0), Some(2.0))));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("its own limits")), "{:?}", msgs(&d));
}

#[test]
fn a_log_domain_cannot_reach_zero() {
    let mut spec = base();
    spec.x = Some(ChannelDef::field("gdp").with_scale(ScaleType::Log)
        .with_limits(Some(0.0), Some(100.0)));
    let spec = spec.layer(Layer::new(Mark::Point));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal
        && x.message.contains("undefined at zero and below")), "{:?}", msgs(&d));
}

// -----------------------------------------------------------------------
// Accepted and dropped: the 2026-09-23 round, one refusal each
// -----------------------------------------------------------------------

fn strip() -> PlotSpec {
    PlotSpec::new().data("t").x("continent").y("life")
}

fn jittered(amount: f64) -> PlotSpec {
    let mut layer = Layer::new(Mark::Point).transform(Transform::Jitter);
    layer.jitter = Some(crate::ir::JitterSpec { amount: Some(amount) });
    strip().layer(layer)
}

/// `jitter` stays inside its own category: up to 2.5 draws, past it is refused
/// with the amount that fits. A renderer test holds the number to the band.
#[test]
fn a_jitter_wide_enough_to_cross_into_the_next_category_is_refused() {
    for ok in [0.5, 1.0, JITTER_MAX] {
        assert!(check(&jittered(ok), &data()).is_empty(), "jitter({ok}) was refused");
    }
    // Zero moves nothing: drawn, with a note naming the ways to mean something.
    let d = check(&jittered(0.0), &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert_eq!(d[0].kind, DiagnosticKind::Assumption, "{:?}", msgs(&d));
    assert!(d[0].message.contains("`jitter(0)` moves no point")
        && d[0].message.contains("Drop `jitter`")
        && d[0].message.contains("Drawn as asked."), "{:?}", msgs(&d));
    for wide in [2.6, 3.0, 4.0] {
        let d = check(&jittered(wide), &data());
        assert_eq!(d.len(), 1, "one refusal for jitter({wide}): {:?}", msgs(&d));
        assert_eq!(d[0].kind, DiagnosticKind::Illegal);
        assert!(d[0].message.contains(&format!("`jitter({wide})`"))
            && d[0].message.contains("`jitter(2.5)`"), "{:?}", msgs(&d));
    }
}

fn ordered_by(key: &str) -> Vec<Diagnostic> {
    let spec = PlotSpec::new().data("t").x("continent").y("gdp")
        .layer(Layer::new(Mark::Bar)).order(key);
    check(&spec, &data())
}

/// `order()` by another column reads numbers. Text has none to sort by and a
/// missing column has nothing, and both drew the axis in row order in silence.
#[test]
fn order_by_a_column_of_text_or_no_column_is_refused_with_the_two_ways_that_work() {
    for fine in ["continent", "gdp", "life"] {
        assert!(ordered_by(fine).is_empty(), "order({fine}) was refused");
    }
    let d = ordered_by("region");
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("`region` holds text")
        && d[0].message.contains("`order(continent)`"), "{:?}", msgs(&d));
    let d = ordered_by("nowhere");
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("no `nowhere` column"), "{:?}", msgs(&d));
}

/// A rule is one line per row. A layer naming both positions asked for two, and
/// the second was never read.
#[test]
fn a_rule_naming_both_positions_is_refused_toward_two_layers() {
    let both = base().layer(Layer::new(Mark::Point)).layer(
        Layer::new(Mark::Rule).encode(Channel::X, "gdp").encode(Channel::Y, "life"));
    let d = check(&both, &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("`rule + x(gdp) + rule + y(life)`"), "{:?}", msgs(&d));
    // One position on each of two layers is the sentence the refusal names.
    let two = base().layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Rule).encode(Channel::X, "gdp"))
        .layer(Layer::new(Mark::Rule).encode(Channel::Y, "life"));
    assert!(check(&two, &data()).is_empty(), "{:?}", msgs(&check(&two, &data())));
}

/// In a cube `z` is a position like `x` and `y`. A rule placed by one of the
/// three is the plane across the other two, refused as that plane and named by
/// its own axis, and a layer naming two of the three is refused as it is on the
/// page, with no plane to name. `rule + z(h)` was told it had no position, and
/// `rule + x(a) + z(h)` was read as the plane `x = a` with `h` unread.
#[test]
fn a_rule_in_a_cube_takes_one_position_and_is_named_by_it() {
    let level = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Rule).encode(Channel::Z, "gdp"));
    let d = check(&level, &data());
    assert_eq!(d.len(), 1, "the level plane has a position: {:?}", msgs(&d));
    assert!(d[0].message.contains(
        "`rule + z(gdp)` in a cube is a **plane**: it marks `gdp` on `z` and spans `x` and `y`"),
        "{:?}", msgs(&d));

    let upright = base().z("value").layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Rule).encode(Channel::X, "gdp"));
    let d = check(&upright, &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains(
        "`rule + x(gdp)` in a cube is a **plane**: it marks `gdp` on `x` and spans `y` and `z`"),
        "{:?}", msgs(&d));

    let two = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Rule).encode(Channel::X, "gdp").encode(Channel::Z, "value"));
    let d = check(&two, &data());
    assert_eq!(d.len(), 1, "one refusal, and no plane named: {:?}", msgs(&d));
    assert!(d[0].message.contains("names two — `x(gdp)` and `z(value)`")
        && d[0].message.contains("`rule + x(gdp)` or `rule + z(value)`")
        && !d[0].message.contains("plane"), "{:?}", msgs(&d));
}

/// A mark that refuses a transform says so once. The group-by's questions and the
/// tally's used to follow, asked of a sentence the reader had been told to rewrite,
/// and the tally's named `zone` in a sentence with no zone in it.
#[test]
fn a_path_refusing_a_statistic_says_it_once() {
    for t in [Transform::Mean, Transform::Sum, Transform::Count] {
        let spec = PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(Mark::Path).transform(t.clone()));
        let d = check(&spec, &data());
        assert_eq!(d.len(), 1, "path * {t:?}: {:?}", msgs(&d));
        assert!(d[0].message.contains("Use `line *"), "{:?}", msgs(&d));
        assert!(!d[0].message.contains("zone"), "{:?}", msgs(&d));
    }
}

/// Both positions wrong is one mistake, and it is said once, naming both.
#[test]
fn a_two_axis_refusal_names_both_axes_once() {
    let tile = PlotSpec::new().data("t").x("continent").y("region")
        .layer(Layer::new(Mark::Zone).transform(Transform::Bin));
    let d = check(&tile, &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("`x(continent)` and `y(region)` are both categorical"),
            "{:?}", msgs(&d));
    // A scatter's numbers: `data()`'s evenly spaced 1, 2, 3 is a grid, whose tally
    // refusal gives its own reason.
    let loose = base().layer(Layer::new(Mark::Zone).transform(Transform::Count));
    let d = check(&loose, &scatter_data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("`x(gdp)` and `y(life)` are both continuous"),
            "{:?}", msgs(&d));
}

/// Composed with a measurement, `proportion` normalizes it rather than tallying,
/// so the tally's question about the axes is not asked of it.
#[test]
fn a_normalizer_is_not_refused_as_a_tally() {
    let spec = base().layer(Layer::new(Mark::Zone)
        .transform(Transform::Density).transform(Transform::Proportion));
    let d = check(&spec, &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("has nothing to normalize"), "{:?}", msgs(&d));
}

/// The bare-zone refusal lists every source of sides the book teaches, the
/// boundary included.
#[test]
fn a_zone_with_no_sides_is_told_all_six_sources() {
    let d = check(&base().layer(Layer::new(Mark::Zone)), &scatter_data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("Six things can")
        && d[0].message.contains("`zone * contour")
        && d[0].message.contains("group(<region>)"), "{:?}", msgs(&d));
}

fn hollow(style: impl Fn(&mut StyleSpec)) -> Vec<Diagnostic> {
    let mut layer = Layer::new(Mark::Point);
    layer.style.color = Some("none".into());
    style(&mut layer.style);
    check(&base().layer(layer), &data())
}

/// `opacity` fades what `color` paints. With no fill there is nothing to fade,
/// and the direction is the border color that draws what was asked.
#[test]
fn opacity_with_nothing_to_fade_is_refused_toward_a_translucent_border() {
    let d = hollow(|s| {
        s.border_color = Some("steelblue".into());
        s.opacity = Some(0.3);
    });
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("border_color = \"#4682b44d\"")
        && d[0].message.contains("steelblue outline at 30%"), "{:?}", msgs(&d));
    // The answer it gives draws, and a hollow point with no opacity is untouched.
    assert!(hollow(|s| s.border_color = Some("#4682b44d".into())).is_empty());
    // A fill to fade is the ordinary case, border or not.
    let mut filled = Layer::new(Mark::Point);
    filled.style.opacity = Some(0.3);
    filled.style.border_color = Some("black".into());
    assert!(check(&base().layer(filled), &data()).is_empty());
    // A mark with no border is told to drop it or give a color.
    let mut line = Layer::new(Mark::Line);
    line.style.color = Some("transparent".into());
    line.style.opacity = Some(0.5);
    let d = check(&base().layer(line), &data());
    assert!(d.iter().any(|x| x.message.contains("give the line a color")), "{:?}", msgs(&d));
    // A zero alpha is no paint too (ruled 2026-12-02), and the refusal quotes the
    // color as written. A fill with any alpha left still fades.
    for clear in ["#00000000", "#fff0"] {
        let d = hollow(|s| {
            s.color = Some(clear.into());
            s.border_color = Some("steelblue".into());
            s.opacity = Some(0.3);
        });
        assert!(d.iter().any(|x| x.message.contains(&format!("`color = \"{clear}\"` paints nothing"))),
            "{clear}: {:?}", msgs(&d));
    }
    assert!(hollow(|s| {
        s.color = Some("#00000001".into());
        s.border_color = Some("steelblue".into());
        s.opacity = Some(0.3);
    }).is_empty(), "an alpha of 1 still paints");
}

/// Every channel that splits, splits: `pattern` and `shape` are a split for a
/// statistic's rows and for `dodge`/`stack`, where only `color` and `group` were.
#[test]
fn every_channel_that_splits_is_a_split_for_the_statistics() {
    let layer = Layer::new(Mark::Point).encode(Channel::Color, "continent")
        .encode(Channel::Group, "region").encode(Channel::Shape, "region");
    assert_eq!(split_fields_of(&layer), vec!["continent", "region"]);
    let spec = PlotSpec::new().data("t").x("continent").y("life").layer(
        Layer::new(Mark::Bar).transform(Transform::Mean).transform(Transform::Dodge)
            .encode(Channel::Pattern, "region"));
    let d = check(&spec, &data());
    assert!(d.is_empty(), "a pattern split is a split to dodge: {:?}", msgs(&d));
}

/// A tally or an estimate draws its own number, so a column the table holds, named
/// on the axis it draws on, is read by nothing: refused, toward the reading that
/// uses the column. The measure's own name titles the axis.
#[test]
fn a_column_named_where_a_tally_draws_is_refused() {
    let on = |mark: Mark, ts: &[Transform], x: &str, y: &str| {
        let mut layer = Layer::new(mark);
        for t in ts { layer = layer.transform(t.clone()); }
        check(&PlotSpec::new().data("t").x(x).y(y).layer(layer), &data())
    };
    for (mark, ts, x, y, direction) in [
        (Mark::Bar, vec![Transform::Count], "continent", "life", "`bar * mean`"),
        (Mark::Bar, vec![Transform::Proportion], "continent", "gdp", "`bar * sum * proportion`"),
        (Mark::Bar, vec![Transform::Bin], "gdp", "life", "`bar * bin * mean`"),
        (Mark::Line, vec![Transform::Density], "gdp", "life", "`path * density + x(gdp) + y(life)`"),
        (Mark::Point, vec![Transform::Bin, Transform::Stack], "gdp", "life", "`point * bin * mean`"),
    ] {
        let d = on(mark.clone(), &ts, x, y);
        assert_eq!(d.len(), 1, "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
        assert!(d[0].message.contains(&format!("`y({y})` names a column it never reads"))
            && d[0].message.contains(direction) && d[0].message.contains("`y_label()`"),
            "{:?}", msgs(&d));
    }
    // With no other position, the column on `y` is the one the tally counts, and
    // the layer lies on its side (2026-11-15), as `bar * bin + y(life)` does. It was
    // refused toward `x(life)` until then.
    let alone = check(&PlotSpec::new().data("t").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Density)), &data());
    assert!(alone.is_empty(), "a density on its side draws: {:?}", msgs(&alone));
    // A category on `y` lays a counting point on its side, as it does a bar, so the
    // two are refused alike, once: `bin` cannot cut the category, with the color
    // split as the direction. Read upright, the point was told `y(region)` was never
    // read; then both were also told `x(gdp)` was never read and sent to
    // `* bin * mean`, which `bin` refuses for the same category.
    for mark in [Mark::Bar, Mark::Point] {
        let ts: &[Transform] = if mark == Mark::Point { &[Transform::Bin, Transform::Stack] } else { &[Transform::Bin] };
        let d = msgs(&on(mark.clone(), ts, "gdp", "region"));
        let m = mark_name(&mark);
        assert!(d.iter().any(|s| s.contains("`bin` cuts a continuous axis into intervals, and `y(region)`")
                && s.contains(&format!("`{m} * count`"))
                && s.contains("keep `x(gdp)` and write `color(region)` in place of `y(region)`"))
            && d.len() == 1, "{mark:?}: {d:?}");
    }
    // A number beside a category is the violin's sentence, and there `density`
    // does read the number, so the column is not "never read" and there is a
    // number line. One refusal, naming the marks that draw the violin, with the
    // column's spread within each category offered both ways, both columns kept on
    // the axes they were written on, and each sentence offered passing `check()`.
    for (x, y) in [("continent", "life"), ("life", "continent")] {
        for mark in [Mark::Point, Mark::Bar] {
            let d = msgs(&on(mark.clone(), &[Transform::Density], x, y));
            let m = mark_name(&mark);
            assert!(d.len() == 1
                && d[0].contains(&format!("`{m} * density` with `x({x})` and `y({y})` asks for a violin"))
                && d[0].contains(&format!("A `{m}` cannot draw it"))
                && !d[0].contains("never reads") && !d[0].contains("no number line"),
                "{m} x({x}) + y({y}): {d:?}");
        }
        let d = msgs(&on(Mark::Point, &[Transform::Density], x, y));
        let curve = "`line * density + x(life) + color(continent)`";
        let violin = format!("`ribbon * density + x({x}) + y({y})`");
        assert!(d.iter().any(|s| s.contains(curve) && s.contains(&violin) && !s.contains("path * density")),
            "x({x}) + y({y}): {d:?}");
        let offered = [
            PlotSpec::new().data("t").x("life")
                .layer(Layer::new(Mark::Line).transform(Transform::Density)
                    .encode(Channel::Color, "continent")),
            PlotSpec::new().data("t").x(x).y(y)
                .layer(Layer::new(Mark::Ribbon).transform(Transform::Density)),
        ];
        for spec in offered {
            let d = check(&spec, &data());
            assert!(!d.iter().any(Diagnostic::is_fatal), "offered but refused: {:?}", msgs(&d));
        }
    }
    // The measure's own name is the output's name, and titles the axis.
    assert!(on(Mark::Bar, &[Transform::Count], "continent", "count").is_empty());
    // Beside a statistic that reads a column, the name is that statistic's input.
    assert!(on(Mark::Bar, &[Transform::Bin, Transform::Mean], "gdp", "life").is_empty());
}

/// **One axis holds one kind of number.** Two layers whose transforms invent their
/// measure on one axis must invent the same one. A count beside a density
/// estimate, a share beside an estimate, or a count beside a share is refused,
/// once, toward two plots, one below the other. Two counts, or a line over an area
/// of one estimate, still share the axis.
#[test]
fn an_axis_takes_one_invented_measure() {
    let with = |layers: &[(Mark, &[Transform])], x: &str| {
        let mut spec = PlotSpec::new().data("t").x(x);
        for (mark, ts) in layers {
            let mut layer = Layer::new(mark.clone());
            for t in ts.iter() { layer = layer.transform(t.clone()); }
            spec = spec.layer(layer);
        }
        check(&spec, &data())
    };
    let one = "An axis holds one kind of number";
    let (bin, density) = (&[Transform::Bin][..], &[Transform::Density][..]);
    let bin_share = &[Transform::Bin, Transform::Proportion][..];
    for (layers, x, first, second) in [
        (vec![(Mark::Bar, bin), (Mark::Line, density)], "gdp",
         "`bar * bin` draws counts on `y`", "`line * density` draws density estimates there"),
        (vec![(Mark::Bar, bin_share), (Mark::Line, density)], "gdp",
         "`bar * bin * proportion` draws shares", "`line * density` draws density estimates"),
        (vec![(Mark::Bar, bin), (Mark::Point, bin_share)], "gdp",
         "`bar * bin` draws counts", "`point * bin * proportion` draws shares"),
        (vec![(Mark::Bar, &[Transform::Count][..]), (Mark::Point, &[Transform::Proportion][..])],
         "continent", "`bar * count` draws counts", "`point * proportion` draws shares"),
    ] {
        let d = with(&layers, x);
        let said: Vec<&Diagnostic> = d.iter().filter(|m| m.message.contains(one)).collect();
        assert_eq!(said.len(), 1, "{layers:?}: {:?}", msgs(&d));
        assert_eq!(said[0].kind, DiagnosticKind::Illegal);
        for part in [first, second, "the second below the first: `(…) / (…)`"] {
            assert!(said[0].message.contains(part), "{part:?} missing: {}", said[0].message);
        }
    }
    for layers in [
        vec![(Mark::Bar, bin), (Mark::Line, bin)],
        vec![(Mark::Area, density), (Mark::Line, density)],
    ] {
        let d = with(&layers, "gdp");
        assert!(d.iter().all(|m| !m.message.contains(one)), "{layers:?}: {:?}", msgs(&d));
    }
}

/// **A density over bins is the histogram drawn as a density** (ruled 2026-12-02).
/// It draws in either order, shares an axis with a kernel `density`, names its axis
/// `density`, and offers itself where a histogram beside a curve is refused. What
/// would discard something stays refused, each for its own reason: the kernel's
/// settings, a statistic of a column, a second rescaling, a pile, and a category.
#[test]
fn a_density_over_bins_is_the_histogram_as_a_density() {
    let layer = |mark: Mark, ts: &[Transform]| {
        let mut l = Layer::new(mark);
        for t in ts { l = l.transform(t.clone()); }
        l
    };
    let fatal = |d: &[Diagnostic]| d.iter().filter(|m| m.kind == DiagnosticKind::Illegal)
        .map(|m| m.message.clone()).collect::<Vec<_>>();
    use Transform::{Bin, Density, Mean, Proportion, Cumulative, Stack, Dodge};

    // Draws, in either order, and beside the kernel curve on one axis.
    for ts in [&[Bin, Density][..], &[Density, Bin][..]] {
        let d = check(&PlotSpec::new().data("t").x("life").layer(layer(Mark::Bar, ts))
            .layer(layer(Mark::Line, &[Density])), &data());
        assert!(fatal(&d).is_empty(), "{ts:?} beside a curve: {:?}", msgs(&d));
    }
    // Named `density`, never `count`.
    let named = |y: &str| check(&PlotSpec::new().data("t").x("life").y(y)
        .layer(layer(Mark::Bar, &[Bin, Density])), &data());
    assert!(fatal(&named("density")).is_empty(), "{:?}", msgs(&named("density")));
    assert!(fatal(&named("count")).iter().any(|m| m.contains("Write `y(density)`")),
        "{:?}", msgs(&named("count")));
    // The histogram beside a curve is still refused, and now offers this.
    let d = check(&PlotSpec::new().data("t").x("life").layer(layer(Mark::Bar, &[Bin]))
        .layer(layer(Mark::Line, &[Density])), &data());
    assert!(fatal(&d).iter().any(|m| m.contains("An axis holds one kind of number")
        && m.contains("`bar * bin * density`")), "{:?}", msgs(&d));

    // The kernel's settings, every one named, toward the bins' own.
    let mut l = layer(Mark::Bar, &[Bin, Density]);
    l.density = Some(crate::ir::DensitySpec { adjust: Some(2.0), places: Some(64), ..Default::default() });
    let d = check(&PlotSpec::new().data("t").x("life").layer(l), &data());
    assert!(fatal(&d).iter().any(|m| m.contains("`adjust` and `places`")
        && m.contains("bin(width = 5)")), "{:?}", msgs(&d));

    // One refusal each, in its own words.
    for (ts, color, said) in [
        (&[Bin, Density, Mean][..], false, "no count is left to divide"),
        (&[Bin, Density, Proportion][..], false, "rescales the bins' counts twice"),
        (&[Bin, Density, Cumulative][..], false, "rescales the bins' counts twice"),
        (&[Bin, Density, Stack][..], true, "is not a density of anything"),
    ] {
        let mut l = layer(Mark::Bar, ts);
        if color { l = l.encode(Channel::Color, "continent") }
        // `mean` reads a column, so it is the one chain written with `y()`.
        let spec = PlotSpec::new().data("t").x("life");
        let spec = if ts.contains(&Mean) { spec.y("gdp") } else { spec };
        let d = fatal(&check(&spec.layer(l), &data()));
        assert_eq!(d.iter().filter(|m| m.contains(said)).count(), 1, "{ts:?}: {d:?}");
        assert_eq!(d.len(), 1, "one mistake, one refusal: {ts:?}: {d:?}");
    }
    // The groups share the bins' edges, so they can stand side by side.
    let d = check(&PlotSpec::new().data("t").x("life")
        .layer(layer(Mark::Bar, &[Bin, Density, Dodge]).encode(Channel::Color, "continent")), &data());
    assert!(fatal(&d).is_empty(), "{:?}", msgs(&d));
    // A column nothing reads, said in the density's own words.
    let d = check(&PlotSpec::new().data("t").x("life").y("gdp")
        .layer(layer(Mark::Bar, &[Bin, Density])), &data());
    assert!(fatal(&d).iter().any(|m| m.contains("divides each bin's count by the number of rows")
        && m.contains("names a column it never reads")), "{:?}", msgs(&d));
    // A category's cells have no area.
    let d = check(&PlotSpec::new().data("t").x("life").y("continent")
        .layer(layer(Mark::Zone, &[Bin, Density])), &data());
    assert!(fatal(&d).iter().any(|m| m.contains("so its cells have no area")), "{:?}", msgs(&d));
}

/// A reading that makes its own measure axis names it too, so that axis takes
/// the measure's name or none. Another transform's word is refused toward the
/// reading that computes it, a near miss of the measure's name as a misspelling,
/// and any other name as a title, toward `<axis>_label()` with that title. Each
/// offers the measure's own name and leaving the position out.
#[test]
fn a_tally_axis_takes_its_measure_name_or_none() {
    let on = |mark: Mark, ts: &[Transform], x: &str, y: &str, shares: bool| {
        let mut layer = Layer::new(mark);
        for t in ts { layer = layer.transform(t.clone()); }
        if shares {
            layer.stack = Some(crate::ir::StackSpec { share: Some(true), baseline: None });
            layer = layer.encode(Channel::Color, "region");
        }
        check(&PlotSpec::new().data("t").x(x).y(y).layer(layer), &data())
    };
    let bin = [Transform::Bin];
    for (mark, ts, x, y, shares, own, direction) in [
        (Mark::Bar, &bin[..], "gdp", "density", false, "y(count)",
         "`bar * bin * density`"),
        (Mark::Bar, &bin[..], "gdp", "proportion", false, "y(count)",
         "`bar * bin * proportion`"),
        (Mark::Bar, &bin[..], "gdp", "mean", false, "y(count)",
         "`bar * bin * mean + y(<column>)`"),
        (Mark::Bar, &[Transform::Count][..], "continent", "proportion", false, "y(count)",
         "`bar * count * proportion`"),
        (Mark::Line, &[Transform::Density][..], "gdp", "count", false, "y(density)",
         "`bar * bin + x(gdp)`"),
        (Mark::Bar, &[Transform::Bin, Transform::Proportion][..], "gdp", "count", false,
         "y(proportion)", "drop `proportion`"),
        (Mark::Point, &[Transform::Bin, Transform::Stack][..], "gdp", "density", false,
         "y(count)", "`line * density + x(gdp)`"),
        (Mark::Bar, &[Transform::Count, Transform::Stack][..], "continent", "proportion", true,
         "y(count)", "not of that column"),
    ] {
        let d = on(mark.clone(), ts, x, y, shares);
        assert_eq!(d.len(), 1, "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
        assert!(d[0].kind == DiagnosticKind::Illegal
            && d[0].message.contains(&format!("`{y}` is the name of a transform"))
            && d[0].message.contains(&format!("`{own}`"))
            && d[0].message.contains(direction) && d[0].message.contains("`y_label()`"),
            "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
    }
    // Any other name: a near miss of the measure's is a misspelling, and the
    // rest would only title the axis, so the title is offered as a title.
    for (mark, ts, x, y, own, said) in [
        (Mark::Bar, &bin[..], "gdp", "frequency", "y(count)",
         "`frequency` is not a column of the table, so `y(frequency)` would change only"),
        (Mark::Bar, &bin[..], "gdp", "n_rows", "y(count)", "`y_label(\"N rows\")`"),
        (Mark::Bar, &bin[..], "gdp", "cuont", "y(count)",
         "it looks like a misspelling of `count`"),
        (Mark::Line, &[Transform::Density][..], "gdp", "dens", "y(density)",
         "`dens` is not a column of the table"),
        (Mark::Bar, &[Transform::Bin, Transform::Proportion][..], "gdp", "share",
         "y(proportion)", "`y_label(\"Share\")`"),
    ] {
        let d = on(mark.clone(), ts, x, y, false);
        assert_eq!(d.len(), 1, "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
        assert!(d[0].kind == DiagnosticKind::Illegal
            && d[0].message.contains(&format!("Write `{own}`"))
            && d[0].message.contains("leave `y()` out") && d[0].message.contains(said),
            "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
    }
    assert!(!on(Mark::Bar, &bin[..], "gdp", "cuont", false)[0].message.contains("y_label(\""),
        "a misspelling is not offered as a title");
    // The same rule on the third axis a 3-D histogram stands its count on.
    let cube = |z: &str| check(&PlotSpec::new().data("t").x("gdp").y("life").z(z)
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin)), &data());
    let d = cube("rows");
    assert!(d.iter().any(|x| x.message.contains("Write `z(count)`")), "{:?}", msgs(&d));
    assert!(cube("count").iter().all(|x| !x.is_fatal()), "{:?}", msgs(&cube("count")));
    // The measure's own name, and no position at all, title the axis.
    assert!(check(&PlotSpec::new().data("t").x("gdp")
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin)), &data()).is_empty());
    for (mark, ts, x, y, shares) in [
        (Mark::Bar, &bin[..], "gdp", "count", false),
        (Mark::Bar, &[Transform::Bin, Transform::Proportion][..], "gdp", "proportion", false),
        (Mark::Line, &[Transform::Density][..], "gdp", "density", false),
        // A filled stack rescales the tally's column in place, so the name is
        // still `count`; its axis reads "Share" whatever `y()` names.
        (Mark::Bar, &[Transform::Count, Transform::Stack][..], "continent", "count", true),
    ] {
        let d = on(mark.clone(), ts, x, y, shares);
        assert!(d.is_empty(), "{mark:?} {ts:?} + y({y}): {:?}", msgs(&d));
    }
}

/// **A binding with an empty name is refused, on every channel** (ruled
/// 2026-10-09). R's missing argument sent one: `y(limits = c(0, 60))` drew the
/// counts under `bar * count`, with "y is " and nothing after it in the
/// picture's description, and on a `point` was refused as a misspelling of a
/// column called nothing. The direction names the column the settings belong
/// beside: the measure's own name on the axis a transform makes.
#[test]
fn a_binding_that_names_no_column_is_refused() {
    let only = |spec: PlotSpec| {
        let d = check(&spec, &data());
        assert_eq!(d.len(), 1, "{:?}", msgs(&d));
        assert!(d[0].kind == DiagnosticKind::Illegal, "{:?}", msgs(&d));
        d[0].message.clone()
    };
    let tally = only(PlotSpec::new().data("t").x("continent").y("")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count)));
    assert!(tally.contains("`y()` names no column")
        && tally.contains("On `bar * count` the y axis shows the `count`")
        && tally.contains("`y(count, limits = …)`") && tally.contains("leave `y()` out"),
        "{tally}");
    let density = only(PlotSpec::new().data("t").x("gdp").y("")
        .layer(Layer::new(Mark::Line).transform(Transform::Density)));
    assert!(density.contains("`y(density, limits = …)`"), "{density}");
    // An axis no transform makes takes a column of the table, and so does the
    // other axis of a tally.
    let plain = only(PlotSpec::new().data("t").x("gdp").y("").layer(Layer::new(Mark::Point)));
    assert!(plain.contains("`y()` names no column")
        && plain.contains("`y(<column>, limits = …)`"), "{plain}");
    let key = only(PlotSpec::new().data("t").x("").layer(Layer::new(Mark::Bar)
        .transform(Transform::Count)));
    assert!(key.contains("`x(<column>, limits = …)`"), "{key}");
    let color = only(PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).encode(Channel::Color, "")));
    assert!(color.contains("`color()` names no column")
        && color.contains("`color(<column>)`"), "{color}");
}

/// **A `bin` handed to a statistic makes no number of its own**, so the column the
/// statistic reads has to be named and has to exist. Read as a tally, a misspelled
/// column drew an empty panel on 0..1 axes, and a missing `y` the same panel
/// titled "Count", both in silence.
#[test]
fn a_binned_statistic_reads_a_column_that_must_exist() {
    for t in [Transform::Mean, Transform::Sum, Transform::Median] {
        let layer = |y: Option<&str>| {
            let spec = PlotSpec::new().data("t").x("gdp").layer(
                Layer::new(Mark::Bar).transform(Transform::Bin).transform(t.clone()));
            check(&match y { Some(y) => spec.y(y), None => spec }, &data())
        };
        let typo = layer(Some("lfe"));
        assert!(typo.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("`y(lfe)` refers to a column that is not in the data")),
            "{t:?}: {:?}", msgs(&typo));
        let none = layer(None);
        assert!(none.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("needs `y()`")), "{t:?}: {:?}", msgs(&none));
        assert!(layer(Some("life")).is_empty(), "{t:?}");
    }
    assert!(!synthesizes_measure(&Mark::Bar, &[Transform::Bin, Transform::Mean]));
    assert!(synthesizes_measure(&Mark::Bar, &[Transform::Bin]));
    // The refusal names the statistic short of a column, and the counting
    // reading beside a summary: by bin over numbers, by slot over categories.
    let short = |ts: &[Transform], x: &str| {
        let mut layer = Layer::new(Mark::Bar);
        for t in ts { layer = layer.transform(t.clone()); }
        check(&PlotSpec::new().data("t").x(x).layer(layer), &data())
    };
    for (ts, x, said, count) in [
        (vec![Transform::Bin, Transform::Mean], "gdp", "`mean` averages", "drop `mean`: `bar * bin`"),
        (vec![Transform::Mean], "continent", "`mean` averages", "write `bar * count`"),
        (vec![Transform::Sum], "gdp", "`sum` adds up", "write `bar * bin`"),
    ] {
        let d = short(&ts, x);
        assert!(d.iter().any(|d| d.message.contains(said) && d.message.contains(count)),
            "{ts:?} + x({x}): {:?}", msgs(&d));
    }
}

/// `theme(gap = )` is a page's: pixels, 0 or more, and refused on one plot,
/// which has no plots beside it.
#[test]
fn a_page_takes_a_gap_and_a_plot_refuses_one() {
    let plot = || base().layer(Layer::new(Mark::Point));
    let page = |gap: f64| Figure::Page(crate::ir::PageSpec {
        arrange: crate::ir::Arrange::Beside,
        cells: vec![plot().into(), plot().into()],
        theme: ThemeSpec { gap: Some(gap), ..ThemeSpec::default() },
    });
    assert!(check_figure(&page(0.0), &data()).is_empty());
    assert!(check_figure(&page(8.0), &data()).is_empty());
    assert!(check_figure(&page(-1.0), &data()).iter()
        .any(|d| d.kind == DiagnosticKind::Illegal && d.message.contains("is not a space")));
    let mut alone = plot();
    alone.theme.gap = Some(8.0);
    assert!(check(&alone, &data()).iter().any(|d| d.kind == DiagnosticKind::Illegal
        && d.message.contains("`theme(gap = )` is the space between the plots of an arrangement")));
}

/// `gap` belongs to the two marks with a body in a slot, takes a share below 1,
/// and is refused in a packing; a violin is sent to the setting that already
/// sets its width.
#[test]
fn a_gap_is_a_share_beside_a_bar_or_a_box() {
    let with_gap = |mark: Mark, ts: &[Transform], gap: f64| {
        let mut layer = Layer::new(mark);
        for t in ts { layer = layer.transform(t.clone()); }
        layer.style.gap = Some(gap);
        layer
    };
    let flat = |layer: Layer| check(&PlotSpec::new().data("t").x("continent").y("life")
        .layer(layer), &data());
    assert!(flat(with_gap(Mark::Bar, &[Transform::Mean], 0.3)).is_empty());
    assert!(flat(with_gap(Mark::Box, &[], 0.0)).is_empty());
    let said = |d: Vec<Diagnostic>, what: &str| d.iter()
        .any(|d| d.kind == DiagnosticKind::Illegal && d.message.contains(what));
    assert!(said(flat(with_gap(Mark::Bar, &[Transform::Mean], 1.0)), "outside 0 to 1"));
    assert!(said(flat(with_gap(Mark::Bar, &[Transform::Mean], -0.1)), "outside 0 to 1"));
    assert!(said(flat(with_gap(Mark::Interval, &[Transform::Range], 0.2)),
                 "takes no width from its slot"));
    assert!(said(flat(with_gap(Mark::Ribbon, &[Transform::Density], 0.2)),
                 "`density(reach = )`"));
    let nest = check(&PlotSpec::new().data("t").x("gdp").coord(CoordSpace::Nest)
        .layer(with_gap(Mark::Bar, &[], 0.2)), &data());
    assert!(said(nest, "packed region"));

    // A zone takes it where a category gives it a side (2026-11-06): the waterfall's
    // and the candle's air, once two columns computed in the host. A zone whose
    // sides all come from its pairs has no slot to leave empty.
    let mut slot_zone = with_gap(Mark::Zone, &[Transform::Bounds], 0.3);
    slot_zone.bounds = Some(crate::ir::BoundsSpec {
        lower: Some("life".into()), upper: Some("gdp".into()), ..Default::default() });
    assert!(flat(slot_zone.clone()).iter().all(|d| !d.message.contains("gap")),
        "a zone on the continent slots takes gap");
    let mut boxed = slot_zone.clone();
    boxed.bounds = Some(crate::ir::BoundsSpec {
        lower: Some("life".into()), upper: Some("gdp".into()),
        start: Some("life".into()), end: Some("gdp".into()) });
    assert!(said(flat(boxed), "takes no side from a slot"), "both pairs named: no slot");
    let band = check(&PlotSpec::new().data("t").x("gdp").y("life").layer(slot_zone), &data());
    assert!(said(band, "takes no side from a slot"), "no category on either axis");

    // **And a mosaic** (ruled 2026-12-22): the space between the first level's parts,
    // where it was a constant. A nested partition draws every level along one
    // axis, so a gap is refused there and the border that separates its parts is named.
    let mosaic = |cross: bool, gap: f64| {
        let mut layer = with_gap(Mark::Zone, &[Transform::Partition], gap);
        layer.partition = Some(crate::ir::PartitionSpec {
            levels: vec!["continent".into()], cross });
        check(&PlotSpec::new().data("t").layer(layer), &data())
    };
    for gap in [0.0, 0.05] {
        assert!(mosaic(true, gap).iter().all(|d| !d.message.contains("gap")), "{:?}", mosaic(true, gap));
    }
    assert!(said(mosaic(true, 1.0), "outside 0 to 1"));
    assert!(said(mosaic(true, -0.1), "outside 0 to 1"));
    assert!(said(mosaic(false, 0.05), "this `partition` is nested"));
    assert!(said(mosaic(false, 0.05), "style(border_color = \"white\")"));
    assert!(mosaic(true, 0.9).iter().any(|d| d.kind == DiagnosticKind::Assumption
        && d.message.contains("more than half of the plot")), "{:?}", mosaic(true, 0.9));

    // **A date gives it one too** (2026-11-07): the smallest distance between two
    // dates, the slot a bar over the dates takes. A candle body is upright over
    // `x(day)` and horizontal over `y(day)`, a lone zone reads the dates, and a bare
    // zone over a date and a weekday draws a cell a day wide in its weekday's row. A
    // plain number still owns no slot.
    let day = 86_400.0;
    let days = HashMap::from([("d".to_string(), DataFrame::new()
        .with_time("day", vec![0.0, day, 4.0 * day], crate::time::TimeUnit::Day)
        .with_float("open", vec![1.0, 2.0, 3.0])
        .with_float("close", vec![2.0, 1.0, 4.0])
        .with_str("weekday", vec!["Thu".into(), "Fri".into(), "Mon".into()]))]);
    let mut candle = with_gap(Mark::Zone, &[Transform::Bounds], 0.4);
    candle.bounds = Some(crate::ir::BoundsSpec {
        lower: Some("open".into()), upper: Some("close".into()), ..Default::default() });
    let upright = check(&PlotSpec::new().data("d").x("day").layer(candle.clone()), &days);
    assert!(upright.is_empty(), "a candle body over x(day): {upright:?}");
    let sideways = check(&PlotSpec::new().data("d").y("day").layer(candle.clone()), &days);
    assert!(sideways.is_empty(), "and over y(day): {sideways:?}");
    let numbered = check(&PlotSpec::new().data("d").x("open").layer(candle), &days);
    assert!(said(numbered, "takes no side from a slot"), "a number owns no slot");
    let cells = check(&PlotSpec::new().data("d").x("day").y("weekday")
        .layer(Layer::new(Mark::Zone).encode(Channel::Color, "open")), &days);
    assert!(cells.iter().all(|d| d.kind != DiagnosticKind::Illegal), "a cell for each day: {cells:?}");
}

/// **A column a transform writes may be left out, and a `text` layer's label
/// is one.** Over `partition`, `flow` and `layout` it labels each node with the
/// `name` those transforms write, exactly as `label(name)` does; a label the
/// reader wrote stays, and a plain `text` still needs one.
#[test]
fn a_text_layer_over_named_nodes_takes_their_name_by_default() {
    let flow = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Ribbon).flow(&["continent", "region"]))
        .layer(Layer::new(Mark::Text).flow(&["continent", "region"]));
    let resolved = resolve_scopes(&flow);
    assert_eq!(resolved.layers[1].encodings.get(&Channel::Label).map(|d| d.field.as_str()),
               Some(crate::transform::NODE_NAME));
    assert!(resolved.layers[0].encodings.get(&Channel::Label).is_none(),
            "only the text layer takes a label");
    let d = check(&flow, &data());
    assert!(!d.iter().any(|d| d.message.contains("needs `label()`")), "{:?}", msgs(&d));
    let partition = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Zone).partition(&["continent", "region"]))
        .layer(Layer::new(Mark::Text).partition(&["continent", "region"]));
    assert_eq!(resolve_scopes(&partition).layers[1].encodings.get(&Channel::Label)
        .map(|d| d.field.as_str()), Some(crate::transform::NODE_NAME));
    let written = Layer::new(Mark::Text).flow(&["continent", "region"])
        .encode(Channel::Label, "continent");
    assert_eq!(resolve_scopes(&PlotSpec::new().data("t").layer(written)).layers[0]
        .encodings.get(&Channel::Label).map(|d| d.field.as_str()), Some("continent"));
    let plain = check(&base().layer(Layer::new(Mark::Text)), &data());
    assert!(plain.iter().any(|d| d.message.contains("needs `label()`")), "{:?}", msgs(&plain));
}

/// One mistake, one refusal: once `check_box` has said a box takes no transform,
/// the chain is not refused again for pairing `mean` with the box's own summary.
/// Where no refusal about the mark was printed, the chain still speaks, which is
/// the case the ruling in `check_chain_jobs` was written for.
#[test]
fn a_transform_the_mark_refused_is_not_refused_again_as_a_chain() {
    let boxed = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Box).transform(Transform::Mean));
    let d = check(&boxed, &data());
    assert_eq!(d.len(), 1, "{:?}", msgs(&d));
    assert!(d[0].message.contains("the only transform it takes is `dodge`"), "{:?}", msgs(&d));
    let unrefused = PlotSpec::new().data("t").x("continent").y("life").layer(
        Layer::new(Mark::Interval).transform(Transform::Bounds).transform(Transform::Mean)
            .bounds("gdp", "value"));
    let d = check(&unrefused, &data());
    assert!(d.iter().any(|x| x.message.contains("says what this rectangle is twice")),
            "the chain must still refuse where the mark said nothing: {:?}", msgs(&d));
}

/// **An area's overlap note counts the regions that are drawn.** One row per group
/// draws no region at all, and the note said it "draws 3 regions on top of one
/// another" over an empty panel, beside the refusal that says why it is empty.
#[test]
fn an_area_of_one_row_per_group_is_not_said_to_overlap() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let data = HashMap::from([("t".to_string(),
        DataFrame::new().with_float("n", vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0])
            .with_float("m", vec![4.0, 6.0, 5.0, 2.0, 3.0, 4.0])
            .with_str("g", s(&["p", "q", "r", "p", "q", "r"])))]);
    let overlaps = |rows: usize| {
        let mut d = data.clone();
        let t = d.remove("t").unwrap();
        let t = t.keep_rows(&(0..6).map(|i| i < rows).collect::<Vec<_>>());
        d.insert("t".to_string(), t);
        let spec = PlotSpec::new().data("t").x("n").y("m")
            .layer(Layer::new(Mark::Area).encode(Channel::Color, "g"));
        check(&spec, &d).iter().any(|x| x.message.contains("on top of one another"))
    };
    assert!(!overlaps(3), "one row per group draws no region");
    assert!(overlaps(6), "two rows per group draw three regions");
}

/// **The overlap is counted per panel.** Faceted by the column that splits it,
/// an area draws one region in each panel, and nothing covers anything; the note
/// said it drew three on top of one another (2026-10-26, `area * density +
/// x(life) + color(continent) / facet(continent)`). Faceted by another column,
/// a panel that still holds several regions is still told.
#[test]
fn an_area_faceted_by_its_split_is_not_said_to_overlap() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let data = HashMap::from([("t".to_string(),
        DataFrame::new().with_float("n", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
            .with_float("m", vec![4.0, 6.0, 2.0, 3.0, 5.0, 1.0, 3.0, 2.0])
            .with_str("g", s(&["p", "p", "q", "q", "p", "p", "q", "q"]))
            .with_str("h", s(&["a", "a", "a", "a", "b", "b", "b", "b"])))]);
    let overlaps = |facet: &str| {
        let mut spec = PlotSpec::new().data("t").x("n").y("m")
            .layer(Layer::new(Mark::Area).encode(Channel::Color, "g"));
        spec.facet = Some(crate::ir::FacetSpec { col: Some(facet.into()), ..Default::default() });
        check(&spec, &data).iter().any(|x| x.message.contains("on top of one another"))
    };
    assert!(!overlaps("g"), "faceted by its split, each panel holds one region");
    assert!(overlaps("h"), "faceted by another column, each panel still holds two");
}

#[test]
fn a_suggestion_whose_check_meets_the_same_rule_does_not_recurse() {
    // `bar * count + x(continent) + space()` needs `y` in the cube, and the count
    // hint offered `bar * count * count`, whose trial check offered three, until the
    // engine's stack overflowed (2026-10-14). The sentence is refused, once, and the
    // hint is not offered for a layer that already counts.
    let spec = PlotSpec::new().data("t").x("continent")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    let d = check(&spec, &data());
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("needs `y()`")),
        "{:?}", d.iter().map(|x| &x.message).collect::<Vec<_>>());
    assert!(!d.iter().any(|x| x.message.contains("count * count")));
}

#[test]
fn a_solid_in_the_cube_needs_a_cell_to_stand_on() {
    // Found by the MATLAB sweep (2026-12-11, spec §19.5): each of these drew the
    // cube's frame and no mark, with nothing said.
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_float("n1", vec![1.0, 1.0, 2.0, 2.0])
        .with_float("n2", vec![1.0, 2.0, 1.0, 2.0])
        .with_str("c1", s(&["a", "a", "b", "b"]))
        .with_str("c2", s(&["p", "q", "p", "q"]))
        .with_time("day", vec![0.0, 0.0, 86_400.0, 86_400.0], crate::time::TimeUnit::Day)
        .with_float("lo", vec![0.5, 1.5, 2.5, 3.5])
        .with_float("h", vec![1.0, 2.0, 3.0, 4.0]));
    let cube = |x: &str, y: &str, layer: Layer| PlotSpec::new().data("t").x(x).y(y).z("h")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default())).layer(layer);
    let fatal = |d: &[Diagnostic]| d.iter().filter(|x| x.is_fatal()).map(|x| x.message.clone())
        .collect::<Vec<_>>();
    let refused = |spec: &PlotSpec, what: &str| {
        let d = check(spec, &t);
        let f = fatal(&d);
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Unsupported && x.message.contains(what)),
            "expected {what:?}, got {f:?}");
        assert_eq!(f.len(), 1, "said once: {f:?}");
    };
    refused(&cube("n1", "c2", Layer::new(Mark::Box)), "a `box` in the cube needs a cell");
    refused(&cube("n1", "n2", Layer::new(Mark::Box)),
        "`x(n1)` and `y(n2)` hold numbers, which own no cell there, so no box would be drawn");
    refused(&cube("day", "c2", Layer::new(Mark::Box)), "`x(day)` holds dates");
    // A whisker that cuts the floor too would drop the cut, so it stays refused,
    // and is offered the whisker without the cut (ruled 2026-12-13).
    refused(&cube("n1", "c2", Layer::new(Mark::Interval).transform(Transform::Bin).transform(Transform::Range)),
        "Drop `bin` for one whisker at each place: `interval * range + x(n1) + y(c2) + z(h)`");
    // A whisker in the cube reads its two ends only from a transform that computes
    // them, so `bounds` is refused on any floor, a floor of two categories included.
    refused(&cube("c1", "c2", Layer::new(Mark::Interval).bounds("lo", "h")),
        "`interval * bounds(lo, h) + x(c1) | facet(c2)`");
    // A tally or a reduction on a numeric floor keeps its own refusal toward `bin`.
    let d = check(&cube("n1", "c2", Layer::new(Mark::Bar).transform(Transform::Sum)), &t);
    assert_eq!(fatal(&d).len(), 1, "{:?}", fatal(&d));
    assert!(fatal(&d)[0].contains("owns no cell to summarize into"));
    // Rows that share a date cell are not sent to a summary that draws nothing.
    let mut dup = t.clone();
    dup.insert("t".to_string(), t["t"].clone().with_str("c2", s(&["p", "p", "p", "p"])));
    let d = check(&cube("day", "c2", Layer::new(Mark::Bar)), &dup);
    assert!(!d.iter().any(|x| x.message.contains("draws one solid in each cell")), "{:?}", fatal(&d));
    // The floors that own cells draw, and so does every direction offered. Since
    // 2026-12-12 a bar on a floor of numbers or dates draws a spike, and a whisker
    // computed by a pair transform stands at each point.
    for (x, y, layer) in [
        ("c1", "c2", Layer::new(Mark::Bar)),
        ("n1", "n2", Layer::new(Mark::Bar)),
        ("c1", "n2", Layer::new(Mark::Bar)),
        ("day", "c2", Layer::new(Mark::Bar)),
        ("n1", "c2", Layer::new(Mark::Interval).transform(Transform::Range)),
        ("n1", "n2", Layer::new(Mark::Interval).transform(Transform::Confidence)),
        ("day", "c2", Layer::new(Mark::Interval).transform(Transform::Deviation)),
        ("n1", "n2", Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean)),
        ("day", "c2", Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean)),
        ("c1", "c2", Layer::new(Mark::Interval).transform(Transform::Range)),
        ("n1", "n2", Layer::new(Mark::Point)),
    ] {
        let d = check(&cube(x, y, layer.clone()), &t);
        assert!(fatal(&d).is_empty(), "{:?} on {x}/{y}: {:?}", layer.mark, fatal(&d));
    }
}

/// **A spike takes a width and nothing a solid takes** (ruled 2026-12-12). A bar is
/// a spike on the globe and in the cube on a floor of numbers or dates: `size` set
/// or mapped draws there, and a fill's settings, a gap and a pile are refused once
/// each, alike in both spaces. A solid bar, flat, in `polar()` or on a floor of
/// cells, refuses `size` toward the gap. A whisker over points that never repeat
/// is noted, as a one-row group is flat.
#[test]
fn a_spike_takes_a_width_and_nothing_a_solid_takes() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_float("n1", vec![1.0, 2.0, 3.0, 4.0])
        .with_float("n2", vec![1.0, 3.0, 2.0, 4.0])
        .with_str("c1", s(&["a", "a", "b", "b"]))
        .with_str("c2", s(&["p", "q", "p", "q"]))
        .with_float("h", vec![1.0, 2.0, 3.0, 4.0]));
    let cube = |x: &str, y: &str, layer: Layer| PlotSpec::new().data("t").x(x).y(y).z("h")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default())).layer(layer);
    let globe = |layer: Layer| PlotSpec::new().data("t").x("n1").y("n2").z("h")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default())).layer(layer);
    let flat = |layer: Layer| PlotSpec::new().data("t").x("c1").y("h").layer(layer);
    let fatal = |spec: &PlotSpec| check(spec, &t).into_iter().filter(|x| x.is_fatal())
        .map(|x| x.message).collect::<Vec<_>>();
    let with = |f: &dyn Fn(&mut Layer)| { let mut l = Layer::new(Mark::Bar); f(&mut l); l };

    // A width draws on both spikes, set or mapped.
    for layer in [with(&|l| l.style.size = Some(4.0)), Layer::new(Mark::Bar).encode(Channel::Size, "h")] {
        assert!(fatal(&cube("n1", "n2", layer.clone())).is_empty(), "{:?}", fatal(&cube("n1", "n2", layer.clone())));
        assert!(fatal(&cube("c1", "n2", layer.clone())).is_empty(), "the mixed floor too");
        assert!(fatal(&globe(layer.clone())).is_empty(), "{:?}", fatal(&globe(layer)));
    }
    // A solid refuses it, toward the gap, and offers the free channels for a column.
    for spec in [
        flat(with(&|l| l.style.size = Some(4.0))),
        flat(Layer::new(Mark::Bar).encode(Channel::Size, "h")),
        cube("c1", "c2", with(&|l| l.style.size = Some(4.0))),
    ] {
        let f = fatal(&spec);
        assert!(f.len() == 1 && f[0].contains("a bar is a line only where it is a spike")
            && f[0].contains("`style(gap = )`"), "{f:?}");
    }
    let f = fatal(&flat(Layer::new(Mark::Bar).encode(Channel::Size, "h")));
    assert!(f[0].contains("use `opacity(h)` or `color(h)` instead"), "{f:?}");
    let f = fatal(&cube("n1", "n2", with(&|l| l.style.size = Some(0.0))));
    assert!(f.iter().any(|m| m.contains("the spike width, default 2.5")), "{f:?}");

    // A fill's settings and a gap: one refusal each, naming the space.
    for (layer, said) in [
        (with(&|l| l.style.gap = Some(0.2)), "`style(gap = )`"),
        (with(&|l| l.style.border_color = Some("black".into())), "`style(border_color = )`"),
        (Layer::new(Mark::Bar).encode(Channel::Pattern, "c2"), "`pattern()`"),
    ] {
        let f = fatal(&cube("n1", "n2", layer.clone()));
        assert!(f.len() == 1 && f[0].contains("in the cube on a floor where `x(n1)` and `y(n2)` hold \
            numbers is a spike") && f[0].contains(said), "{f:?}");
        let f = fatal(&globe(layer));
        assert!(f.len() == 1 && f[0].contains("on a globe is a spike") && f[0].contains(said), "{f:?}");
    }
    // The cube's pile is refused as the globe's is; `dodge` offers no summary there.
    let f = fatal(&cube("n1", "n2", Layer::new(Mark::Bar).transform(Transform::Stack)
        .encode(Channel::Color, "c2")));
    assert!(f.len() == 1 && f[0].contains("would cut each spike into the groups' pieces")
        && f[0].contains("Drop `* stack` and `color(c2)`"), "{f:?}");
    let f = fatal(&cube("n1", "n2", Layer::new(Mark::Bar).transform(Transform::Dodge)
        .encode(Channel::Color, "c2")));
    assert!(f.len() == 1 && !f[0].contains("bar * mean"), "{f:?}");

    // A whisker over places that never repeat is drawn, under a note.
    let d = check(&cube("n1", "n2", Layer::new(Mark::Interval).transform(Transform::Range)), &t);
    assert!(d.iter().all(|x| !x.is_fatal()));
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption
        && x.message.contains("no two rows share a place")), "{:?}", msgs(&d));
}

#[test]
fn the_spaces_say_what_they_do_not_draw() {
    // Found walking transforms against spaces (2026-10-14): each drew the plot
    // without the word, drew nothing, or drew a count as a latitude.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let says = |d: &[Diagnostic], kind: DiagnosticKind, what: &str|
        d.iter().any(|x| x.kind == kind && x.message.contains(what));
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut cube3 = HashMap::new();
    cube3.insert("c".to_string(), DataFrame::new()
        .with_str("food", s(&["bread", "bread", "rice", "rice"]))
        .with_str("nutrient", s(&["fat", "fat", "fat", "fat"]))
        .with_str("method", s(&["raw", "fried", "raw", "fried"]))
        .with_float("amount", vec![1.0, 2.0, 3.0, 4.0]));
    let cube = || CoordSpace::Space(crate::ir::SpaceView::default());
    let in_cube = |layer: Layer| PlotSpec::new().data("c").x("food").y("nutrient").z("amount")
        .coord(cube()).layer(layer);

    // A sideways offset in the cube names its floor direction (ruled 2026-12-12),
    // and a bare one asks for it. A pile needs none (2026-11-29): it stands along
    // `z`, the bar's own axis.
    let d = check(&in_cube(Layer::new(Mark::Bar).transform(Transform::Dodge).encode(Channel::Color, "method")), &cube3);
    assert!(says(&d, DiagnosticKind::Illegal, "does not say which way"), "{:?}", msgs(&d));
    for a in ["x", "y"] {
        let d = check(&in_cube(Layer::new(Mark::Bar).transform(Transform::Dodge).dodge_along(a)
            .encode(Channel::Color, "method")), &cube3);
        assert!(!d.iter().any(Diagnostic::is_fatal), "along {a} draws: {:?}", msgs(&d));
    }
    for ts in [vec![Transform::Stack], vec![Transform::Sum, Transform::Stack]] {
        let mut l = Layer::new(Mark::Bar).encode(Channel::Color, "method");
        for t in &ts { l = l.transform(t.clone()); }
        let d = check(&in_cube(l), &cube3);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{ts:?} piles in the cube: {:?}", msgs(&d));
    }
    // Two solids in one cell hide one another.
    let d = check(&in_cube(Layer::new(Mark::Bar).encode(Channel::Color, "method")), &cube3);
    assert!(says(&d, DiagnosticKind::Illegal, "draws one solid in each cell"), "{:?}", msgs(&d));
    assert!(says(&d, DiagnosticKind::Illegal, "`| facet(method)`"));
    let d = check(&in_cube(Layer::new(Mark::Bar).transform(Transform::Sum)), &cube3);
    assert!(!d.iter().any(Diagnostic::is_fatal), "one bar per cell draws: {:?}", msgs(&d));
    // A statistic on a point reads the floor as a bar's does (2026-11-29): one dot
    // in each cell, at its value on `z`. Its pile is still not built, and a text has
    // no `z` to stand a summary on, so its refusal names the point.
    for t in [Transform::Mean, Transform::Sum, Transform::Median] {
        let d = check(&in_cube(Layer::new(Mark::Point).transform(t.clone())), &cube3);
        assert!(!d.iter().any(Diagnostic::is_fatal), "point * {t:?} in the cube: {:?}", msgs(&d));
    }
    let tally = PlotSpec::new().data("c").x("food").y("method").coord(cube())
        .layer(Layer::new(Mark::Point).transform(Transform::Count));
    let d = check(&tally, &cube3);
    assert!(!d.iter().any(Diagnostic::is_fatal), "point * count on a floor: {:?}", msgs(&d));
    let d = check(&in_cube(Layer::new(Mark::Point).transform(Transform::Count).transform(Transform::Stack)), &cube3);
    assert!(says(&d, DiagnosticKind::Unsupported, "`point * stack` in `space()`"), "{:?}", msgs(&d));
    let d = check(&in_cube(Layer::new(Mark::Text).transform(Transform::Mean)
        .encode(Channel::Label, "amount")), &cube3);
    assert!(says(&d, DiagnosticKind::Unsupported,
        "`point * mean + x(<a>) + y(<b>) + z(<column>) + space()` draws it as a dot"), "{:?}", msgs(&d));
    // With no number on any axis there is nothing to summarize, flat or with a bare
    // `space()`; the point drew every row with its mean dropped.
    let floor = |coord: bool| {
        let s = PlotSpec::new().data("c").x("food").y("method")
            .layer(Layer::new(Mark::Point).transform(Transform::Mean));
        if coord { s.coord(cube()) } else { s }
    };
    let d = check(&floor(false), &cube3);
    assert!(says(&d, DiagnosticKind::Illegal, "so there is nothing for it to summarize. One axis"),
        "{:?}", msgs(&d));
    let d = check(&floor(true), &cube3);
    assert!(says(&d, DiagnosticKind::Illegal, "In the cube, `x` and `y` are the floor and `z` is \
        the column the statistic reduces: add `z(<column>)`"), "{:?}", msgs(&d));
    let plain = PlotSpec::new().data("c").x("food").y("method").layer(Layer::new(Mark::Point));
    assert!(!check(&plain, &cube3).iter().any(Diagnostic::is_fatal), "a plain point over two categories draws");

    // On a map a count is not a latitude; a reduction keeps its degrees.
    let mut geo = HashMap::new();
    geo.insert("g".to_string(), DataFrame::new()
        .with_float("lon", vec![10.0, 10.0, 50.0]).with_float("lat", vec![0.0, 60.0, 30.0]));
    let on_map = |layer: Layer, y: bool| {
        let s = PlotSpec::new().data("g").x("lon").coord(CoordSpace::Map(crate::ir::MapView::default()));
        (if y { s.y("lat") } else { s }).layer(layer)
    };
    let d = check(&on_map(Layer::new(Mark::Point).transform(Transform::Count), false), &geo);
    assert!(says(&d, DiagnosticKind::Illegal, "would be drawn as degrees"), "{:?}", msgs(&d));
    let d = check(&on_map(Layer::new(Mark::Point).transform(Transform::Mean), true), &geo);
    assert!(!d.iter().any(Diagnostic::is_fatal), "a mean of latitudes is a latitude: {:?}", msgs(&d));
}

/// **A crowded cell names the column that crowds it** (2026-11-29). The message took
/// the layer's first split column, so `color(survived) + pattern(sex)` over a floor
/// of `class` and `survived` told the reader to facet by `survived`, the column the
/// floor already places, while `sex` put two solids in each cell. And a cube's bar
/// that piles is offered `* stack`, while the funnel hint, which the cube refuses,
/// is offered only flat.
#[test]
fn a_crowded_cell_names_the_column_that_crowds_it() {
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>().join(" ");
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_str("class", s(&["1st", "1st", "1st", "1st"]))
        .with_str("survived", s(&["Yes", "Yes", "No", "No"]))
        .with_str("sex", s(&["Male", "Female", "Male", "Female"]))
        .with_float("n", vec![57.0, 140.0, 118.0, 4.0]));
    let cube = |l: Layer| PlotSpec::new().data("t").x("class").y("survived").z("n")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default())).layer(l);
    let d = msgs(&check(&cube(Layer::new(Mark::Bar).transform(Transform::Sum)
        .encode(Channel::Color, "survived").encode(Channel::Pattern, "sex")), &t));
    assert!(d.contains("`| facet(sex)`") && !d.contains("facet(survived)"), "{d}");
    assert!(d.contains("add `* stack` and `color(sex)`"), "{d}");
    let d = msgs(&check(&cube(Layer::new(Mark::Bar).transform(Transform::Sum)
        .encode(Channel::Color, "sex")), &t));
    assert!(d.contains("To pile them in one bar in each cell, add `* stack`."), "{d}");
    // The pile itself draws, and a pile of one is refused without the funnel.
    let d = check(&cube(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Stack)
        .encode(Channel::Color, "sex")), &t);
    assert!(!d.iter().any(Diagnostic::is_fatal), "{}", msgs(&d));
    let d = msgs(&check(&cube(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Stack)), &t));
    assert!(d.contains("has no groups to pile up") && !d.contains("funnel"), "{d}");
    let flat = PlotSpec::new().data("t").x("class").y("n")
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Stack));
    assert!(msgs(&check(&flat, &t)).contains("funnel"));
}

#[test]
fn a_texture_the_space_cannot_draw_is_refused() {
    // Found walking channels against spaces (2026-10-14): each drew the legend's
    // textures and plain marks.
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut cube = HashMap::new();
    cube.insert("c".to_string(), DataFrame::new()
        .with_str("a", s(&["p", "q"])).with_str("b", s(&["u", "u"]))
        .with_str("k", s(&["one", "two"])).with_float("v", vec![1.0, 2.0]));
    let d = check(&PlotSpec::new().data("c").x("a").y("b").z("v")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).encode(Channel::Pattern, "k")), &cube);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("foreshortens")),
        "{:?}", msgs(&d));

    let mut geo = HashMap::new();
    geo.insert("g".to_string(), DataFrame::new()
        .with_float("lon", vec![10.0, 50.0]).with_float("lat", vec![0.0, 30.0])
        .with_float("h", vec![1.0, 2.0]).with_str("k", s(&["one", "two"])));
    let d = check(&PlotSpec::new().data("g").x("lon").y("lat").z("h")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
        .layer(Layer::new(Mark::Bar).encode(Channel::Pattern, "k")), &geo);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("is a spike")),
        "{:?}", msgs(&d));
    let mut gapped = Layer::new(Mark::Bar);
    gapped.style.gap = Some(0.5);
    let d = check(&PlotSpec::new().data("g").x("lon").y("lat").z("h")
        .coord(CoordSpace::Globe(crate::ir::GlobeView::default())).layer(gapped), &geo);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("`style(gap = )`")),
        "{:?}", msgs(&d));

    // In a packing the layers play together.
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_str("a", s(&["p", "q", "p"])).with_str("n", s(&["x", "y", "z"]))
        .with_float("v", vec![1.0, 2.0, 3.0]));
    let layer_play = PlotSpec::new().data("t").x("a").y("v").coord(CoordSpace::Nest)
        .layer(Layer::new(Mark::Bar))
        .layer(Layer::new(Mark::Text).encode(Channel::Label, "n").encode(Channel::Play, "a"));
    let d = check(&layer_play, &t);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("before the marks")),
        "{:?}", msgs(&d));
}

#[test]
fn a_partition_column_must_be_a_level_and_a_slots_group_is_noted() {
    // Found walking channels against transforms (2026-10-14).
    let msgs = |d: &[Diagnostic]| d.iter().map(|x| x.message.clone()).collect::<Vec<_>>();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_str("g", s(&["a", "a", "b"])).with_str("i", s(&["x", "y", "z"]))
        .with_float("v", vec![1.0, 2.0, 3.0]));
    let part = |color: &str, levels: &[&str]| {
        let mut layer = Layer::new(Mark::Zone).encode(Channel::Color, color);
        layer = layer.partition(levels);
        PlotSpec::new().data("t").x("v").layer(layer)
    };
    let d = check(&part("i", &["g"]), &t);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains("`partition(g, i)`")),
        "{:?}", msgs(&d));
    assert!(!check(&part("i", &["g", "i"]), &t).iter().any(Diagnostic::is_fatal));

    let d = check(&PlotSpec::new().data("t").x("g").y("v")
        .layer(Layer::new(Mark::Bar).transform(Transform::Mean).encode(Channel::Group, "g")), &t);
    assert!(d.iter().any(|x| x.kind == DiagnosticKind::Assumption && x.message.contains("changes nothing")),
        "{:?}", msgs(&d));
}

/// **`places` is counted per reading, and each reading says its own default.** Too
/// few is under two, too many is past the reading's ceiling, and a field's ceiling
/// is the square root of the others' because its count is squared into cells. Each
/// refusal names the default, since that is the number a reader cannot guess: it
/// differs between the curve (256), the violin (128), the field (64 per axis) and
/// the fits (100). Plain `confidence` has no places at all and refuses the word.
#[test]
fn places_is_refused_outside_each_readings_range_and_on_plain_confidence() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let xs: Vec<f64> = (0..12).map(|i| i as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|x| (x * 0.7).sin() + x / 4.0).collect();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_float("x", xs.clone()).with_float("y", ys)
        .with_str("g", s(&["a", "b", "c", "a", "b", "c", "a", "b", "c", "a", "b", "c"])));
    let dens = |mark: Mark, places: usize| {
        let mut l = Layer::new(mark).transform(Transform::Density);
        l.density = Some(crate::ir::DensitySpec { places: Some(places), ..Default::default() });
        l
    };
    let refusal = |spec: &PlotSpec| -> String {
        let d = check(spec, &t);
        let fatal: Vec<String> = d.iter().filter(|x| x.is_fatal()).map(|x| x.message.clone()).collect();
        assert_eq!(fatal.len(), 1, "one refusal: {:?}", msgs(&d));
        fatal[0].clone()
    };
    let draws = |spec: &PlotSpec| {
        let d = check(spec, &t);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
    };

    // The curve: 2 to 4096, default 256.
    let curve = |n| PlotSpec::new().data("t").x("x").layer(dens(Mark::Line, n));
    draws(&curve(2));
    draws(&curve(12));
    draws(&curve(4096));
    let m = refusal(&curve(1));
    assert!(m.contains("`density(places = 1)`") && m.contains("at least two")
        && m.contains("from 2 to 4096") && m.contains("density curve is 256"), "{m}");
    let m = refusal(&curve(4097));
    assert!(m.contains("at most 4096") && m.contains("density curve is 256"), "{m}");

    // The violin: the same ceiling, its own default.
    let violin = |n| PlotSpec::new().data("t").x("g").y("x").layer(dens(Mark::Ribbon, n));
    draws(&violin(16));
    let m = refusal(&violin(5000));
    assert!(m.contains("each violin is 128"), "{m}");

    // The field: a quarter of the others' ceiling, squared into cells.
    let field = |n| PlotSpec::new().data("t").x("x").y("y").layer(dens(Mark::Zone, n));
    draws(&field(256));
    let m = refusal(&field(300));
    assert!(m.contains("at most 256") && m.contains("90000 cells")
        && m.contains("each axis of a field is 64"), "{m}");

    // The fits and their bands: default 100.
    let fit = |t: Transform, n: usize| {
        let mut l = Layer::new(Mark::Line).transform(t.clone());
        match t {
            Transform::Smooth => l.smooth = Some(crate::ir::FitSpec { places: Some(n), span: None }),
            Transform::Straight => l.straight = Some(crate::ir::FitSpec { places: Some(n), span: None }),
            Transform::SmoothBand => l.smooth_band = Some(crate::ir::ConfidenceSpec { level: None, places: Some(n), span: None }),
            _ => l.straight_band = Some(crate::ir::ConfidenceSpec { level: None, places: Some(n), span: None }),
        }
        if matches!(t, Transform::SmoothBand | Transform::StraightBand) { l.mark = Mark::Ribbon; }
        PlotSpec::new().data("t").x("x").y("y").layer(l)
    };
    for (t, word) in [(Transform::Smooth, "smooth"), (Transform::Straight, "straight"),
                      (Transform::SmoothBand, "smooth_band"), (Transform::StraightBand, "straight_band")] {
        draws(&fit(t.clone(), 10));
        let m = refusal(&fit(t.clone(), 1));
        assert!(m.contains(&format!("`{word}(places = 1)`")) && m.contains("is 100"), "{m}");
        let m = refusal(&fit(t, 4097));
        assert!(m.contains("at most 4096"), "{m}");
    }

    // Plain `confidence`: one interval per group, so nothing to count.
    let mut l = Layer::new(Mark::Interval).transform(Transform::Confidence);
    l.confidence = Some(crate::ir::ConfidenceSpec { level: None, places: Some(10), span: None });
    let m = refusal(&PlotSpec::new().data("t").x("g").y("y").layer(l));
    assert!(m.contains("`confidence(places = 10)`") && m.contains("smooth_band(places = 10)"), "{m}");
}

/// **`span` is a share of the rows, read by the LOESS fits alone, and it must leave
/// every local fit enough rows** (spec §5, `smooth`). Outside (0, 1] it is refused
/// as not a share; on `straight`, `straight_band` and `confidence` it is refused with
/// the transforms that take it; and a span whose window in the smallest group holds
/// fewer than 3 rows (5 for a band) is refused naming the smallest span that works,
/// which then draws. Without a written span nothing new is asked.
#[test]
fn a_span_is_a_share_of_the_rows_and_must_leave_each_local_fit_enough() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    // 24 rows: two groups of 12.
    let xs: Vec<f64> = (0..24).map(|i| (i % 12) as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|x| (x * 0.7).sin() + x / 4.0).collect();
    let gs: Vec<&str> = (0..24).map(|i| if i < 12 { "a" } else { "b" }).collect();
    let mut t = HashMap::new();
    t.insert("t".to_string(), DataFrame::new()
        .with_float("x", xs).with_float("y", ys).with_str("g", s(&gs)));
    let refusal = |spec: &PlotSpec| -> String {
        let d = check(spec, &t);
        let fatal: Vec<String> = d.iter().filter(|x| x.is_fatal()).map(|x| x.message.clone()).collect();
        assert_eq!(fatal.len(), 1, "one refusal: {:?}", msgs(&d));
        fatal[0].clone()
    };
    let draws = |spec: &PlotSpec| {
        let d = check(spec, &t);
        assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
    };
    let fit = |tr: Transform, span: f64, split: bool| {
        let mut l = Layer::new(Mark::Line).transform(tr.clone());
        match tr {
            Transform::Smooth => l.smooth = Some(crate::ir::FitSpec { places: None, span: Some(span) }),
            Transform::Straight => l.straight = Some(crate::ir::FitSpec { places: None, span: Some(span) }),
            Transform::SmoothBand => l.smooth_band = Some(crate::ir::ConfidenceSpec { level: None, places: None, span: Some(span) }),
            _ => l.straight_band = Some(crate::ir::ConfidenceSpec { level: None, places: None, span: Some(span) }),
        }
        if matches!(tr, Transform::SmoothBand | Transform::StraightBand) { l.mark = Mark::Ribbon; }
        if split { l = l.encode(Channel::Color, "g"); }
        PlotSpec::new().data("t").x("x").y("y").layer(l)
    };

    // A share: above 0 and at most 1.
    draws(&fit(Transform::Smooth, 1.0, false));
    draws(&fit(Transform::Smooth, 0.5, false));
    for bad in [0.0, -0.5, 1.5, f64::NAN] {
        let m = refusal(&fit(Transform::Smooth, bad, false));
        assert!(m.contains("is not a share of the rows") && m.contains("The default is 0.75"), "{m}");
    }
    let m = refusal(&fit(Transform::SmoothBand, 2.0, false));
    assert!(m.contains("`smooth_band(span = 2)`"), "{m}");

    // Only the LOESS fits read it.
    for (tr, word) in [(Transform::Straight, "straight"), (Transform::StraightBand, "straight_band")] {
        let m = refusal(&fit(tr, 0.5, false));
        assert!(m.contains(&format!("`{word}(span = 0.5)` has no span to set"))
            && m.contains("line * smooth(span = 0.5)"), "{m}");
    }
    let mut l = Layer::new(Mark::Interval).transform(Transform::Confidence);
    l.confidence = Some(crate::ir::ConfidenceSpec { level: None, places: None, span: Some(0.5) });
    let m = refusal(&PlotSpec::new().data("t").x("g").y("y").layer(l));
    assert!(m.contains("`confidence(span = 0.5)`") && m.contains("fits no curve"), "{m}");

    // The window, per group, rounded down as R's `loess()` rounds it: 0.25 of 12
    // rows is 3, enough for a curve; 0.2 of 12 is ⌊2.4⌋ = 2, refused with 0.25.
    draws(&fit(Transform::Smooth, 0.25, true));
    let m = refusal(&fit(Transform::Smooth, 0.2, true));
    assert!(m.contains("leaves each local fit too few rows") && m.contains("12 rows (split by `g`)")
        && m.contains("rounded down, is 2") && m.contains("needs at least 3")
        && m.contains("at least 0.25"), "{m}");
    // The whole table, 24 rows: 0.05 → 1. Two rows share each `x`, so a window of 3
    // or 4 reads one value of it, and the span named is the one that reads two:
    // 0.21 (⌊5.04⌋ = 5), which draws.
    let m = refusal(&fit(Transform::Smooth, 0.05, false));
    assert!(m.contains("the table's 24 rows") && m.contains("at least 0.21"), "{m}");
    draws(&fit(Transform::Smooth, 0.21, false));
    let m = refusal(&fit(Transform::Smooth, 0.13, false));
    assert!(m.contains("`smooth(span = 0.13)` leaves each local fit one value of `x` to read, so \
                        the curve would be a staircase.") && m.contains("at least 0.21")
        && m.contains("or leave `span` out for the default, 0.75"), "{m}");
    // A band needs 5: 0.25 of 12 is 3, refused with 0.42 (⌊5.04⌋ = 5).
    let m = refusal(&fit(Transform::SmoothBand, 0.25, true));
    assert!(m.contains("a band around a curve needs at least 5") && m.contains("at least 0.42"), "{m}");
    draws(&fit(Transform::SmoothBand, 0.42, true));
}

/// **`bin` and `density(levels = )` have ceilings, and a width is a count too.**
/// A bin is kept in memory whether or not a row falls in it, so `bin(1e9)` used up
/// the computer's memory instead of answering, and `bin(width = 1e-9)` asks for the
/// same through the other door. Each is refused naming the most gog draws; a count
/// at the ceiling draws, and a count too large to hold (`usize::MAX`, what `1e20`
/// reads as) is written back as `…`.
#[test]
fn bins_and_levels_are_held_to_a_ceiling_and_a_width_is_counted() {
    let xs: Vec<f64> = (0..20).map(|i| i as f64 * 2.5).collect();
    let ys: Vec<f64> = xs.iter().map(|x| (x * 0.3).sin() * 10.0).collect();
    let t = HashMap::from([("t".to_string(),
        DataFrame::new().with_float("x", xs).with_float("y", ys))]);
    let fatal = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &t).into_iter().filter(Diagnostic::is_fatal).map(|d| d.message).collect()
    };
    let binned = |bins: Option<usize>, width: Option<f64>| {
        let mut l = Layer::new(Mark::Bar).transform(Transform::Bin);
        l.bin = Some(crate::ir::BinSpec { bins, width, ..Default::default() });
        PlotSpec::new().data("t").x("x").layer(l)
    };
    assert!(fatal(&binned(Some(crate::ir::MAX_BINS), None)).is_empty());
    let m = fatal(&binned(Some(crate::ir::MAX_BINS + 1), None)).join("\n");
    assert!(m.contains("`bin(1000001)`") && m.contains("at most 1,000,000")
        && m.contains("Sturges"), "{m}");
    let m = fatal(&binned(Some(usize::MAX), None)).join("\n");
    assert!(m.contains("`bin(…)`"), "{m}");
    // 47.5 wide: half a unit is 95 bins, a millionth of one is 47.5 million.
    assert!(fatal(&binned(None, Some(0.5))).is_empty());
    let m = fatal(&binned(None, Some(1e-6))).join("\n");
    assert!(m.contains("cuts `x` into about 47,500,000 bins") && m.contains("`bin(30)`"), "{m}");

    let levels = |n: usize| {
        let mut l = Layer::new(Mark::Path).transform(Transform::Density);
        l.density = Some(crate::ir::DensitySpec { levels: Some(n), ..Default::default() });
        PlotSpec::new().data("t").x("x").y("y").layer(l)
    };
    assert!(fatal(&levels(crate::ir::MAX_LEVELS)).is_empty());
    let m = fatal(&levels(usize::MAX)).join("\n");
    assert!(m.contains("`density(levels = …)`") && m.contains("at most 1,000")
        && m.contains("The default is 6"), "{m}");
}

/// **A transform's settings with no such transform are refused, not dropped.**
/// Found through R's `$`, which matches a partial name: a band's layer sent its
/// settings under `smooth` as well, beside a `smooth_band`, and the engine drew the
/// plot as if they were not there. A `box` carries its own settings with no
/// transform written, so it is the one layer this does not read.
#[test]
fn a_transforms_settings_without_the_transform_are_refused() {
    let xs: Vec<f64> = (0..12).map(|i| i as f64).collect();
    let t = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", xs.clone()).with_float("y", xs.iter().map(|v| v * 2.0).collect())
        .with_str("g", (0..12).map(|i| if i % 2 == 0 { "a" } else { "b" }.to_string()).collect()))]);
    let mut l = Layer::new(Mark::Line).transform(Transform::Straight);
    l.smooth = Some(crate::ir::FitSpec { places: Some(5), span: None });
    let d = check(&PlotSpec::new().data("t").x("x").y("y").layer(l), &t);
    let m = msgs(&d).join("\n");
    assert!(d.iter().any(Diagnostic::is_fatal)
        && m.contains("this `line` layer carries settings for `smooth`, and it has no `smooth`")
        && m.contains("`line * smooth`"), "{m}");

    // Each with its own transform draws: the band, and the box with none written.
    let mut l = Layer::new(Mark::Ribbon).transform(Transform::SmoothBand);
    l.smooth_band = Some(crate::ir::ConfidenceSpec { level: Some(0.9), places: Some(50), span: None });
    assert!(!check(&PlotSpec::new().data("t").x("x").y("y").layer(l), &t).iter().any(Diagnostic::is_fatal));
    let mut l = Layer::new(Mark::Box);
    l.r#box = Some(crate::ir::BoxSpec::default());
    let d = check(&PlotSpec::new().data("t").x("g").y("y").layer(l), &t);
    assert!(!d.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&d));
}

/// **The strokes drawn one per row map `size` and `opacity`** (decided 2026-11-12).
/// **Every stroke maps a width and an opacity.** One row is one whole stroke on
/// `edge`, `interval` and `rule`, so each has one answer per row, as on `point`
/// (decided 2026-11-12). On `line`, `step` and `path` a row is a vertex, and the
/// two change along the stroke, as a measured color does (decided 2026-11-13).
/// The class is `texture_of`'s, so a stroke mark added later joins it by existing.
#[test]
fn every_stroke_maps_a_width_and_an_opacity() {
    let strokes: Vec<&Mark> = ALL_MARKS.iter()
        .filter(|m| crate::legality::texture_of(m) == Some(crate::legality::Texture::Dash))
        .collect();
    assert_eq!(strokes.len(), 6, "line, step, interval, path, rule and edge: {strokes:?}");
    for m in strokes {
        for ch in [Channel::Size, Channel::Opacity] {
            let r = rule_for(m, &ch);
            assert_eq!(r.obligation, Obligation::Can, "{m:?} maps {ch:?}");
            assert_eq!(r.renders, Some(VarType::Continuous), "{m:?} draws {ch:?}");
            assert!(r.settable, "{m:?} still sets {ch:?}");
        }
    }
}

/// A whisker a pair transform computes has no row of its own, so a mapped column
/// is refused with direction there, as on `point * mean`; a whisker drawn from your
/// own rows with `bounds` takes it.
#[test]
fn a_computed_whisker_refuses_a_width_that_a_whisker_of_your_own_takes() {
    let computed = base().x("continent").layer(
        Layer::new(Mark::Interval).transform(Transform::Range).encode(Channel::Size, "gdp"));
    let d = check(&computed, &data());
    assert!(d.iter().any(|d| d.is_fatal()
        && d.message.contains("`size(gdp)` names a column of your table")
        && d.message.contains("`interval * range` replaces your rows")), "{:?}", msgs(&d));

    // The measured column itself: each whisker holds its low and its high, so there
    // is no one value to take a width or an opacity from. The fitted bands too:
    // each of their intervals is a low and a high row (the 0.6.3 round, A41).
    for t in [Transform::Range, Transform::SmoothBand, Transform::StraightBand] {
        for ch in [Channel::Size, Channel::Opacity] {
            let spec = if t == Transform::Range { base().x("continent") } else { base() };
            let measured = spec.layer(
                Layer::new(Mark::Interval).transform(t.clone()).encode(ch.clone(), "life"));
            let d = check(&measured, &data());
            assert!(d.iter().any(|d| d.is_fatal()
                && d.message.contains("names the column `interval *")
                && d.message.contains("bounds(<low>, <high>)")), "{t:?} {ch:?}: {:?}", msgs(&d));
        }
    }

    let mut own = Layer::new(Mark::Interval).transform(Transform::Bounds).encode(Channel::Size, "gdp");
    own.bounds = Some(crate::ir::BoundsSpec {
        lower: Some("gdp".into()), upper: Some("life".into()), ..Default::default()
    });
    let d = check(&PlotSpec::new().data("t").x("continent").layer(own), &data());
    assert!(d.iter().all(|d| !d.is_fatal()), "{:?}", msgs(&d));
}

/// **A set-only refusal never offers a mark that would be refused in turn.** The
/// list of marks that map the channel is checked with the layer's own bindings,
/// and the clause is left out when none would draw.
#[test]
fn a_set_only_refusal_offers_only_marks_that_draw_the_rows() {
    // A box over a category: a point draws these rows, and an interval, which
    // needs a pair transform, and a text, which needs a label, do not.
    let boxes = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Box).encode(Channel::Size, "gdp"));
    let d = check(&boxes, &data());
    let m = &d.iter().find(|d| d.message.contains("`size` cannot be bound")).unwrap().message;
    assert!(m.contains("or use a mark that maps `size`: `point`")
        && !m.contains("`interval`") && !m.contains("`text`"), "{m}");
    // A ribbon over a pair transform: `range` replaces the rows, so no mark could
    // take `gdp` from them, and the setting is the one direction.
    let band = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Range).encode(Channel::Opacity, "gdp"));
    let d = check(&band, &data());
    let m = &d.iter().find(|d| d.message.contains("`opacity` cannot be bound")).unwrap().message;
    assert!(m.ends_with("set it with `style(opacity = )`."), "{m}");
}

/// **The network cube is written `space()`, and `network()` takes no angle**
/// (decided 2026-11-12). A `space()` that a `layout` feeds draws the cube; the
/// same view written on `network()` is refused toward `space()` with its angles;
/// and a bare `network()` is still the flat network.
#[test]
fn the_network_cube_is_written_space_and_network_takes_no_angle() {
    let graph = |coord: CoordSpace| PlotSpec::new().data("t").coord(coord)
        .layer(Layer::new(Mark::Edge).layout("continent", "region"))
        .layer(Layer::new(Mark::Point).layout("continent", "region"));
    let cube = check(&graph(CoordSpace::Space(crate::ir::SpaceView { turn: 35.0, tilt: 20.0 })), &data());
    assert!(cube.iter().all(|d| !d.is_fatal()), "{:?}", msgs(&cube));
    let flat = check(&graph(CoordSpace::Network(Default::default())), &data());
    assert!(flat.iter().all(|d| !d.is_fatal()), "{:?}", msgs(&flat));

    let angled = check(&graph(CoordSpace::Network(crate::ir::NetworkView {
        turn: Some(35.0), tilt: Some(20.0),
    })), &data());
    assert!(angled.iter().any(|d| d.is_fatal() && d.message.contains(
        "write `space(turn = 35, tilt = 20)` in place of `network(turn = 35, tilt = 20)`")),
        "{:?}", msgs(&angled));
    // One angle: the other takes the cube's default in the direction.
    let one = check(&graph(CoordSpace::Network(crate::ir::NetworkView {
        turn: Some(60.0), tilt: None,
    })), &data());
    assert!(one.iter().any(|d| d.message.contains(
        "`space(turn = 60, tilt = 25)` in place of `network(turn = 60)`")), "{:?}", msgs(&one));

    // The grid says so too: an edge stands in the cube and the network, nowhere else.
    for space in ALL_SPACES {
        assert_eq!(mark_draws_in_space(&Mark::Edge, space),
            matches!(space, SpaceKind::Space | SpaceKind::Network), "{space:?}");
    }

    // The trial a refusal's suggestion runs starts from the cube's inner form,
    // so it is never refused for that form.
    assert!(network_in_space(&graph(CoordSpace::Space(Default::default()))).is_some());
    assert!(network_in_space(&base().layer(Layer::new(Mark::Point))
        .coord(CoordSpace::Space(Default::default()))).is_none(), "a cube with no layout is left alone");
}


/// **A line drawn from a summary takes a width only from what it summarizes**
/// (decided 2026-11-13): `line * mean` replaces the rows, so another column has no
/// value per vertex and is refused as on `point * mean`, while the measured column
/// itself draws each mean's own value.
#[test]
fn a_summary_line_takes_a_width_only_from_what_it_summarizes() {
    let spec = |field: &str| PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Mean).encode(Channel::Size, field));
    let other = check(&spec("gdp"), &data());
    assert!(other.iter().any(|d| d.is_fatal()), "size(gdp) after a mean: {:?}", msgs(&other));
    let own = check(&spec("life"), &data());
    assert!(own.iter().all(|d| !d.is_fatal()), "size(life) after a mean of life: {:?}", msgs(&own));
}

/// **A boundary line takes a width from its own value**: over a pair transform a
/// `line` draws the low and the high boundaries, and each boundary's row holds one
/// value, so the measured column changes along each as a color would. Only a
/// whisker holds two values at once.
#[test]
fn a_boundary_line_takes_a_width_from_its_own_value() {
    let spec = |m: Mark| PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(m).transform(Transform::Range).encode(Channel::Size, "life"));
    let line = check(&spec(Mark::Line), &data());
    assert!(line.iter().all(|d| !d.is_fatal()), "{:?}", msgs(&line));
    let whisker = check(&spec(Mark::Interval), &data());
    assert!(whisker.iter().any(|d| d.is_fatal() && d.message.contains("each whisker it draws holds two")),
        "{:?}", msgs(&whisker));
}

/// **A counting transform runs along whichever position its column is on, on every
/// mark that takes it**, for consistency (ruled 2026-11-15).
/// `bar * bin + y(life)` was a histogram on its side, and `point` and
/// `text` counted down the page too, while `line`, `step` and `area` refused the
/// same sentence with a number on `y`. Now they lie on their side as well: `x`
/// holds what the transform writes and `y` is the domain.
#[test]
fn a_counting_path_lies_on_its_side_over_a_number_on_y() {
    let side = |mark: Mark, t: Transform| PlotSpec::new().data("t").y("life")
        .layer(Layer::new(mark).transform(t));
    for mark in [Mark::Line, Mark::Step, Mark::Area] {
        for t in [Transform::Density, Transform::Bin] {
            let spec = side(mark.clone(), t.clone());
            let d = check(&spec, &data());
            assert!(d.is_empty(), "{mark:?} * {t:?} + y(life) draws: {:?}", msgs(&d));
            assert_eq!(plot_orient(&spec, &data()), Orient::Horizontal, "{mark:?} * {t:?}");
            assert_eq!(synth_axis(&spec, &spec.layers[0], data().get("t")), Channel::X,
                "{mark:?} * {t:?} writes its measure on x");
            assert!(path_turned(&spec, &spec.layers[0], &data()["t"]), "{mark:?} * {t:?}");
        }
    }
    // Upright is unchanged: the column on `x` keeps the domain on `x`.
    let up = PlotSpec::new().data("t").x("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Density));
    assert!(check(&up, &data()).is_empty());
    assert_eq!(plot_orient(&up, &data()), Orient::Vertical);
    // A ribbon has no one-curve reading to turn, so it still needs a category.
    assert!(!check(&side(Mark::Ribbon, Transform::Density), &data()).is_empty());
    // A violin is not this reading: a category beside the number keeps it a violin,
    // read by `slot_density`, whichever axis the category is on.
    let violin = PlotSpec::new().data("t").x("life").y("continent")
        .layer(Layer::new(Mark::Ribbon).transform(Transform::Density));
    assert_eq!(slot_density(&violin, &violin.layers[0], data().get("t")), Some(Orient::Horizontal));
    assert!(!density_on_its_side(&violin, &violin.layers[0], &data()["t"]));
    // A plain line with nothing on `x` is still missing its domain: only a counting
    // transform fills `x`.
    let plain = PlotSpec::new().data("t").y("life").layer(Layer::new(Mark::Line));
    assert!(!check(&plain, &data()).is_empty(), "a plain line still needs x");
}

/// A count on its side does not bend into `polar()`, as a profile turned down a
/// category does not, and the message says why it is read down `y` and gives the
/// upright sentence, which bends.
#[test]
fn a_count_on_its_side_is_refused_in_polar_with_the_upright_sentence() {
    let mut spec = PlotSpec::new().data("t").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Density));
    spec.coord = CoordSpace::Polar(Default::default());
    let d = check(&spec, &data());
    assert!(d.iter().any(|d| d.message.contains("because `line * density` counts the values of `y(life)`")
        && d.message.contains("`line * density + x(life) + polar()`")), "{:?}", msgs(&d));
}

/// **`reverse` turns a position around, and is refused everywhere else**
/// (2026-11-28). It passes on a continuous `x`, `y` or `z`, and on an axis a
/// transform writes; it is refused off a position, on a categorical axis
/// (toward `order()`), in the spaces with no axis or with the earth's
/// directions, and when two bindings of one axis disagree. Backwards `limits`
/// are refused on every axis, a written one included, with the direction to
/// `reverse`, and `order()` with `desc` on a plot of numbers points there too.
#[test]
fn reverse_is_judged_where_it_is_written() {
    let refused = |s: &PlotSpec, needle: &str| {
        let d = check(s, &data());
        assert!(d.iter().any(|x| x.kind == DiagnosticKind::Illegal && x.message.contains(needle)),
            "expected `{needle}`: {:?}", msgs(&d));
    };
    let draws = |s: &PlotSpec| {
        let d = check(s, &data());
        assert!(!d.iter().any(Diagnostic::is_fatal), "expected to draw: {:?}", msgs(&d));
    };
    let turned = |f: &str| ChannelDef::field(f).with_reverse();

    let mut s = base().layer(Layer::new(Mark::Point));
    s.y = Some(turned("life"));
    draws(&s);
    let mut s = base().layer(Layer::new(Mark::Point));
    s.x = Some(turned("gdp"));
    s.y = Some(turned("life"));
    draws(&s);
    // A written axis: a histogram's count turned around.
    let mut s = PlotSpec::new().data("t").x("gdp").layer(Layer::new(Mark::Bar).transform(Transform::Bin));
    s.y = Some(turned("count"));
    draws(&s);

    // A measured `color`, `size` or `opacity` turns around too (ruled 2026-12-02);
    // a categorical color and a shape have no high end to turn to.
    for ch in [Channel::Color, Channel::Size, Channel::Opacity] {
        draws(&base().layer(Layer::new(Mark::Point).encode_def(ch, turned("gdp"))));
    }
    let s = base().layer(Layer::new(Mark::Point).encode_def(Channel::Color, turned("continent")));
    refused(&s, "takes the palette's next color");
    // The message is the engine's, so all four bindings show it: it names the
    // colors in words, as the other `palette()` messages do, never in one
    // binding's code (ruled 2026-12-14; 0.6.5 wrote R's `c(...)` here).
    refused(&s, "such as Asia as \"tomato\" and Europe as \"steelblue\"");
    assert!(!msgs(&check(&s, &data())).iter().any(|m| m.contains("c(")));
    let s = base().layer(Layer::new(Mark::Point).encode_def(Channel::Shape, turned("continent")));
    refused(&s, "`shape` tells categories apart and has no scale to turn around");
    let mut s = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    s.x = Some(turned("continent"));
    refused(&s, "with `desc` set to true");
    let mut s = spec_in(SpaceKind::Map);
    s.x = Some(turned("gdp"));
    refused(&s, "belong to the earth");
    let mut s = spec_in(SpaceKind::Globe);
    s.x = Some(turned("gdp"));
    refused(&s, "Drop `reverse`");
    let mut s = base().layer(Layer::new(Mark::Point).encode_def(Channel::Y, {
        let mut d = ChannelDef::field("value"); d.reverse = Some(false); d }));
    s.y = Some(turned("life"));
    refused(&s, "from high to low and `y(value)` from low to high");

    // Backwards limits, on a table column and on a column a transform writes.
    let mut s = base().layer(Layer::new(Mark::Point));
    s.y = Some(ChannelDef::field("life").with_limits(Some(9.0), Some(1.0)));
    refused(&s, "set `reverse` to true");
    let mut s = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Bar).transform(Transform::Count));
    s.y = Some(ChannelDef::field("count").with_limits(Some(40.0), Some(0.0)));
    refused(&s, "run backwards");
    // A cluster's distance gets the backwards message, not the coverage one.
    let mut s = tree_spec();
    s.y = Some(ChannelDef::field(crate::transform::CLUSTER_DISTANCE).with_limits(Some(60.0), Some(0.0)));
    let d = check(&s, &cluster_table());
    assert!(d.iter().any(|x| x.message.contains("run backwards"))
        && !d.iter().any(|x| x.message.contains("leaves part of the tree")), "{:?}", msgs(&d));
    // A cluster's leaf axis is ordered by the tree.
    let mut s = tree_spec();
    s.x = Some(turned("food"));
    let d = check(&s, &cluster_table());
    assert!(d.iter().any(|x| x.message.contains("whose order the tree decides")), "{:?}", msgs(&d));

    // order() with desc on numbers.
    let s = base().layer(Layer::new(Mark::Point)).order_desc("life");
    refused(&s, "set `reverse` to true on that axis");
}

// -- `values`: which glyph or pattern each category takes (spec §10) ---------

fn listed(v: &[&str]) -> crate::ir::ChannelValues {
    crate::ir::ChannelValues::Listed(v.iter().map(|s| s.to_string()).collect())
}

fn named_values(pairs: &[(&str, &str)]) -> crate::ir::ChannelValues {
    crate::ir::ChannelValues::Named(pairs.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect())
}

fn shaped(values: crate::ir::ChannelValues) -> Vec<Diagnostic> {
    let spec = base().layer(Layer::new(Mark::Point)
        .encode_def(Channel::Shape, ChannelDef::field("continent").with_values(values)));
    check(&spec, &data())
}

#[test]
fn values_belongs_on_shape_and_pattern_and_every_other_channel_says_why_not() {
    use crate::legality::matrix::ALL_CHANNELS;
    for ch in ALL_CHANNELS {
        let field = match ch {
            Channel::X | Channel::Y | Channel::Z | Channel::Size | Channel::Opacity => "gdp",
            _ => "continent",
        };
        let def = ChannelDef::field(field).with_values(listed(&["solid"]));
        let mut spec = base().layer(Layer::new(Mark::Point));
        spec.channels.insert(ch.clone(), def);
        let said = msgs(&check(&spec, &data()));
        let refused = said.iter().any(|m| m.contains("is given `values`") && m.contains("belongs on `shape` and `pattern`"));
        assert_eq!(refused, !matches!(ch, Channel::Shape | Channel::Pattern), "{ch:?}: {said:?}");
    }
    let said = msgs(&check(&base().layer(Layer::new(Mark::Point)
        .encode_def(Channel::Color, ChannelDef::field("continent").with_values(listed(&["red"])))), &data()));
    assert!(said.iter().any(|m| m.contains("`palette()`")), "color is pointed to palette: {said:?}");
}

#[test]
fn values_by_name_or_in_order_draws_on_a_point() {
    let all = [("Asia", "triangle"), ("Europe", "square"), ("Africa", "triangle")];
    assert!(shaped(named_values(&all)).is_empty(), "two categories may share a glyph");
    assert!(shaped(listed(&["star", "wye", "cross"])).is_empty());
    // Too short or too long draws, with a note from the renderer, not a refusal.
    assert!(!shaped(listed(&["star"])).iter().any(Diagnostic::is_fatal));
}

#[test]
fn values_by_name_follows_the_named_palette_rules() {
    let d = msgs(&shaped(named_values(&[("Asia", "star"), ("Europe", "wye")])));
    assert!(d.iter().any(|m| m.contains("leaves out \"Africa\"")), "{d:?}");
    let d = msgs(&shaped(named_values(&[("Asai", "star"), ("Europe", "wye"), ("Africa", "cross")])));
    assert!(d.iter().any(|m| m.contains("names \"Asai\"") && m.contains("Did you mean \"Asia\"?")
        && m.contains("\"Asia\", \"Europe\", and \"Africa\"")), "{d:?}");
    assert!(!d.iter().any(|m| m.contains("leaves out")), "the unknown name is said first, alone: {d:?}");
    let d = msgs(&shaped(named_values(&[("Asia", "star"), ("Asia", "wye"), ("Europe", "cross"), ("Africa", "cross")])));
    assert!(d.iter().any(|m| m.contains("names \"Asia\" twice, as \"star\" or \"wye\"")), "{d:?}");
    let d = msgs(&shaped(named_values(&[("Asia", "hexagon"), ("Europe", "wye"), ("Africa", "cross")])));
    assert!(d.iter().any(|m| m.contains("`\"hexagon\"` is not a glyph")), "{d:?}");
    for empty in [named_values(&[]), listed(&[])] {
        let d = msgs(&shaped(empty));
        assert!(d.iter().any(|m| m.contains("is given `values` with nothing in it")), "{d:?}");
    }
}

#[test]
fn a_named_level_a_limit_cuts_is_still_a_level() {
    // Read before the cut, as a named palette reads them: Africa (gdp 3) is cut,
    // and leaving it out of the names is still refused.
    let spec = |values| PlotSpec::new().data("t").x_limited("gdp", Some(0.0), Some(2.5)).y("life")
        .layer(Layer::new(Mark::Point)
            .encode_def(Channel::Shape, ChannelDef::field("continent").with_values(values)));
    let all = named_values(&[("Asia", "star"), ("Europe", "wye"), ("Africa", "cross")]);
    assert!(!check(&spec(all), &data()).iter().any(Diagnostic::is_fatal));
    let d = msgs(&check(&spec(named_values(&[("Asia", "star"), ("Europe", "wye")])), &data()));
    assert!(d.iter().any(|m| m.contains("leaves out \"Africa\"")), "{d:?}");
}

#[test]
fn each_pattern_value_fits_its_mark_and_a_plot_wide_binding_says_where_it_reaches() {
    let stroke = |v| base().layer(Layer::new(Mark::Line)
        .encode_def(Channel::Pattern, ChannelDef::field("region").with_values(v)));
    assert!(check(&stroke(listed(&["dotted", "longdash"])), &data()).is_empty());
    let d = msgs(&check(&stroke(listed(&["dotted", "hatch"])), &data()));
    assert!(d.iter().any(|m| m.contains("`\"hatch\"` is a fill texture, not a stroke pattern")), "{d:?}");

    let fill = |v| PlotSpec::new().data("t").x("continent").y("life").layer(Layer::new(Mark::Bar)
        .encode_def(Channel::Pattern, ChannelDef::field("region").with_values(v)));
    assert!(check(&fill(listed(&["dots", "grid"])), &data()).is_empty());
    for dash in ["dashed", "dotted", "dotdash", "longdash"] {
        let d = msgs(&check(&fill(listed(&["dots", dash])), &data()));
        assert!(d.iter().any(|m| m.contains(&format!("`\"{dash}\"` is a stroke pattern, not a fill texture"))), "{d:?}");
    }

    let mut both = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar)).layer(Layer::new(Mark::Line));
    both.channels.insert(Channel::Pattern,
        ChannelDef::field("region").with_values(named_values(&[("North", "solid"), ("South", "dotted")])));
    let d = msgs(&check(&both, &data()));
    assert!(d.iter().any(|m| m.contains("on a `bar`") && m.contains("written for the whole plot")), "{d:?}");
    both.channels.insert(Channel::Pattern,
        ChannelDef::field("region").with_values(named_values(&[("North", "solid"), ("South", "solid")])));
    assert!(!check(&both, &data()).iter().any(Diagnostic::is_fatal), "solid fits both");
}

#[test]
fn one_column_draws_one_table_unless_its_key_is_off() {
    let two = |a: Option<crate::ir::ChannelValues>, b: Option<crate::ir::ChannelValues>, key: bool| {
        let def = |v: Option<crate::ir::ChannelValues>| {
            let d = ChannelDef::field("continent").with_legend(key);
            match v { Some(v) => d.with_values(v), None => d }
        };
        let mut spec = base()
            .layer(Layer::new(Mark::Point).encode_def(Channel::Shape, def(a)))
            .layer(Layer::new(Mark::Point).encode_def(Channel::Shape, def(b)));
        if key {
            for l in &mut spec.layers {
                l.encodings.get_mut(&Channel::Shape).unwrap().legend = None;
            }
        }
        msgs(&check(&spec, &data()))
    };
    let v = || Some(listed(&["star", "wye", "cross"]));
    assert!(two(v(), v(), true).is_empty());
    let d = two(v(), None, true);
    assert!(d.iter().any(|m| m.contains("is given different `values`")), "{d:?}");
    assert!(!two(v(), None, false).iter().any(|m| m.contains("different `values`")), "no key, no shared table");

    // A layer's own binding takes the place of the plot's, `values` and all.
    let mut spec = base().layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Point).encode(Channel::Shape, "continent"));
    spec.channels.insert(Channel::Shape, ChannelDef::field("continent").with_values(listed(&["star", "wye", "cross"])));
    let d = msgs(&check(&spec, &data()));
    assert!(d.iter().any(|m| m.contains("takes the place of the one written for the whole plot")), "{d:?}");
}

#[test]
fn named_values_read_the_direction_cumulative_writes_and_a_networks_names() {
    use crate::transform::DIRECTION;
    let items: Vec<String> = (0..3).map(|i| format!("item {i}")).collect();
    let t = HashMap::from([("t".to_string(), DataFrame::new()
        .with_levels("item", items.clone(), items)
        .with_float("amount", vec![500.0, -290.0, 15.0]))]);
    let waterfall = |v| {
        let mut l = Layer::new(Mark::Bar).transform(Transform::Cumulative)
            .encode_def(Channel::Pattern, ChannelDef::field(DIRECTION).with_values(v));
        l.cumulative = Some(crate::ir::CumulativeSpec {
            start_from: Some("previous".into()), total: Some(true), ..Default::default()
        });
        PlotSpec::new().data("t").x("item").y("amount").layer(l)
    };
    let all = named_values(&[("increase", "solid"), ("decrease", "hatch"), ("total", "dots")]);
    assert!(!check(&waterfall(all), &t).iter().any(Diagnostic::is_fatal));
    let d = msgs(&check(&waterfall(named_values(&[("increase", "solid"), ("decrese", "hatch"), ("total", "dots")])), &t));
    assert!(d.iter().any(|m| m.contains("Did you mean \"decrease\"?")), "{d:?}");

    let net = CoordSpace::Network(crate::ir::NetworkView::default());
    let nodes = |v| {
        let mut l = Layer::new(Mark::Point).layout("continent", "region");
        l.encodings.insert(Channel::Shape, ChannelDef::field("name").with_values(v));
        PlotSpec::new().data("t").coord(net.clone()).layer(l)
    };
    let d = msgs(&check(&nodes(named_values(&[("Asia", "star"), ("North", "wye")])), &data()));
    assert!(d.iter().any(|m| m.contains("leaves out") && m.contains("\"Europe\"")), "{d:?}");
}

#[test]
fn the_cross_note_names_the_categories_values_makes_crosses() {
    let mut l = Layer::new(Mark::Point).encode_def(Channel::Shape,
        ChannelDef::field("continent").with_values(named_values(&[("Asia", "cross"), ("Europe", "star"), ("Africa", "wye")])));
    l.style.border_color = Some("black".into());
    let d = msgs(&check(&base().layer(l), &data()));
    assert!(d.iter().any(|m| m.contains("draws `Asia` as a `cross`") && m.contains("`values` gives them that glyph")), "{d:?}");
}

#[test]
fn a_pattern_from_the_other_geometry_is_called_what_it_is() {
    let set = |mark: Mark, p: &str| {
        let mut l = Layer::new(mark);
        l.style.pattern = Some(p.into());
        msgs(&check(&PlotSpec::new().data("t").x("continent").y("life").layer(l), &data()))
    };
    assert!(set(Mark::Line, "hatch").iter().any(|m| m.contains("`\"hatch\"` is a fill texture, not a stroke pattern")));
    assert!(set(Mark::Line, "hatchy").iter().any(|m| m.contains("`\"hatchy\"` is not a stroke pattern")));
    assert!(set(Mark::Bar, "longdash").iter().any(|m| m.contains("`\"longdash\"` is a stroke pattern, not a fill texture")));
    assert!(set(Mark::Bar, "dotdash").iter().any(|m| m.contains("`\"dotdash\"` is a stroke pattern, not a fill texture")));
}

#[test]
fn values_travels_only_when_set_and_keeps_its_order_and_repeats() {
    let plain = serde_json::to_string(&ChannelDef::field("g")).unwrap();
    assert!(!plain.contains("values"), "{plain}");
    let def: ChannelDef = serde_json::from_str(r#"{"field":"g","values":{"b":"star","a":"wye","b":"cross"}}"#).unwrap();
    assert_eq!(def.values, Some(named_values(&[("b", "star"), ("a", "wye"), ("b", "cross")])));
    let def: ChannelDef = serde_json::from_str(r#"{"field":"g","values":["wye","star"]}"#).unwrap();
    assert_eq!(def.values, Some(listed(&["wye", "star"])));
    let back = serde_json::to_string(&def).unwrap();
    assert!(back.contains(r#""values":["wye","star"]"#), "{back}");
    let err = serde_json::from_str::<ChannelDef>(r#"{"field":"g","values":3}"#).unwrap_err().to_string();
    assert!(err.contains("an object from category to value, or a list of values"), "{err}");
}

// -----------------------------------------------------------------------
// Card — columns for the card a pointer shows (ruled 2026-12-04)
// -----------------------------------------------------------------------

/// **`card` is refused only where it could never act**, and every way out a
/// refusal offers is a sentence the engine accepts. A column already bound is
/// allowed (the card lists it once); a repeat, a missing or quoted column, a plot
/// with no table of its own, and a plot that shows no card are refused.
#[test]
fn card_is_refused_only_where_no_page_could_show_it() {
    let data = HashMap::from([(
        "t".to_string(),
        DataFrame::new()
            .with_float("gdp", vec![1.0, 2.0, 3.0, 4.0])
            .with_float("life", vec![50.0, 60.0, 55.0, 70.0])
            .with_str("country", ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect()),
    )]);
    let fatal = |spec: &PlotSpec| -> Vec<String> {
        check(spec, &data).into_iter()
            .filter(|d| d.kind == DiagnosticKind::Illegal).map(|d| d.message).collect()
    };
    let points = base().layer(Layer::new(Mark::Point));

    assert!(fatal(&points.clone().card(&["country"])).is_empty());
    assert!(fatal(&points.clone().card(&["gdp", "country"])).is_empty(), "a bound column is listed once");

    let twice = fatal(&points.clone().card(&["country"]).card(&["country"]));
    assert_eq!(twice.len(), 1, "{twice:?}");
    assert!(twice[0].contains("names `country` twice"), "{twice:?}");

    let missing = fatal(&points.clone().card(&["contry"]));
    assert!(missing.len() == 1 && missing[0].contains("`t` does not have")
        && missing[0].contains("Check the spelling of `contry`"), "{missing:?}");
    let quoted = fatal(&points.clone().card(&["\"country\""]));
    assert!(quoted.len() == 1 && quoted[0].contains("is quoted")
        && quoted[0].contains("`card(country)`"), "{quoted:?}");

    let mut own_tables = PlotSpec::new().x("gdp").y("life").layer(Layer::new(Mark::Point).data("t"));
    own_tables = own_tables.card(&["country"]);
    let own = fatal(&own_tables);
    assert!(own.iter().any(|m| m.contains("binds no table of its own")), "{own:?}");

    // A line shows no card; the way out it names, a `point` layer beside it, is accepted.
    let line = base().layer(Layer::new(Mark::Line)).card(&["country"]);
    let refused = fatal(&line);
    assert!(refused.len() == 1 && refused[0].contains("a `line` draws one shape through many rows")
        && refused[0].contains("such as `point`"), "{refused:?}");
    assert!(fatal(&line.clone().layer(Layer::new(Mark::Point))).is_empty());

    // A jittered point is found where the engine wrote it, so its card takes
    // columns (ruled 2026-12-14). A `stack` that writes no place, a share-of-total
    // pile with no `x`, says why, and an area piled by `stack` is refused for
    // being one shape through many rows, not for the pile.
    let jitter = PlotSpec::new().data("t").x("country").y("life")
        .layer(Layer::new(Mark::Point).transform(Transform::Jitter)).card(&["gdp"]);
    assert!(fatal(&jitter).is_empty(), "{:?}", fatal(&jitter));
    let pile = PlotSpec::new().data("t").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack).encode(Channel::Color, "country"))
        .card(&["gdp"]);
    assert!(fatal(&pile).iter().any(|m| m.contains("`stack` moves each mark")
        && m.contains("binds both `x` and `y`")), "{:?}", fatal(&pile));
    let area = base().layer(Layer::new(Mark::Area).transform(Transform::Stack)
        .encode(Channel::Color, "country")).card(&["country"]);
    assert!(fatal(&area).iter().any(|m| m.contains("an `area` draws one shape through many rows")),
        "{:?}", fatal(&area));

    // A plot drawn by rules alone stands at its rows' values on one axis only, and
    // the page needs both to find a row, so it shows no card (ruled 2026-12-08).
    // Its way out, a layer with both positions beside the rule, is accepted.
    let rules = PlotSpec::new().data("t")
        .layer(Layer::new(Mark::Rule).encode(Channel::X, "gdp")).card(&["country"]);
    let ruled = fatal(&rules);
    assert!(ruled.len() == 1 && ruled[0].contains("a `rule` has one position")
        && ruled[0].contains("both `x` and `y`, such as `point`"), "{ruled:?}");
    let beside = rules.clone().layer(Layer::new(Mark::Point)
        .encode(Channel::X, "gdp").encode(Channel::Y, "life"));
    assert!(fatal(&beside).is_empty(), "{:?}", fatal(&beside));

    // A `box` carries its summary as a transform of its own name; the message
    // names the mark once.
    let boxed = base().layer(Layer::new(Mark::Box).transform(Transform::Box)).card(&["country"]);
    let boxes = fatal(&boxed);
    assert!(boxes.iter().any(|m| m.contains("a `box` draws one shape for many rows"))
        && boxes.iter().all(|m| !m.contains("box * box")), "{boxes:?}");

    // A polar plot shows no card; its way out, a brush with a bound, is accepted.
    let round = points.clone().coord(CoordSpace::Polar(crate::ir::PolarView::default()))
        .card(&["country"]);
    let polar = fatal(&round);
    assert!(polar.len() == 1 && polar[0].contains("a polar plot bends both axes")
        && polar[0].contains("add a `brush` with a bound"), "{polar:?}");
    let mut bound = crate::ir::BrushDef::new("gdp");
    bound.at = Some([1.5, 3.5]);
    assert!(fatal(&round.clone().brush(bound)).is_empty(), "{:?}", fatal(&round.clone().brush(crate::ir::BrushDef::new("gdp"))));
}

/// **An unset `card` stays off the wire, and a set one round-trips in order**, so
/// a plot that names no card is the JSON it always was.
#[test]
fn an_unset_card_stays_off_the_wire() {
    let plain = serde_json::to_string(&base().layer(Layer::new(Mark::Point))).unwrap();
    assert!(!plain.contains("card"), "{plain}");
    let named = base().layer(Layer::new(Mark::Point)).card(&["country", "population"]);
    let json = serde_json::to_string(&named).unwrap();
    assert!(json.contains(r#""card":["country","population"]"#), "{json}");
    let back: PlotSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(back.card, vec!["country".to_string(), "population".to_string()]);
    assert!(named.columns_read().contains("population"), "the page carries the column");
    assert!(!named.mapped_fields().contains("population"), "and a gap in it drops no row");
}

// -----------------------------------------------------------------------
// The floor — a layer laid on the cube's bottom face (spec §15, ruled 2026-12-10)
// -----------------------------------------------------------------------

/// A cube over `grid_data` with a plain height, and a second layer on the floor.
fn on_floor(floor: Layer, coord: CoordSpace) -> PlotSpec {
    PlotSpec::new().data("t").x("x").y("y").z("h").coord(coord)
        .layer(Layer::new(Mark::Point))
        .layer(floor.transform(Transform::Floor))
}

fn cube() -> CoordSpace {
    CoordSpace::Space(crate::ir::SpaceView::default())
}

/// **The four marks that can lie flat draw on the floor**, and a zone in every
/// reading that has an x and a y: a cut mesh, a hexagonal one, a density's
/// bands, and a rectangle named by `bounds`. None of them draws in a cube
/// without the floor, which is what makes the word worth having.
#[test]
fn a_point_path_text_or_zone_lies_on_the_floor() {
    let d = grid_data(6, 6);
    let density = || crate::ir::DensitySpec {
        adjust: None, bandwidth: None, levels: Some(4), compare: None, reach: None, places: None,
        support: (None, None),
    };
    let mut contour = Layer::new(Mark::Path).transform(Transform::Density);
    contour.density = Some(density());
    let mut bands = Layer::new(Mark::Zone).transform(Transform::Density);
    bands.density = Some(density());
    let mut hex = Layer::new(Mark::Zone).transform(Transform::Bin);
    hex.bin = Some(crate::ir::BinSpec { bins: None, width: None, tiling: Some("hex".into()) });
    for (layer, who) in [
        (Layer::new(Mark::Point), "point"),
        (Layer::new(Mark::Path), "path"),
        (contour, "path * density"),
        (Layer::new(Mark::Text).encode(Channel::Label, "h"), "text"),
        (Layer::new(Mark::Zone).transform(Transform::Bin), "zone * bin"),
        (hex, "zone * bin(tiling = hex)"),
        (bands, "zone * density"),
    ] {
        let r = check(&on_floor(layer, cube()), &d);
        assert!(r.iter().all(|m| !m.is_fatal()), "{who} * floor: {:?}", msgs(&r));
    }
}

/// **A floor needs a cube, and something standing in it.** Flat, every layer on
/// the floor, and each space with no floor are refused, each toward what draws.
#[test]
fn a_floor_without_a_cube_is_refused_toward_one() {
    let d = grid_data(6, 6);
    let point = || Layer::new(Mark::Point).transform(Transform::Floor);
    // Flat: no height anywhere.
    let flat = PlotSpec::new().data("t").x("x").y("y")
        .layer(Layer::new(Mark::Point)).layer(point());
    let r = check(&flat, &d);
    assert_eq!(kinds(&r), vec![DiagnosticKind::Illegal], "{:?}", msgs(&r));
    assert!(r[0].message.contains("this plot has no cube")
        && r[0].message.contains("add `z(<column>)`, and the `point` layer is drawn at it"),
        "{}", r[0].message);
    // Every layer on the floor: nothing stands in the cube.
    let all = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube()).layer(point());
    let r = check(&all, &d);
    assert!(r.iter().any(|m| m.is_fatal() && m.message.contains("every layer of this plot lies on the floor")),
        "{:?}", msgs(&r));
    // Two layers on the floor: the message names both, not the first alone.
    let both = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(point())
        .layer(Layer::new(Mark::Path).transform(Transform::Floor));
    let r = check(&both, &d);
    assert!(r.iter().any(|m| m.is_fatal()
        && m.message.contains("(`point * floor`, `path * floor`)")),
        "{:?}", msgs(&r));
    // The way back to a flat plot names only what the sentence wrote.
    assert!(r.iter().any(|m| m.message
        .contains("by removing `* floor`, `z(h)` and `space()`.")), "{:?}", msgs(&r));
    let bound = PlotSpec::new().data("t").x("x").y("y").z("h").layer(point());
    let r = check(&bound, &d);
    assert!(r.iter().any(|m| m.is_fatal()
        && m.message.contains("by removing `* floor` and `z(h)`.")), "{:?}", msgs(&r));
    // Spaces with no floor.
    for (coord, name) in [
        (CoordSpace::Polar(crate::ir::PolarView::default()), "`polar()` has none"),
        (CoordSpace::Globe(crate::ir::GlobeView::default()), "`globe()` has none"),
    ] {
        let spec = PlotSpec::new().data("t").x("x").y("y").coord(coord)
            .layer(Layer::new(Mark::Point)).layer(point());
        let r = check(&spec, &d);
        assert!(r.iter().any(|m| m.is_fatal() && m.message.contains(name)), "{name}: {:?}", msgs(&r));
    }
}

/// **A floor layer has no height of its own**, and the marks that cannot lie flat
/// are refused each toward the mark that can.
#[test]
fn a_floor_layer_with_a_height_or_a_standing_mark_is_refused() {
    let d = grid_data(6, 6);
    // A `z` on the floor layer is shared, as any position written after a mark is
    // (ruled 2026-12-10). Alone, it is the plot's height, so the sentence draws,
    // and the layer that stands is drawn at it; naming the axis's column again is
    // the same. Only a `z` that differs from the axis would be discarded.
    let plot = |standing: Layer| PlotSpec::new().data("t").x("x").y("y").coord(cube())
        .layer(standing)
        .layer(Layer::new(Mark::Point).transform(Transform::Floor).encode(Channel::Z, "h"));
    let alone = check(&plot(Layer::new(Mark::Point)), &d);
    assert!(alone.iter().all(|m| !m.is_fatal()), "{:?}", msgs(&alone));
    let again = check(&plot(Layer::new(Mark::Point).encode(Channel::Z, "h")), &d);
    assert!(again.iter().all(|m| !m.is_fatal()), "{:?}", msgs(&again));
    let other = check(&plot(Layer::new(Mark::Point).encode(Channel::Z, "x")), &d);
    let m = other.iter().find(|m| m.message.contains("names a height of its own"))
        .map(|m| m.message.clone()).unwrap_or_default();
    assert!(m.contains("`z(h)`, where the plot's height is `z(x)`")
        && m.contains("Remove it from this layer, or remove `* floor`"), "{m}");
    // A mark that cannot lie flat names the four that can, and where to go.
    for (mark, direction) in [
        (Mark::Bar, "`bar`"),
        (Mark::Surface, "`zone * density * floor + color(density)`"),
        (Mark::Area, "`zone * bin * floor + color(count)`"),
        (Mark::Line, "`path * floor`"),
    ] {
        let r = check(&on_floor(Layer::new(mark.clone()), cube()), &d);
        let hit: Vec<&Diagnostic> = r.iter()
            .filter(|m| m.message.contains("cannot lie on the cube's floor")).collect();
        assert_eq!(hit.len(), 1, "{mark:?}: {:?}", msgs(&r));
        assert!(hit[0].message.contains("`point`, `path`, `text` or `zone`")
            && hit[0].message.contains(direction), "{mark:?}: {}", hit[0].message);
    }
    // A rule on the floor is owed, not ruled out (ruled 2026-12-16), so it is not
    // told it cannot lie there: it is valid grammar the engine does not draw yet.
    let r = check(&on_floor(Layer::new(Mark::Rule), cube()), &d);
    assert!(r.iter().any(|m| m.kind == DiagnosticKind::Unsupported
        && m.message.contains("gog: `rule * floor` is valid grammar, but this engine does not \
            draw a `rule` on the cube's floor: `floor` lays down a `point`, a `path`, a `text` \
            or a `zone`, and not a `rule`. Draw the line as a `path * floor` through its \
            two ends.")), "{:?}", msgs(&r));
    assert!(!r.iter().any(|m| m.message.contains("cannot lie on the cube's floor")),
        "{:?}", msgs(&r));
    // A box is named as the reader wrote it, without the summary it carries.
    let r = check(&on_floor(Layer::new(Mark::Box).transform(Transform::Box), cube()), &d);
    assert!(r.iter().any(|m| m.message.contains("gog: `box * floor` cannot lie")), "{:?}", msgs(&r));
    // A zone whose axes are made up has no x and y to lay down.
    let r = check(&on_floor(Layer::new(Mark::Zone).partition(&["x"]), cube()), &d);
    assert!(r.iter().any(|m| m.is_fatal() && m.message.contains("computes its own axes")),
        "{:?}", msgs(&r));
}

/// **A layer with no height beside a computed one is offered the floor**, but only
/// where the sentence with `* floor` passes `check()` itself (ruled 2026-12-10).
#[test]
fn the_no_height_refusal_offers_the_floor_only_where_it_draws() {
    let space = cube();
    let mut sheet = Layer::new(Mark::Surface).transform(Transform::Density);
    sheet.density = Some(crate::ir::DensitySpec {
        adjust: None, bandwidth: None, levels: None, compare: None, reach: None, places: None,
        support: (None, None),
    });
    let plot = |second: Layer| PlotSpec::new().data("t").x("x").y("y")
        .coord(space.clone()).layer(sheet.clone()).layer(second);
    let d = grid_data(6, 6);
    let message = |second: Layer| check(&plot(second), &d).into_iter()
        .find(|m| m.message.contains("has no height in this cube"))
        .map(|m| m.message).unwrap_or_default();
    // A point can lie on the floor: offered, and the offer draws.
    let m = message(Layer::new(Mark::Point));
    assert!(m.contains("`point * floor`"), "{m}");
    let r = check(&plot(Layer::new(Mark::Point).transform(Transform::Floor)), &d);
    assert!(r.iter().all(|x| !x.is_fatal()), "{:?}", msgs(&r));
    // A line cannot: not offered.
    let m = message(Layer::new(Mark::Line));
    assert!(!m.is_empty() && !m.contains("* floor"), "{m}");
}

/// **A floor layer leaves the height alone**: it adds no column to the `z` axis and
/// is not asked for one, so a floor table with no `z` column draws.
#[test]
fn a_floor_table_needs_no_height_column() {
    let mut d = grid_data(6, 6);
    let flat = DataFrame::new().with_float("x", vec![1.0, 2.0]).with_float("y", vec![1.0, 2.0]);
    d.insert("u".to_string(), flat);
    let mut floor = Layer::new(Mark::Point);
    floor.data = Some("u".into());
    let r = check(&on_floor(floor, cube()), &d);
    assert!(r.iter().all(|m| !m.is_fatal()), "{:?}", msgs(&r));
}

/// **The chain grid's `floor` row says `—` for exactly the transforms a floor
/// layer refuses.** The grid binding test walks `bar` and `line`, which never take
/// `floor`, so this walks the four marks that do, in a cube: every pair the grid
/// refuses is refused naming both words, and no pair it shows composing is.
#[test]
fn the_chain_grid_floor_row_matches_what_the_engine_refuses() {
    let mtx = rules_matrix();
    // Two categorical columns, so `partition` has levels to divide by.
    let mut d = grid_data(6, 6);
    let t = d.remove("t").unwrap();
    let n = t.len();
    let names = |k: usize| (0..n).map(|i| format!("{}", (b'a' + ((i / k) % 3) as u8) as char)).collect();
    d.insert("t".to_string(), t.with_str("p", names(1)).with_str("q", names(7)));
    let mut refused = Vec::new();
    for cell in mtx.chain_cells.iter().filter(|c| c.a == "floor") {
        let b = USER_TRANSFORMS.iter().find(|t| transform_name(t) == cell.b).unwrap();
        for mark in [Mark::Point, Mark::Path, Mark::Text, Mark::Zone] {
            if mark_takes_transform(&mark, b) == TransformLegality::None { continue }
            let layer = if *b == Transform::Partition {
                Layer::new(mark.clone()).partition(&["p", "q"])
            } else {
                Layer::new(mark.clone()).transform(b.clone())
            };
            let r = check(&on_floor(layer, cube()), &d);
            let chain = format!("`{} * {} * floor`", mark_name(&mark), cell.b);
            // Refused *as a floor*: `check_floor`'s reason, not a label or an axis the
            // mark lacks here.
            let as_pair = r.iter().any(|m| m.kind == DiagnosticKind::Illegal
                && m.message.contains(&chain) && m.message.contains("on the cube's floor, and"));
            assert_eq!(as_pair, !cell.legal, "{chain}: the grid says legal = {}, the engine: {:?}",
                cell.legal, msgs(&r));
            if as_pair { refused.push(cell.b) }
        }
    }
    refused.sort_unstable();
    refused.dedup();
    assert_eq!(refused, ["cluster", "flow", "layout", "partition"]);
}

/// `contour` traces a field the table measured (spec §5, ruled 2026-12-10): `path`
/// strokes it, `zone` fills it, `surface` terraces it, flat and in the cube, and on
/// the floor. Each refusal names a sentence that draws.
#[test]
fn a_contour_traces_a_measured_grid_and_refuses_with_a_direction() {
    let d = grid_data(6, 6);
    let contour = |m: Mark| Layer::new(m).transform(Transform::Contour);
    let fatal = |r: &[Diagnostic]| r.iter().filter(|m| m.is_fatal()).map(|m| m.message.clone()).collect::<Vec<_>>();
    // Drawn: flat lines and bands, measured by color.
    for m in [Mark::Path, Mark::Zone] {
        let flat = PlotSpec::new().data("t").x("x").y("y").layer(contour(m.clone()).encode(Channel::Color, "h"));
        assert!(fatal(&check(&flat, &d)).is_empty(), "{m:?}: {:?}", msgs(&check(&flat, &d)));
    }
    // Drawn: in the cube, measured by height; on the sheet, on the floor, terraced.
    for layer in [
        contour(Mark::Path),
        contour(Mark::Path).transform(Transform::Floor),
        contour(Mark::Zone).transform(Transform::Floor),
        contour(Mark::Surface),
        contour(Mark::Path).transform(Transform::Floor).encode(Channel::Color, "h"),
    ] {
        let spec = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
            .layer(Layer::new(Mark::Surface)).layer(layer);
        assert!(fatal(&check(&spec, &d)).is_empty(), "{:?}", msgs(&check(&spec, &d)));
    }
    let refused = |spec: &PlotSpec, d: &HashMap<String, DataFrame>, says: &str| {
        let r = fatal(&check(spec, d));
        assert!(r.iter().any(|m| m.contains(says)), "wanted {says:?}, got {r:?}");
    };
    // No value to trace: flat, toward color (and density for crowded rows); in a cube, toward z.
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path)), &d,
        "in a flat plot that value is named by `color`");
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path)), &d,
        "`path * density` estimates that from the rows");
    refused(&PlotSpec::new().data("t").x("x").y("y").coord(cube())
        .layer(Layer::new(Mark::Point)).layer(contour(Mark::Path)), &d,
        "in a cube that value is the height");
    // A mark with no reading of a level set, toward the mark that has one.
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Line).encode(Channel::Color, "h")), &d,
        "a `line` has no reading of `contour`");
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Bar).encode(Channel::Color, "h")), &d,
        "Use `zone * contour`");
    // A level is not a part of a whole, so it has no share (the zone drew one before).
    refused(&PlotSpec::new().data("t").x("x").y("y")
        .layer(contour(Mark::Zone).transform(Transform::Proportion).encode(Channel::Color, "h")), &d,
        "`zone * contour * proportion` has nothing to divide");
    // Two fields for one set of lines, toward `density(levels = )`.
    refused(&PlotSpec::new().data("t").x("x").y("y")
        .layer(contour(Mark::Path).transform(Transform::Density).encode(Channel::Color, "h")), &d,
        "`path * density(levels = 6)` draws the levels of the rows' density");
    // A number on color in the cube, which the lines, not being rows, cannot carry.
    // A category splits the grid instead, one set of lines per category, as it
    // splits a density's rings (ruled 2026-12-11): `kind` alternates by column, so
    // each half is a grid of its own.
    let mut withc = d.clone();
    let n = withc["t"].len();
    let t = withc["t"].clone()
        .with_str("kind", (0..n).map(|i| if i % 2 == 0 { "a" } else { "b" }.to_string()).collect())
        .with_float("w", (0..n).map(|i| i as f64).collect());
    withc.insert("t".to_string(), t);
    refused(&PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(Layer::new(Mark::Surface)).layer(contour(Mark::Path).encode(Channel::Color, "w")), &withc,
        "so `color(w)` has nothing to read");
    let split = PlotSpec::new().data("t").x("x").y("y").z("h").coord(cube())
        .layer(Layer::new(Mark::Surface)).layer(contour(Mark::Path).encode(Channel::Color, "kind"));
    assert!(fatal(&check(&split, &withc)).is_empty(), "{:?}", msgs(&check(&split, &withc)));
    // A category is not a value to trace.
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path).encode(Channel::Color, "kind")), &withc,
        "and `kind` holds categories");
    // A scatter is not a grid; two rows on one crossing are not one value.
    let scatter = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", vec![0.1, 1.7, 2.3, 3.9]).with_float("y", vec![0.4, 2.2, 1.1, 3.3])
        .with_float("h", vec![1.0, 2.0, 3.0, 4.0]))]);
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path).encode(Channel::Color, "h")), &scatter,
        "a scatter rather than a grid");
    let mut twice = d.clone();
    let t = twice["t"].clone();
    twice.insert("t".to_string(), DataFrame::vconcat(&[t.clone(), t.take_rows(&[0])]));
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path).encode(Channel::Color, "h")), &twice,
        "crossing that another row already holds");
    // A misspelled value is named, though the column checks pass over a measured color.
    refused(&PlotSpec::new().data("t").x("x").y("y").layer(contour(Mark::Path).encode(Channel::Color, "hh")), &d,
        "this layer's table has no column of that name");
    // The globe's surface draws a density's bands only.
    refused(&PlotSpec::new().data("t").x("x").y("y").coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
        .layer(contour(Mark::Surface).encode(Channel::Color, "h")), &d,
        "on a `globe()`, a `surface` draws one thing");
    // A globe is no flat plot, and the refusal says which surface it is.
    refused(&PlotSpec::new().data("t").x("x").y("y").coord(CoordSpace::Globe(crate::ir::GlobeView::default()))
        .layer(contour(Mark::Path)), &d,
        "on a `globe()` that value is named by `color`");
}

/// **Every refusal of a contour over scattered rows offers a sentence that draws**
/// (ruled 2026-12-18). With no value named, a contour over a scatter was told to
/// name one on `color` (or `z` in the cube), and then refused as a scatter: the
/// offer was itself refused. It now says the rows are a scatter, and offers the
/// density that estimates a field from them. Each offered sentence is checked here.
#[test]
fn a_contour_over_a_scatter_is_offered_only_sentences_that_draw() {
    let scatter = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", vec![0.1, 1.7, 2.3, 3.9]).with_float("y", vec![0.4, 2.2, 1.1, 3.3])
        .with_float("h", vec![1.0, 2.0, 3.0, 4.0]))]);
    let fatal = |spec: &PlotSpec| check(spec, &scatter).into_iter().filter(Diagnostic::is_fatal)
        .map(|d| d.message).collect::<Vec<_>>();
    let flat = || PlotSpec::new().data("t").x("x").y("y");
    let contour = |m: Mark| Layer::new(m).transform(Transform::Contour);
    let six = || { let mut l = Layer::new(Mark::Zone).transform(Transform::Density);
                   l.density = Some(crate::ir::DensitySpec { levels: Some(6), ..Default::default() }); l };
    for (spec, says, offer) in [
        (flat().layer(contour(Mark::Path)),
         "To trace where scattered rows are crowded, `path * density` estimates a field from them.",
         flat().layer(Layer::new(Mark::Path).transform(Transform::Density))),
        (flat().layer(contour(Mark::Zone)),
         "`zone * density(levels = 6)` estimates a field from them.",
         flat().layer(six())),
        // `space()` written and no `z`: the flat density, said to be flat.
        (flat().coord(cube()).layer(contour(Mark::Path)),
         "`path * density` estimates a field from them in a flat plot.",
         flat().layer(Layer::new(Mark::Path).transform(Transform::Density))),
    ] {
        let r = fatal(&spec);
        assert!(r.iter().any(|m| m.contains("the rows of this table are a scatter rather than a grid")
            && m.contains(says)), "wanted {says:?}, got {r:?}");
        assert!(r.iter().all(|m| !m.contains("color(<value>)") && !m.contains("z(<column>)")),
            "offered a value the scatter refuses: {r:?}");
        assert!(fatal(&offer).is_empty(), "the offer is refused: {:?}", fatal(&offer));
    }
    // A sheet traced over a scatter, measured on color: toward the estimated sheet.
    let sheet = flat().layer(contour(Mark::Surface).encode(Channel::Color, "h"));
    let r = fatal(&sheet);
    assert!(r.iter().any(|m| m.contains("Estimate a field from them and add `space()`: \
        `surface * density + x(x) + y(y) + space()`")), "{r:?}");
    let offer = flat().coord(cube()).layer(Layer::new(Mark::Surface).transform(Transform::Density));
    assert!(fatal(&offer).is_empty(), "the offer is refused: {:?}", fatal(&offer));
    // With `space()` written and no `z`: toward the estimated sheet, said once.
    let r = fatal(&flat().coord(cube()).layer(contour(Mark::Surface)));
    assert!(r.iter().any(|m| m.contains("`surface * density + space()` estimates a field")), "{r:?}");
    assert!(r.iter().all(|m| !m.contains("needs the cube")), "{r:?}");
}

/// **A contour with `space()` written and no height is told one thing** (ruled
/// 2026-12-18): to bind the height. The sheet's "needs the cube" message beside it
/// told the reader to add the `space()` the sentence already had.
#[test]
fn a_contour_in_a_written_cube_with_no_height_is_told_once() {
    let d = grid_data(6, 6);
    let spec = PlotSpec::new().data("t").x("x").y("y").coord(cube())
        .layer(Layer::new(Mark::Surface).transform(Transform::Contour));
    let r: Vec<_> = check(&spec, &d).into_iter().filter(Diagnostic::is_fatal).map(|m| m.message).collect();
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("+ z(<column>)"), "{r:?}");
    let offer = grid_spec().coord(cube()).layer(Layer::new(Mark::Surface).transform(Transform::Contour));
    assert!(!check(&offer, &d).iter().any(Diagnostic::is_fatal), "{:?}", msgs(&check(&offer, &d)));
}

/// **A statistic on a `path` with no `y` is offered a `line` that names one**
/// (ruled 2026-12-18). `path * mean + x(continent)` was told "Use `line * mean`",
/// which is refused for the same missing `y()`.
#[test]
fn a_path_statistic_with_no_y_is_offered_a_line_that_names_one() {
    let spec = PlotSpec::new().data("t").x("continent")
        .layer(Layer::new(Mark::Path).transform(Transform::Mean));
    let d = check(&spec, &data());
    assert!(d.iter().any(|m| m.is_fatal() && m.message.contains("Use `line * mean + y(<column>)`")),
        "{:?}", msgs(&d));
    assert!(d.iter().all(|m| !m.message.contains("Use `line * mean`,")), "{:?}", msgs(&d));
    let offer = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Line).transform(Transform::Mean));
    assert!(!check(&offer, &data()).iter().any(Diagnostic::is_fatal), "{:?}", msgs(&check(&offer, &data())));
}

/// **A position read from another layer's table is not called a misspelling**
/// (ruled 2026-12-18). A layer that names no `x`, `y` or `z` reads the one another
/// layer wrote, in its own table. A coastline beside earthquakes read their
/// `z(magnitude)` and was told to check the spelling of a name that was right.
#[test]
fn a_position_borrowed_from_another_table_says_where_it_came_from() {
    let tables = HashMap::from([
        ("coast".to_string(), DataFrame::new()
            .with_float("lon", vec![1.0, 2.0, 3.0]).with_float("lat", vec![1.0, 2.0, 1.5])),
        ("quakes".to_string(), DataFrame::new()
            .with_float("east", vec![1.5, 2.5, 2.0]).with_float("north", vec![1.2, 1.8, 1.4])
            .with_float("magnitude", vec![4.0, 5.0, 6.0])),
    ]);
    let coast = Layer::new(Mark::Path).data("coast").encode(Channel::X, "lon").encode(Channel::Y, "lat");
    let quakes = Layer::new(Mark::Point).data("quakes").encode(Channel::X, "east")
        .encode(Channel::Y, "north");
    let fatal = |spec: &PlotSpec| check(spec, &tables).into_iter().filter(Diagnostic::is_fatal)
        .map(|d| d.message).collect::<Vec<_>>();
    // In the cube: the height came from the points, and the floor needs none.
    let cube_spec = PlotSpec::new().coord(cube()).layer(coast.clone())
        .layer(quakes.clone().encode(Channel::Z, "magnitude"));
    let r = fatal(&cube_spec);
    assert!(r.iter().any(|m| m.contains("the `path` layer names no `z`, so it reads `z(magnitude)` \
        from the `point` layer. That column is in `quakes`, and this layer reads `coast`")
        && m.contains("`path * floor`")), "{r:?}");
    assert!(r.iter().all(|m| !m.contains("Check the spelling")), "{r:?}");
    let floor = PlotSpec::new().coord(cube()).layer(coast.clone().transform(Transform::Floor))
        .layer(quakes.clone().encode(Channel::Z, "magnitude"));
    assert!(fatal(&floor).is_empty(), "{:?}", fatal(&floor));
    // Flat: points that name no position read the coastline's.
    let flat = PlotSpec::new().layer(coast).layer(Layer::new(Mark::Point).data("quakes"));
    let r = fatal(&flat);
    assert!(r.iter().any(|m| m.contains("reads `x(lon)` from the `path` layer")
        && m.contains("`point + x(<column>)`")), "{r:?}");
    // Spelled wrong in its own table too, it is still a misspelling.
    let typo = PlotSpec::new().data("quakes").x("magnitud").layer(Layer::new(Mark::Point).encode(Channel::Y, "north"));
    assert!(fatal(&typo).iter().any(|m| m.contains("Check the spelling of `magnitud`")), "{:?}", fatal(&typo));
}

/// **A category on `color` splits a density's rings** (ruled 2026-12-11), on every
/// mark that draws rings, flat and on the floor, as it splits a line: written on the
/// layer or before the marks. Cells keep refusing it, each one measurement of one
/// place. `group` on a zone over rings splits the estimate as it does on `path`, and
/// a zone's cells refuse `group` in words that no longer list the transform refused.
#[test]
fn a_category_splits_a_densitys_rings_on_every_mark_and_cells_refuse_it() {
    let fatal = |s: &PlotSpec| check(s, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>();
    let ringed = |m: Mark| {
        let mut l = Layer::new(m).transform(Transform::Density);
        if l.mark != Mark::Path {
            l.density = Some(crate::ir::DensitySpec { levels: Some(6), ..Default::default() });
        }
        l
    };
    // Flat, on the layer: path and zone. In the cube: surface standing, the
    // others on the floor. And before the marks, which a binding writes on every
    // layer that can map it (§8): here, the points' and the rings'.
    for m in [Mark::Path, Mark::Zone] {
        let s = base().layer(ringed(m.clone()).encode(Channel::Color, "continent"));
        assert!(fatal(&s).is_empty(), "{m:?} on the layer: {:?}", fatal(&s));
        let s = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"))
            .layer(ringed(m.clone()).encode(Channel::Color, "continent"));
        assert!(fatal(&s).is_empty(), "{m:?} before the marks: {:?}", fatal(&s));
        let s = base().z("value").coord(cube())
            .layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"))
            .layer(ringed(m.clone()).transform(Transform::Floor).encode(Channel::Color, "continent"));
        assert!(fatal(&s).is_empty(), "{m:?} on the floor: {:?}", fatal(&s));
    }
    let s = base().coord(cube()).layer(ringed(Mark::Surface).encode(Channel::Color, "continent"));
    assert!(fatal(&s).is_empty(), "surface: {:?}", fatal(&s));
    // A zone over rings takes `group` as path and surface do.
    let s = base().layer(ringed(Mark::Zone).encode(Channel::Group, "continent"));
    assert!(fatal(&s).is_empty(), "zone over rings with group: {:?}", fatal(&s));

    // Cells refuse a category on color, with the reason and the facet.
    for t in [Transform::Bin, Transform::Density] {
        let s = base().layer(Layer::new(Mark::Zone).transform(t.clone()).encode(Channel::Color, "continent"));
        let said = fatal(&s).join(" ");
        assert!(said.contains("one measurement of one place") && said.contains("`| facet(continent)`"),
            "{t:?}: {said}");
    }
    // And `group`, in the cells' own words: no list of the transforms that give a
    // zone its sides, and for an unbanded density the banded form, which draws.
    let s = base().layer(Layer::new(Mark::Zone).transform(Transform::Bin).encode(Channel::Group, "continent"));
    let said = fatal(&s).join(" ");
    assert!(said.contains("`zone * bin` cuts the rows into cells") && said.contains("`| facet(continent)`")
        && !said.contains("gathers many rows"), "{said}");
    let s = base().layer(Layer::new(Mark::Zone).transform(Transform::Density).encode(Channel::Group, "continent"));
    let said = fatal(&s).join(" ");
    assert!(said.contains("`zone * density(levels = 6) + group(continent)` fills each group's contour bands"),
        "{said}");
}

/// **A field's own measure is a legend reading** (ruled 2026-12-11): unbound, a
/// density's rings color themselves by their level and a cut's cells by their
/// count. Beside another layer's `color(continent)` that ramp drew under the
/// Continent legend alone, and was refused; since each column draws a legend of
/// its own (ruled 2026-12-12), the ramp draws its own legend beside the
/// category's, and every one of those sentences draws.
#[test]
fn a_fields_own_ramp_beside_another_color_column_draws_beside_it() {
    let fatal = |s: &PlotSpec| check(s, &two_per_continent()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>().join(" ");
    let points = || Layer::new(Mark::Point).encode(Channel::Color, "continent");
    let banded = |m: Mark| {
        let mut l = Layer::new(m).transform(Transform::Density);
        if l.mark != Mark::Path {
            l.density = Some(crate::ir::DensitySpec { levels: Some(6), ..Default::default() });
        }
        l
    };
    for drawn in [
        base().layer(points()).layer(banded(Mark::Path)),
        base().layer(points()).layer(banded(Mark::Zone)),
        base().layer(points()).layer(Layer::new(Mark::Zone).transform(Transform::Bin)),
        base().layer(points()).layer(banded(Mark::Zone).encode(Channel::Color, "continent")),
        base().layer(points()).layer(banded(Mark::Path).style_color("gray")),
        base().layer(Layer::new(Mark::Point).encode(Channel::Shape, "continent")).layer(banded(Mark::Zone)),
        base().layer(banded(Mark::Zone)),
    ] {
        assert!(fatal(&drawn).is_empty(), "{}", fatal(&drawn));
    }
}

/// **The cube's `dodge` names the floor axis it divides a cell along** (ruled
/// 2026-12-12). A cell has two directions, so a bare `dodge` there asks for one,
/// offering only an axis that owns cells; `along` is refused on a plane, which has
/// one direction, and must be `x` or `y`. Each sentence a message offers draws.
#[test]
fn the_cubes_dodge_names_the_axis_it_divides_a_cell_along() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let people = HashMap::from([("p".to_string(), DataFrame::new()
        .with_str("class", s(&["1st", "1st", "1st", "1st", "2nd", "2nd", "2nd", "2nd"]))
        .with_str("fate", s(&["Yes", "Yes", "Yes", "Yes", "No", "No", "No", "No"]))
        .with_str("sex", s(&["M", "M", "F", "F", "M", "M", "F", "F"]))
        .with_float("age", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
        .with_float("n", vec![5.0, 1.0, 4.0, 2.0, 6.0, 3.0, 7.0, 1.0]))]);
    let fatal = |sp: &PlotSpec| check(sp, &people).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>().join("\n");
    let cube = |l: Layer, y: &str| {
        let mut sp = PlotSpec::new().data("p").x("class").y(y).layer(l);
        sp.z = Some(ChannelDef::field("n"));
        sp
    };
    let summed = |along: Option<&str>| {
        let l = Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Dodge)
            .encode(Channel::Color, "sex");
        match along { Some(a) => l.dodge_along(a), None => l }
    };

    // Bare: which way? Both offers keep the statistic, and both draw.
    let bare = fatal(&cube(summed(None), "fate"));
    assert!(bare.contains("`bar * sum * dodge` in a cube does not say which way")
        && bare.contains("`bar * sum * dodge(along = \"x\")`")
        && bare.contains("`bar * sum * dodge(along = \"y\")`"), "{bare}");
    for a in ["x", "y"] {
        assert!(fatal(&cube(summed(Some(a)), "fate")).is_empty(), "{a}: {}", fatal(&cube(summed(Some(a)), "fate")));
    }
    // A floor axis of numbers nothing cuts gives a mark a point there, a spike
    // for each row: only the other is offered, and `along` naming it is refused
    // toward the other.
    let spiked = |along: Option<&str>| {
        let l = Layer::new(Mark::Bar).transform(Transform::Dodge).encode(Channel::Color, "sex");
        cube(match along { Some(a) => l.dodge_along(a), None => l }, "age")
    };
    let spikes = fatal(&spiked(None));
    assert!(spikes.contains("`bar * dodge(along = \"x\")`")
        && !spikes.contains("along = \"y\""), "{spikes}");
    let wrong = fatal(&spiked(Some("y")));
    assert!(wrong.contains("`y(age)` holds numbers that nothing cuts")
        && wrong.contains("`dodge(along = \"x\")`"), "{wrong}");
    assert!(fatal(&spiked(Some("x"))).is_empty(), "{}", fatal(&spiked(Some("x"))));
    // `z` is the measure, not a floor direction.
    let z = fatal(&cube(summed(Some("z")), "fate"));
    assert!(z.contains("names no axis of the floor") && z.contains("a pile along it is `stack`"), "{z}");
    // A plane has one direction: drop `along`, and what is left draws.
    let flat = PlotSpec::new().data("p").x("class").y("n").layer(summed(Some("x")));
    let out = fatal(&flat);
    assert!(out.contains("this plot is flat") && out.contains("Drop `along`: `bar * sum * dodge`"), "{out}");
    let flat = PlotSpec::new().data("p").x("class").y("n").layer(summed(None));
    assert!(fatal(&flat).is_empty(), "{}", fatal(&flat));
    let polar = PlotSpec::new().data("p").x("class").y("n").coord(CoordSpace::Polar(Default::default()))
        .layer(summed(Some("x")));
    assert!(fatal(&polar).contains("drawn in `polar()`"), "{}", fatal(&polar));
    // `along` with no `dodge` to read it is refused as every unread setting is.
    let mut lone = cube(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "sex"), "fate");
    lone.layers[0].dodge = Some(crate::ir::DodgeSpec { along: Some("x".into()) });
    assert!(fatal(&lone).contains("dodge"), "{}", fatal(&lone));
    // A split the floor already places leaves one group in each cell, which stands
    // whole, as a flat `dodge` split by its slot's own column does.
    let floor = cube(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Dodge)
        .dodge_along("x").encode(Channel::Color, "fate"), "fate");
    assert!(fatal(&floor).is_empty(), "{}", fatal(&floor));
    // A plain bar stands each row: two rows of one group in a strip are refused
    // toward a summary, which draws.
    let plain = cube(Layer::new(Mark::Bar).transform(Transform::Dodge).dodge_along("x")
        .encode(Channel::Color, "sex"), "fate");
    let out = fatal(&plain);
    assert!(out.contains("4 of its 4 strips hold more than one row")
        && out.contains("`bar * sum * dodge(along = \"x\")`"), "{out}");
    // Two `dodge`s keep the statistic and the direction in the one offered.
    let twice = cube(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Dodge)
        .transform(Transform::Dodge).dodge_along("y").encode(Channel::Color, "sex"), "fate");
    assert!(fatal(&twice).contains("Keep one: `bar * sum * dodge(along = \"y\")`"), "{}", fatal(&twice));
    // The crowded cell offers the side-by-side form, and it draws.
    let crowded = fatal(&cube(Layer::new(Mark::Bar).transform(Transform::Sum).encode(Channel::Color, "sex"), "fate"));
    assert!(crowded.contains("add `* dodge(along = \"x\")` or `* dodge(along = \"y\")`"), "{crowded}");
}

/// **A point spreads in the cube by `jitter`** (ruled 2026-12-12): along each
/// categorical floor axis, as two flat categories spread it both ways. The swarm
/// stays refused there, and its message offers the spread when a floor axis holds
/// a category.
#[test]
fn a_point_spreads_in_the_cube_by_jitter() {
    let fatal = |sp: &PlotSpec| check(sp, &data()).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>().join("\n");
    let cube = |t: Transform, x: &str, y: &str| {
        let mut sp = PlotSpec::new().data("t").x(x).y(y).layer(Layer::new(Mark::Point).transform(t));
        sp.z = Some(ChannelDef::field("value"));
        sp
    };
    assert!(fatal(&cube(Transform::Jitter, "continent", "region")).is_empty());
    assert!(fatal(&cube(Transform::Jitter, "continent", "gdp")).is_empty());
    let swarm = fatal(&cube(Transform::Dodge, "continent", "region"));
    assert!(swarm.contains("`point * jitter` spreads the points"), "{swarm}");
    // Over two numbers there is no category to spread, flat or in the cube.
    assert!(!fatal(&cube(Transform::Jitter, "gdp", "life")).is_empty());
    let swarm = check(&cube(Transform::Dodge, "gdp", "life"), &data()).into_iter()
        .map(|d| d.message).collect::<Vec<_>>().join("\n");
    assert!(!swarm.contains("point * jitter"), "{swarm}");
}

/// **Where a palette is written decides what it colors** (ruled 2026-12-12).
/// After a mark it is that layer's column's; before the marks it is the plot's;
/// after a mark that colors by nothing it is the plot's too. Each refusal names
/// the palettes it found, and the sentence beside it draws.
#[test]
fn a_palette_belongs_to_the_column_of_the_mark_it_follows() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("year", vec![2000.0, 2001.0, 2000.0, 2001.0])
        .with_float("life", vec![60.0, 61.0, 70.0, 71.0])
        .with_str("country", s(&["A", "A", "B", "B"]))
        .with_str("continent", s(&["Asia", "Asia", "Europe", "Europe"])))]);
    let fatal = |sp: &PlotSpec| check(sp, &tables).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>().join("\n");
    let base = || PlotSpec::new().data("t").x("year").y("life");
    let colored = |m: Mark, col: &str, pal: Option<PaletteDef>| {
        let mut l = Layer::new(m).encode(Channel::Color, col);
        if let Some(p) = pal { l.palette = p; }
        l
    };
    let named = |n: &str| Some(PaletteDef::Named(n.into()));
    let custom = |c: &[&str]| Some(PaletteDef::Custom(c.iter().map(|x| x.to_string()).collect()));

    // A palette for each column draws.
    let both = base().layer(colored(Mark::Point, "continent", named("okabe")))
        .layer(colored(Mark::Line, "country", custom(&["black", "gray"])));
    assert!(fatal(&both).is_empty(), "{}", fatal(&both));
    // A column of numbers takes a ramp after its own mark, beside categories.
    let ramp = base().layer(colored(Mark::Point, "life", named("viridis")))
        .layer(colored(Mark::Line, "country", named("okabe")));
    assert!(fatal(&ramp).is_empty(), "{}", fatal(&ramp));

    // Two palettes for one column.
    let twice = fatal(&base().layer(colored(Mark::Point, "continent", named("okabe")))
        .layer(colored(Mark::Line, "continent", named("soft"))));
    assert!(twice.contains("`continent` is colored on `point` and `line`, and a palette is written after each"),
        "{twice}");

    // The plot's palette, and one after a mark that colors by nothing.
    let mut plain = Layer::new(Mark::Line);
    plain.palette = PaletteDef::Named("soft".into());
    let mut sp = base().layer(colored(Mark::Point, "continent", None)).layer(plain.clone());
    sp.palette = PaletteDef::Named("okabe".into());
    let two_for_plot = fatal(&sp);
    assert!(two_for_plot.contains("two palettes for the whole plot: one written for the whole plot, and one after `line`"),
        "{two_for_plot}");
    // Alone, the one after the uncolored mark is the plot's and colors the points.
    let passed = base().layer(colored(Mark::Point, "continent", None)).layer(plain);
    assert!(fatal(&passed).is_empty(), "{}", fatal(&passed));

    // The plot's palette with every column already chosen for.
    let mut sp = both.clone();
    sp.palette = PaletteDef::Named("soft".into());
    let idle = fatal(&sp);
    assert!(idle.contains("every column on `color` here has one, written after its mark"), "{idle}");

    // A name written for the whole plot over categories and numbers.
    let mut sp = base().layer(colored(Mark::Point, "life", None)).layer(colored(Mark::Line, "country", None));
    sp.palette = PaletteDef::Named("okabe".into());
    let mixed = fatal(&sp);
    assert!(mixed.contains("`palette(\"okabe\")` is written for the whole plot, so it colors `country`")
        && mixed.contains("a ramp, such as `palette(\"viridis\")`, after the mark colored by `life`"), "{mixed}");
    // A list of colors is a ramp and categories at once, and reaches both.
    sp.palette = PaletteDef::Custom(s(&["white", "navy"]));
    assert!(fatal(&sp).is_empty(), "{}", fatal(&sp));

    // A named palette after a mark is checked against that column alone.
    let mut levels = crate::ir::LevelColors::default();
    levels.0.push(("A".into(), "black".into()));
    levels.0.push(("B".into(), "gray".into()));
    let by_name = base().layer(colored(Mark::Point, "continent", None))
        .layer(colored(Mark::Line, "country", Some(PaletteDef::Levels(levels))));
    assert!(fatal(&by_name).is_empty(), "{}", fatal(&by_name));
}

/// **A legend's name follows the same rule** (ruled 2026-12-12): after a mark it
/// names that column's legend; for the whole plot it names the one legend the
/// channel draws, and with two it names neither and is refused.
#[test]
fn a_legend_name_names_the_legend_of_the_mark_it_follows() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let tables: HashMap<String, DataFrame> = HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("year", vec![2000.0, 2001.0, 2000.0, 2001.0])
        .with_float("life", vec![60.0, 61.0, 70.0, 71.0])
        .with_str("country", s(&["A", "A", "B", "B"]))
        .with_str("continent", s(&["Asia", "Asia", "Europe", "Europe"])))]);
    let fatal = |sp: &PlotSpec| check(sp, &tables).into_iter()
        .filter(|d| d.is_fatal()).map(|d| d.message).collect::<Vec<_>>().join("\n");
    let base = || PlotSpec::new().data("t").x("year").y("life");
    let named = |m: Mark, col: &str, name: Option<&str>| {
        let mut l = Layer::new(m).encode(Channel::Color, col);
        l.legend_labels.color = name.map(str::to_string);
        l
    };
    let ok = base().layer(named(Mark::Point, "continent", Some("Region")))
        .layer(named(Mark::Line, "country", Some("Nation")));
    assert!(fatal(&ok).is_empty(), "{}", fatal(&ok));

    let mut sp = base().layer(named(Mark::Point, "continent", None)).layer(named(Mark::Line, "country", None));
    sp.legend_labels.color = Some("Place".into());
    let wide = fatal(&sp);
    assert!(wide.contains("`color_label(\"Place\")` is written for the whole plot, and the plot draws a \
        color legend for each of `continent` and `country`"), "{wide}");

    // One column, one plot-wide name: draws, as it always did.
    let mut sp = base().layer(named(Mark::Point, "continent", None)).layer(named(Mark::Line, "continent", None));
    sp.legend_labels.color = Some("Place".into());
    assert!(fatal(&sp).is_empty(), "{}", fatal(&sp));

    // Two names for one column's legend.
    let two = fatal(&base().layer(named(Mark::Point, "continent", Some("Region")))
        .layer(named(Mark::Line, "continent", Some("Area"))));
    assert!(two.contains("each name the color legend for `continent`"), "{two}");
    let same = base().layer(named(Mark::Point, "continent", Some("Region")))
        .layer(named(Mark::Line, "continent", Some("Region")));
    assert!(fatal(&same).is_empty(), "{}", fatal(&same));

    // A name after a mark that maps nothing to `color` is the plot's.
    let mut plain = Layer::new(Mark::Line);
    plain.legend_labels.color = Some("Place".into());
    let passed = base().layer(named(Mark::Point, "continent", None)).layer(plain);
    assert!(fatal(&passed).is_empty(), "{}", fatal(&passed));
}

/// **A mark refused a collision modifier is told one it takes** (ruled
/// 2026-12-16). The book says so of every mark with a collision modifier, and
/// `step * dodge`, `jitter` on `line`, `step` and `area` named none: the step
/// fell to the generic arm, and the three shared the ribbon's sentence, though a
/// ribbon takes no modifier and they all take `stack`.
#[test]
fn a_refused_collision_modifier_names_one_the_mark_takes() {
    use crate::legality::matrix::ALL_MARKS;
    let modifiers = [Transform::Dodge, Transform::Stack, Transform::Jitter, Transform::Repel];
    let mut checked = 0;
    for mark in ALL_MARKS {
        let name = mark_name(&mark);
        let takes: Vec<&str> = modifiers.iter()
            .filter(|t| mark_takes_transform(&mark, t) != TransformLegality::None)
            .map(transform_name).collect();
        if takes.is_empty() {
            continue;
        }
        for refused in modifiers.iter()
            .filter(|t| mark_takes_transform(&mark, t) == TransformLegality::None)
        {
            let mut layer = Layer::new(mark.clone());
            if mark == Mark::Interval {
                layer = layer.transform(Transform::Range);
            }
            if mark == Mark::Text {
                layer = layer.encode(Channel::Label, "continent");
            }
            let spec = PlotSpec::new().data("t").x("continent").y("life")
                .layer(layer.transform(refused.clone()).encode(Channel::Color, "region"));
            let said = msgs(&check(&spec, &data()));
            let r = transform_name(refused);
            let m = said.iter().find(|m| m.contains(&format!("`{r}`")))
                .unwrap_or_else(|| panic!("`{name} * {r}` is not refused by name: {said:?}"));
            assert!(takes.iter().any(|t| m.contains(&format!("{t}`"))),
                "`{name} * {r}` names none of {takes:?}: {m}");
            checked += 1;
        }
    }
    assert!(checked >= 15, "only {checked} refusals checked");
}

/// **Every offer the sweep followed to a second refusal now draws, or is not
/// made** (ruled 2026-12-18). Each case is a refusal whose offered sentence was
/// refused in turn: a pile with no groups to pile, a tally for the wrong kind of
/// axis, a bare chain that kept a binding the new mark refuses, a placeholder a
/// reader could only fill with a column that fails. The words of each are
/// asserted, and each sentence offered, written out, passes the check.
#[test]
fn a_refusals_offer_draws_or_is_not_made() {
    let d = data();
    let said = |s: &PlotSpec| check(s, &d).into_iter().filter(|m| m.is_fatal())
        .map(|m| m.message).collect::<Vec<_>>().join(" ");
    let draws = |s: &PlotSpec| said(s).is_empty();
    let on = |x: &str, y: &str| PlotSpec::new().data("t").x(x).y(y);
    let layer = |m: Mark, ts: &[Transform]| ts.iter().fold(Layer::new(m), |l, t| l.transform(t.clone()));

    // A stroke that dodges is offered the pile where the pile draws, and told to
    // drop `* dodge` where nothing splits the rows.
    let m = said(&on("continent", "life").layer(layer(Mark::Line, &[Transform::Dodge])));
    assert!(m.contains("cross rather than cover each other. Drop `* dodge`") && !m.contains("area *"), "{m}");
    let m = said(&on("continent", "life")
        .layer(layer(Mark::Line, &[Transform::Dodge]).encode(Channel::Color, "region")));
    assert!(m.contains("`area * stack` draws each as a filled band"), "{m}");
    assert!(draws(&on("continent", "life")
        .layer(layer(Mark::Area, &[Transform::Stack]).encode(Channel::Color, "region"))));
    // The same for a path that stacks, and a stroke that jitters.
    let m = said(&base().layer(layer(Mark::Path, &[Transform::Stack])));
    assert!(m.contains("at which groups pile. Drop `* stack`") && !m.contains("area *"), "{m}");
    let m = said(&on("continent", "life").layer(layer(Mark::Line, &[Transform::Jitter])));
    assert!(m.contains("Drop `* jitter`") && !m.contains("area *"), "{m}");
    // A box that jitters in a cube whose floor has no cells is told to drop it
    // for the facet.
    let m = said(&base().z("value").coord(cube())
        .layer(layer(Mark::Box, &[Transform::Jitter]).encode(Channel::Color, "region")));
    assert!(m.contains("drop `* jitter` and give each `color` group its own cube"), "{m}");

    // A split is asked for by a category, beside a numeric `color` too, and only
    // one that draws: split by `region`, one line holds one position.
    let m = said(&on("continent", "life")
        .layer(layer(Mark::Line, &[Transform::Stack]).encode(Channel::Color, "value")));
    assert!(m.contains("No categorical column in the table splits it into groups that \
        pile, so drop `* stack`") && !m.contains("color(region)"), "{m}");

    // The dot plot's tally is the one for the counted axis, offered without the
    // other axis, which the count takes.
    let m = said(&PlotSpec::new().data("t").x("gdp").layer(layer(Mark::Point, &[Transform::Stack])));
    assert!(m.contains("`point * bin * stack + x(gdp)` cuts `gdp` into intervals") && !m.contains("count * stack"), "{m}");
    let m = said(&PlotSpec::new().data("t").x("continent").layer(layer(Mark::Point, &[Transform::Stack])));
    assert!(m.contains("`point * count * stack + x(continent)` piles a dot for each row of each `continent`")
        && !m.contains("bin * stack"), "{m}");
    assert!(draws(&PlotSpec::new().data("t").x("gdp").layer(layer(Mark::Point, &[Transform::Bin, Transform::Stack]))));
    assert!(draws(&PlotSpec::new().data("t").x("continent").layer(layer(Mark::Point, &[Transform::Count, Transform::Stack]))));

    // A contour over a category names the marks, not a sentence that is refused.
    let m = said(&on("continent", "life").layer(layer(Mark::Line, &[Transform::Contour])));
    assert!(m.contains("A contour's lines are drawn by `path`, and its bands by `zone`.")
        && !m.contains("Use `path"), "{m}");
    let g = grid_data(6, 6);
    let on_grid = PlotSpec::new().data("t").x("x").y("y")
        .layer(layer(Mark::Line, &[Transform::Contour]).encode(Channel::Color, "h"));
    let m = check(&on_grid, &g).into_iter().map(|m| m.message).collect::<Vec<_>>().join(" ");
    assert!(m.contains("Use `path * contour`, which strokes each line"), "{m}");

    // A fit over two categories names a measure for the mean, and the band's
    // offer is the reader's sentence.
    let m = said(&on("continent", "region").layer(layer(Mark::Point, &[Transform::Smooth])));
    assert!(m.contains("`bar * mean + x(continent) + y(<measure>)`"), "{m}");
    assert!(draws(&on("continent", "life").layer(layer(Mark::Bar, &[Transform::Mean]))));
    let m = said(&on("continent", "life")
        .layer(layer(Mark::Line, &[Transform::SmoothBand]).encode(Channel::Color, "value")));
    assert!(m.contains("`interval * confidence + x(continent) + y(life)`"), "{m}");
    assert!(draws(&on("continent", "life").layer(layer(Mark::Interval, &[Transform::Confidence]))));

    // A surface over two categories is offered the bar, in the reader's positions.
    let m = said(&on("continent", "region").z("value").layer(layer(Mark::Surface, &[Transform::Smooth])));
    assert!(m.contains("`bar * mean + x(continent) + y(region) + z(value) + space()`")
        && !m.contains("`surface * density"), "{m}");
    assert!(draws(&on("continent", "region").z("value").coord(cube())
        .layer(layer(Mark::Bar, &[Transform::Mean]))));

    // A text in the cube is offered the bar as a whole sentence, without its label.
    let m = said(&on("continent", "region").z("life").coord(cube())
        .layer(layer(Mark::Text, &[Transform::Mean]).encode(Channel::Label, "life")));
    assert!(m.contains("`bar * mean + x(<a>) + y(<b>) + z(<column>) + space()` as a bar"), "{m}");

    // A text that refuses its transform is not also told what to label.
    let m = said(&on("continent", "life")
        .layer(layer(Mark::Text, &[Transform::Contour]).encode(Channel::Label, "region")));
    assert!(m.contains("has no reading of `contour`") && !m.contains("`label(level)`"), "{m}");

    // A tally over two categories says to take the second off its axis.
    let m = said(&on("continent", "region").layer(layer(Mark::Bar, &[Transform::Count])));
    assert!(m.contains("leave `y(region)` out: `color(region)` colors each group"), "{m}");
    assert!(draws(&PlotSpec::new().data("t").x("continent")
        .layer(layer(Mark::Bar, &[Transform::Count]).encode(Channel::Color, "region"))));
}

/// **A pile or a dodge that nothing splits is offered a column of the table that
/// splits it and draws** (ruled 2026-12-19). The refusal named `color(<category>)`,
/// and the column the reader filled in could be refused in turn: the slot's own,
/// or one whose groups repeat at a position. A column another layer splits by comes
/// first, then the one with the fewest values; a position's column is passed over;
/// a column whose groups repeat is offered with the sum they need; a table with
/// no column that draws is told to drop the modifier; and without the tables the
/// placeholder stays. Every sentence offered draws.
#[test]
fn a_pile_with_no_groups_names_a_column_that_draws() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut d = HashMap::new();
    // One row for each shop and side; `tag` names each row.
    d.insert("p".to_string(), DataFrame::new()
        .with_str("shop", s(&["A", "A", "B", "B"]))
        .with_str("side", s(&["L", "R", "L", "R"]))
        .with_str("tag", s(&["t1", "t2", "t3", "t4"]))
        .with_float("n", vec![1.0, 2.0, 3.0, 4.0]));
    // Two rows for each shop and side.
    d.insert("q".to_string(), DataFrame::new()
        .with_str("shop", s(&["A", "A", "A", "A", "B", "B", "B", "B"]))
        .with_str("side", s(&["L", "L", "R", "R", "L", "L", "R", "R"]))
        .with_float("n", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]));
    d.insert("r".to_string(), DataFrame::new()
        .with_float("at", vec![1.0, 2.0, 3.0])
        .with_float("n", vec![4.0, 5.0, 6.0]));
    let said = |spec: &PlotSpec, d: &HashMap<String, DataFrame>| check(spec, d).into_iter()
        .filter(|m| m.is_fatal()).map(|m| m.message).collect::<Vec<_>>().join(" ");
    let on = |t: &str, x: &str| PlotSpec::new().data(t).x(x).y("n");
    let bar = |ts: &[Transform]| ts.iter().fold(Layer::new(Mark::Bar), |l, t| l.transform(t.clone()));

    // The fewest values first: `side`, not `tag`.
    let m = said(&on("p", "shop").layer(bar(&[Transform::Stack])), &d);
    assert!(m.contains("Add `color(side)` (or `group(side)`) so there are groups to stack.")
        && !m.contains("tag") && !m.contains("<category>"), "{m}");
    let m = said(&on("p", "shop").layer(bar(&[Transform::Dodge])), &d);
    assert!(m.contains("Add `color(side)`, `pattern(side)`, or `group(side)` so there are \
        groups to dodge."), "{m}");
    for (ch, t) in [(Channel::Color, Transform::Stack), (Channel::Group, Transform::Stack),
                    (Channel::Pattern, Transform::Dodge)] {
        assert_eq!(said(&on("p", "shop").layer(bar(&[t]).encode(ch, "side")), &d), "");
    }
    // The slot's own column is passed over.
    let m = said(&on("p", "side").layer(bar(&[Transform::Stack])), &d);
    assert!(m.contains("`color(shop)`") && !m.contains("color(side)"), "{m}");
    // A column another layer splits by comes first, though it has more values.
    let labels = Layer::new(Mark::Text).transform(Transform::Stack).encode(Channel::Label, "n");
    let m = said(&on("p", "shop").layer(bar(&[Transform::Stack]).encode(Channel::Color, "tag"))
        .layer(labels.clone()), &d);
    assert!(m.contains("`text * stack` has no groups to pile up")
        && m.contains("Add `color(tag)` (or `group(tag)`)"), "{m}");
    assert_eq!(said(&on("p", "shop").layer(bar(&[Transform::Stack]).encode(Channel::Color, "tag"))
        .layer(labels.encode(Channel::Group, "tag")), &d), "");
    // Groups that repeat at a position are offered the sum they need.
    let m = said(&on("q", "shop").layer(bar(&[Transform::Stack])), &d);
    assert!(m.contains("Add `color(side)` (or `group(side)`) so there are groups to stack. \
        Each `side` has several rows at a position, so add them up first: `bar * sum * stack`."),
        "{m}");
    assert_eq!(said(&on("q", "shop")
        .layer(bar(&[Transform::Sum, Transform::Stack]).encode(Channel::Color, "side")), &d), "");
    // A table with no column of categories is told to drop the modifier.
    let m = said(&on("r", "at").layer(bar(&[Transform::Stack])), &d);
    assert!(m.contains("No categorical column in the table splits it into groups that \
        pile, so drop `* stack`."), "{m}");
    assert_eq!(said(&on("r", "at").layer(bar(&[])), &d), "");
    let m = said(&on("r", "at").layer(bar(&[Transform::Dodge])), &d);
    assert!(m.contains("No categorical column in the table splits it into groups that \
        draw side by side, so drop `* dodge`."), "{m}");
    // Without the tables there is nothing to try, and the placeholder stays.
    let m = check(&on("p", "shop").layer(bar(&[Transform::Stack])), &HashMap::new())
        .into_iter().map(|m| m.message).collect::<Vec<_>>().join(" ");
    assert!(m.contains("Add `color(<category>)` (or `group(<category>)`)"), "{m}");
}

/// **A refused `card()` elsewhere in the sentence does not sink an offer** (ruled
/// 2026-12-20). A `bar * sum * dodge` with nothing to split it, beside a `card()`
/// the summed bars cannot show, was told that no column splits the rows and to drop
/// `* dodge`: every trial of a split kept the card and was refused for it. The
/// offer now names the split, and the card's own refusal still follows.
#[test]
fn a_second_refusal_does_not_sink_an_offer() {
    let spec = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Dodge))
        .card(&["region"]);
    let d = check(&spec, &data());
    let all = msgs(&d).join(" ");
    assert!(all.contains("Add `color(region)`"), "{all}");
    assert!(!all.contains("No categorical column in the table splits it"), "{all}");
    assert!(all.contains("this plot shows no card"), "{all}");
    // One refusal alone reads as before: the split is offered, and it draws.
    let alone = PlotSpec::new().data("t").x("continent").y("life")
        .layer(Layer::new(Mark::Bar).transform(Transform::Sum).transform(Transform::Dodge));
    assert!(msgs(&check(&alone, &data())).join(" ").contains("Add `color(region)`"));
}

/// **A refused `brush()`, `play()` label or `card()` does not change another
/// refusal's offer** (ruled 2026-12-20, from the 0.6.7 test round). Each trial
/// kept the reader's word, so a `brush()` the trial's line took no more than the
/// reader's path did dropped the `y()` from `line * mean + y(<column>)`, and a
/// `card()` the offered `bar * sum * stack` could not show turned a pile's offer
/// into a false "drop `* stack`".
#[test]
fn an_interaction_word_does_not_change_another_refusals_offer() {
    // Two frames of `w`, each holding both positions of `k`, so `play(w)` alone
    // leaves the offered line drawable; only its `decimals` is refused.
    let tables = HashMap::from([("p".to_string(), DataFrame::new()
        .with_str("k", ["a", "a", "a", "a", "b", "b", "b", "b"].map(String::from).to_vec())
        .with_str("g", ["p", "p", "q", "q", "p", "p", "q", "q"].map(String::from).to_vec())
        .with_str("s", ["m", "f", "m", "f", "m", "f", "m", "f"].map(String::from).to_vec())
        .with_float("w", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
        .with_float("v", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]))]);
    let offer = "Use `line * mean + y(<column>)`";
    let path = || PlotSpec::new().data("p").x("k")
        .layer(Layer::new(Mark::Path).transform(Transform::Mean));
    let alone = msgs(&check(&path(), &tables)).join(" ");
    assert!(alone.contains(offer), "{alone}");
    let brushed = msgs(&check(&path().brush(crate::ir::BrushDef::new("v").at(1.0, 2.0)), &tables)).join(" ");
    assert!(brushed.contains(offer), "{brushed}");
    let mut played = path();
    played.channels.insert(Channel::Play, ChannelDef { decimals: Some(1), ..ChannelDef::field("w") });
    let played = msgs(&check(&played, &tables)).join(" ");
    assert!(played.contains(offer), "{played}");
    assert!(played.contains("decimals = 1)` is valid grammar"), "{played}");
    // A channel written for the whole plot is copied onto the mark before the
    // offer's trial is built; the trial is checked as written, with it once.
    let mut colored = path();
    colored.channels.insert(Channel::Color, ChannelDef::field("g"));
    let colored = msgs(&check(&colored, &tables)).join(" ");
    assert!(colored.contains(offer), "{colored}");

    // A pile with no groups, whose offer sums the rows and splits them: a `card()`
    // the summed bars cannot show leaves the offer as it is.
    let pile = || PlotSpec::new().data("p").x("k").y("v")
        .layer(Layer::new(Mark::Bar).transform(Transform::Stack));
    let bare = msgs(&check(&pile(), &tables)).join(" ");
    assert!(bare.contains("Add `color("), "{bare}");
    let carded = msgs(&check(&pile().card(&["s"]), &tables)).join(" ");
    assert!(carded.contains("Add `color("), "{carded}");
    assert!(!carded.contains("No categorical column in the table splits it"), "{carded}");
    // The pile's own `card()` is taken, and the offered summed bars show none, so
    // the reader is told to leave it out of the offered sentence.
    assert!(carded.contains("the sentence offered above shows no card, so leave `card(s)` out"),
        "{carded}");
    assert!(!bare.contains("the sentence offered above"), "{bare}");
    // The same for the counted cells offered for a swarm over two categories.
    let swarm = PlotSpec::new().data("p").x("k").y("g")
        .layer(Layer::new(Mark::Point).transform(Transform::Dodge));
    let plain = msgs(&check(&swarm, &tables)).join(" ");
    assert!(plain.contains("`zone * count` colors it by how many rows it holds."), "{plain}");
    let carded = msgs(&check(&swarm.clone().card(&["s"]), &tables)).join(" ");
    assert!(carded.contains("it shows no card, so leave `card(s)` out of it."), "{carded}");
    assert_eq!(carded.matches("`card(s)`").count(), 1, "said once: {carded}");
    // And what colored a dot has no place on a cell that shows its count, written on the
    // mark or for the whole plot (ruled 2026-12-24).
    let mut colored = swarm.clone();
    colored.layers[0].encodings.insert(Channel::Color, ChannelDef::field("k"));
    let mut whole = swarm.clone();
    whole.channels.insert(Channel::Color, ChannelDef::field("k"));
    for spec in [&colored, &whole] {
        let said = msgs(&check(spec, &tables)).join(" ");
        assert!(said.contains("a cell shows the count and nothing else, so leave `color(k)` out of it."),
            "{said}");
    }
    let both = msgs(&check(&colored.card(&["s"]), &tables)).join(" ");
    assert!(both.contains("so leave `color(k)` and `card(s)` out of it."), "{both}");
    assert_eq!(both.matches("`card(s)`").count(), 1, "said once: {both}");
}

/// **A fit with too few rows does not take the `y()` out of a path's offer** (ruled
/// 2026-12-24, from the 0.6.8 test round). `path * smooth + x(year)` over a table with two
/// years gets two messages, that a line draws a statistic and that two years show no
/// curve, and the second sank the trial of the first's offer.
#[test]
fn a_path_offer_keeps_its_y_beside_a_fit_with_too_few_rows() {
    let tables = HashMap::from([
        ("two".to_string(), DataFrame::new()
            .with_float("year", vec![1952.0, 1952.0, 2007.0, 2007.0])
            .with_float("life", vec![40.0, 50.0, 60.0, 70.0])),
        ("moments".to_string(), DataFrame::new()
            .with_float("year", vec![1.0, 2.0, 1.0, 2.0])
            .with_float("life", vec![40.0, 50.0, 60.0, 70.0])
            .with_float("second", vec![1.0, 1.0, 2.0, 2.0])),
    ]);
    for fit in [Transform::Smooth, Transform::SmoothBand, Transform::Straight, Transform::StraightBand] {
        let name = transform_name(&fit);
        for table in ["two", "moments"] {
            let mut spec = PlotSpec::new().data(table).x("year")
                .layer(Layer::new(Mark::Path).transform(fit.clone()));
            if table == "moments" {
                spec.channels.insert(Channel::Play, ChannelDef::field("second"));
            }
            let said = msgs(&check(&spec, &tables)).join(" ");
            assert!(said.contains(&format!("Use `line * {name} + y(<column>)`")), "{table}, {name}: {said}");
        }
    }
    // With its `y()` written, the offer is the chain alone.
    let spec = PlotSpec::new().data("two").x("year").y("life")
        .layer(Layer::new(Mark::Path).transform(Transform::Smooth));
    let said = msgs(&check(&spec, &tables)).join(" ");
    assert!(said.contains("Use `line * smooth`, which"), "{said}");
}

/// **A `box` is named once in the cube's height message** (found by the offer
/// sweep, 2026-12-20). The `box` a box mark carries was printed as a transform,
/// so `point + box * count` in the cube was told that `box * count * box` draws
/// counts on `z`, a sentence nobody can write.
#[test]
fn a_box_is_named_once_beside_a_point_with_no_height() {
    let spec = PlotSpec::new().data("t").x("gdp").y("life").coord(cube())
        .layer(Layer::new(Mark::Point))
        .layer(Layer::new(Mark::Box).transform(Transform::Count));
    let all = msgs(&check(&spec, &data())).join(" ");
    assert!(all.contains("`box * count` draws counts on `z`"), "{all}");
    assert!(!all.contains("box * count * box"), "{all}");
}

/// **A `line` is offered only where a series of it holds two positions** (ruled
/// 2026-12-21, from the 0.6.7 test round). The drawing refuses a stroke whose every
/// series holds one, after the check has passed it, so `path * mean + x(continent) +
/// color(continent)` was offered a `line * mean` that drew nothing. Each offer below
/// is put where the reader's layer stood, and draws.
#[test]
fn a_path_statistic_is_not_offered_a_line_that_joins_nothing() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let d = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("k", s(&["a", "a", "a", "a", "b", "b", "b", "b"]))
        .with_str("g", s(&["p", "p", "q", "q", "p", "p", "q", "q"]))
        .with_float("w", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
        .with_float("v", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]))]);
    let plot = |y: bool| {
        let p = PlotSpec::new().data("t").x("k");
        if y { p.y("v") } else { p }
    };
    let said = |spec: &PlotSpec, needle: &str| {
        let m = check(spec, &d);
        assert!(m.iter().any(|x| x.is_fatal() && x.message.contains(needle)),
            "expected `{needle}`: {:?}", msgs(&m));
    };
    let draws = |spec: &PlotSpec| {
        let m = check(spec, &d);
        assert!(!m.iter().any(Diagnostic::is_fatal) && !draws_no_series(&resolve_scopes(spec), &d),
            "expected to draw: {:?}", msgs(&m));
    };
    let mean = |m: Mark| Layer::new(m).transform(Transform::Mean);
    // The split written for the whole plot and after the mark, with and without `y`.
    let mut whole = plot(false).layer(mean(Mark::Path));
    whole.channels.insert(Channel::Color, ChannelDef::field("k"));
    said(&whole, "Split by `color(k)`, each `line` would then hold one position and draw nothing, \
                  so use `point * mean + y(<column>)`");
    said(&plot(true).layer(mean(Mark::Path).encode(Channel::Color, "k")), "so use `point * mean`,");
    draws(&plot(true).layer(mean(Mark::Point).encode(Channel::Color, "k")));
    // A point beside it keeps the plot from being empty, and the line is still one
    // that joins nothing.
    said(&plot(true).layer(Layer::new(Mark::Point))
        .layer(mean(Mark::Path).encode(Channel::Color, "k")), "so use `point * mean`,");
    // A pair of ends is drawn alone by an `interval`.
    said(&plot(true).layer(Layer::new(Mark::Path).transform(Transform::Range)
        .encode(Channel::Color, "k")), "so use `interval * range`,");
    draws(&plot(true).layer(Layer::new(Mark::Interval).transform(Transform::Range)
        .encode(Channel::Color, "k")));
    // A point takes no `pattern`, so there the split is what goes.
    said(&plot(true).layer(mean(Mark::Path).encode(Channel::Pattern, "k")),
        "so use `line * mean` and leave out `pattern(k)`.");
    draws(&plot(true).layer(mean(Mark::Line)));
    // A split whose series cross both slots leaves the line as it was offered.
    said(&plot(true).layer(mean(Mark::Path).encode(Channel::Color, "g")),
        "Use `line * mean`, which sorts by `x`");
    draws(&plot(true).layer(mean(Mark::Line).encode(Channel::Color, "g")));
}

/// **A `play()` or a facet takes the count away only where the count draws
/// nothing** (ruled 2026-12-21, from the 0.6.7 test round). Any split did, so
/// `line * mean + x(continent) + play(year)` lost `line * count`, which draws a line
/// in every frame.
#[test]
fn a_played_or_faceted_line_is_offered_the_count_where_it_draws() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    // Each `w` and each `g` holds both slots of `k`; each `m` holds one.
    let d = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("k", s(&["a", "a", "a", "a", "b", "b", "b", "b"]))
        .with_str("g", s(&["p", "p", "q", "q", "p", "p", "q", "q"]))
        .with_float("w", vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0])
        .with_float("m", vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0]))]);
    let said = |spec: &PlotSpec| msgs(&check(spec, &d)).join(" / ");
    for mark in [Mark::Line, Mark::Step, Mark::Area] {
        let name = mark_name(&mark);
        let layer = || Layer::new(mark.clone()).transform(Transform::Mean);
        let count = format!("write `{name} * count`.");
        let on = |l: Layer| PlotSpec::new().data("t").x("k").layer(l);
        assert!(said(&on(layer())).contains(&count), "{name}");
        assert!(said(&on(layer().encode(Channel::Play, "w"))).contains(&count), "{name}, played");
        assert!(said(&on(layer().encode(Channel::Color, "g"))).contains(&count), "{name}, split");
        assert!(said(&on(layer()).facet_col("g")).contains(&count), "{name}, faceted");
        // One slot to a frame: the count draws nothing, and the message says why.
        // A step outlines the one slot (ruled 2026-12-21), so its count draws there.
        let m = said(&on(layer().encode(Channel::Play, "m")));
        if mark == Mark::Step {
            assert!(m.contains(&count), "{name}, one slot to a frame: {m}");
            continue;
        }
        assert!(!m.contains("count the rows") && m.contains(&format!(
            "Split by `play(m)`, each `{name}` would then hold one position")), "{name}: {m}");
    }
}

/// **A fit in the cube is offered a summary that draws under the reader's split**
/// (ruled 2026-12-21, from the 0.6.7 test round). `bar * bin * mean` beside a
/// whole-plot `color()` stands the groups' bars inside one another in each cell and
/// is refused, so the bars are offered side by side.
#[test]
fn a_cube_fit_under_a_split_is_offered_bars_that_draw() {
    let d = grouped_scatter();
    let cube = |l: Layer, split: Option<&str>| {
        let mut p = PlotSpec::new().data("t").x("x").y("y").z("h")
            .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
            .layer(Layer::new(Mark::Point)).layer(l);
        if let Some(c) = split {
            p.channels.insert(Channel::Color, ChannelDef::field(c));
        }
        p
    };
    let fit = |m: Mark| Layer::new(m).transform(Transform::Straight);
    let bars = || Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Mean);
    let said = |spec: &PlotSpec| msgs(&check(spec, &d)).join(" / ");
    // No split, and a measured color, which splits nothing: the bars as they were.
    for split in [None, Some("h")] {
        assert!(said(&cube(fit(Mark::Bar), split)).contains("read them: `bar * bin * mean + x(<a>)"));
        assert!(!check(&cube(bars(), split), &d).iter().any(Diagnostic::is_fatal));
    }
    let m = said(&cube(fit(Mark::Bar), Some("g")));
    assert!(m.contains("read them: `bar * bin * mean * dodge(along = \"x\") + x(<a>)")
        && m.contains("space()`, with the groups side by side."), "{m}");
    assert!(check(&cube(bars(), Some("g")), &d).iter().any(Diagnostic::is_fatal));
    let offered = check(&cube(bars().transform(Transform::Dodge).dodge_along("x"), Some("g")), &d);
    assert!(!offered.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&offered));
    // The two messages that send a bar on numbers to `bin` keep the split as well.
    let numbers = |t: Transform, split: Option<&str>| {
        let mut p = PlotSpec::new().data("t").x("x").y("y").coord(CoordSpace::Space(crate::ir::SpaceView::default()));
        if t == Transform::Mean { p = p.z("h"); }
        if let Some(c) = split { p.channels.insert(Channel::Color, ChannelDef::field(c)); }
        said(&p.layer(Layer::new(Mark::Bar).transform(t)))
    };
    for (t, plain, split) in [
        (Transform::Mean, "`bar * bin * mean + x(<a>)", "`bar * bin * mean * dodge(along = \"x\") + x(<a>)"),
        (Transform::Count, "`bar * bin` counts", "`bar * bin * dodge(along = \"x\")` counts"),
    ] {
        let m = numbers(t.clone(), None);
        assert!(m.contains(plain) && !m.contains("side by side"), "{m}");
        let m = numbers(t, Some("g"));
        assert!(m.contains(split) && m.contains(", with the groups side by side."), "{m}");
    }
    let mut counted = PlotSpec::new().data("t").x("x").y("y").coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Bar).transform(Transform::Bin).transform(Transform::Dodge).dodge_along("x"));
    counted.channels.insert(Channel::Color, ChannelDef::field("g"));
    assert!(!check(&counted, &d).iter().any(Diagnostic::is_fatal), "{:?}", msgs(&check(&counted, &d)));
    // A point draws a group's dot in its cell, beside or over another's.
    let m = said(&cube(fit(Mark::Point), Some("g")));
    assert!(m.contains("read them: `point * bin * mean + x(<a>)"), "{m}");
}

/// A scatter of forty rows in two groups, every `x` and `y` its own.
fn grouped_scatter() -> HashMap<String, DataFrame> {
    let n = 40;
    HashMap::from([("t".to_string(), DataFrame::new()
        .with_float("x", (0..n).map(|i| ((i * 37) % 101) as f64 + 0.5).collect())
        .with_float("y", (0..n).map(|i| ((i * 53) % 97) as f64 + 0.25).collect())
        .with_float("h", (0..n).map(|i| ((i * 29) % 89) as f64 + 1.0).collect())
        .with_str("g", (0..n).map(|i| if i % 2 == 0 { "p" } else { "q" }.to_string()).collect()))])
}

/// **A floor offered beside a whole-plot `color()` is one that draws** (ruled
/// 2026-12-21, from the 0.6.7 test round). A colored floor paints its own
/// measurement, so a category written for the plot has nowhere to go on it: the
/// floor's message names `color(density)`, and the contour's offer is tried with the
/// levels it is written with.
#[test]
fn a_floor_offer_draws_beside_a_whole_plot_color() {
    let d = grouped_scatter();
    let cube = |l: Layer| {
        let mut p = PlotSpec::new().data("t").x("x").y("y").z("h")
            .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
            .layer(Layer::new(Mark::Point)).layer(l);
        p.channels.insert(Channel::Color, ChannelDef::field("g"));
        p
    };
    let sheet = cube(Layer::new(Mark::Surface).transform(Transform::Contour).transform(Transform::Floor));
    let m = msgs(&check(&sheet, &d)).join(" / ");
    assert!(m.contains("`zone * density(levels = 6) * floor` estimates a field"), "{m}");
    assert!(m.contains("`zone * density * floor + color(density)`, or `zone * bin * floor + color(count)`"), "{m}");
    let zone = |t: Transform| Layer::new(Mark::Zone).transform(t).transform(Transform::Floor);
    let mut bands = zone(Transform::Density);
    bands.density = Some(crate::ir::DensitySpec { levels: Some(6), ..Default::default() });
    for offered in [bands, zone(Transform::Density).encode(Channel::Color, "density"),
                    zone(Transform::Bin).encode(Channel::Color, "count")] {
        let r = check(&cube(offered), &d);
        assert!(!r.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&r));
    }
}

/// **The share offered in place of a density over categories draws with the
/// reader's other bindings** (ruled 2026-12-21). `bar * proportion` was offered to a
/// `text` with its `label` and to a `point` with its `shape`, which a bar has no
/// feature for, so the offer was refused.
#[test]
fn a_density_over_categories_is_offered_a_share_that_draws() {
    let d = data();
    let plot = |m: Mark, t: Transform, extra: &[(Channel, &str)]| {
        let l = extra.iter().fold(Layer::new(m).transform(t), |l, (ch, f)| l.encode(ch.clone(), *f));
        PlotSpec::new().data("t").x("region").layer(l)
    };
    let said = |m: Mark, extra: &[(Channel, &str)]| msgs(&check(&plot(m, Transform::Density, extra), &d)).join(" / ");
    let draws = |m: Mark, extra: &[(Channel, &str)]| {
        let r = check(&plot(m, Transform::Proportion, extra), &d);
        assert!(!r.iter().any(Diagnostic::is_fatal), "{:?}", msgs(&r));
    };
    assert!(said(Mark::Line, &[]).contains("that is `bar * proportion`."));
    draws(Mark::Bar, &[]);
    assert!(said(Mark::Text, &[(Channel::Label, "region")])
        .contains("that is `text * proportion`, with `label(proportion)` to print each share."));
    draws(Mark::Text, &[(Channel::Label, "proportion")]);
    assert!(said(Mark::Point, &[(Channel::Shape, "region")]).contains("that is `point * proportion`."));
    draws(Mark::Point, &[(Channel::Shape, "region")]);
}

/// **A chain offered on the reader's own `line` says when it would draw nothing**
/// (ruled 2026-12-21, found by the offer sweep once it wrote a color for the whole
/// plot). `line * count + x(k) + y(v)` is told to use `line * mean`, a category under
/// `bin` to use `line * count`, and a share of a total `line * sum * proportion`;
/// split by the slot's own column, each series of those holds one position. And a
/// `text` counted in the cube is offered a bar with its groups side by side.
#[test]
fn a_chain_offered_on_the_readers_line_says_when_it_joins_nothing() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let d = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("k", s(&["a", "a", "a", "a", "b", "b", "b", "b"]))
        .with_str("g", s(&["p", "p", "q", "q", "p", "p", "q", "q"]))
        .with_float("v", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]))]);
    let said = |t: Transform, y: bool, split: &str| {
        let mut p = PlotSpec::new().data("t").x("k").layer(Layer::new(Mark::Line).transform(t));
        if y { p = p.y("v"); }
        p.channels.insert(Channel::Color, ChannelDef::field(split));
        msgs(&check(&p, &d)).join(" / ")
    };
    for (t, y, offer, instead) in [
        (Transform::Count, true, "such as `line * mean`.", "use `point * mean`,"),
        (Transform::Proportion, true, "`line * sum * proportion` adds it up first.", "use `point * sum * proportion`,"),
        (Transform::Bin, false, "that does it: `line * count`.", "use `point * count`,"),
    ] {
        let m = said(t.clone(), y, "k");
        assert!(m.contains(offer) && m.contains("Split by `color(k)`, each `line` would then hold one position")
            && m.contains(instead), "{t:?}: {m}");
        // A split that crosses the slots leaves the offer as it was.
        let m = said(t.clone(), y, "g");
        assert!(m.contains(offer) && !m.contains("Split by"), "{t:?}: {m}");
    }
    let d = grouped_scatter();
    let mut text = PlotSpec::new().data("t").x("x").y("y").z("h")
        .coord(CoordSpace::Space(crate::ir::SpaceView::default()))
        .layer(Layer::new(Mark::Text).transform(Transform::Bin).encode(Channel::Label, "g"));
    assert!(msgs(&check(&text, &d)).join(" ").contains("`bar * bin + x(<a>) + y(<b>) + space()` as a bar."));
    text.channels.insert(Channel::Color, ChannelDef::field("g"));
    assert!(msgs(&check(&text, &d)).join(" ").contains(
        "`bar * bin * dodge(along = \"x\") + x(<a>) + y(<b>) + space()` as a bar, with the groups side by side."));
}

/// **`theme(ratio = "units")` is refused where the axes share no unit** (ruled
/// 2026-12-22): a category, a date beside a number, one log axis, a power scale, an
/// empty axis, a freed axis, a layout, and every space but the plane. A bare `z`
/// draws the cube with no `space()` written, and is answered as the cube.
#[test]
fn equal_units_are_refused_where_the_axes_share_no_unit() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let d = HashMap::from([("t".to_string(), DataFrame::new()
        .with_str("k", s(&["a", "b", "c"]))
        .with_float("x", vec![1.0, 2.0, 3.0])
        .with_float("y", vec![2.0, 4.0, 3.0])
        .with_float("w", vec![2.0, 4.0, 3.0])
        .with_time("day", vec![0.0, 86_400.0, 172_800.0], crate::time::TimeUnit::Day)
        .with_time("end", vec![86_400.0, 172_800.0, 259_200.0], crate::time::TimeUnit::Day))]);
    let on = |mark: Mark, x: Option<&str>, y: Option<&str>| {
        let mut p = PlotSpec::new().data("t").layer(Layer::new(mark));
        if let Some(x) = x { p = p.x(x); }
        if let Some(y) = y { p = p.y(y); }
        p.theme.ratio = Some(crate::ir::Ratio::Named("units".into()));
        p
    };
    let refused = |p: &PlotSpec, words: &str| {
        let out = check(p, &d);
        assert!(out.iter().any(|m| m.kind == DiagnosticKind::Illegal && m.message.contains(words)),
                "{words}: {:?}", msgs(&out));
    };
    let clean = |p: &PlotSpec, what: &str| {
        let out = check(p, &d);
        assert!(!out.iter().any(|m| m.is_fatal()), "{what}: {:?}", msgs(&out));
    };
    let point = |x: &str, y: &str| on(Mark::Point, Some(x), Some(y));
    clean(&point("x", "y"), "numbers");
    clean(&point("day", "end"), "dates");
    let mut hist = on(Mark::Bar, Some("x"), None);
    hist.layers[0].transforms.push(Transform::Bin);
    clean(&hist, "a histogram's counts are numbers");

    refused(&point("k", "y"), "`x(k)` holds categories, which have no unit");
    refused(&point("x", "k"), "`y(k)` holds categories, which have no unit");
    refused(&point("day", "y"), "here `x` measures time and `y` numbers");
    refused(&point("x", "day"), "here `x` measures numbers and `y` time");
    let mut pile = on(Mark::Bar, None, None);
    pile.layers[0].transforms.push(Transform::Count);
    refused(&pile, "nothing is measured on `x` here");

    // A pair of bounds is what its axis measures: dates on `x`, or dates on `y`.
    let mut upright = on(Mark::Zone, Some("day"), None);
    upright.layers[0] = Layer::new(Mark::Zone).bounds("x", "y");
    refused(&upright, "here `x` measures time and `y` numbers");
    let mut lying = on(Mark::Zone, None, Some("day"));
    lying.layers[0] = Layer::new(Mark::Zone).bounds("x", "y");
    refused(&lying, "here `x` measures numbers and `y` time");

    let scaled = |ch: Channel, scale: ScaleType| {
        let mut p = point("x", "y");
        (if ch == Channel::X { &mut p.x } else { &mut p.y }).as_mut().unwrap().scale = Some(scale);
        p
    };
    refused(&scaled(Channel::X, ScaleType::Log), "only `x` is on a log scale");
    refused(&scaled(Channel::Y, ScaleType::Log), "only `y` is on a log scale");
    let mut root = scaled(Channel::Y, ScaleType::Power);
    root.y.as_mut().unwrap().exponent = Some(0.5);
    refused(&root, "on the power scale of `y`");
    refused(&scaled(Channel::X, ScaleType::Category), "holds categories");

    let mut freed = point("x", "y").facet_col("k");
    clean(&freed, "a facet shares its ranges");
    freed.y.as_mut().unwrap().free = true;
    refused(&freed, "`y(free = )` gives each panel a range of its own");

    refused(&point("x", "y").z("w"), "in the cube both are the floor's sides");
    let mut rose = on(Mark::Bar, Some("k"), Some("y"));
    rose.coord = CoordSpace::Polar(crate::ir::PolarView { start: 0.0 });
    refused(&rose, "in `polar()` one is an angle and the other a radius");

    let mut word = point("x", "y");
    word.theme.ratio = Some(crate::ir::Ratio::Named("equal".into()));
    refused(&word, "`theme(ratio = \"equal\")` is not a shape a panel can have");
    let mut both = point("x", "y");
    (both.theme.panel_width, both.theme.panel_height) = (Some(300.0), Some(200.0));
    refused(&both, "Keep two of the three");
}

/// `levels` and `at` cut a scale into classes, so they belong on a `color`, a `size` or
/// an `opacity` that measures (ruled 2026-12-23). Everywhere else there is no range to
/// cut, or it is an axis.
#[test]
fn classes_belong_on_a_channel_that_measures() {
    let found = |spec: &PlotSpec| -> Vec<Diagnostic> { check(spec, &data()).into_iter().filter(|d| d.is_fatal()).collect() };
    let point = |channel: Channel, def: ChannelDef| PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).encode_def(channel, def));
    let gdp = || ChannelDef::field("gdp");
    for (word, def) in [("levels", gdp().with_levels(3)), ("at", gdp().with_cuts(&[2.0]))] {
        assert!(found(&point(Channel::Color, def.clone())).is_empty(), "{word}: {:?}", found(&point(Channel::Color, def.clone())));
        for channel in [Channel::Size, Channel::Opacity] {
            let d = found(&point(channel.clone(), def.clone()));
            assert!(d.is_empty(), "{word}: {d:?}");
            // Text there is refused for being text, and said once.
            let mut text = def.clone();
            text.field = "region".into();
            let d = found(&point(channel.clone(), text));
            assert!(d.len() == 1 && d[0].message.contains("needs a continuous (numeric) column"), "{word}: {d:?}");
        }
        for on_y in [false, true] {
            let mut s = PlotSpec::new().data("t").x("gdp").y("life").layer(Layer::new(Mark::Point));
            if on_y { s.y = Some(def.clone()) } else { s.x = Some(def.clone()) }
            assert!(found(&s).iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains("there is nothing to cut into classes") && d.message.contains("`bar * bin`")), "{:?}", found(&s));
        }
        for channel in [Channel::Shape, Channel::Group, Channel::Label] {
            let mut def = def.clone();
            def.field = "region".into();
            assert!(found(&point(channel.clone(), def)).iter()
                .any(|d| d.message.contains("no range along it to cut into classes")), "{word} {channel:?}");
        }
        let mut text = def.clone();
        text.field = "region".into();
        let d = found(&point(Channel::Color, text));
        assert!(d.len() == 1 && d[0].message.contains("each category already has a color"), "{d:?}");
    }

    let said = |def: ChannelDef, words: &str| {
        let d = found(&point(Channel::Color, def));
        assert!(d.len() == 1 && d[0].message.contains(words), "{words}: {d:?}");
    };
    said(gdp().with_levels(3).with_cuts(&[2.0]), "takes `levels` or `at`, not both");
    said(gdp().with_levels(0), "asks for no class");
    said(gdp().with_levels(1), "asks for one class");
    said(gdp().with_levels(27), "a legend shows at most 26");
    said(gdp().with_cuts(&[]), "names no value");
    said(gdp().with_cuts(&[2.0, 1.5, 2.0]), "names 2 twice");
    said(gdp().with_cuts(&(0..26).map(f64::from).collect::<Vec<_>>()), "into 27 classes");
    said(gdp().with_cuts(&[0.0, 2.0]).with_scale(ScaleType::Log), "a logarithm is undefined at zero");
    said(gdp().with_cuts(&[0.5, 2.0]).with_limits(Some(0.5), Some(9.0)), "the class below that cut can hold no value");
    said(gdp().with_cuts(&[2.0, 9.0]).with_limits(Some(0.5), Some(9.0)), "the class above that cut can hold no value");
    // Each channel names what it cuts.
    for (channel, many, own) in [(Channel::Size, "sizes", "a size of its own"), (Channel::Opacity, "opacities", "an opacity of its own")] {
        let said = |def: ChannelDef, words: &str| {
            let d = found(&point(channel.clone(), def));
            assert!(d.len() == 1 && d[0].message.contains(words) && !d[0].message.contains("color"), "{words}: {d:?}");
        };
        said(gdp().with_levels(1), own);
        said(gdp().with_levels(27), own);
        said(gdp().with_levels(3).with_cuts(&[2.0]), &format!("cut the {many} at"));
        said(gdp().with_cuts(&[]), &format!("cut the {many} at"));
        said(gdp().with_cuts(&[2.0, 2.0]), &format!("The {many} are cut once"));
        said(gdp().with_cuts(&[0.5, 2.0]).with_limits(Some(0.5), None), &format!("cuts the {many} at 0.5"));
    }
    // A cut past the data is allowed: the same classes can then be used on two plots.
    assert!(found(&point(Channel::Color, gdp().with_cuts(&[2.0, 900.0]))).is_empty());

    // One legend, one set of classes, in whatever order the cuts are written.
    let two = |a: ChannelDef, b: ChannelDef| found(&PlotSpec::new().data("t").x("gdp").y("life")
        .layer(Layer::new(Mark::Point).encode_def(Channel::Color, a))
        .layer(Layer::new(Mark::Line).encode_def(Channel::Color, b)));
    assert!(two(gdp().with_levels(3), gdp()).iter().any(|d| d.message.contains("the same `levels`")));
    assert!(two(gdp().with_cuts(&[1.5, 2.0]), gdp().with_cuts(&[2.0])).iter().any(|d| d.message.contains("the same `at`")));
    assert!(two(gdp().with_cuts(&[1.5, 2.0]), gdp().with_cuts(&[2.0, 1.5])).is_empty());
}
