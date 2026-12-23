// render.js — the bridge: a table to the wire, a spec to the CLI, an SVG back
//
// The mirror of `r-pkg/gog/R/render.R` and `py-pkg/gog/gog/render.py`, and
// deliberately the same shape: find the binary, turn each table into the
// column-oriented wire form, hand `{spec, data}` to `gog-cli` on stdin, read the
// SVG off stdout and the diagnostics off stderr. No policy lives here. Which
// plots are legal, what a missing value does to a row, what `GOG_STRICT` means —
// all of that is `gog-core`'s, because a rule implemented in a binding is a rule
// the other bindings will get wrong (spec §14).
//
// This is the thinnest of the three bridges, and the reason is the architecture
// rather than the effort: the IR *is* JavaScript's native tongue, so where R has
// `df_to_wire` and Python has `to_wire` marshaling a foreign object, here a
// table is already an object of arrays and the spec is already JSON.

import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

import { describe } from "./columns.js";
import { GogError, refuseExtraArguments, refuseUnknownOptions } from "./errors.js";
import { geoTable, isGeographic } from "./geo.js";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const EXE = process.platform === "win32" ? "gog-cli.exe" : "gog-cli";
const REQUIRE = createRequire(import.meta.url);

// ---------------------------------------------------------------------------
// Find the gog-cli binary
// ---------------------------------------------------------------------------

// The platforms the engine is built for, as `${process.platform}-${process.arch}`.
//
// This list is the authority, and three things have to agree with it: the
// release workflow builds one package per entry, `package.json` pins the same
// five under `optionalDependencies`, and a test asserts all three match. The
// reason that test exists is the failure mode below — a platform added in one
// place and forgotten in another is not a build error anywhere, it is a machine
// that installs cleanly and then cannot draw.
export const ENGINE_PLATFORMS = [
  "darwin-arm64",
  "darwin-x64",
  "linux-arm64",
  "linux-x64",
  "win32-x64",
];

// The package carrying the engine for the machine this is running on, or `null`
// where the engine is not built for it.
//
// The engine ships as one small package per platform rather than five binaries
// in this one, listed under `optionalDependencies` and filtered by npm's
// `os`/`cpu` fields, so an install downloads a single 2 MB engine. It is the
// same decision the Python wheels make — one artifact per platform, each
// carrying its own engine — written the way npm already understands, and it
// needs no install script, so `--ignore-scripts` is not a way to end up without
// an engine.
export function platform_package() {
  const target = `${process.platform}-${process.arch}`;
  return ENGINE_PLATFORMS.includes(target) ? `grammar-of-graphics-${target}` : null;
}

// Make `binary` runnable, or report that it cannot be. npm preserves the
// executable bit in a tarball, so this is a repair for the cases that do not go
// through npm at all — a hand-copied file, a zip round trip.
function runnable(binary) {
  if (!fs.existsSync(binary)) return null;
  if (process.platform === "win32") return binary;
  try {
    fs.accessSync(binary, fs.constants.X_OK);
  } catch {
    try {
      fs.chmodSync(binary, fs.statSync(binary).mode | 0o111);
    } catch {
      return null;
    }
  }
  return binary;
}

function platformCli() {
  const name = platform_package();
  if (!name) return null;
  try {
    return runnable(REQUIRE.resolve(`${name}/bin/${EXE}`));
  } catch {
    // **npm omits an optional dependency it cannot install without failing the
    // install**, so this miss is the normal shape of three different situations:
    // no engine published for this platform, an install run with
    // `--no-optional`, and a development checkout that never installed at all.
    // None of them is an error *here*; the caller decides, and names the missing
    // package so the diagnosis is not left to the user (§12).
    return null;
  }
}

function bundledCli() {
  // The engine sitting inside this package directory. Nothing published puts it
  // here — a release ships it in the platform package above — so this is the
  // route for a hand-packed tarball and for the release job's own check, which
  // stages the binary before the platform packages exist.
  return runnable(path.join(HERE, "..", "bin", EXE));
}

function onPath() {
  const dirs = (process.env.PATH || "").split(path.delimiter).filter(Boolean);
  for (const dir of dirs) {
    const candidate = path.join(dir, EXE);
    try {
      fs.accessSync(candidate, fs.constants.X_OK);
      if (fs.statSync(candidate).isFile()) return candidate;
    } catch {
      // not here; keep looking
    }
  }
  return null;
}

// The version this package says it is, read off its own `package.json`.
function packageVersion() {
  try {
    const { version } = JSON.parse(fs.readFileSync(path.join(HERE, "..", "package.json"), "utf8"));
    return typeof version === "string" ? version : null;
  } catch {
    return null;
  }
}

// What to say about an engine whose version is not this package's, or `null`.
//
// The engine and the package can part without anyone choosing it. The engine
// resolves from the registry as an optional dependency, so a tarball packed from a
// checkout before a release draws with the previous release's engine. It drew
// correctly and said nothing, so a plot that differs from the new release's looked
// like the new release's own. Julia met the same thing through its artifacts and
// says so; this is the same sentence. The other routes can part too: a stale build
// in a checkout, an unrelated `gog-cli` on `PATH`. A published install pins its
// engine to its own version, so there it is one extra process and no note.
//
// `--version` is asked with an empty stdin, so an engine too old to know the flag
// fails on the empty request instead of waiting on a terminal. An engine that
// cannot answer at all is left to the call that draws, which reports it with the
// engine's own words.
export function engine_version_note(cli, ours = packageVersion()) {
  if (ours === null) return null;
  const asked = spawnSync(cli, ["--version"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
    timeout: 30_000,
  });
  if (asked.error || asked.status !== 0) return null;
  const theirs = (asked.stdout || "").trim();
  if (theirs === "" || theirs === ours) return null;
  return (
    `gog: this is grammar-of-graphics ${ours}, and the engine it found is ${theirs} ` +
    `(\`${cli}\`), so plots draw as ${theirs} draws them. Point at the engine for ` +
    `${ours} with \`GOG_CLI_PATH=/path/to/gog-cli\`, or in a gog checkout build it ` +
    "with `cargo build --release -p gog-cli`."
  );
}

// Each engine is asked once a session, so a mismatch is said once and a match
// costs one extra process, not one per plot. An engine named by `GOG_CLI_PATH` is
// not asked: the reader chose that one.
const ASKED_ENGINES = new Set();

export function checked_engine(cli) {
  if (!ASKED_ENGINES.has(cli)) {
    ASKED_ENGINES.add(cli);
    const note = engine_version_note(cli);
    if (note !== null) process.stderr.write(`${note}\n`);
  }
  return cli;
}

// Locate the engine: an override, the shipped one, PATH, then a local build.
// The same order as R's and Python's, for the same reason at step two — the
// binary that shipped with a package is the one whose wire format matches it, so
// an unrelated `gog-cli` earlier on PATH must not silently answer for it.
/**
 * Find the engine that draws every plot, and return its path.
 *
 * Every plot is drawn by `gog-cli`, a separate program written in Rust. This
 * is the search the drawing functions run before each drawing, and it is
 * exported for a tool built on gog, such as a web server that wants to check
 * its setup once at start. A sentence never needs it.
 *
 * The engine is looked for in four places, in this order, and the search stops
 * at the first that holds it:
 *
 * 1. the path in the `GOG_CLI_PATH` environment variable;
 * 2. the platform package npm installed beside this one;
 * 3. `gog-cli` on your `PATH`;
 * 4. a `target/release` or `target/debug` build in a gog source folder above
 *    the working folder or this package.
 *
 * If an engine found in the last three places is not this package's version,
 * gog says so once on stderr, since it may draw differently.
 *
 * @returns {string} The path of the engine.
 * @throws {GogError} When `GOG_CLI_PATH` names no file, rather than moving on
 *   to an engine you did not choose; or when no engine is found, naming the
 *   package to install.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * // The engine `render_svg()` runs to draw this plot.
 * console.log(find_gog_cli());
 * const svg = render_svg(plot(data(cars), point, x(col.wt), y(col.mpg)));
 */
export function find_gog_cli() {
  refuseExtraArguments(arguments, 0, "find_gog_cli", "find_gog_cli()");
  // A set path that names no file is refused rather than passed over: falling
  // through would draw with an engine nobody chose. The same sentence in all four
  // bindings, each with its own spelling of the fix.
  const override = process.env.GOG_CLI_PATH;
  if (override) {
    let stat = null;
    try { stat = fs.statSync(override); } catch { /* nothing there */ }
    if (stat?.isFile()) return override;
    const what = stat?.isDirectory()
      ? "which is a folder, not the engine itself. Point it at the `gog-cli` file inside it,"
      : "and no file is there. Point it at the `gog-cli` file,";
    throw new GogError(
      `gog: \`GOG_CLI_PATH\` is set to \`${override}\`, ${what} or unset it with ` +
        "`delete process.env.GOG_CLI_PATH` to use the engine gog finds by itself."
    );
  }

  const shipped = platformCli() ?? bundledCli();
  if (shipped) return checked_engine(shipped);

  const found = onPath();
  if (found) return checked_engine(found);

  // Walk up from this file as well as from the working directory, so a plot
  // drawn from anywhere inside the repo finds the build.
  const roots = [process.cwd()];
  let here = HERE;
  for (let i = 0; i < 6; i += 1) {
    roots.push(here);
    const parent = path.dirname(here);
    if (parent === here) break;
    here = parent;
  }
  let cwd = process.cwd();
  for (let i = 0; i < 6; i += 1) {
    const parent = path.dirname(cwd);
    if (parent === cwd) break;
    cwd = parent;
    roots.push(cwd);
  }
  for (const root of roots) {
    for (const build of ["release", "debug"]) {
      const candidate = path.join(root, "target", build, EXE);
      if (fs.existsSync(candidate)) return checked_engine(candidate);
    }
  }

  // Which advice is right depends on whether an engine exists for this machine
  // at all, so the two cases are separated rather than merged into one message
  // that half of its readers cannot act on.
  const name = platform_package();
  const cause = name
    ? `The engine for this machine ships in \`${name}\`, and it is not here.\n` +
      "npm installs that package as an optional dependency, and it omits an\n" +
      "optional dependency without failing, so an install that skipped it looks\n" +
      "like it worked.\n" +
      `  Install it:  npm install ${name}\n`
    : `No engine is published for ${process.platform}-${process.arch}. The built\n` +
      `platforms are: ${ENGINE_PLATFORMS.join(", ")}.\n` +
      "Building from source is the route on any other machine.\n";

  throw new GogError(
    "gog: cannot find the `gog-cli` binary — the engine that draws the plot.\n" +
      cause +
      "  Build it:  cargo build --release -p gog-cli\n" +
      "  Or point at one:  GOG_CLI_PATH=/path/to/gog-cli"
  );
}

// ---------------------------------------------------------------------------
// A JavaScript table → the wire
//
// The wire form is column-oriented and typed by which map a column lands in:
//
//   floats   {"gdp": [1.0, 2.0, null]}      numbers, and temporal values
//   strings  {"continent": ["Asia", null]}  text
//   levels   {"size": ["Low", "High"]}      a declared category order
//   dates    {"day": "day"}                 a column of floats read as time
// ---------------------------------------------------------------------------

// A column that remembers its category order — JavaScript's answer to R's
// `factor()` and pandas' `Categorical`, neither of which the language has. It is
// a host-language word like `col`, not a word of the grammar: dropping the
// declared order would make an ordered-category plot fall back to the order of
// the rows and say nothing, which is the silent drop §12 forbids.
/**
 * Give a categorical column a declared order.
 *
 * Categories are drawn in the order their values first appear in the rows.
 * `ordered()` states the order instead, as R's `factor()` with `levels` does:
 * the axis, the legend and the frames of `play()` then follow `levels`. The
 * column is read as categories in that order even when its values are
 * numbers, so `ordered([2019, 2020, 2021], [2019, 2020, 2021])` names three
 * slots rather than a measured axis.
 *
 * It returns a copy of `values`, an ordinary array that also carries the order
 * as a `levels` property. Put it in the table as the column.
 *
 * @param {Array} values The column's values, one per row.
 * @param {Array} levels Every category, in the order to draw them. Each is
 *   compared as text.
 * @returns {Array} A copy of `values`, carrying `levels`.
 *
 * @example
 * const titanic = {
 *   travel_class: ordered(
 *     ["1st", "2nd", "3rd", "Crew", "1st", "2nd", "3rd", "Crew"],
 *     ["Crew", "3rd", "2nd", "1st"]),
 *   people: [122, 167, 528, 673, 203, 118, 178, 212],
 * };
 *
 * // The bars are drawn in the declared order: Crew, 3rd, 2nd, 1st.
 * const p = plot(data(titanic), layer(bar, sum), x(col.travel_class),
 *   y(col.people));
 */
export function ordered(values, levels) {
  refuseExtraArguments(arguments, 2, "ordered", 'ordered(["Low", "High"], ["Low", "Mid", "High"])');
  if (!Array.isArray(values) || !Array.isArray(levels)) {
    throw new GogError(
      "gog: `ordered()` takes the column's values and its category order — " +
        '`ordered(["Low", "High"], ["Low", "Mid", "High"])`.'
    );
  }
  const column = [...values];
  Object.defineProperty(column, "levels", {
    value: levels.map(String),
    enumerable: false,
  });
  return column;
}

function isMissing(value) {
  return value === null || value === undefined || (typeof value === "number" && Number.isNaN(value));
}

// Dates as the engine's one temporal unit: seconds on a clock with no zone.
// Exported since scale limits shipped: a domain on a temporal axis is written in
// dates, and it has to be read by the same rule the *column* is, or the two
// disagree silently (spec §10). Representation is the binding's job.
//
// **Which clock.** The engine draws the clock time the reader gave it, with no
// zone: R reads a `POSIXct` on the column's own clock, and Python a `datetime`'s
// own fields. A `Date` is an instant with no zone of its own, and the session
// shows it on the local clock, so the local clock is the reading that matches
// what the reader sees: `new Date(2024, 0, 1, 12)` is 12:00 on the axis in every
// zone. Sending the instant (`getTime()`) drew the UTC clock instead, 03:00 in
// Seoul, and JavaScript alone drew a different time from the other three.
//
// **No exception.** There was one, for the ISO date JavaScript parses as *UTC*
// midnight, `new Date("2024-01-01")`: a run of values all at UTC midnight was read
// on the UTC clock, as the days they spell. But a local time can fall on a UTC
// midnight too, and the two are one instant, so no reading of a `Date` can tell
// them apart. In New York in winter every 19:00 is a UTC midnight, and a column
// of evening readings drew a day late, in silence. So a `Date` is read on the
// local clock, always, as JavaScript itself shows it (ruled 2026-09-28). A day is
// written as the local midnight: `new Date(2024, 0, 1)`, or from text,
// `new Date("2024-01-01T00:00")`, since a date with a time and no zone is local
// time where a date alone is UTC. Text stays text, as it does in the other three
// bindings: a column of `"2024-01-01"` strings is categories, not dates.
//
// Returns the seconds, and whether every one of them is a midnight: a column of
// days, which the engine ticks by the calendar and never at 06:00.
export function dateSeconds(dates) {
  const seconds = dates.map(wallClock);
  return { seconds, days: seconds.every((s) => s % 86400 === 0) };
}

// The local clock's reading of `d`, as seconds on a clock with no zone. Set field
// by field rather than through `Date.UTC(...)`, which reads a year below 100 as
// 1900 plus that year.
function wallClock(d) {
  const t = new Date(0);
  t.setUTCFullYear(d.getFullYear(), d.getMonth(), d.getDate());
  t.setUTCHours(d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds());
  return t.getTime() / 1000;
}

function columnValues(table, name) {
  const series = table[name];
  // A typed array (`Float64Array`, `Int32Array`, …) is a column of numbers, and
  // is what a numeric library hands back; it was refused as "not a column".
  if (ArrayBuffer.isView(series) && !(series instanceof DataView)) return Array.from(series);
  if (!Array.isArray(series)) {
    throw new GogError(
      `gog: column \`${name}\` is not a column — a column is an array of values, one ` +
        `per row. A single value is a length-1 array: \`{ ${name}: [${JSON.stringify(series)}] }\`.`
    );
  }
  return series;
}

function exactNumber(value, column, name) {
  const number = Number(value);
  if (BigInt(number) !== value) {
    throw new GogError(
      `gog: column \`${column}\` of \`${name}\` holds ${value}n, which a number cannot ` +
        "hold exactly. To place it on a scale, convert it with `Number()`; to name rows " +
        "by it, write it as text with `String()`."
    );
  }
  return number;
}

// Every word a specification holds, as a value or as a key. A column the engine
// reads is always named in one of its fields, so this is a superset of the
// columns a sentence reads, which is all `to_wire` needs to know.
function specWords(node, words = new Set()) {
  if (typeof node === "string") {
    words.add(node);
  } else if (Array.isArray(node)) {
    for (const value of node) specWords(value, words);
  } else if (node !== null && typeof node === "object") {
    for (const [key, value] of Object.entries(node)) {
      words.add(key);
      specWords(value, words);
    }
  }
  return words;
}

// `reads` is every word the specification holds (`specWords`). A value no scale
// can place, an infinity or a `BigInt` no number holds exactly, is refused only
// in a column named there. In a column the sentence never names it changes
// nothing, as a missing value changes nothing there, so it crosses as missing.
// `undefined` refuses it in every column.
/**
 * Turn a table into the form gog sends to the engine.
 *
 * This is the step every drawing takes before the request becomes JSON, and
 * it is exported for a tool built on gog. A sentence never needs it. Each
 * column lands in one of four maps by what it holds: numbers in `floats`,
 * text in `strings`, the declared order of an `ordered()` column in `levels`,
 * and, for a column of `Date` values, its unit in `dates`, `"day"` or
 * `"second"`, beside its seconds in `floats`. A missing value becomes `null`.
 * A column that mixes numbers and text is refused, since a scale reads a
 * column as one kind of thing.
 *
 * @param {Object<string, (Array|ArrayLike<number|bigint>)>|Array<object>|{type: string}} table An object of columns,
 *   an array of rows, or a geographic object, GeoJSON as `JSON.parse()`
 *   returns it, which first becomes the table of its positions that `data()`
 *   describes.
 * @param {string} name The table's name, used in the messages about it.
 * @param {Set<string>} [reads] The names the plot reads. A value no scale can
 *   place, such as `Infinity` or an Invalid Date, and a column of mixed types,
 *   are refused in a column named here, and such a column crosses as missing in
 *   any other. Left out, they are refused in every column.
 * @returns {{floats: Object<string, Array<(number|null)>>, strings: Object<string, Array<(string|null)>>, levels: Object<string, Array<string>>, dates: Object<string, string>}}
 *   The table's columns, sorted into the four maps.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 *   cylinders: ["6", "6", "4", "6", "8", "6", "8", "4"],
 * };
 *
 * const wire = to_wire(cars, "cars");
 * console.log(Object.keys(wire.floats)); // [ 'wt', 'mpg' ]
 * console.log(Object.keys(wire.strings)); // [ 'cylinders' ]
 *
 * // The same table, drawn.
 * const p = plot(data(cars, { name: "cars" }), point, x(col.wt), y(col.mpg),
 *   color(col.cylinders));
 */
export function to_wire(table, name, reads) {
  refuseExtraArguments(arguments, 3, "to_wire", 'to_wire(df, "cars")');
  return wireTable(table, name, reads, null);
}

// A table as an object of columns. A geographic object becomes the table of its
// positions here, the one place every table becomes the wire's, as a `query()`
// table is resolved just before. `data()` has already checked it, so a refusal
// here means the object changed after `data()` read it, or a tool called this
// directly. A table of columns is returned as it is.
function tableOfColumns(table, name) {
  if (isGeographic(table)) table = geoTable(table, `\`${name}\``);
  if (Array.isArray(table) && table.length) table = rowsToColumns(table);
  return table;
}

// The body of `to_wire`. `keep` is the columns the plots read, as the engine
// names them (`columnsRead`), and only those are written. A table holding none
// of them is written whole: its rows are still counted, and a name it lacks is
// reported by the engine as before. `null` writes every column.
function wireTable(table, name, reads, keep) {
  table = tableOfColumns(table, name);
  if (table === null || typeof table !== "object" || Array.isArray(table)) {
    throw new GogError(
      "gog: `data()` takes a table — an object of columns, " +
        "`{ x: [1, 2], y: [3, 4] }`, or an array of rows, `[{ x: 1, y: 3 }, …]`."
    );
  }

  const floats = {};
  const strings = {};
  const levels = {};
  const dates = {};

  let columns = Object.keys(table);
  if (keep && columns.some((column) => keep.has(column))) {
    columns = columns.filter((column) => keep.has(column));
  }
  for (const column of columns) {
    const read = reads === undefined || reads.has(column);
    let values = columnValues(table, column);
    // A `BigInt` is a whole number, and it crossed as text, so a column of
    // counts drew as categories without a word. It is a number when a number
    // holds it exactly; past 2^53 it is refused rather than rounded.
    if (!Array.isArray(values.levels) && values.some((value) => typeof value === "bigint")) {
      values = values.map((value) =>
        typeof value !== "bigint" ? value : read ? exactNumber(value, column, name) : Number(value)
      );
    }
    const present = values.filter((value) => !isMissing(value));

    // A column is one type — the engine's table has a `Float` column and a `Str`
    // column and nothing that is both. Deciding by majority, or by the first
    // row, would be the silent drop §12 forbids one level down, so a mixed
    // column is refused here where the caller can still see which column it was.
    //
    // A **declared order** is asked first, because it says what the column is
    // whatever its values look like: categories, in that order. Asked after the
    // numbers, it was lost whenever the categories were numbers —
    // `ordered([2019, 2020, 2021], ...)` crossed as a column of years to measure.
    // R sends a factor's labels plus its levels, so each value is written with
    // the same `String` the levels were.
    if (Array.isArray(values.levels)) {
      strings[column] = values.map((value) => (isMissing(value) ? null : String(value)));
      levels[column] = [...values.levels];
    } else if (present.length && present.every((value) => value instanceof Date) && !read &&
        present.some((value) => Number.isNaN(value.getTime()))) {
      // An Invalid Date changes nothing in a column the sentence never names, so
      // the column crosses as missing (as a mixed column does, below).
      floats[column] = values.map(() => null);
    } else if (present.length && present.every((value) => value instanceof Date)) {
      for (const value of present) {
        if (Number.isNaN(value.getTime())) {
          throw new GogError(
            `gog: column \`${column}\` of \`${name}\` holds an Invalid Date. A date ` +
              "that could not be parsed is not a missing value; fix it, or write `null`."
          );
        }
      }
      const { seconds, days } = dateSeconds(present);
      let next = 0;
      floats[column] = values.map((value) => (isMissing(value) ? null : seconds[next++]));
      // JavaScript has one `Date` where R has `Date` and `POSIXct`, so the unit
      // is read off the values rather than off a class: a column that lands
      // exactly on midnight everywhere is a run of days, and anything else keeps
      // its clock. That is the right answer rather than a guess at one — a
      // reader of all-midnight timestamps wants day ticks. The midnight is the
      // one the values are read on (`dateSeconds`), so `new Date(2024, 0, 1)` is
      // a day in every zone, where the UTC test made it one only in London.
      dates[column] = days ? "day" : "second";
    } else if (values.every((value) => isMissing(value) || typeof value === "number")) {
      for (const value of values) {
        if (read && !isMissing(value) && !Number.isFinite(value)) {
          throw new GogError(
            `gog: column \`${column}\` of \`${name}\` holds ${value}, which is not a ` +
              "number a scale can place. Use `null` for a missing value."
          );
        }
      }
      floats[column] = values.map((value) =>
        isMissing(value) || !Number.isFinite(value) ? null : value
      );
    } else if (values.every((value) => isMissing(value) || typeof value !== "number")) {
      strings[column] = values.map((value) => (isMissing(value) ? null : String(value)));
    } else if (!read) {
      // A column of mixed types changes nothing in a column the sentence never
      // names, as an infinity does not, so it crosses as missing. Refused there,
      // it was refused for a small table and not for a large one, whose unread
      // columns are not sent at all.
      floats[column] = values.map(() => null);
    } else {
      const kinds = [
        ...new Set(present.map((value) => (value instanceof Date ? "Date" : typeof value))),
      ].sort();
      throw new GogError(
        `gog: column \`${column}\` of \`${name}\` mixes ${kinds.join(" and ")} — a column ` +
          "is one type, because a scale reads it as one kind of thing. Make it numbers " +
          "(a position, a magnitude) or text (a category)."
      );
    }
  }

  return { floats, strings, levels, dates };
}

// ---------------------------------------------------------------------------
// Render to an SVG string
// ---------------------------------------------------------------------------

// A table named by a SQL query instead of held in memory. Deliberately not
// executed when it is written: a query that ran at that moment would foreclose
// pushing the transform down to the database, because the planner has to see
// the whole sentence first. `resolveQuery` runs it once, at render.
export class Query {
  constructor(connection, sql) {
    this.connection = connection;
    this.sql = sql;
  }
}

// Run the query, as an object of columns.
//
// JavaScript is the one binding with **no database standard to lean on** — R has
// DBI, Python has PEP 249, Julia has DBInterface, and node has nothing. So this
// duck-types on the two shapes that actually appear, and refuses the rest by
// name rather than guessing.
//
// It also has a constraint the other three do not: `render_svg` is
// **synchronous**, so a driver whose query returns a Promise cannot be awaited
// here. `pg` and `mysql2` are async and are refused *with their own direction* —
// await the rows yourself and pass them to `data()`, which is a table like any
// other. That is a real limit, named out loud rather than left to fail as
// `[object Promise]` reaching the wire.
// The refusal for a driver whose query must be awaited, with the one line that
// awaits it for each of the two such drivers in common use: `pg` hands back
// `{ rows }`, `mysql2` hands back `[rows, fields]`. The line was `pg`'s alone, and
// followed with `mysql2` it handed `data()` `undefined`.
function asynchronous(table) {
  return new GogError(
    `gog: the connection for \`${table}\` looks asynchronous (\`pg\`, ` +
      "`mysql2`), and `render_svg()` is synchronous, so its rows cannot be " +
      "awaited here. Await them yourself and hand them over as a table: " +
      "`const { rows } = await con.query(sql)` with `pg`, " +
      "`const [rows] = await con.query(sql)` with `mysql2`, then `data(rows)`."
  );
}

export function resolveQuery(query, table) {
  const con = query.connection;
  let rows;

  if (con && typeof con.prepare === "function") {
    // better-sqlite3, and node:sqlite (Node 22+) — both synchronous.
    const statement = con.prepare(query.sql);
    // A `mysql2` connection has a `prepare()` too, and it is asynchronous: it
    // returns a Promise, or takes a callback. Told only that the result "has no
    // `.all()`", its reader never heard the direction the next branch gives.
    if (typeof statement?.all !== "function" && typeof con.query === "function") {
      throw asynchronous(table);
    }
    if (typeof statement?.all !== "function") {
      throw new GogError(
        `gog: the connection for \`${table}\` prepared the query but the result ` +
          "has no `.all()`, so the rows cannot be read."
      );
    }
    rows = statement.all();
  } else if (con && typeof con.all === "function") {
    rows = con.all(query.sql);
  } else if (con && typeof con.query === "function") {
    throw asynchronous(table);
  } else {
    throw new GogError(
      "gog: `query()` takes a database connection and a SELECT — " +
        "`query(con, 'SELECT ...')`. The connection must be a synchronous one " +
        "(`better-sqlite3`, `node:sqlite` — anything with `.prepare(sql).all()`). " +
        `Got ${describe(con)}. If the rows are already in hand, that is ` +
        "`data(rows)`."
    );
  }

  if (rows instanceof Promise) {
    throw new GogError(
      `gog: the query for \`${table}\` returned a Promise, and \`render_svg()\` ` +
        "is synchronous. Await the rows and pass them as a table: `data(rows)`."
    );
  }
  if (!Array.isArray(rows) || rows.length === 0) {
    throw new GogError(
      `gog: the query for \`${table}\` returned no rows, so there is nothing to ` +
        "draw and no columns to name."
    );
  }

  return rowsToColumns(rows);
}

// **Rows arrive as objects, one per row; the wire wants columns.** A query's
// rows come this way, and so do the rows a reader awaits from an asynchronous
// driver, which the refusals above tell them to pass as `data(rows)`: `data()`
// turns them here too, so that direction draws. The columns are every key any
// row has, in the order they first appear, and a row without one is missing
// there. The same array always gives the same table, because an arrangement
// compares its tables by identity to tell two tables from one.
const TURNED = new WeakMap();

export function rowsToColumns(rows) {
  const done = TURNED.get(rows);
  if (done) return done;
  if (!rows.every((row) => row !== null && typeof row === "object" && !Array.isArray(row))) {
    throw new GogError(
      "gog: `data()` takes a table — an object of columns, `{ x: [1, 2], y: [3, 4] }`, " +
        "or an array of rows, `[{ x: 1, y: 3 }, { x: 2, y: 4 }]` — and this array " +
        "holds something other than rows."
    );
  }
  const keys = [];
  for (const row of rows) {
    for (const key of Object.keys(row)) {
      if (!keys.includes(key)) keys.push(key);
    }
  }
  const columns = {};
  for (const key of keys) {
    columns[key] = rows.map((row) => (key in row ? row[key] : null));
  }
  TURNED.set(rows, columns);
  return columns;
}

// The tables, resolved and turned into the wire's column-oriented form. Shared
// by `render_svg` and `html_block` so the SVG on the page and the spec the
// browser re-renders from can never describe different data.
function wireData(plot) {
  const data = {};
  const reads = specWords(plot.spec);
  // A `query()` table is resolved here and nowhere else — one place, at render,
  // which is what leaves room for the planner to rewrite the sentence before the
  // database is ever asked (the pushdown design). Each table becomes columns here
  // as well as in `to_wire`, which leaves columns as they are, so that its rows
  // are counted below.
  const tables = Object.entries(plot.frames).map(([name, table]) => [
    name,
    tableOfColumns(table instanceof Query ? resolveQuery(table, name) : table, name),
  ]);
  // Large tables are cut to the columns the plots read before they are written.
  const values = tables.reduce((total, [, table]) => total + valueCount(table), 0);
  const keep = values >= TRIM_FROM ? columnsRead(plot.spec) : null;
  for (const [name, table] of tables) data[name] = wireTable(table, name, reads, keep);
  return data;
}

// A request is cut to the columns its plots read when its tables hold at least
// this many values (rows times columns, over every table), and is sent whole
// below it. Asking the engine which columns those are starts a second process,
// 3 to 5 ms, about what writing two unread columns of 10,000 rows costs; at
// 100,000 rows the same two columns cost 100 ms, and at a million most of a
// render. A smaller request is sent byte for byte as it always was.
const TRIM_FROM = 50_000;

// Rows times columns, or 0 for a table whose size cannot be read here. Such a
// table is sent whole, and `to_wire` says what is wrong with it.
function valueCount(table) {
  try {
    const names = Object.keys(table);
    return names.length ? names.length * columnValues(table, names[0]).length : 0;
  } catch {
    return 0;
  }
}

// The columns the plots read, as the engine names them from the spec alone
// (`gog-cli --columns`), or null when it gave no answer. Which columns those are
// is the engine's to say, as for `--prune`, so the list lives in one place. An
// engine older than the question answers with something that is not a list of
// names, and then every column is sent, as it always was.
function columnsRead(spec) {
  let result;
  try {
    result = runEngine(["--columns"], JSON.stringify({ spec }));
  } catch {
    return null;
  }
  if (result.error || result.status !== 0) return null;
  let names;
  try {
    names = JSON.parse(result.stdout);
  } catch {
    return null;
  }
  return Array.isArray(names) && names.every((n) => typeof n === "string") ? new Set(names) : null;
}

// The whole request, exactly as `gog-cli` reads it on stdin.
function wireRequest(plot) {
  return { spec: plot.spec, data: wireData(plot) };
}

// The engine's input for a plot or an arrangement, as JSON — the one place
// either is turned into what `gog-cli` reads.
//
// Split out of `render_svg` when `save_gif` became a second caller. Two
// functions serializing the same object is two chances to disagree about a
// number's precision or about what a missing value crosses as, and that
// disagreement would surface as a GIF that does not match the plot beside it.
export function wirePayload(plot, salt, pointer = false) {
  // A drawing embedded in a page names its ids after the block it sits in
  // (`html_block`); a drawing written to a file sends no salt and stays byte for
  // byte the same.
  const request = { spec: plot.spec, data: wireData(plot) };
  if (salt) request.salt = salt;
  // A page block asks for the frames that let the page read the row under the
  // pointer (`pointer`); a file written to disk never does, and stays byte for
  // byte the same.
  if (pointer) request.pointer = true;
  return JSON.stringify(request);
}

// **The engine reads its request from a file, never from a pipe.** On macOS,
// `spawnSync` can write the whole of its `input` into the child's pipe and never
// deliver the end of it: the engine then waits for the end of its input with every
// byte in hand, and node waits for the engine, both idle, until one of them is
// killed. The book's parity run hung that way twice, for 44 minutes and for 20, at
// a plot that draws in a second. A file has an end the engine reaches by itself,
// so nothing is left for node to close. It lives in a directory of its own, and
// the directory is removed when the call returns, whatever the engine answered.
//
// The engine is found before the `try`, so a refusal about the engine itself (none
// found, or a `GOG_CLI_PATH` that names none) reaches the author as gog's own
// sentence. Inside, it was caught with the file errors and handed back wrapped in
// "could not run the engine", which the other three bindings never say.
function runEngine(args, input) {
  const cli = find_gog_cli();
  let dir;
  let fd;
  try {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), "gog-"));
    const file = path.join(dir, "request.json");
    fs.writeFileSync(file, input);
    fd = fs.openSync(file, "r");
    return spawnSync(cli, args, {
      stdio: [fd, "pipe", "pipe"],
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
    });
  } catch (error) {
    return { error, status: null, stdout: "", stderr: "" };
  } finally {
    if (fd !== undefined) fs.closeSync(fd);
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * Draw a plot, and return its SVG as a string.
 *
 * The engine checks the sentence before it draws anything. A sentence it
 * refuses throws a `GogError` whose message says what to write instead. A
 * warning about a plot it did draw, such as how many rows a missing value left
 * out, is written to stderr and begins with `gog: `.
 *
 * The SVG is the same, byte for byte, as the one R, Python and Julia draw from
 * the same sentence. In a browser, put it into the page; on a server, send it
 * as the response. To write it to a file, use `save_svg()`; for a web page
 * with the buttons under the plot, use `html_block()`.
 *
 * The function is synchronous: it returns the SVG itself, not a Promise.
 *
 * @param {Plot|Arrangement} plot The plot to draw, from `plot()`, `beside()`
 *   or `below()`.
 * @returns {string} The SVG.
 * @throws {GogError} When the engine refuses the sentence, or cannot be found.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * const svg = render_svg(p);
 * console.log(svg.slice(0, 40)); // <svg xmlns="http://www.w3.org/2000/svg"
 */
export function render_svg(plot) {
  refuseExtraArguments(arguments, 1, "render_svg", "render_svg(p)",
    "A plot's size is part of its sentence: `theme({ width: 900 })`.");
  return drawSvg(plot);
}

// `render_svg`, with the salt and the pointer a page block passes (`html_block`).
function drawSvg(plot, salt, pointer = false) {
  if (Array.isArray(plot)) {
    throw new GogError(
      "gog: this is a block, atoms to give to a plot, with no table to draw. Give it " +
        "to a plot: `plot(data(df), point, x(col.a), y(col.b), block)`."
    );
  }
  if (!plot || typeof plot !== "object" || !plot.spec || !plot.frames) {
    // The same sentence the other three bindings give, whichever function was
    // handed the value: `save_svg()` and `save_gif()` arrive here too.
    throw new GogError(
      "gog: this is not a plot, so there is nothing to draw. A plot starts with " +
        "`data()`: `plot(data(df), point, x(col.a), y(col.b))`."
    );
  }
  // An arrangement arrives here too, and asks nothing more of this function: it
  // carries a `spec` and its `frames` exactly as a plot does, and the engine
  // tells the two shapes apart itself (`ir::Figure`).

  const payload = wirePayload(plot, salt, pointer);

  const result = runEngine([], payload);

  if (result.error) {
    throw new GogError(`gog: could not run the engine — ${result.error.message}`);
  }

  const messages = (result.stderr || "").trim();
  if (result.status !== 0) {
    // The diagnostics *are* the error. Surfacing them as-is rather than wrapping
    // them in an exit-code message keeps the direction the engine wrote (§12).
    throw new GogError(messages || `gog-cli exited with status ${result.status}`);
  }

  // Non-fatal diagnostics — an Assumption, a dropped row — belong beside the
  // plot, not inside it: stderr, exactly where the engine put them.
  if (messages) process.stderr.write(`${messages}\n`);

  return result.stdout;
}

// ---------------------------------------------------------------------------
// Showing the plot — a file, an HTML host
// ---------------------------------------------------------------------------

// The SVG wrapped for an HTML host, sized to fit its column.
//
// **Whatever size the canvas is.** This matched the literal 800x600 for as long
// as that was the only canvas, so `size()` on a plot quietly opted it out of
// fitting. Anchored inside the opening `<svg` tag, because `[^>]` cannot cross
// the tag's own `>` — which keeps it off the background `<rect>` carrying the
// same two numbers a few characters later. The numbers may have decimals: a map's
// height follows its shape, 417.11 for the whole earth, and whole numbers alone
// left every map wider than its column.
const FIT = [/(<svg[^>]*) width="([\d.]+)" height="([\d.]+)"/,
             '$1 width="$2" height="$3" style="max-width:100%;height:auto;"'];

/**
 * Wrap an SVG string in HTML that centers it and shrinks it to fit a page.
 *
 * The block is a `<div>` around the SVG, and the SVG is no wider than the
 * space it is placed in. It adds no buttons and no script: it is for a tool built on gog,
 * such as a web server that already has the SVG from `render_svg()`. For a
 * plot with its buttons, and a plot the reader can turn or brush, use
 * `html_block()`.
 *
 * @param {string} svg An SVG string, from `render_svg()`.
 * @returns {string} The HTML: one `<div>` holding the SVG.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * const html = svg_block(render_svg(p));
 * console.log(html.split("\n")[0]); // <div class="gog-plot" style="text-align:center;">
 */
export function svg_block(svg) {
  refuseExtraArguments(arguments, 1, "svg_block", "svg_block(render_svg(p))");
  const sized = svg.replace(...FIT);
  return `<div class="gog-plot" style="text-align:center;">\n${sized}\n</div>`;
}

// Retired for `save_svg(plot, file)` (ruled 2026-09-28). Kept as a name so a call
// already written is answered with the new one rather than with "save is not a
// function", and refused before anything is written, so a file already at `file`
// is left as it was.
/**
 * Retired: write `save_svg()` or `save_png()` instead.
 *
 * Each function that writes a file names the kind of file it writes:
 * `save_svg()` an SVG, `save_png()` a PNG, `save_gif()` a GIF and `save_json()`
 * the request the engine reads. `save()` named none, so it is retired. It is
 * still exported so that a call to it gets a message naming the function to
 * write instead. It writes nothing, so a file already at `file` is left as it
 * was.
 *
 * @param {Plot|Arrangement} plot The plot you meant to save.
 * @param {string} file The path you meant to write. A path ending in `.png`
 *   gets `save_png()` in the message, and any other gets `save_svg()`.
 * @returns {never} Nothing: it always throws.
 * @throws {GogError} Always, naming `save_svg()` or `save_png()`.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * try {
 *   save(p, "plot.svg");
 * } catch (error) {
 *   console.log(error.message); // names save_svg(p, "plot.svg")
 * }
 *
 * // What to write instead.
 * save_svg(p, "plot.svg");
 */
export function save(plot, file) {
  // A path that asks for a picture is answered with the function that writes one.
  if (typeof file === "string" && file.toLowerCase().endsWith(".png")) {
    throw new GogError(
      `gog: \`save()\` is retired: \`save_png(p, "${file}")\` saves the plot as a PNG, ` +
        "and its name says so, as `save_svg()`'s says an SVG."
    );
  }
  const shown = typeof file === "string" && file.toLowerCase().endsWith(".svg") ? file : "plot.svg";
  throw new GogError(
    `gog: \`save()\` is retired: \`save_svg(p, "${shown}")\` writes the same drawing, ` +
      "and its name says the file is an SVG, as `save_gif()`'s says a GIF."
  );
}

// A leading `~` means the home folder, as R's `path.expand()`, Python's and
// Julia's `expanduser()` read it. Node's `fs` takes the path literally, so a
// file the other three bindings write to `~/plot.svg` failed here as missing.
function expandHome(file) {
  return file === "~" || file.startsWith("~/") ? path.join(os.homedir(), file.slice(1)) : file;
}

// Draw the plot and write its SVG to `file`, which ends in `.svg`. Returns the path.
//
// The drawing `render_svg()` returns, written byte for byte, so the file is the
// same in every binding and on every platform. Drawn first and written second, so
// a plot gog refuses leaves a file already at `file` as it was.
/**
 * Draw a plot and write its SVG to a file.
 *
 * The file holds the drawing `render_svg()` returns, byte for byte, so it is
 * the same in every language and on every computer. The plot is drawn first
 * and written second, so a plot gog refuses leaves a file already at `file` as
 * it was. A leading `~` in the path means your home folder.
 *
 * @param {Plot|Arrangement} plot The plot to draw.
 * @param {string} file Where to write, ending in `.svg`. Any other ending is
 *   refused, and the message gives the path with `.svg` in its place.
 * @returns {string} The path, as given.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * save_svg(p, "plot.svg");
 */
export function save_svg(plot, file) {
  refuseExtraArguments(arguments, 2, "save_svg", 'save_svg(p, "plot.svg")',
    "A plot's size is part of its sentence: `theme({ width: 900 })`.");
  if (typeof file !== "string" || !file) {
    throw new GogError('gog: `save_svg()` needs one path — `save_svg(p, "plot.svg")`.');
  }
  // The name says what the file is, as `save_gif()`'s does: a path that says
  // otherwise is refused, and echoed whole with the extension corrected.
  if (!file.toLowerCase().endsWith(".svg")) {
    const stem = file.replace(/\.[^./\\]*$/, "") || file;
    throw new GogError(
      "gog: `save_svg()` writes an SVG, so the path ends in `.svg` — " +
        `\`save_svg(p, "${stem}.svg")\`.`
    );
  }
  const svg = render_svg(plot);
  fs.writeFileSync(expandHome(file), svg, "utf8");
  return file;
}

// Write a played plot to an animated GIF. Returns the path.
//
// A plot that binds `play()` moves in a browser, because the SVG carries its own
// timing. Most other places do not read that: a message to a friend, a slide, a
// post. This writes the same sequence as a GIF, which they do read.
//
// The frames come out of the one renderer, so the file cannot disagree with the
// plot. Every scale, the color map and each legend are fitted across the whole
// sequence at once, and the frames are cut from that single drawing rather than
// drawn again one at a time. Nothing needs to be installed.
//
// `scale` multiplies the plot's canvas, which is 800 by 600 unless its theme
// says otherwise — small for a post, so `scale: 2` doubles it.
/**
 * Write a played plot to an animated GIF.
 *
 * A plot that binds `play()` moves in a browser, because its SVG carries its
 * own timing. Most other places do not read that: a message to a friend, a
 * slide, a post. This writes the same sequence as a GIF, which they do read.
 *
 * The frames are made by the same engine `render_svg()` uses, so the file
 * shows exactly the plot it draws. Every scale, the color map and each legend
 * are fitted across the whole sequence at once, and the frames are cut from
 * that one drawing. Nothing needs to be installed: the engine converts and
 * encodes the frames itself.
 *
 * It draws at most a million shapes, counting all its frames together, the
 * limit `save_png()` describes. A plot past it is refused, and a file already
 * at the path stays as it was.
 *
 * @param {Plot|Arrangement} plot A plot that binds `play()`.
 * @param {string} file Where to write, ending in `.gif`. Any other ending is
 *   refused, and the message gives the path with `.gif` in its place.
 * @param {object} [options] Settings, by name.
 * @param {number} [options.scale] A multiplier on the plot's canvas, one
 *   positive number; 1 unless given. A plot is 800 by 600 pixels, and a map is
 *   often less tall, unless its theme says otherwise. That is small for a post, so `{ scale: 2 }` doubles
 *   it.
 * @returns {string} The path, as given.
 *
 * @example
 * // `ordered()` gives the trees an order, which a sequence of frames needs.
 * const trees = {
 *   tree: ordered(["1", "1", "1", "1", "2", "2", "2", "2", "3", "3", "3", "3"],
 *                 ["1", "2", "3"]),
 *   age: [118, 484, 664, 1004, 118, 484, 664, 1004, 118, 484, 664, 1004],
 *   circumference: [30, 58, 87, 115, 33, 69, 111, 156, 30, 51, 75, 108],
 * };
 *
 * // One frame for each tree.
 * const p = plot(data(trees), point, x(col.age), y(col.circumference),
 *   play(col.tree));
 * save_gif(p, "trees.gif");
 */
export function save_gif(plot, file, options = {}) {
  refuseExtraArguments(arguments, 3, "save_gif", 'save_gif(p, "plot.gif", { scale: 2 })');
  if (!plot || typeof plot !== "object" || !plot.spec || !plot.frames) {
    throw new GogError(
      "gog: this is not a plot, so there is nothing to draw. A plot starts with " +
        "`data()`: `plot(data(df), point, x(col.a), y(col.b))`."
    );
  }
  if (typeof file !== "string" || !file) {
    throw new GogError('gog: `save_gif()` needs one path — `save_gif(p, "wave.gif")`.');
  }
  // The name says what the file is, so a path that says otherwise is refused
  // rather than quietly corrected. Writing GIF bytes into `wave.png` is the kind
  // of small lie that is discovered much later, by someone else.
  if (!file.toLowerCase().endsWith(".gif")) {
    const stem = file.replace(/\.[^.]*$/, "") || file;
    throw new GogError(
      "gog: `save_gif()` writes a GIF, so the path ends in `.gif` — " +
        `\`save_gif(p, "${stem}.gif")\`.`
    );
  }
  refuseUnknownOptions(options, "save_gif", ["scale"]);
  const scale = options.scale ?? 1;
  if (typeof scale !== "number" || !Number.isFinite(scale) || scale <= 0) {
    throw new GogError(
      "gog: `save_gif({ scale })` needs one positive number, e.g. " +
        '`save_gif(p, "wave.gif", { scale: 2 })`.'
    );
  }

  const result = runEngine(
    ["--gif", expandHome(file), "--scale", String(scale)],
    wirePayload(plot)
  );

  if (result.error) {
    throw new GogError(`gog: could not run the engine — ${result.error.message}`);
  }
  const messages = (result.stderr || "").trim();
  if (result.status !== 0) {
    throw new GogError(messages || `gog-cli exited with status ${result.status}`);
  }
  if (messages) process.stderr.write(`${messages}\n`);
  return file;
}

// Write a plot to a PNG file. Returns the path.
//
// An SVG is the sharpest file a plot can be, but many places take only a picture
// made of pixels: a word processor, a slide, a message. This saves the plot as
// a PNG, which they do take.
//
// The picture is the SVG the engine draws, converted, so the file cannot
// disagree with the plot. A PNG holds one picture, so a plot that plays more
// than one frame is refused: `save_gif()` writes every frame. Nothing needs to
// be installed.
//
// `scale` multiplies the plot's canvas, which is 800 by 600 unless its theme
// says otherwise, so the default `scale: 2` writes 1600 by 1200.
/**
 * Draw a plot and write it to a PNG file.
 *
 * An SVG is the sharpest file a plot can be, but many places take only a
 * picture made of pixels: a word processor, a slide, a message. This saves the
 * plot as a PNG, which they do take.
 *
 * The picture is the SVG the engine draws, converted, so the file shows exactly
 * the plot `render_svg()` draws. A PNG holds one picture, so a plot that plays
 * more than one frame is refused: `save_gif()` writes every frame. Nothing
 * needs to be installed: the engine converts and encodes the picture itself.
 *
 * It draws at most a million shapes, and each dot of a plot of points is one,
 * so a point for each row of a million-row table is refused. The message
 * suggests `zone * bin` in place of `point`, which draws one cell for many
 * rows, and `save_svg()`, which keeps every shape.
 *
 * @param {Plot|Arrangement} plot The plot to draw.
 * @param {string} file Where to write, ending in `.png`. Any other ending is
 *   refused, and the message gives the path with `.png` in its place.
 * @param {object} [options] Settings, by name.
 * @param {number} [options.scale] A multiplier on the plot's canvas, one
 *   positive number; 2 unless given. A plot is 800 by 600 pixels, and a map is
 *   often less tall, unless its theme says otherwise, so the default writes 1600 by 1200.
 * @returns {string} The path, as given.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * save_png(p, "plot.png");
 *
 * // Half the size: 800 by 600 pixels.
 * save_png(p, "small.png", { scale: 1 });
 */
export function save_png(plot, file, options = {}) {
  refuseExtraArguments(arguments, 3, "save_png", 'save_png(p, "plot.png", { scale: 2 })');
  if (!plot || typeof plot !== "object" || !plot.spec || !plot.frames) {
    throw new GogError(
      "gog: this is not a plot, so there is nothing to draw. A plot starts with " +
        "`data()`: `plot(data(df), point, x(col.a), y(col.b))`."
    );
  }
  if (typeof file !== "string" || !file) {
    throw new GogError('gog: `save_png()` needs one path — `save_png(p, "plot.png")`.');
  }
  // The whole path is echoed back, directory and all, as `save_svg()` does.
  if (!file.toLowerCase().endsWith(".png")) {
    const stem = file.replace(/\.[^./\\]*$/, "") || file;
    throw new GogError(
      "gog: `save_png()` writes a PNG, so the path ends in `.png` — " +
        `\`save_png(p, "${stem}.png")\`.`
    );
  }
  refuseUnknownOptions(options, "save_png", ["scale"]);
  const scale = options.scale ?? 2;
  if (typeof scale !== "number" || !Number.isFinite(scale) || scale <= 0) {
    throw new GogError(
      "gog: `save_png({ scale })` needs one positive number, e.g. " +
        '`save_png(p, "plot.png", { scale: 2 })`.'
    );
  }

  const target = expandHome(file);
  const result = runEngine(["--png", target, "--scale", String(scale)], wirePayload(plot));

  if (result.error) {
    throw new GogError(`gog: could not run the engine — ${result.error.message}`);
  }
  const messages = (result.stderr || "").trim();
  if (result.status !== 0) {
    throw new GogError(messages || `gog-cli exited with status ${result.status}`);
  }
  // An engine older than `--png` ignores the flag, prints the SVG and exits 0,
  // having written nothing. The engine that wrote the file prints its path, so
  // anything else on stdout is an engine that did not.
  if ((result.stdout || "").trim() !== target) {
    throw new GogError(
      "gog: `save_png()` needs an engine that writes PNG files, and the engine at " +
        `${find_gog_cli()} wrote nothing. It is older than this package: unset ` +
        "`GOG_CLI_PATH`, or point it at the engine that came with gog."
    );
  }
  if (messages) process.stderr.write(`${messages}\n`);
  return file;
}

// Save what the engine reads to draw a plot, as a JSON file. Returns the path.
//
// Every binding turns a plot into one request, the sentence and its tables, and
// the engine draws from that request alone. This writes the request to a file.
// Handed to the engine, the file draws the same plot byte for byte, in any
// language and on any machine, so it is the file to attach when a plot draws
// wrong.
//
// Only the columns the sentence names are written, but every value in each of
// them is, including values the drawing does not show. Read the file before you
// share it.
//
// The file is written even when the engine refuses the plot, because a refusal
// you believe is wrong is worth reporting too.
/**
 * Save what the engine reads to draw a plot, as a JSON file.
 *
 * Each of gog's packages (R, Python, Julia, JavaScript) turns a plot into one
 * request, the sentence and its tables, and the engine draws from that request
 * alone. This writes the request to a
 * file. Handed to the engine, the file draws the same plot byte for byte, in
 * any language and on any computer, so it is the file to attach when a plot
 * is drawn wrongly.
 *
 * Only the columns the sentence names are written, but every value in each of
 * them is, including values the drawing does not show. Read the file before
 * you share it. The file is written even when the engine refuses the plot,
 * because a refusal you believe is wrong is worth reporting too.
 *
 * @param {Plot|Arrangement} plot The plot whose request to save.
 * @param {string} file Where to write, ending in `.json`. Any other ending is
 *   refused, and the message gives the path with `.json` in its place.
 * @returns {string} The path, as given.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * save_json(p, "plot.json");
 */
export function save_json(plot, file) {
  refuseExtraArguments(arguments, 2, "save_json", 'save_json(p, "plot.json")');
  if (!plot || typeof plot !== "object" || !plot.spec || !plot.frames) {
    throw new GogError(
      "gog: this is not a plot, so there is nothing to draw. A plot starts with " +
        "`data()`: `plot(data(df), point, x(col.a), y(col.b))`."
    );
  }
  if (typeof file !== "string" || !file) {
    throw new GogError('gog: `save_json()` needs one path — `save_json(p, "plot.json")`.');
  }
  if (!file.toLowerCase().endsWith(".json")) {
    const stem = file.replace(/\.[^./\\]*$/, "") || file;
    throw new GogError(
      "gog: `save_json()` writes JSON, so the path ends in `.json` — " +
        `\`save_json(p, "${stem}.json")\`.`
    );
  }
  const request = wirePayload(plot);
  // Found first, so an engine that is missing altogether is refused in its own
  // words rather than as a prune that gave no answer.
  const cli = find_gog_cli();
  // A page block falls back to the whole request when the engine cannot prune,
  // and that is right for a page. A file written to be shared would then carry
  // every column of the table, so here the fallback is a refusal instead.
  const out = enginePruned(request);
  if (out === null) {
    throw new GogError(
      "gog: `save_json()` writes only the columns the plot names, and the " +
        `engine at ${cli} did not say which those are, so nothing was written. ` +
        "It is older than this package: unset `GOG_CLI_PATH`, or point it at " +
        "the engine that came with gog."
    );
  }
  // As `save_svg()` writes, with the one newline a text file ends on.
  fs.writeFileSync(expandHome(file), `${out}\n`, "utf8");
  return file;
}

// Where the browser assets live, when a host wants them beside the page rather
// than carried inside it. A book sets these; a script leaves them empty and gets
// the bytes inline, which is the form that works from a `file://` temp path.
export const assetUrls = {
  wasm: process.env.GOG_WASM_URL || null,
  js: process.env.GOG_JS_URL || null,
};

// The engine and its runtime, or null — in which case plots stay static.
// Walked up to rather than counted, since the distance to the repository root
// differs between a script, a test and an installed package.
function findWasmAssets() {
  const bundled = [
    path.join(HERE, "..", "www", "gog.wasm"),
    path.join(HERE, "interactive.js"),
  ];
  if (bundled.every((p) => fs.existsSync(p))) return bundled;

  for (const start of [process.cwd(), HERE]) {
    let root = path.resolve(start);
    for (let i = 0; i < 7; i++) {
      const pair = [
        path.join(root, "gog-wasm/target/wasm32-unknown-unknown/release/gog_wasm.wasm"),
        path.join(root, "js-pkg/gog/src/interactive.js"),
      ];
      if (pair.every((p) => fs.existsSync(p))) return pair;
      const parent = path.dirname(root);
      if (parent === root) break;
      root = parent;
    }
  }
  return null;
}

// The view module alone: zoom out, zoom in, fit and save as PNG, which
// every plot carries and which ask the engine nothing. It sits beside this file
// in the package and in a checkout, with the engine or without it, so it is
// looked for apart from the engine. Found only beside the engine, as it once
// was, it went missing with the engine and took every plot's buttons with it.
function findViewModule() {
  const view = path.join(HERE, "view.js");
  return fs.existsSync(view) ? view : null;
}

// The modules' own source, ready to sit inside `<script type="module">`.
//
// **A `data:` URL cannot be imported where a page has a content-security
// policy**, and every host that shows a plot outside a plain browser sets one:
// JupyterLab, VS Code notebooks, and the Positron and RStudio viewer panes.
// `script-src` there does not list `data:`, so the import is refused *silently* —
// a blocked module import throws nothing the page can catch. The static SVG
// still drew and every control was missing.
//
// Inlining survives that policy: an inline module runs under
// `script-src 'unsafe-inline'` and needs no URL of any scheme.
const inlineModules = (files) =>
  files
    .map((f) => fs.readFileSync(f, "utf8"))
    .join("\n")
    // `interactive.js` takes its view helpers from the sibling file. Inlined,
    // that specifier has nothing to resolve against, and both files are already
    // in this one scope, so the two statements naming it go.
    .replace(/(?:import|export)\s*\{[^}]*\}\s*from\s*"\.\/view\.js";?/g, "");

// The engine as an expression: a URL, or `{ base64: "…" }`. The bytes as text
// need no fetch, no scheme, nothing the policy can refuse. Text rather than
// decoded bytes because the page keeps one engine for all its plots, keyed by
// this text, and decodes it only when no plot on the page has started one.
const wasmExpression = (file) =>
  assetUrls.wasm
    ? `"${assetUrls.wasm}"`
    : `{ base64: "${fs.readFileSync(file).toString("base64")}" }`;

// An `import` needs a module specifier, which is stricter than a URL a `fetch`
// would take. A bare word like `"gog.js"` is reserved for import maps, so a
// browser refuses it outright: the script never runs, nothing is fetched, and
// the page shows the static plot with nothing in the console to say why.
const moduleSpecifier = (url) =>
  /^(data:|https?:|file:|\/|\.\/|\.\.\/)/.test(url) ? url : "./" + url;

// Does this spec draw in the cube? The twin of `isSpatial` in the browser
// module and of `space_of` in the engine — a bound `z` projects a plot even
// when the coordinate still reads "flat".
// Two reasons to carry the engine, not one. A plot in the cube has an angle worth dragging; a plot that names a brush has a bound worth moving. A flat plot with neither stays a still image and pays nothing.
function specNeedsEngine(spec) {
  if ((spec?.brush?.length ?? 0) > 0) return true;
  if ((spec?.cells ?? spec?.plots ?? []).some(specNeedsEngine)) return true;
  return specIsSpatial(spec);
}

function specIsSpatial(spec) {
  // The cube's view, or the globe's: both carry an angle worth dragging.
  if (spec?.coord && typeof spec.coord === "object" && (spec.coord.space || spec.coord.globe)) return true;
  // A network's cube is written `space()`, so the line above covers it;
  // `network()` is flat and has nothing to drag.
  if (spec?.z != null) return true;
  if ((spec?.layers ?? []).some((l) => (l?.encodings ?? {}).z != null)) return true;
  return (spec?.cells ?? spec?.plots ?? []).some(specIsSpatial);
}

// The request holding only the columns its spec names, for a page to carry. A
// plot that needs the engine in the browser carries its request into the page,
// and a column the sentence never maps has no business being published there.
// Which columns the plot reads is the engine's to say (`gog-cli --prune`), so the
// list lives in one place rather than in four bindings. An engine too old to
// answer writes back something that is not a request, and then the whole request
// is carried, as it always was, rather than a page that cannot draw.
function pruned(request) {
  return enginePruned(request) ?? request;
}

// The engine's answer to `--prune`, or null when it gave none. `save_json()`
// needs to tell the two apart: a page may carry the whole request, but a file
// written to be shared must not.
function enginePruned(request) {
  let result;
  try {
    result = runEngine(["--prune"], request);
  } catch {
    return null;
  }
  const out = (result.stdout || "").trim();
  return !result.error && result.status === 0 && out.startsWith("{") ? out : null;
}

// The SVG wrapped for an HTML host, plus — for a plot in the cube — the script
// that makes it turnable.
//
// The static SVG is still what is written, and it is what a reader sees with no
// JavaScript and before the engine loads. The script only upgrades a picture
// that is already there, so when the engine is missing the plot keeps its
// buttons and stays still.
//
// **Public, and named the way the other exports are.** The other three bindings
// never need this by hand: R registers `repr_html`, Python defines
// `_repr_html_`, Julia writes a `text/html` show method, and each one hands a
// notebook the turnable block on its own. JavaScript has no such protocol to
// register with, so the block has to be reachable as a function or it is not
// reachable at all — which it was not, until a test round measured that
// `svg_block(render_svg(p))` was the only thing a reader could put in a page,
// and that it draws a picture nobody can turn.
/**
 * Draw a plot as a block of HTML for a web page, with its buttons.
 *
 * The block holds the same drawing `render_svg()` returns, sized to the width
 * of the page, and a script that adds the buttons under every plot: zoom out,
 * zoom in, show the whole plot, and save as PNG. Three kinds of plot also carry
 * a copy of the engine compiled for the browser: a plot in the cube (a network
 * drawn there is one), a plot on the globe, and a plot with a `brush()`. That
 * copy redraws the plot as the reader turns or brushes it.
 *
 * The drawing comes first in the block, so a reader sees the plot before the
 * script has run. A page whose security policy forbids WebAssembly still shows
 * the plot and its buttons; only the turning and the brushing stop. Put the
 * block in a page, a notebook cell or a dashboard panel. In R, Python and
 * Julia a notebook gets this block automatically; JavaScript has no such
 * request, so here it is a function you call. In a notebook whose kernel is
 * tslab, `show()` calls it and puts the block under the cell.
 *
 * @param {Plot|Arrangement} plot The plot to draw.
 * @returns {string} The HTML: one `<div>` holding the SVG and its script.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * const html = html_block(p);
 * console.log(html.split("\n")[0]); // <div class="gog-plot" id="gog-…" …>
 */
export function html_block(plot) {
  refuseExtraArguments(arguments, 1, "html_block", "html_block(p)",
    "A plot's size is part of its sentence: `theme({ width: 900 })`.");
  return blockFor(plot, findWasmAssets());
}

// The block, given where the browser engine is, or `null` for none: a test hands
// it `null` to stand where an install without the engine stands.
export function blockFor(plot, assets) {
  // **The id first, and the drawing named after it.** The id is this block's
  // alone, and the drawing is asked for with it as the salt, so every clip and
  // texture it minted is this block's too. Both used to come from the drawing,
  // so a book build was reproducible, but a page resolves an id against the whole
  // document: the same plot shown twice put the second plot's controls on the
  // first and left the second with none, and in two notebooks JupyterLab holds in
  // one document its textures drew as nothing. `render_svg()` sends no salt, so a
  // saved file is still byte for byte the same.
  const id = blockId();
  const svg = drawSvg(plot, id, true).replace(...FIT);
  const spec = plot.spec ?? plot;
  // Two questions, not one. The *engine* has two reasons — an angle worth
  // dragging, a bound worth moving — and both redraw. The *module* has a third,
  // and it is every plot: looking closer. A zoom scales the viewBox and
  // recomputes nothing, so it needs this file and not the WebAssembly beside it.
  const needsEngine = specNeedsEngine(spec);
  // **Can the page read the row under the pointer?** The engine says, in the
  // drawing: a panel whose marks stand at their own values carries a frame marked
  // `data-gog-place="row"` when the drawing was asked for one, one whose marks
  // `jitter`, `dodge`, `stack` or `repel` moved is marked `moved` and carries
  // where each was drawn, and both only while the table is short enough to
  // carry. Asked of the drawing rather than worked out here, so the rule lives in
  // the engine alone.
  const readable = /data-gog-place="(row|moved)"/.test(svg);
  const request = () => pruned(JSON.stringify({ ...wireRequest(plot), pointer: true }));
  // The buttons and the engine are found apart. Beside the engine, the view
  // module is the one next to it, since the two are inlined together and the
  // engine's module imports from its sibling. With no engine, it is looked for
  // on its own, so a plot that needs the engine keeps its buttons and stays the
  // still picture it already is.
  const viewPath = assets ? path.join(path.dirname(assets[1]), "view.js") : findViewModule();
  if (!viewPath) return `<div class="gog-plot" style="text-align:center;">\n${svg}\n</div>`;

  // A flat plot names the smaller module and sends no data. A plot whose rows
  // the page can read carries its table, its named columns only, and names the
  // row under the pointer: still no engine, so this works where a host refuses
  // WebAssembly.
  //
  // **The script goes inside the container**, which is a layout rule rather than
  // a style choice. Quarto's `layout-ncol` divides a chunk's output into cells by
  // counting top-level blocks, so a `<div>` with a sibling `<script>` is two
  // cells and two plots become four — wrapping into two rows, each plot alone at
  // full width beside an empty cell holding only its script. One element is one
  // cell. Nothing else cares where it sits: the container is resolved by id, the
  // SVG is still its first element, and a redraw can only remove a module script
  // that has already run.
  if (!needsEngine || !assets) {
    const entry = readable ? "mountReadout" : "mountView";
    const head = assetUrls.js
      ? `import { ${entry} } from "${moduleSpecifier(assetUrls.js.replace("interactive.js", "view.js"))}";\n`
      : inlineModules([viewPath]) + "\n";
    const call = readable ? `mountReadout("${id}", ${request()});\n` : `mountView("${id}");\n`;
    return (
      `<div class="gog-plot" id="${id}" style="text-align:center;">\n${svg}\n` +
      `<script type="module">\n${head}${call}</script>\n</div>`
    );
  }

  // The module arrives one of two ways, and the engine likewise. A book names
  // files it serves; everything else carries them, because a notebook cell has
  // no server behind it and a temp page in a viewer pane has no directory.
  const head = assetUrls.js
    ? `import { mount } from "${moduleSpecifier(assetUrls.js)}";\n`
    : inlineModules([viewPath, assets[1]]) + "\n";
  return (
    `<div class="gog-plot" id="${id}" style="text-align:center;">\n${svg}\n` +
    `<script type="module">\n${head}` +
    `mount("${id}", ${request()}, { wasm: ${wasmExpression(assets[0])} });\n</script>\n</div>`
  );
}

// A block's id, unique on the page it lands on, as R, Python and Julia mint
// theirs.
function blockId() {
  return "gog-" + randomUUID().replace(/-/g, "").slice(0, 10);
}

// How many plots `show` has written in this process, so each gets its own file.
let shown = 0;

// tslab's display, when tslab is running this code in a notebook, else `null`.
// While it runs a cell, tslab sets `globalThis.__tslab__` and answers its
// `require("tslab")` with its own module, the one a reader's
// `import * as tslab from "tslab"` reaches, so gog finds the same display with
// no import in the reader's cell. Asked at each call: the same module also runs
// in scripts, where there is no notebook.
function notebookDisplay() {
  try {
    const display = globalThis.__tslab__?.require?.("tslab")?.display;
    return typeof display?.html === "function" ? display : null;
  } catch {
    return null;
  }
}

// Draw the plot under the notebook cell when tslab runs it; otherwise write it
// to a standalone HTML file, for a script that wants to look at one, and return
// the path.
/**
 * Draw a plot under a notebook cell, or into a web page of its own.
 *
 * In a Jupyter notebook whose kernel is tslab, the JavaScript kernel,
 * `show()` puts the plot under the cell, with its buttons, as R, Python and
 * Julia notebooks do by themselves. It returns nothing there. The command
 * `npx grammar-of-graphics jupyter` makes that kernel.
 *
 * A script run outside a notebook has nowhere to put the HTML `html_block()`
 * returns, so there `show()` writes it into a whole page, a new file in your
 * computer's folder for temporary files, and returns the file's path. Open
 * that file in a browser to see the plot with its buttons. `show()` itself
 * opens nothing. Each call writes a new file.
 *
 * @param {Plot|Arrangement} plot The plot to draw.
 * @returns {string|undefined} The path of the HTML file, or nothing in a
 *   notebook.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 * const page = show(p);
 * console.log(page); // a path such as /tmp/gog-1234-1.html
 */
export function show(plot) {
  refuseExtraArguments(arguments, 1, "show", "show(p)",
    "A plot's size is part of its sentence: `theme({ width: 900 })`.");
  const display = notebookDisplay();
  if (display) {
    display.html(html_block(plot));
    return undefined;
  }
  // One file per call. The name counted the plot's layers, so two one-layer
  // plots shown in one run shared a path and the second overwrote the first.
  const file = path.join(os.tmpdir(), `gog-${process.pid}-${++shown}.html`);
  fs.writeFileSync(
    file,
    "<!DOCTYPE html>\n<html>\n<head><meta charset='utf-8'>" +
      "<style>body{margin:0;background:#fff;display:flex;" +
      "justify-content:center;padding:16px;}</style></head>\n<body>\n" +
      `${html_block(plot)}\n</body>\n</html>`,
    "utf8"
  );
  return file;
}
