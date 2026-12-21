// interactive.js — the engine in the page, and the mouse wired to the camera
//
// `render.js` is the bridge for a *process*: it spawns `gog-cli` and reads an
// SVG off stdout. This is the bridge for a *page*, where there is no process to
// spawn. It loads the same engine compiled to WebAssembly and calls it directly,
// which is what makes a 3-D plot turnable — dragging is the same spec re-rendered
// with two numbers changed, and at 60 frames a second a process launch per frame
// is not available while a function call is.
//
// No policy lives here either, for the same reason it does not live in
// `render.js`. Which plots are legal, what a missing value costs a row, how a
// cube projects — all of it is `gog-core`'s, reached through `gog-wasm`. What
// this file owns is exactly three things a browser has and Rust does not: when
// to redraw, what a mouse movement means in degrees, and the clock.
//
// The clock is the part worth reading. `play` swaps its frames with SMIL
// `<animate>` elements *inside* the SVG, and replacing that SVG restarts the
// SMIL timeline — so a naive redraw snaps an animation back to its first frame
// on every mouse movement, which measured as 3.00s becoming 0.00s. Reading
// `getCurrentTime()` off the outgoing element and writing it to the incoming one
// is the whole fix, and it is why a plot can be turned *while it plays*.

/** The engine's own defaults, mirrored from `ir.rs`. A spec that never named an
 *  angle is opening at these, so a drag has to start from them or the picture
 *  would jump on the first movement. */
import {
  attachView,
  addViewControls,
  addTransport,
  BUTTON_STYLE,
  controlBar,
  eachPlot,
  escapeText,
  formatFor,
  fromScale,
  hoverLabel,
  attachReadout,
  makeTip,
  momentOf,
  nearestRow,
  rowsTouched,
  panelHolds,
  placeBar,
  placeOn,
  pointInPanel,
  readPanels,
  rowHtml,
  mountReadout,
  writeValue,
  mountView,
} from "./view.js";

export const DEFAULT_TURN = 30;
export const DEFAULT_TILT = 25;

/**
 * Which build of this module a page is running.
 *
 * Stamped onto every plot it mounts, as `data-gog-build`. A page loads this file
 * by URL and browsers cache modules hard, so "is the reader seeing the fix?" has
 * been unanswerable from outside the browser — three separate defects this week
 * were reported against pages running an older copy, and each one cost a round
 * of guessing before anyone could rule it out. One attribute settles it.
 *
 * Bump it whenever the interaction behaves differently, not on every edit, and
 * always in a release whose `interactive.js` or `view.js` differs in bytes from
 * the last release's: a stamp that stays while the page code moved names two
 * page codes with one date.
 */
export { attachView, mountView, mountReadout, nearestRow, placeOn, writeValue } from "./view.js";

export const BUILD = "2026-12-20";

/**
 * Engines already started on this page, shared by every copy of this module.
 *
 * **On `globalThis`, not in this module**, because a notebook does not load this
 * module once. A notebook, a viewer pane and a saved page inline the module's
 * source into every plot's block (a `data:` import is refused by their content
 * policy), so each block is a separate module with its own variables. A map
 * here dedupes only where the module is loaded by URL, as in the book; in
 * JupyterLab with three or four notebooks open, every block started its own
 * engine and Chrome refused the rest ("Cannot allocate Wasm memory for new
 * instance"), leaving them still pictures. The engine keeps nothing between
 * calls (`renderSpec`), so one instance serves every block.
 *
 * Keyed by where the engine came from: an absolute URL, or the base64 text a
 * block carries. Instances are stored, not handles, so each copy of the module
 * wraps the exports itself. A load still pending is shared; one that fails is
 * dropped, so a later block or a re-run tries again rather than inheriting the
 * failure. Raw bytes, which older blocks pass, keep a slot in this module only.
 */
const REGISTRY = Symbol.for("gog.engines.v1");

function registry() {
  const g = globalThis;
  if (!g[REGISTRY]) g[REGISTRY] = { byUrl: new Map(), byText: new Map() };
  return g[REGISTRY];
}

const LOCAL = new Map();

/** The absolute form of a URL, so two blocks naming one file by two relative
 *  paths share it. Outside a page (tests) the text itself. */
function absolute(url) {
  try {
    return new URL(url, globalThis.document?.baseURI).href;
  } catch (_) {
    return url;
  }
}

/** Load once per source, and hand every later caller the same engine. */
export function engineFor(source) {
  let map;
  let key;
  if (typeof source === "string") {
    map = registry().byUrl;
    key = absolute(source);
  } else if (source && typeof source.base64 === "string") {
    map = registry().byText;
    key = source.base64;
  } else {
    map = LOCAL;
    key = "bytes";
  }
  let pending = map.get(key);
  if (!pending) {
    pending = instantiate(source);
    map.set(key, pending);
    pending.catch(() => {
      if (map.get(key) === pending) map.delete(key);
    });
  }
  return pending.then(handleOf);
}

const STATUS_OK = 0;
const STATUS_BAD_JSON = 1;
const STATUS_REFUSED = 2;

/** Base64 text to bytes, decoded only when no engine on the page has it. */
function decode(text) {
  const raw = atob(text);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/** Start one WebAssembly instance from a URL, `{ base64 }`, or bytes. */
async function instantiate(source) {
  const bytes =
    typeof source === "string"
      ? await (await fetch(source)).arrayBuffer()
      : source && typeof source.base64 === "string"
        ? decode(source.base64)
        : source;
  // `instantiate` on the bytes rather than `instantiateStreaming` on the
  // response: streaming requires the server to send `application/wasm`, and the
  // static hosts this has to work on — a notebook's file://, RStudio's Viewer
  // pane, a plain directory of HTML — cannot all be relied on to.
  const { instance } = await WebAssembly.instantiate(bytes, {});
  return instance;
}

/** What this copy of the module calls the engine through. */
function handleOf(instance) {
  const { alloc, dealloc, gog_render, gog_notes, memory } = instance.exports;
  return { alloc, dealloc, gog_render, gog_notes, memory };
}

/**
 * Load the WebAssembly engine, unshared.
 *
 * @param {string|BufferSource|{base64: string}} source A URL to fetch `gog.wasm`
 *   from, its bytes, or its bytes as base64 text. Bytes are what a notebook
 *   uses, where the page must survive being emailed and cannot rely on a file
 *   sitting beside it; base64 is how a block carries them, decoded only here.
 * @returns {Promise<object>} an engine handle for {@link renderSpec}.
 */
export async function loadEngine(source) {
  return handleOf(await instantiate(source));
}

/**
 * Render one spec.
 *
 * @param {object} engine from {@link loadEngine}
 * @param {object} request the `{spec, data}` wire object, the same shape the
 *   CLI reads on stdin
 * @returns {{svg: string|null, error: string|null, notes: string[]}}
 *   `svg` is null when the plot was refused, and `error` carries the engine's
 *   diagnostics — refused means nothing is drawn, never a broken picture.
 */
export function renderSpec(engine, request) {
  const { alloc, dealloc, gog_render, gog_notes, memory } = engine;

  const input = new TextEncoder().encode(JSON.stringify(request));
  const inPtr = alloc(input.length);
  new Uint8Array(memory.buffer, inPtr, input.length).set(input);

  const lenPtr = alloc(4);
  const statusPtr = alloc(4);
  // `gog_render` consumes `inPtr`; freeing it here would be a double free.
  const outPtr = gog_render(inPtr, input.length, lenPtr, statusPtr);

  // Read the out-parameters before anything else can grow linear memory, which
  // would detach every view built on the old buffer.
  const len = new Uint32Array(memory.buffer, lenPtr, 1)[0];
  const status = new Int32Array(memory.buffer, statusPtr, 1)[0];
  const text = new TextDecoder().decode(new Uint8Array(memory.buffer, outPtr, len));

  let notes = [];
  if (status === STATUS_OK) {
    const nLenPtr = alloc(4);
    const nPtr = gog_notes(nLenPtr);
    const nLen = new Uint32Array(memory.buffer, nLenPtr, 1)[0];
    const noteText = new TextDecoder().decode(new Uint8Array(memory.buffer, nPtr, nLen));
    if (noteText) notes = noteText.split("\n");
    dealloc(nPtr, nLen);
    dealloc(nLenPtr, 4);
  }

  // Every frame allocates its request and its SVG — roughly 240 KB for a plot
  // of any size. Dragging for a minute at 60 fps is most of a gigabyte if these
  // are not returned, and it surfaces as jank that reads exactly like a slow DOM.
  dealloc(outPtr, len);
  dealloc(lenPtr, 4);
  dealloc(statusPtr, 4);

  if (status === STATUS_OK) return { svg: text, error: null, notes };
  if (status === STATUS_BAD_JSON) return { svg: null, error: text, notes: [] };
  if (status === STATUS_REFUSED) return { svg: null, error: text, notes: [] };
  return { svg: null, error: `gog: unknown engine status ${status}`, notes: [] };
}

/** Does this **plot** carry a turnable view — the cube's, or the globe's?
 * The leaf question, asked per cell. The two spaces share their view words
 * (`turn`, `tilt`) and their gesture: a drag pins the thing drawn to the
 * pointer, whichever of the two it is. */
// A plot drawn in `polar()`, where one axis bends into an angle.
function plotIsPolar(spec) {
  return !!(spec?.coord && typeof spec.coord === "object" && spec.coord.polar);
}

// A plot with a `flow` layer, whose brush moves by a click on a slot. That
// click works on a ring as well as on the plane, so a flow in `polar()` takes
// it where a polar plot of any other kind takes no gesture at all.
function plotIsFlow(spec) {
  return (spec?.layers ?? []).some((l) => (l.transforms ?? []).includes("flow"));
}

// A plot where a drag selects: straight axes, or a flow's click. Not a cube or a
// globe (the drag turns them) and not a polar plot other than a flow (its axes
// bend). A bare `brush` on any other plot joins the page's selection rather than
// declaring axes a drag could bound.
function takesDrag(spec) {
  return !plotIsSpatial(spec) && (!plotIsPolar(spec) || plotIsFlow(spec));
}

function plotIsSpatial(spec) {
  if (spec?.coord && typeof spec.coord === "object" && (spec.coord.space || spec.coord.globe)) return true;
  // A network's cube is written `space()`, so the line above covers it;
  // `network()` is flat and has nothing to drag.
  // A `z` binding puts a plot in the cube without naming `space()`, so the
  // coordinate can still read "flat" on a plot that projects. `space_of` makes
  // the same judgment in the engine; this is its browser-side twin, and it is
  // why the check is not simply `coord.space`.
  const layers = spec?.layers ?? [];
  return layers.some((l) => l?.encodings && "z" in l.encodings) || spec?.z != null;
}

/**
 * Does this figure draw in the cube? Only an angle can be dragged.
 *
 * **Asked of every plot in the figure, because a page has no coordinate of its
 * own.** A composition keeps each cell's space on the cell, so looking only at
 * the top level said "flat" for a page of cubes: the drag was never attached,
 * and a reader who composed two turnable plots got a pair that would not turn.
 * Silently, since the picture is correct and only the gesture is missing.
 *
 * [`hasBrush`] three definitions down had recursed all along, which is what made
 * this hard to see: the same file answered the same shape of question two ways.
 * The engine's own `spec_is_spatial` recursed too, so a page still loaded the
 * WebAssembly it then had no use for.
 */
export function isSpatial(spec) {
  return eachPlot(spec).some(plotIsSpatial);
}

/**
 * Render a request and swap the result into the container, keeping the clock.
 *
 * Every interaction in this file is the same loop — change one field of the
 * spec, render, replace the picture — so this is where that loop lives. It was
 * extracted from `attachDrag` when a second caller arrived, rather than copied
 * into it, because the subtle part is not the swap: it is the two lines around
 * it. A `play` plot runs on SMIL's timeline, a fresh element starts that
 * timeline at zero, and without carrying the clock across the swap a drag would
 * restart the animation on every mouse move. One copy of that, or the second
 * caller silently loses it.
 *
 * @returns {{ok: boolean, notes: string[]}} `ok: false` means the engine refused
 *   and the container now holds the message; there is nothing to interact with.
 */
export function redraw(engine, container, req, options = {}) {
  const { keep = false } = options;
  const { svg, error, notes } = renderSpec(engine, req);

  if (error !== null) {
    // A refusal on the **first** draw is the engine's to explain: there is no
    // picture yet, so showing the message beats leaving an empty box.
    //
    // Mid-gesture it is the opposite, and getting this wrong is what made the
    // first build of the brush unusable. Replacing the SVG with a message
    // destroys the panels the next pointer event would be measured against, so
    // one refused frame killed the plot for the rest of the page — and a plain
    // click refused, because a zero-width drag is a range that does not run
    // upward. Keep the last good picture and hand the caller the message.
    if (!keep) container.textContent = error;
    return { ok: false, notes: [], error };
  }

  // **A redraw must carry the clock's state as well as its reading**, and the
  // two are separate facts. Found by a reader: stop a played plot on one frame,
  // then draw a selection on it. The frame came across correctly and then ran on,
  // because a freshly inserted SVG starts its own timeline, and the transport's
  // button was left claiming the plot was stopped while it played. Carrying the
  // time and not the pause is what made that look like two bugs.
  const outgoing = container.querySelector("svg");
  let clock = null;
  let stopped = false;
  if (outgoing && typeof outgoing.getCurrentTime === "function") {
    try {
      clock = outgoing.getCurrentTime();
    } catch {
      clock = null;
    }
    // Asked separately, so a browser that refuses one still answers the other. A
    // shared `try` would have thrown the reading away to learn nothing about the
    // state, which is the worse of the two failures.
    try {
      stopped = outgoing.animationsPaused?.() ?? false;
    } catch {
      stopped = false;
    }
  }

  container.innerHTML = svg;

  const incoming = container.querySelector("svg");

  // **The engine draws a fixed canvas and knows nothing about the column it
  // lands in**, so the picture has to be told to fit — the same thing every
  // binding does to the *static* SVG before writing it into the page. This is
  // that instruction applied to the redrawn one, and without it a redraw
  // silently undoes it: the element the engine hands back carries no style, so
  // it keeps its drawn width in a column narrower than that. A flat plot is
  // never redrawn and shrinks; a cube beside it on the same page did not, which
  // is how one page showed two behaviors. Measured at a 1000px window, the plot
  // ran 272px past its column.
  //
  // It belongs here and not in three other places. A stylesheet would fix the
  // book and miss a notebook and a saved page, which is exactly why the inline
  // style exists. The engine cannot carry it either: fitting a column is one
  // host's concern and would be meaningless in a `.svg` written to disk, so
  // Law 9 keeps it out of the IR. That leaves the browser-side swap, which is
  // where the style is lost and the only place that sees every host.
  if (incoming) {
    incoming.style.maxWidth = "100%";
    incoming.style.height = "auto";
  }

  if (clock !== null && incoming && typeof incoming.setCurrentTime === "function") {
    try {
      // Stop it before seeking, so the moment being restored cannot be stepped
      // past by the timeline that started when the element was inserted.
      if (stopped) incoming.pauseAnimations?.();
      incoming.setCurrentTime(clock);
    } catch {
      /* a static plot has no timeline; nothing to restore */
    }
  }

  return { ok: true, notes, error: null };
}

/**
 * Where two pixels fall on an axis, in the column's own units — or, on a column
 * of categories, which slots they cover.
 *
 * Pure arithmetic over what the engine already stated, which is the whole point:
 * no scale knowledge lives here, so a log axis and a calendar axis need no cases.
 *
 * **The two ends are sorted by fraction, never by pixel**, and that is the one
 * subtlety. The y axis runs *down* the screen and *up* the data, so it arrives
 * with its ends swapped (`lo` is the bottom edge). Sorting pixels first looked
 * right and inverted every vertical selection: the smaller pixel is the larger
 * value, so the range came out backwards and the engine refused it — correctly,
 * since a range that does not run upward selects nothing. Dragging on y did
 * nothing at all, and so did the rectangle, because one bad bound refuses the
 * whole plot.
 *
 * Exported because it is the only part of the gesture that can be wrong in a way
 * a test can see. Everything else needs a pointer and a DOM.
 */
export function boundOn(axis, a, b) {
  const frac = (v) => (v - axis.lo) / (axis.hi - axis.lo || 1);
  const [f0, f1] = [frac(a), frac(b)].sort((m, n) => m - n);
  // A fraction of the panel, read back as the number the axis says it spans.
  // Both readings below start here, because both kinds of axis are drawn from
  // the same two numbers: a category sits at a whole one of them, a measurement
  // anywhere between them.
  const value = (f) => axis.from + f * (axis.to - axis.from);
  if (axis.cats) {
    const n = axis.cats.length;
    // The slot under a pixel is that number rounded. It is **not** the fraction
    // times the count, which is what this did until it met an axis wider than
    // its own slots: `density(reach = )` past half a slot widens the domain to
    // make room for shapes that lean out of it, and every category then sits
    // somewhere the count does not predict. On an unwidened axis the two agree
    // exactly, which is why the old reading survived so long.
    const slot = (f) => Math.max(0, Math.min(n - 1, Math.round(value(f))));
    return { levels: axis.cats.slice(slot(f0), slot(f1) + 1) };
  }
  // A log axis states its domain in log space, because that is the space
  // positions are linear in, so interpolating between its two numbers gives a
  // logarithm rather than a value. Undoing that is the whole of what `log` is
  // for, and without it a drag on a log axis produced a bound in units the
  // engine does not compare against. A power axis states its domain in powers
  // for the same reason, and `fromScale` undoes either.
  const undo = (f) => fromScale(axis, value(f));
  // An axis run from high to low (`reverse`) states its domain high end first,
  // so the two numbers come back in that order; a bound is low end first.
  const [u0, u1] = [undo(f0), undo(f1)];
  return { at: u0 <= u1 ? [u0, u1] : [u1, u0] };
}


/**
 * One pixel, in the column's own units. `placeOn` run backwards, and what a
 * traced outline is made of: a lasso is a list of these, two per pointer sample.
 *
 * `null` on a column of **categories**, and that is the boundary rather than a
 * gap. A category has no half, so a free shape has nothing to say about one —
 * where either axis names categories the drag stays a rectangle and selects
 * whole slots, which is what the reader wanted there anyway.
 */
export function valueOn(axis, px) {
  if (!axis || axis.cats) return null;
  const f = (px - axis.lo) / (axis.hi - axis.lo || 1);
  const v = axis.from + f * (axis.to - axis.from);
  return fromScale(axis, v);
}

/**
 * Is this point inside the traced outline? Ray casting: count the edges a ray
 * to the right crosses, and an odd count is inside.
 *
 * The engine runs exactly this, in `RegionDef::holds`, and two implementations
 * of one rule is a drift surface — the same one `selectedRows` already accepts
 * for a bound, and for the same reason. The browser has to answer "how many did
 * I catch" without asking the engine, and a test pins both against one shape.
 */
export function holdsIn(path, x, y) {
  if (!Array.isArray(path) || path.length < 3) return false;
  if (!Number.isFinite(x) || !Number.isFinite(y)) return false;
  let inside = false;
  for (let i = 0; i < path.length; i++) {
    const [ax, ay] = path[i];
    const [bx, by] = path[(i + 1) % path.length];
    if (ay > y !== by > y) {
      if (x < ax + ((y - ay) / (by - ay)) * (bx - ax)) inside = !inside;
    }
  }
  return inside;
}


/**
 * Where a traced outline comes nearest a point: the edge (`k`, from vertex `k`
 * to the next), the foot of the perpendicular on it, and the distance.
 */
function nearestEdge(trace, px, py) {
  let best = null;
  for (let k = 0; k < trace.length; k++) {
    const a = trace[k];
    const b = trace[(k + 1) % trace.length];
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const len2 = dx * dx + dy * dy;
    const t = len2 > 0 ? Math.min(1, Math.max(0, ((px - a.x) * dx + (py - a.y) * dy) / len2)) : 0;
    const fx = a.x + t * dx;
    const fy = a.y + t * dy;
    const d = Math.hypot(px - fx, py - fy);
    if (!best || d < best.d) best = { k, t, fx, fy, d, dx, dy };
  }
  return best;
}

/**
 * Does a traced outline reach this glyph, `{cx, cy, s}`, from outside? Its line
 * passes through the glyph, and its center is outside the outline.
 */
export function outlineReaches(trace, g, poly = trace.map((p) => [p.x, p.y])) {
  if (trace.length < 3) return false;
  return !holdsIn(poly, g.cx, g.cy) && nearestEdge(trace, g.cx, g.cy).d <= g.s;
}

/**
 * **A traced outline reaches every point its line passes through** (ruled
 * 2026-12-18), as a box does: a point whose dot the outline crosses short of its
 * center is selected. The outline is kept as drawn, and at each such point a
 * notch a pixel wide runs from the nearest edge out past the point's center, so
 * the point is inside the outline and nothing beside it is. Made in pixels,
 * before the outline is read in the data's units, so the engine and the
 * browser's own count read the same outline.
 *
 * @param {Array<{x: number, y: number}>} trace the outline as drawn, in pixels
 * @param {Array<{px: number, py: number}>} points the places to reach
 * @returns {Array<{x: number, y: number}>} the outline with its notches
 */
export function notched(trace, points) {
  if (trace.length < 3 || !points.length) return trace;
  const poly = trace.map((p) => [p.x, p.y]);
  const H = 0.5;
  const byEdge = new Map();
  for (const { px, py } of points) {
    if (holdsIn(poly, px, py)) continue;
    const e = nearestEdge(trace, px, py);
    // Outward, from the edge to the point. A point on the line itself goes out
    // across the edge, on the side the outline does not hold.
    let nx;
    let ny;
    if (e.d > 1e-6) {
      nx = (px - e.fx) / e.d;
      ny = (py - e.fy) / e.d;
    } else {
      const len = Math.hypot(e.dx, e.dy) || 1;
      [nx, ny] = [-e.dy / len, e.dx / len];
      if (holdsIn(poly, px + nx * H, py + ny * H)) [nx, ny] = [-nx, -ny];
    }
    // The notch's base sits half a pixel inside the edge, across the line from
    // the point to the edge; its tip half a pixel past the point's center.
    const [ux, uy] = [-ny, nx];
    const notch = [
      { x: e.fx - H * ux - H * nx, y: e.fy - H * uy - H * ny },
      { x: px + H * nx, y: py + H * ny },
      { x: e.fx + H * ux - H * nx, y: e.fy + H * uy - H * ny },
    ];
    const along = byEdge.get(e.k) ?? [];
    along.push({ t: e.t, notch });
    byEdge.set(e.k, along);
  }
  if (!byEdge.size) return trace;
  const out = [];
  trace.forEach((p, k) => {
    out.push(p);
    for (const { notch } of (byEdge.get(k) ?? []).sort((a, b) => a.t - b.t)) out.push(...notch);
  });
  return out;
}

/** Does this figure name a selection the reader can move? */
export function hasBrush(spec) {
  return eachPlot(spec).some((p) => Array.isArray(p.brush) && p.brush.length > 0);
}

/**
 * Drag a rectangle over a panel, and the rows outside it step back.
 *
 * The whole of the coordinate work is here, and it is deliberately arithmetic
 * rather than knowledge. The engine writes each panel's rectangle and each
 * axis's domain into the SVG — `data-gog-panel`, `data-x-field`, `data-x` — so
 * this function never has to know what a log scale is, where a category's slot
 * falls, or which column an axis ended up reading after scope resolution. It
 * measures where the pointer landed inside a rectangle and reads the answer off
 * a straight line. A browser that worked any of that out for itself would be a
 * second copy of the scale code in another language, which is the drift that
 * cost this project its second renderer.
 *
 * A drag writes `at` onto the brushes whose column an axis of the panel under
 * the pointer measures, and leaves the rest alone. Brushing a column the plot
 * does not place — a third variable, bound but never drawn — is a legal
 * sentence the mouse simply cannot reach, and it stays where it was written.
 *
 * @returns {{destroy: () => void, reset: () => void, opened: object[]}}
 */
export function attachBrush(engine, container, request, options = {}) {
  const { onNotes, onSelect, view, live = null, linked = false } = options;
  let dragMode = "select";
  let picked = "select";
  const mode = () => dragMode;
  // **One request when the page also turns a cube** (`live`). The turn writes each
  // cube's `coord` and the brush writes each plot's `brush` and `region`, on the
  // same plot objects, so either one's redraw carries the other's state. Two
  // copies would each draw the page as the other had never moved.
  const req = live ?? JSON.parse(JSON.stringify(request));
  // What the sentence asked for, so `reset` returns there rather than to
  // nothing — the same rule `attachDrag` follows for the angle a plot opens at.
  const opened = eachPlot(req.spec).map((p) => JSON.parse(JSON.stringify(p.brush ?? [])));
  // A selection reduced to what decides which rows it keeps: every bound that
  // holds a range or a list of levels, and a traced outline. A bare brush that
  // the first drag split into two named ones keeps no more rows than it did, so
  // it reads the same as the declaration it came from.
  const selects = (brush, region) => JSON.stringify([
    (brush ?? []).filter((b) => b.at || b.levels)
      .map((b) => [b.field, b.at ?? null, b.levels ?? null]),
    region ?? null,
  ]);
  const said = opened.map((brush) => selects(brush, null));

  let first = true;
  function draw() {
    const { ok, notes } = redraw(engine, container, req, { keep: !first });
    if (!ok) return false;
    if (first) {
      first = false;
      if (onNotes && notes.length) onNotes(notes);
    }
    // The element the `viewBox` was set on is gone; put it back before the
    // browser paints, or every brush frame snaps the zoom out to fit.
    view?.apply();
    // A stamp is anchored to a panel element the redraw above destroyed, so it
    // has to find the new one. Only when there is no view to do it for us:
    // `apply` notifies its watchers, and re-anchoring twice a frame during a
    // drag is work nobody sees.
    if (!view) anchor();
    if (onSelect) onSelect();
    return true;
  }
  // Assigned once the stamps and the panel reader below exist. `draw` runs one
  // frame before that, and nothing is anchored yet on the first frame.
  let anchor = () => {};
  if (!draw()) return { destroy() {}, reset() {}, opened };

  // Every panel on the page, in document order, with its two domains parsed.
  //
  // Each one is measured against **its own** transform rather than the outer
  // `<svg>`'s. A composed page nests one `<svg>` per cell, so a cell's panel
  // rectangle is written in that cell's user space; reading it against the outer
  // element would put every panel but the first in the wrong place. Asking the
  // element itself for its screen transform makes the nesting cost nothing.
  const panels = () => readPanels(container);

  // Does this axis draw that column? Its own field, or one of the columns a
  // `bounds` pair lays along it. Asked wherever a brush is matched to an axis:
  // matched against the field alone, a brush on `lo` found no axis on an
  // `interval * bounds(lo, hi)` and every drag was dropped.
  const reads = (axis, field) =>
    !!axis && !!field && (axis.field === field || axis.fields.includes(field));

  // Where the pointer is, in this panel's own user space, and whether that is
  // inside it: `view.js`'s, shared with the readout a plain plot has.
  const pointIn = pointInPanel;
  const holds = panelHolds;

  // ---------------------------------------------------------------------
  // The slot under the pointer
  //
  // **A flow's brush moves by a click on a slot**, because a drag has nothing
  // to read there: a flow's axes are its stages and a running sum, and a range
  // over either is not a selection anyone means. A slot is one place at one
  // stage, and choosing a slot is what a brush on a column of categories already
  // does along an axis. Here it is done where the slot is drawn.
  //
  // The page cannot find a slot by arithmetic, since a slot's extent is the
  // flow's running sum, which only the engine's layout knows. So the engine
  // writes each slot's outline beside it, in the slot's own user space, and the
  // pointer is tested against that outline with the rule a traced region uses.
  // The outline is the shape that was drawn, which is why the same click works
  // on a ring, where a drag along straight axes cannot.
  // ---------------------------------------------------------------------
  const slotAt = (event) => {
    for (const el of container.querySelectorAll("[data-gog-slot]")) {
      const owner = el.ownerSVGElement;
      const ctm = typeof el.getScreenCTM === "function" ? el.getScreenCTM() : null;
      if (!owner || !ctm) continue;
      const pt = owner.createSVGPoint();
      pt.x = event.clientX;
      pt.y = event.clientY;
      const at = pt.matrixTransform(ctm.inverse());
      const shape = (el.getAttribute("data-gog-shape") ?? "").trim().split(/\s+/)
        .map((p) => p.split(",").map(Number));
      if (holdsIn(shape, at.x, at.y)) {
        return { field: el.getAttribute("data-gog-slot-field"), place: el.getAttribute("data-gog-slot") };
      }
    }
    return null;
  };

  // A click on a slot selects that one place, on every plot on the page that
  // brushes a column the slot is a place of, which is linked brushing by the
  // same rule a drag follows. A slot names its columns: a stage flow's slot its
  // stage, a shared flow's slot both columns, and either one the flow's own
  // `name`. A second click on the selected slot clears it, as a click on empty
  // space clears a bound. A bare `brush` let the reader choose, so its first
  // click makes it a bound on `name`: the place itself, at any stage of a flow
  // and at either end of a shared one.
  const applySlot = (slot) => {
    const fields = slot.field.split("|");
    let moved = false;
    eachPlot(req.spec).forEach((plot, i) => {
      if (!(plot.brush ?? []).length) return;
      const declared = opened[i] ?? [];
      const bare = declared.some((b) => !b.field);
      const named = plot.brush.filter((b) => fields.includes(b.field));
      if (!named.length && !bare) return;
      const again = named.length > 0 && named.every((b) =>
        Array.isArray(b.levels) && b.levels.length === 1 && b.levels[0] === slot.place);
      if (bare) {
        plot.brush = declared.filter((b) => b.field).map((b) => JSON.parse(JSON.stringify(b)));
        if (!plot.brush.some((b) => fields.includes(b.field))) plot.brush.push({ field: "name" });
      }
      for (const entry of plot.brush) {
        if (!fields.includes(entry.field)) continue;
        delete entry.at;
        delete entry.levels;
        if (!again) entry.levels = [slot.place];
      }
      moved = true;
    });
    return moved;
  };

  // A click on a flow's empty space selects nothing, as it does on any other
  // panel: every bound on a column the page's slots stand for is emptied, and a
  // bare `brush` goes back to being a declaration.
  const clearSlots = () => {
    const fields = new Set(Array.from(container.querySelectorAll("[data-gog-slot]"),
      (el) => (el.getAttribute("data-gog-slot-field") ?? "").split("|")).flat());
    let had = false;
    eachPlot(req.spec).forEach((plot, i) => {
      const declared = opened[i] ?? [];
      if (declared.some((b) => !b.field)) {
        if ((plot.brush ?? []).some((b) => b.at || b.levels)) had = true;
        plot.brush = JSON.parse(JSON.stringify(declared));
        return;
      }
      for (const entry of plot.brush ?? []) {
        if (fields.has(entry.field) && (entry.at || entry.levels)) {
          delete entry.at;
          delete entry.levels;
          had = true;
        }
      }
    });
    return had;
  };

  // A panel a drag cannot select on: a disc, whose `x` is an angle and `y` a
  // distance, and a flow, whose axes are its stages and a running sum.
  const noDrag = (panel) =>
    panel.place === "polar" || panel.place === "flow" || panel.select === "none";

  // **Whether a drag on this panel can bound anything.** A drag writes its range
  // into every plot on the page whose brush names one of the panel's columns
  // (`apply`), and splits a bare brush into the panel's two. A panel none of whose
  // columns any brush names, such as a population chart brushed on `gdp` beside
  // the plot that shows `gdp`, shows the page's selection and has nothing for a
  // drag to move. So it draws no box and the pointer stays an arrow there, while
  // the card still names a row and a click still stamps one. Asked of the whole
  // page, because a brush in another plot can make this panel's drag count.
  const binds = (panel) => eachPlot(req.spec).some((plot) => (plot.brush ?? []).some((b) =>
    (!b.field && takesDrag(plot)) || reads(panel.x, b.field) || reads(panel.y, b.field)));
  const draggable = (panel) => !noDrag(panel) && binds(panel);

  // ---------------------------------------------------------------------
  // The band under the pointer
  //
  // A selection is invisible while it is being drawn: the dimming only lands
  // on the next frame, and on an axis the sentence did not bind, nothing lands
  // at all. So the gesture draws itself.
  //
  // **It shows exactly what is bound, and nothing more.** One brush on `gdp` is
  // a vertical band, because that is what was selected; a brush on each
  // position is a rectangle. Drawing a rectangle for a one-column brush is the
  // obvious thing every other tool does and it would be a lie — it would show
  // a `life` range nobody asked for and nothing would be dimmed by it.
  //
  // It lives on `document.body`, positioned in viewport coordinates, and **not**
  // inside the container. That is not a detail: a redraw does
  // `container.innerHTML = svg`, so anything parented to the container is
  // destroyed on every animation frame. The first build of this put the band in
  // the container and it was invisible for exactly that reason — created, then
  // wiped a few milliseconds later, sixty times a second. `addControls` already
  // knew this and hangs its readout off `container.after`; this is the same
  // lesson learned twice.
  // ---------------------------------------------------------------------
  let band = null;

  const boundAxes = (panel) => {
    const fields = new Set();
    let bare = false;
    for (const plot of eachPlot(req.spec)) {
      for (const entry of plot.brush ?? []) {
        if (entry.field) fields.add(entry.field);
        else bare = true;
      }
    }
    // A bare brush has not chosen its axes yet, so both are in play and the
    // band is a rectangle from the first pixel of the drag.
    if (bare) return { x: panel.x, y: panel.y };
    return {
      x: [...fields].some((f) => reads(panel.x, f)) ? panel.x : null,
      y: [...fields].some((f) => reads(panel.y, f)) ? panel.y : null,
    };
  };

  const showBand = (panel, a, b) => {
    const owner = panel.el.ownerSVGElement;
    const ctm = panel.el.getScreenCTM();
    if (!owner || !ctm) return;
    const bound = boundAxes(panel);
    // An unbound axis spans the panel, which is the honest picture: the
    // selection does not narrow it.
    const lo = {
      x: bound.x ? Math.min(a.x, b.x) : panel.x0,
      y: bound.y ? Math.min(a.y, b.y) : panel.y0,
    };
    const hi = {
      x: bound.x ? Math.max(a.x, b.x) : panel.x1,
      y: bound.y ? Math.max(a.y, b.y) : panel.y1,
    };
    const corner = (x, y) => {
      const p = owner.createSVGPoint();
      p.x = x;
      p.y = y;
      return p.matrixTransform(ctm);
    };
    // Clamped to the panel, which is both the honest picture — a selection
    // cannot reach data that is not there — and what stops a drag flung past
    // the edge from putting a fixed element outside the viewport.
    const clamp = (v, a, b) => Math.min(Math.max(v, a), b);
    const tl = corner(clamp(lo.x, panel.x0, panel.x1), clamp(lo.y, panel.y0, panel.y1));
    const br = corner(clamp(hi.x, panel.x0, panel.x1), clamp(hi.y, panel.y0, panel.y1));
    if (!band) {
      band = document.createElement("div");
      band.className = "gog-selection";
      // `fixed` takes the viewport coordinates `getScreenCTM` already hands
      // back, so there is no container offset to get wrong, and it survives the
      // redraw that would have destroyed a child of the container.
      band.style.cssText =
        "position:fixed;pointer-events:none;border:1.5px dotted #333;" +
        "background:rgba(51,51,51,0.08);z-index:2147483647;";
    }
    if (!band.isConnected) document.body.appendChild(band);
    band.style.left = `${tl.x}px`;
    band.style.top = `${tl.y}px`;
    band.style.width = `${Math.max(0, br.x - tl.x)}px`;
    band.style.height = `${Math.max(0, br.y - tl.y)}px`;
  };

  const hideBand = () => {
    band?.remove();
    band = null;
  };

  // ---------------------------------------------------------------------
  // The traced outline
  //
  // A rectangle is what a *sentence* can say, so it is what `brush` says. Some
  // groups are not rectangles, and a reader who can see one wants to draw around
  // it. That act adds no word: the sentence still says `brush`, nothing new is
  // typed, and the printed page still shows the bound the author named.
  //
  // The outline is collected in the columns' own units, never in pixels, which
  // is what lets the engine test it at any size and on any axis. A drawn shape
  // in screen coordinates would be a picture; a shape in data units is a fact
  // about the rows.
  // ---------------------------------------------------------------------
  let outline = null;

  // Two pixels apart is enough to draw a smooth-looking shape and keeps the path
  // short enough to re-render inside a frame. A pointer emits far more samples
  // than a polygon needs.
  const TRACE_STEP = 2;

  const traceable = (panel) =>
    panel && panel.x && panel.y && !panel.x.cats && !panel.y.cats &&
    panel.x.field && panel.y.field;

  const showOutline = (panel, trace) => {
    const owner = panel.el.ownerSVGElement;
    const ctm = panel.el.getScreenCTM();
    if (!owner || !ctm || trace.length < 2) return;
    const seen = trace.map((p) => {
      const q = owner.createSVGPoint();
      q.x = p.x;
      q.y = p.y;
      return q.matrixTransform(ctm);
    });
    if (!outline) {
      // An `<svg>` over the whole viewport, for the same reason the rectangle
      // band is a fixed `div`: a redraw replaces the container's contents, so
      // anything parented to it is destroyed sixty times a second.
      outline = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      outline.setAttribute("class", "gog-lasso");
      outline.style.cssText =
        "position:fixed;left:0;top:0;width:100vw;height:100vh;" +
        "pointer-events:none;z-index:2147483647;";
      const shape = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      shape.setAttribute("fill", "rgba(51,51,51,0.08)");
      shape.setAttribute("stroke", "#333");
      shape.setAttribute("stroke-width", "1.5");
      shape.setAttribute("stroke-dasharray", "3 3");
      outline.appendChild(shape);
    }
    if (!outline.isConnected) document.body.appendChild(outline);
    outline.firstChild.setAttribute(
      "points", seen.map((p) => `${p.x},${p.y}`).join(" "));
  };

  const hideOutline = () => {
    outline?.remove();
    outline = null;
  };

  // The shape reaches every plot that declared a brush, which is the rule the
  // bound already follows: one gesture, every plot on the page that is listening.
  // A cell whose table does not carry these two columns is left alone by the
  // engine rather than emptied, exactly as a bound on a column it never heard of
  // leaves it alone.
  const applyRegion = (panel, trace) => {
    if (!traceable(panel)) return false;
    // A point the outline's line passes through is reached by a notch.
    // Asked first of the box around the outline, since the pointer asks on
    // every step and most points are far from the line.
    let reached = [];
    if (trace.length >= 3) {
      const poly = trace.map((p) => [p.x, p.y]);
      const xs = trace.map((p) => p.x);
      const ys = trace.map((p) => p.y);
      const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      reached = rowsTouched(panel, req, (g) =>
        g.cx >= x0 - g.s && g.cx <= x1 + g.s && g.cy >= y0 - g.s && g.cy <= y1 + g.s &&
        outlineReaches(trace, g, poly), moment(panel));
    }
    const path = notched(trace, reached)
      .map((p) => [valueOn(panel.x, p.x), valueOn(panel.y, p.y)])
      .filter(([px, py]) => px !== null && py !== null);
    if (path.length < 3) return false;
    for (const plot of eachPlot(req.spec)) {
      if (!(plot.brush ?? []).length) continue;
      // **Tracing replaces the bound on the axes it covers**, because it is the
      // same drag doing the same job: in a rectangle the drag writes `at` on
      // both axes, and here it writes a shape over the pair. Leaving both in
      // force would quietly intersect them, and the reader would see fewer rows
      // lit than the shape they drew holds. A bound on some *other* column is a
      // constraint the sentence made and stays.
      for (const entry of plot.brush) {
        if (reads(panel.x, entry.field) || reads(panel.y, entry.field)) {
          delete entry.at;
          delete entry.levels;
        }
      }
      plot.region = { x: panel.x.field, y: panel.y.field, path };
    }
    return true;
  };

  const clearRegion = () => {
    let had = false;
    for (const plot of eachPlot(req.spec)) {
      if (plot.region) {
        delete plot.region;
        had = true;
      }
    }
    return had;
  };

  // ---------------------------------------------------------------------
  // Reading the row under the pointer
  //
  // Reporting what a row is does not change what the picture claims about the
  // data, so this is the medium's and needs no atom — and it is **not** the
  // blocked `click`, because reading a row is not selecting one by identity.
  //
  // The obvious way to do this is hit-testing the DOM, which would need every
  // mark to carry its row number, which is exactly what this feature refused to
  // add. It does not need to: the browser has the data and it has the panel's
  // two domains, so it can place every row itself and keep the nearest. That is
  // `placeOn`, which is `boundOn` run forwards. No engine change, nothing added
  // to the SVG, and it works on a log axis and a category axis for free.
  //
  // **What the arithmetic assumes, and who checks it.** Re-deriving a position
  // is exact only where the mark stands at the row's own value. `jitter` moves
  // it, `dodge` and `stack` move it, a summary draws one shape for many rows, a
  // disc turns `x` into an angle and `y` into a distance from its center, and a
  // map projects its columns before anything is fitted. The engine says which of those happened, on the panel, because it is
  // the only side that knows — see `data-gog-place`. Reading a value back
  // against a picture that moved it is not a near miss: the reader gets a
  // plausible row at a plausible position and no way to tell.
  //
  // A moved mark is the one case the engine can answer outright, since each
  // still stands for one row: it writes where it drew each one
  // (`data-gog-rows`, ruled 2026-12-14), the panel says `moved`, and
  // `nearestRow` reads those places instead of working them out. That is the
  // one place in the picture that carries a row number, and only a drawing for
  // a page writes it; a saved file is the same as before.
  //
  // Two more filters answer the same question about *which* rows this panel
  // drew. A faceted plot is one plot over one table, and a played plot holds
  // every moment in the document at once, so without them the table on the page
  // is larger than the picture in front of the reader.
  // ---------------------------------------------------------------------
  // The moment on show, the row under the pointer at that moment, and the card
  // that names it: `view.js`'s, shared with the readout a plain plot has.
  const moment = (panel) => momentOf(container, panel);
  const nearest = (panel, at) => nearestRow(panel, at, req, moment(panel));
  const tipper = makeTip();
  const showTip = (panel, hit) => tipper.show(panel, hit);
  const hideTip = () => tipper.hide();

  // Shorter than this and the reader did not draw a range, they clicked. The
  // same number decides the same question for a stamp: shorter than this and
  // they did not carry the card anywhere, they clicked it. One threshold rather
  // than two, so a hand that is steady enough for one gesture is steady enough
  // for the other.
  const MIN_DRAG = 3;

  // ---------------------------------------------------------------------
  // Stamping a row
  //
  // A stamp is the readout above, kept. Hovering answers *what is this* and
  // forgets; a reader comparing four points has to hold three of them in their
  // head, and a reader deciding which points are worth a `text` layer has no way
  // to try one out. So a click leaves the answer on the picture and a click on
  // the card takes it off again.
  //
  // Still the medium's, by the same test as the readout it keeps: what the plot
  // claims about the data does not change, and the printed page shows the
  // sentence's own plot with no stamps on it. What a stamp *is* for is finding
  // the labels worth writing down, and writing them down is `text`.
  //
  // **A stamp holds a row and a place, never an element.** Every redraw replaces
  // the whole picture, so a card parented into it would be destroyed sixty times
  // a second during a drag. These live on `document.body` like the tooltip, and
  // are re-projected whenever the picture moves under them.
  //
  // **The card is the reader's to place.** Four stamps on a crowded scatter put
  // four cards over the data they were made to read, and the reader is the only
  // one who knows which corner is empty. So a card can be carried anywhere and
  // the line to its point stretches after it, growing a head once it is long
  // enough that a reader could lose track of which end it means.
  //
  // That offset is held in **screen pixels, never in the data's units**. A card
  // is a fixed-size piece of furniture, so it should sit the same distance from
  // its point at every magnification; measured in the data it would be flung off
  // the panel by the first zoom.
  // ---------------------------------------------------------------------
  const pins = [];


  const CARD =
    "font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace;" +
    // Fixed colors, for the reason the tooltip's are fixed: this is over the
    // plot, and a plot is drawn light whatever the page around it looks like.
    "background:rgba(255,255,255,0.92);border:1px solid #bbb;border-radius:3px;" +
    "padding:.2em .45em;color:#333;box-shadow:0 1px 4px rgba(0,0,0,.12);white-space:nowrap;";

  const SVGNS = "http://www.w3.org/2000/svg";
  // Where a card sits before anyone moves it: this far above its point, which is
  // near enough to belong to it and clear enough to leave it visible.
  const LEADER = 18;
  // How long the line has to be before it grows a head. At rest the card all but
  // touches its dot, and an arrowhead there is a second mark doing the dot's job.
  // Carried across the panel, the line has to say which end it means.
  const ARROW = 24;
  // Clear of the dot, so the line neither hides it nor starts inside it.
  const CLEAR = 5;
  const HEAD = 8;

  // The card, and the line that ties it to its point.
  //
  // Called when a stamp is made and on every frame of a card drag, and never by
  // `placePins`: the offset is measured from the anchor, and the anchor is the
  // thing that moves when the picture does. So zoom, pan, redraw, scroll and
  // resize all carry a placed card with them for free.
  const placeCard = (pin) => {
    pin.card.style.left = `${pin.dx}px`;
    pin.card.style.top = `${pin.dy}px`;
    const w = pin.card.offsetWidth;
    const h = pin.card.offsetHeight;
    // Hidden, so the browser has no size to give and there is nothing to draw
    // between. It will be laid out again when its point comes back.
    if (!w && !h) return;
    // A card is placed by the midpoint of its bottom edge, so its center is half
    // a card higher. The line stops where it meets the border rather than running
    // in under the text: `s` is how far along the way to the point that border
    // is, taken on whichever side the line leaves by.
    const cx = pin.dx;
    const cy = pin.dy - h / 2;
    const s = Math.min(
      1,
      Math.abs(cx) > 0.01 ? w / 2 / Math.abs(cx) : Infinity,
      Math.abs(cy) > 0.01 ? h / 2 / Math.abs(cy) : Infinity
    );
    const ex = cx * (1 - s);
    const ey = cy * (1 - s);
    const far = Math.hypot(ex, ey);
    // Dropped on its own point: there is no gap left to draw a line across, and
    // a one-pixel arrow reads as dirt on the screen.
    if (far < 2) {
      pin.wire.setAttribute("width", "0");
      pin.wire.setAttribute("height", "0");
      pin.line.setAttribute("visibility", "hidden");
      pin.head.setAttribute("visibility", "hidden");
      return;
    }
    const ux = ex / far;
    const uy = ey / far;
    const near = Math.min(CLEAR, far);
    const arrow = far > ARROW;
    const bx = ux * Math.min(near + HEAD, far);
    const by = uy * Math.min(near + HEAD, far);
    const [x1, y1] = arrow ? [bx, by] : [ux * near, uy * near];
    pin.line.setAttribute("x1", x1);
    pin.line.setAttribute("y1", y1);
    pin.line.setAttribute("x2", ex);
    pin.line.setAttribute("y2", ey);
    pin.line.setAttribute("visibility", "visible");
    // Apex at the near end, base two half-widths across the line's own
    // perpendicular, which is `(-uy, ux)`.
    const corners = [
      [ux * near, uy * near],
      [bx - uy * 3.5, by + ux * 3.5],
      [bx + uy * 3.5, by - ux * 3.5],
    ];
    pin.head.setAttribute("points", corners.map(([x, y]) => `${x},${y}`).join(" "));
    pin.head.setAttribute("visibility", arrow ? "visible" : "hidden");
    // **The `<svg>` is sized to what it draws, and never left at nothing.**
    // Anchoring it at the point and letting `overflow` carry the rest is what
    // this did first, and it laid the line out in exactly the right place and
    // then did not paint it: a zero-sized outermost `<svg>` clips its contents
    // in Chrome whatever `overflow` says, so `getBoundingClientRect` reported a
    // line that was not on the screen. A `viewBox` matching the box keeps the
    // coordinates above measured from the point, which is what makes them
    // readable.
    const xs = [x1, ex, ...(arrow ? corners.map((c) => c[0]) : [])];
    const ys = [y1, ey, ...(arrow ? corners.map((c) => c[1]) : [])];
    const pad = 2;
    const minX = Math.min(...xs) - pad;
    const minY = Math.min(...ys) - pad;
    const boxW = Math.max(...xs) - minX + pad;
    const boxH = Math.max(...ys) - minY + pad;
    pin.wire.style.left = `${minX}px`;
    pin.wire.style.top = `${minY}px`;
    pin.wire.setAttribute("width", boxW);
    pin.wire.setAttribute("height", boxH);
    pin.wire.setAttribute("viewBox", `${minX} ${minY} ${boxW} ${boxH}`);
  };

  const placePins = () => {
    const all = panels();
    for (const pin of pins) {
      const panel = all[pin.panel];
      const owner = panel?.el?.ownerSVGElement;
      const ctm = panel?.el?.getScreenCTM?.();
      if (!owner || !ctm) {
        pin.el.style.display = "none";
        continue;
      }
      const p = owner.createSVGPoint();
      p.x = pin.px;
      p.y = pin.py;
      const at = p.matrixTransform(ctm);
      // Zooming in can carry a stamped point outside the window. A card left
      // floating over an unrelated part of the picture is worse than one that
      // waits for its point to come back.
      const box = view?.svg()?.getBoundingClientRect?.();
      const gone = box && (at.x < box.left || at.x > box.right ||
                           at.y < box.top || at.y > box.bottom);
      // **A stamp belongs to the frame it was made in**, and waits out the rest
      // for the same reason. A row on a played plot is one country in one year,
      // so the row a stamp names is simply not on the screen in the other
      // frames; the dot would sit where that row used to be, several hundred
      // pixels from anything, claiming to point at it. Each turn of the loop
      // brings the stamp back on its own point.
      //
      // Following the row instead was the other way to answer this, and it is
      // not available: 1972's Korea and 2007's Korea are two rows, and pairing
      // them needs a notion of identity the grammar does not have.
      const elsewhere = pin.moment !== null && pin.moment !== moment(panel);
      pin.el.style.display = gone || elsewhere ? "none" : "block";
      pin.el.style.left = `${at.x}px`;
      pin.el.style.top = `${at.y}px`;
    }
  };

  // ---------------------------------------------------------------------
  // Writing the stamps into the picture the camera saves
  //
  // A reader who arranges four cards and presses the camera should get those
  // four cards. They are HTML on `document.body`, so the copy the camera
  // serializes has never held them, and that gap is sharper now that a card can
  // be *placed*: an arrangement reads as annotation, and an annotation that
  // vanishes when you save is worse than none.
  //
  // **Nothing here predicts a layout, it reads one.** The stamps are on the page
  // at the moment the button is pressed, so the browser has already decided
  // where every word sits, and `getBoundingClientRect` will say. Run those
  // screen boxes back through the inverse of the picture's own matrix and they
  // are user coordinates. The alternative, measuring monospace text in
  // JavaScript and hoping the raster agrees, is the version of this that comes
  // out slightly wrong.
  //
  // Two things do not survive. `box-shadow` has no cheap equal here and is
  // dropped, which the border covers. And a very long value can sit a pixel past
  // its border if the raster's font metrics differ from the page's, which shows
  // as slack rather than as clipping, because nothing is clipped.
  // ---------------------------------------------------------------------
  const svgTag = (name, attrs, inner = "") => {
    const doc = document.createElementNS(SVGNS, name);
    for (const [k, v] of Object.entries(attrs)) doc.setAttribute(k, String(v));
    if (inner) doc.innerHTML = inner;
    return doc;
  };

  const drawPins = (clone) => {
    if (!pins.length) return;
    const live = view?.svg?.();
    const ctm = live?.getScreenCTM?.();
    if (!live || !ctm || typeof ctm.inverse !== "function") return;
    const inv = ctm.inverse();
    const toUser = (x, y) => {
      const p = live.createSVGPoint();
      p.x = x;
      p.y = y;
      return p.matrixTransform(inv);
    };
    // One screen pixel, in the picture's units. Every size below is quoted in
    // screen pixels because that is what the reader chose, so each is divided
    // through by this.
    const px = 1 / (ctm.a || 1);
    const group = svgTag("g", { class: "gog-stamp-ink" });

    for (const pin of pins) {
      // Hidden is hidden. A stamp waiting out a frame it does not belong to, or
      // one a zoom has carried off the panel, is not on the picture and must not
      // be in the file either.
      if (pin.el.style.display === "none") continue;
      const ax = parseFloat(pin.el.style.left);
      const ay = parseFloat(pin.el.style.top);
      if (!Number.isFinite(ax) || !Number.isFinite(ay)) continue;
      const at = (x, y) => toUser(ax + x, ay + y);

      // The leader, in the coordinates `placeCard` already worked out.
      if (pin.line.getAttribute("visibility") !== "hidden") {
        const a = at(Number(pin.line.getAttribute("x1")), Number(pin.line.getAttribute("y1")));
        const b = at(Number(pin.line.getAttribute("x2")), Number(pin.line.getAttribute("y2")));
        group.appendChild(svgTag("line", {
          x1: a.x, y1: a.y, x2: b.x, y2: b.y, stroke: "#999", "stroke-width": px,
        }));
      }
      if (pin.head.getAttribute("visibility") === "visible") {
        const points = (pin.head.getAttribute("points") ?? "").split(" ")
          .map((pair) => pair.split(",").map(Number))
          .map(([x, y]) => at(x, y))
          .map((u) => `${u.x},${u.y}`)
          .join(" ");
        group.appendChild(svgTag("polygon", { points, fill: "#999" }));
      }

      const box = pin.card.getBoundingClientRect();
      const tl = toUser(box.left, box.top);
      const br = toUser(box.right, box.bottom);
      group.appendChild(svgTag("rect", {
        x: tl.x, y: tl.y, width: br.x - tl.x, height: br.y - tl.y, rx: 3 * px,
        fill: "rgba(255,255,255,0.92)", stroke: "#bbb", "stroke-width": px,
      }));

      // One line of text per row, placed on the row the browser laid out.
      // `central` puts the em box on the middle of that line, which is what
      // `line-height` did on the page, and it needs no font metrics.
      const rows = pin.card.children[0]?.children ?? [];
      (pin.shown ?? pin.row).forEach(([field, value], i) => {
        const r = rows[i]?.getBoundingClientRect?.();
        if (!r) return;
        const p = toUser(r.left, (r.top + r.bottom) / 2);
        group.appendChild(svgTag("text", {
          x: p.x, y: p.y, "dominant-baseline": "central", "xml:space": "preserve",
          "font-family": "ui-monospace, SFMono-Regular, Menlo, monospace",
          "font-size": 12 * px, fill: "#333",
        }, `<tspan fill="#888">${escapeText(field)}</tspan>` +
           `<tspan> ${escapeText(value)}</tspan>`));
      });

      const shut = pin.card.children[1]?.getBoundingClientRect?.();
      if (shut) {
        const p = toUser(shut.left, (shut.top + shut.bottom) / 2);
        group.appendChild(svgTag("text", {
          x: p.x, y: p.y, "dominant-baseline": "central",
          "font-family": "ui-monospace, SFMono-Regular, Menlo, monospace",
          "font-size": 13 * px, fill: "#aaa",
        }, "×"));
      }

      // The dot last, so it sits over the line that runs up to it.
      const a = at(0, 0);
      group.appendChild(svgTag("circle", {
        cx: a.x, cy: a.y, r: 2.75 * px, fill: "#333",
        stroke: "#fff", "stroke-width": 1.5 * px,
      }));
    }

    if (group.children.length) clone.appendChild(group);
  };

  const unpen = view?.onSave?.(drawPins);

  // Nothing above ever runs while a plot plays. `play` swaps its frames with
  // SMIL, inside the `<svg>` and without a redraw, so every path that re-places
  // a stamp — the view, a drag, a scroll — stays quiet through the whole
  // sequence. A stamp that belongs to a frame therefore needs someone watching
  // the clock, and this is the only thing on the page that does.
  //
  // It runs for exactly as long as there is such a stamp, which on most plots is
  // never. An animation frame rather than a timer, because a background tab
  // stops being sent them, and a plot nobody is looking at should cost nothing.
  let ticking = 0;
  const tick = () => {
    ticking = 0;
    if (!pins.some((pin) => pin.moment !== null)) return;
    placePins();
    ticking = requestAnimationFrame(tick);
  };
  const watchFrames = () => {
    if (!ticking && pins.some((pin) => pin.moment !== null)) {
      ticking = requestAnimationFrame(tick);
    }
  };

  const drop = (pin) => {
    const i = pins.indexOf(pin);
    if (i < 0) return;
    pins.splice(i, 1);
    pin.el.remove();
    onSelect?.();
  };

  const stamp = (index, hit) => {
    // One element anchored at the point, with everything else placed against it
    // in fixed CSS. That way re-anchoring writes one pair of numbers per stamp,
    // however many pieces the reader sees, and carrying a card away writes
    // another pair without the anchor being told.
    const el = document.createElement("div");
    el.className = "gog-stamp";
    el.style.cssText =
      "position:fixed;width:0;height:0;z-index:2147483646;pointer-events:none;";
    // The line is drawn rather than laid out. A card the reader has carried
    // across the panel needs a line at an angle, and CSS gives a box an angle
    // only by rotating it, which is two transforms and a second one for the
    // head. `placeCard` sizes and places this to fit whatever it holds; it
    // starts at nothing because there is nothing in it yet.
    const wire = document.createElementNS(SVGNS, "svg");
    wire.setAttribute("class", "gog-stamp-leader");
    wire.setAttribute("width", "0");
    wire.setAttribute("height", "0");
    wire.style.cssText = "position:absolute;left:0;top:0;pointer-events:none;";
    const line = document.createElementNS(SVGNS, "line");
    line.setAttribute("class", "gog-stamp-line");
    line.setAttribute("stroke", "#999");
    line.setAttribute("stroke-width", "1");
    const head = document.createElementNS(SVGNS, "polygon");
    head.setAttribute("class", "gog-stamp-head");
    head.setAttribute("fill", "#999");
    wire.appendChild(line);
    wire.appendChild(head);
    // The dot stays whatever the line does. It is what says *this row*, and the
    // head only says which way to look.
    const dot = document.createElement("span");
    dot.style.cssText =
      "position:absolute;left:-3.5px;top:-3.5px;width:7px;height:7px;box-sizing:border-box;" +
      "border-radius:50%;background:#333;border:1.5px solid #fff;";
    // The card stands off the point rather than on it, joined by that line. A
    // card centered on a four-pixel dot hides the dot and its neighbors, which is
    // the crowd the reader stamped it to read.
    const card = document.createElement("div");
    card.className = "gog-stamp-card";
    card.title = "drag to move this stamp, click to take it off";
    card.style.cssText =
      `position:absolute;left:0;top:0;transform:translate(-50%,-100%);${CARD}` +
      "pointer-events:auto;cursor:grab;display:flex;align-items:flex-start;gap:.45em;" +
      // A drag over text selects it, and a drag on a touch screen scrolls the
      // page. Both would happen instead of the card moving.
      "user-select:none;-webkit-user-select:none;touch-action:none;";
    const body = document.createElement("div");
    body.innerHTML = rowHtml(hit.shown ?? hit.row);
    // Three ways to undo one thing, for three different reads of the plot. The
    // cross is the one that needs no explaining and cannot be mistaken for
    // anything else, which matters now that the card's own face is a handle.
    const shut = document.createElement("span");
    shut.className = "gog-stamp-close";
    shut.textContent = "×";
    shut.style.cssText =
      "flex:none;cursor:pointer;color:#aaa;font-size:13px;line-height:1.15;";
    // The one label-less control that is not in a bar. It says the smaller of
    // the two things a card can do, and the card's face says the other.
    hoverLabel(shut, "take this stamp off");
    shut.addEventListener("pointerenter", () => { shut.style.color = "#333"; });
    shut.addEventListener("pointerleave", () => { shut.style.color = "#aaa"; });
    card.appendChild(body);
    card.appendChild(shut);
    el.appendChild(wire);
    el.appendChild(dot);
    el.appendChild(card);
    const pin = {
      panel: index, px: hit.px, py: hit.py, row: hit.row, shown: hit.shown ?? hit.row,
      // Which frame this row belongs to, or `null` on a plot that does not
      // play. Read once, here, because it is a fact about the row.
      moment: moment(panels()[index]),
      el, card, wire, line, head, dx: 0, dy: -LEADER,
    };
    shut.addEventListener("click", () => drop(pin));

    // Carrying the card, and the click that is not a carry.
    //
    // `moved` latches on the way rather than being measured at the end, for the
    // reason the panel's does: a pointer that wanders out and comes back would
    // read as a click if only its two ends were compared, and taking a stamp off
    // a reader who was placing it is the mistake this must not make.
    //
    // Nothing here can reach the panel underneath. Stamps hang off
    // `document.body` rather than off the plot, so a drag on a card is never
    // also a drag on the picture, and no guard is needed to keep the two apart.
    let grab = null;
    card.addEventListener("pointerdown", (e) => {
      if (e.target === shut) return;
      e.preventDefault();
      grab = { x: e.clientX, y: e.clientY, dx: pin.dx, dy: pin.dy, moved: false };
      card.style.cursor = "grabbing";
      try {
        card.setPointerCapture?.(e.pointerId);
      } catch {
        /* no active pointer to capture; the drag proceeds without it */
      }
    });
    card.addEventListener("pointermove", (e) => {
      if (!grab) return;
      const mx = e.clientX - grab.x;
      const my = e.clientY - grab.y;
      if (Math.hypot(mx, my) >= MIN_DRAG) grab.moved = true;
      if (!grab.moved) return;
      pin.dx = grab.dx + mx;
      pin.dy = grab.dy + my;
      placeCard(pin);
    });
    const release = (e) => {
      if (!grab) return;
      const carried = grab.moved;
      grab = null;
      card.style.cursor = "grab";
      try {
        card.releasePointerCapture?.(e.pointerId);
      } catch {
        /* the capture is already gone */
      }
      // No `click` listener on the card, deliberately: the browser fires one
      // after every `pointerup`, including the one that ends a drag, so a card
      // that listened for both would vanish the moment it was put down.
      if (!carried) drop(pin);
    };
    card.addEventListener("pointerup", release);
    card.addEventListener("pointercancel", release);

    document.body.appendChild(el);
    pins.push(pin);
    // Measured only once it is in the document, since the card's size is the
    // browser's answer rather than ours.
    placeCard(pin);
    placePins();
    watchFrames();
    onSelect?.();
  };

  const clearStamps = () => {
    while (pins.length) pins.pop().el.remove();
    onSelect?.();
  };

  anchor = placePins;
  // Everything that can move a stamp away from its point. The view covers zoom,
  // pan, fit and the re-application after every redraw, because all four end in
  // one `apply`. The other two are the page itself moving under a fixed element:
  // scrolling is caught on the way down so a plot inside a scrolling panel is
  // caught too, not only the document.
  const unwatch = view?.onApply(placePins);
  window.addEventListener("scroll", placePins, true);
  window.addEventListener("resize", placePins);

  const bound = (axis, a, b) => boundOn(axis, a, b);

  // One drag reaches **every** plot on the page that named the dragged column.
  //
  // This is the whole of linked brushing, and it needed no new grammar and no
  // engine change: the two composed plots were already answering the same
  // predicate, because a bound is a fact about a column rather than about a
  // panel. All that was missing is that a gesture in one cell should write the
  // bound the others are reading. A cell that names a different column is left
  // alone, which is what makes a marginal histogram follow the scatter it shares
  // an axis with and ignore the one it does not.
  const apply = (panel, start, now) => {
    let moved = false;
    // **A dot the edge passes through is selected** (ruled 2026-12-18), so each
    // bound widens to the values of the rows whose glyph the band touches. The
    // band is the drag, clamped to the panel, an axis with no bound spanning it.
    // Asked once per step, after a bare brush has chosen its axes.
    let touched = null;
    const touchedRows = () => {
      if (touched) return touched;
      const on = boundAxes(panel);
      const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);
      const ends = (k, lo, hi) => on[k]
        ? [clamp(Math.min(start[k], now[k]), lo, hi), clamp(Math.max(start[k], now[k]), lo, hi)]
        : [lo, hi];
      const [x0, x1] = ends("x", panel.x0, panel.x1);
      const [y0, y1] = ends("y", panel.y0, panel.y1);
      touched = rowsTouched(panel, req, { x0, x1, y0, y1 }, moment(panel));
      return touched;
    };
    const widen = (span, field) => {
      for (const { get, i } of touchedRows()) {
        const v = get(field, i);
        if (typeof v !== "number" || !Number.isFinite(v)) continue;
        if (v < span.at[0]) span.at[0] = v;
        if (v > span.at[1]) span.at[1] = v;
      }
      return span;
    };
    for (const plot of eachPlot(req.spec)) {
      // Bare `brush` is a *declaration* that both positions are selectable. The
      // first drag is what turns it into bounds, one per axis the panel places,
      // because only now is there an axis to attach each one to. After that it
      // behaves exactly as if the sentence had named the two columns.
      //
      // **Not on a plot no drag selects on**: a cube, a globe, a polar plot. Its
      // bare `brush` joins the page's selection rather than declaring axes of its
      // own, and the engine hands it that selection whole. Split here, it would
      // gain a bound on whichever columns the dragged panel places, and dim by
      // one the plot that was dragged never asked for.
      const bare = takesDrag(plot) ? (plot.brush ?? []).findIndex((b) => !b.field) : -1;
      if (bare >= 0) {
        const named = [panel.x, panel.y]
          .filter((a) => a && a.field)
          .map((a) => ({ field: a.field }));
        if (named.length) plot.brush.splice(bare, 1, ...named);
      }
      for (const entry of plot.brush ?? []) {
        for (const [axis, a, b] of [[panel.x, start.x, now.x], [panel.y, start.y, now.y]]) {
          if (!reads(axis, entry.field)) continue;
          delete entry.at;
          delete entry.levels;
          // A click clears the selection rather than selecting a point. Two
          // reasons, and the second is the sharper one: nobody means "select
          // exactly this value", and a zero-width range is refused by the
          // engine — correctly, since written down it would be a typo. A
          // gesture is not a typo, so the browser must not produce one.
          if (Math.abs(a - b) >= MIN_DRAG) {
            const span = bound(axis, a, b);
            Object.assign(entry, span.at ? widen(span, entry.field) : span);
          }
          moved = true;
        }
      }
    }
    return moved;
  };

  // The panel is held by **index** rather than by element, because every redraw
  // destroys the element it was found on. Document order is stable across a
  // redraw of the same spec, so the index survives what the node does not.
  let held = -1;
  let start = null;
  let queued = false;
  let trace = null;
  // Whether this gesture has ever been a drag. Kept rather than measured at the
  // end, because a pointer that wanders out and comes back would read as a click
  // if only its two ends were compared, and dropping a stamp on a reader who
  // drew a selection is the one mistake this must not make.
  let moved = false;
  // A press on a panel no drag can bound (`binds`): it may still be a click that
  // stamps, but it draws no box and moves no bound.
  let inert = false;

  let panning = null;
  // A press that may turn out to be a click: where it landed, the slot under
  // it, and whether it landed on a panel no drag selects on. Kept apart from
  // `held`, which belongs to a drag, so a click on a slot is still a click when
  // it ends a pan that never moved.
  let press = null;
  // Whether the pointer is over a slot, so the cursor changes once on the way
  // in and once on the way out, and what it was before.
  let pointing = false;
  let resting = "";

  const schedule = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      draw();
    });
  };

  // **Which presses are the selection's.** A slot to click, or a panel a drag
  // selects on. On a page that also turns a cube, every other press is the turn's,
  // so the brush leaves it alone entirely: no pan, no clearing click, no stamp.
  const claims = (e) =>
    slotAt(e) !== null || panels().some((p) => holds(p, pointIn(p, e)) && draggable(p));

  const onDown = (e) => {
    if (linked && !claims(e)) return;
    const on = panels().find((p) => holds(p, pointIn(p, e)));
    press = { x: e.clientX, y: e.clientY, slot: slotAt(e), still: !!on && noDrag(on), moved: false };
    // This plot said `brush`, so the plain drag belongs to the selection and
    // panning asks with a modifier. On a plot that said nothing there is a
    // spare drag and `attachPan` takes it instead.
    if (view && (mode() === "pan" || e.shiftKey || e.altKey)) {
      panning = { x: e.clientX, y: e.clientY };
      container.style.cursor = "grabbing";
      try {
        container.setPointerCapture?.(e.pointerId);
      } catch {
        /* no active pointer to capture */
      }
      return;
    }
    const all = panels();
    held = all.findIndex((p) => holds(p, pointIn(p, e)));
    if (held < 0) return;
    // **A polar panel keeps the sentence's selection and takes no drag.** The
    // band is read along straight axes and the plot draws `x` as an angle and `y`
    // as a distance, so a band over the right half of the circle caught rows
    // drawn on the left. Until the plot has a gesture of its own, a wedge around
    // or a ring in and out, a drag there changes nothing rather than the wrong
    // rows. **Nor does a flow's**: it selects by a click on a slot. Zoomed in, a
    // drag on either moves the picture, as it does on a plot with no brush.
    if (noDrag(all[held])) {
      held = -1;
      if (view?.zoomed?.()) {
        panning = { x: e.clientX, y: e.clientY };
        container.style.cursor = "grabbing";
        try {
          container.setPointerCapture?.(e.pointerId);
        } catch {
          /* no active pointer to capture */
        }
      }
      return;
    }
    // Zoomed in, a drag on a panel no brush can bound moves the picture, as it
    // does on a polar panel above.
    inert = !binds(all[held]);
    if (inert && view?.zoomed?.()) {
      held = -1;
      inert = false;
      panning = { x: e.clientX, y: e.clientY };
      container.style.cursor = "grabbing";
      try {
        container.setPointerCapture?.(e.pointerId);
      } catch {
        /* no active pointer to capture */
      }
      return;
    }
    start = pointIn(all[held], e);
    moved = false;
    // A free shape is collected from the first sample. On a panel that measures
    // categories there is nothing to trace, so the drag stays a rectangle.
    trace = !inert && mode() === "lasso" && traceable(all[held]) ? [start] : null;
    try {
      container.setPointerCapture?.(e.pointerId);
    } catch {
      /* no active pointer to capture; the drag proceeds without it */
    }
  };
  const onMove = (e) => {
    // A press that travels is a drag or a pan, never a click on what it began on.
    if (press && !press.moved && Math.hypot(e.clientX - press.x, e.clientY - press.y) >= MIN_DRAG) {
      press.moved = true;
    }
    if (held < 0 && !panning) {
      // The turn's drag crossing a flat panel names no row: the reader's hand is
      // on the cube.
      if (linked && !press && e.buttons) {
        hideTip();
        return;
      }
      // Not dragging: say what is under the pointer.
      const all = panels();
      const over = all.find((p) => holds(p, pointIn(p, e)));
      // A panel that cannot place a row shows no card, and says nothing about
      // it. It used to print a reason under the plot, in the engine's terms,
      // and readers could not use it; a hover that shows no card explains
      // itself, and the reason is in the book's selection chapter.
      const hit = over && mode() === "select" ? nearest(over, pointIn(over, e)) : null;
      if (hit) showTip(over, hit);
      else hideTip();
      // A slot is something to click, and the pointer says so, the way a link's
      // does. Only while no button is down, so a pan keeps its own hand.
      const onSlot = !press && slotAt(e) !== null;
      if (onSlot !== pointing) {
        if (onSlot) resting = container.style.cursor ?? "";
        container.style.cursor = onSlot ? "pointer" : resting;
        pointing = onSlot;
      }
      return;
    }
    if (panning) {
      view.panBy(e.clientX - panning.x, e.clientY - panning.y);
      panning = { x: e.clientX, y: e.clientY };
      return;
    }
    if (held < 0 || !start) return;
    const panel = panels()[held];
    if (!panel) return;
    const now = pointIn(panel, e);
    // Nothing to bound here: only whether this press is still a click.
    if (inert) {
      if (now && Math.hypot(now.x - start.x, now.y - start.y) >= MIN_DRAG) moved = true;
      return;
    }
    // A pointer dragged outside the panel keeps reading against that panel
    // rather than stopping, which is what lets a drag select up to an edge
    // without having to land exactly on it.
    if (!now) return;
    if (Math.hypot(now.x - start.x, now.y - start.y) >= MIN_DRAG) moved = true;
    if (trace) {
      const last = trace[trace.length - 1];
      if (Math.hypot(now.x - last.x, now.y - last.y) < TRACE_STEP) return;
      trace.push(now);
      showOutline(panel, trace);
      if (!applyRegion(panel, trace)) return;
      schedule();
      return;
    }
    showBand(panel, start, now);
    if (!apply(panel, start, now)) return;
    schedule();
  };
  const onUp = (e) => {
    // **A press that never moved, on a flow, is the selection's own act.** On a
    // slot it selects that place, and it has to end on the slot it began on, as
    // a button's click does. On the flow's empty space it clears, as a click on
    // empty space clears a bound on every other panel.
    if (press && e && !press.moved &&
        Math.hypot(e.clientX - press.x, e.clientY - press.y) < MIN_DRAG) {
      const slot = press.slot ? slotAt(e) : null;
      if (slot && slot.field === press.slot.field && slot.place === press.slot.place) {
        if (applySlot(slot)) schedule();
      } else if (!press.slot && press.still && clearSlots()) {
        schedule();
      }
    }
    press = null;
    // A click means one of two things, and which one is decided by what it
    // landed on. **On a mark it stamps**, because the reader pointed at a row
    // and asked for it to stay. **On empty space it clears**, which is what a
    // click has always done here and what a click on empty space does
    // everywhere else. The same reach the readout uses tells them apart, so a
    // reader who can see a tooltip can stamp exactly what it names.
    const panel = held >= 0 ? panels()[held] : null;
    const at = panel && e ? pointIn(panel, e) : null;
    if (panel && at && start && !moved &&
        Math.hypot(at.x - start.x, at.y - start.y) < MIN_DRAG) {
      const hit = mode() === "select" ? nearest(panel, at) : null;
      if (hit) {
        stamp(held, hit);
      } else if (!inert && apply(panel, start, start)) {
        // Nothing under it, so it is the clearing click. `apply` writes the
        // empty bound; without this a click that never moved reached nothing at
        // all, since every other path into `apply` is a `pointermove`.
        schedule();
      }
    }
    // A click clears the shape, exactly as it clears a bound: too few samples to
    // enclose anything is not a tiny selection, it is a reader asking for none.
    if (trace && trace.length < 3 && clearRegion()) schedule();
    held = -1;
    start = null;
    trace = null;
    moved = false;
    inert = false;
    if (panning) container.style.cursor = "grab";
    panning = null;
    hideBand();
    hideOutline();
  };
  const onLeave = () => hideTip();

  container.addEventListener("pointerdown", onDown);
  container.addEventListener("pointermove", onMove);
  container.addEventListener("pointerup", onUp);
  container.addEventListener("pointercancel", onUp);
  container.addEventListener("pointerleave", onLeave);

  return {
    destroy() {
      container.removeEventListener("pointerdown", onDown);
      container.removeEventListener("pointermove", onMove);
      container.removeEventListener("pointerup", onUp);
      container.removeEventListener("pointercancel", onUp);
      container.removeEventListener("pointerleave", onLeave);
      window.removeEventListener("scroll", placePins, true);
      window.removeEventListener("resize", placePins);
      unwatch?.();
      unpen?.();
      // The clock watcher stops itself once the last stamp goes, but a plot
      // destroyed mid-sequence would leave one frame already asked for.
      if (ticking) cancelAnimationFrame?.(ticking);
      ticking = 0;
      hideBand();
      hideOutline();
      hideTip();
      clearStamps();
    },
    opened,
    /** What the reader has caught: a count, and one page of the rows to read. */
    selection: (offset = 0) => selectedRows(req, PAGE_ROWS, offset),
    /** Whether the selection now differs from the one the sentence opened with,
     *  which is exactly what `reset` can undo. Asked of the bounds rather than
     *  the count, because two gestures leave a count that looks untouched: a
     *  click empties the selection, and a drag can catch every row. */
    changed: () => eachPlot(req.spec).some((p, i) => selects(p.brush, p.region) !== said[i]),
    /** How many rows the reader has left on the picture. */
    stamps: () => pins.length,
    clearStamps,
    /** What a plain drag does now. Zooming in switches it, because a reader who
     *  has just magnified something almost always wants to move around in it. */
    mode,
    /** Whether a drag selects on any panel here. A page of flows selects by a
     *  click on a slot, so it offers no `drag:` modes and no crosshair. */
    drags: () => panels().some(draggable),
    /** Whether this press is the selection's: a slot, or a panel a drag selects
     *  on. A page that also turns a cube gives every other press to the turn. */
    claims,
    /** The pointer the selection wants here, or `null` where it claims nothing:
     *  a hand on a slot, the open hand while panning, a crosshair to draw. */
    cursorAt: (e) => {
      if (slotAt(e) !== null) return "pointer";
      if (dragMode === "pan") return linked && !claims(e) ? null : "grab";
      return claims(e) ? "crosshair" : null;
    },
    /** The last mode that *selects*, so returning from a pan comes back to the
     *  one the reader chose rather than always to the rectangle. */
    picked: () => picked,
    setMode(next) {
      if (next === "pan" && view) dragMode = "pan";
      else dragMode = next === "lasso" ? "lasso" : "select";
      if (dragMode !== "pan") picked = dragMode;
      // The pointer says what the drag will do before the reader tries it. An
      // open hand is the universal "you can move this"; a crosshair is the
      // universal "you can draw here", for a rectangle and for a free shape
      // alike — which is why the toolbar shows which of the two is on. Where
      // no panel takes a selecting drag there is nothing to draw, so the pointer
      // stays plain until it is over a slot.
      const draws = panels().some(draggable);
      container.style.cursor = dragMode === "pan" ? "grab" : (draws ? "crosshair" : "");
      pointing = false;
    },
    reset() {
      // Back to what the sentence said, which for a bare brush is the
      // declaration rather than whatever the last drag turned it into. A traced
      // shape has no resting form to go back to — no sentence can state one — so
      // it simply goes.
      clearRegion();
      eachPlot(req.spec).forEach((p, i) => {
        if (opened[i]) p.brush = JSON.parse(JSON.stringify(opened[i]));
      });
      draw();
    },
  };
}


/**
 * Which rows a selection caught, and the values a reader would want to read.
 *
 * The point of selecting is to **extract** — to isolate a group visually and
 * then find out what is in it. Dimming does the first half; without this the
 * second half is missing, and the reader can see a group they cannot name.
 *
 * The predicate here is deliberately the same four lines the engine runs in
 * `legality::brush_keeps`, and two implementations of one rule is a drift
 * surface. It is allowed exactly one way: the count this returns is checked
 * against the marks the engine actually drew at full strength, by a test, so
 * the two cannot disagree quietly.
 *
 * Columns are the ones the sentence *maps*, not every column in the table. A
 * twelve-column CSV is unreadable as a readout, and the mapped ones are the
 * ones the reader is already looking at. A flow's columns join them, since its
 * atom names them where another plot would map them: they are where each row's
 * amount went.
 *
 * **`offset` is a window into the selection, not a second selection.** A reader
 * who catches forty rows wants all forty, and a table forty rows long would push
 * the plot off the screen — so the rows arrive a page at a time and the caller
 * turns pages. `kept` is always the whole count whatever the window shows, which
 * is what keeps the readout above the table honest.
 *
 * **A table is counted once, however many plots on a page read it.** Two plots
 * that read one table ask about the same rows, so a row is one row of the count,
 * and it is caught where every one of those plots catches it: each plot's bounds
 * and outline are one more condition on the row, as a second `brush` in one
 * sentence is. Plots that read different tables add their rows, which are
 * different rows. The header is every column any of the plots names, so each
 * value sits under its own column, and a cell whose table has no such column is
 * left empty. The count used to add every plot's rows and take the first plot's
 * header, so two plots of one table listed each row twice, and the second
 * plot's values sat under the first plot's names.
 */
export const PAGE_ROWS = 10;

/** The columns a plot's flows read, each once: a stage flow's stages, a shared
 *  flow's two columns. Empty for a plot with no flow. */
function flowColumns(plot) {
  return [...new Set((plot?.layers ?? [])
    .filter((l) => (l.transforms ?? []).includes("flow"))
    .flatMap((l) => l.flow?.stages ?? []))];
}

export function selectedRows(req, limit = PAGE_ROWS, offset = 0) {
  const result = { kept: 0, total: 0, columns: [], rows: [], shown: [], capped: false,
                   from: 0, to: 0 };
  // The plots that select, gathered by the table they read, in the order the
  // page first reaches each table.
  const tables = new Map();
  // And every table a brushed plot reads, bound or not. With nothing bound the
  // count is still out of those rows: `0 of 142 selected`, where it used to read
  // `0 of 0`, which says the plot has no rows at all.
  const brushed = new Map();
  for (const plot of eachPlot(req.spec)) {
    const bounds = (plot.brush ?? []).filter((b) => b.at || b.levels);
    // A traced outline is the other way a reader states the same predicate, and
    // it counts the same way. Fewer than three vertices enclose nothing.
    const region = plot.region?.path?.length >= 3 ? plot.region : null;
    const df = req.data?.[plot.data];
    if (df && ((plot.brush ?? []).length || region) && !brushed.has(plot.data)) {
      brushed.set(plot.data, df);
    }
    if (!bounds.length && !region) continue;
    if (!df) continue;
    if (!tables.has(plot.data)) tables.set(plot.data, { df, tests: [] });
    tables.get(plot.data).tests.push({ plot, bounds, region });
  }
  const rowsOf = (df) => Object.values(df.floats ?? {})[0]?.length
    ?? Object.values(df.strings ?? {})[0]?.length ?? 0;
  if (!tables.size) {
    for (const df of brushed.values()) result.total += rowsOf(df);
    return result;
  }

  // The columns the sentences name, in the order they name them, without
  // repeating one bound twice, and only the ones the named table has.
  const columns = [];
  const add = (df, f) => {
    if (f && !columns.includes(f) && (df.floats?.[f] || df.strings?.[f])) columns.push(f);
  };
  for (const { df, tests } of tables.values()) {
    for (const { plot, bounds, region } of tests) {
      for (const c of [plot.x, plot.y, plot.z]) add(df, c?.field);
      // A flow names its columns in the atom rather than on a channel, and they
      // are what says where each row went: without them a selected place showed
      // only the amount and the band's color column, so a row from China could
      // not be told an export from an import.
      for (const f of flowColumns(plot)) add(df, f);
      for (const c of Object.values(plot.channels ?? {})) add(df, c?.field);
      for (const layer of plot.layers ?? []) {
        for (const c of Object.values(layer.encodings ?? {})) add(df, c?.field);
      }
      for (const b of bounds) add(df, b.field);
      if (region) {
        add(df, region.x);
        add(df, region.y);
      }
    }
  }
  // Then the columns `card()` adds, in the order written (ruled 2026-12-04). A
  // second pass, so every column a plot binds comes before them even on a page
  // of several plots, as it does on the card.
  for (const { df, tests } of tables.values()) {
    for (const { plot } of tests) {
      for (const f of plot.card ?? []) add(df, f);
    }
  }

  for (const { df, tests } of tables.values()) {
    const floats = df.floats ?? {};
    const strings = df.strings ?? {};
    const value = (field, i) =>
      floats[field] ? floats[field][i] : strings[field]?.[i];
    const rows = rowsOf(df);
    // How the plot writes each column: the first of its plots that states one.
    const writeOf = (f) => {
      for (const { plot } of tests) {
        const format = formatFor(plot, f);
        if (format) return format;
      }
      return null;
    };
    const catches = ({ plot, bounds, region }, i) => bounds.every((b) => {
      // A bound on a flow's `name` names a place at any of the flow's stages, or
      // at either end of a shared flow, which is how the engine reads it: a row
      // is caught when any of those columns holds a named place.
      const places = b.field === "name" ? flowColumns(plot) : [];
      if (places.length) return places.some((c) => b.levels?.includes(value(c, i)));
      const v = value(b.field, i);
      if (b.at) return typeof v === "number" && Number.isFinite(v) && v >= b.at[0] && v <= b.at[1];
      return b.levels.includes(v);
    }) && (!region || holdsIn(region.path, value(region.x, i), value(region.y, i)));

    for (let i = 0; i < rows; i++) {
      result.total++;
      if (!tests.every((t) => catches(t, i))) continue;
      // Where this row sits in the whole selection, which is what the window is
      // cut from. Counting every kept row rather than only the shown ones is
      // what lets a page be asked for by number.
      const place = result.kept;
      result.kept++;
      if (place >= offset && place < offset + limit) {
        result.rows.push(columns.map((f) => value(f, i)));
        result.shown.push(columns.map((f) => writeValue(value(f, i), writeOf(f), df.dates?.[f])));
      }
    }
  }
  result.columns = columns;
  result.capped = result.kept > limit;
  result.from = result.rows.length ? offset + 1 : 0;
  result.to = offset + result.rows.length;
  return result;
}


/** The outlined text button: `show rows`, `clear` and `unstamp`. */
const TEXT_BUTTON =
  "font:inherit;color:inherit;background:none;border:1px solid currentColor;border-color:color-mix(in srgb, currentColor 34%, transparent);" +
  "border-radius:3px;padding:0 .5em;cursor:pointer;";

/**
 * What a selection caught: the count, `show rows`, and the table it opens, a
 * page at a time.
 *
 * Shared by the two places a selection is reported, the bar under a flat
 * brushed plot and the line under a turnable one. One copy, because the count
 * and the table make the same promise in both, and two hand-kept copies of a
 * table is how one of them quietly stops matching the other.
 *
 * @param {(offset: number) => object} selection one window of the selection,
 *   as `selectedRows` returns it
 * @returns {{readout: Element, toggle: Element, table: Element, pager: Element,
 *   show: () => object, first: () => void}} the pieces for the caller to place;
 *   `show` brings them up to date and returns the window it drew, and `first`
 *   goes back to the first page
 */
function caughtRows(selection) {
  const readout = document.createElement("span");
  readout.style.cssText = "font-variant-numeric:tabular-nums;";

  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.style.cssText = TEXT_BUTTON;

  const table = document.createElement("div");
  table.style.cssText =
    "display:none;overflow-x:auto;margin:-8px auto 12px;max-width:100%;" +
    "font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace;";

  // A page at a time, with a way to the next one. The table used to stop at a
  // dozen rows and say how many it had left out, which is honest but leaves the
  // reader with a count they cannot open. Selecting a group in order to read it
  // is the whole point of `show rows`, so the rest of the group has to be
  // reachable.
  //
  // Ten to a page rather than a dozen: the reader is counting rows against a
  // total, and tens are what a person adds up without stopping to think.
  //
  // Paging rather than a scrolling box, deliberately: a selection has no upper
  // size, and a table with one row per selected datum would grow without bound
  // in a page that also has to hold the plot.
  const pager = document.createElement("div");
  pager.style.cssText =
    "display:none;margin:-8px 0 12px;gap:.5em;align-items:center;" +
    "justify-content:center;color:inherit;" +
    "font:12px/1.6 ui-monospace,SFMono-Regular,Menlo,monospace;";
  // An arrow head is a glyph rather than a word, so it earns a label on the same
  // test the icons do: a reader can see which way it points without being told
  // what it moves. The padding and the line box are the only two things a text
  // control needs differently from an icon, so they are stated after the shared
  // rule rather than in place of it.
  const step = (glyph, says) => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = glyph;
    b.style.cssText = BUTTON_STYLE + "padding:0 .45em;line-height:1.6;";
    hoverLabel(b, says);
    return b;
  };
  const back = step("‹", "the rows before these");
  const forth = step("›", "the rows after these");
  const place = document.createElement("span");
  place.style.cssText = "font-variant-numeric:tabular-nums;";
  pager.append(back, place, forth);

  let open = false;
  let page = 0;
  const show = () => {
    const s = selection(page * PAGE_ROWS);
    readout.textContent = `${s.kept} of ${s.total} selected`;
    // Nothing to show when nothing is selected, or when everything is. The
    // button goes quiet rather than disappearing, so the line does not jump.
    const idle = s.kept === 0 || s.kept === s.total;
    toggle.disabled = idle;
    toggle.textContent = open ? "hide rows" : "show rows";
    if (!open || idle) {
      table.style.display = "none";
      pager.style.display = "none";
      return s;
    }
    // **Escaped**, for the reason the card is: a cell holding `a < b` decided
    // what the table was made of. Written as the plot writes each column (a
    // stated format, a date), aligned by what the table stored.
    const cell = (v, shown) =>
      `<td style="padding:.1em .6em;text-align:${typeof v === "number" ? "right" : "left"}">` +
      `${v === null || v === undefined ? "" : escapeText(shown)}</td>`;
    table.innerHTML =
      `<table style="margin:0 auto;border-collapse:collapse"><thead><tr>` +
      s.columns.map((c) => `<th style="padding:.1em .6em;text-align:left;` +
        `border-bottom:1px solid color-mix(in srgb, currentColor 22%, transparent);color:inherit">${escapeText(c)}</th>`).join("") +
      `</tr></thead><tbody>` +
      s.rows.map((r, ri) => `<tr>${r.map((v, ci) => cell(v, s.shown?.[ri]?.[ci] ?? v)).join("")}</tr>`).join("") +
      `</tbody></table>`;
    table.style.display = "block";
    // The line under the table says where you are in the selection rather than
    // only what was left out, and the two arrows are how you leave. It appears
    // only when there is more than one page, so a short selection reads exactly
    // as it did before.
    pager.style.display = s.capped ? "flex" : "none";
    place.textContent = `${s.from}–${s.to} of ${s.kept}`;
    back.disabled = page === 0;
    forth.disabled = s.to >= s.kept;
    return s;
  };

  const turn = (by) => {
    page = Math.max(0, page + by);
    show();
  };
  back.addEventListener("click", () => turn(-1));
  forth.addEventListener("click", () => turn(1));
  toggle.addEventListener("click", () => { open = !open; show(); });
  return { readout, toggle, table, pager, show, first: () => { page = 0; } };
}

/**
 * The bar under a brushed plot: how many rows were caught, the rows themselves
 * on demand, and a way back to nothing selected.
 *
 * The twin of `addControls`, and inserted the same way — `container.after`,
 * outside the element a redraw replaces. A plot in the cube gets an angle and a
 * reset; a brushed plot gets a count and a reset, and neither is in the
 * sentence, because reporting a selection does not change what the picture
 * claims about the data.
 */
function addSelectionBar(container, handle, view, above = []) {
  const bar = controlBar("selection");

  // A visible mode rather than a modifier nobody discovers. Plotly's modebar is
  // the proven shape here and the reason is not taste: a drag can only mean one
  // thing at a time, so the reader has to be able to see which, and change it.
  //
  // The word `drag:` stays beside the icons. An icon alone is only recognizable
  // to someone who has met it before, and the whole point of this bar is the
  // reader who has not.
  const label = document.createElement("span");
  label.textContent = "drag:";
  label.style.cssText = "color:inherit;opacity:.68;";

  // A dashed rectangle, a dashed free loop, and the four-way arrow that means
  // move — drawn rather than typed, because no font carries a lasso.
  const icon = (body) =>
    `<svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true" ` +
    `style="display:block;fill:none;stroke:currentColor;stroke-width:1.3">${body}</svg>`;
  // Each says what a *drag* will do, because that is the word the row opens
  // with and the question a reader is holding while they read three icons.
  const MODES = [
    ["select", "drag a rectangle to select rows",
      icon(`<rect x="2.5" y="4" width="11" height="8" stroke-dasharray="3 2"/>`)],
    ["lasso", "draw a free shape around the rows you want",
      icon(`<path d="M8 3.2c3.6 0 5.3 1.9 5.3 3.6 0 2.2-2.6 3.8-5.6 3.8` +
           `-2.6 0-4.9-1.2-4.9-3 0-2.3 2.4-4.4 5.2-4.4z" stroke-dasharray="3 2"/>` +
           `<path d="M4.6 10.2 3.4 13.4"/>`)],
  ];
  if (view) {
    MODES.push(["pan", "drag to move the picture",
      icon(`<path d="M8 2.2 8 13.8M2.2 8 13.8 8"/>` +
           `<path d="M8 2.2 6.4 4M8 2.2 9.6 4M8 13.8 6.4 12M8 13.8 9.6 12` +
           `M2.2 8 4 6.4M2.2 8 4 9.6M13.8 8 12 6.4M13.8 8 12 9.6"/>`)]);
  }
  const picks = MODES.map(([name, says, art]) => {
    const b = document.createElement("button");
    b.type = "button";
    b.innerHTML = art;
    b.style.cssText = BUTTON_STYLE;
    hoverLabel(b, says);
    b.addEventListener("click", () => {
      handle.setMode(name);
      render();
    });
    return [name, b];
  });

  const rows = caughtRows(handle.selection);

  const reset = document.createElement("button");
  reset.type = "button";
  reset.title = "clear the selection";
  reset.textContent = "clear";
  reset.style.cssText = TEXT_BUTTON;

  // Stamps are undone by their own control, not by `clear`. The two act on
  // different things, which is the rule the pair beside them already follows:
  // `clear` acts on the selection and `fit` on the view, and each is named for
  // what it acts on. A reader who clears a bound to read their stamped rows
  // against the whole data would lose them to any other arrangement.
  const unstamp = document.createElement("button");
  unstamp.type = "button";
  unstamp.title = "take the stamps off the plot";
  unstamp.textContent = "unstamp";
  unstamp.style.cssText = TEXT_BUTTON;
  unstamp.addEventListener("click", () => {
    handle.clearStamps?.();
    render();
  });

  // The word and its icons are one control, so they sit together rather than
  // spread across the bar's gap like three unrelated buttons.
  const group = document.createElement("span");
  group.style.cssText = "display:inline-flex;gap:.25em;align-items:center;";
  group.append(label, ...picks.map(([, b]) => b));

  // **Two rows, and which control goes in which is the point.** The four view
  // buttons are the only ones a reader meets under *every* plot in the book, so
  // they get a line of their own, first, directly under the picture. On a plain
  // plot that line is the whole bar; on this one it is the same line in the same
  // place with more beneath it. In one row they slid left and right as the
  // selection controls beside them changed width, so the button a reader wanted
  // was never twice in the same spot.
  const viewRow = controlBar("view");
  if (view) addViewControls(viewRow, view, () => render(), handle);
  // A plot that is played *and* brushed gets its transport on this same row. It
  // joins the four rather than the selection controls below, because it is the
  // medium's control like they are, and because the selection row changes width
  // as the readout counts and `unstamp` comes and goes.
  const transport = addTransport(viewRow, container, view);

  // What this plot adds for its own sake. `toggle`, `reset` and `unstamp` stay
  // one child of the row rather than three, so a narrow panel breaks after the
  // readout instead of through the middle of the button strip.
  const controls = document.createElement("span");
  controls.style.cssText = "display:inline-flex;gap:.75em;align-items:center;";
  controls.append(rows.toggle, reset, unstamp);
  // A page of flows selects by a click on a slot, so there is no drag for the
  // modes to choose between. A zoomed one still pans with a drag.
  bar.append(...(handle.drags?.() === false ? [] : [group]), rows.readout, controls);
  // `above`: what a page adds between the view row and the selection, the
  // cube's angle on a page that also turns one.
  placeBar(container, viewRow, ...above, bar);
  bar.after(rows.table);
  rows.table.after(rows.pager);

  const render = () => {
    // This function brings the whole control line up to date, so the transport's
    // button belongs in it. A selection redraws the picture, which replaces the
    // element the clock lives in, and a button still drawn from the old one would
    // tell the reader the plot was stopped while it ran.
    transport?.refresh();
    rows.show();
    for (const [name, b] of picks) {
      const on = handle.mode() === name;
      b.style.borderColor = on ? "#666" : "#ccc";
      b.style.background = on ? "#eee" : "none";
      b.style.color = on ? "#222" : "#777";
      b.setAttribute("aria-pressed", on ? "true" : "false");
    }
    // `clear` asks a different question from `show rows`: is there a bound of
    // the sentence's to go back to? It used to ask the count, and the count
    // cannot see it. A click on empty space reads `0 of N` and a drag over the
    // whole panel reads every row, and after either one the sentence's bound is
    // gone while the button that restores it was switched off.
    reset.disabled = !handle.changed();
    // Absent rather than dimmed while there is nothing stamped. `clear` and the
    // view buttons go quiet in place because a reader who has selected once will
    // select again, and a jumping line is worse than a dead button; a plot that
    // has never been stamped should not carry a word for it at all.
    const stamped = handle.stamps?.() ?? 0;
    unstamp.style.display = stamped ? "" : "none";
    unstamp.textContent = stamped === 1 ? "unstamp" : `unstamp ${stamped}`;
  };

  reset.addEventListener("click", () => { handle.reset(); render(); });
  render();
  // **The selection moving is not the same event as the reader turning a page.**
  // This is what a redraw calls, so it goes back to the first page: a new
  // selection has new rows, and page four of the last one means nothing. The
  // arrows keep their place, since they only re-show the rows.
  return () => {
    rows.first();
    render();
  };
}

/**
 * Make a plot turnable: render it into `container` and drag to rotate.
 *
 * @param {object} engine from {@link loadEngine}
 * @param {HTMLElement} container the element to draw into
 * @param {object} request the `{spec, data}` wire object
 * @param {object} [options]
 * @param {number} [options.degreesPerPixel=0.5] drag sensitivity
 * @param {(notes: string[]) => void} [options.onNotes] receives the engine's
 *   non-fatal diagnostics from the first render
 * @param {(view: {turn: number, tilt: number}) => void} [options.onView] called
 *   after every redraw with the angle now being shown
 * @returns {{destroy: () => void, view: () => ({turn, tilt}), reset: () => void,
 *   opened: {turn: number, tilt: number}}}
 */
export function attachDrag(engine, container, request, options = {}) {
  const { degreesPerPixel = 0.5, onNotes, onView, live = null, accepts = null } = options;

  // Work on a copy. Rotating a plot must not mutate the caller's spec — the
  // same object may be rendered again, statically, somewhere else on the page.
  // On a page whose flat plot is brushed the copy is the one the brush works on
  // too (`live`), so a turn keeps the selection and a selection keeps the angle.
  const req = live ?? JSON.parse(JSON.stringify(request));

  // **Every plot in the figure that has an angle**, each remembering the one its
  // own sentence asked for. A page keeps its spaces on its cells, so this is a
  // list of one for an ordinary plot and a list of cells for a composition.
  //
  // The angle a plot opened at is the angle the *sentence* asked for, not the
  // engine's default. `reset` returns there rather than to 30/25 because the
  // prose around a plot is describing the picture the author chose: a chapter
  // that turns a volcano through four views is making an argument about those
  // four, and a reset that landed somewhere else would quietly contradict the
  // paragraph beside it.
  const scenes = eachPlot(req.spec).filter(plotIsSpatial).map((plot) => {
    // Which view this plot carries: the globe's, or the cube's. Each cell
    // keeps its own kind, so a page holding one of each turns both with one
    // drag and rewrites each under its own word.
    const kind =
      plot.coord && typeof plot.coord === "object" && plot.coord.globe ? "globe"
      : "space";
    const s = plot.coord && typeof plot.coord === "object" ? plot.coord[kind] : null;
    // The globe's default view faces (0, 0), the sphere's own origin; the
    // cube's is the three-quarter view. Each falls back to its own.
    const turn0 = kind === "globe" ? 0 : DEFAULT_TURN;
    const tilt0 = kind === "globe" ? 0 : DEFAULT_TILT;
    return { plot, kind, turn: s?.turn ?? turn0, tilt: s?.tilt ?? tilt0 };
  });

  // **The gesture carries a change, not an angle**, and that is what lets one
  // drag serve a whole composition without overriding anything a cell said. Each
  // panel turns from wherever its own sentence put it, so whatever the panels
  // differed by they still differ by: a four-angle tour is still a four-angle
  // tour after it has been turned. Setting one absolute angle across the page
  // would collapse those four onto one, which is the enclosing expression
  // silently reinterpreting the inner ones that Law 6 forbids.
  const opened = scenes.length
    ? { turn: scenes[0].turn, tilt: scenes[0].tilt }
    : { turn: DEFAULT_TURN, tilt: DEFAULT_TILT };
  let dTurn = 0;
  let dTilt = 0;

  // Tilt stops at straight down and straight up, which is exactly where a written
  // `space(tilt = 90)` stops: a drag reaches every angle a sentence can name and
  // no angle it cannot. It stopped one degree short until a reader dragged to the
  // end and found 89 under a chapter that said 90 — a stop the grammar could not
  // explain, because nothing in the grammar knows about it. The stop itself
  // stays: past 90 the eye goes over the top, the scene turns over, and the axis
  // names pile onto one corner.
  //
  // The limit is **shared**: the range is the one every panel can reach. Clamping
  // each panel on its own would let the steepest hit the stop while the others
  // kept going, and they would drift apart — the one thing carrying a delta
  // exists to prevent.
  const tiltFloor = scenes.length ? Math.max(...scenes.map((s) => -90 - s.tilt)) : -90;
  const tiltCeil = scenes.length ? Math.min(...scenes.map((s) => 90 - s.tilt)) : 90;

  // What the readout says: the first scene's angle, which is *the* angle for an
  // ordinary plot and a true one for a panel of a page.
  const angle = () => ({ turn: (opened.turn + dTurn) % 360, tilt: opened.tilt + dTilt });

  let first = true;
  function draw() {
    for (const s of scenes) {
      s.plot.coord = { [s.kind]: { turn: (s.turn + dTurn) % 360, tilt: s.tilt + dTilt } };
    }
    // Mid-turn, a refusal keeps the last picture, as the brush's redraw does:
    // replacing it with the message would take the frames the brush measures.
    const { ok, notes } = redraw(engine, container, req, { keep: !first });
    if (!ok) return false;
    if (first) {
      first = false;
      if (onNotes && notes.length) onNotes(notes);
    }
    if (onView) onView(angle());
    return true;
  }

  if (!draw()) return { destroy() {}, view: angle };

  let dragging = false;
  let lastX = 0;
  let lastY = 0;
  let queued = false;

  const onDown = (e) => {
    // A press the brush beside it claims is the selection's, not the turn's.
    if (accepts && !accepts(e)) return;
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    // Capture keeps the drag alive when the pointer leaves the plot, and it is
    // an improvement rather than a requirement — dragging works without it. It
    // throws `NotFoundError` for a pointer id that is not active, which a real
    // mouse never produces but a synthetic `PointerEvent` does, so a test
    // driving the plot would otherwise raise an uncaught error mid-drag.
    try {
      container.setPointerCapture?.(e.pointerId);
    } catch {
      /* no active pointer to capture; the drag proceeds without it */
    }
  };
  const onMove = (e) => {
    if (!dragging) return;
    // **The cube follows the pointer; the camera is what moves to achieve it.**
    // Drag right and the face turned toward you goes right; drag down and it
    // tips down, opening the top of the cube. Both signs are negative against
    // the angles because `turn` and `tilt` place the *camera*, and a camera
    // walks the opposite way from the thing it looks at: step to your right and
    // the near face swings left. Driving the camera with the pointer instead is
    // a defensible reading of the same gesture and it is the rarer one — three.js,
    // plotly, Blender and matplotlib all pin the object to the pointer, and a
    // reader arrives here with that convention already in their hand.
    dTurn -= (e.clientX - lastX) * degreesPerPixel;
    // At exactly 90 the floor collapses to a line and the picture has no depth
    // to read, so the stop is a guard rail rather than a limitation.
    dTilt = Math.max(
      tiltFloor,
      Math.min(tiltCeil, dTilt + (e.clientY - lastY) * degreesPerPixel),
    );
    lastX = e.clientX;
    lastY = e.clientY;
    // Coalesce to one redraw per frame. A pointer can fire far more often than
    // the screen refreshes, and rendering per event would do work no one sees.
    if (!queued) {
      queued = true;
      requestAnimationFrame(() => {
        queued = false;
        draw();
      });
    }
  };
  const onUp = () => {
    dragging = false;
  };

  container.addEventListener("pointerdown", onDown);
  container.addEventListener("pointermove", onMove);
  container.addEventListener("pointerup", onUp);
  container.addEventListener("pointercancel", onUp);

  return {
    destroy() {
      container.removeEventListener("pointerdown", onDown);
      container.removeEventListener("pointermove", onMove);
      container.removeEventListener("pointerup", onUp);
      container.removeEventListener("pointercancel", onUp);
    },
    view: angle,
    opened,
    // Every panel back to the angle its own sentence named, which is what
    // clearing the change does — there is no per-panel state to restore.
    reset() {
      dTurn = 0;
      dTilt = 0;
      draw();
    },
  };
}

/**
 * The readout under a turnable plot: the angle it is showing, and a way back.
 *
 * Built here rather than emitted by the bindings, for the same reason `mount`
 * is: it is display, and four bindings writing the same HTML is four chances to
 * write it differently. It is also created *by script*, which means a reader
 * with no JavaScript sees no controls at all rather than a dead button beside a
 * plot that cannot move.
 *
 * It is inserted **after** the plot's container, never inside it. Every redraw
 * replaces the container's `innerHTML`, so controls placed within would be
 * destroyed by the first drag they caused.
 *
 * A turnable plot whose sentence names a brush also reports what the brush
 * caught, on a line of its own: `selection` is how to read it, and `null` on a
 * plot with no brush.
 */
function addControls(container, handle, view = null, selection = null) {
  const { bar, show } = angleBar(handle);
  // The four view buttons take the first row here for the same reason they do
  // under a brushed plot: they are the row every plot has, so they keep one
  // place under every picture. What is left below is what a cube adds, and it
  // reads as a sentence about the angle: what the angle is, and a way back to
  // the one the plot opened at.
  const viewRow = controlBar("view");
  if (view) addViewControls(viewRow, view);
  // A cube that also plays. The drag is the camera's here, so the transport is
  // the only way to hold a frame still, which makes it worth more in the cube
  // than anywhere else: a reader who wants to turn one moment has to stop the
  // clock first.
  addTransport(viewRow, container, view);

  // **A turnable plot reports its selection too** (spec §15). The drag is the
  // turn's, so none of the selection's gestures come with it: no `drag:`
  // switcher, no `clear`, since no gesture here can move the bound off the
  // sentence's, and no pointer readout or stamps, since the page cannot compute
  // where a projected row was drawn. What needs no gesture is the count and
  // `show rows`, and those are the same pieces the flat bar uses. They read the
  // sentence's bound across every frame of a played plot, as the flat count
  // does, so they are drawn once: turning the plot moves no row in or out.
  const caught = selection ? caughtRows(selection) : null;
  const line = caught ? controlBar("selection") : null;
  placeBar(container, viewRow, bar, ...(line ? [line] : []));
  if (caught) {
    line.append(caught.readout, caught.toggle);
    line.after(caught.table);
    caught.table.after(caught.pager);
    caught.show();
  }
  return show;
}

/**
 * The line that says a cube's angle: "drag to turn", the angle, and `reset`.
 * Its own function because two pages carry it: a cube's, under its view row, and
 * a page that also brushes a flat plot, above the selection's line.
 *
 * @returns {{bar: Element, show: (angles: {turn: number, tilt: number}) => void}}
 */
function angleBar(handle) {
  const bar = controlBar("view");

  const hint = document.createElement("span");
  // `turn` rather than `rotate`, for the two reasons the kernel's names follow:
  // it is the plainer English word, and it is the one the readout beside it and
  // `space(turn = )` already use, so the hint teaches the parameter instead of a
  // synonym for it. Shorter also matters here, because this bar has to fit beside
  // six controls in a panel that may be half the page wide.
  hint.textContent = "drag to turn";
  hint.style.cssText = "color:inherit;opacity:.62;";

  const readout = document.createElement("span");
  // `tabular-nums` so the numbers do not shuffle the line's width as they
  // change — a readout that jitters while you drag is harder to read than one
  // digit wider.
  readout.style.cssText = "font-variant-numeric:tabular-nums;";

  const reset = document.createElement("button");
  reset.type = "button";
  reset.textContent = "reset";
  reset.style.cssText =
    "font:inherit;color:inherit;background:color-mix(in srgb, currentColor 9%, transparent);border:1px solid currentColor;border-color:color-mix(in srgb, currentColor 30%, transparent);" +
    "border-radius:4px;padding:0 .5em;cursor:pointer;";
  reset.addEventListener("click", () => handle.reset());

  const show = ({ turn, tilt }) => {
    readout.textContent = `turn ${Math.round(turn)}° · tilt ${Math.round(tilt)}°`;
    // The button is only meaningful once the view has actually moved.
    const moved =
      Math.round(turn) !== Math.round(handle.opened.turn) ||
      Math.round(tilt) !== Math.round(handle.opened.tilt);
    reset.disabled = !moved;
    reset.style.opacity = moved ? "1" : "0.4";
    reset.style.cursor = moved ? "pointer" : "default";
  };

  bar.append(hint, readout);
  // The zoom sits between the readout and `reset`, and it is given **no drag
  // handle**. In the cube the drag is already spoken for: it turns the scene,
  // which is the whole reason this bar exists. So the buttons zoom and the
  // gesture keeps its one meaning, which is the rule the selection chapter
  // states from the other side.
  //
  // Two buttons undo something here, and each is named for *what it acts on*
  // rather than both being called reset: `fit` returns the zoom, `reset` returns
  // the angle. They are now a row apart, which says the same thing more plainly
  // than sitting them side by side did. `fit` belongs with the buttons that
  // changed the zoom, and `reset` belongs beside the readout stating the angle
  // it undoes. Pressing either still leaves the other alone, so a reader who
  // found an angle does not lose it by zooming back out.
  //
  // **The bar wraps, and must** — a panel can be half the page wide in a
  // two-across layout, and nothing may overflow. What it must not do is break
  // *between* buttons, which once left the camera stranded on a line of its own
  // while four icons sat above it. A set of controls that acts together is one
  // child of its row, not five.
  bar.append(reset);
  return { bar, show };
}

/**
 * Make one already-rendered plot turnable. This is what the emitted HTML calls,
 * and the reason each of the four bindings emits three lines rather than thirty.
 *
 * The container already holds the **static** SVG the binding rendered, and that
 * is deliberate: it is what a reader sees in a PDF, in a notebook viewer that
 * strips JavaScript, and in the moment before the engine finishes loading. This
 * function upgrades that picture in place. If it never runs, the plot stays
 * exactly the honest still image it already was, which is the same way `play`
 * degrades in print. If it runs and the engine does not arrive (no WebAssembly,
 * a failed fetch), the plot stays that still image and keeps its view buttons.
 *
 * @param {string|HTMLElement} target the container, or its id
 * @param {object} request the `{spec, data}` wire object
 * @param {object} [options]
 * @param {string|BufferSource} [options.wasm] where the engine is; a URL, a
 *   `data:` URI, or bytes
 * @returns {Promise<object|null>} the drag handle, or null if it did not attach
 */
export async function mount(target, request, options = {}) {
  const container =
    typeof target === "string" ? document.getElementById(target) : target;
  if (!container) return null;
  // **Once per container.** A host that runs a block's script a second time
  // would otherwise stack a second bar and a second drag on the same picture.
  if (container.dataset.gogMounted) return null;
  container.dataset.gogMounted = "1";
  // **Every redraw names its ids after this block**, as the binding's first
  // drawing of it did (the request's `salt`). Ids come from the drawing, and a
  // browser resolves one against the whole document, so the same plot twice on a
  // page, or in two notebooks JupyterLab holds in one document, shared its clips
  // and textures, and the second copy drew with the first's.
  if (request && container.id && !request.salt) request = { ...request, salt: container.id };
  // **Every redraw keeps the frames the readout reads** (`pointer`), as the
  // binding's first drawing had them: a panel whose marks are rows names the row
  // under the pointer, brushed or not. Off the spec, as the salt is.
  if (request && request.pointer === undefined) request = { ...request, pointer: true };

  // Two reasons to load the **engine**: a plot in the cube has an angle worth
  // dragging, and a plot that names a brush has a bound worth moving. Both
  // redraw, so both need the engine.
  const spatial = isSpatial(request?.spec);
  const brushed = hasBrush(request?.spec);

  // **Zoom is not one of them, and it used to be stuck behind them.** Looking
  // closer scales the `viewBox` and recomputes nothing, so it needs no engine at
  // all — 65 KB of this module against 861 KB of WebAssembly. A flat plot was
  // returning here with no controls because the question asked was *do you need
  // the engine*, which is the right question for the drag and the wrong one for
  // the buttons. Every plot can be looked at closely; only some can be turned.
  //
  // `fit` and not `reset`, and the cube's own chapter says why: there are two
  // buttons there **because they undo different things** — `fit` returns the
  // zoom, `reset` returns the angle. A flat plot has no angle, so a second
  // button would undo nothing distinct.
  // **A flat plot never reaches the engine, and now never loads it either.**
  // Looking closer needs no spec and no data — `mountView` takes a container and
  // stops — so this delegates rather than duplicating it, and a binding emitting
  // a flat plot can name `view.js` alone and leave this file behind.
  if (!spatial && !brushed) {
    // A plain plot handed its table reads the row under the pointer; one handed
    // none (an older block) keeps the view alone, as it always had.
    const handle = request?.data
      ? mountReadout(container, request, options)
      : mountView(container, options);
    if (handle) {
      container.dataset.gogBuild = BUILD;
      return { ...handle, opened: [] };
    }
    return null;
  }

  // **A brushed polar plot holds its selection still**, as a turnable plot does:
  // the selection the sentence names, its count and `show rows`, and no drag, no
  // `drag:` switcher and no `clear`, since no gesture here can move the bound.
  // A band would be read along straight axes while the plot draws `x` as an
  // angle and `y` as a distance, so a band over the right half of the circle
  // caught rows drawn on the left. It needs no engine: nothing here redraws.
  // Everything else is the view the same plot has unbrushed, `mountView`'s own,
  // so zoomed in, a drag pans; built beside it, a zoomed polar plot could not be
  // moved at all.
  if (!spatial && eachPlot(request?.spec)
    .every((p) => !p.brush?.length || (plotIsPolar(p) && !plotIsFlow(p)))) {
    const caught = caughtRows((offset) => selectedRows(request, PAGE_ROWS, offset));
    const line = controlBar("selection");
    line.append(caught.readout, caught.toggle);
    const handle = mountView(container, options, [line, caught.table, caught.pager]);
    if (!handle) return null;
    caught.show();
    container.dataset.gogBuild = BUILD;
    return { ...handle, opened: [] };
  }

  // **The engine is waited for on its own, so the buttons outlive it.** Neither
  // the picture nor the view asks the engine anything. A host that refuses
  // WebAssembly, or a fetch that fails, leaves the plot the still picture it
  // already was, with the view every plot has. Caught together with the drawing
  // below, a missing engine also took the buttons away.
  let engine;
  try {
    engine = await engineFor(options.wasm);
  } catch (e) {
    return fallBack(container, options, e);
  }

  try {
    // A brush without a cube: the selection is the only thing to move, so there
    // is no angle readout and no reset-the-view bar. `crosshair` says the panel
    // is the thing to drag, where `grab` says the scene is.
    if (!spatial) {
      let show = () => {};
      const view = attachView(container, options);
      const handle = attachBrush(engine, container, request, {
        ...options,
        view,
        onSelect: () => show(),
      });
      if (options.controls !== false) show = addSelectionBar(container, handle, view);
      show();
      // A crosshair says "draw here", which a page of flows does not take.
      container.style.cursor = handle.drags() ? "crosshair" : "";
      // **Asked again on every move with no button down**, panel by panel: a
      // crosshair only where a drag can bound something, the plain arrow over a
      // panel that shows the page's selection without being able to move it, and
      // over the margins, where a press does nothing.
      const pointer = (e) => {
        if (!e.buttons) container.style.cursor = handle.cursorAt(e) ?? "";
      };
      container.addEventListener("pointermove", pointer);
      const destroy = handle.destroy;
      handle.destroy = () => {
        container.removeEventListener("pointermove", pointer);
        destroy();
      };
      container.dataset.gogInteractive = "true";
      container.dataset.gogBuild = BUILD;
      return handle;
    }
    // **A cube beside a brushed flat plot: both gestures, one page.** A drag
    // that starts on a panel the selection takes moves the brush, and any other
    // drag turns the cube. One request carries both, so each redraw keeps the
    // other's state, and the engine dims in the cube whatever the flat plot
    // selects (the cube's `brush()` joins the page's selection). One view, so
    // a stamp follows the picture through a turn as it does through a zoom.
    if (eachPlot(request?.spec).some((p) => p.brush?.length && takesDrag(p))) {
      return linked(engine, container, request, options);
    }
    // `show` is created before the handle exists but is only ever called from
    // `onView`, which cannot fire until `attachDrag`'s first draw — so the
    // forward reference is safe and saves attaching the controls twice.
    let show = () => {};
    // A cube redraws by replacing the container's contents on every drag, which
    // throws the `viewBox` away with the old element — so the zoom has to be
    // re-applied after each draw or the first turn would snap it back to fit.
    // `onView` fires after the draw, which is the one place that is true.
    const view = attachView(container, options);
    const handle = attachDrag(engine, container, request, {
      ...options,
      onView: (angles) => {
        view.apply();
        show(angles);
      },
    });
    // A turnable plot that names a brush draws its selection and keeps the drag
    // for the turn; the line under the angle says what the bound caught.
    const caught = brushed ? (offset) => selectedRows(request, PAGE_ROWS, offset) : null;
    if (options.controls !== false) show = addControls(container, handle, view, caught);
    show(handle.view());
    // A page that turns a cube may also hold flat plots whose marks are rows;
    // their frames are redrawn with the cube's, and the readout names their rows.
    attachReadout(container, request);
    container.style.cursor = "grab";
    container.dataset.gogInteractive = "true";
    container.dataset.gogBuild = BUILD;
    return handle;
  } catch (e) {
    // Never let a failure cost the reader the picture, or the buttons. The
    // static SVG is already on the page and stays there.
    return fallBack(container, options, e);
  }
}

/**
 * A page that turns a cube and brushes a flat plot (`mount`'s branch for it).
 * The brush claims the presses on its panels and its slots; the turn takes the
 * rest. Controls: the view row, the cube's angle, then the selection's line,
 * under one wrapper. The handle is the turn's, with the selection's beside it.
 */
function linked(engine, container, request, options) {
  const live = JSON.parse(JSON.stringify(request));
  const view = attachView(container, options);
  let showSelection = () => {};
  let showAngle = () => {};
  const brush = attachBrush(engine, container, request, {
    ...options,
    view,
    live,
    linked: true,
    onSelect: () => showSelection(),
  });
  const turn = attachDrag(engine, container, request, {
    ...options,
    live,
    accepts: (e) => !brush.claims(e),
    onView: (angles) => {
      view.apply();
      showAngle(angles);
    },
  });
  if (options.controls !== false) {
    const angle = angleBar(turn);
    showAngle = angle.show;
    showSelection = addSelectionBar(container, brush, view, [angle.bar]);
  }
  showSelection();
  showAngle(turn.view());
  // **One owner for the pointer's shape**, asked of the brush on every move with
  // no button down: a crosshair where a drag selects, the open hand elsewhere,
  // since everywhere else a drag turns the cube.
  const pointer = (e) => {
    if (e.buttons) return;
    container.style.cursor = brush.cursorAt(e) ?? "grab";
  };
  container.addEventListener("pointermove", pointer);
  container.style.cursor = "grab";
  container.dataset.gogInteractive = "true";
  container.dataset.gogBuild = BUILD;
  return {
    ...turn,
    brush,
    selection: brush.selection,
    destroy() {
      container.removeEventListener("pointermove", pointer);
      brush.destroy();
      turn.destroy();
    },
  };
}

/**
 * A plot whose engine could not start stays the still picture it already is,
 * with the view every plot has, and **says so on the page**.
 *
 * It used to say so only in the console, and kept `data-gog-interactive="true"`
 * from the view's buttons, so a reader saw a cube that would not turn and
 * nothing to tell them why, and a check of the page could not tell a fallen-back
 * plot from a working one. The note is one line under the picture; the error
 * is its tooltip, for whoever is debugging the page.
 */
function fallBack(container, options, err) {
  console.warn("gog: interactive engine unavailable, plot stays static —", err);
  const note = document.createElement("div");
  note.className = "gog-static-note";
  note.textContent = "A still picture: this page could not start gog's engine, so the plot cannot be turned or brushed here.";
  note.title = String(err && err.message ? err.message : err);
  note.style.cssText =
    "font:12px/1.6 ui-monospace,SFMono-Regular,Menlo,monospace;color:inherit;" +
    "opacity:.75;text-align:center;margin:0 0 12px;";
  let handle = null;
  try {
    handle = mountView(container, options, [note]);
  } catch (_) {
    handle = null;
  }
  // The view was already there (the engine loaded and the drawing failed), or
  // the host turned the controls off: the note goes beside the picture.
  if (!handle && container.parentNode && !note.parentNode) {
    container.parentNode.insertBefore(note, container.nextSibling);
  }
  container.dataset.gogInteractive = "static";
  container.dataset.gogBuild = BUILD;
  return handle ? { ...handle, opened: [] } : null;
}
