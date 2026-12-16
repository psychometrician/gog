// The book gives a JavaScript notebook one import that names every gog word, so
// that a reader who is learning can run any example without first finding which
// words it uses. The line is only useful while it is whole: a word added to the
// package and not to the line makes an example stop with `Cannot find name`.
// So the line is compared with what this package exports, in every edition.
//
// Every lowercase export is a word a sentence or a notebook writes. The classes
// are left out, since a reader never writes one, and so is `colour`, which is
// exported only so that it can be refused.
//
// The book is not shipped with the package, so outside this repository the test
// is skipped.

import assert from "node:assert/strict";
import fs from "node:fs";
import nodePath from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import * as gog from "../src/index.js";

const BOOK = nodePath.resolve(nodePath.dirname(fileURLToPath(import.meta.url)), "../../../book");
const WORDS = Object.keys(gog).filter((name) => /^[a-z]/.test(name) && name !== "colour").sort();

// Rendered output and installed tools hold copies, not sources.
const SKIP = new Set(["_book", "_editions", "_freeze", "node_modules", ".venv", ".quarto"]);

function chapters(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = nodePath.join(dir, entry.name);
    if (entry.isDirectory()) return SKIP.has(entry.name) ? [] : chapters(path);
    return entry.name.endsWith(".qmd") ? [path] : [];
  });
}

// The braces of each import from the package. A short import names only what
// its own example uses, so the import of every word is the one that names more
// than half of them.
function fullImports(source) {
  return [...source.matchAll(/import\s*\{([^}]*)\}\s*from\s*"grammar-of-graphics"/g)]
    .map((match) => match[1])
    .filter((braces) => braces.split(",").filter((name) => name.trim()).length > WORDS.length / 2);
}

test("the book's import of every gog word names each export once, and nothing else",
  { skip: !fs.existsSync(BOOK) && "the book is not beside the package" }, () => {
    const found = [];
    for (const file of chapters(BOOK)) {
      const where = nodePath.relative(BOOK, file);
      for (const braces of fullImports(fs.readFileSync(file, "utf8"))) {
        found.push(where);
        // tslab, the notebook's kernel, loses the name after a comment inside
        // the braces (measured with tslab 1.0.22: `data` stopped being a
        // function), so the groups are set apart by blank lines instead.
        assert.ok(!/\/\/|\/\*/.test(braces), `${where}: a comment inside the import's braces`);
        const names = braces.split(",").map((name) => name.trim()).filter(Boolean);
        assert.deepEqual(
          {
            missing: WORDS.filter((word) => !names.includes(word)),
            not_exported: names.filter((name) => !WORDS.includes(name)),
            twice: names.filter((name, i) => names.indexOf(name) !== i),
          },
          { missing: [], not_exported: [], twice: [] },
          `${where}: the import of every gog word does not match the package's exports`,
        );
      }
    }
    assert.ok(found.includes("getting-started.qmd"),
      `getting-started.qmd has no import of every gog word (found in: ${found.join(", ") || "none"})`);
  });
