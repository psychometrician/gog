//! A finished SVG → pixels, for the two raster files this bridge writes.
//!
//! **This module converts; it never draws.** It is handed finished SVG by
//! `gog_core::plot` and turns it into pixels, so it holds no opinion about a
//! tick, a color or a layout and has none to disagree with the engine about.
//! That separation is the condition under which raster output was allowed at
//! all: a second writer that decides things drifts, and the last one to do so
//! ended up drawing untransformed rows under a transform's name.
//!
//! It lives in the bridge rather than in `gog-core` for the same reason the
//! bridge exists. A font stack and a rasterizer are a large dependency, and the
//! engine every binding's correctness rests on stays at `serde` — the crate that
//! decides what a plot *is* should not also carry the machinery for one of the
//! ways it can be written out.
//!
//! The SVG remains the reference: it is resolution independent, its text is
//! still text, and it is what the parity harness compares. A raster is none of
//! those, and depends besides on which fonts the machine writing it has
//! installed, so it is a derived artifact and is treated as one.

use resvg::{tiny_skia, usvg};

/// What the SVG is read with: the machine's own fonts, loaded once.
///
/// Loaded by the caller and passed in, not per picture. Twelve loads of a font
/// database cost more than the twelve rasterizations of a GIF they would serve,
/// and every frame of one sequence resolves the same families anyway.
///
/// **A computer with no fonts gets a picture with no letters, and is told so.**
/// The rasterizer leaves out text it has no font for, and says nothing: a bare
/// server or a small container would write a plot with no title, no numbers on
/// its axes and an empty legend. That is a silent drop (§12), so the bridge says
/// what was left out and how to get it back.
pub fn options() -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    if options.fontdb.len() == 0 {
        eprintln!(
            "gog: no fonts were found on this computer, so the picture has no text: \
             no title, no numbers on the axes and no legend labels. Install a font, \
             such as the DejaVu fonts, and save it again, or save an SVG with \
             `save_svg()`, whose text the viewer's browser draws."
        );
    }
    options
}

/// What a picture of more than a million shapes is told.
///
/// The reader of the SVG stops at a million parts, a limit written into its
/// code rather than an option. Its own words, "SVG data parsing failed cause
/// nodes limit reached", name the parser and not the plot, and such a plot is
/// one point per row of a million-row table, so the message says that and
/// offers the sentence that draws it at any size. Refused rather than drawn in
/// pieces (ruled 2026-12-05): cutting the SVG apart to read it a piece at a
/// time would be a second drawing path (§14), and the picture it makes, a
/// million overlapping points, hides the density that `zone * bin` shows.
pub fn too_many_shapes(what: &str) -> String {
    format!(
        "{what} draws more than a million shapes, and `save_png()` and \
         `save_gif()` can draw at most a million. Count the rows in cells instead: \
         `zone * bin` in place of `point` draws one cell for many rows and shows \
         where they are dense. Or keep every shape in an SVG, with `save_svg()`."
    )
}

/// What a GIF of more than a million shapes is told (ruled 2026-12-06).
///
/// Each frame of a played plot holds the shapes of every moment and shows one,
/// so the limit counts the frames together and the reader of the SVG stops at
/// the first, whatever it shows: "frame 1 draws more than a million shapes" was
/// said of a frame showing ten points. The message counts what is counted.
pub fn too_many_shapes_in_frames() -> String {
    "This plot's frames draw more than a million shapes together, and `save_gif()` \
     draws at most a million across all its frames. Count the rows in cells instead: `zone * bin` in \
     place of `point` draws one cell for many rows and shows where they are dense. \
     Or keep every shape in an SVG, with `save_svg()`."
        .to_string()
}

/// One SVG drawn into pixels at `scale` times its own size, on white.
///
/// `what` names the picture in an error, "frame 3" or "the plot", so a failure
/// says which one it was.
pub fn rasterize(
    svg: &str,
    scale: f32,
    options: &usvg::Options<'_>,
    what: &str,
) -> Result<tiny_skia::Pixmap, String> {
    let svg = displacement_for_resvg(svg);
    let tree = usvg::Tree::from_str(&svg, options).map_err(|e| match e {
        usvg::Error::ParsingFailed(usvg::roxmltree::Error::NodesLimitReached)
        | usvg::Error::ElementsLimitReached => too_many_shapes(what),
        e => format!("{what} could not be read back: {e}"),
    })?;
    let canvas = tree.size();
    // Rounded rather than truncated, so a canvas whose scaled height lands a
    // hair under an integer does not lose its bottom row of pixels.
    let (w, h) = (
        (canvas.width() * scale).round() as u32,
        (canvas.height() * scale).round() as u32,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| format!("{w}x{h} is not a size that can be drawn"))?;
    // Filled opaque first. A GIF spends one palette entry on transparency, and
    // blending the plot's own background into it would fringe every glyph —
    // text is where a partly transparent edge shows worst. A PNG is filled the
    // same way, so the two files of one plot have the same white around it.
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

/// The hand-drawn bend, as this rasterizer reads it (ruled 2026-12-08).
///
/// resvg 0.45 applies an `feDisplacementMap`'s `scale` twice: once when it
/// sizes the map for the canvas (`scale_coordinates`) and again for each pixel
/// (`displacement_map::apply`). So `scale="12"` moves ink by 144 times the map's
/// value, where a browser and librsvg move it by 12. `theme(sketch = true)` is
/// the one place gog writes the element, and its bend came out about thirty
/// pixels wide in a PNG and a few in the page. Handing resvg the square root
/// gives back the bend that every other reader of the same SVG draws.
/// `a_sketched_line_bends_as_far_as_in_a_browser` draws a bent line and
/// measures it, so a resvg that fixes this fails the test rather than quietly
/// shrinking the bend.
fn displacement_for_resvg(svg: &str) -> std::borrow::Cow<'_, str> {
    const TAG: &str = "<feDisplacementMap";
    const KEY: &str = " scale=\"";
    if !svg.contains(TAG) {
        return std::borrow::Cow::Borrowed(svg);
    }
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find(TAG) {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let end = tail.find('>').map_or(tail.len(), |e| e + 1);
        let element = &tail[..end];
        let value = element.find(KEY).map(|k| k + KEY.len()).and_then(|from| {
            let len = element[from..].find('"')?;
            let v = element[from..from + len].parse::<f64>().ok().filter(|v| *v > 0.0)?;
            Some((from, len, v))
        });
        match value {
            Some((from, len, v)) => {
                out.push_str(&element[..from]);
                out.push_str(&v.sqrt().to_string());
                out.push_str(&element[from + len..]);
            }
            None => out.push_str(element),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far, top to bottom, the dark pixels of a bent line reach.
    fn spread(pixmap: &tiny_skia::Pixmap) -> u32 {
        let w = pixmap.width();
        let rows: Vec<u32> = pixmap.pixels().iter().enumerate()
            .filter(|(_, p)| p.red() < 128)
            .map(|(i, _)| i as u32 / w)
            .collect();
        rows.iter().max().unwrap() - rows.iter().min().unwrap() + 1
    }

    /// A line under the sketch filter, as `theme(sketch = true)` writes it,
    /// strays by at most half the scale either way, in a PNG as on a page.
    #[test]
    fn a_sketched_line_bends_as_far_as_in_a_browser() {
        let svg = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100">"#,
            r#"<filter id="s" filterUnits="userSpaceOnUse" x="0" y="0" width="400" height="100" color-interpolation-filters="sRGB">"#,
            r#"<feTurbulence type="fractalNoise" baseFrequency="0.012" numOctaves="2" seed="3" result="w"/>"#,
            r#"<feDisplacementMap in="SourceGraphic" in2="w" scale="12" xChannelSelector="R" yChannelSelector="G"/>"#,
            r#"</filter><g filter="url(#s)"><line x1="0" y1="50" x2="400" y2="50" stroke="black" stroke-width="2"/></g></svg>"#,
        );
        let options = usvg::Options::default();
        for scale in [1.0f32, 2.0] {
            let bent = spread(&rasterize(svg, scale, &options, "the plot").unwrap());
            // A 2 px line, and 6 px of bend either way at most.
            assert!(bent as f32 <= (2.0 + 12.0) * scale + 2.0, "{bent} px at {scale}x");
            assert!(bent as f32 > 2.0 * scale + 1.0, "it bends at all: {bent} px at {scale}x");
        }
        let straight = svg.replace(r#" filter="url(#s)""#, "");
        assert!(spread(&rasterize(&straight, 1.0, &options, "the plot").unwrap()) <= 3);
    }

    fn shapes(n: usize) -> String {
        let mut svg = String::from(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#,
        );
        for _ in 0..n {
            svg.push_str(r#"<rect width="1" height="1"/>"#);
        }
        svg.push_str("</svg>");
        svg
    }

    #[test]
    fn more_than_a_million_shapes_is_refused_in_gog_words() {
        let options = usvg::Options::default();
        assert!(rasterize(&shapes(3), 1.0, &options, "the plot").is_ok());
        let e = rasterize(&shapes(1_000_001), 1.0, &options, "frame 2").unwrap_err();
        assert!(e.starts_with("frame 2 draws more than a million shapes"), "{e}");
        assert!(e.contains("`zone * bin`") && e.contains("`save_svg()`"), "{e}");
        assert!(!e.contains("read back") && !e.contains("nodes limit"), "{e}");
    }
}
