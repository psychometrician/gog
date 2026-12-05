// scan.js — find the gog words in a document and say which ink each takes.
//
// This is the book's highlighter (book/gog-syntax.html) moved into the editor,
// with one change forced by the move. The book reads a code block, and a block
// in the book is one plot. An editor holds a whole script, where a gog sentence
// sits beside code that has nothing to do with gog. Every gog word is a common
// English word (`title`, `count`, `text`, `group`), so "this file mentions
// `data(`" cannot be the test any more. The unit here is the statement:
//
//   1. Strings and comments are blanked out first, so no word inside them is
//      ever read (the book gets this from Pandoc's tokens).
//   2. The code is cut into statements, by the rules of its language: a newline
//      ends a statement unless a bracket is open or the line ends in an
//      operator, `;` ends one, and in R and JavaScript a block's `{` and `}` do.
//   3. A statement is gog when it names a table, `data(` or `query(`, as in the
//      book. A statement that assigns one (`p <- data(df) + point`) makes `p` a
//      plot, and a later statement that joins `p` with `+ * | /` is gog too.
//   4. Inside a gog statement, the kernel's words are colored with the book's
//      boundary rules: `col.count`, `:count` and `counted` are not `count`, and
//      a word followed by `=` or `:` is an argument name, not an atom.
//
// Nothing here imports `vscode`, so the tests run it under plain Node.

"use strict";

const VOCABULARY = require("./vocabulary.json");

const INK = VOCABULARY.inks;
// Longest first, so `x_label` is tried before the `x` inside it.
const WORDS = Object.keys(INK).sort((a, b) => b.length - a.length);
const WORD = new RegExp(`\\b(?:${WORDS.join("|")})\\b`, "g");

// The book's boundary rules, unchanged.
const GLUED_BEFORE = /[A-Za-z0-9_.$:@]/;
const GLUED_AFTER = /[A-Za-z0-9_]/;
// In R a dot is part of a name, so `data.frame(` is not `data(`. The book's
// rule lets that `data` through; here it is held back.
const GLUED_AFTER_R = /[A-Za-z0-9_.]/;
const ARGUMENT_NAME = /^\s*[:=]/;

// The editor adds two cases the book never meets, because the book never
// assigns a variable whose name is a gog word: `x <- data(df) + point` and
// `const line = plot(...)`. The name on the left is the author's, not an atom.
const ASSIGNED = /^\s*(?:<<?-|->)/;
const DECLARED_BEFORE = /(?:\b(?:const|let|var|function|def|local|global|for)\s+|->\s*)$/;

// The package's own name is a prefix the book never writes but scripts do:
// `gog::point`, `gog.point`, `GrammarOfGraphics.point`. An alias found in the
// file's imports (`import gog as g`) counts the same.
const BUILTIN_PREFIXES = ["gog", "GrammarOfGraphics"];

const LANGUAGE = {
  r: "r",
  python: "python",
  julia: "julia",
  javascript: "js",
  javascriptreact: "js",
  typescript: "js",
  typescriptreact: "js",
  quarto: "doc",
  rmd: "doc",
  markdown: "doc",
};

// Fence info strings in Quarto, R Markdown and Markdown: ```{r}, ```{python},
// ```julia, ```{ojs}, ```{.r .cell-code}.
const FENCE_LANGUAGE = {
  r: "r",
  python: "python", py: "python", python3: "python",
  julia: "julia", jl: "julia",
  js: "js", javascript: "js", ojs: "js", ts: "js", typescript: "js",
};

function languageOf(languageId) {
  return LANGUAGE[languageId] || null;
}

// ---------------------------------------------------------------------------
// 1. Blank out strings and comments
//
// Each lexer returns a copy of the text in which every character of a string, a
// comment or a quoted name is a space (newlines kept), so offsets still line up
// with the document and nothing sealed can match a word.
// ---------------------------------------------------------------------------

function blankRange(out, from, to) {
  for (let i = from; i < to; i++) if (out[i] !== "\n") out[i] = " ";
}

// A quoted run that ends at `quote`, with backslash escapes. Returns the index
// just past the closing quote, or `limit` if it never closes.
function skipQuoted(text, i, quote, multiline) {
  const n = text.length;
  while (i < n) {
    const c = text[i];
    if (c === "\\") { i += 2; continue; }
    if (c === quote) return i + 1;
    if (c === "\n" && !multiline) return i;
    i++;
  }
  return n;
}

function blankR(text) {
  const out = text.split("");
  const n = text.length;
  let i = 0;
  while (i < n) {
    const c = text[i];
    if (c === "#") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      blankRange(out, i, j);
      i = j;
    } else if ((c === "r" || c === "R") && (text[i + 1] === '"' || text[i + 1] === "'") &&
               !GLUED_AFTER.test(text[i - 1] || " ")) {
      // Raw string: r"(...)", R'[...]', r"---{...}---".
      const m = text.slice(i).match(/^[rR](["'])(-*)([(\[{])/);
      if (m) {
        const close = { "(": ")", "[": "]", "{": "}" }[m[3]] + m[2] + m[1];
        let j = text.indexOf(close, i + m[0].length);
        j = j < 0 ? n : j + close.length;
        blankRange(out, i, j);
        i = j;
      } else {
        i++;
      }
    } else if (c === '"' || c === "'" || c === "`") {
      const j = skipQuoted(text, i + 1, c, true);
      blankRange(out, i, j);
      i = j;
    } else {
      i++;
    }
  }
  return out.join("");
}

function blankPython(text) {
  const out = text.split("");
  const n = text.length;
  let i = 0;
  while (i < n) {
    const c = text[i];
    if (c === "#") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      blankRange(out, i, j);
      i = j;
    } else if (c === '"' || c === "'") {
      let j;
      if (text.startsWith(c.repeat(3), i)) {
        const close = text.indexOf(c.repeat(3), i + 3);
        // Escapes inside a triple-quoted string cannot hide the closing run
        // often enough to matter for coloring; a plain search is enough.
        j = close < 0 ? n : close + 3;
      } else {
        j = skipQuoted(text, i + 1, c, false);
      }
      blankRange(out, i, j);
      i = j;
    } else {
      i++;
    }
  }
  return out.join("");
}

function blankJulia(text) {
  const out = text.split("");
  const n = text.length;
  let i = 0;
  const prevSignificant = (k) => {
    for (let p = k - 1; p >= 0; p--) if (!/\s/.test(text[p])) return text[p];
    return "";
  };
  while (i < n) {
    const c = text[i];
    if (c === "#" && text[i + 1] === "=") {
      // Block comments nest in Julia.
      let depth = 1;
      let j = i + 2;
      while (j < n && depth > 0) {
        if (text.startsWith("#=", j)) { depth++; j += 2; }
        else if (text.startsWith("=#", j)) { depth--; j += 2; }
        else j++;
      }
      blankRange(out, i, j);
      i = j;
    } else if (c === "#") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      blankRange(out, i, j);
      i = j;
    } else if (c === '"') {
      let j;
      if (text.startsWith('"""', i)) {
        const close = text.indexOf('"""', i + 3);
        j = close < 0 ? n : close + 3;
      } else {
        j = skipQuoted(text, i + 1, '"', true);
      }
      blankRange(out, i, j);
      i = j;
    } else if (c === "`") {
      const j = skipQuoted(text, i + 1, "`", true);
      blankRange(out, i, j);
      i = j;
    } else if (c === "'") {
      // A character literal, unless the quote is the adjoint operator `A'`.
      const before = prevSignificant(i);
      if (/[A-Za-z0-9_)\]}'.]/.test(before) && !/\s/.test(text[i - 1] || "")) {
        i++;
      } else {
        const j = skipQuoted(text, i + 1, "'", false);
        blankRange(out, i, j);
        i = j;
      }
    } else {
      i++;
    }
  }
  return out.join("");
}

function blankJs(text) {
  const out = text.split("");
  const n = text.length;
  let i = 0;
  let last = ""; // last significant code character, to tell a regex from `/`
  let lastWord = "";
  const REGEX_AFTER = /[(,=:[!&|?{};+\-*%<>~^]/;
  const REGEX_KEYWORDS = /^(?:return|typeof|instanceof|in|of|new|delete|void|throw|case|do|else|yield|await)$/;
  while (i < n) {
    const c = text[i];
    if (c === "/" && text[i + 1] === "/") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      blankRange(out, i, j);
      i = j;
    } else if (c === "/" && text[i + 1] === "*") {
      const close = text.indexOf("*/", i + 2);
      const j = close < 0 ? n : close + 2;
      blankRange(out, i, j);
      i = j;
    } else if (c === '"' || c === "'") {
      const j = skipQuoted(text, i + 1, c, false);
      blankRange(out, i, j);
      i = j;
      last = "a";
    } else if (c === "`") {
      // A template literal, interpolations included: `${...}` may nest braces.
      let j = i + 1;
      let depth = 0;
      while (j < n) {
        const d = text[j];
        if (d === "\\") { j += 2; continue; }
        if (depth === 0 && d === "`") { j++; break; }
        if (d === "$" && text[j + 1] === "{") { depth++; j += 2; continue; }
        if (depth > 0 && d === "{") depth++;
        if (depth > 0 && d === "}") depth--;
        j++;
      }
      blankRange(out, i, j);
      i = j;
      last = "a";
    } else if (c === "/" && (last === "" || REGEX_AFTER.test(last) || REGEX_KEYWORDS.test(lastWord))) {
      // A regular expression literal.
      let j = i + 1;
      let inClass = false;
      while (j < n && text[j] !== "\n") {
        const d = text[j];
        if (d === "\\") { j += 2; continue; }
        if (d === "[") inClass = true;
        else if (d === "]") inClass = false;
        else if (d === "/" && !inClass) { j++; break; }
        j++;
      }
      while (j < n && /[a-z]/.test(text[j])) j++;
      blankRange(out, i, j);
      i = j;
      last = "a";
    } else {
      if (!/\s/.test(c)) {
        if (/[A-Za-z0-9_$]/.test(c)) {
          const m = text.slice(i).match(/^[A-Za-z0-9_$]+/);
          lastWord = m[0];
          last = "a";
          i += m[0].length;
          continue;
        }
        last = c;
        lastWord = "";
      }
      i++;
    }
  }
  return out.join("");
}

const BLANK = { r: blankR, python: blankPython, julia: blankJulia, js: blankJs };

// ---------------------------------------------------------------------------
// 2. Cut the code into statements
// ---------------------------------------------------------------------------

// Characters that, ending a line, carry the statement onto the next one.
const CONTINUES = {
  r: /[+\-*/|&=<>,~^%!(]$/,
  julia: /[+\-*/|&=<>,~^%!(\\]$/,
  js: /[+\-*/%=&|<>,?:(.!]$/,
  python: /\\$/,
};
// JavaScript also carries a statement when the next line opens with one.
const JS_LEADS = /^[.+*/|&?:,]/;
// Whether `{` opens a block (a statement boundary) or a literal.
const BLOCK_BRACES = { r: true, js: true, python: false, julia: false };

function statements(code, lang) {
  const out = [];
  const stack = [];
  let start = 0;
  const cut = (end, next) => {
    if (end > start) out.push([start, end]);
    start = next;
  };
  const atTop = () => stack.length === 0 || stack[stack.length - 1] === "B";
  const n = code.length;
  for (let i = 0; i < n; i++) {
    const c = code[i];
    if (c === "(" || c === "[") {
      stack.push(c);
    } else if (c === "{") {
      if (BLOCK_BRACES[lang] && atTop()) {
        cut(i, i + 1);
        stack.push("B");
      } else {
        stack.push("{");
      }
    } else if (c === ")" || c === "]" || c === "}") {
      const top = stack.pop();
      if (top === "B") cut(i, i + 1);
    } else if (c === ";" && atTop()) {
      cut(i, i + 1);
    } else if (c === "\n" && atTop()) {
      const lineStart = code.lastIndexOf("\n", i - 1) + 1;
      const line = code.slice(lineStart, i).trimEnd();
      if (line && CONTINUES[lang].test(line)) continue;
      if (lang === "js") {
        const rest = code.slice(i + 1).match(/^\s*(\S)/);
        if (rest && JS_LEADS.test(rest[1])) continue;
      }
      // A blank line or one that is all comment does not end a statement that
      // an operator on the line before it carried over.
      if (!line && start < i) {
        const before = code.slice(start, i).trimEnd();
        if (before && CONTINUES[lang].test(before)) continue;
      }
      cut(i, i + 1);
    }
  }
  cut(n, n);
  return out;
}

// ---------------------------------------------------------------------------
// 3. Which statements are gog
// ---------------------------------------------------------------------------

function escape(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// Module prefixes this document can put in front of an atom.
function prefixesIn(text, lang) {
  const names = new Set(BUILTIN_PREFIXES);
  const patterns = {
    python: [/^\s*import\s+gog\s+as\s+([A-Za-z_]\w*)/gm],
    julia: [
      /^\s*import\s+GrammarOfGraphics\s+as\s+([A-Za-z_]\w*)/gm,
      /^\s*const\s+([A-Za-z_]\w*)\s*=\s*GrammarOfGraphics\b/gm,
    ],
    js: [
      /import\s+\*\s+as\s+([A-Za-z_$][\w$]*)\s+from\s+["']grammar-of-graphics["']/g,
      /(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:require|await\s+import)\(\s*["']grammar-of-graphics["']\s*\)/g,
    ],
  };
  for (const re of patterns[lang] || []) {
    for (const m of text.matchAll(re)) names.add(m[1]);
  }
  return [...names];
}

// A word stands alone, or after one of this document's module prefixes.
function standsAlone(code, from, to, prefixRe, lang) {
  const after = lang === "r" ? GLUED_AFTER_R : GLUED_AFTER;
  if (to < code.length && after.test(code[to])) return false;
  if (from === 0 || !GLUED_BEFORE.test(code[from - 1])) return true;
  return prefixRe.test(code.slice(Math.max(0, from - 40), from));
}

const SENTENCE_HEAD = /\b(?:data|query)\s*\(/g;

function namesATable(code, from, to, prefixRe, lang) {
  const slice = code.slice(from, to);
  SENTENCE_HEAD.lastIndex = 0;
  let m;
  while ((m = SENTENCE_HEAD.exec(slice))) {
    const at = from + m.index;
    if (standsAlone(code, at, at + m[0].replace(/\s*\($/, "").length, prefixRe, lang)) return true;
  }
  return false;
}

const ASSIGNMENT = {
  r: /^\s*([A-Za-z.][\w.]*)\s*(?:<<?-|=(?!=))/,
  python: /^\s*([A-Za-z_]\w*)\s*=(?!=)/,
  julia: /^\s*(?:(?:const|local|global)\s+)?([A-Za-z_]\w*)\s*=(?!=)/,
  js: /^\s*(?:(?:const|let|var)\s+)?([A-Za-z_$][\w$]*)\s*=(?![=>])/,
};

function assignedName(code, from, to, lang) {
  const m = code.slice(from, to).match(ASSIGNMENT[lang]);
  return m ? m[1] : null;
}

const JOINS = /[+*|/]/;
const JS_OPERATOR_CALL = /\b(?:plot|layer|across|down|beside|below)\s*\(/;

// Whether a statement uses a known plot as an operand: `p + title("x")`,
// `p | q`, or in JavaScript `plot(p, title("x"))`. A plot that is only passed
// to `print()` or `save_svg()` has no gog words to color anyway.
function plotPattern(plots) {
  if (plots.size === 0) return null;
  return new RegExp(`(^|[^A-Za-z0-9_.$:@])(${[...plots].map(escape).join("|")})(?![A-Za-z0-9_])`, "g");
}

function joinsAPlot(code, from, to, lang, re) {
  if (!re) return false;
  const slice = code.slice(from, to);
  const assigned = assignedName(code, from, to, lang);
  re.lastIndex = 0;
  let m;
  while ((m = re.exec(slice))) {
    const start = m.index + m[1].length;
    const end = start + m[2].length;
    if (assigned && start === slice.search(/\S/)) continue; // the name being assigned
    const before = slice.slice(0, start).trimEnd().slice(-1);
    const after = slice.slice(end).trimStart().charAt(0);
    if (JOINS.test(before) || JOINS.test(after)) return true;
    if (lang === "js" && (before === "(" || before === ",") && JS_OPERATOR_CALL.test(slice)) return true;
  }
  return false;
}

// ---------------------------------------------------------------------------
// 4. Color the words
// ---------------------------------------------------------------------------

function wordsIn(code, from, to, prefixRe, lang, out, offset) {
  WORD.lastIndex = from;
  let m;
  while ((m = WORD.exec(code)) && m.index < to) {
    const a = m.index;
    const b = a + m[0].length;
    if (b > to) break;
    if (!standsAlone(code, a, b, prefixRe, lang)) continue;
    const after = code.slice(b, b + 8);
    if (ARGUMENT_NAME.test(after) || ASSIGNED.test(after)) continue;
    if (DECLARED_BEFORE.test(code.slice(Math.max(0, a - 12), a))) continue;
    out.push({ from: offset + a, to: offset + b, ink: INK[m[0]] });
  }
}

/**
 * Analyze one piece of code in one language.
 *
 * @param {string} text      the code
 * @param {string} lang      "r" | "python" | "julia" | "js"
 * @param {object} [options]
 * @param {Set<string>} [options.plots]   names known to hold plots (from other cells)
 * @param {number} [options.offset]       added to every returned position
 * @returns {{hits: {from: number, to: number, ink: string}[], plots: Set<string>}}
 */
function analyzeCode(text, lang, options = {}) {
  const offset = options.offset || 0;
  const plots = new Set(options.plots || []);
  const hits = [];
  if (!BLANK[lang]) return { hits, plots };

  const code = BLANK[lang](text);
  const prefixes = prefixesIn(text, lang);
  const prefixRe = new RegExp(`(?:^|[^A-Za-z0-9_.$])(?:${prefixes.map(escape).join("|")})(?:\\.|:::?)$`);
  const spans = statements(code, lang);

  // Which statements are gog. A plot assigned by one statement makes later
  // joins with it gog, so this runs until no new plot name turns up; a name
  // used before it is assigned (as notebook cells often are) still counts.
  const isGog = spans.map(([a, b]) => namesATable(code, a, b, prefixRe, lang));
  let grew = true;
  while (grew) {
    grew = false;
    const re = plotPattern(plots);
    spans.forEach(([a, b], k) => {
      if (!isGog[k] && joinsAPlot(code, a, b, lang, re)) {
        isGog[k] = true;
        grew = true;
      }
      if (isGog[k]) {
        const name = assignedName(code, a, b, lang);
        if (name && !plots.has(name)) {
          plots.add(name);
          grew = true;
        }
      }
    });
  }

  spans.forEach(([a, b], k) => {
    if (isGog[k]) wordsIn(code, a, b, prefixRe, lang, hits, offset);
  });
  return { hits, plots };
}

// Code chunks of a Quarto, R Markdown or Markdown document.
function chunksOf(text) {
  const chunks = [];
  const lines = text.split("\n");
  let pos = 0;
  let open = null;
  for (const line of lines) {
    const lineEnd = pos + line.length + 1;
    if (!open) {
      const m = line.match(/^(\s*)(`{3,}|~{3,})\s*(.*?)\s*$/);
      if (m) {
        const info = m[3].replace(/^\{\s*/, "").replace(/^\./, "");
        const word = (info.match(/^[A-Za-z0-9]+/) || [""])[0].toLowerCase();
        open = { fence: m[2], lang: FENCE_LANGUAGE[word] || null, start: lineEnd };
      }
    } else {
      const m = line.match(/^\s*(`{3,}|~{3,})\s*$/);
      if (m && m[1][0] === open.fence[0] && m[1].length >= open.fence.length) {
        if (open.lang) chunks.push({ lang: open.lang, from: open.start, to: pos });
        open = null;
      }
    }
    pos = lineEnd;
  }
  return chunks;
}

/**
 * Analyze a whole document by its VS Code language id. Quarto, R Markdown and
 * Markdown are read chunk by chunk, and a plot assigned in one chunk is known
 * in the chunks after it, as in a rendered document.
 */
function analyze(text, languageId, options = {}) {
  const lang = languageOf(languageId);
  if (!lang) return { hits: [], plots: new Set(options.plots || []) };
  if (lang !== "doc") return analyzeCode(text, lang, options);

  let plots = new Set(options.plots || []);
  const hits = [];
  const chunks = chunksOf(text);
  // Twice, so a plot assigned in a later chunk is known in an earlier one too.
  for (let pass = 0; pass < 2; pass++) {
    hits.length = 0;
    for (const chunk of chunks) {
      const r = analyzeCode(text.slice(chunk.from, chunk.to), chunk.lang, {
        plots,
        offset: chunk.from,
      });
      hits.push(...r.hits);
      plots = r.plots;
    }
  }
  return { hits, plots };
}

module.exports = { analyze, analyzeCode, languageOf, chunksOf, statements, BLANK, INK };
