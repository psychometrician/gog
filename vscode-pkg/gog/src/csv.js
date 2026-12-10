// csv.js — the column names on the first line of a delimited file.
//
// Two readers use it: scripts/vocabulary.mjs, for the header of each table the
// book serves through `gog_table()`, and the completion, for a file a script
// reads by a path written in it. Only the first line is read, so the file can
// be of any length.

"use strict";

// The delimiter the line uses: the one of comma, tab and semicolon that occurs
// most often outside quotes. `read.csv2()` and `read_csv2()` write semicolons.
function delimiterOf(line) {
  const counts = { ",": 0, "\t": 0, ";": 0 };
  let quoted = false;
  for (const c of line) {
    if (c === '"') quoted = !quoted;
    else if (!quoted && c in counts) counts[c]++;
  }
  let best = ",";
  for (const d of ["\t", ";"]) if (counts[d] > counts[best]) best = d;
  return best;
}

/**
 * The fields of a header line, unquoted, with `""` read as one quote.
 *
 * @param {string} text  the file's beginning; only its first line is read
 * @returns {string[]}
 */
function headerOf(text) {
  const line = text.replace(/^﻿/, "").split(/\r?\n/, 1)[0];
  if (!line.trim()) return [];
  const delimiter = delimiterOf(line);
  const fields = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quoted) {
      if (c === '"' && line[i + 1] === '"') { field += '"'; i++; }
      else if (c === '"') quoted = false;
      else field += c;
    } else if (c === '"') {
      quoted = true;
    } else if (c === delimiter) {
      fields.push(field.trim());
      field = "";
    } else {
      field += c;
    }
  }
  fields.push(field.trim());
  return fields.filter((f) => f !== "");
}

module.exports = { headerOf };
