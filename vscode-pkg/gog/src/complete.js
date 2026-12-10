// complete.js — what the editor offers while a gog sentence is being written.
//
// The language's own server already completes gog's words with their help:
// TypeScript from the package's declarations, Pylance and Pyright from its
// docstrings, R's and Julia's servers from their help pages. Offering those
// words again would list each one twice. What no language server can know is
// what a gog sentence means by a name, so this offers only that:
//
//   1. The columns of the table a sentence names, where a column goes: R's
//      bare name inside a channel (`x(gd`), `col.` in Python and JavaScript,
//      and `:` in Julia. The table is the nearest `data()` written before the
//      cursor, as the grammar resolves a column (spec §8), and a sentence that
//      joins a plot (`p + color(`) reads the table of the statement that made
//      the plot.
//   2. The settings `style()` takes on the mark written before it, in Python
//      and Julia. There `style` takes its settings as keyword arguments, which
//      no language server can list. R's and JavaScript's servers list them.
//   3. The values a setting allows, inside its quotes (`pattern = "da`), in R,
//      Python and Julia. TypeScript already lists JavaScript's.
//   4. The names of the book's tables inside `gog_table("`.
//
// Where the columns come from is decided by the caller. It can ask the running
// session (session.js, in Positron), read the first line of a file the script
// reads by a path written in it, or use the book's tables. This file finds what
// the position wants and where to look. Like scan.js it imports nothing from
// `vscode`, so plain `node --test` runs it.

"use strict";

const VOCABULARY = require("./vocabulary.json");
const { readCode, assignment, analyze, jsImports, languageOf, chunksOf, NAME } = require("./scan");
const { headerOf } = require("./csv");

// R's functions that read a column, and which of their arguments do:
// `positional` is how many leading unnamed arguments are columns, and `named`
// the names of the arguments that are. Python, Julia and JavaScript need no
// such table, because a column there carries its own mark (`col.`, `:`).
const FIELD = { positional: 1, named: ["field"] };
const R_COLUMNS = {
  x: FIELD, y: FIELD, z: FIELD, color: FIELD, size: FIELD, shape: FIELD, pattern: FIELD,
  opacity: FIELD, group: FIELD, label: FIELD, play: FIELD, brush: FIELD, order: FIELD,
  facet: { positional: 1, named: ["field", "within"] },
  bounds: { positional: 2, named: ["lower", "upper", "start", "end"] },
  layout: { positional: 2, named: ["from", "to"] },
  cluster: { positional: 2, named: ["value", "over"] },
  partition: { positional: Infinity, named: [] },
  flow: { positional: Infinity, named: [] },
  card: { positional: Infinity, named: [] },
};

// Readers whose first argument, written as a string, is a file with a header
// line. A URL is not read.
const FILE_READER = new RegExp(String.raw`^(?:CSV\.(?:read|File)|(?:[\p{L}_][\p{L}\p{N}_.]*(?:::|\.))?` +
  String.raw`(?:read\.csv2?|read\.delim2?|read_csv2?|read_tsv|read_delim|read_table|fread|vroom))` +
  String.raw`\s*\(\s*(?:file\s*=\s*)?r?(["'])([^"'\n]+)\1`, "u");
const BOOK_TABLE = /^(?:(?:gog|GrammarOfGraphics)\s*(?:::|\.)\s*)?gog_table\s*\(\s*(["'])([^"'\n]+)\1/;
const BOOK_TABLE_OPEN = /(?:^|[^\p{L}\p{N}_.$])((?:(?:gog|GrammarOfGraphics)(?:::|\.))?gog_table\s*\(\s*)(["'])([^"'\n]*)$/u;

const NAME_ALONE = {
  r: /^[\p{L}.][\p{L}\p{N}_.]*$/u,
  python: /^[\p{L}_][\p{L}\p{N}_]*$/u,
  julia: /^[\p{L}_][\p{L}\p{N}_!]*$/u,
  js: /^[\p{L}_$][\p{L}\p{N}_$]*$/u,
};

const R_RESERVED = new Set(["if", "else", "repeat", "while", "function", "for", "next", "break", "in",
  "TRUE", "FALSE", "NULL", "Inf", "NaN", "NA", "NA_integer_", "NA_real_", "NA_character_", "NA_complex_"]);
const PYTHON_KEYWORDS = new Set(["False", "None", "True", "and", "as", "assert", "async", "await",
  "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
  "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise",
  "return", "try", "while", "with", "yield"]);
const JULIA_KEYWORDS = new Set(["baremodule", "begin", "break", "catch", "const", "continue", "do",
  "else", "elseif", "end", "export", "false", "finally", "for", "function", "global", "if",
  "import", "let", "local", "macro", "module", "quote", "return", "struct", "true", "try",
  "using", "while"]);

// ---------------------------------------------------------------------------
// Reading the code around the cursor
// ---------------------------------------------------------------------------

// The call whose argument list holds `at`, read back on code whose strings and
// comments are blanked: the function's word and where it sits, its `(`, where
// the argument at the cursor starts, and the arguments written before it.
// `null` when `at` sits inside brackets or braces rather than a call.
function openCall(code, from, at) {
  let depth = 0;
  const commas = [];
  for (let i = at - 1; i >= from; i--) {
    const c = code[i];
    if (c === ")" || c === "]" || c === "}") {
      depth++;
    } else if (c === "(" || c === "[" || c === "{") {
      if (depth > 0) { depth--; continue; }
      if (c !== "(") return null;
      const m = code.slice(Math.max(from, i - 80), i).match(/([\p{L}_.$][\p{L}\p{N}_.$:]*)\s*$/u);
      if (!m) return null;
      const token = m[1];
      const word = token.replace(/^.*(?:::|\.(?=[^.]*$))/, "");
      const tokenFrom = i - m[0].length;
      const wordFrom = tokenFrom + token.length - word.length;
      const cuts = [i, ...commas.reverse()];
      const before = [];
      for (let k = 0; k + 1 < cuts.length; k++) before.push(code.slice(cuts[k] + 1, cuts[k + 1]));
      return {
        word, wordFrom, wordTo: wordFrom + word.length, paren: i,
        argStart: cuts[cuts.length - 1] + 1, before,
      };
    } else if (c === "," && depth === 0) {
      commas.push(i);
    }
  }
  return null;
}

// The `)` that closes the `(` at `paren`, or -1.
function closeOf(code, paren) {
  let depth = 0;
  for (let i = paren; i < code.length; i++) {
    const c = code[i];
    if (c === "(" || c === "[" || c === "{") depth++;
    else if (c === ")" || c === "]" || c === "}") {
      depth--;
      if (depth === 0) return c === ")" ? i : -1;
    }
  }
  return -1;
}

// The statement holding `at`: the one that starts last, of those around it.
function spanAt(read, at) {
  let best = null;
  read.spans.forEach(([a, b], k) => {
    if (a <= at && at <= b && (!best || a >= best.a)) best = { a, b, k };
  });
  return best;
}

// The package's `data(` calls that start in [from, to), each with its `(` and
// the `)` that closes it (-1 while it is still open).
function dataCalls(read, from, to) {
  const out = [];
  const re = /\bdata\s*\(/g;
  re.lastIndex = from;
  let m;
  while ((m = re.exec(read.code)) && m.index < to) {
    if (!read.stands(m.index, m.index + 4)) continue;
    const paren = m.index + m[0].length - 1;
    out.push({ at: m.index, paren, close: closeOf(read.code, paren) });
  }
  return out;
}

// The first plot the code in [from, to) uses as an operand, not counting the
// name the statement assigns.
function plotOperand(read, from, to) {
  if (read.plots.size === 0) return null;
  const slice = read.code.slice(from, to);
  const own = assignment(read.code, from, to, read.lang);
  const re = NAME[read.lang];
  re.lastIndex = 0;
  let m;
  while ((m = re.exec(slice))) {
    if (!read.plots.has(m[0])) continue;
    if (m.index > 0 && /[.$:@]/.test(slice[m.index - 1])) continue;
    if (own && m[0] === own.name && from + m.index < own.valueFrom) continue;
    return m[0];
  }
  return null;
}

// ---------------------------------------------------------------------------
// The document as pieces of code
// ---------------------------------------------------------------------------

// What the cursor's code can see: the piece of code holding it (a whole file,
// a chunk of a document, or a notebook cell), and every piece in the same
// language, in order, where a plot or a table it names may be assigned.
function scopeOf(text, languageId, at, shared) {
  const kind = languageOf(languageId);
  if (!kind) return null;
  if (kind === "doc") {
    const chunks = chunksOf(text).map((c) => ({ text: text.slice(c.from, c.to), lang: c.lang, base: c.from }));
    const piece = chunks.find((c) => c.base <= at && at <= c.base + c.text.length);
    if (!piece) return null;
    const plots = analyze(text, languageId, shared).plots;
    return { piece, corpus: chunks.filter((c) => c.lang === piece.lang), plots, names: null };
  }
  let names = null;
  if (kind === "js") {
    names = shared.imports !== undefined ? shared.imports : jsImports(text);
    if (!names) return null;
  }
  const piece = { text, lang: kind, base: 0 };
  let corpus = [piece];
  if (shared.cells) {
    corpus = shared.cells.map((c, i) => (i === shared.cellIndex ? piece : { text: c.text, lang: languageOf(c.languageId), base: 0 }))
      .filter((c) => c.lang === kind);
    if (!corpus.includes(piece)) corpus.push(piece);
  }
  return { piece, corpus, plots: new Set(shared.plots || []), names };
}

function reader(scope) {
  const reads = new Map();
  return (piece) => {
    if (!reads.has(piece)) {
      reads.set(piece, { ...readCode(piece.text, piece.lang, { plots: scope.plots, names: scope.names }), piece });
    }
    return reads.get(piece);
  };
}

// Every statement in the corpus that assigns `name`, in document order, each
// with whether it comes before the place the name is used: offset `here` in
// the piece `from` was read from.
function assignmentsOf(scope, readOf, name, from, here, onlyGog) {
  const out = [];
  const at = scope.corpus.indexOf(from.piece);
  scope.corpus.forEach((piece, p) => {
    const r = readOf(piece);
    r.spans.forEach(([a, b], k) => {
      if (onlyGog && !r.isGog[k]) return;
      const got = assignment(r.code, a, b, r.lang);
      if (!got || got.name !== name) return;
      const before = p < at || (p === at && b <= here);
      out.push({ read: r, a, b, got, before });
    });
  });
  return out;
}

// The assignment that a name at the cursor refers to: the last one before the
// cursor, or failing that the last one anywhere (a notebook runs out of order).
function lastOf(found) {
  const before = found.filter((f) => f.before);
  return (before.length ? before : found).pop() || null;
}

// ---------------------------------------------------------------------------
// Which table
// ---------------------------------------------------------------------------

/**
 * What a `data()` argument names: `{ name }` for a table held by a variable,
 * `{ book }` for one of the book's tables read by `gog_table()`, `{ file }` for
 * a file read by a path written in the call, or `null`.
 */
function tableOf(arg, lang) {
  const s = arg.trim().replace(/^await\s+/, "");
  if (NAME_ALONE[lang].test(s)) return { name: s };
  let m = s.match(BOOK_TABLE);
  if (m) return { book: m[2] };
  m = s.match(FILE_READER);
  if (m && !/^[a-z][a-z0-9+.-]*:\/\//i.test(m[2])) return { file: m[2] };
  return null;
}

// The table the `data()` calls in a statement leave in force at `to`.
function tableIn(read, from, to, scope, readOf, depth) {
  const calls = dataCalls(read, from, to).filter((c) => c.close !== -1 && c.close < to);
  const call = calls.pop();
  if (call) {
    const arg = read.text.slice(call.paren + 1, call.close);
    if (!arg.trim() && read.lang === "r") {
      const piped = read.code.slice(from, call.at).match(/([\p{L}.][\p{L}\p{N}_.]*)\s*(?:\|>|%>%)\s*$/u);
      return piped ? { name: piped[1] } : null;
    }
    return tableOf(arg, read.lang);
  }
  // No table in this statement: the plot it joins carries one.
  const plot = depth < 4 ? plotOperand(read, from, to) : null;
  if (!plot) return null;
  const def = lastOf(assignmentsOf(scope, readOf, plot, read, from, true));
  if (!def || (def.read === read && def.a === from)) return null;
  return tableIn(def.read, def.a, def.b, scope, readOf, depth + 1);
}

// Where a table held by a variable was read from, when the corpus says: the
// value of the variable's last assignment, if it is a `gog_table()` call or a
// file read by a written path.
function sourceOf(name, scope, readOf, read, here, depth = 0) {
  const def = lastOf(assignmentsOf(scope, readOf, name, read, here, false));
  if (!def) return null;
  const value = def.read.text.slice(def.got.valueFrom, def.got.valueTo).trim().replace(/;\s*$/, "");
  const ref = tableOf(value, def.read.lang);
  if (!ref) return null;
  if (ref.name) return depth < 3 && ref.name !== name ? sourceOf(ref.name, scope, readOf, def.read, def.a, depth + 1) : null;
  return ref;
}

// The mark that a `style(` at `to` refers to: the last mark written before it
// in its statement, or in the statement of the plot it joins.
function markIn(read, from, to, scope, readOf, depth = 0) {
  const marks = read.hitsIn(from, to).filter((h) => h.ink === "mark");
  if (marks.length) return marks[marks.length - 1].word;
  const plot = depth < 4 ? plotOperand(read, from, to) : null;
  if (!plot) return null;
  const def = lastOf(assignmentsOf(scope, readOf, plot, read, from, true));
  if (!def || (def.read === read && def.a === from)) return null;
  return markIn(def.read, def.a, def.b, scope, readOf, depth + 1);
}

// ---------------------------------------------------------------------------
// What the position wants
// ---------------------------------------------------------------------------

/**
 * What completion can offer at a position, or `null`. Positions are offsets
 * into `text`.
 *
 *  - `{ kind: "column", lang, from, to, start, table, source }`: a column.
 *    `from`/`to` is the part of a name already typed; `start` is where the
 *    column's whole spelling begins (`col.`, `:`), for a name that must be
 *    written another way. `table` is what `data()` names (see `tableOf`), and
 *    `source`, for a table held by a variable, where the corpus shows it was
 *    read from (`{ book }` or `{ file }`), or `null`.
 *  - `{ kind: "setting", lang, from, to, mark, given }`: a `style()` setting;
 *    `given` holds the settings already written in the call.
 *  - `{ kind: "value", lang, from, to, setting, mark }`: a setting's value.
 *  - `{ kind: "book_table", lang, from, to }`: the name of a book table.
 *
 * @param {string} text        the document, or a notebook cell
 * @param {string} languageId  VS Code's id for its language
 * @param {number} at          the cursor
 * @param {object} [shared]    for a notebook cell: `plots` and `imports` from
 *   `notebookContext`, and `cells` ({text, languageId}[]) with `cellIndex`, the
 *   place of this cell among them
 */
function contextAt(text, languageId, at, shared = {}) {
  const scope = scopeOf(text, languageId, at, shared);
  if (!scope) return null;
  const { piece } = scope;
  const lang = piece.lang;
  const readOf = reader(scope);
  const read = readOf(piece);
  const local = at - piece.base;
  const out = (o) => ({ lang, ...o, from: o.from + piece.base, to: o.to + piece.base,
    ...(o.start !== undefined ? { start: o.start + piece.base } : {}) });

  // `gog_table("`, in any statement: a table is often read before any plot.
  const open = read.text.slice(Math.max(0, local - 200), local).match(BOOK_TABLE_OPEN);
  if (open) {
    const quote = local - open[3].length - 1;
    const word = quote - open[1].length + open[1].indexOf("gog_table");
    if (read.code[quote] === '"' && read.code[word] === "g" && read.stands(word, word + 9)) {
      return out({ kind: "book_table", from: local - open[3].length, to: local });
    }
  }

  const span = spanAt(read, local);
  if (!span || !read.isGog[span.k]) return null;
  const { a } = span;

  // Inside `style(`: a setting's value, or (Python, Julia) a setting's name.
  const call = openCall(read.code, a, local);
  if (call && call.word === "style" && read.stands(call.wordFrom, call.wordTo) && lang !== "js") {
    const typed = read.text.slice(call.argStart, local);
    const value = typed.match(/^\s*;?\s*([\p{L}_][\p{L}\p{N}_]*)\s*=\s*(["'])([^"'\n]*)$/u);
    if (value && read.code[local - value[3].length - 1] === '"') {
      const mark = markIn(read, a, call.wordFrom, scope, readOf);
      return out({ kind: "value", from: local - value[3].length, to: local, setting: value[1], mark });
    }
    const name = read.code.slice(call.argStart, local).match(/^\s*;?\s*([\p{L}_][\p{L}\p{N}_]*)?$/u);
    if (name && (lang === "python" || lang === "julia")) {
      const partial = name[1] || "";
      const end = closeOf(read.code, call.paren);
      const rest = read.code.slice(call.paren + 1, end === -1 ? span.b : end);
      const given = new Set([...rest.matchAll(/([\p{L}_][\p{L}\p{N}_]*)\s*=(?!=)/gu)].map((m) => m[1]));
      const mark = markIn(read, a, call.wordFrom, scope, readOf);
      return out({ kind: "setting", from: local - partial.length, to: local, mark, given });
    }
    return null;
  }

  // A column, by each language's spelling of one.
  let partial = null;
  let start = null;
  const head = read.code.slice(a, local);
  if (lang === "python" || lang === "js") {
    const m = head.match(/(?:^|[^\p{L}\p{N}_$.])(?:([\p{L}_$][\p{L}\p{N}_$]*)\.)?col\.([\p{L}_$][\p{L}\p{N}_$]*)?$/u);
    if (m && (!m[1] || read.prefixes.includes(m[1]))) {
      partial = m[2] || "";
      start = local - partial.length - 4;
    }
  } else if (lang === "julia") {
    const m = head.match(/(?:^|[^\p{L}\p{N}_!)\]}.:'"])(:)([\p{L}_][\p{L}\p{N}_!]*)?$/u);
    if (m) {
      partial = m[2] || "";
      start = local - partial.length - 1;
    }
  } else if (lang === "r" && call && R_COLUMNS[call.word] && read.stands(call.wordFrom, call.wordTo)) {
    const rule = R_COLUMNS[call.word];
    const typed = read.code.slice(call.argStart, local);
    const named = typed.match(/^\s*([\p{L}.][\p{L}\p{N}_.]*)\s*=\s*([\p{L}.][\p{L}\p{N}_.]*)?$/u);
    const bare = typed.match(/^\s*([\p{L}.][\p{L}\p{N}_.]*)?$/u);
    if (named && rule.named.includes(named[1])) {
      partial = named[2] || "";
    } else if (bare) {
      const positional = call.before.filter((s) => !/^\s*[\p{L}.][\p{L}\p{N}_.]*\s*=(?!=)/u.test(s)).length;
      if (positional < rule.positional) partial = bare[1] || "";
    }
    if (partial !== null) start = local - partial.length;
  }
  if (partial === null) return null;

  const table = tableIn(read, a, local, scope, readOf, 0);
  const source = table && table.name ? sourceOf(table.name, scope, readOf, read, a)
    : table && (table.book || table.file) ? table : null;
  return out({ kind: "column", from: local - partial.length, to: local, start, table, source });
}

// ---------------------------------------------------------------------------
// The items
// ---------------------------------------------------------------------------

// A column's name as the language writes it after `col.`, `:` or bare, or
// `null` when it has to be written another way.
function writtenAlone(name, lang) {
  if (!NAME_ALONE[lang].test(name)) return null;
  if (lang === "r" && (R_RESERVED.has(name) || /^\.\d/.test(name))) return null;
  if (lang === "python" && PYTHON_KEYWORDS.has(name)) return null;
  if (lang === "julia" && JULIA_KEYWORDS.has(name)) return null;
  return name;
}

/**
 * The completion items for a column context and the columns found for it.
 * Each item is plain data: `label`, `insert`, and the range [`from`, `to`) it
 * replaces; `filter` when the item replaces more than the typed name, and
 * `detail`.
 *
 * @param {object} context  from `contextAt`, of kind "column"
 * @param {{name: string, type?: string}[]} columns
 * @param {string} origin   where the columns came from, said in the detail
 */
function columnItems(context, columns, origin) {
  const { lang } = context;
  return columns.map(({ name, type }, i) => {
    const item = {
      label: name, insert: name, from: context.from, to: context.to,
      detail: type ? `${type} · ${origin}` : origin, sort: String(i).padStart(4, "0"),
    };
    if (writtenAlone(name, lang)) return item;
    const quoted = JSON.stringify(name);
    if (lang === "r") return { ...item, insert: "`" + name.replace(/([`\\])/g, "\\$1") + "`" };
    if (lang === "julia") return { ...item, insert: `Symbol(${quoted})`, from: context.start, filter: `:${name}` };
    return { ...item, insert: `col[${quoted}]`, from: context.start, filter: `col.${name}` };
  });
}

// Every value a setting allows on any mark.
function anyValues(marks) {
  return [...new Set(Object.values(marks).flat())];
}

/**
 * The `style()` settings for a setting context: those the mark takes, or all of
 * them when no mark was found, less those already written. `insert` is a
 * snippet; `values` is set when the setting takes one of a few words, so the
 * caller can open the list of them once the quotes are written.
 */
function settingItems(context) {
  const items = [];
  for (const [name, marks] of Object.entries(VOCABULARY.settings)) {
    if (context.mark && !(context.mark in marks)) continue;
    if (context.given.has(name)) continue;
    const values = context.mark ? marks[context.mark] : anyValues(marks);
    const equals = context.lang === "julia" ? " = " : "=";
    const taken = Object.keys(marks);
    items.push({
      label: name,
      insert: values.length ? `${name}${equals}"$1"` : `${name}${equals}`,
      values: values.length > 0,
      from: context.from, to: context.to,
      detail: context.mark ? `style() setting of ${context.mark}` : "style() setting",
      documentation: [
        taken.length === VOCABULARY.kinds.mark.length ? "Taken by every mark." : `Taken by ${taken.join(", ")}.`,
        values.length ? `Values: ${values.map((v) => `"${v}"`).join(", ")}.` : "",
      ].filter(Boolean).join(" "),
    });
  }
  return items;
}

/** The values a setting allows, on the mark when one was found. */
function valueItems(context) {
  const marks = VOCABULARY.settings[context.setting];
  if (!marks) return [];
  const values = context.mark && marks[context.mark] ? marks[context.mark] : anyValues(marks);
  return values.map((v) => ({
    label: v, insert: v, from: context.from, to: context.to,
    detail: context.mark ? `${context.setting} on ${context.mark}` : context.setting,
  }));
}

/** The book's tables, for `gog_table("`, each with its columns as the detail. */
function bookTableItems(context) {
  return Object.entries(VOCABULARY.tables).map(([name, columns]) => ({
    label: name, insert: name, from: context.from, to: context.to,
    detail: columns.join(", "),
  }));
}

/** The columns of one of the book's tables, or `null` for a name it does not serve. */
function bookColumns(name) {
  const columns = VOCABULARY.tables[name];
  return columns ? columns.map((c) => ({ name: c })) : null;
}

/** The columns named on the first line of a file's text. */
function fileColumns(text) {
  return headerOf(text).map((name) => ({ name }));
}

module.exports = {
  contextAt, columnItems, settingItems, valueItems, bookTableItems, bookColumns, fileColumns,
  tableOf, openCall,
};
