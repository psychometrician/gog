// errors.js — the one error type the binding throws
//
// A refusal is a refusal whether the engine made it or the binding did, so both
// arrive as `GogError` and both carry a message that starts `gog: ` and says
// what to write instead (spec §12: errors must give direction). The mirror of
// `py-pkg/gog/gog/errors.py`, and it exists here for the same reason: R's
// `stop()` is already one thing, and a language with an error taxonomy needs a
// name so callers can catch "the grammar refused" as one category rather than
// fishing it out of `TypeError`.

/**
 * The error gog throws when it refuses a sentence.
 *
 * Both kinds of refusal throw a `GogError`: one this package makes when the
 * sentence is written, and one the engine makes when the plot is drawn. Its
 * message starts with `gog: ` and says what to write instead. Catch it to tell
 * gog's refusals apart from a `TypeError` or an error of your own. You do not
 * make one yourself; the class is exported so that code can check for one with
 * `instanceof`.
 *
 * @param {string} message What was refused, and what to write instead.
 *
 * @example
 * const cars = {
 *   wt: [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
 *   mpg: [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4],
 * };
 *
 * // A plain string is a value, not a column, so this is refused.
 * try {
 *   x("wt");
 * } catch (error) {
 *   console.log(error instanceof GogError); // true
 *   console.log(error.message); // names the fix, `x(col.wt)`
 * }
 *
 * // The sentence the message asks for.
 * const p = plot(data(cars), point, x(col.wt), y(col.mpg));
 */
export class GogError extends Error {
  constructor(message) {
    super(message);
    this.name = "GogError";
  }
}

// An options object may hold only the names its function takes. A key it does
// not know is refused by name rather than ignored, because a setting that does
// nothing and says nothing is the silent drop §12 forbids, and a misspelled key
// in an options object is how one arrives. `readArgs` in `atoms.js` says the
// same, in the same words, for the atoms it reads.
//
// A value in the options slot that is not an options object is refused too
// (ruled 2026-12-11): `cluster(col.a, 5)` drew as `cluster(col.a)`, the 5 read
// by nothing. `null` and `undefined` still mean no options.
export function refuseUnknownOptions(options, call, names) {
  if (options === null || options === undefined) return;
  if (!isPlainObject(options)) {
    const example = names.length ? `{ ${names[0]}: … }` : "{ … }";
    throw new GogError(
      `gog: \`${call}()\` takes its settings by name, in one object: ` +
        `\`${call}(…, ${example})\`. Got ${shown(options)}.`
    );
  }
  for (const key of Object.keys(options)) {
    if (!names.includes(key)) {
      const takes = names.map((name) => `\`${name}\``).join(", ");
      throw new GogError(`gog: \`${call}()\` has no \`${key}\` — it takes ${takes}.`);
    }
  }
}

// A function takes the arguments it names and no more (ruled 2026-12-11).
// JavaScript passes an extra argument to nothing and says nothing, so
// `render_svg(p, { width: 900 })` drew at the default width and
// `title("A", "B")` kept only "A": the silent drop §12 forbids. The other three
// bindings already refuse the same calls in their own words, R's "unused
// argument", Python's TypeError and Julia's MethodError, so each function here
// counts what it was given. `args` is the function's `arguments`; `hint`, when
// given, is a sentence for the reader who wrote an options object there.
export function refuseExtraArguments(args, count, call, example, hint = "") {
  if (args.length <= count) return;
  const takes = count === 0 ? "no arguments" : `${COUNT_WORDS[count]} argument${count === 1 ? "" : "s"}`;
  const extra = args[count];
  const tail = hint && isPlainObject(extra) ? ` ${hint}` : "";
  throw new GogError(
    `gog: \`${call}()\` takes ${takes}, and was also given ${shown(extra)}. ` +
      `Write \`${example}\`.${tail}`
  );
}

const COUNT_WORDS = ["no", "one", "two", "three", "four"];

function isPlainObject(value) {
  if (value === null || typeof value !== "object") return false;
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

// How an unexpected value is named in a message. `columns.js` has a fuller
// `describe`, but it imports this file, so this one stays small.
function shown(value) {
  if (value === null) return "`null`";
  if (value === undefined) return "`undefined`";
  if (Array.isArray(value)) return "an array";
  if (typeof value === "string") return `the text ${JSON.stringify(value)}`;
  if (typeof value === "number" || typeof value === "boolean") return `\`${value}\``;
  if (isPlainObject(value)) return "an options object";
  if (typeof value === "object" && typeof value.toString === "function" &&
      value.toString !== Object.prototype.toString) return `\`${value}\``;
  return typeof value === "object" ? "an object" : `a ${typeof value}`;
}
