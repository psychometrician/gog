// The scanner against the book, which is the reference for what gets painted.
//
// Two checks, each skipped when the extension is built outside the repository:
//
// 1. The vocabulary is the kernel table's, and the book's HTML highlighter
//    carries the same words.
// 2. Every code chunk in the book is painted as gog-syntax.html paints it. A
//    book chunk is one plot, so the book's rule (a chunk that names a table has
//    every kernel word painted) is the answer the statement-by-statement scan
//    has to reproduce. The known differences are listed, and nothing else may
//    differ.
// 3. Every link the hover offers reaches a page and a section of the rendered
//    book in book/_book, when one has been rendered.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const require = createRequire(import.meta.url);
const { analyzeCode, chunksOf, BLANK, INK } = require("../src/scan.js");

const here = dirname(fileURLToPath(import.meta.url));
const book = join(here, "..", "..", "..", "book");
const hasBook = existsSync(join(book, "grammar.qmd"));

test("the vocabulary matches the kernel table", { skip: !hasBook && "no book" }, () => {
  execFileSync(process.execPath, [join(here, "..", "scripts", "vocabulary.mjs"), "--check"]);
});

test("the vocabulary matches the book's HTML highlighter", { skip: !hasBook && "no book" }, () => {
  const html = readFileSync(join(book, "gog-syntax.html"), "utf8");
  const block = html.match(/var KERNEL = \{([\s\S]*?)\n {2}\};/)[1];
  const words = new Set();
  for (const m of block.matchAll(/"([a-z_ ]+)"/g)) {
    for (const w of m[1].split(" ")) if (w) words.add(w);
  }
  assert.deepEqual([...words].sort(), Object.keys(INK).sort());
});

// The book's rule from gog-syntax.html, on text already blanked of strings and
// comments (the book gets that from Pandoc's token classes).
const WORD = new RegExp(Object.keys(INK).sort((a, b) => b.length - a.length).join("|"), "g");
function bookRule(text, lang) {
  const hits = [];
  if (!/\b(?:data|query)\s*\(/.test(text)) return hits;
  const code = BLANK[lang](text);
  WORD.lastIndex = 0;
  let m;
  while ((m = WORD.exec(code))) {
    const a = m.index;
    const b = a + m[0].length;
    if (a > 0 && /[A-Za-z0-9_.$:@]/.test(code[a - 1])) continue;
    if (b < code.length && /[A-Za-z0-9_]/.test(code[b])) continue;
    if (/^\s*[:=]/.test(code.slice(b, b + 8))) continue;
    hits.push(`${a}:${b}`);
  }
  return hits;
}

function qmdFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.isDirectory()) return e.name.startsWith("_") || e.name === "i18n" ? [] : qmdFiles(join(dir, e.name));
    return e.name.endsWith(".qmd") ? [join(dir, e.name)] : [];
  });
}

// Where the editor deliberately departs from the book, and why.
function explained(line, word) {
  // In R a dot is part of a name: `data.frame(` is not `data(`.
  if (word === "data" && /\bdata\.frame\s*\(/.test(line)) return true;
  // An import list names atoms without using them; it is not a sentence.
  if (/^\s*(?:import\b|using\b|from\s+\S+\s+import\b)/.test(line)) return true;
  // A statement that is only a `data(...)` call, joined and assigned to
  // nothing, is left plain: it draws nothing in gog, and outside gog it is
  // base R loading a dataset, `data(iris)`. The book shows one such call, gog
  // refusing `package =`.
  if (word === "data" && /^\s*data\s*\([^()]*\)\s*$/.test(line)) return true;
  // `save_svg(plot, ...)`: a Python variable that happens to be named plot.
  if (word === "plot" && /save_svg\(plot,/.test(line)) return true;
  return false;
}

test("every chunk in the book is painted as the book paints it", { skip: !hasBook && "no book" }, () => {
  let chunks = 0;
  let words = 0;
  const unexplained = [];
  for (const file of qmdFiles(book)) {
    const text = readFileSync(file, "utf8");
    for (const chunk of chunksOf(text)) {
      chunks++;
      const src = text.slice(chunk.from, chunk.to);
      const expected = new Set(bookRule(src, chunk.lang));
      const got = new Set(analyzeCode(src, chunk.lang).hits.map((h) => `${h.from}:${h.to}`));
      words += expected.size;
      for (const k of got) {
        if (!expected.has(k)) unexplained.push(`${relative(book, file)}: extra ${k}`);
      }
      for (const k of expected) {
        if (got.has(k)) continue;
        const [a, b] = k.split(":").map(Number);
        const line = src.slice(src.lastIndexOf("\n", a) + 1, (src.indexOf("\n", a) + 1 || src.length + 1) - 1);
        if (!explained(line, src.slice(a, b))) unexplained.push(`${relative(book, file)}: missed ${src.slice(a, b)} in ${line.trim()}`);
      }
    }
  }
  assert.ok(chunks > 1000, `only ${chunks} chunks found`);
  assert.ok(words > 10000, `only ${words} words found`);
  assert.deepEqual(unexplained, []);
});

// The script reads the places from the chapters' sources. This reads the pages
// Quarto wrote from them, so a section id the render changes, or a chapter
// written to another path, is caught here.
const rendered = join(book, "_book");
test("every link the hover offers reaches the rendered book", { skip: !existsSync(join(rendered, "index.html")) && "the book is not rendered" }, () => {
  const VOCABULARY = require("../src/vocabulary.json");
  const missing = [];
  for (const [word, { url }] of Object.entries(VOCABULARY.book)) {
    const [, path, id] = url.match(/^https:\/\/[^/]+\/[^/]+\/([^#]+)(?:#(.+))?$/) || [];
    const file = path && join(rendered, path);
    if (!file || !existsSync(file)) { missing.push(`${word}: no page ${path}`); continue; }
    if (id && !readFileSync(file, "utf8").includes(`id="${id}"`)) missing.push(`${word}: no #${id} in ${path}`);
  }
  assert.deepEqual(missing, []);
});
