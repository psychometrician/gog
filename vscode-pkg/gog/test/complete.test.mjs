// The completion on small cases. Run with `node --test test/`.
//
// Each case writes `|` where the cursor stands; it is taken out before the
// text is read. The last `|` is the cursor, so a case can pipe with `|>`.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const {
  contextAt, columnItems, settingItems, valueItems, bookTableItems, bookColumns, fileColumns,
} = require("../src/complete.js");
const { headerOf } = require("../src/csv.js");
const VOCABULARY = require("../src/vocabulary.json");

function at(source, languageId, shared) {
  const cursor = source.lastIndexOf("|");
  assert.ok(cursor >= 0, "the case has no cursor");
  return contextAt(source.slice(0, cursor) + source.slice(cursor + 1), languageId, cursor, shared);
}

// Only the fields a case states are compared.
function expectContext(source, languageId, expected, shared) {
  const got = at(source, languageId, shared);
  assert.ok(got, `no completion at the cursor in: ${source}`);
  for (const [key, value] of Object.entries(expected)) assert.deepEqual(got[key], value, `${key} in: ${source}`);
}

function expectNone(source, languageId, shared) {
  assert.equal(at(source, languageId, shared), null, `a completion was offered in: ${source}`);
}

test("R: a column inside a channel, from the nearest data() before it", () => {
  expectContext('p <- data(gm) + point + x(gd|', "r", { kind: "column", table: { name: "gm" } });
  expectContext('data(gm) + point + x(gdp) + y(|)', "r", { kind: "column", table: { name: "gm" } });
  expectContext('data(a) + point + x(u) +\n  data(b) + line + x(|)', "r", { table: { name: "b" } });
  expectContext('gog::data(gm) + point + gog::x(|)', "r", { kind: "column" });
  const got = at('data(gm) + point + x(gd|)', "r");
  assert.equal(got.to - got.from, 2);
});

test("R: only the arguments that are columns", () => {
  expectContext('data(gm) + point + x(field = g|)', "r", { kind: "column" });
  expectContext('data(gm) + bar + x(continent) + facet(continent, within = re|)', "r", { kind: "column" });
  expectContext('data(gm) + edge * layout(from, |)', "r", { kind: "column" });
  expectContext('data(gm) + zone * partition(region, |)', "r", { kind: "column" });
  expectNone('data(gm) + point + x(gdp, scale = |)', "r");
  expectNone('data(gm) + point + x(gdp, |)', "r");
  expectNone('data(gm) + point + x(log(|))', "r");
  expectNone('data(gm) + point + x(gdp, limits = c(0, |))', "r");
});

test("R: nothing outside a gog sentence, in a comment or in a string", () => {
  expectNone('labs(x = |)', "r");
  expectNone('x(|)', "r");
  expectNone('# data(gm) + point + x(|', "r");
  expectNone('data(gm) + point + title("x(|")', "r");
  expectNone('my.x(|)', "r");
});

test("R: a plot joined later reads the table of the statement that made it", () => {
  expectContext('p <- data(gm) + point + x(gdp)\np + color(|)', "r", { table: { name: "gm" } });
  expectContext('p <- data(gm) + point\nq <- p + x(gdp)\nq + y(|)', "r", { table: { name: "gm" } });
  expectContext('data(gm) + point -> p\np + y(|)', "r", { table: { name: "gm" } });
});

test("R: a table piped into data()", () => {
  expectContext('gm |> data() + point + x(|)', "r", { table: { name: "gm" } });
});

test("where a table held by a variable was read from", () => {
  expectContext('gm <- gog_table("gapminder_2007")\ndata(gm) + point + x(|)', "r",
    { table: { name: "gm" }, source: { book: "gapminder_2007" } });
  expectContext('gm <- read.csv("data/gm.csv")\ndata(gm) + point + x(|)', "r", { source: { file: "data/gm.csv" } });
  expectContext('gm <- readr::read_csv("gm.csv")\ndata(gm) + point + x(|)', "r", { source: { file: "gm.csv" } });
  expectContext('gm <- read.csv("https://example.org/gm.csv")\ndata(gm) + point + x(|)', "r", { source: null });
  expectContext('gm <- read.csv("a.csv")\ngm <- read.csv("b.csv")\ndata(gm) + point + x(|)', "r", { source: { file: "b.csv" } });
  expectContext('raw <- read.csv("a.csv")\ngm <- raw\ndata(gm) + point + x(|)', "r", { source: { file: "a.csv" } });
  expectContext('data(gog_table("gapminder_2007")) + point + x(|)', "r",
    { table: { book: "gapminder_2007" }, source: { book: "gapminder_2007" } });
  expectContext('import pandas as pd\ngm = pd.read_csv(r"data\\gm.csv")\np = data(gm) + point + x(col.|)', "python",
    { source: { file: "data\\gm.csv" } });
  expectContext('using CSV, DataFrames\ngm = CSV.read("gm.csv", DataFrame)\np = data(gm) + point + x(:|)', "julia",
    { source: { file: "gm.csv" } });
  expectContext('const gm = await gog_table("gapminder_2007");\nconst p = plot(data(gm), point, x(col.|));', "javascript",
    { source: { book: "gapminder_2007" } }, { imports: new Set(["plot", "data", "point", "x", "col"]) });
});

test("Python: a column after col., also behind the module's name", () => {
  expectContext('p = data(gm) + point + x(col.li|)', "python", { kind: "column", table: { name: "gm" } });
  expectContext('import gog\np = gog.data(gm) + gog.point + gog.x(gog.col.|)', "python", { kind: "column" });
  expectNone('p = data(gm) + point + x(obj.col.|)', "python");
  expectNone('y = col.|', "python");
});

test("Julia: a column after a colon that starts a symbol", () => {
  expectContext('p = data(gm) + point + x(:li|)', "julia", { kind: "column", table: { name: "gm" } });
  expectContext('p = data(gm) + path * cluster(:value, over = :|)', "julia", { kind: "column" });
  expectNone('p = data(gm) + point + x(gdp[1:|])', "julia");
  expectNone('p::|', "julia");
});

test("JavaScript: a column after col., only in a file that imports gog", () => {
  const head = 'import { plot, data, point, x, col } from "grammar-of-graphics";\n';
  expectContext(head + 'const p = plot(data(gm), point, x(col.|));', "javascript", { kind: "column" });
  expectNone('const p = plot(data(gm), point, x(col.|));', "javascript");
  expectNone(head + 'const p = plot(data(gm), point, style({ |}));', "javascript");
});

test("style(): settings in Python and Julia, for the mark before it", () => {
  expectContext('p = data(gm) + bar + x(col.a) + style(|)', "python",
    { kind: "setting", mark: "bar", given: new Set() });
  expectContext('p = data(gm) + bar + x(col.a) + style(color="red", |)', "python",
    { kind: "setting", given: new Set(["color"]) });
  expectContext('p = data(gm) + point + x(:a) + style(; si|)', "julia", { kind: "setting", mark: "point" });
  expectContext('p = data(gm) + point + x(:a) + style(|)', "julia", { kind: "setting" });
  expectContext('p = data(gm) + point\nq = p + style(|)', "python", { kind: "setting", mark: "point" });
  // R's and JavaScript's language servers list the names already.
  expectNone('data(gm) + point + style(|)', "r");
});

test("style(): a setting's values inside its quotes", () => {
  expectContext('data(gm) + rule + style(reach = "e|")', "r", { kind: "value", setting: "reach", mark: "rule" });
  expectContext("p = data(gm) + bar + style(pattern='|')", "python", { kind: "value", setting: "pattern", mark: "bar" });
  expectContext('p = data(gm) + line + style(; pattern = "|")', "julia", { kind: "value", mark: "line" });
});

test("gog_table(): the book's tables, in any statement", () => {
  expectContext('gm <- gog_table("gap|")', "r", { kind: "book_table" });
  expectContext('gm = gog.gog_table("|")', "python", { kind: "book_table" });
  expectNone('# gm <- gog_table("|")', "r");
  expectNone('gm <- my_gog_table("|")', "r");
});

test("Quarto: a chunk reads the plots and tables of the chunks before it", () => {
  const doc = [
    "Some prose with data(gm) + x(|) in it.",
  ].join("\n");
  expectNone(doc, "quarto");
  const chunks = [
    "```{r}", 'gm <- gog_table("gapminder_2007")', "p <- data(gm) + point + x(gdp)", "```",
    "", "Text.", "",
    "```{r}", "p + color(|)", "```",
  ].join("\n");
  expectContext(chunks, "quarto", { kind: "column", lang: "r", table: { name: "gm" }, source: { book: "gapminder_2007" } });
  const python = ["```{python}", "p = data(gm) + point", "```", "```{r}", "q + color(|)", "```"].join("\n");
  expectNone(python, "quarto");
});

test("notebook: a cell reads the plots and tables of the other cells", () => {
  const cells = [
    { text: 'gm <- gog_table("gapminder_2007")', languageId: "r" },
    { text: "p <- data(gm) + point + x(gdp)", languageId: "r" },
    { text: "p + color()", languageId: "r" },
  ];
  expectContext("p + color(|)", "r", { table: { name: "gm" }, source: { book: "gapminder_2007" } },
    { plots: new Set(["p"]), cells, cellIndex: 2 });
});

test("a column's name as each language writes it", () => {
  const columns = [{ name: "gdp", type: "dbl [142]" }, { name: "life exp" }, { name: "if" }];
  const items = (source, languageId) => columnItems(at(source, languageId), columns, "gm in the session");

  const r = items("data(gm) + point + x(g|)", "r");
  assert.deepEqual(r.map((i) => i.insert), ["gdp", "`life exp`", "`if`"]);
  assert.equal(r[0].detail, "dbl [142] · gm in the session");

  const py = items("p = data(gm) + point + x(col.g|)", "python");
  assert.deepEqual(py.map((i) => i.insert), ["gdp", 'col["life exp"]', 'col["if"]']);
  assert.equal(py[1].filter, "col.life exp");
  assert.equal(py[1].from, py[0].from - 4);

  const jl = items("p = data(gm) + point + x(:g|)", "julia");
  assert.deepEqual(jl.map((i) => i.insert), ["gdp", 'Symbol("life exp")', 'Symbol("if")']);
  assert.equal(jl[1].from, jl[0].from - 1);

  const js = columnItems(at('import { plot, data, point, x, col } from "grammar-of-graphics";\nplot(data(gm), point, x(col.|))',
    "javascript"), columns, "x");
  assert.deepEqual(js.map((i) => i.insert), ["gdp", 'col["life exp"]', "if"]);
});

test("style() settings: only those the mark takes, with their values", () => {
  const point = settingItems(at("p = data(gm) + point + style(|)", "python"));
  const names = point.map((i) => i.label);
  assert.ok(names.includes("shape") && names.includes("border_color"));
  assert.ok(!names.includes("caps"), "a point has no whiskers");
  assert.ok(!names.includes("pattern"), "a point has no texture");
  assert.equal(point.find((i) => i.label === "shape").insert, 'shape="$1"');
  assert.equal(point.find((i) => i.label === "size").insert, "size=");
  assert.equal(point.find((i) => i.label === "color").documentation, "Taken by every mark.");

  const julia = settingItems(at("p = data(gm) + interval + style(caps = false, |)", "julia"));
  assert.ok(julia.some((i) => i.label === "center"));
  assert.ok(!julia.some((i) => i.label === "caps"), "already written");
  assert.equal(julia.find((i) => i.label === "center").insert, "center = ");

  const unknown = settingItems(at("q = p2 + style(|)", "python", { plots: new Set(["p2"]) }));
  assert.equal(unknown.length, Object.keys(VOCABULARY.settings).length);
});

test("style() values follow the mark: strokes for a line, fills for a bar", () => {
  const bar = valueItems(at('data(gm) + bar + style(pattern = "|")', "r")).map((i) => i.label);
  const line = valueItems(at('data(gm) + line + style(pattern = "|")', "r")).map((i) => i.label);
  assert.ok(bar.includes("hatch") && !bar.includes("dashed"));
  assert.ok(line.includes("dashed") && !line.includes("hatch"));
  assert.deepEqual(valueItems(at('data(gm) + point + style(color = "|")', "r")), []);
});

test("the book's tables and their columns", () => {
  const items = bookTableItems(at('gm <- gog_table("|")', "r"));
  const gm = items.find((i) => i.label === "gapminder_2007");
  assert.equal(gm.detail, "country, continent, year, life, population, gdp");
  assert.deepEqual(bookColumns("gapminder_2007").map((c) => c.name), ["country", "continent", "year", "life", "population", "gdp"]);
  assert.equal(bookColumns("no_such_table"), null);
});

test("a header line, however it is written", () => {
  assert.deepEqual(headerOf('"country","continent","gdp"\n"a","b",1'), ["country", "continent", "gdp"]);
  assert.deepEqual(headerOf("﻿a,b,c\r\n1,2,3"), ["a", "b", "c"]);
  assert.deepEqual(headerOf("a;b;c\n1,5;2;3"), ["a", "b", "c"]);
  assert.deepEqual(headerOf("a\tb c\td"), ["a", "b c", "d"]);
  assert.deepEqual(headerOf('"","x","say ""hi"""'), ["x", 'say "hi"']);
  assert.deepEqual(headerOf(""), []);
  assert.deepEqual(fileColumns("a,b\n").map((c) => c.name), ["a", "b"]);
});
