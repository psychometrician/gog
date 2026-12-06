// vocabulary.mjs — write src/vocabulary.json from the book's kernel table.
//
// The editor colors the same words the book colors, so it reads them from the
// same place: the "## The kernel" table in book/grammar.qmd, one row per kind,
// each word in backticks. This is the reading gog-syntax.lua does for the PDF,
// done once at build time instead of on every render.
//
//     node scripts/vocabulary.mjs            # write src/vocabulary.json
//     node scripts/vocabulary.mjs --check    # fail if it is out of date
//
// The JSON is committed, because the extension ships without the book. The
// --check form runs in the tests, so a word added to the kernel table cannot
// reach the book and miss the editor.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const grammar = process.env.GOG_GRAMMAR_QMD || join(root, "..", "..", "book", "grammar.qmd");
const target = join(root, "src", "vocabulary.json");

// The book's eleven kinds share six inks: four builders with a hue each, the
// operator with weight only, and the six optional kinds with one quiet ink.
// Same table as INK in gog-syntax.html.
const INK = {
  source: "table", mark: "mark", channel: "channel", transform: "transform",
  scale: "refine", space: "refine", setting: "refine",
  label: "refine", facet: "refine", selection: "refine", card: "refine",
  operator: "operator",
};

// JavaScript cannot overload `+ * | /`, so it spells them as words. The kernel
// table writes the symbols, so these six are named here, as in the book.
const SPELLED = ["plot", "layer", "across", "down", "beside", "below"];

export function readKernel(text) {
  const kinds = {};
  let inside = false;
  for (const line of text.split(/\r?\n/)) {
    if (/^## The kernel/.test(line)) { inside = true; continue; }
    if (inside && /^##/.test(line)) break;
    if (!inside || !line.startsWith("|")) continue;
    const label = line.match(/\*\*([A-Za-z]+)\*\*/);
    if (!label) continue;
    const kind = label[1].toLowerCase().replace(/s$/, "");
    for (const m of line.matchAll(/`([^`]+)`/g)) {
      if (/^[a-z][a-z0-9_]*$/.test(m[1])) (kinds[kind] ||= []).push(m[1]);
    }
  }
  if (!kinds.mark || !kinds.transform) {
    throw new Error(`could not read the kernel table in ${grammar}`);
  }
  return kinds;
}

export function build(text) {
  const kinds = readKernel(text);
  const inks = {};
  for (const [kind, words] of Object.entries(kinds)) {
    // A kind with no ink is a kind added to the table and not to INK above.
    // Skipping it would leave every word of that kind plain in the editor
    // while the book colors it, and nothing would say so.
    if (!INK[kind]) throw new Error(`the kernel table has a kind with no ink: ${kind}; add it to INK in scripts/vocabulary.mjs`);
    for (const w of words) if (!(w in inks)) inks[w] = INK[kind];
  }
  for (const w of SPELLED) if (!(w in inks)) inks[w] = INK.operator;
  return {
    comment: "Generated from book/grammar.qmd by scripts/vocabulary.mjs. Do not edit.",
    kinds: { ...kinds, operator: SPELLED },
    inks,
  };
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  const json = JSON.stringify(build(readFileSync(grammar, "utf8")), null, 2) + "\n";
  if (process.argv.includes("--check")) {
    const current = readFileSync(target, "utf8");
    if (current !== json) {
      console.error("src/vocabulary.json is out of date: run `node scripts/vocabulary.mjs`.");
      process.exit(1);
    }
    console.log("src/vocabulary.json matches the kernel table.");
  } else {
    writeFileSync(target, json);
    console.log(`wrote ${Object.keys(JSON.parse(json).inks).length} words to src/vocabulary.json`);
  }
}
