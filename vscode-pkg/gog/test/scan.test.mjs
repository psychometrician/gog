// The scanner on small cases, one rule at a time. Run with `node --test test/`.
//
// Each case writes the expected result inline: `[word:ink]` around every word
// that should be painted, nothing around words that should not.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { analyze } = require("../src/scan.js");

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

test("R: a plot assigned once is gog wherever it is joined", () => {
  expectPainted("r", [
    "p <- [data:ta](gm) + [point:ma] + [x:ch](gdp) + [y:ch](life)",
    "p + [facet:re](continent)",
    "p | [data:ta](gm) + [bar:ma] * [bin:tr] + [x:ch](life)",
    "if (p2 < 0.05) n <- count(rows)",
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
    "const p = [plot:op]([data:ta](gm), [point:ma], [x:ch](col.gdp, { scale: \"log\" }), [y:ch](col.life),",
    "  [color:ch](col.continent));",
    "const both = [beside:op](p, [plot:op]([data:ta](gm), [layer:op]([bar:ma], [bin:tr]), [x:ch](col.count)));",
    "const line = items.map((d) => d.count).filter((v) => /title/.test(`${v} point`));",
  ].join("\n"));
});

test("JavaScript: a namespace import works as a prefix", () => {
  expectPainted("javascript", 'import * as g from "grammar-of-graphics";\ng.[plot:op](g.[data:ta](gm), g.[point:ma], g.[x:ch](g.col.gdp));');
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
