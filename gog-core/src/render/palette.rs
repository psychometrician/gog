//! Color *scales* — which colors a `color` channel hands out.
//!
//! Two shapes, chosen by the bound column rather than by a second atom:
//! a categorical palette assigns one color per category, a sequential ramp
//! interpolates along a continuum. `palette()` names both.
//!
//! Distinct from [`crate::color`], which answers "is this string a color, and
//! what color is it". This module answers "which colors should this scale
//! use". The first has no idea what a plot is; this one does.

use std::collections::HashMap;

use crate::color::css_rgb;
use crate::data::DataFrame;
use crate::ir::{Channel, PaletteDef, PlotSpec};
use crate::legality::{Diagnostic, DiagnosticKind};
use crate::render::text::esc;

// ---------------------------------------------------------------------------
// Named palettes — base colors; overflow handled by HSL wheel
// ---------------------------------------------------------------------------

/// gog default — 20 visually distinct colors.
///
/// **The fifth is a darker green, `#22720c`** (ruled 2026-12-02). It was
/// `#59a14f`, which under deuteranopia (about one man in sixteen) is the same
/// olive as the third, red `#e15759`: ΔE 1 there, against 38 in normal vision, so
/// in any plot of five categories two of them could not be told apart. Under that
/// vision red and green differ almost only in lightness, so the green is darker:
/// it is now at least ΔE 20 from each of the other nine under deuteranopia and 23
/// under protanopia, and every pair of the first ten stays 10 apart under
/// deuteranopia. Under protanopia two pairs the green is not in are still close
/// (ΔE 2): red and brown, the third and the ninth, and pink and gray, the eighth
/// and the tenth, so they meet only in a plot of nine categories or more. Of the
/// candidates rendered, this was the middle one, separated enough without being
/// the darkest color by far. `okabe` remains the palette built for colorblind
/// readers.
pub(crate) const PALETTE_GOG: &[&str] = &[
    "#4e79a7", "#f28e2b", "#e15759", "#76b7b2", "#22720c",
    "#edc948", "#b07aa1", "#ff9da7", "#9c755f", "#bab0ac",
    "#a0cbe8", "#ffbe7d", "#ff9d9a", "#86bcb6", "#8cd17d",
    "#b6992d", "#f1ce63", "#d7b5a6", "#499894", "#d4a6c8",
];

/// ColorBrewer's Set2 — the muted palette, for paint that covers ground.
///
/// [`PALETTE_GOG`] is tuned for points and lines, where a color occupies a few
/// pixels and has to carry from across the page. A fill has the opposite
/// problem: it already holds the reader's attention by covering ground, so the
/// saturation that made a 4.5px dot findable is more weight than a bar needs,
/// and a row of them competes with the numbers they exist to show. These are
/// the same eight jobs at lower saturation.
///
/// **No contrast floor here, unlike the ramps.** `gog_derived_ramps_keep_their_
/// pale_end_on_the_page` holds a bar against the panel because a ramp's pale end
/// has to be distinguishable from *absence* — a faint dot and a missing row look
/// alike. A categorical color answers "which one", never "how much", so it only
/// has to be distinguishable from the *other categories*, and a yellow category
/// is legitimately yellow. Measured rather than assumed: this palette's palest
/// entry holds 1.27:1 against the panel, between `PALETTE_GOG`'s 1.40 and
/// `PALETTE_OKABE`'s 1.11, so a floor that failed it would fail both of those
/// first. What *is* checked is `categorical_palettes_hand_out_distinct_colors`.
///
/// Copyright (c) 2002 Cynthia Brewer, Mark Harrower, and The Pennsylvania State
/// University, licensed under Apache 2.0 — the license gog itself ships under.
/// See the repository's `NOTICE`.
pub(crate) const PALETTE_SOFT: &[&str] = &[
    "#66c2a5", "#fc8d62", "#8da0cb", "#e78ac3",
    "#a6d854", "#ffd92f", "#e5c494", "#b3b3b3",
];

/// Okabe-Ito (2008) — designed for colorblindness; 8 base + 8 light variants.
pub(crate) const PALETTE_OKABE: &[&str] = &[
    // Base 8 (original Okabe-Ito, black replaced with dark gray)
    "#e69f00", "#56b4e9", "#009e73", "#0072b2", "#d55e00", "#cc79a7", "#f0e442", "#333333",
    // Light variants (L +18%) for overflow
    "#f2c55c", "#8acdef", "#4dc49e", "#4da7d9", "#e68a55", "#dda3c2", "#f5ee7d", "#777777",
];

// ---------------------------------------------------------------------------
// Continuous ramps
//
// A sequential scale is **one hue, light to dark**. The lightness ordering is
// what makes it readable as "more" — it survives grayscale, print, and color
// blindness, and it does not compete with the categorical palette when both
// appear in one figure. A rainbow encodes magnitude as hue, which has no
// intrinsic order, and is the classic way to make a legible chart illegible.
// ---------------------------------------------------------------------------

/// Default sequential ramp — a single blue, light to dark.
///
/// Built on the hue of `PALETTE_GOG[0]`, so the continuous and categorical
/// scales read as one system: the middle stop is that color. Checked rather
/// than eyeballed — lightness is monotone (L 70 → 48 → 29), the hue spread is
/// 5°, and the light end holds 2.10:1 against the `#f5f5f8` panel.
///
/// That last constraint is stricter than the usual advice for sequential
/// scales, which lets the lightest step fade into the surface. That advice
/// assumes heatmaps and choropleths — large filled regions. gog draws *points*,
/// and a 4.5px dot at 1.25:1 is invisible, so the range is compressed to keep
/// the low end on the page.
pub(crate) const RAMP_BLUE: &[&str] = &["#8faed5", "#4375a6", "#004383"];

/// Perceptually uniform, multi-hue. Not the default — hue carries no order, so
/// this trades the instant readability of a single hue for finer discrimination
/// across many levels. Worth having for dense data, and it is what people
/// arriving from matplotlib or ggplot2 expect to be able to ask for.
///
/// **Seventeen stops, so the ramp is the published one** (ruled 2026-12-02). With
/// six, the colors between them strayed up to ΔE 7 from the published map
/// (viridis) and up to 15 (cividis), which a reader can see; seventeen, blended in
/// OKLab by [`ramp_at`], keep every point within ΔE 1.7 of the published viridis,
/// near the smallest difference a reader can see, and the four siblings below
/// within 1.5 to 4.2 of theirs (cividis the farthest).
pub(crate) const RAMP_VIRIDIS: &[&str] = &[
    "#440154", "#48186a", "#472d7b", "#424086", "#3b528b", "#33638d", "#2c728e", "#26828e",
    "#21908c", "#1f9f88", "#27ad81", "#3ebc74", "#5dc863", "#82d34d", "#aadc32", "#d5e21a",
    "#fde725",
];

/// Viridis's three siblings, sampled from matplotlib's tables (public domain).
///
/// Shipped **verbatim**, and keeping their proper nouns where the ramps gog
/// derives take plain ones, because for these the name *is* the palette: nobody
/// asks for "the black-to-yellow one". They are one published family, so
/// shipping three of the four and refusing the fourth would be a gap with no
/// argument behind it.
///
/// All four run paler at the top than [`RAMP_BLUE`] is allowed to, and that is
/// the trade perceptual uniformity asks for rather than an oversight: `magma`
/// ends on a cream that holds 1.03:1 against the panel, so a lone point at the
/// very top of the scale is nearly invisible where a filled region would be
/// fine. It is also why the default is a single hue and not one of these.
pub(crate) const RAMP_MAGMA: &[&str] = &[
    "#000004", "#0a0822", "#1d1147", "#36106b", "#51127c", "#691c81", "#822681", "#9c2e7f",
    "#b63679", "#cf406f", "#e65164", "#f46a5c", "#fb8861", "#fea571", "#fec287", "#fde0a1",
    "#fcfdbf",
];

/// See [`RAMP_MAGMA`] — same family, hotter hue path.
pub(crate) const RAMP_INFERNO: &[&str] = &[
    "#000004", "#0b0724", "#210c4a", "#3d0965", "#56106e", "#71196e", "#89226a", "#a32c61",
    "#bb3754", "#d14545", "#e35932", "#f1721e", "#f98c0a", "#fcaa0f", "#f9c932", "#f2e865",
    "#fcffa4",
];

/// See [`RAMP_MAGMA`] — same family, running blue through magenta to yellow.
pub(crate) const RAMP_PLASMA: &[&str] = &[
    "#0d0887", "#310597", "#4c02a1", "#6600a7", "#7e03a8", "#9511a1", "#a92395", "#bc3488",
    "#cc4678", "#da596a", "#e56b5d", "#f07f4f", "#f89441", "#fdab33", "#fdc328", "#f9dd25",
    "#f0f921",
];

/// See [`RAMP_MAGMA`] — the family's colorblind-optimized member, and the one
/// to ask for when the ramp itself has to survive dichromacy rather than merely
/// be readable by most people.
pub(crate) const RAMP_CIVIDIS: &[&str] = &[
    "#00204d", "#002c69", "#05366e", "#2d426c", "#414d6b", "#52596c", "#61646f", "#6f7073",
    "#7c7b78", "#8b8779", "#9b9477", "#aca174", "#bcaf6f", "#cebc68", "#e0cb5e", "#f2da50",
    "#ffea46",
];

/// The one gray a scale turns through when it means "nothing here" — the center
/// of both diverging ramps and the pale end of [`RAMP_GRAY`]. Shared rather than
/// repeated, so "no difference" is one color across the whole grammar and a
/// reader who learns it on one ramp reads it on the others.
///
/// Its value is set by the panel, not by taste: it is the lightest gray that
/// still holds 2.10:1 against `#f5f5f8` with a little room to spare, which is
/// what `gog_derived_ramps_keep_their_pale_end_on_the_page` checks.
pub(crate) const NEUTRAL: &str = "#a9a9a9";

/// The ink of a mark no color scale describes: a neutral dark gray that is in
/// no categorical palette. [`PALETTE_GOG`]'s one gray, `#bab0ac`, is light and
/// warm, so the two stay apart.
///
/// A mark that maps no color is drawn in the palette's first hue while nothing
/// on the plot gives hues a meaning. Once a color legend does, that hue is the
/// legend's first category, so the mark is drawn in this ink instead, and the
/// legend's glyph and texture keys use it for swatches that decode no color.
pub(crate) const NEUTRAL_INK: &str = "#3c3c46";

/// Land under other marks on a map or a globe: a pale gray, a shade darker than the
/// panel, so every ink a mark can take is read on it (`legend::land_under_marks`).
pub(crate) const LAND: &str = "#cdd0d8";

/// Grayscale — the ramp a printed figure keeps.
///
/// Journals ask for figures that survive black-and-white reproduction;
/// `theme(background = "transparent")` already answered that for the furniture
/// and nothing answered it for the data. Derived rather than imported, so it
/// meets the bar [`RAMP_BLUE`] set: monotone in lightness, and the pale end
/// stays on the page.
///
/// There is deliberately **no categorical gray palette** beside it. Grays stop
/// being tellable apart after about four, and the grammar already has the right
/// answer for a print figure with categories in it — `pattern`, the texture
/// aesthetic, which separates them without spending color at all.
pub(crate) const RAMP_GRAY: &[&str] = &[NEUTRAL, "#6e6e6e", "#333333"];

// ---------------------------------------------------------------------------
// Diverging ramps
//
// The third kind, and the one the ramp vocabulary was missing. A sequential
// ramp means *more*; a diverging ramp means *away from a center, in two
// directions* — which is what a residual, a change, a correlation and an
// anomaly all are.
//
// **Where the center lands is `limits`'s job, not a parameter of its own.**
// ggplot2 spells it `scale_color_gradient2(midpoint = 0)`, which keeps the
// data's own ends and rescales each arm to reach them: on a column running
// -2..10 the negative arm then spends half the ramp on a sixth of the range,
// and equal color distance stops meaning equal data distance. gog already has
// the atom that says where a scale's middle is — a symmetric stated domain, so
// `color(change, limits = c(-10, 10))` puts zero on the middle stop and leaves
// the ramp linear across both arms. Same sentence, no new parameter, and the
// arithmetic is the reader's rather than hidden in the scale.
//
// Both are gog's own rather than ColorBrewer's, for the reason the first one
// records: the center has to stay visible.
// ---------------------------------------------------------------------------

/// Blue → neutral → red. Residuals, change, temperature anomaly.
///
/// **The center is a light gray, not white**, which is [`RAMP_BLUE`]'s ruling
/// one kind over. ColorBrewer's RdBu centers on `#f7f7f7` — the panel color, near
/// enough — and on a choropleth that reads as "no difference here". gog draws
/// *points*, where a mark at zero that cannot be seen is indistinguishable from a
/// row that is not there, so the center holds the same contrast against the panel
/// every gog-derived pale end does.
///
/// The low end is [`RAMP_BLUE`]'s own dark end, so the two read as one family,
/// and the arms are matched in lightness: an unbalanced diverging ramp makes one
/// sign look stronger than the other at equal magnitude, which is a claim about
/// the data that the data did not make. `diverging_ramps_are_balanced` holds
/// both properties.
pub(crate) const RAMP_BLUE_RED: &[&str] =
    &["#004383", "#5b8ec4", NEUTRAL, "#cd7268", "#8b1a1a"];

/// Brown → neutral → teal. The colorblind-safe diverging ramp.
///
/// Blue and red keep their distance under the common dichromacies, so
/// [`RAMP_BLUE_RED`] is not unsafe; brown and teal separate further still, and
/// this is the one to reach for when the *sign* of the value is the whole point
/// of the plot.
pub(crate) const RAMP_BROWN_TEAL: &[&str] =
    &["#6b3d10", "#b08050", NEUTRAL, "#4c968f", "#00524c"];

/// Every ramp, by the name a caller writes. A **table** rather than a `match`
/// so it can be walked as well as queried: `plot.rs` reads it against
/// `legality`'s three name lists in both directions, which is the only thing
/// stopping a name that is legal to write from resolving to the default's
/// colors in silence.
pub(crate) const RAMPS: &[(&str, &[&str])] = &[
    ("blue", RAMP_BLUE),
    ("viridis", RAMP_VIRIDIS),
    ("magma", RAMP_MAGMA),
    ("inferno", RAMP_INFERNO),
    ("plasma", RAMP_PLASMA),
    ("cividis", RAMP_CIVIDIS),
    ("gray", RAMP_GRAY),
    ("blue_red", RAMP_BLUE_RED),
    ("brown_teal", RAMP_BROWN_TEAL),
];

/// Every categorical palette, by name. See [`RAMPS`] for why it is a table.
pub(crate) const PALETTES: &[(&str, &[&str])] =
    &[("gog", PALETTE_GOG), ("okabe", PALETTE_OKABE), ("soft", PALETTE_SOFT)];

pub(crate) fn named_ramp(name: &str) -> Option<&'static [&'static str]> {
    RAMPS.iter().find(|(n, _)| *n == name).map(|(_, stops)| *stops)
}

pub(crate) fn named_palette(name: &str) -> Option<&'static [&'static str]> {
    PALETTES.iter().find(|(n, _)| *n == name).map(|(_, colors)| *colors)
}

/// A color as RGB, from either notation.
///
/// Ramp stops are *interpolated*, so they need numbers — which is why
/// `palette(c("white", "navy"))` has to resolve names and not only hex. Color
/// names work everywhere else a color is accepted; making ramp stops the one
/// exception would be exactly the kind of silent letter the grammar refuses.
pub(crate) fn parse_color(s: &str) -> Option<(f64, f64, f64)> {
    let t = s.trim();
    let v = if let Some(h) = t.strip_prefix('#') {
        let full = match h.len() {
            3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 | 8 => h[..6].to_string(),
            _ => return None,
        };
        u32::from_str_radix(&full, 16).ok()?
    } else {
        css_rgb(&t.to_ascii_lowercase())?
    };
    Some((
        ((v >> 16) & 0xff) as f64,
        ((v >> 8) & 0xff) as f64,
        (v & 0xff) as f64,
    ))
}

/// Sample a ramp at `t` in `0..=1`.
///
/// **Blends in OKLab between adjacent stops** (ruled 2026-12-02). It blended in
/// sRGB, which is close enough between the named ramps' near stops, but a ramp of
/// your own may have two stops far apart, and there sRGB takes the shortcut
/// through gray: `palette(c("yellow", "blue"))` was `#808080` at its middle, a
/// color neither end has. OKLab is spaced for the eye, so the lightness changes
/// evenly and the middle keeps a hue between the two ends: yellow to blue passes
/// through a green-blue, and white to navy stays blue. CIELAB, which ggplot2
/// blends in, was built first and rendered beside it: it turns white to navy
/// violet in the middle and yellow to blue pink, the bias OKLab was designed to
/// remove. OKLab is also what CSS Color 4 blends a gradient in by default. A stop
/// itself is returned exactly as written.
pub(crate) fn ramp_at(stops: &[&str], t: f64) -> String {
    if stops.is_empty() {
        return PALETTE_GOG[0].to_string();
    }
    if stops.len() == 1 {
        return stops[0].to_string();
    }
    let t = t.clamp(0.0, 1.0);
    let span = (stops.len() - 1) as f64;
    let pos = t * span;
    let i = (pos.floor() as usize).min(stops.len() - 2);
    let f = pos - i as f64;
    let (Some(a), Some(b)) = (parse_color(stops[i]), parse_color(stops[i + 1])) else {
        return PALETTE_GOG[0].to_string();
    };
    let hex = |c: (f64, f64, f64)| {
        let u = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        format!("#{:02x}{:02x}{:02x}", u(c.0), u(c.1), u(c.2))
    };
    if f <= 0.0 {
        return hex(a);
    }
    if f >= 1.0 {
        return hex(b);
    }
    let (la, lb) = (srgb_to_oklab(a), srgb_to_oklab(b));
    let mix = |x: f64, y: f64| x + (y - x) * f;
    hex(oklab_to_srgb((mix(la.0, lb.0), mix(la.1, lb.1), mix(la.2, lb.2))))
}

/// The stops a legend's strip is drawn with: the ramp sampled at evenly spaced
/// places. An SVG gradient blends its stops in sRGB, so a strip given only the
/// ramp's own stops would take the sRGB shortcut between two far stops that the
/// marks, blended in OKLab, do not. Seventeen samples keep the two within about
/// a just-noticeable difference; the first and the last are the ramp's ends.
pub(crate) fn strip_stops(stops: &[&str]) -> Vec<String> {
    const SAMPLES: usize = 17;
    (0..SAMPLES).map(|i| ramp_at(stops, i as f64 / (SAMPLES - 1) as f64)).collect()
}

// OKLab (Björn Ottosson, 2020), from sRGB through linear light.

fn srgb_to_oklab(c: (f64, f64, f64)) -> (f64, f64, f64) {
    let lin = |v: f64| {
        let v = v / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c.0), lin(c.1), lin(c.2));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    (
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    )
}

fn oklab_to_srgb(lab: (f64, f64, f64)) -> (f64, f64, f64) {
    let (ll, a, b) = lab;
    let l = (ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (ll - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
    let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
    let bl = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
    let gamma = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        255.0 * if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    (gamma(r), gamma(g), gamma(bl))
}

/// Darken a color toward black — `0.0` leaves it alone, `1.0` is black.
///
/// **A solid needs its faces told apart.** A projected box drawn in one flat color
/// is a silhouette: the edges between its faces vanish, and a field of them reads as
/// a jumble rather than as columns standing on a floor. So the 3-D `bar` shades its
/// faces, and the shade is what says which way a face points.
///
/// Keyed to the **data axis** a face belongs to rather than to where the light would
/// fall, which is the choice worth recording: a lamp fixed in *screen* space would
/// re-shade every face as `space(turn = )` swung the scene, so the same bar would
/// change color when the reader turned it, and a hue that moves without the data
/// moving is the silent wrongness §12 forbids. Fixed to the axes, turning the cube
/// re-arranges the faces and leaves each one's color alone.
///
/// Lives here beside [`ramp_at`] and [`parse_color`] because this module owns the
/// codebase's color arithmetic; `color.rs` below it answers only *is this a color*.
pub(crate) fn shade(color: &str, amount: f64) -> String {
    let Some((r, g, b)) = parse_color(color) else { return color.to_string() };
    let k = 1.0 - amount.clamp(0.0, 1.0);
    let u = |v: f64| (v * k).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", u(r), u(g), u(b))
}

/// The stops to use for a continuous color channel.
pub(crate) fn resolve_ramp(pal: &PaletteDef) -> Vec<String> {
    let stops: Vec<&str> = match pal {
        PaletteDef::Auto => RAMP_BLUE.to_vec(),
        PaletteDef::Named(n) => named_ramp(n).unwrap_or(RAMP_BLUE).to_vec(),
        // A caller-supplied ramp: the same vector that names one color per
        // category when the column is text becomes the stops when it is numeric.
        PaletteDef::Custom(c) => return c.iter().map(|s| esc(s)).collect(),
        // Names bind a color to a *level*, and a number has none, so `check_palette`
        // refuses this on a numeric column. Reached only under `GOG_STRICT=0`,
        // where the default ramp is the safe thing to draw.
        PaletteDef::Levels(_) => RAMP_BLUE.to_vec(),
    };
    stops.into_iter().map(str::to_string).collect()
}

/// Generate an HSL color string for overflow beyond named palette sizes.
pub(crate) fn hsl_color(index: usize, total: usize) -> String {
    let hue = (index as f64 / total as f64) * 360.0;
    // Saturation 65%, lightness 45% — vivid but not garish
    hsl_to_hex(hue, 0.65, 0.45)
}

pub(crate) fn hsl_to_hex(h: f64, s: f64, l: f64) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = if h < 60.0       { (c, x, 0.0) }
                    else if h < 120.0  { (x, c, 0.0) }
                    else if h < 180.0  { (0.0, c, x) }
                    else if h < 240.0  { (0.0, x, c) }
                    else if h < 300.0  { (x, 0.0, c) }
                    else               { (c, 0.0, x) };
    let u = |v: f64| ((v + m) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", u(r), u(g), u(b))
}

/// Resolve a `PaletteDef` to a concrete list of hex strings.
pub(crate) fn resolve_palette(pal: &PaletteDef) -> Vec<String> {
    match pal {
        // Auto on a text column means the categorical default.
        PaletteDef::Auto => PALETTE_GOG.iter().map(|s| s.to_string()).collect(),
        // "gog" resolves through the table; anything else reaching here was
        // already refused by `check_palette`, so the fallback only matters under
        // `GOG_STRICT=0` and the default is the safe thing to draw.
        PaletteDef::Named(name) => named_palette(name)
            .unwrap_or(PALETTE_GOG)
            .iter()
            .map(|s| s.to_string())
            .collect(),
        // Custom colors are user-supplied and land in `fill=`/`stroke=`
        // attributes, so escape them once here rather than at every use site.
        PaletteDef::Custom(colors) => colors.iter().map(|c| esc(c)).collect(),
        // A named palette is not a sequence, so it has no positions to hand
        // out: `map_from` looks each level up by name instead. The
        // default is what a level left unnamed falls back to, which only
        // `GOG_STRICT=0` reaches.
        PaletteDef::Levels(_) => PALETTE_GOG.iter().map(|s| s.to_string()).collect(),
    }
}

/// The colors each layer's categories take (ruled 2026-12-12): one map for each
/// column with a palette of its own, and one shared by the columns that take the
/// plot's palette, whose categories take one run of it in order, so no color means
/// two things unless a palette written for a column says so.
pub(crate) struct ColorMaps {
    /// The shared map first, always present, then each column's own.
    maps: Vec<HashMap<String, String>>,
    /// Which map each layer reads, in layer order.
    of_layer: Vec<usize>,
    /// Which map each column on `color` reads.
    of_column: HashMap<String, usize>,
}

impl ColorMaps {
    /// The map a layer's marks are drawn by.
    pub(crate) fn layer(&self, li: usize) -> &HashMap<String, String> {
        &self.maps[self.of_layer.get(li).copied().unwrap_or(0)]
    }

    /// The map a column's legend decodes.
    pub(crate) fn column(&self, column: &str) -> &HashMap<String, String> {
        &self.maps[self.of_column.get(column).copied().unwrap_or(0)]
    }
}

/// Build every color map of the plot ([`ColorMaps`]).
///
/// Colors are assigned in first-appearance order across all effective DataFrames.
/// If categories exceed the palette size, additional colors are generated via
/// the HSL wheel — so we never repeat a color.
///
/// A count mismatch on a custom palette is reported through `remarks`, never
/// `eprintln!`: the browser engine has no stderr, so a warning printed there
/// reaches the CLI's users and nobody else.
pub(crate) fn build_color_maps(
    spec: &PlotSpec,
    eff: &[DataFrame],
    remarks: &mut Vec<Diagnostic>,
) -> ColorMaps {
    // Categories in display order — a declared level order if the column has
    // one, otherwise first appearance. The axis and the legend ask the same
    // function, so a color cannot be assigned in one order and decoded in
    // another.
    //
    // An empty value is not a category. A row whose mapped color is missing was
    // already left out and counted, so the one empty value that reaches here is a
    // `partition` node above the colored level, which holds every value below it.
    // It is drawn in [`NEUTRAL`] and takes no color, so the categories the legend
    // names keep the palette's colors from the first one.
    let mut shared: Vec<String> = Vec::new();
    let mut shared_columns: Vec<String> = Vec::new();
    // (column, its palette, its categories), in layer order.
    let mut own: Vec<(String, &PaletteDef, Vec<String>)> = Vec::new();
    for (layer, df) in spec.layers.iter().zip(eff.iter()) {
        let Some(cd) = layer.encodings.get(&Channel::Color) else { continue };
        let column = crate::legality::color_column(spec, layer).unwrap_or(&cd.field).to_string();
        let order: &mut Vec<String> = if crate::legality::has_own_palette(spec, layer) {
            let at = match own.iter().position(|(c, _, _)| *c == column) {
                Some(at) => at,
                None => {
                    own.push((column.clone(), crate::legality::layer_palette(spec, layer), Vec::new()));
                    own.len() - 1
                }
            };
            &mut own[at].2
        } else {
            if !shared_columns.contains(&column) {
                shared_columns.push(column.clone());
            }
            &mut shared
        };
        for v in crate::data::categories_across(&[df], &cd.field) {
            if !v.is_empty() && !order.contains(&v) {
                order.push(v);
            }
        }
    }

    let mut maps = vec![map_from(crate::legality::plot_palette(spec), shared, remarks)];
    let mut of_column: HashMap<String, usize> =
        shared_columns.into_iter().map(|c| (c, 0)).collect();
    for (column, palette, order) in own {
        maps.push(map_from(palette, order, remarks));
        of_column.insert(column, maps.len() - 1);
    }
    let of_layer = spec.layers.iter()
        .map(|l| crate::legality::color_column(spec, l)
            .or_else(|| l.encodings.get(&Channel::Color).map(|d| d.field.as_str()))
            .and_then(|c| of_column.get(c).copied())
            .unwrap_or(0))
        .collect();
    ColorMaps { maps, of_layer, of_column }
}

/// Each layer's ramp, for a column of numbers on `color`: the one its palette
/// names, or the default.
///
/// **The default ramp is gray beside categories** (ruled 2026-12-12). A ramp no
/// palette chose is [`RAMP_BLUE`], the hue of [`PALETTE_GOG`]'s first color, while
/// nothing else on the plot gives that blue a meaning. Once another layer draws
/// categories on `color`, the first category is that blue, so a point at the
/// ramp's middle reads as a member of it: China's line and the population points
/// beside it, the setosa points over a density's bands. [`RAMP_GRAY`] has no hue,
/// so no category's color can be read as one of its values. It is the same
/// reasoning as [`NEUTRAL_INK`], the ink a mark that maps no color takes once a
/// color legend names hues. The ramp of the categories' own layers changes
/// nothing, and a palette written for the numbers, or for the whole plot, is
/// drawn as written.
pub(crate) fn build_ramps(spec: &PlotSpec, eff: &[DataFrame]) -> Vec<Vec<String>> {
    let draws_categories = spec.layers.iter().zip(eff.iter()).any(|(layer, df)| {
        layer.encodings.get(&Channel::Color).is_some_and(|d| df.str_col(&d.field).is_some())
    });
    spec.layers.iter()
        .map(|layer| match crate::legality::layer_palette(spec, layer) {
            PaletteDef::Auto if draws_categories => RAMP_GRAY.iter().map(|s| s.to_string()).collect(),
            palette => resolve_ramp(palette),
        })
        .collect()
}

/// One palette handed out to `order`'s categories: by name for a named palette,
/// in order for the rest.
fn map_from(
    palette: &PaletteDef,
    order: Vec<String>,
    remarks: &mut Vec<Diagnostic>,
) -> HashMap<String, String> {
    let base = resolve_palette(palette);
    let is_custom = matches!(palette, PaletteDef::Custom(_));

    // **A named palette is looked up, not handed out.** Each level takes the
    // color written beside its name, so the order above decides only which row
    // of the legend it lands on, never which color it gets — which is the whole
    // point of naming them. `check_palette` has already refused a drawn level
    // with no name, so the fallback is reached only under `GOG_STRICT=0`, and it
    // is the overflow wheel's, the one rule this module already has for a level
    // the palette did not provide for.
    if let PaletteDef::Levels(named) = palette {
        let total = order.len();
        return order.into_iter().enumerate().map(|(i, label)| {
            let color = named.get(&label).map(esc).unwrap_or_else(|| hsl_color(i, total));
            (label, color)
        }).collect();
    }

    let n_categories = order.len();
    let n_colors     = base.len();

    // Warn on mismatch only for custom palettes — named palettes are designed
    // to handle any count via overflow, so no warning needed there.
    if is_custom {
        if n_categories > n_colors {
            remarks.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: format!(
                    "gog: custom palette has {n_colors} color{} but color() has {n_categories} unique \
                     value{} — {} additional color{} generated automatically via HSL wheel. \
                     Provide {n_categories} colors to palette() to suppress this warning.",
                    if n_colors == 1 { "" } else { "s" },
                    if n_categories == 1 { "" } else { "s" },
                    n_categories - n_colors,
                    if n_categories - n_colors == 1 { " was" } else { "s were" },
                ),
            });
        } else if n_colors > n_categories && n_categories > 0 {
            remarks.push(Diagnostic {
                kind: DiagnosticKind::Assumption,
                message: format!(
                    "gog: custom palette has {n_colors} colors but color() only has {n_categories} \
                     unique value{} — {} color{} unused.",
                    if n_categories == 1 { "" } else { "s" },
                    n_colors - n_categories,
                    if n_colors - n_categories == 1 { " is" } else { "s are" },
                ),
            });
        }
    }

    let total = n_categories.max(n_colors);
    order.into_iter().enumerate().map(|(i, label)| {
        let color = if i < n_colors {
            base[i].clone()
        } else {
            hsl_color(i, total)
        };
        (label, color)
    }).collect()
}


// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_palette_colors_are_escaped() {
        // Colors land in `fill="..."`; a bare quote would break out of the attribute.
        let pal = PaletteDef::Custom(vec![r#"#fff" onload="x"#.to_string()]);
        let resolved = resolve_palette(&pal);
        assert!(!resolved[0].contains('"'), "quote survived into an attribute value");
    }

    #[test]
    fn a_ramp_interpolates_names_as_well_as_hex() {
        // `palette(c("white", "navy"))` is the natural thing to write, and it
        // silently fell back to the default until stops learned to resolve CSS
        // names — hex-only would have made ramp stops the one place a color
        // name does not work.
        let stops = ["white", "navy"];
        assert_eq!(ramp_at(&stops, 0.0), "#ffffff");
        assert_eq!(ramp_at(&stops, 1.0), "#000080");
        let mid = ramp_at(&stops, 0.5);
        assert_ne!(mid, "#ffffff");
        assert_ne!(mid, "#000080");
        assert_ne!(mid, PALETTE_GOG[0], "a fallback here means the stops did not parse");

        // Hex forms still work, long and short.
        assert_eq!(ramp_at(&["#fff", "#000"], 0.0), "#ffffff");
        assert_eq!(ramp_at(&["#ffffff", "#000000"], 1.0), "#000000");
    }

    /// **The default's red and green differ in lightness** (ruled 2026-12-02).
    /// Under deuteranopia they differ in little else, and at `#59a14f` the green
    /// had the red's lightness, so the two were one olive. A contrast of 1.5 or
    /// more between them is what the darker green buys; the old one was 1.16.
    #[test]
    fn the_default_red_and_green_differ_in_lightness() {
        let (red, green) = (lum(PALETTE_GOG[2]), lum(PALETTE_GOG[4]));
        let ratio = (red.max(green) + 0.05) / (red.min(green) + 0.05);
        assert!(ratio >= 1.5, "red and green are {ratio:.2}:1 apart in lightness");
    }

    /// **Two far stops keep their color in the middle** (ruled 2026-12-02). Blended
    /// in sRGB, yellow to blue passed through `#808080`, a gray neither end has; in
    /// OKLab its middle is a green-blue, `#6cabc7`. And white to navy stays blue,
    /// where CIELAB turned it violet: its middle has more blue than red or green.
    #[test]
    fn two_far_stops_keep_their_color_in_the_middle() {
        let stops = ["yellow", "blue"];
        assert_eq!(ramp_at(&stops, 0.0), "#ffff00");
        assert_eq!(ramp_at(&stops, 1.0), "#0000ff");
        let mid = parse_color(&ramp_at(&stops, 0.5)).unwrap();
        for (got, want) in [(mid.0, 108.0), (mid.1, 171.0), (mid.2, 199.0)] {
            assert!((got - want).abs() <= 1.0, "{mid:?} is not OKLab's middle");
        }
        let navy = parse_color(&ramp_at(&["white", "navy"], 0.5)).unwrap();
        assert!(navy.2 > navy.0 + 40.0 && navy.0 < navy.1, "white to navy turned violet: {navy:?}");
    }

    /// The viridis family is the published map: seventeen stops, and the middle
    /// of viridis is matplotlib's own middle color.
    #[test]
    fn the_viridis_family_is_the_published_map() {
        for ramp in [RAMP_VIRIDIS, RAMP_MAGMA, RAMP_INFERNO, RAMP_PLASMA, RAMP_CIVIDIS] {
            assert_eq!(ramp.len(), 17);
        }
        assert_eq!(ramp_at(RAMP_VIRIDIS, 0.5), "#21908c");
        assert_eq!(ramp_at(RAMP_VIRIDIS, 0.25), "#3b528b");
    }

    /// A legend's strip is the ramp sampled, so the browser's sRGB blend between
    /// its stops cannot take a path the marks do not.
    #[test]
    fn a_legend_strip_is_sampled_from_the_ramp() {
        let stops = ["yellow", "blue"];
        let strip = strip_stops(&stops);
        assert_eq!(strip.len(), 17);
        assert_eq!(strip[0], "#ffff00");
        assert_eq!(strip[16], "#0000ff");
        assert_eq!(strip[8], ramp_at(&stops, 0.5));
    }

    /// Relative luminance, WCAG's definition — what "light" and "dark" actually
    /// mean when a ramp claims to be ordered. The gamma step matters: a naive
    /// weighted sum of the raw bytes calls `#0000ff` lighter than it looks and
    /// would let a genuinely disordered ramp pass.
    fn lum(hex: &str) -> f64 {
        let (r, g, b) = parse_color(hex).unwrap_or_else(|| panic!("unparseable stop {hex}"));
        let ch = |v: f64| {
            let c = v / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
    }

    #[test]
    fn the_default_ramp_runs_light_to_dark() {
        // Lightness ordering is what makes a sequential scale readable; if the
        // ends were ever swapped the plot would still render and quietly mean
        // the opposite.
        let lo = lum(&ramp_at(RAMP_BLUE, 0.0));
        let mid = lum(&ramp_at(RAMP_BLUE, 0.5));
        let hi = lum(&ramp_at(RAMP_BLUE, 1.0));
        assert!(lo > mid && mid > hi, "expected light→dark, got {lo} {mid} {hi}");
    }

    #[test]
    fn every_sequential_ramp_is_ordered() {
        // The property that makes a sequential scale mean "more" is that
        // lightness moves one way and never turns around. A mistyped hex
        // anywhere in a six-stop table still renders, and still looks like a
        // color ramp — this is what notices.
        for name in ["blue", "viridis", "magma", "inferno", "plasma", "cividis", "gray"] {
            let stops = named_ramp(name).unwrap();
            let l: Vec<f64> = stops.iter().map(|s| lum(s)).collect();
            let down = l.windows(2).all(|w| w[0] > w[1]);
            let up = l.windows(2).all(|w| w[0] < w[1]);
            assert!(down || up, "{name} turns around in lightness: {l:?}");
        }
    }

    #[test]
    fn categorical_palettes_hand_out_distinct_colors() {
        // The one property a categorical palette must have. Two categories
        // sharing a color is not a cosmetic slip: the legend still lists both,
        // so the plot claims to distinguish them and does not, and no amount of
        // reading it carefully recovers which is which. The overflow wheel
        // guarantees this past the end of a palette, and nothing guaranteed it
        // *inside* one until here.
        for (name, colors) in PALETTES {
            for (i, c) in colors.iter().enumerate() {
                assert!(parse_color(c).is_some(), "{name}[{i}] is not a color: {c}");
                assert!(
                    !colors[..i].contains(c),
                    "{name} hands out {c} twice, so two categories get one color"
                );
            }
        }
    }

    #[test]
    fn diverging_ramps_are_balanced() {
        // Three claims, and each one is a way the ramp could lie about the data.
        for name in ["blue_red", "brown_teal"] {
            let stops = named_ramp(name).unwrap();
            assert_eq!(stops.len(), 5, "{name}: two arms and a center");
            let l: Vec<f64> = stops.iter().map(|s| lum(s)).collect();

            // 1. The center is the lightest point, and lightness falls away from
            //    it in both directions — that is what makes the middle read as
            //    the middle without consulting the legend.
            assert!(l[0] < l[1] && l[1] < l[2], "{name}: low arm does not rise: {l:?}");
            assert!(l[2] > l[3] && l[3] > l[4], "{name}: high arm does not fall: {l:?}");

            // 2. The arms match. An unbalanced ramp makes one sign look stronger
            //    than the other at equal magnitude, which is a claim the data
            //    never made. 0.02 is tight — the ramps ship at under 0.007.
            assert!((l[0] - l[4]).abs() < 0.02, "{name}: ends differ by {:.4}", (l[0] - l[4]).abs());
            assert!((l[1] - l[3]).abs() < 0.02, "{name}: mids differ by {:.4}", (l[1] - l[3]).abs());

            // 3. Both turn through the shared neutral — structurally, since the
            //    arrays name the constant — and that neutral is *actually*
            //    neutral. A center with a hue in it would tip every value near
            //    zero toward one of the two signs.
            assert_eq!(stops[2], NEUTRAL, "{name}: center is not the shared neutral");
        }
        let (r, g, b) = parse_color(NEUTRAL).unwrap();
        assert!(r == g && g == b, "the neutral has a hue in it: {NEUTRAL}");
        assert_eq!(RAMP_GRAY[0], NEUTRAL, "the gray ramp starts somewhere else");
    }

}
