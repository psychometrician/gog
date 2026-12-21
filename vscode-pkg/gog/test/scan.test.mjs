// The scanner on small cases, one rule at a time. Run with `node --test test/`.
//
// Each case writes the expected result inline: `[word:ink]` around every word
// that should be painted, nothing around words that should not.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { analyze, bookAt, hoverText } = require("../src/scan.js");
const VOCABULARY = require("../src/vocabulary.json");

const SHORT = { table: "ta", mark: "ma", channel: "ch", transform: "tr", refine: "re", operator: "op" };

function painted(text, languageId) {
  const { hits } = analyze(text, languageId);
  let out = "";
  let at = 0;
  for (const h of hits) {
    out += text.slice(at, h.from) + `[${text.slice(h.from, h.to)}:${SHORT[h.ink]}]`;
    at = h.to;
  }
  return out + text.slice(at);
}

function expectPainted(languageId, expected) {
  const plain = expected.replace(/\[([^\]:]+):[a-z]{2}\]/g, "$1");
  assert.equal(painted(plain, languageId), expected);
}

test("R: a sentence, across lines joined by a trailing +", () => {
  expectPainted("r", [
    'p <- [data:ta](gm) + [point:ma] + [x:ch](gdp, scale = "log") + [y:ch](life) +',
    '  [color:ch](continent) +',
    '  [title:re]("The health and wealth of nations")',
  ].join("\n"));
});

test("R: strings, comments and backticked names are never read", () => {
  expectPainted("r", '# point line bar\n[data:ta](df) + [bar:ma] * [bin:tr] + [x:ch](`count`) + [title:re]("count by bin")');
});

test("R: argument names are not atoms", () => {
  expectPainted("r", '[data:ta](cars) + [point:ma] + [x:ch](wt) + [y:ch](mpg) + [style:re](color = "tomato", size = 3)');
});

test("R: code that is not gog stays plain, even in the same file", () => {
  expectPainted("r", [
    "library(gog)",
    'ggplot(df, aes(x, y)) + geom_point() + labs(title = "count")',
    "total <- sum(count)",
    "[data:ta](df) + [line:ma] + [x:ch](year) + [y:ch](sales)",
    "growth <- data.frame(day = 1:4)",
  ].join("\n"));
});

test("floor: a transform in a sentence, the language's own function outside one", () => {
  expectPainted("r", [
    "half <- floor(nrow(gm) / 2)",
    "[data:ta](gm) + [point:ma] + [x:ch](gdp) + [y:ch](life) + [z:ch](pop) + [point:ma] * [floor:tr]",
  ].join("\n"));
  expectPainted("julia", [
    "n = Base.floor(Int, 2.5)",
    "p = [data:ta](gm) + [point:ma] + [x:ch](:gdp) + [y:ch](:life) + [z:ch](:pop) + [point:ma] * [floor:tr]",
  ].join("\n"));
});

test("R: a plot assigned once is gog wherever it is joined", () => {
  expectPainted("r", [
    "p <- [data:ta](gm) + [point:ma] + [x:ch](gdp) + [y:ch](life)",
    "p + [facet:re](continent)",
    "p | [data:ta](gm) + [bar:ma] * [bin:tr] + [x:ch](life)",
    "if (p2 < 0.05) n <- count(rows)",
  ].join("\n"));
});

test("a block, gog's words joined with no table, is gog, and so is its name", () => {
  expectPainted("r", [
    'house <- [theme:re]("bw") + [palette:re]("okabe")',
    "means <- [bar:ma] * [mean:tr] + [style:re](opacity = 0.5)",
    "[data:ta](gm) + [point:ma] + [x:ch](gdp) + [y:ch](life) + house",
    "total <- count + 1",
    'one <- theme("bw")',
  ].join("\n"));
  expectPainted("python", 'house = [theme:re]("bw") + [palette:re]("okabe")');
  expectPainted("julia", 'house = [theme:re]("bw") + [palette:re]("okabe")');
  expectPainted("javascript", [
    'import { theme, palette, layer, bar, mean, style } from "grammar-of-graphics";',
    'const house = [[theme:re]("bw"), [palette:re]("okabe")];',
    "const means = [[layer:op]([bar:ma], [mean:tr]), [style:re]({ opacity: 0.5 })];",
    'const names = ["bw", "okabe"];',
  ].join("\n"));
});

test("R: a variable named like a word is the author's name, not an atom", () => {
  expectPainted("r", "x <- [data:ta](df) + [point:ma] + [x:ch](a) + [y:ch](b)\nline = [data:ta](df) + [line:ma]");
});

test("R: a block's braces end statements", () => {
  expectPainted("r", [
    "make <- function(d) {",
    "  n <- count(d)",
    "  [data:ta](d) + [line:ma] + [x:ch](year) + [y:ch](sales)",
    "}",
  ].join("\n"));
});

test("R: the package prefix is allowed, other prefixes are not", () => {
  expectPainted("r", "gog::[data:ta](gm) + gog::[point:ma] + gog::[x:ch](gdp)\nother::data(gm) + other::point");
});

test("Python: columns through col are not atoms, even when named like one", () => {
  expectPainted("python", [
    "q = ([data:ta](gm)",
    "     + [bar:ma] * [bin:tr]",
    "     + [x:ch](col.count))  # count is a column",
    'p = [data:ta](gm) + [point:ma] + [x:ch](col.gdp, scale="log") + [color:ch](col["text"])',
  ].join("\n"));
});

test("Python: an imported alias works as a prefix", () => {
  expectPainted("python", "import gog as g\ns = g.[data:ta](gm) + g.[point:ma] + g.[x:ch](g.col.gdp)\nh = np.data(gm)");
});

test("Python: builtins outside a sentence stay plain", () => {
  expectPainted("python", "for i in builtins.range(10):\n    total = sum(values)\n[data:ta](t) + [area:ma] + [x:ch](col.t)");
});

test("Julia: symbols, block comments and the adjoint", () => {
  expectPainted("julia", [
    "#= point =#",
    "p = [data:ta](gm) + [point:ma] + [x:ch](:gdp) + [y:ch](:count)",
    'q = [data:ta](cars) + [line:ma] + [x:ch](:wt) + [style:re](color = "red")',
    "A = B'",
    "v = sum(xs)",
  ].join("\n"));
});

test("JavaScript: operator words, option objects and template strings", () => {
  expectPainted("javascript", [
    'import { plot, data, point, x, y, color, beside, layer, bar, bin, col } from "grammar-of-graphics";',
    "const p = [plot:op]([data:ta](gm), [point:ma], [x:ch](col.gdp, { scale: \"log\" }), [y:ch](col.life),",
    "  [color:ch](col.continent));",
    "const both = [beside:op](p, [plot:op]([data:ta](gm), [layer:op]([bar:ma], [bin:tr]), [x:ch](col.count)));",
    "const line = items.map((d) => d.count).filter((v) => /title/.test(`${v} point`));",
  ].join("\n"));
});

test("JavaScript: a file that does not import gog has no gog in it", () => {
  expectPainted("javascript", [
    "const rows = await query(sql, [count, max]);",
    "const avg = rows + 1;",
  ].join("\n"));
});

test("JavaScript: only the words a file imports are gog's", () => {
  expectPainted("typescript", [
    'import { plot, data, point as pt } from "grammar-of-graphics";',
    "import { query } from \"./db.js\";",
    "const rows = await query(sql, [count, max]);",
    "const p: Plot = [plot:op]([data:ta](gm), pt, point);",
  ].join("\n"));
});

test("JavaScript: words unpacked from a namespace import are gog's", () => {
  expectPainted("javascript", [
    'import * as g from "grammar-of-graphics";',
    "const { plot, data, bar } = g;",
    "[plot:op]([data:ta](gm), [bar:ma], g.[point:ma], line);",
  ].join("\n"));
});

test("JavaScript: a conditional's colon does not make an argument name", () => {
  expectPainted("javascript", [
    'import { plot, data, point, line } from "grammar-of-graphics";',
    "[plot:op]([data:ta](gm), big ? [point:ma] : [line:ma]);",
  ].join("\n"));
});

test("JavaScript: a notebook's cells share their imports and plots", () => {
  const { notebookContext } = require("../src/scan.js");
  const cells = [
    { text: 'import { plot, data, point, title } from "grammar-of-graphics";', languageId: "javascript" },
    { text: "const p = plot(data(gm), point);", languageId: "javascript" },
    { text: 'plot(p, title("Later"));', languageId: "javascript" },
  ];
  const context = notebookContext(cells);
  assert.deepEqual([...context.plots], ["p"]);
  assert.equal(analyze(cells[2].text, "javascript", context).hits.length, 2);
  assert.equal(analyze(cells[1].text, "javascript", { plots: new Set(), imports: null }).hits.length, 0);
});

test("JavaScript: a namespace import works as a prefix", () => {
  expectPainted("javascript", 'import * as g from "grammar-of-graphics";\ng.[plot:op](g.[data:ta](gm), g.[point:ma], g.[x:ch](g.col.gdp));');
});

test("R: rightward assignment records the plot, and the value is gog", () => {
  expectPainted("r", [
    "[data:ta](gm) + [point:ma] -> p",
    "[data:ta](gm) + [line:ma] ->> q",
    'p + [title:re]("Later")',
  ].join("\n"));
});

test("R: a lone data() call is base R's dataset loader", () => {
  expectPainted("r", [
    "data(iris)",
    'utils::data("Boston", package = "MASS")',
    "gog::[data:ta](gm)",
    "p <- [data:ta](iris)",
  ].join("\n"));
});

test("Python and Julia: a type written after the name still records the plot", () => {
  expectPainted("python", "p: Plot = [data:ta](gm) + [point:ma]\np + [title:re](lab)\nelse_ = 1");
  expectPainted("julia", "p::Plot = [data:ta](gm) + [point:ma]\np + [title:re](lab)\nf = x -> x + 1");
});

test("A letter of any script is part of a name", () => {
  expectPainted("r", "[data:ta](gm) + [point:ma] + éx(gdp) + [y:ch](life_é)");
});

test("A chain of plots each built from the last is settled quickly", () => {
  let text = "p0 <- data(gm) + point\n";
  for (let i = 1; i <= 2000; i++) text += `p${i} <- p${i - 1} + title("t")\n`;
  const started = Date.now();
  const { plots } = analyze(text, "r");
  assert.equal(plots.size, 2001);
  assert.ok(Date.now() - started < 500, `took ${Date.now() - started} ms`);
});

test("Quarto: only code chunks are read, and plots carry across chunks", () => {
  expectPainted("quarto", [
    "Prose mentions `point` and data(gm), and stays plain.",
    "",
    "```{r}",
    "#| echo: false",
    "p <- [data:ta](gm) + [point:ma] + [x:ch](gdp)",
    "```",
    "",
    "```{r}",
    'p + [title:re]("Later")',
    "```",
    "",
    "```{python}",
    "[data:ta](gm) + [bar:ma] * [bin:tr] + [x:ch](col.gdp)",
    "```",
    "",
    "```bash",
    "data(gm) + point",
    "```",
  ].join("\n"));
});

test("Languages it does not know are left alone", () => {
  assert.deepEqual(analyze("data(gm) + point", "plaintext").hits, []);
});

// The hover: a painted word links to the place in the book that teaches it.

function hoverOn(text, languageId, word, nth = 0) {
  let at = -1;
  for (let i = 0; i <= nth; i++) at = text.indexOf(word, at + 1);
  return bookAt(analyze(text, languageId).hits, at + 1);
}

test("A painted word links to its place in the book", () => {
  const r = "p <- data(gm) + point + x(gdp) + y(life) + smooth_band\n";
  const point = hoverOn(r, "r", "point");
  assert.equal(point.word, "point");
  assert.equal(point.kind, "mark");
  assert.match(point.url, /\/marks\/point\.html$/);
  const band = hoverOn(r, "r", "smooth_band");
  assert.match(band.url, /\/summaries\.html#smooth_band-/);
  assert.equal(hoverText(band), `gog transform · [read about \`smooth_band\` in the gog book](${band.url})`);
});

test("A word that is not painted has no link", () => {
  const r = "total <- sum(count)\np <- data(gm) + point + x(gdp) + y(life)\n";
  assert.equal(hoverOn(r, "r", "sum"), null);
  assert.equal(hoverOn(r, "r", "count"), null);
  assert.equal(hoverOn(r, "r", "gdp"), null);
  const py = "p = data(gm) + point + x(col.gdp) + y(col.life) + style(color = 'red')\n";
  assert.equal(hoverOn(py, "python", "color"), null);
  assert.equal(hoverOn(py, "python", "point").kind, "mark");
});

test("The link is found at either end of the word", () => {
  const r = "data(gm) + point + x(gdp) + y(life)";
  const { hits } = analyze(r, "r");
  const from = r.indexOf("point");
  assert.equal(bookAt(hits, from).word, "point");
  assert.equal(bookAt(hits, from + 5).word, "point");
  assert.equal(bookAt(hits, from + 6), null);
});

test("Every word, JavaScript's operator words too, has a place in the book", () => {
  for (const word of Object.keys(VOCABULARY.inks)) {
    const place = VOCABULARY.book[word];
    assert.ok(place, word);
    assert.match(place.url, /^https:\/\/\S+\.html(#[^#\s]+)?$/, word);
  }
});
