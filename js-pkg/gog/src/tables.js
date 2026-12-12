// tables.js — the book's example tables, fetched by name.
//
// Not a word of the grammar, and deliberately so. This is the same category as
// `render_svg`: something the binding needs and the vocabulary does not.
//
// This file is the reason the whole helper moved into the four packages. R
// reads a CSV in one call and Python and Julia in a handful, but JavaScript has
// no CSV parser in its standard library, so the reader below is the long one.
// It is not decoration: one country in `gapminder_2007.csv` is
// "Congo, Dem. Rep." and its name holds a comma, so splitting a line on commas
// gives that row seven fields where the header has six. Asking a reader to
// paste thirty lines of quote handling before drawing anything was the problem.
//
// The tables are not shipped with the package. They are fetched from the book's
// own site, so one copy serves all four languages.
//
// The name carries the package's, and that is the whole of why it is no longer
// `book_table()`. This package and `god` are built to be loaded together, so
// `gog_table()` and `god_table()` stand side by side at a prompt and read as one
// idea in two spellings. They still differ by the one letter that separates the
// two projects everywhere else, so neither masks the other.
//
// The old name is gone rather than deprecated. An alias would have been the
// careful move on a package with a readership, and this one does not have one
// yet: the window where a rename costs nobody anything is open now and closes
// for good. Two spellings of one function is a debt Law 3 would have carried
// until someone finally removed it, so it was not taken on.

import { GogError, refuseExtraArguments } from "./errors.js";

export const BOOK_DATA_URL = "https://psychometrician.github.io/gog-book/data/";
export const BOOK_DATA_CHAPTER =
  "https://psychometrician.github.io/gog-book/book-data.html";

/**
 * The names of the tables, read from the site rather than carried.
 *
 * A list shipped inside the package would be fixed at the version it shipped
 * with, so the day a table is added an installed copy would deny a table that
 * exists. That is the worst kind of refusal: confident and wrong. The site
 * publishes the list beside the tables themselves, generated from the
 * directory, so the answer is always the one the site can actually serve.
 *
 * Read only when a name has already failed, so the cost falls on the error path
 * and never on a plot. It returns nothing rather than failing, because a
 * diagnostic that can itself fail is not a diagnostic.
 */
export async function table_names() {
  try {
    const response = await fetch(`${BOOK_DATA_URL}tables.txt`);
    if (!response.ok) return [];
    const body = await response.text();
    return body.split("\n").map((line) => line.trim()).filter(Boolean);
  } catch {
    return [];
  }
}

/** Levenshtein distance, two-row variant — the engine's, in JavaScript. */
export function edit_distance(a, b) {
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const current = [i];
    for (let j = 1; j <= b.length; j++) {
      current.push(Math.min(previous[j] + 1, current[j - 1] + 1,
                            previous[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)));
    }
    previous = current;
  }
  return previous[b.length];
}

/**
 * The closest name, or null.
 *
 * The rule is the engine's, which suggests a color the same way: within two
 * edits, and fewer edits than the candidate has letters, so a short name cannot
 * match everything. Deliberately conservative — a wrong suggestion sends the
 * reader to a second wall, which is worse than sending them to the chapter.
 */
export function nearest_table(name, known) {
  const lower = name.trim().toLowerCase();
  let best = null, shortest = Infinity;
  for (const candidate of known) {
    const distance = edit_distance(lower, candidate);
    if (distance <= 2 && distance < candidate.length && distance < shortest) {
      best = candidate;
      shortest = distance;
    }
  }
  return best;
}

/**
 * What to say about a name the site does not have.
 *
 * A near-miss is named on its own, because it is the whole answer. Without one
 * the chapter is the answer, and the full list of names is not printed here:
 * the engine declines a color the same way, naming the one candidate or
 * pointing at the vocabulary, never reciting it.
 */
export function unknown_table(name, known) {
  const near = nearest_table(name, known);
  if (near !== null) {
    return `gog: there is no table called "${name}". Did you mean "${near}"?`;
  }
  return `gog: there is no table called "${name}". The table names are ` +
    `listed in the book's data chapter: ${BOOK_DATA_CHAPTER}`;
}

/**
 * The site answered nothing at all — a different problem, said differently.
 *
 * Kept apart from the unknown-name refusal because the two ask opposite things
 * of the reader: one is a name to correct, the other is a connection to check.
 * Telling someone their table does not exist when the network is down is the
 * confidently-wrong refusal this whole path exists to avoid.
 */
function unreachable(name) {
  return `gog: could not reach the book's data site to read "${name}". ` +
    `The tables are fetched from ${BOOK_DATA_URL}, so this needs a ` +
    "network connection.";
}

/**
 * Parse CSV text into rows of fields.
 *
 * A comma can be inside a quoted field, so a line cannot be split on commas.
 * Exported for the test suite, which checks the quoting without a network call.
 */
export function parse_csv(text) {
  const rows = [[]];
  let field = "", quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c !== '"') field += c;
      else if (text[i + 1] === '"') { field += '"'; i++; }
      else quoted = false;
    } else if (c === '"') quoted = true;
    else if (c === ",") { rows.at(-1).push(field); field = ""; }
    else if (c === "\n") { rows.at(-1).push(field); field = ""; rows.push([]); }
    else if (c !== "\r") field += c;
  }
  rows.at(-1).push(field);
  if (rows.at(-1).length === 1 && rows.at(-1)[0] === "") rows.pop();
  return rows;
}

/**
 * Turn parsed rows into columns with the right types.
 *
 * A CSV is text, so every value arrives as text. A column becomes numbers when
 * every value in it parses as one, `true` and `false` when every value is
 * `TRUE` or `FALSE`, and stays text otherwise. In a column of
 * numbers a blank cell or `NA` is a missing value, as R's `read.csv` reads it:
 * `Number("")` read an empty cell as 0, and `NA` turned the whole column into
 * text. A cell of nothing but spaces is blank too: R reads it as missing, and
 * reading it as text here drew a different plot from the same file. `NA` is
 * matched whole, as R matches it. Naming a column in `text` keeps it text no
 * matter what it looks like.
 */
export function columns(rows, text = []) {
  const [head, ...body] = rows;
  const missing = (value) => value === "NA" || value.trim() === "";
  const number = (value) =>
    typeof value !== "string" ? NaN : missing(value) ? null : Number(value);
  return Object.fromEntries(head.map((key, i) => {
    const values = body.map((row) => row[i]);
    if (text.includes(key)) return [key, values];
    const numbers = values.map(number);
    if (!numbers.some((n) => Number.isNaN(n))) return [key, numbers];
    return [key, logical(values, missing) ?? values];
  }));
}

// The four spellings R's `read.csv` reads as a logical value, matched whole.
const LOGICAL = new Map([["TRUE", true], ["FALSE", false], ["T", true], ["F", false]]);

// A column of TRUE and FALSE as JavaScript's own `true` and `false`, or `null`
// when the column is something else. R's `read.csv` makes the same column R's
// `TRUE` and `FALSE`, so each language reads a yes-or-no column as its own true
// and false (ruled 2026-12-03). The cells R accepts are `TRUE`, `FALSE`, `T`
// and `F`, with a blank cell or `NA` missing; `true` or `TRUE ` keeps the column
// text there, and here.
function logical(values, missing) {
  if (!values.every((v) => typeof v === "string" && (missing(v) || LOGICAL.has(v)))) return null;
  return values.map((v) => (missing(v) ? null : LOGICAL.get(v)));
}

/**
 * Read one of the example tables from gog's online manual.
 *
 * Fetches a table published beside the manual, and returns it as an object of
 * columns, ready for `data()`. The tables are not shipped with the package, so
 * this needs a network connection. The full list of names is in the manual's
 * chapter on these tables, "The book's data". A column becomes numbers when
 * every value in it reads as a number, and JavaScript's own `true` and `false`
 * when every value is `TRUE` or `FALSE`, as R reads the same file; any other
 * column stays text. An empty cell or `NA` in a column of numbers or of `true`
 * and `false` is a missing value, `null`.
 *
 * It is asynchronous, so write `await` before it. `data()` refuses a Promise
 * and says so.
 *
 * @param {string} name The table's name without the extension, such as
 *   `"gapminder_2007"`. A name the site does not have is refused, and a close
 *   one is suggested.
 * @param {string|Array<string>} [text] More columns to keep as text. A CSV
 *   file stores only text, not whether a column holds numbers, so a column of
 *   01, 02, 03 would come back as the numbers 1, 2, 3. The manual lists, for its
 *   own tables, the columns that are text, the declared order of each
 *   categorical column, and the columns of dates, and `gog_table()` applies them
 *   without this argument, so the name alone reads a table as the manual draws it.
 * @returns {Promise<Object<string, Array>>} The table, as an object of columns.
 *
 * @example <caption>Not run: it fetches the table over the network.</caption>
 * const gapminder_2007 = await gog_table("gapminder_2007");
 * const p = plot(data(gapminder_2007), point,
 *   x(col.gdp, { scale: "log" }), y(col.life));
 */
export async function gog_table(name, text = []) {
  refuseExtraArguments(arguments, 2, "gog_table", 'gog_table("gapminder_2007")');
  if (typeof name !== "string") {
    throw new GogError(
      'gog: `gog_table()` takes one table name, as in `gog_table("gapminder_2007")`. ' +
      "The names are listed in the book's data chapter.",
    );
  }
  // One name on its own is a column, not the letters of one: `"session".includes`
  // matched any column whose name is part of that word.
  if (typeof text === "string") text = [text];
  if (!Array.isArray(text) || !text.every((column) => typeof column === "string")) {
    throw new GogError(
      "gog: `gog_table(name, text)` takes the names of columns to keep as text, " +
        'as in `gog_table("sessions", ["session"])`.',
    );
  }
  // A misspelt name is the commonest mistake this function has, and this binding
  // answered it worst of the four. `fetch` does not throw on a 404: it resolves,
  // and the body it resolves with is the site's 404 page. That page went
  // straight into the CSV reader above, which parsed it happily, so the caller
  // received an eighty-eight row table whose one column was named
  // `<!DOCTYPE html>`. The reader then debugged a `data()` refusal about a
  // column they never wrote, or plotted a web page. The status is the signal;
  // the body is not.
  let response;
  try {
    response = await fetch(`${BOOK_DATA_URL}${name}.csv`);
  } catch {
    throw new GogError(unreachable(name));
  }
  if (response.status === 404) {
    throw new GogError(unknown_table(name, await table_names()));
  }
  if (!response.ok) throw new GogError(unreachable(name));

  const body = (await response.text()).trim();
  const rows = parse_csv(body);
  unknown_text(name, text, rows[0] ?? [], "text");
  // The columns kept as text: any the caller names, and the ones the manual
  // lists for this table. Only the caller's are checked against the table.
  const types = await published_types(name);
  const keep = [...new Set([...text, ...types.map((f) => f[1])])];
  return apply_column_types(columns(rows, keep), types);
}

// The columns of the manual's own tables whose type a CSV cannot record. A CSV
// stores every value as characters and records no type, no category order and
// no date, so a table read from one is not the table the manual drew: `gm_eras`'s
// `era` ("1957", "2007") came back as numbers and a facet on it was refused,
// `nightingale`'s months fell into row order, and dates came back as text. The
// manual publishes beside its tables what it declares about their columns
// (`column-types.txt`, generated from the code it reads its own tables with),
// and `gog_table()` applies it, so the name alone reads a table as the manual
// draws it. One line per column, separated by tabs: the table, the column, the
// kind, and for an `order` its levels. A kind this version does not know is
// passed over, so the list can grow without breaking an installed copy. Read once
// a session; a list that cannot be reached counts as empty, and `text` still
// works.
let columnTypes = null;
const KNOWN_KINDS = ["text", "order", "date", "datetime"];

async function published_types(name) {
  if (columnTypes === null) {
    try {
      const response = await fetch(`${BOOK_DATA_URL}column-types.txt`);
      if (!response.ok) return [];
      columnTypes = (await response.text()).split("\n");
    } catch {
      return [];
    }
  }
  return types_for(columnTypes, name);
}

/** The lines listed for one table whose kind this version knows, as fields. */
export function types_for(lines, name) {
  return lines
    .map((line) => line.replace(/\r$/, "").split("\t"))
    .filter((f) => f.length >= 3 && f[0] === name && KNOWN_KINDS.includes(f[2]));
}

/**
 * Every column a table's lines name, read as text first: a label written as a
 * number has to arrive as written before it can be ordered, and a date is parsed
 * from its text.
 */
export function text_columns(lines, name) {
  return [...new Set(types_for(lines, name).map((f) => f[1]))];
}

// The declared order, and the dates, applied once the table is read. An empty
// cell is a missing value, as the manual reads it. A declared order is carried
// the way `ordered()` carries it, a `levels` property the column does not
// enumerate. A date is read at local midnight and a date-time on the local
// clock, the clock the engine reads a `Date` by.
export function apply_column_types(table, types) {
  for (const [, column, kind, ...levels] of types) {
    if (!(column in table) || kind === "text") continue;
    const values = table[column].map((v) => (v === null || v === undefined || v === "" ? null : v));
    if (kind === "order") {
      Object.defineProperty(values, "levels", { value: levels.map(String), enumerable: false });
      table[column] = values;
    } else if (kind === "date") {
      table[column] = values.map((v) => (v === null ? null : new Date(`${v}T00:00`)));
    } else if (kind === "datetime") {
      table[column] = values.map((v) => (v === null ? null : new Date(v.replace(" ", "T"))));
    }
  }
  return table;
}

// A column named in `text` that the table does not have was a typo with no
// consequence anyone could see: the column it meant came back as numbers, the
// way it would have with no `text` at all. The same sentence in all four
// bindings; only the spelling of the argument inside the backticks differs.
export function unknown_text(name, text, header, spelled) {
  const missing = [...new Set(text.filter((column) => !header.includes(column)))];
  if (!missing.length) return;
  const quoted = (names) => names.map((n) => `\`${n}\``).join(", ");
  const which = missing.length === 1
    ? ", which is not a column of that table. "
    : ", which are not columns of that table. ";
  throw new GogError(
    `gog: \`gog_table("${name}", ${spelled})\` names ${quoted(missing)}${which}` +
      `Its columns are ${quoted(header)}.`,
  );
}
