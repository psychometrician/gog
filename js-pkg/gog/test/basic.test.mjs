// Basic sanity test for the JavaScript binding.
//
//     node --test js-pkg/gog/test/
//
// The mirror of `py-pkg/gog/tests/test_basic.py` and `r-pkg/gog/tests/test_basic.R`:
// does a sentence reach the engine, does the engine draw it, and do the refusals
// refuse. It loads the package from source and finds `gog-cli` the way a user's
// first plot would.
//
// The checks that are *this binding's own* are the ones spec §8 decided: the four
// words that spell the four operators, the mandatory accessor, the options
// object, and the table name JavaScript cannot read off a variable.

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import nodePath from "node:path";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  ENGINE_PLATFORMS,
  Query,
  checked_engine,
  engine_version_note,
  find_gog_cli,
  platform_package,
  wirePayload,
} from "../src/render.js";
import { KERNEL_NAME, jupyterDataDir, main as jupyterMain } from "../src/jupyter.js";

import {
  GogError,
  query,
  across,
  area,
  bar,
  bin,
  bounds,
  card,
  cumulative,
  partition,
  flow,
  layout,
  cluster,
  label,
  box,
  col,
  color,
  colour,
  confidence,
  count,
  data,
  dodge,
  median,
  quantile,
  deviation,
  standard_error,
  beside,
  below,
  down,
  facet,
  interval,
  layer,
  line,
  map,
  mean,
  sum,
  ordered,
  order,
  palette,
  pattern,
  jitter,
  path,
  play,
  brush,
  plot,
  point,
  density,
  polar,
  nest,
  network,
  edge,
  opacity,
  size,
  globe,
  proportion,
  group,
  render_svg,
  save,
  ribbon,
  rule,
  save_gif,
  save_json,
  save_png,
  save_svg,
  shape,
  range,
  smooth,
  smooth_band,
  space,
  stack,
  repel,
  floor,
  contour,
  step,
  straight,
  straight_band,
  style,
  theme,
  text,
  title,
  subtitle,
  caption,
  x,
  x_label,
  y,
  y_label,
  z,
  zone,
  surface,
  html_block,
  svg_block,
  show,
  to_wire,
  color_label,
  size_label,
  shape_label,
  pattern_label,
  opacity_label,
} from "../src/index.js";
import * as gog from "../src/index.js";

const df = {
  x: [1, 2, 3, 4, 5],
  y: [2.5, 3.1, 1.8, 4.0, 3.5],
  group: ["A", "B", "A", "B", "A"],
};
const bars = { category: ["A", "B", "C"], value: [10, 25, 15] };
const gaps = { a: [1, null, 3, 4], b: [2, 2.5, null, 4.5] };

function refuses(thunk, fragment) {
  assert.throws(thunk, (error) => {
    assert.ok(error instanceof GogError, `not a GogError: ${error}`);
    assert.match(error.message, /gog:/, "a refusal says `gog:`");
    if (fragment) assert.match(error.message, fragment);
    return true;
  });
}

// ---------------------------------------------------------------------------
// The four words — `+`, `*`, `|`, `/` in a language that cannot spell them
// ---------------------------------------------------------------------------

test("the comma is `+`: atoms accumulate left to right", () => {
  const p = plot(data(df), point, x(col.x), y(col.y));
  assert.equal(p.spec.layers.length, 1);
  assert.equal(p.spec.layers[0].mark, "point");
  // Written *after* the mark, so they are that layer's — position decides
  // scope, and the comma changes none of that.
  assert.equal(p.spec.layers[0].encodings.x.field, "x");
  assert.equal(p.spec.layers[0].encodings.y.field, "y");
  assert.equal(p.spec.x, null);
});

test("position decides scope, and the comma reads the same way `+` does", () => {
  const before = plot(data(df), x(col.x), y(col.y), point);
  assert.equal(before.spec.x.field, "x");
  assert.deepEqual(before.spec.layers[0].encodings, {});
});

test("layer() is `*`: a mark with its transforms", () => {
  const p = plot(data(bars), layer(bar, mean), x(col.category), y(col.value));
  assert.deepEqual(p.spec.layers[0].transforms, ["mean"]);
});

test("layer() nests, so `*` binding tighter than `+` is visible", () => {
  // `bar * bin + color(g)` in R: the transform is inside the mark, the channel
  // beside it. Nesting says that where a precedence rule had to be known.
  const p = plot(data(df), layer(bar, bin), x(col.x), color(col.group));
  assert.deepEqual(p.spec.layers[0].transforms, ["bin"]);
  assert.equal(p.spec.layers[0].encodings.color.field, "group");
  assert.deepEqual(p.spec.channels, {});
});

test("`text * repel` separates a label crowd and keeps every label", () => {
  // The fourth offset, and the one that moves ink (spec §5). `dodge`, `stack`
  // and `jitter` resolve marks that share a *position*; a label is as wide as
  // the word it draws, so two labels overlap where their points never did.
  const crowd = {
    px: [5, 5, 5, 5, 5, 5],
    py: [5, 5, 5, 5, 5, 5],
    who: ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"],
  };
  const labelAt = (svg) =>
    [...svg.matchAll(/<text x="([0-9.-]+)" y="([0-9.-]+)" fill="[^"]*" fill-opacity=/g)]
      .map((m) => [Number(m[1]), Number(m[2])]);

  const plain = labelAt(render_svg(plot(data(crowd), text, x(col.px), y(col.py), label(col.who))));
  assert.equal(new Set(plain.map(String)).size, 1, "six coincident rows, one place");

  const spec = plot(data(crowd), layer(text, repel), x(col.px), y(col.py), label(col.who));
  const svg = render_svg(spec);
  const moved = labelAt(svg);
  assert.equal(moved.length, 6, "repel must draw every label, never leave one out");
  for (let i = 0; i < 6; i += 1) {
    for (let j = i + 1; j < 6; j += 1) {
      const apart = Math.max(Math.abs(moved[i][0] - moved[j][0]), Math.abs(moved[i][1] - moved[j][1]));
      assert.ok(apart > 7, `repel left labels ${i} and ${j} on top of each other`);
    }
  }
  // One specification is one picture, however the placement anneals.
  assert.equal(svg, render_svg(spec), "repel must render identically every run");
  // A label pushed clear of its dot keeps a line back to it. Six names ring
  // their shared point at resting distance, so none travels; it takes a deeper
  // crowd, whose outer ranks are held off by the inner ones, to earn the
  // connector.
  const deep = {
    px: Array(14).fill(5),
    py: Array(14).fill(5),
    who: [..."ABCDEFGHIJKLMN"].map((c) => `crew ${c}`),
  };
  const deepSvg = render_svg(plot(data(deep), layer(text, repel), x(col.px), y(col.py), label(col.who)));
  assert.match(deepSvg, /stroke-width="0.7"/, "a travelled label should keep its leader");
  // It is `text`-only, and each refusal names the offset that fits.
  refuses(() => render_svg(plot(data(crowd), layer(point, repel), x(col.px), y(col.py))), /jitter/);
  refuses(() => render_svg(plot(data(crowd), layer(bar, repel), x(col.who), y(col.py))), /dodge/);
});

test("across() and down() are `|` and `/`", () => {
  const p = plot(data(df), point, x(col.x), y(col.y), across(col.group));
  assert.deepEqual(p.spec.facet, { col: "group", row: null });

  const grid = plot(data(df), point, x(col.x), y(col.y), across(col.group), down(col.group));
  assert.deepEqual(grid.spec.facet, { col: "group", row: "group" });
});

// The cube takes a facet too, one projected box per panel. Refused as "not drawn
// yet" until 2026-07-28, when it turned out the renderer had always built its
// scene from the panel's own rectangle and only the check said otherwise.
test("a faceted cube projects one scene per panel", () => {
  const cubes = { ...df, z: [1, 5, 2, 6, 3] };
  const svg = render_svg(
    plot(data(cubes), point, x(col.x), y(col.y), z(col.z), across(col.group)),
  );
  const count = (needle) => svg.split(needle).length - 1;
  assert.equal(count('fill="#f5f5f8"'), 2, "one panel per level of `group`");
  assert.equal(count('stroke="#d8d8de"'), 2, "and each panel projects its own cube");
});

// The darker edges are the three the numbers are written along. They were the
// three from the cube's back corner, which all start at one point.
test("the cube darkens the three edges its numbers are written along", () => {
  const svg = render_svg(plot(data({ ...df, z: [1, 5, 2, 6, 3] }), point, x(col.x), y(col.y), z(col.z)));
  const dark = svg.match(/<g stroke="#9a9aa4" stroke-width="1.4"[\s\S]*?<\/g>/)[0];
  const starts = [...dark.matchAll(/x1="[0-9.]+" y1="[0-9.]+"/g)].map((m) => m[0]);
  assert.equal(starts.length, 3);
  assert.ok(new Set(starts).size > 1, `${starts}`);
});

// A log `z` draws in the cube, ticked on the log scheme as `x` and `y` are. It was
// refused as unbuilt until 2026-11-12. Five values a factor of ten apart put a
// tick at 100 and at 10K; a linear axis over the same values ticks in thousands.
test("a log z draws in the cube, ticked on the log scheme", () => {
  const logz = { a: [1, 2, 3, 4, 5], b: [2, 4, 1, 5, 3], v: [1, 10, 100, 1000, 10000] };
  const svg = render_svg(plot(data(logz), point, x(col.a), y(col.b), z(col.v, { scale: "log" })));
  assert.ok(svg.includes(">100<") && svg.includes(">10K<"), "ticks at 100 and 10K");
});

test("wrap folds the line of panels, and the word says which way it runs", () => {
  const wrapped = plot(data(df), point, x(col.x), y(col.y), across(col.group, { wrap: 4 }));
  assert.deepEqual(wrapped.spec.facet, { col: "group", row: null, wrap: 4 });

  const down4 = plot(data(df), point, x(col.x), y(col.y), down(col.group, { wrap: 4 }));
  assert.deepEqual(down4.spec.facet, { col: null, row: "group", wrap: 4 });

  // No `wrap` written, nothing on the wire — an unwrapped facet is unmoved.
  assert.deepEqual(
    plot(data(df), point, x(col.x), y(col.y), across(col.group)).spec.facet,
    { col: "group", row: null }
  );

  refuses(() => across(col.group, { wrap: 2.5 }), /whole number/);
  refuses(() => across(col.group, { wrap: true }), /whole number/);
  refuses(() => across(col.group, { ncol: 4 }), /\{ wrap, within \}/);
});

test("a free scale is fitted per panel, and only the axis that asked", () => {
  const free = { x: [1, 2, 1, 2, 1, 2], y: [1, 2, 100, 200, 10, 20],
                 g: ["a", "a", "b", "b", "c", "c"] };
  const shared = render_svg(plot(data(free), point, x(col.x), y(col.y), across(col.g)));
  const freed = render_svg(
    plot(data(free), point, x(col.x), y(col.y, { free: true }), across(col.g))
  );
  // Shared, the axis spans 1..200 and never ticks 20; freed, each panel does.
  assert.ok(!shared.includes(">20</text>"));
  assert.ok(freed.includes(">200</text>") && freed.includes(">20</text>"));

  refuses(
    () => render_svg(plot(data(free), point, x(col.x), y(col.y, { free: true }))),
    /one panel/
  );
  refuses(
    () => render_svg(plot(data(free), point, x(col.x),
                          y(col.y, { limits: [0, 300], free: true }), across(col.g))),
    /one scale per panel/
  );
  refuses(() => y(col.y, { free: "yes" }), /true or false/);
  // Every channel takes `free` and forwards it, so the engine's refusal is the one
  // a reader meets rather than "has no `free`", and it names the flag without any
  // one binding's spelling of it.
  refuses(
    () => render_svg(plot(data(free), point, x(col.x), y(col.y),
                          color(col.g, { free: true }), across(col.g))),
    /`color\(g\)` cannot be freed[\s\S]*Write `free` on a position/
  );
  refuses(() => color(col.g, { free: "yes" }), /`y\(col\.<name>, \{ free: true \}\)` frees y/);
});

test("wrap draws one panel per level and names every one", () => {
  const levels = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"];
  const wide = {
    x: levels.flatMap(() => [0, 1]),
    y: levels.flatMap((_, i) => [i * 2, i * 2 + 1]),
    g: levels.flatMap((level) => [level, level]),
    h: levels.flatMap(() => ["u", "v"]),
  };
  const svg = render_svg(
    plot(data(wide), point, x(col.x), y(col.y), across(col.g, { wrap: 4 }))
  );
  // Ten levels are ten panels, not the 4 x 3 rectangle's twelve cells: the slack
  // the fold left over is not a combination, so nothing is drawn there.
  assert.equal(svg.match(/fill="#f5f5f8"/g).length, 10);
  for (const level of levels) {
    assert.ok(svg.includes(`>${level}</text>`), `wrapped panel ${level} needs its own name`);
  }
  assert.notEqual(
    svg,
    render_svg(plot(data(wide), point, x(col.x), y(col.y), down(col.g, { wrap: 4 })))
  );
  refuses(
    () =>
      render_svg(
        plot(data(wide), point, x(col.x), y(col.y), across(col.g, { wrap: 2 }), down(col.h))
      ),
    /Drop `wrap`/
  );
});

test("within nests a split: the pairs that exist, one line per group", () => {
  const nest = {
    x: [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1],
    y: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    g: [..."ppqqrrssttuu"],
    k: [..."AAAAAABBCCCC"],
  };
  const nested = render_svg(
    plot(data(nest), point, x(col.x), y(col.y), across(col.g, { within: col.k }))
  );
  // Six pairs exist, so six panels; the crossing of the same columns draws all 18.
  assert.equal(nested.match(/fill="#f5f5f8"/g).length, 6);
  const crossed = render_svg(
    plot(data(nest), point, x(col.x), y(col.y), across(col.g), down(col.k))
  );
  assert.equal(crossed.match(/fill="#f5f5f8"/g).length, 18);
  for (const name of ["A", "B", "C"]) {
    assert.equal(nested.split(`>${name}</text>`).length - 1, 1, `${name} named once`);
  }
  assert.notEqual(
    nested,
    render_svg(plot(data(nest), point, x(col.x), y(col.y), down(col.g, { within: col.k })))
  );
  refuses(
    () => render_svg(plot(data(nest), point, x(col.x), y(col.y), across(col.k, { within: col.g }))),
    /occurs with two values/
  );
  refuses(
    () =>
      render_svg(
        plot(data(nest), point, x(col.x), y(col.y), across(col.g, { within: col.k }), down(col.k))
      ),
    /already cross/
  );
  refuses(() => across(col.g, { inside: col.k }), /\{ wrap, within \}/);
});

test("facet() exists only to say where it went", () => {
  refuses(() => facet(col.group), /across\(col\.group\)/);
  refuses(() => facet(col.group), /down\(col\.group\)/);
});

test("Law 6: a sub-expression means the same thing in every sentence", () => {
  const piled = layer(point, bin, stack);
  const one = plot(data(df), piled, x(col.x));
  const two = plot(data(df), piled, x(col.y));
  assert.deepEqual(one.spec.layers[0].transforms, ["bin", "stack"]);
  assert.deepEqual(two.spec.layers[0].transforms, ["bin", "stack"]);
  // The second sentence must not have grown the first one's layer.
  assert.equal(one.spec.layers.length, 1);
  assert.notEqual(one.spec.layers[0], two.spec.layers[0]);
});

test("a layer holds a mark and its transforms, and says so otherwise", () => {
  refuses(() => layer(bin, bar), /starts with a mark/);
  refuses(() => layer(bar, color(col.group)), /joins the sentence/);
  refuses(() => layer(), /how JavaScript spells/);
});

// ---------------------------------------------------------------------------
// Capture — `col.name` is a column, everything else is a value
// ---------------------------------------------------------------------------

test("a channel takes a column, never a value", () => {
  refuses(() => x("gdp"), /x\(col\.gdp\)/);
  refuses(() => color("red"), /style\(\{ color: "red" \}\)/);
  refuses(() => color([1, 2, 3]), /values/);
  refuses(() => x(col), /accessor/);
  refuses(() => x(42), /takes a column/);
});

test("a setting takes a value, never a column — the same rule from the other side", () => {
  refuses(() => style({ color: col.group }), /that is a channel: `color\(col\.group\)`/);
  refuses(() => style({ nonsense: 1 }), /is not a setting/);
  refuses(() => style({}), /sets nothing/);
});

test("one spelling of English, and the refusal names which", () => {
  // A reader arriving from ggplot2 types `colour` because there it works, so
  // the refusal names the word to write rather than listing every setting.
  for (const [british, american] of [
    ["colour", "color"],
    ["border_colour", "border_color"],
    ["centre", "center"],
  ]) {
    refuses(
      () => style({ [british]: "red" }),
      new RegExp(`gog spells it \`${american}\`[\\s\\S]*ggplot2`)
    );
  }
  refuses(() => colour(col.species), /gog spells it `color\(col\.<name>\)`/);
});

test("col spells a name JavaScript cannot write bare", () => {
  assert.equal(x(col["life exp"]).fields.field, "life exp");
  refuses(() => col(), /not a function/);
});

// ---------------------------------------------------------------------------
// A named argument is one trailing options object
// ---------------------------------------------------------------------------

test("positional stays positional, named joins one object", () => {
  assert.equal(x(col.x, { scale: "log" }).fields.scale, "log");
  assert.equal(x(col.x, "log").fields.scale, "log");
  assert.equal(x(col.x, { scale: "log", base: 2 }).fields.base, 2);
  assert.equal(bin(30).fields.bins, 30);
  assert.equal(bin({ width: 5 }).fields.width, 5);
  assert.equal(space(45, 20).fields.tilt, 20);
  assert.equal(polar(90).fields.start, 90);
  assert.equal(box("range").fields.box.whiskers, "range");
  // The whisker rule is one of two words. The refusal naming them was untested
  // in all four suites until 0.0.4, which is how R's copy of this message
  // shipped for several releases writing `--` where the other three wrote a
  // dash. A message nothing triggers is a message nothing checks.
  assert.throws(() => box("middle"), /is either/);

  // `GOG_STRICT=0` does not reach a refusal raised while the atom is built, and
  // the manual says so, so the claim is pinned rather than left to reasoning. The
  // switch trades a refusal for a picture; there is no picture on offer when the
  // atom was never built, and downgrading could only invent a value gog was not
  // given. What would break this is moving such a check into the engine, where
  // the switch does reach it — which is exactly the refactor the ruling declines.
  const before = process.env.GOG_STRICT;
  process.env.GOG_STRICT = "0";
  try {
    assert.throws(() => box("middle"), /gog:/);
    assert.throws(() => deviation(-1), /gog:/);
  } finally {
    if (before === undefined) delete process.env.GOG_STRICT;
    else process.env.GOG_STRICT = before;
  }
});

test("an unknown key is refused, not ignored", () => {
  refuses(() => x(col.x, { scal: "log" }), /has no `scal`/);
  refuses(() => bin({ bins: 10, width: 5 }), /either `bins` or `width`/);
  refuses(() => x(col.x, { scale: "logarithmic" }), /is not a scale/);
  refuses(() => x(col.x, { scale: "log", base: 0.5 }), /greater than 1/);
  // The options objects read outside `readArgs` refuse a misspelt key the same
  // way. Each of these drew without the setting, and said nothing.
  const t = { a: [1, 2, 3], b: [3, 4, 5], c: ["x", "y", "z"] };
  const p = plot(data(t, { name: "t" }), point, x(col.a), y(col.b));
  refuses(() => data(t, { nmae: "t" }), /`data\(\)` has no `nmae` — it takes `name`/);
  refuses(() => query(new DatabaseSync(":memory:"), "SELECT 1 AS a", { nmae: "q" }),
    /`query\(\)` has no `nmae`/);
  refuses(() => cluster(col.a, { ovr: col.c }), /`cluster\(\)` has no `ovr` — it takes `over`/);
  refuses(() => save_png(p, `${os.tmpdir()}/gog-key.png`, { scal: 2 }), /`save_png\(\)` has no `scal`/);
  refuses(() => save_gif(p, `${os.tmpdir()}/gog-key.gif`, { scal: 1 }), /`save_gif\(\)` has no `scal`/);
  assert.ok(cluster(col.a, { over: col.c }) && cluster({ over: col.c }));
});

// Every argument is read or refused (ruled 2026-12-11). JavaScript passes an
// extra argument to nothing, and a value given twice used to keep the later one,
// so each of these drew without a word. The other three bindings refuse the same
// calls in their own language.
test("a value given twice, or an argument too many, is refused", () => {
  const t = { a: [1, 2, 3], b: [3, 4, 5], c: ["x", "y", "z"] };
  const p = plot(data(t, { name: "t" }), point, x(col.a), y(col.b));
  refuses(() => bin(10, { bins: 20 }), /`bin\(\)` was given `bins` twice/);
  refuses(() => bin({ bins: 10 }, { bins: 20 }), /`bin\(\)` was given `bins` twice/);
  refuses(() => space(10, { turn: 45 }), /`space\(\)` was given `turn` twice/);
  refuses(() => x(col.a, "log", { scale: "linear" }), /`x\(\)` was given `scale` twice/);
  refuses(() => order(col.a, col.b, { desc: true }), /`order\(\)` was given `desc` twice/);
  refuses(() => title("A", "B"), /`title\(\)` takes one argument, and was also given the text "B"/);
  refuses(() => y_label("A", "B"), /`y_label\(\)` takes one argument/);
  refuses(() => palette("soft", "warm"), /`palette\(\)` takes one argument/);
  refuses(() => style({ color: "red" }, { size: 2 }), /Every setting goes in the one object/);
  refuses(() => layout(col.a, col.b, col.c), /`layout\(\)` takes two arguments, and was also given `col.c`/);
  refuses(() => cluster(col.a, 5), /`cluster\(\)` takes its settings by name, in one object/);
  refuses(() => data(t, 5), /`data\(\)` takes its settings by name, in one object/);
  refuses(() => across(col.c, {}, 5), /`across\(\)` takes two arguments/);
  refuses(() => render_svg(p, { width: 900 }), /theme\(\{ width: 900 \}\)/);
  refuses(() => html_block(p, 5), /`html_block\(\)` takes one argument/);
  refuses(() => save_svg(p, `${os.tmpdir()}/gog-extra.svg`, { width: 9 }), /`save_svg\(\)` takes two arguments/);
  refuses(() => find_gog_cli("x"), /`find_gog_cli\(\)` takes no arguments/);
  // What still draws: one value per name, and a table's name as text.
  assert.equal(bin({ bins: 20 }).fields.bins, 20);
  assert.equal(data(t, "t").fields.name, "t");
  assert.ok(render_svg(p).startsWith("<svg"));
});

// A brush takes one column by position, and `at` by name, the same words in all
// four bindings (ruled 2026-12-11). `brush(col.gdp, col.life, { at: … })` used to
// drop `life` without a word.
test("brush takes one column, and at by name", () => {
  refuses(() => brush(col.gdp, col.life, { at: [1, 2] }),
    /Write a second brush for it: `brush\(col.gdp, \{ at: … \}\), brush\(col.life, \{ at: … \}\)`/);
  refuses(() => brush(col.gdp, col.life), /takes one column, and was also given `col.life`/);
  refuses(() => brush(col.gdp, [1, 2]), /`at` is written by name: `brush\(col.gdp, \{ at: … \}\)`/);
  refuses(() => brush(col.gdp, { at: [1, 2] }, { at: [3, 4] }), /was given `at` twice/);
  assert.deepEqual(brush(col.gdp, { at: [1, 2] }).fields.at, [1, 2]);
});

// `category` is the third scale chosen from the column's *type*, and since
// 2026-07-28 the third that may be said out loud for nothing — the allowance
// `linear` has on a number and `time` has on a date (spec §10). It may not
// contradict the column, though: a scale says how a measured column is placed,
// and whether an axis measures at all is the column's type (§18).
test("`category` may be said on a text column, and refused on a number", () => {
  const t = { place: ["a", "b", "c"], life: [4, 5, 6], gdp: [1, 2, 3] };
  const plain = render_svg(plot(data(t), layer(bar, mean), x(col.place), y(col.life)));
  const said = render_svg(
    plot(data(t), layer(bar, mean), x(col.place, { scale: "category" }), y(col.life))
  );
  assert.equal(said, plain, "saying it out loud must draw the same plot");

  refuses(
    () => render_svg(plot(data(t), point, x(col.gdp, { scale: "category" }), y(col.life))),
    /Store `gdp` as a categorical column/
  );
});

test("an atom that takes nothing says so when called", () => {
  refuses(() => mean(), /takes no parameters/);
  refuses(() => point(), /takes no parameters/);
});

test("bounds names columns in every argument, and reads like the rest", () => {
  const atom = bounds(col.lo, col.hi, { start: col.a, end: col.b });
  assert.equal(atom.fields.lower, "lo");
  assert.equal(atom.fields.end, "b");
  refuses(() => bounds(), /needs column names/);
  // The first pair by position, the second by name, in all four bindings.
  refuses(() => bounds(col.lo, col.hi, col.a, col.b), /\{ start: col\.a, end: col\.b \}/);
  refuses(() => bounds(col.lo, col.hi, col.a), /at most two columns by position/);
});

// ---------------------------------------------------------------------------
// The table, and the name JavaScript cannot read off a variable
// ---------------------------------------------------------------------------

test("one table needs no name", () => {
  const p = plot(data(df), point, x(col.x), y(col.y));
  assert.equal(p.spec.data, "data");
  assert.deepEqual(Object.keys(p.frames), ["data"]);
});

test("two tables get distinct names, because a name's job is to distinguish", () => {
  const notes = { at: [2], value: [3], note: ["here"] };
  const p = plot(data(df), point, x(col.x), y(col.y), data(notes), text, x(col.at), y(col.value));
  assert.deepEqual(Object.keys(p.frames), ["data", "data2"]);
  assert.equal(p.spec.layers[1].data, "data2");
});

// `style({ gap })` is the share of a bar's or a box's own place left empty: a
// dodged bar's place is its share of the group, so at 0 they fill it and touch.
// `theme({ gap })` is a page's, in pixels, and one plot refuses it.
test("a gap is the air beside a bar, and the space between a page's plots", () => {
  const d = { g: ["A", "A", "B", "B"], c: ["p", "q", "p", "q"], v: [1, 2, 3, 4] };
  const widths = (svg) => svg.split("\n")
    .filter((l) => l.includes("<rect x=") && l.includes("fill-opacity"))
    .map((l) => Number(l.match(/ width="([0-9.]+)"/)[1]));
  const dodged = widths(render_svg(plot(data(d), layer(bar, dodge), x(col.g), y(col.v),
    color(col.c))))[0];
  const touching = widths(render_svg(plot(data(d), layer(bar, dodge), x(col.g), y(col.v),
    color(col.c), style({ gap: 0 }))))[0];
  assert.ok(Math.abs(touching - dodged / 0.8) < 0.02, `${touching} vs ${dodged}`);
  refuses(() => render_svg(plot(data(d), bar, x(col.g), y(col.v), style({ gap: 1 }))),
    /outside 0 to 1/);
  refuses(() => render_svg(plot(data(d), layer(interval, range), x(col.g), y(col.v),
    style({ gap: 0.2 }))), /takes no width from its slot/);
  const p = () => plot(data(d), point, x(col.g), y(col.v));
  // The second plot starts 4px after the first ends. Not at a fixed place: the
  // page sizes its cells so the panels match, so the first, which draws the
  // shared y axis, is the wider of the two.
  const cells = [...render_svg(beside(p(), p(), theme({ gap: 4 })))
    .matchAll(/<svg x="([\d.]+)" y="[\d.]+" xmlns="[^"]+" width="([\d.]+)"/g)];
  assert.equal(cells.length, 2);
  assert.ok(Math.abs(+cells[1][1] - +cells[0][1] - +cells[0][2] - 4) < 0.01,
    cells.map((c) => c[0]).join(" | "));
  refuses(() => render_svg(plot(data(d), point, x(col.g), y(col.v), theme({ gap: 4 }))),
    /the space between the plots of an arrangement/);
});

test("the same table twice is a restatement, not a clash", () => {
  const p = plot(data(df), point, x(col.x), y(col.y), data(df), line);
  assert.deepEqual(Object.keys(p.frames), ["data"]);
  // And it reaches the engine once: R's binding sent the whole table once per
  // repeat. The request is the frames, so their keys are what crosses.
  const forecast = { month: [3, 4], sales: [13, 15] };
  const twice = plot(data(df), point, x(col.x), y(col.y),
    data(forecast, { name: "forecast" }), point, x(col.month), y(col.sales),
    data(forecast, { name: "forecast" }), line);
  assert.deepEqual(Object.keys(twice.frames), ["data", "forecast"]);
});

// At a million rows, most of a render was spent writing columns the plot never
// reads. From 50,000 values the binding asks the engine which columns its plots
// read (`gog-cli --columns`) and writes only those. A smaller request is sent
// whole, a table holding none of the named columns is sent whole (so a misspelled
// name is reported as before), and an engine with no answer gets every column.
test("a large table crosses with only the columns the plot reads, and draws the same", () => {
  const rows = 20000; // 4 columns, 80,000 values
  const wide = { a: [], b: [], unused: [], note: [] };
  for (let i = 1; i <= rows; i++) {
    wide.a.push(i % 97);
    wide.b.push(i % 89);
    wide.unused.push(i);
    wide.note.push("p");
  }
  const sent = (p, table) => JSON.parse(wirePayload(p)).data[table];
  const tall = plot(data(wide, { name: "wide" }), point, x(col.a), y(col.b));
  let got = sent(tall, "wide");
  assert.deepEqual(Object.keys(got.floats).sort(), ["a", "b"]);
  assert.deepEqual(Object.keys(got.strings ?? {}), []);
  const dir = fs.mkdtempSync(`${os.tmpdir()}/gog-trim-`);
  const file = `${dir}/whole.json`;
  fs.writeFileSync(file, JSON.stringify({ spec: tall.spec, data: { wide: to_wire(wide, "wide") } }));
  const fd = fs.openSync(file, "r");
  try {
    const whole = spawnSync(find_gog_cli(), { stdio: [fd, "pipe", "pipe"], maxBuffer: 1 << 28 });
    assert.ok(whole.stdout.equals(Buffer.from(render_svg(tall), "utf8")), "trimming moved the picture");
  } finally {
    fs.closeSync(fd);
    fs.rmSync(dir, { recursive: true, force: true });
  }
  const short = Object.fromEntries(Object.entries(wide).map(([k, v]) => [k, v.slice(0, 100)]));
  got = sent(plot(data(short, { name: "short" }), point, x(col.a), y(col.b)), "short");
  assert.deepEqual(Object.keys(got.floats).sort(), ["a", "b", "unused"]);
  assert.deepEqual(Object.keys(got.strings), ["note"]);
  got = sent(plot(data(wide, { name: "wide" }), point, x(col.aa), y(col.bb)), "wide");
  assert.deepEqual(Object.keys(got.floats).sort(), ["a", "b", "unused"]);
  const old = process.env.GOG_CLI_PATH;
  process.env.GOG_CLI_PATH = `${os.tmpdir()}/gog-no-such-engine`;
  try {
    got = sent(tall, "wide");
  } finally {
    if (old === undefined) delete process.env.GOG_CLI_PATH;
    else process.env.GOG_CLI_PATH = old;
  }
  assert.deepEqual(Object.keys(got.floats).sort(), ["a", "b", "unused"]);
});

test("a name can be given, and two different tables cannot share one", () => {
  const notes = { at: [2], value: [3] };
  const p = plot(data(df, { name: "series" }), point, x(col.x), y(col.y));
  assert.equal(p.spec.data, "series");
  assert.equal(plot(data(df, "series"), point, x(col.x), y(col.y)).spec.data, "series");
  refuses(
    () => plot(data(df, { name: "s" }), point, x(col.x), y(col.y), data(notes, { name: "s" }), text),
    /two different tables are both called/
  );
});

test("a page of two anonymous tables draws what naming them would draw", () => {
  const other = { x: [3, 4], y: [5, 6] };
  // Neither plot can read a name, so the binding invents `data` for both. That
  // is its own name and means nothing to the author, so the second gives way
  // rather than colliding — the same rule a plot of two tables already follows.
  const bare = beside(
    plot(data(df), point, x(col.x), y(col.y)),
    plot(data(other), point, x(col.x), y(col.y))
  );
  const named = beside(
    plot(data(df, { name: "one" }), point, x(col.x), y(col.y)),
    plot(data(other, { name: "two" }), point, x(col.x), y(col.y))
  );
  assert.equal(Object.keys(bare.frames).length, 2);
  // The picture is the test: a rename that pointed both cells at one table
  // would draw too, and only this catches that.
  assert.equal(render_svg(bare), render_svg(named));

  // A name the author wrote still cannot be moved.
  refuses(
    () => beside(
      plot(data(df, { name: "s" }), point, x(col.x), y(col.y)),
      plot(data(other, { name: "s" }), point, x(col.x), y(col.y))
    ),
    /two different tables in one arrangement are both called/
  );
});

test("a refused save() leaves an existing file alone", () => {
  // Julia's `save()` opened the destination before it knew the render had
  // succeeded, and opening for writing truncates, so a refused plot emptied
  // whatever was there. `writeFileSync` evaluates the render first and so
  // cannot, and this holds it to that: the ordering is easy to reverse.
  const dir = fs.mkdtempSync(`${os.tmpdir()}/gog-save-`);
  const file = `${dir}/plot.svg`;
  const good = plot(data(df), point, x(col.x), y(col.y));
  const bad = plot(data(df), point, x(col.x), y(col.y), palette("okabe"));

  save_svg(good, file);
  const before = fs.readFileSync(file, "utf8");
  assert.ok(before.length > 0);

  assert.throws(() => save_svg(bad, file), GogError);
  assert.equal(fs.readFileSync(file, "utf8"), before);
  // `save()` is retired for `save_svg()`. It refuses, naming the call that
  // replaces it with the reader's own path, and it writes nothing either.
  assert.throws(() => save(good, file),
    (e) => e.message.startsWith(`gog: \`save()\` is retired: \`save_svg(p, "${file}")\``));
  assert.equal(fs.readFileSync(file, "utf8"), before);
});

test("a plot starts with its table", () => {
  refuses(() => plot(point, x(col.x)), /starts with its table/);
  refuses(() => plot(), /nothing to draw/);
  refuses(() => plot(data(df), 42), /takes gog atoms/);
  refuses(() => data(point), /not an atom/);
  refuses(() => data("gm"), /takes a table/);
});

// `gog_table()` is asynchronous in JavaScript alone, so a forgotten `await` is the
// commonest way a Promise reaches `data()`. It is an object, so it passed as a table
// and the plot was refused later for a column it could not find, with advice to check
// a spelling that was right. Refused at the door, naming the `await`. (The other three
// bindings' `gog_table()` returns the table itself, so they have nothing to refuse.)
test("a Promise handed to data() is refused with its await", () => {
  const pending = Promise.resolve({ country: ["a"], gold: [1] });
  refuses(() => data(pending), /got a Promise rather than a table[\s\S]*await gog_table/);
  refuses(() => plot(data(pending), bar, x(col.country), y(col.gold)),
    /await gog_table/);
  return pending;
});

// ---------------------------------------------------------------------------
// The wire, and the engine behind it
// ---------------------------------------------------------------------------

test("a sentence reaches the engine and comes back an SVG", () => {
  const svg = render_svg(plot(data(df), point, x(col.x), y(col.y), color(col.group)));
  assert.match(svg, /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"/);
  assert.match(svg, /<circle/);
});

// `play` is `across()` read in time — the same split, laid out in sequence
// rather than over the page. The options object is this binding's own idiom, so
// `speed` is checked through it rather than as a keyword.
test("play cuts one frame per value, names each, and speeds up through the options object", () => {
  const played = {
    x: [1, 2, 3, 10, 20, 30],
    y: [1, 2, 3, 10, 20, 30],
    year: [1957, 1957, 1957, 1962, 1962, 1962],
  };
  const frames = (svg) => svg.match(/<animate attributeName="display"/g)?.length ?? 0;

  const svg = render_svg(plot(data(played), point, x(col.x), y(col.y), play(col.year)));
  // Two moments, once for the marks and once for the strip that names them.
  assert.equal(frames(svg), 4);
  assert.match(svg, />1957<\/text>/);
  assert.match(svg, />1962<\/text>/);
  assert.doesNotMatch(svg, />1957\.0</, "a year is named, not measured");

  // The invariant the feature rests on: no play, no timing, no bytes.
  const still = render_svg(plot(data(played), point, x(col.x), y(col.y)));
  assert.doesNotMatch(still, /<animate/);

  const fast = render_svg(
    plot(data(played), point, x(col.x), y(col.y), play(col.year, { speed: 2 })),
  );
  assert.equal(frames(fast), 4, "speed changes the pace, not how many frames there are");
  assert.match(fast, /dur="0\.800s"/);

  refuses(() => play(col.year, { speed: 0 }), /above zero/);
});

// The same sequence written where SVG animation is not read. Checked as a file,
// because everything this adds happens after the SVG above: the header proves it
// is a GIF, the trailer proves it was finished rather than left half-written, and
// NETSCAPE2.0 is what makes it loop instead of freezing on the last moment.
test("save_gif writes a played plot where SVG motion is not read", () => {
  const played = {
    x: [1, 2, 3, 10, 20, 30],
    y: [1, 2, 3, 10, 20, 30],
    year: [1957, 1957, 1957, 1962, 1962, 1962],
  };
  const moving = plot(data(played), point, x(col.x), y(col.y), play(col.year));
  const folder = fs.mkdtempSync(`${os.tmpdir()}/gog-gif-`);
  try {
    const written = save_gif(moving, `${folder}/wave.gif`);
    const raw = fs.readFileSync(written);
    assert.equal(raw.subarray(0, 6).toString("latin1"), "GIF89a");
    assert.equal(raw[raw.length - 1], 0x3b, "the GIF should end with its trailer");
    assert.ok(raw.includes(Buffer.from("NETSCAPE2.0")), "the GIF should loop");

    // A plot with no moments cannot become a sequence, and the refusal says what
    // to write instead rather than leaving a file nobody asked for.
    refuses(
      () => save_gif(plot(data(played), point, x(col.x), y(col.y)), `${folder}/still.gif`),
      /does not play, so it has no frames to write[\s\S]*play\(year\)/,
    );
    // The name says what the file is, so a path that says otherwise is refused
    // rather than quietly corrected.
    refuses(() => save_gif(moving, `${folder}/wave.png`), /ends in `\.gif`/);

    // The correction keeps the directory that was asked for. R dropped it here
    // and the other three did not, so a reader was told to write into the
    // working directory while looking for the file somewhere else. The refusal
    // is worth nothing if the path it hands back is a different path.
    assert.throws(() => save_gif(moving, `${folder}/wave.png`), (error) => {
      assert.ok(error.message.includes(`${folder}/wave.gif`), error.message);
      return true;
    });
  } finally {
    fs.rmSync(folder, { recursive: true, force: true });
  }
});

test("every mark the kernel has draws", () => {
  const sentences = [
    plot(data(bars), bar, x(col.category), y(col.value)),
    plot(data(df), line, x(col.x), y(col.y)),
    plot(data(df), path, x(col.x), y(col.y)),
    plot(data(df), area, x(col.x), y(col.y)),
    plot(data(df), box, x(col.group), y(col.y)),
    plot(data(df), box("range"), x(col.group), y(col.y)),
    plot(data(df), layer(bar, count), x(col.group)),
    plot(data(df), point, x(col.x), y(col.y), title("A title"), x_label("An axis")),
    // `color` bound because a palette with nothing to color is now its own
    // refusal, and this list is asking whether a palette *draws*.
    plot(data(df), point, x(col.x), y(col.y), color(col.group), palette("okabe")),
    plot(data(bars), bar, x(col.category), y(col.value), polar()),
    plot(data(df), point, x(col.x), y(col.y), z(col.y), space()),
  ];
  for (const sentence of sentences) {
    assert.match(render_svg(sentence), /^<svg /);
  }
});

// A cube's bar piles its groups in the cell (2026-11-29): `stack` stands each group
// on the one below along `z`, so two groups in every cell draw twice the solids.
test("a cube's bar piles its groups in the cell", () => {
  const pile = { a: ["p", "p", "q", "q"], b: ["u", "u", "u", "u"],
                 g: ["one", "two", "one", "two"], v: [1, 2, 3, 4] };
  const faces = (svg) => svg.split('<path d="M').length - 1;
  const piled = render_svg(plot(data(pile), layer(bar, sum, stack), x(col.a), y(col.b), z(col.v),
                                color(col.g)));
  const single = render_svg(plot(data(pile), layer(bar, sum), x(col.a), y(col.b), z(col.v)));
  assert.equal(faces(piled), 2 * faces(single));
});

// A point reads the cube's floor as a bar does (2026-11-29): `point * mean` draws
// one dot in each cell, and with no number on any axis there is nothing to summarize.
test("a cube's point draws one dot in each cell", () => {
  const t = { a: ["p", "p", "q", "q"], b: ["u", "u", "u", "u"], v: [1, 2, 3, 4] };
  const svg = render_svg(plot(data(t), layer(point, mean), x(col.a), y(col.b), z(col.v)));
  assert.equal(svg.split("<circle").length - 1, 2);
  refuses(() => render_svg(plot(data(t), layer(point, mean), x(col.a), y(col.b))),
    /nothing for it to summarize/);
});

// A polar angle is labeled at the turn's even parts (2026-11-29): a day of hours
// reads 0, 6, 12, 18, not the straight axis's 0, 10, 20.
test("a polar angle is labeled at the turn's even parts", () => {
  const hours = Array.from({ length: 25 }, (_, h) => h);
  const day = { hour: hours, trips: hours.map((h) => 150 + 40 * Math.sin(h / 24 * 6.28)) };
  const svg = render_svg(plot(data(day), line, x(col.hour), y(col.trips), polar()));
  for (const h of [">0<", ">6<", ">12<", ">18<"]) assert.ok(svg.includes(h), `the day's quarter ${h}`);
  assert.ok(!svg.includes(">10<"), "no straight-axis step on the turn");
});

// A text stands in the pile's one slot by the bar's rule (2026-11-30), so a pie
// carries a label in each slice; without a split the text still needs its `x`.
test("a pie carries a label in each slice", () => {
  const t = { g: ["a", "a", "a", "b", "b", "c"] };
  const svg = render_svg(plot(data(t), layer(bar, count, stack), color(col.g),
    layer(text, count, stack), group(col.g), label(col.count), polar()));
  for (const n of [">3<", ">2<", ">1<"]) assert.ok(svg.includes(n), `a label in slice ${n}`);
  refuses(() => render_svg(plot(data(t), layer(text, count, stack), label(col.count))),
    /`text` needs `x\(\)`/);
});

// A stacked line is drawn along the top of each band (ruled 2026-12-04), so a
// stacked area takes an edge; with nothing to split, it asks for the split.
test("line * stack edges each band; an unsplit one asks for a split, and a pair is not piled", () => {
  const t = { k: [1, 2, 3, 1, 2, 3], v: [1, 2, 1, 3, 1, 2], g: ["a", "a", "a", "b", "b", "b"] };
  const svg = render_svg(plot(data(t), x(col.k), y(col.v), layer(area, stack), color(col.g),
    layer(line, stack), group(col.g), style({ color: "black", size: 2 })));
  assert.equal((svg.match(/<polyline[^>]*stroke="black"/g) || []).length, 2, "an edge per band");
  assert.throws(() => render_svg(plot(data(t), layer(line, stack), x(col.k), y(col.v))),
    (e) => /no groups to pile up/.test(e.message) && !/funnel/.test(e.message));
  // A pair gives a pile no one height: each group has a low and a high.
  assert.throws(() => render_svg(plot(data(t), layer(line, range, stack), x(col.k), y(col.v),
    color(col.g))), /no one height/);
});

test("a viewing angle is a number and a label is a string, refused where typed", () => {
  refuses(() => space("left"), /number of degrees/);
  refuses(() => polar("top"), /number of degrees/);
  refuses(() => x_label(42), /needs a string/);
  refuses(() => title(42), /needs a string/);
});

// An elevation has ends and a bearing does not, and the pair is the test. The drag
// has clamped tilt to ±90 since 2026-08-06, so a reader turning the cube could not
// reach a turned-over view while a reader *writing* one could: `space(45, -400)`
// drew upside-down nonsense without a word. `turn` must stay silent, because a
// bearing genuinely wraps — refusing both alike teaches a cap that does not exist.
test("tilt has ends, turn wraps, and equal bearings draw alike", () => {
  const cube = { x: [1, 2, 3], y: [2, 1, 3], z: [3, 2, 1] };
  const turned = (opts) =>
    plot(data(cube), point, x(col.x), y(col.y), z(col.z), space(opts));

  for (const tilt of [95, 180, -400]) {
    refuses(() => render_svg(turned({ tilt })), /-90 to 90/);
    // The refusal must offer the bearing, or it reads as a cap on both angles.
    refuses(() => render_svg(turned({ tilt })), /space\(turn = \)/);
  }
  for (const tilt of [90, -90, 0, 25]) {
    assert.match(render_svg(turned({ tilt })), /^<svg /, `tilt ${tilt} is in range`);
  }
  // Equal bearings draw the same bytes, not merely a similar picture. `turn: -360`
  // used to lose two of eighteen tick labels, with every mark in place.
  const canonical = render_svg(turned({ turn: 30 }));
  for (const turn of [390, 750, -330, -690]) {
    assert.equal(render_svg(turned({ turn })), canonical, `turn ${turn} is turn 30`);
  }
});

// A fit needs rows, and it needs them in the cell the fit runs in. The engine had
// the minimum already — below three rows the transform returns the frame unchanged
// — but no gate, so the raw rows reached the page *as* the fitted curve. The split
// is the half that hid: six rows pass any whole-frame count while all three of
// their groups fail, so the picture drew three two-point polylines beside
// hundred-point ones with nothing to say which was a fit.
test("smooth needs three rows in every cell it fits", () => {
  // `layer(line, smooth)` is JavaScript's `line * smooth`: the mark and its
  // transform are one block, and this binding spells the operator as a word.
  const fit = (d, ...rest) =>
    render_svg(plot(data(d), layer(line, smooth), x(col.x), y(col.y), ...rest));

  for (const n of [1, 2]) {
    const rows = [1, 2].slice(0, n);
    refuses(() => fit({ x: rows, y: rows }), /at least 3/);
    refuses(() => fit({ x: rows, y: rows }), new RegExp(`has ${n}\\.`));
  }
  assert.match(fit({ x: [1, 2, 3], y: [1, 2, 3] }), /^<svg /, "three rows is a fit");

  const split = { g: ["a", "a", "b", "b", "c", "c"],
                  x: [1, 2, 3, 4, 5, 6], y: [1, 2, 2, 1, 1, 3] };
  refuses(() => fit(split, group(col.g)), /at least 3/);
  refuses(() => fit(split, group(col.g)), /Drop the split/);
  refuses(() => fit(split, group(col.g)), /`g`/);
});

// Over two values of `x` a curve was two flat lines and a jump. It is refused with the
// line that does fit them, and the refusal reads the rows a `limits` keeps.
test("a curve needs three values of x, and the line it offers draws", () => {
  const twos = { x: [2002, 2002, 2002, 2002, 2007, 2007, 2007, 2007], y: [1, 3, 2, 4, 3, 5, 4, 6] };
  const at = [...Array(48).keys()];
  const years = { x: at.map((i) => Math.floor(i / 4) + 1),
                  y: at.map((i) => Math.floor(i / 4) + 1 + [0, 2, 1, 3][i % 4]) };
  const draw = (d, block, xs = x(col.x)) => () => render_svg(plot(data(d), block, xs, y(col.y)));

  refuses(draw(twos, layer(line, smooth)), /needs three different ones/);
  refuses(draw(twos, layer(ribbon, smooth_band)), /Write `straight_band` in place of `smooth_band`/);
  refuses(draw(years, layer(line, smooth), x(col.x, { limits: [0, 2.5] })),
    /Inside the limits, the rows have two values of `x`\./);
  refuses(draw(years, layer(line, smooth({ span: 0.1 }))), /Give a span of at least 0\.19/);
  for (const p of [draw(twos, layer(line, straight)), draw(twos, layer(ribbon, straight_band)),
                   draw(years, layer(line, smooth({ span: 0.19 })))]) {
    assert.match(p(), /^<svg /, "the sentence a smooth refusal offers must draw");
  }
});

test("a missing value is dropped and reported, never dropped in silence", () => {
  assert.match(render_svg(plot(data(gaps), point, x(col.a), y(col.b))), /^<svg /);
});

test("a mixed column is refused where the caller can still see which one", () => {
  refuses(
    () => render_svg(plot(data({ a: [1, "two", 3] }), point, x(col.a), y(col.a))),
    /mixes .* — a column is one type/
  );
  // A mixed column, or an Invalid Date, in a column the sentence never names
  // changes nothing, small table or large.
  const two = { a: [1, 2], b: [3, 4] };
  const drawn = render_svg(plot(data(two, { name: "aside" }), point, x(col.a), y(col.b)));
  assert.equal(render_svg(plot(data({ ...two, m: [1, "two"] }, { name: "aside" }), point, x(col.a), y(col.b))), drawn);
  assert.equal(render_svg(plot(data({ ...two, d: [new Date("x"), new Date(0)] }, { name: "aside" }),
    point, x(col.a), y(col.b))), drawn);
});

// JavaScript has no categorical type, so `ordered()` is its one way to declare an
// order; Python and Julia read their own (spec §9, 2026-10-20). The order itself is
// checked, not only that a picture came back, and the plain table beside it is the
// fallback it differs from, so the assertion cannot pass vacuously.
test("a declared category order survives the trip", () => {
  const axis = (table) =>
    [...render_svg(plot(data(table), bar, x(col.size), y(col.value)))
      .matchAll(/>(Low|Mid|High)<\/text>/g)].map((m) => m[1]);
  const table = {
    size: ordered(["Low", "High", "Mid"], ["Low", "Mid", "High"]),
    value: [1, 3, 2],
  };
  assert.deepEqual(axis(table), ["Low", "Mid", "High"]);
  assert.deepEqual(axis({ size: ["Low", "High", "Mid"], value: [1, 3, 2] }),
                   ["Low", "High", "Mid"]);
});

test("dates cross as time, and the unit is read off the values", () => {
  const days = {
    when: [new Date("2020-01-01"), new Date("2020-02-01"), new Date("2020-03-01")],
    value: [1, 2, 3],
  };
  const seconds = {
    when: [new Date("2020-01-01T09:30:00Z"), new Date("2020-01-01T10:45:00Z")],
    value: [1, 2],
  };
  assert.match(render_svg(plot(data(days), line, x(col.when), y(col.value))), /^<svg /);
  assert.match(render_svg(plot(data(seconds), line, x(col.when), y(col.value))), /^<svg /);
});

test("the engine's refusals arrive with the engine's own words", () => {
  // A legality refusal belongs to the engine's `legality`, not to this binding: every
  // binding must get the same one, which is what makes the rule the engine's.
  refuses(() => render_svg(plot(data(df), point, x(col.x))), /gog:/);
  refuses(() => render_svg(plot(data(df), point, x(col.nope), y(col.y))), /nope/);
});

test("style() needs a mark to style", () => {
  refuses(() => plot(data(df), style({ color: "tomato" })), /has no mark to style/);
});

test("theme() is the page, style() is the ink", () => {
  const bars2 = { g: ["Alpha", "Beta", "Gamma"], v: [3, 7, 5],
                  side: ["Left", "Right", "Left"] };
  const lines = (t) =>
    (render_svg(plot(data(bars2), bar, x(col.g), y(col.v), t)).match(/<line/g) || []).length;

  assert.ok(lines(theme({ grid: "none" })) < lines(style({ opacity: 1 })),
    "grid: none drops the gridlines");
  assert.equal(lines(theme("minimal")), lines(theme({ grid: "none" })),
    "the preset resolves in the engine, not here");

  // A preset a caller cannot adjust sends them back to knobs.
  const square = render_svg(plot(data(bars2), bar, x(col.g), y(col.v), theme("minimal", { ratio: 1 })));
  const wide = render_svg(plot(data(bars2), bar, x(col.g), y(col.v), theme("minimal")));
  assert.notEqual(square, wide, "a preset can be adjusted");

  assert.match(
    render_svg(plot(data(bars2), bar, x(col.g), y(col.v), theme({ tick_angle: 45 }))),
    /rotate/
  );

  // One number, three sizes: the ticks take the number and the axis names and
  // the title are a fixed step above it, so a plot's text is one decision.
  const fontSizes = (svg) =>
    [...new Set([...svg.matchAll(/font-size="([0-9.]+)"/g)].map((m) => Number(m[1])))]
      .sort((a, b) => b - a);
  const typed = (...atoms) =>
    render_svg(plot(data(bars2), bar, x(col.g), y(col.v), title("T"), ...atoms));

  assert.deepEqual(fontSizes(typed()), [16, 13, 11]);
  assert.deepEqual(fontSizes(typed(theme({ font_size: 16 }))), [23, 19, 16],
    "font_size must carry the axis names and the title with it");
  // Asking for the size you already have must draw the plot you already had, or
  // the default is an approximation of the scale rather than a point on it.
  assert.equal(typed(theme({ font_size: 11 })), typed(),
    "font_size: 11 must be the untouched default");

  refuses(() => render_svg(plot(data(bars2), bar, x(col.g), theme("dark"))), /is not a theme/);
  refuses(() => theme({ grid: "diag" }), /is one of "both", "x", "y" or "none"\./);
  refuses(() => theme({ ratio: -1 }), /positive number/);
  refuses(() => theme({ tick_angle: 120 }), /-90 and 90/);
  refuses(() => theme(), /sets nothing/);
  refuses(() => theme({ grd: "none" }), /has no `grd`/);
  refuses(() => theme({ frame: "box" }), /is one of/);

  // The preset rule, faceted on purpose: it passed for the whole life of
  // `theme("bw")` while the preset left gray strips over its white panels,
  // because an unfaceted plot draws no strip to miss.
  const bwNamed = render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v), theme("bw"), across(col.side)));
  assert.equal(bwNamed, render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v),
         theme({ background: "white", frame: "full", strip: "white" }), across(col.side))));
  assert.ok(!bwNamed.includes("#e4e4ec"), 'theme("bw") must not leave the strip gray');

  // `theme("sketch")` draws the plot as if by hand, and is its three properties.
  const sketchNamed = render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v), theme("sketch"), across(col.side)));
  assert.equal(sketchNamed, render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v),
         theme({ sketch: true, grid: "none", background: "white" }), across(col.side))));
  assert.ok(!sketchNamed.includes("<text") && sketchNamed.includes(" scale("),
    "its words are written by hand");
  assert.ok(!sketchNamed.includes("<line "), "no line is left straight");
  const bars3 = (...more) => render_svg(plot(data(bars2), bar, x(col.g), y(col.v), ...more));
  assert.equal(bars3(theme({ sketch: false })), bars3());
  assert.ok(bars3(theme("sketch"), title("서울")).includes(">서울</text>"),
    "a word the hand has no letters for keeps the reader's font");
  assert.equal(bars3(theme("sketch", { font_size: 16 })), bars3(theme("sketch")));
  assert.notEqual(bars3(theme("sketch", { font_size: 11 })), bars3(theme("sketch")));
  const sketchFile = `${os.tmpdir()}/gog-sketch.json`;
  save_json(plot(data(bars2), bar, x(col.g), y(col.v)), sketchFile);
  assert.ok(!fs.readFileSync(sketchFile, "utf8").includes("sketch"), "a plain plot sends no sketch key");
  save_json(plot(data(bars2), bar, x(col.g), y(col.v), theme({ sketch: true })), sketchFile);
  assert.equal(JSON.parse(fs.readFileSync(sketchFile, "utf8")).spec.theme.sketch, true);
  refuses(() => theme({ sketch: "yes" }), /true or false/);
  assert.ok(render_svg(plot(data(bars2), bar, x(col.g), y(col.v), across(col.side)))
    .includes("#e4e4ec"), "the default strip must not move");
  assert.ok(render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v), theme({ strip: "seagreen" }), across(col.side)))
    .includes("seagreen"), "theme({ strip }) must reach the band");
  refuses(() => render_svg(
    plot(data(bars2), bar, x(col.g), y(col.v), theme({ strip: "whte" }), across(col.side))),
    /is not a color/);

  // The ink derives from the band, so `strip: "black"` is a whole instruction:
  // without it the near-black label would sit on the near-black band.
  assert.ok(render_svg(plot(data(bars2), bar, x(col.g), y(col.v),
    theme({ strip: "black" }), across(col.side))).includes('fill="#ffffff" text-anchor="middle"'),
    "a dark strip must get light type without being asked");
  assert.ok(render_svg(plot(data(bars2), bar, x(col.g), y(col.v), across(col.side)))
    .includes('fill="#3c3c46" text-anchor="middle"'), "the default strip ink must not move");
  assert.ok(render_svg(plot(data(bars2), bar, x(col.g), y(col.v),
    theme({ strip: "navy", strip_text: "gold" }), across(col.side))).includes("gold"),
    "a named ink must win over the derived one");
  refuses(() => render_svg(plot(data(bars2), bar, x(col.g), y(col.v),
    theme({ strip_text: "gld" }), across(col.side))), /is not a color/);
  // The mistake the pixel unit invites: reading the number as a multiplier.
  refuses(() => theme({ font_size: 1.5 }), /not a\s+multiplier/);

  // A preset is only a bundle of properties a caller could set themselves.
  assert.equal(
    render_svg(plot(data(bars2), bar, x(col.g), y(col.v), theme("bw"))),
    render_svg(plot(data(bars2), bar, x(col.g), y(col.v),
                    theme({ background: "white", frame: "full" }))),
    "theme('bw') is its own properties spelled out"
  );
  // The furniture goes black and white; the data does not.
  assert.match(
    render_svg(plot(data(bars2), bar, x(col.g), y(col.v), color(col.g), theme("bw"))),
    /#/
  );
});

test("the zone and span marks are reachable with their own words", () => {
  const band = { x: [1, 2, 3], lo: [1, 2, 1], hi: [3, 4, 3] };
  assert.match(
    render_svg(plot(data(band), layer(ribbon, bounds(col.lo, col.hi)), x(col.x))),
    /^<svg /
  );
  assert.match(
    render_svg(plot(data(band), layer(interval, bounds(col.lo, col.hi)), x(col.x))),
    /^<svg /
  );
  assert.match(render_svg(plot(data(df), layer(zone, bin), x(col.x), y(col.y))), /^<svg /);
});

test("limits state the domain when the data is not the authority", () => {
  const hrs = { hour: [1, 4, 7, 10, 13, 16, 19, 22], n: [2, 5, 9, 14, 20, 15, 8, 3] };

  // The forcing case: a periodic axis cannot tell that a variable is periodic,
  // so the period is stated — and a stated end is flush, or the circle would
  // not close on it.
  assert.match(
    render_svg(plot(data(hrs), line, x(col.hour, { limits: [0, 24] }), y(col.n), polar)),
    />0<\/text>/,
    "a stated cycle should reach its start"
  );

  // Restricting is the instruction, so it draws and reports rather than
  // refusing — the one place this parts from `scale: "log"` at zero.
  assert.match(
    render_svg(plot(data(hrs), point, x(col.hour, { limits: [0, 10] }), y(col.n))),
    /<circle/,
    "a restricted plot should still draw"
  );

  // A domain that keeps no row is the empty panel, and that is fatal.
  refuses(
    () => render_svg(plot(data(hrs), point, x(col.hour, { limits: [100, 200] }), y(col.n))),
    /leaves no rows at all/
  );

  // `limits` reaches every channel that measures, not only the axes (Law 1).
  assert.notEqual(
    render_svg(plot(data(hrs), point, x(col.hour), y(col.n), color(col.n, { limits: [0, 100] }))),
    render_svg(plot(data(hrs), point, x(col.hour), y(col.n), color(col.n, { limits: [0, 200] }))),
    "a stated domain should change the color ramp"
  );

  // A category has no range to lie inside; the refusal points at `order`.
  refuses(
    () => render_svg(plot(data({ g: ["a", "b"], v: [1, 2] }), bar,
                          x(col.g, { limits: [0, 5] }), y(col.v))),
    /order\(g\)/
  );

  // Caught in the binding, at the line that wrote it.
  refuses(() => x(col.hour, { limits: [20, 5] }), /runs backwards/);
  refuses(() => x(col.hour, { limits: [5] }), /needs two numbers/);
});

test("the named ramps render as themselves, and limits center a diverging one", () => {
  // The ruling: a diverging ramp has no midpoint parameter, because the middle
  // of a stated domain already is one. The data is one-sided (0..40), which is
  // what makes the two readings differ.
  const signed = { a: [1, 2, 3, 4, 5], b: [1, 2, 3, 4, 5], d: [0, 10, 20, 30, 40] };
  const fills = (svg) =>
    new Set([...svg.matchAll(/<circle[^>]*fill="([^"]*)"/g)].map((m) => m[1]));

  for (const [name, dark] of [["magma", "#000004"], ["inferno", "#000004"],
                              ["plasma", "#0d0887"], ["cividis", "#00204d"],
                              ["gray", "#a9a9a9"]]) {
    const drawn = fills(render_svg(
      plot(data(signed), point, x(col.a), y(col.b), color(col.d), palette(name))));
    assert.ok(drawn.has(dark), `palette("${name}") did not reach the output`);
    assert.ok(!drawn.has("#8faed5"), `palette("${name}") fell back to the blue ramp`);
  }

  for (const name of ["blue_red", "brown_teal"]) {
    const drawn = fills(render_svg(
      plot(data(signed), point, x(col.a), y(col.b),
           color(col.d, { limits: [-40, 40] }), palette(name))));
    assert.ok(drawn.has("#a9a9a9"), `${name} put nothing on the neutral at zero`);
    assert.ok(!drawn.has("#004383") && !drawn.has("#6b3d10"),
              `${name} reached its low end on data that never goes negative`);
  }

  const fitted = fills(render_svg(
    plot(data(signed), point, x(col.a), y(col.b), color(col.d), palette("blue_red"))));
  assert.ok(fitted.has("#004383"),
            "an unstated domain should fit the ramp to the data, low end included");

  // `gray` is in the vocabulary and `grey` is not — the American-English rule
  // enforced at the door rather than merely obeyed inside it.
  refuses(
    () => render_svg(plot(data(signed), point, x(col.a), y(col.b),
                          color(col.d), palette("grey"))),
    /`gray`/
  );

  // `soft` is the muted categorical set, and it reaches a *fill* — which is the
  // geometry it exists for, so testing it on a point would miss the point.
  const cats = { g: ["a", "b", "a", "c"], v: [1, 2, 3, 4] };
  const bars = render_svg(
    plot(data(cats), layer(bar, count), x(col.g), color(col.g), palette("soft")));
  assert.ok(bars.includes("#66c2a5"), "palette('soft') did not reach the bars");
  assert.ok(!bars.includes("#4e79a7"), "palette('soft') fell back to the default");
  // `shape` measures nothing, so a domain on it is refused: every channel takes
  // the argument and the engine refuses it, in the words all four bindings print.
  refuses(() => render_svg(plot(data({ g: ["a", "b"], v: [1, 2] }), point, x(col.v), y(col.v),
    shape(col.g, { limits: [0, 1] }))), /`limits` on `shape\(g\)`/);

  // A domain on a temporal axis is written in dates, and the binding converts
  // them the way it converts the column — otherwise the two disagree and every
  // row falls outside.
  const days = Array.from({ length: 20 }, (_, i) => new Date(Date.UTC(2024, 2, i + 1)));
  const year = render_svg(plot(data({ day: days, orders: days.map((_, i) => 20 + i) }),
    line, y(col.orders),
    x(col.day, { limits: [new Date(Date.UTC(2024, 0, 1)), new Date(Date.UTC(2024, 11, 31))] })));
  assert.match(year, />Jan 2024<\/text>/);
  assert.match(year, />Nov 2024<\/text>/);

  // A width has no such conversion: a plain number does not say its unit, and
  // the wire is seconds, so a width of 7 on dates cut 7-second bins.
  const dated = data({ day: days, orders: days.map((_, i) => 20 + i) });
  refuses(() => render_svg(plot(dated, layer(bar, bin({ width: 7 })), x(col.day))),
    /does not say what unit[\s\S]*bin\(30\)/);
  assert.match(render_svg(plot(dated, layer(bar, bin(6)), x(col.day))), /<rect/);
});

// ---------------------------------------------------------------------------
// A color bound to a level by name, and a legend turned off (spec §10)
// ---------------------------------------------------------------------------

// The column meets its levels Asia, Europe, Africa; the names are written in
// another order, which is the reason to write them at all.
const lvl = {
  a: [1, 2, 3, 4, 5, 6],
  b: [3, 1, 4, 1, 5, 9],
  g: ["Asia", "Europe", "Africa", "Asia", "Europe", "Africa"],
};

// The last color written before a legend row's name is that row's swatch.
function swatch(svg, level) {
  const before = svg.slice(0, svg.indexOf(`>${level}</text>`));
  return [...before.matchAll(/fill="([^"]+)"/g)].at(-1)[1];
}

test("palette({ Asia: … }) gives each level the color beside its name", () => {
  const named = palette({ Africa: "seagreen", Europe: "steelblue", Asia: "tomato" });
  assert.deepEqual(named.fields.value,
    { levels: { Africa: "seagreen", Europe: "steelblue", Asia: "tomato" } });
  // A Map reads the same way; `JSON.stringify` would otherwise send it as `{}`.
  assert.deepEqual(palette(new Map([["Asia", "tomato"]])).fields.value,
    { levels: { Asia: "tomato" } });

  const svg = render_svg(plot(data(lvl), point, x(col.a), y(col.b), color(col.g), named));
  for (const [level, want] of [["Asia", "tomato"], ["Europe", "steelblue"], ["Africa", "seagreen"]]) {
    assert.equal(swatch(svg, level), want, level);
  }
  assert.ok(svg.indexOf(">Asia</text>") < svg.indexOf(">Africa</text>"),
    "the key should run in the column's order");
});

test("a named palette refuses a name that is no level, and a level with no name", () => {
  const draw = (pal, bind = color(col.g)) =>
    () => render_svg(plot(data(lvl), point, x(col.a), y(col.b), bind, pal));
  refuses(draw(palette({ Africa: "seagreen", Europe: "steelblue", Asai: "tomato" })),
    /names "Asai", and `g` has no category called that.*Did you mean "Asia"\?.*"Asia", "Europe", and "Africa"/s);
  refuses(draw(palette({ Asia: "tomato", Europe: "steelblue" })), /leaves out "Africa"/);
  refuses(draw(palette({ Asia: "tomato" }), color(col.b)), /numbers have no levels to name/);
  refuses(() => palette({ Asia: 3 }), /both written as text/);
});

// A column of true and false crosses as "true" and "false", and a `Map` keyed by
// the two values names their colors as an object's keys do (ruled 2026-12-03).
test("a palette names the colors of a column of true and false", () => {
  const flag = { a: [1, 2, 3, 4], b: [3, 1, 4, 1], f: [true, false, false, true] };
  const byMap = palette(new Map([[false, "gray"], [true, "darkorange"]]));
  assert.deepEqual(byMap.fields.value, { levels: { false: "gray", true: "darkorange" } });
  const draw = (pal) => render_svg(plot(data(flag), point, x(col.a), y(col.b), color(col.f), pal));
  const svg = draw(byMap);
  assert.equal(swatch(svg, "true"), "darkorange");
  assert.equal(swatch(svg, "false"), "gray");
  assert.equal(draw(palette({ false: "gray", true: "darkorange" })), svg);
  refuses(() => palette(new Map([[1, "gray"]])), /both written as text/);
});

test("legend: false leaves the key out, keeps the mapping, and says nothing", () => {
  const keyed = render_svg(plot(data(lvl), point, x(col.a), y(col.b), color(col.g)));
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let off;
  try {
    off = render_svg(plot(data(lvl), point, x(col.a), y(col.b), color(col.g, { legend: false })));
  } finally {
    process.stderr.write = write;
  }
  assert.equal(said, "", "legend: false should print nothing");
  assert.ok(keyed.includes(">Asia</text>") && !off.includes(">Asia</text>"),
    "legend: false drew the key");
  assert.ok(off.includes("#4e79a7") && off.includes("#f28e2b"),
    "legend: false must not drop the mapping");
  for (const atom of [size(col.a, { legend: false }), opacity(col.a, { legend: false }),
                      shape(col.g, { legend: false })]) {
    const svg = render_svg(plot(data(lvl), point, x(col.a), y(col.b), atom));
    assert.ok(!svg.includes('rx="4"'), `${atom.kind}({ legend: false }) drew a key`);
  }
  const hatched = render_svg(plot(data(lvl), layer(bar, count), x(col.g),
    pattern(col.g, { legend: false })));
  assert.ok(!hatched.includes('rx="4"'), "pattern({ legend: false }) drew a key");
});

test("legend on a channel with no key is refused with direction", () => {
  refuses(() => render_svg(plot(data(lvl), point, x(col.a, { legend: false }), y(col.b))),
    /`x\(a\)` is given `legend` — `x` is read off its axis/);
  refuses(() => render_svg(plot(data(lvl), line, x(col.a), y(col.b),
    group(col.g, { legend: false }))), /`group` splits the rows without encoding anything/);
  refuses(() => render_svg(plot(data(lvl), text, x(col.a), y(col.b),
    label(col.g, { legend: false }))), /`label` is the text a `text` mark writes/);
  refuses(() => color(col.g, { legend: "no" }), /true or false/);
});

// The tick numbers an axis wrote, counted in its own group: `middle` under the
// panel for x, `end` beside it for y.
const axisNumbers = (svg, anchor) => svg.split(`fill="#3c3c46" text-anchor="${anchor}">`).slice(1)
  .reduce((n, g) => n + (g.split("</g>")[0].match(/<text/g) ?? []).length, 0);

test("axis: false leaves out a position's numbers and name, and nothing else", () => {
  const drawn = render_svg(plot(data(lvl), point, x(col.a), y(col.b)));
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let noX;
  try {
    noX = render_svg(plot(data(lvl), point, x(col.a, { axis: false }), y(col.b)));
  } finally {
    process.stderr.write = write;
  }
  assert.equal(said, "", "axis: false should print nothing");
  assert.ok(axisNumbers(drawn, "middle") > 0 && axisNumbers(noX, "middle") === 0,
    "x({ axis: false }) drew x numbers");
  assert.equal(axisNumbers(noX, "end"), axisNumbers(drawn, "end"), "x({ axis: false }) touched y");
  assert.ok(!noX.includes(">A</text>") && noX.includes(">B</text>"),
    "x({ axis: false }) kept its name or took y's");
  const neither = render_svg(plot(data(lvl), point, x(col.a, { axis: false }),
    y(col.b, { axis: false })));
  assert.equal(axisNumbers(neither, "middle") + axisNumbers(neither, "end"), 0);
});

test("axis off the three positions, or beside the axis's name, is refused", () => {
  refuses(() => render_svg(plot(data(lvl), point, x(col.a), y(col.b),
    color(col.g, { axis: false }))), /`color\(g\)` is given `axis`, and `color` draws no axis/);
  refuses(() => render_svg(plot(data(lvl), point, x(col.a, { axis: false }), y(col.b),
    x_label("A"))), /`x_label\(\)` names the x axis, and `x\(a\)` with its `axis` set to false leaves that axis out/);
  refuses(() => x(col.a, { axis: "no" }), /true or false/);
});

// A plain zone takes its side on an axis from a category's slot. A number beside
// the category has no width, and it was dropped while each zone spanned the panel.
// Unevenly spaced: a grid's numbers own a slot too (ruled 2026-12-12).
test("a plain zone refuses the number it would have dropped", () => {
  refuses(() => render_svg(plot(data({ a: [1, 2.3, 7], g: ["u", "v", "w"] }), zone, x(col.a), y(col.g))),
    /`x\(a\)` is continuous, and on a `zone` a continuous column is a point/);
});

test("style({ angle }) turns text, and only text", () => {
  const turned = render_svg(plot(data(lvl), text, x(col.a), y(col.b), label(col.g),
    style({ angle: 90 })));
  assert.ok(turned.includes("rotate(-90.00"), "style({ angle: 90 }) should turn the labels");
  refuses(() => render_svg(plot(data(lvl), point, x(col.a), y(col.b), style({ angle: 90 }))),
    /`style\(angle = \)` is a `text` setting/);
  refuses(() => style({ angle: "up" }), /needs a single number/);
});

// The settings sweep: each argument given a value of the wrong kind. Every one of
// these drew, or raised a bare TypeError, or said words the other three bindings
// do not print. The fragments are the shared text outside the quotes.
test("each setting refuses a value of the wrong kind, in the four bindings' words", async () => {
  const says = (thunk, text) => refuses(thunk, new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  says(() => order(col.a, { desc: "yes" }), "`order({ desc })` is true or false — true reverses the order");
  says(() => order({ desc: "yes" }), "`order({ desc })` is true or false");
  says(() => style({ caps: "yes" }), "needs true or false — `caps: false` draws a bare linerange");
  says(() => style({ reach: "far" }), 'or "far_edge" (the same tick at the end of that axis)');
  says(() => style({ arrow: "yes" }), 'needs one of "end", "start", "both" — which end');
  says(() => style({ nudge: 5 }), "which way a text label is moved from its point");
  says(() => style({ shape: 5 }), '`style({ shape: "square" })`');
  says(() => density({ reach: "far" }),
    "needs one positive number of slots, e.g. `density({ reach: 2.5 })` for overlapping ridges");
  says(() => x(col.a, { limits: "wide" }), "On a date axis use dates");
  says(() => palette([1, 2]),
    "takes a palette name, a list of colors, or a color for each level by name");
  says(() => theme({ preset: 5 }), "and everything else by name");
  says(() => query({}, "SELECT 1", { name: 5 }), "`query(con, sql, { name: … })` takes a string");
  says(() => query("SELECT 1", "x"), "which is why the connection is written out loud");
  says(() => render_svg(point), "this is not a plot, so there is nothing to draw");
  says(() => save_gif(point, `${os.tmpdir()}/p.gif`), "this is not a plot, so there is nothing to draw");
  says(() => render_svg(plot(data(lvl), point, x(col.a), y(col.b), brush(col.a, { at: "low" }))),
    "`brush(a)` was given names to select, and `a` is a column of numbers");

  const { gog_table, unknown_text } = await import("../src/tables.js");
  await assert.rejects(() => gog_table("titanic", 5), (error) => {
    assert.ok(error instanceof GogError);
    assert.match(error.message, /takes the names of columns to keep as text/);
    return true;
  });
  assert.throws(() => unknown_text("sessions", ["sesion", "day"], ["session", "day"], "text"),
    (error) => error.message === 'gog: `gog_table("sessions", text)` names `sesion`, which is ' +
      "not a column of that table. Its columns are `session`, `day`.");
});

test("a flow's count on x runs its stages top to bottom", () => {
  const fl = { from: ["a", "a", "b"], to: ["x", "y", "x"], n: [1, 2, 3] };
  const tickY = (svg, name) => Number(svg.split("\n").find((l) => l.includes(`>${name}</text>`))
    .match(/ y="([0-9.]+)"/)[1]);
  const down = render_svg(plot(data(fl), x(col.n), layer(ribbon, flow(col.from, col.to)),
    layer(zone, flow(col.from, col.to))));
  assert.ok(tickY(down, "from") < tickY(down, "to"), "x(n) should run the flow top to bottom");
  refuses(() => render_svg(plot(data(fl), x(col.n), y(col.n), layer(ribbon, flow(col.from, col.to)))),
    /both `x\(n\)` and `y\(n\)` are bound/);
});

// Sentences a flow drew wrong or answered wrongly, refused or reworded (2026-11-26).
test("a flow refuses a log amount and other stages, and order() points to the declaration", () => {
  const fl = { from: ["a", "a", "b", "c"], to: ["b", "c", "c", "a"], kind: ["p", "q", "p", "q"], n: [1, 2, 3, 4] };
  refuses(() => render_svg(plot(data(fl), y(col.n, { scale: "log" }), layer(ribbon, flow(col.from, col.to)))),
    /cannot read a running total/);
  refuses(() => render_svg(plot(data(fl), y(col.n), layer(ribbon, flow(col.from, col.to)),
    layer(zone, flow(col.from, col.kind)))), /share one computation/);
  refuses(() => render_svg(plot(data(fl), y(col.n), layer(ribbon, flow(col.from, col.to)), order(col.kind))),
    /a flow has none/);
});

// A flow's `y` names its weight, so a misspelled one is refused, as on `x`; and
// `count`, on a table with no such column, runs the flow from top to bottom on
// `x` (2026-11-26).
test("a flow refuses a misspelled weight, and x(count) runs one row per path top to bottom", () => {
  const fl = { from: ["a", "a", "b", "c"], to: ["b", "c", "c", "a"], n: [1, 2, 3, 4] };
  refuses(() => render_svg(plot(data(fl), y(col.nn), layer(ribbon, flow(col.from, col.to)))), /`nn`/);
  const rows = { from: fl.from, to: fl.to };
  const down = render_svg(plot(data(rows), x(col.count), layer(ribbon, flow(col.from, col.to)),
    layer(zone, flow(col.from, col.to))));
  const tickY = (svg, name) => Number(svg.split("\n").find((l) => l.includes(`>${name}</text>`))
    .match(/ y="([0-9.]+)"/)[1]);
  assert.ok(tickY(down, "from") < tickY(down, "to"), "x(count) should run the flow top to bottom");
  assert.ok(down.includes(">Count</text>"), "x(count) should title its axis Count");
  refuses(() => render_svg(plot(data(rows), layer(zone, flow(col.from, col.to)),
    layer(text, flow(col.from, col.to)), label(col.count))), /write `label\(name\)`, not `label\(count\)`/);
  refuses(() => render_svg(plot(data(rows), layer(ribbon, flow(col.from, col.to)), color(col.count))),
    /names the number of rows on each path/);
});

// A value the declared order leaves out keeps its slot, after the listed ones,
// rather than losing its rows.
test("a flow keeps a value its declared order leaves out, after the listed ones", () => {
  const left = { from: ordered(["a", "b", "c"], ["a", "b"]), to: ["x", "x", "y"], n: [1, 2, 3] };
  const svg = render_svg(plot(data(left), y(col.n), layer(ribbon, flow(col.from, col.to)),
    layer(zone, flow(col.from, col.to)), layer(text, flow(col.from, col.to)), label(col.name)));
  const names = [...svg.matchAll(/>([abcxy])<\/text>/g)].map((m) => m[1]);
  assert.deepEqual(names, ["a", "b", "c", "x", "y"], "the unlisted `c` should keep a slot after `b`");
});

// Two cells, each holding two rows that differ in `n` and in `who`.
const sp = { from: ["a", "a", "b", "b"], to: ["x", "x", "y", "y"],
  who: ["p", "q", "p", "q"], n: [3, 2, 4, 1] };

// A zone cell whose rows disagree is refused, with the number of rows it would
// hide.
test("a zone cell whose rows disagree is refused", () => {
  refuses(() => render_svg(plot(data(sp), zone, x(col.from), y(col.to), color(col.n))),
    /rows would be hidden/);
});

// A band colored by a column that is not a stage is split by it, one part for
// each of its values.
test("a band colored by a column that is not a stage is split by it", () => {
  const split = render_svg(plot(data(sp), y(col.n), layer(ribbon, flow(col.from, col.to)),
    color(col.who)));
  const parts = split.split("\n")
    .filter((l) => l.trim().startsWith('<path d="M ') && l.includes(" C ")).length;
  assert.equal(parts, 4, "color(who) should split each of the two bands in two");
});

// A brush on a flow's stage selects whole bands. Of the two paths, the one through
// `b` is pushed back, and so is the `b` slot, while the slots of the other stage
// stay at full strength. A flow's pass nests a clipped group per layer, so the
// dimmed group is read to its own closing tag. A brush on the weight would cut
// across the bands, so it is refused toward a stage.
test("a brush on a flow's stage selects whole bands and its own slots", () => {
  const flowDimmed = (svg) => {
    let depth = 1;
    const kept = [];
    for (const line of svg.split('<g opacity="0.150">')[1].split("\n")) {
      const t = line.trim();
      if (t.startsWith("</g>")) {
        depth -= 1;
        if (depth === 0) break;
      } else if (t.startsWith("<g") && !t.endsWith("/>")) {
        depth += 1;
      }
      kept.push(line);
    }
    return kept.join("\n");
  };
  const count = (s, part) => s.split(part).length - 1;
  const svg = render_svg(plot(data(sp), y(col.n), layer(ribbon, flow(col.from, col.to)),
    layer(zone, flow(col.from, col.to)), brush(col.from, { at: "a" })));
  const pushed = flowDimmed(svg);
  assert.equal(count(pushed, " C "), 2, "the one band through b is pushed back");
  assert.equal(count(pushed, 'fill-opacity="1.000"'), 1, "and the b slot");
  assert.equal(count(svg, "data-gog-slot="), 4, "one outline per slot for the page");
  refuses(() => render_svg(plot(data(sp), y(col.n), layer(ribbon, flow(col.from, col.to)),
    brush(col.n, { at: [1, 2] }))), /`n` measures/);
});

// Two columns that name one set of places share one axis: flat it is the arc
// diagram, four arches of two curves each, and in `polar()` the chord diagram,
// each band curving through the center twice. A brush on the flow's own `name`
// keeps what a place sends and what it receives: only the band from b to c steps
// back.
test("a shared flow draws the arc diagram flat and the chord diagram in polar", () => {
  const tp = { from: ["a", "a", "b", "c"], to: ["b", "c", "c", "a"], n: [3, 2, 4, 1] };
  const count = (s, part) => s.split(part).length - 1;
  const parts = (...more) => plot(data(tp, { name: "tp" }), y(col.n),
    layer(ribbon, flow(col.from, col.to, { same_places: true })),
    layer(zone, flow(col.from, col.to, { same_places: true })), ...more);
  assert.equal(count(render_svg(parts()), " C "), 8, "a shared flow draws four arches");
  const chord = render_svg(parts(polar()));
  const [, cx, cy] = /<circle cx="([0-9.]+)" cy="([0-9.]+)"/.exec(chord);
  assert.equal(count(chord, `Q ${cx} ${cy} `), 8, "every chord crosses the center");
  const picked = render_svg(parts(brush(col.name, { at: "a" })));
  let depth = 1;
  const kept = [];
  for (const line of picked.split('<g opacity="0.150">')[1].split("\n")) {
    const t = line.trim();
    if (t.startsWith("</g>")) {
      depth -= 1;
      if (depth === 0) break;
    } else if (t.startsWith("<g") && !t.endsWith("/>")) {
      depth += 1;
    }
    kept.push(line);
  }
  assert.equal(count(kept.join("\n"), " C "), 2, "brush(name) keeps both ends of a place");
  // Each slot holds what its place sends and then what it receives, the second
  // part shaded and no line between them. The panel has no frame, since neither
  // axis carries numbers, until the theme asks for one.
  const flat = render_svg(parts());
  assert.equal(count(flat, 'fill="black" fill-opacity="0.100"'), 3, "each second part is shaded");
  const frameLine = '<g stroke="#5a5a64" stroke-width="1.5" fill="none">';
  assert.ok(!flat.includes(frameLine), "a shared flow draws no frame by default");
  assert.ok(render_svg(parts(theme({ frame: "axes" }))).includes(frameLine), "the theme's frame is drawn");
  refuses(() => flow(col.from, col.to, { same_places: "yes" }), /true or false/);
  refuses(() => flow(col.from, col.to, { shared: true }), /calls this setting `same_places`/);
});

// Its names stay beside the places they name, and it draws no axis, so what
// would move a name or name an axis is refused, where it was accepted and ignored
// (2026-12-22). `style({ angle })` turns the names, round the ring too.
test("a flow with no axis refuses an axis's settings, and its names turn but do not move", () => {
  const tp = { from: ["a", "a", "b", "c"], to: ["b", "c", "c", "a"], n: [3, 2, 4, 1] };
  const names = (...more) => render_svg(plot(data(tp, { name: "tp" }), y(col.n),
    layer(zone, flow(col.from, col.to, { same_places: true })),
    layer(text, flow(col.from, col.to, { same_places: true })), label(col.name), ...more));
  refuses(() => names(style({ nudge: "up" })), /beyond the place it names/);
  refuses(() => names(x_label("Trips")), /Drop `x_label\(\)`/);
  refuses(() => names(y(col.n, { tick_count: 3 })), /Drop `tick_count`/);
  assert.notEqual(names(style({ angle: 0 }), polar()), names(polar()),
    "style({ angle: 0 }) writes a chord diagram's names level");
});

// A list of links whose places stand in layers is the Sankey diagram: six links
// are six bands, seven places seven thin slots; a brush on `name` keeps the
// place's own links; links that form a cycle are refused.
test("a layered flow draws the Sankey diagram", () => {
  const links = {
    source: ["Salary", "Side", "Income", "Income", "Housing", "Housing"],
    target: ["Income", "Income", "Taxes", "Housing", "Rent", "Repairs"],
    amount: [30, 10, 15, 25, 20, 5],
  };
  const count = (s, part) => s.split(part).length - 1;
  const parts = (...more) => plot(data(links, { name: "links" }), y(col.amount),
    layer(ribbon, flow(col.source, col.target, { layered: true })),
    layer(zone, flow(col.source, col.target, { layered: true })), ...more);
  const drawn = render_svg(parts());
  assert.equal(count(drawn, " C "), 12, "six bands");
  assert.equal(count(drawn, 'width="14.00"'), 7, "seven thin slots");
  const picked = render_svg(parts(brush(col.name, { at: "Income" })));
  let depth = 1;
  const kept = [];
  for (const line of picked.split('<g opacity="0.150">')[1].split("\n")) {
    const t = line.trim();
    if (t.startsWith("</g>")) {
      depth -= 1;
      if (depth === 0) break;
    } else if (t.startsWith("<g") && !t.endsWith("/>")) {
      depth += 1;
    }
    kept.push(line);
  }
  assert.equal(count(kept.join("\n"), " C "), 4, "brush(name) keeps the place's own links");
  const ring = { source: ["A", "B"], target: ["B", "A"], amount: [1, 2] };
  refuses(() => render_svg(plot(data(ring, { name: "ring" }), y(col.amount),
    layer(ribbon, flow(col.source, col.target, { layered: true })))), /form a cycle/);
  const both = render_svg(plot(data(links, { name: "links" }), y(col.amount),
    layer(ribbon, flow(col.source, col.target, { layered: true, same_places: true })),
    layer(zone, flow(col.source, col.target, { same_places: true, layered: true }))));
  assert.equal(both, drawn, "same_places beside layered draws the same Sankey diagram");
  const turned = render_svg(plot(data(links, { name: "links" }), x(col.amount),
    layer(ribbon, flow(col.source, col.target, { layered: true })),
    layer(zone, flow(col.source, col.target, { layered: true })),
    layer(text, flow(col.source, col.target, { layered: true })), label(col.name),
    style({ angle: 90 })));
  assert.ok(turned.includes("rotate(-90.00"), "style({ angle: 90 }) turns a layered flow's names");
  refuses(() => flow(col.source, col.target, { layered: "yes" }), /true or false/);
});

// ---------------------------------------------------------------------------
// tick_count — how many ticks an axis aims for (spec §10)
//
// The last property that was real in the IR, read by the renderer, and reachable
// from no binding. It rides the binding beside `scale` and `limits` because it
// describes the **scale**; `theme()` declined it on that ground (§7).
// ---------------------------------------------------------------------------

test("tick_count states how many ticks an axis aims for", () => {
  const g5 = { a: [0, 25, 50, 75, 100], b: [1, 2, 3, 4, 5] };
  const ticks = (p) => (render_svg(p).match(/>[-0-9.]+<\/text>/g) ?? []);

  // A target rather than a promise: the count picks a step and the step is then
  // rounded to a human number, so the claim is monotone rather than exact.
  const few = ticks(plot(data(g5), point, x(col.a, { tick_count: 3 }), y(col.b)));
  const many = ticks(plot(data(g5), point, x(col.a, { tick_count: 11 }), y(col.b)));
  assert.ok(many.length > few.length,
    `tick_count changed nothing: ${few.length} vs ${many.length}`);

  // Thinning the labels is not coarsening the step: a sparse axis's ticks are a
  // subset of a dense one's, so a value read off either is on the same scale.
  const dense = new Set(many);
  assert.ok(few.every((t) => dense.has(t)),
    `a sparse axis invented labels: ${few.filter((t) => !dense.has(t))}`);

  // A legend is not a short axis: `limits` reaches all six magnitude channels,
  // `tick_count` only the three that draw an axis, and the engine says so.
  refuses(() => render_svg(plot(data({ a: [1, 2] }), point, x(col.a), y(col.a),
    color(col.a, { tick_count: 4 }))), /`tick_count` on `color\(a\)`/);
  // Every channel takes all seven parameters and forwards them, so each lands on
  // the engine's refusal rather than on "has no `speed`".
  const two = { g: ["a", "b"], v: [1, 2] };
  refuses(() => render_svg(plot(data(two), point, x(col.v), y(col.v), color(col.g, { speed: 2 }))),
    /`speed` on `color\(g\)`/);
  refuses(() => render_svg(plot(data(two), point, x(col.v), y(col.v), shape(col.g, { scale: "log" }))),
    /`scale` on `shape\(g\)`/);

  // Caught in the binding, at the line that wrote it.
  refuses(() => x(col.a, { tick_count: 1 }), /at least two ticks/);
  refuses(() => x(col.a, { tick_count: 2.5 }), /not a whole number/);
  refuses(() => x(col.a, { tick_count: "8" }), /needs one number/);

  // A category axis has one tick per level, so the count is the data's.
  refuses(
    () => render_svg(plot(data({ g: ["a", "b"], v: [1, 2] }), bar,
                          x(col.g, { tick_count: 5 }), y(col.v))),
    /order\(g\)/
  );

  // One axis, one count — a layer stating its own is the plot-scoped-scale rule.
  refuses(
    () => render_svg(plot(data(g5), x(col.a, { tick_count: 4 }), y(col.b),
                          point, x(col.a, { tick_count: 9 }))),
    /its own tick count/
  );
});

test("a count past the most one axis draws widens the step, and says so", () => {
  // The cut kept the first 26 ticks: 40 on gdp labeled 0K to 25K on an axis
  // that runs to 49K, and said nothing.
  const wide = { gdp: [277.55, 12000, 49357.19], life: [40, 60, 82] };
  const drawn = (n) => {
    const write = process.stderr.write;
    let said = "";
    process.stderr.write = (chunk) => { said += chunk; return true; };
    try {
      const svg = render_svg(plot(data(wide), point, x(col.gdp, { tick_count: n }), y(col.life)));
      return { svg, said };
    } finally {
      process.stderr.write = write;
    }
  };
  const widened = drawn(40);
  const labels = [...widened.svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  assert.ok(labels.includes("48K") && !labels.includes("25K"),
    `a count past the maximum should widen the step to the far end: ${labels}`);
  assert.match(widened.said, /a tick every 2K instead/);
  assert.doesNotMatch(drawn(26).said, /ticks on this axis/);
});

// ---------------------------------------------------------------------------
// surface — the sheet through the samples (spec §15)
//
// The engine tests pin the mesh against the lattice; these pin the *binding*:
// that `surface` is exported, that a grid table reaches the engine as a grid, and
// that the refusals a reader will actually hit arrive with direction.
// ---------------------------------------------------------------------------

/** One row per (x, y) crossing — the mark's whole contract with the caller. */
function grid(n) {
  const side = Array.from({ length: n }, (_, i) => -3 + (6 * i) / (n - 1));
  const gx = [], gy = [], h = [];
  for (const a of side) {
    for (const b of side) {
      const r = Math.sqrt(a * a + b * b) + 1e-9;
      gx.push(a); gy.push(b); h.push(Math.sin(r) / r);
    }
  }
  return { gx, gy, h };
}
const faces = (svg) => (svg.match(/<path d="M/g) || []).length;

test("a surface draws one face per complete cell of its grid", () => {
  const surf = grid(15);
  const sheet = render_svg(plot(data(surf), surface, x(col.gx), y(col.gy), z(col.h)));
  assert.equal(faces(sheet), 196, "a 15x15 grid of nodes is 14x14 faces");

  // Binding `z` is what puts a plot in the cube, so a surface needs no `space()` —
  // and `space()` still sets the angle, which must change the picture.
  assert.notEqual(
    sheet,
    render_svg(plot(data(surf), surface, x(col.gx), y(col.gy), z(col.h), space(110, 40)))
  );

  // The mesh lines: the seam hairline each face already carried, handed to the caller.
  assert.match(
    render_svg(plot(data(surf), surface, x(col.gx), y(col.gy), z(col.h),
      style({ border_color: "white", border_size: 0.6 }))),
    /stroke="white"/
  );

  // A mapped opacity fades the sheet face by face — `color`'s per-face reading, one
  // channel over. A mesh has parts small enough to each hold one value, so it can
  // hold this one, and the sheet then thins where its measure is small.
  const faded = render_svg(
    plot(data(surf), surface, x(col.gx), y(col.gy), z(col.h), opacity(col.h)));
  const fades = new Set(faded.match(/fill-opacity="[0-9.]+"/g) || []);
  assert.ok(fades.size >= 20,
    `a mapped opacity should fade face by face, got ${fades.size} values`);
});

test("a surface without the cube, and a scatter, are refused with direction", () => {
  const surf = grid(15);
  // One failure rather than two, and the direction names both routes in plus the
  // mark that draws the same field in the plane.
  refuses(
    () => render_svg(plot(data(surf), surface, x(col.gx), y(col.gy))),
    /needs the cube[\s\S]*`zone`/
  );

  // A scatter is the empty panel this refusal exists to prevent.
  const scat = {
    sx: Array.from({ length: 60 }, (_, i) => ((i * 37) % 101) / 101),
    sy: Array.from({ length: 60 }, (_, i) => ((i * 53) % 97) / 97),
    sh: Array.from({ length: 60 }, (_, i) => ((i * 29) % 89) / 89),
  };
  refuses(
    () => render_svg(plot(data(scat), surface, x(col.sx), y(col.sy), z(col.sh))),
    /scatter rather than a grid/
  );

  // And the sentence that refusal advises must draw: the field raised, no `z()`.
  const est = render_svg(plot(data(scat), layer(surface, density), x(col.sx), y(col.sy), space()));
  assert.ok(faces(est) > 100, "surface * density should raise a mesh");

  // What is still refused is a floor of *slots*: categories leave air between
  // them, and tiles that float apart are not a sheet.
  refuses(
    () => render_svg(plot(data(scat), layer(surface, count), x(col.sx), y(col.sy), space())),
    /surface \* bin/
  );

  // A face spans the gap between two samples; two categories have no gap to span.
  // Toward `bar * count`, not `bar * bin`: over two categorical positions the
  // transform that makes cells is the one that tallies into the slots they already
  // are. This read `/bar.*bin/` until 2026-07-28, pinning a direction that was
  // itself refused.
  const cats = { ...surf, band: surf.gx.map((_, i) => (i % 2 ? "low" : "high")) };
  refuses(
    () => render_svg(plot(data(cats), surface, x(col.band), y(col.gy), z(col.h))),
    /bar \* count/
  );
});

test("a cut floor lays one plateau per cell where a node floor spans the gaps", () => {
  // `bin` cuts the floor into adjacent cells and the sheet lays a flat lid on each —
  // the terraced surface, for a design that measures one value per cell. A 3x3 grid
  // read as *nodes* is 2x2 blocks of four corners, so four faces; read as cells it
  // is nine lids plus the twelve risers that connect them.
  const t = [-2, 0, 2];
  const terr = {
    ta: t.flatMap((a) => t.map(() => a)),
    tb: t.flatMap(() => t),
  };
  terr.tv = terr.ta.map((a, i) => a * a + terr.tb[i] * terr.tb[i]);

  const nodes = render_svg(plot(data(terr), surface, x(col.ta), y(col.tb), z(col.tv)));
  assert.equal(faces(nodes), 4, "nine nodes are four faces");

  const lids = render_svg(
    plot(data(terr), layer(surface, bin(3), mean), x(col.ta), y(col.tb), z(col.tv))
  );
  assert.equal(faces(lids), 21, "nine cells are 9 lids + 12 risers");
});

// ---------------------------------------------------------------------------
// Polar — every mark that draws flat draws bent (spec §15)
//
// Five marks were refused in this space until 2026-07-26 on one recorded ground,
// *their straight edges would have to become arcs*. Three never needed one. What
// each check pins is the property the refusal was really about: a segment that
// **holds** a value across a span must follow the ring, since a chord falls
// inside the circle and puts the mark where the data is not.
// ---------------------------------------------------------------------------

test("every mark that draws flat draws in polar", () => {
  const wind = {
    dir: ["N", "N", "N", "E", "E", "E", "S", "S", "S", "W", "W", "W"],
    spd: [4, 5, 6, 8, 9, 11, 6, 7, 5, 3, 4, 2],
    season: ["Summer", "Winter", "Summer", "Winter", "Summer", "Winter",
             "Summer", "Winter", "Summer", "Winter", "Summer", "Winter"],
  };
  const band = { dir: ["N", "E", "S", "W"], lo: [2, 6, 4, 1], hi: [6, 11, 8, 5] };

  for (const [name, p] of [
    ["step", plot(data(wind), layer(step, mean), x(col.dir), y(col.spd), polar())],
    ["interval", plot(data(wind), layer(interval, range), x(col.dir), y(col.spd), polar())],
    ["box", plot(data(wind), box, x(col.dir), y(col.spd), polar())],
    ["ribbon", plot(data(band), layer(ribbon, bounds(col.lo, col.hi)), x(col.dir), polar())],
    ["zone", plot(data(wind), layer(zone, count), x(col.dir), y(col.season), polar())],
  ]) {
    const svg = render_svg(p);
    assert.ok(svg.includes("<svg"), `${name} does not draw in polar`);
    assert.ok(!svg.includes("NaN"), `${name} wrote NaN coordinates`);
  }
});

test("a stair's treads become arcs, and a band's boundaries do not", () => {
  const wind = {
    dir: ["N", "N", "E", "E", "S", "S", "W", "W"],
    spd: [4, 6, 8, 11, 6, 5, 3, 2],
  };
  const band = { dir: ["N", "E", "S", "W"], lo: [2, 6, 4, 1], hi: [6, 11, 8, 5] };
  const arcs = (svg) => (svg.match(/ A /g) || []).length;

  // The one genuinely new segment: a tread holds its value across a span of
  // angle, so it follows the ring. Flat, the same mark draws no arc at all.
  assert.ok(arcs(render_svg(plot(data(wind), layer(step, mean), x(col.dir), y(col.spd), polar()))) > 0);
  assert.equal(arcs(render_svg(plot(data(wind), layer(step, mean), x(col.dir), y(col.spd)))), 0);

  // A band's two boundaries run through the data's own vertices, which is
  // `line`'s geometry — the correction this made to the recorded refusal.
  assert.equal(
    arcs(render_svg(plot(data(band), layer(ribbon, bounds(col.lo, col.hi)), x(col.dir), polar()))),
    0,
    "a radar band needed no arc and drew one"
  );
});

test("a hexagonal mesh has no polar reading, and a rectangular one does", () => {
  const mesh = {
    a: Array.from({ length: 36 }, (_, i) => i % 6),
    b: Array.from({ length: 36 }, (_, i) => Math.floor(i / 6)),
  };
  // `bin(tiling = )`'s third refusal: a plane is what a tiling partitions, and a
  // bent plane has no distance for a hexagon to be regular against.
  refuses(
    () => render_svg(plot(data(mesh), layer(zone, bin({ tiling: "hex" })), x(col.a), y(col.b), polar())),
    /rect/
  );
  const rect = render_svg(plot(data(mesh), layer(zone, bin({ tiling: "rect" })), x(col.a), y(col.b), polar()));
  assert.ok((rect.match(/ A /g) || []).length > 0, "a rectangular mesh should bend into sectors");
});

// ---------------------------------------------------------------------------
// Space — the three slot marks stand on the cube's floor (spec §15)
//
// `interval` and `box` joined `bar` in the cube on 2026-07-26 and needed no
// ruling of their own: `is_slot_mark` had grouped the three since orientation
// was decided. The cube's remaining blanks are the other half — four *decided*
// refusals and two blocked on occlusion, and until this change every one of
// them said "not drawn yet".
// ---------------------------------------------------------------------------

const cubePlots = {
  site: [...Array(20).fill("North"), ...Array(20).fill("Center"), ...Array(20).fill("South")],
  season: Array.from({ length: 60 }, (_, i) => (i % 2 ? "Dry" : "Wet")),
  yield: Array.from({ length: 60 }, (_, i) => 50 + (i % 11) + (i < 20 ? 0 : i < 40 ? 8 : -4)),
};

test("interval and box stand on the cube's floor", () => {
  for (const [name, p] of [
    ["interval", plot(data(cubePlots), layer(interval, range), x(col.site), y(col.season), z(col.yield), space())],
    ["conf", plot(data(cubePlots), layer(interval, confidence), x(col.site), y(col.season), z(col.yield), space())],
    ["box", plot(data(cubePlots), box, x(col.site), y(col.season), z(col.yield), space())],
  ]) {
    const svg = render_svg(p);
    assert.ok(svg.includes("<svg"), `${name} does not stand in the cube`);
    assert.ok(!svg.includes("NaN"), `${name} wrote NaN coordinates`);
  }

  // One per **cell**, not one per row: six cells, each a span plus a crossed cap
  // at either end — 6 x 5 = 30 strokes carrying a linecap.
  const svg = render_svg(
    plot(data(cubePlots), layer(interval, range), x(col.site), y(col.season), z(col.yield), space()));
  assert.equal((svg.match(/stroke-linecap/g) || []).length, 30);
});

test("the cube's blanks say which of three things they are", () => {
  // Decided: a cube has no left to right, so a `line` would be sorted by an axis
  // the reader cannot see. It must give the ruling, not promise a renderer.
  assert.throws(
    () => render_svg(plot(data(cubePlots), line, x(col.yield), y(col.yield), z(col.yield), space())),
    (e) => {
      assert.match(e.message, /no left to right/);
      assert.match(e.message, /path/);
      assert.ok(!/not drawn yet|does not draw it yet/.test(e.message),
        `a decided refusal must not promise a renderer: ${e.message}`);
      return true;
    }
  );
  // Blocked on occlusion: a plane has no footprint to sort by. A different
  // sentence, and an `Unsupported` rather than an `Illegal`.
  refuses(
    () => render_svg(plot(data(cubePlots), rule, z(col.yield), space())),
    /footprint/
  );
  // An Unsupported refusal says, in the shared words, that the grammar allows the
  // sentence and this engine does not draw it, and it promises no future.
  assert.throws(
    () => render_svg(plot(data(cubePlots), rule, z(col.yield), space())),
    (e) => /valid grammar, but this engine does not draw it/.test(e.message)
      && !/\byet\b|for now|wait for/.test(e.message)
  );
});

test("the composed cut: bin supplies the cells, a statistic measures them", () => {
  // Which transform owns the measurement when two are composed (spec §5).
  // `bin` says where the cells are *and* what is in them, and only the first is
  // what makes it a `bin` — so composed with a statistic it keeps the cut and
  // gives the tally up. The binned mean profile, and the summary heatmap one
  // dimension up.
  const cut = render_svg(plot(data(df), layer(bar, bin, mean), x(col.x), y(col.y)));
  assert.match(cut, /<svg/);

  // Order cannot decide anything here: a cell has to exist before anything can
  // be measured in it, so the cut is prior rather than merely earlier.
  assert.equal(cut, render_svg(plot(data(df), layer(bar, mean, bin), x(col.x), y(col.y))));

  // And the statistic has to reach the plot. Until 2026-07-26 it did not: `bin`
  // overwrote the named column with its own tally, the reduction handed that
  // straight back, and only the axis *title* changed — a histogram under an axis
  // reading `Life`. Geometry, not text, is what settles it.
  const strip = (s) => s.replace(/<text[^<]*<\/text>/g, "");
  assert.notEqual(strip(cut), strip(render_svg(plot(data(df), layer(bar, bin), x(col.x)))),
    "the composed statistic must change the geometry, not just the label");
});

test("the other two synthesizing transforms cannot compose", () => {
  // `count` tallies into the cells the positions already own, so taking its
  // measurement away leaves nothing of it.
  refuses(
    () => render_svg(plot(data(df), layer(bar, count, mean), x(col.group), y(col.y))),
    /measures each cell twice/
  );
  // A `density` cell is a sample point of an estimate rather than a bucket
  // holding rows, so there is nothing inside one to reduce — its own reason.
  refuses(
    () => render_svg(plot(data(df), layer(bar, density, mean), x(col.x), y(col.y))),
    /not a bucket holding rows/
  );
  // Two synthesizing transforms: neither was handed a column, so neither can give
  // way. `proportion` left this class on 2026-07-26 — it rescales a measurement
  // rather than inventing one — so the pair here is `bin * count`.
  refuses(
    () => render_svg(plot(data(df), layer(bar, bin, count), x(col.x))),
    /neither was handed a column/
  );
  // `smooth` is refused against all four, `bin` included, for a reason none of
  // them share: it already averages locally as it fits.
  refuses(
    () => render_svg(plot(data(df), layer(bar, bin, smooth), x(col.x), y(col.y))),
    /asks one question twice/
  );
});

// ---------------------------------------------------------------------------
// `proportion` is a normalizer, and `stack({share})` fills a pile (spec §5)
// ---------------------------------------------------------------------------

// Read the drawn heights back as data values through the axis's own two ticks.
// Comparing the bars *with each other* is the point: the defect behind this
// session was twelve equal bars at 1/12, and the check that missed it read only
// the axis range. A range is not a shape.
function barValues(svg) {
  const ticks = [...svg.matchAll(/<text x="([0-9.]+)" y="([0-9.]+)">([0-9.]+)<\/text>/g)]
    .map((m) => [m[1], Number(m[2]), Number(m[3])]);
  // The y ticks share an x; the x ticks share a y. Take the commonest x rather
  // than a pixel threshold, which a short x label slips under.
  const tally = new Map();
  for (const [tx] of ticks) tally.set(tx, (tally.get(tx) ?? 0) + 1);
  const axis = [...tally.entries()].sort((a, b) => b[1] - a[1])[0][0];
  const on = ticks.filter(([tx]) => tx === axis);
  const perPx = (on[1][2] - on[0][2]) / (on[0][1] - on[1][1]);
  return [...svg.matchAll(/<rect[^>]*height="([0-9.]+)"[^>]*fill-opacity/g)]
    .map((m) => Number(m[1]))
    .filter((h) => h !== 12)          // drop legend swatches
    .map((h) => h * perPx);
}

const share = {
  dir: [...Array(6).fill("N"), ...Array(10).fill("E"), ...Array(4).fill("S"), ...Array(20).fill("W")],
  // Uneven inside each slot as well as between them: an alternating split makes
  // every slot 50/50, which a fill that ignored the values would also draw.
  season: [
    ...Array(4).fill("Su"), ...Array(2).fill("Wi"),
    ...Array(3).fill("Su"), ...Array(7).fill("Wi"),
    ...Array(1).fill("Su"), ...Array(3).fill("Wi"),
    ...Array(15).fill("Su"), ...Array(5).fill("Wi"),
  ],
  v: Array.from({ length: 40 }, (_, i) => i + 1),
};
// Skewed on purpose: a uniform column binned evenly gives near-equal bars, the
// one shape this test must be able to tell apart from the 1/12 defect.
const skew = { v: Array.from({ length: 200 }, (_, i) => Math.round(Math.exp((i * 4.6) / 199))) };
const total = (xs) => xs.reduce((a, b) => a + b, 0);

test("`proportion` normalizes over the whole frame, split or not", () => {
  const plain = total(barValues(render_svg(plot(data(share), layer(bar, proportion), x(col.dir)))));
  assert.ok(Math.abs(plain - 1) < 0.01, `bare proportion summed to ${plain}`);
  // The fix. A `color` split used to give each group its own denominator, so the
  // plot summed to 2 — two conditional distributions, where §5 had always said
  // the word means a share of the whole frame (Law 6).
  const split = total(barValues(render_svg(
    plot(data(share), layer(bar, proportion), x(col.dir), color(col.season)))));
  assert.ok(Math.abs(split - 1) < 0.01, `a split proportion summed to ${split}`);
});

test("the relative-frequency histogram is the histogram's counts over n", () => {
  // Refused for one day as two synthesizing transforms. The bars must *differ* —
  // all-equal is the 1/12 defect itself.
  const h = barValues(render_svg(plot(data(skew), layer(bar, bin(12), proportion), x(col.v))));
  assert.equal(h.length, 12);
  assert.ok(Math.abs(total(h) - 1) < 0.01, `shares summed to ${total(h)}`);
  assert.ok(new Set(h.map((v) => v.toFixed(3))).size > 1, "twelve equal bars — the 1/12 defect is back");
  const n = barValues(render_svg(plot(data(skew), layer(bar, bin(12)), x(col.v))));
  const nt = total(n);
  assert.ok(h.every((s, i) => Math.abs(n[i] / nt - s) < 0.01));
});

test("`stack({ share: true })` fills every pile to 1, on any measurement", () => {
  const tops = barValues(render_svg(plot(data(share), layer(bar, count, stack({ share: true })),
    x(col.dir), color(col.season))));
  const half = tops.length / 2;
  for (let i = 0; i < half; i += 1) {
    assert.ok(Math.abs(tops[i] + tops[i + half] - 1) < 0.01,
      `a filled pile reached ${tops[i] + tops[i + half]}`);
  }
  assert.ok(new Set(tops.map((v) => v.toFixed(3))).size > 1, "the fill lost the composition");
  // It composes with any measurement, which is why it is a `stack` parameter and
  // not a second reading of `proportion`: there is no column for `proportion` to sum.
  render_svg(plot(data(share), layer(bar, sum, stack({ share: true })),
    x(col.dir), y(col.v), color(col.season)));
  refuses(() => stack({ share: 1 }), /is true or false/);
});

test("`stack({ baseline })` hangs the pile, and a displaced axis draws no numbers", () => {
  // The streamgraph. A displaced pile draws no numbers on the measure axis: no
  // value on it corresponds to a measurement once the foot has moved.
  const flows = data({
    t: [1, 2, 3, 4, 5, 6, 1, 2, 3, 4, 5, 6, 1, 2, 3, 4, 5, 6],
    g: ["a", "a", "a", "a", "a", "a", "b", "b", "b", "b", "b", "b",
      "c", "c", "c", "c", "c", "c"],
    v: [4, 9, 3, 8, 2, 7, 5, 5, 5, 5, 5, 5, 2, 3, 9, 2, 8, 3],
  }, { name: "flows" });
  const draw = (t) => render_svg(plot(flows, layer(area, t), x(col.t), y(col.v), color(col.g)));
  const ticks = (s) => (s.match(/>[^<>]+<\/text>/g) || [])
    .map((t) => t.slice(1, -7)).filter((t) => /^-?[0-9.]+$/.test(t));
  const plain = draw(stack);
  const strm = draw(stack({ baseline: "wiggle" }));
  assert.ok(ticks(plain).length > ticks(strm).length,
    "a displaced pile should drop its measure-axis numbers");
  assert.ok(ticks(strm).length > 0, "the domain axis lost its numbers too");
  // Displacing moves the pile; it never changes a thickness, so the band count holds.
  assert.equal((plain.match(/<polygon/g) || []).length,
    (strm.match(/<polygon/g) || []).length);
  refuses(() => stack({ baseline: 1 }), /is one of/);
  refuses(() => draw(stack({ baseline: "sym" })), /is not a baseline/);
  refuses(() => render_svg(plot(flows, layer(area, stack({ baseline: "center" })),
    x(col.t), y(col.v), color(col.g), polar())), /no origin to spare/);
});

// A centered pile of one bar is a funnel (2026-11-06): no split, each stage's bar
// hung from its middle. The floor still refuses an unsplit pile. The same block
// runs in all four bindings.
// A zone in a slot takes `gap` (2026-11-06): the waterfall's air, once two columns
// computed in the host (k ± 0.35), is the same picture at gap 0.3. A zone with no
// slot side refuses it. The same block runs in all four bindings.
test("a zone in a slot leaves its gap empty", () => {
  const gz = { k: ["a", "b", "c"], lo: [0, 1, 2], hi: [1, 3, 2.5],
    left: [-0.35, 0.65, 1.65], right: [0.35, 1.35, 2.35] };
  const t = () => data(gz, { name: "gz" });
  assert.equal(
    render_svg(plot(t(), layer(zone, bounds(col.lo, col.hi, { start: col.left, end: col.right })), x(col.k))),
    render_svg(plot(t(), layer(zone, bounds(col.lo, col.hi)), x(col.k), style({ gap: 0.3 }))));
  refuses(() => render_svg(plot(t(), layer(zone, bounds(col.lo, col.hi)), x(col.lo),
    style({ gap: 0.3 }))), /takes no side from a slot/);
});

// A zone over dates takes the step between them as its slot, as a bar does
// (2026-11-07): candle bodies over trading days take `gap` and are one width. And
// a color split keeps a text axis in the table's order, as `point` always did. The
// same block runs in all four bindings.
test("a zone over dates takes a slot, and a color split keeps the table's order", () => {
  const gd = {
    day: [new Date("2026-03-05T00:00"), new Date("2026-03-06T00:00"), new Date("2026-03-09T00:00")],
    open: [1, 2, 3], close: [2, 1, 4],
  };
  let svg = render_svg(plot(data(gd, { name: "gd" }), x(col.day), layer(zone, bounds(col.open, col.close)),
    style({ gap: 0.4, opacity: 0.987 })));
  const w = [...svg.matchAll(/width="([0-9.]+)"(?= height="[0-9.]+" fill="[^"]+" fill-opacity="0.987")/g)]
    .map((m) => m[1]);
  assert.equal(w.length, 3, `three candle bodies, got ${w}`);
  assert.equal(new Set(w).size, 1, `of one width, got ${w}`);
  const gt = { k: ["d", "b", "c", "a"], v: [1, 2, 3, 4], g: ["one", "two", "one", "two"] };
  svg = render_svg(plot(data(gt, { name: "gt" }), x(col.k), layer(interval, bounds(col.v, col.v)), color(col.g)));
  const at = ["d", "b", "c", "a"].map((k) => svg.indexOf(`>${k}</text>`));
  assert.ok(Math.min(...at) >= 0, `every category on the axis, got ${at}`);
  assert.deepEqual(at, [...at].sort((p, q) => p - q), `in the table's order, got ${at}`);
});

// A waterfall is a running total from the previous one (2026-11-06):
// `cumulative({ start_from: "previous" })` stands each bar on the total before it,
// a label at its step's middle, and `direction` is written for the color. A line
// has no start to move, and a start it does not know is refused. The same block runs
// in all four bindings.
test("bar with cumulative from the previous total draws a waterfall", () => {
  const wf = { item: ["Revenue", "Costs", "Tax"], amount: [500, -290, -50] };
  const t = () => data(wf, { name: "wf" });
  const previous = () => cumulative({ start_from: "previous" });
  const svg = render_svg(plot(t(), x(col.item), y(col.amount), layer(bar, previous()),
    color(col.direction), layer(text, previous()), label(col.amount)));
  assert.ok(svg.includes(">-290<") && svg.includes(">increase<") && svg.includes(">decrease<"));
  refuses(() => render_svg(plot(t(), x(col.item), y(col.amount), layer(line, previous()))),
    /has no start to move/);
  refuses(() => render_svg(plot(t(), x(col.item), y(col.amount),
    layer(bar, cumulative({ start_from: "elsewhere" })))), /is not a place a running total starts from/);
  refuses(() => cumulative({ start_from: 1 }), /"zero" or "previous"/);
  const closing = () => cumulative({ start_from: "previous", total: true });
  const closed = render_svg(plot(t(), x(col.item), y(col.amount), layer(bar, closing()),
    layer(text, closing()), label(col.amount)));
  assert.ok(closed.includes(">total<") && closed.includes(">160<"));
  refuses(() => render_svg(plot(t(), x(col.item), y(col.amount),
    layer(bar, cumulative({ total: true })))), /every bar already starts at zero/);
  // `direction` takes a named palette as a column of the table does: every level
  // drawn needs a name, the closing bar's included.
  const named = render_svg(plot(t(), x(col.item), y(col.amount), layer(bar, closing()),
    color(col.direction), palette({ increase: "seagreen", decrease: "indianred", total: "steelblue" })));
  assert.ok(named.includes("steelblue"));
  refuses(() => render_svg(plot(t(), x(col.item), y(col.amount), layer(bar, closing()),
    color(col.direction), palette({ increase: "seagreen", decrease: "indianred" }))),
    /leaves out "total"/);
});

test("a centered stack of one bar per stage draws a funnel", () => {
  const funnel = { stage: ["Visit", "Download", "Buy"], n: [10, 6, 2] };
  const svg = render_svg(plot(data(funnel, { name: "funnel" }), y(col.stage), x(col.n),
    layer(bar, stack({ baseline: "center" }))));
  const mids = [...svg.matchAll(
    /<rect x="([0-9.]+)" y="[0-9.]+" width="([0-9.]+)" height="[0-9.]+" fill="#4e79a7"/g)]
    .map((m) => Number(m[1]) + Number(m[2]) / 2);
  assert.equal(mids.length, 3);
  assert.ok(Math.max(...mids) - Math.min(...mids) < 0.01, String(mids));
  refuses(() => render_svg(plot(data(funnel, { name: "funnel" }), y(col.stage), x(col.n),
    layer(bar, stack))), /no groups to pile up/);
});

test("a composed `proportion` still checks the column it rescales", () => {
  // It synthesizes nothing when something else measured, so its `y` names an
  // input column. Found by a reader looking at a plot: `bar * sum * proportion +
  // y(pop)` — `pop` renamed `population` in the book's own data — drew an empty
  // panel on fabricated 0..1 axes.
  refuses(
    () => render_svg(plot(data(share), layer(bar, sum, proportion), x(col.dir), y(col.nosuchcolumn))),
    /not in the data/
  );
  // …while a bare `proportion` still names the column it writes, which since
  // 2026-10-09 is its own name, `proportion`, and no other.
  render_svg(plot(data(share), layer(bar, proportion), x(col.dir), y(col.proportion)));
  refuses(() => render_svg(plot(data(share), layer(bar, proportion), x(col.dir), y(col.whatever))),
    /Write `y\(proportion\)`/);
});

// --- the violin: the slot reading of `density` (spec §5) ---------------------
//
// Not a new mark, and the test says so by drawing it with the two that already
// exist: `ribbon` closes on its own reflection, `area` on the slot's center line.
const viol = {
  grp: [...Array(40).fill("wide"), ...Array(10).fill("narrow")],
  v: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].flatMap((n) => [n, n, n, n, n]),
};
const npolys = (spec) => (render_svg(spec).match(/<polygon/g) || []).length;

test("`ribbon * density` and `area * density` over a category draw violins", () => {
  assert.equal(npolys(plot(data(viol), layer(ribbon, density), x(col.grp), y(col.v))), 2);
  assert.equal(npolys(plot(data(viol), layer(area, density), x(col.grp), y(col.v))), 2);
  // Lying down, the orientation read off the bindings — the form with room for
  // long category names, exactly as `box + x(pay) + y(dept)` is.
  assert.equal(npolys(plot(data(viol), layer(ribbon, density), x(col.v), y(col.grp))), 2);
});

test("`density({ compare })` reads only in the violin, and by name", () => {
  const counted = render_svg(plot(data(viol), layer(ribbon, density), x(col.grp), y(col.v)));
  const shaped = render_svg(
    plot(data(viol), layer(ribbon, density({ compare: "shape" })), x(col.grp), y(col.v))
  );
  assert.notEqual(counted, shaped, "`compare` had no effect on the plot");
  refuses(
    () => render_svg(plot(data(viol), layer(line, density({ compare: "count" })), x(col.v))),
    /no slots/
  );
  refuses(
    () => render_svg(plot(data(viol), layer(ribbon, density({ compare: "area" })), x(col.grp), y(col.v))),
    /not a reading this engine has/
  );
  // The curve is still not a band: a `ribbon` needs two boundaries, and one
  // estimate along a continuous axis gives it one.
  refuses(() => render_svg(plot(data(viol), layer(ribbon, density), x(col.v))), /violin/);
});

test("the ridgeline: the half violin laid down, overlapped and traced", () => {
  assert.equal(
    npolys(plot(data(viol), layer(area, density({ reach: 2.5 })), x(col.v), y(col.grp))), 2);
  const traced = render_svg(plot(data(viol), layer(line, density), x(col.v), y(col.grp)));
  assert.ok(!traced.includes("<polygon"), "a traced violin fills nothing");
  assert.ok(traced.includes("<path"), "a traced violin strokes something");
  assert.notEqual(
    render_svg(plot(data(viol), layer(area, density({ reach: 2.5 })), x(col.v), y(col.grp))),
    render_svg(plot(data(viol), layer(area, density), x(col.v), y(col.grp))),
    "`density({ reach })` had no effect"
  );
  refuses(
    () => render_svg(plot(data(viol), layer(line, density({ reach: 2 })), x(col.v))),
    /no slots/
  );
  refuses(() => density({ reach: -1 }), /positive number/);
});

// ---------------------------------------------------------------------------
// Nest — the panel packed with regions (spec §15)
//
// The third answer to what carries a share: length flat, angle in polar, area
// here. What is checked is the property a treemap is read for — the regions are
// the panel and each is its own share of it — plus the refusals the space owns.
// ---------------------------------------------------------------------------

const sales = {
  region: ["North", "North", "South", "South", "East", "East", "West"],
  product: ["widgets", "gadgets", "widgets", "gadgets", "widgets", "gadgets", "widgets"],
  revenue: [32, 14, 25, 8, 19, 11, 6],
};

// Every packed cell as [x, y, w, h]. The legend's swatches carry `rx=` and the
// outer region outlines are `fill="none"`; neither is a cell. The leading space
// in each key matters — without it `width=` also matches `stroke-width=`.
function cells(svg) {
  return svg
    .split("\n")
    .filter((l) => l.includes("<rect") && l.includes("fill-opacity"))
    .filter((l) => !l.includes("rx=") && !l.includes('fill="none"'))
    .map((l) => ["x", "y", "width", "height"].map((k) => Number(l.split(` ${k}="`)[1].split('"')[0])));
}

test("every packed region is its share of the panel", () => {
  const one = render_svg(
    plot(data(sales), layer(bar, sum), y(col.revenue), color(col.region), nest()));
  const cl = cells(one);
  assert.equal(cl.length, 4, "expected one region per region-name");
  const total = cl.reduce((t, c) => t + c[2] * c[3], 0);
  const shares = cl.map((c) => (c[2] * c[3]) / total).sort((a, b) => a - b);
  // North 46, South 33, East 30, West 6 — of 115.
  const want = [6, 30, 33, 46].map((v) => v / 115);
  for (const [i, got] of shares.entries()) {
    assert.ok(Math.abs(got - want[i]) < 0.002, `region got ${got} of the panel, wanted ${want[i]}`);
  }
});

test("a packed panel draws no axes and the flat one does", () => {
  const packed = render_svg(
    plot(data(sales), layer(bar, sum), y(col.revenue), color(col.region), nest()));
  const flat = render_svg(
    plot(data(sales), layer(bar, sum), x(col.region), y(col.revenue), color(col.region)));
  assert.ok(!packed.includes('stroke="#5a5a64"'), "a packed panel drew axis lines");
  assert.ok(flat.includes('stroke="#5a5a64"'), "the flat sentence drew none, so this proves nothing");
});

test("a bound position packs a second level inside each region", () => {
  const two = render_svg(
    plot(data(sales), layer(bar, sum), x(col.region), y(col.revenue), color(col.product), nest()));
  const outlines = (s) => s.split("\n").filter((l) => l.includes("<rect") && l.includes('fill="none"'));
  assert.equal(outlines(two).length, 4, "expected one outline per region");
  const one = render_svg(
    plot(data(sales), layer(bar, sum), y(col.revenue), color(col.region), nest()));
  assert.equal(outlines(one).length, 0, "a one-level packing outlined a region against nothing");
});

// A bar written on its side packs as the upright one does: a packing has no
// direction. The rectangles are compared; the read-aloud label and the ids
// derived from it name the sentence as written.
test("a packing draws a sentence and its sideways twin alike", () => {
  const rects = (s) => s.split("\n").filter((l) => l.includes("<rect"));
  const two = render_svg(
    plot(data(sales), layer(bar, sum), x(col.region), y(col.revenue), color(col.product), nest()));
  const sideways = render_svg(
    plot(data(sales), layer(bar, sum), x(col.revenue), y(col.region), color(col.product), nest()));
  assert.deepEqual(rects(sideways), rects(two), "the sideways sentence packed differently");
  const one = render_svg(
    plot(data(sales), layer(bar, sum), y(col.revenue), color(col.region), nest()));
  const oneSide = render_svg(
    plot(data(sales), layer(bar, sum), x(col.revenue), color(col.region), nest()));
  assert.deepEqual(rects(oneSide), rects(one), "the one-level sideways sentence packed differently");
});

test("the packed space refuses what a packing cannot hold", () => {
  refuses(
    () => render_svg(plot(data(sales), layer(bar, sum, stack), y(col.revenue), color(col.region), nest())),
    /own region/
  );
  refuses(
    () => render_svg(plot(data(sales), layer(bar, sum), y(col.revenue), color(col.region), nest(),
                          x_label("Revenue"))),
    /names an axis/
  );
  refuses(
    () => render_svg(plot(data(sales), point, x(col.revenue), y(col.revenue), nest())),
    /placed by a position/
  );
  refuses(
    () => render_svg(plot(data(sales), layer(bar, sum), y(col.revenue, { scale: "log" }),
                          color(col.region), nest())),
    /share of the total/
  );
  refuses(() => nest(90), /takes no arguments/);
});

// A label at the center of its own region — what makes a packing readable once
// the split is too wide for a legend to decode (2026-07-27). The label layer
// needs no `x`: a packing places by region, which is Law 7's third relaxation.
test("a packed label sits inside its own region", () => {
  const svg = render_svg(
    plot(data(sales), bar, y(col.revenue), color(col.region),
         text, label(col.product), nest()));
  // A mark's label carries `fill-opacity` and the legend's key entries do not —
  // the same discriminator `cells()` uses one element over, and needed for the
  // same reason: the key spells out the very strings the labels draw, so
  // counting those would pass whether or not the mark drew anything.
  const names = svg.split("\n")
    .filter((l) => l.trim().startsWith("<text") && l.includes("fill-opacity"));
  assert.ok(names.length > 0, "a packed label drew nothing");
  // Every drawn label sits inside a cell the bar drew, which is the property
  // that makes the mark worth having: the two marks read one packing, so a name
  // cannot land in a rectangle its own row did not get.
  const boxes = cells(svg);
  for (const row of names) {
    const lx = Number(row.split('<text x="')[1].split('"')[0]);
    assert.ok(boxes.some(([bx, , bw]) => bx <= lx && lx <= bx + bw),
              `a label landed outside every region: ${row}`);
  }
});

test("a nudge is refused in a packed panel, where a label covers no point", () => {
  refuses(
    () => render_svg(plot(data(sales), bar, y(col.revenue), color(col.region),
                          text, label(col.product), style({ nudge: "up" }), nest())),
    /covers no point/
  );
});

// ---------------------------------------------------------------------------
// Composition — separate plots arranged on one page (spec §11)
//
// `across()`/`down()` split one plot by a column; `beside()`/`below()` arrange
// two plots. The pair R spells with one operator and an operand type, this
// binding spells with two words — the same trade every operator here makes.
//
// The engine's one rule does the rest: the same column on the same axis in two
// composed plots is one axis — one scale, one panel extent, drawn once.
// ---------------------------------------------------------------------------

const cars = {
  speed: [4, 4, 7, 7, 8, 9, 10, 10, 10, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13, 14,
          14, 14, 14, 15, 15, 15, 16, 16, 17, 17, 17, 18, 18, 18, 18, 19, 19, 19,
          20, 20, 20, 20, 20, 22, 23, 24, 24, 24, 24, 25],
  dist: [2, 10, 4, 22, 16, 10, 18, 26, 34, 17, 28, 14, 20, 24, 28, 26, 34, 34, 46,
         26, 36, 60, 80, 20, 26, 54, 32, 40, 32, 40, 50, 42, 56, 76, 84, 36, 46, 68,
         32, 48, 52, 56, 64, 66, 54, 70, 92, 93, 120, 85],
};
const scatter = () => plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist));
const topHist = () =>
  plot(data(cars, { name: "cars" }), layer(bar, bin), x(col.speed), theme({ height: 120 }));
const sideHist = () =>
  plot(data(cars, { name: "cars" }), layer(bar, bin), y(col.dist), theme({ width: 120 }));

test("below(top, beside(main, right)) composes three plots into one page", () => {
  const page = below(topHist(), beside(scatter(), sideHist()));
  const svg = render_svg(page);
  assert.equal(svg.match(/<svg/g).length, 4, "one document holding three plots");

  // The panels of the two plots sharing `speed` run over the same pixels — the
  // whole promise of a marginal plot, and the reason it is not just two plots.
  const panels = [...svg.matchAll(/<rect x="([0-9.]+)" y="[0-9.]+" width="[0-9.]+"[^>]*fill="#f5f5f8"/g)];
  assert.ok(Math.abs(Number(panels[0][1]) - Number(panels[1][1])) < 0.01,
            "the marginal histogram's panel starts where the scatter's does");
  // And the shared axis is drawn once, by the plot nearest the edge it lives on.
  assert.equal(svg.match(/>Speed</g).length, 1, "a shared axis is named once");
});

test("unrelated plots compose without sharing anything", () => {
  const svg = render_svg(beside(scatter(), plot(data(cars, { name: "cars" }), layer(bar, bin), x(col.dist))));
  assert.equal(svg.match(/<svg/g).length, 3);
});

// The other three bindings spell grouping with parentheses and had to be taught
// to refuse it: `plot + (data(df) + point + area)` kept the table, returned, and
// the marks inside stopped existing. JavaScript has no `+` to overload, so the
// same mistake arrives as a plot handed to `plot()` as an argument. It must name
// what happened rather than claim a `Plot` is a bare table, which is the branch
// it used to fall into.
test("a plot cannot be an argument to another plot", () => {
  const note = { speed: [10], dist: [40] };
  refuses(
    () => plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist),
               plot(data(note, { name: "note" }), point)),
    /cannot be an argument to another plot/
  );
  refuses(
    () => plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist),
               plot(data(note, { name: "note" }), point)),
    /beside\(\) *` *or *`? *below\(\)|beside\(\)/
  );
  // The bare-table message is a different mistake and must not have been taken over.
  refuses(() => plot(data(cars, { name: "cars" }), point, note), /starts with `data\(\)`/);

  // Repeating `data()` per mark is the direction the refusal gives, and it works.
  const seq = plot(data(cars, { name: "cars" }), x(col.speed), y(col.dist), line,
                   data(note, { name: "note" }), point,
                   data(note, { name: "note" }), area);
  // `plot()` seals every layer into `spec.layers`; nothing is left open.
  assert.equal(seq.spec.layers.length, 3);
  assert.deepEqual(
    seq.spec.layers.map((l) => l.data ?? "<default>"),
    ["<default>", "note", "note"]
  );
});

// `theme({ panel_width, panel_height })` is each panel's size, and the image is
// what it takes to hold them: a legend widens the image, never the panel, and
// composed, each plot keeps its panels' size.
test("theme({ panel_width, panel_height }) sizes each panel, and the image fits round it", () => {
  const panelSizes = (svg) =>
    [...svg.matchAll(/<clipPath id="[^"]*"><rect [^>]*>/g)].map(([r]) => [
      Number(r.match(/ width="([0-9.]+)"/)[1]),
      Number(r.match(/ height="([0-9.]+)"/)[1]),
    ]);
  const imageWidth = (svg) => Number(svg.match(/ width="([0-9.]+)"/)[1]);
  const sized = (...more) =>
    plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist), ...more,
      theme({ panel_width: 300, panel_height: 200 }));
  const plain = render_svg(sized());
  const keyed = render_svg(sized(color(col.dist)));
  for (const svg of [plain, keyed, render_svg(beside(sized(), sized(color(col.dist))))]) {
    const got = panelSizes(svg);
    assert.ok(got.length && got.every(([w, h]) => Math.abs(w - 300) < 0.5 && Math.abs(h - 200) < 0.5),
      `300 by 200 panels, got ${JSON.stringify(got)}`);
  }
  assert.ok(imageWidth(keyed) > imageWidth(plain) + 20,
    "a legend widens the image around a stated panel, not the panel");
  refuses(() => theme({ panel_width: 10 }), /at least 20/);
  refuses(() => render_svg(plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist),
    theme({ panel_width: 300, width: 500 }))), /cannot keep both/);
  refuses(() => beside(sized(), sized(), theme({ panel_width: 200 })), /describes a panel/);
});

test("theme({ width, height }) is the image alone and the cell composed", () => {
  const alone = render_svg(plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist),
                                theme({ width: 400, height: 300 })));
  assert.match(alone, /width="400" height="300"/);
  refuses(() => theme({ width: 10 }), /at least 40/);
  const tall = (height) =>
    plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist), theme({ height }));
  refuses(() => render_svg(below(tall(500), tall(500), theme({ height: 600 }))),
    /makes 1020px; the arrangement has 600/);
  // An ask is pixels: a page with no size of its own is as big as its plots ask,
  // the gap between them included, and plots side by side share one height.
  assert.match(render_svg(below(tall(300), tall(300))), /width="800" height="620"/);
  refuses(() => render_svg(beside(tall(100), tall(200))), /share one height/);
});

// And a *page* states its own size, which is the one sentence no cell can write.
// Composed side by side, two plots divide the page's width and share one
// height, which the page states, or a plot on it asks for. A
// `theme()` among the figures is how JavaScript spells `(a | b) + theme(...)`.
test("a page states its own size, and takes the canvas when it does not", () => {
  const sized = render_svg(beside(scatter(), scatter(), theme({ height: 310 })));
  assert.match(sized, /width="800" height="310"/);
  assert.match(render_svg(beside(scatter(), scatter())), /width="800" height="600"/);
  // The size is the only theme property whose subject is the figure. Every
  // other one describes a panel, and a page has none.
  refuses(() => beside(scatter(), scatter(), theme({ grid: "none" })), /describes a panel/);
  refuses(() => beside(scatter(), scatter(), theme("minimal")), /describes a panel/);
  refuses(() => beside(scatter(), scatter(), theme({ sketch: true })), /describes a panel/);
});

// There is no `+` to refuse here and no `facet()` to mis-join — JavaScript spells
// both with words, so the only way to misuse a page is to hand `beside()`/`below()`
// something that is not a plot, or only one of them.
test("a page is arranged, and says what it arranges", () => {
  refuses(() => beside(scatter()), /two or more plots/);
  refuses(() => beside(scatter(), point), /arranges plots/);
  refuses(() => below(scatter(), across(col.speed)), /arranges plots/);
  // A theme is set aside before the plots are counted, so the arity a reader is
  // asked for is the one they wrote.
  refuses(() => beside(scatter(), theme({ height: 310 })), /two or more plots/);
});

// --- partition: a hierarchy in columns, one ring per level -------------------
test("a partition is the icicle flat and the sunburst bent", () => {
  const budget = {
    group: ["A", "A", "A", "B"],
    item: ["p", "q", "q", "r"],
    detail: [null, "deep", "also", null],
    amount: [4, 3, 3, 10],
  };
  const tree = () => layer(zone, partition(col.group, col.item, col.detail));
  const sun = render_svg(plot(data(budget, { name: "budget" }), tree(),
    x(col.amount), color(col.group), polar()));
  assert.match(sun, /<path/);
  const icicle = render_svg(plot(data(budget, { name: "budget" }), tree(),
    x(col.amount), color(col.group)));
  assert.match(icicle, /<rect/);
  assert.notStrictEqual(sun, icicle, "bending the space changes the picture");

  // The second reader: one computation feeds a rectangle and a label.
  const named = render_svg(plot(data(budget, { name: "budget" }), tree(), x(col.amount),
    layer(text, partition(col.group, col.item, col.detail)), label(col.name), polar()));
  assert.match(named, />deep</);

  // A label naming the weight prints each node's weight, not its place.
  const amounts = (s) => [...s.matchAll(/>([0-9.]+)</g)].map((m) => Number(m[1])).sort((a, b) => a - b);
  const crossed = render_svg(plot(data(budget, { name: "budget" }),
    layer(zone, partition(col.group, col.item, { cross: true })), x(col.amount),
    layer(text, partition(col.group, col.item, { cross: true })), label(col.amount)));
  assert.deepEqual(amounts(crossed), [4, 6, 10]);
  const nested = render_svg(plot(data(budget, { name: "budget" }),
    layer(zone, partition(col.group, col.item)), x(col.amount),
    layer(text, partition(col.group, col.item)), label(col.amount)));
  assert.deepEqual(amounts(nested), [4, 6, 10, 10, 10]);
});

test("a partition refuses what it cannot mean", () => {
  const budget = { group: ["A", "B"], item: ["p", "q"], amount: [4, 6] };
  refuses(() => render_svg(plot(data(budget, { name: "budget" }),
    layer(bar, partition(col.group, col.item)), x(col.amount))), /no reading for a region/);
  refuses(() => partition(), /outermost first/);
  const mixed = { group: ["A", "A"], item: [null, "p"], amount: [5, 5] };
  refuses(() => render_svg(plot(data(mixed, { name: "mixed" }),
    layer(zone, partition(col.group, col.item)), x(col.amount))), /value of its own/);
});

// --- flow: a magnitude laid through its stages -------------------------------
// Three marks read one layout: `ribbon` the bands, `zone` the slots, `text` the
// names. The band is the renderer's first cubic curve, and two renders of one
// sentence are one picture.
test("`flow` lays bands, slots and names from one layout", () => {
  const voyage = {
    klass: ["First", "First", "Third", "Third"],
    survived: ["yes", "no", "yes", "no"],
    n: [203, 122, 178, 528],
  };
  const alluvial = () => render_svg(plot(data(voyage, { name: "voyage" }), y(col.n),
    layer(ribbon, flow(col.klass, col.survived)), color(col.klass),
    layer(zone, flow(col.klass, col.survived)),
    layer(text, flow(col.klass, col.survived)), label(col.name)));
  const first = alluvial();
  assert.match(first, / C /, "a flow's band is a cubic curve");
  assert.match(first, /<rect/, "a flow's slots are rectangles");
  assert.match(first, />First</, "`label(col.name)` names each slot");
  assert.strictEqual(first, alluvial(), "one flow sentence is one picture, every run");

  refuses(() => flow(col.klass), /at least two stage columns/);
  // The endpoint clause, and the spelling. `col.class` is legal here — the
  // accessor is a Proxy, so a reserved word is a fine property key — and it is
  // what the book's table actually calls that column.
  {
    let msg = "";
    try { flow(col.class); } catch (e) { msg = e.message; }
    assert.ok(msg.includes("`col.class` to its `col.survived`"),
      `the refusal must name its example's own endpoints: ${msg}`);
    assert.ok(!msg.includes("col.klass"),
      `the refusal must not send a reader to a column no table has: ${msg}`);
  }
  refuses(() => render_svg(plot(data(voyage, { name: "voyage" }), y(col.n),
    layer(bar, flow(col.klass, col.survived)))), /no reading for that/);
  refuses(() => render_svg(plot(data(voyage, { name: "voyage" }), x(col.klass),
    layer(ribbon, flow(col.klass, col.survived)))), /reorder `flow\(\.\.\.\)`'s arguments/);
  refuses(() => render_svg(plot(data(voyage, { name: "voyage" }), y(col.n),
    layer(ribbon, flow(col.klass, col.survived)), color(col.n))),
    /needs a categorical/);
});

// --- network: a graph placed by its layout ----------------------------------
test("`edge`, `point` and `text` read one layout in `network()`", () => {
  const trade = {
    exporter: ["Korea", "Korea", "Japan", "China"],
    importer: ["Japan", "China", "China", "India"],
    tons: [3, 4, 3, 2],
  };
  const web = () => render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)), opacity(col.tons),
    layer(point, layout(col.exporter, col.importer)), size(col.degree),
    layer(text, layout(col.exporter, col.importer), repel), label(col.name),
    network()));
  const first = web();
  assert.match(first, /<line/, "a network draws its edges as strokes");
  assert.match(first, />Korea</, "`label(col.name)` names each node");
  assert.doesNotMatch(first, /tick/, "the graph-theoretic space draws no ticks");
  assert.strictEqual(first, web(), "one network sentence is one picture, every run");
  const cube = render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)),
    layer(point, layout(col.exporter, col.importer)),
    space({ turn: 40, tilt: 20 })));
  assert.notStrictEqual(first, cube, "the network's cube, written space(), changes the picture");
  refuses(() => render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)), network({ turn: 40, tilt: 20 }))),
    /write `space\(turn = 40, tilt = 20\)` in place of `network\(turn = 40, tilt = 20\)`/);

  refuses(() => render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)))), /network\(\)/);
  refuses(() => render_svg(plot(data(trade, { name: "trade" }),
    layer(point), network())), /edge \* layout\(from, to\)/);
  refuses(() => layout(), /`layout\(col\.name\)`, where one row is one node/);
});

// The node table: `layout(col.name)` with one column reads one row per node,
// placed by the edges. A row no edge names is drawn too, and an edge table's
// request carries no `node` key.
test("`layout(col.name)` reads a node table, placed by the edges", () => {
  const trade = {
    exporter: ["Korea", "Korea", "Japan", "China"],
    importer: ["Japan", "China", "China", "India"],
  };
  const nations = {
    nation: ["Korea", "Japan", "China", "India", "Laos"],
    region: ["East", "East", "East", "South", "South"],
    people: [52, 125, 1410, 1430, 7],
  };
  const web = render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)),
    data(nations, { name: "nations" }), layer(point, layout(col.nation)),
    color(col.region), size(col.people),
    data(nations, { name: "nations" }), layer(text, layout(col.nation)), label(col.nation),
    network()));
  assert.match(web, />Laos</, "a node table's row that no edge names is drawn");
  assert.match(web, />South</, "a node table's own column keys the legend");
  const p = plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)),
    data(nations, { name: "nations" }), layer(point, layout(col.nation)), network());
  assert.deepEqual(p.spec.layers[1].layout, { node: "nation" });
  assert.equal(p.spec.layers[0].layout.node, undefined,
    "an edge table's layout carries no `node` key");
  const short = Object.fromEntries(Object.entries(nations).map(([k, v]) => [k, v.slice(1)]));
  refuses(() => render_svg(plot(data(trade, { name: "trade" }),
    layer(edge, layout(col.exporter, col.importer)),
    data(short, { name: "short" }), layer(point, layout(col.nation)), network())),
    /\(`Korea`\)/);
  refuses(() => render_svg(plot(data(nations, { name: "nations" }),
    layer(point, layout(col.nation)), network())), /which no layer names/);
});

// Rows that join the same two nodes are drawn apart (ruled 2026-12-11): bowed by
// default, straight and side by side under `style({ two_way: "parallel" })`. A
// row alone between its nodes stays straight, and a request that does not set the
// setting carries no `two_way` key.
test("rows that join the same two nodes are drawn apart, curved or parallel", () => {
  const pair = {
    exporter: ["China", "Germany", "Germany"],
    importer: ["Germany", "China", "France"],
  };
  const bows = (svg) => (svg.match(/<path d="M[-0-9.]+,[-0-9.]+ Q/g) ?? []).length;
  const strokes = (svg) => (svg.match(/<line [^>]*stroke-width="1.5"/g) ?? []).length;
  const curved = render_svg(plot(data(pair, { name: "pair" }),
    layer(edge, layout(col.exporter, col.importer)), network()));
  assert.deepEqual([bows(curved), strokes(curved)], [2, 1]);
  const parallel = render_svg(plot(data(pair, { name: "pair" }),
    layer(edge, layout(col.exporter, col.importer)), style({ two_way: "parallel" }), network()));
  assert.deepEqual([bows(parallel), strokes(parallel)], [0, 3]);
  const p = plot(data(pair, { name: "pair" }),
    layer(edge, layout(col.exporter, col.importer)), style({ arrow: "end" }), network());
  assert.equal(p.spec.layers[0].style.two_way, undefined,
    "a request that sets no `two_way` carries no `two_way` key");
  refuses(() => style({ two_way: "straight" }), /"parallel" \(straight strokes side by side\)/);
  refuses(() => render_svg(plot(data({ a: [1, 2], b: [3, 4] }, { name: "ab" }),
    path, x(col.a), y(col.b), style({ two_way: "parallel" }))), /joins no nodes/);
});

// --- cluster: the tree of merges, and the seriated tile plot -----------------
test("`cluster` draws the tree, lies down, and reorders the tiles", () => {
  const pantry = {
    food: ["rice", "rice", "lentils", "lentils",
           "chicken", "chicken", "oats", "oats"],
    nutrient: ["protein", "iron", "protein", "iron",
               "protein", "iron", "protein", "iron"],
    amount: [2.7, 0.8, 9.0, 3.3, 25.0, 2.6, 3.4, 1.8],
  };
  const dendro = () => render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food)));
  const first = dendro();
  assert.match(first, />Distance</, "the unbound axis names itself Distance");
  assert.strictEqual(first.split("<polyline").length - 1, 3,
    "three merges are three elbow strokes");
  assert.strictEqual(first, dendro(), "one cluster sentence is one picture");
  const sideways = render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })), y(col.food)));
  assert.match(sideways, />Distance</, "the sideways tree titles its axis");
  const tree = (...more) => plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food), ...more);
  refuses(() => render_svg(tree(y(col.distance, { scale: "log" }))), /every leaf is at distance 0/);
  refuses(() => render_svg(tree(y(col.distance, { limits: [0, 1] }))), /leaves part of the tree outside/);
  refuses(() => render_svg(tree(color(col.food))), /`color\(distance\)` sets each stroke/);
  refuses(() => render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount)), x(col.food))), /`cluster\(amount, over = nutrient\)`/);
  const plain = render_svg(plot(data(pantry, { name: "pantry" }),
    layer(zone), x(col.food), y(col.nutrient), color(col.amount)));
  const sorted = render_svg(plot(data(pantry, { name: "pantry" }),
    layer(zone, cluster({ over: col.nutrient })),
    x(col.food), y(col.nutrient), color(col.amount)));
  assert.notStrictEqual(plain, sorted, "the reorder reading must reorder");

  refuses(() => render_svg(plot(data(pantry, { name: "pantry" }),
    layer(bar, cluster(col.amount, { over: col.nutrient })), x(col.food))),
    /path \* cluster/);
  refuses(() => render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster({ over: col.nutrient })), x(col.food))),
    /value column/);
  refuses(() => render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })),
    x(col.food), y(col.amount))), /y\(distance, limits = /);
  // The arrangement gives the shared axis the tree's order, so an `order()` on
  // it in another panel is refused, as the same two orders are inside one plot.
  refuses(() => render_svg(below(
    plot(data(pantry, { name: "pantry" }),
      layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food)),
    plot(data(pantry, { name: "pantry" }), zone, x(col.food), y(col.nutrient),
      color(col.amount), order(col.amount)))),
    /orders that axis from its `cluster` tree/);
});

// One parameter apart from the icicle, and it buys the whole plot: the levels
// turn across each other instead of running down one axis. The engine pins the
// arithmetic; here that the sentence draws and that crossing is visible in the
// output rather than silently ignored.
const counts = {
  decade: ["1950s", "1950s", "1960s", "1960s"],
  theme: ["Heartbreak", "Love", "Heartbreak", "Love"],
  n: [10, 10, 30, 40],
};
const crossed = (...extra) => render_svg(plot(data(counts, { name: "counts" }), x(col.n),
  layer(zone, partition(col.decade, col.theme, { cross: true })), color(col.theme), ...extra));

test("`partition({ cross: true })` is the mosaic", () => {
  const mosaic = crossed();
  const nested = render_svg(plot(data(counts, { name: "counts" }), x(col.n),
    layer(zone, partition(col.decade, col.theme)), color(col.theme)));
  assert.match(mosaic, /<rect/, "a crossed partition draws its cells");
  assert.notStrictEqual(mosaic, nested, "`cross: true` must change the picture");
  assert.match(mosaic, />1950s</, "a crossed partition names its sides");
  assert.match(mosaic, />Decade</, "titled with the column's name");
  assert.doesNotMatch(mosaic, /Share of column/, "and draws no numbers");

  // The labeling idiom, carried over from the sunburst: a shallower partition
  // of the same table lands its nodes in the same columns.
  const labeled = crossed(
    layer(text, partition(col.decade, { cross: true })), label(col.name));
  assert.match(labeled, />1960s</, "a shallower crossed partition names the columns");

  refuses(() => partition(col.decade, { cross: "yes" }), /true or false/);
  refuses(() => partition(col.decade, { crossed: true }), /takes `cross`/);
});

// The settable rule spans a setting across its geometry class, and `zone` joined
// the closed-glyph fills on 2026-07-27 because a mosaic without cell edges is one
// blob wherever two neighbors share a color. Refused until that day, so this is
// the ruling rather than a feature test.
test("a `zone` carries `style({ border_color, border_size })`", () => {
  const edged = crossed(style({ border_color: "white", border_size: 2 }));
  assert.match(edged, /stroke="white"/, "a zone draws the border it was given");
  assert.doesNotMatch(crossed(), /stroke="white"/, "an unasked-for border must not appear");
});

// ---------------------------------------------------------------------------
// Packaging — an installed copy has to arrive carrying an engine
// ---------------------------------------------------------------------------

// The engine ships as one npm package per platform, and the set of platforms is
// written down three times: `ENGINE_PLATFORMS` in `render.js`, the
// `optionalDependencies` keys here, and the release workflow's build matrix.
// These tests hold the first two together.
//
// What makes them worth having is that the drift they catch is not a crash
// anywhere. npm **omits an optional dependency it cannot install without failing
// the install**, so a platform named in one list and missing from the other
// installs cleanly and then cannot draw — on that platform alone, which is
// reliably the machine the author does not own.
const manifest = JSON.parse(
  fs.readFileSync(new URL("../package.json", import.meta.url), "utf8")
);

test("the built platforms are one list, written twice", () => {
  const prefix = `${manifest.name}-`;
  const pinned = Object.keys(manifest.optionalDependencies ?? {});

  assert.deepEqual(
    pinned.map((name) => name.slice(prefix.length)).sort(),
    [...ENGINE_PLATFORMS].sort(),
    "`ENGINE_PLATFORMS` and `optionalDependencies` name different platforms"
  );

  // A pin that is not this version asks for a package no release published, and
  // that too is reported as silence rather than as an error.
  for (const name of pinned) {
    assert.equal(
      manifest.optionalDependencies[name],
      manifest.version,
      `${name} is pinned away from the package's own version`
    );
  }
});

test("every platform name is one Node would report for some machine", () => {
  // `platform_package()` spells the name from `process.platform` and
  // `process.arch`, so a typo in either half is a package no install ever asks
  // for. Node's own vocabulary is what settles it.
  const platforms = new Set(["darwin", "linux", "win32", "freebsd", "openbsd", "sunos", "aix"]);
  const arches = new Set(["arm64", "x64", "arm", "ia32", "ppc64", "s390x", "riscv64", "loong64"]);

  for (const target of ENGINE_PLATFORMS) {
    const [platform, arch, ...rest] = target.split("-");
    assert.equal(rest.length, 0, `\`${target}\` is not <platform>-<arch>`);
    assert.ok(platforms.has(platform), `\`${platform}\` is not a Node platform`);
    assert.ok(arches.has(arch), `\`${arch}\` is not a Node architecture`);
  }

  // And the machine running this suite. Either the engine is built for it and
  // the name is one of the five, or it is not and the answer is `null` — never a
  // package name that was never published.
  const here = platform_package();
  if (here === null) {
    assert.ok(
      !ENGINE_PLATFORMS.includes(`${process.platform}-${process.arch}`),
      "this platform is built for, so it must have a package name"
    );
  } else {
    assert.ok(Object.hasOwn(manifest.optionalDependencies, here), `${here} is not pinned`);
  }
});

test("nothing in the manifest blocks a publish", () => {
  // `private: true` was correct for as long as there was no engine to ship, and
  // it is npm's refuse-to-publish flag. Leaving it set fails a release late and
  // quietly: one line in a log, after the build matrix has already run.
  assert.ok(!manifest.private, "`private: true` would make `npm publish` refuse");

  // Apache 2.0 §4(a) binds whoever hands out a copy to hand out the License with
  // it, and the repository's own sits above where an installer can reach.
  assert.equal(manifest.license, "Apache-2.0");
  for (const file of ["src", "LICENSE", "NOTICE", "README.md"]) {
    assert.ok(manifest.files.includes(file), `\`${file}\` is not in the published set`);
  }
});

// ---------------------------------------------------------------------------
// query() — the table that is not in memory
//
// The guard is the one that matters and it is the same in all four bindings: the
// *same sentence*, over a materialized table and over a query returning the same
// rows, must render byte-identical SVG. If those diverge, `query()` has stopped
// being a way of naming rows and become a second way of drawing them.
//
// `node:sqlite` is used rather than a driver from npm because it is standard
// library from Node 22, and this package depends on nothing. It is also exactly
// the shape `query()` duck-types on — `.prepare(sql).all()`, synchronous.
// ---------------------------------------------------------------------------

test("query() draws what data() draws, byte for byte", () => {
  const rows = [
    { status: "open", revenue: 120 },
    { status: "shipped", revenue: 240.5 },
    { status: "shipped", revenue: 95.25 },
    { status: "closed", revenue: 310.75 },
    { status: "open", revenue: 60 },
    { status: "refunded", revenue: 45 },
  ];
  const frame = {
    status: rows.map((r) => r.status),
    revenue: rows.map((r) => r.revenue),
  };
  const db = new DatabaseSync(":memory:");
  db.exec("CREATE TABLE orders (status TEXT, revenue REAL)");
  const insert = db.prepare("INSERT INTO orders VALUES (?, ?)");
  for (const r of rows) insert.run(r.status, r.revenue);
  const sql = "SELECT status, revenue FROM orders";

  for (const [label, sentence] of [
    ["point with two positions", (t) => plot(t, point, x(col.revenue), y(col.status))],
    ["layer(bar, count)", (t) => plot(t, layer(bar, count), x(col.status))],
    ["bar with a mapped color",
      (t) => plot(t, bar, x(col.status), y(col.revenue), color(col.status))],
  ]) {
    const fromTable = render_svg(sentence(data(frame, { name: "orders" })));
    const fromQuery = render_svg(sentence(query(db, sql, { name: "orders" })));
    assert.equal(fromQuery, fromTable, `query() and data() disagree on ${label}`);
  }
  db.close();
});

test("query() holds the SQL rather than running it when the sentence is built", () => {
  // An eager query would foreclose pushing the transform down, since the planner
  // has to see the whole sentence before it knows what to ask the database for.
  const atom = query({ prepare: () => { throw new Error("ran too early"); } },
    "SELECT nonsense FROM nowhere");
  assert.ok(atom.fields.table instanceof Query);
});

test("query() refuses what it cannot draw, and says what to do", () => {
  // The mistake `data()` invites, that atom taking one argument.
  assert.throws(() => query("SELECT 1"), /takes the connection first/);
  assert.throws(() => query({}, 123), /takes a SELECT as text/);

  // `render_svg` is synchronous, so an async driver cannot be awaited here. It
  // is named rather than left to fail as `[object Promise]` on the wire.
  assert.throws(
    () => render_svg(plot(query({ query: () => Promise.resolve() }, "SELECT 1"),
      layer(bar, count), x(col.status))),
    /looks asynchronous/
  );
  assert.throws(
    () => render_svg(plot(query({}, "SELECT 1"), layer(bar, count), x(col.status))),
    /must be a synchronous one/
  );
});

// --- gog_table(): the manual's tables, without a CSV reader to copy ---------
//
// Binding plumbing rather than a word of the grammar, which is why
// `book/check_vocabulary.R` excludes it from the kernel block beside
// `render_svg`. This binding is the reason the helper moved into the packages
// at all: JavaScript has no CSV parser in its standard library, so a reader had
// to paste thirty-three lines of quote handling before drawing anything.
test("gog_table: quoting, types, and a name it refuses", async () => {
  const { parse_csv, columns, gog_table, text_columns, types_for, apply_column_types, BOOK_DATA_URL } =
    await import("../src/tables.js");

  assert.equal(BOOK_DATA_URL, "https://psychometrician.github.io/gog-book/data/");

  // The manual's list of what it declares about its tables' columns, which
  // gog_table() applies so a table's name alone reads it as the manual draws it:
  // tab-separated table, column, kind, and an order's levels. Every column listed
  // is read as text first; an order carries `levels`, a date becomes a `Date` at
  // local midnight, a date-time a `Date` on the local clock, and an empty cell is
  // missing. A kind this version does not know, another table and a carriage
  // return are passed over. The same block in all four bindings.
  const listing = ["gm_eras\tera\ttext", "gm_eras\tera\torder\t1957\t2007",
                   "sessions\tsession\ttext\r", "sessions\tday\tdate",
                   "monitoring\tat\tdatetime", "gm_eras\tera\tfuture"];
  assert.deepEqual(text_columns(listing, "gm_eras"), ["era"]);
  assert.deepEqual(text_columns(listing, "sessions"), ["session", "day"]);
  assert.deepEqual(text_columns(listing, "census"), []);
  const applied = apply_column_types(
    { era: ["2007", "1957", ""], day: ["2024-01-05", ""], at: ["2024-03-04 06:00:00"] },
    [...types_for(listing, "gm_eras"), ...types_for(listing, "sessions"),
     ...types_for(listing, "monitoring")]);
  assert.deepEqual([...applied.era], ["2007", "1957", null]);
  assert.deepEqual(applied.era.levels, ["1957", "2007"]);
  assert.equal(applied.day[0].getDate(), 5);
  assert.equal(applied.day[0].getHours(), 0);
  assert.equal(applied.day[1], null);
  assert.equal(applied.at[0].getHours(), 6);

  // The reason the parser exists: one country's name holds a comma, so a line
  // split on commas gives that row more fields than the header has.
  const rows = parse_csv('country,gdp\n"Congo, Dem. Rep.",277\nPeru,7409');
  assert.deepEqual(rows[1], ["Congo, Dem. Rep.", "277"]);

  const typed = columns(rows);
  assert.deepEqual(typed.country, ["Congo, Dem. Rep.", "Peru"]);
  assert.deepEqual(typed.gdp, [277, 7409]);

  // A number of 17 digits is read as the double its text names, as R's reader on
  // a machine with no long double did not (ruled 2026-12-14). The same three
  // values in all four bindings, compared bit for bit.
  const exact = columns(parse_csv("a\n247.00854689646334\n921.0245046817163\nNA\n-187.46136642128138")).a;
  const bits = (v) => v === null ? null : Buffer.from(new Float64Array([v]).buffer).readBigUInt64LE().toString(16);
  assert.deepEqual(exact.map(bits),
    ["406ee0460424195b", "408cc8322f82b490", null, "c0676ec383835c09"]);

  // A column of labels that look like numbers stays text when it is named.
  const labelled = columns(parse_csv("session,n\n01,5\n02,7"), ["session"]);
  assert.deepEqual(labelled.session, ["01", "02"]);
  assert.deepEqual(labelled.n, [5, 7]);

  // `GogError`, not `TypeError`: one class for every refusal in the package,
  // so `catch (e) { if (e instanceof GogError) … }` catches the lot.
  await assert.rejects(() => gog_table(42), (error) => {
    assert.ok(error instanceof GogError, `not a GogError: ${error}`);
    assert.match(error.message, /one table name/);
    return true;
  });
});

// The near-miss rule, tested where it is deterministic. The list is written here
// rather than fetched, so this says what the rule does and not what the site
// currently holds — and it runs on a laptop with no network.
test("gog_table: a near miss is suggested, a far one is not", async () => {
  const { nearest_table, unknown_table, BOOK_DATA_CHAPTER } =
    await import("../src/tables.js");

  // The rule is the engine's `nearest_color`: within two edits, and fewer edits
  // than the candidate has letters. The last two probes are the ones that
  // matter, because a suggestion rule is judged by what it declines to say.
  // `penguins` is nothing like any of these, and `gm` is short enough that a
  // loose rule would match half the list.
  const known = ["gapminder_2007", "gapminder_asia", "gm_all", "winds", "medals"];
  assert.equal(nearest_table("gapminder2007", known), "gapminder_2007");
  assert.equal(nearest_table("Gapminder_2007", known), "gapminder_2007");
  assert.equal(nearest_table("gapmidner_2007", known), "gapminder_2007");
  assert.equal(nearest_table("wind", known), "winds");
  assert.equal(nearest_table("penguins", known), null);
  assert.equal(nearest_table("gm", known), null);
  // No list to read from is the offline case, and it must not be an error.
  assert.equal(nearest_table("gapminder2007", []), null);

  // The two sentences, in full. All four bindings print these words exactly, so
  // a change here is a change every reader of the manual sees four times.
  assert.equal(
    unknown_table("gapminder2007", known),
    'gog: there is no table called "gapminder2007". Did you mean "gapminder_2007"?',
  );
  assert.equal(
    unknown_table("penguins", known),
    'gog: there is no table called "penguins". The table names are listed in ' +
      `the book's data chapter: ${BOOK_DATA_CHAPTER}`,
  );
});

// The defect this binding had alone, and the reason the status is read rather
// than the body. `fetch` does not throw on a 404: it resolves, with the site's
// 404 page as the body, and the CSV reader above parsed that page into an
// eighty-eight row table whose one column was named `<!DOCTYPE html>`. Nothing
// in the suite could see it, because every check ran on a name that exists.
//
// Served locally rather than fetched, so this runs with no network and asserts
// the mechanism instead of the site's current behavior.
test("gog_table: a 404 page is refused, never parsed as a table", async () => {
  const { gog_table, BOOK_DATA_URL } = await import("../src/tables.js");
  const real = globalThis.fetch;
  // The site as it behaves: the list of names is served, and a name it does not
  // have gets the 404 page. This is the whole chain in one test — status read,
  // list fetched, near miss found, refusal worded.
  globalThis.fetch = async (url) =>
    String(url).endsWith("tables.txt")
      ? new Response("gapminder_2007\nwinds\nmedals\n", { status: 200 })
      : new Response("<!DOCTYPE html>\n<html>\n  <head>\n", {
        status: 404, headers: { "content-type": "text/html" },
      });
  try {
    await assert.rejects(() => gog_table("gapminder2007"), (error) => {
      assert.ok(error instanceof GogError, `not a GogError: ${error}`);
      assert.equal(error.message,
        'gog: there is no table called "gapminder2007". ' +
        'Did you mean "gapminder_2007"?');
      return true;
    });

    // And with no list to read, the chapter is the answer rather than a guess.
    globalThis.fetch = async () =>
      new Response("<!DOCTYPE html>", { status: 404 });
    await assert.rejects(() => gog_table("gapminder2007"), (error) => {
      assert.match(error.message, /there is no table called "gapminder2007"/);
      assert.doesNotMatch(error.message, /DOCTYPE/);
      assert.match(error.message, /data chapter/);
      return true;
    });

    // A table name that is fine, refused because the site itself is down. The
    // two cases ask opposite things of the reader, so they must not share words.
    globalThis.fetch = async () => { throw new TypeError("fetch failed"); };
    await assert.rejects(() => gog_table("gapminder_2007"), (error) => {
      assert.ok(error instanceof GogError, `not a GogError: ${error}`);
      assert.match(error.message, /could not reach/);
      assert.ok(error.message.includes(BOOK_DATA_URL), error.message);
      return true;
    });
  } finally {
    globalThis.fetch = real;
  }
});

// The old name is gone rather than deprecated, and this is the assertion that
// keeps it gone. Both doors have to stay shut: the module could keep exporting
// it and `index.js` could re-export it, and either would put two spellings of
// one function back in the vocabulary quietly.
test("book_table: gone, not deprecated", async () => {
  const tables = await import("../src/tables.js");
  const index = await import("../src/index.js");

  assert.equal(tables.book_table, undefined, "book_table survived in tables.js");
  assert.equal(index.book_table, undefined, "book_table survived in index.js");
  assert.equal(typeof index.gog_table, "function");
});

// ---------------------------------------------------------------------------
// brush — the selection
//
// Four claims, and the second is the one the whole feature rests on: a plot that
// names no brush must be exactly the plot it was before selection existed.
// ---------------------------------------------------------------------------

test("brush dims the rows outside the bound and drops none", () => {
  const d = { v: [1, 2, 3, 4, 5, 6], w: [2, 4, 1, 5, 3, 6],
              kind: ["a", "a", "b", "b", "c", "c"] };
  const svg = render_svg(plot(data(d, { name: "bt" }), point,
    x(col.v), y(col.w), brush(col.v, { at: [2.5, 4.5] })));
  assert.ok(svg.includes('<g opacity="0.150">'), "no dimmed group");
  // A brush highlights; it never removes rows. That is what separates it from
  // `limits`, and it is the claim a reader is most likely to test.
  assert.equal((svg.match(/<circle/g) || []).length, 6, "brush must dim, not filter");
});

// A shape `bounds` places is still one row, so a brush reaches it: the one zone
// and the one whisker outside the bound are pushed back.
test("a brush reaches the shapes bounds places, one row each", () => {
  const d = { lo: [1, 3, 6], hi: [2, 5, 8], g: ["a", "b", "c"] };
  const dimmed = (svg) => svg.split('<g opacity="0.150">')[1].split("</g>")[0];
  const z = render_svg(plot(data(d, { name: "spb" }), layer(zone, bounds(col.lo, col.hi)),
    brush(col.lo, { at: [0, 4] })));
  assert.equal((dimmed(z).match(/<rect/g) || []).length, 1, "one zone pushed back");
  const w = render_svg(plot(data(d, { name: "spb" }), layer(interval, bounds(col.lo, col.hi)),
    x(col.g), brush(col.lo, { at: [0, 4] })));
  assert.equal((dimmed(w).match(/<line/g) || []).length, 3, "one whisker pushed back");
});

test("a plot with no brush is untouched by selection", () => {
  const d = { v: [1, 2, 3], w: [2, 4, 1] };
  const svg = render_svg(plot(data(d, { name: "bt" }), point, x(col.v), y(col.w)));
  assert.ok(!svg.includes("data-gog-panel"));
  assert.ok(!svg.includes("<g opacity="));
});

test("brush on a category column selects slots", () => {
  const d = { v: [1, 2, 3, 4], w: [2, 4, 1, 5], kind: ["a", "a", "b", "b"] };
  const svg = render_svg(plot(data(d, { name: "bt" }), point,
    x(col.v), y(col.w), brush(col.kind, { at: "b" })));
  assert.ok(svg.includes('<g opacity="0.150">'));
});

test("a line has no single row to select, and the refusal names the layers that do", () => {
  const d = { v: [1, 2, 3], w: [2, 4, 1] };
  // Every layer that draws one row per shape is named, an `interval` under `bounds`
  // and a flow's `ribbon` with their transforms, and `group()` is not: a grouped line is refused the same
  // way, so the advice could not be followed.
  assert.throws(() => render_svg(plot(data(d, { name: "bt" }), line,
    x(col.v), y(col.w), brush(col.v, { at: [1, 2] }))),
    (e) => /one shape through many rows[\s\S]*`point`, `bar`, `text`, `rule`, `zone`, `interval \* bounds` and `ribbon \* flow`/.test(e.message)
      && !e.message.includes("group()"));
  assert.throws(() => render_svg(plot(data(d, { name: "bt" }), area,
    x(col.v), y(col.w), brush(col.v, { at: [1, 2] }))),
    (e) => e.message.startsWith("gog: an `area` draws"));
});

test("`at` is two numbers or a set of names", () => {
  assert.throws(() => brush(col.v, { at: [1, 2, 3] }), /two numbers/);
});

// The engine beside the package is the package's own.
//
// Thirteen declarations agreeing says nothing about the binary that draws. They
// are separate artifacts and they went out of step exactly once it mattered: a
// package carried an engine a whole release behind its own manifest, and
// nothing in this repository could see it. Not the version guard, which reads
// files; not the parity harness, which drew all 740 sentences of the manual
// through both engines and found them identical, because two builds a patch
// apart agree on every sentence that did not change between them. Bytes cannot
// answer it either: an engine compiled inside an installed package hashes
// differently from the same sources built in a checkout, because the build path
// travels in the binary.
//
// `stdio` closes stdin, and that is not tidiness. An engine older than the flag
// does not reject `--version`; it ignores the argument and blocks reading
// stdin forever, since stdin is how a plot arrives. The obvious spelling of
// this check hangs on exactly the engine it exists to catch.
// A tarball packed from a checkout before a release finds the previous release's
// engine in the registry. It drew with it and said nothing; it now says which two
// versions met, once a session per engine, as Julia does.
test("an engine whose version is not the package's is named", { skip: process.platform === "win32" }, () => {
  assert.equal(engine_version_note(find_gog_cli(), manifest.version), null);
  const dir = fs.mkdtempSync(`${os.tmpdir()}/gog-old-`);
  const old = `${dir}/gog-cli`;
  fs.writeFileSync(old, "#!/bin/sh\necho 0.0.1\n", { mode: 0o755 });
  try {
    const note = engine_version_note(old, "0.5.2");
    assert.ok(note.startsWith("gog: "), note);
    assert.match(note, /grammar-of-graphics 0\.5\.2, and the engine it found is 0\.0\.1/);
    assert.match(note, /GOG_CLI_PATH/);
    assert.equal(engine_version_note(old, "0.0.1"), null);
    // Said once, then not again for the same engine.
    const said = [];
    const write = process.stderr.write;
    process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
    try {
      checked_engine(old);
      checked_engine(old);
    } finally {
      process.stderr.write = write;
    }
    const notes = said.join("").split("gog: this is grammar-of-graphics").length - 1;
    assert.equal(notes, manifest.version === "0.0.1" ? 0 : 1);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("the engine reports the version the package declares", () => {
  const engine = find_gog_cli();
  const answer = spawnSync(engine, ["--version"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: 30_000,
  });
  const reported = (answer.stdout ?? "").trim();

  assert.match(
    reported,
    /^\d+\.\d+\.\d+/,
    `the engine at ${engine} cannot say which version it is; it answered ` +
      `${JSON.stringify(reported)}. An engine without \`--version\` predates ` +
      `this check, so it is older than the package beside it. ` +
      `Rebuild: cargo build --release -p gog-cli`
  );
  assert.equal(
    reported,
    manifest.version,
    `the package says ${manifest.version} and its engine says ${reported}. ` +
      `Engine: ${engine}. A plot drawn now is drawn by the wrong release.`
  );
});

// ---------------------------------------------------------------------------
// range() — the band's two ends, as quantile probabilities
// ---------------------------------------------------------------------------

test("range() takes a quantile band, bare stays the extremes", () => {
  const table = {
    g: Array(10).fill("a"),
    v: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
  };
  const sentence = (transform) =>
    plot(data(table), layer(interval, transform), x(col.g), y(col.v));
  const band = render_svg(sentence(range(0.25, 0.75)));
  const whole = render_svg(sentence(range));
  assert.notEqual(band, whole, "range(0.25, 0.75) drew what bare `range` draws");
  // 1..10 by type 7: Q1 = 3.25 and Q3 = 7.75, the numbers R's `quantile()` gives.
  assert.ok(band.includes(">4</text>"), "the band should reach 3.25..7.75");
  assert.ok(!band.includes(">10</text>"), "the band should not reach the maximum");
  // Bare `range` is the whole group, which is what it has always drawn.
  assert.ok(whole.includes(">10</text>"), "bare `range` should reach the maximum");

  assert.throws(() => range(0.5, 1.5), GogError);
  assert.throws(() => range(-0.1), GogError);
  assert.throws(() => range("a"), GogError);
  assert.throws(() => render_svg(sentence(range(0.75, 0.25))), GogError);
});

// ---------------------------------------------------------------------------
// deviation and quantile — the family's two newest members
// ---------------------------------------------------------------------------

// standard_error is deviation divided by the square root of the group's size. On a
// group of four, two standard errors are one standard deviation exactly, so the two
// sentences draw the same picture: a measured value, not just a different one.
test("standard_error is the spread over the square root of n", () => {
  const four = { g: Array(4).fill("a"), v: [2, 4, 4, 7] };
  const say = (transform) =>
    plot(data(four), layer(interval, transform), x(col.g), y(col.v));
  // The strokes and dots, since the accessible name names each transform.
  const drawn = (svg) => svg.match(/<(?:line|circle) [^>]*>/g);
  const se2 = render_svg(say(standard_error(2)));
  assert.deepEqual(drawn(se2), drawn(render_svg(say(deviation))));
  const se1 = render_svg(say(standard_error));
  assert.notEqual(se1, se2);
  assert.notEqual(se1, render_svg(say(confidence)));
  assert.throws(() => standard_error(0), GogError);

  // A whisker looks the same for every statistic, so a plot with no caption says
  // which one it draws, and its accessible name ends with the same words. A
  // written caption replaces them; `caption(false)` leaves the picture without
  // one but the name still says it.
  const said = "Mean ± 2 standard errors";
  const captionOf = (svg) =>
    [...svg.matchAll(/text-anchor="start">([^<]*)</g)].map((m) => m[1]);
  const se = (...more) =>
    plot(data(four), layer(interval, standard_error(2)), x(col.g), y(col.v), ...more);
  assert.deepEqual(captionOf(render_svg(se())), [said]);
  const off = render_svg(se(caption(false)));
  assert.deepEqual(captionOf(off), []);
  assert.ok(off.includes(`. ${said}"`));
  assert.deepEqual(captionOf(render_svg(se(caption("Source: a lab")))), ["Source: a lab"]);
  assert.equal(caption(false).fields.value, "");
  assert.throws(() => caption(true), /or `false` for no caption/);
});

// An array of atoms is a block. It draws exactly what the same atoms written out
// draw, a palette at its head is the plot's wherever it is given, and a channel
// or `style()` before its first mark is refused.
test("a block joins any plot and means the same in each", () => {
  const flowers = {
    species: ["setosa", "setosa", "setosa", "versicolor", "versicolor", "versicolor",
      "virginica", "virginica", "virginica"],
    petal_length: [1.4, 1.3, 1.5, 4.7, 4.5, 4.9, 6.0, 5.1, 5.9],
  };
  const house = [theme("bw"), palette("okabe"), caption("Mean and 95% confidence interval.")];
  const base = [data(flowers, { name: "flowers" }), layer(bar, mean), layer(interval, confidence),
    x(col.species), y(col.petal_length), color(col.species)];
  assert.equal(render_svg(plot(...base, house)),
    render_svg(plot(...base, theme("bw"), palette("okabe"),
      caption("Mean and 95% confidence interval."))));
  assert.equal(render_svg(plot(...base, [palette("okabe"), theme("bw")])),
    render_svg(plot(base[0], palette("okabe"), theme("bw"), ...base.slice(1))));
  const dots = [data(flowers, { name: "flowers" }), point, x(col.species), y(col.petal_length)];
  assert.equal(
    render_svg(plot(...dots, [layer(point, mean), color(col.species), style({ size: 4 })])),
    render_svg(plot(...dots, layer(point, mean), color(col.species), style({ size: 4 }))));
  assert.equal(render_svg(plot(...dots, [[theme("bw")], palette("okabe")], color(col.species))),
    render_svg(plot(...dots, color(col.species), theme("bw"), palette("okabe"))),
    "a block inside a block is the same as its atoms");
  refuses(() => plot(...dots, [color(col.species), point]), /comes before any mark in this block/);
  refuses(() => plot(...dots, [theme("bw"), style({ size: 3 })]), /comes before any mark/);
  refuses(() => plot(...dots, [theme("bw"), data(flowers)]), /cannot be part of a block/);
  // A block holding a facet, which the other three refuse in parentheses (2026-12-24).
  refuses(() => plot(...dots, [point, across(col.species)]),
    /a facet splits a whole plot, so it cannot be part of a block\. Join the block to the plot, then facet it: /);
  refuses(() => plot(...dots, [point, down(col.species)]), /a facet splits a whole plot/);
  refuses(() => render_svg(house), /this is a block/);
  refuses(() => beside(plot(...dots), plot(...dots), house), /Give it to each plot/);
});

test("a rule marks each group's mean, or one mean across the panel", () => {
  // Beside a category, a short line at each group's mean across its slot; with
  // one number alone, one line across the panel (2026-12-21). Placed by the
  // category alone, the mean has no number and is refused toward one.
  const trial = {
    dose: ["low", "low", "low", "high", "high", "high"],
    growth: [4.2, 5.0, 4.6, 7.1, 6.5, 6.9],
  };
  const strokes = (svg) => svg.match(/<line [^>]*stroke-linecap="round"[^>]*>/g) ?? [];
  assert.equal(strokes(render_svg(plot(data(trial), x(col.dose), y(col.growth), point,
    layer(rule, mean)))).length, 2);
  assert.equal(strokes(render_svg(plot(data(trial), x(col.dose), point, y(col.growth),
    layer(rule, mean), y(col.growth)))).length, 1);
  assert.throws(() => render_svg(plot(data(trial), y(col.growth), point, x(col.dose),
    layer(rule, mean), x(col.dose))), /no number to compute/);
  assert.throws(() => render_svg(plot(data(trial), x(col.dose), y(col.growth),
    layer(rule, bin))), /`mean`, `median`, `sum`/);
});

test("deviation bands the spread, quantile needs its probability", () => {
  const table = { g: Array(8).fill("a"), v: [2, 4, 4, 4, 5, 5, 7, 9] };
  const say = (mark, transform) =>
    plot(data(table), layer(mark, transform), x(col.g), y(col.v));
  const oneSd = render_svg(say(interval, deviation));
  assert.notEqual(render_svg(say(interval, deviation(2))), oneSd);
  // A spread band and the mean's interval are different questions, which is the
  // whole reason both atoms exist.
  assert.notEqual(render_svg(say(interval, confidence)), oneSd);
  assert.throws(() => deviation(0), GogError);

  assert.notEqual(render_svg(say(bar, quantile(0.9))), render_svg(say(bar, median)));
  // No default, because the sensible one is already `median`.
  assert.throws(() => render_svg(say(bar, quantile)), GogError);
  assert.throws(() => quantile(1.5), GogError);
  assert.throws(() => quantile(-0.1), GogError);
});

test("the globe draws its disk and graticule, and refuses with direction", () => {
  // The same marks as a map stand on the facing hemisphere; the far half is
  // hidden behind the sphere, and a globe draws no axes at all.
  const places = { lon: [178.44, 139.69, -0.13], lat: [-18.14, 35.69, 51.51] };
  const svg = render_svg(
    plot(data(places), point, x(col.lon), y(col.lat), globe({ turn: 178, tilt: -18 }))
  );
  assert.ok(svg.includes("<circle"), "the globe drew no disk");
  assert.ok(svg.includes("<polyline"), "the globe drew no graticule");
  assert.ok(!svg.includes("<text"), "a globe grew an axis label");
  // The globe carries the engine for the cube's own reason: an angle worth
  // dragging. Its gate missed this on the day the space shipped, so every
  // globe page drew perfectly with zoom buttons and no drag.
  const block = html_block(
    plot(data(places), point, x(col.lon), y(col.lat), globe({ turn: 178, tilt: -18 }))
  );
  assert.ok(block.includes("wasm"), "a globe page must carry the engine to turn");
  refuses(
    () => render_svg(plot(data(places), bar, x(col.lon), y(col.lat), globe())),
    /measures along the radius/
  );
  refuses(
    () => render_svg(plot(data(places), point, x(col.lon), y(col.lat), globe({ tilt: 100 }))),
    /outside -90 to 90/
  );
  // `levels` cuts a density into bands, and a surface raises each band to the
  // level it was cut at, in the cube and on a globe (ruled 2026-12-06): one flat
  // terrace per level. On a globe that is the only sheet drawn.
  const idx = Array.from({ length: 60 }, (_, i) => i);
  const bands = {
    lon: idx.map((i) => 10 + (i % 6) * 0.8 + (i >= 30 ? 6 : 0)),
    lat: idx.map((i) => 20 + (Math.floor(i / 6) % 5) * 0.8),
  };
  const terraces = (svg) => (svg.match(/fill-rule="evenodd"/g) || []).length;
  assert.equal(terraces(render_svg(plot(data(bands), layer(surface, density({ levels: 4 })),
    x(col.lon), y(col.lat), space()))), 4, "four levels, four terraces in the cube");
  assert.equal(terraces(render_svg(plot(data(bands), layer(surface, density({ levels: 4 })),
    x(col.lon), y(col.lat), globe({ turn: 13, tilt: 22 })))), 4, "four levels, four terraces on the globe");
  refuses(
    () => render_svg(plot(data(bands), layer(surface, density), x(col.lon), y(col.lat), globe())),
    /draws one thing/
  );
  // A layer with no height beside a computed one has no place in the cube, and is
  // refused rather than left out (ruled 2026-12-06). Contour lines beside the
  // plateaus carry their levels and still draw.
  refuses(
    () => render_svg(plot(data(bands), x(col.lon), y(col.lat),
      layer(surface, density({ levels: 4 })), point, space())),
    /has no height in this cube[\s\S]*below the cube: `\(…\) \/ \(…\)`/
  );
  const traced = render_svg(plot(data(bands), x(col.lon), y(col.lat),
    layer(surface, density({ levels: 4 })), layer(path, density({ levels: 4 })), space()));
  assert.ok((traced.match(/<line /g) || []).length >= 100, "contour lines beside raised bands stand at their levels");
  // A path cut at the map's seam keeps its arrowheads at the data's own ends
  // (ruled 2026-12-06): Tokyo to Los Angeles is two strokes, and one head. The places
  // around it make the map one of the whole world, which has a seam.
  const around = { lon: [-170, 0, 170], lat: [-50, 0, 60] };
  const flight = { lon: [139.69, -118.24], lat: [35.69, 34.05] };
  const headsAt = (arrow) => (render_svg(plot(data(flight), path, x(col.lon), y(col.lat),
    style({ arrow }), data(around), point, x(col.lon), y(col.lat),
    map())).match(/<polygon[^>]*stroke="none"/g) || []).length;
  assert.deepEqual([headsAt("end"), headsAt("start"), headsAt("both")], [1, 1, 2],
    "a path cut at the map's seam carries heads only at its first and last rows");
  // With its measure named, the bar is the spike.
  const spiky = { ...places, v: [3, 9, 5] };
  const spikeSvg = render_svg(
    plot(data(spiky), bar, x(col.lon), y(col.lat), z(col.v), globe({ turn: 178, tilt: -18 }))
  );
  assert.ok(spikeSvg.includes("<line "), "a spike drew no stroke");
});

test("the turnable block is reachable from the package's front door", async () => {
  // The defect this catches was invisible to every other check here, because
  // every other check imports `../src/render.js` by path — which a reader
  // cannot do. `package.json` exports `"."` alone, so what a reader can call is
  // exactly what `index.js` re-exports, and the interactive block was not in
  // that list. Three bindings hand a notebook the turnable plot through a
  // display hook of their host's; JavaScript has no hook to register with, so
  // an unexported function here is a capability that does not exist.
  //
  // Imported the way a reader imports it, by package name resolved through the
  // package's own manifest, rather than by the path this file uses everywhere
  // else. That is the whole point of the test.
  const url = new URL("../package.json", import.meta.url);
  const manifest = JSON.parse(fs.readFileSync(url, "utf8"));
  // `"."` names the declarations for TypeScript and the module for everything
  // else, and the module is the front door a reader's `import` walks through.
  const entry = manifest.exports["."].default;
  assert.equal(entry, "./src/index.js",
    "the front door moved; this test is asserting against the wrong one");

  const front = await import(new URL(entry, url));
  assert.equal(typeof front.html_block, "function",
    "`html_block` is not reachable from the package's only entry point");

  // And it is the interactive one, not the static picture wearing its name.
  const p = plot(data({ a: [1, 2, 3], b: [4, 5, 6] }), point, x(col.a), y(col.b));
  const block = front.html_block(p);
  assert.ok(block.includes("<svg"), "the block carries no picture");
  assert.ok(block.includes("gog-plot"), "the block is not the page's container");
});

// JavaScript keeps its own copy of `pattern`'s values, so a vocabulary grown in
// the engine and not here fails silently. Each value is drawn, not compared to a
// second list.
test("the grown which-one vocabularies all draw", () => {
  const d = data({ a: [1, 2, 3], b: [4, 5, 6] });
  for (const s of ["circle", "square", "triangle", "diamond", "cross", "star", "wye"])
    assert.ok(render_svg(plot(d, point, x(col.a), y(col.b), style({ shape: s }))).includes("<svg"),
      `the glyph ${s} did not draw`);
  for (const p of ["solid", "dashed", "dotted", "dotdash", "longdash"])
    assert.ok(render_svg(plot(d, line, x(col.a), y(col.b), style({ pattern: p }))).includes("<svg"),
      `the dash ${p} did not draw`);
  for (const f of ["solid", "hatch", "crosshatch", "stripes", "grid", "dots"])
    assert.ok(render_svg(plot(d, bar, x(col.a), y(col.b), style({ pattern: f }))).includes("<svg"),
      `the fill texture ${f} did not draw`);
});

// `theme({ axis_label })` states one convention for both axis names.
test("axis_label places both axis names by one rule", () => {
  const d = data({ a: [1, 2, 3], b: [4, 5, 6] });
  const base = [d, point, x(col.a), y(col.b), x_label("A"), y_label("B")];
  assert.ok(render_svg(plot(...base)).includes("rotate(-90"),
    "the default should turn the y name through 90 degrees");
  assert.ok(!render_svg(plot(...base, theme({ axis_label: "end" }))).includes("rotate(-90"),
    "`end` should leave every name horizontal");
  assert.throws(() => theme({ axis_label: "sideways" }), /end|beside/);
});

// `theme({ legend })` names the side of the plot the keys sit on.
test("legend sits on the side the theme names", () => {
  const d = data({ a: [1, 2, 3], b: [4, 5, 6], g: ["p", "q", "r"] });
  const base = [d, point, x(col.a), y(col.b), color(col.g), x_label("A")];
  // Where a piece of text was written, read off the drawing.
  const yOf = (svg, label) => {
    const tag = svg.match(new RegExp(`<text [^>]*>${label}</text>`))[0];
    return Number(tag.match(/ y="([0-9.]+)"/)[1]);
  };
  const right = render_svg(plot(...base));
  const bottom = render_svg(plot(...base, theme({ legend: "bottom" })));
  assert.ok(yOf(right, "G") < yOf(right, "A"), "by default the legend sits beside the plot");
  assert.ok(yOf(bottom, "G") > yOf(bottom, "A"), "at the bottom it sits under the x axis's name");
  refuses(() => theme({ legend: false }), /`legend: false` on the channel/);
  refuses(() => theme({ legend: "none" }), /"bottom"/);
  refuses(() => beside(plot(...base), plot(...base), theme({ legend: "bottom" })),
    /theme\(\{ legend: "bottom" \}\)/);
});

// `color_label()` and its four siblings: the name written on a legend, one word
// per channel that draws one, as `x_label()` names an axis. The same block runs in
// all four bindings.
test("color_label and its siblings name a legend, and an empty name leaves it out", () => {
  const d = data({ a: [1, 2, 3], b: [4, 5, 6], g: ["p", "q", "p"] });
  const base = [d, point, x(col.a), y(col.b), color(col.g)];
  const named = render_svg(plot(...base, color_label("Group")));
  assert.ok(render_svg(plot(...base)).includes(">G</text>"));
  assert.ok(!named.includes(">G</text>") && named.includes(">Group</text>"),
    "color_label() should replace the column's name on the legend");
  const bare = render_svg(plot(...base, color_label("")));
  assert.ok(!bare.includes(">G</text>") && bare.includes(">q</text>"),
    'color_label("") should leave the name out and keep the keys');
  for (const [word, channel] of [[size_label, size], [opacity_label, opacity]]) {
    assert.ok(render_svg(plot(d, point, x(col.a), y(col.b), channel(col.a), word("Amount")))
      .includes(">Amount</text>"), word.name);
  }
  const merged = render_svg(plot(...base, shape(col.g), shape_label("Kind")));
  assert.ok(merged.includes(">Kind</text>") && merged.split('rx="4"').length === 2,
    "shape_label() should name the one legend color and shape share");
  assert.ok(render_svg(plot(d, layer(bar, count), x(col.g), pattern(col.g), pattern_label("Kind")))
    .includes(">Kind</text>"));
  // A plot that names no legend sends no key an older engine does not know.
  assert.equal(plot(...base).spec.legend_labels, undefined);
  assert.equal(plot(...base).spec.layers[0].legend_labels, undefined);
  assert.deepEqual(plot(...base, color_label("Group")).spec.layers[0].legend_labels, { color: "Group" });

  refuses(() => render_svg(plot(d, point, x(col.a), y(col.b), size_label("Big"))),
    /`size_label\("Big"\)` names the size legend, and nothing in this plot is mapped to `size`/);
  refuses(() => render_svg(plot(d, point, x(col.a), y(col.b), color(col.g, { legend: false }),
    color_label("Group"))), /with its `legend` set to false leaves that legend out, its name included/);
  refuses(() => render_svg(plot(...base, shape(col.g), color_label("A"), shape_label("B"))),
    /give that legend two names/);
  refuses(() => plot(d, color_label("A"), color_label("B"), point, x(col.a), y(col.b), color(col.g)),
    /this plot already has the color legend label `A`/);
  refuses(() => plot(...base, color_label("A"), color_label("B")),
    /this `point` already has the color legend label `A`, and a second `color_label\(\)` after it/);
  refuses(() => opacity_label(3), /`opacity_label\(\)` needs a string/);
});

// Two plots in one document may not share an id: a notebook is one document, and
// a second plot borrowing the first's <pattern> draws nothing once a host
// detaches the owning cell.
test("two plots in one document mint no id in common", () => {
  const draw = (v) => render_svg(plot(data({ g: ["a", "b", "c"], v }), bar,
    x(col.g), y(col.v), style({ pattern: "hatch" })));
  const a = draw([1, 2, 3]), b = draw([3, 1, 2]);
  const ids = (s) => new Set([...s.matchAll(/id="([^"]+)"/g)].map((m) => m[1]));
  const [ia, ib] = [ids(a), ids(b)];
  assert.ok(ia.size && ib.size, "both plots must mint ids to compare");
  for (const i of ia) assert.ok(!ib.has(i), `two different plots share an id: ${i}`);
  for (const s of [a, b])
    for (const m of s.matchAll(/url\(#([^)]+)\)/g))
      assert.ok(ids(s).has(m[1]), `a reference points outside its own plot: ${m[1]}`);
});

// The same class one language over: `${…}` inside a single-quoted string is a
// literal, so a refusal would print its own template. Source-level for the same
// reason — a substring assertion sits before the template and passes.
test("no refusal prints its own template", () => {
  const src = fs.readFileSync(new URL("../src/atoms.js", import.meta.url), "utf8");
  for (const line of src.split("\n")) {
    if (line.includes("${") && /'[^']*\$\{/.test(line))
      assert.fail(`a single-quoted string carries a template: ${line.trim()}`);
  }
});

// ---------------------------------------------------------------------------
// Accepted and dropped: each of these sentences drew something other than what
// it said, and said nothing. The same block runs in all four bindings.
// ---------------------------------------------------------------------------

const strip = {
  g: ["A", "A", "A", "A", "B", "B", "B", "B"],
  k: ["p", "q", "p", "q", "p", "q", "p", "q"],
  n: [3, 1, 4, 2, 3, 1, 4, 2],
  v: [1, 2, 3, 4, 5, 6, 7, 8],
};
const refusalOf = (thunk) => {
  try {
    thunk();
  } catch (error) {
    assert.ok(error instanceof GogError, `not a GogError: ${error}`);
    return error.message;
  }
  assert.fail("the sentence was accepted, and should have been refused");
};

test("the refusals of 2026-09-23 refuse once, with direction", () => {
  refuses(() => render_svg(plot(data(strip), layer(point, jitter(3)), x(col.g), y(col.v))),
    /`jitter\(2\.5\)`/);
  render_svg(plot(data(strip), layer(point, jitter(2.5)), x(col.g), y(col.v)));
  refuses(() => render_svg(plot(data(strip), layer(bar, sum), x(col.g), y(col.v), order(col.k))),
    /holds text/);
  refuses(() => render_svg(plot(data(strip), point, x(col.n), y(col.v), rule, x(col.n), y(col.v))),
    /`rule \+ x\(n\) \+ rule \+ y\(v\)`/);
  // In a cube `z` is a position like the other two: a rule takes one, and is
  // refused as the plane that one makes.
  refuses(() => render_svg(plot(data(strip), rule, x(col.n), z(col.v))),
    /`rule \+ x\(n\)` or `rule \+ z\(v\)`/);
  refuses(() => render_svg(plot(data(strip), rule, z(col.v))),
    /`rule \+ z\(v\)` in a cube is a \*\*plane\*\*/);
  refuses(() => render_svg(plot(data(strip), point, x(col.n), y(col.v),
    style({ color: "none", border_color: "steelblue", opacity: 0.3 }))), /#4682b44d/);
  // A zero-alpha hex is no fill either (ruled 2026-12-02), named as written.
  refuses(() => render_svg(plot(data(strip), point, x(col.n), y(col.v),
    style({ color: "#00000000", border_color: "steelblue", opacity: 0.3 }))),
    /`color = "#00000000"` paints nothing/);
  refuses(() => render_svg(plot(data(strip), layer(zone, bin), x(col.g), y(col.k))),
    /are both categorical/);
  for (const thunk of [
    () => render_svg(plot(data(strip), layer(path, mean), x(col.g), y(col.v))),
    () => render_svg(plot(data(strip), layer(zone, bin), x(col.g), y(col.k))),
  ]) {
    assert.equal(refusalOf(thunk).split("gog: `").length - 1, 1, "a mistake is refused once");
  }
});

test("a statistic splits by every channel, and a zone takes a share", () => {
  const summed = render_svg(plot(data(strip), layer(zone, sum), x(col.g), y(col.k), color(col.v)));
  const shared = render_svg(
    plot(data(strip), layer(zone, sum, proportion), x(col.g), y(col.k), color(col.v)));
  assert.notEqual(summed, shared, "`proportion` was dropped on a zone");
  const lines = render_svg(
    plot(data(strip), layer(line, mean), x(col.n), y(col.v), color(col.g), group(col.k)));
  assert.equal(lines.split("<polyline").length - 1, 4, "color and group split a mean four ways");
  assert.equal(
    render_svg(plot(data(strip), layer(interval, range), x(col.g), y(col.v), pattern(col.k))),
    render_svg(plot(data(strip), layer(interval, range), x(col.g), y(col.v), pattern(col.k),
      group(col.k))),
    "`pattern` alone should split a statistic");
});

test("a declared order over numbers draws as categories", () => {
  const numbers = { year: ordered([2019, 2020, 2021], [2019, 2020, 2021]), sales: [3, 5, 4] };
  const text = { year: ordered(["2019", "2020", "2021"], ["2019", "2020", "2021"]), sales: [3, 5, 4] };
  assert.equal(
    render_svg(plot(data(numbers, { name: "years" }), bar, x(col.sales), y(col.year))),
    render_svg(plot(data(text, { name: "years" }), bar, x(col.sales), y(col.year))));
});

test("a tally's axis names no column, and a box's refusal is said once", () => {
  refuses(() => render_svg(plot(data(strip), layer(bar, count), x(col.g), y(col.v))),
    /names a column it never reads/);
  refuses(() => render_svg(plot(data(strip), layer(point, bin, stack), x(col.n), y(col.g))),
    /`color\(g\)`/);
  render_svg(plot(data(strip), layer(bar, count), x(col.g), y(col.count)));
  const text = refusalOf(() => render_svg(plot(data(strip), layer(box, mean), x(col.g), y(col.v))));
  assert.equal(text.split("gog: `").length - 1, 1, "`box * mean` should be refused once");
});

// A tally's axis takes its measure's own name or none: another transform's word,
// a new name and a misspelling are refused, and `y_label()` sets the label. A `bin`
// handed to a statistic makes no number, so the column it reads must exist.
test("a tally's axis takes its measure's name or none, and a binned mean reads a column", () => {
  const life = { life: [40, 52, 55, 61, 64, 70, 71, 78] };
  refuses(() => render_svg(plot(data(life), layer(bar, bin), x(col.life), y(col.density))),
    /`density` is the name of a transform/);
  refuses(() => render_svg(plot(data(life), layer(line, density), x(col.life), y(col.count))),
    /Write `y\(density\)`/);
  render_svg(plot(data(life), layer(bar, bin), x(col.life), y(col.count)));
  render_svg(plot(data(life), layer(line, density), x(col.life), y(col.density)));
  // Any other name is refused too, a title toward `y_label()` and a near miss as
  // a misspelling; the label itself draws.
  refuses(() => render_svg(plot(data(life), layer(bar, bin), x(col.life), y(col.countries))),
    /`y_label\("Countries"\)`/);
  refuses(() => render_svg(plot(data(life), layer(bar, bin), x(col.life), y(col.cuont))),
    /looks like a misspelling of `count`/);
  render_svg(plot(data(life), layer(bar, bin), x(col.life), y_label("Countries")));
  refuses(() => render_svg(plot(data(life), layer(bar, bin, mean), x(col.life), y(col.lfe))),
    /`y\(lfe\)` refers to a column that is not in the data/);
  refuses(() => render_svg(plot(data(life), layer(bar, bin, mean), x(col.life))),
    /`mean` averages the column/);
  // A column a transform writes may be left out, and a `text` layer's label over
  // a flow is one: it takes the `name` the flow writes.
  const tt = { a: ["x", "x", "y"], b: ["p", "q", "q"] };
  assert.equal(
    render_svg(plot(data(tt), layer(ribbon, flow(col.a, col.b)), layer(text, flow(col.a, col.b)))),
    render_svg(plot(data(tt), layer(ribbon, flow(col.a, col.b)), layer(text, flow(col.a, col.b)),
      label(col.name))));
});

// Each of these drew something other than the sentence said, or said nothing
// where it should have spoken: a count a log, calendar or map axis never read, a
// date on `z` in epoch seconds, a page coarsening its plots' ticks, two keys for
// one column, a transparent figure painted white, a name far from its axis, a
// dash an `edge` refused, a label the layout had nowhere to read from.
test("counts on every axis, calendar z, shared ticks, one key, and the rest", () => {
  const labels = (svg) => [...svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  const powers = [...Array(25).keys()];
  const big = { i: powers, v: powers.map((k) => 10 ** k) };
  const lab = labels(render_svg(plot(data(big), point, x(col.i), y(col.v, { scale: "log" }))));
  // T to 100T, as a short label and the linear axis write it; the power past it.
  assert.ok(lab.includes("1T") && lab.includes("10\u00b9\u2075") && !lab.some((l) => /000[BT]/.test(l)), `${lab}`);

  const wide = { gdp: [277.55, 2000, 12000, 49357.19], life: [40, 55, 70, 82] };
  const logged = (opts = {}) => labels(render_svg(
    plot(data(wide), point, x(col.gdp, { scale: "log", ...opts }), y(col.life))));
  assert.ok(!logged().includes("2K"), `${logged()}`);
  assert.ok(["2K", "5K"].every((l) => logged({ tick_count: 12 }).includes(l)), `${logged({ tick_count: 12 })}`);
  // A derived axis left with two ticks takes a finer step: 13 to 34 had only 20
  // and 30, and now reads 15, 20, 25, 30, 35.
  const twoTicks = labels(render_svg(plot(data({ v: [13, 34], w: [1, 2] }), point, x(col.w), y(col.v))));
  assert.ok(["15", "25", "35"].every((l) => twoTicks.includes(l)), `${twoTicks}`);
  // Days at UTC midnight, so the table reads the same in every zone.
  const days = {
    day: [...Array(42).keys()].map((i) => new Date(Date.UTC(2024, 2, 1 + i))),
    orders: [...Array(42).keys()].map((i) => 20 + (i % 7) * 2),
  };
  const dated = (opts = {}, width = 800) => labels(render_svg(
    plot(data(days), line, x(col.day, opts), y(col.orders), theme({ width }))))
    .filter((l) => /^(Feb|Mar|Apr) /.test(l)).length;
  // Twenty asks the calendar for 22 dates: at 800 pixels they do not fit side by
  // side, so one in every two is drawn; at 1600 all 22 are.
  assert.deepEqual([dated(), dated({ tick_count: 3 }), dated({ tick_count: 20 }),
    dated({ tick_count: 20 }, 1600)], [6, 3, 11, 22]);
  assert.ok(labels(render_svg(plot(data(days), point, x(col.orders), y(col.orders), z(col.day))))
    .includes("Mar 4"), "a date on z is ticked on the calendar");

  const quakes = { east: [165, 170, 175, 180, 185], north: [-35, -30, -25, -20, -15] };
  const degrees = (opts = {}) => labels(render_svg(
    plot(data(quakes), point, x(col.east, opts), y(col.north), map()))).filter((l) => /\u00b0[NSEW]?$/.test(l)).length;
  assert.ok(degrees({ tick_count: 20 }) > degrees() + 5, `${degrees({ tick_count: 20 })} vs ${degrees()}`);

  const page = beside(
    plot(data(wide), point, x(col.gdp, { tick_count: 3 }), y(col.life)),
    plot(data(wide), point, x(col.gdp, { tick_count: 12 }), y(col.life)));
  assert.ok(["5K", "15K", "45K"].every((l) => labels(render_svg(page)).includes(l)),
    "a page coarsened its plots' ticks");

  const kinds = { x: [1, 2, 3], y: [1, 2, 3], kind: ["a", "b", "c"] };
  const merged = render_svg(plot(data(kinds), point, x(col.x), y(col.y), color(col.kind), shape(col.kind)));
  assert.equal(labels(merged).filter((l) => l === "Kind").length, 1, "two keys for one column");
  refuses(() => render_svg(plot(data(kinds), point, x(col.x), y(col.y), color(col.kind), palette("gray"))),
    /`shape\(<column>\)`/);
  const clear = render_svg(plot(data(kinds), point, x(col.x), y(col.y), theme({ background: "transparent" })));
  assert.ok(!clear.includes('<rect width="800" height="600" fill="white"/>'), "a transparent figure is white");
  const squared = render_svg(plot(data(kinds), point, x(col.x), y(col.y), theme({ ratio: 1 })));
  assert.ok(Number(/rotate\(-90 ([0-9.]+) /.exec(squared)[1]) > 50, "the y name stayed at the edge");

  refuses(() => render_svg(plot(data(kinds), point, x(col.x), y(col.y),
    style({ shape: "cross", border_color: "red", border_size: 2 }))), /a `cross` is two strokes with no fill/);

  const links = { src: ["a", "a", "b"], dst: ["b", "c", "c"] };
  refuses(() => render_svg(plot(data(links), layer(text, layout(col.src, col.dst)), label(col.src), network())),
    /`label\(name\)`/);
  assert.match(render_svg(plot(data(links), layer(edge, layout(col.src, col.dst)), pattern(col.src), network())),
    /stroke-dasharray/);

  const boxes = { g: ["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"], v: [1, 2, 3, 4, 5, 2, 4, 6, 8, 10] };
  const caps = (on) => render_svg(plot(data(boxes), box, x(col.g), y(col.v), style({ caps: on })))
    .split('stroke-linecap="round"/>').length - 1;
  assert.deepEqual([caps(true), caps(false)], [4, 0], "style({ caps: false }) should leave a box's whiskers bare");
  // Two rows at every x, which is when a stroke zigzags and the note is said.
  const ramp = { x: [0, 1, 2, 3, 0, 1, 2, 3], y: [1, 3, 2, 4, 3, 5, 4, 6], v: [0, 1, 2, 3, 4, 5, 6, 7] };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data(ramp), line, x(col.x), y(col.y), color(col.v)));
  } finally {
    process.stderr.write = write;
  }
  assert.match(said, /`color\(v\)` is continuous/);
  const heads = render_svg(plot(data(links), layer(edge, layout(col.src, col.dst)), style({ arrow: "end" }), network()));
  assert.equal(heads.split("<polygon").length - 1, 3, "style({ arrow: 'end' }) should put a head on each edge");
});

// A `Date` is an instant with no zone of its own, and the engine draws a clock
// with none. JavaScript sent the instant, so the axis showed the UTC clock: noon
// in Seoul drew as 03:00, where the other three bindings draw the clock time the
// reader wrote. It is read on the session's clock, with no exception: a day is a
// local midnight, `new Date("2024-01-01T00:00")`, which is a day in every zone.
// Asserted in three zones, each in a process of its own.
test("a Date is drawn on the clock the session shows it on, in every zone", () => {
  const index = new URL("../src/index.js", import.meta.url).href;
  const code = `
    import { render_svg, plot, data, line, x, y, col } from ${JSON.stringify(index)};
    const labels = (s) => [...s.matchAll(/>([^<>]*)<\\/text>/g)].map((m) => m[1]);
    const draw = (t) => labels(render_svg(plot(data(t), line, x(col.when), y(col.v))));
    const clock = { when: [new Date(2024, 0, 1, 12), new Date(2024, 0, 1, 16)], v: [1, 2] };
    const days = { when: [new Date("2024-01-01T00:00"), new Date("2024-01-08T00:00")], v: [1, 2] };
    console.log(JSON.stringify([draw(clock), draw(days)]));
  `;
  for (const tz of ["Asia/Seoul", "America/Chicago", "UTC"]) {
    const run = spawnSync(process.execPath, ["--input-type=module", "-e", code],
      { env: { ...process.env, TZ: tz }, encoding: "utf8" });
    assert.equal(run.status, 0, run.stderr);
    const [clock, days] = JSON.parse(run.stdout);
    assert.ok(clock.includes("12:00") && clock.includes("16:00"), `${tz}: ${clock}`);
    assert.ok(days.includes("Jan 1") && !days.some((l) => l.includes(":")), `${tz}: ${days}`);
  }
});

// A partition read as proportion names the same sides as the plain mosaic and no
// number; a spine plot names its columns, and a faceted mosaic names them in every
// panel;
// the refusal of a proportion beside a filled pile names `stack(share = TRUE)` and a
// way out that draws; and `box * jitter` is refused toward `dodge`.
test("partition * proportion names its sides, the spine plot's and a faceted mosaic's names, and the filled pile", () => {
  const labels = (svg) => [...svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  const trips = { city: ["A", "A", "B", "B"], mode: ["car", "bus", "car", "bus"],
    people: [30, 10, 20, 40] };
  let lab = labels(render_svg(plot(data(trips), x(col.people),
    layer(zone, partition(col.city, col.mode, { cross: true }), proportion), color(col.mode))));
  const nums = lab.filter((l) => /^-?[0-9.]+$/.test(l)).map(Number);
  assert.ok(["A", "B", "City"].every((s) => lab.includes(s)) && !lab.includes("Share of column")
    && !lab.includes("Proportion") && nums.length === 0, `${lab}`);
  lab = labels(render_svg(plot(data(trips), x(col.people),
    layer(text, partition(col.city, col.mode), proportion), label(col.name))));
  assert.ok(lab.includes("A") && lab.includes("car"), `${lab}`);
  const spine = labels(render_svg(plot(data(trips),
    layer(zone, partition(col.city, { cross: true })), x(col.people), color(col.city))));
  assert.ok(!spine.some((l) => /^-?[0-9.]+$/.test(l))
    && spine.filter((l) => l === "A").length === 2, `${spine}`);
  const faceted = labels(render_svg(plot(data(trips), x(col.people),
    layer(zone, partition(col.mode, { cross: true }), proportion), across(col.city))));
  assert.ok(faceted.filter((l) => l === "car").length === 2
    && faceted.filter((l) => l === "bus").length === 2, `${faceted}`);
  // Beside a plain partition of the same column, the shares keep their own axis.
  const paged = render_svg(beside(
    plot(data(trips), layer(zone, partition(col.city, col.mode, { cross: true }), proportion),
      x(col.people), color(col.mode)),
    plot(data(trips), layer(zone, partition(col.city, { cross: true })), x(col.people))));
  const widths = [...paged.matchAll(/width="([0-9.]+)"[^>]*fill-opacity/g)].map((m) => Number(m[1]));
  assert.ok(widths.filter((w) => w > 20).length >= 6, `${widths}`);
  assert.match(refusalOf(() => render_svg(plot(data(trips),
    layer(bar, stack({ share: true }), proportion), x(col.city), color(col.mode)))),
    /`bar \* count \* stack` with its `share` set to true for shares within each pile/);
  assert.match(refusalOf(() => render_svg(plot(data(trips),
    layer(box, jitter), x(col.city), y(col.people)))), /`dodge` sets them side by side/);
});

// A name written with `y_label()` is drawn where an axis draws no numbers (a moved
// pile, a partition's ring), where it used to be dropped in silence; `jitter(0)`
// draws with a note that it moved nothing; and the `bounds` refusal names `zone`,
// the fifth mark that takes the pair.
test("a written name on an axis with no numbers, jitter(0)'s note, and bounds on a bar", () => {
  const labels = (svg) => [...svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  const weeks = { week: [1, 2, 3, 4, 1, 2, 3, 4], plays: [3, 4, 5, 4, 2, 3, 2, 4],
    genre: ["folk", "folk", "folk", "folk", "jazz", "jazz", "jazz", "jazz"] };
  const lab = labels(render_svg(plot(data(weeks), layer(area, stack({ baseline: "wiggle" })),
    x(col.week), y(col.plays), color(col.genre), y_label("Plays per week"))));
  assert.ok(lab.includes("Plays per week"), `${lab}`);
  const strip = { g: ["a", "a", "a", "b", "b", "b"], v: [1, 2, 3, 2, 3, 4] };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data(strip), layer(point, jitter(0)), x(col.g), y(col.v)));
  } finally {
    process.stderr.write = write;
  }
  assert.match(said, /`jitter\(0\)` moves no point/);
  assert.match(refusalOf(() => render_svg(plot(data(strip), layer(bar, bounds(col.v, col.v)),
    x(col.g)))), /`zone` shades the region between them/);
});

// A partition draws no numbers: its coordinates are running totals, so a mosaic
// names its sides instead and a sunburst prints nothing round its angle.
test("a partition draws no numbers", () => {
  const labels = (svg) => [...svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  const trips = { city: ["A", "A", "B", "B"], mode: ["car", "bus", "car", "bus"],
    people: [30, 10, 20, 40] };
  const mosaic = labels(render_svg(plot(data(trips),
    layer(zone, partition(col.city, col.mode, { cross: true })), x(col.people), color(col.mode))));
  assert.ok(!mosaic.some((l) => /^-?[0-9.]+$/.test(l)), `${mosaic}`);
  for (const t of ["A", "City", "Mode"]) assert.ok(mosaic.includes(t), `${t}: ${mosaic}`);
  const sunburst = labels(render_svg(plot(data(trips),
    layer(zone, partition(col.city, col.mode)), x(col.people), color(col.city), polar())));
  assert.ok(!sunburst.some((l) => /^-?[0-9.]+$/.test(l)), `${sunburst}`);
});

// A summary whose every group is one row draws the rows themselves, and now says
// so: a key of numbers that never repeat gives one group per row.
test("a summary of one-row groups says so, and a real summary does not", () => {
  const said = (table) => {
    const write = process.stderr.write;
    let text = "";
    process.stderr.write = (chunk) => { text += chunk; return true; };
    try {
      render_svg(plot(data(table), layer(bar, mean), x(col.gdp), y(col.life)));
    } finally {
      process.stderr.write = write;
    }
    return text;
  };
  const spread = said({ gdp: [1.5, 2.5, 3.5, 4.5], life: [50, 60, 70, 80] });
  assert.match(spread, /every group holds a single row/);
  assert.match(spread, /`bar \* bin \* mean`/);
  assert.doesNotMatch(said({ gdp: [1, 1, 2, 2], life: [50, 60, 70, 80] }),
    /every group holds a single row/);
});

// Every plot is a named image for a screen reader: `role="img"` and an
// `aria-label`, the title when there is one, else what the plot draws.
test("every plot carries an accessible name", () => {
  const pts = { gdp: [1, 2, 3], life: [50, 60, 70] };
  assert.ok(render_svg(plot(data(pts), point, x(col.gdp), y(col.life)))
    .includes('role="img" aria-label="Points, x is gdp, y is life"'));
  assert.ok(render_svg(plot(data(pts), point, x(col.gdp), y(col.life), title("Longer lives")))
    .includes('aria-label="Longer lives"'));
});

// A color name means one color: a palette ramp through "green" ends at CSS's
// green, the one a set `style({ color: "green" })` shows, not X11's #00FF00.
test("a palette's green is CSS's green", () => {
  const d = { a: [1, 2, 3, 4, 5], b: [1, 2, 3, 4, 5], v: [1, 2, 3, 4, 5] };
  const svg = render_svg(plot(data(d), point, x(col.a), y(col.b), color(col.v),
    palette(["white", "green"])));
  assert.ok(svg.includes("#008000") && !svg.toLowerCase().includes("#00ff00"));
});

// A page carries only the columns its plot names: the engine prunes the request
// a brushed plot embeds, so an unmapped column never reaches the page.
test("a page carries only the columns its plot names", () => {
  const people = { gdp: [1000, 20000, 40000], life: [50, 70, 80],
    email: ["a@x.org", "b@x.org", "c@x.org"] };
  const block = html_block(plot(data(people), point, x(col.gdp), y(col.life),
    brush(col.gdp, { at: [2000, 30000] })));
  // The places the finder looks are asked, not the block: without the engine a
  // block still carries the view's script, and no payload to check.
  const engine = ["../www/gog.wasm",
    "../../../gog-wasm/target/wasm32-unknown-unknown/release/gog_wasm.wasm"]
    .some((f) => fs.existsSync(new URL(f, import.meta.url)));
  if (!engine) return; // the browser engine is not built here
  assert.ok(!block.includes("a@x.org") && !block.includes('"email"'), "an unmapped column was published");
  assert.ok(block.includes('"gdp"') && block.includes('"life"'), "a mapped column was dropped");
});

// `smooth_band` is the band around a `smooth` line: a ribbon fills it, its level
// reaches the engine, and a level outside (0, 1) is refused.
test("smooth_band draws the band around smooth, at its level", async () => {
  const { smooth_band, smooth, ribbon: rb } = await import("../src/index.js");
  const g = Array.from({ length: 30 }, (_, i) => i + 1);
  const pts = { g, v: g.map((i) => Math.sin(i / 5) * 3 + (i % 4)) };
  const band = (...args) => render_svg(plot(data(pts),
    layer(rb, smooth_band(...args)), x(col.g), y(col.v),
    layer(line, smooth), x(col.g), y(col.v)));
  assert.ok(band().includes("<polygon") && band().includes("Ribbons derived by smooth_band"));
  assert.notEqual(band(0.5), band(0.99), "the level did not reach the engine");
  refuses(() => smooth_band(1.5), /strictly between 0 and 1/);
  // The band needs five rows where its curve needs three: below five every local
  // fit passes through its own points and leaves nothing to measure a width from.
  const four = { g: g.slice(0, 4), v: pts.v.slice(0, 4) };
  const thin = () => render_svg(plot(data(four), layer(rb, smooth_band()), x(col.g), y(col.v)));
  refuses(thin, /`smooth_band` fits a curve/);
  refuses(thin, /at least 5/);
  refuses(thin, /`line \* smooth`/);
});

// `places`: how many places a curve, a violin, a field or a fit is computed at.
// The binding checks only that it is a count; the engine refuses one outside its
// reading's range and names that reading's default. A `point` draws one dot per
// place, so the count is read off the page. The same block runs in all four
// bindings.
test("`places` sets the count each reading computes, and the engine bounds it", async () => {
  const { straight, smooth_band, straight_band } = await import("../src/index.js");
  const geyser = {
    eruptions: [3.6, 1.8, 3.333, 2.283, 4.533, 2.883, 4.7, 3.6, 1.95, 4.35, 1.833, 3.917,
      4.2, 1.75, 4.7, 2.167, 1.75, 4.8, 1.6, 4.25, 1.8, 1.75, 3.45, 3.067, 4.533, 3.6,
      1.967, 4.083, 3.85, 4.433],
    waiting: [79, 54, 74, 62, 85, 55, 88, 85, 51, 85, 54, 84, 78, 47, 83, 52, 62, 84, 52,
      79, 51, 47, 78, 69, 74, 83, 55, 76, 78, 79],
  };
  const dotsOf = (p) => (render_svg(p).match(/<circle/g) ?? []).length;
  const xy = [x(col.eruptions), y(col.waiting)];
  for (const [p, want] of [
    [plot(data(geyser), layer(point, density({ places: 12 })), x(col.eruptions)), 12],
    [plot(data(geyser), layer(point, smooth({ places: 10 })), ...xy), 10],
    [plot(data(geyser), layer(point, straight({ places: 7 })), ...xy), 7],
    [plot(data(geyser), layer(point, smooth), ...xy), 100],
    [plot(data(geyser), layer(point, density), x(col.eruptions)), 256],
  ]) {
    assert.equal(dotsOf(p), want, `\`places\` should draw ${want} dots`);
  }
  // A band's count rides with its level, on the band's own field and not the fit's.
  const band = plot(data(geyser), layer(ribbon, smooth_band(0.9, { places: 50 })), ...xy)
    .spec.layers[0];
  assert.deepEqual(band.smooth_band, { level: 0.9, places: 50 });
  assert.ok(!("smooth" in band), "`smooth_band({ places })` should ride on the band's field alone");
  // A bare fit sends no field, so its wire is what it always was.
  for (const fit of [smooth, straight, smooth()]) {
    const bare = plot(data(geyser), layer(line, fit), ...xy).spec.layers[0];
    assert.ok(!("smooth" in bare) && !("straight" in bare), "a bare fit should send no field");
  }
  refuses(() => smooth(200), /`smooth\(\{ places: 200 \}\)`/);
  refuses(() => smooth(200), /Used bare, `layer\(line, smooth\)`, it computes 100/);
  refuses(() => straight(7), /`straight\(\{ places: 200 \}\)`/);
  refuses(() => smooth({ place: 3 }), /`smooth\(\)` has no `place`/);
  refuses(() => density({ places: 2.5 }), /one positive whole number/);
  refuses(() => density({ places: true }), /one positive whole number/);
  refuses(() => smooth_band({ places: 0 }), /one positive whole number/);
  refuses(() => render_svg(plot(data(geyser), layer(line, density({ places: 1 })),
    x(col.eruptions))), /the default for a density curve is 256/);
  refuses(() => render_svg(plot(data(geyser), layer(zone, density({ places: 300 })), ...xy)),
    /The default for each axis of a field is 64/);
  refuses(() => render_svg(plot(data(geyser), layer(ribbon, straight_band({ places: 5000 })),
    ...xy)), /at most 4096/);

  // `span`: the share of the rows each LOESS local fit reads. The binding checks
  // only that it is one number; the engine refuses one outside (0, 1], and one that
  // leaves a group's local fit fewer than 3 rows (4 for a band), naming the smallest
  // span that works, which then draws. The default is 0.75 to the bit, and
  // `straight`, whose line reads every row, has no span. The same block runs in all four.
  const curve = (o) => plot(data(geyser), ...xy, layer(line, o ? smooth(o) : smooth));
  assert.equal(render_svg(curve()), render_svg(curve({ span: 0.75 })));
  assert.notEqual(render_svg(curve()), render_svg(curve({ span: 0.3 })));
  assert.deepEqual(curve({ span: 0.3 }).spec.layers[0].smooth, { span: 0.3 });
  assert.deepEqual(plot(data(geyser), layer(ribbon, smooth_band({ span: 0.4 })), ...xy)
    .spec.layers[0].smooth_band, { span: 0.4 });
  refuses(() => render_svg(curve({ span: 0 })), /is not a share of the rows/);
  refuses(() => render_svg(plot(data(geyser), layer(ribbon, smooth_band({ span: 1.5 })), ...xy)),
    /is not a share of the rows/);
  refuses(() => smooth({ span: "a" }), /`smooth\(\{ span: … \}\)` needs one number/);
  refuses(() => straight({ span: 0.5 }), /has no span to set/);
  refuses(() => smooth(0.5), /`smooth\(\{ span: 0\.5 \}\)`/);
  // 30 rows: 0.05 of them, rounded down as R's loess() rounds, is 1, too few; 0.1 is 3.
  refuses(() => render_svg(curve({ span: 0.05 })), /Give a span of at least 0\.1, or/);
  render_svg(curve({ span: 0.1 }));
  // A count too large to hold, and a width that asks for too many bins, reach gog's
  // refusal: each used to fail as a JSON parse error naming the figure enum.
  refuses(() => render_svg(plot(data(geyser), layer(line, density({ places: 1e20 })),
    x(col.eruptions))), /`density\(places = …\)`/);
  refuses(() => render_svg(plot(data(geyser), layer(bar, bin(1e20)), x(col.eruptions))),
    /at most 1,000,000/);
  refuses(() => render_svg(plot(data(geyser), layer(bar, bin({ width: 1e-9 })),
    x(col.eruptions))), /at most 1,000,000/);
});

// The `bar * dodge` refusal names the channels a bar takes, and `pattern`
// divides a one-slot bar as `color` does.
test("a bar is split, and advised, by the channels it takes", async () => {
  const { dodge } = await import("../src/index.js");
  const eras = { continent: ["Asia", "Asia", "Europe", "Europe"], era: ["1957", "2007", "1957", "2007"],
    life: [50, 60, 65, 75] };
  assert.match(refusalOf(() => render_svg(plot(data(eras), layer(bar, mean, dodge),
    x(col.continent), y(col.life)))), /Add `color\(era\)`, `pattern\(era\)`, or `group\(era\)`/);
  assert.ok(render_svg(plot(data(eras), layer(bar, count, stack), pattern(col.era))).includes("<rect"));
});

// Law 7's second half: positions with no mark are refused, as a mark with no
// positions always was, and told which mark to add. Each drew an empty panel with
// made-up axes. The same block runs in all four bindings.
test("a plot with no mark is refused, with the mark to add", () => {
  const quiet = { gdp: [1, 2, 3], life: [4, 5, 6], continent: ["Asia", "Europe", "Africa"] };
  assert.match(refusalOf(() => render_svg(plot(data(quiet), x(col.gdp), y(col.life)))),
    /`point` draws a dot for each row/);
  assert.match(refusalOf(() => render_svg(plot(data(quiet), x(col.gdp)))),
    /`bar \* bin` shows how the values of `gdp` are spread/);
  assert.match(refusalOf(() => render_svg(plot(data(quiet), y(col.continent)))),
    /`bar \* count` counts the rows for each value of `continent`/);
  assert.match(refusalOf(() => render_svg(plot(data(quiet)))), /this plot has no mark/);
  assert.ok(render_svg(plot(data(quiet), layer(bar, bin), x(col.gdp))).includes("<rect"));
});

// An `edge` with no `layout` has nothing to draw: its geometry is the two nodes a
// layout places. It drew an empty panel with made-up axes, in silence. The same
// block runs in all four bindings.
test("an edge with no layout is refused, with the sentence that draws it", () => {
  const links = { from: ["a", "b", "c"], to: ["b", "c", "a"] };
  assert.match(refusalOf(() => render_svg(plot(data(links), edge))),
    /an `edge` with no `layout` has nothing to draw/);
  assert.match(refusalOf(() => render_svg(plot(data(links), edge, color(col.from)))),
    /`edge \* layout\(<from>, <to>\) \+ network\(\)`/);
  assert.ok(render_svg(plot(data(links), layer(edge, layout(col.from, col.to)), network())).includes("<svg"));
});

// `bounds`, `partition` and a cluster tree place things in the plane, and each
// stood a bare `space()` in an empty cube. It is drawn flat now, and said, as over
// every other flat plot. The same block runs in all four bindings. Its `y` names
// one of the zone's own sides, since a position no layer reads is refused.
test("a bare space() over a transform in the plane is drawn flat", () => {
  const spans = { t: [1, 2, 3, 4], lo: [1, 2, 3, 4], hi: [2, 3, 5, 6] };
  const flat = render_svg(plot(data(spans), layer(zone, bounds(col.lo, col.hi)), y(col.lo)));
  const cube = render_svg(plot(data(spans), layer(zone, bounds(col.lo, col.hi)), y(col.lo), space()));
  assert.equal(cube, flat);
});

// A smoothed point in the cube lost its third position and drew an empty cube,
// in silence. It is refused as every smooth in the cube is. The same block runs
// in all four bindings.
test("a smoothed point in the cube is refused toward the plane", () => {
  const drift = { g: [1.5, 2.5, 3.1, 4.2, 5.3, 6.1], h: [3, 1, 4, 1, 5, 9], n: [1, 2, 3, 4, 5, 6] };
  assert.match(refusalOf(() => render_svg(plot(data(drift), layer(point, smooth),
    x(col.g), y(col.h), z(col.n)))), /`point \* bin \* mean \+ x\(<a>\) \+ y\(<b>\) \+ z\(<column>\) \+ space\(\)`/);
  assert.ok(render_svg(plot(data(drift), layer(point, bin, mean), x(col.g), y(col.h), z(col.n), space()))
    .includes("<svg"));
  assert.ok(render_svg(plot(data(drift), layer(point, smooth), x(col.g), y(col.h))).includes("<svg"));
});

// An offered sentence draws, whatever else the sentence holds (0.6.7's test
// round). A `brush()`, a `play()` label or a `card()` the offer could not take
// changed another refusal's offer; a `quantile` with no probability dropped the
// `y()` from the line it offered; and a contour over scattered rows, with one
// axis or beside a point in the cube, was offered sentences refused in turn.
// The same block runs in all four bindings.
test("an offered sentence draws beside the rest of the sentence", () => {
  const piles = { k: ["a", "a", "a", "a", "b", "b", "b", "b"], s: ["m", "f", "m", "f", "m", "f", "m", "f"],
    g: ["p", "p", "q", "q", "p", "p", "q", "q"], w: [1, 2, 1, 2, 1, 2, 1, 2], v: [1, 2, 3, 4, 5, 6, 7, 8] };
  const drift = { g: [1.5, 2.5, 3.1, 4.2, 5.3, 6.1], h: [3, 1, 4, 1, 5, 9], n: [1, 2, 3, 4, 5, 6] };
  const line = /Use `line \* mean \+ y\(<column>\)`/;
  assert.match(refusalOf(() => render_svg(plot(data(piles), layer(path, mean), x(col.k), brush(col.v)))), line);
  assert.match(refusalOf(() => render_svg(plot(data(piles), layer(path, mean), x(col.k),
    play(col.w, { decimals: 1 })))), line);
  const m = refusalOf(() => render_svg(plot(data(piles), layer(bar, stack), x(col.k), y(col.v), card(col.s))));
  assert.match(m, /Add `color\(g\)`/);
  assert.doesNotMatch(m, /No categorical column/);
  assert.match(m, /the sentence offered above shows no card, so leave `card\(s\)` out/);
  assert.match(refusalOf(() => render_svg(plot(data(piles), layer(path, quantile), x(col.k)))),
    /Use `line \* quantile \+ y\(<column>\)`/);
  assert.match(refusalOf(() => render_svg(plot(data(drift), layer(path, contour), x(col.g)))),
    /`path \* density \+ x\(<a>\) \+ y\(<b>\)` estimates a field/);
  assert.ok(render_svg(plot(data(drift), layer(path, density), x(col.g), y(col.h))).includes("<svg"));
  assert.match(refusalOf(() => render_svg(plot(data(drift), point, layer(surface, contour),
    x(col.g), y(col.h), z(col.n)))), /`zone \* density\(levels = 6\) \* floor` estimates a field/);
  assert.ok(render_svg(plot(data(drift), point, layer(zone, density({ levels: 6 }), floor),
    x(col.g), y(col.h), z(col.n))).includes("<svg"));
});

// An offered sentence draws under the reader's own split (0.6.7's second test
// round). A color written for the whole plot stays when an offer is followed, so a
// `line` with one position to a series, a cube's bars inside one another and a
// floor with nothing to read the color were offered and then refused; and a
// `play()` took `line * count` away from a line it draws. The same block runs in
// all four bindings.
test("an offered sentence draws under the reader's own split", () => {
  const slots = { k: ["a", "a", "a", "a", "b", "b", "b", "b"], w: [1, 2, 1, 2, 1, 2, 1, 2], v: [1, 2, 3, 4, 5, 6, 7, 8] };
  const pairs = { g: [1.5, 1.6, 3.1, 3.2, 5.3, 5.4], h: [1.1, 1.2, 4.1, 4.2, 9.1, 9.2],
    n: [1, 2, 3, 4, 5, 6], s: ["m", "f", "m", "f", "m", "f"] };
  const draws = (...words) => assert.ok(render_svg(plot(...words)).includes("<svg"));
  const said = (...words) => refusalOf(() => render_svg(plot(...words)));
  assert.match(said(data(slots), color(col.k), x(col.k), layer(path, mean)),
    /so use `point \* mean \+ y\(<column>\)`, which draws each position on its own/);
  draws(data(slots), color(col.k), x(col.k), layer(point, mean), y(col.v));
  assert.match(said(data(slots), layer(line, mean), x(col.k), play(col.w)), /write `line \* count`/);
  draws(data(slots), layer(line, count), x(col.k), play(col.w));
  assert.match(said(data(pairs), color(col.s), layer(bar, straight), x(col.g), y(col.h), z(col.n)),
    /`bar \* bin \* mean \* dodge\(along = "x"\) \+ x\(<a>\) \+ y\(<b>\) \+ z\(<column>\) \+ space\(\)`/);
  draws(data(pairs), color(col.s), layer(bar, bin, mean, dodge({ along: "x" })), x(col.g), y(col.h), z(col.n), space());
  assert.match(said(data(pairs), color(col.s), point, layer(surface, floor), x(col.g), y(col.h), z(col.n)),
    /`zone \* density \* floor \+ color\(density\)`/);
  draws(data(pairs), color(col.s), point, layer(zone, density, floor), color(col.density), x(col.g), y(col.h), z(col.n));
  assert.match(said(data(slots), layer(box, count), x(col.k), y(col.v)), /`box \+ x\(<category>\) \+ y\(<measure>\)`/);
});

// A step along categories outlines the bars of the same sentence (ruled
// 2026-12-21): each value is held across its own category, and the outline stands on
// 0 at both ends. It ran from the middle of one category to the middle of the next,
// half a category off the bars. A category with no row leaves a gap, and a category
// alone in its series is outlined, where a `line` has nothing to join. The same block
// runs in all four bindings.
test("a step along categories outlines the bars", () => {
  const held = { g: ["a", "b", "c"], v: [3, 5, 4] };
  const gap = { g: ["a", "b", "c", "a", "c"], v: [3, 5, 4, 2, 1], s: ["one", "one", "one", "two", "two"] };
  const outlines = (...words) =>
    [...render_svg(plot(...words)).matchAll(/<polyline points="([^"]*)"/g)]
      .map((m) => m[1].split(" ").map((q) => q.split(",").map(Number)));
  const [one, ...others] = outlines(data(held), step, x(col.g), y(col.v));
  assert.equal(others.length, 0);
  assert.equal(one.length, 8);
  const foot = Math.max(...one.map((q) => q[1]));
  assert.deepEqual([one[0][1], one[7][1]], [foot, foot]);
  assert.equal(outlines(data(gap), step, x(col.g), y(col.v), color(col.s)).length, 3);
  assert.equal(outlines(data(held), step, x(col.g), y(col.v), color(col.g)).length, 3);
  assert.match(refusalOf(() => render_svg(plot(data(held), line, x(col.g), y(col.v), color(col.g)))), /Use `point`/);
});

// A missing value moves no category (ruled 2026-12-21). `b`'s first row has no `v`, and
// the categories were listed after that row was dropped, so `b` stood behind `c`. A
// category with no measured row at all keeps its place under a `line`, which breaks
// there, and a `path` breaks at a missing category. The same block runs in all four
// bindings.
test("a missing value moves no category", () => {
  const inOrder = (svg, names) => {
    const at = names.map((n) => svg.indexOf(`>${n}</text>`));
    return !at.includes(-1) && at.every((p, i) => i === 0 || p > at[i - 1]);
  };
  const strokes = (svg) => svg.split("<polyline").length - 1;
  const t = { g: ["a", "b", "c", "a", "b", "c"], v: [3, null, 4, 2, 5, 1] };
  assert.ok(inOrder(render_svg(plot(data(t), point, x(col.g), y(col.v))), ["a", "b", "c"]));
  const week = { g: ["a", "b", "c", "d", "e"], v: [3, 5, null, 4, 2] };
  const svg = render_svg(plot(data(week), line, x(col.g), y(col.v)));
  assert.ok(inOrder(svg, week.g));
  assert.equal(strokes(svg), 2);
  const lost = { g: ["a", "b", null, "d", "e"], v: [3, 5, 1, 4, 2] };
  assert.equal(strokes(render_svg(plot(data(lost), path, x(col.g), y(col.v)))), 2);
});

// Stages are placed by their column's name, so a second `class` fell on the first,
// with no message. The same block runs in all four bindings.
test("a flow stage named twice is refused", () => {
  const voyage = { class: ["1st", "2nd", "3rd", "1st"], fate: ["lived", "died", "died", "lived"] };
  assert.match(refusalOf(() => render_svg(plot(data(voyage), layer(zone, flow(col.class, col.class))))),
    /`class` is named twice in `flow\(\)`/);
  assert.match(refusalOf(() => render_svg(plot(data(voyage),
    layer(ribbon, flow(col.class, col.fate, col.class))))), /Name each column once/);
  assert.ok(render_svg(plot(data(voyage), layer(zone, flow(col.class, col.fate)))).includes("<svg"));
});

// A tally's `y`, split and stacked with no `x`, is the key of a bar on its side, as
// it is unsplit. The one-pile rule swallowed it, and the counts were drawn in one
// pile under an axis titled after the column. The same block runs in all four.
test("a split tally with a key on y lies on its side", () => {
  const winds = { dir: ["N", "S", "N", "S"], season: ["win", "win", "sum", "sum"], speed: [3, 5, 2, 8] };
  const sideways = render_svg(plot(data(winds), layer(bar, count, stack), y(col.season), color(col.dir)));
  assert.ok(sideways.includes(">win<") && sideways.includes(">Count<"),
    "a stacked tally with a category on y should lie on its side");
  assert.ok(render_svg(plot(data(winds), layer(bar, sum, stack), y(col.speed), color(col.dir))).includes("<rect"));
});

// A network row with a missing end is left out, and said so, but its named end was
// still added as a node, standing alone. The same block runs in all four bindings.
test("a network row left out adds no node", () => {
  const links = { from: ["a", "a", "b", "c"], to: ["b", "c", "c", "d"] };
  const extra = { from: ["a", "a", "b", "c", "e"], to: ["b", "c", "c", "d", null] };
  const draw = (t) => render_svg(plot(data(t, { name: "links" }), layer(edge, layout(col.from, col.to)),
    layer(point, layout(col.from, col.to)), network()));
  assert.equal(draw(extra), draw(links));
});

// After a `bar`, a second table's points past the last bar were placed beyond the
// panel and clipped away, in silence. The same block runs in all four bindings.
test("a second table's points after a bar are drawn inside the panel", () => {
  const actuals = { year: [2019, 2020, 2021, 2022, 2023], sales: [3, 4, 5, 4, 6] };
  const forecast = { year: [2024, 2025, 2026], sales: [6.5, 7, 7.4] };
  const svg = render_svg(plot(data(actuals, { name: "actuals" }), x(col.year), y(col.sales), bar,
    data(forecast, { name: "forecast" }), point));
  const cx = [...svg.matchAll(/cx="([0-9.]+)/g)].map((m) => Number(m[1]));
  assert.equal(cx.length, 3);
  assert.ok(cx.every((v) => v <= 800), `a forecast point is off the canvas: ${cx}`);
  assert.ok(svg.includes(">2026<"), "the axis should reach 2026");
});

// A one-column `rule` table on a map kept its raw degrees, and a parallel at 45
// collapsed the map to a sliver. It is placed now exactly as the same rule with both
// columns. The same block runs in all four bindings.
test("a one-column rule on a map is projected", () => {
  const pts = { lon: [-10, 0, 10, 5], lat: [30, 50, 60, 40] };
  const par = (t) => render_svg(plot(data(pts, { name: "pts" }), point, x(col.lon), y(col.lat),
    data(t, { name: "par" }), rule, y(col.lat), map()));
  assert.equal(par({ lat: [45] }), par({ lon: [0], lat: [45] }));
});

// A plot splits once across and once down, so a second split in one direction
// replaced the first, in silence. The same block runs in all four bindings;
// JavaScript cannot spell a pair of facets with no plot.
test("a second facet in one direction is refused", () => {
  const split = { a: [1, 2, 3, 4], b: [1, 2, 3, 4], g: ["p", "q", "p", "q"], h: ["u", "u", "v", "v"] };
  assert.match(refusalOf(() => plot(data(split), point, x(col.a), y(col.b), across(col.g), across(col.h))),
    /already split into panel columns by `g`/);
  assert.match(refusalOf(() => plot(data(split), point, x(col.a), y(col.b), down(col.g), down(col.h))),
    /already split into panel rows by `g`/);
  assert.ok(render_svg(plot(data(split), point, x(col.a), y(col.b), across(col.g), down(col.h))).includes("<svg"));
});

// Each space word replaced the one before it, so the engine saw only the last:
// `space(), polar()` drew polar, in silence. A second, different space is refused
// now; restating one re-angles it. The same block runs in all four bindings.
test("a second coordinate space is refused, and a restated one re-angles", () => {
  const view = { a: [1, 2, 3, 4], b: [2, 3, 1, 4], c: [1, 2, 3, 4] };
  assert.match(refusalOf(() => plot(data(view), point, x(col.a), y(col.b), space(), polar())),
    /already drawn in `space\(\)`, and `polar\(\)` asks for a second space/);
  assert.match(refusalOf(() => plot(data(view), point, x(col.a), y(col.b), polar(), space(), z(col.c))),
    /already drawn in `polar\(\)`, and `space\(\)` asks for a second space/);
  assert.match(refusalOf(() => plot(data(view), point, x(col.a), y(col.b), map(), polar())),
    /already drawn in `map\(\)`/);
  assert.ok(render_svg(plot(data(view), point, x(col.a), y(col.b), z(col.c), space(), space({ turn: 60 }))).includes("<svg"));
});

// A second binding of the same channel replaced the first, in silence:
// `point, x(col.a), x(col.b)` drew only `b`. A second binding in one scope is
// refused now, and so is a setting written twice for one mark; a layer's own
// column beside the plot's, and two `style()` calls that set different things,
// still draw. The same block runs in all four bindings.
test("a channel bound twice in one scope, and a setting written twice, are refused", () => {
  const twice = { a: [1, 2, 3], b: [2, 3, 1], g: ["p", "q", "r"], h: ["s", "t", "u"] };
  assert.match(refusalOf(() => plot(data(twice), point, x(col.a), x(col.b), y(col.b))),
    /`point` already maps `a` to `x`, and a second `x\(\)` would replace it with `b`/);
  assert.match(refusalOf(() => plot(data(twice), x(col.a), x(col.b), y(col.b), point)),
    /this plot already maps `a` to `x` before its marks/);
  assert.match(refusalOf(() => plot(data(twice), point, x(col.a), y(col.b), color(col.g), color(col.h))),
    /show the other column with another channel/);
  assert.match(refusalOf(() => plot(data(twice), point, x(col.a), y(col.b), style({ size: 3 }), style({ size: 5 }))),
    /`point` already sets `size` in `style\(\)`/);
  assert.ok(render_svg(plot(data(twice), x(col.a), y(col.b), point, line, x(col.b))).includes("<svg"));
  assert.ok(render_svg(plot(data(twice), point, x(col.a), y(col.b), style({ size: 3 }), style({ color: "gray" }))).includes("<svg"));
});

// A plot has one title, one subtitle, one caption and one label for each axis, and
// a second one replaced the first in silence. Each is refused when written twice;
// one of each still draws. The same block runs in all four bindings.
test("a title, a subtitle, a caption or an axis label written twice is refused", () => {
  const words = { a: [1, 2, 3], b: [2, 3, 1] };
  const plain = (...rest) => plot(data(words), point, x(col.a), y(col.b), ...rest);
  assert.match(refusalOf(() => plain(title("A"), title("B"))),
    /this plot already has the title `A`, and a second `title\(\)` would replace it with `B`/);
  assert.match(refusalOf(() => plain(subtitle("A"), subtitle("B"))), /already has the subtitle `A`/);
  assert.match(refusalOf(() => plain(caption("A"), caption("B"))), /already has the caption `A`/);
  assert.match(refusalOf(() => plain(x_label("A"), x_label("B"))), /already has the x axis label `A`/);
  assert.match(refusalOf(() => plain(y_label("A"), y_label("B"))), /already has the y axis label `A`/);
  assert.ok(render_svg(plain(title("A"), subtitle("S"), caption("C"), x_label("X"), y_label("Y"))).includes("<svg"));
});

// A legend and a palette for each column (ruled 2026-12-12). Two columns on
// `color` draw two legends. A palette or a legend name written after a mark is
// that layer's column's; before the marks, or after a facet, it is the plot's. The
// same block runs in all four bindings.
test("each column on color draws its own legend, and takes the palette written after its mark", () => {
  const pc = { year: [2000, 2001, 2000, 2001], life: [60, 61, 70, 71],
    country: ["A", "A", "B", "B"], continent: ["Asia", "Asia", "Europe", "Europe"] };
  const two = plot(data(pc), x(col.year), y(col.life), point, color(col.continent), line, color(col.country));
  const svg = render_svg(two);
  for (const w of [">Continent</text>", ">Country</text>", ">Asia</text>", ">A</text>"]) {
    assert.ok(svg.includes(w), `two color columns should draw two legends, missing ${w}`);
  }
  const layered = plot(data(pc), x(col.year), y(col.life), point, color(col.continent),
    palette("okabe"), color_label("Region")).spec;
  assert.deepEqual(layered.layers[0].palette, { named: "okabe" });
  assert.deepEqual(layered.layers[0].legend_labels, { color: "Region" });
  assert.ok(layered.palette === undefined || layered.palette === null);
  assert.ok(!JSON.stringify(two.spec.layers).includes("palette"), "a plot with no palette sends no palette key");
  const before = plot(data(pc), palette("okabe"), x(col.year), y(col.life), point, color(col.continent)).spec;
  assert.deepEqual(before.palette, { named: "okabe" });
  assert.equal(before.layers[0].palette, undefined);
  const own = render_svg(plot(data(pc), x(col.year), y(col.life), point, color(col.continent),
    palette("okabe"), color_label("Region"),
    line, color(col.country), palette(["black", "gray"]), color_label("Nation")));
  for (const w of ['stroke="black"', 'stroke="gray"', ">Region</text>", ">Nation</text>"]) {
    assert.ok(own.includes(w), `each column should take its own palette and name, missing ${w}`);
  }
  assert.match(refusalOf(() => render_svg(plot(data(pc), x(col.year), y(col.life), point,
    color(col.continent), palette("okabe"), line, color(col.continent), palette("soft")))),
    /`continent` is colored on `point` and `line`, and a palette is written after each/);
  assert.match(refusalOf(() => render_svg(plot(data(pc), color_label("Place"), x(col.year), y(col.life),
    point, color(col.continent), line, color(col.country)))),
    /the plot draws a color legend for each of `continent` and `country`, so it names none of them/);
});

// A plot has one palette and one order, and a second of either replaced the first
// in silence; on a tile plot `order(col.col), order(col.row)` sorted only the rows.
// Two `theme()` calls still combine, but a setting written in both, or a second
// preset, is refused, on an arrangement too. The same block runs in all four
// bindings.
test("a second palette, a second order, and a theme setting written twice are refused", () => {
  const tiles = { row: ["r1", "r1", "r2", "r2"], col: ["cb", "ca", "cb", "ca"], v: [1, 2, 3, 4] };
  const grid = (...rest) => plot(data(tiles), zone, x(col.col), y(col.row), color(col.v), ...rest);
  assert.match(refusalOf(() => plot(data(tiles), palette("viridis"), palette("magma"), zone, x(col.col),
    y(col.row), color(col.v))),
    /this plot already has a palette, and a second `palette\(\)` would replace it/);
  assert.match(refusalOf(() => grid(palette("viridis"), palette("magma"))),
    /this `zone` already has a palette, and a second `palette\(\)` after it would replace it/);
  assert.match(refusalOf(() => grid(order(col.col), order(col.row))),
    /this plot is already ordered by `col`, and a second `order\(\)` would replace it with `row`/);
  assert.match(refusalOf(() => grid(order(col.col), order(col.row))),
    /sort the other axis by declaring the order of its column in the table/);
  assert.match(refusalOf(() => grid(theme({ height: 300 }), theme({ height: 200 }))),
    /this plot already sets `height` in `theme\(\)`/);
  assert.match(refusalOf(() => grid(theme("minimal"), theme("bw"))),
    /this plot already has the theme `minimal`, and a second preset would replace it with `bw`/);
  assert.match(refusalOf(() => beside(grid(), grid(), theme({ gap: 8 }), theme({ gap: 16 }))),
    /this arrangement already sets `gap` in `theme\(\)`/);
  assert.ok(render_svg(grid(theme("minimal"), theme({ height: 300 }))).includes("<svg"));
  assert.ok(render_svg(beside(grid(), grid(), theme({ gap: 8 }), theme({ height: 300 }))).includes("<svg"));
});

// A page shares an axis between plots that name the same column and read it the
// same way. Two plots reading `gdp` through different scales each keep their own
// scale and name their own axis. The same block runs in all four bindings.
test("a page reads one column two ways as two axes, and one way as one", () => {
  const wealth = { gdp: [1000, 2000, 5000, 20000, 40000], life: [50, 60, 65, 72, 80] };
  const two = render_svg(below(plot(data(wealth), layer(bar, bin), x(col.gdp)),
    plot(data(wealth), point, x(col.gdp, { scale: "log" }), y(col.life))));
  assert.equal(two.match(/>Gdp</g).length, 2, "`gdp` read two ways is two axes, each named");
  const one = render_svg(below(plot(data(wealth), layer(bar, bin), x(col.gdp, { scale: "log" })),
    plot(data(wealth), point, x(col.gdp, { scale: "log" }), y(col.life))));
  assert.equal(one.match(/>Gdp</g).length, 1, "`gdp` read the same way is one axis, named once");
});

// A cluster tree under a bare `space()` is drawn flat, as every plot with no third
// dimension is. The same block runs in all four bindings.
test("a tree under a bare space() is drawn flat", () => {
  const menu = { food: ["a", "a", "b", "b", "c", "c"], nutrient: ["p", "q", "p", "q", "p", "q"],
    amount: [1, 2, 1.5, 2.5, 5, 1] };
  const tree = (...extra) => render_svg(plot(data(menu),
    layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food), ...extra));
  assert.equal(tree(space()), tree());
});

// A border on `text` is a halo under its letters: the glyph's outline stroked
// beneath its fill, so a name written over a line reads clearly. It was refused
// until 2026-09-26 ("a `text` mark draws glyphs, not a filled shape").
test("a border on `text` is a halo under its letters", () => {
  const haloT = { x: [1, 2, 3], y: [1, 3, 2], name: ["a", "b", "c"] };
  const draw = (...extra) => render_svg(plot(data(haloT, { name: "halo_t" }), x(col.x), y(col.y),
    line, text, label(col.name), ...extra));
  assert.match(draw(style({ border_color: "white", border_size: 5 })),
    /fill="none" stroke="white" stroke-width="5"/, "a set border draws a halo");
  assert.doesNotMatch(draw(), /text-anchor="middle" fill="none" stroke="/, "a label with no border has no halo");
});

// `style({ background })` paints a filled box behind each label, every box before
// any letter. A border then outlines the box rather than drawing a halo, and the
// setting is `text`'s alone (ruled 2026-12-22).
test("`style({ background })` paints a box behind each label", () => {
  const boxT = { x: [1, 2, 3], y: [1, 3, 2], name: ["a", "b", "c"] };
  const boxed = (props) => render_svg(plot(data(boxT, { name: "box_t" }), x(col.x), y(col.y),
    line, text, label(col.name), style(props)));
  assert.equal(boxed({ background: "khaki" }).split('" fill="khaki"/>').length - 1, 3, "one box for each label");
  assert.match(boxed({ background: "khaki", border_color: "tomato", border_size: 2 }),
    /fill="khaki" stroke="tomato" stroke-width="2"\/>/, "a border outlines the box");
  refuses(() => render_svg(plot(data(boxT, { name: "box_t" }), x(col.x), y(col.y), point,
    style({ background: "white" }))), /a `point` has no label/);
  refuses(() => boxed({ background: "whte" }), /is not a color/);
  refuses(() => style({ background: true }), /`style\(\{ background: "white" \}\)`/);
});

// One density layer is smoothed by one bandwidth: the mean of the bandwidths its
// groups would each choose alone. So two groups of one shape draw one violin,
// whatever their row counts. Until 2026-09-26 each group took its own, and a
// group with every row written twice was drawn sharper than its twin.
test("a density layer smooths every group by one bandwidth", () => {
  const v = [1, 2, 2.5, 4, 4.2, 5, 7, 7.5, 9, 12];
  const sameShape = { g: [...Array(10).fill("once"), ...Array(20).fill("twice")], v: [...v, ...v, ...v] };
  const svg = render_svg(plot(data(sameShape, { name: "same_shape" }),
    layer(ribbon, density({ compare: "shape" })), x(col.g), y(col.v)));
  const heights = [...svg.matchAll(/<polygon points="([^"]*)"/g)]
    .map((m) => m[1].split(" ").map((p) => p.split(",")[1]));
  assert.equal(heights.length, 2, "one violin per group");
  assert.deepEqual(heights[0], heights[1], "two groups of one shape draw one violin, whatever their row counts");
});

// `point * dodge` is the beeswarm: each point in a category moves across its slot
// only as far as it must to clear the others, and never along the measure axis.
// Six rows at one value must land at six places. It was refused toward `jitter`
// until 2026-09-26.
test("point * dodge sets tied points apart across the slot only", () => {
  const tied = { g: Array(6).fill("a"), v: Array(6).fill(1) };
  const svg = render_svg(plot(data(tied, { name: "tied" }), layer(point, dodge), x(col.g), y(col.v)));
  const dots = [...svg.matchAll(/<circle cx="([0-9.]+)" cy="([0-9.]+)"/g)];
  assert.equal(dots.length, 6, "six points");
  assert.equal(new Set(dots.map((m) => m[1])).size, 6, "six tied points at six places");
  assert.equal(new Set(dots.map((m) => m[2])).size, 1, "no point moves along the measure axis");
});

// A network draws its separate parts at one scale: a pair's one edge is about as
// long as the edges of a large ring beside it. Until 2026-09-26 each part was
// stretched to fill a cell sized by its node count, which drew a pair as a long
// stroke beside short ring edges.
test("a network draws its separate parts at one scale", () => {
  const ring = Array.from({ length: 24 }, (_, i) => `r${String(i).padStart(2, "0")}`);
  const parts = { a: [...ring, "a0", "a1", "a2", "a3"], b: [...ring.slice(1), ring[0], "b0", "b1", "b2", "b3"] };
  const svg = render_svg(plot(data(parts, { name: "parts" }), layer(edge, layout(col.a, col.b)), network()));
  const len = [...svg.matchAll(/<line x1="([0-9.]+)" y1="([0-9.]+)" x2="([0-9.]+)" y2="([0-9.]+)"/g)]
    .map((m) => Math.hypot(m[3] - m[1], m[4] - m[2]));
  assert.equal(len.length, 28, "24 ring edges and 4 pairs");
  const mean = len.slice(0, 24).reduce((s, v) => s + v, 0) / 24;
  for (const l of len.slice(24)) {
    assert.ok(l / mean > 0.5 && l / mean < 2, `a pair's edge is drawn ${(l / mean).toFixed(2)} times the ring's`);
  }
});

// A played column's frames are held in proportion to the gap to the next value:
// 2002 stands for 18 years before 2020 and is held four times the usual 0.8s,
// the longest a frame is held. Until 2026-09-26 every frame held 0.8s.
test("a played column's frames are held in proportion to its gaps", () => {
  const uneven = { a: [1, 2, 3, 4], b: [4, 3, 2, 1], t: [2000, 2001, 2002, 2020] };
  const svg = render_svg(plot(data(uneven, { name: "uneven" }), point, x(col.a), y(col.b), play(col.t)));
  const begins = [...new Set([...svg.matchAll(/begin="([0-9.]+)s"/g)].map((m) => Number(m[1])))].sort((p, q) => p - q);
  assert.deepEqual(begins, [0, 0.8, 1.6, 4.8]);
});

// Category names that do not fit side by side are turned to read upward, and when
// even turned they are too close, one in every few is drawn and the engine says
// how many. Until 2026-09-26 forty names printed over each other, and so did
// three hundred.
test("crowded category names turn, then thin, and say so", () => {
  const crowd = (n) => ({
    g: Array.from({ length: n }, (_, i) => `name ${String(i + 1).padStart(3, "0")}`),
    v: Array.from({ length: n }, (_, i) => i + 1),
  });
  const draw = (n) => {
    const write = process.stderr.write;
    let said = "";
    process.stderr.write = (chunk) => { said += chunk; return true; };
    try {
      const svg = render_svg(plot(data(crowd(n), { name: "crowd" }), bar, x(col.g), y(col.v)));
      return { svg, said };
    } finally {
      process.stderr.write = write;
    }
  };
  const forty = draw(40);
  assert.equal(forty.svg.split("rotate(-90.00 ").length - 1, 40, "forty names, every one turned");
  assert.equal(forty.said, "", "turning names that fit is silent");
  const many = draw(300);
  const drawn = [...many.svg.matchAll(/>name [0-9]{3}<\/text>/g)].length;
  assert.ok(drawn < 300, "three hundred names are thinned");
  assert.ok(many.said.includes(`(${drawn} of 300)`), many.said);
});

// A GOG_CLI_PATH that names no file is refused, naming the path and how to unset
// it, rather than passed over for another engine in silence. A folder is not the
// engine either. The same block runs in all four bindings.
test("a GOG_CLI_PATH that names no file is refused, not passed over", () => {
  const old = process.env.GOG_CLI_PATH;
  try {
    for (const [p, want] of [["/no/such/gog-cli", "and no file is there"],
                             [os.tmpdir(), "which is a folder, not the engine itself"]]) {
      process.env.GOG_CLI_PATH = p;
      // `startsWith`: the sentence reaches the author as it is, not wrapped in
      // "could not run the engine", which the other three never say.
      assert.throws(() => render_svg(plot(data({ a: [1, 2] }, { name: "t" }), point, x(col.a), y(col.a))),
        (e) => e.message.startsWith(`gog: \`GOG_CLI_PATH\` is set to \`${p}\`, ${want}`)
          && e.message.includes("delete process.env.GOG_CLI_PATH"));
    }
  } finally {
    if (old === undefined) delete process.env.GOG_CLI_PATH; else process.env.GOG_CLI_PATH = old;
  }
});

// A treemap's names are drawn smaller when they do not fit their regions, the
// rule a sunburst's names follow, so nothing is said about them. The one name
// left out is a share too small to have a region at all, and the report counts
// it in the right number. The same block runs in all four bindings.
test("a treemap's names shrink to fit, and a share with no region is counted", () => {
  const saidBy = (p) => {
    const write = process.stderr.write;
    let said = "";
    let svg = "";
    process.stderr.write = (chunk) => { said += chunk; return true; };
    try { svg = render_svg(p); } finally { process.stderr.write = write; }
    return { said, svg };
  };
  const one = { g: ["roomy", "cramped"], v: [240, 1] };
  const tiny = { g: ["big", "mid", "gone"], v: [1e9, 5e8, 1] };
  const once = saidBy(plot(data(one), bar, y(col.v), color(col.g), text, label(col.g), nest()));
  assert.equal(once.said, "", once.said);
  assert.match(once.svg, /font-size="[0-9.]+"[^>]*>cramped<\/text>/);
  const lost = saidBy(plot(data(tiny), bar, y(col.v), color(col.g), text, label(col.g), nest()));
  assert.ok(lost.said.includes("2 of 3 labels are drawn — one share is too small to have a region at all"), lost.said);
});

// An axis holds one kind of value: two tables that give one position column two
// kinds are refused, and the message names each table. Each drew its numbers as
// categories' places, off the plot, with nothing said. The same block runs in
// all four bindings.
test("an axis holds one kind of value, whichever table a layer reads", () => {
  const cats = { g: ["a", "b", "c"], v: [1, 2, 3] };
  const nums = { g: [10], v: [2], t: ["ten"] };
  const pts = { g: [1, 2, 3], v: [1, 2, 3] };
  const lab = { g: ["b"], v: [2], t: ["bee"] };
  assert.match(refusalOf(() => render_svg(plot(data(cats, { name: "cats" }), bar, x(col.g), y(col.v),
    data(nums, { name: "nums" }), text, label(col.t)))),
    /`g` holds text in `cats` \(read by `bar`\), and `g` holds numbers in `nums` \(read by `text`\)/);
  assert.match(refusalOf(() => render_svg(plot(data(pts, { name: "pts" }), point, x(col.g), y(col.v),
    data(lab, { name: "lab" }), text, label(col.t)))), /the `x` axis is read two ways/);
  assert.ok(render_svg(plot(data(cats, { name: "cats" }), bar, x(col.g), y(col.v),
    data(lab, { name: "lab" }), text, label(col.t))).includes(">bee</text>"));
});

// A map is not brushed: it projects longitude and latitude before it draws, so a
// range in degrees is no rectangle on the page, and a selection counted one set
// of rows while it dimmed another. The refusal points at a flat plot of the same
// columns, which draws. The same block runs in all four bindings.
test("a map is not brushed, and the flat plot it points to draws", () => {
  const places = { lon: [-10, 0, 20], lat: [40, 50, 60] };
  assert.match(refusalOf(() => render_svg(plot(data(places), point, x(col.lon), y(col.lat), map(),
    brush(col.lon, { at: [-5, 25] })))), /`brush` cannot select on a `map\(\)`/);
  assert.match(refusalOf(() => render_svg(plot(data(places), point, x(col.lon), y(col.lat), map(),
    brush))), /`point \+ x\(lon\) \+ y\(lat\) \+ brush\(lon\)`/);
  assert.ok(render_svg(plot(data(places), point, x(col.lon), y(col.lat),
    brush(col.lon, { at: [-5, 25] }))).includes("<circle"));
});

// A brush with no bound selects only what a reader drags, and on a polar plot, in
// the cube and on a globe a drag cannot select, so it is refused there. A bound
// written in the sentence draws in all three.
test("a brush no drag can move names its bound", () => {
  const pts = { gdp: [1, 2, 3], life: [50, 60, 70], pop: [5, 6, 7] };
  assert.match(refusalOf(() => render_svg(plot(data(pts), point, x(col.gdp), y(col.life), polar(),
    brush))), /On a polar plot a drag never selects/);
  assert.match(refusalOf(() => render_svg(plot(data(pts), point, x(col.gdp), y(col.life),
    z(col.pop), brush(col.gdp)))), /`brush\(gdp, at = \.\.\.\)`/);
  render_svg(plot(data(pts), point, x(col.gdp), y(col.life), polar(), brush(col.gdp, { at: [1, 2] })));
  render_svg(plot(data(pts), point, x(col.gdp), y(col.life), z(col.pop), brush(col.gdp, { at: [1, 2] })));
});

// A cube beside a brushed plot of the same table joins its selection with a bare
// `brush`: the plot beside it selects, and the cube dims the rows it leaves out.
// Alone, the same cube is refused, and the refusal names this way out.
test("a cube beside a brushed plot joins its selection", () => {
  const pts = { gdp: [1, 2, 3], life: [50, 60, 70], pop: [5, 6, 7] };
  const flat = plot(data(pts, "pts"), point, x(col.gdp), y(col.life), brush(col.gdp, { at: [1.5, 3] }));
  const cube = plot(data(pts, "pts"), point, x(col.gdp), y(col.life), z(col.pop), brush);
  const cubeCell = render_svg(beside(flat, cube)).split("<svg ").pop();
  assert.equal(cubeCell.split('<g opacity="0.150">\n    <circle').length - 1, 1);
  assert.match(refusalOf(() => render_svg(cube)), /beside a plot of the same table/);
  // A flat plot is asked the same question: `pop` is on no axis, so no drag sets
  // it. Alone it is refused; beside the plot that selects, it shows the selection.
  const unshown = plot(data(pts, "pts"), point, x(col.gdp), y(col.life), brush(col.pop));
  assert.match(refusalOf(() => render_svg(unshown)), /No axis of this plot shows `pop`/);
  assert.ok(render_svg(beside(flat, unshown)).startsWith("<svg"));
});

// Crowded numbers thin as names do: five narrow panels printed 0K to 50K through
// each other, and now keep every other number, the ones a coarser step would
// choose, with nothing said. A `tick_count` the caller wrote that is thinned is
// said out loud. The same block runs in all four bindings.
test("crowded numbers thin, and a written tick_count says so", () => {
  const labels = (svg) => [...svg.matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  const crowd = { gdp: [300, 12000, 25000, 49000, 900, 30000],
    life: [45, 60, 70, 80, 50, 75], g: ["a", "b", "c", "d", "e", "a"] };
  const lab = labels(render_svg(plot(data(crowd), point, x(col.gdp), y(col.life), across(col.g))));
  assert.ok(["20K", "40K"].every((l) => lab.includes(l)) && !lab.includes("10K") && !lab.includes("30K"),
    lab.join(" "));
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data(crowd), point, x(col.gdp, { tick_count: 12 }), y(col.life), across(col.g)));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(said.includes("tick_count = 12") && said.includes("so 3 of them are drawn"), said);
});

// A negative weight has no share and no thickness, so `partition` and `flow`
// refuse it as `nest()` does. Both clamped it to 0 and drew parts that no longer
// summed to the table, with nothing said. The same block runs in all four
// bindings.
test("a negative weight is refused by a partition and a flow", () => {
  const neg = { a: ["p", "p", "q"], b: ["u", "v", "u"], w: [3, -2, 4] };
  assert.match(refusalOf(() => render_svg(plot(data(neg), layer(zone, partition(col.a, col.b)),
    x(col.w)))), /`x\(w\)` weighs each branch/);
  assert.match(refusalOf(() => render_svg(plot(data(neg), layer(ribbon, flow(col.a, col.b)),
    y(col.w)))), /`y\(w\)` weighs each path/);
});

// A partition is weighed by one position, either one: `y(people)` turns it, as a
// bar turns, and names the first level down the left. Two weights are refused, and
// a turned partition in polar() is valid grammar gog does not draw. The same block
// runs in all four bindings.
test("a partition weighed on y turns; two weights and polar refused", () => {
  const trips = { city: ["A", "A", "B"], mode: ["car", "bus", "car"], people: [3, 2, 4] };
  const lab = [...render_svg(plot(data(trips), layer(zone, partition(col.city, col.mode, { cross: true })),
    y(col.people))).matchAll(/>([^<>]*)<\/text>/g)].map((m) => m[1]);
  for (const t of ["A", "B", "City", "Mode"]) assert.ok(lab.includes(t), `${t}: ${lab}`);
  assert.match(refusalOf(() => render_svg(plot(data(trips), layer(zone, partition(col.city, col.mode)),
    x(col.people), y(col.people)))), /both weigh this partition/);
  assert.match(refusalOf(() => render_svg(plot(data(trips), layer(zone, partition(col.city, col.mode)),
    y(col.people), polar()))), /weigh it on `x`: `x\(people\)`/);
});

// A shared axis lines up across a page, so two plots sharing it are split into
// panels the same way along it: a histogram over a faceted scatter spanned every
// panel and lined up with none. Both split the same way still draw. The same
// block runs in all four bindings.
test("a shared axis is split into panels the same way on a page", () => {
  const g = { gdp: [1, 2, 3, 4, 5, 6], life: [50, 55, 60, 65, 70, 75],
    continent: ["A", "A", "B", "B", "C", "C"] };
  assert.match(refusalOf(() => render_svg(below(plot(data(g), layer(bar, bin), x(col.gdp)),
    plot(data(g), point, x(col.gdp), y(col.life), across(col.continent))))),
    /split into panels differently/);
  assert.ok(render_svg(below(plot(data(g), layer(bar, bin), x(col.gdp), across(col.continent)),
    plot(data(g), point, x(col.gdp), y(col.life), across(col.continent)))).includes("<circle"));
});

// `bounds` draws its axis from its own two columns, so a category named on it
// was never read and one band combed through every group; refused, with the
// splits that draw a band per group. The same block runs in all four bindings.
test("a category on the axis bounds draws is refused", () => {
  const rid = { at: [1, 2, 1, 2], zero: [0, 0, 0, 0], height: [1, 3, 2, 1], g: ["a", "a", "b", "b"] };
  assert.match(refusalOf(() => render_svg(plot(data(rid), layer(ribbon, bounds(col.zero, col.height)),
    x(col.at), y(col.g)))), /`ribbon \* bounds` draws its band/);
});

// `area` and `step` join their rows in x order, as `line` does, and the rows
// that share one `x` are all joined there, in table order, before the stroke
// moves on; that is now said, and only when it happens.
// The same block runs in all four bindings.
test("an area through rows at one x says it zigzags", () => {
  const zig = { c: ["a", "a", "a", "b", "b"], v: [1, 3, 2, 4, 1] };
  const saidBy = (p) => {
    const write = process.stderr.write;
    let said = "";
    process.stderr.write = (chunk) => { said += chunk; return true; };
    try { render_svg(p); } finally { process.stderr.write = write; }
    return said;
  };
  assert.ok(saidBy(plot(data(zig), area, x(col.c), y(col.v))).includes("before it moves to the next value"));
  assert.ok(!saidBy(plot(data(zig), layer(area, mean), x(col.c), y(col.v))).includes("before it moves to the next value"));
  // `line` asks the same question, and one long series is not a zigzag.
  assert.ok(saidBy(plot(data(zig), line, x(col.c), y(col.v))).includes("before it moves to the next value"));
  const one = { day: [...Array(40).keys()], v: [...Array(40).keys()].map((i) => i % 7) };
  assert.equal(saidBy(plot(data(one), line, x(col.day), y(col.v))), "");
  // A split narrows the question rather than ending it: two flowers of one
  // species share each measurement, so `color(species)` alone still zigzags.
  const long = {
    m: ["a", "b", "a", "b", "a", "b", "a", "b"], cm: [1, 2, 1.5, 2.5, 3, 1, 3.5, 1.5],
    species: ["s", "s", "s", "s", "v", "v", "v", "v"],
    flower: ["f1", "f1", "f2", "f2", "f3", "f3", "f4", "f4"],
  };
  assert.ok(saidBy(plot(data(long), line, x(col.m), y(col.cm), color(col.species)))
    .includes("within each series `color(species)` makes"));
  assert.ok(!saidBy(plot(data(long), line, x(col.m), y(col.cm), color(col.species),
    group(col.flower))).includes("before it moves to the next value"));
  // A rank stored as text turns a line, joined rank by rank; with one row per
  // year in each series, the note offers `path`, which keeps the table's order.
  const ranks = {
    year: [1, 2, 3, 1, 2, 3], rank: ["1st", "2nd", "1st", "2nd", "1st", "2nd"],
    country: ["a", "a", "a", "b", "b", "b"],
  };
  const bump = saidBy(plot(data(ranks), line, x(col.year), y(col.rank), color(col.country)));
  assert.ok(bump.includes("in the order the table holds them, use `path`"));
  // Turned, the rows at one rank run straight along it, so the note claims no zigzag.
  assert.ok(!bump.includes("zigzag"), bump);
});

// A summarized point reads its orientation as a bar does: with the category on
// `y` it summarizes along `x`, one dot per category, where it drew every row.
// The same block runs in all four bindings.
test("a summarized point lies on its side as a bar does", () => {
  const side = { life: [40, 50, 60, 45, 55, 65], year: ["a", "a", "a", "b", "b", "b"] };
  const svg = render_svg(plot(data(side), layer(point, median), x(col.life), y(col.year)));
  assert.equal((svg.match(/<circle/g) || []).length, 2);
});

// A flow's bands are fills, so `pattern` hatches them; the legend drew the hatch
// while every band stayed solid. The same block runs in all four bindings.
test("a flow band draws the pattern its legend shows", () => {
  const fl = { a: ["p", "p", "q", "q"], b: ["u", "v", "u", "v"], n: [3, 2, 4, 1] };
  const svg = render_svg(plot(data(fl), layer(ribbon, flow(col.a, col.b)), y(col.n), pattern(col.a)));
  assert.match(svg, /<path d="M [^"]*" fill="url\(#/);
});

// A flow that leaves a category's rows out for a missing stage draws no band for
// it, so the legend keys it no more. The same block runs in all four bindings.
test("a legend keys only the categories the plot colored", () => {
  const gone = { a: ["p", "p", "q", "gone"], b: ["u", "v", "u", null], n: [3, 2, 4, 5] };
  const write = process.stderr.write;
  process.stderr.write = () => true;
  let svg;
  try {
    svg = render_svg(plot(data(gone), layer(ribbon, flow(col.a, col.b)), y(col.n), color(col.a)));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(!svg.includes(">gone</text>") && svg.includes(">q</text>"));
});

// Under `repel` an empty label names nothing: no text and no leader line, where
// it drew a leader to nothing. The same block runs in all four bindings.
test("an empty label under repel draws no text and no leader", () => {
  const emp = { x: [...Array(12).keys()].map((i) => i % 4),
    y: [...Array(12).keys()].map((i) => Math.floor(i / 4) * 0.2),
    lab: ["named", ...Array(11).fill("")] };
  const svg = render_svg(plot(data(emp), point, x(col.x), y(col.y), layer(text, repel), label(col.lab)));
  assert.ok((svg.match(/stroke-width="0.7"/g) || []).length <= 1 && !svg.includes("></text>"));
});

// A pattern key over a different `color` column takes neutral ink, not the color
// map's first hue, which read as an association with that category. The same
// block runs in all four bindings.
test("a pattern key beside another color column takes neutral ink", () => {
  const pk = { c: ["a", "a", "b", "b"], sex: ["m", "f", "m", "f"], kept: ["yes", "no", "no", "yes"],
    n: [3, 2, 4, 1] };
  const svg = render_svg(plot(data(pk), layer(bar, sum, dodge), x(col.c), y(col.n), color(col.sex),
    pattern(col.kept)));
  assert.ok(svg.split("Kept")[1].includes("#3c3c46"));
});

// A facet panel draws its share of a layer on the whole layer's size scale, the
// one the legend decodes, so the low panel's largest dot is not drawn at the
// largest size. The same block runs in all four bindings.
test("a facet panel reads the whole layer's size scale", () => {
  const sh = { x: [1, 2, 3, 1, 2, 3], y: [1, 2, 3, 2, 3, 4], n: [1, 2, 3, 10, 20, 30],
    g: ["low", "low", "low", "high", "high", "high"] };
  const radii = (svg) => [...svg.matchAll(/<circle[^>]* r="([^"]*)"/g)].map((m) => m[1]).sort();
  const whole = radii(render_svg(plot(data(sh), point, x(col.x), y(col.y), size(col.n))));
  const faceted = radii(render_svg(plot(data(sh), point, x(col.x), y(col.y), size(col.n),
    across(col.g))));
  assert.equal(whole.length, 9);
  assert.deepEqual(faceted, whole);
});

// A dot under a summary is sized by its group's mean, so the size key decodes the
// means rather than the raw column. The same block runs in all four bindings.
test("a size key under a summary reads the summaries", () => {
  const svg = render_svg(plot(data({ g: ["a", "a", "b", "b"], v: [10, 30, 50, 70] }),
    layer(point, mean), x(col.g), y(col.v), size(col.v)));
  // The key's top row and the axis's top tick both read 60; the raw column's ends,
  // 10 and 70, appear nowhere.
  assert.equal(svg.split(">60</text>").length - 1, 2);
  assert.ok(!svg.includes(">10</text>") && !svg.includes(">70</text>"));
});

// A legend that would leave its panel narrower than itself is left out and said,
// where the panel of a thin plot went to a negative width in silence. The same
// block runs in all four bindings.
test("a legend too wide for its plot is left out and said", () => {
  const lw = { x: [1, 2, 3, 4], y: [1, 2, 3, 4], g: ["a long category", "another long one", "a", "b"] };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let svg;
  try {
    svg = render_svg(beside(plot(data(lw), point, x(col.x), y(col.y)),
      plot(data(lw), point, x(col.x), y(col.y), color(col.g), theme({ width: 150 }))));
  } finally { process.stderr.write = write; }
  assert.ok(said.includes("`G` legend needs"), said);
  assert.ok(!svg.includes(">G</text>"));
});

// A legend left out for height gives its width back: the panel takes the whole
// width, as the plot with no key does, and the note names the channel to turn
// off. Only a plot in an arrangement hears about the arrangement. The same block
// runs in all four bindings.
test("a legend left out for height gives its width back", () => {
  const n = Array.from({ length: 150 }, (_, i) => i + 1);
  const lt = { x: n, y: n.map((i) => i % 7), g: n.map((i) => `place number ${i}`) };
  const clip = (svg) => svg.match(/<clipPath[^>]*><rect([^>]*)>/)[1];
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let keyed;
  try {
    keyed = render_svg(plot(data(lt), point, x(col.x), y(col.y), color(col.g)));
  } finally { process.stderr.write = write; }
  const plain = render_svg(plot(data(lt), point, x(col.x), y(col.y)));
  assert.equal(clip(keyed), clip(plain));
  assert.ok(said.includes("Set `legend` to false in `color(g)`"), said);
  assert.ok(!said.includes("arrangement"), said);
  assert.ok(!keyed.includes(">G</text>"));
});

// A y name goes where its panel went: in `(a | b) / c` with `c` sharing a column
// with `b`, the page moves `c`'s panel to run under `b`, and its name stayed at the
// cell's edge, 450px away. The same block runs in all four bindings.
test("a y name follows a panel a shared column moved", () => {
  const yn = { speed: [4, 7, 8, 12, 15, 18, 20, 24], dist: [2, 4, 16, 24, 36, 56, 64, 120] };
  const svg = render_svg(below(
    beside(plot(data(yn), point, x(col.dist), y(col.speed)),
      plot(data(yn), point, x(col.speed), y(col.dist))),
    plot(data(yn), layer(bar, bin), x(col.speed))));
  const at = svg.match(/rotate\(-90 ([0-9.]+) [^)]*\)[^>]*>Count<\/text>/);
  assert.ok(at && Number(at[1]) > 300, String(at && at[1]));
});

// Two folded facets stacked on a shared column keep their own width: each was
// squeezed into one column's width, the rest of its cell empty. The same block
// runs in all four bindings.
test("a folded facet sharing a column keeps its width", () => {
  const fw = { speed: [4, 7, 8, 12, 15, 18], dist: [2, 4, 16, 24, 36, 56], g: ["a", "b", "c", "a", "b", "c"] };
  const svg = render_svg(below(
    plot(data(fw), point, x(col.speed), y(col.dist), across(col.g, { wrap: 2 })),
    plot(data(fw), point, x(col.speed), y(col.speed), across(col.g, { wrap: 2 }))));
  const reach = svg.split("<svg ").slice(2).map((cell) => Math.max(...[...cell.matchAll(
    /<clipPath id="[^"]*"><rect x="([^"]*)" y="[^"]*" width="([^"]*)"/g)].map((m) => Number(m[1]) + Number(m[2]))));
  assert.equal(reach.length, 2);
  assert.ok(reach.every((r) => r > 600), String(reach));
});

// A `data()` at the end of a plot has no mark after it to read its table, so it
// is refused, where the plot drew as though it had never been written. The same
// block runs in all four bindings.
test("a trailing data() is refused", () => {
  const actuals = { year: [2019, 2020, 2021], sales: [1, 2, 3] };
  const forecast = { year: [2024, 2025], sales: [6, 7] };
  assert.throws(
    () => plot(data(actuals), x(col.year), y(col.sales), line, point,
      data(forecast, { name: "forecast" })),
    /`data\(forecast\)` ends the plot/
  );
  assert.throws(
    () => plot(data(actuals), x(col.year), y(col.sales), line, point, data(forecast)),
    /the last `data\(\)` ends the plot/
  );
});

// A plot-wide channel that every mark overrides reaches nothing, so it is refused,
// where it drew as though it had never been written. The same block runs in all
// four bindings.
test("a plot-wide channel every mark overrides is refused", () => {
  const ov = { gdp: [1, 2, 3], life: [4, 5, 6], pop: [7, 8, 9] };
  assert.throws(
    () => render_svg(plot(data(ov), x(col.gdp), y(col.life), size(col.pop), point, size(col.life))),
    /`point` maps `size\(life\)`.*reaches none of them/s
  );
});

// A `nest()` plot has no axes, so the settings that describe one are refused,
// where each was accepted and drew the same bytes as the sentence without it. The
// same block runs in all four bindings.
test("a nest refuses the settings of an axis", () => {
  const nt = { g: ["a", "b", "c"], v: [3, 2, 1] };
  assert.throws(() => render_svg(plot(data(nt), layer(bar, sum), y(col.v), color(col.g), nest(),
    theme({ grid: "both" }))), /`theme\(grid = \)`/);
  assert.throws(() => render_svg(plot(data(nt), layer(bar, sum), y(col.v, { tick_count: 3 }),
    color(col.g), nest())), /`y\(v, tick_count = 3\)`/);
  assert.throws(() => render_svg(plot(data(nt), layer(bar, sum), y(col.v, { limits: [0, 10] }),
    color(col.g), nest())), /under `bar \* sum`/);
});

// `order()` needs a column: `order({ desc: true })` alone was refused without
// saying what a column is for. The refusal names the spelling that runs a category
// axis backward. The same block runs in all four bindings.
test("order() with no column is refused by name", () => {
  assert.throws(() => order({ desc: true }),
    /`order\(\{ desc: true \}\)` names no column.*col\.<category>/s);
  assert.throws(() => order(), /`order\(\)` names no column/);
});

// A channel needs a column too: `y({ limits: [0, 60] })` was refused as "Got
// undefined", while R's sent an empty name the engine drew. Refused toward the
// column the setting belongs beside. The same block runs in all four bindings.
// A density's tails reach three bandwidths past its rows, and composed over a
// scatter they stretched the scatter's shared axis below zero. Four bindings, one
// block.
test("a marginal density keeps the scatter's own extent", () => {
  const cars = {
    speed: [4, 7, 8, 12, 15, 18, 20, 24],
    dist: [2, 4, 16, 24, 36, 56, 64, 120],
  };
  const page = render_svg(below(
    plot(data(cars, { name: "cars" }), layer(line, density), x(col.speed)),
    plot(data(cars, { name: "cars" }), point, x(col.speed), y(col.dist)),
  ));
  assert.ok(page.includes(">25</text>") && !page.includes(">30</text>"), "the axis was stretched");
  assert.ok(!page.includes(">-") && !page.includes(">\u2212"), "the axis was stretched below zero");
  assert.ok(page.includes('-rows"><rect'), "the curve should be drawn over its rows alone");
});

// A meridian `rule` on an Equal Earth map is drawn through the projection, so it
// bends toward the poles as the meridian does; it was a straight vertical line.
// Mercator keeps it straight. Four bindings, one block.
test("a meridian rule follows the meridian on an Equal Earth map", () => {
  const places = { lon: [0, 150, -150, 0, 0], lat: [0, 0, 0, 60, -60] };
  const drawn = (preserve) => render_svg(plot(
    data(places, { name: "places" }), point, x(col.lon), y(col.lat),
    data({ lon: [90] }, { name: "mer" }), rule, style({ color: "firebrick" }),
    map({ preserve }),
  ));
  const curve = /<polyline points="[^"]*" fill="none" stroke="firebrick"/;
  assert.match(drawn("area"), curve);
  assert.doesNotMatch(drawn("angle"), curve);
});

// A layer that does not play is drawn once in a played cube, as on a flat plot:
// under the moments when written before every played layer. Four bindings, one
// block.
test("a still layer in a played cube is drawn once", () => {
  const dots = { x: [1, 2, 3, 4], y: [1, 3, 2, 4], z: [2, 1, 4, 3], year: [1957, 1957, 1962, 1962] };
  const cube = render_svg(plot(
    data(dots, { name: "dots" }), x(col.x), y(col.y), z(col.z), space(),
    point, style({ color: "firebrick" }), point, play(col.year),
  ));
  assert.equal(cube.split('fill="firebrick"').length - 1, 4);
});

// `text` maps `size` (8 to 24 px) and `opacity` as `point` does, and stands in the
// cube; the line that parts a group-only pile is the panel's own color. Four
// bindings, one block.
test("text maps size and opacity and stands in the cube; a pile's line is the panel's color", () => {
  const m = { g: [1, 2, 3], s: [3, 1, 2], b: [10, 20, 30], who: ["a", "b", "c"] };
  const sized = render_svg(plot(data(m, { name: "m" }), text, x(col.g), y(col.s), label(col.who),
    size(col.b)));
  assert.match(sized, /font-size="24.0" fill="[^"]*" fill-opacity="1.000">c<\/text>/);
  assert.match(sized, /font-size="8.0" fill="[^"]*" fill-opacity="1.000">a<\/text>/);
  const faded = render_svg(plot(data(m, { name: "m" }), text, x(col.g), y(col.s), label(col.who),
    opacity(col.b)));
  assert.ok(faded.includes('fill-opacity="0.950">c</text>'));
  const cube = render_svg(plot(data(m, { name: "m" }), point, text, x(col.g), y(col.s), z(col.b),
    label(col.who), space()));
  assert.ok(cube.includes(">b</text>"), "text should stand in the cube");
  const q = { q: ["Q1", "Q1", "Q2", "Q2"], k: ["r", "o", "r", "o"], v: [4, 3, 5, 6] };
  const pile = render_svg(plot(data(q, { name: "q" }), layer(bar, stack), x(col.q), y(col.v),
    group(col.k), theme({ background: "linen" })));
  assert.ok(pile.includes('stroke="linen"'));
});

// A stated end of the domain is the density's floor: `{ limits: [0, null] }` starts
// the curve at 0, corrected there, where without it the tail runs below 0. Four
// bindings, one block.
test("a stated floor starts the density at 0", () => {
  const d = { v: [0.5, 1, 1.5, 2, 3, 5, 8] };
  const start = (svg) => {
    const zero = Number(svg.match(/<text x="([0-9.]+)"[^>]*>0<\/text>/)[1]);
    const first = Number(svg.match(/<polyline points="([0-9.]+),/)[1]);
    return first - zero;
  };
  const floored = render_svg(plot(data(d, { name: "d" }), layer(line, density),
    x(col.v, { limits: [0, null] })));
  const open = render_svg(plot(data(d, { name: "d" }), layer(line, density), x(col.v)));
  assert.ok(Math.abs(start(floored)) < 0.01);
  assert.ok(start(open) < -1);
});

test("a channel with no column is refused by name", () => {
  assert.throws(() => y({ limits: [0, 60] }),
    /`y\(\)` names no column.*`y\(col\.count, \{ limits: \[0, 60\] \}\)`.*leave `y\(\)` out/s);
  assert.throws(() => x({ scale: "log" }), /`x\(col\.life, \{ limits: \[0, 90\] \}\)`/);
  for (const [name, atom] of [["color", color], ["group", group], ["label", label]]) {
    assert.throws(() => atom(), new RegExp("`" + name + "\\(\\)` names no column"));
  }
});

// A `Date` is read on the local clock, always. A column of UTC midnights was read
// as calendar days, but a local time can be a UTC midnight too: in New York in
// winter every 19:00 is one, and a column of evening readings drew a day late,
// in silence. Run in that zone, so the test can fail wherever it runs.
test("a Date is read on the local clock, even when it falls on a UTC midnight", () => {
  const render = new URL("../src/render.js", import.meta.url).href;
  const script = `
    import { dateSeconds } from ${JSON.stringify(render)};
    const evening = [new Date(2024, 0, 1, 19), new Date(2024, 0, 2, 19)];
    const midnights = [new Date(2024, 0, 1), new Date("2024-01-02T00:00")];
    const utc = [new Date("2024-01-01")];
    console.log(JSON.stringify([dateSeconds(evening), dateSeconds(midnights), dateSeconds(utc)]));`;
  const run = spawnSync(process.execPath, ["--input-type=module", "-e", script],
    { env: { ...process.env, TZ: "America/New_York" }, encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  const [evening, midnights, utc] = JSON.parse(run.stdout);
  assert.equal(evening.days, false, "19:00 is a time of day, not a day");
  assert.equal(evening.seconds[0] % 86400, 19 * 3600, "read at 19:00, as the clock shows it");
  assert.equal(midnights.days, true, "a column of local midnights is a column of dates");
  assert.equal(utc.seconds[0], Date.UTC(2023, 11, 31, 19) / 1000,
    "a UTC midnight is the evening before in New York, as JavaScript shows it");
});

// Text stays text, as it does in the other three bindings: a column of
// `"2024-01-01"` strings is categories. Only a `Date` crosses as a date.
test("a column of date-shaped text stays text", () => {
  const wire = to_wire({ d: ["2024-01-01", "2024-03-04"], v: [1, 2] }, "t");
  assert.deepEqual(wire.strings.d, ["2024-01-01", "2024-03-04"]);
  assert.equal(wire.dates.d, undefined);
});

// `order()` ranks a category by the layer's statistic over all of its rows, never by
// one piece of a split. `a` totals 11 from a first piece of 1 and `b` totals 6 from a
// first piece of 5, so ranking by the first piece put `b` first.
test("order() ranks a split category by its whole statistic", () => {
  const pieces = { g: ["a", "a", "b", "b"], era: ["e1", "e2", "e1", "e2"], v: [1, 10, 5, 1] };
  const svg = render_svg(plot(data(pieces), layer(bar, sum), x(col.g), y(col.v),
    color(col.era), order(col.v, { desc: true })));
  const tickX = (name) => {
    const end = svg.indexOf(`>${name}</text>`);
    const start = svg.lastIndexOf('<text x="', end) + '<text x="'.length;
    return Number(svg.slice(start).split('"')[0]);
  };
  assert.ok(tickX("a") < tickX("b"), "ranked by one piece of the split");
});

// In a `nest()` every layer packs its own rows, so a summed layer beside a plain
// one lays out two sets of regions, and the names landed in other groups'
// regions. The same block runs in all four bindings.
test("a nest refuses layers that pack different rows", () => {
  const pk2 = { g: ["a", "a", "b", "c"], v: [3, 1, 2, 1] };
  assert.throws(
    () => render_svg(plot(data(pk2), layer(bar, sum), y(col.v), color(col.g), text, label(col.g), nest())),
    /`bar \* sum` packs one region per group/
  );
});

// A layout makes `degree`, so the table does not hold it, and nodes sized by it
// drew no key. The key reads the frame the nodes were drawn from. The same block
// runs in all four bindings.
test("a size on a layout's degree draws its key", () => {
  const hub = { a: ["Hub", "Hub", "Hub", "Hub"], b: ["p", "q", "r", "s"] };
  const svg = render_svg(plot(data(hub), layer(edge, layout(col.a, col.b)),
    layer(point, layout(col.a, col.b)), size(col.degree), network()));
  assert.ok(svg.includes(">Degree</text>"));
});

// A key takes the opacity its layer was set to: areas drawn at 1.0 were keyed at
// 0.82, paler than the bands they name. The same block runs in all four bindings.
test("a key takes its layer's set opacity", () => {
  const op = { x: [1, 2, 1, 2], y: [1, 2, 2, 3], g: ["a", "a", "b", "b"] };
  const svg = render_svg(plot(data(op), area, x(col.x), y(col.y), color(col.g), style({ opacity: 1 })));
  assert.ok(svg.split(">G</text>")[1].includes('fill-opacity="1.000"'));
});

// A histogram's axis reaches its bins' outer edges: at three bins the first bar
// started at x = -78 and the panel cut 40% of it away. The same block runs in all
// four bindings.
test("a histogram's end bars are drawn whole", () => {
  const hv = { v: [...Array(40).keys()].map((i) => (i % 17) * 1.3) };
  const svg = render_svg(plot(data(hv), layer(bar, bin(3)), x(col.v)));
  const bars = [...svg.matchAll(/<rect x="([-0-9.]+)" y="[-0-9.]+" width="([0-9.]+)" height="[0-9.]+" fill="#4e79a7"/g)];
  assert.equal(bars.length, 3);
  assert.ok(bars.every((m) => Number(m[1]) >= 0 && Number(m[1]) + Number(m[2]) <= 800));
});

// A flow's count axis is ticked over its whole range, as a partition's is: two
// stages labeled 500 / 1000 / 1500 and left out 0 and 2000. The same block runs in
// all four bindings.
test("a flow's count axis is ticked over its whole range", () => {
  const ft = { a: ["p", "p", "q", "q"], b: ["u", "v", "u", "v"], n: [900, 500, 300, 500] };
  const svg = render_svg(plot(data(ft), layer(ribbon, flow(col.a, col.b)), y(col.n)));
  assert.ok(svg.includes(">0</text>") && svg.includes(">2K</text>"));
});

// Only a flat plot offers its axes to a page, so two stacked map projections each
// label their own longitude, where the top one was read against the bottom one's.
// The same block runs in all four bindings.
test("only a flat plot offers its axes to a page", () => {
  const mp = { lon: [-150, -20, 60, 150], lat: [-40, 10, 30, 60] };
  const svg = render_svg(below(
    plot(data(mp), point, x(col.lon), y(col.lat), map({ preserve: "area" })),
    plot(data(mp), point, x(col.lon), y(col.lat), map())));
  assert.equal(svg.split(">0\u00b0</text>").length - 1, 4);
});

// A map's meridians are the curves its projection makes: Equal Earth bends them,
// and Mercator keeps them straight. They were drawn straight in both. The same
// block runs in all four bindings.
test("a map's meridians are the curves its projection makes", () => {
  const mt = { lon: [176, 180, 186, 178], lat: [-38, -20, -15, -30] };
  const curve = /<polyline points="[^"]*" fill="none"\/>/;
  assert.match(render_svg(plot(data(mt), point, x(col.lon), y(col.lat), map())), curve);
  assert.doesNotMatch(render_svg(plot(data(mt), point, x(col.lon), y(col.lat), map({ preserve: "angle" }))), curve);
});

// A globe's labels are clipped by the panel, not by the disk: a name beside a place
// near the limb lost its last letters. The same block runs in all four bindings.
test("a globe's labels are clipped by the panel, not the disk", () => {
  const gl = { lon: [-150, 10], lat: [61, 50], name: ["Anchorage", "Frankfurt"] };
  const svg = render_svg(plot(data(gl), point, x(col.lon), y(col.lat), text, label(col.name), globe()));
  // Frankfurt faces the default view; Anchorage is behind the sphere.
  assert.ok(svg.includes(">Frankfurt</text>"));
  const groups = [...svg.split(">Frankfurt</text>")[0].matchAll(/<g clip-path="url\(#[^)]*\)/g)];
  assert.ok(groups.length && groups[groups.length - 1][0].includes("-labels)"));
});

// A cube's floor names every category: a name that met its neighbor was dropped at
// once, as a number is, and "Americas" went missing. The same block runs in all four
// bindings.
test("a cube's floor names every category", () => {
  const conts = ["Asia", "Europe", "Africa", "Americas", "Oceania"];
  const cf = { life: [...Array(60).keys()].map((i) => 40 + (i % 43)), continent: [...Array(60).keys()].map((i) => conts[i % 5]) };
  const svg = render_svg(plot(data(cf), layer(bar, bin(12)), x(col.life), y(col.continent), space()));
  assert.deepEqual(conts.filter((k) => !svg.includes(`>${k}</text>`)), []);
});

// Zero is written 0 on an axis counted in thousands or millions: 0K and 0M read as
// a quantity where there is none. The same block runs in all four bindings.
test("zero is written 0 on a thousands axis", () => {
  const svg = render_svg(plot(data({ g: ["a", "b", "c"], v: [1200, 2500, 4100] }), bar, x(col.g), y(col.v)));
  assert.ok(svg.includes(">0</text>") && !svg.includes(">0K</text>"));
});

// An unmapped layer beside a color legend is neutral: in the palette's first hue it
// read as the legend's first category. A texture legend's swatches take the ink
// their marks take. The same block runs in all four bindings.
test("an unmapped layer beside a color legend is neutral", () => {
  const nt = { x: [1, 2, 3, 4], y: [1, 3, 2, 4], g: ["a", "b", "a", "b"] };
  const keyed = render_svg(plot(data(nt), x(col.x), y(col.y), point, color(col.g), line));
  assert.match(keyed, /<polyline [^>]*stroke="#3c3c46"/);
  const plain = render_svg(plot(data(nt), x(col.x), y(col.y), point, line));
  assert.match(plain, /<polyline [^>]*stroke="#4e79a7"/);
  const nb = { a: ["p", "q", "r"], b: [3, 5, 4], g: ["u", "v", "w"] };
  const hatched = render_svg(plot(data(nb), bar, x(col.a), y(col.b), pattern(col.g), style({ color: "firebrick" })));
  assert.ok(!hatched.includes("#4e79a7"));
});

// A polar step draws its closing jump: on a wrapped angle the last category is
// adjacent to the first, so the value changes at the first spoke as it does at
// every other. The same block runs in all four bindings.
test("a polar step draws its closing jump", () => {
  const svg = render_svg(plot(data({ g: ["a", "b", "c", "d"], v: [1, 4, 2, 3] }), step, x(col.g), y(col.v), polar()));
  assert.ok(svg.includes('Z" stroke='));
});

// A stated angle domain is the whole turn: the bins are cut on it and the axis is
// not widened past it, so 0 is at the top. The same block runs in all four bindings.
test("a stated angle domain is the whole turn", () => {
  const deg = [...Array(40).keys()].map((i) => 2.6 + i * 9.2);
  const svg = render_svg(plot(data({ deg }), layer(bar, bin), x(col.deg, { limits: [0, 360] }), polar()));
  assert.ok(svg.includes('text-anchor="middle">0</text>'));
});

// A written value outside a stated domain is left out: a count of 3 has no place
// on `y(count, limits = [0, 2])`, where it was drawn cut off at the top. The same
// block runs in all four bindings.
test("a written value outside a stated domain is left out", () => {
  const svg = render_svg(plot(data({ g: ["a", "a", "a", "b"] }), layer(bar, count), x(col.g), y(col.count, { limits: [0, 2] })));
  assert.equal((svg.match(/<rect[^>]*fill="#4e79a7"/g) || []).length, 1);
});

// A limit on `color`, `size` or `opacity` judges the value a transform computes, and
// never the rows behind it: a mean of 40 was drawn as a mean of 20, because a row of
// 100 was cut first. The same block runs in all four bindings.
test("a color limit judges the value a transform computes", () => {
  const rows = data({ g: ["a", "a", "a", "a", "b", "b"], h: Array(6).fill("k"), v: [10, 20, 30, 100, 50, 60] });
  const means = data({ g: ["a", "b"], h: ["k", "k"], v: [40, 55] });
  const cells = (table, mark, limits) => {
    const said = [];
    const write = process.stderr.write;
    process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
    try {
      const svg = render_svg(plot(table, mark, x(col.g), y(col.h), color(col.v, { limits })));
      return { drawn: svg.match(/<rect[^>]*crispEdges[^>]*>/g) || [], said: said.join("") };
    } finally {
      process.stderr.write = write;
    }
  };
  const all = cells(rows, layer(zone, mean), [0, 60]);
  assert.equal(all.drawn.length, 2);
  assert.equal(all.said, "");
  assert.deepEqual(all.drawn, cells(means, zone, [0, 60]).drawn);
  const some = cells(rows, layer(zone, mean), [45, 60]);
  assert.equal(some.drawn.length, 1);
  assert.match(some.said, /leaves out 1 of 2 computed values/);
  refuses(() => cells(rows, layer(zone, mean), [70, 90]), /leaves nothing to draw/);
});

// `outside: "end"` keeps a value past the limits, painted as the end it passed, and
// the legend marks that end. It needs limits, and a channel that measures. The same
// block runs in all four bindings.
test("a value past the limits takes the end it passed, and the legend says so", () => {
  const four = data({ a: [1, 2, 3, 4], v: [0, 10, 100, 200] });
  const drawn = (options) => render_svg(plot(four, point, x(col.a), y(col.a), color(col.v, options)));
  const svg = drawn({ limits: [10, 100], outside: "end" });
  const inks = [...svg.matchAll(/<circle[^>]*fill="(#[0-9a-f]{6})"/g)].map((m) => m[1]);
  assert.equal(inks.length, 4);
  assert.equal(inks[0], inks[1]);
  assert.equal(inks[2], inks[3]);
  assert.notEqual(inks[1], inks[2]);
  assert.ok(svg.includes(">≤ 10<") && svg.includes(">≥ 100<"));
  refuses(() => drawn({ outside: "end" }), /so no value is outside/);
  refuses(() => render_svg(plot(four, point, x(col.a, { limits: [1, 3], outside: "end" }), y(col.a))),
    /a value it does not have/);
  refuses(() => color(col.v, { limits: [1, 2], outside: "clip" }), /is "end" or "drop"/);
});

// `levels` and `at` cut a color, a size or an opacity into classes. A color's legend is a
// strip in steps with each cut's value where the color changes, and the other two draw
// each class beside its range of values. One column cut alike on two of them has one
// legend. The same block runs in all four bindings.
test("a scale in classes prints its cuts or its ranges, once for one column", () => {
  const t = data({ a: [1, 2, 3, 4, 5, 6], v: [3.3, 9.9, 10, 18, 31, 49.6],
    day: [0, 20, 40, 60, 80, 100].map((d) => new Date(2024, 0, 10 + d)) });
  const drawn = (...atoms) => render_svg(plot(t, point, x(col.a), y(col.a), ...atoms));
  const inks = (svg) => [...svg.matchAll(/<circle[^>]*fill="(#[0-9a-f]{6})"/g)].map((m) => m[1]);
  const key = (svg) => [...svg.matchAll(/>([^<>]+)<\/text>/g)].map((m) => m[1]);
  const round = drawn(color(col.v, { levels: 5 }));
  const ink = inks(round);
  assert.equal(new Set(ink).size, 4);
  assert.equal(ink[0], ink[1]);
  assert.notEqual(ink[1], ink[2]);
  assert.equal(ink[2], ink[3]);
  assert.deepEqual(key(round).slice(-6), ["50", "40", "30", "20", "10", "0"]);
  assert.ok(!round.includes("linearGradient"));
  assert.deepEqual(key(drawn(color(col.v, { at: [10, 30] }))).slice(-3), ["V", "30", "10"]);
  assert.equal(new Set(inks(drawn(color(col.v, { at: 10 })))).size, 2);
  assert.equal(key(drawn(color(col.day, { at: new Date(2024, 2, 1) }))).at(-1), "2024-03-01");
  const sized = drawn(size(col.v, { at: [10, 30] }));
  const r = [...sized.matchAll(/<circle[^>]* r="([0-9.]+)/g)].map((m) => m[1]);
  assert.ok(r[0] === r[1] && r[1] !== r[2] && r[2] === r[3] && r[3] !== r[4], r.join(" "));
  assert.deepEqual(r.slice(6), [r[0], r[2], r[4]]);
  const ranges = ["V", "&lt; 10", "10 to 30", "≥ 30"];
  assert.deepEqual(key(sized).slice(-4), ranges);
  assert.deepEqual(key(drawn(opacity(col.v, { levels: 5 }))).slice(-5),
    ["0 to 10", "10 to 20", "20 to 30", "30 to 40", "40 to 50"]);
  const one = drawn(color(col.v, { at: [10, 30] }), size(col.v, { at: [10, 30] }));
  const paint = inks(one);
  assert.deepEqual(key(one).slice(-4), ranges);
  assert.equal(key(one).filter((w) => w === "V").length, 1);
  assert.deepEqual(paint.slice(6), [paint[0], paint[2], paint[4]]);
  refuses(() => drawn(color(col.v, { levels: 3, at: 10 })), /takes `levels` or `at`, not both/);
  refuses(() => render_svg(plot(t, point, x(col.a, { levels: 3 }), y(col.a))), /nothing to cut into classes/);
  refuses(() => drawn(play(col.a, { at: 3 })), /no range along it to cut into classes/);
  refuses(() => color(col.v, { levels: 2.5 }), /one positive whole number/);
  refuses(() => color(col.v, { at: "ten" }), /one or more numbers/);
});

// A banded crater leaves its middle to the bands below: each level is one region
// with its rings under even-odd, so a crater's middle is not painted as its highest
// band. The same block runs in all four bindings.
test("a banded crater leaves its middle to the bands below", () => {
  const i = [...Array(300).keys()];
  const r = i.map((k) => 3 + 0.25 * Math.sin(1.3 * k));
  const ring = { a: i.map((k) => r[k] * Math.cos(0.37 * k)), b: i.map((k) => r[k] * Math.sin(0.37 * k)) };
  const svg = render_svg(plot(data(ring), layer(zone, density({ levels: 6 })), x(col.a), y(col.b)));
  assert.ok(svg.includes('fill-rule="evenodd"') && !svg.includes("<polygon"));
});

// A zone that reads its positions checks their columns: `zone * density` with a
// misspelled `y` drew an empty panel in silence, where `point` refuses it. The same
// block runs in all four bindings.
test("a zone that reads its positions checks their columns", () => {
  const zt = { a: [1, 2, 3, 4, 5, 6], b: [2, 1, 4, 3, 6, 5] };
  assert.throws(
    () => render_svg(plot(data(zt), layer(zone, density), x(col.a), y(col.bb))),
    /`y\(bb\)` refers to a column that is not in the data/
  );
});

// A plot that gives up its y axis keeps no margin under a shared x: in
// `below(top, beside(left, right))`, `right` gives its y axis to `left` and shares its
// x with `top`, and it kept a blank strip where the axis would have been. The same
// block runs in all four bindings.
test("a plot that gives up its y axis keeps no margin under a shared x", () => {
  const gt = { u: [1, 2, 3, 4, 5, 6], v: [0.0012, 0.0031, 0.0054, 0.0087, 0.0102, 0.014], w: [3, 1, 4, 1, 5, 9] };
  const left = plot(data(gt), point, x(col.w), y(col.v));
  const right = plot(data(gt), point, x(col.u), y(col.v));
  const top = plot(data(gt), layer(bar, bin), x(col.u));
  const lastPanel = (svg) => svg.split("<svg ").at(-1).match(/<clipPath[^>]*><rect x="([^"]*)"/)[1];
  // To a hundredth of a pixel: the edge is written at full precision, and the room
  // kept for the first x label reaches it by two sums whose last bits can differ.
  assert.ok(Math.abs(Number(lastPanel(render_svg(below(top, beside(left, right)))))
    - Number(lastPanel(render_svg(beside(left, right))))) < 0.01);
});

// The title follows a panel a ratio shortened, as the names beside it do: left at
// the top of the rectangle, it stood far over a map set beside a globe. The same
// block runs in all four bindings.
test("the title follows a panel a ratio shortened", () => {
  const svg = render_svg(plot(data({ u: [1, 2, 3, 4], v: [1, 2, 3, 4] }), point, x(col.u), y(col.v), title("Wide"), theme({ ratio: 3 })));
  assert.ok(Number(svg.match(/<text x="[^"]*" y="([^"]*)"[^>]*font-weight="600"/)[1]) > 100);
});

// An area refused in the cube gets its own direction: it said "A `area`" and called
// `path` "`area` with that sort removed", which is `line`'s sentence. The same block
// runs in all four bindings.
test("an area refused in the cube gets its own direction", () => {
  const t = { a: [1, 2, 3, 4], b: [2, 1, 4, 3], c: [5, 6, 7, 8] };
  assert.throws(
    () => render_svg(plot(data(t), x(col.a), y(col.b), area, z(col.c))),
    (e) => e.message.includes("An `area` in space") && e.message.includes("draw the area's edge with `path`")
  );
});

// save_svg writes the drawing byte for byte, returns its path, refuses a path not
// ending in `.svg` toward the same path with that ending, and draws before it
// writes, so a refused plot leaves the file there as it was. The same block runs in
// all four bindings.
test("save_svg writes the drawing byte for byte and refuses a wrong ending", () => {
  const t = { a: [1, 2], b: [3, 4] };
  const p = plot(data(t), point, x(col.a), y(col.b));
  const file = `${os.tmpdir()}/gog-save-svg.svg`;
  assert.equal(save_svg(p, file), file);
  const bytes = fs.readFileSync(file);
  assert.ok(bytes.equals(Buffer.from(render_svg(p), "utf8")));
  assert.throws(() => save_svg(p, `${os.tmpdir()}/life.png`), /life\.svg"\)`/);
  assert.throws(() => save_svg(plot(data(t), point, x(col.a), y(col.missing_col)), file));
  assert.ok(fs.readFileSync(file).equals(bytes));
  fs.unlinkSync(file);
});

// save_png writes one picture at twice the canvas by default, an arrangement as one
// picture too, and refuses a played plot toward save_gif() without touching the file
// already at the path. The size is read from the file's own header (IHDR), so the
// test measures what was written. The same block runs in all four bindings.
test("save_png writes one picture at twice the canvas, and refuses a played plot", () => {
  const pngSizeOf = (file) => {
    const head = fs.readFileSync(file).subarray(0, 24);
    assert.ok(head.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])));
    return [head.readUInt32BE(16), head.readUInt32BE(20)];
  };
  const t = { a: [1, 2, 3], b: [4, 6, 5], g: ["x", "y", "z"], yr: [1, 2, 3] };
  const p = plot(data(t), point, x(col.a), y(col.b), color(col.g));
  const file = `${os.tmpdir()}/gog-save-png.png`;
  assert.equal(save_png(p, file), file);
  assert.deepEqual(pngSizeOf(file), [1600, 1200]);
  save_png(p, file, { scale: 1 });
  assert.deepEqual(pngSizeOf(file), [800, 600]);
  save_png(beside(p, plot(data(t), bar, x(col.g), y(col.b))), file, { scale: 1 });
  assert.deepEqual(pngSizeOf(file), [800, 600]);
  const before = fs.readFileSync(file);
  assert.throws(
    () => save_png(plot(data(t), point, x(col.a), y(col.b), color(col.g), play(col.yr)), file),
    (e) => e.message.includes("a PNG holds one picture, and this plot plays 3 frames of `yr`")
      && e.message.includes("`save_gif()` writes every frame")
  );
  assert.ok(fs.readFileSync(file).equals(before));
  assert.throws(() => save_png(p, "out/sub/plot.jpg"), /"out\/sub\/plot\.png"/);
  assert.throws(() => save_png(p, file, { scale: Infinity }), /needs one positive number/);
  assert.throws(() => save_png(t, file), /this is not a plot/);
  fs.unlinkSync(file);
});

// save_png refuses a plot of more than a million shapes, toward `zone * bin`. The
// reader of the SVG stops at a million parts, and its own words named the parser
// ("nodes limit reached"). Five layers of 210,000 rows draw 1,050,000 points, past
// the limit with a fifth of the table one layer would need. No file is written. The
// same block runs in all four bindings.
test("save_png refuses a plot of more than a million shapes, toward zone * bin", () => {
  const n = 210000;
  const t = {
    a: Array.from({ length: n }, (_, i) => i % 1000),
    b: Array.from({ length: n }, (_, i) => Math.floor(i / 1000)),
  };
  const p = plot(data(t), point, point, point, point, point, x(col.a), y(col.b));
  const file = `${os.tmpdir()}/gog-million.png`;
  fs.rmSync(file, { force: true });
  assert.throws(
    () => save_png(p, file),
    (e) => e.message.includes("the plot draws more than a million shapes")
      && e.message.includes("`zone * bin` in place of `point`")
      && e.message.includes("`save_svg()`") && !e.message.includes("read back")
  );
  assert.ok(!fs.existsSync(file));
});

// subtitle() and caption(): a second line under the title, a line at the foot. The
// subtitle is the middle size and never bold, so the title stays the first bold
// line; the caption is the smallest size at the canvas's foot. Each is one string,
// written once (a second is refused, tested above), it rides with a facet, and on
// an arrangement it is refused toward the plot it describes. The same block runs in
// all four bindings.
test("subtitle() is a quieter line under the title and caption() sits at the foot", () => {
  const t = { a: [1, 2, 3], b: [4, 6, 5] };
  const p = plot(data(t), point, x(col.a), y(col.b), title("Title"),
    subtitle("Sub line"), caption("Source: here"));
  const svg = render_svg(p);
  const lineOf = (text) => svg.split("\n").filter((l) => l.includes(`>${text}</text>`));
  const sub = lineOf("Sub line");
  assert.ok(sub.length === 1 && sub[0].includes('font-size="13"') && !sub[0].includes("font-weight"));
  const cap = lineOf("Source: here");
  assert.ok(cap.length === 1 && cap[0].includes('font-size="11"') && cap[0].includes('y="592.00"'));
  const faceted = render_svg(plot(data({ a: [1, 2, 3, 4], b: [4, 3, 2, 1], g: ["u", "u", "v", "v"] }),
    point, x(col.a), y(col.b), across(col.g), caption("Source: here")));
  assert.ok(faceted.includes(">Source: here</text>"));
  assert.throws(() => subtitle(3), /needs a string/);
  assert.throws(() => caption(null), /needs a string/);
  assert.throws(() => beside(p, p, subtitle("x")), /`subtitle\(\)` belongs to a plot/);
});

// decimals, short and percent on an axis and a key: a share axis written as a
// percent, through the measure's own name; an axis written short, each tick with its
// own letter; a key's places; `percent` is true or false; and `percent` with `short`
// is refused. The same block runs in all four bindings.
test("an axis and a key write their numbers as decimals, short and percent ask", () => {
  const texts = (svg) => new Set(svg.split("\n").filter((l) => l.includes("<text") && l.includes("</text>"))
    .map((l) => l.split("</text>")[0].split(">").at(-1)));
  const t = { g: ["a", "a", "b", "b", "b"], k: ["u", "v", "u", "u", "v"] };
  const shares = texts(render_svg(plot(data(t), layer(bar, count, stack({ share: true })), x(col.g),
    color(col.k), y(col.count, { percent: true }))));
  assert.ok(shares.has("0%") && shares.has("100%") && !shares.has("1.0"), [...shares].join(" "));
  const w = { a: [0, 0.3, 1.6, 0.9], people: [0, 4e5, 1.5e6, 9e5] };
  const short = texts(render_svg(plot(data(w), point, x(col.a), y(col.people, { short: true }))));
  assert.ok(["500K", "1M", "1.5M"].every((v) => short.has(v)), [...short].join(" "));
  const keyed = texts(render_svg(plot(data(w), point, x(col.a), y(col.people), color(col.a, { decimals: 1 }))));
  assert.ok(["1.6", "0.8", "0.0"].every((v) => keyed.has(v)), [...keyed].join(" "));
  assert.throws(() => y(col.people, { percent: "yes" }), /`percent` is true or false/);
  assert.throws(() => render_svg(plot(data(w), point, x(col.a), y(col.people, { short: true, percent: true }))),
    /asks for both `short` and `percent`/);
});

// save_json writes the request the engine reads, holding only the columns the
// sentence names, and the engine draws the plot from that file byte for byte, an
// arrangement as well as a plot. It is written even for a plot the engine refuses,
// since that refusal may be the bug being reported. A path not ending in `.json`
// and a value that is not a plot are refused. The same block runs in all four
// bindings.
test("save_json writes what the engine reads, and the engine redraws it byte for byte", () => {
  const t = { a: [1, 2.5], b: [3, 4], email: ["as@ex.com", "bj@ex.com"] };
  const p = plot(data(t), point, x(col.a), y(col.b));
  const file = `${os.tmpdir()}/gog-save-json.json`;
  const drawnFrom = (path) => {
    const fd = fs.openSync(path, "r");
    try {
      return spawnSync(find_gog_cli(), { stdio: [fd, "pipe", "pipe"] }).stdout;
    } finally {
      fs.closeSync(fd);
    }
  };
  assert.equal(save_json(p, file), file);
  const text = fs.readFileSync(file, "utf8");
  assert.ok(!text.includes("email") && !text.includes("ex.com"), "an unnamed column was written");
  assert.ok(text.endsWith("}\n"), "the file should end on one newline");
  assert.ok(drawnFrom(file).equals(Buffer.from(render_svg(p), "utf8")));
  const page = beside(p, plot(data(t), bar, x(col.a), y(col.b)));
  save_json(page, file);
  assert.ok(drawnFrom(file).equals(Buffer.from(render_svg(page), "utf8")));
  save_json(plot(data(t), point, x(col.a), y(col.missing_col)), file);
  assert.ok(fs.readFileSync(file, "utf8").includes("missing_col"), "a refused plot was not written");
  assert.throws(() => save_json(p, `${os.tmpdir()}/life.txt`), /life\.json"\)`/);
  assert.throws(() => save_json(point, file), /this is not a plot/);
  // A table is not a plot either, for `save_json` and `save_svg` alike.
  assert.throws(() => save_json(t, file), /this is not a plot/);
  assert.throws(() => save_svg(t, `${os.tmpdir()}/p.svg`), /this is not a plot/);
  fs.unlinkSync(file);
});

// A zone's transform refusal says why and lists what a zone takes: it was one fixed
// sentence that called `bounds` refused, though `zone * bounds` draws. The same
// block runs in all four bindings.
test("a zone's transform refusal says why and lists what a zone takes", () => {
  const t = { a: [1, 2, 3, 4], b: [2, 1, 4, 3] };
  assert.throws(
    () => render_svg(plot(data(t), layer(zone, smooth), x(col.a), y(col.b))),
    (e) => e.message.includes("`smooth` fits a curve along a domain") && e.message.includes("A zone takes `bin`")
  );
});

// A circular tree draws, and `reverse` turns a position around. The same block
// runs in all four bindings.
test("a circular tree draws, and `reverse` turns a position around", () => {
  const ct = { g: ["a", "a", "b", "b", "c", "c"], k: ["u", "v", "u", "v", "u", "v"], v: [1, 2, 2, 1, 3, 3] };
  const round = render_svg(plot(data(ct), layer(path, cluster(col.v, { over: col.k })), x(col.g), polar()));
  const rim = render_svg(plot(data(ct), layer(path, cluster(col.v, { over: col.k })), x(col.g),
    y(col.distance, { reverse: true }), polar()));
  assert.ok(round.includes("<polyline") && round !== rim, "a circular tree draws, and turns around");
  assert.notStrictEqual(
    render_svg(plot(data(ct), point, x(col.v), y(col.v, { reverse: true }))),
    render_svg(plot(data(ct), point, x(col.v), y(col.v))));
  // A measured color turns around too; a categorical color and a shape are
  // refused, each with direction (ruled 2026-12-02).
  assert.notStrictEqual(
    render_svg(plot(data(ct), point, x(col.v), y(col.v), color(col.v, { reverse: true }))),
    render_svg(plot(data(ct), point, x(col.v), y(col.v), color(col.v))));
  assert.throws(() => render_svg(plot(data(ct), point, x(col.v), y(col.v), color(col.g, { reverse: true }))),
    (e) => e.message.includes("takes the palette's next color"));
  // The engine's message names the colors in words, never in R's `c(...)`, since
  // every binding shows it (ruled 2026-12-14).
  assert.throws(() => render_svg(plot(data(ct), point, x(col.v), y(col.v), color(col.g, { reverse: true }))),
    (e) => e.message.includes('such as Asia as "tomato"') && !e.message.includes("c("));
  assert.throws(() => render_svg(plot(data(ct), point, x(col.v), y(col.v), shape(col.g, { reverse: true }))),
    (e) => e.message.includes("has no scale to turn around"));
  assert.throws(() => render_svg(plot(data(ct), layer(bar, count), x(col.g, { reverse: true }))),
    (e) => e.message.includes("whose order is set with `order()`"));
});

// A request carries `reverse` only when the sentence sets it (0.6.4 round (a)).
test("a request carries `reverse` only when it is set", async () => {
  const { mkdtempSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const { tmpdir } = await import("node:os");
  const dir = mkdtempSync(join(tmpdir(), "gog-rev-"));
  const t = { a: [1, 2, 3], b: [3, 1, 2] };
  const f = join(dir, "plot.json");
  save_json(plot(data(t), point, x(col.a), y(col.b)), f);
  assert.ok(!readFileSync(f, "utf8").includes('"reverse"'), "no reversed axis, no `reverse` key");
  save_json(plot(data(t), point, x(col.a), y(col.b, { reverse: true })), f);
  assert.ok(readFileSync(f, "utf8").replace(/\s/g, "").includes('"reverse":true'), "a reversed axis says so");
});

// A power scale places each value at its power, `exponent: 0.5` for a square
// root, and labels the axis in the column's own units (ruled 2026-12-02). Its
// exponent is required, and a request carries it only when it is set. The same
// block runs in all four bindings.
test("a power scale draws, needs its exponent, and sends it only when set", async () => {
  const { mkdtempSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const { tmpdir } = await import("node:os");
  const t = { n: [0, 100, 400, 900], v: [1, 2, 3, 4] };
  const root = render_svg(plot(data(t), point, x(col.n, { scale: "power", exponent: 0.5 }), y(col.v)));
  assert.notEqual(root, render_svg(plot(data(t), point, x(col.n), y(col.v))), "the points move");
  assert.ok(root.includes(">400<"), "the ticks are in the column's own units");
  assert.throws(() => render_svg(plot(data(t), point, x(col.n, { scale: "power" }), y(col.v))),
    (e) => e.message.includes("needs an exponent"));
  assert.throws(() => x(col.n, { scale: "power", exponent: -1 }),
    (e) => e.message.includes("greater than 0"));
  const f = join(mkdtempSync(join(tmpdir(), "gog-pow-")), "plot.json");
  save_json(plot(data(t), point, x(col.n), y(col.v)), f);
  assert.ok(!readFileSync(f, "utf8").includes('"exponent"'), "no power scale, no `exponent` key");
  save_json(plot(data(t), point, x(col.n, { scale: "power", exponent: 0.5 }), y(col.v)), f);
  assert.ok(readFileSync(f, "utf8").replace(/\s/g, "").includes('"exponent":0.5'), "a power scale sends its exponent");
});

// `ticks`: the tick positions the caller chooses (ruled 2026-12-03). Each stated
// tick is drawn and labeled as the axis labels its own; one outside the axis is
// refused, since a tick does not move the axis, and `limits` widens it; the key is
// sent only when set. The same block runs in all four bindings.
test("`ticks` places the ticks, refuses what it cannot draw, and is sent only when set", async () => {
  const { mkdtempSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const { tmpdir } = await import("node:os");
  const t = { year: [1952, 1957, 1972, 1992, 2007], life: [50, 52, 55, 60, 65] };
  let svg = render_svg(plot(data(t), line, x(col.year, { ticks: [1952, 1972, 1992, 2007] }), y(col.life)));
  for (const v of [1952, 1972, 1992, 2007]) assert.ok(svg.includes(`>${v}<`), `${v} is labeled`);
  assert.ok(!svg.includes(">1960<"), "stated ticks replace the chosen ones");
  const days = { day: Array.from({ length: 42 }, (_, i) => new Date(2024, 2, 1 + i)), n: Array.from({ length: 42 }, (_, i) => i) };
  svg = render_svg(plot(data(days), line,
    x(col.day, { ticks: [new Date(2024, 2, 1), new Date(2024, 2, 15)] }), y(col.n)));
  assert.ok(svg.includes(">Mar 15<"), "a date tick reads as its date");
  const g = { gdp: [200, 900, 4000, 40000], life: [40, 50, 60, 80] };
  svg = render_svg(plot(data(g), point, x(col.gdp, { scale: "log", ticks: [300, 1000, 3000] }), y(col.life)));
  assert.ok(svg.includes(">3K<"), "a log axis takes a stated tick at 3000");
  const said = (f) => { try { f(); return ""; } catch (e) { return e.message; } };
  assert.ok(said(() => render_svg(plot(data(t), line, x(col.year, { ticks: [1952, 2100] }), y(col.life))))
    .includes("outside the axis"));
  assert.ok(render_svg(plot(data(t), line, x(col.year, { ticks: [1952, 2100], limits: [null, 2100] }), y(col.life)))
    .includes(">2100<"), "`limits` widens the axis to the tick");
  assert.ok(said(() => render_svg(plot(data(t), line, x(col.year, { ticks: [1952, 2007], tick_count: 5 }), y(col.life))))
    .includes("both `ticks` and `tick_count`"));
  assert.ok(said(() => render_svg(plot(data(t), line, x(col.year, { ticks: [1952] }), y(col.life))))
    .includes("at least two"));
  assert.ok(said(() => render_svg(plot(data(t), point, x(col.year), y(col.life), color(col.life, { ticks: [50, 60] }))))
    .includes("has no axis"));
  assert.ok(said(() => x(col.year, { ticks: [1952, null] })).includes("missing or infinite"));
  const f = join(mkdtempSync(join(tmpdir(), "gog-ticks-")), "plot.json");
  save_json(plot(data(t), line, x(col.year), y(col.life)), f);
  assert.ok(!readFileSync(f, "utf8").includes('"ticks"'), "no stated ticks, no `ticks` key");
});

// On a categorical axis `ticks` names the categories to label (ruled 2026-12-22).
// Every other category keeps its place, one name is enough, and a name the axis does
// not hold is refused with the nearest one. The same block runs in all four bindings.
test("`ticks` on a categorical axis names the categories to label", () => {
  const three = data({ g: ["Asia", "Europe", "Africa"], v: [1, 2, 3] });
  const drawn = (ticks) => render_svg(plot(three, bar, x(col.g, { ticks }), y(col.v)));
  const one = drawn(["Europe"]);
  assert.ok(one.includes(">Europe<") && !one.includes(">Asia<") && !one.includes(">Africa<"));
  const both = drawn(["Asia", "Africa"]);
  assert.ok(both.includes(">Asia<") && both.includes(">Africa<") && !both.includes(">Europe<"));
  refuses(() => drawn(["Asai"]), /Did you mean "Asia"\?/);
  refuses(() => render_svg(plot(three, bar, x(col.g), y(col.v, { ticks: ["low", "high"] }))),
    /is not a column of text/);
  refuses(() => x(col.g, { ticks: ["Asia", null] }), /holds a missing name/);
});

// Stated ticks reach a flow's whole count axis on either position, and the outer edges
// of a histogram's bars; `y(count)` is checked as a measured axis is; and a partition,
// whose axes carry no numbers, takes no ticks (2026-12-22). The same block runs in all
// four bindings.
test("`ticks` reaches a flow's whole axis and a histogram's edges, and a partition takes none", () => {
  const ends = data({ a: ["p", "p", "q", "q"], b: ["u", "v", "u", "v"], n: [5, 3, 4, 4],
                      v: [0, 4, 7, 10] });
  const bands = layer(ribbon, flow(col.a, col.b));
  const wrote = (svg, want) => want.every((v) => svg.includes(`>${v}</text>`));
  for (const axis of [x, y]) {
    assert.ok(wrote(render_svg(plot(ends, axis(col.n, { ticks: [0, 8, 16] }), bands)), [0, 8, 16]));
  }
  assert.ok(wrote(render_svg(plot(ends, layer(bar, bin(5)), x(col.v, { ticks: [0, 2, 10] }))), [0, 2, 10]));
  refuses(() => render_svg(plot(ends, y(col.n, { ticks: [0, 99] }), bands)), /runs from about 0 to 16/);
  refuses(() => render_svg(plot(ends, layer(bar, count), x(col.a), y(col.count, { ticks: [4, 4] }))),
    /the tick at 4 twice/);
  refuses(() => render_svg(plot(ends, layer(zone, partition(col.a, col.b)), x(col.n, { tick_count: 3 }))),
    /a partition draws its axes without numbers/);
});

// A whole-plot `group` beside points reaches the line alone, with a note, and
// draws as the line's own `group` does (ruled 2026-12-03). It was copied onto the
// points and refused there. With only points it is still refused. The same block
// runs in all four bindings.
test("a whole-plot group passes over points to the line, with a note", () => {
  const boys = { age: [1, 2, 3, 1, 2, 3], height: [140, 145, 151, 138, 144, 149],
                 boy: ["a", "a", "a", "b", "b", "b"] };
  const table = data(boys, { name: "boys" });
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let whole;
  try {
    whole = render_svg(plot(table, x(col.age), y(col.height), group(col.boy), line, point));
  } finally {
    process.stderr.write = write;
  }
  const own = render_svg(plot(table, x(col.age), y(col.height), line, group(col.boy), point));
  assert.equal(whole, own, "a whole-plot group beside points should draw as the line's own group");
  assert.ok(said.includes("`point` already draws each row on its own, with nothing for `group` to split"),
    said);
  refuses(() => render_svg(plot(table, x(col.age), y(col.height), group(col.boy), point)),
    /`group` on a `point`/);
});

// A numeric `color` gives each bar one color from the ramp (ruled 2026-12-03),
// with the ramp's key; it splits nothing, so `stack` alone with it is refused.
// The same block runs in all four bindings.
test("a numeric color gives each bar its own color from the ramp", () => {
  const cars = data({ kind: ["a", "a", "a", "b", "b", "c"] }, { name: "cars" });
  const svg = render_svg(plot(cars, layer(bar, count), x(col.kind), color(col.count)));
  assert.ok(svg.includes("linearGradient") && !svg.includes("#4e79a7"),
    "a numeric color on a bar should ramp");
  refuses(() => render_svg(plot(cars, layer(bar, count, stack), x(col.kind), color(col.count))),
    /`color\(count\)` maps numbers/);
});

// A clustered tile plot with one position says it needs a category on each: it
// refused the empty leaf axis as "``", a name the table does not have. The same
// block runs in all four bindings.
test("a clustered tile plot with one position says it needs a category on each", () => {
  const tc = { g: ["a", "a", "b", "b"], k: ["u", "v", "u", "v"], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(tc), layer(zone, cluster({ over: col.g })), x(col.g), color(col.v))),
    (e) => e.message.includes("binds `x` but not `y`") && !e.message.includes("``")
  );
});

// A refused transform is not followed by a missing y: `line * cluster` also said
// "Add `y(<column>)`", and adding one reached only another refusal. The same block
// runs in all four bindings.
test("a refused transform is not followed by a missing y", () => {
  const rt = { g: ["a", "a", "b", "b"], k: ["u", "v", "u", "v"], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(rt), layer(line, cluster(col.v, { over: col.k })), x(col.g))),
    (e) => e.message.includes("`cluster` joins the closest leaves") && !e.message.includes("but none is set")
  );
});

// A layer the graph places is refused once outside `network()`, by the refusal that
// names it. `edge + polar()` also said "Drop `polar()` to draw it flat", and a flat
// `edge` is refused too; `point * layout` in `map()` was also told to add `x`. The same
// block runs in all four bindings.
test("a layer the graph places is refused once outside the network", () => {
  const t = { a: ["u", "v", "w"], b: ["v", "w", "u"] };
  for (const p of [plot(data(t), edge, polar()), plot(data(t), edge, map()),
                   plot(data(t), layer(point, layout(col.a, col.b)), map())]) {
    assert.throws(
      () => render_svg(p),
      (e) => e.message.includes("network()") && !e.message.includes("Drop `")
        && !e.message.includes("but none is set")
    );
  }
});

// Two categories under a bar are a floor. `bar * count + x(a) + y(b)` was told there
// was nothing to measure and to use `bar * count`; its own refusal now offers
// `space()`. A floor summary with no `z` is asked for `z`, not told to count, and is not
// also told it "is drawn flat". The same block runs in all four bindings.
test("a bar over two categories is sent to the cube, not to count", () => {
  const t = { g: ["a", "a", "b", "b"], k: ["u", "v", "u", "v"], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(t), layer(bar, count), x(col.g), y(col.k))),
    (e) => e.message.includes("`+ space()` draws one bar on each pair")
      && !e.message.includes("nothing for it to measure")
  );
  assert.throws(
    () => render_svg(plot(data(t), layer(bar, mean), x(col.g), y(col.k), space())),
    (e) => e.message.includes("add `z(<column>)`") && !e.message.includes("drawn flat")
      && !e.message.includes("bar * count")
  );
});

// A direction to declare an order names how in every language: "set the column's
// factor levels" was R's word, printed to all four. The `order()` refusal and the
// `play()` note now name each language's own way: a factor in R, a pandas Categorical
// or polars Enum in Python, a CategoricalArray in Julia, and `ordered()` in
// JavaScript, which has no categorical type. The same block runs in all four bindings.
test("asking for a declared order names all four languages", () => {
  const t = { g: ["b", "a", "c"], v: [1, 2, 3], w: [4, 6, 5] };
  const four = "a factor in R, a pandas `Categorical` or polars `Enum` in Python, " +
    "a `CategoricalArray` in Julia, `ordered()` in JavaScript";
  let sorted = "";
  try {
    render_svg(plot(data(t), point, x(col.v), y(col.w), order(col.v)));
  } catch (e) {
    sorted = e.message;
  }
  const write = process.stderr.write;
  let played = "";
  process.stderr.write = (chunk) => { played += chunk; return true; };
  try {
    render_svg(plot(data(t), point, x(col.v), y(col.w), play(col.g)));
  } finally {
    process.stderr.write = write;
  }
  for (const s of [sorted, played]) {
    assert.ok(s.includes(four) && !s.includes("factor levels"), s);
  }
});

// A flat `zone` with `group()` is told every transform that gives a zone its sides.
// The list named `bounds`, `bin` and `density` and left out `partition` and `flow`. A
// tally is not one (ruled 2026-12-16): `count` and `proportion` count into the cells
// the positions own. A zone with no transform asks, since `zone * bin` is now told
// its cells hold one measurement each. The same block runs in all four bindings.
test("a flat zone with group() names every transform that gives it sides", () => {
  const t = { g: ["a", "a", "b"], v: [1, 2, 3], w: [4, 6, 5] };
  assert.throws(
    () => render_svg(plot(data(t), zone, x(col.v), y(col.w), group(col.g))),
    (e) => e.message.includes("`bin`, `density`, `contour`, `bounds`, `partition` and `flow`") && !e.message.includes("`count`")
  );
});

// A refusal offers a sentence that runs (ruled 2026-12-06, from the 0.6.5 release
// audit). A date column on a spike is refused as `scale: "time"` is; ticks all outside
// the axis are told its range; a cut zone with a group offers `| facet()`; and in the
// cube a bar's `jitter` is sent to `dodge({ along: "x" })` and to `* stack`, both of
// which the cube draws (the direction since 2026-12-12). The same block runs in all
// four bindings.
test("a refusal offers a sentence that runs", () => {
  const said = (p) => { try { render_svg(p); return ""; } catch (e) { return e.message; } };
  const dated = said(plot(data({ lon: [-60, 60], lat: [0, 0],
    when: [new Date("2020-01-01"), new Date("2021-01-01")] }), bar, x(col.lon), y(col.lat),
    z(col.when), globe()));
  const ticked = said(plot(data({ year: [1952, 1980, 2007], life: [63, 76, 82] }), line,
    x(col.year, { ticks: [1900, 1910] }), y(col.life)));
  const grouped = said(plot(data({ east: [178, 179, 181, 182], north: [-20, -19, -18, -17],
    side: ["w", "w", "e", "e"] }), layer(zone, bin), x(col.east), y(col.north), group(col.side), map()));
  const jittered = said(plot(data({ k: ["a", "a", "b", "b"], m: ["p", "q", "p", "q"], n: [1, 2, 3, 4] }),
    layer(bar, sum, jitter), x(col.k), y(col.m), z(col.n), color(col.m)));
  assert.ok(dated.includes("`z(when)` holds dates"), dated);
  assert.ok(ticked.includes("outside the axis, which runs from about"), ticked);
  assert.ok(grouped.includes("write `| facet(side)`"), grouped);
  assert.ok(jittered.includes('`* dodge(along = "x")` in place of `* jitter`')
    && jittered.includes("`* stack` piles them"), jittered);
  assert.equal(said(plot(data({ k: ["a", "a", "b", "b"], m: ["p", "q", "p", "q"], n: [1, 2, 3, 4] }),
    layer(bar, sum, dodge({ along: "x" })), x(col.k), y(col.m), z(col.n), color(col.m))), "");
});

// An offer draws in the space it was made in (ruled 2026-12-07, from the 0.6.5 test
// round). A pile of spikes drops its split with the pile; a count on a map drops `y`
// with the map; a crowded cell that a facet leaves crowded is also summed; an
// arrangement in the cube is dropped with its split; a surface without the cube is
// offered the reader's own sentence. And a key of one value prints
// it once, with no strip. The same block runs in all four bindings.
test("an offer draws in its own space, and a key of one value prints it once", () => {
  const said = (p) => { try { render_svg(p); return ""; } catch (e) { return e.message; } };
  const q = { east: [178, 179, 181, 182], north: [-20, -19, -18, -17], side: ["w", "w", "e", "e"] };
  const piled = said(plot(data(q), layer(bar, bin, stack), x(col.east), y(col.north),
    color(col.side), globe()));
  const counted = said(plot(data(q), layer(point, bin), x(col.east), y(col.north), map()));
  const p = { k: [..."aaaabbbb"], m: [..."yyyynnnn"], sex: [..."MMFFMMFF"],
    age: [..."ACACACAC"], n: [5, 1, 4, 2, 6, 3, 7, 1] };
  const crowded = said(plot(data(p), bar, x(col.k), y(col.m), z(col.n), color(col.sex)));
  const sheet = said(plot(data(q), layer(surface, density({ levels: 5 })), x(col.east), y(col.north)));
  assert.ok(piled.includes("Drop `* stack` and `color(side)`"), piled);
  assert.ok(counted.includes("Drop `map()` and `y(north)` to draw `point * bin` flat"), counted);
  assert.ok(crowded.includes("summarize the rows left in each cell with `bar * sum`"), crowded);
  assert.ok(sheet.includes("`surface * density(levels = 5) + x(east) + y(north) + space()`"), sheet);
  assert.equal(said(plot(data(p), layer(bar, sum), x(col.k), y(col.m), z(col.n), color(col.sex),
    across(col.sex))), "", "the crowded cell's offer draws");
  // A bare `dodge` in the cube asks which way (ruled 2026-12-12), and the direction
  // it offers draws.
  const arranged = said(plot(data(p), layer(box, dodge), x(col.k), y(col.m), z(col.n), color(col.sex)));
  assert.ok(arranged.includes('`box * dodge(along = "x")`'), arranged);
  assert.equal(said(plot(data(p), layer(box, dodge({ along: "x" })), x(col.k), y(col.m), z(col.n),
    color(col.sex))), "", "the direction offered draws");
  assert.equal(said(plot(data(p), box, x(col.k), y(col.m), z(col.n), across(col.sex))), "",
    "an arrangement's offer draws");
  const svg = render_svg(plot(data({ k: [..."aabbcc"] }), layer(bar, count), x(col.k), color(col.count)));
  assert.equal(svg.split(">2<").length - 1, 1, "a key of one value prints it once");
  assert.ok(!svg.includes("linearGradient"), "no strip beside one color");
});

// A log `z` draws in the cube (2026-11-12; it was refused as unbuilt). On a globe a
// spike takes a power scale and draws as the square roots do, and a log is refused,
// since the surface stands for zero (ruled 2026-12-06). The same block runs in all
// four bindings.
test("a log z draws in the cube; on a globe a power z draws and a log z is refused", () => {
  const t = { lon: [1, 2, 3], lat: [4, 5, 6], v: [1, 25, 100] };
  render_svg(plot(data(t), point, x(col.lon), y(col.lat), z(col.v, { scale: "log" })));
  assert.throws(
    () => render_svg(plot(data(t), bar, x(col.lon), y(col.lat), z(col.v, { scale: "log" }), globe())),
    (e) => e.message.includes("a log scale has no zero")
  );
  const powered = render_svg(plot(data(t), bar, x(col.lon), y(col.lat),
    z(col.v, { scale: "power", exponent: 0.5 }), globe()));
  // The square roots under the same names, since the plot's description names the column.
  const rooted = render_svg(plot(data({ ...t, v: [1, 5, 10] }), bar, x(col.lon), y(col.lat),
    z(col.v), globe()));
  assert.equal(powered, rooted, "a power z on a globe should draw as the square roots do");
});

// What a globe hides is said once per table, and names it. Two tables with the same
// counts printed one unnamed line. The same block runs in all four bindings.
test("a globe's hidden rows are said once per table, and name it", () => {
  const places = { lon: [-150, 10, 170], lat: [61, 50, -20] };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data(places, { name: "cities" }), point, x(col.lon), y(col.lat),
      data(places, { name: "copy" }), point, x(col.lon), y(col.lat), globe()));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(said.includes("row(s) of `cities` face away") && said.includes("row(s) of `copy` face away"), said);
});

// A span mark on a map is refused by the map alone, not first told to add a range
// transform the map refuses too. On a globe: a sphere has no straight side for an axis
// label, a `z` with no spike keeps the marks drawn on the sphere, and `turn` is a
// longitude. The same block runs in all four bindings.
test("the globe and map refusals use the globe chapter's words", () => {
  const t = { lon: [1, 2, 3], lat: [4, 5, 6], v: [1, 2, 3] };
  const said = (p) => {
    try { render_svg(p); } catch (e) { return e.message; }
    throw new Error("drew");
  };
  const spanned = said(plot(data(t), interval, x(col.lon), y(col.lat), map()));
  assert.ok(!spanned.includes("produces those extents") && spanned.includes("map()"), spanned);
  assert.ok(said(plot(data(t), point, x(col.lon), y(col.lat), x_label("Longitude"), globe()))
    .includes("no straight side to write one along"));
  assert.ok(said(plot(data(t), point, x(col.lon), y(col.lat), z(col.v), globe()))
    .includes("to keep the marks drawn on the sphere"));
  assert.ok(said(plot(data(t), point, x(col.lon), y(col.lat), globe({ tilt: 100 })))
    .includes("a longitude wraps and a latitude does not"));
});

// A network's refusals are said once, name the table, and can be followed. The
// self-loop refusal printed once per layer and offered to carry the fact as a node's
// own column, which a node does not have; a brush was first told to use `group()` on
// an edge, which an edge refuses. The same block runs in all four bindings.
test("a network's refusals are said once and can be followed", () => {
  const said = (p) => {
    try { render_svg(p); } catch (e) { return e.message; }
    throw new Error("drew");
  };
  const loop = { a: ["u", "v", "w"], b: ["v", "v", "u"] };
  const looped = said(plot(data(loop, { name: "t" }), layer(edge, layout(col.a, col.b)),
    layer(point, layout(col.a, col.b)), layer(text, layout(col.a, col.b)), label(col.name), network()));
  assert.equal(looped.split("connect a node to itself").length - 1, 1, looped);
  assert.ok(looped.includes("row(s) of `t` connect") && !looped.includes("own column"), looped);
  const ring = { a: ["u", "v", "w"], b: ["v", "w", "u"] };
  const brushed = said(plot(data(ring, { name: "t" }), layer(edge, layout(col.a, col.b)),
    layer(point, layout(col.a, col.b)), brush, network()));
  assert.ok(brushed.includes("a network's positions are the layout's") && !brushed.includes("group()")
    && !brushed.includes("Give it an `x()`"), brushed);
});

// A line cut into panels by its own `x` is refused once, for that. On a number column
// the facet's type refusal followed, saying to make the column text, and its advice
// led straight back to the first refusal. The same block runs in all four bindings.
test("a line faceted by its own x is refused once", () => {
  const t = { year: [2000, 2001, 2000, 2001], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(t), line, x(col.year), y(col.v), across(col.year))),
    (e) => e.message.includes("both cuts the plot into panels and supplies `x`")
      && !e.message.includes("splits on a continuous column")
  );
});

// A `ribbon` with `z` hears only the cube. It was first told to add a range transform,
// and `ribbon * range` with `z` was then refused by the cube alone. The same block runs
// in all four bindings.
test("a ribbon with z hears only the cube", () => {
  const t = { east: [1, 2, 3], north: [2, 3, 4], altitude: [10, 20, 30] };
  assert.throws(
    () => render_svg(plot(data(t), ribbon, x(col.east), y(col.north), z(col.altitude))),
    (e) => e.message.includes("a cube has no left to right") && !e.message.includes("produces those extents")
  );
});

// A type refusal offers only the channels that take the column on that mark.
// `size(<category>)` on a point offered `pattern`, which a point refuses, and a numeric
// `color` on a whisker is sent to `size` or `opacity`. (A bar was the second case until
// 2026-12-03, when its color began to take numbers.) The same block runs in all four
// bindings.
test("a type refusal offers only the channels the mark takes", () => {
  const t = { g: ["a", "b", "c"], v: [1, 2, 3], w: [3, 5, 4] };
  assert.throws(
    () => render_svg(plot(data(t), point, x(col.v), y(col.w), size(col.g))),
    (e) => e.message.includes("Use `color` or `shape` to distinguish categories") && !e.message.includes("pattern")
  );
  assert.throws(
    () => render_svg(plot(data(t), layer(interval, range), x(col.g), y(col.v), color(col.w))),
    (e) => e.message.includes("Use `size` or `opacity` to show a continuous column")
  );
  render_svg(plot(data(t), bar, x(col.g), y(col.v), color(col.w)));  // a bar takes a numeric color
});

// A channel a mark does not have is refused toward the marks that do. The mapping
// refusal and its `style()` sibling said "use a mark that has one" and named none. The
// same block runs in all four bindings.
test("a missing feature is refused toward the marks that have it", () => {
  const t = { g: ["a", "b", "c"], v: [1, 2, 3], w: [3, 5, 4] };
  // Two rows to a group, since a line split into series of one draws nothing and is
  // not named (ruled 2026-12-21).
  const twice = { g: ["a", "a", "b", "b", "c", "c"], v: [1, 2, 3, 4, 5, 6], w: [3, 5, 4, 6, 2, 1] };
  assert.throws(
    () => render_svg(plot(data(twice), text, x(col.v), y(col.w), label(col.g), pattern(col.g))),
    (e) => e.message.includes("use a mark that maps it: `line`, `area`, `bar`")
  );
  assert.throws(
    () => render_svg(plot(data(t), text, x(col.v), y(col.w), label(col.g), pattern(col.g))),
    (e) => e.message.includes("use a mark that maps it: `bar`")
  );
  assert.throws(
    () => render_svg(plot(data(t), area, x(col.v), y(col.w), style({ size: 3 }))),
    (e) => e.message.includes("use a mark that has one: `point`, `line`")
  );
  // A bar takes a width only as a spike, so a solid one is told that rather than
  // offered other marks (ruled 2026-12-12).
  assert.throws(
    () => render_svg(plot(data(t), bar, x(col.g), y(col.v), style({ size: 3 }))),
    (e) => e.message.includes("a bar is a line only where it is a spike")
  );
  // An edge's positions come from the layout, and the network says so alone.
  assert.throws(
    () => render_svg(plot(data(t), edge, x(col.v), y(col.w), network())),
    (e) => !e.message.includes("cannot be bound to `edge`")
  );
});

// `line * dodge` is not sent to `stack`, which a line refuses too. It is told that
// lines cross rather than cover, and that `area * stack` piles the groups. The same
// block runs in all four bindings.
test("line * dodge is not sent to stack", () => {
  const t = { g: ["a", "a", "b", "b"], yr: [1, 2, 1, 2], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(t), layer(line, dodge), x(col.yr), y(col.v), color(col.g))),
    (e) => e.message.includes("cross rather than cover each other") && e.message.includes("`area * stack`")
      && !e.message.includes("(`stack`)")
  );
});

// A transform written twice is told so once. `mean * mean` was offered "`bar * mean` or
// `bar * mean`", and `proportion * proportion` was told about `stack(share = TRUE)`,
// which it never wrote. The same block runs in all four bindings.
test("a transform written twice is told so once", () => {
  const t = { g: ["a", "a", "b", "b"], v: [1, 2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(t), layer(bar, mean, mean), x(col.g), y(col.v))),
    (e) => e.message.includes("names `mean` twice") && !e.message.includes("or `bar * mean`")
  );
  assert.throws(
    () => render_svg(plot(data(t), layer(bar, proportion, proportion), x(col.g))),
    (e) => e.message.includes("names `proportion` twice") && !e.message.includes("stack(share = TRUE)")
  );
});

// A flow in `polar()` is refused once, in words true of every layer. It said "the bands
// bent round a rim" for a zone and a text too, once per layer. The same block runs in
// all four bindings.
test("a flow in polar is refused once for every layer", () => {
  const t = { a: ["u", "u", "v"], b: ["p", "q", "q"] };
  assert.throws(
    () => render_svg(plot(data(t), layer(ribbon, flow(col.a, col.b)), layer(zone, flow(col.a, col.b)), polar())),
    (e) => e.message.split("chord diagram").length === 2 && e.message.includes("a flow bent round a rim")
      && !e.message.includes("bands")
  );
});

// A path is sent to `line` only with a statistic. `path * flow` was also told "Use
// `line * flow`", which a line refuses too; `path * count` was also told to write
// `path * count + x() + y()`, refused in turn. The same block runs in all four bindings.
test("a path is sent to line only with a statistic", () => {
  const t = { a: ["u", "u", "v"], b: ["p", "q", "q"], v: [1, 2, 3], w: [2, 3, 4] };
  assert.throws(
    () => render_svg(plot(data(t), layer(path, flow(col.a, col.b)))),
    (e) => !e.message.includes("Use `line * flow`") && e.message.includes("`flow` lays")
  );
  assert.throws(
    () => render_svg(plot(data(t), layer(path, count), x(col.v), y(col.w))),
    (e) => e.message.includes("Use `line * mean`") && !e.message.includes("contours")
  );
  // Each offer draws where the reader's sentence stood, and keeps the reader's
  // chain (ruled 2026-12-14): with `y()` bound, the mean reads it, where
  // `line * count` and `line * bin` left it unread; over a scatter in the cube, a
  // contour's density keeps its `* floor`.
  assert.throws(
    () => render_svg(plot(data(t), layer(path, bin), x(col.v), y(col.w))),
    (e) => e.message.includes("Use `line * bin * mean`")
  );
  render_svg(plot(data(t), layer(line, mean), x(col.v), y(col.w)));
  render_svg(plot(data(t), layer(line, bin, mean), x(col.v), y(col.w)));
  const sc = { u: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], s: [7, 3, 11, 1, 9, 5, 12, 2, 8, 4, 10, 6],
               h: [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8] };
  assert.throws(
    () => render_svg(plot(data(sc), point, layer(path, contour, floor), x(col.u), y(col.s), z(col.h))),
    (e) => e.message.includes("`path * density * floor` estimates")
  );
  render_svg(plot(data(sc), point, layer(path, density, floor), x(col.u), y(col.s), z(col.h)));
  // A share of a contour on a `line` is offered the contour on the path, which
  // draws; a line has no reading of `contour`.
  const idx = [...Array(16).keys()];
  const gr = { e: idx.map((i) => i % 4), n: idx.map((i) => Math.floor(i / 4)),
               h: idx.map((i) => (i % 4) * Math.floor(i / 4)) };
  assert.throws(
    () => render_svg(plot(data(gr), layer(line, contour, proportion), x(col.e), y(col.n), color(col.h))),
    (e) => e.message.includes("Draw the contour alone: `path * contour`")
  );
  render_svg(plot(data(gr), layer(path, contour), x(col.e), y(col.n), color(col.h)));
});

// A transform that refuses a mark in its own check is refused once. `surface * bounds`
// printed two refusals of `bounds`, and a text was told that `bounds` "replaces those
// rows with one summary per key". The same block runs in all four bindings.
test("a transform that refuses a mark itself is refused once", () => {
  const t = { a: ["u", "v", "w"], v: [1, 2, 3], w: [2, 3, 4], h: [5, 6, 7] };
  assert.throws(
    () => render_svg(plot(data(t), layer(surface, bounds(col.v, col.w)), x(col.v), y(col.w), z(col.h))),
    (e) => e.message.includes("`bounds` supplies") && !e.message.includes("gives each row two edges")
  );
  assert.throws(
    () => render_svg(plot(data(t), layer(text, bounds(col.v, col.w)), x(col.a), label(col.a))),
    (e) => !e.message.includes("replaces those rows")
  );
});

// An atom handed to `beside()` is named as it is written, and so is the example: every
// atom was shown by its `typeof`, so `color(col.a)` read `plot(data(df), object, …)`.
// The same block runs in all four bindings.
test("a page refusal names the atom it was given", () => {
  const t = { a: [1, 2], b: [3, 4], g: ["u", "v"] };
  const p = plot(data(t), point, x(col.a), y(col.b));
  // The sentence R, Python and Julia say for `page + atom`, in JavaScript's words:
  // it opens on what the atom belongs to and closes on where to write it.
  refuses(() => beside(p, p, color(col.g)),
    /`color\(\)` belongs to a plot, and `beside\(\)` arranges plots\. Write it into the plot it describes, before composing: `beside\(plot\(data\(df\), …, color\(…\)\), other_plot\)`/);
  refuses(() => beside(p, p, point), /`point` belongs to a plot/);
  // A mark with its transforms is named with its parts, as the other three name it
  // `bar * count`; it was `layer()`, which says nothing about which one.
  refuses(() => beside(p, p, layer(bar, count, proportion)),
    /`layer\(bar, count, proportion\)` belongs to a plot, and `beside\(\)` arranges plots\. Write it into the plot it describes, before composing: `beside\(plot\(data\(df\), …, layer\(bar, count, proportion\)\), other_plot\)`/);
  refuses(() => below(p, data(t)),
    /`data\(\)` belongs to a plot, and `below\(\)` arranges plots\. Write it into the plot it holds the table for, before composing: `below\(plot\(data\(df\), …\), other_plot\)`/);
});

// A position handed to `beside()` is named as it is written, `x()`, not the `coord_x()`
// it is held as. (JavaScript spells `/` as `below()`, so the unparenthesized page that
// R, Python and Julia test beside this has no JavaScript form.)
test("a position atom on a page is named as it is written", () => {
  const t = { a: [1, 2], b: [3, 4] };
  const p = plot(data(t), point, x(col.a), y(col.b));
  refuses(() => beside(p, p, x(col.a)),
    /`x\(\)` belongs to a plot, and `beside\(\)` arranges plots\. Write it into the plot it describes, before composing: `beside\(plot\(data\(df\), …, x\(…\)\), other_plot\)`/);
});

// An atom written after a facet draws as one written before it. In JavaScript the
// atoms of `plot()` are read in the order written, and a title is the whole plot's
// wherever it stands; R and Python, whose `+` binds before `|`, carry the atom with the
// facet to the same result. The same block runs in all four bindings.
test("an atom written after a facet draws as one written before it", () => {
  const t = { a: [1, 2], b: [3, 4], g: ["u", "v"] };
  const after = render_svg(plot(data(t), point, x(col.a), y(col.b), across(col.g), title("t")));
  const before = render_svg(plot(data(t), point, x(col.a), y(col.b), title("t"), across(col.g)));
  assert.equal(after, before);
});

// A facet splits the whole plot, so only what describes the whole plot follows
// it. A mark, a table, `style()` or any channel, positions included, written
// after `across()` or `down()` bound to the last layer alone, in silence; each is refused now,
// toward the place that says which layer it means. The same block runs in all
// four bindings.
test("a layer atom written after a facet is refused, toward its place", () => {
  const t = { a: [1, 2, 3, 4], b: [3, 4, 5, 6], g: ["u", "u", "v", "v"] };
  const p = [data(t), point, line, x(col.a), y(col.b)];
  refuses(() => plot(...p, across(col.g), color(col.g)),
    /`color\(\)` is written after `across\(col\.g\)`[\s\S]*Write `color\(\)` before the facet: after the mark it belongs to, or before the marks to reach every layer\./);
  refuses(() => plot(data(t), point, x(col.a), y(col.b), across(col.g), line),
    /Write `line` before the facet\./);
  refuses(() => plot(...p, across(col.g), data(t)), /`data\(\)` is written after `across\(col\.g\)`/);
  refuses(() => plot(...p, down(col.g), style({ color: "red" })),
    /`style\(\)` is written after `down\(col\.g\)`/);
  refuses(() => plot(data(t), point, y(col.b), across(col.g), x(col.a)),
    /`x\(\)` is written after `across\(col\.g\)`/);
  assert.equal(render_svg(plot(...p, color(col.g), across(col.g), title("t"))),
    render_svg(plot(...p, color(col.g), title("t"), across(col.g))));
});

// A number whose values are evenly spaced, as a measured grid's are, owns the
// distance between two values as a zone's slot, as a date does, so a grid draws
// one cell per row. A scatter's numbers do not, and rows that share a cell are
// refused toward `zone * mean`, which keys its cells by the grid's lines and
// draws. The same block runs in all four bindings.
test("a zone over an evenly spaced grid of numbers draws one cell per row", () => {
  const t = { east: [10, 20, 30, 10, 20, 30], north: [10, 10, 10, 20, 20, 20], height: [5, 7, 6, 8, 9, 7] };
  assert.ok(render_svg(plot(data(t), zone, x(col.east), y(col.north), color(col.height))).length > 0);
  refuses(() => render_svg(plot(data({ a: [1, 2.3, 7], b: [4, 4.7, 9] }), zone, x(col.a), y(col.b))),
    /a number whose values are evenly spaced/);
  const twice = { east: [...t.east, ...t.east], north: [...t.north, ...t.north],
    height: [...t.height, ...t.height.map((h) => h + 1)] };
  refuses(() => render_svg(plot(data(twice), zone, x(col.east), y(col.north), color(col.height))),
    /each cell's mean/);
  assert.ok(render_svg(plot(data(twice), layer(zone, mean), x(col.east), y(col.north), color(col.height))).length > 0);
});

// `data(rows)` takes an array of row objects, one per row: the three asynchronous-
// driver refusals and `query()`'s own tell the reader to pass their rows that way,
// and the table was then refused as not an object of columns. The rows are turned
// into the same columns, so the plot is the same bytes; a key a row lacks is missing.
test("data(rows) takes an array of row objects, as the query refusals advise", () => {
  const rows = [{ a: 1, b: 3 }, { a: 2, b: 4 }, { a: 3, b: 5 }];
  const fromRows = render_svg(plot(data(rows), point, x(col.a), y(col.b)));
  const fromColumns = render_svg(plot(data({ a: [1, 2, 3], b: [3, 4, 5] }), point, x(col.a), y(col.b)));
  assert.equal(fromRows, fromColumns);
  // The advice, followed: an asynchronous connection is refused toward `data(rows)`,
  // with the line that awaits the rows for each driver. A `mysql2` connection has a
  // `prepare()` as well, and was told only that the result "has no `.all()`".
  const pgClient = { query: () => Promise.resolve({ rows }) };
  const mysqlConnection = { prepare: () => Promise.resolve({}), query: () => Promise.resolve([rows, []]) };
  for (const con of [pgClient, mysqlConnection]) {
    refuses(() => render_svg(plot(query(con, "SELECT a, b FROM t"), point, x(col.a), y(col.b))),
      /`const \{ rows \} = await con\.query\(sql\)` with `pg`, `const \[rows\] = await con\.query\(sql\)` with `mysql2`, then `data\(rows\)`/);
  }
  refuses(() => data([]), /no rows/);
  refuses(() => data([1, 2]), /something other than rows/);
});

// --- A geographic table: GeoJSON, as `JSON.parse()` returns it -------------------
// `data()` turns it into one row for each position (`lon`, `lat`, `piece`, `altitude`
// and `id` when present, then the properties). The three files in py-pkg/gog/tests/geo
// are read by all four suites, and each compares the table its binding sends to the
// engine with the `.wire.json` written by hand beside it, so four implementations are
// held to one table. `data()` keeps the object as given, and `to_wire` turns it into
// that table, so these tests read what `to_wire` sends.
const GEO = new URL("../../../py-pkg/gog/tests/geo/", import.meta.url);
const readGeo = (file) => JSON.parse(fs.readFileSync(new URL(file, GEO), "utf8"));

test("data() reads each shared GeoJSON file into the shared table", () => {
  for (const f of ["regions", "routes", "places"]) {
    const geo = readGeo(`${f}.geojson`);
    const p = plot(data(geo, { name: "t" }), point, x(col.lon), y(col.lat));
    const sent = to_wire(p.frames.t, "t");
    const want = readGeo(`${f}.wire.json`);
    for (const part of ["floats", "strings"]) {
      assert.deepEqual(Object.keys(sent[part]).sort(), Object.keys(want[part]).sort(),
        `${f}.geojson sends its ${part} columns`);
      for (const [column, values] of Object.entries(want[part])) {
        assert.deepEqual(sent[part][column], values, `${f}.geojson column \`${column}\``);
      }
    }
    assert.deepEqual(sent.levels, {});
    assert.deepEqual(sent.dates, {});
  }
});

test("a GeoJSON object draws, binds once, and a table named like one stays a table", () => {
  const regions = readGeo("regions.geojson");
  assert.match(render_svg(plot(data(regions), zone, x(col.lon), y(col.lat), group(col.name), map())),
    /^<svg/);
  // One object written twice is one table, because the object is kept as given.
  const twice = plot(data(regions), zone, x(col.lon), y(col.lat), group(col.name),
    data(regions), point, x(col.lon), y(col.lat), map());
  assert.equal(Object.keys(twice.frames).length, 1);
  const bare = plot(data(JSON.parse('{"type": "Point", "coordinates": [1, 2]}'), { name: "p" }),
    point, x(col.lon), y(col.lat));
  const sent = to_wire(bare.frames.p, "p");
  assert.deepEqual([...Object.keys(sent.floats), ...Object.keys(sent.strings)], ["lon", "lat", "piece"]);
  // A column object, or an array of rows, with a `type` column stays a table.
  assert.deepEqual(to_wire(data({ type: ["a", "b"], n: [1, 2] }).fields.table, "c"),
    { floats: { n: [1, 2] }, strings: { type: ["a", "b"] }, levels: {}, dates: {} });
  assert.deepEqual(to_wire(data([{ type: "Point", n: 1 }]).fields.table, "r"),
    { floats: { n: [1] }, strings: { type: ["Point"] }, levels: {}, dates: {} });
  // The object is read as it stands when the plot is drawn, so a change made after
  // `data()` is refused there, naming the table.
  const later = JSON.parse('{"type": "Feature", "properties": {"a": 1}, ' +
    '"geometry": {"type": "Point", "coordinates": [1, 2]}}');
  const drawn = plot(data(later, { name: "later" }), point, x(col.lon), y(col.lat));
  later.properties.piece = "x";
  refuses(() => render_svg(drawn), /`later` has a property named `piece`/);
});

test("each geographic refusal names what would be lost and what to write", () => {
  const square = { type: "Polygon", coordinates: [[[0, 0], [4, 0], [4, 4], [0, 0]]] };
  const feature = (geometry, properties = { name: "a" }) => ({ type: "Feature", properties, geometry });
  const collection = (...features) => ({ type: "FeatureCollection", features });
  const line = { type: "LineString", coordinates: [[0, 0], [1, 1]] };
  refuses(() => data(collection(feature(square), feature(line))),
    /`data\(\)` holds 1 region \(Polygon or MultiPolygon\) and 1 line \(LineString or MultiLineString\), and one table holds one kind[\s\S]*`geo\.features = geo\.features\.filter\(\(f\) => \["Polygon", "MultiPolygon"\]\.includes\(f\.geometry\.type\)\)`/);
  refuses(() => data(collection(feature(square), feature(line), feature(line))),
    /holds 1 region \(Polygon or MultiPolygon\) and 2 lines \(LineString or MultiLineString\)/);
  refuses(() => data(collection(feature(square), feature(null))),
    /feature 2 of `data\(\)` has no geometry, so its properties would have no row\. Remove it first: `geo\.features = geo\.features\.filter\(\(f\) => f\.geometry\?\.coordinates\?\.length\)`/);
  refuses(() => data(collection(feature(null), feature(square), feature({ type: "Point", coordinates: [] }))),
    /2 features of `data\(\)` have no geometry \(the first is feature 1\)/);
  refuses(() => data(collection(feature(square, { piece: "x" }))),
    /`data\(\)` has a property named `piece`, and the table gog makes from it has a column `piece` of its own \(one label for each ring, line or place\)\. Rename the property first, as in `for \(const f of geo\.features\) \{ f\.properties\.piece_name = f\.properties\.piece; delete f\.properties\.piece; \}`/);
  // `altitude` and `id` are gog's own only when gog makes them.
  const id = { ...feature(square, { id: "x" }), id: "A" };
  refuses(() => data(collection(id)), /has a property named `id`[\s\S]*\(each feature's `id`\)/);
  data(collection(feature(square, { id: "x", altitude: 3 })));
  refuses(() => data(collection(feature(square, { tags: [1, 2] }))),
    /property `tags` of `data\(\)` holds an array in feature 1, not one value/);
  refuses(() => data(collection(feature(square, { code: 1 }), feature(square, { code: "1A" }))),
    /property `code` of `data\(\)` holds numbers in some features and text in others \(features 1 and 2\)/);
  refuses(() => data(collection({ ...feature(square), id: 1 }, { ...feature(square), id: "b" })),
    /`id` of `data\(\)` holds numbers in some features and text in others/);
  refuses(() => data(collection(feature({ type: "Point", coordinates: [1] }))),
    /feature 1 of `data\(\)` has a position that is not two or three numbers/);
  refuses(() => data({ type: "FeatureCollection" }), /has `type` FeatureCollection but no array of `features`/);
  refuses(() => data(collection(square)), /item 1 of the features of `data\(\)` is not a Feature/);
  const named = (name) => ({ ...collection(feature(square)), crs: { type: "name", properties: { name } } });
  refuses(() => data(named("urn:ogc:def:crs:EPSG::3857")),
    /`data\(\)` names its coordinate system as `urn:ogc:def:crs:EPSG::3857`, not longitude and latitude in degrees[\s\S]*`ogr2ogr -t_srs EPSG:4326/);
  data(named("urn:ogc:def:crs:OGC:1.3:CRS84"));
  data(named("EPSG:4326"));
  refuses(() => data({ type: "GeometryCollection", geometries: [{ type: "Point", coordinates: [0, 0] }] }),
    /feature 1 of `data\(\)` is a GeometryCollection/);
  // A type in another case, a geometry with no positions, and one Feature (whose
  // directions act on the Feature itself, which has no `features`).
  refuses(() => data({ type: "FeatureCollection", features: [{ type: "Feature", properties: {},
    geometry: { type: "polygon", coordinates: [[[0, 0], [1, 0], [1, 1], [0, 0]]] } }] }),
  /is a polygon, which is not one of the six geometry types gog reads/);
  refuses(() => data({ type: "FeatureCollection", features: [{ type: "Feature", properties: {},
    geometry: { type: "MultiPolygon", coordinates: [[]] } }] }),
  /feature 1 of `data\(\)` has a geometry with no positions/);
  refuses(() => data({ type: "Feature", properties: { a: 1 }, geometry: null }),
    /`data\(\)` is a Feature with no geometry, so there is nothing to draw/);
  refuses(() => data({ type: "Feature", properties: { piece: 1 },
    geometry: { type: "Point", coordinates: [1, 2] } }),
  /as in `geo\.properties\.piece_name = geo\.properties\.piece; delete geo\.properties\.piece;`/);
  refuses(() => data("counties.shp"),
    /`data\("counties\.shp"\)` is the name of a file, and `data\(\)` takes a table already in your session\. Convert it to GeoJSON first[\s\S]*`data\(JSON\.parse\(fs\.readFileSync\("counties\.geojson", "utf8"\)\)\)`/);
  refuses(() => data("x.geojson"),
    /Read the file first, as in `data\(JSON\.parse\(fs\.readFileSync\("x\.geojson", "utf8"\)\)\)`/);
});

// An invented table name gives way to one the reader wrote: an unnamed table followed
// by `data(df, { name: "data" })` was refused as two tables with one name, while the
// other order drew. The invented name moves, as it does on a page. The same block runs
// in all four bindings.
test("an invented table name gives way to one the reader wrote", () => {
  const a = { year: [1, 2, 3], sales: [4, 5, 6] };
  const b = { year: [4, 5], sales: [7, 8] };
  const moved = render_svg(plot(data(a), line, x(col.year), y(col.sales), data(b, { name: "data" }), point));
  const named = render_svg(plot(data(a, { name: "data2" }), line, x(col.year), y(col.sales),
    data(b, { name: "data" }), point));
  assert.equal(moved, named);
});

// An expression in a channel is refused with direction: `col.gdp / 1000` was `NaN`,
// which reached the atom as "Got number". A column in a string still reads as the
// accessor. The same block runs in all four bindings.
test("an expression in a channel is refused with direction", () => {
  refuses(() => x(col.gdp / 1000), /not an expression[\s\S]*Compute the column in JavaScript first/);
  assert.equal(`${col.gdp}`, "col.gdp");
});

// A second column in a channel is refused with direction: `group(col.continent,
// col.country)` reached `scale` and was told only that a scale needs a string. It is
// sent to a channel every mark takes, `color` (and `color` to `shape` on a point or
// `pattern` on a line or a bar), or to a facet, and a scale's name in second place
// still works. The same block runs in all four bindings.
test("a second column in a channel is refused with direction", () => {
  refuses(() => group(col.continent, col.country),
    /`group\(\)` takes one column, so `col\.country` cannot come second[\s\S]*keep `group\(col\.continent\)` and give `col\.country` a channel of its own, such as `color\(col\.country\)`[\s\S]*`across\(plot, facet\(col\.country\)\)`/);
  refuses(() => color(col.continent, col.era), /`shape\(col\.era\)` on a point, or `pattern\(col\.era\)` on a line/);
  assert.equal(x(col.gdp, "log").fields.scale, "log");
});

// A blank numeric cell is a missing value: gog_table()'s reader read it as 0, and an
// `NA` turned the column into text. R's read.csv, the reference, reads the empty cell
// and `NA` as missing; a text column keeps its text. A cell of nothing but spaces is
// blank too: R read it as missing while this read the column as text, so one file drew
// two pictures. ` NA ` is not `NA`, in R or here. The same block runs in all four
// bindings.
test("a blank numeric cell is a missing value", async () => {
  const { columns } = await import("../src/tables.js");
  const cols = columns([["a", "b", "c", "d"], ["1", "x", "1", "1"], ["", "", " ", " NA "],
    ["NA", "z", "3", "3"], ["4", "w", "4", "4"]]);
  assert.deepEqual(cols.a, [1, null, null, 4]);
  assert.deepEqual(cols.b, ["x", "", "z", "w"]);
  assert.deepEqual(cols.c, [1, null, 3, 4]);
  assert.deepEqual(cols.d, ["1", " NA ", "3", "4"]);
});

// R's read.csv, the reference, reads a column of only TRUE, FALSE, T and F (a blank or
// `NA` missing) as R's TRUE and FALSE, so gog_table() reads it as JavaScript's true and
// false (ruled 2026-12-03). `true` and `TRUE ` are not R's spellings, so those columns
// stay text, and a column of 1 and 0 stays numbers. The same block runs in all four
// bindings.
test("a column of TRUE and FALSE is read as true and false, as R reads it", async () => {
  const { columns } = await import("../src/tables.js");
  const cols = columns([["a", "b", "c", "d", "e"], ["TRUE", "T", "true", "TRUE", "1"],
    ["FALSE", "F", "false", "TRUE ", "0"], ["NA", "TRUE", "true", "FALSE", "1"],
    ["", "F", "false", "FALSE", "0"]]);
  assert.deepEqual(cols.a, [true, false, null, null]);
  assert.deepEqual(cols.b, [true, false, true, false]);
  assert.deepEqual(cols.c, ["true", "false", "true", "false"]);
  assert.deepEqual(cols.d, ["TRUE", "TRUE ", "FALSE", "FALSE"]);
  assert.deepEqual(cols.e, [1, 0, 1, 0]);
  const svg = render_svg(plot(data({ g: cols.a, v: [1, 2, 3, 4] }), point, x(col.v), y(col.v),
    color(col.g), palette({ false: "gray", true: "darkorange" })));
  assert.ok(svg.includes(">true</text>") && svg.includes(">false</text>"));
});

// Messages that pointed the wrong way point at a spelling that draws: the missing-value
// drop says it reaches every layer of its table, a density on the axis it draws is sent
// to the axis it reads, a border on a flow's bands is sent to the strata, and a second
// column in a facet word is sent to the crossing. A bare count where the options go was
// dropped in silence. The same block runs in all four bindings.
test("four messages point at a spelling that draws", () => {
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data({ x: [1, 2, null, 4], y: [1, 2, 3, 4] }, { name: "gaps" }),
      point, x(col.x), y(col.y)));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(said.includes("left out of every layer drawn from `gaps`")
    && !said.includes("other plotting tools"), said);
  // A density with its column on `y` lies on its side (2026-11-15), as
  // `bar * bin` does: the estimate on `x`, the column turned up `y`. Turned, it
  // does not bend into `polar()`.
  const spread = { v: [1, 2, 2, 3, 3, 4] };
  const side = render_svg(plot(data(spread, { name: "spread" }), layer(line, density), y(col.v)));
  assert.ok(/rotate\(-90[^>]*>V<\/text>/.test(side) && !/rotate\(-90[^>]*>Density<\/text>/.test(side),
    "a density on y lies on its side");
  refuses(() => render_svg(plot(data(spread, { name: "spread" }), layer(line, density), y(col.v),
    polar())), /`line \* density \+ x\(v\) \+ polar\(\)`/);
  const stages = { stage_a: ["p", "p", "q"], stage_b: ["u", "v", "u"] };
  refuses(() => render_svg(plot(data(stages, { name: "stages" }),
    layer(ribbon, flow(col.stage_a, col.stage_b)), style({ border_color: "white" }))),
    /`zone \* flow\(<a>, <b>\) \+ style\(border_color = "white"\)`/);
  refuses(() => across(col.stage_a, col.stage_b),
    /split each way: `across\(col\.stage_a\), down\(col\.stage_b\)`/);
  refuses(() => down(col.stage_a, 3), /`down\(col\.stage_a, \{ wrap: 3 \}\)`/);
});

// A column two tables share is one set of categories: each table's `k` was ordered on
// its own, so `shape(k)` drew the second table's `c` and `d` in the first table's
// circle and square under a key of `a` and `b`, and `color(k)` colored four and keyed
// two. The same block runs in all four bindings.
test("a column two tables share is one set of categories", () => {
  const ta = { x: [1, 2], y: [1, 2], k: ["a", "b"] };
  const tb = { x: [3, 4], y: [3, 4], k: ["c", "d"] };
  const both = (channel) => render_svg(plot(
    data(ta, { name: "ta" }), point, x(col.x), y(col.y), channel(col.k),
    data(tb, { name: "tb" }), point, x(col.x), y(col.y), channel(col.k)));
  for (const svg of [both(color), both(shape)]) {
    for (const k of ["a", "b", "c", "d"]) assert.ok(svg.includes(`>${k}</text>`), `the key lists ${k}`);
  }
  assert.equal(both(shape).split("<polygon").length - 1, 4, "`c` and `d` take their own glyphs");
});

// Each `show()` writes its own file. The name counted the plot's layers, so two
// one-layer plots shown in one run shared a path and the second overwrote the
// first. JavaScript alone names the file itself; the other three bindings display
// in a notebook or take a fresh temporary file.
test("each show() writes its own file", () => {
  const first = show(plot(data({ a: [1, 2], b: [3, 4] }, { name: "first" }), point, x(col.a), y(col.b)));
  const second = show(plot(data({ a: [5, 6], b: [7, 8] }, { name: "second" }), point, x(col.a), y(col.b)));
  try {
    assert.notEqual(first, second);
    assert.ok(fs.existsSync(first) && fs.existsSync(second));
    assert.notEqual(fs.readFileSync(first, "utf8"), fs.readFileSync(second, "utf8"));
  } finally {
    for (const f of [first, second]) fs.rmSync(f, { force: true });
  }
});

// In a notebook run by tslab, the JavaScript kernel, `show()` puts the plot
// under the cell, as R, Python and Julia notebooks do by themselves, and writes
// no file. tslab sets `globalThis.__tslab__` while it runs a cell and answers
// its `require("tslab")` with its own module; this stands in for both.
test("in a tslab notebook, show() draws under the cell and writes no file", () => {
  const shown = [];
  const tmp = fs.mkdtempSync(nodePath.join(os.tmpdir(), "gog-show-"));
  const before = { tmp: process.env.TMPDIR, tslab: globalThis.__tslab__ };
  globalThis.__tslab__ = {
    require: (name) => (name === "tslab" ? { display: { html: (html) => shown.push(html) } } : null),
  };
  process.env.TMPDIR = tmp;
  try {
    const answer = show(plot(data({ a: [1, 2], b: [3, 4] }, { name: "cell" }), point, x(col.a), y(col.b)));
    assert.equal(answer, undefined, "nothing for the notebook to print under the plot");
    assert.equal(shown.length, 1, "one plot under the cell");
    assert.match(shown[0], /^<div class="gog-plot" id="gog-/);
    assert.ok(shown[0].includes("<svg") && shown[0].includes('<script type="module">'), "the drawing and its buttons");
    assert.deepEqual(fs.readdirSync(tmp), [], "no file written");
  } finally {
    if (before.tslab === undefined) delete globalThis.__tslab__;
    else globalThis.__tslab__ = before.tslab;
    if (before.tmp === undefined) delete process.env.TMPDIR;
    else process.env.TMPDIR = before.tmp;
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  // Outside a notebook it writes the page again.
  const page = show(plot(data({ a: [1, 2], b: [3, 4] }, { name: "script" }), point, x(col.a), y(col.b)));
  try {
    assert.ok(fs.existsSync(page));
  } finally {
    fs.rmSync(page, { force: true });
  }
});

// `npx grammar-of-graphics jupyter` writes the JavaScript kernel itself: `node`
// and the full path of the folder's tslab, in the folder Jupyter reads kernels
// from. `tslab install` writes the command `tslab`, a batch file on Windows that
// VS Code cannot start (`spawn EINVAL`), and a command only after a global
// install, which needs `sudo` with nodejs.org's Node on a Mac.
test("the jupyter command finds Jupyter's kernel folder by Jupyter's own rule", () => {
  const home = "/home/reader";
  assert.equal(jupyterDataDir({ JUPYTER_DATA_DIR: "/set/here" }, "darwin", home), "/set/here");
  assert.equal(jupyterDataDir({}, "darwin", home), nodePath.join(home, "Library", "Jupyter"));
  assert.equal(jupyterDataDir({ JUPYTER_PLATFORM_DIRS: "1" }, "darwin", home),
    nodePath.join(home, "Library", "Application Support", "jupyter"));
  assert.equal(jupyterDataDir({}, "linux", home), nodePath.join(home, ".local", "share", "jupyter"));
  assert.equal(jupyterDataDir({ XDG_DATA_HOME: "/xdg" }, "linux", home), nodePath.join("/xdg", "jupyter"));
  assert.equal(jupyterDataDir({ APPDATA: "C:\\Users\\r\\AppData\\Roaming" }, "win32", "C:\\Users\\r"),
    "C:\\Users\\r\\AppData\\Roaming\\jupyter");
  assert.equal(jupyterDataDir({ APPDATA: "C:\\A", LOCALAPPDATA: "C:\\L", JUPYTER_PLATFORM_DIRS: "true" }, "win32", "C:\\Users\\r"),
    "C:\\L\\jupyter");
});

test("the jupyter command writes a kernel that starts the folder's tslab with node", () => {
  const work = fs.mkdtempSync(nodePath.join(os.tmpdir(), "gog-kernel-"));
  const jupyterData = nodePath.join(work, "jupyter-data");
  const cli = fileURLToPath(new URL("../bin/grammar-of-graphics.js", import.meta.url));
  const run = (cwd) => spawnSync(process.execPath, [cli, "jupyter"], {
    cwd, encoding: "utf8", env: { ...process.env, JUPYTER_DATA_DIR: jupyterData },
  });
  try {
    // No tslab in the folder: refused, with what to install, and nothing written.
    const empty = nodePath.join(work, "empty");
    fs.mkdirSync(empty);
    const none = run(empty);
    assert.equal(none.status, 1);
    assert.match(none.stderr, /npm install tslab grammar-of-graphics/);
    assert.ok(!fs.existsSync(jupyterData));

    // A folder holding tslab, as `npm install tslab` leaves it.
    const folder = nodePath.join(work, "notebooks");
    const tslab = nodePath.join(folder, "node_modules", "tslab");
    fs.mkdirSync(nodePath.join(tslab, "bin"), { recursive: true });
    fs.writeFileSync(nodePath.join(tslab, "package.json"), JSON.stringify({ name: "tslab", bin: { tslab: "bin/tslab" } }));
    fs.writeFileSync(nodePath.join(tslab, "bin", "tslab"), "");
    const made = run(folder);
    assert.equal(made.status, 0, made.stderr);
    const file = nodePath.join(jupyterData, "kernels", KERNEL_NAME, "kernel.json");
    const spec = JSON.parse(fs.readFileSync(file, "utf8"));
    assert.equal(spec.display_name, "JavaScript");
    assert.equal(spec.language, "javascript");
    assert.deepEqual(spec.argv.slice(1), [
      fs.realpathSync(nodePath.join(tslab, "bin", "tslab")), "kernel", "--config-path", "{connection_file}", "--js",
    ]);
    assert.match(nodePath.basename(spec.argv[0]), /^node(\.exe)?$/, "started by node, never by a batch file");
    assert.match(made.stdout, /Made the JavaScript kernel/);
    assert.match(run(folder).stdout, /Replaced the JavaScript kernel/, "a second run replaces it");
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

test("the jupyter command answers its usage, and refuses a command it does not have", () => {
  const out = [];
  const err = [];
  assert.equal(jupyterMain([], (s) => out.push(s), (s) => err.push(s)), 0);
  assert.match(out.join(""), /npx grammar-of-graphics jupyter/);
  assert.equal(jupyterMain(["notebook"], (s) => out.push(s), (s) => err.push(s)), 1);
  assert.match(err.join(""), /`notebook` is not a command here/);
});

// What `repel` could not separate is said once per layer, naming the panels: a
// faceted plot printed one unnamed line per panel. The same block runs in all four
// bindings.
test("a crowded repel is said once and names its panels", () => {
  const crowd = {
    x: [...Array(200).fill(5), 1, 9], y: [...Array(200).fill(5), 1, 9],
    n: [...Array.from({ length: 200 }, (_, i) => `a rather long label, number ${i + 1}`), "p", "q"],
    side: [...Array(200).fill("busy"), "calm", "calm"],
  };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try {
    render_svg(plot(data(crowd, { name: "crowd" }), layer(text, repel), x(col.x), y(col.y),
      label(col.n), across(col.side)));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(said.includes("in 1 of 2 panels: `busy` (") && !said.includes("`calm`"), said);
});

// Seen from below, a cube's floor is numbered along its outline, not across the data:
// the floor edges nearest the camera run through the middle of the picture from below,
// and at `tilt = -25` their numbers sat on the points. The same block runs in all four
// bindings.
test("seen from below, a cube is numbered along its outline", () => {
  const svg = render_svg(plot(data({ a: [1, 2, 3, 4, 5], b: [5, 4, 3, 2, 1], c: [2, 4, 1, 5, 3] }),
    point, x(col.a), y(col.b), z(col.c), space({ tilt: -25 })));
  const dots = [...svg.matchAll(/<circle cx="([0-9.]+)" cy="([0-9.]+)"/g)].map((m) => [+m[1], +m[2]]);
  const frame = svg.split('paint-order="stroke"')[1].split("</g>")[0];
  const labels = [...frame.matchAll(/<text x="([0-9.-]+)" y="([0-9.-]+)"/g)].map((m) => [+m[1], +m[2]]);
  const xs = dots.map((d) => d[0]), ys = dots.map((d) => d[1]);
  const inside = labels.filter(([lx, ly]) =>
    lx > Math.min(...xs) && lx < Math.max(...xs) && ly > Math.min(...ys) && ly < Math.max(...ys));
  assert.ok(labels.length > 0 && inside.length === 0, `${inside}`);
});

// A cube's numbers read on a dark panel: they were written in the dark defaults
// whatever `theme({ background })` said, dark on dark. The same block runs in all four
// bindings.
test("a cube's labels read on a dark panel", () => {
  const svg = render_svg(plot(data({ a: [1, 2, 3], b: [3, 1, 2], c: [2, 3, 1] }),
    point, x(col.a), y(col.b), z(col.c), theme({ background: "black" })));
  const frame = svg.split('paint-order="stroke"')[1].split("</g>")[0];
  const inks = new Set([...frame.matchAll(/fill="(#[0-9a-f]+)"/g)].map((m) => m[1]));
  assert.deepEqual([...inks], ["#ffffff"]);
});

// A layer that stands still in a played plot is drawn once where that keeps its place
// in the order: written before every played layer, once under the moments. It was
// copied into every moment. The same block runs in all four bindings.
test("a still layer is drawn once in a played plot", () => {
  const t = { x: [1, 2, 3, 4], y: [1, 2, 3, 4], year: [1957, 1957, 1962, 1962] };
  const svg = render_svg(plot(data(t), rule, y(col.y), point, x(col.x), y(col.y), play(col.year)));
  const rules = svg.split("\n").filter((l) => l.includes("<line") && l.includes(" stroke=")).length;
  assert.equal(rules, 4);
});

// A ramped stroke is drawn as runs of one color: a numeric `color` that does not change
// along a route is one polyline, where it was a `<line>` per segment whose caps
// overlapped at every vertex. The same block runs in all four bindings.
test("a ramped stroke is drawn as runs of one color", () => {
  const t = {
    x: [1, 2, 3, 4, 1, 2, 3, 4], y: [1, 3, 2, 4, 2, 4, 3, 5],
    g: ["a", "a", "a", "a", "b", "b", "b", "b"], band: [1, 1, 1, 1, 2, 2, 2, 2],
  };
  const lines = render_svg(plot(data(t), path, x(col.x), y(col.y), group(col.g), color(col.band))).split("\n");
  // A data segment carries its own cap; the legend's divider does not.
  assert.equal(lines.filter((l) => l.includes("<line") && l.includes("stroke-linecap=")).length, 0);
  assert.equal(lines.filter((l) => l.includes("<polyline")).length, 2);
});

// A plot too small for what is drawn around its panel is refused: 60 px of width drew a
// panel -9 px wide with no message. The same block runs in all four bindings.
test("a plot too small for its axes is refused", () => {
  refuses(() => render_svg(plot(data({ x: [1, 20000], y: [1, 80] }), point, x(col.x), y(col.y),
    theme({ width: 60 }))), /with no room to draw in/);
});

// A line whose every series has one row draws nothing, so it is refused: one row per color
// drew an empty panel under a legend. The same block runs in all four bindings.
test("a line with one row per series is refused", () => {
  refuses(() => render_svg(plot(data({ n: [1, 2, 3], m: [4, 6, 5], g: ["p", "q", "r"] }), line,
    x(col.n), y(col.m), color(col.g))), /every series has one, so nothing would be drawn/);
});

// A surface takes `quantile` beside `bin`, as it takes the other five reductions and as
// a 3-D `bar` and a `zone` take it. The same block runs in all four bindings.
test("a surface takes quantile", () => {
  const grid = {
    a: Array.from({ length: 20 }, (_, i) => (i % 5) + 1),
    b: Array.from({ length: 20 }, (_, i) => Math.floor(i / 5) + 1),
    v: Array.from({ length: 20 }, (_, i) => (i + 1) % 7),
  };
  assert.match(render_svg(plot(data(grid), layer(surface, bin, quantile(0.9)),
    x(col.a), y(col.b), z(col.v))), /^<svg /);
});

// The engine reads its request from a file, never from `spawnSync`'s `input`. On
// macOS that pipe can deliver every byte and never the end of it, so the engine
// waited for the end of its input and node waited for the engine: the book's
// parity run hung that way for 44 minutes and again for 20. The file lives in a
// directory of its own and must not outlive the call.
test("the engine reads its request from a file that does not outlive the call", () => {
  const source = fs.readFileSync(new URL("../src/render.js", import.meta.url), "utf8");
  assert.doesNotMatch(source, /\binput\s*:/,
    "no engine call hands its request to spawnSync's `input`");
  const before = process.env.TMPDIR;
  const tmp = fs.mkdtempSync(`${os.tmpdir()}/gog-request-`);
  process.env.TMPDIR = tmp;
  try {
    const svg = render_svg(plot(data({ a: [1, 2, 3], b: [3, 1, 2] }), point, x(col.a), y(col.b)));
    assert.match(svg, /^<svg /);
    assert.throws(() => render_svg(plot(data({ a: [1, 2] }), point, x(col.a), y(col.nope))),
      GogError);
    assert.deepEqual(fs.readdirSync(tmp), [],
      "the request's file is removed after the call, whether the engine drew or refused");
  } finally {
    if (before === undefined) delete process.env.TMPDIR;
    else process.env.TMPDIR = before;
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

// Two blocks of one plot share no id. Ids come from the drawing, and a page
// resolves an id against the whole document, so the same plot twice on one page,
// or in two notebooks JupyterLab holds in one document, shared its clips and
// textures: the second plot's controls landed on the first, and the second copy
// drew with the first's. Each block names them after itself; `render_svg()`
// stays one file.
test("two blocks of one plot share no id", () => {
  const p = plot(data({ g: ["a", "b"], v: [1, 2] }), bar, x(col.g), y(col.v), pattern(col.g));
  const svgOf = (h) => /<svg[\s\S]*<\/svg>/.exec(h)[0];
  const ids = (s) => [...s.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
  const refs = (s) => [...s.matchAll(/url\(#([^)]+)\)/g)].map((m) => m[1]);
  const [ha, hb] = [html_block(p), html_block(p)];
  const idOf = (h) => /<div class="gog-plot" id="([^"]+)"/.exec(h)?.[1];
  if (idOf(ha)) assert.notEqual(idOf(ha), idOf(hb), "each block has its own container");
  const [a, b] = [svgOf(ha), svgOf(hb)];
  assert.ok(ids(a).length > 0, "the premise: a textured bar mints ids");
  assert.ok(ids(a).every((i) => !ids(b).includes(i)), "two blocks of one plot share an id");
  for (const s of [a, b]) {
    assert.ok(refs(s).every((r) => ids(s).includes(r)), "a reference left its own block");
  }
  assert.equal(render_svg(p), render_svg(p), "render_svg() stays one file");
});

test("a width puts an edge at zero, and the largest value gets a bin of its own", () => {
  // Edges from the smallest value would put 39.6 and 44 in one bin, 39.6 to
  // 44.6; folded into the last bin, 35 would share 34's bar.
  const bars = (svg) =>
    svg.split("\n").filter((l) => l.includes("<rect") && l.includes("fill-opacity")).length;
  assert.equal(bars(render_svg(plot(data({ v: [39.6, 44, 82.6] }), layer(bar, bin({ width: 5 })), x(col.v)))), 3);
  assert.equal(bars(render_svg(plot(data({ v: [34, 35] }), layer(bar, bin({ width: 1 })), x(col.v)))), 2);
});

test("group splits a bar's or a point's statistic, and a bare one is refused", () => {
  // `color` without the color: what a statistic gathers, or what `dodge` and
  // `stack` arrange. A bare one changes nothing. The same block runs in all four.
  const t = { cont: ["A", "A", "A", "B", "B", "B"], era: ["p", "q", "q", "p", "q", "p"], v: [1, 2, 4, 3, 4, 5] };
  const bars = (svg) =>
    svg.split("\n")
      .filter((l) => l.includes("<rect") && l.includes("fill-opacity") && !l.includes(" rx="))
      .map((l) => l.replace(/ (fill|stroke)="[^"]*"/g, ""));
  const grouped = render_svg(plot(data(t, { name: "t" }), layer(bar, mean, dodge), x(col.cont), y(col.v), group(col.era)));
  const colored = render_svg(plot(data(t, { name: "t" }), layer(bar, mean, dodge), x(col.cont), y(col.v),
    color(col.era, { legend: false })));
  assert.equal(bars(grouped).length, 4, "group should dodge one mean per era: four bars");
  assert.deepEqual(bars(grouped), bars(colored), "group should place the bars where color does");
  assert.equal(new Set(grouped.match(/fill="#[0-9a-f]{6}" fill-opacity/g)).size, 1, "group separates, it does not color");
  const points = render_svg(plot(data(t, { name: "t" }), layer(point, mean), x(col.cont), y(col.v), group(col.era)));
  assert.equal(points.split("<circle").length - 1, 4, "point * mean + group(era) should draw four points");
  for (const mark of [bar, point]) {
    refuses(() => render_svg(plot(data(t, { name: "t" }), mark, x(col.cont), y(col.v), group(col.era))),
      /would change nothing/);
  }
  // Piled, the parts share one fill, so they are parted by a line in the panel color.
  const pile = render_svg(plot(data(t, { name: "t" }), layer(bar, count, stack), x(col.cont), group(col.era)));
  assert.equal(pile.split('stroke="#f5f5f8"').length - 1, 4, "a group-only pile parts its four pieces");
  const band = render_svg(plot(data(t, { name: "t" }), layer(area, sum, stack), x(col.cont), y(col.v), group(col.era)));
  assert.equal((band.match(/<polyline[^>]*stroke="#f5f5f8"/g) ?? []).length, 1, "a group-only stacked area traces its seam");
});

test("a brushed bar keeps its width, and a stacked bar's measure is refused", () => {
  // The writer measures the whole share and each pass draws its side. On a
  // stacked bar the measure is a running total. The same block runs in all four.
  const t = { g: ["A", "A", "B", "B", "C", "C"], c: ["p", "q", "p", "q", "p", "q"], v: [1, 2, 3, 4, 5, 6] };
  const rects = (svg) =>
    svg.split("\n")
      .filter((l) => l.includes("<rect") && l.includes("fill-opacity") && !l.includes(" rx="))
      .map((l) => /x="[^"]*" y="[^"]*" width="[^"]*" height="[^"]*"/.exec(l)[0])
      .sort();
  const parts = [data(t, { name: "t" }), layer(bar, dodge), x(col.g), y(col.v), color(col.c)];
  const brushed = render_svg(plot(...parts, brush(col.v, { at: [2.5, 4.5] })));
  assert.ok(brushed.includes("<g opacity="), "a brushed bar should dim the rest");
  assert.deepEqual(rects(brushed), rects(render_svg(plot(...parts))), "a brush should not move or resize a bar");
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(bar, stack), x(col.g), y(col.v), color(col.c),
    brush(col.v, { at: [2.5, 4.5] }))), /running total/);
});

test("an axis holds one kind of number, and two tallies share one", () => {
  // A histogram's counts and a density curve have no scale in common, so the
  // pair is refused toward two plots, or toward the bins drawn as a density.
  // `bin * density` and `density` both draw densities and share the axis, and
  // the kernel's settings are refused after `bin`. The same block runs in all four.
  const t = { v: [1, 2, 2, 3, 3, 3, 4, 4, 5] };
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(bar, bin), layer(line, density), x(col.v))),
    /An axis holds one kind of number[\s\S]*`bar \* bin \* density`/);
  assert.ok(render_svg(plot(data(t, { name: "t" }), layer(bar, bin), layer(line, bin), x(col.v))).includes("<svg"),
    "two tallies should share their axis");
  assert.ok(render_svg(plot(data(t, { name: "t" }), layer(bar, bin, density), layer(line, density), x(col.v)))
    .includes(">Density</text>"), "the bins drawn as a density should share the curve's axis");
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(bar, bin, density(2)), x(col.v))),
    /reads the bins/);
});

test("a reading's own color is a mapping, and a written name over a table's column draws with a note", () => {
  // A color the reading fills by itself is a mapping, so setting it too is
  // refused; a name the transform writes means the transform's column even when
  // the table holds one by that name. The same block runs in all four.
  const t = { gdp: [1, 2, 3, 1.5, 2.5, 3.5], life: [4, 5, 6, 4.5, 5.5, 6.5],
              g: ["a", "b", "a", "b", "a", "b"], count: [9, 9, 9, 9, 9, 9] };
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(zone, bin), x(col.gdp), y(col.life),
    style({ color: "black" }))), /maps color to its `count` by itself/);
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let svg;
  try {
    svg = render_svg(plot(data(t, { name: "t" }), layer(bar, count), x(col.g), y(col.count)));
  } finally {
    process.stderr.write = write;
  }
  assert.ok(svg.includes("<svg") && said.includes("not your table's `count` column"),
    `a tally named over a table's own count should draw with a note: ${said}`);
});

test("a written column is judged by its channel, and a tree's distance axis takes its name", () => {
  // A column a transform writes is a column: a tally sizes its points and writes
  // its count on each bar, a pair not drawn yet is refused as not built, never as
  // a misspelling, and a cluster tree's distance axis takes its name. The same
  // block runs in all four.
  const t = { food: ["rice", "rice", "rice", "oats"],
              nutrient: ["iron", "protein", "zinc", "iron"],
              amount: [0.8, 2.7, 1.8, 3.4] };
  let svg = render_svg(plot(data(t, { name: "t" }), layer(point, count), x(col.food), size(col.count)));
  const r = [...svg.matchAll(/<circle[^>]* r="([0-9.]+)"/g)].map((m) => Number(m[1]));
  assert.ok(r.length >= 2 && r[0] > r[1], `rice, counted three times, should get the larger point: ${r}`);
  svg = render_svg(plot(data(t, { name: "t" }), layer(bar, count), x(col.food),
    layer(text, count), label(col.count)));
  assert.ok(svg.includes(">3<") && svg.includes(">1<"), "each bar's count should be written on it");
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(zone, partition(col.food, col.nutrient)),
    x(col.amount), color(col.name))), /Color by a level of the hierarchy instead/);
  svg = render_svg(plot(data(t, { name: "t" }), layer(text, partition(col.food, col.nutrient)),
    x(col.amount), label(col.depth)));
  assert.ok(svg.includes('fill-opacity="1.000">1<') && svg.includes('fill-opacity="1.000">2<')
    && !svg.includes(">1.5<"), "each node should print its ring's number");
  svg = render_svg(plot(data(t, { name: "t" }), layer(zone, partition(col.food, col.nutrient)),
    x(col.amount), color(col.depth)));
  assert.ok(!svg.includes("-ramp") && svg.includes(">Depth<"),
    "a sunburst colored by its ring should have one swatch per ring");
  const pantry = { food: ["rice", "rice", "oats", "oats", "beans", "beans"],
                   nutrient: ["iron", "protein", "iron", "protein", "iron", "protein"],
                   amount: [0.8, 2.7, 1.8, 3.4, 2.1, 8.5] };
  svg = render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food), y(col.distance)));
  assert.ok(svg.includes("<polyline"), "a cluster tree should draw with its distance axis named");
});

test("a number of your table is refused on rows a transform replaced", () => {
  // After a tally there is one row per food, which holds no `amount`. The column
  // the statistic reads still sizes each mean, and a category is still carried.
  // The same block runs in all four.
  const t = { food: ["rice", "rice", "rice", "oats"],
              nutrient: ["iron", "protein", "zinc", "iron"],
              amount: [0.8, 2.7, 1.8, 3.4] };
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(point, count), x(col.food),
    size(col.amount))), /which have no `amount`[\s\S]*one row for each `food`, holding its count/);
  let svg = render_svg(plot(data(t, { name: "t" }), layer(point, mean), x(col.food), y(col.amount),
    size(col.amount)));
  const r = [...svg.matchAll(/<circle[^>]* r="([0-9.]+)"/g)].map((m) => Number(m[1]));
  assert.ok(r.length >= 2 && r[0] < r[1], `the column a mean reads should size each mean, oats the larger: ${r}`);
  svg = render_svg(plot(data(t, { name: "t" }), layer(point, count), x(col.food), color(col.nutrient)));
  assert.ok(svg.includes("<circle"), "a category beside a tally should still draw");
});

test("a text prints a summary, upright or on its side", () => {
  // Under `text * mean`, `label(v)` prints each group's mean, and a text that
  // counts or summarizes beside horizontal bars groups by the category on `y`,
  // as the bars do. The same block runs in all four.
  const s = { g: ["a", "a", "b"], v: [1.25, 3.25, 7] };
  let svg = render_svg(plot(data(s, { name: "t" }), layer(bar, mean), x(col.g), y(col.v),
    layer(text, mean), label(col.v)));
  assert.ok(svg.includes(">2.25<") && svg.includes(">7<"), "each bar's mean should be printed on it");
  svg = render_svg(plot(data(s, { name: "t" }), layer(bar, count), y(col.g),
    layer(text, count), label(col.count)));
  assert.ok(svg.includes('fill-opacity="1.000">2<') && svg.includes('fill-opacity="1.000">1<'),
    "horizontal bars should be labeled with their counts");
});

test("a cluster tree is colored by its distance", () => {
  // Every vertex holds the distance it is drawn at, so the lines take more than
  // one color and a legend decodes them. The same block runs in all four.
  const pantry = { food: ["rice", "rice", "oats", "oats", "beans", "beans"],
                   nutrient: ["iron", "protein", "iron", "protein", "iron", "protein"],
                   amount: [0.8, 2.7, 1.8, 3.4, 2.1, 8.5] };
  const svg = render_svg(plot(data(pantry, { name: "pantry" }),
    layer(path, cluster(col.amount, { over: col.nutrient })), x(col.food), color(col.distance)));
  const colors = new Set([...svg.matchAll(/<line [^>]*stroke="(#[0-9a-f]{6})"[^>]*stroke-width="2"/g)].map((m) => m[1]));
  assert.ok(colors.size >= 2 && svg.includes(">Distance<"),
    `a tree colored by distance should ramp its lines and draw a legend: ${[...colors]}`);
});

test("a label prints the decimal places it was given", () => {
  // Fixed places, so a mean of 7 prints as 7.0, and a column of text has no
  // number to round. The same block runs in all four.
  const d = { g: ["a", "a", "b"], v: [1.25, 3.35, 7] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, mean), x(col.g), y(col.v),
    layer(text, mean), label(col.v, { decimals: 1 })));
  assert.ok(svg.includes('fill-opacity="1.000">2.3<') && svg.includes('fill-opacity="1.000">7.0<'),
    "label(v, { decimals: 1 }) should print 2.3 and 7.0");
  refuses(() => render_svg(plot(data(d, { name: "t" }), text, x(col.g), y(col.v),
    label(col.g, { decimals: 1 }))), /is read as categories, names rather than numbers/);
});

test("a label on a log axis writes the data's value", () => {
  // Not its place on the axis: the means of 1, 10, 100 and of 30 print 37 and 30,
  // never 1.568 and 1.477. The same block runs in all four.
  const d = { g: ["a", "a", "a", "b"], v: [1, 10, 100, 30] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(text, mean), x(col.g),
    y(col.v, { scale: "log" }), label(col.v)));
  assert.ok(svg.includes('fill-opacity="1.000">37<') && svg.includes('fill-opacity="1.000">30<')
    && !svg.includes(">1.568<"), "a label on a log axis should print 37 and 30");
});

test("the labels of dodged bars stand over their own bars", () => {
  // `text * dodge` with `group(era)` takes each era's label to the tile its bar
  // stands in, so the two labels of one slot are drawn at two places, and a
  // dodged text with nothing to split is refused. The same block runs in all four.
  const d = { g: ["a", "a", "b", "b"], era: ["p", "q", "p", "q"], v: [1, 3, 2, 5] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, dodge), x(col.g), y(col.v),
    color(col.era), layer(text, dodge), group(col.era), label(col.v)));
  const at = new Set([...svg.matchAll(/<text x="([0-9.]+)"[^>]*fill-opacity="1.000">[0-9]</g)]
    .map((m) => m[1]));
  assert.equal(at.size, 4, `the four labels of dodged bars should stand at four places: ${[...at]}`);
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, dodge), x(col.g), y(col.v),
    color(col.era), layer(text, dodge), label(col.v))),
    /`text \* dodge` has no groups to set side by side/);
});

test("the labels of stacked bars print each segment's own value", () => {
  // In the middle of its segment: `text * stack` with `group(era)` prints 1 and 3
  // in the pile of `a`, never the 4 its upper segment reaches, with the 3 above
  // the 1, and a stacked text with nothing to split is refused. The same block
  // runs in all four.
  const d = { g: ["a", "a", "b", "b"], era: ["p", "q", "p", "q"], v: [1, 3, 2, 5] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, stack), x(col.g), y(col.v),
    color(col.era), layer(text, stack), group(col.era), label(col.v)));
  const at = new Map([...svg.matchAll(/<text x="[0-9.]+" y="([0-9.]+)"[^>]*fill-opacity="1.000">([0-9])</g)]
    .map((m) => [m[2], Number(m[1])]));
  assert.deepEqual([...at.keys()].sort(), ["1", "2", "3", "5"],
    `stacked labels should print 1, 2, 3 and 5: ${[...at.keys()]}`);
  assert.ok(at.get("3") < at.get("1"), "the upper segment's label should be drawn above the lower one's");
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, stack), x(col.g), y(col.v),
    color(col.era), layer(text, stack), label(col.v))),
    /`text \* stack` has no groups to pile up/);
  // A card the plot cannot show is refused in its own message and does not hide
  // the split (ruled 2026-12-20).
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, sum, stack), x(col.g), y(col.v),
    color(col.era), layer(text, sum, stack), label(col.v), card(col.era))),
    /^(?![\s\S]*drop `\* stack`)[\s\S]*Add `color\(era\)`[\s\S]*this plot shows no card/);
});

test("a label writes its large numbers short when asked", () => {
  // With K, M, B or T: 3811953827 prints as 3.81B, and a column of text
  // has no number to write short. The same block runs in all four.
  const d = { g: ["a", "b"], v: [3811953827, 586098529] };
  const svg = render_svg(plot(data(d, { name: "t" }), bar, x(col.g), y(col.v), text,
    label(col.v, { short: true })));
  assert.ok(svg.includes('fill-opacity="1.000">3.81B<') && svg.includes('fill-opacity="1.000">586M<'),
    "label(v, { short: true }) should print 3.81B and 586M");
  refuses(() => render_svg(plot(data(d, { name: "t" }), text, x(col.g), y(col.v),
    label(col.g, { short: true }))), /no number to write short/);
});

test("a point that counts lies on its side", () => {
  // With the category on `y`, `point * count` draws one dot per category along
  // `x`, and the dot plot piles one dot per row. Both were refused for naming
  // `y`. The same block runs in all four.
  const d = { g: ["a", "a", "a", "b"] };
  const dots = (svg) => svg.split("<circle").length - 1;
  assert.equal(dots(render_svg(plot(data(d, { name: "t" }), layer(point, count), y(col.g)))), 2,
    "point * count + y(g) should draw one dot per category");
  assert.equal(dots(render_svg(plot(data(d, { name: "t" }), layer(point, count, stack), y(col.g)))), 4,
    "point * count * stack + y(g) should draw one dot per row");
});

test("a count turned into a share is named, not called a misspelling", () => {
  // `bin` writes `count` and `proportion` replaces it, so `label(count)` is told
  // what the rows hold instead. The same block runs in all four.
  const d = { v: [1, 2, 2, 3, 5] };
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(text, bin, proportion), x(col.v),
    label(col.count))), /names the `count` that `bin` writes[\s\S]*`label\(proportion\)` reads the share/);
});

test("a channel written before the marks gets the layer's direction", () => {
  // A box takes one opacity for the whole layer, set with `style()` after it,
  // whether the mapping is written before the mark or after it. The same block
  // runs in all four.
  const d = { g: ["a", "b"], v: [1, 2] };
  refuses(() => render_svg(plot(data(d, { name: "t" }), x(col.g), y(col.v), opacity(col.v), box)),
    /`box` takes one opacity for the whole layer[\s\S]*after `box`/);
});

test("an argument refused on a channel gives that channel's reason", () => {
  // `group` prints no numbers for `decimals` to round, and a label prints text,
  // with no range for `limits` to cut. The same block runs in all four.
  const d = { g: ["a", "b"], v: [1, 2] };
  refuses(() => render_svg(plot(data(d, { name: "t" }), line, x(col.v), y(col.v),
    group(col.g, { decimals: 1 }))), /`group` tells categories apart and prints no numbers/);
  refuses(() => render_svg(plot(data(d, { name: "t" }), text, x(col.g), y(col.v),
    label(col.v, { limits: [1, 2] }))), /`label` prints each value as text rather than measuring it/);
});

test("a date against a number is where the bars stand", () => {
  // Bars with the dates on `y` are horizontal, as with a category; a bar between
  // a date and a category has nothing to measure. The same block runs in all four.
  const d = { day: [new Date("2024-03-01"), new Date("2024-03-02"), new Date("2024-03-03")],
              orders: [3, 5, 4], shop: ["a", "b", "c"] };
  const svg = render_svg(plot(data(d, { name: "t" }), bar, x(col.orders), y(col.day)));
  const w = [...svg.matchAll(/<rect[^>]* width="([0-9.]+)"[^>]*fill-opacity/g)].map((m) => Math.round(+m[1]));
  assert.equal(w.length, 3);
  assert.equal(new Set(w).size, 3, "three bars of three lengths along x");
  refuses(() => render_svg(plot(data(d, { name: "t" }), bar, x(col.day), y(col.shop))),
    /Write a continuous column on `y` instead/);
});

test("one stacked bar can be horizontal", () => {
  // A statistic reading `x`, with no `y`, draws one bar along `x`, as `y` alone
  // draws one upright. The same block runs in all four.
  const d = { g: ["a", "b", "c"], v: [1, 2, 3] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, sum, stack), x(col.v), color(col.g)));
  const rects = [...svg.matchAll(/<rect[^>]*fill-opacity[^>]*>/g)].map((m) => m[0])
    .filter((r) => !r.includes(" rx="));
  assert.equal(rects.length, 3);
  assert.equal(new Set(rects.map((r) => r.match(/ y="([0-9.]+)"/)[1])).size, 1, "one band");
});

test("a share of a sum is named proportion", () => {
  // The axis is titled Proportion and `label(proportion)` prints each share, as
  // after `count`. The same block runs in all four.
  const d = { g: ["a", "a", "b"], v: [1, 2, 3] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, sum, proportion), x(col.g), y(col.v),
    layer(text, sum, proportion), label(col.proportion, { decimals: 2 })));
  assert.ok(svg.includes(">Proportion<") && svg.includes(">0.50<"));
});

test("one number on size and opacity is one key", () => {
  // As one category on `color` and `shape` is; a color ramp keeps its strip
  // beside the size key. The same block runs in all four.
  const d = { a: [1, 2, 3, 4], v: [1, 2, 3, 4] };
  const keys = (svg) => svg.split(">V<").length - 1;
  assert.equal(keys(render_svg(plot(data(d, { name: "t" }), point, x(col.a), y(col.a), size(col.v), opacity(col.v)))), 1);
  assert.equal(keys(render_svg(plot(data(d, { name: "t" }), point, x(col.a), y(col.a), color(col.v), size(col.v)))), 2);
});

test("sums stay beside their shares, and a share the chain never wrote is named", () => {
  // After `sum * proportion` the column `sum` read still holds the sums, and the
  // shares are `proportion`. A share named where the chain only counts is said so.
  // The same block runs in all four.
  const d = { g: ["a", "a", "b"], v: [1, 2, 4] };
  const svg = render_svg(plot(data(d, { name: "t" }), layer(bar, sum, proportion), x(col.g), y(col.v),
    layer(text, sum, proportion), label(col.v)));
  assert.ok(svg.includes('fill-opacity="1.000">3<') && svg.includes('fill-opacity="1.000">4<'));
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(text, count), x(col.g), label(col.proportion))),
    /has no `proportion`: its rows hold `count`/);
});

// A tally ranks by how many rows each category has, so `order()` names the column
// the tally writes: `order(count)` puts `b` (three rows) before `a` (two), and a
// number of the table it would never read is refused toward it. `play`, `group`,
// `facet` and `brush` read the table's rows before any transform runs, so a name a
// transform writes is refused there. The same block runs in all four.
test("order() reads the column a tally writes, and a written name cannot split the rows", () => {
  const d = { g: ["a", "a", "b", "b", "b"], v: [1, 10, 5, 1, 1] };
  let svg = render_svg(plot(data(d, { name: "t" }), layer(bar, count), x(col.g),
    order(col.count, { desc: true })));
  assert.ok(svg.indexOf(">b</text>") < svg.indexOf(">a</text>"), "order(count, desc) puts b first");
  svg = render_svg(plot(data(d, { name: "t" }), layer(bar, proportion), x(col.g), order(col.proportion)));
  assert.ok(svg.indexOf(">a</text>") < svg.indexOf(">b</text>"), "order(proportion) puts a first");
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, count), x(col.g), order(col.v))),
    /would never read `v`/);
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(point, count), x(col.g), play(col.count))),
    /before any transform runs/);
});

// `cumulative` adds each position to the ones before it and writes the total to
// `cumulative`, while the column it adds up keeps each row's value. Its `share`
// ends the total at 1, and the two refusals point at the sentences that draw:
// `proportion` beside it, and `order()` on the axis it runs along. The same block
// runs in all four.
test("cumulative draws the running total beside each value", () => {
  const d = { k: ["a", "b", "c"], v: [10, 25, 40] };
  let svg = render_svg(plot(data(d, { name: "t" }), layer(bar, cumulative), x(col.k), y(col.v),
    layer(text, cumulative), label(col.cumulative)));
  assert.ok(svg.includes(">35</text>") && svg.includes(">75</text>"), "label(cumulative) prints the totals");
  svg = render_svg(plot(data(d, { name: "t" }), layer(bar, cumulative({ share: true })), x(col.k), y(col.v),
    layer(text, cumulative({ share: true })), label(col.cumulative)));
  assert.ok(svg.includes(">0.467</text>"), "cumulative({ share: true }) ends the total at 1");
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, proportion, cumulative), x(col.k))),
    /with its `share` set to true/);
  // A sorted axis adds up in its own order (the Pareto chart): c, b, a.
  svg = render_svg(plot(data(d, { name: "t" }), layer(bar, cumulative), x(col.k), y(col.v),
    order(col.v, { desc: true }), layer(text, cumulative), label(col.cumulative)));
  assert.ok(svg.includes(">40</text>") && svg.includes(">65</text>"), "order(v, { desc: true }) adds up as 40, 65, 75");
  // On its side, a label adds up down the category axis too.
  svg = render_svg(plot(data(d, { name: "t" }), bar, y(col.k), x(col.v),
    layer(text, cumulative), label(col.cumulative)));
  assert.ok(svg.includes(">35</text>"), "text * cumulative on its side prints the total 35");
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, cumulative), x(col.k), y(col.v), order(col.cumulative))),
    /would sort the categories of `k` by the running totals/);
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(bar, cumulative), x(col.k), y(col.k), z(col.v), space())),
    /no one axis to add the total along/);
});

// `center = TRUE` on an interval whose statistic computes no center was drawn
// with no dot and no word; it is refused toward the statistics that compute one.
// A bordered ribbon is handed the line that traces its edges, written out. The
// same block runs in all four.
test("center asks for a dot the statistic computes, and a ribbon's border names its line", () => {
  const d = { g: ["a", "a", "b", "b"], v: [1, 3, 2, 5] };
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(interval, range), x(col.g), y(col.v),
    style({ center: true }))), /asks this interval for its center dot, but `range` computes none/);
  render_svg(plot(data(d, { name: "t" }), layer(interval, range), x(col.g), y(col.v), style({ center: false })));
  render_svg(plot(data(d, { name: "t" }), layer(interval, confidence), x(col.g), y(col.v), style({ center: true })));
  refuses(() => render_svg(plot(data(d, { name: "t" }), layer(ribbon, range), x(col.g), y(col.v),
    style({ border_color: "black" }))), /add `line \* range` to trace both of its edges/);
});

// Two sheets over one ground: `group` draws each (two 3 x 3 grids, 4 faces apiece),
// and without it the second sheet's rows no longer overwrite the first's in
// silence; they are refused toward `group()`. The same block runs in all four.
test("a surface draws one sheet per group and refuses a crossing stated twice", () => {
  const two = { east: [1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3], north: [1, 1, 1, 2, 2, 2, 3, 3, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3],
    z: [2, 3, 4, 3, 4, 5, 4, 5, 6, 5, 6, 7, 6, 7, 8, 7, 8, 9], sheet: ["low", "low", "low", "low", "low", "low", "low", "low", "low", "high", "high", "high", "high", "high", "high", "high", "high", "high"] };
  const svg = render_svg(plot(data(two, { name: "two" }), layer(surface), x(col.east), y(col.north),
    z(col.z), group(col.sheet)));
  const faces = (svg.match(/<path d="M[^"]*Z" fill="[^"]*" fill-opacity/g) || []).length;
  assert.equal(faces, 8, "group on a surface draws two sheets of 4 faces");
  refuses(() => render_svg(plot(data(two, { name: "two" }), layer(surface), x(col.east), y(col.north),
    z(col.z))), /crossing that another row already holds[\s\S]*`group\(sheet\)`/);
});

// A ribbon whose every band is one row would draw nothing, and is refused toward
// leaving the split out; an axis nobody bound carries no numbers (a lone rule's
// x was fitted to 0 to 1). The same block runs in all four.
test("a ribbon of one-row bands is refused, and an unbound axis has no numbers", () => {
  const t = { g: ["a", "b", "a", "b"], x: [1, 1, 2, 2], v: [60, 65, 70, 80] };
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(ribbon, range), x(col.x), y(col.v),
    color(col.g))), /the ribbon would draw nothing[\s\S]*Leave out `color\(g\)`/);
  const svg = render_svg(plot(data(t, { name: "t" }), layer(rule), y(col.v)));
  assert.ok(!svg.includes(">0.2</text>") && svg.includes(">70</text>"), "a lone rule's unbound x has no numbers");
});

// On a map, a path crossing the 180th meridian is two strokes, one each side of
// the seam, not one line across the whole map; and a map with no longitude spans
// the world. The same block runs in all four.
test("a map cuts a path at the seam, and spans the world with no longitude", () => {
  const t = { lon: [160, 175, -175, -160], lat: [0, 5, 10, 15], g: ["a", "a", "a", "a"] };
  const around = [data({ lon: [-170, 0, 170], lat: [-50, 0, 60] }, { name: "around" }), point, x(col.lon), y(col.lat)];
  const strokes = (...more) => (render_svg(plot(data(t, { name: "t" }), layer(path), x(col.lon), y(col.lat),
    group(col.g), ...more, map())).match(/<polyline[^>]*stroke="#4e79a7"/g) || []).length;
  assert.equal(strokes(...around), 2, "two strokes, one each side of the seam");
  // Alone, the path is a map of its own part of the earth, which has no seam.
  assert.equal(strokes(), 1, "one stroke on a map of the Pacific");
  let svg;
  svg = render_svg(plot(data({ lat: [0] }, { name: "eq" }), layer(rule), y(col.lat), map()));
  assert.ok(svg.includes(">120\u00b0W</text>"), "a map with no longitude spans the world");
});

// `stack` piles one value for each group at a position, so two rows of one group
// there are refused, toward a statistic or a split that names each row; and a bar
// on an uneven number axis is at least a pixel thick (it was 0.00 px). The same
// block runs in all four.
test("a pile holds one value for each group, and a bar is at least a pixel thick", () => {
  const t = { q: ["Q1", "Q1", "Q1", "Q1"], kind: ["a", "a", "b", "b"],
    shop: ["north", "south", "north", "south"], v: [1, 2, 3, 4] };
  refuses(() => render_svg(plot(data(t, { name: "t" }), layer(bar, stack), x(col.q), y(col.v),
    color(col.kind))), /one value for each group[\s\S]*`bar \* sum \* stack`[\s\S]*`\+ group\(shop\)`/);
  render_svg(plot(data(t, { name: "t" }), layer(bar, sum, stack), x(col.q), y(col.v), color(col.kind)));
  render_svg(plot(data(t, { name: "t" }), layer(bar, stack), x(col.q), y(col.v), color(col.kind),
    group(col.shop)));
  const svg = render_svg(plot(data({ g: [0, 0.00001, 50000], v: [10, 20, 30] }, { name: "u" }),
    layer(bar), x(col.g), y(col.v)));
  assert.equal((svg.match(/width="1.00" height="[^"]*" fill="[^"]*" fill-opacity/g) || []).length, 3,
    "bars on an uneven axis are each one pixel wide");
  // A segment of a pile under half a pixel is drawn, or the pile shows a gap.
  const pile = render_svg(plot(data({ q: ["Q1", "Q1", "Q1"], g: ["a", "b", "c"], v: [100, 0.001, 100] },
    { name: "w" }), layer(bar, stack), x(col.q), y(col.v), color(col.g)));
  assert.equal((pile.match(/fill-opacity="[^"]*" stroke=/g) || []).length, 3, "a pile draws its thin middle segment");
});

// The chain grid's walk: `bin * bounds`, a pile on an estimate, and `jitter` with
// no category band are refused; under `flow` a second transform gets the one
// refusal that names `flow`. The same block runs in all four.
test("the chain walk's refusals: bin * bounds, a pile on an estimate, jitter with no band, one refusal under flow", () => {
  const b = { s: [1, 2, 3, 4], lo: [0, 1, 2, 3], hi: [2, 3, 4, 5] };
  refuses(() => render_svg(plot(data(b, { name: "b" }), layer(line, bin, bounds(col.lo, col.hi)), x(col.s))),
    /`bounds` has nothing to measure in them/);
  const e = { v: [1, 2, 3, 2, 3, 4], g: ["a", "a", "a", "b", "b", "b"] };
  refuses(() => render_svg(plot(data(e, { name: "e" }), layer(area, density, stack), x(col.v), color(col.g))),
    /do not line up/);
  refuses(() => render_svg(plot(data(e, { name: "e" }), layer(point, bin, jitter), x(col.v))),
    /neither axis is categorical/);
  refuses(() => render_svg(plot(data(e, { name: "e" }), layer(point, bin, mean, stack), x(col.v), y(col.v))),
    /measures each bin instead of counting its rows/);
  refuses(() => render_svg(plot(data(e, { name: "e" }), layer(point, bin, cumulative, stack), x(col.v))),
    /would draw each row many times/);
  const f = { cls: ["1st", "2nd"], sx: ["F", "M"] };
  for (const t of [dodge, cumulative]) {
    let msg = "";
    try { render_svg(plot(data(f, { name: "f" }), layer(text, flow(col.cls, col.sx), t), label(col.name))); }
    catch (err) { msg = String(err.message); }
    assert.match(msg, /gives `flow` a second transform/);
    assert.ok(!msg.includes("no groups") && !msg.includes("asked for shares"), msg);
  }
});

// A running total has a value at every position for every group: `a` has no row at
// t = 3, and its total there is still 30, so the label prints twice. The same block
// runs in all four.
test("a running total carries to every position for every group", () => {
  const t = { t: [1, 2, 1, 2, 3], g: ["a", "a", "b", "b", "b"], v: [10, 20, 1, 2, 3] };
  const svg = render_svg(plot(data(t, { name: "t" }), layer(text, cumulative), x(col.t), y(col.v),
    color(col.g), label(col.cumulative)));
  assert.equal((svg.match(/fill-opacity="[^"]*">30<\/text>/g) || []).length, 2,
    "a group's running total carries past its last row");
});

// Transforms against spaces: the cube refuses what it does not draw, a count on a
// map is not a latitude, a latitude past a pole is no place, and a sentence whose
// hint met its own rule no longer crashes the engine. The same block runs in all four.
test("the spaces refuse what they do not draw, and a hint's own rule cannot crash the engine", () => {
  const c3 = { food: ["bread", "bread", "rice", "rice"], nutrient: ["fat", "fat", "fat", "fat"],
    method: ["raw", "fried", "raw", "fried"], amount: [1, 2, 3, 4] };
  const d = data(c3, { name: "c3" });
  refuses(() => render_svg(plot(d, layer(bar), x(col.food), y(col.nutrient), z(col.amount), color(col.method))),
    /draws one solid in each cell/);
  refuses(() => render_svg(plot(d, layer(bar, dodge), x(col.food), y(col.nutrient), z(col.amount), color(col.method))),
    /does not say which way/);
  assert.ok(render_svg(plot(d, layer(point, jitter), x(col.food), y(col.nutrient), z(col.amount)))
    .includes("<circle"));
  refuses(() => render_svg(plot(d, layer(bar, count), x(col.food), space())), /needs `y\(\)`/);
  // A solid in the cube needs a cell of the floor, and a number owns none, so a
  // box there is refused rather than drawn as an empty cube (ruled 2026-12-11). A
  // bar there is a spike, a line as wide as `size` sets, and `range` stands a
  // whisker at each point of the floor; `bounds` stays refused (ruled 2026-12-12).
  const n3 = data({ a: [1, 1, 2, 2], b: [1, 2, 1, 2], h: [1, 2, 3, 4], lo: [0.5, 1.5, 2.5, 3.5],
    p: ["u", "u", "v", "v"], q: ["s", "t", "s", "t"] }, { name: "n3" });
  const spikes = render_svg(plot(n3, bar, x(col.a), y(col.b), z(col.h), size(col.h)));
  const widths = [...spikes.matchAll(/stroke-width="([0-9.]+)" stroke-opacity="0.900" stroke-linecap="round"/g)]
    .map((m) => Number(m[1])).sort((a, b) => a - b);
  assert.deepEqual(widths, [1, 2.67, 4.33, 6], "a spike on a numeric floor takes its row's width");
  refuses(() => render_svg(plot(n3, bar, x(col.p), y(col.q), z(col.h), style({ size: 2 }))),
    /a bar is a line only where it is a spike/);
  refuses(() => render_svg(plot(n3, box, x(col.a), y(col.q), z(col.h))),
    /a `box` in the cube needs a cell of the floor/);
  const whiskers = render_svg(plot(n3, layer(interval, range), x(col.a), y(col.q), z(col.h)));
  assert.ok(whiskers.split('stroke="#4e79a7" stroke-width="1.5"').length - 1 >= 4,
    "`interval * range` on a numeric floor stands a whisker at each point");
  refuses(() => render_svg(plot(n3, layer(interval, bounds(col.lo, col.h)), x(col.p), y(col.q), z(col.h))),
    /`interval \* bounds` in the cube is valid grammar/);
  assert.ok(render_svg(plot(n3, layer(bar, bin, mean), x(col.a), y(col.b), z(col.h))).includes("<path "),
    "`bar * bin * mean` on a numeric floor draws its bars");
  refuses(() => render_svg(plot(data({ lon: [10, 10, 50], lat: [0, 60, 30] }, { name: "g" }), layer(point, count),
    x(col.lon), map())), /would be drawn as degrees/);
  refuses(() => render_svg(plot(data({ lon: [10, 10, 50], lat: [0, 60, 30] }, { name: "g" }), point,
    x(col.lon, { scale: "log" }), y(col.lat), map())), /warps an axis/);
  // A latitude past a pole is no place, on a map or a globe, in the same words.
  const w = data({ lon: [120, 10], lat: [30, 60] }, { name: "w" });
  for (const space of [map(), globe()]) {
    refuses(() => render_svg(plot(w, point, x(col.lat), y(col.lon), space)),
      /`lon` is beyond that in 1 row\(s\) of `w` \(the first is 120\)/);
  }
  // A longitude beyond a whole turn is no place either, while 0 to 360 and a track
  // past the date line are ways to write one (ruled 2026-12-16).
  const e = data({ lon: [277.6, 49357], lat: [0, 10] }, { name: "e" });
  for (const space of [map(), globe()]) {
    refuses(() => render_svg(plot(e, point, x(col.lon), y(col.lat), space)),
      /`lon` is beyond a whole turn in 1 row\(s\) of `e` \(the first is 49357\)/);
  }
  assert.ok(render_svg(plot(data({ lon: [350, -200], lat: [0, 10] }, { name: "r" }), point,
    x(col.lon), y(col.lat), map())).includes("<circle"));
  // A density on an interval is offered the ribbon's violin, and that sentence draws.
  refuses(() => render_svg(plot(d, layer(interval, density), x(col.food), y(col.amount))),
    /`ribbon \* density \+ x\(<category>\) \+ y\(<measure>\)` is the violin/);
  assert.ok(render_svg(plot(d, layer(ribbon, density), x(col.food), y(col.amount))).includes("<polygon"));
  // A mark refused a collision modifier is told the pile it takes (ruled 2026-12-16),
  // where the pile draws, and to drop the modifier where it does not (ruled
  // 2026-12-18): split by `food`, each band would have one position.
  for (const [m, t, name] of [[step, dodge, "dodge"], [area, jitter, "jitter"]]) {
    refuses(() => render_svg(plot(d, layer(m, t), x(col.food), y(col.amount), color(col.method))),
      /`area \* stack` draws each as a filled band/);
    refuses(() => render_svg(plot(d, layer(m, t), x(col.food), y(col.amount), color(col.food))),
      new RegExp(`Drop \`\\* ${name}\``));
  }
  assert.ok(render_svg(plot(d, layer(area, stack), x(col.food), y(col.amount), color(col.method))).includes("<polygon"));
  refuses(() => render_svg(plot(data({ lon: [10, 10, 50], lat: [0, 60, 30], side: ["a", "a", "b"] }, { name: "g" }),
    layer(zone, bin), x(col.lon), y(col.lat), group(col.side), map())), /cuts the rows into cells/);
  // A map draws the cells `bin` cuts, each bent into a ring; hexagons are refused.
  const g = data({ lon: [10, 10, 50], lat: [0, 60, 30] }, { name: "g" });
  assert.match(render_svg(plot(g, layer(zone, bin), x(col.lon), y(col.lat), map())), /fill-rule="evenodd"/);
  refuses(() => render_svg(plot(g, layer(zone, bin({ tiling: "hex" })), x(col.lon), y(col.lat), map())),
    /geodesic grid/);
  // The globe draws the same cells, and a spike in each; a spike holds one value.
  const facing = globe({ turn: 30, tilt: 30 });
  assert.match(render_svg(plot(g, layer(zone, bin), x(col.lon), y(col.lat), facing)), /fill-rule="evenodd"/);
  assert.match(render_svg(plot(g, layer(bar, bin), x(col.lon), y(col.lat), facing)), /stroke-width="2\.5"/);
  const gs = data({ lon: [10, 10, 50], lat: [0, 60, 30], side: ["a", "a", "b"] }, { name: "g" });
  refuses(() => render_svg(plot(gs, layer(bar, bin), x(col.lon), y(col.lat), color(col.side), globe())),
    /raises one spike in each cell/);
  refuses(() => render_svg(plot(gs, layer(bar, bin, stack), x(col.lon), y(col.lat), color(col.side), globe())),
    /Drop `\* stack`/);
  refuses(() => render_svg(plot(g, layer(bar, bin({ tiling: "hex" })), x(col.lon), y(col.lat), globe())),
    /geodesic grid/);
});

// An `interval` draws `bounds(start = , end = )` as a whisker along the other axis,
// at each row's place on the measured one, and both pairs draw both (ruled
// 2026-12-12). Before it, a whisker along `x` beside a point layer could not be
// written. The same block runs in all four.
test("an interval draws start and end along the other axis, and both pairs along both", () => {
  const e = data({ a: [100, 200, 300], b: [1, 2, 3], alo: [80, 170, 260], ahi: [130, 220, 330],
    blo: [0.6, 1.7, 2.5], bhi: [1.5, 2.4, 3.3], g: ["p", "q", "r"] }, { name: "e" });
  const spans = (svg) => {
    const v = [...svg.matchAll(/<line x1="([-\d.]+)" y1="([-\d.]+)" x2="([-\d.]+)" y2="([-\d.]+)" stroke="#4e79a7"/g)]
      .map((m) => m.slice(1, 5).map(Number))
      .filter(([x1, y1, x2, y2]) => Math.hypot(x2 - x1, y2 - y1) > 9);
    return [v.filter((t) => Math.abs(t[1] - t[3]) < 1e-6).length,
      v.filter((t) => Math.abs(t[0] - t[2]) < 1e-6).length];
  };
  const both = render_svg(plot(e, point, x(col.a), y(col.b),
    layer(interval, bounds(col.blo, col.bhi, { start: col.alo, end: col.ahi }))));
  assert.deepEqual(spans(both), [3, 3], "both pairs draw a whisker each way per row");
  const across = render_svg(plot(e, point, x(col.a), y(col.b),
    layer(interval, bounds({ start: col.alo, end: col.ahi }))));
  assert.deepEqual(spans(across), [3, 0], "start and end alone draw whiskers along x");
  refuses(() => render_svg(plot(e, layer(interval, bounds({ start: col.alo })), x(col.a), y(col.b))),
    /was given `start` but not the other half/);
  refuses(() => render_svg(plot(e, layer(interval, bounds({ start: col.alo, end: col.ahi })), x(col.g), y(col.b))),
    /`x\(g\)` holds categories/);
  refuses(() => render_svg(plot(e, layer(interval, bounds({ start: col.alo, end: col.ahi })), x(col.a))),
    /this layer has no `y`/);
  refuses(() => render_svg(plot(e, layer(interval, bounds({ start: col.alo, end: col.ahi }), dodge),
    x(col.a), y(col.b), color(col.g))), /`dodge` sets whiskers side by side/);
});

// Channels against spaces: a boundary zone takes its pattern, the cube and the
// globe refuse a hatch they cannot draw, and nest's layers play together. The
// same block runs in all four.
test("a boundary zone takes its pattern, a hatch the space cannot draw is refused, nest plays together", () => {
  const r = { lon: [0, 10, 10, 0, 0, 20, 30, 30, 20, 20], lat: [0, 0, 10, 10, 0, 0, 0, 10, 10, 0],
    g: ["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"] };
  const svg = render_svg(plot(data(r, { name: "r" }), layer(zone), x(col.lon), y(col.lat), group(col.g),
    pattern(col.g), map()));
  assert.equal((svg.match(/fill-rule="evenodd" fill="url\(#/g) || []).length, 1, "the second region is hatched");
  const c3 = { a: ["p", "q"], b: ["u", "u"], k: ["one", "two"], v: [1, 2] };
  refuses(() => render_svg(plot(data(c3, { name: "c3" }), layer(bar), x(col.a), y(col.b), z(col.v), pattern(col.k))),
    /foreshortens/);
  const n = { a: ["p", "q", "p"], n: ["x", "y", "z"], v: [1, 2, 3] };
  refuses(() => render_svg(plot(data(n, { name: "n" }), layer(bar), x(col.a), y(col.v),
    layer(text), label(col.n), play(col.a), nest())), /before the marks/);
});

// Settings against spaces: a cube's bar takes its border, and a globe's spike
// refuses a gap it has no slot for. The same block runs in all four.
test("a cube bar takes its border, and a globe spike refuses a gap", () => {
  const svg = render_svg(plot(data({ a: ["p", "q"], b: ["u", "u"], v: [1, 2] }, { name: "c3" }), layer(bar),
    x(col.a), y(col.b), z(col.v), style({ border_color: "black", border_size: 3 })));
  assert.ok(svg.includes('stroke="black" stroke-width="3"'), "a cube bar takes its border");
  refuses(() => render_svg(plot(data({ lon: [10, 50], lat: [0, 30], h: [1, 2] }, { name: "g" }), layer(bar),
    x(col.lon), y(col.lat), z(col.h), style({ gap: 0.5 }), globe())), /is a spike/);
});

// Channels against transforms: under `partition` a color must be a level. The
// same block runs in all four.
test("under partition a color must be a level", () => {
  const sp = { g: ["a", "a", "b"], i: ["x", "y", "z"], v: [1, 2, 3] };
  refuses(() => render_svg(plot(data(sp, { name: "sp" }), layer(zone, partition(col.g)), x(col.v), color(col.i))),
    /`partition\(g, i\)`/);
  render_svg(plot(data(sp, { name: "sp" }), layer(zone, partition(col.g, col.i)), x(col.v), color(col.i)));
});

// Values a table can hold and a picture cannot. A control character in a
// category is drawn as U+FFFD, so the file stays XML; an infinite number is
// refused. A typed array is a column, and a `BigInt` a number when a number
// holds it exactly; both used to be refused or read as text. The same block
// runs in all four.
test("a control character is drawn as U+FFFD, an infinity is refused, a typed array is a column", () => {
  const svg = render_svg(plot(data({ a: ["x\u0001y", "z"], b: [1, 2] }, { name: "cc" }), layer(bar), x(col.a), y(col.b)));
  assert.ok(svg.includes("x�y") && !svg.includes("\u0001"), "a control character is drawn as U+FFFD");
  refuses(() => render_svg(plot(data({ a: [1, Infinity], b: [1, 2] }, { name: "inf" }), layer(point), x(col.a), y(col.b))),
    /column `a` of `inf` holds Infinity, which is not a number a scale can place/);
  const draw = (t) => render_svg(plot(data(t, { name: "lib" }), layer(point), x(col.a), y(col.b)));
  const plain = draw({ a: [1, 2], b: [3, 4] });
  assert.equal(draw({ a: new Float64Array([1, 2]), b: new Int32Array([3, 4]) }), plain);
  assert.equal(draw({ a: [1n, 2n], b: [3, 4] }), plain);
  refuses(() => draw({ a: [2n ** 60n + 1n, 2n], b: [3, 4] }), /cannot hold exactly/);
  // In a column the sentence never names, either one changes nothing, as a
  // missing value there changes nothing.
  assert.equal(draw({ a: [1, 2], b: [3, 4], c: [1, Infinity], id: [2n ** 60n + 1n, 2n] }), plain,
    "an infinity or an inexact BigInt in a column the sentence never names changes nothing");
});

// `straight` is the least-squares line and `straight_band` its band, as `smooth`
// and `smooth_band` are the curve and its band. A ribbon fills the band, its level
// reaches the engine, a level outside (0, 1) is refused, and a log `y` axis is
// refused, where the line would be drawn as a curve. The same block runs in all four.
test("straight draws the least-squares line, its band takes a level, and a log y axis is refused", async () => {
  const { straight, straight_band, ribbon: rb } = await import("../src/index.js");
  const fit = { x: [1, 2, 3, 4, 5, 7], y: [2.1, 3.9, 6.2, 7.8, 10.1, 14.2] };
  const band = (...args) => render_svg(plot(data(fit, { name: "fit" }),
    layer(rb, straight_band(...args)), layer(line, straight), x(col.x), y(col.y)));
  assert.ok(band().includes("<polygon") && band().includes("derived by straight_band"));
  assert.notEqual(band(0.5), band(0.99), "the level did not reach the engine");
  refuses(() => straight_band(1.5), /strictly between 0 and 1/);
  // On a log y axis the line is fitted to the logarithms, so it is straight on screen.
  const logged = render_svg(plot(data(fit, { name: "fit" }), layer(line, straight), x(col.x),
    y(col.y, { scale: "log" })));
  const xy = logged.match(/<polyline points="([^"]+)"/)[1].split(" ").map((p) => p.split(",").map(Number));
  const [[x0, y0], [x1, y1]] = [xy[0], xy[xy.length - 1]];
  assert.ok(xy.length > 2 && xy.every(([xv, yv]) => Math.abs(yv - (y0 + (xv - x0) / (x1 - x0) * (y1 - y0))) < 0.05));
  render_svg(plot(data(fit, { name: "fit" }), layer(line, straight), x(col.x, { scale: "log" }), y(col.y)));
});

// A request holding a key the engine does not know is refused, and the key is
// named, where an older engine used to draw the plot without it. An engine of
// another version is named by the test above. The same block runs in all four.
test("a key the engine does not know is refused and named", () => {
  const file = `${os.tmpdir()}/gog-later.json`;
  save_json(plot(data({ a: [1, 2], b: [3, 4] }), point, x(col.a), y(col.b)), file);
  const request = JSON.parse(fs.readFileSync(file, "utf8"));
  request.later = true;
  const run = spawnSync(find_gog_cli(), { input: JSON.stringify(request), encoding: "utf8" });
  assert.equal(run.status, 2, run.stderr);
  assert.match(run.stderr, /does not know `later`/);
  assert.match(run.stderr, /GOG_CLI_PATH/);
});

test("a category on y turns the line down the page (the vertical profile)", () => {
  const prof = { stage: ["a", "b", "c"], v: [1, 3, 2] };
  const svg = render_svg(plot(data(prof), line, x(col.v), y(col.stage)));
  const pts = svg.match(/<polyline points="([^"]+)"/)[1].split(" ");
  const ys = new Set(pts.map((p) => Math.round(Number(p.split(",")[1]))));
  assert.equal(ys.size, 3, pts.join(" "));
});

test("a stroke drawn one per row takes its width and its opacity from the row", () => {
  // `edge`, `interval` and `rule` draw one whole stroke for each row, so `size`
  // and `opacity` map there as on `point`; three rows run the width scale end to
  // end and through its middle.
  const spans = { g: ["k", "m", "n"], lo: [1, 2, 3], hi: [4, 5, 6], w: [1, 2, 3] };
  const svg = render_svg(plot(data(spans), layer(interval, bounds(col.lo, col.hi)), x(col.g), size(col.w)));
  const widths = new Set([...svg.matchAll(/stroke-width="([0-9.]+)"/g)].map((m) => m[1]));
  for (const w of ["1", "3.5", "6"]) assert.ok(widths.has(w), [...widths].join(" "));
  const faded = render_svg(plot(data(spans), layer(interval, bounds(col.lo, col.hi)), x(col.g), opacity(col.w)));
  assert.ok(faded.includes('stroke-opacity="0.150"') && faded.includes('stroke-opacity="0.950"'));
});

test("a line, a step and a path take a width and an opacity that change along them", () => {
  // They join many rows into one stroke, and a mapped width or opacity changes
  // along it, each piece at the mean of the two rows it joins: over three rows the
  // two pieces take a quarter and three quarters of the scale. The same block
  // runs in all four.
  const three = { t: [1, 2, 3], v: [1, 2, 3], w: [1, 2, 3] };
  for (const m of [line, step, path]) {
    const faded = render_svg(plot(data(three), m, x(col.t), y(col.v), opacity(col.w)));
    assert.ok(faded.includes('fill-opacity="0.350"') && faded.includes('fill-opacity="0.750"'));
  }
  const sized = render_svg(plot(data(three), line, x(col.t), y(col.v), size(col.w)));
  assert.equal(sized.split('fill-opacity="1.000" stroke="none"').length - 1, 2);
});

// A computed whisker holds a low and a high of its measure, so a width or an
// opacity from that column has no one value to read, and it is refused.
// On a log axis, an interval whose low end has no place runs to the axis's start:
// both center dots are drawn, where the low one's interval used to go.
test("an interval reaching below zero on a log axis runs to the axis's start", () => {
  const low = { g: ["a", "a", "b", "b", "b"], v: [1, 100, 10, 11, 12] };
  const svg = render_svg(plot(data(low), layer(interval, confidence), x(col.g), y(col.v, { scale: "log" })));
  assert.equal(svg.split("<circle ").length - 1, 2);
});

test("a computed whisker takes no width or opacity from its own measure", async () => {
  const { smooth_band, straight_band } = await import("../src/index.js");
  const wh = { g: ["a", "a", "b", "b"], v: [1, 3, 2, 5] };
  refuses(() => render_svg(plot(data(wh), layer(interval, range), x(col.g), y(col.v), size(col.v))), /no one `v`/);
  refuses(() => render_svg(plot(data(wh), layer(interval, range), x(col.g), y(col.v), opacity(col.v))), /no one `v`/);
  const fit = { a: [1, 2, 3, 4, 5, 6], v: [1, 3, 2, 5, 4, 6] };
  refuses(() => render_svg(plot(data(fit), layer(interval, smooth_band), x(col.a), y(col.v), size(col.v))), /no one `v`/);
  refuses(() => render_svg(plot(data(fit), layer(interval, straight_band), x(col.a), y(col.v), opacity(col.v))), /no one `v`/);
});

// `reach: "far_edge"` is the rug on the other side: where `"edge"` stands a
// rule's ticks on the bottom edge, it hangs them from the top, the same length,
// at the same place along x. A panel line runs bottom to top, so its ends are
// the edges.
test('style({ reach: "far_edge" }) draws edge\'s tick on the top edge', () => {
  const pts = { a: [1, 2, 3], b: [10, 30, 20] };
  const rug = (reach) => {
    const svg = render_svg(plot(data(pts), point, x(col.a), y(col.b),
      rule, x(col.a), style({ color: "crimson", reach })));
    const m = svg.match(/<line x1="([-0-9.]+)" y1="([-0-9.]+)" x2="([-0-9.]+)" y2="([-0-9.]+)" fill="none" stroke="crimson"/);
    assert.ok(m, "a crimson rule is drawn");
    return m.slice(1, 5).map(Number);
  };
  const [whole, near, far] = [rug("panel"), rug("edge"), rug("far_edge")];
  assert.equal(near[1], whole[1], "edge stands on the bottom");
  assert.equal(far[1], whole[3], "far_edge hangs from the top");
  assert.equal(far[0], near[0], "at the same place along x");
  assert.ok(Math.abs(Math.abs(far[3] - far[1]) - Math.abs(near[3] - near[1])) < 0.02, "the same length");
});

// A fit is drawn in every group it can be fitted to, and the groups it cannot be
// are named in a note; only when no group can be fitted is the sentence refused
// (ruled 2026-12-02). The same block runs in all four bindings.
test("a fit draws in the groups it can be fitted to, names the rest, and refuses when none can", () => {
  const fg = { x: [1, 2, 3, 2, 2], y: [1, 3, 2, 4, 5], g: ["a", "a", "a", "b", "b"] };
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  let svg;
  try {
    svg = render_svg(plot(data(fg), layer(line, straight), x(col.x), y(col.y), color(col.g)));
  } finally { process.stderr.write = write; }
  assert.equal(svg.split("<polyline").length - 1, 1, "a line in group a only");
  assert.ok(said.includes("gets no line: `b`."), said);
  refuses(() => render_svg(plot(data({ ...fg, x: [2, 2, 2, 2, 2] }), layer(line, straight),
    x(col.x), y(col.y), color(col.g))), /every group has one value of `x`/);
});

// `values` chooses the glyph or the pattern each category takes, by name or in
// the column's order (ruled 2026-12-04). A list equal to the default draws the
// same plot, a named form must name every category drawn, a pattern must fit its
// mark, and every other channel refuses it. A request carries `values` only when
// it is set: an object as an object, one unnamed value as an array. The same
// block runs in all four bindings.
test("`values` chooses each category's glyph or pattern, by name or in order", () => {
  const t = { x: [1, 2, 3, 4, 5, 6], y: [2, 4, 3, 5, 1, 6], g: ["a", "a", "b", "b", "c", "c"],
              k: ["u", "v", "u", "v", "u", "v"] };
  const pts = (...more) => plot(data(t), point, x(col.x), y(col.y), ...more);
  const plain = render_svg(pts(shape(col.g)));
  const named = render_svg(pts(shape(col.g, { values: { a: "star", b: "wye", c: "star" } })));
  assert.ok(plain !== named && !named.includes("<circle"), "named glyphs replace the circles");
  assert.equal(render_svg(pts(shape(col.g, { values: ["circle", "square", "triangle"] }))), plain,
    "a list equal to the default sequence draws the same plot");
  refuses(() => render_svg(pts(shape(col.g, { values: { a: "star", b: "wye" } }))), /leaves out "c"/);
  const dotted = render_svg(plot(data(t), line, x(col.x), y(col.y),
    pattern(col.k, { values: new Map([["u", "solid"], ["v", "dotted"]]) })));
  assert.ok(dotted.includes('stroke-dasharray="1,4"') && !dotted.includes('stroke-dasharray="6,4"'));
  refuses(() => render_svg(plot(data(t), bar, x(col.g), y(col.y),
    pattern(col.k, { values: ["dots", "dashed"] }))), /is a stroke pattern, not a fill texture/);
  refuses(() => render_svg(pts(color(col.g, { values: ["red"] }))), /belongs on `shape` and `pattern`/);
  const write = process.stderr.write;
  let said = "";
  process.stderr.write = (chunk) => { said += chunk; return true; };
  try { render_svg(pts(shape(col.g, { values: ["star", "wye"] }))); }
  finally { process.stderr.write = write; }
  assert.ok(said.includes("so the list starts over"), said);
  refuses(() => shape(col.g, { values: [1, 2] }), /takes the names of glyphs or patterns as text/);
  const dir = fs.mkdtempSync(`${os.tmpdir()}/gog-values-`);
  const f = `${dir}/plot.json`;
  const shapeOf = (p) => { save_json(p, f); return JSON.parse(fs.readFileSync(f, "utf8")).spec.layers[0].encodings.shape; };
  assert.ok(!("values" in shapeOf(pts(shape(col.g)))), "no `values`, no `values` key");
  assert.deepEqual(shapeOf(pts(shape(col.g, { values: { a: "star" } }))).values, { a: "star" });
  assert.deepEqual(shapeOf(pts(shape(col.g, { values: "star" }))).values, ["star"]);
});

// `floor`: a layer laid on the cube's floor (spec §15, ruled 2026-12-10). A
// placement: it computes nothing, goes in `layer()`, and travels as one more
// transform. The floor is painted under the cube from above and over it from
// below, and a plot with no cube is refused toward one.
test("`layer(point, floor)` lays a layer on the cube's floor, first from above and last from below", () => {
  const t = { a: [0, 1, 2], b: [0, 2, 1], h: [1, 5, 3] };
  const shadow = (tilt) => plot(data(t), x(col.a), y(col.b), z(col.h),
    point, style({ color: "steelblue" }),
    layer(point, floor), style({ color: "firebrick" }), space({ tilt }));
  assert.deepEqual(shadow(25).spec.layers[1].transforms, ["floor"]);
  for (const [tilt, first] of [[25, true], [-25, false]]) {
    const svg = render_svg(shadow(tilt));
    const under = svg.indexOf('fill="firebrick"');
    const over = svg.indexOf('fill="steelblue"');
    assert.ok(under >= 0 && over >= 0, "both layers of the floor plot should draw");
    assert.equal(under < over, first, `at tilt ${tilt} the floor is painted in the wrong order`);
  }
  // A `z()` written after the floor layer is shared, as any position is.
  assert.equal(
    render_svg(plot(data(t), x(col.a), y(col.b), point, layer(point, floor), z(col.h))),
    render_svg(plot(data(t), x(col.a), y(col.b), z(col.h), point, layer(point, floor))),
    "a z() written after the floor layer should be the plot's height");
  refuses(() => render_svg(plot(data(t), x(col.a), y(col.b), point, layer(point, floor))),
    /this plot has no cube/);
  refuses(() => render_svg(plot(data(t), x(col.a), y(col.b), z(col.h), point, layer(bar, floor))),
    /cannot lie on the cube's floor/);
  // Called by mistake, it names a mark that takes it; a bar refuses `floor`.
  refuses(() => floor(), /e\.g\. `layer\(point, floor\)`/);
});

// `contour`: the level sets of a measured grid (spec §5, ruled 2026-12-10). A
// value the table holds, traced where it crosses round numbers: `color` names it
// in a flat plot and `z` in a cube. `levels` travels on the layer only when given,
// so a request from a bare `layer(path, contour)` reads on an engine with no such
// key.
test("`contour` traces a measured grid flat and in the cube, and refuses with a direction", () => {
  const steps = [0, 20, 40, 60, 80, 100, 120, 140, 160, 180, 200];
  const grid = steps.flatMap((n) => steps.map((e) => [e, n]));
  const hill = {
    east: grid.map(([e]) => e),
    north: grid.map(([, n]) => n),
    height: grid.map(([e, n]) => 190 - ((e - 80) ** 2 + (n - 110) ** 2) / 300),
  };
  const flat = (...rest) => plot(data(hill), ...rest, x(col.east), y(col.north));
  const bare = flat(layer(path, contour), color(col.height)).spec.layers[0];
  assert.deepEqual(bare.transforms, ["contour"]);
  assert.ok(!("contour" in bare) || bare.contour == null, "a bare contour carries no settings");
  const set = flat(layer(path, contour({ levels: 8 })), color(col.height)).spec.layers[0];
  assert.deepEqual(set.contour, { levels: 8 });
  assert.equal(contour(8).fields.levels, 8, "`contour(8)` gives the count by position");
  const lines = render_svg(flat(layer(path, contour), color(col.height)));
  const bands = render_svg(flat(layer(zone, contour), color(col.height)));
  const cube = render_svg(plot(data(hill), surface, layer(path, contour, floor),
    x(col.east), y(col.north), z(col.height, { limits: [0, 200] }), space()));
  assert.ok(lines.includes("<polyline") && bands.includes("<path") && cube.includes("<path"),
    "a contour plot should draw its levels");
  refuses(() => render_svg(flat(layer(path, contour))), /in a flat plot that value is named by `color`/);
  refuses(() => render_svg(flat(layer(line, contour), color(col.height))),
    /a `line` has no reading of `contour`/);
  const scatter = { a: [0.1, 1.7, 2.3, 3.9], b: [0.4, 2.2, 1.1, 3.3], v: [1, 2, 3, 4] };
  refuses(() => render_svg(plot(data(scatter), layer(path, contour), x(col.a), y(col.b), color(col.v))),
    /a scatter rather than a grid/);
  refuses(() => contour({ levels: 0 }), /needs one positive whole number/);

  // One color for every line or plateau (ruled 2026-12-10): `color()` still names
  // the value, the setting paints, and no key is drawn. Bands keep refusing it.
  const legendBox = 'stroke="#d2d2da" stroke-width="1" rx="4"';
  const inks = (svg) => new Set(svg.split("\n").filter((l) => l.includes('stroke-linecap="round"'))
    .map((l) => l.match(/ stroke="([^"]+)"/)[1]));
  const black = render_svg(flat(layer(path, contour), color(col.height), style({ color: "black" })));
  assert.deepEqual([...inks(black)], ["black"], "every contour line black");
  assert.ok(!black.includes(legendBox), "one ink has no key");
  assert.ok(inks(lines).size > 1 && lines.includes(legendBox), "unset, each line takes its level's color, with a key");
  const over = render_svg(flat(layer(zone, contour), color(col.height),
    layer(path, contour), color(col.height), style({ color: "black" })));
  assert.deepEqual([...inks(over)], ["black"], "black lines over the bands");
  assert.ok(over.includes(legendBox), "the bands keep their key");
  const terraced = render_svg(plot(data(hill), layer(surface, contour), style({ color: "tan" }),
    x(col.east), y(col.north), z(col.height), space()));
  assert.ok(terraced.includes('fill="tan"') && !terraced.includes(legendBox), "tan plateaus, with no key");
  refuses(() => render_svg(flat(layer(zone, contour), color(col.height), style({ color: "black" }))),
    /write `path \* contour` with `style\(color = "black"\)`/);

  // The values to trace, named (ruled 2026-12-12). `at` travels as an array even
  // when it holds one value, is written by name, and a bare contour sends none.
  const named = (at) => flat(layer(path, contour({ at })), color(col.height));
  assert.deepEqual(named(150).spec.layers[0].contour, { at: [150] });
  assert.equal((render_svg(named(150)).match(/<polyline/g) || []).length, 1, "one value, one line");
  assert.equal((render_svg(named([150, 170])).match(/<polyline/g) || []).length, 2, "two values, two lines");
  refuses(() => render_svg(flat(layer(path, contour({ levels: 3, at: 150 })), color(col.height))),
    /takes `levels` or `at`, not both/);
  refuses(() => render_svg(named([150, 150])), /names 150 twice/);
  refuses(() => render_svg(named(300)), /not between the lowest and the highest value of `height`/);
  refuses(() => contour({ at: "a" }), /needs one or more numbers/);
  refuses(() => contour(5, 150), /`at` by name/);
});

// One scale per legend column (ruled 2026-12-10): layers that color by one number
// column read one range, so the 4 of one table is not the 100 of another, and two
// bindings of the column that state its scale differently are refused.
test("layers that color by one number column read one range", () => {
  const a = { x: [1, 2], y: [1, 2], v: [0, 4] };
  const b = { x: [3, 4], y: [3, 4], v: [0, 100] };
  const svg = render_svg(plot(data(a), point, color(col.v), data(b), point, color(col.v), x(col.x), y(col.y)));
  const fills = [...svg.matchAll(/<circle [^>]*fill="(#[0-9a-f]{6})"/g)].map((m) => m[1]);
  assert.equal(fills.length, 4, `four dots: ${fills}`);
  assert.ok(fills[1] !== fills[3] && fills[0] === fills[2], `\`color(v)\` over two tables reads one range: ${fills}`);
  refuses(() => render_svg(plot(data(a), point, color(col.v, { limits: [0, 200] }),
    data(b), point, color(col.v), x(col.x), y(col.y))),
    /Give both bindings the same `limits`, or leave it out of both/);
});

// A category splits a density's rings (ruled 2026-12-11): written before the marks,
// `color(k)` reaches the bands, and each category's bands take its color, each one
// see-through. Written after `point`, the bands color themselves by their density,
// and each column draws a legend of its own (ruled 2026-12-12).
test("a category splits a density's bands, and their own density beside it draws its own legend", () => {
  const at = [0, 1, 2, 3, 4].map((i) => (i - 2) * 0.3);
  const two = { x: [], y: [], k: [] };
  for (const [k, cx] of [["a", 2], ["b", 3]]) {
    for (const i of at) for (const j of at) { two.x.push(cx + i); two.y.push(2 + j); two.k.push(k); }
  }
  const svg = render_svg(plot(data(two), x(col.x), y(col.y), color(col.k), point,
    layer(zone, density({ levels: 3 }))));
  const bands = [...svg.matchAll(/<path [^>]*fill-rule="evenodd"[^>]*>/g)].map((m) => m[0]);
  const inks = new Set(bands.map((b) => b.match(/fill="(#[0-9a-f]{6})"/)[1]));
  assert.ok(bands.length >= 3 && bands.every((b) => b.includes('fill-opacity="0.300"')) && inks.size === 2,
    `one see-through color per category: ${[...inks]}`);
  const beside = render_svg(plot(data(two), x(col.x), y(col.y), point, color(col.k),
    layer(zone, density({ levels: 3 }))));
  assert.ok(beside.includes(">K</text>") && beside.includes(">Level</text>"),
    "a density's own color beside another column should draw a legend for each");
});

// The cube's `dodge` names the floor axis it divides a cell along, and a point
// spreads there by `jitter` (ruled 2026-12-12). `along` reaches the wire only when
// set; a bare `dodge` in a cube asks which way; `along` is refused on a flat plot;
// and `point * jitter` draws in the cube. The same block runs in all four bindings.
test("the cube's dodge names its axis, and a point spreads there by jitter", () => {
  const people = data({
    travel_class: ["1st", "1st", "2nd", "2nd", "1st", "1st", "2nd", "2nd"],
    sex: ["Male", "Female", "Male", "Female", "Male", "Female", "Male", "Female"],
    fate: ["No", "No", "No", "No", "Yes", "Yes", "Yes", "Yes"],
    n: [118, 4, 154, 13, 57, 140, 14, 80],
  });
  const along = plot(people, layer(bar, sum, dodge({ along: "x" })), x(col.travel_class),
    y(col.fate), z(col.n), color(col.sex));
  const bare = plot(people, layer(bar, sum, dodge), x(col.travel_class), y(col.n), color(col.sex));
  assert.deepEqual(along.spec.layers[0].dodge, { along: "x" });
  assert.equal(bare.spec.layers[0].dodge, undefined);
  assert.ok(render_svg(along).includes("<svg"));
  refuses(() => render_svg(plot(people, layer(bar, sum, dodge), x(col.travel_class), y(col.fate),
    z(col.n), color(col.sex))), /`bar \* sum \* dodge\(along = "y"\)`/);
  refuses(() => render_svg(plot(people, layer(bar, sum, dodge({ along: "x" })), x(col.travel_class),
    y(col.n), color(col.sex))), /this plot is flat/);
  refuses(() => dodge({ along: 1 }), /`dodge\(\{ along: … \}\)` is "x" or "y"/);
  assert.ok(render_svg(plot(people, layer(point, jitter), x(col.travel_class), y(col.fate),
    z(col.n))).includes("<circle"));
});

// Two plots side by side on one category axis spread it over one slot range, so
// a ridgeline's taller ridges leave each row on its name's line in both; a
// `step * bin` outline keeps both outer edges inside the panel; and the ogive,
// `step * bin * cumulative`, ends at its total (ruled 2026-12-12). The same block
// runs in all four bindings.
test("ridgelines side by side share one slot range, a step outline keeps its edges, and an ogive ends at its total", () => {
  const g = data({
    group: ["a", "a", "a", "b", "b", "b", "c", "c", "c"],
    life: [40, 50, 55, 60, 62, 70, 72, 75, 80],
  });
  const rowsOf = (cell) => [...new Set([...cell.matchAll(/<line [^>]*y1="([-0-9.]+)"[^>]*y2="([-0-9.]+)"/g)]
    .filter((m) => m[1] === m[2]).map((m) => Number(m[1])))].sort((a, b) => a - b);
  const paged = render_svg(beside(
    plot(g, layer(area, density), x(col.life), y(col.group)),
    plot(g, layer(area, density({ reach: 1.5 })), x(col.life), y(col.group))));
  const cells = paged.split('<svg x="').slice(1);
  assert.equal(cells.length, 2);
  assert.deepEqual(rowsOf(cells[0]), rowsOf(cells[1]),
    "two ridgelines on one category axis should put each row at one height");
  const pointsOf = (svg) => svg.match(/<polyline points="([^"]*)"/)[1].split(" ")
    .map((p) => p.split(",").map(Number));
  const outline = render_svg(plot(g, layer(step, bin), x(col.life)));
  const clip = outline.match(/<clipPath[^>]*><rect[^>]*>/)[0];
  const px = Number(clip.match(/ x="([-0-9.]+)"/)[1]);
  const pw = Number(clip.match(/ width="([-0-9.]+)"/)[1]);
  const xs = pointsOf(outline).map((p) => p[0]);
  assert.ok(Math.min(...xs) > px + 1 && Math.max(...xs) < px + pw - 1,
    `a step * bin outline should keep both outer edges inside the panel: ${xs}`);
  const ys = pointsOf(render_svg(plot(g, layer(step, bin, cumulative), x(col.life)))).map((p) => p[1]);
  assert.ok(ys[ys.length - 1] === Math.min(...ys) && ys[0] === Math.max(...ys),
    `an ogive should start on the baseline and end at its total: ${ys}`);
});

// In the cube a binned bar cuts the floor into square cells, so `tiling: "rect"`
// draws the same plot as no tiling, and `"hex"` is refused as a column this engine
// does not draw, never with the interval reason a flat histogram gets. The same
// block runs in all four bindings.
test("a tiling in the cube is answered for the square cells it cuts", () => {
  const n = Array.from({ length: 60 }, (_, i) => i + 1);
  const tc = data({ a: n.map((i) => i % 9), b: n.map((i) => i % 7) });
  assert.equal(render_svg(plot(tc, layer(bar, bin), x(col.a), y(col.b), space())),
    render_svg(plot(tc, layer(bar, bin({ tiling: "rect" })), x(col.a), y(col.b), space())));
  assert.throws(
    () => render_svg(plot(tc, layer(bar, bin({ tiling: "hex" })), x(col.a), y(col.b), space())),
    (error) => {
      assert.ok(error instanceof GogError, `not a GogError: ${error}`);
      assert.match(error.message, /square cells/);
      assert.doesNotMatch(error.message, /bins one axis/);
      return true;
    });
});

// A refusal the 0.6.6 audit found offers a sentence that draws. `bin` over a
// category on an `interval` drew an empty panel; it is refused, and the span
// without `bin` draws. `path * contour * bin` gets the contour's message, not
// `line * bin`. A panel's theme on an arrangement shows the value written. The
// same block runs in all four bindings.
test("a refusal the 0.6.6 audit found offers a sentence that draws", () => {
  const t = data({ g: ["a", "b", "c", "a", "b", "c", "a", "b", "c", "a", "b", "c"],
    v: Array.from({ length: 12 }, (_, i) => (i + 1) * 1.5) });
  assert.throws(
    () => render_svg(plot(t, layer(interval, bin, range), x(col.g), y(col.v))),
    (error) => {
      assert.ok(error instanceof GogError, `not a GogError: ${error}`);
      assert.match(error.message, /so drop `bin`/);
      return true;
    });
  render_svg(plot(t, layer(interval, range), x(col.g), y(col.v)));
  const e = [], n = [], h = [];
  for (let j = 1; j <= 5; j++) for (let i = 1; i <= 5; i++) { e.push(i); n.push(j); h.push(i * j); }
  assert.throws(
    () => render_svg(plot(data({ e, n, h }), layer(path, contour, bin), x(col.e), y(col.n), color(col.h))),
    (error) => {
      assert.match(error.message, /describe the cells twice/);
      assert.doesNotMatch(error.message, /line \* bin|layer\(line, bin\)/);
      return true;
    });
  const p = plot(t, point, x(col.v), y(col.v));
  assert.throws(() => beside(p, p, theme({ sketch: true })),
    (error) => {
      assert.match(error.message, /theme\(\{ sketch: true \}\)/);
      return true;
    });
});

// A bare `dodge` in the cube whose strips would hold two rows of a group offers the
// summed way, which draws. Beside `contour`, a statistic is not sent to `line`. A
// number reaches the engine as written: 0.1 + 0.2 and 0.3 are two values. The
// sketch's refusal says "true or false" in words. A bare mark called is offered a
// sentence that draws, and the theme an arrangement refuses names no table. The same
// block runs in all four bindings.
test("what the 0.6.6 test round found offers a sentence that draws", () => {
  const tt = { class: [], survived: [], sex: [], n: [] };
  for (const c of ["First", "Second"]) for (const v of ["yes", "no"])
    for (const s of ["female", "male"]) for (const k of [1, 2]) {
      tt.class.push(c); tt.survived.push(v); tt.sex.push(s); tt.n.push(k * 10);
    }
  const said = (f) => {
    try { f(); return ""; } catch (error) {
      assert.ok(error instanceof GogError, `not a GogError: ${error}`);
      return error.message;
    }
  };
  assert.ok(said(() => render_svg(plot(data(tt), layer(bar, dodge), x(col.class), y(col.survived),
    z(col.n), color(col.sex)))).includes('bar * sum * dodge(along = "x")'));
  render_svg(plot(data(tt), layer(bar, sum, dodge({ along: "x" })), x(col.class), y(col.survived),
    z(col.n), color(col.sex)));
  const e = [], n = [], h = [];
  for (let j = 1; j <= 5; j++) for (let i = 1; i <= 5; i++) { e.push(i); n.push(j); h.push(i * j); }
  const m = said(() => render_svg(plot(data({ e, n, h }), layer(path, contour, proportion),
    x(col.e), y(col.n), color(col.h))));
  assert.match(m, /Draw the contour alone/);
  assert.doesNotMatch(m, /line \* proportion|layer\(line, proportion\)/);
  const dir = fs.mkdtempSync(nodePath.join(os.tmpdir(), "gog-exact-"));
  const file = nodePath.join(dir, "plot.json");
  save_json(plot(data({ a: [0.1 + 0.2, 0.3], b: [1, 2] }), point, x(col.a), y(col.b)), file);
  assert.ok(fs.readFileSync(file, "utf8").includes('"a":[0.30000000000000004,0.3]'));
  fs.rmSync(dir, { recursive: true });
  assert.match(said(() => theme({ sketch: "yes" })), /is true or false — true draws/);
  assert.ok(said(() => point(1)).includes("`plot(…, point, x(<column>), y(<column>))`"));
  // Every mark that takes no parameters (all but `box`), called with parentheses,
  // offers a sentence that draws: each placeholder becomes a column of a table
  // that fits it, and the sentence is drawn.
  const general = { a: [1, 1, 2, 2, 3, 3], b: [2, 1, 4, 3, 6, 5],
    g: ["p", "p", "q", "q", "r", "r"], n: ["u", "v", "w", "x", "y", "z"] };
  const surf = { e: [], f: [], h: [] };
  for (let j = 1; j <= 5; j++) for (let i = 1; i <= 5; i++) { surf.e.push(i); surf.f.push(j); surf.h.push(i * j); }
  const links = { f: ["p", "q", "r"], t: ["q", "r", "p"] };
  const names = Object.keys(gog).filter((k) => /^[A-Za-z_$][\w$]*$/.test(k));
  for (const m of ["point", "line", "area", "bar", "step", "interval", "ribbon",
    "text", "path", "rule", "zone", "surface", "edge"]) {
    const offer = said(() => gog[m](1)).match(/e\.g\. `([^`]*)`/)[1];
    const [tbl, cols] = m === "surface" ? [surf, ["e", "f", "h"]] : [general, ["a", "b", "n"]];
    let k = 0;
    const s = offer.replace(/<column>/g, () => `col.${cols[k++]}`)
      .replace(/<category>/g, "col.g").replace(/<from>/g, "col.f").replace(/<to>/g, "col.t")
      .replace("…", "data(t)");
    const t = m === "edge" ? links : tbl;
    render_svg(new Function(...names, "t", `return ${s};`)(...names.map((n) => gog[n]), t));
  }
  const q = plot(data({ v: [1, 2] }), point, x(col.v), y(col.v));
  const arranged = said(() => beside(q, q, theme({ grid: "none" })));
  assert.ok(arranged.includes("plot(…, theme") && !arranged.includes("data(df)"), arranged);
});

// A label with no color of its own is dark, or white where white is easier to read on
// the shape under it (ruled 2026-12-22). A color that is written stays, and a halo is
// the ground of its own letters. The same block runs in all four bindings.
test("a label is dark or white, whichever reads on the shape under it", () => {
  const cells = data({ g: ["a", "b"], h: ["k", "k"], v: [1, 9], n: ["low", "high"] });
  const inks = (...extra) => {
    const svg = render_svg(plot(cells, zone, x(col.g), y(col.h), color(col.v),
      palette(["white", "navy"]), text, label(col.n), ...extra));
    return ["low", "high"].map((n) => svg.match(new RegExp(`<text[^>]*fill="([^"]+)"[^>]*>${n}<`))[1]);
  };
  assert.deepEqual(inks(), ["#28283a", "#ffffff"]);
  assert.deepEqual(inks(style({ color: "gold" })), ["gold", "gold"]);
  assert.deepEqual(inks(style({ border_color: "white" })), ["#28283a", "#28283a"]);
});

// Two plots that read one column on one scale share its range, whichever way each runs
// it and whichever ticks it draws (ruled 2026-12-22). So bars of equal length show equal
// amounts in two plots back to back. The same block runs in all four bindings.
test("two plots that run one column in opposite directions share its scale", () => {
  const left = data({ age: ["a", "b"], people: [10, 40] });
  const right = data({ age: ["a", "b"], people: [20, 80] });
  const longest = (svg, fill) => Math.max(...svg.match(new RegExp(`<rect[^>]*fill="${fill}"[^>]*>`, "g"))
    .map((bar) => Number(bar.match(/ width="([0-9.]+)"/)[1])));
  for (const how of [{ reverse: true }, { ticks: [0, 50] }, { tick_count: 3 }]) {
    const svg = render_svg(beside(
      plot(left, bar, y(col.age), x(col.people, how), style({ color: "tomato" })),
      plot(right, bar, y(col.age), x(col.people), style({ color: "navy" }))));
    // The two panels may differ by a pixel or two, for the ticks' own margins.
    const twice = longest(svg, "navy") / longest(svg, "tomato");
    assert.ok(Math.abs(twice - 2) < 0.05, `${JSON.stringify(how)}: ${twice}`);
  }
});

// A mosaic's gap is the space between its cells (ruled 2026-12-22): 0 makes them touch,
// and a nested partition refuses it. The same block runs in all four bindings.
test("a gap sets the space between a mosaic's cells", () => {
  const counts = data({ g: ["a", "a", "b", "b"], h: ["k", "m", "k", "m"], n: [3, 1, 2, 2] });
  const between = (how = {}) => {
    const svg = render_svg(plot(counts, layer(zone, partition(col.g, col.h, { cross: true })), x(col.n),
      style({ color: "tomato", ...how })));
    const cells = svg.match(/<rect[^>]*fill="tomato"[^>]*>/g);
    const at = (c, name) => Number(c.match(new RegExp(` ${name}="([0-9.]+)"`))[1]);
    const left = cells.map((c) => at(c, "x"));
    const right = cells.map((c) => at(c, "x") + at(c, "width"));
    return Math.round(1000 * (Math.max(...left) - Math.min(...right)) / (Math.max(...right) - Math.min(...left))) + 0;
  };
  assert.deepEqual([between(), between({ gap: 0 }), between({ gap: 0.1 })], [20, 0, 100]);
  assert.throws(() => render_svg(plot(counts, layer(zone, partition(col.g, col.h)), x(col.n), style({ gap: 0.1 }))),
    /this `partition` is nested/);
});

// A line breaks at a value the limits leave out (ruled 2026-12-22), as at a missing one,
// and a fitted curve is drawn up to the limit. The same block runs in all four bindings.
test("a line breaks at a value the limits leave out, and a fitted curve is cut there", () => {
  const strokes = (v, mark) => {
    const said = [];
    const write = process.stderr.write;
    process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
    try {
      const svg = render_svg(plot(data({ day: [1, 2, 3, 4, 5, 6, 7], v }), mark, x(col.day),
        y(col.v, { limits: [0, 50] })));
      return { n: svg.split("<polyline").length - 1, said: said.join("") };
    } finally {
      process.stderr.write = write;
    }
  };
  const past = [10, 20, 30, 90, 30, 20, 10];
  const rows = strokes(past, line);
  assert.equal(rows.n, 2);
  assert.match(rows.said, /excludes 1 of 7 rows/);
  const means = strokes(past, layer(line, mean));
  assert.equal(means.n, 2);
  assert.match(means.said, /leaves out 1 of 7 computed values/);
  assert.equal(strokes(past, layer(line, smooth)).n, 1);
  const lone = strokes([10, 20, 90, 30, 90, 20, 10], line);
  assert.equal(lone.n, 2);
  assert.match(lone.said, /1 value here has no neighbor/);
});

// `theme({ ratio: "units" })` draws one unit on x as long as one unit on y, so 20
// units up are twice 10 units across, whatever shape the image is. The same block
// runs in all four bindings.
test("equal units draw one unit as long on both axes", () => {
  const t = data({ u: [0, 10, 0], v: [0, 0, 20], k: ["a", "b", "c"] });
  const svg = render_svg(plot(t, point, x(col.u), y(col.v), theme({ ratio: "units" })));
  const at = [...svg.matchAll(/<circle cx="([^"]*)" cy="([^"]*)"/g)].map((m) => [Number(m[1]), Number(m[2])]);
  const across = at[1][0] - at[0][0];
  const up = at[0][1] - at[2][1];
  assert.ok(across > 20 && Math.abs(up / across - 2) < 0.01, `${across} across, ${up} up`);
  refuses(() => render_svg(plot(t, point, x(col.k), y(col.v), theme({ ratio: "units" }))),
    /holds categories, which have no unit/);
  refuses(() => theme({ ratio: "equal" }), /or `"units"`/);
});

// A name at the edge of a map is drawn whole, a label the panel's edge cuts is named in a
// message, and a zone the map cannot draw is refused once (ruled 2026-12-22). The same
// block runs in all four bindings.
test("a map makes room for its names, and a label the edge cuts is named", () => {
  const cities = data({ lon: [126.98, 129.08, 126.85, 128.59], lat: [37.57, 35.18, 35.16, 38.2],
    place: ["Seoul", "Busan Metropolitan City", "Gwangju", "Sokcho"] });
  const named = (limits, ...more) => plot(cities, point, x(col.lon, limits ? { limits } : {}), y(col.lat),
    text, label(col.place), style({ nudge: "right" }), ...more);
  const told = (p) => {
    const said = [];
    const write = process.stderr.write;
    process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
    try { render_svg(p); } finally { process.stderr.write = write; }
    return said.join("");
  };
  assert.equal(told(named(null, map())), "");
  for (const p of [named(), named([null, 129.1], map())]) {
    assert.match(told(p), /the label "Busan Metropolitan City" runs past the edge of its panel/);
  }
  assert.equal(told(named([null, 130])), "");
  assert.throws(() => render_svg(plot(cities, layer(zone, count), x(col.lon), y(col.lat), map())), (e) => {
    const fatal = String(e.message).split("\n")
      .filter((l) => l.startsWith("gog: ") && !l.includes("nothing was rendered"));
    return fatal.length === 1 && fatal[0].includes("`count` cuts none");
  });
});

// A map of part of the earth is centered on it, `limits` cut a region at the edge and
// keep its shape, and `free` on a map is refused (ruled 2026-12-23). The same block runs
// in all four bindings.
test("a map is centered on its part of the earth, and `limits` cut a region at the edge", () => {
  const asia = data({ lon: [80, 100, 100, 120], lat: [40, 30, 45, 40] });
  const at = [...render_svg(plot(asia, point, x(col.lon), y(col.lat), map()))
    .matchAll(/<circle cx="([0-9.]+)/g)].map((m) => Number(m[1]));
  assert.equal(at.length, 4);
  assert.ok(Math.abs(at[1] - at[2]) < 0.02 && Math.abs(at[0] + at[3] - 2 * at[1]) < 0.02, String(at));
  const lands = data({
    lon: [0, 10, 10, 0, 0, 10, 60, 60, 10, 10, 70, 80, 80, 70],
    lat: [40, 40, 50, 50, 40, 40, 40, 50, 50, 40, 40, 40, 50, 40],
    land: [...Array(5).fill("near"), ...Array(5).fill("wide"), ...Array(4).fill("far")],
  });
  const said = [];
  const write = process.stderr.write;
  let svg;
  process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
  try {
    svg = render_svg(plot(lands, zone, x(col.lon, { limits: [-5, 20] }), y(col.lat, { limits: [38, 52] }),
      group(col.land), color(col.land), map()));
  } finally { process.stderr.write = write; }
  assert.match(said.join(""), /leaves 1 of 3 regions of `land` outside the map/);
  assert.equal(svg.split('fill-rule="evenodd"').length - 1, 2);
  assert.ok(!svg.includes(">far<"));
  assert.throws(() => render_svg(plot(lands, point, x(col.lon, { free: true }), y(col.lat), map(), across(col.land))),
    /does not draw it on a `map\(\)`/);
});

// A world map is the whole earth inside its own edge, labeled with directions and with
// no axis names; countries under other marks are land; a region with no value is gray
// and said; `text` names each region once (ruled 2026-12-23). The same block runs in all
// four bindings.
test("a world map is the whole earth, its land and its missing values are gray, and `text` names each region once", () => {
  const told = (...atoms) => {
    const said = [];
    const write = process.stderr.write;
    process.stderr.write = (chunk) => { said.push(String(chunk)); return true; };
    try {
      return { svg: render_svg(plot(...atoms)), said: said.join("") };
    } finally { process.stderr.write = write; }
  };
  const has = (svg, word) => svg.split(word).length - 1;
  const five = (word) => Array(5).fill(word);
  const lands = data({
    lon: [-100, -40, -40, -100, -100, 10, 90, 90, 10, 10, 100, 104, 104, 100, 100],
    lat: [0, 0, 40, 40, 0, 0, 0, 40, 40, 0, 0, 0, 4, 4, 0],
    land: [...five("West"), ...five("East"), ...five("A long name")],
    life: [...five(70), ...five(null), ...five(80)],
  });
  const towns = data({ lon: [-60, 50], lat: [10, 20], town: ["Aton", "Beton"] });
  const shapes = [lands, zone, x(col.lon), y(col.lat), group(col.land)];
  const world = told(...shapes, towns, point, x(col.lon), y(col.lat), map()).svg;
  for (const word of [">60\u00b0N<", ">120\u00b0W<", ">0\u00b0<"]) assert.ok(world.includes(word), word);
  assert.deepEqual([has(world, ">Lon<"), has(world, 'fill="#cdd0d8"'), has(world, 'height="600"')], [0, 3, 0]);
  assert.equal(has(told(...shapes, map(), x_label("Longitude")).svg, ">Longitude<"), 1);
  assert.equal(has(told(...shapes, map()).svg, 'fill="#cdd0d8"'), 0, "countries drawn alone keep the default color");
  const filled = told(...shapes, color(col.life), map());
  assert.ok(has(filled.svg, ">no data<") === 1 && has(filled.svg, 'fill="#cdd0d8"') > 0);
  assert.equal(filled.said, "");
  const names = [lands, group(col.land), x(col.lon), y(col.lat), zone, text, label(col.land)];
  const named = told(...names, map()).svg;
  assert.deepEqual([">West<", ">East<", ">A long name<"].map((w) => has(named, w)), [1, 1, 1]);
  const crowded = told(...names, style({ size: 60 }), map());
  assert.equal(has(crowded.svg, ">A long name<"), 0);
  assert.match(crowded.said, /1 of 3 regions have no label/);
  assert.throws(() => render_svg(plot(towns, text, x(col.lon), y(col.lat), group(col.town), label(col.town), map())),
    /not the outline of one/);
  // Limits that cover the whole earth put their middle in the middle of the map, and
  // longitude is counted in them: -60 is 300.
  const pacific = [-60, 300].map((west) => told(lands, zone, x(col.lon, { limits: [-30, 330] }), y(col.lat),
    group(col.land), data({ lon: [west, 50], lat: [10, 20] }), point, x(col.lon), y(col.lat), map()));
  assert.deepEqual([has(pacific[0].svg, ">150\u00b0E<"), has(pacific[0].svg, ">90\u00b0W<"), has(pacific[0].svg, "<circle")], [1, 1, 2]);
  assert.equal(pacific[0].said, "");
  assert.equal(pacific[0].svg, pacific[1].svg);
  // A map's height follows its shape, so it has decimals, and its block still shrinks
  // to its column.
  assert.match(svg_block(pacific[0].svg),
    /<svg[^>]* height="\d+\.\d+" style="max-width:100%;height:auto;"/);
});
