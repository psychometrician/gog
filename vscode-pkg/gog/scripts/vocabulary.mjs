// vocabulary.mjs — write src/vocabulary.json from the book and the engine.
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
//
// Two more things go in it for the completion. The tables the book serves
// through `gog_table()`, each with its columns, read from book/data/: every CSV
// file there and the first line of each. And the settings
// `style()` takes, with the marks that take each one and the values it allows,
// read from the engine's own table (`gog-cli --rules`), so a setting the
// engine refuses on a mark is never offered for it. The engine is found at
// $GOG_CLI_PATH or in the repository's target/release.
//
// It also holds, for each word, the place in the book that teaches it, which
// the hover links to. Where that is, is written below by hand, and the section
// is found in the book here. A section's id is stored and its heading is not:
// the ids stay fixed when a heading is reworded, so rewording one changes
// nothing here. A section removed or given another id, or a word with no
// place, stops this script, and --check fails until the JSON is written again.

import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";

const { headerOf } = createRequire(import.meta.url)("../src/csv.js");

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const grammar = process.env.GOG_GRAMMAR_QMD || join(root, "..", "..", "book", "grammar.qmd");
const target = join(root, "src", "vocabulary.json");
const bookDir = dirname(grammar);
// The book's address, from its own settings, so a move of the site moves the
// links too.
function bookUrl() {
  const yml = readFileSync(join(bookDir, "_quarto.yml"), "utf8");
  const m = yml.match(/^\s*site-url:\s*(\S+)\s*$/m);
  if (!m) throw new Error(`no site-url in ${join(bookDir, "_quarto.yml")}`);
  return m[1].endsWith("/") ? m[1] : m[1] + "/";
}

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

// Where the book teaches each word, by kind. "file.qmd" is the chapter itself,
// "file.qmd#" the section whose heading names the word in code (one that
// starts with it first), and "file.qmd#id" that section. "*" is the kind's
// default and "{w}" the word. A list of "file.qmd#" searches those chapters as
// one, in order. A word with no section of its own points to its kind's section
// of the kernel chapter.
const KERNEL = "grammar.qmd#";
const TAUGHT = {
  source: { data: "data.qmd", query: "data.qmd#a-table-in-a-database" },
  mark: { "*": "marks/{w}.qmd" },
  channel: {
    x: KERNEL + "channels-a-column-made-visible", y: KERNEL + "channels-a-column-made-visible",
    z: "space.qmd#", label: "marks/text.qmd#", play: "play.qmd", "*": "channels.qmd#",
  },
  transform: { "*": ["transforms.qmd#", "counting.qmd#", "summaries.qmd#", "overlap.qmd#"] },
  scale: {
    linear: "scales.qmd#the-scales", category: "scales.qmd#the-scales", log: "scales.qmd",
    power: "scales.qmd#a-power-scale-the-square-root",
    time: "scales.qmd#time-a-date-column-gets-a-calendar-axis",
    order: "data.qmd#declaring-the-order-of-categories",
  },
  space: { flat: KERNEL + "spaces-the-surface-a-plot-is-drawn-on", "*": "{w}.qmd" },
  setting: { style: "style.qmd", "*": "style.qmd#" },
  label: {
    z_label: "space.qmd#",
    color_label: "channels.qmd#naming-a-legend", size_label: "channels.qmd#naming-a-legend",
    shape_label: "channels.qmd#naming-a-legend", pattern_label: "channels.qmd#naming-a-legend",
    opacity_label: "channels.qmd#naming-a-legend",
    "*": KERNEL + "labels-the-words-on-the-plot",
  },
  facet: { facet: "faceting.qmd" },
  selection: { brush: "selection.qmd" },
  card: { card: KERNEL + "cards-the-values-the-pointer-shows" },
  operator: { plot: "bindings/javascript.qmd#the-comma-is", "*": "bindings/javascript.qmd#" },
};

// A chapter's sections, read outside code chunks, where a
// comment line also starts with `#`.
const pages = new Map();
function page(file) {
  if (pages.has(file)) return pages.get(file);
  const path = join(bookDir, file);
  if (!existsSync(path)) throw new Error(`the book has no ${file}`);
  let fenced = false;
  const sections = [];
  for (const line of readFileSync(path, "utf8").split(/\r?\n/)) {
    if (/^```/.test(line)) { fenced = !fenced; continue; }
    if (fenced) continue;
    const m = line.match(/^(#{1,4}) (.*?)(?:\s*\{#([^}\s]+)[^}]*\})?\s*$/);
    if (!m) continue;
    if (m[1].length === 1) continue;
    sections.push({ text: m[2], id: m[3] || null });
  }
  const read = { sections };
  pages.set(file, read);
  return read;
}

export function place(kind, word) {
  const rules = TAUGHT[kind] || {};
  const rule = rules[word] || rules["*"] || "";
  const targets = (Array.isArray(rule) ? rule : [rule]).map((t) => t.replaceAll("{w}", word));
  if (!targets[0]) throw new Error(`the book has no place for \`${word}\` (${kind}); add it to TAUGHT in scripts/vocabulary.mjs`);
  const [file, anchor] = targets[0].split("#");
  if (anchor === undefined) {
    page(file);
    return { kind, url: bookUrl() + file.replace(/\.qmd$/, ".html") };
  }
  // Every chapter named, its sections in order, each knowing its file.
  const sections = targets.flatMap((t) => {
    const f = t.split("#")[0];
    return page(f).sections.map((s) => ({ ...s, file: f }));
  });
  let section;
  if (anchor === "") {
    const named = new RegExp("`" + word + "(\\([^`]*\\))?`");
    const first = new RegExp("^" + named.source);
    section = sections.find((s) => first.test(s.text)) || sections.find((s) => named.test(s.text));
  } else {
    section = sections.find((s) => s.id === anchor);
  }
  if (!section || !section.id) {
    const where = targets.map((t) => t.split("#")[0]).join(", ");
    throw new Error(`${where} has no section ${anchor ? "#" + anchor : "naming `" + word + "`"} for \`${word}\`; fix TAUGHT in scripts/vocabulary.mjs`);
  }
  return { kind, url: `${bookUrl()}${section.file.replace(/\.qmd$/, ".html")}#${section.id}` };
}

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

// The tables `gog_table()` serves: every CSV file in book/data, each with the
// columns on its first line. The directory is read here, as the book's render
// reads it to write tables.txt, the list `gog_table()` fetches; that file is
// generated and gitignored, so a checkout with no render has none, and reading
// it stopped this script in CI (ruled 2026-12-13). Sorted by code point, the
// order tables.txt holds.
export function readTables(dir = join(bookDir, "data")) {
  if (!existsSync(dir)) throw new Error(`the book has no ${dir}`);
  const names = readdirSync(dir).filter((f) => f.endsWith(".csv")).map((f) => f.slice(0, -4)).sort();
  if (!names.length) throw new Error(`${dir} holds no CSV file`);
  const tables = {};
  for (const name of names) {
    tables[name] = headerOf(readFileSync(join(dir, `${name}.csv`), "utf8").slice(0, 65536));
  }
  return tables;
}

// The engine's table of settings: for each setting, the marks that take it and
// the values it allows on each (empty when any value of its type will do).
export function readSettings() {
  const engine = process.env.GOG_CLI_PATH || join(root, "..", "..", "target", "release", "gog-cli");
  if (!existsSync(engine)) {
    throw new Error(`no engine at ${engine}: build it with \`cargo build --release -p gog-cli\`, or set GOG_CLI_PATH`);
  }
  const rules = JSON.parse(execFileSync(engine, ["--rules"], { encoding: "utf8" }));
  const settings = {};
  for (const name of rules.settings) settings[name] = {};
  for (const cell of rules.setting_cells) {
    if (cell.settable) settings[cell.setting][cell.mark] = cell.values;
  }
  return settings;
}

export function build(text, { tables = readTables(), settings = readSettings() } = {}) {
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
  const all = { ...kinds, operator: SPELLED };
  const book = {};
  for (const [kind, words] of Object.entries(all)) {
    for (const w of words) if (!(w in book)) book[w] = place(kind, w);
  }
  return {
    comment: "Generated by scripts/vocabulary.mjs from book/grammar.qmd and the chapters it names, book/data, and the engine's --rules. Do not edit.",
    kinds: all,
    inks,
    book,
    settings,
    tables,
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
    console.log("src/vocabulary.json matches the kernel table, the book's sections and tables, and the engine's settings.");
  } else {
    writeFileSync(target, json);
    const written = JSON.parse(json);
    console.log(`wrote ${Object.keys(written.inks).length} words, ${Object.keys(written.settings).length} settings and ${Object.keys(written.tables).length} tables to src/vocabulary.json`);
  }
}
