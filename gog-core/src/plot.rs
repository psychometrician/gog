//! The one way into the engine — a spec in, an SVG or a refusal out.
//!
//! Everything below this module can draw; only this module decides *whether to*.
//! The legality gate and the strictness policy live here together, above both
//! `legality` and `render`, because they are one decision and splitting them is
//! what caused the defect this module exists to close.
//!
//! **The defect.** The gate used to live in `gog-cli/src/main.rs`: the bridge
//! called `legality::check`, applied `GOG_STRICT`, and only then called
//! `SvgRenderer::render`. But `render` was `pub`, so anything that was not the
//! CLI — the four in-tree examples, and any future Rust, WASM or FFI binding —
//! reached the renderer without passing the gate. `point + size(continent)`
//! driven from Rust returned 2302 bytes of SVG with no error and no warning,
//! where the same sentence from R exits 2 with direction. That is a binding
//! accepted and silently dropped, which spec §12 forbids outright, and it was
//! reachable only because a policy two callers needed was written into one of
//! them (`CONTRIBUTING.md` rule 4: a helper shared by two callers belongs to
//! neither).
//!
//! **The rule this encodes.** A binding is thin — it converts a wire format and
//! prints. It does not decide what is legal. So the gate is not something a
//! caller remembers to run; it is the only door, and `SvgRenderer::render` is
//! `pub(crate)` behind it. A new binding inherits enforcement by construction
//! rather than by re-implementing the policy correctly, and the compiler is what
//! checks it: a caller outside the crate that reaches for the renderer directly
//! does not build.

use std::collections::HashMap;

use crate::data::DataFrame;
use crate::ir::{Figure, PlotSpec};
use crate::legality::{self, Diagnostic, DiagnosticKind};
use crate::render::{page, Drawn};
use crate::render::svg::{SvgRenderer, CANVAS};

/// A drawn plot, and everything the engine wants to say about it.
///
/// The diagnostics ride along on success because most of them are not refusals:
/// an **Assumption** renders and still has to be reported (§12 — "it renders,
/// but a default was chosen; confirm it is what you meant"). Returning the SVG
/// alone would drop them, which is the same silent drop one level along — so
/// the success path carries its diagnostics rather than discarding them.
///
/// Under [`Strictness::Permissive`] this list also carries the fatal ones the
/// caller asked to draw anyway. A caller reports the whole list either way.
pub struct Drawing {
    pub svg: String,
    /// Every diagnostic the check produced, in spec order. Empty means the plot
    /// is grammatical and nothing was assumed on the caller's behalf.
    pub diagnostics: Vec<Diagnostic>,
}

/// Whether a fatal diagnostic stops the render.
///
/// The escape hatch is engine-wide policy, not a CLI flag, which is why it is
/// declared here: `GOG_STRICT=0` has to mean the same thing from R, from Python
/// and from Rust, or it is a rule one binding gets wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strictness {
    /// A fatal diagnostic refuses the plot. The default, and what §12 describes.
    Strict,
    /// Draw anyway, reporting the fatal diagnostics. For migrating existing
    /// plots, and for a reader who has read the refusal and wants the picture.
    Permissive,
}

impl Strictness {
    /// Read `GOG_STRICT` — strict unless it is explicitly `0`.
    pub fn from_env() -> Self {
        match std::env::var("GOG_STRICT") {
            Ok(v) if v == "0" => Strictness::Permissive,
            _ => Strictness::Strict,
        }
    }
}

/// A drawing with `salt` mixed into every id it mints and every reference to one.
///
/// For a drawing that is embedded in a web page rather than saved: two copies of
/// one drawing in one document otherwise share their clips and textures, and the
/// second draws with the first's (`wire::RenderRequest::salt`). Both bridges call
/// it on the request's salt, so the picture a binding embeds and the redraws the
/// page asks for name their ids alike.
pub fn salted(svg: &str, salt: &str) -> String {
    crate::render::svg::salt_ids(svg, salt)
}

/// What to tell a reader whose plot was refused, after the diagnostics.
///
/// Lives beside the policy rather than in the caller, for the reason the whole
/// module exists: a second binding would otherwise write its own sentence, and
/// two wordings of one rule is how a rule stops being one.
pub const REFUSED: &str =
    "gog: nothing was rendered. Fix the above, or set GOG_STRICT=0 to draw anyway.";

/// Check `spec` against the grammar, then draw it — honoring `GOG_STRICT`.
///
/// `Err` carries every diagnostic, at least one of them fatal; the plot was not
/// drawn. `Ok` carries the SVG and any non-fatal remarks. This is the entry
/// point every binding should call.
pub fn render(
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_with(spec, data, Strictness::from_env())
}

/// [`render`] with the strictness named outright instead of read from the
/// environment — for a caller that has its own policy, and for tests, which must
/// not depend on the ambient environment to decide what the engine does.
pub fn render_with(
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
    strictness: Strictness,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_figure_with(&Figure::Plot(Box::new(spec.clone())), data, strictness)
}

/// [`render`] for a figure that may be a *page* of plots (spec §11).
///
/// One door for both, for the reason this module exists: the gate, the
/// strictness policy and the sentence a refusal ends with are one decision, and
/// a page reaching the renderer down a second path is how a binding comes to
/// enforce a rule the engine already owns.
pub fn render_figure(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_figure_with(figure, data, Strictness::from_env())
}

pub fn render_figure_with(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
    strictness: Strictness,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_figure_output(figure, data, strictness, Output::default())
}

/// What a caller asks of a drawing besides the plot itself.
///
/// A file written to disk asks for nothing, which is [`Output::default`]; a page
/// block asks for the frames that let the page read a row under the pointer
/// (`wire::RenderRequest::pointer`). Kept off the spec, as `salt` is, because it
/// is a fact about where the drawing goes, not about the plot (Law 9).
#[derive(Debug, Clone, Copy, Default)]
pub struct Output {
    pub pointer: bool,
}

/// [`render_figure`] with an [`Output`]: the entry point for a page block.
pub fn render_figure_for(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
    output: Output,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_figure_output(figure, data, Strictness::from_env(), output)
}

fn render_figure_output(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
    strictness: Strictness,
    output: Output,
) -> Result<Drawing, Vec<Diagnostic>> {
    let mut diagnostics = legality::check_figure(figure, data);

    if strictness == Strictness::Strict && diagnostics.iter().any(Diagnostic::is_fatal) {
        return Err(diagnostics);
    }

    // `render` resolves channel scope itself, idempotently, so the check having
    // already resolved a copy costs a clone and buys the two stages agreeing.
    let svg = match figure {
        // A plot states its own size, and takes the canvas when it does not
        // (`ThemeSpec::width`). Composed, the same statement sizes its cell —
        // which is `render::page`'s arithmetic, not this line's.
        // `draw` rather than `render`, for its second return: a few things are only
        // knowable once the page has a size — whether a label fits the region it
        // names is the first — and a stage that can leave something out has to be
        // able to say so (§12). They join the check's own list; none is fatal.
        Figure::Plot(spec) => {
            let theme = spec.theme.resolved();
            let (width, height, ..) = canvas_for(spec, data);
            let drawn = SvgRenderer {
                pointer: output.pointer,
                ..SvgRenderer::for_theme(&theme, width, height)
            }
            .draw(spec, data);
            diagnostics.extend(crate::render::panel_directions(drawn.remarks, &theme));
            drawn.svg
        }
        // The same two lines as the plot arm, and that is the point: a figure
        // states its own size and takes the canvas when it does not, whether it
        // is one plot or a page of them. This arm read `CANVAS` unconditionally
        // until a page had a theme to read, which made the composed figure the
        // one thing in the grammar whose size nobody could state.
        // A page with no size of its own takes the size its plots ask for, gaps
        // included, when they all ask along a direction (`Figure::ask`): an ask is
        // pixels, so a page of plots that each state a height is exactly as tall
        // as they are, and only a page with an unstated cell takes the canvas.
        // A plot that sizes its panels asks for the room that gives them that size
        // (`panels_sized`), measured as the plot alone, before the page divides.
        Figure::Page(_) => {
            let sized = maps_sized(panels_sized(figure, data), data);
            let Figure::Page(spec) = &sized else { unreachable!() };
            let (svg, remarks) = page::render_for(
                spec,
                data,
                sized.ask(true).unwrap_or(CANVAS.0),
                sized.ask(false).unwrap_or(CANVAS.1),
                output.pointer,
            );
            diagnostics.extend(remarks);
            svg
        }
    };
    // What the drawing found it cannot draw honestly is refused as the check's
    // findings are: a panel left no room by what sits beside it (ruled 2026-09-29).
    if strictness == Strictness::Strict && diagnostics.iter().any(Diagnostic::is_fatal) {
        return Err(diagnostics);
    }

    Ok(Drawing { svg, diagnostics })
}

/// **The canvas a plot is drawn on** (ruled 2026-12-21): its stated `width` and
/// `height`, else the default canvas; and with `theme(panel_width =,
/// panel_height =)`, the canvas that makes each panel that size. The last two say
/// whether each side was sized by its panels.
///
/// What surrounds a panel (tick labels, a legend, a title, the strips of a facet)
/// is known only once the plot is laid out, so the plot is drawn at the canvas,
/// its first panel measured, and the canvas widened by the difference once for
/// each column of panels (and heightened once for each row). A legend that wraps
/// differently at the new size moves the panel again, so it is measured again,
/// until no panel is more than half a pixel off.
///
/// A panel whose shape is fixed, by `ratio` or by a map's projection, takes its
/// other side from that shape when only one is stated. It is sized by the room
/// it is given rather than by itself: such a panel is shortened on one side to
/// keep its shape, so a canvas too wide for it leaves its width at the target
/// and the slack beside it, which measuring the panel alone never removes.
pub(crate) fn canvas_for(
    spec: &PlotSpec,
    data: &HashMap<String, DataFrame>,
) -> (f64, f64, bool, bool) {
    let theme = spec.theme.resolved();
    let mut width = theme.width.unwrap_or(CANVAS.0);
    let mut height = theme.height.unwrap_or(CANVAS.1);
    let draw = |w: f64, h: f64| SvgRenderer::for_theme(&theme, w, h).draw(spec, data);
    if theme.panel_width.is_none() && theme.panel_height.is_none() {
        // **A map with no stated height is as tall as it needs** (ruled 2026-12-23). Its
        // shape is the projection's, so a map of the world left a third of the default
        // image empty, above it and below. A map taller than the default is not made
        // taller: it keeps the default height, and room at its sides.
        if matches!(spec.coord, crate::ir::CoordSpace::Map(_)) && theme.height.is_none() {
            height = hundredths(height - map_slack(&draw(width, height), height));
        }
        return (width, height, false, false);
    }
    let mut drawn = draw(width, height);
    let (wanted_w, wanted_h) = panel_target(spec, &drawn);
    for _ in 0..PANEL_PASSES {
        let (dw, dh) = panel_shortfall((wanted_w, wanted_h), &drawn);
        if dw.abs() < 0.5 && dh.abs() < 0.5 {
            break;
        }
        width = (width + dw).max(40.0);
        height = (height + dh).max(40.0);
        drawn = draw(width, height);
    }
    (hundredths(width), hundredths(height), wanted_w.is_some(), wanted_h.is_some())
}

/// How much of a map's height is empty: the room above and below each panel, once for
/// each row of panels, up to what the legends beside them need.
///
/// A legend starts level with the top of the map, which is centered in its room, so
/// the room that is left still pushes a legend taller than the map down by half of it.
fn map_slack(drawn: &Drawn, height: f64) -> f64 {
    let rows = drawn.panel_grid.1 as f64;
    let empty = (drawn.panel_room.1 - drawn.panel_size.1) * rows;
    let half = 1.0 / (2.0 * rows);
    let spare = (height - drawn.legend_need - empty * half) / (1.0 - half);
    // A pixel short of the legend's need, so that rounding never leaves it out.
    empty.min(if drawn.legend_need > 0.0 { spare - 1.0 } else { empty }).max(0.0)
}

/// **A page of maps with no stated height is as tall as they need**, the rule of a map
/// drawn alone (`canvas_for`), as the height it is given here. Maps side by side share
/// their height, so the one with the least to spare decides. In a stack each map gives up
/// its own, so a wide map above a tall one takes a shorter row.
///
/// What a map can spare is read from the room it had before its panel was lined up with
/// its neighbor's (`page::map_rooms`). Lined up, the taller of two maps is cut down to
/// the shorter one's height and its room with it, so a map of the world beside a map of
/// Africa read as having nothing to spare and kept 450 empty pixels.
fn maps_sized(mut sized: Figure, data: &HashMap<String, DataFrame>) -> Figure {
    let maps = sized.plots().iter().all(|p| matches!(p.coord, crate::ir::CoordSpace::Map(_)));
    let stated = |p: &&PlotSpec| p.theme.resolved().height.is_some();
    if !maps || sized.ask(false).is_some() || sized.plots().iter().any(stated) {
        return sized;
    }
    let width = sized.ask(true).unwrap_or(CANVAS.0);
    let mut height = CANVAS.1;
    for _ in 0..PANEL_PASSES {
        let Figure::Page(page) = &sized else { return sized };
        let needs: Vec<f64> = page::map_rooms(page, data, width, height).iter()
            .map(|(drawn, cell_h)| cell_h - map_slack(drawn, *cell_h)).collect();
        let kept = fit_rows(&mut sized, &needs, &mut 0, None);
        if height - kept < 0.5 {
            break;
        }
        height = kept;
    }
    sized
}

/// State the height each row of maps needs, from what each map in it needs, in reading
/// order, and return the figure's own. Maps side by side are as tall as the tallest need
/// among them, which is the row's to state, and in a stack each map states its own.
fn fit_rows(figure: &mut Figure, needs: &[f64], at: &mut usize, gap: Option<f64>) -> f64 {
    let Figure::Page(page) = figure else {
        *at += 1;
        return hundredths(needs[*at - 1]);
    };
    let gap = page.theme.gap.or(gap);
    let stacked = page.arrange != crate::ir::Arrange::Beside;
    let rows: Vec<f64> = page.cells.iter_mut().map(|cell| {
        let need = fit_rows(cell, needs, at, gap);
        if let (Figure::Plot(spec), true) = (cell, stacked) {
            spec.theme.height = Some(need);
        }
        need
    }).collect();
    let gaps = gap.unwrap_or(crate::ir::PAGE_GAP) * rows.len().saturating_sub(1) as f64;
    let height = hundredths(match stacked {
        true => rows.iter().sum::<f64>() + gaps,
        false => rows.iter().copied().fold(0.0, f64::max),
    });
    page.theme.height = Some(height);
    height
}

/// How many times a plot that sizes its panels is drawn again to settle them.
/// The first correction is usually the last; a legend that wraps at the new
/// size takes a second, and the rest is a bound.
const PANEL_PASSES: usize = 6;

/// Whole hundredths, so the image's size reads as the number it is.
fn hundredths(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The panel width and height a plot states, each side it leaves out taken from
/// the panel's fixed shape (`ratio`, or as `drawn` measured it, a map's projection
/// or the axes of equal units) when the other side is stated.
fn panel_target(spec: &PlotSpec, drawn: &Drawn) -> (Option<f64>, Option<f64>) {
    let theme = spec.theme.resolved();
    let from_axes = matches!(spec.coord, crate::ir::CoordSpace::Map(_)) || theme.equal_units();
    let shaped = theme.shape().or_else(|| {
        from_axes.then(|| {
            let (w, h) = drawn.panel_size;
            if h > 0.0 { w / h } else { 1.0 }
        })
    });
    let wanted_w = theme.panel_width
        .or_else(|| shaped.zip(theme.panel_height).map(|(r, h)| h * r));
    let wanted_h = theme.panel_height
        .or_else(|| shaped.zip(theme.panel_width).map(|(r, w)| w / r));
    (wanted_w, wanted_h)
}

/// How much wider and taller the image has to be for its panels to reach the
/// target: each panel's shortfall once for every column (and row) of panels.
fn panel_shortfall(wanted: (Option<f64>, Option<f64>), drawn: &Drawn) -> (f64, f64) {
    let ((pw, ph), (cols, rows)) = (drawn.panel_room, drawn.panel_grid);
    (wanted.0.map_or(0.0, |t| (t - pw) * cols as f64),
     wanted.1.map_or(0.0, |t| (t - ph) * rows as f64))
}

/// A page whose plots size their panels, each plot's ask stated in pixels: the
/// `width` or `height` that gives its panels their size where the page draws
/// them. The page then divides the room as it does for any plot that states its
/// size.
///
/// The first ask is the plot's size drawn alone (`canvas_for`). On a page a plot
/// can give up an axis the plot beside it draws, which widens its panel by the
/// margin it no longer keeps, so the page is measured as it is drawn
/// (`page::panel_rooms`) and each ask corrected by its panels' difference until
/// none is more than half a pixel off.
fn panels_sized(figure: &Figure, data: &HashMap<String, DataFrame>) -> Figure {
    let mut sized = panels_sized_alone(figure, data);
    let targets: Vec<(Option<f64>, Option<f64>)> = figure.plots().into_iter()
        .map(|spec| {
            let theme = spec.theme.resolved();
            if theme.panel_width.is_none() && theme.panel_height.is_none() {
                return (None, None);
            }
            let (w, h, ..) = canvas_for(spec, data);
            panel_target(spec, &SvgRenderer::for_theme(&theme, w, h).draw(spec, data))
        })
        .collect();
    if targets.iter().all(|t| t.0.is_none() && t.1.is_none()) {
        return sized;
    }
    for _ in 0..PANEL_PASSES {
        let Figure::Page(spec) = &sized else { return sized };
        let rooms = page::panel_rooms(
            spec, data,
            sized.ask(true).unwrap_or(CANVAS.0),
            sized.ask(false).unwrap_or(CANVAS.1),
        );
        let moves: Vec<(f64, f64)> = targets.iter().zip(&rooms)
            .map(|(&t, (drawn, _))| panel_shortfall(t, drawn))
            .collect();
        if moves.iter().all(|(dw, dh)| dw.abs() < 0.5 && dh.abs() < 0.5) {
            break;
        }
        let mut at = 0;
        resize_plots(&mut sized, &moves, &mut at);
    }
    sized
}

/// Widen and heighten each plot's stated size by its move, in reading order.
fn resize_plots(figure: &mut Figure, moves: &[(f64, f64)], at: &mut usize) {
    match figure {
        Figure::Plot(spec) => {
            let (dw, dh) = moves.get(*at).copied().unwrap_or((0.0, 0.0));
            *at += 1;
            if let Some(w) = spec.theme.width.as_mut().filter(|_| dw != 0.0) {
                *w = hundredths((*w + dw).max(40.0));
            }
            if let Some(h) = spec.theme.height.as_mut().filter(|_| dh != 0.0) {
                *h = hundredths((*h + dh).max(40.0));
            }
        }
        Figure::Page(page) => {
            for cell in &mut page.cells {
                resize_plots(cell, moves, at);
            }
        }
    }
}

/// Each plot that sizes its panels, given the `width` or `height` that does it
/// when the plot is drawn alone: [`panels_sized`]'s first guess.
fn panels_sized_alone(figure: &Figure, data: &HashMap<String, DataFrame>) -> Figure {
    match figure {
        Figure::Plot(spec) => {
            let theme = spec.theme.resolved();
            if theme.panel_width.is_none() && theme.panel_height.is_none() {
                return figure.clone();
            }
            let (w, h, by_w, by_h) = canvas_for(spec, data);
            let mut sized = (**spec).clone();
            if by_w {
                sized.theme.width = Some(w);
            }
            if by_h {
                sized.theme.height = Some(h);
            }
            // The panel sizes stay: the page reads `width` and `height` for the
            // cell, and the plot's notes are told to size the panels
            // (`render::panel_directions`). The legality check has already read
            // the sentence as written.
            Figure::Plot(Box::new(sized))
        }
        Figure::Page(page) => {
            let mut sized = page.clone();
            sized.cells = page.cells.iter().map(|c| panels_sized_alone(c, data)).collect();
            Figure::Page(sized)
        }
    }
}

/// One still SVG per moment of a played plot, in order — what a caller needs to
/// assemble a file that moves where SVG animation is not read.
///
/// **Conversion, never a second renderer.** Each still comes out of the same
/// [`SvgRenderer::draw`] that draws the plot, asked to leave a different moment
/// showing; nothing here decides a tick, a color or a layout. The `png.rs`
/// history is why that distinction is written down rather than assumed — a
/// second writer with its own opinions drifted until it drew untransformed rows
/// under a transform's name, and a frame that only selects has no opinion to
/// drift from. Every scale, the color map and each legend are fitted across the
/// whole sequence one level below this, so the stills agree by construction.
///
/// `Err` for a plot with no `play`, which is not an animation and cannot become
/// one, and for a composed page — the moments of two plots are two clocks, and
/// nothing yet says whose is the file's.
pub fn render_frames(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
) -> Result<Frames, Vec<Diagnostic>> {
    render_frames_with(figure, data, Strictness::from_env())
}

/// A played plot written out as its stills, and everything the engine wants to
/// say about it — [`Drawing`]'s shape for the sequence path. The diagnostics
/// ride along on success for `Drawing`'s reason: an Assumption renders and
/// still has to be reported, and this used to return the frames alone, which
/// dropped every non-fatal diagnostic exactly where a reader cannot re-run the
/// plot to hear them.
#[derive(Debug)]
pub struct Frames {
    pub frames: Vec<String>,
    /// How long each frame holds, in seconds, in the same order — the holds the
    /// SVG's own timing uses, so a file and the plot it came from keep one pace.
    /// Computed here, from the scope-resolved spec and the data, because a hold
    /// depends on the gap each frame stands for, which only the data knows.
    pub holds: Vec<f64>,
    /// Every diagnostic the check produced, plus the first frame's render
    /// remarks. One frame's worth: the remarks are the same sentence every
    /// moment, and twelve copies of it is noise.
    pub diagnostics: Vec<Diagnostic>,
}

pub fn render_frames_with(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
    strictness: Strictness,
) -> Result<Frames, Vec<Diagnostic>> {
    let mut diagnostics = legality::check_figure(figure, data);
    if strictness == Strictness::Strict && diagnostics.iter().any(Diagnostic::is_fatal) {
        return Err(diagnostics);
    }

    let Figure::Plot(spec) = figure else {
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::Unsupported,
            message: "gog: a GIF of an arrangement is valid grammar, but this engine \
                      does not draw it: an arrangement has no single sequence to \
                      write. Two plots in one arrangement keep two clocks, and nothing \
                      says which one the file runs on. Save the played plot on its \
                      own."
                .to_string(),
        });
        return Err(diagnostics);
    };

    let levels = crate::render::svg::play_levels(spec, data);
    if levels.len() < 2 {
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::Unsupported,
            message: "gog: a GIF of a still plot is valid grammar, but this engine \
                      does not draw it: this plot does not play, so it has no frames \
                      to write. Bind a column with an order to `play` — \
                      `play(year)` — or save the still picture it already is."
                .to_string(),
        });
        return Err(diagnostics);
    }

    let theme = spec.theme.resolved();
    let (width, height, ..) = canvas_for(spec, data);
    let mut frames = Vec::with_capacity(levels.len());
    for moment in 0..levels.len() {
        let mut renderer = SvgRenderer::for_theme(&theme, width, height);
        renderer.still = Some(moment);
        // The remarks are the same sentence every moment — one render's worth is
        // what a reader needs, and twelve copies of it is noise.
        let drawn = renderer.draw(spec, data);
        if moment == 0 {
            diagnostics.extend(crate::render::panel_directions(drawn.remarks, &theme));
        }
        frames.push(drawn.svg);
    }
    // The pace comes off the *resolved* layers: a `play` written before any mark
    // lives on the plot until `resolve_scopes` hands it down, and reading the
    // unresolved layers missed its `speed`.
    let pace = crate::legality::resolve_scopes(spec)
        .layers
        .iter()
        .find_map(|l| l.encodings.get(&crate::ir::Channel::Play))
        .map_or(crate::ir::FRAME_SECONDS, |d| d.frame_seconds());
    let holds = crate::data::frame_holds(&levels).iter().map(|h| h * pace).collect();
    // The drawing's own refusals, as in `render_figure_with`.
    if strictness == Strictness::Strict && diagnostics.iter().any(Diagnostic::is_fatal) {
        return Err(diagnostics);
    }
    Ok(Frames { frames, holds, diagnostics })
}

/// [`render_figure`] for a file that holds one picture — a PNG.
///
/// The same door and the same drawing; what it adds is the one question a still
/// file raises. **A PNG is one moment**, so a figure that plays several is
/// refused rather than written as its first, which would leave every other
/// moment out without a word (§12). The direction names both ways out:
/// `save_gif()` keeps every moment, and a table holding one moment's rows draws
/// that moment as the still it is. A page is refused when any of its plots
/// plays, since the file would hold that plot's first moment alone.
pub fn render_still(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
) -> Result<Drawing, Vec<Diagnostic>> {
    render_still_with(figure, data, Strictness::from_env())
}

pub fn render_still_with(
    figure: &Figure,
    data: &HashMap<String, DataFrame>,
    strictness: Strictness,
) -> Result<Drawing, Vec<Diagnostic>> {
    let played = figure.plots().into_iter().find_map(|spec| {
        let moments = crate::render::svg::play_levels(spec, data).len();
        let field = crate::legality::resolve_scopes(spec)
            .layers
            .iter()
            .find_map(|l| l.encodings.get(&crate::ir::Channel::Play))
            .map(|d| d.field.clone())?;
        (moments >= 2).then_some((field, moments))
    });
    let Some((field, moments)) = played else {
        return render_figure_with(figure, data, strictness);
    };

    let whose = if figure.is_page() { "a plot in this arrangement" } else { "this plot" };
    let refusal = Diagnostic {
        kind: DiagnosticKind::Unsupported,
        message: format!(
            "gog: a PNG of a played plot is valid grammar, but this engine does not draw \
             it: a PNG holds one picture, and {whose} plays {moments} frames of \
             `{field}`, so every frame but the first would be left out. \
             `save_gif()` writes every frame. To save one frame as a still, \
             keep only that frame's rows in the table."
        ),
    };
    if strictness == Strictness::Strict {
        let mut diagnostics = legality::check_figure(figure, data);
        diagnostics.push(refusal);
        return Err(diagnostics);
    }
    // Drawn anyway under `GOG_STRICT=0`: the still is the first moment, which is
    // what the SVG shows before it plays, and the refusal rides along as said.
    let mut drawing = render_figure_with(figure, data, strictness)?;
    drawing.diagnostics.push(refusal);
    Ok(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Channel, Layer, Mark};
    use crate::legality::DiagnosticKind;

    /// **A map is as tall as it needs, unless its height is stated** (ruled 2026-12-23):
    /// alone, beside another map, and with a legend taller than the map beside it. Maps of
    /// different shapes leave no more room than maps of one shape (ruled 2026-12-24).
    #[test]
    fn a_map_with_no_stated_height_fits_its_image() {
        let names = |n: usize| (0..n).map(|i| format!("g{i}")).collect::<Vec<_>>();
        let df = DataFrame::new()
            .with_float("lon", (0..12).map(|i| -165.0 + 30.0 * i as f64).collect())
            .with_float("lat", (0..12).map(|i| -55.0 + 10.0 * i as f64).collect())
            .with_str("g", names(12));
        let data = HashMap::from([("w".to_string(), df)]);
        let map = || PlotSpec::new().data("w").x("lon").y("lat")
            .coord(crate::ir::CoordSpace::Map(crate::ir::MapView::default()))
            .layer(Layer::new(Mark::Point));
        let height = |f: Figure| -> f64 {
            let svg = render_figure_with(&f, &data, Strictness::Strict).expect("a map").svg;
            svg.split("height=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap()
        };
        let alone = height(map().into());
        assert!(alone > 350.0 && alone < 450.0, "{alone}");
        let mut tall = map();
        tall.theme.height = Some(600.0);
        assert_eq!(height(tall.into()), 600.0);

        let page = |arrange| Figure::Page(crate::ir::PageSpec {
            arrange, cells: vec![map().into(), map().into()], theme: Default::default(),
        });
        let beside = height(page(crate::ir::Arrange::Beside));
        assert!(beside > 180.0 && beside < 260.0, "two half as wide are half as tall: {beside}");
        assert_eq!(height(page(crate::ir::Arrange::Below)), 600.0, "a stack fills the default");

        // A map of another shape beside it is drawn at the first one's height, so the pair
        // needs no more than two of one shape. Under it, the wide map takes a shorter row.
        let tall = || {
            let mut m = map();
            m.coord = crate::ir::CoordSpace::Map(crate::ir::MapView {
                preserve: crate::ir::Preserve::Angle, ..Default::default()
            });
            m
        };
        let mixed = |arrange, cells: Vec<Figure>| Figure::Page(crate::ir::PageSpec {
            arrange, cells, theme: Default::default(),
        });
        for cells in [vec![map().into(), tall().into()], vec![tall().into(), map().into()]] {
            let pair = height(mixed(crate::ir::Arrange::Beside, cells));
            assert!(pair > 120.0 && pair < beside + 2.0, "no taller than two of one shape: {pair}, {beside}");
        }
        for cells in [vec![map().into(), tall().into()], vec![tall().into(), map().into()]] {
            let stack = height(mixed(crate::ir::Arrange::Below, cells));
            assert!(stack > 480.0 && stack < 580.0, "the wide map takes a shorter row: {stack}");
        }

        // Twelve names need more height than a map 480 px wide, and all are kept.
        let mut keyed = map();
        keyed.theme.width = Some(480.0);
        keyed.layers[0] = Layer::new(Mark::Point).encode(Channel::Color, "g");
        let svg = render_figure_with(&keyed.clone().into(), &data, Strictness::Strict).expect("a map").svg;
        assert!(names(12).iter().all(|n| svg.contains(&format!(">{n}</text>"))), "{svg}");
        assert!(height(keyed.into()) < 600.0);
    }

    /// **A map beside a cell of another length keeps its size, and so does its neighbor**
    /// (ruled 2026-12-24, from the 0.6.8 test round). The panel of a map stands centered in
    /// its cell, and lining the others up with it cut two maps stacked beside a third to
    /// 45 px tall, and a scatterplot under a map the same. Cells that begin and end together
    /// still line up.
    #[test]
    fn a_map_moves_no_neighbor_in_a_cell_of_another_length() {
        use crate::ir::Arrange::{Below, Beside};
        let at = |i: usize| (-165.0 + 30.0 * (i % 12) as f64, -55.0 + 10.0 * (i % 12) as f64);
        let df = DataFrame::new()
            .with_float("lon", (0..12).map(|i| at(i).0).collect())
            .with_float("lat", (0..12).map(|i| at(i).1).collect())
            .with_float("east", (0..12).map(|i| at(i).0).collect())
            .with_float("north", (0..12).map(|i| at(i).1).collect())
            .with_float("v", (0..12).map(|i| i as f64).collect());
        let data = HashMap::from([("w".to_string(), df)]);
        let map_of = |x: &str, y: &str| -> Figure {
            PlotSpec::new().data("w").x(x).y(y)
                .coord(crate::ir::CoordSpace::Map(crate::ir::MapView::default()))
                .layer(Layer::new(Mark::Point)).into()
        };
        let map = || map_of("lon", "lat");
        let plot = |x: &str, y: &str| -> Figure {
            PlotSpec::new().data("w").x(x).y(y).layer(Layer::new(Mark::Point)).into()
        };
        let page = |arrange, cells: Vec<Figure>| Figure::Page(crate::ir::PageSpec {
            arrange, cells, theme: Default::default(),
        });
        let drawn = |f: Figure| -> Vec<Drawn> {
            let sized = maps_sized(f, &data);
            let height = sized.ask(false).unwrap_or(CANVAS.1);
            let Figure::Page(spec) = &sized else { unreachable!() };
            page::panel_rooms(spec, &data, CANVAS.0, height).into_iter().map(|(d, _)| d).collect()
        };
        let near = |a: f64, b: f64, by: f64| (a - b).abs() < by;
        let half = drawn(page(Beside, vec![map(), map()]))[0].panel_size;

        // Two maps in one half of the page and one in the other are all as large as in a
        // plain pair, whichever half holds the two, and whatever their columns are called.
        for pair in [[map(), map()], [map(), map_of("east", "north")]] {
            let two = || page(Below, pair.to_vec());
            for cells in [vec![two(), map()], vec![map(), two()]] {
                for d in drawn(page(Beside, cells)) {
                    assert!(near(d.panel_size.0, half.0, 2.0), "{:?}, {half:?}", d.panel_size);
                }
            }
            let two = || page(Beside, pair.to_vec());
            for (wide, cells) in [(2, vec![two(), map()]), (0, vec![map(), two()])] {
                for (i, d) in drawn(page(Below, cells)).iter().enumerate() {
                    match i == wide {
                        true => assert!(d.panel_size.0 > 1.4 * half.0, "{:?}", d.panel_size),
                        false => assert!(near(d.panel_size.0, half.0, 2.0), "{:?}, {half:?}", d.panel_size),
                    }
                }
            }
        }
        // Three in a row under a map are one size.
        let three = drawn(page(Below, vec![map(), page(Beside, vec![map(), map(), map()])]));
        assert!(near(three[1].panel_size.0, three[2].panel_size.0, 2.0)
            && near(three[3].panel_size.0, three[2].panel_size.0, 2.0));

        // A scatterplot under a map is as tall as its cell lets it be.
        let under = drawn(page(Beside, vec![page(Below, vec![map(), plot("v", "lat")]), map()]));
        assert!(under[1].panel_size.1 > 200.0, "{:?}", under[1].panel_size);

        // Two cells of one length still line up, the scatterplot on the map's two sides.
        let stack = drawn(page(Below, vec![plot("v", "v"), map()]));
        assert!(near(stack[0].panel.x0, stack[1].panel.x0, 0.6) && near(stack[0].panel.x1, stack[1].panel.x1, 0.6));
    }

    /// The gapminder-shaped three rows the recorded repro used.
    fn data() -> HashMap<String, DataFrame> {
        let df = DataFrame::new()
            .with_float("gdp", vec![1329.0, 2182.0, 3677.0])
            .with_float("life", vec![43.8, 47.2, 51.5])
            .with_str(
                "continent",
                vec!["Asia", "Africa", "Europe"].into_iter().map(String::from).collect(),
            );
        let mut data = HashMap::new();
        data.insert("t".to_string(), df);
        data
    }

    fn base() -> PlotSpec {
        PlotSpec::new().data("t").x("gdp").y("life")
    }

    /// **Two copies of one drawing keep their definitions apart once each is
    /// salted.** Ids come from the drawing, so the same plot twice on one web page
    /// named one texture and one clip twice, and the second copy drew with the
    /// first's; in a hidden notebook tab the first's textures draw as nothing.
    /// Salted, the copies share no id, every reference still lands in its own
    /// copy, and a drawing with no salt is byte for byte what it was.
    #[test]
    fn a_salt_keeps_two_copies_of_one_drawing_apart() {
        let spec = PlotSpec::new().data("t").x("continent").y("life")
            .layer(Layer::new(Mark::Bar).encode(Channel::Pattern, "continent"));
        let svg = render_with(&spec, &data(), Strictness::Strict).expect("draws").svg;
        let ids = |svg: &str| -> Vec<String> {
            svg.split("id=\"").skip(1)
                .map(|s| s.split('"').next().unwrap_or("").to_string()).collect()
        };
        let refs = |svg: &str| -> Vec<String> {
            svg.split("url(#").skip(1)
                .map(|s| s.split(')').next().unwrap_or("").to_string()).collect()
        };
        assert!(svg.contains("<pattern") && !refs(&svg).is_empty(),
                "the premise: a textured bar mints definitions and uses them");

        let (a, b) = (salted(&svg, "gog-a1"), salted(&svg, "gog-b2"));
        let (ids_a, ids_b) = (ids(&a), ids(&b));
        assert!(ids_a.iter().all(|i| !ids_b.contains(i)), "two copies share no id");
        for (copy, own) in [(&a, &ids_a), (&b, &ids_b)] {
            for r in refs(copy) {
                assert!(own.contains(&r), "`url(#{r})` finds its definition in its own copy");
            }
        }
        assert_eq!(salted(&svg, "  "), svg, "a salt with nothing an id can carry salts nothing");
        assert!(!svg.contains("gog-a1"), "an unsalted drawing carries no salt");
    }

    /// **`theme(panel_width =, panel_height =)` is each panel's size, and the
    /// image is what it takes to hold them** (ruled 2026-12-21). Two plots that
    /// differ only in a legend draw panels of one size in images of two widths;
    /// a facet gives every panel the size; `ratio` turns one stated side into
    /// both; composed, a plot's cell is the room its panels need. Every way of
    /// stating the size twice is refused, and so is the size on an arrangement.
    #[test]
    fn a_stated_panel_size_is_each_panels_and_the_image_fits_round_it() {
        use crate::ir::{Arrange, CoordSpace, Figure, MapView, PageSpec};
        let panels = |svg: &str| -> Vec<(f64, f64)> {
            svg.split("<clipPath id=\"").skip(1)
                .filter_map(|c| c.split("/>").next())
                .filter(|c| c.contains("<rect"))
                .map(|c| {
                    let num = |key: &str| c.split(key).nth(1)
                        .and_then(|v| v.split('"').next())
                        .and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::NAN);
                    (num(" width=\""), num(" height=\""))
                })
                .collect()
        };
        let image = |svg: &str| -> f64 {
            svg.split(" width=\"").nth(1).and_then(|v| v.split('"').next())
                .and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
        };
        let sized = |mut spec: PlotSpec, w: Option<f64>, h: Option<f64>| {
            spec.theme.panel_width = w;
            spec.theme.panel_height = h;
            spec
        };
        let near = |got: (f64, f64), want: (f64, f64)| {
            (got.0 - want.0).abs() < 0.5 && (got.1 - want.1).abs() < 0.5
        };
        let draws = |spec: &PlotSpec| render_with(spec, &data(), Strictness::Strict)
            .expect("a stated panel size draws").svg;

        let plain = sized(base().layer(Layer::new(Mark::Point)), Some(300.0), Some(200.0));
        let keyed = sized(base().layer(Layer::new(Mark::Point)
            .encode(Channel::Color, "continent")), Some(300.0), Some(200.0));
        let (a, b) = (draws(&plain), draws(&keyed));
        for svg in [&a, &b] {
            let got = panels(svg);
            assert!(!got.is_empty() && got.iter().all(|&p| near(p, (300.0, 200.0))),
                    "each panel is 300 by 200, got {got:?}");
        }
        assert!(image(&b) > image(&a) + 20.0,
                "the legend widens the image, not the panel: {} against {}",
                image(&b), image(&a));

        let faceted = sized(base().layer(Layer::new(Mark::Point)).facet_col("continent"),
                            Some(150.0), Some(150.0));
        let got = panels(&draws(&faceted));
        assert!(got.len() == 3 && got.iter().all(|&p| near(p, (150.0, 150.0))),
                "each of the three facet panels is 150 square, got {got:?}");

        let mut shaped = sized(base().layer(Layer::new(Mark::Point)), Some(300.0), None);
        shaped.theme.ratio = Some(0.5.into());
        let got = panels(&draws(&shaped));
        assert!(!got.is_empty() && got.iter().all(|&p| near(p, (300.0, 600.0))),
                "ratio 0.5 makes a 300-wide panel 600 tall, got {got:?}");

        // Equal units give a shape the axes set, so one stated side sets the other,
        // whichever is stated (ruled 2026-12-22).
        let units = |w: Option<f64>, h: Option<f64>| {
            let table = DataFrame::new().with_float("u", vec![0.0, 10.0]).with_float("v", vec![0.0, 20.0]);
            let mut spec = sized(PlotSpec::new().data("s").x("u").y("v").layer(Layer::new(Mark::Point)), w, h);
            spec.theme.ratio = Some(crate::ir::Ratio::Named("units".into()));
            panels(&render_with(&spec, &HashMap::from([("s".to_string(), table)]), Strictness::Strict)
                .expect("equal units draw").svg)[0]
        };
        let (wide, tall) = (units(Some(300.0), None), units(None, Some(300.0)));
        assert!((wide.0 - 300.0).abs() < 0.5 && (tall.1 - 300.0).abs() < 0.5, "{wide:?} {tall:?}");
        assert!((wide.1 - 600.0).abs() < 0.5 && (tall.0 - 150.0).abs() < 0.5, "one shape: {wide:?} {tall:?}");

        let page = Figure::Page(PageSpec {
            arrange: Arrange::Beside,
            cells: vec![Figure::Plot(Box::new(plain.clone())),
                        Figure::Plot(Box::new(keyed.clone()))],
            theme: Default::default(),
        });
        let svg = render_figure_with(&page, &data(), Strictness::Strict)
            .expect("a page of sized plots draws").svg;
        let got = panels(&svg);
        assert!(got.len() == 2 && got.iter().all(|&p| near(p, (300.0, 200.0))),
                "composed, each plot keeps its panel size, got {got:?}");

        let refused = |spec: &PlotSpec, words: &str| {
            let found = render_with(spec, &data(), Strictness::Strict)
                .err().expect("refused");
            assert!(found.iter().any(|d| d.is_fatal() && d.message.contains(words)),
                    "expected a refusal saying {words:?}, got {found:?}");
        };
        let mut twice = plain.clone();
        twice.theme.width = Some(500.0);
        refused(&twice, "cannot keep both");
        let mut three = plain.clone();
        three.theme.ratio = Some(1.0.into());
        refused(&three, "Keep two of the three");
        refused(&sized(base().layer(Layer::new(Mark::Point)), Some(10.0), None),
                "at least 20");
        let mut map = plain.clone();
        map.coord = CoordSpace::Map(MapView::default());
        refused(&map, "the projection gives the other");

        let mut on_page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![Figure::Plot(Box::new(base().layer(Layer::new(Mark::Point)))),
                        Figure::Plot(Box::new(base().layer(Layer::new(Mark::Point))))],
            theme: Default::default(),
        };
        on_page.theme.panel_width = Some(200.0);
        let found = render_figure_with(&Figure::Page(on_page), &data(), Strictness::Strict)
            .err().expect("an arrangement refuses a panel size");
        assert!(found.iter().any(|d| d.is_fatal() && d.message.contains("panel_width")),
                "the refusal names the setting, got {found:?}");
    }

    /// A legal plot draws, and says nothing.
    #[test]
    fn a_grammatical_plot_renders_with_no_diagnostics() {
        let spec = base().layer(Layer::new(Mark::Point));
        let drawn = render_with(&spec, &data(), Strictness::Strict).expect("should render");
        assert!(drawn.svg.contains("<svg"));
        assert!(
            drawn.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            drawn.diagnostics
        );
    }

    /// The recorded repro, and the reason this module exists: `size` is
    /// continuous-only on `point`, so a categorical column is Illegal. Before the
    /// gate moved down, this returned 2302 bytes of SVG from Rust while exiting 2
    /// from R — the one path that silently dropped a binding.
    #[test]
    fn an_illegal_plot_is_refused_not_drawn() {
        let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Size, "continent"));
        let diagnostics = render_with(&spec, &data(), Strictness::Strict)
            .err()
            .expect("`point + size(continent)` must not render");
        assert!(diagnostics.iter().any(Diagnostic::is_fatal));
        assert!(
            diagnostics.iter().any(|d| d.kind == DiagnosticKind::Illegal
                && d.message.contains("size(continent)")),
            "refusal must name the binding it refuses: {diagnostics:?}"
        );
    }

    /// `GOG_STRICT=0` draws the same plot and still reports why it should not
    /// have. The escape hatch downgrades the refusal; it never hides it.
    #[test]
    fn permissive_draws_the_illegal_plot_and_still_reports_it() {
        let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Size, "continent"));
        let drawn = render_with(&spec, &data(), Strictness::Permissive)
            .expect("GOG_STRICT=0 draws anyway");
        assert!(drawn.svg.contains("<svg"));
        assert!(
            drawn.diagnostics.iter().any(Diagnostic::is_fatal),
            "the fatal diagnostic must survive into the drawing, not be swallowed"
        );
    }

    /// An Assumption is not a refusal, so it must arrive *with* the picture.
    /// Dropping it here would be the same silent drop the module closes, one
    /// level along. A bare `bar` with no `y` assumes `count`.
    #[test]
    fn a_non_fatal_remark_rides_along_with_the_drawing() {
        let df = DataFrame::new().with_str(
            "continent",
            vec!["Asia", "Africa", "Asia"].into_iter().map(String::from).collect(),
        );
        let mut data = HashMap::new();
        data.insert("t".to_string(), df);

        let spec = PlotSpec::new()
            .data("t")
            .x("continent")
            .layer(Layer::new(Mark::Bar).transform(crate::ir::Transform::Count));
        let drawn = render_with(&spec, &data, Strictness::Strict).expect("should render");
        assert!(drawn.svg.contains("<svg"));
        assert!(
            drawn.diagnostics.iter().all(|d| !d.is_fatal()),
            "nothing fatal here: {:?}",
            drawn.diagnostics
        );
    }

    /// The default entry point is the one that reads the environment. Without an
    /// explicit `GOG_STRICT=0` it must refuse, so a binding that forgets to think
    /// about strictness gets the strict behavior rather than the lenient one.
    #[test]
    fn the_default_entry_point_is_strict() {
        if std::env::var("GOG_STRICT").is_ok() {
            return; // the ambient environment is deciding; nothing to prove here
        }
        let spec = base().layer(Layer::new(Mark::Point).encode(Channel::Size, "continent"));
        assert!(render(&spec, &data()).is_err());
    }

    // ---- a page states its own size ---------------------------------------
    //
    // The tests below are at *this* level and not in `render::page`, because the
    // defect they pin was here: `render::page` has always drawn at whatever size
    // it was handed, and this module handed it the canvas whatever the figure
    // said. A test one layer down would have passed throughout.

    fn beside(cells: Vec<Figure>, theme: crate::ir::ThemeSpec) -> Figure {
        Figure::Page(crate::ir::PageSpec { arrange: crate::ir::Arrange::Beside, cells, theme })
    }

    fn two_plots() -> Vec<Figure> {
        vec![
            base().layer(Layer::new(Mark::Point)).into(),
            base().layer(Layer::new(Mark::Point)).into(),
        ]
    }

    /// A composed figure is drawn at the size it asks for.
    ///
    /// Two plots side by side split the *width* and share one height, so when
    /// neither asks for a height and the page cannot state one, every cell gets
    /// a plot's worth of height however little is in it. That is what left two
    /// thirds of a composed cube's panel empty: the cube fits its panel with one
    /// uniform scale, the width bound it, and nothing could ask for a shorter
    /// figure.
    #[test]
    fn a_page_is_drawn_at_the_size_it_states() {
        let theme = crate::ir::ThemeSpec { height: Some(310.0), ..Default::default() };
        let drawn = render_figure(&beside(two_plots(), theme), &data()).expect("should render");
        assert!(
            drawn.svg.contains(r#"width="800" height="310""#),
            "the page asked to be 310px tall and was drawn {}",
            &drawn.svg[..drawn.svg.find('>').unwrap_or(120)]
        );
        assert!(drawn.svg.contains(r#"viewBox="0 0 800 310""#), "and the viewBox agrees");
    }

    /// And a page that asks for nothing is still the canvas, which is every
    /// composed figure written before this could be stated.
    #[test]
    fn a_page_that_states_no_size_takes_the_canvas() {
        let drawn = render_figure(&beside(two_plots(), Default::default()), &data())
            .expect("should render");
        assert!(drawn.svg.contains(r#"width="800" height="600""#));
    }

    /// A page takes the two theme properties whose subject is the figure, and
    /// refuses the ones whose subject is a panel — with the sentence that says
    /// where to write them instead. Silence here would be the accept-and-drop
    /// §12 forbids, and it is what a page did with every atom until now.
    #[test]
    fn a_panel_property_on_a_page_is_refused_with_direction() {
        let theme = crate::ir::ThemeSpec {
            grid: Some("none".to_string()),
            height: Some(310.0),
            ..Default::default()
        };
        let figure = beside(two_plots(), theme);
        let refused = render_figure(&figure, &data())
            .err()
            .expect("a page must say it cannot use `grid`, not drop it");
        let said = refused
            .iter()
            .find(|d| d.message.contains("theme(grid = )"))
            .expect("and the refusal must name the property it refuses");
        assert_eq!(said.kind, DiagnosticKind::Unsupported);
        assert!(
            said.message.contains("before composing"),
            "a refusal names what to do next: {}",
            said.message
        );
        // And the size it *can* state is untouched by the refusal of the one it
        // cannot: under `GOG_STRICT=0` the same figure draws, 310px tall.
        let drawn = render_figure_with(&figure, &data(), Strictness::Permissive)
            .expect("GOG_STRICT=0 draws anyway");
        assert!(drawn.svg.contains(r#"height="310""#));
    }

    /// `theme(legend = )` names a side of the plot, one of four, and nothing else.
    /// `none` is the likeliest other word, so its refusal says where a key is left
    /// out: on its channel. A page draws no legend of its own, so it refuses the
    /// property toward the plot whose keys it would move.
    #[test]
    fn a_legend_side_is_one_of_four_and_a_page_has_none() {
        let keyed = |side: &str| {
            let mut spec = base().layer(Layer::new(Mark::Point).encode(Channel::Color, "continent"));
            spec.theme.legend = Some(side.to_string());
            Figure::Plot(Box::new(spec))
        };
        for side in ["right", "left", "top", "bottom"] {
            assert!(render_figure_with(&keyed(side), &data(), Strictness::Strict).is_ok(), "{side}");
        }
        let refused = render_figure_with(&keyed("none"), &data(), Strictness::Strict)
            .err().expect("`none` is not a side");
        assert!(refused.iter().any(|d| d.kind == DiagnosticKind::Illegal
            && d.message.contains("`theme(legend = \"none\")` is not a side of the plot")
            && d.message.contains("set `legend` to false on the channel it decodes")),
            "{refused:?}");

        let theme = crate::ir::ThemeSpec { legend: Some("bottom".to_string()), ..Default::default() };
        let page = render_figure_with(&beside(two_plots(), theme), &data(), Strictness::Strict)
            .err().expect("a page has no legend to place");
        assert!(page.iter().any(|d| d.kind == DiagnosticKind::Unsupported
            && d.message.contains("theme(legend = )")), "{page:?}");
    }

    // -- the palette vocabulary, checked across the two layers that hold it ---
    //
    // `legality` says which names may be written; `render::palette` says what
    // colors they are. The layering forbids either from reading the other, so
    // this module — the only one above both — is where the two halves are made
    // to agree. Both directions matter and they fail differently: a name legal
    // but unresolvable draws the *default's* colors with no complaint, and a
    // name resolvable but illegal is a palette nobody can reach.

    /// Every legal name resolves to colors of its own.
    #[test]
    fn every_named_palette_resolves_to_its_own_colors() {
        use crate::legality::{CATEGORICAL_PALETTES, DIVERGING_RAMPS, SEQUENTIAL_RAMPS};
        use crate::render::palette::{named_palette, named_ramp, PALETTE_GOG, RAMP_BLUE};

        for name in SEQUENTIAL_RAMPS.iter().chain(DIVERGING_RAMPS) {
            let stops = named_ramp(name)
                .unwrap_or_else(|| panic!("`palette(\"{name}\")` is legal but resolves to nothing"));
            assert!(stops.len() >= 2, "{name}: a ramp needs two stops to interpolate");
            if *name != "blue" {
                assert_ne!(stops, RAMP_BLUE, "{name} silently resolves to the default ramp");
            }
        }
        for name in CATEGORICAL_PALETTES {
            let colors = named_palette(name)
                .unwrap_or_else(|| panic!("`palette(\"{name}\")` is legal but resolves to nothing"));
            if *name != "gog" {
                assert_ne!(colors, PALETTE_GOG, "{name} silently resolves to the default palette");
            }
        }
    }

    /// And every set of colors has a name that can reach it.
    #[test]
    fn every_resolvable_palette_is_legal_to_write() {
        use crate::legality::{CATEGORICAL_PALETTES, DIVERGING_RAMPS, SEQUENTIAL_RAMPS};
        use crate::render::palette::{PALETTES, RAMPS};

        for (name, _) in RAMPS {
            assert!(
                SEQUENTIAL_RAMPS.contains(name) || DIVERGING_RAMPS.contains(name),
                "the ramp `{name}` exists but no sentence can ask for it"
            );
        }
        for (name, _) in PALETTES {
            assert!(
                CATEGORICAL_PALETTES.contains(name),
                "the palette `{name}` exists but no sentence can ask for it"
            );
        }
    }

    /// The ramps gog derives keep their palest stop on the page.
    ///
    /// `RAMP_BLUE`'s range is compressed for this reason — gog draws *points*,
    /// and a 4.5px dot at 1.25:1 against the panel is invisible, so a scale
    /// whose pale end fades into the surface cannot say "small" and "absent"
    /// apart. The claim spans two modules (the stops here, `PANEL_BG` in the
    /// renderer), which is what puts the test in this one.
    ///
    /// The imported ramps are deliberately exempt and listed by name: viridis
    /// and its three siblings end on a near-white by design, and re-tuning them
    /// would leave gog shipping something called `magma` that is not magma.
    /// That is the trade the book states rather than a gap in the rule.
    #[test]
    fn gog_derived_ramps_keep_their_pale_end_on_the_page() {
        use crate::render::palette::{parse_color, RAMPS};
        use crate::render::svg::PANEL_BG;

        let lum = |hex: &str| {
            let (r, g, b) = parse_color(hex).unwrap();
            let ch = |v: f64| {
                let c = v / 255.0;
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
        };
        let panel = lum(PANEL_BG);
        let contrast = |hex: &str| {
            let (a, b) = (lum(hex) + 0.05, panel + 0.05);
            if a > b { a / b } else { b / a }
        };

        const IMPORTED: &[&str] = &["viridis", "magma", "inferno", "plasma", "cividis"];
        for (name, stops) in RAMPS {
            if IMPORTED.contains(name) {
                continue;
            }
            let palest = stops
                .iter()
                .copied()
                .max_by(|a, b| lum(a).partial_cmp(&lum(b)).unwrap())
                .unwrap();
            assert!(
                contrast(palest) >= 2.10,
                "{name}: palest stop {palest} holds only {:.2}:1 against the panel — \
                 `RAMP_BLUE` sets the bar at 2.10",
                contrast(palest)
            );
        }
    }

    /// Three rows, one for each year, for the plots that play.
    fn years() -> HashMap<String, DataFrame> {
        let mut data = data();
        let df = data.remove("t").unwrap().with_float("year", vec![2000.0, 2001.0, 2002.0]);
        data.insert("t".to_string(), df);
        data
    }

    /// **A PNG is one moment, so a played plot is refused for it** (ruled
    /// 2026-10-15). Written as its first moment it would leave the other two out
    /// without a word; the refusal counts the moments, names the column, and
    /// points to both ways out. A still plot draws exactly what the SVG path
    /// draws, and a page with a played cell is refused for the same reason.
    #[test]
    fn a_png_holds_one_frame_and_refuses_a_played_plot() {
        let played = PlotSpec::new().data("t").x("gdp").y("life")
            .layer(Layer::new(Mark::Point).encode(Channel::Play, "year"));
        let refused = render_still_with(
            &Figure::Plot(Box::new(played.clone())), &years(), Strictness::Strict,
        )
        .err()
        .expect("a played plot is not one picture");
        let said: Vec<&str> = refused.iter().map(|d| d.message.as_str()).collect();
        assert!(
            said.iter().any(|m| m.contains("this plot plays 3 frames of `year`")
                && m.contains("`save_gif()` writes every frame")),
            "{said:?}"
        );

        let still = Figure::Plot(Box::new(base().layer(Layer::new(Mark::Point))));
        let png = render_still_with(&still, &data(), Strictness::Strict).expect("draws");
        let svg = render_figure_with(&still, &data(), Strictness::Strict).expect("draws");
        assert_eq!(png.svg, svg.svg, "a still is the SVG path's drawing, unchanged");

        let page = Figure::Page(crate::ir::PageSpec {
            arrange: crate::ir::Arrange::Beside,
            cells: vec![
                Figure::Plot(Box::new(base().layer(Layer::new(Mark::Point)))),
                Figure::Plot(Box::new(played.clone())),
            ],
            theme: Default::default(),
        });
        let refused = render_still_with(&page, &years(), Strictness::Strict)
            .err()
            .expect("a page with a played cell is not one picture");
        assert!(
            refused.iter().any(|d| d.message.contains("a plot in this arrangement plays 3")),
            "{refused:?}"
        );

        // Under `GOG_STRICT=0` the first moment is drawn and the refusal is said.
        let drawn = render_still_with(
            &Figure::Plot(Box::new(played)), &years(), Strictness::Permissive,
        )
        .expect("drawn anyway when asked");
        assert!(drawn.diagnostics.iter().any(|d| d.message.contains("a PNG holds one picture")));
    }

    /// **A played plot is a sequence of frames**, which is the word `play()`'s own
    /// messages use. The still-plot refusal said "moments", the one message that did.
    #[test]
    fn a_still_plot_has_no_frames_to_write() {
        let still = Figure::Plot(Box::new(base().layer(Layer::new(Mark::Point))));
        let refused = render_frames_with(&still, &data(), Strictness::Strict)
            .expect_err("a plot with no play is not a sequence");
        let said: Vec<&str> = refused.iter().map(|d| d.message.as_str()).collect();
        assert!(said.iter().any(|m| m.contains("does not play, so it has no frames to write")),
            "{said:?}");
        assert!(said.iter().all(|m| !m.contains("moments")), "{said:?}");
    }
}
