//! The page — separate plots arranged together, and the one rule relating them.
//!
//! Faceting is one plot split by a variable; composition is several plots on one
//! page, each keeping its own coordinate space (spec §11). Everything a page
//! does beyond *arranging* comes from a single derivation:
//!
//! > **The same column on the same axis in two composed plots is one axis** —
//! > one scale, one panel extent, drawn once.
//!
//! **And one scale asks for less than one axis** (ruled 2026-12-22). Two plots
//! that read a column in opposite directions, or write different ticks for it,
//! cannot draw one axis, but a length still means the same number in both. They
//! share the range (`share_scale`), and each draws its own axis over it. That is
//! a population pyramid: two bar plots back to back, one of them reversed.
//!
//! The rule is the whole of the marginal plot. `top / (main | right)` puts a
//! histogram of `speed` above a scatter of `speed` against `dist`, and a
//! histogram of `dist` beside it: `top` and `main` share `speed` on x, so the
//! histogram's panel is squeezed to the scatter's panel and the `speed` axis is
//! ticked once, underneath; `main` and `right` share `dist` on y the same way.
//! The blank top-right corner is not a spacer anyone asked for — it is the room
//! the shared extent left over.
//!
//! **Panels in one row or column line up** (ruled 2026-09-26 from
//! before-and-after renders). After sharing, `align` moves each panel edge on a
//! common page line inward to the widest margin on that line, so a row shares a
//! top and a bottom and a column a left and a right, whether or not the plots
//! share a column. It is part of arranging, not a second kind of sharing: no
//! scale and no axis passes between the plots. Four kinds of edge are left
//! alone: an edge fixed by a shared column (unless every plot sharing it is on
//! the line), the side a plot gives up to a neighbor (which keeps a marginal
//! flush), a plot whose measured panel `Fit` cannot hand back (a stated
//! `ratio`, a freed axis, a folded facet), and a map centered in its room beside
//! a cell of another length (`stands_apart`). The cost is room: the plot with the
//! narrower margin gives up the difference, up to a legend's width above or
//! below a neighbor with a key.
//!
//! **Panels, not cells, are the same size** (ruled 2026-11-14
//! from before-and-after renders of the book's 98 composed figures). The page
//! measures what each plot keeps outside its panels (tick labels, axis names,
//! its title, a legend at its side), gives each plot that, and splits only what
//! is left evenly between the panels (`arranged`, `divide_even`). A plot that
//! gives its axis to a neighbor therefore no longer spends the room on a wider
//! panel. A stated size (`theme(width =, height =)`) is still the cell's, and a
//! plot that shapes its own panel (a `ratio`, a `map`) or draws inside its panel
//! area (a freed axis, a folded facet) leaves its page split evenly.
//!
//! **Why the axis is drawn once.** Two plots that share an axis would otherwise
//! draw it twice, identically, one above the other. A facet already answers this
//! for its panels (`layout::PanelGrid::labels_x`: tick labels only under the
//! bottom row) and the answer carries over word for word with "panel" read as
//! "plot" — which is also what makes the marginal histogram sit flush against the
//! scatter, since an axis it does not draw costs it no margin.
//!
//! **Why each cell is rendered twice.** A plot's panel rectangle is the *end* of
//! its layout: it depends on the tick labels, which depend on the ticks, which
//! depend on the transformed frames. So the page asks each plot where it would
//! put its panel by having it draw one (`Drawn`), intersects the answers, and
//! has it draw again knowing the page's. The alternative — predicting the
//! rectangle without rendering — is a second implementation of the layout, and
//! two implementations of one rule is how a rule stops being one.

use std::collections::HashMap;

use crate::data::DataFrame;
use crate::ir::{Arrange, Channel, Figure, PageSpec, PlotSpec};
use crate::legality::{AxisReading, Diagnostic, DiagnosticKind};
use crate::render::layout::Fit;
use crate::render::svg::SvgRenderer;
use crate::render::{Drawn, Layout};

/// Space between two cells of a page, in px.
///
/// Wider than the panel gap a facet uses (`layout::PANEL_GAP`), and the reason is
/// that the two are not the same measurement even though both sit between two
/// rectangles. A facet panel is a *bare* rectangle: its neighbor begins where its
/// frame ends, and 8px of air is plenty. A page cell is a whole plot, so it ends
/// in an **axis title**, and this gap has to separate that title from the next
/// plot rather than one frame from another.
///
/// The two shared one constant until 2026-07-29, on the argument that a reader
/// should not have to learn that one kind of neighbor sits closer than another.
/// That argument reads well and describes the wrong thing: the neighbors are not
/// alike, so one number for both is a coincidence rather than a consistency. What
/// it produced was a 13px axis title sitting 8px from the next plot's frame,
/// which reads as crowded at any zoom below 1:1. Nothing was ever clipped, and
/// the browser's own box for the label clears its cell by `10 * scale` px at
/// every width; it simply looked wrong, which for a manual is the same problem.
const CELL_GAP: f64 = crate::ir::PAGE_GAP;

/// How much of a shared extent has to survive the intersection for the panels to
/// be aligned to it, in px.
///
/// Two plots *side by side* on the same x column share the scale but not the
/// place: their panels are in different parts of the page, so intersecting them
/// leaves nothing (or a sliver where they nearly touch). The scale is still
/// shared — it is the same variable — but each keeps its own extent and draws
/// its own axis. This is the number that tells the two cases apart.
const ALIGNABLE: f64 = 24.0;

/// One plot and the rectangle of the page it was given.
struct Cell<'a> {
    spec: &'a PlotSpec,
    rect: Layout,
}

/// [`render_for`] with no pointer, the drawing a file holds, as the tests ask.
#[cfg(test)]
pub(crate) fn render(
    page: &PageSpec,
    data: &HashMap<String, DataFrame>,
    width: f64,
    height: f64,
) -> (String, Vec<Diagnostic>) {
    render_for(page, data, width, height, false)
}

/// Draw a page. `width`/`height` are the whole canvas; the cells divide it.
/// `pointer` asks for the frames a block reads rows under the pointer from
/// (`wire::RenderRequest::pointer`); only the drawing a reader sees asks.
pub(crate) fn render_for(
    page: &PageSpec,
    data: &HashMap<String, DataFrame>,
    width: f64,
    height: f64,
    pointer: bool,
) -> (String, Vec<Diagnostic>) {
    let root = Figure::Page(page.clone());
    let mut diagnostics = Vec::new();
    let (cells, fits, specs, _) = settled(&root, width, height, data, &mut diagnostics);

    // Pass two: each plot draws again, knowing what the page decided.
    let mut svg = String::with_capacity(96 * 1024);
    // A page is a group of images rather than one: each cell's own `<svg>` carries
    // its accessible name (`svg::accessible_name`), and a root role of `img` would
    // hide them all from a screen reader behind one name for the lot.
    let count = cells.len();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\" role=\"group\" aria-label=\"An arrangement of {count} plots\">\n"
    ));
    // The page's own canvas fills the gaps between its cells, and it goes when
    // every cell's background paints nothing, for the reason a plot's does
    // (`svg::render`): a figure asked to be transparent is placed on a page whose
    // color it cannot know, and a white floor under it would hide that page. One
    // cell with a background of its own keeps the page white, since a floor is
    // one color and that cell has already said what it sits on.
    let see_through = cells.iter().all(|c| {
        c.spec.theme.resolved().background.as_deref().is_some_and(crate::color::paints_nothing)
    });
    if !see_through {
        svg.push_str(&format!(
            "  <rect width=\"{width}\" height=\"{height}\" fill=\"white\"/>\n"
        ));
    }
    for (i, cell) in cells.iter().enumerate() {
        let drawn = SvgRenderer {
            fit: fits[i].clone(),
            pointer,
            composed: true,
            cell: Some(i),
            ..SvgRenderer::for_theme(&specs[i].theme.resolved(), width_of(cell), height_of(cell))
        }
        .draw(&specs[i], data);
        // Nested rather than translated: an `<svg>` inside an `<svg>` is its own
        // viewport, so every cell keeps the coordinates it drew itself in and
        // nothing inside it has to know it was composed. Ids stay safe because
        // the engine derives them from content — a clip from its rectangle, a
        // gradient from its stops — so two cells collide only where they are
        // asking for the same thing (`svg::clip_id`, `legend`'s ramp id).
        svg.push_str(&nest(&drawn.svg, cell.rect.x0, cell.rect.y0));
        let drawn = Drawn {
            remarks: crate::render::panel_directions(drawn.remarks, &specs[i].theme),
            ..drawn
        };
        // What the *second* pass found, never the first: pass one draws every plot
        // at its own size to measure it, and a page then resizes it, so a remark
        // about what fits is only true of the drawing that reaches the reader.
        diagnostics.extend(drawn.remarks);
    }
    svg.push_str("</svg>\n");
    (svg, diagnostics)
}

/// What the page decides before it draws: where each plot sits, what it shares
/// with the plots beside it, and the selections it is handed. One function for
/// the drawing and for [`panel_rooms`], so a plot's panels are measured as the
/// page draws them. The last of the four is each plot as it was before its panels
/// were lined up with its neighbors'.
fn settled<'a>(
    root: &'a Figure,
    width: f64,
    height: f64,
    data: &HashMap<String, DataFrame>,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<Cell<'a>>, Vec<Fit>, Vec<PlotSpec>, Vec<Drawn>) {
    let (cells, measured) = arranged(root, width, height, data);
    let (mut fits, specs) = sharing(&cells, &measured, diagnostics);
    // Then the arrangement's own rule, for the plots that share nothing.
    align(&cells, &measured, &mut fits);
    // **One selection per table** (spec §15): each brushed plot is handed the other
    // brushed plots' selections on its table, so it dims the rows the page's count
    // leaves out (`legality::page_keeps`).
    hand_down_selections(&specs, &mut fits);
    (cells, fits, specs, measured)
}

/// Each plot as the page draws it at this size, with its cell's height, in reading order (`Figure::plots`),
/// for its panel room and its columns and rows of panels. What
/// `plot::panels_sized` measures to give a plot that states its panels' size the
/// cell those panels need: a plot drawn alone keeps the y axis that the plot
/// beside it draws on a page, so its panel comes out wider there.
pub(crate) fn panel_rooms(
    page: &PageSpec,
    data: &HashMap<String, DataFrame>,
    width: f64,
    height: f64,
) -> Vec<(Drawn, f64)> {
    rooms(page, data, width, height).into_iter().map(|(drawn, _, cell_h)| (drawn, cell_h)).collect()
}

/// [`panel_rooms`] for a page of maps, each with the room its cell gave its panel
/// before the page lined its panels up. A panel cut to its neighbor's height reads as
/// filling its room, and what `plot::maps_sized` asks is how much of the cell a map
/// leaves empty.
pub(crate) fn map_rooms(
    page: &PageSpec,
    data: &HashMap<String, DataFrame>,
    width: f64,
    height: f64,
) -> Vec<(Drawn, f64)> {
    rooms(page, data, width, height).into_iter().map(|(mut drawn, alone, cell_h)| {
        drawn.panel_room.1 = drawn.panel_room.1.max(alone.panel_room.1);
        (drawn, cell_h)
    }).collect()
}

/// Each plot as the page draws it, as it was before its panels were lined up, and its
/// cell's height.
fn rooms(
    page: &PageSpec,
    data: &HashMap<String, DataFrame>,
    width: f64,
    height: f64,
) -> Vec<(Drawn, Drawn, f64)> {
    let root = Figure::Page(page.clone());
    let (cells, fits, specs, measured) = settled(&root, width, height, data, &mut Vec::new());
    cells.iter().zip(measured).enumerate().map(|(i, (cell, alone))| {
        let drawn = SvgRenderer {
            fit: fits[i].clone(),
            composed: true,
            cell: Some(i),
            ..SvgRenderer::for_theme(&specs[i].theme.resolved(), width_of(cell), height_of(cell))
        }
        .draw(&specs[i], data);
        (drawn, alone, height_of(cell))
    }).collect()
}

/// Divide the canvas between a page's plots, and measure each in its cell.
///
/// **The panels come out the same size, not the cells** (ruled 2026-11-14):
/// panels of different widths or heights look uneven. Splitting the
/// page evenly gave every plot the same cell, and whatever a plot kept beside
/// its panel came out of its own share: a legend, the y axis the plot to its
/// right gave up, a wider set of tick labels. So the same scatter twice side
/// by side drew panels 314 and 360 px wide, and the book set `theme(width = )`
/// by trial until two panels matched. Now the page measures what each plot
/// keeps outside its panels, gives each that, and splits only the rest
/// evenly. What a plot keeps can change once its cell does (a legend above a
/// narrower panel wraps onto a second row), so the page measures again until
/// no cell moves by more than half a pixel.
fn arranged<'a>(
    root: &'a Figure,
    width: f64,
    height: f64,
    data: &HashMap<String, DataFrame>,
) -> (Vec<Cell<'a>>, Vec<Drawn>) {
    let canvas = || Layout { x0: 0.0, y0: 0.0, x1: width, y1: height };
    let mut cells = Vec::new();
    place(root, canvas(), &mut cells, None);
    let mut measured = measure(&cells, data);
    for _ in 0..EVEN_PASSES {
        let rooms: Vec<Room> = cells.iter().zip(&measured).map(|(c, d)| Room::of(c, d)).collect();
        let mut again = Vec::new();
        place_by(root, canvas(), &mut again, None, Some(&rooms));
        let moved = cells
            .iter()
            .zip(&again)
            .map(|(a, b)| {
                let (a, b) = (&a.rect, &b.rect);
                [a.x0 - b.x0, a.x1 - b.x1, a.y0 - b.y0, a.y1 - b.y1]
                    .into_iter()
                    .fold(0.0_f64, |m, d| m.max(d.abs()))
            })
            .fold(0.0_f64, f64::max);
        if moved <= SAME_LINE {
            break;
        }
        cells = again;
        measured = measure(&cells, data);
    }
    (cells, measured)
}

/// How many times a page may re-divide itself to make its panels the same size.
///
/// The first division is measured from an even split, and it is usually the
/// last: what a plot keeps beside its panel (tick labels, an axis name, a legend
/// at the side) does not depend on the panel's width. A legend above or below
/// can, since a narrower cell wraps its keys onto another row, and a second pass
/// settles that. The third is a bound, not an expectation.
const EVEN_PASSES: usize = 3;

/// Each plot drawn once, alone in its cell, to say where its panel would go and
/// what its axes measure.
///
/// **An axis a plot gives up costs it no margin, so it is measured without
/// one.** Who draws a shared axis is decided by where the cells sit, not by
/// their panels, so it is known before any extent is fixed; a plot that gives
/// an axis up is measured again without its margin, and the extents are fixed
/// from that. Measured with it, the right plot of `a / (b | c)`, whose y axis
/// `b` draws, kept a 73 px blank strip once the shared x pinned its panel to
/// where it sat when measured alone.
fn measure(cells: &[Cell], data: &HashMap<String, DataFrame>) -> Vec<Drawn> {
    let mut measured: Vec<Drawn> = cells
        .iter()
        .map(|c| {
            SvgRenderer::for_theme(&c.spec.theme.resolved(), width_of(c), height_of(c))
                .draw(c.spec, data)
        })
        .collect();
    let (decided, _) = sharing(cells, &measured, &mut Vec::new());
    for (i, cell) in cells.iter().enumerate() {
        let (draw_x, draw_y) = (decided[i].draw_x_axis, decided[i].draw_y_axis);
        if draw_x && draw_y {
            continue;
        }
        measured[i] = SvgRenderer {
            fit: Fit { draw_x_axis: draw_x, draw_y_axis: draw_y, ..Fit::free() },
            ..SvgRenderer::for_theme(&cell.spec.theme.resolved(), width_of(cell), height_of(cell))
        }
        .draw(cell.spec, data);
    }
    measured
}

/// A cell's width and height as its plot is drawn at them, to the hundredth of a
/// pixel. An even division of a page into measured shares gives sizes such as
/// 425.655, and a difference of two positions gives 425.65999999999997; the cell's
/// `<svg>` writes its size as given, so it is rounded where it is handed over.
fn width_of(cell: &Cell) -> f64 {
    (cell.rect.w() * 100.0).round() / 100.0
}

fn height_of(cell: &Cell) -> f64 {
    (cell.rect.h() * 100.0).round() / 100.0
}

/// The one rule: one range for the plots that read a column on one scale, then one
/// extent and one drawn axis for those of them that also read it the same way.
fn sharing(
    cells: &[Cell],
    measured: &[Drawn],
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<Fit>, Vec<PlotSpec>) {
    let mut fits: Vec<Fit> = vec![Fit::free(); cells.len()];
    let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
    for channel in [Channel::X, Channel::Y] {
        for group in on_one_scale(measured, &channel) {
            share_scale(&group, measured, &channel, &mut fits, &mut specs, diagnostics);
        }
        for group in groups(measured, &channel) {
            share_axis(&group, cells, measured, &channel, &mut fits);
        }
    }
    (fits, specs)
}

/// Give each plot that declares a brush the selections of the other plots that
/// read its table and select something.
///
/// The table is the plot's own (`data()` written for the plot), which is the one
/// the page's count of selected rows reads, so the two cannot disagree about which
/// plots share a selection. A plot with no `brush()` takes none: it is not a plot
/// a reader can select on, and it draws as it would alone.
fn hand_down_selections(specs: &[PlotSpec], fits: &mut [Fit]) {
    let selection = |s: &PlotSpec| {
        let bounds: Vec<crate::ir::BrushDef> = s.brush.iter().filter(|b| !b.is_resting()).cloned().collect();
        let region = s.region.clone().filter(|r| !r.is_resting());
        (!bounds.is_empty() || region.is_some()).then_some((bounds, region))
    };
    let selections: Vec<_> = specs.iter().map(selection).collect();
    for (i, spec) in specs.iter().enumerate() {
        let Some(table) = spec.data.as_deref() else { continue };
        if spec.brush.is_empty() && spec.region.is_none() {
            continue;
        }
        fits[i].selection_beside = specs.iter().zip(&selections).enumerate()
            .filter(|(j, (other, _))| *j != i && other.data.as_deref() == Some(table))
            .filter_map(|(_, (_, s))| s.clone())
            .collect();
    }
}

/// Put `<svg …>` inside another one at (x, y).
fn nest(cell_svg: &str, x: f64, y: f64) -> String {
    match cell_svg.strip_prefix("<svg ") {
        Some(rest) => format!("<svg x=\"{x:.2}\" y=\"{y:.2}\" {rest}"),
        // Unreachable while `write_header` writes the tag: kept as a passthrough
        // rather than a panic, because a page that draws its cells in the wrong
        // place is a better failure than one that draws nothing.
        None => cell_svg.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Placement — the tree of cells becomes a set of rectangles
// ---------------------------------------------------------------------------

/// Divide `rect` between `fig`'s cells evenly, recursively, collecting the leaves.
fn place<'a>(fig: &'a Figure, rect: Layout, out: &mut Vec<Cell<'a>>, inherited: Option<f64>) {
    place_by(fig, rect, out, inherited, None);
}

/// Divide `rect` between `fig`'s cells, recursively, collecting the leaves.
///
/// With `rooms` (one per leaf, in the order the leaves are collected), the cells
/// are sized so that their panels come out the same size ([`divide_even`]);
/// without, or where that cannot be done, the cells are split evenly.
fn place_by<'a>(
    fig: &'a Figure,
    rect: Layout,
    out: &mut Vec<Cell<'a>>,
    inherited: Option<f64>,
    rooms: Option<&[Room]>,
) {
    let page = match fig {
        Figure::Plot(spec) => {
            out.push(Cell { spec, rect });
            return;
        }
        Figure::Page(page) => page,
    };

    let horizontal = page.arrange == Arrange::Beside;
    let total = if horizontal { rect.w() } else { rect.h() };
    // `theme(gap = )` on this page, else the one it sits on, else the default.
    let stated = page.theme.gap.or(inherited);
    let gap = stated.unwrap_or(CELL_GAP);
    let gaps = gap * (page.cells.len().saturating_sub(1)) as f64;
    let room = (total - gaps).max(0.0);
    // The leaves are collected in order, so this page's first one is the next.
    let sizes = rooms
        .and_then(|rooms| divide_even(page, horizontal, room, stated, out.len(), rooms))
        .unwrap_or_else(|| divide(&page.cells, horizontal, room, stated));

    let mut at = if horizontal { rect.x0 } else { rect.y0 };
    for (cell, size) in page.cells.iter().zip(sizes) {
        let sub = if horizontal {
            Layout { x0: at, y0: rect.y0, x1: at + size, y1: rect.y1 }
        } else {
            Layout { x0: rect.x0, y0: at, x1: rect.x1, y1: at + size }
        };
        place_by(cell, sub, out, stated, rooms);
        at += size + gap;
    }
}

/// How many plots a figure holds.
fn leaves(fig: &Figure) -> usize {
    match fig {
        Figure::Plot(_) => 1,
        Figure::Page(page) => page.cells.iter().map(leaves).sum(),
    }
}

/// What one plot keeps outside its panels, across and down, in px: its axes'
/// tick labels and names, its title, and a legend at its side.
///
/// `None` where the plot's panel is not the room its cell leaves, so there is
/// nothing to even out: a stated `ratio` and a `map` set the panel's shape
/// themselves and center it in the cell, and a freed axis or a folded facet
/// draws labels or strips inside the panel area ([`measured_fits_on`]).
#[derive(Debug, Clone, Copy)]
struct Room {
    across: Option<f64>,
    down: Option<f64>,
}

impl Room {
    fn of(cell: &Cell, drawn: &Drawn) -> Room {
        let p = &drawn.panel;
        let own_shape = is_map(cell);
        let kept = |horizontal: bool| {
            (!own_shape && measured_fits_on(cell.spec, horizontal)).then(|| {
                if horizontal {
                    p.x0 + (cell.rect.w() - p.x1)
                } else {
                    p.y0 + (cell.rect.h() - p.y1)
                }
            })
        };
        Room { across: kept(true), down: kept(false) }
    }
}

/// What a figure keeps outside its panels along one direction, and how many
/// panels' worth of length it lines up along it, for [`divide_even`].
///
/// A plot keeps its [`Room`] and is one panel long. Plots side by side along the
/// direction add up, with the gaps between them. Plots stacked across it share
/// one length, because their panels are lined up on the widest margin
/// ([`align`]), so the stack keeps the most any of them keeps, and is as many
/// panels long as its longest member. A cell that asked for a size keeps that
/// size and takes no share. `None` when any plot inside cannot be evened out.
fn span(
    fig: &Figure,
    horizontal: bool,
    rooms: &[Room],
    first: usize,
    inherited: Option<f64>,
) -> Option<(f64, f64)> {
    let page = match fig {
        Figure::Plot(_) => {
            let room = rooms.get(first)?;
            return (if horizontal { room.across } else { room.down }).map(|kept| (kept, 1.0));
        }
        Figure::Page(page) => page,
    };
    let stated = page.theme.gap.or(inherited);
    let along = (page.arrange == Arrange::Beside) == horizontal;
    let mut at = first;
    let mut parts = Vec::with_capacity(page.cells.len());
    for cell in &page.cells {
        let part = match cell.ask_within(horizontal, stated) {
            Some(asked) if along => Some((asked, 0.0)),
            _ => span(cell, horizontal, rooms, at, stated),
        };
        parts.push(part?);
        at += leaves(cell);
    }
    if along {
        let gaps = stated.unwrap_or(CELL_GAP) * parts.len().saturating_sub(1) as f64;
        Some(parts.iter().fold((gaps, 0.0), |(k, n), &(kept, len)| (k + kept, n + len)))
    } else {
        Some(parts.iter().fold((0.0_f64, 0.0_f64), |(k, n), &(kept, len)| (k.max(kept), n.max(len))))
    }
}

/// The smallest panel length an even division may hand out, in px. Below it the
/// page is too small for what its plots keep beside their panels, and the cells
/// are split evenly instead, as they were before panels were evened out.
const EVEN_MIN: f64 = 40.0;

/// How much of `total` each of `page`'s cells gets, so that their panels come out
/// the same size.
///
/// A cell that asked for a size gets it, as in [`divide`]. Every other cell gets
/// what it keeps outside its panels ([`span`]), plus an equal share of what is
/// left for each panel it lines up along this direction. `None` (split evenly)
/// when every cell asked, when a plot's panel is not the room its cell leaves
/// ([`Room`]), or when what is left would make a panel shorter than [`EVEN_MIN`].
fn divide_even(
    page: &PageSpec,
    horizontal: bool,
    total: f64,
    gap: Option<f64>,
    first: usize,
    rooms: &[Room],
) -> Option<Vec<f64>> {
    let mut at = first;
    let mut parts = Vec::with_capacity(page.cells.len());
    for cell in &page.cells {
        parts.push(match cell.ask_within(horizontal, gap) {
            Some(asked) => Err(asked),
            None => Ok(span(cell, horizontal, rooms, at, gap)?),
        });
        at += leaves(cell);
    }
    let claimed: f64 = parts.iter().filter_map(|p| p.err()).sum();
    let (kept, length) = parts
        .iter()
        .filter_map(|p| p.ok())
        .fold((0.0, 0.0), |(k, n), (kept, len)| (k + kept, n + len));
    if length <= 0.0 {
        return None;
    }
    let each = (total - claimed - kept) / length;
    if each < EVEN_MIN {
        return None;
    }
    Some(
        parts
            .into_iter()
            .map(|p| match p {
                Err(asked) => asked,
                Ok((kept, len)) => kept + len * each,
            })
            .collect(),
    )
}

/// How much of `total` each cell gets.
///
/// A cell that asked for a size (`theme(width =, height =)`) is given it; what is
/// left over is split evenly between the cells that asked for nothing. When every
/// cell has asked, the asks are scaled to fill the page rather than leaving a
/// band of white — a page states proportions as well as sizes, and the two
/// readings only differ by a constant.
fn divide(cells: &[Figure], horizontal: bool, total: f64, gap: Option<f64>) -> Vec<f64> {
    let asks: Vec<Option<f64>> = cells.iter().map(|c| c.ask_within(horizontal, gap)).collect();
    let claimed: f64 = asks.iter().flatten().sum();
    let free = asks.iter().filter(|a| a.is_none()).count();

    if free == 0 {
        let scale = if claimed > 0.0 { total / claimed } else { 1.0 };
        return asks.iter().map(|a| a.unwrap_or(0.0) * scale).collect();
    }
    let each = ((total - claimed) / free as f64).max(0.0);
    asks.iter().map(|a| a.unwrap_or(each)).collect()
}

// ---------------------------------------------------------------------------
// Sharing — the one rule
// ---------------------------------------------------------------------------

/// The cells that bind the same column to `channel` and read it the same way,
/// grouped by the two together.
///
/// An unbound axis (a histogram's count) has no column and joins nothing: it is
/// a measurement each plot made for itself, and two of them are not one axis
/// however alike they look. A column read two ways joins nothing either: a
/// linear `gdp` and a log `gdp` are two scales the sentence states, so each plot
/// keeps its own and draws its own axis ([`AxisReading`]).
fn groups(measured: &[Drawn], channel: &Channel) -> Vec<Vec<usize>> {
    grouped(measured, channel, |r| r.clone())
}

/// The cells that bind the same column to `channel` on the same scale, whatever
/// their directions and ticks: the plots that share one range.
fn on_one_scale(measured: &[Drawn], channel: &Channel) -> Vec<Vec<usize>> {
    grouped(measured, channel, AxisReading::scale)
}

fn grouped(
    measured: &[Drawn],
    channel: &Channel,
    key_of: impl Fn(&AxisReading) -> AxisReading,
) -> Vec<Vec<usize>> {
    let mut out: Vec<((String, AxisReading), Vec<usize>)> = Vec::new();
    for (i, drawn) in measured.iter().enumerate() {
        let facts = axis(drawn, channel);
        if facts.field.is_empty() {
            continue;
        }
        let key = (facts.field.clone(), key_of(&facts.reading));
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, members)) => members.push(i),
            None => out.push((key, vec![i])),
        }
    }
    out.into_iter().map(|(_, m)| m).filter(|m| m.len() > 1).collect()
}

fn axis<'a>(drawn: &'a Drawn, channel: &Channel) -> &'a crate::render::AxisFacts {
    match channel {
        Channel::Y => &drawn.y,
        _ => &drawn.x,
    }
}

/// One scale for the plots that read one column on it: one list of slots, or one
/// range, whichever way each plot runs it and whichever ticks it draws.
fn share_scale(
    group: &[usize],
    measured: &[Drawn],
    channel: &Channel,
    fits: &mut [Fit],
    specs: &mut [PlotSpec],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let horizontal = *channel == Channel::X;
    let facts: Vec<&crate::render::AxisFacts> =
        group.iter().map(|&i| axis(&measured[i], channel)).collect();
    let field = facts[0].field.clone();

    // Categorical first, because its domain is a *list* and unioning two lists
    // of slots is not something the wire can say today: `limits` is a pair of
    // numbers. Where the categories agree — the ordinary case, since the plots
    // are usually reading one table — there is nothing to unify; where they do
    // not, the plots are placed against different slots and that is said out
    // loud rather than drawn as though it were not happening.
    if facts.iter().any(|f| f.cats.is_some()) {
        // A clustered panel decided this axis's order, and the shared axis
        // takes it (§9): the tree derived the order, so the panels beside it
        // read their slots in the same sequence — which is the whole marginal
        // figure. Authorities are the panels whose spec clusters this column
        // on this channel; their measured category lists are already in leaf
        // order. Page state, exactly like the shared extents below — nothing
        // enters any spec's wire form.
        let orders: Vec<Vec<String>> = group.iter()
            .filter(|&&i| crate::legality::cluster_orders(&specs[i], channel, &field))
            .filter_map(|&i| axis(&measured[i], channel).cats.clone())
            .collect();
        // Disagreeing derivations were refused by the figure check; reaching
        // them here means `GOG_STRICT=0`, where each panel keeps its own slots
        // and the mismatch is said below like any other.
        let agreed = orders.windows(2).all(|w| w[0] == w[1]);
        let orders = if agreed { orders } else { Vec::new() };
        let sets_agree = |order: &[String]| facts.iter().all(|f| {
            let mut a = f.cats.clone().unwrap_or_default();
            let mut b = order.to_vec();
            a.sort();
            b.sort();
            a == b
        });
        let lined_up = if let Some(order) = orders.first().filter(|o| sets_agree(o)) {
            for &i in group {
                if horizontal {
                    fits[i].cats_x = Some(order.clone());
                } else {
                    fits[i].cats_y = Some(order.clone());
                }
            }
            true
        } else {
            let first = facts[0].cats.clone().unwrap_or_default();
            let differ = facts.iter().any(|f| f.cats.clone().unwrap_or_default() != first);
            if differ {
                diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::Assumption,
                    message: format!(
                        "gog: composed plots share `{field}` on {ax}, but their categories differ, \
                         so each is drawn against its own slots. Give both plots the same rows for \
                         `{field}` — or facet by it instead of composing — if they are meant to line up.",
                        ax = if horizontal { "x" } else { "y" },
                    ),
                });
            }
            !differ
        };
        // **One slot range, as one extent** (ruled 2026-12-12). Slots that agree
        // are one axis only if every plot spreads them over the same range: a
        // ridgeline's `density(reach = 1.5)` grows its plot's axis by a slot, and
        // the plot beside it, which keeps `-0.5 ..= n-0.5`, put each row higher
        // than the names drawn once for both, so a reader matched a ridge to the
        // wrong category. The shared axis takes the widest range any plot needs,
        // as a shared number axis takes the union of their extents, and a plot
        // that needed less gains empty room at the end the other one reaches.
        if lined_up {
            let lo = facts.iter().map(|f| f.range.0).fold(f64::INFINITY, f64::min);
            let hi = facts.iter().map(|f| f.range.1).fold(f64::NEG_INFINITY, f64::max);
            if facts.iter().any(|f| f.range != (lo, hi)) {
                for &i in group {
                    if horizontal {
                        fits[i].slots_x = Some((lo, hi));
                    } else {
                        fits[i].slots_y = Some((lo, hi));
                    }
                }
            }
        }
    } else {
        // **A projected axis is not shared through a domain**, because `limits` does
        // two jobs at once — it selects rows in the column's own units and sets the
        // scale in the scale's — and a map is the one space where those differ.
        // Degrees select correctly and scale wrongly; projected numbers scale
        // correctly and exclude every row, which drew two empty maps and said
        // nothing, since a page writes this domain after `check_limit_rows` has run.
        //
        // Declining costs a reader nothing they would notice. A map's extent comes
        // from its projection rather than from a domain, so two maps over the same
        // rows already agree, unless one makes room for a name at its edge, and the
        // extent and one-axis rules below still line the cells up on the page.
        // `AxisFacts::projected` carries the fact.
        let projected = facts.iter().any(|f| f.projected);
        // **An estimate's tails widen the axis only where nothing else is on it**
        // (`AxisFacts::estimate_rows`). Beside a plot that draws rows, a density
        // offers the range of its rows, so the scatter under a marginal density
        // keeps its own extent, and the curve is drawn over that range alone
        // (`Fit::rows_x`). A page of estimates alone keeps their tails, as one
        // plot faceted into the same panels would.
        let rows_present = facts.iter().any(|f| f.estimate_rows.is_none());
        let reach = |f: &crate::render::AxisFacts| match f.estimate_rows {
            Some(rows) if rows_present => rows,
            _ => f.range,
        };
        let lo = facts.iter().map(|f| reach(f).0).fold(f64::INFINITY, f64::min);
        let hi = facts.iter().map(|f| reach(f).1).fold(f64::NEG_INFINITY, f64::max);
        // **Room for every plot's labels, on the shared range** (`LabelInk`,
        // `svg::room_for_labels`). Each plot alone widened its own free ends just
        // enough for its letters, in its own range's units. Unioned with a wider
        // range, that widening shrinks back to too few pixels, and the shared end
        // reaches the plot as a stated one, which it may not widen again: a text
        // `max` beside a text `min` on one `y(life)` lost the top of its 82.6
        // (found 2026-10-22 drawing every mark's transforms in the book). So the
        // fit runs once more here, over the shared range and the labels of every
        // plot in the group, and each plot is handed the widened range.
        //
        // **A dot is ink too** (`Drawn::glyph_ink`, 2026-10-23). A plot alone pads
        // its free ends by a share of its own span, enough for its dots; on a
        // shared axis six times wider the same pad was about 2 px, and the `max`
        // plot of a gallery of summaries on one `y(life)` drew its highest dot cut
        // in half. Each plot's outermost dots go into the same fit as its labels. An end at
        // zero is left where it is, as a baseline is on a plot alone.
        //
        // The range is in data order, and the ink is measured on the page. On a
        // reversed axis the letters that reach past the high end are the ones on
        // the low side of the page, as in `svg::draw`.
        let along = |i: usize, k: &crate::render::marks::LabelInk| {
            let (at, low, high, len) = if horizontal {
                (k.at.0, k.left, k.right, k.panel.0)
            } else {
                (k.at.1, k.down, k.up, k.panel.1)
            };
            match axis(&measured[i], channel).reading.reversed() {
                true => (at, high, low, len),
                false => (at, low, high, len),
            }
        };
        // A dot widens the range by its radius only when its center is already
        // inside it. A density's dots past its rows are its tails, which a page
        // leaves out on purpose beside a plot that draws rows (above); reached
        // for, they stretched a shared `life` axis from 40–82 to 25–95.
        let ink: Vec<(f64, f64, f64, f64)> = group.iter()
            .flat_map(|&i| measured[i].label_ink.iter().map(move |k| along(i, k))
                .chain(measured[i].glyph_ink.iter().map(move |k| along(i, k))
                    .filter(|d| d.0 >= lo && d.0 <= hi)))
            .collect();
        let (lo, hi) = if projected || ink.is_empty() || !(lo.is_finite() && hi.is_finite()) {
            (lo, hi)
        } else {
            let room = crate::render::svg::room_for_labels((lo, hi), &ink, (lo != 0.0, hi != 0.0));
            (room.0.unwrap_or(lo), room.1.unwrap_or(hi))
        };
        // **And the span the ticks are chosen over**, which is not that range. The
        // range carries each plot's breathing margin, and a tick step rounded from
        // a span that includes margins can double: gdp's 49K rounds to a step of
        // 5K at twelve ticks, the shared range's 54K to 10K, so every composed page
        // drew coarser ticks than its plots alone. Each plot reported what its ticks
        // were chosen over; the union of those is what they are chosen over here,
        // so the shared axis is ticked the way either plot alone would tick it.
        let ticked = |f: &crate::render::AxisFacts| match f.estimate_rows {
            Some(rows) if rows_present => rows,
            _ => f.ticks_over,
        };
        let over = (
            facts.iter().map(|f| ticked(f).0).fold(f64::INFINITY, f64::min),
            facts.iter().map(|f| ticked(f).1).fold(f64::NEG_INFINITY, f64::max),
        );
        if !projected && lo.is_finite() && hi.is_finite() && hi > lo {
            for &i in group {
                // The range is in the units the *scale* works in; a stated
                // domain arrives in the data's own (spec §10), so a log axis
                // converts back out of decades before it says so.
                let warp = axis(&measured[i], channel).warp;
                let out = |v: f64| match warp {
                    Some(w) => w.from(v),
                    None => v,
                };
                // Only beside a domain the page stated: a plot whose caller stated
                // both ends keeps its own, ticks and all (spec §10).
                let wrote = set_limits(&mut specs[i], channel, out(lo), out(hi));
                let stated = wrote.contains(&true);
                let page_ends = match horizontal {
                    true => &mut fits[i].shared_domain_x,
                    false => &mut fits[i].shared_domain_y,
                };
                page_ends[0] |= wrote[0];
                page_ends[1] |= wrote[1];
                // A density beside rows is drawn over its own span and no further:
                // the shared range runs into the margin of the plot beside it, and
                // the curve there would stand over values no row has.
                let rows = axis(&measured[i], channel).estimate_rows.filter(|_| rows_present && stated);
                match horizontal {
                    true => fits[i].rows_x = rows,
                    false => fits[i].rows_y = rows,
                }
                if stated && over.0.is_finite() && over.1.is_finite() && over.1 >= over.0 {
                    match horizontal {
                        true => fits[i].ticks_x = Some(over),
                        false => fits[i].ticks_y = Some(over),
                    }
                }
            }
        }
    }

}

/// Does one cell begin where the other does, and does it end there?
fn same_ends(a: &Cell, b: &Cell, horizontal: bool) -> (bool, bool) {
    let near = |a: f64, b: f64| (a - b).abs() <= SAME_LINE;
    let (a, b) = (&a.rect, &b.rect);
    if horizontal { (near(a.x0, b.x0), near(a.x1, b.x1)) } else { (near(a.y0, b.y0), near(a.y1, b.y1)) }
}

fn is_map(cell: &Cell) -> bool {
    matches!(cell.spec.coord, crate::ir::CoordSpace::Map(_))
}

/// Is this a map whose panel stands centered in its room, beside a cell that does not
/// begin and end where its own does?
///
/// The room beside such a panel is what the map's shape leaves, not a margin, so
/// [`align`] leaves the map where it is and moves no neighbor to it (ruled 2026-12-24).
/// Moved to it, two maps stacked beside a third were cut to the part of the page level
/// with the third, 45 px tall where 152 fit, and a scatterplot under a map the same.
/// Plots whose cells begin and end together still line up with the map: a stack of them
/// is as wide as its narrowest map.
fn stands_apart(i: usize, cells: &[Cell], measured: &[Drawn], horizontal: bool) -> bool {
    let (room, size) = (measured[i].panel_room, measured[i].panel_size);
    let spare = if horizontal { room.0 - size.0 } else { room.1 - size.1 };
    is_map(&cells[i]) && spare > SAME_LINE && cells.iter().any(|c| {
        let (begins, ends) = same_ends(c, &cells[i], horizontal);
        begins != ends
    })
}

/// One extent, and one axis, for the plots that read one column the same way.
///
/// In page coordinates, because the panels being compared are in different
/// cells. The intersection is what every plot in the group can reach, so
/// fitting to it only ever takes room away: no tick label is squeezed out of
/// a margin that was measured for it.
fn share_axis(
    group: &[usize],
    cells: &[Cell],
    measured: &[Drawn],
    channel: &Channel,
    fits: &mut [Fit],
) {
    let horizontal = *channel == Channel::X;
    // Only for plots whose measured panel a fitted extent hands back on this
    // axis. A folded facet whose last row is short measured its panels as ending
    // in the first column, and two of them stacked on a shared column were each
    // squeezed into one column's width, the rest of the cell empty. Such a group
    // keeps the one scale above and each plot its own extent and axis, as two
    // plots side by side do.
    if group.iter().any(|&i| !measured_fits_on(cells[i].spec, horizontal)) {
        return;
    }
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for &i in group {
        let (c, p) = (&cells[i].rect, &measured[i].panel);
        let (a, b) = if horizontal {
            (c.x0 + p.x0, c.x0 + p.x1)
        } else {
            (c.y0 + p.y0, c.y0 + p.y1)
        };
        lo = lo.max(a);
        hi = hi.min(b);
    }
    if hi - lo < ALIGNABLE {
        // Side by side on the same column: one scale, two places. Each plot
        // keeps its own extent and draws its own axis.
        return;
    }

    // The axis belongs to the edge it lives on — x along the bottom, y down the
    // left — so the plot nearest that edge is the one that draws it, and the
    // rest give up the margin. Ties (two plots ending at the same edge) leave
    // both drawing, which is right: they are neighbors, not one axis split.
    let edge = group
        .iter()
        .map(|&i| if horizontal { cells[i].rect.y1 } else { cells[i].rect.x0 })
        .fold(if horizontal { f64::NEG_INFINITY } else { f64::INFINITY },
              if horizontal { f64::max } else { f64::min });

    //
    // **And an axis drawn once is the page's, so one plot can leave it out.**
    // `axis = FALSE` on any plot sharing it leaves it out of all of them, as one
    // binding does inside a plot. Otherwise whether the request was honored would
    // turn on which plot sat nearer the edge: written on the plot that draws the
    // axis it held, and written on the plot above it, it did nothing.
    // `legality::check_page_axes` refuses the plot that says `axis = TRUE` beside
    // it, so no plot here asked for the axis outright.
    let left_out = group.iter().any(|&i| cells[i].spec.hides_axis(channel));
    for &i in group {
        let c = &cells[i].rect;
        let draws = if horizontal { c.y1 >= edge - 0.5 } else { c.x0 <= edge + 0.5 };
        let draws = draws && !left_out;
        if horizontal {
            fits[i].panel_x = Some((lo - c.x0, hi - c.x0));
            fits[i].draw_x_axis = draws;
        } else {
            fits[i].panel_y = Some((lo - c.y0, hi - c.y0));
            fits[i].draw_y_axis = draws;
        }
    }
}

// ---------------------------------------------------------------------------
// Alignment — one row, one top and bottom; one column, one left and right
// ---------------------------------------------------------------------------

/// How near two cell edges have to be to count as one line of the page, in px.
const SAME_LINE: f64 = 0.5;

/// Line up the panels of cells that begin or end on the same line of the page.
///
/// Sharing lines up the plots that read one column, and only them. Two plots
/// that share nothing were placed and then left alone, so a stack whose y tick
/// labels differ in width had its panels' left edges wherever each plot's
/// labels put them. This is the arrangement's own rule: cells that begin on one
/// line put their panels' near edges on one line, and cells that end on one
/// line put their far edges on one, whether or not they share a column. A row
/// shares its top and bottom, a column its left and right, and a nested page
/// lines up along its outside edges. Each edge moves inward to the widest margin
/// on its line, so, like sharing, it only ever takes room away.
///
/// Four kinds of edge stay where they are. An edge a shared column fixed, unless
/// every plot sharing that extent stands on the line, in which case they move
/// together and stay one extent. An edge on the side of an axis the plot gives up
/// to a page-mate, since an axis a plot does not draw costs it no margin. Every
/// edge of a plot whose measured panels cannot be handed back as a fitted
/// extent ([`measured_is_fitted`]). And the edges of a map centered in its room
/// beside a cell of another length ([`stands_apart`]).
fn align(cells: &[Cell], measured: &[Drawn], fits: &mut [Fit]) {
    for channel in [Channel::X, Channel::Y] {
        let horizontal = channel == Channel::X;
        // The groups a shared column gave one extent on this axis.
        let fixed: Vec<Vec<usize>> = groups(measured, &channel)
            .into_iter()
            .filter(|g| extent(&fits[g[0]], horizontal).is_some())
            .collect();
        let origin = |i: usize| if horizontal { cells[i].rect.x0 } else { cells[i].rect.y0 };
        // Each panel's two edges on this axis, in page coordinates.
        let mut edges: Vec<(f64, f64)> = (0..cells.len())
            .map(|i| {
                let p = &measured[i].panel;
                let (a, b) = extent(&fits[i], horizontal)
                    .unwrap_or(if horizontal { (p.x0, p.x1) } else { (p.y0, p.y1) });
                (origin(i) + a, origin(i) + b)
            })
            .collect();
        let before = edges.clone();
        let apart: Vec<bool> = (0..cells.len())
            .map(|i| stands_apart(i, cells, measured, horizontal)).collect();
        // The groups of cells whose panels this lines up on the edge the y axis
        // lives on, for their names below.
        let mut lined_up: Vec<Vec<usize>> = Vec::new();

        for far in [false, true] {
            let line = |i: usize| {
                let r = &cells[i].rect;
                match (horizontal, far) {
                    (true, false) => r.x0,
                    (true, true) => r.x1,
                    (false, false) => r.y0,
                    (false, true) => r.y1,
                }
            };
            // y is ticked down the left, x along the bottom.
            let own = |i: usize| {
                let gives_up = match (horizontal, far) {
                    (true, false) => !fits[i].draw_y_axis,
                    (false, true) => !fits[i].draw_x_axis,
                    _ => false,
                };
                !gives_up && !apart[i] && measured_is_fitted(cells[i].spec)
            };
            let movable = |i: usize| {
                own(i)
                    && match fixed.iter().find(|g| g.contains(&i)) {
                        Some(g) => g.iter().all(|&j| own(j) && (line(j) - line(i)).abs() <= SAME_LINE),
                        None => true,
                    }
            };
            let mut lines: Vec<(f64, Vec<usize>)> = Vec::new();
            for i in (0..cells.len()).filter(|&i| movable(i)) {
                let at = line(i);
                match lines.iter_mut().find(|(l, _)| (*l - at).abs() <= SAME_LINE) {
                    Some((_, members)) => members.push(i),
                    None => lines.push((at, vec![i])),
                }
            }
            for (_, members) in lines.into_iter().filter(|(_, m)| m.len() > 1) {
                if horizontal && !far {
                    lined_up.push(members.clone());
                }
                let to = if far {
                    members.iter().map(|&i| edges[i].1).fold(f64::INFINITY, f64::min)
                } else {
                    members.iter().map(|&i| edges[i].0).fold(f64::NEG_INFINITY, f64::max)
                };
                for &i in &members {
                    let (lo, hi) = if far { (edges[i].0, to) } else { (to, edges[i].1) };
                    // A panel too narrow to reach the line keeps its own edge
                    // rather than collapsing onto it.
                    if hi - lo >= ALIGNABLE {
                        edges[i] = (lo, hi);
                    }
                }
            }
        }

        for i in 0..cells.len() {
            if edges[i] != before[i] {
                let fitted = Some((edges[i].0 - origin(i), edges[i].1 - origin(i)));
                if horizontal {
                    fits[i].panel_x = fitted;
                } else {
                    fits[i].panel_y = fitted;
                }
            }
        }

        // **Panels lined up on one line keep their y names in one column**, which
        // is what makes an aligned stack read as one figure. The column is the one
        // nearest the panels that clears every member's tick labels: each name's
        // own place beside its panel, at the distance it kept when drawn alone,
        // and the leftmost of those. Where no panel is inset that is the edge,
        // since the panels line up on the widest margin. Where one is, a map's
        // projection narrowing it, the column moves in with it rather than
        // leaving the other names at the edge, 250 px from their panels. Every
        // other panel's name goes beside its panel, wherever the page moved it
        // (`PanelGrid::moved_x`).
        if horizontal {
            for members in &lined_up {
                // Each named member's place beside its panel, on the page.
                let beside: Vec<(usize, f64)> = members.iter()
                    .filter_map(|&i| measured[i].y_name
                        .map(|name| (i, edges[i].0 - (measured[i].panel.x0 - name))))
                    .collect();
                let Some(column) = beside.iter().map(|&(_, x)| x).reduce(f64::min) else { continue };
                for &(i, _) in &beside {
                    fits[i].y_name_at = Some(column - origin(i));
                }
            }
        }
    }
}

fn extent(fit: &Fit, horizontal: bool) -> Option<(f64, f64)> {
    if horizontal { fit.panel_x } else { fit.panel_y }
}

/// Is the rectangle this plot measured the one a fitted extent would hand back?
///
/// `Drawn::panel` runs from the first panel's corner to the last panel's, and a
/// fitted extent is read as the area the grid divides. The two agree for every
/// plot but three. A stated `ratio` insets its panel in the cell. A freed axis
/// puts each facet cell's own tick labels beside its panel, inside the area. A
/// folded ribbon puts a strip above each panel, and when its last row is short,
/// its last panel ends before the last column. Handing any of those measurements
/// back would shift or squeeze the grid, so those plots are left where they are.
fn measured_is_fitted(spec: &PlotSpec) -> bool {
    let freed = spec.x.iter().chain(spec.y.iter()).any(|d| d.free)
        || spec.layers.iter().any(|l| l.encodings.values().any(|d| d.free));
    let folded = spec.facet.as_ref().is_some_and(|f| f.wrap.is_some() || f.within.is_some());
    spec.theme.resolved().ratio.is_none() && !freed && !folded
}

/// [`measured_is_fitted`], asked of one direction, for `share_axis`.
///
/// A freed axis moves its tick labels inside the grid only across the other
/// direction: a freed `y` puts each panel's numbers to its left, which changes
/// where the panels start horizontally, and a freed `x` puts them underneath,
/// which changes where they end vertically. So two facets freed on `x` still
/// hand back their horizontal extent, and a shared `x` still lines them up.
/// A ratio and a fold disagree in both directions.
fn measured_fits_on(spec: &PlotSpec, horizontal: bool) -> bool {
    let freed = |channel: Channel| {
        let axis = if channel == Channel::X { &spec.x } else { &spec.y };
        axis.as_ref().is_some_and(|d| d.free)
            || spec.layers.iter().any(|l| l.encodings.get(&channel).is_some_and(|d| d.free))
    };
    let folded = spec.facet.as_ref().is_some_and(|f| f.wrap.is_some() || f.within.is_some());
    let across = if horizontal { Channel::Y } else { Channel::X };
    spec.theme.resolved().ratio.is_none() && !folded && !freed(across)
}

/// State the domain of `channel` on the binding the axis is read from.
///
/// The same search [`PlotSpec::axis_def`] makes, because that is the definition
/// the renderer will consult: the plot's own binding when there is one, else the
/// first layer that names its own. Every layer that binds the channel gets it,
/// so a two-table plot cannot end up with one layer on the page's scale and
/// another on its own.
///
/// **Only the ends the caller left open are written.** An end the caller stated is
/// theirs, not the page's to overrule (spec §10), and the other end is still the
/// shared axis's: `limits = c(0, NA)` on two plots of one page keeps both 0s and
/// takes the page's upper end, where leaving the whole domain alone let each plot
/// fit its own and drew the top one against the bottom one's numbers.
///
/// Returns which ends the page wrote, low then high, on the binding the renderer
/// reads ([`PlotSpec::axis_def`]); none when every end was already stated.
fn set_limits(spec: &mut PlotSpec, channel: &Channel, lo: f64, hi: f64) -> [bool; 2] {
    let fill = |def: &mut crate::ir::ChannelDef| -> [bool; 2] {
        let [own_lo, own_hi] = def.limits.unwrap_or([None, None]);
        let wrote = [own_lo.is_none(), own_hi.is_none()];
        def.limits = Some([own_lo.or(Some(lo)), own_hi.or(Some(hi))]);
        wrote
    };
    let mut read: Option<[bool; 2]> = None;
    let plot_level = match channel {
        Channel::X => spec.x.as_mut(),
        Channel::Y => spec.y.as_mut(),
        _ => None,
    };
    if let Some(def) = plot_level {
        read = Some(fill(def));
    }
    for layer in spec.layers.iter_mut() {
        if let Some(def) = layer.encodings.get_mut(channel) {
            let wrote = fill(def);
            read.get_or_insert(wrote);
        }
    }
    read.unwrap_or([false; 2])
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{FacetSpec, Layer, Mark, PageSpec, ThemeSpec, Transform};

    fn data() -> HashMap<String, DataFrame> {
        let df = DataFrame::new()
            .with_float("speed", vec![4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0])
            .with_float("dist", vec![2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0]);
        let mut data = HashMap::new();
        data.insert("cars".to_string(), df);
        data
    }

    fn scatter() -> PlotSpec {
        PlotSpec::new().data("cars").x("speed").y("dist").layer(Layer::new(Mark::Point))
    }

    fn top() -> PlotSpec {
        let mut spec = PlotSpec::new()
            .data("cars")
            .x("speed")
            .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
        spec.theme = ThemeSpec { height: Some(120.0), ..ThemeSpec::default() };
        spec
    }

    fn right() -> PlotSpec {
        let mut spec = PlotSpec::new()
            .data("cars")
            .y("dist")
            .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
        spec.theme = ThemeSpec { width: Some(120.0), ..ThemeSpec::default() };
        spec
    }

    /// The marginal plot: `top / (main | right)`.
    fn marginal() -> PageSpec {
        PageSpec {
            arrange: Arrange::Below,
            cells: vec![
                top().into(),
                Figure::Page(PageSpec {
                    arrange: Arrange::Beside,
                    cells: vec![scatter().into(), right().into()],
                    theme: ThemeSpec::default(),
                }),
            ],
            theme: ThemeSpec::default(),
        }
    }

    fn placed(page: &PageSpec) -> Vec<Layout> {
        let mut cells = Vec::new();
        let root = Figure::Page(page.clone());
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        cells.into_iter().map(|c| c.rect).collect()
    }

    /// A cell that asked for a size gets it; the rest split what is left. This is
    /// the whole of `theme(width =, height =)` on a page.
    #[test]
    fn a_stated_size_is_the_cell_and_the_rest_share() {
        let rects = placed(&marginal());
        assert_eq!(rects.len(), 3);
        assert!((rects[0].h() - 120.0).abs() < 1e-9, "the marginal asked for 120px of height");
        assert!((rects[2].w() - 120.0).abs() < 1e-9, "and the other for 120px of width");
        assert!((rects[1].h() - (600.0 - 120.0 - CELL_GAP)).abs() < 1e-9,
                "the scatter takes what is left, less the gap between the two rows");
        assert!((rects[1].w() + rects[2].w() + CELL_GAP - 800.0).abs() < 1e-9,
                "and the width of its row is spent exactly");
    }

    /// **`theme(gap = )` is the space between a page's plots**, counted the one way
    /// in placing them and in the page's ask. A nested page that states none takes
    /// the gap of the page it sits on, so one gap spaces a whole figure; one that
    /// states its own keeps it.
    #[test]
    fn a_page_gap_spaces_its_plots_and_its_ask_counts_it() {
        let mut page = marginal();
        page.theme.gap = Some(6.0);
        let rects = placed(&page);
        assert!((rects[1].y0 - (rects[0].y1 + 6.0)).abs() < 1e-9, "6px between the rows");
        assert!((rects[2].x0 - (rects[1].x1 + 6.0)).abs() < 1e-9,
                "the nested row takes the figure's gap");
        if let Figure::Page(inner) = &mut page.cells[1] { inner.theme.gap = Some(12.0); }
        let rects = placed(&page);
        assert!((rects[2].x0 - (rects[1].x1 + 12.0)).abs() < 1e-9,
                "a nested page that states its own gap keeps it");
        let asked = |gap: Option<f64>| {
            let mut cells = vec![top().into(), top().into()];
            if let Figure::Plot(p) = &mut cells[1] { p.theme.height = Some(80.0); }
            Figure::Page(PageSpec {
                arrange: Arrange::Below, cells,
                theme: ThemeSpec { gap, ..ThemeSpec::default() },
            }).ask(false)
        };
        assert_eq!(asked(None), Some(120.0 + 80.0 + CELL_GAP));
        assert_eq!(asked(Some(0.0)), Some(200.0), "plots that touch ask for no gap");
    }

    /// **An axis a page-mate draws costs no margin** beyond what the other axis's
    /// labels hang over that edge, where the left kept 24 and the foot 10, so the
    /// one beside the scatter stood 20px further from it than the one above.
    #[test]
    fn a_plot_that_gives_up_an_axis_keeps_no_margin_on_that_side() {
        let (svg, _) = render(&marginal(), &data(), 800.0, 600.0);
        let cells: Vec<(f64, f64)> = svg.match_indices("<svg x=\"").map(|(i, _)| {
            let rest = &svg[i + 8..];
            let x: f64 = rest[..rest.find('"').unwrap()].parse().unwrap();
            let y_at = rest.find("y=\"").unwrap() + 3;
            let y: f64 = rest[y_at..y_at + rest[y_at..].find('"').unwrap()].parse().unwrap();
            (x, y)
        }).collect();
        assert_eq!(cells.len(), 3, "{svg}");
        // The first panel rectangle inside each cell is its background.
        let panel = |k: usize| -> (f64, f64, f64, f64) {
            let start = svg.match_indices("<svg x=\"").nth(k).unwrap().0;
            let body = &svg[start..];
            let at = body.find("<rect x=\"").unwrap();
            let num = |name: &str| -> f64 {
                let r = &body[at..];
                let i = r.find(&format!(" {name}=\"")).map(|i| i + name.len() + 3)
                    .unwrap_or_else(|| r.find(&format!("{name}=\"")).unwrap() + name.len() + 2);
                r[i..i + r[i..].find('"').unwrap()].parse().unwrap()
            };
            (num("x"), num("y"), num("width"), num("height"))
        };
        // Less than the axis it gave up kept (10 at the foot, 24 on the left), and
        // still the room the other axis's labels hang over that edge: the lowest y
        // label is centered on the foot, the first x label on the left edge.
        let (_, top_y, _, top_h) = panel(0);
        let (right_x, _, _, _) = panel(2);
        let foot = cells[1].1 - CELL_GAP - (cells[0].1 + top_y + top_h);
        assert!(foot > 4.0 && foot < 10.0, "the histogram above keeps a short foot: {foot}");
        assert!(right_x > 4.0 && right_x < 24.0, "the one beside keeps a short left: {right_x}");
    }

    /// A **page** nested as a cell asks with its own `theme()`, the way a plot
    /// does, and the two readings of the same statement agree: it is the figure's
    /// size at the top level and its cell's size one level in.
    ///
    /// The stated size beats the derivation from the cells, which is the case
    /// worth pinning because both answers exist here — the inner page's plots ask
    /// for nothing, so deriving would have returned `None` and split evenly.
    #[test]
    fn a_nested_page_asks_with_its_own_theme() {
        let inner = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![scatter().into(), scatter().into()],
            theme: ThemeSpec { height: Some(180.0), ..ThemeSpec::default() },
        };
        let outer = PageSpec {
            arrange: Arrange::Below,
            cells: vec![Figure::Page(inner), scatter().into()],
            theme: ThemeSpec::default(),
        };
        let rects = placed(&outer);
        assert_eq!(rects.len(), 3, "two cells in the inner page, one below it");
        assert!((rects[0].h() - 180.0).abs() < 1e-9, "the nested page asked for 180px");
        assert!((rects[1].h() - 180.0).abs() < 1e-9, "and both of its cells got it");
        assert!((rects[2].h() - (600.0 - 180.0 - CELL_GAP)).abs() < 1e-9,
                "the plot below takes what is left, less the gap");
    }

    /// Cells that ask for nothing divide the page evenly — the ordinary page.
    #[test]
    fn cells_that_ask_for_nothing_split_evenly() {
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![scatter().into(), scatter().into()],
            theme: ThemeSpec::default(),
        };
        let rects = placed(&page);
        assert!((rects[0].w() - rects[1].w()).abs() < 1e-9);
        assert!((rects[0].w() + rects[1].w() + CELL_GAP - 800.0).abs() < 1e-9);
    }

    /// **A shared axis drawn once is the page's, so one plot can leave it out.**
    /// Written on the plot above, which never draws the shared axis, the request
    /// did nothing: the plot below drew the axis the two share, and named it.
    #[test]
    fn one_plot_leaving_a_shared_axis_out_leaves_it_out_of_the_page() {
        let page = |upper: PlotSpec| PageSpec {
            arrange: Arrange::Below,
            cells: vec![upper.into(), scatter().into()],
            theme: ThemeSpec::default(),
        };
        let (drawn, _) = render(&page(top()), &data(), 800.0, 600.0);
        assert!(drawn.contains(">Speed</text>"), "the shared axis is named once: {drawn}");
        let mut quiet = top();
        quiet.x = Some(crate::ir::ChannelDef::field("speed").with_axis(false));
        let (left_out, _) = render(&page(quiet), &data(), 800.0, 600.0);
        assert!(!left_out.contains(">Speed</text>"), "the plot below still named it: {left_out}");
        assert!(left_out.contains(">Dist</text>"), "the axis the scatter does not share went too");
    }

    /// **A column read two ways is two axes** (ruled 2026-10-08). A linear plot of
    /// `speed` above or beside a log one, or one with stated limits, keeps its own
    /// scale, and each draws its own axis: the usual way to show what a log scale
    /// does. When the page shared by name alone, the linear and log pair drew one
    /// axis from 10⁵⁸³¹ with every point at its left edge, and was then refused.
    /// Read the same way, the two still share one axis, drawn once below.
    #[test]
    fn one_column_read_two_ways_is_two_axes() {
        let read = |scale: Option<crate::ir::ScaleType>, limits: Option<[Option<f64>; 2]>| {
            let mut s = scatter();
            s.x = Some(crate::ir::ChannelDef { scale, limits, ..crate::ir::ChannelDef::field("speed") });
            s
        };
        let measure = |page: &PageSpec| -> Vec<Drawn> {
            let root = Figure::Page(page.clone());
            let mut cells = Vec::new();
            place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
            cells.iter()
                .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                    .draw(c.spec, &data()))
                .collect()
        };
        let log = read(Some(crate::ir::ScaleType::Log), None);
        let limited = read(None, Some([Some(0.0), Some(40.0)]));
        for arrange in [Arrange::Below, Arrange::Beside] {
            for other in [&log, &limited] {
                let page = PageSpec {
                    arrange: arrange.clone(),
                    cells: vec![scatter().into(), other.clone().into()],
                    theme: ThemeSpec::default(),
                };
                assert!(groups(&measure(&page), &Channel::X).is_empty(),
                        "{arrange:?}: `speed` read two ways joins no shared axis");
                let (svg, diags) = render(&page, &data(), 800.0, 600.0);
                assert!(!diags.iter().any(|d| d.kind == DiagnosticKind::Illegal), "{diags:?}");
                assert_eq!(svg.matches(">Speed</text>").count(), 2,
                           "{arrange:?}: each plot names its own `speed` axis: {svg}");
            }
        }
        // Each plot's axis carries the reading its own sentence states.
        let below = PageSpec {
            arrange: Arrange::Below,
            cells: vec![scatter().into(), log.clone().into()],
            theme: ThemeSpec::default(),
        };
        let measured = measure(&below);
        assert!(measured[1].x.reading != measured[0].x.reading, "the two readings differ");
        // Read the same way, one axis: drawn once, by the lower plot.
        let same = PageSpec {
            arrange: Arrange::Below,
            cells: vec![log.clone().into(), log.clone().into()],
            theme: ThemeSpec::default(),
        };
        assert_eq!(groups(&measure(&same), &Channel::X), vec![vec![0, 1]]);
        let (svg, _) = render(&same, &data(), 800.0, 600.0);
        assert_eq!(svg.matches(">Speed</text>").count(), 1, "one reading, one axis: {svg}");
    }

    /// **A dot at the end of a shared scale keeps its whole circle** (found
    /// 2026-10-23). Each plot pads its free ends by a share of its own span; on a
    /// shared axis six times wider that pad was about 2 px, under a dot's radius,
    /// so the `max` plot of a summaries gallery drew its highest dot cut in half.
    /// The page now fits the shared range to every plot's outermost dots.
    #[test]
    fn a_dot_at_the_end_of_a_shared_scale_keeps_its_whole_circle() {
        let t: HashMap<String, DataFrame> = HashMap::from([(
            "t".to_string(),
            DataFrame::new()
                .with_str("g", ["A", "A", "B", "B", "C", "C"].iter().map(|s| s.to_string()).collect())
                .with_float("v", vec![10.0, 82.6, 40.0, 81.0, 39.6, 76.4]),
        )]);
        let dots = |stat: Transform| -> PlotSpec {
            PlotSpec::new().data("t").x("g").y("v").layer(Layer::new(Mark::Point).transform(stat))
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![dots(Transform::Min).into(), dots(Transform::Max).into()],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page);
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 300.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &t))
            .collect();
        let mut fits = vec![Fit::free(); 2];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for group in groups(&measured, &Channel::Y) {
            share_scale(&group, &measured, &Channel::Y, &mut fits, &mut specs, &mut diags);
            share_axis(&group, &cells, &measured, &Channel::Y, &mut fits);
        }
        for (i, cell) in cells.iter().enumerate() {
            let drawn = SvgRenderer {
                fit: fits[i].clone(),
                ..SvgRenderer::for_theme(&specs[i].theme.resolved(), cell.rect.w(), cell.rect.h())
            }
            .draw(&specs[i], &t);
            let (lo, hi) = drawn.y.range;
            assert!(!drawn.glyph_ink.is_empty(), "plot {i} drew its dots");
            for k in &drawn.glyph_ink {
                let above = (hi - k.at.1) / (hi - lo) * k.panel.1;
                let below = (k.at.1 - lo) / (hi - lo) * k.panel.1;
                assert!(above + 0.5 >= k.up && below + 0.5 >= k.down,
                    "plot {i}: the dot at {:.1} has {above:.1}px above and {below:.1}px below for a radius of {:.1}",
                    k.at.1, k.up);
            }
        }
    }

    /// **A label at the end of a shared scale keeps its letters** (found
    /// 2026-10-22). Each plot alone widened its free ends for its labels in its
    /// own units; unioned with a wider range the widening shrank, and the shared
    /// end reached the plot as a stated one, so a text `max` beside a text `min`
    /// lost the top of its highest label. The page now fits the shared range to
    /// every plot's labels.
    #[test]
    fn a_label_at_the_end_of_a_shared_scale_keeps_its_letters() {
        let t: HashMap<String, DataFrame> = HashMap::from([(
            "t".to_string(),
            DataFrame::new()
                .with_str("g", ["A", "A", "B", "B", "C", "C"].iter().map(|s| s.to_string()).collect())
                .with_float("v", vec![10.0, 82.6, 40.0, 81.0, 39.6, 76.4]),
        )]);
        let text = |stat: Transform| -> PlotSpec {
            PlotSpec::new().data("t").x("g").y("v")
                .layer(Layer::new(Mark::Text).transform(stat).encode(Channel::Label, "v"))
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![text(Transform::Min).into(), text(Transform::Max).into()],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page);
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &t))
            .collect();
        let mut fits = vec![Fit::free(); 2];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for group in groups(&measured, &Channel::Y) {
            share_scale(&group, &measured, &Channel::Y, &mut fits, &mut specs, &mut diags);
            share_axis(&group, &cells, &measured, &Channel::Y, &mut fits);
        }
        for (i, cell) in cells.iter().enumerate() {
            let drawn = SvgRenderer {
                fit: fits[i].clone(),
                ..SvgRenderer::for_theme(&specs[i].theme.resolved(), cell.rect.w(), cell.rect.h())
            }
            .draw(&specs[i], &t);
            let (lo, hi) = drawn.y.range;
            assert!(!drawn.label_ink.is_empty(), "plot {i} drew its labels");
            for k in &drawn.label_ink {
                let above = (hi - k.at.1) / (hi - lo) * k.panel.1;
                assert!(above + 0.5 >= k.up,
                    "plot {i}: the label at {} reaches {:.1}px up with {above:.1}px of panel above it",
                    k.at.1, k.up);
            }
        }
    }

    /// The plots of a page, drawn as the page draws them.
    fn drawn_on_a_page(cells: Vec<PlotSpec>, data: &HashMap<String, DataFrame>) -> Vec<Drawn> {
        let root = Figure::Page(PageSpec {
            arrange: Arrange::Beside,
            cells: cells.into_iter().map(Into::into).collect(),
            theme: ThemeSpec::default(),
        });
        let (cells, fits, specs, _) = settled(&root, 900.0, 420.0, data, &mut Vec::new());
        cells.iter().enumerate().map(|(i, c)| SvgRenderer {
            fit: fits[i].clone(),
            composed: true,
            ..SvgRenderer::for_theme(&specs[i].theme.resolved(), width_of(c), height_of(c))
        }.draw(&specs[i], data)).collect()
    }

    /// **The direction and the ticks move no value** (ruled 2026-12-22). Two plots
    /// that read `people` on one scale share its range whichever way each runs it
    /// and whichever ticks it draws, and each still draws its own axis. The range
    /// used to go with the axis, so in two bar plots back to back the longest bar
    /// of 38.9 and the longest of 45.8 were the same length. Limits and a log scale
    /// do decide where a value lands, so plots that differ there share nothing.
    #[test]
    fn plots_on_one_scale_share_its_range_whichever_way_they_run_it() {
        let table = |v: Vec<f64>| DataFrame::new()
            .with_str("age", ["0", "25", "60"].iter().map(|s| s.to_string()).collect())
            .with_float("people", v);
        let data = HashMap::from([
            ("a".to_string(), table(vec![11.2, 38.9, 9.0])),
            ("b".to_string(), table(vec![14.1, 45.8, 21.0])),
        ]);
        let bars = |t: &str, def: crate::ir::ChannelDef| {
            let mut s = PlotSpec::new().data(t).y("age").layer(Layer::new(Mark::Bar));
            s.x = Some(def);
            s
        };
        let people = || crate::ir::ChannelDef::field("people");
        for left in [
            people().with_reverse(),
            people().with_tick_count(3),
            people().with_ticks(vec![0.0, 20.0, 40.0]),
            people().with_reverse().with_ticks(vec![0.0, 20.0, 40.0]),
        ] {
            let drawn = drawn_on_a_page(vec![bars("a", left.clone()), bars("b", people())], &data);
            assert_eq!(drawn[0].x.range, drawn[1].x.range, "{left:?}");
            assert!(drawn[0].x.range.1 >= 45.8, "{left:?}: {:?}", drawn[0].x.range);
            for (i, d) in drawn.iter().enumerate() {
                assert!(d.svg.contains(">People</text>"), "{left:?}: plot {i} draws its own axis");
            }
            // One length, one number: the bars of both plots, in pixels per person.
            let longest = |d: &Drawn| d.svg.split("<rect ").skip(1)
                .filter(|r| r.contains("fill-opacity"))
                .filter_map(|r| r.split("width=\"").nth(1)?.split('"').next()?.parse::<f64>().ok())
                .fold(0.0, f64::max);
            let (a, b) = (longest(&drawn[0]) / drawn[0].panel_size.0, longest(&drawn[1]) / drawn[1].panel_size.0);
            assert!((a / 38.9 - b / 45.8).abs() < 1e-4, "{left:?}: {a} of the panel for 38.9, {b} for 45.8");
        }
        for left in [
            people().with_limits(Some(0.0), Some(60.0)),
            crate::ir::ChannelDef { scale: Some(crate::ir::ScaleType::Log), ..people() },
        ] {
            let drawn = drawn_on_a_page(vec![bars("a", left.clone()), bars("b", people())], &data);
            assert!(drawn[0].x.range != drawn[1].x.range, "{left:?} is another scale");
        }
    }

    /// A reversed axis's labels reach past its high end on the low side of the
    /// page, so the shared range makes its room there, as a plot alone does.
    #[test]
    fn a_label_on_a_reversed_shared_scale_keeps_its_letters() {
        let data = HashMap::from([("t".to_string(), DataFrame::new()
            .with_str("name", ["Alexandria", "Carthage", "Thessaly"].iter().map(|s| s.to_string()).collect())
            .with_float("v", vec![0.5, 5.0, 9.5])
            .with_float("w", vec![1.0, 2.0, 3.0]))]);
        let words = |reverse: bool| {
            let mut l = Layer::new(Mark::Text).encode(Channel::Label, "name");
            // Beside the point, to its right: all the letters are on one side, and
            // none is wider than the quarter of a panel a label is given.
            l.style.nudge = Some("right".into());
            let mut s = PlotSpec::new().data("t").y("w").layer(l);
            let v = crate::ir::ChannelDef::field("v");
            s.x = Some(if reverse { v.with_reverse() } else { v });
            s
        };
        for turned in [[true, true], [true, false], [false, true]] {
            for (i, d) in drawn_on_a_page(turned.map(words).to_vec(), &data).iter().enumerate() {
                let (lo, hi) = d.x.range;
                assert!(!d.label_ink.is_empty());
                for k in &d.label_ink {
                    let from_low = (k.at.0 - lo) / (hi - lo) * k.panel.0;
                    let from_left = if turned[i] { k.panel.0 - from_low } else { from_low };
                    // A pixel over, for the margins the second layout settles.
                    assert!(from_left + 1.0 >= k.left && k.panel.0 - from_left + 1.0 >= k.right,
                        "{turned:?}, plot {i}: the label at {} is {from_left:.1}px from the left of {:.1}px \
                         and reaches {:.1}px and {:.1}px", k.at.0, k.panel.0, k.left, k.right);
                }
            }
        }
    }

    /// The rule, at the pixel: the histogram's panel runs over exactly the
    /// scatter's, which is what makes a bar stand over the points it counts.
    #[test]
    fn a_shared_column_gives_the_two_panels_one_extent() {
        let (svg, _) = render(&marginal(), &data(), 800.0, 600.0);
        assert!(svg.starts_with("<svg"), "a page is an SVG document like any other");

        let root = Figure::Page(marginal());
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data()))
            .collect();
        let mut fits = vec![Fit::free(); 3];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for channel in [Channel::X, Channel::Y] {
            for group in groups(&measured, &channel) {
                share_scale(&group, &measured, &channel, &mut fits, &mut specs, &mut diags);
                share_axis(&group, &cells, &measured, &channel, &mut fits);
            }
        }

        let (hist, scat) = (fits[0].panel_x.expect("the histogram is fitted"),
                            fits[1].panel_x.expect("so is the scatter"));
        // Both are in their own cell's coordinates, and both cells start at x = 0.
        assert!((hist.0 - scat.0).abs() < 1e-9 && (hist.1 - scat.1).abs() < 1e-9,
                "the shared x axis runs over the same pixels in both plots");
        assert!(fits[1].draw_x_axis && !fits[0].draw_x_axis,
                "the x axis is drawn once, by the lower plot");
        assert!(fits[1].draw_y_axis && !fits[2].draw_y_axis,
                "and the shared y axis by the left one");
        assert!(fits[2].panel_y.is_some(), "the right-hand marginal is fitted to the scatter's rows");
        assert!(diags.is_empty(), "nothing was assumed: {diags:?}");
    }

    /// The scale half of the rule. Both plots read `speed`, so both axes end up
    /// stated — and stated identically, which is what makes the ticks agree.
    #[test]
    fn a_shared_column_gives_the_two_axes_one_scale() {
        let root = Figure::Page(marginal());
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data()))
            .collect();
        let mut fits = vec![Fit::free(); 3];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for group in groups(&measured, &Channel::X) {
            share_scale(&group, &measured, &Channel::X, &mut fits, &mut specs, &mut diags);
            share_axis(&group, &cells, &measured, &Channel::X, &mut fits);
        }
        let limits = |s: &PlotSpec| s.x.as_ref().and_then(|d| d.limits);
        assert_eq!(limits(&specs[0]), limits(&specs[1]),
                   "one column, one domain — whatever each plot would have picked alone");
        assert!(limits(&specs[0]).is_some());
    }

    /// **One selection per table.** Two plots of one table that bound different
    /// columns select the rows both bounds keep, the rows the page's count counts,
    /// and each draws exactly those at full strength. Drawn alone, each dimmed by
    /// its own bound and the two disagreed with the count and with each other. A
    /// third plot of the table with no `brush()` is not one a reader selects on,
    /// and it draws whole, as it always did.
    #[test]
    fn two_bounds_on_one_table_select_the_rows_both_keep() {
        let df = DataFrame::new()
            .with_float("a", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
            .with_float("c", vec![6.0, 5.0, 4.0, 3.0, 2.0, 1.0]);
        let data = HashMap::from([("t".to_string(), df)]);
        let brushed = |x: &str, y: &str| PlotSpec::new().data("t").x(x).y(y)
            .layer(Layer::new(Mark::Point)).brush(crate::ir::BrushDef::new(x).at(1.0, 4.0));
        let plain = PlotSpec::new().data("t").x("a").y("c").layer(Layer::new(Mark::Point));
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![brushed("a", "c").into(), brushed("c", "a").into(), plain.into()],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &data, 900.0, 300.0);
        // (points, points in the dimmed pass) for each cell.
        let counts: Vec<(usize, usize)> = svg.split("<svg ").skip(2).map(|cell| {
            let dimmed = cell.split("<g opacity=").nth(1)
                .map_or(0, |g| g.split("</g>").next().unwrap_or("").matches("<circle").count());
            (cell.matches("<circle").count(), dimmed)
        }).collect();
        // a in 1..4 keeps rows 1 to 4, c in 1..4 keeps rows 3 to 6: both keep two.
        assert_eq!(counts, vec![(6, 4), (6, 4), (6, 0)], "{counts:?}");
    }

    /// **A cube beside a brushed plot shows its selection.** A bare `brush()` on
    /// the cube names no bound of its own and takes the page's: the flat plot's
    /// bound dims the same rows in the cube, each dot dimmed where it is drawn so
    /// the cube keeps its depth order.
    #[test]
    fn a_cube_beside_a_brushed_plot_dims_the_rows_it_selects() {
        let df = DataFrame::new()
            .with_float("a", vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
            .with_float("c", vec![6.0, 5.0, 4.0, 3.0, 2.0, 1.0])
            .with_float("h", vec![1.0, 3.0, 2.0, 5.0, 4.0, 6.0]);
        let data = HashMap::from([("t".to_string(), df)]);
        let flat = PlotSpec::new().data("t").x("a").y("c")
            .layer(Layer::new(Mark::Point)).brush(crate::ir::BrushDef::new("a").at(1.0, 4.0));
        let cube = PlotSpec::new().data("t").x("a").y("c").z("h")
            .layer(Layer::new(Mark::Point)).brush(crate::ir::BrushDef::positions());
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![flat.into(), cube.into()],
            theme: ThemeSpec::default(),
        };
        let (svg, diagnostics) = render(&page, &data, 900.0, 300.0);
        assert!(!diagnostics.iter().any(|d| d.is_fatal()), "{diagnostics:?}");
        // The page's own `<svg` first, then one per cell: the cube is the second.
        let cube_cell = svg.split("<svg ").nth(3).expect("the cube's cell");
        let dim = format!("<g opacity=\"{:.3}\">\n    <circle", crate::render::encode::SELECTION_DIM);
        // a in 1..4 keeps rows 1 to 4, so two of the six dots are dimmed.
        assert_eq!(cube_cell.matches(&dim).count(), 2, "{cube_cell}");
        assert_eq!(cube_cell.matches("<circle").count(), 6);
    }

    /// **A partial domain is filled at its open end, and its stated end stays the
    /// author's.** Two plots stating `limits = c(0, NA)` on one column read it the
    /// same way, so the page draws their axis once; it used to leave a stated domain
    /// wholly alone, so each fitted its own upper end and the plot with fewer rows
    /// was drawn against the other's numbers. Now both take the page's upper end, and
    /// the 0 is still the author's, the end a bin is cut from and a density floored at.
    #[test]
    fn a_partial_domain_takes_the_pages_open_end_and_keeps_its_own() {
        let table = |n: usize| DataFrame::new()
            .with_float("v", (1..=n).map(|i| i as f64).collect())
            .with_float("w", (1..=n).map(|i| (i * 7 % 11) as f64).collect());
        let data = HashMap::from([("big".to_string(), table(20)), ("small".to_string(), table(10))]);
        let floored = |t: &str| {
            let mut s = PlotSpec::new().data(t).y("w").layer(Layer::new(Mark::Point));
            s.x = Some(crate::ir::ChannelDef { limits: Some([Some(0.0), None]), ..crate::ir::ChannelDef::field("v") });
            s
        };
        let root = Figure::Page(PageSpec {
            arrange: Arrange::Below, cells: vec![floored("small").into(), floored("big").into()],
            theme: ThemeSpec::default(),
        });
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data))
            .collect();
        let groups = groups(&measured, &Channel::X);
        assert_eq!(groups, vec![vec![0, 1]], "one column read one way is one axis");
        let mut fits = vec![Fit::free(); 2];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        share_scale(&groups[0], &measured, &Channel::X, &mut fits, &mut specs, &mut Vec::new());
        share_axis(&groups[0], &cells, &measured, &Channel::X, &mut fits);
        let limits = |s: &PlotSpec| s.x.as_ref().and_then(|d| d.limits).unwrap();
        assert_eq!(limits(&specs[0]), limits(&specs[1]), "one axis, one domain");
        assert_eq!(limits(&specs[0])[0], Some(0.0), "the stated end is kept");
        assert!(limits(&specs[0])[1].is_some_and(|hi| hi >= 20.0), "the open end is the page's");
        for fit in &fits {
            assert_eq!(fit.shared_domain_x, [false, true], "only the upper end is the page's");
        }
    }

    /// **A density's tails do not stretch a plot of rows beside it.** A curve runs
    /// three bandwidths past its rows so that it falls back to zero, and composed
    /// over a scatter it offered that reach as its range: the scatter's `speed`
    /// axis ran past zero and past 24 to make room for the tails. Beside rows, the
    /// density offers its rows' range, so the shared domain is the scatter's own;
    /// a page of densities alone keeps their tails, as one faceted plot would.
    /// Beside rows, the curve is drawn over its rows alone (`Fit::rows_x`): the
    /// scatter's margin past its outermost dots is a place no row has.
    #[test]
    fn a_density_beside_rows_shares_its_rows_and_not_its_tails() {
        let density = || {
            let mut spec = PlotSpec::new().data("cars").x("speed")
                .layer(Layer::new(Mark::Line).transform(Transform::Density));
            spec.theme = ThemeSpec { height: Some(120.0), ..ThemeSpec::default() };
            spec
        };
        let shared = |page: PageSpec| -> (Vec<Option<[Option<f64>; 2]>>, Vec<Option<(f64, f64)>>) {
            let root = Figure::Page(page);
            let mut cells = Vec::new();
            place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
            let measured: Vec<Drawn> = cells.iter()
                .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                    .draw(c.spec, &data()))
                .collect();
            let mut fits = vec![Fit::free(); cells.len()];
            let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
            let mut diags = Vec::new();
            for group in groups(&measured, &Channel::X) {
                share_scale(&group, &measured, &Channel::X, &mut fits, &mut specs, &mut diags);
                share_axis(&group, &cells, &measured, &Channel::X, &mut fits);
            }
            (specs.iter().map(|s| s.x.as_ref().and_then(|d| d.limits)).collect(),
             fits.iter().map(|f| f.rows_x).collect())
        };
        let below = |a: PlotSpec, b: PlotSpec| PageSpec {
            arrange: Arrange::Below, cells: vec![a.into(), b.into()], theme: ThemeSpec::default(),
        };
        // The scatter alone, and the density's own reach, for comparison.
        let alone = |spec: &PlotSpec| SvgRenderer::for_theme(&spec.theme.resolved(), 800.0, 480.0)
            .draw(spec, &data()).x.range;
        let (scatter_lo, scatter_hi) = alone(&scatter());
        let (tail_lo, tail_hi) = alone(&density());
        assert!(tail_lo < scatter_lo && tail_hi > scatter_hi, "a curve's tails reach past the rows");

        let (page, rows) = shared(below(density(), scatter()));
        let [lo, hi] = page[0].expect("the page states one domain");
        assert_eq!(page[0], page[1]);
        assert!((lo.unwrap() - scatter_lo).abs() < 1e-9 && (hi.unwrap() - scatter_hi).abs() < 1e-9,
                "the scatter keeps its own extent: {lo:?}..{hi:?} against {scatter_lo}..{scatter_hi}");
        // And the curve is drawn over its own rows alone, 4 to 24, not into the
        // scatter's margin on either side.
        assert_eq!(rows[0], Some((4.0, 24.0)), "the density stops at its rows");
        assert_eq!(rows[1], None, "the scatter is drawn whole");

        // Two densities, nothing else: the tails are the axis, as alone, and the
        // curves are drawn whole.
        let (page, rows) = shared(below(density(), density()));
        let [lo, hi] = page[0].expect("the page states one domain");
        assert!((lo.unwrap() - tail_lo).abs() < 1e-9 && (hi.unwrap() - tail_hi).abs() < 1e-9,
                "{lo:?}..{hi:?} against {tail_lo}..{tail_hi}");
        assert_eq!(rows, vec![None, None]);
    }

    /// Two maps composed draw two maps, and neither is handed a domain.
    ///
    /// **The one axis whose scale is not in its column's units**, and the page used
    /// to share it anyway: `limits` selects rows in degrees and scales in projected
    /// units, so writing the projected range excluded every row of a `lon` running
    /// -180 to 180 and drew two empty panels. Silently, because a page writes that
    /// domain after `check_limit_rows` — the check whose whole job is refusing it.
    ///
    /// Pinned on the **marks** rather than on the absence of `limits`, because the
    /// failure a reader met was an empty picture and a count is what sees it. The
    /// domain is asserted too, since that is the mechanism and a later change could
    /// empty the panels a different way.
    #[test]
    fn two_composed_maps_each_draw_and_neither_is_given_a_domain() {
        let world = DataFrame::new()
            .with_float("lon", vec![-160.0, -80.0, 0.0, 80.0, 160.0, -160.0])
            .with_float("lat", vec![-70.0, -20.0, 0.0, 20.0, 70.0, -70.0]);
        let data = HashMap::from([("w".to_string(), world)]);
        let map_of = |preserve: crate::ir::Preserve| {
            PlotSpec::new().data("w").x("lon").y("lat")
                .coord(crate::ir::CoordSpace::Map(crate::ir::MapView { preserve }))
                .layer(Layer::new(Mark::Path))
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![
                map_of(crate::ir::Preserve::Area).into(),
                map_of(crate::ir::Preserve::Angle).into(),
            ],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &data, 800.0, 400.0);
        let drawn = svg.matches("<polyline").count() + svg.matches("<path d=").count();
        assert!(drawn >= 2, "each cell draws its own map, got {drawn} marks");

        // And the mechanism: a projected axis is never handed a stated domain.
        let root = Figure::Page(page);
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 400.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data))
            .collect();
        assert!(measured[0].x.projected, "a map's x is not in its column's units");
        let mut fits = vec![Fit::free(); cells.len()];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for channel in [Channel::X, Channel::Y] {
            for group in groups(&measured, &channel) {
                share_scale(&group, &measured, &channel, &mut fits, &mut specs, &mut diags);
                share_axis(&group, &cells, &measured, &channel, &mut fits);
            }
        }
        for s in &specs {
            assert!(s.x.as_ref().and_then(|d| d.limits).is_none(),
                    "a projected axis must not be shared through `limits`");
            assert!(s.y.as_ref().and_then(|d| d.limits).is_none());
        }
    }

    /// **A share is not in its column's units, so it shares no axis with them.**
    ///
    /// `stack(share = true)` and `proportion` divide what `y(n)` measured, so the
    /// axis reads fractions of one whatever column it names. The page shared it
    /// by that name with the counts beside it, so the shares were drawn on an axis
    /// running to 885 and every pile was too short to draw, with no message. The
    /// two plots of the counts themselves still share one axis.
    ///
    /// Pinned on the **marks**, since an empty panel is what a reader met, and on
    /// the groups, since that is the mechanism.
    #[test]
    fn a_share_beside_its_counts_keeps_an_axis_of_its_own() {
        let classes = ["1st", "2nd", "3rd", "Crew"];
        let titanic = DataFrame::new()
            .with_str("class", classes.iter().flat_map(|c| [c.to_string(), c.to_string()]).collect())
            .with_str("survived", classes.iter().flat_map(|_| ["Yes".to_string(), "No".to_string()]).collect())
            .with_float("n", vec![203.0, 122.0, 118.0, 167.0, 178.0, 528.0, 212.0, 673.0]);
        let data = HashMap::from([("titanic".to_string(), titanic)]);
        let bars = |ts: &[Transform], share: bool| {
            let layer = ts.iter().fold(Layer::new(Mark::Bar), |l, t| l.transform(t.clone()));
            let layer = Layer {
                stack: share.then_some(crate::ir::StackSpec { share: Some(true), baseline: None }),
                ..layer
            };
            PlotSpec::new().data("titanic").x("class").y("n")
                .layer(layer.encode(Channel::Color, "survived"))
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![
                bars(&[Transform::Sum, Transform::Stack], false).into(),
                bars(&[Transform::Sum, Transform::Stack], true).into(),
                bars(&[Transform::Sum, Transform::Proportion, Transform::Dodge], false).into(),
                bars(&[Transform::Sum, Transform::Dodge], false).into(),
            ],
            theme: ThemeSpec::default(),
        };

        // The marks: each share plot draws its eight bars, and they reach up its
        // panel rather than lying along the floor of an axis in counts.
        let (svg, _) = render(&page, &data, 1200.0, 400.0);
        let cells: Vec<&str> = svg.split("<svg x=").skip(1).collect();
        assert_eq!(cells.len(), 4);
        let grab = |r: &str, k: &str| -> Option<f64> {
            let at = r.find(k)? + k.len();
            r[at..].split('"').next()?.parse().ok()
        };
        // A bar carries a fill opacity and square corners; a legend key is rounded.
        let bars_in = |cell: &str| -> Vec<(f64, f64)> {
            cell.split("<rect ").skip(1)
                .map(|r| r.split('>').next().unwrap_or(""))
                .filter(|r| r.contains("fill-opacity=") && !r.contains("rx="))
                .filter_map(|r| Some((grab(r, " x=\"").or_else(|| grab(r, "x=\""))?, grab(r, "height=\"")?)))
                .collect()
        };
        let panel_h = |cell: &str| cell.split("<rect ").skip(1)
            .find(|r| r.split('>').next().is_some_and(|h| h.contains(r##"fill="#f5f5f8""##)))
            .and_then(|r| grab(r, "height=\""))
            .expect("a panel");
        for (i, what) in [(1, "stack(share = true)"), (2, "proportion")] {
            let (drawn, room) = (bars_in(cells[i]), panel_h(cells[i]));
            assert_eq!(drawn.len(), 8, "{what}: every bar is drawn, got {drawn:?}");
            let tallest = drawn.iter().map(|b| b.1).fold(0.0, f64::max);
            assert!(tallest > room / 4.0,
                    "{what}: the bars stand on an axis of shares, the tallest {tallest:.1} \
                     of a panel {room:.1} tall");
        }
        // The piles filled to one are one height, whatever each class's total.
        let mut piles: Vec<(f64, f64)> = Vec::new();
        for (x, h) in bars_in(cells[1]) {
            match piles.iter_mut().find(|p| (p.0 - x).abs() < 0.5) {
                Some(p) => p.1 += h,
                None => piles.push((x, h)),
            }
        }
        assert_eq!(piles.len(), 4, "{piles:?}");
        assert!(piles.iter().all(|p| (p.1 - piles[0].1).abs() < 1.0), "{piles:?}");

        // The mechanism: only the two plots of `n` itself are one y axis, and all
        // four still share `class` along x.
        let root = Figure::Page(page);
        let mut placed = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 1200.0, y1: 400.0 }, &mut placed, None);
        let measured: Vec<Drawn> = placed.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data))
            .collect();
        assert_eq!(groups(&measured, &Channel::Y), vec![vec![0, 3]]);
        assert_eq!(groups(&measured, &Channel::X), vec![vec![0, 1, 2, 3]]);
    }

    /// **A partition's shares keep an axis of their own too** (2026-11-18).
    /// `zone * partition(…) * proportion` divides the measure axis, which is
    /// always `x`, so it runs `0 .. 1` under the name of a column of counts.
    /// Beside a plain partition of the same column, the page fitted both to the
    /// total and every cell of the shares fell into the first pixel: the mosaic
    /// drew an empty panel. Pinned on the marks, as the share test above is.
    #[test]
    fn a_partitions_shares_beside_its_amounts_keep_an_axis_of_their_own() {
        let t = DataFrame::new()
            .with_str("city", ["A", "A", "B", "B"].iter().map(|s| s.to_string()).collect())
            .with_str("mode", ["car", "bus", "car", "bus"].iter().map(|s| s.to_string()).collect())
            .with_float("people", vec![30.0, 10.0, 20.0, 40.0]);
        let data = HashMap::from([("t".to_string(), t)]);
        let mosaic = |shares: bool, levels: &[&str]| {
            let layer = Layer::new(Mark::Zone).partition_crossed(levels);
            let layer = if shares { layer.transform(Transform::Proportion) } else { layer };
            PlotSpec::new().data("t").x("people").layer(layer.encode(Channel::Color, "city"))
        };
        // Turned, the shares are on `y`, and that is the axis withheld.
        let turned = |shares: bool, levels: &[&str]| {
            let layer = Layer::new(Mark::Zone).partition_crossed(levels);
            let layer = if shares { layer.transform(Transform::Proportion) } else { layer };
            PlotSpec::new().data("t").y("people").layer(layer.encode(Channel::Color, "city"))
        };
        let stacked = PageSpec {
            arrange: Arrange::Below,
            cells: vec![turned(true, &["city", "mode"]).into(), turned(false, &["city"]).into()],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&stacked, &data, 600.0, 700.0);
        for (i, cell) in svg.split("<svg x=").skip(1).enumerate() {
            let rects: Vec<&str> = cell.split("<rect ").skip(1)
                .map(|r| r.split('>').next().unwrap_or("")).collect();
            let at = |r: &str, k: &str| -> Option<f64> {
                let s = r.find(k)? + k.len();
                r[s..].split('"').next()?.parse().ok()
            };
            let panel = rects.iter().find(|r| r.contains(r##"fill="#f5f5f8""##)).expect("a panel");
            let (py, ph) = (at(panel, " y=\"").unwrap(), at(panel, "height=\"").unwrap());
            let tiles: Vec<(f64, f64)> = rects.iter()
                .filter(|r| r.contains("fill-opacity=") && !r.contains("rx="))
                .filter_map(|r| Some((at(r, " y=\"")?, at(r, "height=\"")?)))
                .collect();
            let top = tiles.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
            let bottom = tiles.iter().map(|c| c.0 + c.1).fold(0.0, f64::max);
            assert!((top - py).abs() < 1.0 && (bottom - (py + ph)).abs() < 1.0,
                    "turned plot {i}'s cells span its panel ({py:.1}..{:.1}), got {top:.1}..{bottom:.1}",
                    py + ph);
        }
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![mosaic(true, &["city", "mode"]).into(), mosaic(false, &["city"]).into()],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &data, 900.0, 400.0);
        let cells: Vec<&str> = svg.split("<svg x=").skip(1).collect();
        assert_eq!(cells.len(), 2);
        let grab = |r: &str, k: &str| -> Option<f64> {
            let at = r.find(k)? + k.len();
            r[at..].split('"').next()?.parse().ok()
        };
        for (i, cell) in cells.iter().enumerate() {
            let rects: Vec<&str> = cell.split("<rect ").skip(1)
                .map(|r| r.split('>').next().unwrap_or("")).collect();
            let panel = rects.iter().find(|r| r.contains(r##"fill="#f5f5f8""##)).expect("a panel");
            let (px, pw) = (grab(panel, "x=\"").unwrap(), grab(panel, "width=\"").unwrap());
            let tiles: Vec<(f64, f64)> = rects.iter()
                .filter(|r| r.contains("fill-opacity=") && !r.contains("rx="))
                .filter_map(|r| Some((grab(r, "x=\"")?, grab(r, "width=\"")?)))
                .collect();
            assert!(!tiles.is_empty(), "plot {i} draws its cells");
            let left = tiles.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
            let right = tiles.iter().map(|c| c.0 + c.1).fold(0.0, f64::max);
            assert!((left - px).abs() < 1.0 && (right - (px + pw)).abs() < 1.0,
                    "plot {i}'s cells span its panel ({px:.1}..{:.1}), got {left:.1}..{right:.1}",
                    px + pw);
        }
    }

    /// Two plots side by side on the same column: the same variable, so one
    /// scale — but two places, so neither gives up its axis. The intersection
    /// of their extents is empty and the rule notices rather than fitting both
    /// panels into a sliver.
    #[test]
    fn side_by_side_on_one_column_shares_the_scale_and_not_the_place() {
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![scatter().into(), scatter().into()],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page);
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data()))
            .collect();
        let mut fits = vec![Fit::free(); 2];
        let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
        let mut diags = Vec::new();
        for group in groups(&measured, &Channel::X) {
            share_scale(&group, &measured, &Channel::X, &mut fits, &mut specs, &mut diags);
            share_axis(&group, &cells, &measured, &Channel::X, &mut fits);
        }
        assert!(fits[0].panel_x.is_none() && fits[1].panel_x.is_none(),
                "nothing to align: the panels are in different parts of the page");
        assert!(fits[0].draw_x_axis && fits[1].draw_x_axis, "both keep their own axis");
        assert!(specs[0].x.as_ref().unwrap().limits.is_some(), "and both are on one scale");
    }

    /// **A shared categorical axis spreads its slots over one range** (ruled
    /// 2026-12-12). A ridgeline whose `density(reach = 1.5)` reaches past its top
    /// slot grows its own axis by a slot; the plot beside it kept five slots, so
    /// the same row stood at two heights under one set of names. Both now run over
    /// the wider range, and each row sits at one height in both panels.
    #[test]
    fn a_shared_category_axis_gives_both_ridgelines_one_slot_range() {
        let groups_df = DataFrame::new()
            .with_str("group", ["a", "a", "a", "b", "b", "b", "c", "c", "c"]
                .iter().map(|s| s.to_string()).collect())
            .with_float("life", vec![40.0, 50.0, 55.0, 60.0, 62.0, 70.0, 72.0, 75.0, 80.0]);
        let mut data = HashMap::new();
        data.insert("g".to_string(), groups_df);
        let ridges = |reach: Option<f64>| {
            let mut layer = Layer::new(Mark::Area).transform(Transform::Density);
            layer.density = Some(crate::ir::DensitySpec { reach, ..Default::default() });
            PlotSpec::new().data("g").x("life").y("group").layer(layer)
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![ridges(None).into(), ridges(Some(1.5)).into()],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page.clone());
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let alone: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data))
            .collect();
        assert_ne!(alone[0].y.range, alone[1].y.range,
                   "alone, the taller ridges grow their own axis: the case being tested");

        let (fits, _) = sharing(&cells, &alone, &mut Vec::new());
        assert_eq!(fits[0].slots_y, Some((-0.5, 3.5)), "the wider range, three slots and the reach");
        assert_eq!(fits[0].slots_y, fits[1].slots_y, "one range for both");

        let drawn: Vec<Drawn> = cells.iter().zip(&fits)
            .map(|(c, fit)| SvgRenderer {
                fit: fit.clone(),
                ..SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
            }.draw(c.spec, &data))
            .collect();
        assert_eq!(drawn[0].y.range, (-0.5, 3.5));
        assert_eq!(drawn[1].y.range, (-0.5, 3.5), "the plot that needed it keeps it");

        let (svg, diags) = render(&page, &data, 800.0, 600.0);
        assert!(svg.starts_with("<svg"));
        assert!(diags.iter().all(|d| !d.message.contains("categories differ")), "{diags:?}");
    }

    /// **A shared axis is ticked the way each plot alone ticks it.** The page
    /// states the union of the plots' fitted ranges, margins included, and a step
    /// chosen over that span rounds up: gdp's 49K gives a step of 5K at twelve
    /// ticks and the shared range's 54K gave 10K, so a page putting three ticks
    /// beside twelve drew two beside six. The ticks are now chosen over what each
    /// plot chose its own over, and only the range is the page's.
    #[test]
    fn a_shared_axis_is_ticked_the_way_each_plot_alone_ticks_it() {
        let gdp = HashMap::from([("t".to_string(), DataFrame::new()
            .with_float("gdp", vec![277.55, 12000.0, 49357.19])
            .with_float("life", vec![40.0, 60.0, 82.0]))]);
        let plot = |n: usize| {
            let mut p = PlotSpec::new().data("t").x("gdp").y("life")
                .layer(Layer::new(Mark::Point));
            p.x = Some(crate::ir::ChannelDef::field("gdp").with_tick_count(n));
            p
        };
        let labels = |svg: &str| -> Vec<String> {
            svg.split("<text").skip(1)
                .filter_map(|t| t.split_once('>').and_then(|(_, r)| r.split_once("</text>")))
                .map(|(l, _)| l.to_string())
                .filter(|l| l.ends_with('K') || l == "0")
                .collect()
        };
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![plot(3).into(), plot(12).into()],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &gdp, 800.0, 600.0);
        // The page nests one `<svg>` per cell, in order.
        let cells: Vec<&str> = svg.split("<svg x=").skip(1).collect();
        assert_eq!(cells.len(), 2);
        for (cell, n) in cells.iter().zip([3, 12]) {
            let alone = SvgRenderer::for_theme(&ThemeSpec::default(), 390.0, 600.0)
                .render(&plot(n), &gdp);
            assert_eq!(labels(cell), labels(&alone), "tick_count = {n} on the page");
        }
        assert_eq!(labels(cells[1]).len(), 11, "{:?}", labels(cells[1]));
    }

    /// A page of transparent plots paints no floor under them, or the page it is
    /// placed on still never shows through; one plot with a background of its own
    /// keeps the white floor.
    #[test]
    fn a_page_of_transparent_plots_paints_no_floor() {
        let clear = |p: PlotSpec| PlotSpec {
            theme: ThemeSpec { background: Some("transparent".into()), ..Default::default() },
            ..p
        };
        let floor = r#"<rect width="800" height="600" fill="white"/>"#;
        let page = |cells: Vec<PlotSpec>| PageSpec {
            arrange: Arrange::Beside,
            cells: cells.into_iter().map(Into::into).collect(),
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page(vec![clear(scatter()), clear(scatter())]), &data(), 800.0, 600.0);
        assert!(!svg.contains(floor), "the page painted a floor under transparent plots");
        assert!(!svg.contains(r#"fill="white"/>"#), "a cell painted its own canvas");
        let (svg, _) = render(&page(vec![clear(scatter()), scatter()]), &data(), 800.0, 600.0);
        assert!(svg.contains(floor), "a plot with a background keeps the floor");
    }

    /// Two plots that share *nothing* are only arranged. This is the property
    /// A page is a group of named images: the root says how many plots it holds, and
    /// each cell's own `<svg>` carries that plot's name, which a root role of `img`
    /// would hide from a screen reader.
    #[test]
    fn a_page_is_a_group_of_named_plots() {
        let other = PlotSpec::new().data("cars").x("dist").y("speed").layer(Layer::new(Mark::Point));
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![scatter().into(), other.into()],
            theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &data(), 800.0, 600.0);
        let root = svg.lines().next().unwrap_or("");
        assert!(root.contains(r#"role="group" aria-label="An arrangement of 2 plots""#), "{root}");
        let cells: Vec<&str> = svg.lines().skip(1).filter(|l| l.trim_start().starts_with("<svg ")).collect();
        assert_eq!(cells.len(), 2, "{cells:?}");
        assert!(cells[0].contains(r#"role="img" aria-label="Points, x is speed, y is dist""#), "{cells:?}");
        assert!(cells[1].contains(r#"aria-label="Points, x is dist, y is speed""#), "{cells:?}");
    }

    /// Unrelated plots share no scale and no axis: neither decides the other's.
    /// Their panel edges still line up in the row (`align`), which is arranging,
    /// not a shared extent.
    #[test]
    fn unrelated_plots_are_only_arranged() {
        let other = PlotSpec::new().data("cars").x("dist").y("speed").layer(Layer::new(Mark::Point));
        let page = PageSpec {
            arrange: Arrange::Beside,
            cells: vec![scatter().into(), other.into()],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page);
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured: Vec<Drawn> = cells.iter()
            .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                .draw(c.spec, &data()))
            .collect();
        assert!(groups(&measured, &Channel::X).is_empty(), "different columns, different axes");
        assert!(groups(&measured, &Channel::Y).is_empty());
    }

    /// Plots that share no column still line up: a stack shares its left and
    /// right panel edges, a row its top and bottom, whatever each plot's tick
    /// labels asked for.
    #[test]
    fn plots_that_share_nothing_line_up_in_their_row_and_column() {
        let df = DataFrame::new()
            .with_float("speed", vec![4.0, 7.0, 8.0, 12.0])
            .with_float("dist", vec![2.0, 4.0, 16.0, 24.0])
            .with_float("big", vec![0.0012, 0.0031, 0.0054, 0.0087]);
        let data = HashMap::from([("cars".to_string(), df)]);
        let narrow = PlotSpec::new().data("cars").x("speed").y("dist").layer(Layer::new(Mark::Point));
        let wide = PlotSpec::new().data("cars").x("dist").y("big").layer(Layer::new(Mark::Point));
        let mut turned = wide.clone();
        turned.theme = ThemeSpec { tick_angle: Some(60.0), ..ThemeSpec::default() };

        // Where each panel's edges end up on the page: (left, right, top, bottom).
        let decide = |arrange: Arrange, a: &PlotSpec, b: &PlotSpec| {
            let root = Figure::Page(PageSpec {
                arrange,
                cells: vec![a.clone().into(), b.clone().into()],
                theme: ThemeSpec::default(),
            });
            let mut cells = Vec::new();
            place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
            let measured: Vec<Drawn> = cells.iter()
                .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                    .draw(c.spec, &data))
                .collect();
            let mut fits = vec![Fit::free(); 2];
            align(&cells, &measured, &mut fits);
            let edges = |i: usize, fitted: bool| {
                let (c, p) = (&cells[i].rect, &measured[i].panel);
                let (x0, x1) = fits[i].panel_x.filter(|_| fitted).unwrap_or((p.x0, p.x1));
                let (y0, y1) = fits[i].panel_y.filter(|_| fitted).unwrap_or((p.y0, p.y1));
                [c.x0 + x0, c.x0 + x1, c.y0 + y0, c.y0 + y1]
            };
            ([edges(0, false), edges(1, false)], [edges(0, true), edges(1, true)])
        };

        let (alone, page) = decide(Arrange::Below, &narrow, &wide);
        assert!((alone[0][0] - alone[1][0]).abs() > 1.0, "the premise: the y labels differ in width");
        assert!((page[0][0] - page[1][0]).abs() < 1e-9, "one left edge down the column");
        assert!((page[0][1] - page[1][1]).abs() < 1e-9, "and one right edge");
        assert!(page[0][0] >= alone[0][0] && page[1][0] >= alone[1][0], "an edge only moves inward");

        let (alone, page) = decide(Arrange::Beside, &narrow, &turned);
        assert!((alone[0][3] - alone[1][3]).abs() > 1.0, "the premise: the x labels differ in height");
        assert!((page[0][3] - page[1][3]).abs() < 1e-9, "one bottom edge along the row");
        assert!((page[0][2] - page[1][2]).abs() < 1e-9, "and one top edge");
    }

    /// A y name goes where its panel went. A panel moved to run under a plot on
    /// another line keeps its name beside it, where the name stayed at the cell's
    /// edge, 450px away; panels lined up on one line keep one column of names.
    #[test]
    fn a_y_name_follows_its_panel_unless_the_panels_are_lined_up() {
        // Each cell's panel left edge and its y name's x, in the cell's own terms.
        let names = |page: &PageSpec| -> Vec<(f64, Option<f64>)> {
            let (svg, _) = render(page, &data(), 800.0, 600.0);
            let first_number = |text: &str, after: &str, until: char| -> Option<f64> {
                text.split(after).nth(1)?.split(until).next()?.parse().ok()
            };
            svg.split("<svg ").skip(2).map(|cell| {
                let clip = cell.split("<clipPath").nth(1).expect("a clipped panel");
                let panel = first_number(clip, "<rect x=\"", '"').expect("a panel edge");
                (panel, first_number(cell, "<text transform=\"rotate(-90 ", ' '))
            }).collect()
        };
        let plot = |x: &str, y: &str| {
            PlotSpec::new().data("cars").x(x).y(y).layer(Layer::new(Mark::Point))
        };
        let histogram = PlotSpec::new().data("cars").x("speed")
            .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
        let two = |arrange: Arrange, a: Figure, b: Figure| PageSpec {
            arrange, cells: vec![a, b], theme: ThemeSpec::default(),
        };

        // `(a | b) / c`, with `c` sharing `speed` with `b` alone.
        let top = two(Arrange::Beside, plot("dist", "speed").into(), plot("speed", "dist").into());
        let cells = names(&two(Arrange::Below, Figure::Page(top), histogram.clone().into()));
        let (panel, name) = cells[2];
        let name = name.expect("the histogram names its y axis");
        assert!(panel > 300.0, "the premise: the shared column moved the panel: {cells:?}");
        assert!(panel - name < 80.0, "the name sits beside its panel: {cells:?}");

        // Two stacked plots whose tick labels differ keep one column of names.
        let cells = names(&two(Arrange::Below, plot("speed", "dist").into(), histogram.into()));
        assert!((cells[0].0 - cells[1].0).abs() < 1e-9, "the panels are lined up: {cells:?}");
        assert_eq!(cells[0].1, cells[1].1, "and so are their names: {cells:?}");
    }

    /// A y name stays inside its cell when the page's scale widens the tick
    /// labels. A panel's margin is measured before the scales are shared, so a
    /// plot whose own axis is ticked 0 to 8 was handed back a margin with room for
    /// one digit, and once the shared scale brought in `10` its name was drawn that
    /// much further left, cut by the edge.
    #[test]
    fn a_y_name_stays_in_its_cell_when_the_shared_scale_has_wider_labels() {
        // Two clumps, and one density per plot, each smoother than the last. The
        // smoother it is, the further its own y axis runs.
        let mut data = HashMap::new();
        let clump = |x: f64, y: f64| (0..30).map(move |i| {
            let a = i as f64 * 2.4;
            let r = 0.35 * (i as f64 / 30.0).sqrt();
            (x + r * a.cos(), y + 1.6 * r * a.sin())
        });
        let rows: Vec<(f64, f64)> = clump(5.0, 1.5).chain(clump(6.3, 5.0)).collect();
        data.insert("t".to_string(), DataFrame::new()
            .with_float("v", rows.iter().map(|r| r.0).collect())
            .with_float("w", rows.iter().map(|r| r.1).collect()));
        let plot = |adjust: f64| -> Figure {
            let mut rings = Layer::new(Mark::Path).transform(Transform::Density);
            rings.density = Some(crate::ir::DensitySpec { adjust: Some(adjust), ..Default::default() });
            PlotSpec::new().data("t").x("v").y("w").layer(rings).into()
        };
        let two = |arrange: Arrange, a: Figure, b: Figure| PageSpec {
            arrange, cells: vec![a, b], theme: ThemeSpec::default(),
        };
        let page = two(Arrange::Below,
            Figure::Page(two(Arrange::Beside, plot(0.5), plot(1.0))),
            Figure::Page(two(Arrange::Beside, plot(2.0), plot(4.0))));
        let (svg, _) = render(&page, &data, 1000.0, 800.0);
        let names: Vec<f64> = svg.split("<text transform=\"rotate(-90 ").skip(1)
            .map(|at| at.split(' ').next().unwrap().parse().unwrap()).collect();
        assert_eq!(names.len(), 4, "the premise: every plot names its own y axis");
        assert!(names.iter().all(|&x| x >= 11.0), "a y name is cut by the edge of its cell: {names:?}");
    }

    /// Lined-up names move in with a panel a map narrows. A map takes its
    /// panel's shape from its projection, so its panel is inset in its cell, and
    /// the panels stacked with it line up on it. Their names stayed at the edge,
    /// 250 px from their panels, while the map's name sat beside its own: two
    /// stacked maps named `Lat` in two places. The column moves in to the panels,
    /// and it is still one column.
    #[test]
    fn lined_up_names_move_in_with_a_panel_a_map_narrows() {
        let mut data = data();
        data.insert("w".to_string(), DataFrame::new()
            .with_float("lon", vec![-160.0, -80.0, 0.0, 80.0, 160.0, -160.0])
            .with_float("lat", vec![-70.0, -20.0, 0.0, 20.0, 70.0, -70.0]));
        // Each cell's panel left edge and its y name's x, in the cell's own terms.
        let names = |page: &PageSpec| -> Vec<(f64, f64)> {
            let (svg, _) = render(page, &data, 800.0, 600.0);
            let first_number = |text: &str, after: &str, until: char| -> Option<f64> {
                text.split(after).nth(1)?.split(until).next()?.parse().ok()
            };
            svg.split("<svg ").skip(2).map(|cell| {
                let clip = cell.split("<clipPath").nth(1).expect("a clipped panel");
                let panel = first_number(clip, "<rect x=\"", '"').expect("a panel edge");
                let name = first_number(cell, "<text transform=\"rotate(-90 ", ' ')
                    .expect("a y name");
                (panel, name)
            }).collect()
        };
        let map_of = |preserve: crate::ir::Preserve| {
            PlotSpec::new().data("w").x("lon").y("lat").y_label("Latitude")
                .coord(crate::ir::CoordSpace::Map(crate::ir::MapView { preserve }))
                .layer(Layer::new(Mark::Path))
        };
        let below = |a: Figure, b: Figure| PageSpec {
            arrange: Arrange::Below, cells: vec![a, b], theme: ThemeSpec::default(),
        };
        let beside_its_panel = |cells: &[(f64, f64)]| {
            cells.iter().all(|&(panel, name)| panel - name < 80.0)
        };

        let cells = names(&below(map_of(crate::ir::Preserve::Area).into(),
                                 map_of(crate::ir::Preserve::Angle).into()));
        assert!(cells[0].0 > 150.0, "the premise: a map's panel is inset: {cells:?}");
        assert!(beside_its_panel(&cells), "each name sits beside its panel: {cells:?}");
        assert!((cells[0].1 - cells[1].1).abs() < 1e-9, "in one column: {cells:?}");

        // A plot with no inset of its own, stacked on a map, joins the column.
        let scatter = PlotSpec::new().data("cars").x("speed").y("dist")
            .layer(Layer::new(Mark::Point));
        let cells = names(&below(scatter.into(), map_of(crate::ir::Preserve::Angle).into()));
        assert!(beside_its_panel(&cells), "each name sits beside its panel: {cells:?}");
        assert!((cells[0].1 - cells[1].1).abs() < 1e-9, "in one column: {cells:?}");
    }

    /// **An axis a plot gives up costs it no margin, under a shared extent too.**
    /// In `hist / (a | b)`, `b` shares its `y` with `a`, which draws it, and its `x`
    /// with the histogram above. The shared `x` pinned `b`'s panel to where it sat
    /// when measured alone, y margin included, so a blank strip stood where the
    /// axis it gave up would have been. It now sits where the pair alone puts it.
    #[test]
    fn a_plot_that_gives_up_its_y_axis_keeps_no_margin_under_a_shared_x() {
        let panels = |page: &PageSpec| -> Vec<f64> {
            let (svg, _) = render(page, &data(), 800.0, 600.0);
            svg.split("<svg ").skip(2).map(|cell| {
                let clip = cell.split("<clipPath").nth(1).expect("a clipped panel");
                clip.split("<rect x=\"").nth(1).and_then(|r| r.split('"').next())
                    .and_then(|v| v.parse().ok()).expect("a panel edge")
            }).collect()
        };
        let plot = |x: &str, y: &str| {
            PlotSpec::new().data("cars").x(x).y(y).layer(Layer::new(Mark::Point))
        };
        let histogram = PlotSpec::new().data("cars").x("speed")
            .layer(Layer::new(Mark::Bar).transform(Transform::Bin));
        let two = |arrange: Arrange, a: Figure, b: Figure| PageSpec {
            arrange, cells: vec![a, b], theme: ThemeSpec::default(),
        };
        let pair = two(Arrange::Beside, plot("dist", "big").into(), plot("speed", "big").into());
        let alone = panels(&pair);
        let nested = panels(&two(Arrange::Below, histogram.into(), Figure::Page(pair)));
        assert!(alone[1] < alone[0], "the premise: the right plot draws no y axis: {alone:?}");
        assert!((nested[2] - alone[1]).abs() < 1e-9,
            "the right plot sits where it does alone: {nested:?} against {alone:?}");
    }

    /// A page shares an axis by writing its range into each plot as a domain,
    /// margins and all, and a bin is not cut on that: a histogram stacked over a
    /// scatter keeps the bins it has alone (Law 6). Cut on the shared range, its
    /// first bar started in the margin, at the panel's left edge.
    #[test]
    fn a_shared_axis_does_not_recut_a_histogram() {
        let df = DataFrame::new()
            .with_float("v", (1..=20).map(|i| i as f64).collect())
            .with_float("w", (1..=20).map(|i| (i * 7 % 11) as f64).collect());
        let data = HashMap::from([("t".to_string(), df)]);
        let hist = PlotSpec::new().data("t").x("v")
            .layer(Layer::new(Mark::Bar).transform(crate::ir::Transform::Bin));
        let scatter = PlotSpec::new().data("t").x("v").y("w").layer(Layer::new(Mark::Point));
        let page = PageSpec {
            arrange: Arrange::Below, cells: vec![hist.into(), scatter.into()], theme: ThemeSpec::default(),
        };
        let (svg, _) = render(&page, &data, 800.0, 600.0);
        let cell = svg.split("<svg ").nth(2).expect("the histogram's cell");
        let num = |s: &str, key: &str| s.split(key).nth(1)?.split('"').next()?.parse::<f64>().ok();
        let panel_left = cell.split("<clipPath").nth(1).and_then(|c| num(c, " x=\"")).unwrap();
        let first_bar = cell.lines()
            .filter(|l| l.contains("<rect") && l.contains("fill=\"#4e79a7\""))
            .filter_map(|l| num(l, " x=\""))
            .fold(f64::INFINITY, f64::min);
        assert!(first_bar > panel_left + 1.0,
            "the first bin starts at the data, not the page's margin: bar {first_bar}, panel {panel_left}");
    }

    /// **A shared axis selects no rows** (found 2026-11-03). Two histograms side by
    /// side share `x`, and each reports its range from its bin centers, which lie
    /// inside its rows; the page wrote that range into both as a domain, and the row
    /// filter cut on it, so `bar * bin + x(life)` beside itself counted 140 of 142
    /// countries. Only the ends the author states select rows
    /// (`legality::limit_cut_except`), so each plot's labels add up to every row.
    #[test]
    fn a_shared_axis_drops_no_rows_from_a_histogram() {
        let vs: Vec<f64> = vec![39.6, 42.1, 42.4, 44.0, 47.5, 51.0, 55.2, 60.3, 64.8,
                                70.1, 72.4, 74.9, 76.0, 78.3, 79.9, 81.2, 82.6];
        let df = DataFrame::new().with_float("v", vs);
        let n = df.len();
        let data = HashMap::from([("t".to_string(), df.clone())]);
        let hist = || PlotSpec::new().data("t").x("v")
            .layer(Layer::new(Mark::Bar).transform(crate::ir::Transform::Bin));
        for arrange in [Arrange::Beside, Arrange::Below] {
            let root = Figure::Page(PageSpec {
                arrange, cells: vec![hist().into(), hist().into()], theme: ThemeSpec::default(),
            });
            let mut cells = Vec::new();
            place(&root, Layout { x0: 0.0, y0: 0.0, x1: 900.0, y1: 700.0 }, &mut cells, None);
            let measured: Vec<Drawn> = cells.iter()
                .map(|c| SvgRenderer::for_theme(&c.spec.theme.resolved(), c.rect.w(), c.rect.h())
                    .draw(c.spec, &data))
                .collect();
            let groups = groups(&measured, &Channel::X);
            assert_eq!(groups, vec![vec![0, 1]], "{arrange:?}: one column, one axis");
            let mut fits = vec![Fit::free(); 2];
            let mut specs: Vec<PlotSpec> = cells.iter().map(|c| c.spec.clone()).collect();
            share_scale(&groups[0], &measured, &Channel::X, &mut fits, &mut specs, &mut Vec::new());
            share_axis(&groups[0], &cells, &measured, &Channel::X, &mut fits);
            for (spec, fit) in specs.iter().zip(&fits) {
                let layer = &spec.layers[0];
                let by_domain = crate::legality::limit_cut(spec, layer, &df);
                assert!(by_domain.keep.iter().any(|k| !k),
                    "{arrange:?}: the premise, the page's range is inside the rows: {:?}",
                    spec.x.as_ref().and_then(|d| d.limits));
                let by_author = crate::legality::limit_cut_except(
                    spec, layer, &df, fit.shared_domain_x, fit.shared_domain_y);
                assert_eq!(by_author.keep.iter().filter(|k| **k).count(), n,
                    "{arrange:?}: an end the page wrote selects no rows");
            }
        }
        // And the renderer asks the right question: drawn in a page, each histogram's
        // bars stand in the same proportions as drawn alone. Heights over the tallest
        // do not depend on the y scale, and a lost row changes them.
        let shape = |svg: &str| -> Vec<f64> {
            let num = |s: &str, key: &str| s.split(key).nth(1)?.split('"').next()?.parse::<f64>().ok();
            let hs: Vec<f64> = svg.lines()
                .filter(|l| l.contains("<rect") && l.contains("fill=\"#4e79a7\""))
                .filter_map(|l| num(l, " height=\"")).collect();
            let top = hs.iter().cloned().fold(0.0, f64::max);
            hs.iter().map(|h| (h / top * 1000.0).round() / 1000.0).collect()
        };
        let alone = shape(&SvgRenderer::for_theme(&ThemeSpec::default().resolved(), 450.0, 700.0)
            .draw(&hist(), &data).svg);
        assert!(!alone.is_empty(), "the premise: the histogram draws its bars");
        let page = PageSpec { arrange: Arrange::Beside, cells: vec![hist().into(), hist().into()],
                              theme: ThemeSpec::default() };
        let (svg, _) = render(&page, &data, 900.0, 700.0);
        for cell in svg.split("<svg ").skip(2) {
            assert_eq!(shape(cell), alone, "beside a twin, the bars are the ones drawn alone");
        }
    }

    /// A shared column gives its plots one extent only where each measured panel
    /// is the extent a fit hands back. Two folded facets stacked on one column
    /// measured their panels as ending in the first column, and each was squeezed
    /// into one column's width; two facets freed on `x` still line up on it.
    #[test]
    fn a_shared_column_leaves_a_folded_facet_its_own_width() {
        let df = DataFrame::new()
            .with_float("speed", vec![4.0, 7.0, 8.0, 12.0, 15.0, 18.0])
            .with_float("dist", vec![2.0, 4.0, 16.0, 24.0, 36.0, 56.0])
            .with_float("big", vec![0.0012, 0.0031, 0.0054, 0.0087, 0.0102, 0.0140])
            .with_str("g", ["a", "b", "c", "a", "b", "c"].iter().map(|s| s.to_string()).collect());
        let data = HashMap::from([("cars".to_string(), df)]);
        let faceted = |y: &str, facet: FacetSpec| {
            let mut spec = PlotSpec::new().data("cars").x("speed").y(y).layer(Layer::new(Mark::Point));
            spec.facet = Some(facet);
            spec
        };
        // Each cell's rightmost panel edge, in the cell's own terms.
        let right_edges = |page: PageSpec| -> Vec<f64> {
            let (svg, _) = render(&page, &data, 800.0, 600.0);
            svg.split("<svg ").skip(2).map(|cell| {
                cell.split("<clipPath").skip(1).filter_map(|c| {
                    let num = |key: &str| c.split(key).nth(1)?.split('"').next()?.parse::<f64>().ok();
                    Some(num(" x=\"")? + num(" width=\"")?)
                }).fold(f64::NEG_INFINITY, f64::max)
            }).collect()
        };
        let stack = |a: PlotSpec, b: PlotSpec| PageSpec {
            arrange: Arrange::Below, cells: vec![a.into(), b.into()], theme: ThemeSpec::default(),
        };

        let folded = FacetSpec { col: Some("g".into()), wrap: Some(2), ..Default::default() };
        let edges = right_edges(stack(faceted("dist", folded.clone()), faceted("speed", folded)));
        assert!(edges.iter().all(|&e| e > 600.0), "each folded facet keeps its width: {edges:?}");

        let mut free_x = faceted("dist", FacetSpec { col: Some("g".into()), ..Default::default() });
        free_x.x = Some(crate::ir::ChannelDef { free: true, ..crate::ir::ChannelDef::field("speed") });
        // Tick labels of another width, so the two only line up if the page does it.
        let mut other = free_x.clone();
        other.y = Some(crate::ir::ChannelDef::field("big"));
        let (svg, _) = render(&stack(free_x, other), &data, 800.0, 600.0);
        let lefts: Vec<&str> = svg.split("<svg ").skip(2)
            .filter_map(|cell| cell.split("<clipPath").nth(1)?.split(" x=\"").nth(1)?.split('"').next())
            .collect();
        assert_eq!(lefts.len(), 2);
        assert_eq!(lefts[0], lefts[1], "two facets freed on x still line up on it");
    }

    /// A page is one document, and each cell is a viewport inside it.
    #[test]
    fn the_cells_are_nested_viewports_at_their_own_corners() {
        let (svg, _) = render(&marginal(), &data(), 800.0, 600.0);
        assert_eq!(svg.matches("<svg").count(), 4, "the page, and one per cell");
        assert!(svg.contains(r#"<svg x="0.00" y="0.00""#), "the first cell is at the origin");
        assert!(svg.ends_with("</svg>\n"));
    }


    /// Each plot's panel area on the page, as the page arranged the plots.
    fn panels(page: &PageSpec, data: &HashMap<String, DataFrame>) -> Vec<Layout> {
        let root = Figure::Page(page.clone());
        let (cells, measured) = arranged(&root, 800.0, 600.0, data);
        cells
            .iter()
            .zip(&measured)
            .map(|(c, d)| Layout {
                x0: c.rect.x0 + d.panel.x0,
                x1: c.rect.x0 + d.panel.x1,
                y0: c.rect.y0 + d.panel.y0,
                y1: c.rect.y0 + d.panel.y1,
            })
            .collect()
    }

    /// The same, with every cell given the same share of the page, as before
    /// panels were evened out: the premise each test below measures against.
    fn panels_in_even_cells(page: &PageSpec, data: &HashMap<String, DataFrame>) -> Vec<Layout> {
        let root = Figure::Page(page.clone());
        let mut cells = Vec::new();
        place(&root, Layout { x0: 0.0, y0: 0.0, x1: 800.0, y1: 600.0 }, &mut cells, None);
        let measured = measure(&cells, data);
        cells.iter().zip(&measured).map(|(c, d)| Layout {
            x0: c.rect.x0 + d.panel.x0, x1: c.rect.x0 + d.panel.x1,
            y0: c.rect.y0 + d.panel.y0, y1: c.rect.y0 + d.panel.y1,
        }).collect()
    }

    fn row(cells: Vec<Figure>) -> PageSpec {
        PageSpec { arrange: Arrange::Beside, cells, theme: ThemeSpec::default() }
    }

    fn column(cells: Vec<Figure>) -> PageSpec {
        PageSpec { arrange: Arrange::Below, cells, theme: ThemeSpec::default() }
    }

    /// **Panels, not cells, come out the same size** (2026-11-14). The plot that
    /// gives its y axis to its neighbor used to spend that room on a wider panel.
    #[test]
    fn the_same_plot_twice_draws_two_panels_of_one_size() {
        let data = data();
        let page = row(vec![scatter().into(), scatter().into()]);
        let even = panels_in_even_cells(&page, &data);
        assert!(even[1].w() - even[0].w() > 10.0,
                "the premise: in even cells the plot without a y axis is wider: {} and {}",
                even[0].w(), even[1].w());
        let p = panels(&page, &data);
        assert!((p[0].w() - p[1].w()).abs() <= 1.0, "side by side: {} and {}", p[0].w(), p[1].w());
        assert!((p[1].x0 - p[0].x1 - CELL_GAP).abs() < 30.0,
                "and the second panel starts just past the gap, with no axis between");

        let page = column(vec![scatter().into(), scatter().into()]);
        let even = panels_in_even_cells(&page, &data);
        assert!(even[0].h() - even[1].h() > 10.0,
                "the premise: in even cells the plot without an x axis is taller");
        let p = panels(&page, &data);
        assert!((p[0].h() - p[1].h()).abs() <= 1.0, "stacked: {} and {}", p[0].h(), p[1].h());
    }

    /// A legend takes its room beside the panel, not out of it: wherever each
    /// plot keeps its legend, the panels match.
    #[test]
    fn a_legend_takes_its_room_beside_the_panel_not_from_it() {
        let cars = DataFrame::new()
            .with_float("speed", vec![4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0])
            .with_float("dist", vec![2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0])
            .with_str("kind", ["small", "small", "medium", "medium", "large", "large", "large", "large"]
                .iter().map(|s| s.to_string()).collect());
        let data = HashMap::from([("cars".to_string(), cars)]);
        let keyed = |side: &str| {
            let mut spec = PlotSpec::new().data("cars").x("speed").y("dist")
                .layer(Layer::new(Mark::Point).encode(Channel::Color, "kind"));
            spec.theme.legend = Some(side.to_string());
            spec
        };

        let p = panels(&row(vec![keyed("left").into(), keyed("right").into()]), &data);
        assert!((p[0].w() - p[1].w()).abs() <= 1.0, "left and right: {} and {}", p[0].w(), p[1].w());
        let p = panels(&row(vec![scatter().into(), keyed("right").into()]), &data);
        assert!((p[0].w() - p[1].w()).abs() <= 1.0,
                "a plot with no legend beside one with a legend: {} and {}", p[0].w(), p[1].w());
        let p = panels(&column(vec![keyed("top").into(), keyed("bottom").into()]), &data);
        assert!((p[0].h() - p[1].h()).abs() <= 1.0, "top and bottom: {} and {}", p[0].h(), p[1].h());
    }

    /// A nested page lines up its panels with its neighbors': in `a | (b / c)`
    /// the three panels are one width, and the stacked two one height.
    #[test]
    fn a_nested_page_evens_its_panels_with_its_neighbors() {
        let data = data();
        let page = row(vec![
            scatter().into(),
            Figure::Page(column(vec![scatter().into(), scatter().into()])),
        ]);
        let p = panels(&page, &data);
        assert!((p[0].w() - p[1].w()).abs() <= 1.0 && (p[1].w() - p[2].w()).abs() <= 1.0,
                "one width: {} {} {}", p[0].w(), p[1].w(), p[2].w());
        assert!((p[1].h() - p[2].h()).abs() <= 1.0, "one height: {} {}", p[1].h(), p[2].h());

        let page = column(vec![
            Figure::Page(row(vec![scatter().into(), scatter().into()])),
            scatter().into(),
        ]);
        let p = panels(&page, &data);
        assert!((p[0].w() - p[1].w()).abs() <= 1.0, "the top row: {} {}", p[0].w(), p[1].w());
        assert!((p[0].h() - p[2].h()).abs() <= 1.0, "the two rows: {} {}", p[0].h(), p[2].h());
    }

    /// A stated size is still the cell's, so a marginal plot stays as narrow as it
    /// asked; only the plots that asked for nothing are evened out.
    #[test]
    fn a_stated_size_still_holds_when_panels_are_evened() {
        let data = data();
        let root = Figure::Page(marginal());
        let (cells, _) = arranged(&root, 800.0, 600.0, &data);
        assert!((cells[0].rect.h() - 120.0).abs() < 1e-9, "the top marginal asked for 120px");
        assert!((cells[2].rect.w() - 120.0).abs() < 1e-9, "the right marginal asked for 120px");
    }

    /// A plot that sets its panel's shape itself is centered in its cell, so the
    /// room around it is not something to even out, and its page splits evenly.
    #[test]
    fn a_stated_ratio_keeps_the_even_split() {
        let data = data();
        let mut square = scatter();
        square.theme.ratio = Some(1.0.into());
        let page = row(vec![square.into(), scatter().into()]);
        let root = Figure::Page(page);
        let (cells, _) = arranged(&root, 800.0, 600.0, &data);
        assert!((cells[0].rect.w() - cells[1].rect.w()).abs() < 1e-9,
                "even cells: {} and {}", cells[0].rect.w(), cells[1].rect.w());
    }

    /// **Each panel names the cell that drew it, in the order the page reads its
    /// plots** (ruled 2026-12-14): `Figure::plots`, depth first, which is the order
    /// a page walks the sentence in. `(a | b) / c` read breadth first would be
    /// `c, a, b`, so the nesting is what this checks. Every panel of a faceted cell
    /// names that cell, and a file written to disk names none.
    #[test]
    fn each_panel_names_its_cell_in_the_order_the_page_reads_its_plots() {
        let df = DataFrame::new()
            .with_float("u", vec![1.0, 2.0, 3.0, 4.0])
            .with_float("v", vec![1.0, 2.0, 3.0, 4.0])
            .with_float("w", vec![1.0, 2.0, 3.0, 4.0])
            .with_float("y", vec![4.0, 3.0, 2.0, 1.0])
            .with_str("f", ["p", "p", "q", "q"].map(String::from).to_vec());
        let data: HashMap<String, DataFrame> = [("t".to_string(), df)].into();
        let plot = |x: &str| PlotSpec::new().data("t").x(x).y("y").layer(Layer::new(Mark::Point))
            .card(&["f"]);
        let page = PageSpec {
            arrange: Arrange::Below,
            cells: vec![
                Figure::Page(PageSpec {
                    arrange: Arrange::Beside,
                    cells: vec![plot("u").into(), plot("v").facet_col("f").into()],
                    theme: ThemeSpec::default(),
                }),
                plot("w").into(),
            ],
            theme: ThemeSpec::default(),
        };
        let root = Figure::Page(page.clone());
        let order: Vec<&str> = root.plots().iter().map(|p| p.x.as_ref().unwrap().field.as_str()).collect();
        assert_eq!(order, ["u", "v", "w"]);

        let (svg, _) = render_for(&page, &data, 800.0, 600.0, true);
        let frames: Vec<(String, String)> = svg.lines()
            .filter(|l| l.contains("data-gog-panel="))
            .map(|l| {
                let attr = |k: &str| l.split(&format!("{k}=\"")).nth(1)
                    .and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                (attr("data-x-field"), attr("data-gog-cell"))
            })
            .collect();
        assert_eq!(frames, [("u", "0"), ("v", "1"), ("v", "1"), ("w", "2")]
            .map(|(f, c)| (f.to_string(), c.to_string())), "{frames:?}");

        let (saved, _) = render(&page, &data, 800.0, 600.0);
        assert!(!saved.contains("data-gog-cell"), "a file names no cell");
        // A plot drawn alone is no cell of anything.
        let alone = crate::plot::render_figure_for(&Figure::Plot(Box::new(plot("u"))), &data,
                                                   crate::plot::Output { pointer: true })
            .expect("draws").svg;
        assert!(alone.contains("data-gog-panel=") && !alone.contains("data-gog-cell"), "{alone}");
    }
}
