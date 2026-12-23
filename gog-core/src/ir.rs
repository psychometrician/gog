/// Grammar of Graphics — Intermediate Representation
///
/// These typed, serializable structs are the single source of truth for
/// what a plot *is*. Language front-ends (R, Python, Julia) build a value
/// of `PlotSpec` and hand it to a renderer.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Custom deserializer: accepts {} (normal Rust output) or [] (jsonlite output
// for empty R lists) for HashMap<Channel, ChannelDef>.
// ---------------------------------------------------------------------------

fn deserialize_encodings<'de, D>(
    deserializer: D,
) -> Result<HashMap<Channel, ChannelDef>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::{MapAccess, SeqAccess, Visitor};
    use std::fmt;

    struct MapOrEmpty;

    impl<'de> Visitor<'de> for MapOrEmpty {
        type Value = HashMap<Channel, ChannelDef>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "a channel-encoding map or empty array")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut access: M) -> Result<Self::Value, M::Error> {
            let mut map = HashMap::new();
            while let Some((k, v)) = access.next_entry()? {
                map.insert(k, v);
            }
            Ok(map)
        }

        fn visit_seq<S: SeqAccess<'de>>(self, _: S) -> Result<Self::Value, S::Error> {
            Ok(HashMap::new()) // [] from R → empty map
        }
    }

    deserializer.deserialize_any(MapOrEmpty)
}

// ---------------------------------------------------------------------------
// Marks — the "consonants": visible geometric forms
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Point,
    Line,
    Area,
    Bar,
    /// A line that holds each value until it changes, then jumps — a staircase.
    /// The `line` family's sibling: same channels, right-angle interpolation
    /// instead of straight. Drawn as the histogram silhouette under `bin`
    /// (`step * bin`), and as a hold-until-change step otherwise (a CDF, a
    /// survival curve, a rate that steps on the day it changed).
    Step,
    /// A mark that spans *from* a low value *to* a high one at each x — the
    /// error-bar / range whisker. Unlike `bar` (baseline→value), an interval
    /// floats between two extents, so it needs a range-producing transform to
    /// supply them: its minimum syllable is `interval * range` (spec §6). The
    /// extents are transform-synthesized, never new channels — the decision that
    /// keeps `ymin`/`ymax` out of the kernel.
    Interval,
    /// The box-and-whisker glyph — the answer to "how is this distributed, per
    /// group?" (spec §6). Draws the five-number summary at each x: a box from the
    /// lower quartile to the upper, a line at the median, and whiskers out to the
    /// minimum and maximum. Wilkinson's *schema*.
    ///
    /// Unlike `interval` (pure geometry — it spans whatever a range transform
    /// hands it), `box` carries its summary *intrinsically*: a five-number summary
    /// drawn as anything but a box is not a thing, so the statistic is constitutive
    /// of the mark, not an orthogonal transform the user composes (Laws 1–2). Its
    /// minimum syllable is therefore `box + x + y` — no `* range` — and the core
    /// injects [`Transform::Box`] onto the layer (`legality::resolve_scopes`); a
    /// user-typed `box * <transform>` is refused with direction.
    Box,
    /// A filled band spanning *from* a low boundary *to* a high one across a
    /// continuous x — the confidence/spread band. Geometrically it is [`Area`]
    /// (one filled region, no stroke, `opacity` a setting, `color` splits it into
    /// regions), but where an area fills from the data down to a baseline at 0, a
    /// ribbon fills between *two* data-driven boundaries. Those two boundaries are
    /// the low/high pair a range transform synthesizes — the same pair [`Interval`]
    /// spans — so a ribbon **requires** a range transform (`ribbon * range`,
    /// `ribbon * confidence`), refused with direction without one, exactly as
    /// `interval` is. The area geometry is why x is continuous (a band has no
    /// "between" to fill across categories); the interval machinery is why the
    /// extents ride transform-synthesized rows and never new channels.
    Ribbon,
    Text,
    /// A stroke through the rows **in the data's own order** — [`Line`]'s twin,
    /// parting from it on one question: which order the vertices are visited in.
    /// A `line` sorts by `x`, because it draws a *function* (one `y` per `x`,
    /// read along a domain); a `path` visits row 1, then row 2, and may double
    /// back, cross itself, or return where it started. That makes its two axes
    /// the *same* kind of thing — two positions, neither a domain — so its row
    /// is `point`'s, not `line`'s (spec §6's role test).
    ///
    /// Two consequences the mark is built on. **It takes no transform:** every
    /// value statistic replaces the rows with one summary per key, and the row
    /// order a path *is* does not survive that, so `path * mean` is refused with
    /// direction toward `line`. And **it is the mark an arrow can be drawn on**,
    /// because only a path has a direction to point in — `line` throws direction
    /// away when it sorts (`style(arrow = "end"|"start"|"both")`).
    Path,
    /// A mark placed by **one** position, whose other extent the panel supplies —
    /// the reference line at a threshold, and the rug tick at each observation.
    /// Wilkinson's `form.line()` annotation guide, built as a mark because gog
    /// draws data, and its position is a *column* like every other (§18).
    ///
    /// It is one mark rather than the three ggplot2 spells (`vline`/`hline`/
    /// `abline`), because a vertical and a horizontal reference line differ only
    /// in which axis carries the position — read off the bindings, exactly as
    /// `slot_orient` reads a bar's orientation, which is also why there is no
    /// `flip` atom (§6). And it is one mark rather than two (`rule` + `rug`),
    /// because a rug tick is the same geometry reaching a shorter way:
    /// `style(reach = "edge")`, a parameter, not a second mark.
    ///
    /// Needing only one position makes it **Law 7's second relaxation**, and it
    /// clears the same bar the pie's did (spec §4): stated once
    /// (`legality::rule_axis`), relational, and identical in every space — in
    /// `polar` a rule on the angular axis is a spoke and one on the radial axis
    /// is a ring, because *spanning the other axis whole* is what it always
    /// meant.
    Rule,
    /// A filled **rectangle** in data space — the highlighted area. [`Rule`]'s
    /// sibling one dimension up: where a rule takes one *position* from the data
    /// and spans the other axis, a zone takes a *pair* on an axis and spans the
    /// other, and given pairs on both it is a box.
    ///
    /// That "spans the other" is the whole reason it exists as a mark. A
    /// rectangle bounded on *both* axes already draws today — `ribbon *
    /// bounds(lo, hi)` over a two-row table — but a ribbon is bounded by its data,
    /// so it stops at the numbers given and cannot be padded outward without
    /// widening the axis itself, which changes the plot in order to decorate it.
    ///
    /// Its sides ride `bounds` rather than four new channels, on the ruling that
    /// kept `ymin`/`ymax` out of the kernel (spec §6): `bounds(lower, upper)` is
    /// the measure pair every band mark already reads, and `start`/`end` the
    /// domain pair only a rectangle has. **One row is one rectangle**, so one
    /// table draws several — `rule`'s payoff for taking a column rather than a
    /// number, inherited whole.
    ///
    /// It is also the mark a **heatmap cell** will be, which is why it is not a
    /// second bar-like mark (§3's standing objection): a bar's identity is a
    /// length from a baseline, and a heatmap cell measures nothing by length —
    /// its measure is `color` and its extent is its slot on each axis. So a 2-D
    /// `bin` feeds this mark rather than needing one of its own.
    Zone,
    Surface,
    /// The stroke whose two endpoints the layout supplies — one row is one edge
    /// of a graph (Wilkinson ch. 8's `edge`, his networks superclass). It parts
    /// from every existing stroke on where its ends come from: a `path` chains
    /// *consecutive* rows, an `interval` stands in one slot and spans one axis,
    /// a `line` is functional on `x`, and this mark reads two computed points
    /// per row. No new channels ride it — the ruling that kept `ymin`/`ymax`
    /// out of the kernel holds: the endpoints are `layout`-synthesized columns,
    /// never bindings. Its minimum syllable is `edge * layout(from, to)` inside
    /// `network()`, and like `surface` its flat cell is empty: a stroke whose
    /// ends mean nothing on data axes has nowhere to stand outside the space
    /// that abolishes them (spec §15, the network entry).
    Edge,
}

// ---------------------------------------------------------------------------
// Channels — the "vowels": dimensions that animate a mark
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    X,
    Y,
    Z,
    Color,
    Size,
    Shape,
    /// The **texture** a mark's paint carries, mapped from a category — `shape`'s
    /// twin one geometry class over. Realized per geometry (spec §4/§5): on the
    /// fills (`bar`/`box`/`area`/`ribbon`) each category draws as a hatch
    /// (`solid`/`hatch`/`crosshatch`/`grid`/`dots`); on the path strokes
    /// (`line`/`step`/`interval`) as a dash (`solid`/`dashed`/`dotted`). Discrete
    /// like `shape` — there is no distance for a scale to run along — and, like
    /// `color`, it splits a mark into one series per category. `point`/`text`
    /// refuse it (a point's form is `shape`, a string's its content). The settable
    /// counterpart is `style(pattern = )`.
    Pattern,
    Opacity,
    Group,
    /// The string a `text` mark draws — its *content*, supplied by a column
    /// (`label(name)`) the way `x`/`y` supply its position. A content channel,
    /// distinct in kind from `shape`: `shape` selects one glyph from a closed set
    /// of five, whereas a label *is* the datum itself — unbounded, one per row.
    /// `text`'s minimum syllable (§7) requires it; other marks refuse it, so a
    /// labeled scatter is the superposition `point + text`. The first channel
    /// added since `group`.
    Label,
    Play,
}

// ---------------------------------------------------------------------------
// Scales — auto-selected from column type, overridable
// ---------------------------------------------------------------------------

/// The ticks a binding states ([`ChannelDef::ticks`]): places on a measured axis, or
/// the names of the categories to label. The wire holds one list, and which of the two
/// it is follows from what the list holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ticks {
    At(Vec<f64>),
    Names(Vec<String>),
}

/// What becomes of a value outside a channel's `limits` ([`ChannelDef::outside`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outside {
    /// Left out, and counted aloud: what saying nothing does.
    Drop,
    /// Painted as the end it passed.
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScaleType {
    Linear,
    Log,
    /// `x(n, scale = "power", exponent = 0.5)`: each value placed at its power,
    /// the square root at 0.5. Its one parameter, `exponent`, rides beside it as
    /// `base` rides beside `Log`.
    Power,
    Time,
    Category,
}

// ---------------------------------------------------------------------------
// Coordinate space — flat (2-D), space (3-D), polar, globe, map
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoordSpace {
    Flat,
    /// 3-D. Carries its own viewing angle — a *view parameter of the space*, not
    /// a channel or an atom of its own (spec §15). `{"space":{turn,tilt}}` on the
    /// wire; a bare `"space"` is not a legal form because the angle is part of the
    /// space, so R always sends the object.
    Space(SpaceView),
    /// The plane bent into a circle: `x` becomes the angle, `y` the radius
    /// (Wilkinson §9.1.6 — the first dimension is the domain and takes θ). Carries
    /// where the circle starts, the way `Space` carries its viewing angle;
    /// `{"polar":{"start":0}}` on the wire, and a bare `"polar"` is not a legal
    /// form for the same reason a bare `"space"` is not.
    Polar(PolarView),
    /// The sphere itself, viewed — a statistical distribution measured in
    /// geographic coordinates, where `Map` is that sphere flattened (spec §15).
    /// `x` is longitude and `y` is latitude, both in degrees, and the marks
    /// stand on the sphere's surface; the far hemisphere is culled and counted,
    /// never silently dropped. Carries the point the view faces, in `space`'s
    /// own words; `{"globe":{"turn":0,"tilt":0}}` on the wire, and a bare
    /// `"globe"` is not a legal form for the same reason a bare `"space"` is
    /// not: the view is part of the space.
    Globe(GlobeView),
    /// The sphere flattened onto the page — cartography (spec §15). Carries what
    /// the flattening is asked to preserve, the way `Space` carries its viewing
    /// angle; `{"map":{"preserve":"area"}}` on the wire, and a bare `"map"` is not
    /// a legal form for the same reason a bare `"space"` is not.
    ///
    /// **The cheapest of the four spaces**, and the reason is worth keeping: this
    /// one is an ordinary coordinate transform. Longitude and latitude go in,
    /// projected positions come out, and everything after that is the flat
    /// renderer unchanged. `Polar` bends the normalized plane and `Space`
    /// projects a cube, so both have to be understood by the code that draws;
    /// no mark learns anything about this one (`render/geo.rs`).
    Map(MapView),
    /// The panel packed with nested regions: every row's measure becomes an
    /// **area**, and the areas partition the panel (spec §15). Wilkinson's ch. 13
    /// §13.3.4, "Mapping Nested Space to Euclidean" — the same section family as
    /// the sphere mapping that `Globe`/`Map` will be.
    ///
    /// **The one space that is not a map of the plane**, and the difference shows
    /// up right here in the type: `Space` and `Polar` carry a *view* — an angle you
    /// could turn the same picture through — because there is a picture underneath
    /// to view from somewhere. A packing has no underneath. There is no camera and
    /// no origin, and the two directions are not axes, so `Nest` is a unit variant
    /// and the wire form is the bare string `"nest"` — the only such form left,
    /// now that `Globe` carries its view the way `Space`, `Polar` and `Map` carry
    /// theirs. If a knob ever arrives it will be about the *packing* (which
    /// rectangle-fitting rule), never about where the reader stands.
    Nest,
    /// The graph-theoretic space (Wilkinson ch. 13): positions come from a
    /// `layout`, not from the data, and mean nothing as quantities — they can
    /// be reflected without changing what the graph says, and distance between
    /// unlinked nodes reads as nothing. So this is `Nest`'s twin, the second
    /// space that is not a map of the plane: no axes, no ticks, nothing to
    /// draw them for (spec §15, the network entry).
    ///
    /// **`network()` is flat, and the network cube is written `space()`**
    /// (decided 2026-11-12, reversing the 2026-08-17 ruling that a stated angle
    /// here states the cube). `{"network":{}}` on the wire; an angle in it is
    /// refused toward `space()` with the same angles. Inside the engine the cube
    /// is still this space with both angles set: `legality::network_in_space`
    /// rewrites a `space()` that a `layout` feeds into that form before any check
    /// or drawing reads it. A bare `"network"` string is not a legal form, for
    /// the reason a bare `"space"` is not.
    Network(NetworkView),
}

impl Default for CoordSpace {
    fn default() -> Self {
        CoordSpace::Flat
    }
}

/// The angle a 3-D scene is viewed from — `space` needs one the way `polar`
/// needs a start angle (spec §15). Two degrees, plainly named: `turn` swings the
/// scene around its upright axis (which side you view it from), and `tilt` lifts
/// the eye above the floor (how steeply you look down). The default is a
/// three-quarter view that shows all three axes at once; `space(turn =, tilt =)`
/// overrides it. `CoordSpace` cannot derive `Eq`/`Hash` once this rides on it —
/// nothing needs it to (it is matched, never keyed or compared).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceView {
    #[serde(default = "default_turn")]
    pub turn: f64,
    #[serde(default = "default_tilt")]
    pub tilt: f64,
}

fn default_turn() -> f64 {
    30.0
}
fn default_tilt() -> f64 {
    25.0
}

impl Default for SpaceView {
    fn default() -> Self {
        Self { turn: default_turn(), tilt: default_tilt() }
    }
}

/// Where a polar plot's circle begins — the one view parameter of `polar`, the
/// counterpart to `space`'s two angles (spec §15). Degrees clockwise from the top,
/// so `0` starts the first category at twelve o'clock and `90` at three. The
/// travel is clockwise because that is the direction a pie is cut and a compass
/// is read; the mathematician's counter-clockwise-from-east is the convention
/// this deliberately does not inherit (spec §9).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolarView {
    #[serde(default)]
    pub start: f64,
}

impl Default for PolarView {
    fn default() -> Self {
        Self { start: 0.0 }
    }
}

/// The point on the earth a globe faces — the view parameter of `globe`, in
/// `space`'s own two words (spec §15, Law 3). `turn` is the longitude faced and
/// `tilt` the latitude, so `globe(turn = 178, tilt = -18)` puts Fiji at the
/// center of the disk. A bearing wraps and an elevation does not, exactly as on
/// the cube: `turn` folds into one lap in the renderer, `tilt` is refused
/// outside -90 to 90 (`legality::check_globe`).
///
/// The default faces (0, 0) — the equator on the prime meridian — because the
/// sphere's own origin is the one view that favors nothing; `globe(turn =,
/// tilt =)` overrides it, and in the browser a drag rewrites the same two
/// numbers per frame, as the cube's drag does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobeView {
    #[serde(default)]
    pub turn: f64,
    #[serde(default)]
    pub tilt: f64,
}

impl Default for GlobeView {
    fn default() -> Self {
        Self { turn: 0.0, tilt: 0.0 }
    }
}

/// Whether a network is flat or a cube, read off whether a view was stated —
/// the ruling `CoordSpace::Network` records. `Option` rather than a default
/// angle, because the absence *is* the flat form: a 2-D network has no turn for
/// a number to describe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<f64>,
}

impl NetworkView {
    /// The cube form: both angles set, which only `legality::network_in_space`
    /// does now. Written on `network()` itself, an angle is refused.
    pub fn cube(&self) -> bool {
        self.turn.is_some() || self.tilt.is_some()
    }

    /// The view, each unset angle taking `space()`'s own default.
    pub fn view(&self) -> SpaceView {
        SpaceView {
            turn: self.turn.unwrap_or_else(default_turn),
            tilt: self.tilt.unwrap_or_else(default_tilt),
        }
    }
}

/// What a flattened sphere is asked to get right — the one view parameter of
/// `map` (spec §15).
///
/// A sphere cannot be laid flat without giving something up, and Tissot's theorem
/// says which: **area and angle cannot both survive**. So this names the choice a
/// reader actually makes rather than the cartographer whose name the formula
/// carries, which is also what lets the parameter exist at all. A family behind
/// one knob is refused when its members are different things wearing one name
/// (`smooth(method = "lm" | "loess")`, §18) and allowed when each member is one
/// orthogonal meaning (`scale = "log"`, §10). "Preserves area" and "preserves
/// angle" are the second kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Preserve {
    /// Equal-area — every region gets ink in proportion to its true size.
    ///
    /// The default, because a **choropleth is read by area**: a reader compares
    /// how much ink a region has, so a projection that inflates Greenland tells
    /// them something false about the number inside it.
    #[default]
    Area,
    /// Conformal — every small shape keeps its true form, and area is what pays.
    ///
    /// Kept because Law 8 never forbids the ugly-but-legal. A choropleth drawn
    /// this way is a bad plot and a legal sentence, so it earns an **Assumption**
    /// rather than a refusal.
    Angle,
}

/// The one view parameter of `map`, carried the way `space` carries its angles
/// and `polar` its start (spec §15). `{"map":{"preserve":"area"}}` on the wire,
/// and a bare `"map"` is **not** a legal form, for the same reason a bare
/// `"space"` is not: the choice is part of the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct MapView {
    #[serde(default)]
    pub preserve: Preserve,
}

// ---------------------------------------------------------------------------
// Transforms — derived chart types ("add-a-stroke" derivations)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transform {
    Bin,
    Smooth,
    /// The **least-squares line** of `y` against `x`, `smooth`'s sibling (spec §5,
    /// named 2026-10-16). One straight fit per group where `smooth` fits locally,
    /// evaluated on `smooth`'s grid of points, so everything that draws or refuses
    /// a `smooth` draws or refuses a `straight` the same way. Refused on a log `y`
    /// axis, where a fit measured in the data's own units would draw as a curve.
    Straight,
    Count,
    Density,
    /// The **level sets of a measured field** (spec §5, ruled 2026-12-10): the lines
    /// where a column the table holds on a grid crosses round values, as a map's
    /// contour lines cross 100 m, 120 m and 140 m.
    ///
    /// `density`'s two-dimensional reading traces the level sets of a field it
    /// *estimates* from where the rows are crowded; `contour` traces the field the
    /// rows *carry*, read from the channel the plot measures with: `z` in a cube,
    /// `color` in a plane. The mark draws the levels exactly as it draws a
    /// density's: `path` strokes them, `zone` fills the bands between them, and
    /// `surface` terraces them. The rows must sit on a grid, as a `surface`'s do,
    /// and a missing crossing leaves a line open there.
    ///
    /// Parameters ride on the layer as [`ContourSpec`]; with none the levels fall at
    /// about [`DEFAULT_LEVELS`] round numbers inside the measure's range.
    Contour,
    /// The **p-th quantile** of `y` per group — the seventh member of the
    /// aggregation family, and the one addition to it that *derives* rather than
    /// enumerates: one knob with one orthogonal meaning, where `variance` and
    /// `skewness` would each have been another name (§5).
    ///
    /// `p` is **required**, carried on the layer as [`QuantileSpec`]. The only
    /// defensible default would be 0.5, and that is `median`.
    ///
    /// **It overlaps three atoms, and the overlap warns rather than refuses.**
    /// `quantile(0.5)` is `median`, `quantile(0)` is `min`, `quantile(1)` is
    /// `max`. At those three points the plot draws and an Assumption names the
    /// plain atom, which is §12's standing rule: a contradiction refuses, a
    /// proven redundancy warns. Refusing would break a generated sweep over
    /// deciles at 0.5, and silence would leave two spellings for one result with
    /// nothing in the grammar noticing.
    Quantile,
    Sum,
    Mean,
    Median,
    Max,
    Min,
    Proportion,
    /// The **running total** of the layer's measure, along the axis it is measured
    /// against (spec §5, ruled 2026-10-11). `sum` adds a category's rows into one
    /// number; this adds each position to the ones before it, so it keeps every
    /// position and reads the axis's order, which no statistic does. That is why it
    /// runs in [`crate::transform::apply`] after the groups recombine, beside
    /// `proportion` and `stack`, rather than as one more reduction.
    ///
    /// It measures nothing itself. It adds up what the layer already measures: the
    /// column the measure axis names, on raw rows, or what a statistic before it
    /// made (`count`, `bin`, `sum`, …). The total is written to the column
    /// `cumulative` and drawn from there, while the measure's own column keeps each
    /// row's value, so `label(count)` prints a bin's count and `label(cumulative)`
    /// the total so far. Every mark draws the total as any measure: a bar or an
    /// area from zero, a line, step or point at the value.
    ///
    /// Each `color`/`group` split runs its own total. `cumulative(share = true)`
    /// divides each total by its group's last, so every curve ends at 1, which
    /// [`CumulativeSpec`] carries.
    ///
    /// **It draws a waterfall when the sentence says so** (2026-11-06):
    /// `cumulative(start_from = "previous")` draws each row from the total before it
    /// to the total after it, so a bar's length is its own step. Unset, every mark
    /// draws the total as before, so `bar * bin * cumulative` is still the
    /// cumulative histogram: one chain never draws two quantities (Law 2), because
    /// the second reading is asked for out loud (Law 5). It also writes
    /// `direction`, each row an increase or a decrease, for `color()`.
    Cumulative,
    /// Per-group **quantile band**, emitted as a *low, high* pair — the first
    /// transform to synthesize two output columns instead of one. Read by the
    /// `interval` mark (`interval * range`). A reading transform: it needs `y()`.
    ///
    /// The two ends are quantile probabilities carried on the layer as
    /// [`RangeSpec`], defaulting to 0 and 1, which are the minimum and the
    /// maximum. So bare `range` is the extremes as it always was, and
    /// `range(0.25, 0.75)` is the interquartile band — the same numbers `box`
    /// draws, from the same type-7 quantile, handed out as a pair a sentence can
    /// compose instead of welded into one mark.
    Range,
    /// Per-group confidence interval of the mean — a *(low, high)* pair plus a
    /// `center` (the mean), so `interval * confidence` draws a whisker with a
    /// center dot (a pointrange). Uses the t-interval, mean ± t·se; the level
    /// (0.95 default) rides on the layer as [`ConfidenceSpec`]. Reading: needs `y()`.
    Confidence,
    /// **`smooth`'s pair form**, as `confidence` is `mean`'s: the LOESS fit's
    /// confidence band, a *(low, high)* pair plus a `center` (the fit itself) at each
    /// of `smooth`'s evaluation points, so `ribbon * smooth_band + line * smooth` is
    /// the trend with its band, the center on `smooth`'s own line to the bit. The
    /// level (0.95 default) rides on the layer as a [`ConfidenceSpec`] of its own,
    /// `Layer::smooth_band`. Named with its underscore on the wire (Law 3), where
    /// the rest are one word.
    #[serde(rename = "smooth_band")]
    SmoothBand,
    /// **`straight`'s pair form**, as `smooth_band` is `smooth`'s: the interval of
    /// the fitted line's mean, ŷ ± t·s·√(1/n + (x − x̄)²/Sxx), a *(low, high)* pair
    /// plus a `center` (the line itself) at each of `straight`'s points. The level
    /// (0.95 default) rides on the layer as a [`ConfidenceSpec`] of its own,
    /// `Layer::straight_band`.
    #[serde(rename = "straight_band")]
    StraightBand,
    /// Per-group **spread band**, mean ± k·sd, emitted as a *(low, high)* pair
    /// plus a `center` (the mean) — [`Transform::Confidence`]'s shape exactly, so
    /// the span marks need no new reading. The multiplier (1 by default) rides on
    /// the layer as [`DeviationSpec`]. Reading: needs `y()`.
    ///
    /// **It is not redundant against either neighbor, and the two reasons
    /// differ.** Against `confidence`: one describes the spread of the data, the
    /// other makes an inference about the mean, and drawing them as the same
    /// whisker is the error `interval`'s chapter exists to name. Against
    /// `range(0.25, 0.75)`: a quantile band is rank-based and this is
    /// moment-based, so on skewed data they disagree, which is the whole reason
    /// to have both (Law 1's non-redundant clause, §5).
    ///
    /// Its sample standard deviation is the n−1 one, so a group of one has no
    /// spread to draw and collapses to a point, as `confidence` does.
    Deviation,
    /// Per-group **standard-error band**, mean ± k·s/√n, emitted as a *(low,
    /// high)* pair plus a `center` (the mean): [`Transform::Deviation`]'s shape and
    /// its multiplier (1 by default, on the layer as a [`DeviationSpec`] of its
    /// own, `Layer::standard_error`). Reading: needs `y()`.
    ///
    /// **Built 2026-12-21, reversing the ruling that a standard error has no
    /// transform** (spec, the interval entry). That ruling sent it to `bounds` as a
    /// number a model computes; for an experiment's replicates it is computed from
    /// the rows at plot time, the most common error bar in experimental biology and
    /// ggplot2's own default summary. Against `confidence`: the same standard error,
    /// without Student's t, so it is narrower and makes no claim about coverage.
    /// Against `deviation`: the spread of the mean, not of the data. Named with its
    /// underscore on the wire (Law 3), as `smooth_band` is.
    #[serde(rename = "standard_error")]
    StandardError,
    /// The five-number summary per group — minimum, lower quartile, median, upper
    /// quartile, maximum — read by the [`Mark::Box`] mark. Like `range` it emits
    /// the two *extents* (min, max) as a low/high pair of rows in the y column, so
    /// they ride the ordinary axis-domain machinery; the three interior values
    /// travel as `lower`/`middle`/`upper` columns (the way `confidence` carries
    /// `center`). Reading: needs `y()`.
    ///
    /// It has **no user-facing atom** — the `box` mark injects it (see
    /// [`Mark::Box`]). A statistic that draws as exactly one mark is constitutive
    /// of that mark, not an orthogonal transform to compose, so it is never typed.
    Box,
    /// A **reshaping** transform, not a statistic — it *computes nothing*. Where
    /// `range`/`confidence` reduce raw `y` into a low/high pair, `bounds` takes two
    /// columns you already computed (`bounds(lower, upper)`) and emits them as that
    /// same pair of rows, so the span marks (`interval`, `ribbon`) draw a
    /// pre-computed band or error bar with no new plumbing. This is the answer for
    /// the common case a summary transform cannot serve: a confidence band whose
    /// bounds come from a model's SE, a psychometric CSEM, or a bootstrap — computed
    /// upstream, never from replicates in the plot. It synthesizes `y` (like `count`
    /// — the user binds no `y()`; the two named columns *are* the extents), and its
    /// column names ride on the layer as [`BoundsSpec`]. Legal on `interval`/`ribbon`
    /// (refused elsewhere); the pre-computed counterpart to `range`.
    Bounds,
    /// A **collision modifier**, not a statistic — the first *offset* (spec §5).
    /// Where a `color`/`group` split stacks several marks at one shared position,
    /// `dodge` sets them side by side within that position's slot: `G` groups tile
    /// the bar-thickness, each drawn at `1/G` of it. It synthesizes **no rows**
    /// (`transform::apply` treats it as identity) — the offset lives in the
    /// renderer, which reads it off the split field. Legal on the width-bearing
    /// marks whose geometry it subdivides — `bar`, `box`, `interval` — and refused
    /// with direction elsewhere (`point` → `jitter`, `line`/`area` → `stack`), the
    /// division §5 sets out. Takes no parameter: the width is derived from the slot.
    Dodge,
    /// A **collision modifier**, `dodge`'s sibling — the offset for marks that
    /// *sum* (spec §5). Where a `color`/`group` split draws several marks at one
    /// shared position, `stack` piles them along the **measure** axis: each group
    /// sits on the cumulative height of the groups below it. Legal on the marks
    /// whose geometry accumulates — `bar`, `area` — and refused with direction
    /// elsewhere (`point` → `jitter`, `line`/`step` → `area`, `box`/`interval` →
    /// `dodge`). No parameter.
    ///
    /// It diverges from `dodge` in *where* the offset lives, and the divergence is
    /// principled. `dodge` offsets along the *position* axis, which maps a category
    /// to a pixel slot that exists only at render time — so `dodge` synthesizes no
    /// rows and does its work in the renderer. `stack` offsets along the *measure*
    /// axis, and that offset **changes the scale domain** (the tallest stack, not
    /// the tallest single value, sets the axis top). So `stack` is a real
    /// data-space rewrite: it runs in `transform::apply` after the groups recombine
    /// — it is inherently *cross-group* (group *b*'s baseline is group *a*'s height
    /// at the same position), so unlike every statistic it cannot run *within* a
    /// group — rewriting the measure column to each element's cumulative **top** and
    /// emitting a `stack_base` column with its cumulative **bottom**. The measure
    /// axis then extends to the stacked total with no scale special-casing, and the
    /// `bar`/`area` writers read `stack_base` for each element's foot. First group
    /// in category order sits at the bottom.
    Stack,
    /// A **collision modifier**, the third and last offset (spec §5) — the one for
    /// the mark with *no width* to subdivide and no *measure* to pile: `point`.
    /// Where many points share a categorical position (a strip plot), they land on
    /// one line and heavy overlap hides the density; `jitter` spreads them apart.
    ///
    /// It offsets **only along a categorical position axis, never along an axis that
    /// carries a measured value** — in `point * jitter + x(cat) + y(val)` it nudges
    /// `x` (the category, which has no magnitude, so its pixel position means
    /// nothing exact) and leaves `y` untouched (the measurement, which it must not
    /// falsify). This is a deliberate divergence from ggplot2, whose `geom_jitter`
    /// moves both axes and can misread a value. With both axes continuous there is
    /// no band to spread within and nothing jitter may honestly move, so it is
    /// refused toward `style(opacity = )` (`legality::check_jitter`).
    ///
    /// Like `dodge` it synthesizes **no rows** (`transform::apply` treats it as
    /// identity) and does its work in the renderer, bounded to the categorical slot
    /// — so, unlike `stack`, it never changes the scale domain: a jittered point
    /// stays inside its category's band and the axis still reads correctly. The
    /// spread is **deterministic** — a pure function of each row's identity and
    /// data, the way gradient ids hash their stops, never a clock or a global RNG —
    /// so one spec is always one picture. Legal on `point` alone; every other mark
    /// is refused toward the offset its geometry wants (`dodge` for the width marks).
    ///
    /// The spread is derived from the slot by default, but — unlike `dodge`, whose
    /// width is *determined* by the group count — the jitter amount is a free
    /// legibility choice with no single correct value, so it takes an optional knob:
    /// `jitter(amount)` scales the default band ([`JitterSpec`], on the layer like
    /// `bin`/`density`). This is the same reason `density`/`bin`/`smooth` are
    /// parameterized while `count`/`sum`/`dodge` are not: a free parameter earns a
    /// knob; a determined value does not.
    Jitter,
    /// A **collision modifier**, the fourth offset (spec §5) — the one for the mark
    /// whose glyph is a *word*: `text`. The other three resolve marks that landed on
    /// one position; this one resolves marks that landed on one another's **ink**. A
    /// label is as wide as its string, so two labels collide at positions their
    /// points do not, and no amount of moving the points fixes it.
    ///
    /// It is the **data-derived counterpart to the constant `style(nudge = )`**
    /// (§7). A nudge shifts every label the same way, so it clears a label off *its
    /// own* dot and leaves a crowded cloud overlapping itself unchanged; `repel`
    /// reads where the labels and the points actually sit and pushes each label a
    /// *different* way until they stop overlapping. The two compose: the nudge says
    /// which side a label prefers, and `repel` resolves what is left over.
    ///
    /// Like `dodge` and `jitter` it synthesizes **no rows** (`transform::apply`
    /// treats it as identity) and does its work in the renderer — but one stage
    /// later than they do, because ink is what it measures. It needs each label's
    /// pixel box, so it runs where the glyphs are written and the text metrics
    /// exist (`render::marks::text`).
    ///
    /// Three rules the offset keeps, each one a law already on the books:
    ///
    /// - **Deterministic** — `jitter`'s rule. Two labels at the identical position
    ///   have no direction to part along, and the one chosen is hashed from the row
    ///   and its data, never drawn from a clock or a global RNG. One spec is one
    ///   picture, however many times it is drawn.
    /// - **Nothing is dropped** (§12). Past some density there is no overlap-free
    ///   placement. Every label still draws — the panel is clamped against, so none
    ///   is pushed out of the picture — and the layer *reports* how many are still
    ///   touching. A reader who cannot see the count is told the count.
    /// - **A leader line.** A label pushed clear of its point needs a thin connector
    ///   back to it, or the pairing is lost. The modifier draws it; a second mark is
    ///   not required to say which word belongs to which dot.
    ///
    /// It takes **no parameter**, and the reason is the one that gave `jitter` a knob.
    /// A jitter's spread is a free legibility choice with no correct value, so it
    /// earns one; a label moves exactly as far as the overlap requires and no
    /// further, which is `dodge`'s *determined* width rather than a free band. The
    /// air left between two labels is derived from the font size, the way the nudge's
    /// distance is.
    Repel,
    /// Not a statistic and not a collision modifier: it lays the layer's marks on
    /// the cube's **floor**, its bottom face, the plane of `x` and `y` (spec
    /// §15, ruled 2026-12-10). `surface + path * density * floor` draws a sheet with
    /// its contour lines underneath, and `point + point * floor` a cloud with its
    /// shadow.
    ///
    /// Like the collision modifiers it *computes nothing* (`transform::apply` treats
    /// it as identity) and does its work in the renderer, which places every row of
    /// the layer at the bottom face of the unit cube.
    ///
    /// Four rules come with it, each from the ruling:
    ///
    /// - **The floor is a place, not a value.** It is the cube's bottom face, whatever
    ///   the `z` scale reads there (a reversed `z` does not move it), and a floor layer
    ///   adds nothing to the `z` range. A gap between a sheet and its floor is an axis
    ///   range the writer states, `z(h, limits = )`.
    /// - **It is explicit.** A layer with no height in a cube is still refused (the
    ///   2026-12-06 ruling): the floor is never what a missing `z` means.
    /// - **It is painted by the side the eye is on.** Every other mark is on one side
    ///   of the floor, so floor layers paint first when the view is from above
    ///   (`tilt >= 0`) and last from below, with no per-element occlusion needed.
    /// - **Only a mark that can lie flat takes it** (`point`, `path`, `text`, `zone`),
    ///   and only in a cube; everywhere else it is refused, never ignored.
    ///
    /// No parameter: the floor is one place.
    Floor,
    /// A whole apportioned among **nested parts** — one ring per level of a
    /// hierarchy, each arc as wide as its share. `zone * partition(a, b, c)` flat
    /// is the **icicle**; the same sentence `+ polar()` is the **sunburst**, and
    /// that one-atom difference is the whole of the derivation (Law 6), exactly as
    /// it is for a bar chart and a rose, or a stacked bar and a pie.
    ///
    /// **It is an extent description, which is why it is a transform** (spec §5).
    /// `zone` already reads four of them, and a partition publishes the *first*
    /// one's columns — a cell's four edges plus its center — computed from a tree
    /// instead of from a mesh. That is `bin`'s output shape verbatim, which is what
    /// lets one computation feed a rectangle and a label from the same layer, and
    /// it is why the coordinate space learns nothing: the sunburst needed no new
    /// polar reading, only these columns.
    ///
    /// **The hierarchy is *columns*, not an edge list.** `partition(group, item,
    /// detail)` names the levels outermost first, and each row of the table is a
    /// leaf whose path those columns spell. A `NULL` at a level ends that branch
    /// early, which is what gives a real hierarchy its ragged rim. The
    /// parent/child *edge list* (plotly's `parents=`) is deliberately not this
    /// atom's input: an arbitrary-depth tree from an edge table is the `link`
    /// family §19.1 declines, and a chart's popularity is not an argument for
    /// crossing that line by accident (spec §15, the treemap entry's scope
    /// boundary). Column-shaped nesting is the side of it that was always in scope.
    ///
    /// **The measure rides on `x`**, never inside the atom: `zone * partition(a, b)
    /// + x(amount)` apportions `amount`, on the precedent that `nest()` reads its
    /// measure from a bound position and `bar * bin + x(gdp)` consumes the bound
    /// column. Bind nothing and every leaf weighs 1, which is the tally
    /// `proportion` already does when nothing else measured. Composition then
    /// works without a knob: `* proportion` turns the axis into shares, where a
    /// `share =` parameter would have been the enumeration §5 refuses.
    ///
    /// **Values belong to the leaves.** An interior node carrying a number of its
    /// own is genuinely ambiguous — plotly spells the two readings
    /// `branchvalues="total"` and `"remainder"` — so it is refused with direction
    /// rather than guessed, which is Law 5 and the ruling `bin(30, width = 5)` set.
    Partition,
    /// `flow` — the flow diagram's layout: stacked node slots per stage and a
    /// band per path between adjacent stages. `ribbon * flow(class, sex,
    /// survived)` draws the bands, `zone * flow(...)` the node slots, and
    /// `text * flow(...) + label(name)` names each slot, all three reading one
    /// computation (spec §15, the flow entry).
    ///
    /// **The input is stage columns**, `partition`'s own shape: one row is one
    /// unit-group traversing every named stage, weighted by the bound `y` and
    /// tallied when nothing is bound there. That shape is a scope decision with
    /// three consequences: conservation holds by construction (every row passes
    /// through every stage), a cycle is unwritable (stages are ordered columns),
    /// and the source→target edge list stays where §19.1 put it — a future
    /// parameter on this atom if the network family's reopening admits it,
    /// never a second word.
    ///
    /// **The band is the row.** §18 refuses the funnel's sloped connectors
    /// because they assert a transition the data does not contain; a flow row
    /// *states* its transition, the band's thickness is the stated magnitude at
    /// both ends, and each end's interval sits on the measure axis by
    /// cumulative stacking. Same-looking ink, opposite verdicts, and the test
    /// between them is whether a row of the table states the flow.
    Flow,
    /// `layout` — the graph layout: node positions computed from an edge table,
    /// in the engine. `edge * layout(from, to)` draws the edges, `point *
    /// layout(...)` the nodes, `text * layout(...) + label(name)` their names,
    /// all inside `network()` (spec §15, the network entry — the deliberate
    /// reopening of the `link` family §19.1 declined).
    ///
    /// **The input is one edge table**: two categorical columns name each
    /// row's endpoints, and the nodes derive — identity from the endpoint
    /// union, `degree` by counting. **The computation is engine-side and
    /// deterministic by construction**, because the parity bar is byte-identical
    /// SVG across four bindings: a hash-seeded start, budgeted stress
    /// majorization on `repel`'s budget shape, and arithmetic restricted to
    /// `+ − × ÷ √` so the CLI and the browser engine agree to the bit.
    ///
    /// The positions land in the unit square — the unit cube when the space
    /// states a viewing angle — and mean nothing as quantities, which is why
    /// this transform requires the one space that draws no axes for them.
    Layout,
    /// `cluster` — hierarchical clustering of a categorical axis's levels.
    /// `path * cluster(amount, over = nutrient) + x(food)` draws the cluster
    /// tree: each leaf is a level of the bound position, each elbow joins the
    /// two closest profiles, and the unbound position carries the merge
    /// distance, synthesized and self-named the way a tally's axis is.
    /// `zone * cluster(over = nutrient)` is the other reading: the tile plot
    /// unchanged, with the leaf axis reordered to the tree's leaf order.
    ///
    /// **The input is columns** — a leaf axis, a value column, a profile
    /// column — and the tree is *computed* from them, which is what makes this
    /// a statistic in `bin`'s sense. A tree that arrives already built, as a
    /// parent/child edge list, is the network family's shape (`layout`), not
    /// this atom's.
    ///
    /// **The statistic is fixed**: Euclidean distance on each leaf's value
    /// vector as given, joined under average linkage, leaves oriented by the
    /// Gruvaeus-Wainer rule with every tie broken by original level index. No
    /// `linkage =` knob — the linkages produce different trees from one table,
    /// so a second one is a second statistic, the `smooth(method = )` ruling
    /// (§18). Average linkage joins at mean distances, so merge heights never
    /// decrease and no elbow draws below its children.
    Cluster,
}

/// Parameters for the `bin` transform, carried on the layer.
///
/// A count on the wire (`bins`, `levels`, `places`, `tick_count`, `wrap`), read so
/// that every whole number parses, however large.
///
/// A count was an `Option<usize>` read by serde's own rule, which takes only an
/// integer that fits. `1e20` arrives from Python and JavaScript as a number too
/// large for that, and from Julia and R as a float, and each failed as a JSON parse
/// error ("data did not match any variant of untagged enum Figure"), which says
/// nothing about the count. Read here instead, a whole number that does not fit
/// becomes `usize::MAX`, so the legality check sees a count past its ceiling and
/// refuses it in gog's words, naming the most it takes and the default. A negative
/// number or a fraction is still a parse error: no binding sends one.
pub(crate) mod count {
    use serde::de::{self, Deserializer, Unexpected, Visitor};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<usize>, D::Error> {
        struct Count;
        impl<'de> Visitor<'de> for Count {
            type Value = Option<usize>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a whole number of zero or more")
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> { Ok(None) }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> { Ok(None) }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                d.deserialize_any(self)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(Some(usize::try_from(v).unwrap_or(usize::MAX)))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                if v < 0 { return Err(E::invalid_value(Unexpected::Signed(v), &self)) }
                self.visit_u64(v as u64)
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
                if !(v.is_finite() && v >= 0.0 && v.fract() == 0.0) {
                    return Err(E::invalid_value(Unexpected::Float(v), &self))
                }
                // `as` saturates, so a whole number past `usize::MAX` becomes it.
                Ok(Some(v as usize))
            }
        }
        d.deserialize_option(Count)
    }

    /// The same reading for a count held in 32 bits (`decimals`): a whole number
    /// too large to hold becomes `u32::MAX`, past the check's ceiling of 10.
    pub fn deserialize_u32<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
        deserialize(d).map(|n| n.map(|n| u32::try_from(n).unwrap_or(u32::MAX)))
    }

    /// A count as a message writes it back. The largest value is what any number
    /// too large to hold was read as, so it is written as `…` rather than as a
    /// twenty-digit number the caller never typed.
    pub fn shown(n: usize) -> String {
        if n == usize::MAX { "…".to_string() } else { n.to_string() }
    }
}

/// The most bins `bin` cuts an axis into, from a count or from a width. Every bin
/// is kept while the plot is drawn, even an empty one, so the count is memory:
/// ten million bins took about 370 MB, and a billion would use up the computer's.
/// A million is far past any histogram a reader can see, and exists only so that
/// a typo cannot stop the engine.
pub const MAX_BINS: usize = 1_000_000;

/// The most levels `density(levels = )` cuts a field into. Each level is a set of
/// traced rings, so the file grows with the count: 2,000 levels of the iris field
/// drew 3.7 MB. A thousand is far past any contour plot a reader can tell apart.
pub const MAX_LEVELS: usize = 1_000;

/// A layer bins at most once, so these ride on the `Layer` rather than inside the
/// `Transform` enum — which keeps `Transform` a clean string-tagged "kind" and
/// avoids a struct variant (an `f64` width would cost the enum its `Eq`). All
/// `None` (the common case) means Sturges' rule chooses the count. `bins` and
/// `width` are mutually exclusive; the R binding refuses both, and the engine
/// prefers `bins` if both somehow arrive.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BinSpec {
    /// Number of bins, given explicitly (`bin(30)`).
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub bins: Option<usize>,
    /// Bin width in the data's own units (`bin(width = 5)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// How the plane is partitioned — `"rect"` (the default) or `"hex"`.
    ///
    /// A *mesh*, not a decoration: a different tiling puts different rows in
    /// different cells, so it changes the counts. That is why it rides on the
    /// transform rather than on the mark (spec §5's tiling ruling), and why it
    /// means nothing to a one-dimensional bin, where the cells are intervals and
    /// an interval has no shape. Validated against `legality::TILINGS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiling: Option<String>,
}

/// Parameters for the `density` transform, carried on the layer.
///
/// Mirrors [`BinSpec`]: a layer runs `density` at most once, so its knobs ride on
/// the `Layer` rather than inside the `Transform` enum, keeping `Transform` a
/// clean string-tagged "kind". All `None` (the common case) means Silverman's
/// rule chooses the bandwidth. `adjust` scales that automatic bandwidth
/// (`density(2)` → twice as smooth — the dimensionless everyday knob, like
/// `bin`'s count); `bandwidth` sets it absolutely in the data's units
/// (`density(bandwidth = 5)` — said out loud, like `bin`'s width). The two are
/// mutually exclusive; the R binding refuses both, and the engine prefers
/// `bandwidth` if both somehow arrive.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DensitySpec {
    /// Multiplier on the automatic bandwidth (`density(2)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjust: Option<f64>,
    /// Absolute bandwidth in the data's own units (`density(bandwidth = 5)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandwidth: Option<f64>,
    /// How many iso-lines the **two-dimensional** reading traces
    /// (`path * density(levels = 8)`). `None` → [`DEFAULT_LEVELS`].
    ///
    /// Exactly parallel to `bin`'s `tiling`, and refused the same way: it is
    /// meaningful only where the transform reads in two dimensions, and
    /// `legality::check_levels` refuses it on a one-dimensional `density` with
    /// direction — a curve is one line, and one line has no iso-lines to count.
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub levels: Option<usize>,
    /// What the width means from slot to slot in the **violin** reading
    /// (`density(compare = "count" | "shape")`). `None` → [`DEFAULT_COMPARE`].
    ///
    /// The third knob, and the third to be meaningful in exactly one reading —
    /// `bandwidth` belongs to the curve, `levels` to the field, `compare` to the
    /// slot, and `legality::check_density_params` refuses each in the readings it
    /// cannot mean. It exists because a per-slot density is **conditional**: every
    /// violin's estimate integrates to 1 on its own, so drawn naively the widths
    /// say nothing about how many rows each group has. `compare` is that question
    /// answered out loud rather than left to a default nobody stated (spec §5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<String>,
    /// How far each shape reaches from its slot's line, **in slots**, in the
    /// violin reading (`density(reach = 2.5)`). `None` → [`DEFAULT_REACH`].
    ///
    /// The fourth knob, and the fourth to belong to exactly one reading. Past 0.5
    /// a shape leaves its own slot and runs into its neighbor's, which is not an
    /// accident to be guarded against but the **ridgeline plot** being asked for:
    /// overlapping ridges are that chart's whole look, and refusing them would be
    /// Law 8's ugly-but-legal (`style(opacity = )` and drawing order already say
    /// what a reader needs to tell them apart).
    ///
    /// Measured from the slot's line to the shape's furthest point rather than as
    /// a total width, so the number means the same thing to both marks: a
    /// `ribbon` reaches it **each way** and an `area` **one way**, which keeps the
    /// half violin exactly half of the violin at any value.
    ///
    /// **Why it is a transform knob and not `style(reach = )`.** `reach` on a
    /// `rule` is the same question (*how far across the extent you do not measure
    /// on?*) and the word means the same thing here — but `mark_takes_setting` is
    /// keyed on (mark, setting) and cannot see a transform, so putting it there
    /// would make the book's generated settings table promise `reach` on every
    /// `ribbon`, including the four-fifths of them that are bands with no slot.
    /// A grid that over-promises is the failure the `◌` legend taught,
    /// and the slot is the transform's doing, so its knobs ride where `compare`
    /// already does and `check_density_params` refuses them together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<f64>,
    /// How many evenly spaced places the estimate is computed at
    /// (`density(places = 12)`). `None` takes the reading's own default: 256
    /// along a curve ([`DEFAULT_CURVE_PLACES`]), 128 along each violin
    /// ([`DEFAULT_SLOT_PLACES`]), and 64 along each axis of a field
    /// ([`DEFAULT_FIELD_PLACES`]), so a 64 × 64 grid.
    ///
    /// The one knob every reading takes, because every reading is a function
    /// sampled at places, and the question *how many* means the same thing in
    /// all three. What differs is the ceiling ([`places_limit`]): a field is
    /// sampled on a grid, so its count is squared, and the same number that
    /// costs a curve nothing costs a field a file size.
    ///
    /// **Named `places`, not `at` or `n`.** `at` already names a location in
    /// this grammar (`brush(at = )`), and a count read as a location is the
    /// confusion Law 5 exists to prevent; `n` is the statistician's shortcut
    /// for a count of rows, and this is not one.
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub places: Option<usize>,
    /// The ends of the domain the author stated on the axis the estimate spreads
    /// along (`x(gdp, limits = c(0, NA))`), in the units the estimate is made in.
    /// **Renderer state, never on the wire**: the renderer fills it in from the
    /// binding, as it fills in the shared bandwidth, so a sentence spells it once,
    /// on the axis. A stated end is a floor or a ceiling no row passes, and the
    /// estimate respects it by reflection rather than leaking mass past it.
    #[serde(skip)]
    pub support: (Option<f64>, Option<f64>),
}

/// How far a violin reaches from its slot line when `reach` is not given.
///
/// Four tenths of a slot, so two violins face to face fill four fifths of the
/// space between their categories and the remaining fifth is air — which is
/// exactly a categorical **bar**'s rule (`marks::bar_thickness_svg`), and for the
/// same reason: that gap is what says the categories are separate rather than a
/// divided continuum. One number quoted by the engine, the four bindings and the
/// book; see [`DensitySpec::reach`] for why it is measured one way.
pub const DEFAULT_REACH: f64 = 0.4;

/// Each violin's area proportional to how many rows its group has.
pub const COMPARE_COUNT: &str = "count";
/// Every violin drawn to the same area, whatever its group's size.
pub const COMPARE_SHAPE: &str = "shape";

/// What a violin's width compares when `compare` is not given: the **count**.
///
/// Not the convention — every mature library defaults to equal areas — and chosen
/// against it deliberately, on the argument `legality::check_distribution_axis`
/// had already written down when it refused this reading outright: *a density per
/// category is conditional, each slot's estimate integrating to 1 on its own, so
/// the slots are not comparable and the picture would say they were.* Equal areas
/// are that non-comparability drawn: a group of two gets exactly as much ink as a
/// group of fifty-two, and on real data the two-row group is usually the one with
/// the spike, so it takes the whole panel and squashes every honest violin into a
/// sliver. Weighting by the count makes the widths mean one thing across the
/// panel, which is what lets the eye compare them at all.
///
/// Equal areas remain a real reading and are one word away — comparing the shapes
/// of unequal groups is a genuine question, and `compare = "shape"` asks it. Law 5
/// puts it that way round: the reading that needs saying out loud is the one whose
/// widths cannot be compared between slots.
///
/// Named here so the engine, the four bindings and the book quote one word.
pub const DEFAULT_COMPARE: &str = COMPARE_COUNT;

/// How many iso-lines `path * density` traces when `levels` is not given.
///
/// Six nested rings read as a shape without the innermost ones collapsing into a
/// blot, which is what a larger default does on a single mode. It lives here
/// rather than in the transform so the R binding, the engine and the book quote
/// one number.
pub const DEFAULT_LEVELS: usize = 6;

/// Parameters for the `contour` transform — `contour(levels = 8)`.
///
/// One knob, `density(levels = )`'s twin: about how many lines to trace. The
/// levels are round numbers (spec §5, ruled 2026-12-10), so the count is a target
/// the steps are chosen near, never fractions of a peak; a measured field crosses
/// every round number inside its range, which is what lets a map print 100 m and
/// 120 m rather than 97.3 m.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContourSpec {
    /// About how many levels to trace. `None` → [`DEFAULT_LEVELS`].
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub levels: Option<usize>,
    /// The values to trace, in the measure's own units (`contour(at = 0)`, ruled
    /// 2026-12-12): a line exactly where the value equals each one, as `brush(at = )`
    /// names places in a column's own units. Never written beside `levels`; each
    /// value must lie strictly inside the range the table measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec<f64>>,
    /// The column a flat contour traces when its lines are one color: moved here
    /// off `color` on the renderer's copy of the sentence
    /// (`legality::move_contour_values`). Never on the wire.
    #[serde(skip)]
    pub measure: Option<String>,
}

/// How many places a density **curve** is computed at when `places` is not given.
pub const DEFAULT_CURVE_PLACES: usize = 256;

/// How many places each **violin** outline is computed at when `places` is not
/// given. Fewer than the curve's because a violin is drawn at slot width rather
/// than panel width, so the extra places would land inside the same pixel.
pub const DEFAULT_SLOT_PLACES: usize = 128;

/// How many places each axis of a two-dimensional density **field** is computed
/// at when `places` is not given: a 64 × 64 grid. 64 is the resolution at which a
/// traced ring stops looking polygonal at ordinary panel sizes.
pub const DEFAULT_FIELD_PLACES: usize = 64;

/// How many places `smooth`, `straight`, `smooth_band` and `straight_band` compute
/// their line at when `places` is not given. One number for the four, so a fit
/// and its band are computed at the same places and meet to the bit.
pub const DEFAULT_FIT_PLACES: usize = 100;

/// The share of the rows each local fit of `smooth` and `smooth_band` reads when
/// `span` is not given: the nearest 75%, the value R's `loess()` and ggplot2's
/// `geom_smooth()` also take.
pub const DEFAULT_SPAN: f64 = 0.75;

/// The fewest places any reading takes: one place is a dot, not a line, and it
/// leaves no spacing to divide the range by.
pub const MIN_PLACES: usize = 2;

/// The most places a reading takes, given whether it is a **field**.
///
/// A ceiling exists because the count is the size of what is drawn: every place
/// is a vertex of the line, or on a field a cell of the grid, and a plot whose file
/// cannot be opened answers no question. A field is squared, so its ceiling is the
/// square root of the others': 256 per axis is 65,536 cells, which is already a
/// file of megabytes for a `zone`. A curve, a violin or a fit at 4,096 places is a
/// line of 4,096 vertices, finer than any screen draws.
pub fn places_limit(field: bool) -> usize {
    if field { 256 } else { 4096 }
}

/// Parameters for the `jitter` collision modifier, carried on the layer like
/// [`BinSpec`]/[`DensitySpec`]. `amount` scales the automatic spread — the
/// slot-derived default band — exactly as `density`'s `adjust` scales the
/// automatic bandwidth: `jitter(0.5)` is half the spread, a bare `jitter`
/// (`None`) is `jitter(1)`, and `legality::JITTER_MAX`, 2.5, is the most, where
/// a point reaches the edge of its slot. It is a dimensionless multiplier
/// on purpose: jitter only ever applies to a categorical axis, whose slot is the
/// natural unit, so there is no absolute-units knob to pair with it (unlike
/// `bin`/`density`, whose second knob measures in the data's own units).
/// **How wide `jitter(1)` spreads, as a share of the width a categorical `bar`
/// takes** (0.80 of a slot). At 0.5 the default band is 0.4 of a slot, so a point
/// moves at most 0.2 of a slot either way and each category stays a column of its
/// own, with clear space before the next. It was 1.0 until 2026-10-21, a band of
/// 0.8 of a slot, the same spread as ggplot2's `geom_jitter()`. That spread too
/// far: on the strip plot of continents, points near a slot's edge sat nearly
/// halfway to the next continent and could not be told apart. Drawn at 1, 0.6,
/// 0.5 and 0.4, the choice narrowed to 0.5 and 0.6, and 0.5 was taken.
pub const JITTER_BAND: f64 = 0.5;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JitterSpec {
    /// Multiplier on the automatic (slot-derived) spread (`jitter(0.5)`). `None`
    /// → 1.0, the default band. `0.0` collapses the spread (points un-jittered).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
}

/// The hierarchy columns the `partition` transform apportions, carried on the
/// layer like [`BinSpec`] and for the same reason: a layer partitions at most
/// once, so this rides on the `Layer` and leaves `Transform` a clean
/// string-tagged kind.
///
/// Unlike every other spec here it holds **columns rather than knobs**, which
/// puts it beside [`BoundsSpec`] instead: both name the columns the mark's extent
/// is read from, and neither is a parameter the caller tunes. That is also why
/// there is no `parents` field. The two hierarchy shapes are not two spellings of
/// one input — an edge list is a graph, and gog declines graphs (§19.1) — so
/// accepting one here later would be a decision recorded in the spec, not a field
/// quietly added.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartitionSpec {
    /// The hierarchy's columns, **outermost first**: `partition(group, item,
    /// detail)` puts `group` on the innermost ring and `detail` on the rim.
    ///
    /// Reading order is the same one the sentence writes, which is the same one a
    /// path is spoken in (`Housing / Utilities / Energy`), so nothing has to be
    /// reversed anywhere between the binding and the renderer.
    #[serde(default)]
    pub levels: Vec<String>,
    /// Do the levels **cross** the plane rather than nest down one axis of it?
    ///
    /// The exception to this struct's own rule — a knob, not a column — and it is
    /// here rather than in [`Transform`] for the reason every other knob is, that a
    /// layer partitions at most once. Nested (the default) is the icicle flat and
    /// the sunburst bent; crossed is the **mosaic**, the first level dividing the
    /// width and the second the height within each column, which is Wilkinson's
    /// crossed frame (ch. 11 §11.3.5.5).
    ///
    /// A boolean rather than a named layout, on `stack(share = )`'s precedent: there
    /// are exactly two ways for a level to meet the one above it, along or across,
    /// and a string would invite a third the way §18's `tri` refusal warns about.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cross: bool,
}

/// The stage columns for the `flow` transform (`flow(class, sex, survived)`),
/// carried on the layer beside [`PartitionSpec`] and shaped like it: **columns
/// rather than knobs**, naming what the layout reads rather than tuning how it
/// runs. Present iff the layer carries [`Transform::Flow`].
///
/// There is deliberately no ordering, padding, or crossing-minimization field.
/// Slot order is the category order the axis already owns (`order()` composes),
/// the stacks are contiguous so the measure axis stays honest, and a quality
/// knob waits for a measured defect — §18's `tri` refusal is the standing
/// warning against finishing someone else's list. A layered flow (below) does
/// order and space its places, but by one fixed rule each, with no field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowSpec {
    /// The stages, in reading order: `flow(class, sex, survived)` puts `class`
    /// on the first slot and `survived` on the last. Each is a categorical
    /// column, and one row of the table is one path through all of them.
    #[serde(default)]
    pub stages: Vec<String>,
    /// **The two columns name the same places** (`flow(exporter, importer,
    /// same_places = TRUE)`, ruled 2026-10-03; named `shared` until 2026-11-27,
    /// when it was renamed: "shared" elsewhere means an axis or a
    /// table several plots use, and it sat one letter from `stack(share = )`). A place is one slot
    /// whichever column names it, as long as its rows' amounts leaving and
    /// arriving, and every slot lies on the one count axis: flat that is the arc
    /// diagram, and in `polar()`, where the count goes on the angle by the pie's
    /// rule, the chord diagram. A boolean, on `cross`'s precedent: the columns
    /// either are stages side by side or name one set of places, and a string
    /// would invite a third reading.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_places: bool,
    /// **Each row is a link, and the places stand in layers worked out from the
    /// links** (`flow(source, target, layered = TRUE)`, ruled 2026-10-03): the
    /// Sankey diagram drawn from a list of links. A place
    /// stands in the first layer after every place that sends to it, so a band
    /// may skip a layer or stop before the last one, which stage columns cannot
    /// say. Its own boolean rather than a value of `same_places`: the two say where
    /// the places stand, one axis or layers, and a sentence that says both is
    /// refused as a contradiction rather than ranked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub layered: bool,
}

/// The columns the `layout` transform reads, carried on the layer beside
/// [`FlowSpec`] and shaped like it: columns rather than knobs. Present iff the
/// layer carries [`Transform::Layout`]. Two readings, told apart by how many
/// columns are named: `layout(from, to)` reads an **edge table**, one row per
/// edge, and `layout(name)` reads a **node table**, one row per node, the column
/// naming each node (ruled 2026-12-11, the node table). Both are placed by the one
/// layout the plot's edges make, so a node table's rows land where the edge
/// table's names do.
///
/// There is deliberately no algorithm, iteration, or seed field. One
/// deterministic layout until a measured defect earns a second — §18's `tri`
/// refusal is the standing warning — and a seed would be a second picture for
/// one sentence, which the parity bar forbids outright.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutSpec {
    /// The column naming each edge's first endpoint.
    #[serde(default)]
    pub from: String,
    /// The column naming each edge's second endpoint.
    #[serde(default)]
    pub to: String,
    /// The column of a node table that names each node (`layout(name)`), where
    /// `from` and `to` are empty. Sent only when set, so an edge table's request
    /// is the bytes it always was.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node: String,
}

impl LayoutSpec {
    /// A node table's reading: one column, naming each row's node.
    pub fn reads_nodes(&self) -> bool {
        !self.node.is_empty()
    }
}

/// The two input columns for the `cluster` transform (`cluster(value, over =
/// profile)`), carried on the layer beside [`LayoutSpec`] and shaped like it:
/// columns rather than knobs. Present iff the layer carries
/// [`Transform::Cluster`], so an empty spec means the caller named nothing
/// rather than "use a default".
///
/// There is deliberately no `linkage =`, no distance function, and no
/// standardization switch. One statistic (Euclidean distance, average
/// linkage, Gruvaeus-Wainer leaf order) until a second is argued for on its
/// own terms — the `smooth(method = )` ruling (§18). Rescale where the data
/// lives if the columns' units should not weigh in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClusterSpec {
    /// The numeric column distances are measured on. Optional because `zone`
    /// measures by `color` and may leave it to that binding; on the tree
    /// reading it is required and its absence is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The profile axis: the categorical column indexing each leaf's vector
    /// of values. Optional because a table with one row per leaf clusters on
    /// the single value alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
}

/// Parameters for the `stack` collision modifier, carried on the layer like
/// [`JitterSpec`].
///
/// `share` fills every pile to 1: each element's height is divided by the total of
/// the pile it sits in, so a slot reads as its split's **composition** rather than
/// its size (spec §5). It is a parameter on `stack` and not a second normalizer
/// beside `proportion`, because the two answer different questions and neither can
/// say the other's: `proportion` divides by the **whole frame's** total, so its bars
/// still say how big each slot is, while this divides by the **slot's own** total
/// and deliberately throws that away. A position adjustment — it changes where the
/// marks sit and what the scale reads, never what was counted — which is why it
/// composes with any measurement, `bar * sum * stack(share = true)` as readily as
/// `bar * count * stack(share = true)`. `proportion` could never express the first,
/// having no column to sum.
/// `baseline` says **where the pile hangs**, which is the other free choice a pile
/// has once its heights are fixed. Three answers, and they are one question rather
/// than a family: the reading never changes — a band's *thickness* is the data in all
/// three — so unlike `smooth(method = )` (§18) this is a parameter and not several
/// statistics wearing one name. `"zero"` starts every pile at the axis, which is the
/// plain stacked bar and the default. `"center"` hangs each pile so its midpoint is at
/// zero, which is the ThemeRiver. `"wiggle"` chooses the foot that makes the bands as
/// flat as it can, which is the streamgraph, and it exists because the other two have
/// a *measured* defect: in a floor-anchored stack only the bottom band has a readable
/// shape, since every band above it rides the sum of the ones below.
///
/// Displacing the pile spends the measure axis's origin, so a displaced stack draws no
/// ticks and no axis name (`render::svg`, the rule the sunburst's ring index already
/// runs on): no value on that axis corresponds to any measurement once the foot has
/// moved, and a number a reader can look up and be wrong about is worse than no number.
/// Validated against `legality::BASELINES`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StackSpec {
    /// Fill each pile to 1 (`stack(share = true)`). `None`/`false` piles the values
    /// themselves, which is the plain stacked bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<bool>,
    /// Where each pile's foot sits — `"zero"` (the default), `"center"`, `"wiggle"`.
    /// Orthogonal to `share`, which scales the heights rather than placing them, so
    /// `stack(share = true, baseline = "center")` is every composition centered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<String>,
}

/// Parameters for the `dodge` collision modifier (spec §5, ruled 2026-12-12).
///
/// Flat, `dodge` takes no knob: it sets the groups side by side along the axis that
/// holds the categories, and `G` groups tile the slot at `1/G` each, so nothing is
/// left to choose. In the cube the slot is a cell of the floor, which has two
/// directions, so the direction *is* a free choice, and the same rule that kept the
/// knob off grants it here: `dodge(along = "x")` or `dodge(along = "y")`. A bare
/// `dodge` in the cube is refused as ambiguous (Law 5), and `along` is refused in
/// every other space, where there is no choice for it to make. `jitter` needs no such
/// word: it already spreads along every categorical position axis, flat or not.
/// Validated against `legality::ALONG`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DodgeSpec {
    /// The floor axis each cell is divided along: `"x"` or `"y"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<String>,
}

/// Parameters for the `cumulative` transform (spec §5).
///
/// `share` is `stack(share = true)`'s twin one axis over. That one divides each
/// element by its own pile's total; this divides each running total by its own
/// group's last, so every curve ends at 1 and the plot reads as an empirical
/// distribution function per group. `proportion` cannot say it: it divides by the
/// whole frame's total, so under a `color` split each curve would end at its
/// group's share of all the rows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulativeSpec {
    /// End every group's total at 1 (`cumulative(share = true)`). `None`/`false`
    /// adds the values themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<bool>,
    /// Where each row is drawn from (`cumulative(start_from = "previous")`):
    /// `"zero"` (the default, `None`) draws the running total itself, and
    /// `"previous"` draws each row from the total before it to the total after,
    /// which is the waterfall. The foot is written into `STACK_BASE`, the column a
    /// stacked bar and a stacked label already read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_from: Option<String>,
    /// Close the waterfall with a bar of its own (`cumulative(start_from =
    /// "previous", total = true)`): one more row, in a category named `total`
    /// after the last one, drawn from zero to the final running total, which the
    /// transform computes as it computes every total before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<bool>,
}

impl CumulativeSpec {
    /// Whether each row is drawn from the total before it (`start_from =
    /// "previous"`), the waterfall's reading.
    pub fn from_previous(&self) -> bool {
        self.start_from.as_deref() == Some("previous")
    }

    /// Whether a last bar holds the final total (`total = true`).
    pub fn closes(&self) -> bool {
        self.total == Some(true)
    }
}

/// Parameters for the `range` transform, carried on the layer like
/// [`BinSpec`]/[`DensitySpec`]. The two knobs are **quantile probabilities** in
/// 0..1, and `None` on either means the extreme on that side.
///
/// **The default pair is the extremes, and that is not a special case.** A type-7
/// quantile at p = 0 is the minimum and at p = 1 is the maximum, so bare `range`
/// computes exactly what it always did — the parameter renames a default rather
/// than changing a result. That is what lets one code path serve both readings
/// (`transform::range_pair`), which matters more here than anywhere: `box`
/// already computes quartiles, and two copies of "what is a quartile" would drift
/// the way the two renderers did.
///
/// Both are positional and dimensionless, following `density`'s rule that the
/// dimensionless knob goes positional. There is deliberately **no second knob in
/// the data's own units**: bounds you computed yourself are [`BoundsSpec`]'s job,
/// and a transform that accepted both would be two atoms wearing one name.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeSpec {
    /// Lower quantile probability in 0..1 — `range(0.25, 0.75)`. `None` → 0.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    /// Upper quantile probability in 0..1. `None` → 1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
}

impl RangeSpec {
    /// The pair of probabilities this spec asks for, defaults filled in. The one
    /// place `None` becomes 0.0 and 1.0, so the transform and the legality check
    /// cannot disagree about what an unset side means.
    pub fn probabilities(spec: Option<&RangeSpec>) -> (f64, f64) {
        (
            spec.and_then(|s| s.low).unwrap_or(0.0),
            spec.and_then(|s| s.high).unwrap_or(1.0),
        )
    }
}

/// Parameters for the `confidence` transform, carried on the layer like
/// [`BinSpec`]/[`DensitySpec`]. `level` is the confidence level in (0, 1);
/// `None` means 0.95. Parameterized the same way as `bin`/`density`:
/// `interval * confidence(0.99)` for a wider interval.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfidenceSpec {
    /// Confidence level in (0, 1) — `confidence(0.99)`. `None` → 0.95.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    /// How many places a **band along a fit** is computed at
    /// (`smooth_band(places = 200)`). `None` → [`DEFAULT_FIT_PLACES`], the same
    /// count its line takes, so `ribbon * smooth_band + line * smooth` meet.
    ///
    /// Meaningful for `smooth_band` and `straight_band` only. Plain `confidence`
    /// computes one interval per group, not a line along an axis, so
    /// `legality::check_places` refuses it there rather than ignoring it.
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub places: Option<usize>,
    /// The share of the rows each local fit of a **band along a LOESS curve** reads
    /// (`smooth_band(span = 0.5)`). `None` → [`DEFAULT_SPAN`], the span its curve
    /// takes, so `ribbon * smooth_band(span = 0.5) + line * smooth(span = 0.5)` meet.
    ///
    /// Meaningful for `smooth_band` only: plain `confidence` fits nothing, and
    /// `straight_band`'s line reads every row by definition, so
    /// `legality::check_span` refuses it there rather than ignoring it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<f64>,
}

/// Parameters for the `smooth` and `straight` fits, carried on the layer like
/// [`DensitySpec`]. Each fit is a line computed at evenly spaced places across
/// the rows' range of `x`; `places` is how many (`line * smooth(places = 200)`),
/// and `None` → [`DEFAULT_FIT_PLACES`].
///
/// The count is visible where each place is drawn as a glyph:
/// `point * straight(places = 10)` puts ten dots on the line, and
/// `text * smooth(places = 8)` eight labels.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FitSpec {
    /// How many places the fit is computed at. `None` → [`DEFAULT_FIT_PLACES`].
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub places: Option<usize>,
    /// The share of the rows each local fit reads, above 0 and at most 1
    /// (`smooth(span = 0.5)`). `None` → [`DEFAULT_SPAN`].
    ///
    /// **`smooth`'s alone, and named.** It is the one setting that decides how smooth
    /// a LOESS curve is, as the bandwidth decides a density's, so it is the knob a
    /// reader turns. `straight` reads every row by definition, so
    /// `legality::check_span` refuses it there. It is named rather than positional
    /// because a bare number on `smooth` could be a span, a degree or a count of
    /// places, and the bindings refuse `smooth(0.5)` with the spelling that works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<f64>,
}

/// Parameters for the `deviation` transform, carried on the layer like
/// [`ConfidenceSpec`]. `multiplier` scales the standard deviation; `None` means 1.
/// `interval * deviation(2)` is the ±2 sd band.
///
/// Positional and dimensionless, following `density`'s rule that the
/// dimensionless knob goes positional. There is no absolute-units alternative
/// here for the same reason `range` has none: a band in the data's own units is
/// [`BoundsSpec`]'s job.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviationSpec {
    /// How many standard deviations each side — `deviation(2)`. `None` → 1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiplier: Option<f64>,
}

/// Parameters for the `quantile` transform, carried on the layer like
/// [`ConfidenceSpec`]. Unlike every other transform spec, **the field is not
/// optional in meaning**: `quantile` without a `p` is refused rather than
/// defaulted, because the only defensible default is 0.5 and that is `median`.
/// `None` therefore records a caller who named nothing, which
/// `legality::check_quantile_params` turns into a refusal with direction.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuantileSpec {
    /// The quantile probability in 0..1 — `quantile(0.9)`. `None` is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<f64>,
}

/// Parameters for the `box` mark, carried on the layer like [`ConfidenceSpec`].
/// The one knob is the **whisker rule**: `"tukey"` (the default) runs the whiskers
/// to the most extreme point within 1.5·IQR of the box and draws the points beyond
/// as individual outliers — the standard box plot, Wilkinson's schema; `"range"`
/// runs them to the true minimum and maximum with no outliers (the plain
/// five-number summary). `None` means `"tukey"`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxSpec {
    /// `"tukey"` (default) or `"range"` — `box(whiskers = "range")`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whiskers: Option<String>,
}

/// The pre-computed column names for the `bounds` transform, carried on the
/// layer — `bounds(lower, upper)`, and for [`Mark::Zone`] optionally
/// `bounds(lower, upper, start, end)`. Unlike every other transform spec (a
/// scalar knob), these name *columns*: `bounds` reshapes rather than computes, so
/// it must be told which columns hold the extents.
///
/// **Two pairs, because a rectangle has two.** `lower`/`upper` bound the
/// **measure** axis — the span every band mark already draws — and `start`/`end`
/// bound the **domain** axis, which only a `zone` has an extent along. The names
/// are deliberately *not* screen directions: "left"/"right" would bake in
/// horizontality, and this grammar reads orientation off the bindings and bends
/// into polar, where the domain axis is an angle and "left" means nothing.
///
/// All four are optional so one struct serves both duties, and **which pairs are
/// required is a per-mark question answered in `legality::check_bounds`**: the
/// band marks require `lower`/`upper` and refuse `start`/`end` (they have no
/// domain extent to bound); a `zone` requires at least one complete pair and
/// takes the axis it is *not* given from the panel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundsSpec {
    /// Column holding the lower boundary on the measure axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower: Option<String>,
    /// Column holding the upper boundary on the measure axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upper: Option<String>,
    /// Column holding where the rectangle begins along the **domain** axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// Column holding where it ends along the domain axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
}

impl BoundsSpec {
    /// The measure pair, when both halves are named.
    pub fn measure(&self) -> Option<(&str, &str)> {
        Some((self.lower.as_deref()?, self.upper.as_deref()?))
    }
    /// The domain pair, when both halves are named.
    pub fn domain(&self) -> Option<(&str, &str)> {
        Some((self.start.as_deref()?, self.end.as_deref()?))
    }
}

// ---------------------------------------------------------------------------
// OrderSpec — the order of the categorical axis
//
// Applies to the plot-level categorical axis, whichever axis that is: `x` on a
// vertical bar chart, `y` on a horizontal one. The key may be any column in the
// data — the category column itself (alphabetical) or a numeric column (by
// value).
//
// The atom is `order(field)`, not `sort_by(field)`. Every atom that takes a
// column is a noun naming a property, and its argument is the column driving
// it: `color(species)`, `size(population)`, `order(gold)`. `sort_by` was the
// lone survivor of an older `_by` convention that `color_by` → `color` retired;
// the suffix marked the argument as a key, which is redundant when every atom
// in this group takes a key. `sort` would have dropped the suffix but is a verb,
// so `sort(gold)` reads as a command whose object is gold rather than a property
// keyed by it.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderSpec {
    /// Column whose values determine the order.
    pub field: String,
    /// `true` = descending (largest first / Z→A); `false` = ascending.
    #[serde(default)]
    pub descending: bool,
}

// ---------------------------------------------------------------------------
// Channel definition — a field binding + optional scale override
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelDef {
    /// Column name in the bound data table.
    pub field: String,
    /// Explicit scale; `None` means auto-detect from column type.
    #[serde(default)]
    pub scale: Option<ScaleType>,
    /// Base for a `log` scale; `None` means 10.
    ///
    /// Carried beside `scale` rather than inside `ScaleType::Log { base }` for
    /// one practical reason: `ScaleType` goes over the wire as a bare lowercase
    /// string, `"log"`, and a struct variant would change that shape for every
    /// binding whether or not it names a base. It is meaningless without a log
    /// scale, and `legality` says so rather than ignoring it.
    #[serde(default)]
    pub base: Option<f64>,
    /// The exponent of a `power` scale: 0.5 is the square root (ruled
    /// 2026-12-02). Carried beside `scale` for `base`'s reason, and required with
    /// it, since no one power is the obvious default the way base 10 is.
    /// Omitted from the wire when unset, so a request that does not use it reads
    /// the same to an engine that predates it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exponent: Option<f64>,
    /// The domain this channel runs over, when the data is not the authority
    /// (spec §10). `None` derives it from the data, which is the default and the
    /// overwhelmingly common case.
    ///
    /// Two ends, either of which may be `None` on its own: `[Some(0), None]`
    /// pins the baseline and lets the top follow the data. Written this way
    /// rather than as a `(f64, f64)` because a half-stated domain is a real
    /// request, and because the wire shape is then literally the pair every
    /// binding writes — `[0, 24]`, `[0, null]`.
    ///
    /// The values are in the **data's own units**, log scale or not: a log axis
    /// is `limits = [100, 100000]`, never `[2, 5]`. The ticks read in data units
    /// too, so the two agree.
    #[serde(default)]
    pub limits: Option<[Option<f64>; 2]>,
    /// How many ticks this channel's axis should aim for (spec §10). `None` takes
    /// the engine's default of 5. A target rather than a promise: the count picks
    /// a *step*, and the step is then rounded to a human number, so asking for 8
    /// on a 0..100 axis gets a step of 10 and nine ticks.
    ///
    /// **It lives here rather than on `AxisSpec` because it describes the scale,
    /// not the furniture** (§7 declined it for `theme()` on exactly that ground).
    /// Everything that answers *how does this channel measure* rides the binding —
    /// `scale`, `base`, `limits` and now this — and `AxisSpec` is left holding the
    /// axis's **name**, which is the one piece of it that is furniture. It sat on
    /// `AxisSpec` from the founding commit and no binding could reach it, which is
    /// how a property can be real in the IR, read by the renderer, and absent from
    /// the grammar for the whole life of the project.
    ///
    /// Only `x`, `y` and `z` accept it, and that is a narrower set than `limits`
    /// for a stated reason: every magnitude channel has a **domain**, so `limits`
    /// reaches all six, but only the three positions draw an **axis**. A legend
    /// names three rows structurally — both ends and the middle — so there is no
    /// count to ask for. `legality` refuses it elsewhere with that direction.
    #[serde(default, deserialize_with = "count::deserialize")]
    pub tick_count: Option<usize>,
    /// The tick positions this channel's axis draws, when you choose them
    /// (ruled 2026-12-03). `tick_count` asks for a number and the engine keeps
    /// every tick on a round step, so no count gives 1952, 1972, 1992 and 2007,
    /// or a log axis at 300, 1000, 3000. A stated list is drawn exactly, in the
    /// data's own units as `limits` is (seconds on a date axis), and it only
    /// places ticks: their text comes from the axis's formatters, and a tick
    /// never moves the axis, so one outside the range is refused with `limits`
    /// as the way to widen it. Only `x`, `y` and `z`, the channels with an axis,
    /// as `tick_count`. Omitted from the wire when unset, as `exponent` is.
    ///
    /// On a categorical axis the list holds category names, and only those are
    /// labeled (ruled 2026-12-22). Every category keeps its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticks: Option<Ticks>,
    /// How fast a `play` sequence runs, as a multiplier on the default frame
    /// duration. `None` takes the default; `2.0` is twice as fast.
    ///
    /// **On the binding rather than as a `play_speed()` atom**, which is where §13
    /// used to record it. Everything that answers *how does this channel behave* is
    /// already here — `scale`, `base`, `limits`, `tick_count` — and the test each of
    /// them passed is the one this passes too: it belongs to exactly one channel,
    /// and nothing else can combine with it. A fourteenth top-level atom whose only
    /// legal companion is `play` is the enumeration §5's growth policy refuses,
    /// and it would have been the first atom in the kernel that could not stand in
    /// a sentence by itself.
    ///
    /// Only `play` accepts it, for the reason `tick_count` reaches only `x`/`y`/`z`:
    /// no other channel has a duration to scale. `legality::check_speed` refuses it
    /// elsewhere with that direction.
    #[serde(default)]
    pub speed: Option<f64>,
    /// Fit this axis from each panel's own rows instead of from all of them —
    /// `y(life, free = TRUE)` (spec §11).
    ///
    /// A shared scale is what makes small multiples comparable, and it is also
    /// what makes some of them unreadable: facet a quantity spanning three
    /// orders of magnitude and the axis is spent on the largest panel while the
    /// rest lie flat. This trades the between-panel comparison for the
    /// within-panel one, and because that is a real loss it is asked for rather
    /// than derived.
    ///
    /// **Which axis is freed is not stated here**: it is whichever channel the
    /// request was written on, the same way `wrap`'s direction is whichever
    /// operator carried the facet. That is why there is no `free_x`/`free_y`
    /// vocabulary to enumerate.
    ///
    /// Two consequences travel with it and neither is separately requestable:
    /// the axis's **bin cut** is resolved per panel (a panel with its own scale
    /// wants its own edges), and **every panel draws its own ticks** (one set of
    /// labels is enough only because one scale is).
    ///
    /// Only `x`, `y` and `z` accept it, and only on a *faceted* plot. Refused on
    /// a `play` sequence with no facet: a frame replaces the one before it, so a
    /// per-frame scale would move the axis under the data (§16).
    #[serde(default, deserialize_with = "null_is_false",
            skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    /// Whether this channel's key is drawn — `color(continent, legend = FALSE)`
    /// leaves it out (spec §10, "A legend turned off").
    ///
    /// `None` is the default and the overwhelmingly common case: every channel
    /// that earns a key gets one. `Some(false)` is the author saying the key is
    /// not wanted, because the plot decodes the channel some other way — the
    /// names written at the ends of the lines, a table beside the figure. The
    /// channel **still maps**; only its key is left out, and nothing is printed
    /// about it, because a stated choice is not §12's silent assumption.
    ///
    /// **An `Option` rather than a `bool` defaulting to `true`**, for the reason
    /// [`PaletteDef::Auto`] is its own variant: *said nothing* and *said `TRUE`*
    /// are different statements once two bindings of one channel disagree, and
    /// `legality::check_legend` refuses the pair that says `TRUE` and `FALSE`
    /// about the one key rather than ranking them in silence.
    ///
    /// Only the five channels that earn a key accept it — `color`, `size`,
    /// `shape`, `pattern`, `opacity`. A position is read from an axis, and
    /// `group`, `label` and `play` draw no key at all, so on those it is refused
    /// with that direction rather than accepted and ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend: Option<bool>,
    /// Whether this position's axis is drawn — `x(lon, axis = FALSE)` leaves out
    /// its tick marks, its numbers and its name (spec §10, "An axis turned off").
    ///
    /// **The axis is the position's guide, as the legend is a color's**, so it is
    /// turned off where the legend is: on the channel, for the whole plot. That is
    /// the reason this is not `theme(axes = "none")`, which was the other spelling
    /// on the table. `theme()` places guides (`legend = "bottom"`) and never
    /// removes one, and two places to turn a guide off would be two rules to keep
    /// in step. The same `Option` reasoning as [`ChannelDef::legend`]: *said
    /// nothing* and *said `TRUE`* differ once two bindings of one axis disagree.
    ///
    /// **What it leaves alone is as deliberate as what it removes.** The scale is
    /// untouched, so `limits`, `scale` and the bin cuts mean what they meant. The
    /// gridlines stay `theme(grid = )`'s and the panel's lines stay
    /// `theme(frame = )`'s: each is one property with one owner, and a map that
    /// keeps its graticule without numbering it is a real picture.
    ///
    /// Only `x`, `y` and `z` accept it. Every other channel is read from a legend,
    /// a split, the text itself or a strip, and has no axis to leave out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<bool>,
    /// Run this position from its high end to its low end —
    /// `y(distance, reverse = TRUE)` puts 0 at the top, or, in `polar()`, at the
    /// rim. The scale is fitted in data order and only the drawn range is turned
    /// around, Wilkinson's reflection: `limits`, the ticks and every statistic
    /// read the values as they are. `None` and `Some(false)` both keep the usual
    /// direction; `Some(false)` is only ever written beside another binding.
    ///
    /// Only `x`, `y` and `z` accept it, and only on a continuous axis: a
    /// categorical axis is ordered with `order(<column>, desc = TRUE)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse: Option<bool>,
    /// What becomes of a value outside `limits` (ruled 2026-12-22): left out and
    /// counted aloud, the default, or painted in the color of the end it passed,
    /// `color(life, limits = c(50, 75), outside = "end")`. The legend then marks
    /// each end a value passed, `≤ 50` and `≥ 75`, so the picture says what was done.
    ///
    /// Only `color`, `size` and `opacity` accept it. On a position, a mark drawn at
    /// the axis's end would show a value it does not have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside: Option<Outside>,
    /// About how many classes a scale is cut into, at round numbers —
    /// `color(poverty, levels = 5)` (ruled 2026-12-23). Every value of a class
    /// takes one color, one size or one opacity, so a reader can match a mark to the
    /// legend: a color's is a strip in steps with each cut's value where the color
    /// changes, and a size's or an opacity's draws every class with its range of
    /// values. `None` keeps the smooth scale.
    ///
    /// Only `color`, `size` and `opacity` accept it, and only on numbers or dates. The
    /// word is `density`'s and `contour`'s, and means there too *about how many levels*.
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub levels: Option<usize>,
    /// The values a scale is cut at, in the column's own units —
    /// `color(poverty, at = c(10, 15, 20, 30))` (ruled 2026-12-23). `n` cuts make
    /// `n + 1` classes, and a value on a cut belongs to the class above it. Never
    /// beside `levels`, as in [`ContourSpec::at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Vec<f64>>,
    /// How many decimal places a number this channel prints is given —
    /// `label(life, decimals = 1)` prints the mean 70.72848 as `70.7`.
    ///
    /// **On the binding, beside `limits` and `tick_count`**, because it is a fact
    /// about how *this column's* numbers become text, not about the look of a
    /// mark: one layer may print a share to two places and a count to none. As a
    /// `style()` setting it would round every number the layer printed alike, and
    /// it could never reach the other places a column's numbers are printed (a
    /// key's values), which a binding can.
    ///
    /// Fixed places, so `decimals = 1` prints 77.0 rather than 77: labels set
    /// side by side read as one column of figures. The reader cannot round a
    /// number gog computed (`text * mean`) before it is drawn, which is why the
    /// setting exists at all.
    ///
    /// Printed by `label`, by an axis on `x`, `y` or `z`, and by the key of
    /// `color`, `size` or `opacity` (axes and keys since 2026-10-15). On an axis it
    /// changes only the places: the axis keeps the letter its step chose, and a
    /// stated `decimals` never lets two ticks print the same text
    /// (`ticks::relabel`). `legality::check_decimals` refuses it where no number
    /// is printed, on a column of text, and where the numbers are written another
    /// way (a log axis, a date, a map's degrees).
    #[serde(default, deserialize_with = "count::deserialize_u32", skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    /// Whether a large number this channel prints is written short:
    /// `label(population, short = TRUE)` prints 3811953827 as `3.81B`, with K for
    /// thousands, M for millions, B for billions and T for trillions.
    ///
    /// **On the binding, beside `decimals`**, for `decimals`' reason: it is how
    /// this column's numbers become text. The two combine: the short form keeps
    /// three significant digits unless `decimals` gives the places after the point,
    /// so `decimals = 1` prints `3.8B`. Asked for, never the default, so no label
    /// that printed a number in full changes (ruled 2026-10-10).
    ///
    /// Printed where `decimals` is. On an axis each tick takes its own letter, so
    /// a 250K step reads 1M, 1.25M, 1.5M where the axis alone writes 1000K,
    /// 1250K, 1500K.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    /// Whether a number this channel prints is written as a percent:
    /// `y(proportion, percent = TRUE)` prints 0.25 as `25%`.
    ///
    /// **On the binding, beside `decimals` and `short`**, for their reason, and
    /// asked for, never the default: a share axis prints 0.25 unless the sentence
    /// says otherwise, so no plot drawn before it changes (ruled 2026-10-15). Any
    /// numeric column may take it, a share or a rate already between 0 and 1;
    /// `limits` stays in the column's own units. With `decimals` it gives the
    /// places after the point (`25.0%`); with `short` it is refused, as two ways
    /// to write one number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<bool>,
    /// Which glyph or pattern each category of a `shape` or `pattern` channel
    /// gets: `shape(species, values = c(setosa = "triangle", virginica = "circle",
    /// versicolor = "square"))` by name, or `shape(species, values = c("triangle",
    /// "square"))` as the sequence to hand out in category order.
    ///
    /// **On the binding, not in `palette()`** (ruled 2026-12-04). A setting that
    /// belongs to one channel rides on that channel's binding (§13, as `play`'s
    /// `speed`), and `palette()` holds colors: one word holding colors in one place
    /// and glyph names in another is the two-vocabularies case Law 6 forbids. The
    /// two forms and their rules are the named palette's (§10), so a reader who
    /// names colors already knows how to name glyphs. Taken by `shape` and
    /// `pattern` only; `legality::check_channel_values` refuses it elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<ChannelValues>,
}

/// The glyphs or patterns a `shape` or `pattern` binding names, as written:
/// `Named` pairs each category with its value, `Listed` is the sequence handed
/// out in category order.
///
/// A JSON object for the first and an array for the second, which is what each
/// binding's own spelling is (a named vector or an unnamed one, a dict or a list).
/// Read by hand rather than as an untagged enum, so a value of the wrong shape is
/// told what was expected instead of "did not match any variant"; and the object
/// is read entry by entry, as [`LevelColors`] is, so the order written and a name
/// given twice survive to be quoted back or refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ChannelValues {
    Named(Vec<(String, String)>),
    Listed(Vec<String>),
}

impl ChannelValues {
    /// The value written for `level` in the named form; the first entry wins.
    pub fn named(&self, level: &str) -> Option<&str> {
        match self {
            ChannelValues::Named(pairs) => {
                pairs.iter().find(|(l, _)| l == level).map(|(_, v)| v.as_str())
            }
            ChannelValues::Listed(_) => None,
        }
    }

    /// The value a category draws in, `i` being its place in the column's order:
    /// by name in the named form, by place in the listed one, starting over past
    /// the list's end. `None` for a category the named form leaves out, or an
    /// empty list. Read by the marks, the key and legality alike, so the three
    /// cannot hand out the values two ways.
    pub fn for_category(&self, level: &str, i: usize) -> Option<&str> {
        match self {
            ChannelValues::Named(_) => self.named(level),
            ChannelValues::Listed(list) if list.is_empty() => None,
            ChannelValues::Listed(list) => Some(list[i % list.len()].as_str()),
        }
    }

    /// Every value written, in order, whichever the form.
    pub fn written(&self) -> Vec<&str> {
        match self {
            ChannelValues::Named(pairs) => pairs.iter().map(|(_, v)| v.as_str()).collect(),
            ChannelValues::Listed(list) => list.iter().map(String::as_str).collect(),
        }
    }

    /// Whether nothing was written: `{}` or `[]`.
    pub fn is_empty(&self) -> bool {
        match self {
            ChannelValues::Named(pairs) => pairs.is_empty(),
            ChannelValues::Listed(list) => list.is_empty(),
        }
    }
}

impl Serialize for ChannelValues {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeMap, SerializeSeq};
        match self {
            ChannelValues::Named(pairs) => {
                let mut map = s.serialize_map(Some(pairs.len()))?;
                for (level, value) in pairs {
                    map.serialize_entry(level, value)?;
                }
                map.end()
            }
            ChannelValues::Listed(list) => {
                let mut seq = s.serialize_seq(Some(list.len()))?;
                for value in list {
                    seq.serialize_element(value)?;
                }
                seq.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ChannelValues {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Values;
        impl<'de> serde::de::Visitor<'de> for Values {
            type Value = ChannelValues;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "an object from category to value, or a list of values")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(self, mut access: M)
                -> Result<ChannelValues, M::Error>
            {
                let mut pairs = Vec::new();
                while let Some((level, value)) = access.next_entry::<String, String>()? {
                    pairs.push((level, value));
                }
                Ok(ChannelValues::Named(pairs))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut access: A)
                -> Result<ChannelValues, A::Error>
            {
                let mut list = Vec::new();
                while let Some(value) = access.next_element::<String>()? {
                    list.push(value);
                }
                Ok(ChannelValues::Listed(list))
            }
        }
        d.deserialize_any(Values)
    }
}

/// Read `null` as `false` for a flag on the wire.
///
/// A binding builds one channel record and fills in whichever settings the
/// caller wrote, so the ones they did not write arrive as JSON `null` rather
/// than absent — that is what every `Option` field on [`ChannelDef`] already
/// tolerates for free. A `bool` does not, and refusing the whole spec because
/// an *unasked-for* flag came across as null would make the wire stricter than
/// the grammar. Absent, null and `false` are the same statement: nobody asked.
fn null_is_false<'de, D>(d: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(d)?.unwrap_or(false))
}

impl ChannelDef {
    pub fn field(name: impl Into<String>) -> Self {
        Self {
            field: name.into(),
            scale: None,
            base: None,
            exponent: None,
            limits: None,
            tick_count: None,
            ticks: None,
            speed: None,
            free: false,
            legend: None,
            axis: None,
            reverse: None,
            outside: None,
            levels: None,
            at: None,
            decimals: None,
            short: None,
            percent: None,
            values: None,
        }
    }

    /// Name the glyph or pattern each category gets, or the sequence to hand out
    /// — `shape(species, values = c(setosa = "triangle", …))`.
    pub fn with_values(mut self, values: ChannelValues) -> Self {
        self.values = Some(values);
        self
    }

    /// Fit this axis from each panel's own rows — `y(life, free = TRUE)`.
    pub fn with_free(mut self) -> Self {
        self.free = true;
        self
    }

    /// Draw this channel's key, or leave it out — `color(g, legend = FALSE)`.
    pub fn with_legend(mut self, shown: bool) -> Self {
        self.legend = Some(shown);
        self
    }

    /// Whether this binding leaves its channel's key out. Only an explicit
    /// `legend = FALSE` does; saying nothing keeps the key.
    pub fn hides_legend(&self) -> bool {
        self.legend == Some(false)
    }

    /// Draw this position's axis, or leave it out — `x(lon, axis = FALSE)`.
    pub fn with_axis(mut self, shown: bool) -> Self {
        self.axis = Some(shown);
        self
    }

    /// Whether this binding leaves its axis out. Only an explicit `axis = FALSE`
    /// does; saying nothing keeps the axis.
    pub fn hides_axis(&self) -> bool {
        self.axis == Some(false)
    }

    /// Run this position high to low — `y(distance, reverse = TRUE)`.
    pub fn with_reverse(mut self) -> Self {
        self.reverse = Some(true);
        self
    }

    /// Whether this binding turns its axis around. Only an explicit
    /// `reverse = TRUE` does.
    pub fn reverses(&self) -> bool {
        self.reverse == Some(true)
    }

    /// Paint a value outside the limits as the end it passed —
    /// `color(life, limits = c(50, 75), outside = "end")`.
    pub fn with_outside(mut self, outside: Outside) -> Self {
        self.outside = Some(outside);
        self
    }

    /// Draw the scale in about `levels` classes — `color(poverty, levels = 5)`.
    pub fn with_levels(mut self, levels: usize) -> Self {
        self.levels = Some(levels);
        self
    }

    /// Cut the scale at these values — `color(poverty, at = c(10, 15, 20, 30))`.
    pub fn with_cuts(mut self, at: &[f64]) -> Self {
        self.at = Some(at.to_vec());
        self
    }

    /// Whether this binding keeps the values outside its limits, at the ends.
    pub fn keeps_outside(&self) -> bool {
        self.outside == Some(Outside::End)
    }

    pub fn with_scale(mut self, scale: ScaleType) -> Self {
        self.scale = Some(scale);
        self
    }

    /// Set the base of a log scale — 2 for doublings, `E` for e-foldings.
    pub fn with_base(mut self, base: f64) -> Self {
        self.base = Some(base);
        self
    }

    /// Set the exponent of a power scale — 0.5 for the square root.
    pub fn with_exponent(mut self, exponent: f64) -> Self {
        self.exponent = Some(exponent);
        self
    }

    /// State the domain rather than deriving it from the data (spec §10).
    pub fn with_limits(mut self, lo: Option<f64>, hi: Option<f64>) -> Self {
        self.limits = Some([lo, hi]);
        self
    }

    /// Aim for `n` ticks on this channel's axis rather than the default 5 (§10).
    pub fn with_tick_count(mut self, n: usize) -> Self {
        self.tick_count = Some(n);
        self
    }

    /// Draw this axis's ticks at these positions, in the data's own units.
    pub fn with_ticks(mut self, at: Vec<f64>) -> Self {
        self.ticks = Some(Ticks::At(at));
        self
    }

    /// Label only these categories on a categorical axis.
    pub fn with_tick_names(mut self, names: &[&str]) -> Self {
        self.ticks = Some(Ticks::Names(names.iter().map(|n| n.to_string()).collect()));
        self
    }

    /// Run a `play` sequence at `n` times the default pace (§15).
    pub fn with_speed(mut self, n: f64) -> Self {
        self.speed = Some(n);
        self
    }

    /// How long one default hold of this binding lasts, in seconds — what a frame
    /// of the sequence's usual step holds. A frame standing for a longer or
    /// shorter gap holds a multiple of it (`data::frame_holds`).
    ///
    /// `None` and a nonsense speed both fall back to [`FRAME_SECONDS`]; a speed
    /// that made no sense has already been refused by `legality::check_speed`, and
    /// this is the permissive path (`GOG_STRICT=0`) drawing anyway rather than
    /// dividing by zero.
    pub fn frame_seconds(&self) -> f64 {
        match self.speed {
            Some(s) if s.is_finite() && s > 0.0 => FRAME_SECONDS / s,
            _ => FRAME_SECONDS,
        }
    }
}

/// How long one frame of a `play` sequence holds at `speed = 1`, in seconds, when
/// it stands for the sequence's usual step: every frame of an evenly spaced or
/// categorical sequence, and the typical frame of an uneven one.
///
/// Lives here rather than in the renderer because it is what `speed` is a
/// multiplier *on*: the number is half of a two-part contract whose other half is
/// in the IR, and splitting them would let the binding's meaning and the drawing's
/// behavior drift apart. `legality` reads it to say how long a long sequence will
/// loop for, and `render::svg` reads it to write the SMIL — the two callers that
/// CONTRIBUTING's rule 4 says a shared value must sit below.
///
/// Slow enough to read a redrawn panel, fast enough that a dozen frames are one
/// glance rather than an errand.
pub const FRAME_SECONDS: f64 = 0.8;

// ---------------------------------------------------------------------------
// StyleSpec — constant visual settings: values that are *set*, not *mapped*
//
// The distinction is not cosmetic. A channel maps a data column to a visual
// feature, so it consumes a scale and earns a guide: the reader needs a legend
// to decode it. A style sets that feature to one value for the whole layer, so
// it maps nothing, needs no scale, and earns no guide — there is nothing to
// decode. `color(species)` answers "which species?"; `style(color = "red")`
// answers nothing, it just makes the mark red.
//
// This is why constants are not channels, by the same reasoning that already
// rules rotation out of the channel set: a channel maps a data column to a
// visual feature, and a constant maps nothing.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleSpec {
    /// CSS color — a named color (`"red"`) or hex (`"#4e79a7"`).
    #[serde(default)]
    pub color: Option<String>,
    /// Opacity in `0.0..=1.0`. Unlike the channel, this is the literal value —
    /// there is no data range to rescale from.
    #[serde(default)]
    pub opacity: Option<f64>,
    /// How big, in pixels: point radius, or line stroke width.
    #[serde(default)]
    pub size: Option<f64>,
    /// Glyph name — `circle`, `square`, `triangle`, `diamond`, `cross`.
    #[serde(default)]
    pub shape: Option<String>,
    /// The outline color of a filled mark (a bar's rim). A **setting, never a
    /// channel** (spec §5): a 0.5–1px rim has too little area to decode a scale
    /// from, so it fails "a mapping earns a guide". Distinct from `color`, which
    /// is the fill. `None` leaves the engine's derived edge (series hue when
    /// overlaid, the panel-color hairline on a histogram, a faint self-color on
    /// a categorical bar).
    #[serde(default)]
    pub border_color: Option<String>,
    /// The outline width in pixels. `None` keeps the derived default for the bar
    /// kind. Named `border_size`, reusing `size` — the one word the grammar uses
    /// for every stroke width — rather than inventing `thickness`.
    #[serde(default)]
    pub border_size: Option<f64>,
    /// Whether an `interval` draws its end caps (the short crossbars). `None` or
    /// `true` = capped (an error bar); `false` = a bare linerange. Interval-only,
    /// the way `border_*` is bar-only — a setting for a geometry only one mark has.
    #[serde(default)]
    pub caps: Option<bool>,
    /// Whether an `interval` draws its center dot when the statistic supplies one
    /// (a CI's mean). `None` or `true` = draw it (a pointrange); `false` = suppress
    /// it (a bare whisker even from `confidence`). Interval-only, `caps`'s twin.
    /// The setting only *hides* — `range` has no center, so this bites only on
    /// `confidence`; no setting can conjure a center the statistic does not supply.
    #[serde(default)]
    pub center: Option<bool>,
    /// Which way a `text` label is nudged off its point — `"up"`, `"down"`,
    /// `"left"`, or `"right"` — so a superposed `point + text` does not draw the
    /// label on top of the dot. A **constant** displacement (it derives nothing
    /// from the data), so it is a setting, not a `*` collision modifier; the
    /// distance is derived from the font size, not a parameter. Text-only.
    #[serde(default)]
    pub nudge: Option<String>,
    /// The **texture** of a mark's paint (Wilkinson's texture aesthetic) — a general
    /// setting realized per geometry, the way `color` is a fill on a bar and a stroke
    /// on a line. On the **path strokes** (`line`, `step`, `interval`) it is the dash
    /// pattern — `"solid"` (the default), `"dashed"`, `"dotted"` — paint, not
    /// geometry (it never moves the path, so it is a setting, not a mark like `step`).
    /// On the **fills** (`bar`, `box`, `area`, `ribbon`) it will be a fill texture
    /// (hatching, stippling) — a colorblind-safe / grayscale-print aesthetic —
    /// **reserved but not yet built** (`Unsupported` there for now). One name, one
    /// value per mark-class.
    #[serde(default)]
    pub pattern: Option<String>,
    /// Which end of a `path` carries an arrowhead — `"end"`, `"start"`, or
    /// `"both"`. `None` draws a bare stroke.
    ///
    /// **Path-only, and for a reason that is about geometry rather than taste**
    /// (the settable rule, spec §4): an arrowhead marks a *direction*, and a
    /// path is the only mark that has one. A `line` sorts its vertices by `x`,
    /// so its "last" point is wherever the domain happens to end, and a head
    /// there would point at an artifact of the sort rather than at anything the
    /// data says. `interval` already decorates its ends with `caps`.
    ///
    /// A *value* (`"end"`), not a flag, following `pattern` rather than `caps`:
    /// a double-headed arrow (`"both"`) is an ordinary want, so a boolean would
    /// have had to grow a second setting to express it.
    #[serde(default)]
    pub arrow: Option<String>,
    /// How far a `rule` reaches across the axis it does not name — `"panel"`
    /// (the default: all the way, a reference line), `"edge"` (a short tick at
    /// the start of that axis, a rug) or `"far_edge"` (the same tick at its end:
    /// a rug along the top, or up the right).
    ///
    /// **Rule-only**, and not an exception to the settable rule (spec §4): the
    /// geometry class is "a mark whose extent the panel supplies", and `rule` is
    /// its only member — every other mark's extent comes from the data, so there
    /// is nothing for a reach to mean. `caps`/`center` (interval), `nudge`
    /// (text) and `arrow` (path) are the precedent.
    ///
    /// A *value* rather than a boolean, on `arrow`'s reasoning rather than
    /// `caps`': the two readings have names ("a reference line", "a rug"), and a
    /// third reach is a plausible want, where a flag would have to be replaced
    /// rather than extended. The third came as `"far_edge"` (2026-12-01), the rug
    /// on the opposite side, and is named for the axis's end rather than for
    /// "top" or "right", which have no meaning in `polar()`: there it is the rim
    /// and the turn's end. There is no distance parameter — the tick length is
    /// derived from the panel, the way `nudge`'s is derived from the font size.
    #[serde(default)]
    pub reach: Option<String>,
    /// How far a `text` label is turned, in degrees counterclockwise from
    /// horizontal: `style(angle = 90)` reads upward, the way a long name fits a
    /// tall flow slot or runs up a vertical rule (spec §5, "A turned label").
    ///
    /// **Degrees counterclockwise, which is `theme(tick_angle = )`'s unit and
    /// direction**, so the two angles in the grammar are one convention. Each
    /// label turns about its own anchor, the point it names, so a turned name
    /// stays centered where an upright one would sit.
    ///
    /// **Text-only**, by the settable rule (spec §4): a word is the one glyph whose
    /// direction a reader reads along. A point's glyph is symmetric enough that a
    /// turn says nothing, and a bar or a line has no reading direction of its own.
    /// One angle for the layer, a constant, so it is a setting and not a channel:
    /// a label that follows an arc in `polar()` would be derived per label, and is
    /// a different question that stays open.
    ///
    /// The turn is measured, not only drawn: whether a name fits its region, and
    /// how far `repel` moves it, both read the turned label's extent.
    #[serde(default)]
    pub angle: Option<f64>,
    /// How much of a bar's or a box's own place is left empty beside it, as a share
    /// from 0 (neighbors touch) to just under 1 (spec §4, ruled 2026-10-09). A
    /// plain mark's place is its slot, the distance between neighboring
    /// categories; a dodged mark's place is its share of the group. Unset, a
    /// category bar leaves 0.2, a binned bar 0, and a box keeps its usual width.
    /// On a mosaic's `zone` it is the space between the first level's parts, a share
    /// of the whole length, halved at each level after (`transform::partition`).
    ///
    /// **A setting, not a `dodge` parameter**, because a gap is a matter of
    /// style: no datum decides it, and readers want different gaps for the
    /// same data. `dodge` still has no width knob, since its tiles are determined
    /// (`1/G` of the group); the gap is how much of a tile a mark leaves empty.
    #[serde(default)]
    pub gap: Option<f64>,
    /// How an `edge`'s strokes are drawn apart when two or more rows join the same
    /// two nodes, in either direction: `"curved"` (the default, strokes that curve
    /// away from each other) or `"parallel"` (straight strokes side by side). A row
    /// alone between its two nodes is a straight stroke with either value.
    ///
    /// **Edge-only**, for the reason `reach` is rule-only (the settable rule, spec
    /// §4): the geometry class is "a stroke whose two ends are named nodes", and an
    /// edge is the one mark whose two ends another row can share. A setting, not a
    /// channel: it maps no column, and every row is drawn either way (ruled
    /// 2026-12-11). There is no value that draws the strokes on top of each other:
    /// the stroke drawn second hid the first, a row lost from the picture without
    /// a word.
    #[serde(default)]
    pub two_way: Option<String>,
    /// The color of a filled box drawn behind each `text` label, a label at a time
    /// (ruled 2026-12-22). Unset, a label has none. `theme(background = )` is the
    /// same word for the same thing one size up: what is painted behind the panel.
    ///
    /// **Text-only**, `nudge`'s class: the box is as wide as the label's own words,
    /// and no other mark draws words. It is a setting and not a channel, since it is
    /// there to make a label readable and not to say anything about the row. With
    /// it set, `border_color` and `border_size` outline the box, where without it
    /// they draw the halo round the letters: the border goes round the label, which
    /// is its box when it has one.
    #[serde(default)]
    pub background: Option<String>,
}

impl StyleSpec {
    pub fn is_empty(&self) -> bool {
        self.color.is_none()
            && self.opacity.is_none()
            && self.size.is_none()
            && self.shape.is_none()
            && self.border_color.is_none()
            && self.border_size.is_none()
            && self.caps.is_none()
            && self.center.is_none()
            && self.nudge.is_none()
            && self.pattern.is_none()
            && self.arrow.is_none()
            && self.reach.is_none()
            && self.angle.is_none()
            && self.gap.is_none()
            && self.two_way.is_none()
            && self.background.is_none()
    }

    /// Which visual features this style sets, paired with the value as written.
    ///
    /// Style properties are named after channels on purpose: they address the
    /// same visual features, so legality can consult one table for both rather
    /// than growing a second one that could drift out of step.
    pub fn set_features(&self) -> Vec<(Channel, String)> {
        let mut out = Vec::new();
        if let Some(v) = &self.color {
            out.push((Channel::Color, format!("\"{v}\"")));
        }
        if let Some(v) = self.opacity {
            out.push((Channel::Opacity, v.to_string()));
        }
        if let Some(v) = self.size {
            out.push((Channel::Size, v.to_string()));
        }
        if let Some(v) = &self.shape {
            out.push((Channel::Shape, format!("\"{v}\"")));
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Layer — one mark with its channel encodings and optional transforms
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub mark: Mark,
    #[serde(default, deserialize_with = "deserialize_encodings")]
    pub encodings: HashMap<Channel, ChannelDef>,
    #[serde(default)]
    pub transforms: Vec<Transform>,
    /// Parameters for the `bin` transform, when the layer carries one. `None`
    /// means Sturges' rule chooses the bin count. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bin: Option<BinSpec>,
    /// Parameters for the `density` transform, when the layer carries one. `None`
    /// means Silverman's rule chooses the bandwidth. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<DensitySpec>,
    /// Parameters for the `contour` transform, when the layer carries one. `None`
    /// means about [`DEFAULT_LEVELS`] round-number levels. Absent from the wire when
    /// unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<ContourSpec>,
    /// Parameters for the `range` transform, when the layer carries one. `None`
    /// means the extremes, which is `range(0, 1)`. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<RangeSpec>,
    /// Parameters for the `confidence` transform, when the layer carries one.
    /// `None` means the default 0.95 level. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<ConfidenceSpec>,
    /// Parameters for the `smooth_band` transform, when the layer carries one: the
    /// band's level, the shape `confidence`'s takes. `None` means 0.95. Absent from
    /// the wire when unset. A binding carries a transform's arguments onto the field
    /// named for it, which is why this is a field of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth_band: Option<ConfidenceSpec>,
    /// Parameters for the `straight_band` transform, when the layer carries one: the
    /// band's level, as `smooth_band`'s. `None` means 0.95. Absent from the wire when
    /// unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub straight_band: Option<ConfidenceSpec>,
    /// Parameters for the `smooth` fit, when the layer carries one. `None` means
    /// [`DEFAULT_FIT_PLACES`] places. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth: Option<FitSpec>,
    /// Parameters for the `straight` fit, the same as `smooth`'s. Absent from the
    /// wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub straight: Option<FitSpec>,
    /// Parameters for the `deviation` transform, when the layer carries one.
    /// `None` means one standard deviation. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deviation: Option<DeviationSpec>,
    /// Parameters for the `standard_error` transform, `deviation`'s shape:
    /// `None` means one standard error. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard_error: Option<DeviationSpec>,
    /// Parameters for the `quantile` transform. Unlike the others this is not a
    /// default but a requirement: absent, the layer named no probability and is
    /// refused. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantile: Option<QuantileSpec>,
    /// Parameters for the `box` mark's summary. `None` means the default (Tukey)
    /// whisker rule. Absent from the wire when unset. Rides on the `Layer` like the
    /// transform specs above, even though `box` carries its summary intrinsically —
    /// the mark's one knob still lives where a layer's other statistic knobs do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#box: Option<BoxSpec>,
    /// Parameters for the `jitter` collision modifier, when the layer carries one.
    /// `None` means the default slot-derived spread. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jitter: Option<JitterSpec>,
    /// The hierarchy columns for the `partition` transform (`partition(group,
    /// item, detail)`). Present iff the layer carries [`Transform::Partition`],
    /// which is why `check_partition` can treat its absence as the caller having
    /// named no levels rather than as a default. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition: Option<PartitionSpec>,
    /// The stage columns for the `flow` transform (`flow(class, sex,
    /// survived)`). Present iff the layer carries [`Transform::Flow`], the same
    /// contract `partition` keeps one field up. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<FlowSpec>,
    /// The endpoint columns for the `layout` transform (`layout(from, to)`).
    /// Present iff the layer carries [`Transform::Layout`], the same contract
    /// `partition` and `flow` keep one field up. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutSpec>,
    /// The input columns for the `cluster` transform (`cluster(value, over =
    /// profile)`). Present iff the layer carries [`Transform::Cluster`], the
    /// same contract the three transforms above keep. Absent from the wire
    /// when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cluster: Option<ClusterSpec>,
    /// Parameters for the `stack` collision modifier, when the layer carries one.
    /// `None` means the piles read in the measurement's own units. Absent from the
    /// wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<StackSpec>,
    /// Parameters for the `dodge` collision modifier, when the layer carries one:
    /// the direction a cell of the cube's floor is divided along. `None` is the flat
    /// `dodge`, which needs none. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dodge: Option<DodgeSpec>,
    /// Parameters for the `cumulative` transform, when the layer carries one.
    /// `None` adds the values themselves. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cumulative: Option<CumulativeSpec>,
    /// The two column names for the `bounds` transform (`bounds(lower, upper)`).
    /// Present iff the layer carries `Transform::Bounds`. Absent from the wire when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<BoundsSpec>,
    /// Layer-local data override; falls back to `PlotSpec::data` if `None`.
    #[serde(default)]
    pub data: Option<String>,
    /// Constant visual settings. Absent from the wire format when empty.
    #[serde(default)]
    pub style: StyleSpec,
    /// The palette written after this layer's mark (ruled 2026-12-12): it
    /// chooses the colors of the column this layer colors by, and of no other.
    /// A layer that colors by nothing passes it to the plot, as one written
    /// before the marks (`legality::plot_palette`). Absent from the wire when
    /// unset, so a plot that writes no palette after a mark serializes as it
    /// always did.
    #[serde(default, skip_serializing_if = "PaletteDef::is_auto")]
    pub palette: PaletteDef,
    /// The legend names written after this layer's mark, `color_label()` and
    /// its siblings (ruled 2026-12-12): each names the legend of the column this
    /// layer maps to that channel. Skipped on the wire when empty.
    #[serde(default, skip_serializing_if = "LegendLabels::is_empty")]
    pub legend_labels: LegendLabels,
}

impl Layer {
    /// The level the layer's band is drawn at: `confidence`'s, `smooth_band`'s or
    /// `straight_band`'s, whichever it carries. A layer never carries two, since each
    /// measures and the pair is refused, so the one the transform stage reads is
    /// never ambiguous.
    pub fn level_spec(&self) -> Option<&ConfidenceSpec> {
        self.confidence.as_ref().or(self.smooth_band.as_ref()).or(self.straight_band.as_ref())
    }

    /// The multiplier the layer's spread band reads: `deviation`'s or
    /// `standard_error`'s, whichever it carries. A layer never carries both, since
    /// each pairs the measure and two pairs are refused, so the one the transform
    /// stage reads is never ambiguous ([`Self::level_spec`]'s rule).
    pub fn spread_spec(&self) -> Option<&DeviationSpec> {
        self.deviation.as_ref().or(self.standard_error.as_ref())
    }

    /// The places the layer's fit is computed at: `smooth`'s or `straight`'s,
    /// whichever it carries. A layer never carries both, since each measures and
    /// the pair is refused, so the one the transform stage reads is never ambiguous.
    pub fn fit_spec(&self) -> Option<&FitSpec> {
        self.smooth.as_ref().or(self.straight.as_ref())
    }

    /// Does the layer lie on the cube's floor (`* floor`)? Such a layer reads no
    /// `z`, computes no height, and adds nothing to the `z` range (spec §15).
    pub fn on_floor(&self) -> bool {
        self.transforms.contains(&Transform::Floor)
    }

    pub fn new(mark: Mark) -> Self {
        Self {
            mark,
            encodings: HashMap::new(),
            transforms: Vec::new(),
            bin: None,
            density: None,
            contour: None,
            range: None,
            confidence: None,
            smooth_band: None,
            straight_band: None,
            smooth: None,
            straight: None,
            deviation: None,
            standard_error: None,
            quantile: None,
            r#box: None,
            jitter: None,
            partition: None,
            flow: None,
            layout: None,
            cluster: None,
            stack: None,
            dodge: None,
            cumulative: None,
            bounds: None,
            data: None,
            style: StyleSpec::default(),
            palette: PaletteDef::Auto,
            legend_labels: LegendLabels::default(),
        }
    }

    /// Attach a `flow` transform naming the stage columns in reading order
    /// (`ribbon * flow(class, sex, survived)`). Pairs the transform with its
    /// spec exactly as [`Layer::partition`] does, and for the same reason.
    pub fn flow(mut self, stages: &[&str]) -> Self {
        self.transforms.push(Transform::Flow);
        self.flow = Some(FlowSpec {
            stages: stages.iter().map(|s| s.to_string()).collect(),
            same_places: false,
            layered: false,
        });
        self
    }

    /// Attach a `flow` whose two columns share one set of places
    /// (`flow(from, to, same_places = TRUE)`): the arc diagram, or the chord diagram
    /// in `polar()`.
    pub fn flow_shared(mut self, from: &str, to: &str) -> Self {
        self.transforms.push(Transform::Flow);
        self.flow = Some(FlowSpec {
            stages: vec![from.to_string(), to.to_string()],
            same_places: true,
            layered: false,
        });
        self
    }

    /// Attach a `flow` whose rows are links and whose places stand in layers
    /// worked out from them (`flow(source, target, layered = TRUE)`): the Sankey
    /// diagram.
    pub fn flow_layered(mut self, from: &str, to: &str) -> Self {
        self.transforms.push(Transform::Flow);
        self.flow = Some(FlowSpec {
            stages: vec![from.to_string(), to.to_string()],
            same_places: false,
            layered: true,
        });
        self
    }

    /// Does this layer read a flow whose columns name the same places, laid on
    /// one axis? A layered flow's two columns name the same places too, so
    /// `same_places` beside `layered` says nothing more, and the places stand in
    /// layers (ruled 2026-11-27: refused as a contradiction while the setting was
    /// `shared`, "one shared axis", it is a true statement once the name says what
    /// the columns are).
    pub fn flow_is_shared(&self) -> bool {
        self.flow.as_ref().is_some_and(|f| f.same_places && !f.layered)
    }

    /// Does this layer read a flow whose places stand in layers worked out from
    /// its links?
    pub fn flow_is_layered(&self) -> bool {
        self.flow.as_ref().is_some_and(|f| f.layered)
    }

    /// Does this layer read its flow's rows as links between one set of places,
    /// the shared flow's reading and the layered flow's alike? Both columns then
    /// name places of either end, which is what a brush and a click on a slot
    /// read.
    pub fn flow_reads_links(&self) -> bool {
        self.flow.as_ref().is_some_and(|f| f.same_places || f.layered)
    }

    /// Attach a `layout` transform naming the two endpoint columns
    /// (`edge * layout(from, to)`). Pairs the transform with its spec exactly
    /// as [`Layer::flow`] does, and for the same reason.
    pub fn layout(mut self, from: &str, to: &str) -> Self {
        self.transforms.push(Transform::Layout);
        self.layout = Some(LayoutSpec {
            from: from.to_string(),
            to: to.to_string(),
            node: String::new(),
        });
        self
    }

    /// Attach a `layout` transform reading a node table (`point * layout(name)`):
    /// one row per node, `key` naming it. Placed by the edges another layer's
    /// two-column `layout` names.
    pub fn node_layout(mut self, key: &str) -> Self {
        self.transforms.push(Transform::Layout);
        self.layout = Some(LayoutSpec { node: key.to_string(), ..LayoutSpec::default() });
        self
    }

    /// Whether this layer reads a node table: a `layout` naming one column.
    pub fn reads_node_table(&self) -> bool {
        self.transforms.contains(&Transform::Layout)
            && self.layout.as_ref().is_some_and(LayoutSpec::reads_nodes)
    }

    /// Attach a `cluster` transform naming the value column and, when the
    /// profiles have more than one entry, the profile column
    /// (`path * cluster(amount, over = nutrient)`). Pairs the transform with
    /// its spec exactly as [`Layer::layout`] does, and for the same reason.
    pub fn cluster(mut self, value: Option<&str>, over: Option<&str>) -> Self {
        self.transforms.push(Transform::Cluster);
        self.cluster = Some(ClusterSpec {
            value: value.map(str::to_string),
            over: over.map(str::to_string),
        });
        self
    }

    /// Attach a `bounds` transform naming its two pre-computed columns
    /// (`interval * bounds(lo, hi)`). Sets both the transform and its spec, the
    /// way `bins`/`jitter_amount` pair a transform with its parameter.
    pub fn bounds(mut self, lower: &str, upper: &str) -> Self {
        self.transforms.push(Transform::Bounds);
        self.bounds = Some(BoundsSpec {
            lower: Some(lower.to_string()), upper: Some(upper.to_string()),
            ..Default::default()
        });
        self
    }

    /// Attach a `partition` transform naming the hierarchy's columns, outermost
    /// first (`zone * partition(group, item, detail)`). Pairs the transform with
    /// its spec exactly as [`Layer::bounds`] does, and for the same reason: both
    /// name columns the mark's extent is read from rather than knobs.
    pub fn partition(mut self, levels: &[&str]) -> Self {
        self.transforms.push(Transform::Partition);
        self.partition = Some(PartitionSpec {
            levels: levels.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        });
        self
    }

    /// The same, **crossed** — the levels alternate axes instead of nesting down
    /// one, which is the mosaic ([`PartitionSpec::cross`]).
    pub fn partition_crossed(mut self, levels: &[&str]) -> Self {
        self = self.partition(levels);
        if let Some(p) = self.partition.as_mut() {
            p.cross = true;
        }
        self
    }

    /// The domain pair a [`Mark::Zone`] takes along the axis a band mark has no
    /// extent on (`zone * bounds(start, end)`). Composes with [`Layer::bounds`]:
    /// call both and the zone is a box, call one and it spans the panel on the
    /// other axis.
    pub fn span(mut self, start: &str, end: &str) -> Self {
        if !self.transforms.contains(&Transform::Bounds) {
            self.transforms.push(Transform::Bounds);
        }
        let mut b = self.bounds.take().unwrap_or_default();
        b.start = Some(start.to_string());
        b.end = Some(end.to_string());
        self.bounds = Some(b);
        self
    }

    /// Divide each cell of the cube's floor along `axis` (`bar * dodge(along = "x")`).
    pub fn dodge_along(mut self, axis: &str) -> Self {
        self.dodge.get_or_insert_with(DodgeSpec::default).along = Some(axis.to_string());
        self
    }

    /// Scale a `jitter`'s spread by `amount` (`point * jitter(0.5)`). A
    /// dimensionless multiplier of the slot-derived default; `None`/absent is 1.0.
    pub fn jitter_amount(mut self, amount: f64) -> Self {
        self.jitter.get_or_insert_with(JitterSpec::default).amount = Some(amount);
        self
    }

    /// Set an explicit bin count for a `bin` transform (`bar * bin(30)`).
    pub fn bins(mut self, n: usize) -> Self {
        self.bin.get_or_insert_with(BinSpec::default).bins = Some(n);
        self
    }

    /// Set an explicit bin width for a `bin` transform (`bar * bin(width = 5)`).
    pub fn bin_width(mut self, w: f64) -> Self {
        self.bin.get_or_insert_with(BinSpec::default).width = Some(w);
        self
    }

    /// Set the two ends of a `range` transform's band, as quantile probabilities
    /// (`interval * range(0.25, 0.75)`). Unset ends are the extremes.
    pub fn band(mut self, low: f64, high: f64) -> Self {
        let s = self.range.get_or_insert_with(RangeSpec::default);
        s.low = Some(low);
        s.high = Some(high);
        self
    }

    /// Set the multiplier on a `deviation` transform (`interval * deviation(2)`).
    pub fn spread(mut self, multiplier: f64) -> Self {
        self.deviation.get_or_insert_with(DeviationSpec::default).multiplier = Some(multiplier);
        self
    }

    /// Set the multiplier on a `standard_error` transform
    /// (`interval * standard_error(2)`).
    pub fn errors(mut self, multiplier: f64) -> Self {
        self.standard_error.get_or_insert_with(DeviationSpec::default).multiplier = Some(multiplier);
        self
    }

    /// Set the probability a `quantile` transform reduces to (`bar * quantile(0.9)`).
    pub fn at_quantile(mut self, p: f64) -> Self {
        self.quantile.get_or_insert_with(QuantileSpec::default).p = Some(p);
        self
    }

    /// Set a constant color for the whole layer (no scale, no legend).
    pub fn style_color(mut self, color: impl Into<String>) -> Self {
        self.style.color = Some(color.into());
        self
    }

    /// Set a constant opacity in `0.0..=1.0` for the whole layer.
    pub fn style_opacity(mut self, opacity: f64) -> Self {
        self.style.opacity = Some(opacity);
        self
    }

    /// Set a constant size in pixels — point radius, or line stroke width.
    pub fn style_size(mut self, size: f64) -> Self {
        self.style.size = Some(size);
        self
    }

    /// Set a constant glyph for the whole layer.
    pub fn style_shape(mut self, shape: impl Into<String>) -> Self {
        self.style.shape = Some(shape.into());
        self
    }

    /// Set one texture for the whole layer — a stroke pattern or a fill texture.
    pub fn style_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.style.pattern = Some(pattern.into());
        self
    }

    /// Set the outline color and width of a filled mark's rim (a bar's border).
    pub fn style_border(mut self, color: impl Into<String>, size: f64) -> Self {
        self.style.border_color = Some(color.into());
        self.style.border_size = Some(size);
        self
    }

    /// Bind a channel to a column name.
    pub fn encode(mut self, channel: Channel, field: impl Into<String>) -> Self {
        self.encodings.insert(channel, ChannelDef::field(field));
        self
    }

    /// Bind a channel to a binding built elsewhere — the general form the
    /// narrower `encode_*` helpers are shorthands for.
    pub fn encode_def(mut self, channel: Channel, def: ChannelDef) -> Self {
        self.encodings.insert(channel, def);
        self
    }

    /// Bind a channel with an explicit scale type.
    pub fn encode_scaled(
        mut self,
        channel: Channel,
        field: impl Into<String>,
        scale: ScaleType,
    ) -> Self {
        self.encodings
            .insert(channel, ChannelDef::field(field).with_scale(scale));
        self
    }

    pub fn transform(mut self, t: Transform) -> Self {
        self.transforms.push(t);
        self
    }

    pub fn data(mut self, name: impl Into<String>) -> Self {
        self.data = Some(name.into());
        self
    }
}

// ---------------------------------------------------------------------------
// AxisSpec — the axis's *furniture*, which is now only its name
//
// It used to carry `tick_count` as well, and that was the wrong home: how many
// ticks an axis gets is a property of the **scale** (§7 declined the same field
// for `theme()` on exactly that ground, and §10 has owned it since). Everything
// answering *how does this channel measure* lives on `ChannelDef` beside `scale`,
// `base` and `limits`, where a binding can write it. Moved 2026-07-26, which is
// also when it first became reachable from any binding at all.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AxisSpec {
    /// Override the auto-derived label. `None` = capitalize the channel's field name.
    pub label: Option<String>,
}

// ---------------------------------------------------------------------------
// LegendLabels — the name written on each legend, as `AxisSpec` is an axis's
// ---------------------------------------------------------------------------

/// The name written at the top of each legend: `color_label("World region")`
/// (ruled 2026-12-04). A legend is the guide of a channel that is not a
/// position, as an axis is a position's, so its name is written the way an
/// axis's is: one word per channel that draws a legend, beside `x_label`,
/// `y_label` and `z_label`. A name is furniture, not part of how the channel
/// maps its column, which is why it is a word of its own and not an argument
/// on `color()`, the line [`AxisSpec`] draws for the axes.
///
/// `None` keeps the default, the column's name capitalized. `Some("")` leaves
/// the name out and keeps the keys, as `x_label("")` leaves out an axis's name
/// and keeps its numbers.
///
/// Every field is skipped on the wire when unset, and the whole struct when
/// all five are, so a plot that names no legend serializes to the JSON it
/// always did, and an engine that predates these words still reads it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegendLabels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<String>,
}

impl LegendLabels {
    /// No legend is named, which is the overwhelmingly common case.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The name written for this channel's legend, if one was. `None` for a
    /// channel that draws no legend, so a caller can ask of any channel.
    pub fn of(&self, channel: &Channel) -> Option<&str> {
        match channel {
            Channel::Color => self.color.as_deref(),
            Channel::Size => self.size.as_deref(),
            Channel::Shape => self.shape.as_deref(),
            Channel::Pattern => self.pattern.as_deref(),
            Channel::Opacity => self.opacity.as_deref(),
            _ => None,
        }
    }

    /// The slot for this channel's name, for the five that draw a legend.
    pub fn slot(&mut self, channel: &Channel) -> Option<&mut Option<String>> {
        match channel {
            Channel::Color => Some(&mut self.color),
            Channel::Size => Some(&mut self.size),
            Channel::Shape => Some(&mut self.shape),
            Channel::Pattern => Some(&mut self.pattern),
            Channel::Opacity => Some(&mut self.opacity),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// PaletteDef — named palette or custom color list
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaletteDef {
    /// No palette named — the renderer picks one from the color column's type:
    /// the categorical default for text, the sequential default for numbers.
    ///
    /// This has to be its own variant rather than defaulting to `Named("gog")`,
    /// because "the user said nothing" and "the user asked for the categorical
    /// palette" want different answers once a continuous column can be colored:
    /// the first should quietly pick a ramp, the second is a mistake worth
    /// reporting.
    Auto,
    Named(String),
    Custom(Vec<String>),
    /// A color bound to each level **by name** — `palette(c(Asia = "tomato",
    /// Europe = "steelblue"))` (spec §10, "A color bound to a level by name").
    ///
    /// `Custom` hands its colors out in the categories' order, which is the
    /// axis's order, so the same list colors a category differently in two plots
    /// whose rows arrive in a different order. Names fix that: a level keeps its
    /// color whatever order the data brings it in, which is what a report placing
    /// two plots side by side needs. It is the same parameter with one more
    /// meaning of its values, so it derives rather than enumerates (§5).
    ///
    /// On the wire it is one object from level to color, `{"levels": {"Asia":
    /// "tomato"}}`: R's named vector, Python's dict, Julia's pairs and
    /// JavaScript's object all arrive as that. `legality` refuses a name that is
    /// not a level of the mapped column and a drawn level left without a name,
    /// so the renderer never has to guess a color for one.
    Levels(LevelColors),
}

impl Default for PaletteDef {
    fn default() -> Self { PaletteDef::Auto }
}

impl PaletteDef {
    /// No palette was written.
    pub fn is_auto(&self) -> bool {
        matches!(self, PaletteDef::Auto)
    }
}

/// The level → color pairs of a named palette, **in the order they were
/// written**.
///
/// A JSON object rather than a list of pairs on the wire, because that is what
/// each binding's own spelling is — a named vector, a dict, an object — and it
/// is what reads back when a person looks at a request. The order is kept even
/// though the legend does not use it (the legend runs in the column's order):
/// a refusal quotes the names back in the order the reader typed them, and a
/// name written twice, which R's named vectors and Julia's pairs can both
/// carry, is visible here as two entries rather than silently collapsed into
/// whichever came last. So this reads the object entry by entry instead of
/// into a map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LevelColors(pub Vec<(String, String)>);

impl LevelColors {
    /// The color named for `level`, if one was. The first entry wins, which only
    /// matters under `GOG_STRICT=0`: a name given twice is refused otherwise.
    pub fn get(&self, level: &str) -> Option<&str> {
        self.0.iter().find(|(l, _)| l == level).map(|(_, c)| c.as_str())
    }
}

impl Serialize for LevelColors {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (level, color) in &self.0 {
            map.serialize_entry(level, color)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for LevelColors {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> serde::de::Visitor<'de> for Pairs {
            type Value = LevelColors;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "an object from level to color")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(self, mut access: M)
                -> Result<LevelColors, M::Error>
            {
                let mut pairs = Vec::new();
                while let Some((level, color)) = access.next_entry::<String, String>()? {
                    pairs.push((level, color));
                }
                Ok(LevelColors(pairs))
            }
        }
        d.deserialize_map(Pairs)
    }
}

// ---------------------------------------------------------------------------
// ThemeSpec — the page, not the ink
// ---------------------------------------------------------------------------

/// Plot furniture: everything on the page that is not the data.
///
/// Spec §7 is the ruling. Each of these maps no column, so each is a *setting* —
/// but none of them belongs to a mark either, which is why they are not
/// `style()`. A layer has no gridlines and a plot has no fill, so the two
/// property sets are disjoint; telling them apart by where they were written
/// would make a sub-expression mean different things in different places, which
/// is Law 6. Position decides *who* a thing applies to, never *what it is*.
///
/// `None` everywhere means "the caller said nothing" and the renderer's own
/// defaults stand — the same distinction [`PaletteDef::Auto`] draws, and for the
/// same reason: said-nothing and asked-for-the-default want different answers the
/// moment a preset can supply one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeSpec {
    /// A named preset, resolved *under* whatever else was set explicitly.
    ///
    /// It travels to the engine as a name rather than being expanded by the
    /// binding, for the usual reason: a rule implemented in a binding is a rule
    /// the other three get wrong (§14). Four bindings expanding one preset is
    /// four chances for them to disagree about what "minimal" means.
    #[serde(default)]
    pub preset: Option<String>,
    /// Which gridlines are drawn: `both` (default), `x`, `y`, `none`.
    ///
    /// `x` means *the gridlines belonging to the x axis*, which run vertically.
    /// Naming them by their axis rather than by their direction is the same
    /// choice `x_label` makes, and it survives `polar()`, where the x axis's
    /// gridlines are spokes and nothing runs vertically at all.
    #[serde(default)]
    pub grid: Option<String>,
    /// The panel's width ÷ height. `Some(1.0)` is a square panel.
    ///
    /// Applied per *panel*, not to the image: a faceted row of circles wants
    /// every circle round, which is a statement about panels. The image keeps
    /// the size it was given and the panels are shrunk and centered inside their
    /// cells, so a ratio never changes what the plot costs to place on a page.
    ///
    /// `"units"` takes the shape from the axes instead (ruled 2026-12-22): one unit
    /// on `x` is drawn as long as one unit on `y`. Ask [`ThemeSpec::shape`] for a
    /// number and [`ThemeSpec::equal_units`] for the word.
    #[serde(default)]
    pub ratio: Option<Ratio>,
    /// Where an axis's *name* sits relative to its axis: `end` (at the axis's
    /// far end, horizontal) or `beside` (centered along it, so the y name turns
    /// through 90 degrees).
    ///
    /// One property for both axes rather than one per axis, because it states a
    /// convention rather than a position — and gog drew a *mixed* one until this
    /// existed, y at its end and x beside its own, which no chapter could explain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    /// Which side of the plot its legends sit on: `right` (the default), `left`,
    /// `top` or `bottom`.
    ///
    /// One property for every legend the plot draws, because it states where the
    /// plot keeps its keys rather than where one key goes. Above or below the
    /// plot a legend is laid across, its keys in a row, which is what frees the
    /// width beside the panel: the forcing case was a clustered heatmap whose key
    /// stood between the tiles and the tree that orders them. There is no
    /// `none`: a channel's own `legend = false` already leaves its key out, and a
    /// second spelling of that would be a second rule to keep in step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend: Option<String>,
    /// Degrees to rotate the x tick labels, counterclockwise from horizontal.
    #[serde(default)]
    pub tick_angle: Option<f64>,
    /// The base of the plot's type scale, in pixels: the tick labels' size, and
    /// the number the other two furniture sizes are derived from.
    ///
    /// **One number, not three, and that is a finding rather than a
    /// simplification.** The renderer's three constants — 11 for tick labels, 13
    /// for axis names and legend titles, 16 for the title — are already one
    /// number on a 1.2 scale, rounded: `round(11 × 1.2) = 13` and
    /// `round(11 × 1.2²) = 16`. So a caller states the base and the ratio supplies
    /// the rest, which is the derivation §5's growth policy asks for; three
    /// separate properties would be ggplot2's `axis.text` / `axis.title` /
    /// `plot.title` enumeration, and §7 exists to refuse exactly that. The residue
    /// — "a big title, everything else normal" — has a direction rather than a
    /// knob: the scale is what keeps a plot looking like one plot.
    ///
    /// `None` leaves the renderer's constants alone, so no plot that did not ask
    /// moves by a pixel. `Some(11.0)` reproduces them exactly, which is what makes
    /// the default *expressible* — the same rule §7 puts on presets.
    ///
    /// Named `font_size` rather than `text_size` (`text` is a **mark**),
    /// `base_size` (ggplot2's word, and `base` is already the log base on
    /// `x(gdp, base = 2)`), or `size` (the channel and the setting both have it).
    /// It does **not** name a typeface: the engine measures text with its own
    /// width table and has no font to choose (§18).
    #[serde(default)]
    pub font_size: Option<f64>,
    /// The panel's fill. Any CSS color the rest of the grammar accepts, which
    /// includes `transparent` — the one some journals ask for, and free here
    /// rather than a property of its own because `is_valid_color` already knew it.
    #[serde(default)]
    pub background: Option<String>,
    /// The **facet strip's** fill: the band above a panel that names the level it
    /// holds. Same vocabulary as [`ThemeSpec::background`], `transparent`
    /// included.
    ///
    /// **It exists because `theme("bw")` was painting something no caller could
    /// reach.** The band was a hard-coded near-gray in four places and
    /// `write_strips` was never even handed the theme, so the journal preset
    /// turned the panel white and left five gray bars floating above it. That
    /// broke this section's own rule — *every preset is only a bundle of
    /// properties a caller could set themselves* — which is why the property and
    /// the preset's new entry are one change rather than two: making `bw` cover
    /// the strip **requires** a property for the strip to be covered by.
    ///
    /// Named `strip` and not `strip_background`, on Law 5's *short beats long
    /// unless short is ambiguous*: read aloud it is "the strip is white", exactly
    /// as `background = "white"` is "the background is white". A strip has one
    /// fill and nothing else a theme can reach, so there is no second reading for
    /// the short name to collide with.
    ///
    /// The **play** strip follows it without being asked. `write_play_strip`
    /// has always been documented as *"deliberately the facet strip's strip: same
    /// band, same fill, same type"*, and a property that moved one and not the
    /// other would make that comment false — Law 2 catching a per-guide exception
    /// before it is written.
    #[serde(default)]
    pub strip: Option<String>,
    /// The **ink** of the strip's label. `None` derives it from the band.
    ///
    /// **The derivation is the reason this is not simply a second knob.**
    /// `theme(strip = "black")` on its own would paint the default near-black
    /// label on a near-black band, printing a panel name nobody can read — a
    /// guide that is silently empty, which §12 forbids. So the ink is chosen by
    /// asking which of the default dark and white actually contrasts more against
    /// the band (`color::better_ink`), and a caller who wants the inverted strip
    /// gets it from the one property they already wrote.
    ///
    /// This field is the override, for the band whose ink is a real choice rather
    /// than a legibility question: a navy strip with gold type. Law 8 — the
    /// derivation must not be a cage.
    ///
    /// A band whose color has no luminance to read (`transparent`, `rgb(…)`)
    /// keeps the default dark ink rather than guessing, which is right for the
    /// case that actually occurs: a transparent band shows the page.
    #[serde(default)]
    pub strip_text: Option<String>,
    /// How the panel is bounded: `full` (a rectangle, `theme_bw`'s look), `axes`
    /// (the default — bottom and left only), `none`.
    ///
    /// Called `frame` and not `border` deliberately. `style(border_color = )`
    /// already means *a mark's rim* — a bar's outline, a point's edge — and
    /// reusing the word one scope up for the panel's rectangle is exactly the
    /// double meaning §13 exists to catch. A frame is what surrounds the picture;
    /// a border is what a shape is drawn with.
    #[serde(default)]
    pub frame: Option<String>,
    /// Draw the plot as if by hand: bent, thicker lines, solid shapes inside a black
    /// outline, and words in handwritten capitals (ruled 2026-12-22; until then only
    /// the lines bent).
    ///
    /// It changes how the whole plot is drawn and never what it says, so it is the
    /// page's, like `frame`, rather than one layer's `style()`. The letters are
    /// outlines the engine holds and measures itself, so it still names no typeface
    /// (§18), and `font_size` starts at [`SKETCH_FONT_SIZE`].
    ///
    /// No amount: one pen, chosen by drawing several side by side. `true` keeps this
    /// meaning if an amount is ever asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<bool>,
    /// How much room the plot asks for, in pixels. `None` takes the canvas.
    ///
    /// **One meaning in two contexts, which is Law 6 and the reason this is a
    /// theme property rather than a composition argument.** Alone, a plot's width
    /// and height are the image's; composed onto a page, they are its *cell's* —
    /// and the sentence that says a marginal histogram is 120px tall is the same
    /// sentence either way. Siblings that ask for nothing split what is left, so
    /// the common page (nobody asks) divides evenly.
    ///
    /// Separate from [`ThemeSpec::ratio`], which is a statement about the *panel*
    /// and deliberately never resizes the image: a ratio shrinks the panel inside
    /// the room it was given, this decides how much room that is.
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// The size of each **panel**, in pixels, where `width` and `height` are the
    /// image's (ruled 2026-12-21). The image grows or shrinks around the panels
    /// until each is this size, so two plots with different legends, titles or
    /// tick labels draw panels of one size, and a faceted plot's panels are each
    /// this size however many there are. Stated with `width` (or `height`) it is
    /// refused, since one plot cannot keep both; with `ratio`, one gives the other.
    /// Measured by drawing (`plot::canvas_for`), since what surrounds a panel is
    /// known only once it is laid out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_height: Option<f64>,
    /// The space between a page's plots, in px (ruled 2026-10-09). A page's own
    /// property, like its size: its subject is the figure, not a panel, so a single
    /// plot refuses it. Unset, it is the gap of the page this one is nested in, else
    /// [`PAGE_GAP`]: one gap written on a whole figure spaces every row and column
    /// in it. That is no cascade into the plots, whose panels it never touches.
    #[serde(default)]
    pub gap: Option<f64>,
}

/// The presets, and the whole list. Adding one is growth-policy paperwork, not a
/// free-for-all — which is the difference between this and a hundred arguments.
pub const THEME_PRESETS: &[&str] = &["gog", "minimal", "bw", "sketch"];

/// The base text size of a plot drawn by hand, where an ordinary one starts at 11.
pub const SKETCH_FONT_SIZE: f64 = 16.0;

/// The panel's default fill, and the frame's color. `PANEL_BG` is a hair off
/// white; `"bw"` is the preset that takes it the rest of the way.
pub const THEME_FRAME_COLOR: &str = "#5a5a64";

/// What sets a panel's shape: a number, its width divided by its height, or the word
/// `"units"`, which draws one unit on `x` as long as one on `y` (ruled 2026-12-22).
/// Any other word is kept as written, so the refusal can quote it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ratio {
    Of(f64),
    Named(String),
}

/// The one word `theme(ratio = )` takes.
pub const RATIO_UNITS: &str = "units";

impl From<f64> for Ratio {
    fn from(r: f64) -> Ratio { Ratio::Of(r) }
}

impl ThemeSpec {
    /// The panel's width ÷ height, where the sentence gives it as a number.
    pub fn shape(&self) -> Option<f64> {
        match self.ratio {
            Some(Ratio::Of(r)) => Some(r),
            _ => None,
        }
    }

    /// Whether the panel takes its shape from its axes, `theme(ratio = "units")`.
    pub fn equal_units(&self) -> bool {
        matches!(&self.ratio, Some(Ratio::Named(w)) if w == RATIO_UNITS)
    }

    /// The effective theme: the caller's own values over the preset's.
    ///
    /// A preset a caller cannot adjust sends them back to asking for knobs, which
    /// is the failure spec §7 exists to prevent — so `theme("minimal", ratio = 1)`
    /// takes the preset's gridlines and the caller's ratio.
    ///
    /// **Every preset is only a bundle of properties a caller could set
    /// themselves**, which is the rule that keeps a preset from becoming a hidden
    /// vocabulary: `theme("bw")` is `theme(background = "white", frame = "full")`
    /// and can be written either way.
    pub fn resolved(&self) -> ThemeSpec {
        let mut out = self.clone();
        match self.preset.as_deref() {
            Some("minimal") => {
                if out.grid.is_none() { out.grid = Some("none".to_string()); }
            }
            // `theme_bw`'s look, and the name is the misleading part of it: what
            // goes black and white is the *furniture*, never the data. A white
            // panel inside a full rectangle is what a journal figure is usually
            // asked for.
            // The strip joined 2026-07-28, and the preset was **wrong without
            // it** rather than merely incomplete: a white panel under a gray
            // band is not the journal look, and the gray reproduces badly in
            // print, which is the one place this preset is for. The framed panel
            // does the separating a tinted band was doing on screen.
            Some("bw") => {
                if out.background.is_none() { out.background = Some("white".to_string()); }
                if out.frame.is_none() { out.frame = Some("full".to_string()); }
                if out.strip.is_none() { out.strip = Some("white".to_string()); }
            }
            // A plot drawn by hand on white paper: the pen, no gridlines (a hand
            // does not rule them), and a white panel. Matplotlib's `plt.xkcd()`
            // sets the same.
            Some("sketch") => {
                if out.sketch.is_none() { out.sketch = Some(true); }
                if out.grid.is_none() { out.grid = Some("none".to_string()); }
                if out.background.is_none() { out.background = Some("white".to_string()); }
            }
            _ => {}
        }
        // Handwritten capitals are three quarters as tall as a typeface's at one size,
        // so the words of a sketch start larger. Of the pen and not of the preset, or
        // `theme(sketch = true)` alone would write small.
        if out.sketched() && out.font_size.is_none() {
            out.font_size = Some(SKETCH_FONT_SIZE);
        }
        out
    }

    /// Is the plot drawn by hand, `theme(sketch = true)`?
    pub fn sketched(&self) -> bool {
        self.sketch == Some(true)
    }

    /// The panel's fill, defaulting to the renderer's own.
    pub fn background_or(&self, fallback: &str) -> String {
        self.background.clone().unwrap_or_else(|| fallback.to_string())
    }

    /// The strip band's fill, defaulting to the renderer's own.
    pub fn strip_or(&self, fallback: &str) -> String {
        self.strip.clone().unwrap_or_else(|| fallback.to_string())
    }

    /// Does the panel get a full rectangle rather than the two axis lines?
    pub fn frame_is_full(&self) -> bool {
        self.frame.as_deref() == Some("full")
    }

    /// Is the panel bounded at all?
    pub fn frame_drawn(&self) -> bool {
        self.frame.as_deref() != Some("none")
    }

    /// Does the x axis draw gridlines? (In the flat space they run vertically.)
    pub fn grid_x(&self) -> bool {
        matches!(self.grid.as_deref(), None | Some("both") | Some("x"))
    }

    /// Does the y axis draw gridlines? (In the flat space they run horizontally.)
    pub fn grid_y(&self) -> bool {
        matches!(self.grid.as_deref(), None | Some("both") | Some("y"))
    }
}

// ---------------------------------------------------------------------------
// FacetSpec — small multiples: which columns split the plot into panels
//
// Faceting is Wilkinson's "frames of frames": the facet variable's categories
// form an outer frame whose cells each hold a copy of the inner x/y frame.
// It is written with operators, not an encoding — `plot | facet(cyl)` puts
// panels side by side, `plot / facet(drv)` stacks them, both together cross
// into a grid — because a facet variable is a property of the *plot's* frame,
// not of any one layer or channel.
//
// The grid is a **crossing** in Wilkinson's sense: every row × column
// combination gets a panel, and a combination with no rows still gets an empty
// one, because the frame says the combination is possible even when this data
// has no example of it. (His nesting — draw only the combinations that exist —
// is a different operation, not claimed by these operators: `within` asks for it.)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacetSpec {
    /// Column whose categories run across the page, one panel column each.
    #[serde(default)]
    pub col: Option<String>,
    /// Column whose categories run down the page, one panel row each.
    #[serde(default)]
    pub row: Option<String>,
    /// How many panels before the ribbon turns — `facet(g, wrap = 4)`.
    ///
    /// A one-dimensional facet is a line of panels, and past about six of them
    /// each is narrower than the tick labels under it. This folds the line into
    /// a rectangle. **Which way the line runs is not stated here**: `|` runs
    /// across and `/` runs down, so the operator that made the facet already
    /// said it, and `wrap` only says where the line breaks. That is one number
    /// where ggplot2 has `nrow` *and* `ncol`, and it cannot contradict itself.
    ///
    /// Meaningless on a crossing, which already fills a rectangle —
    /// `legality::check_facet` refuses it there rather than picking a reading.
    #[serde(default, deserialize_with = "count::deserialize", skip_serializing_if = "Option::is_none")]
    pub wrap: Option<usize>,
    /// The column the facet's column is nested in — `facet(country, within =
    /// continent)` (spec §11, Wilkinson's *nesting*).
    ///
    /// A crossing draws every pair of two columns, and a pair with no rows is an
    /// empty panel. That empty panel is information when the pair could have had
    /// rows (no country of 50 million in Oceania), and only noise when it never
    /// could (Brazil is never in Asia). Nesting draws the pairs that exist: each
    /// value of `within` holds the facet column's values that occur with it. The
    /// operator places the inner panels as it always does, and the outer values
    /// run the other way: with `|`, one line of panels per outer value, each named
    /// once by a strip across it; with `/`, one column each. `|` and `/` without
    /// `within` still cross, so no sentence that crosses changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
}

// ---------------------------------------------------------------------------
// BrushDef — a bound on one column's values, which the reader may move
//
// The selection is a **predicate over rows**, and this is how a sentence states
// one: not as a region on the screen but as a bound on a *column*. Everything
// else follows from that choice.
//
// It is hand-writable, so a brush has an honest printed form — `at` says where
// the selection opens exactly as `SpaceView`'s two angles say where a cube
// opens, and the mouse takes the reader anywhere else from there. It needs no
// names and no cross-references: two composed plots respond to one bound because
// they name the same column, which is Bind-Once's world already. And it survives
// every context a sub-expression can appear in, because "gdp is bounded" is true
// of the layer alone, layered, faceted, played and composed (Law 6).
//
// **A brush highlights; it never filters.** Filtering rows before the statistics
// run is what `limits` does, so a brush that filtered would be `limits` with a
// mouse on it — the double meaning §13 exists to catch. The two are the same
// shape and different operations, and the pipeline position is what tells them
// apart: `limit_cut` runs before the transform, a brush after the picture is
// composed. Spec §15.
//
// Nothing selected is the resting state, and it is what a still page shows: with
// neither `at` nor `levels` the plot draws exactly as it would with no brush at
// all, byte for byte, the same way an unplayed plot carries no timing.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrushDef {
    /// The column the bound is read on.
    ///
    /// **Empty means the positions this plot binds**, which is bare `brush` —
    /// the founding sentence's spelling, and the one that lets a reader select a
    /// region without the author having decided in advance which columns they
    /// were allowed to explore. It is a *declaration* rather than a bound: it
    /// says both positions are selectable and nothing is selected yet, and the
    /// reader's first drag replaces it with one bound per axis. So it never
    /// carries `at` — there is no single axis for one to belong to, and naming a
    /// column is how you say which axis you meant.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub field: String,
    /// Where the selection opens on a column that measures, in the column's own
    /// units. `None` means nothing is selected yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Which slots are selected on a column of categories. The counterpart of
    /// `at`, and never written beside it: which of the two applies is decided by
    /// the *column's type*, exactly as the column decides whether `color` hands
    /// out a palette or a ramp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<String>>,
}

impl BrushDef {
    pub fn new(field: impl Into<String>) -> Self {
        Self { field: field.into(), at: None, levels: None }
    }

    /// Bare `brush`: the plot's bound positions, nothing selected yet.
    pub fn positions() -> Self {
        Self { field: String::new(), at: None, levels: None }
    }

    /// Is this the bare form — a region the reader may draw, rather than a
    /// bound on one named column?
    pub fn is_positions(&self) -> bool {
        self.field.is_empty()
    }

    /// Where the selection opens, on a column that measures.
    pub fn at(mut self, lo: f64, hi: f64) -> Self {
        self.at = Some([lo, hi]);
        self
    }

    /// Which slots are selected, on a column of categories.
    pub fn levels(mut self, levels: Vec<String>) -> Self {
        self.levels = Some(levels);
        self
    }

    /// Has the reader selected anything? A brush that has not is the resting
    /// state, and the renderer skips its whole two-pass path for it — the
    /// `nframes < 2` discipline, which is what keeps an unbrushed plot's bytes
    /// exactly what they were before this type existed.
    pub fn is_resting(&self) -> bool {
        self.at.is_none() && self.levels.is_none()
    }
}

// ---------------------------------------------------------------------------
// RegionDef — a free shape the reader traced, and the one value no human types
//
// A `BrushDef` is a bound on one column and a person can write it down. This is
// the other half of the same selection, and it exists because a reader asked to
// pick out a group that is not a rectangle.
//
// **There is no atom for it, and there never will be.** `lasso` was struck from
// the kernel for one decisive reason: its region can only be stated as a vertex
// list, so it has no honest printed form, and every other page of this project
// says a specification is something you can write down. That argument is about a
// *word*. It does not reach a *gesture*: nothing new is typed, nothing new is
// printed, and a reader tracing an outline changes what they are looking at
// rather than what the plot claims about the data — which is the test that put
// rotate, pan and zoom on the medium's side already.
//
// So this field is written by the browser and by nothing else. Three properties
// keep that honest, and the third is the one that keeps the door from widening:
//
// 1. It is stated in the **columns' own units**, never in pixels, so it survives
//    a resize, a facet, a log axis and a second backend. Law 9 asks the IR to
//    encode the visual rather than one backend's draw commands, and a polygon in
//    data space is a visual fact. A list of screen positions would not be.
// 2. It is **absent from every specification a person writes**, so a saved or
//    printed plot carries the bound its sentence named and nothing more.
// 3. It is skipped on the wire when there is none, so a plot that was never
//    lassoed serializes to exactly the JSON it always did.
//
// Two boundaries fall out of the predicate rather than being chosen. A region
// tests a row's two position **values**, exactly as a bound tests one, so the
// containment question a polygon seems to raise — is a rectangle inside if its
// center is, or any corner? — never arises: nothing here looks at drawn
// geometry. And a **category has no half**, so a region is not offered where
// either axis measures categories; there the drag stays a rectangle and selects
// whole slots.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionDef {
    /// The column the horizontal position measures.
    pub x: String,
    /// The column the vertical position measures.
    pub y: String,
    /// The outline, as `[x, y]` pairs in those two columns' own units. The shape
    /// closes on its first vertex; the last one need not repeat it.
    #[serde(default)]
    pub path: Vec<[f64; 2]>,
}

impl RegionDef {
    pub fn new(x: impl Into<String>, y: impl Into<String>, path: Vec<[f64; 2]>) -> Self {
        Self { x: x.into(), y: y.into(), path }
    }

    /// Fewer than three vertices bound no area at all, so nothing is selected —
    /// the same resting state a brush with no `at` is in.
    pub fn is_resting(&self) -> bool {
        self.path.len() < 3 || self.x.is_empty() || self.y.is_empty()
    }

    /// Is this point inside the outline?
    ///
    /// Ray casting, counting the edges a ray to the right crosses: odd is
    /// inside. Fifteen lines and no dependency, which is the whole reason a
    /// polygon was affordable here once the two-pass draw existed.
    pub fn holds(&self, x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let mut inside = false;
        let n = self.path.len();
        for i in 0..n {
            let [ax, ay] = self.path[i];
            let [bx, by] = self.path[(i + 1) % n];
            // Does this edge span the ray's height? The half-open test is what
            // stops a vertex exactly on the ray being counted twice.
            if (ay > y) != (by > y) {
                let cross = ax + (y - ay) / (by - ay) * (bx - ax);
                if x < cross {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

// ---------------------------------------------------------------------------
// PlotSpec — the top-level plot specification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlotSpec {
    /// Name of the default data table (resolved from the caller's data registry).
    #[serde(default)]
    pub data: Option<String>,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub coord: CoordSpace,
    #[serde(default)]
    pub title: Option<String>,
    /// A second line under the title, smaller and lighter: what the plot shows
    /// or where its numbers stop, said once rather than packed into the title.
    /// Skipped on the wire when unset, so every spec without one is unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// A small line at the bottom of the picture, lined up with the left side of
    /// the panel: the source of the numbers, as a printed figure carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default)]
    pub x_axis: AxisSpec,
    #[serde(default)]
    pub y_axis: AxisSpec,
    /// The third position's axis. Present for the same reason `z` is a channel
    /// and not a mode: the positions are a family of three, and giving two of
    /// them a label override and not the third is the per-channel exception
    /// Law 1 exists to catch. Read only in 3-D — a `z_label` on a flat plot
    /// labels an axis that is not drawn, which `check_space` reports.
    #[serde(default)]
    pub z_axis: AxisSpec,
    /// The name written on each legend ([`LegendLabels`]), set by
    /// `color_label()` and its four siblings. Skipped on the wire when empty.
    #[serde(default, skip_serializing_if = "LegendLabels::is_empty")]
    pub legend_labels: LegendLabels,
    /// Coordinate-space encodings, written before any mark — the default column
    /// for every layer that does not name its own (see [`PlotSpec::position_for`]).
    ///
    /// The *axis* is shared whatever these say; only which column a layer reads
    /// for it can be local.
    #[serde(default)]
    pub x: Option<ChannelDef>,
    #[serde(default)]
    pub y: Option<ChannelDef>,
    #[serde(default)]
    pub z: Option<ChannelDef>,
    /// Plot-scoped non-positional channels — written before any mark, and so
    /// applying to every layer that can accept them.
    ///
    /// Scope is decided by position, not by the channel's identity — `x`/`y`/`z`
    /// included. A channel written ahead of the marks is plot-scoped and reaches
    /// every layer that can accept it; one written after a mark binds to that
    /// mark alone. A layer that binds the channel itself wins — the same
    /// nearest-wins rule that governs `data()`.
    ///
    /// This comment used to say `x`/`y`/`z` were *always* plot-scoped "because
    /// every layer shares the axes". Half of that is true and stays: every layer
    /// does share the axes. But sharing an axis never required every table to
    /// spell its column the same way, and conflating the two is what stopped a
    /// second `data()` from naming its own positions (spec §8).
    #[serde(default, deserialize_with = "deserialize_encodings")]
    pub channels: HashMap<Channel, ChannelDef>,
    /// Optional ordering for the categorical axis, whichever axis carries it.
    /// `None` = data order (first-appearance).
    #[serde(default)]
    pub order: Option<OrderSpec>,
    /// Categorical color palette. Default: "gog" (20-color).
    #[serde(default)]
    pub palette: PaletteDef,
    /// Small multiples — panels split by the categories of a column.
    #[serde(default)]
    pub facet: Option<FacetSpec>,
    /// The reader's selections — a bound per column, dimming the rows outside
    /// it. Plot-scoped rather than per-layer, because a predicate over rows is
    /// a fact about the data and every layer reading that column answers to it.
    ///
    /// Empty is the overwhelmingly common case and is skipped on the wire, so a
    /// spec that names no brush serializes to exactly the JSON it always did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brush: Vec<BrushDef>,
    /// The free shape a reader traced, if one has been. Written by a gesture and
    /// by nothing else, so it is absent from every specification a person can
    /// write down — which is what lets the engine test an outline without the
    /// grammar gaining a word that could not be printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<RegionDef>,
    /// Columns the card lists after the ones the sentence binds: the card a
    /// pointer shows beside a mark, the stamp a click leaves, and the row table
    /// of a selection (ruled 2026-12-04). Choosing what the card lists is the
    /// author's statement, so it is written in the sentence, while the card
    /// itself stays the page's. Read, never mapped: a gap in one of these
    /// columns drops no row, so they join [`PlotSpec::columns_read`] and not
    /// [`PlotSpec::mapped_fields`]. Nothing in a still picture changes.
    ///
    /// Empty is skipped on the wire, so a plot that names no card serializes to
    /// the JSON it always did, and an engine that predates the word still reads it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card: Vec<String>,
    /// Plot furniture — the page rather than the ink. Spec §7.
    #[serde(default)]
    pub theme: ThemeSpec,
}

/// What a row of one table needs to be drawn ([`PlotSpec::row_needs`]).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RowNeeds {
    /// A row with no value here is left out.
    pub place: std::collections::HashSet<String>,
    /// A row with no value here is kept: its region is drawn with no data, or no name.
    pub look: std::collections::HashSet<String>,
}

impl RowNeeds {
    /// What a row needs of several plots at once: a page's plots share its tables.
    pub fn joined(mut self, other: RowNeeds) -> Self {
        self.place.extend(other.place);
        self.look.extend(other.look);
        self.look.retain(|c| !self.place.contains(c));
        self
    }
}

impl PlotSpec {
    pub fn new() -> Self {
        Self {
            data: None,
            layers: Vec::new(),
            coord: CoordSpace::default(),
            title: None,
            subtitle: None,
            caption: None,
            x_axis: AxisSpec::default(),
            y_axis: AxisSpec::default(),
            z_axis: AxisSpec::default(),
            legend_labels: LegendLabels::default(),
            x: None,
            y: None,
            z: None,
            channels: HashMap::new(),
            order: None,
            palette: PaletteDef::default(),
            facet: None,
            brush: Vec::new(),
            region: None,
            card: Vec::new(),
            theme: ThemeSpec::default(),
        }
    }

    /// The column names whose absence makes a *row* unplottable — every channel
    /// binding (the plot-scoped `x`/`y`/`z` and `channels`, and every layer's own
    /// encodings) plus the facet columns that assign a row to a panel.
    ///
    /// The wire boundary drops a row only when one of *these* is missing in it, asked
    /// of the table the row is in ([`PlotSpec::row_needs`]),
    /// the way a plot drops on the aesthetics it actually uses: a real dataset
    /// like penguins carries `NA` in columns a given plot never touches, and
    /// dropping a row for a missing value it does not read would be a silent lie
    /// about n. `order` is excluded — a missing sort key sorts to an end, it does
    /// not unplace the row — and so is `data`, which names a table, not a column.
    ///
    /// **`brush` is excluded too, and for a stronger reason than `order`'s.** A
    /// brush places nothing, so a missing value in a brushed column leaves the
    /// row exactly where it was and merely outside the selection. Counting it
    /// here would drop rows the moment a reader brushed, which would make n
    /// depend on the mouse — and would break the promise that a plot with
    /// nothing selected draws exactly what it drew before the brush was written.
    ///
    /// **A nested facet's outer column (`within`) is excluded as well.** It only
    /// groups the panels: an inner value whose outer value is missing still gets
    /// its panel, in a last group with no name, so a missing outer value unplaces
    /// no row.
    pub fn mapped_fields(&self) -> std::collections::HashSet<String> {
        let mut fields = std::collections::HashSet::new();
        for def in [self.x.as_ref(), self.y.as_ref(), self.z.as_ref()].into_iter().flatten() {
            fields.insert(def.field.clone());
        }
        for def in self.channels.values() {
            fields.insert(def.field.clone());
        }
        for layer in &self.layers {
            for def in layer.encodings.values() {
                fields.insert(def.field.clone());
            }
        }
        if let Some(f) = &self.facet {
            fields.extend(f.col.iter().chain(f.row.iter()).cloned());
        }
        fields
    }

    /// The column whose regions this `text` layer names, or `None` for a layer that
    /// writes one label for each row (ruled 2026-12-23).
    ///
    /// **On a map or a globe, `text + group(country)` names each country once**, inside
    /// its outline. `group` says which rows are one region, as it does for a `zone`; a
    /// country is a hundred rows there, and a label for each was a hundred copies of its
    /// name along the coast.
    ///
    /// A `group` written for the whole plot reaches the labels only where a `zone`
    /// fills the same table by it. Labels from a table of their own, one row for each
    /// city, are not a country's outline, though they may hold its name.
    pub fn names_regions<'a>(&'a self, layer: &'a Layer) -> Option<&'a str> {
        let on_earth = matches!(self.coord, CoordSpace::Map(_) | CoordSpace::Globe(_));
        if !on_earth || layer.mark != Mark::Text || layer.transforms.iter().any(|t| *t != Transform::Repel) {
            return None;
        }
        if let Some(own) = layer.encodings.get(&Channel::Group) {
            return Some(&own.field);
        }
        let plot = self.channels.get(&Channel::Group)?;
        let table = |l: &'a Layer| l.data.as_ref().or(self.data.as_ref());
        self.layers.iter()
            .any(|l| l.mark == Mark::Zone && l.transforms.is_empty() && table(l) == table(layer)
                && l.encodings.get(&Channel::Group).map_or(true, |own| own.field == plot.field))
            .then_some(plot.field.as_str())
    }

    /// Which columns a row of `table` cannot be drawn without, and which leave it only
    /// without a color or a name (ruled 2026-12-23).
    ///
    /// **The needs are the table's own.** Every layer's columns were counted against
    /// every table, so on a map of points colored by life expectancy the land beneath
    /// them lost each country with no `life` in the *land's* table, which the land
    /// never reads.
    ///
    /// **A country with no value is still on the map.** Its outline places it, and only
    /// its color is missing, so its rows stay and it is drawn as plain land with a "no
    /// data" key. Left out, it was a hole in the land that read as sea. It holds while
    /// the color of regions is the column's one use in the table: a column that also
    /// places a row, splits the panels or sizes a dot is needed as it always was.
    ///
    /// The labels that name those regions follow it: `label(life)` writes nothing on a
    /// country with no `life`, and the country stays.
    pub fn row_needs(&self, table: &str) -> RowNeeds {
        let mut needs = RowNeeds::default();
        let reads = |l: &Layer| l.data.as_ref().or(self.data.as_ref()).map_or(true, |t| t == table);
        if !self.layers.is_empty() && !self.layers.iter().any(reads) {
            return needs;
        }
        needs.place.extend([self.x.as_ref(), self.y.as_ref(), self.z.as_ref()].into_iter().flatten()
            .map(|d| d.field.clone()));
        needs.place.extend(self.channels.iter().filter(|(c, _)| **c != Channel::Color).map(|(_, d)| d.field.clone()));
        if let Some(f) = &self.facet {
            needs.place.extend(f.col.iter().chain(f.row.iter()).cloned());
        }
        for layer in self.layers.iter().filter(|l| reads(l)) {
            if self.names_regions(layer).is_some() {
                let looks = |c: &Channel| !matches!(c, Channel::X | Channel::Y | Channel::Group | Channel::Play);
                for (c, d) in self.channels.iter().chain(&layer.encodings) {
                    if looks(c) { &mut needs.look } else { &mut needs.place }.insert(d.field.clone());
                }
                continue;
            }
            needs.place.extend(layer.encodings.iter().filter(|(c, _)| **c != Channel::Color).map(|(_, d)| d.field.clone()));
            let region = layer.mark == Mark::Zone && layer.transforms.is_empty()
                && (layer.encodings.contains_key(&Channel::Group) || self.channels.contains_key(&Channel::Group));
            if let Some(d) = layer.encodings.get(&Channel::Color).or_else(|| self.channels.get(&Channel::Color)) {
                if region { &mut needs.look } else { &mut needs.place }.insert(d.field.clone());
            }
        }
        if self.layers.is_empty() {
            needs.place.extend(self.channels.values().map(|d| d.field.clone()));
        }
        needs.look.retain(|c| !needs.place.contains(c));
        needs
    }

    /// **Every column the engine can read for this plot**: `mapped_fields` and the
    /// columns it leaves out on purpose (`order`, `brush`, `card`, a lasso's
    /// `region`, a nested facet's `within`), and the columns a transform names in
    /// its own arguments (`bounds`, `partition`, `flow`, `layout`, `cluster`). Read
    /// off the typed spec, so a word the spec uses for something else (a key such as
    /// `label` or `title`, a mark's name, a title's text) is never taken for a
    /// column. This is the set a page and a `save_json()` file carry (`wire::prune`),
    /// and a column the engine reads must be in it, or the browser draws a different
    /// plot, or refuses one the book drew. Two checks hold it to that: the tests
    /// beside `prune`, and the book sweep in `py-pkg/gog/tests/book_parity/extract.R`,
    /// which draws every plot in the book again from its pruned request and fails
    /// when one draws differently.
    pub fn columns_read(&self) -> std::collections::HashSet<String> {
        let mut fields = self.mapped_fields();
        fields.extend(self.order.iter().map(|o| o.field.clone()));
        fields.extend(self.brush.iter().map(|b| b.field.clone()));
        fields.extend(self.card.iter().cloned());
        // Read to group the panels, and refused when it is not in the table, so a
        // page without it refused the plot the book drew.
        if let Some(w) = self.facet.as_ref().and_then(|f| f.within.as_ref()) {
            fields.insert(w.clone());
        }
        if let Some(r) = &self.region {
            fields.insert(r.x.clone());
            fields.insert(r.y.clone());
        }
        for layer in &self.layers {
            if let Some(b) = &layer.bounds {
                fields.extend([&b.lower, &b.upper, &b.start, &b.end].into_iter().flatten().cloned());
            }
            if let Some(p) = &layer.partition {
                fields.extend(p.levels.iter().cloned());
            }
            if let Some(f) = &layer.flow {
                fields.extend(f.stages.iter().cloned());
            }
            if let Some(l) = &layer.layout {
                fields.extend([&l.from, &l.to, &l.node].into_iter()
                    .filter(|c| !c.is_empty()).cloned());
            }
            if let Some(c) = &layer.cluster {
                fields.extend([&c.value, &c.over].into_iter().flatten().cloned());
            }
        }
        fields
    }

    /// Facet into panel columns by a category column — the `|` operator.
    pub fn facet_col(mut self, field: impl Into<String>) -> Self {
        let mut f = self.facet.unwrap_or_default();
        f.col = Some(field.into());
        self.facet = Some(f);
        self
    }

    /// Facet into panel rows by a category column — the `/` operator.
    pub fn facet_row(mut self, field: impl Into<String>) -> Self {
        let mut f = self.facet.unwrap_or_default();
        f.row = Some(field.into());
        self.facet = Some(f);
        self
    }

    /// Fold the ribbon of panels after `n` of them — `facet(g, wrap = n)`.
    pub fn facet_wrap(mut self, n: usize) -> Self {
        let mut f = self.facet.unwrap_or_default();
        f.wrap = Some(n);
        self.facet = Some(f);
        self
    }

    /// Nest the facet's column in another — `facet(g, within = k)`.
    pub fn facet_within(mut self, field: impl Into<String>) -> Self {
        let mut f = self.facet.unwrap_or_default();
        f.within = Some(field.into());
        self.facet = Some(f);
        self
    }

    /// Bind a plot-scoped channel — shared by every layer that can accept it.
    pub fn channel(mut self, channel: Channel, field: impl Into<String>) -> Self {
        self.channels.insert(channel, ChannelDef::field(field));
        self
    }

    pub fn data(mut self, name: impl Into<String>) -> Self {
        self.data = Some(name.into());
        self
    }

    /// Bind the x-axis to a column name.  Plot-scoped: shared by all layers.
    pub fn x(mut self, field: impl Into<String>) -> Self {
        self.x = Some(ChannelDef::field(field));
        self
    }

    /// Bind the y-axis to a column name.  Plot-scoped: shared by all layers.
    pub fn y(mut self, field: impl Into<String>) -> Self {
        self.y = Some(ChannelDef::field(field));
        self
    }

    /// Bind the z-axis to a column name.  Plot-scoped: shared by all layers.
    pub fn z(mut self, field: impl Into<String>) -> Self {
        self.z = Some(ChannelDef::field(field));
        self
    }

    /// Bind the x-axis with an explicit scale — `x(gdp, scale = "log")`.
    pub fn x_scaled(mut self, field: impl Into<String>, scale: ScaleType) -> Self {
        self.x = Some(ChannelDef::field(field).with_scale(scale));
        self
    }

    /// Bind the y-axis with an explicit scale.
    pub fn y_scaled(mut self, field: impl Into<String>, scale: ScaleType) -> Self {
        self.y = Some(ChannelDef::field(field).with_scale(scale));
        self
    }

    /// Bind the x-axis with a stated domain — `x(hour, limits = c(0, 24))`.
    pub fn x_limited(mut self, field: impl Into<String>, lo: Option<f64>, hi: Option<f64>) -> Self {
        self.x = Some(ChannelDef::field(field).with_limits(lo, hi));
        self
    }

    /// Bind the y-axis with a stated domain.
    pub fn y_limited(mut self, field: impl Into<String>, lo: Option<f64>, hi: Option<f64>) -> Self {
        self.y = Some(ChannelDef::field(field).with_limits(lo, hi));
        self
    }

    /// Bind the z-axis with an explicit scale.
    pub fn z_scaled(mut self, field: impl Into<String>, scale: ScaleType) -> Self {
        self.z = Some(ChannelDef::field(field).with_scale(scale));
        self
    }

    /// Bind the x-axis to a log scale on an explicit base.
    pub fn x_log_base(mut self, field: impl Into<String>, base: f64) -> Self {
        self.x = Some(ChannelDef::field(field).with_scale(ScaleType::Log).with_base(base));
        self
    }

    /// Bind the y-axis to a log scale on an explicit base.
    pub fn y_log_base(mut self, field: impl Into<String>, base: f64) -> Self {
        self.y = Some(ChannelDef::field(field).with_scale(ScaleType::Log).with_base(base));
        self
    }

    pub fn layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }

    // -----------------------------------------------------------------------
    // Where a position comes from
    //
    // Every layer shares the axes; what a shared axis never required is that
    // every table spell its column the same way. So a position binding resolves
    // like `data()` does — nearest wins — and the two questions below are the
    // only two anyone asks about it (spec §8).
    // -----------------------------------------------------------------------

    /// The column *this layer* reads for a position channel: its own if it names
    /// one, **otherwise the axis's**.
    ///
    /// The fallback is not the plot's binding but [`axis_def`](Self::axis_def),
    /// and the difference is the whole rule. A position written after a mark
    /// binds to that mark — position decides scope, for `x`/`y`/`z` as for every
    /// other channel — but `point + x(gdp) + y(life) + line` must still draw a
    /// line, and it does, because a layer that names no position of its own
    /// reads the one the axis goes by. Without that, the book's dominant idiom
    /// (317 expressions write `mark + x(…)`) would silently leave every later
    /// layer unplaced.
    ///
    /// So: one coordinate space, one scale, one set of ticks; only *which column
    /// of this layer's table* supplies the values is local. A layer naming its
    /// own *scale* would be a second axis, which §18 refuses —
    /// `check_layer_position` enforces that.
    pub fn position_for<'a>(&'a self, layer: &'a Layer, channel: &Channel) -> Option<&'a ChannelDef> {
        // A layer on the cube's floor reads no `z`: the floor is its height, so
        // neither the plot's `z` nor one of its own reaches it (spec §15). One of
        // its own that differs from the axis would be discarded, and
        // `legality::check_floor` refuses it, reading the layer's encodings directly.
        if *channel == Channel::Z && layer.on_floor() {
            return None;
        }
        if matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            if let Some(def) = layer.encodings.get(channel) {
                return Some(def);
            }
        }
        // On the globe, `z` is the radius and only a `bar` reads it — the
        // spike's measure. A coastline layer beside the spikes is whole
        // without that column, so the plot's `z` does not reach it: handing it
        // over would send the missing-column check after a column the layer's
        // table rightly does not carry.
        if *channel == Channel::Z
            && matches!(self.coord, CoordSpace::Globe(_))
            && layer.mark != Mark::Bar
        {
            return None;
        }
        self.axis_def(channel)
    }

    /// The plot-level binding for a position channel, ignoring any layer's own.
    pub fn position(&self, channel: &Channel) -> Option<&ChannelDef> {
        match channel {
            Channel::X => self.x.as_ref(),
            Channel::Y => self.y.as_ref(),
            Channel::Z => self.z.as_ref(),
            _ => None,
        }
    }

    /// The name the shared axis goes by — what its label and ticks are derived
    /// from, and the one name every layer's column is resolved *to*.
    ///
    /// The plot's binding when there is one; otherwise the first layer that
    /// names its own, in spec order. A plot whose layers each name a different
    /// column still has one axis, so it needs one name, and "the first one
    /// written" is the only rule here that does not require ranking the layers.
    pub fn axis_def(&self, channel: &Channel) -> Option<&ChannelDef> {
        if let Some(def) = self.position(channel) {
            return Some(def);
        }
        if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            return None;
        }
        // A layer that stands names the axis first. A `z` written on a floor layer
        // is still the plot's when no layer that stands names one, as a position
        // written after any mark is shared (ruled 2026-12-10): the floor layer
        // reads none, and the layers that stand read it.
        self.layers.iter()
            .filter(|l| !(*channel == Channel::Z && l.on_floor()))
            .find_map(|l| l.encodings.get(channel))
            .or_else(|| self.layers.iter().find_map(|l| l.encodings.get(channel)))
    }

    /// Whether the plot leaves this position's axis out: its ticks, its numbers
    /// and its name (spec §10, "An axis turned off").
    ///
    /// The axis belongs to the position, not to one layer's binding of it, which
    /// is the legend's rule (`render::legend::keyed`) one guide over: every layer
    /// shares the one axis, so a single `axis = FALSE` on any binding of it leaves
    /// the axis out and the bindings that say nothing do not bring it back. A
    /// binding that says `axis = TRUE` beside one that says `FALSE` is the
    /// contradiction `legality::check_axis` refuses, so it never reaches the
    /// renderer.
    pub fn hides_axis(&self, channel: &Channel) -> bool {
        if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            return false;
        }
        self.position(channel).into_iter()
            .chain(self.channels.get(channel))
            .chain(self.layers.iter().filter_map(|l| l.encodings.get(channel)))
            .any(ChannelDef::hides_axis)
    }

    /// Whether this plot runs a position from high to low. As with `axis`, one
    /// binding that says `reverse = TRUE` turns the whole axis around, since a
    /// panel has one axis per position; a binding that says `FALSE` beside it is
    /// the contradiction `legality` refuses.
    pub fn reverses(&self, channel: &Channel) -> bool {
        if !matches!(channel, Channel::X | Channel::Y | Channel::Z) {
            return false;
        }
        self.position(channel).into_iter()
            .chain(self.channels.get(channel))
            .chain(self.layers.iter().filter_map(|l| l.encodings.get(channel)))
            .any(ChannelDef::reverses)
    }

    pub fn coord(mut self, coord: CoordSpace) -> Self {
        self.coord = coord;
        self
    }

    pub fn brush(mut self, brush: BrushDef) -> Self {
        self.brush.push(brush);
        self
    }

    /// Columns for the card to list after the bound ones ([`PlotSpec::card`]).
    pub fn card(mut self, fields: &[&str]) -> Self {
        self.card.extend(fields.iter().map(|f| f.to_string()));
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// Override the x-axis label (default: auto-derived from the x channel's field name).
    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.x_axis.label = Some(label.into());
        self
    }

    /// Override the y-axis label (default: auto-derived from the y channel's field name).
    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.y_axis.label = Some(label.into());
        self
    }

    /// Override the z-axis label (default: auto-derived from the z channel's field name).
    pub fn z_label(mut self, label: impl Into<String>) -> Self {
        self.z_axis.label = Some(label.into());
        self
    }

    /// Name the legend of `channel` (default: its column's name, capitalized):
    /// what `color_label()`, `size_label()`, `shape_label()`, `pattern_label()`
    /// and `opacity_label()` write. A channel that draws no legend is ignored
    /// here; the bindings offer no word for one.
    pub fn legend_label(mut self, channel: Channel, label: impl Into<String>) -> Self {
        if let Some(slot) = self.legend_labels.slot(&channel) {
            *slot = Some(label.into());
        }
        self
    }

    /// Aim for `n` ticks on both position axes — the Rust-side convenience for
    /// what a binding writes per channel as `x(<column>, tick_count = n)`.
    pub fn tick_count(mut self, n: usize) -> Self {
        for def in [self.x.as_mut(), self.y.as_mut()].into_iter().flatten() {
            def.tick_count = Some(n);
        }
        self
    }

    /// Order the categorical axis by `field` ascending (smallest first / A→Z).
    pub fn order(mut self, field: impl Into<String>) -> Self {
        self.order = Some(OrderSpec { field: field.into(), descending: false });
        self
    }

    /// Order the categorical axis by `field` descending (largest first / Z→A).
    pub fn order_desc(mut self, field: impl Into<String>) -> Self {
        self.order = Some(OrderSpec { field: field.into(), descending: true });
        self
    }
}

impl Default for PlotSpec {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Figure — a plot, or a page of them
//
// Composition is *presentational*: separate plots arranged on one page, each
// keeping its own coordinate space. That is what tells it from faceting, which
// is *semantic* — one plot split by a variable, sharing everything (§11).
// Wilkinson keeps the two apart for the same reason: "some tabled graphics are
// really two or more graphics glued together".
//
// One rule carries everything the arrangement does not: **the same column on the
// same axis in two composed plots is one axis** — one scale, one panel extent,
// drawn once. It is what makes a marginal plot fall out of composition rather
// than needing a chart type of its own, and it is why there is no `spacer` atom:
// the blank corner of a marginal plot is the space a *shared* extent leaves over.
// `render::page` is where it is resolved.
// ---------------------------------------------------------------------------

/// Which way a page's cells run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrange {
    /// Left to right — R's `|`, JavaScript's `beside()`.
    Beside,
    /// Top to bottom — R's `/`, JavaScript's `below()`.
    Below,
}

/// The space between two cells of a page, in pixels. It lives beside the page
/// because the page's size is counted with it (`Figure::ask`); the renderer
/// places cells by the same number (`render::page`), which says why it is 20.
pub const PAGE_GAP: f64 = 20.0;

/// A page: cells running one way, each a plot or a page of its own.
///
/// Nesting is what gives the marginal plot its shape — `top / (main | right)` is
/// a `Below` of two cells, the second of them a `Beside`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSpec {
    pub arrange: Arrange,
    pub cells: Vec<Figure>,
    /// How much room the page asks for — [`ThemeSpec::width`] and
    /// [`ThemeSpec::height`], and nothing else.
    ///
    /// **A figure states its own size, and a page is a figure.** Alone, a plot's
    /// `theme(width =, height =)` is the image's; composed, it is its cell's. The
    /// page itself was the one figure that could not say, so a composed page was
    /// always the canvas — two plots side by side each got a cell as tall as a
    /// whole plot, and a cube fitted into that cell filled a third of it and left
    /// the rest gray. Reading the size here rather than deriving it from the cells
    /// is what keeps the statement in the place it is about: the figure is 310px
    /// tall is one sentence, not the same number written into every cell.
    ///
    /// **Size only, deliberately.** Every other theme property describes a
    /// *panel* — its grid, its frame, its background, the angle of its ticks —
    /// and a page has no panel, so those refuse with direction rather than
    /// quietly meaning something. Size is the one property whose subject is the
    /// figure, which is why it is the one a page can state; a theme that cascades
    /// its appearance to every cell is a second feature and is not this one.
    #[serde(default)]
    pub theme: ThemeSpec,
}

/// What the engine is asked to draw: one plot, or a page of them.
///
/// Untagged, with the page tried first: a `PlotSpec` requires `layers` and a
/// `PageSpec` requires `arrange` and `cells`, so the two shapes cannot be
/// mistaken for one another — and every spec ever written stays valid on the
/// wire, which is what keeps four bindings from needing a flag day.
///
/// Derived, and it has to stay derived. serde buffers an untagged value with its
/// keys in order and its repeats kept, and a repeated key is a refusal the engine
/// makes (a palette that names a level twice). Reading it through
/// `serde_json::Value` instead merged the repeats and dropped the refusal. The
/// cost is that a figure that fits neither shape is reported only as "data did
/// not match any variant of untagged enum Figure", so `wire::unknown_key` reads
/// it again, on the error path alone, to name the key it holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Figure {
    Page(PageSpec),
    Plot(Box<PlotSpec>),
}

impl Figure {
    /// Every plot on the page, in reading order. One plot is a page of one.
    pub fn plots(&self) -> Vec<&PlotSpec> {
        match self {
            Figure::Plot(p) => vec![p],
            Figure::Page(page) => page.cells.iter().flat_map(Figure::plots).collect(),
        }
    }

    /// Is this a single plot? The check and the renderer both branch on it.
    pub fn is_page(&self) -> bool {
        matches!(self, Figure::Page(_))
    }

    /// How much room this figure asks for along one direction, in pixels, or
    /// `None` if it asks for nothing and will take an even share.
    ///
    /// `theme(width =, height =)` is where a figure asks, and both kinds of
    /// figure have one. **An ask is pixels** (ruled 2026-09-28). A page that
    /// states its size asks for that. One that does not asks, along the way its
    /// cells run, for what they add up to **with the gaps between them** — and
    /// only when every cell has asked, since one cell wanting to fill makes the
    /// whole page want to. Across, its cells share one extent, so the page asks
    /// for the one a cell asked for: a plot 130 px tall is 130 px tall beside
    /// another, as it is alone, and the other takes that height too. Two cells
    /// asking for different extents across is refused in `legality`, and the
    /// larger is returned here so a drawing made anyway has room for both.
    /// A composed page used to be read as proportions when every cell asked,
    /// stretched to fill the canvas, while the check read pixels.
    ///
    /// **The page's own statement wins over the derivation** (Law 5). The two can
    /// disagree, and when they do the one a reader wrote is the one that meant
    /// something; deriving over it would make the stated size a suggestion.
    ///
    /// It lives here rather than in the renderer because the check needs the same
    /// arithmetic — a page whose cells ask for more than the page has is refused,
    /// and refused with the number it asked for.
    pub fn ask(&self, horizontal: bool) -> Option<f64> {
        self.ask_within(horizontal, None)
    }

    /// [`ask`](Self::ask) for a figure composed onto a page whose plots stand
    /// `inherited` px apart: a nested page that states no `theme(gap = )` takes
    /// the gap of the page it sits on, so one gap written on a whole figure spaces
    /// every row and column in it.
    pub fn ask_within(&self, horizontal: bool, inherited: Option<f64>) -> Option<f64> {
        match self {
            Figure::Plot(spec) => {
                let theme = spec.theme.resolved();
                if horizontal { theme.width } else { theme.height }
            }
            Figure::Page(page) => {
                let stated = if horizontal { page.theme.width } else { page.theme.height };
                if stated.is_some() {
                    return stated;
                }
                let gap = page.theme.gap.or(inherited);
                let asks: Vec<Option<f64>> =
                    page.cells.iter().map(|c| c.ask_within(horizontal, gap)).collect();
                let along = (page.arrange == Arrange::Beside) == horizontal;
                if along {
                    if asks.iter().any(Option::is_none) {
                        return None;
                    }
                    let gaps = gap.unwrap_or(PAGE_GAP) * asks.len().saturating_sub(1) as f64;
                    Some(asks.into_iter().flatten().sum::<f64>() + gaps)
                } else {
                    asks.into_iter().flatten().reduce(f64::max)
                }
            }
        }
    }
}

impl From<PlotSpec> for Figure {
    fn from(spec: PlotSpec) -> Self {
        Figure::Plot(Box::new(spec))
    }
}

// ---------------------------------------------------------------------------
// Operator `*` — derive (combine a mark with a transform to form a layer)
//
// `Mark * Transform → Layer`   e.g.  Mark::Bar  * Transform::Bin
// `Layer * Transform → Layer`  e.g.  (Mark::Bar * Transform::Bin) * Transform::Smooth
//
// This is the "add-a-stroke" derivation operator from the grammar: a finite
// set of atoms, recombined to express any derived chart type without any
// special-cased names.
// ---------------------------------------------------------------------------

impl std::ops::Mul<Transform> for Mark {
    type Output = Layer;

    /// `mark * transform` — create a new layer from this mark, seeded with
    /// one transform.  Additional transforms may be chained with further `*`.
    fn mul(self, t: Transform) -> Layer {
        Layer::new(self).transform(t)
    }
}

impl std::ops::Mul<Transform> for Layer {
    type Output = Layer;

    /// `layer * transform` — append another transform to an existing layer.
    fn mul(self, t: Transform) -> Layer {
        self.transform(t)
    }
}

// `PlotSpec + Layer` — add a finished layer to a spec with the `+` operator,
// mirroring the `+` assembly operator from the grammar.
impl std::ops::Add<Layer> for PlotSpec {
    type Output = PlotSpec;

    fn add(self, layer: Layer) -> PlotSpec {
        self.layer(layer)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// **A binding sends `exponent` only when it is set** (the 0.6.4 lesson): an
    /// engine older than the field refuses a key it does not know, so a plain
    /// binding must read the same to it as before.
    #[test]
    fn an_unset_exponent_stays_off_the_wire() {
        let plain = serde_json::to_string(&ChannelDef::field("n")).unwrap();
        assert!(!plain.contains("exponent"), "{plain}");
        let pow = ChannelDef::field("n").with_scale(ScaleType::Power).with_exponent(0.5);
        let wire = serde_json::to_string(&pow).unwrap();
        assert!(wire.contains("\"exponent\":0.5") && wire.contains("\"scale\":\"power\""), "{wire}");
        let back: ChannelDef = serde_json::from_str(&wire).unwrap();
        assert_eq!(back.exponent, Some(0.5));
    }

    // -----------------------------------------------------------------------
    // The traced region — the gesture's value, and the only one no human types
    // -----------------------------------------------------------------------

    /// A triangle, and the assertion that makes the whole feature worth having:
    /// three of these six points are inside it and all six are inside its
    /// **bounding rectangle**. A brush can only say the rectangle, so what a free
    /// shape adds is exactly the difference between these two counts.
    #[test]
    fn a_traced_region_selects_what_no_rectangle_could() {
        let rows = [(1.0, 2.0), (2.0, 4.0), (3.0, 1.0), (4.0, 5.0), (5.0, 3.0), (6.0, 6.0)];
        let triangle = RegionDef::new(
            "gx", "gy",
            vec![[0.5, 0.5], [6.5, 0.5], [0.5, 6.5]],
        );
        let inside: Vec<bool> = rows.iter().map(|(x, y)| triangle.holds(*x, *y)).collect();
        assert_eq!(inside, vec![true, true, true, false, false, false],
            "the three rows under the diagonal, and only those");

        let box_of_it = RegionDef::new(
            "gx", "gy",
            vec![[0.5, 0.5], [6.5, 0.5], [6.5, 6.5], [0.5, 6.5]],
        );
        assert!(rows.iter().all(|(x, y)| box_of_it.holds(*x, *y)),
            "and every one of them is inside the rectangle the triangle fits in");
    }

    /// A vertex sitting exactly on the ray is counted once rather than twice,
    /// which is the classic ray-casting mistake: count it at both of its edges
    /// and a point outside the shape reads as inside.
    #[test]
    fn a_vertex_on_the_ray_does_not_count_twice() {
        let diamond = RegionDef::new("x", "y", vec![[0.0, 1.0], [1.0, 2.0], [2.0, 1.0], [1.0, 0.0]]);
        assert!(diamond.holds(1.0, 1.0), "the middle is inside");
        assert!(!diamond.holds(-1.0, 1.0), "and a point level with two vertices is not");
        assert!(!diamond.holds(3.0, 1.0), "on either side");
    }

    /// Fewer than three vertices bound no area, so nothing is selected — the same
    /// resting state a brush with no `at` is in, and the state a page is in before
    /// the reader has traced anything.
    #[test]
    fn a_region_of_fewer_than_three_vertices_is_resting() {
        assert!(RegionDef::new("x", "y", vec![[0.0, 0.0], [1.0, 1.0]]).is_resting());
        assert!(RegionDef::new("", "y", vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]).is_resting());
        assert!(!RegionDef::new("x", "y", vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]).is_resting());
    }

    /// **A plot nobody has traced on serializes to exactly the JSON it always
    /// did.** The gesture may add a field to the wire format; it may not add one
    /// to a specification a person wrote.
    #[test]
    fn an_untraced_plot_carries_no_region_on_the_wire() {
        let json = serde_json::to_string(&PlotSpec::new().x("gx").y("gy")).unwrap();
        assert!(!json.contains("region"), "an untraced plot must not mention one: {json}");
    }

    // -----------------------------------------------------------------------
    // Where a position comes from — one axis, its own column (spec §8)
    // -----------------------------------------------------------------------

    /// The whole resolution rule as one differential assertion: the *same* plot,
    /// read from two layers, gives each the column it named and the axis's to the
    /// one that named nothing. Written over both so it cannot pass by describing
    /// either separately.
    #[test]
    fn a_layer_reads_its_own_position_column_and_otherwise_the_axis() {
        let spec = PlotSpec::new()
            .x("gdp")
            .y("life")
            .layer(Layer::new(Mark::Point))
            .layer(
                Layer::new(Mark::Text)
                    .encode(Channel::X, "at")
                    .encode(Channel::Y, "val"),
            );

        let (plain, noted) = (&spec.layers[0], &spec.layers[1]);
        for (ch, plot_col, own_col) in
            [(Channel::X, "gdp", "at"), (Channel::Y, "life", "val")]
        {
            assert_eq!(
                spec.position_for(plain, &ch).map(|c| c.field.as_str()),
                Some(plot_col),
                "a layer naming no {ch:?} must read the axis's column"
            );
            assert_eq!(
                spec.position_for(noted, &ch).map(|c| c.field.as_str()),
                Some(own_col),
                "a layer naming its own {ch:?} must read that one"
            );
            // The axis itself is unmoved by either: one coordinate space.
            assert_eq!(spec.axis_def(&ch).map(|c| c.field.as_str()), Some(plot_col));
        }
    }

    /// With no plot-level binding the axis takes the first layer that names one —
    /// which is what keeps `point + x(gdp) + y(life) + line` drawing a line. The
    /// book's dominant idiom writes positions after a mark, so this is the common
    /// path, not an edge case.
    #[test]
    fn with_no_plot_binding_the_axis_is_the_first_layer_that_names_one() {
        let spec = PlotSpec::new()
            .layer(Layer::new(Mark::Point).encode(Channel::X, "gdp"))
            .layer(Layer::new(Mark::Line));

        assert_eq!(spec.axis_def(&Channel::X).map(|c| c.field.as_str()), Some("gdp"));
        assert_eq!(
            spec.position_for(&spec.layers[1], &Channel::X).map(|c| c.field.as_str()),
            Some("gdp"),
            "the second layer names no x, so it reads the axis the first one set"
        );
        // Nothing named a y, so there is no y axis to fall back to.
        assert!(spec.axis_def(&Channel::Y).is_none());
    }

    /// A plot-level binding outranks a layer's for the *axis*, while each layer
    /// still reads its own column. The two questions are separate and this pins
    /// that they stay separate.
    #[test]
    fn the_plot_binding_names_the_axis_even_when_layers_name_their_own() {
        let spec = PlotSpec::new()
            .x("gdp")
            .layer(Layer::new(Mark::Point).encode(Channel::X, "at"));

        assert_eq!(spec.axis_def(&Channel::X).map(|c| c.field.as_str()), Some("gdp"));
        assert_eq!(
            spec.position_for(&spec.layers[0], &Channel::X).map(|c| c.field.as_str()),
            Some("at")
        );
    }

    /// Non-position channels are untouched by any of this — `position_for` is
    /// about the three coordinate channels and nothing else.
    #[test]
    fn position_resolution_does_not_reach_the_other_channels() {
        let spec = PlotSpec::new()
            .x("gdp")
            .layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
        assert!(spec.position_for(&spec.layers[0], &Channel::Color).is_none());
        assert!(spec.axis_def(&Channel::Color).is_none());
    }

    #[test]
    fn mapped_fields_are_the_positions_and_panels_a_row_needs() {
        // The set the wire boundary drops a missing row on: every channel that
        // places or encodes a row, and the facet column that assigns its panel.
        // NOT the order key — a missing sort value sorts to an end, it does not
        // remove the row — and NOT an unmapped column that merely rides along.
        let spec = PlotSpec::new()
            .x("flipper")
            .y("count")
            .channel(Channel::Color, "species")
            .layer(Layer::new(Mark::Point).encode(Channel::Size, "mass"))
            .facet_col("island");
        let spec = PlotSpec { order: Some(OrderSpec { field: "sorter".into(), descending: true }), ..spec };

        let fields = spec.mapped_fields();
        for want in ["flipper", "count", "species", "mass", "island"] {
            assert!(fields.contains(want), "`{want}` positions or encodes a row and must be mapped");
        }
        assert!(!fields.contains("sorter"), "an order key does not unplace a row, so it is not a drop trigger");
        assert!(!fields.contains("body_mass_g"), "a column the plot never reads cannot drop a row");
    }

    /// **Every whole number parses as a count, however large.** A count past what
    /// the field holds is read as the largest it holds, so the legality check can
    /// refuse it in gog's words; before, `1e20` failed as a JSON parse error that
    /// named the figure enum and not the count. A fraction or a negative number is
    /// still a parse error, since no binding sends one.
    #[test]
    fn a_count_too_large_to_hold_reads_as_the_largest() {
        let bin = |json: &str| serde_json::from_str::<BinSpec>(json).map(|b| b.bins);
        assert_eq!(bin(r#"{"bins": 30}"#).unwrap(), Some(30));
        assert_eq!(bin(r#"{"bins": 30.0}"#).unwrap(), Some(30));
        assert_eq!(bin(r#"{"bins": 1e20}"#).unwrap(), Some(usize::MAX));
        assert_eq!(bin(r#"{"bins": 100000000000000000000}"#).unwrap(), Some(usize::MAX));
        assert_eq!(bin(r#"{"bins": null}"#).unwrap(), None);
        assert_eq!(bin(r#"{}"#).unwrap(), None);
        assert!(bin(r#"{"bins": 2.5}"#).is_err());
        assert!(bin(r#"{"bins": -3}"#).is_err());
        let places = serde_json::from_str::<FitSpec>(r#"{"places": 1e20}"#).unwrap().places;
        assert_eq!(places, Some(usize::MAX));
        assert_eq!(count::shown(usize::MAX), "…");
        assert_eq!(count::shown(12), "12");
    }
}
