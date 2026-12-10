// The session reader against a stand-in for Positron's API, answering as R's
// and Python's kernels answered when measured in Positron 2026.11: R keys a
// variable by its name, Python by a JSON object, and Python refuses a key it
// does not hold where R answers with nothing.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { createSessionColumns } = require("../src/session.js");

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function session(id, languageId, mode = "console") {
  return { metadata: { sessionId: id, sessionMode: mode }, runtimeMetadata: { languageId } };
}

// A kernel holding `tables` ({ name: [[column, type], ...] }), keyed the way
// `language` keys its variables, answering after `delay()` milliseconds.
function kernel(language, tables, delay = () => 0) {
  const key = (name) => (language === "r" ? name : JSON.stringify({ type: "str", data: name }));
  return async (keys) => {
    await wait(delay());
    if (!keys) {
      return [Object.keys(tables).map((name) => ({
        access_key: key(name), display_name: name, has_children: true, kind: "table",
      }))];
    }
    const name = Object.keys(tables).find((n) => key(n) === keys[0][0]);
    if (!name) {
      if (language === "r") return [[]];
      throw new Error("no such variable");
    }
    return [tables[name].map(([column, type], i) => ({
      access_key: language === "r" ? String(i) : JSON.stringify({ type: "int", data: i }),
      display_name: column, display_type: type, has_children: true, kind: "collection",
    }))];
  };
}

function api({ sessions, front = null, notebooks = {}, variables }) {
  return {
    runtime: {
      getActiveSessions: async () => sessions,
      getForegroundSession: async () => front,
      getNotebookSession: async (uri) => notebooks[uri] || undefined,
      getSessionVariables: async (id, keys) => variables[id](keys),
    },
  };
}

test("R and Python: a table's columns and their types", async () => {
  const columnsOf = createSessionColumns(api({
    sessions: [session("r-1", "r"), session("py-1", "python")],
    variables: {
      "r-1": kernel("r", { gm: [["country", "str [142]"], ["gdp", "dbl [142]"]] }),
      "py-1": kernel("python", { gm: [["country", "str [142]"], ["gdp", "float64 [142]"]] }),
    },
  }));
  assert.deepEqual(await columnsOf({ language: "r", name: "gm" }),
    [{ name: "country", type: "str [142]" }, { name: "gdp", type: "dbl [142]" }]);
  assert.deepEqual((await columnsOf({ language: "python", name: "gm" })).map((c) => c.type), ["str [142]", "float64 [142]"]);
  assert.equal(await columnsOf({ language: "r", name: "missing" }), null);
  assert.equal(await columnsOf({ language: "python", name: "missing" }), null);
  assert.equal(await columnsOf({ language: "julia", name: "gm" }), null, "no Julia session");
});

test("a variable that is not a table has no columns", async () => {
  const columnsOf = createSessionColumns({
    runtime: {
      getActiveSessions: async () => [session("r-1", "r")],
      getForegroundSession: async () => null,
      getSessionVariables: async () => [[{ access_key: "n", display_name: "n", has_children: false, kind: "number" }]],
    },
  });
  assert.equal(await columnsOf({ language: "r", name: "n" }), null);
});

test("the session in front is asked first, then a console session", async () => {
  const asked = [];
  const answer = (id) => async (keys) => { asked.push(id); return kernel("r", { gm: [["a", "dbl"]] })(keys); };
  const sessions = [session("r-1", "r"), session("r-2", "r")];
  const columnsOf = createSessionColumns(api({
    sessions, front: sessions[1], variables: { "r-1": answer("r-1"), "r-2": answer("r-2") },
  }));
  await columnsOf({ language: "r", name: "gm" });
  assert.deepEqual([...new Set(asked)], ["r-2"]);
});

test("a notebook reads its own session and no other", async () => {
  const columnsOf = createSessionColumns(api({
    sessions: [session("r-console", "r")],
    notebooks: { "nb-1": session("r-nb", "r", "notebook") },
    variables: {
      "r-console": kernel("r", { gm: [["console", "dbl"]] }),
      "r-nb": kernel("r", { gm: [["notebook", "dbl"]] }),
    },
  }));
  assert.deepEqual((await columnsOf({ language: "r", name: "gm", notebookUri: "nb-1" })).map((c) => c.name), ["notebook"]);
  assert.equal(await columnsOf({ language: "r", name: "gm", notebookUri: "nb-2" }), null);
});

test("a busy session: the last answer now, the session's own once it is idle", async () => {
  let delay = 0;
  const tables = { gm: [["gdp", "dbl"]] };
  const columnsOf = createSessionColumns(api({
    sessions: [session("r-1", "r")],
    variables: { "r-1": kernel("r", tables, () => delay) },
  }), { timeout: 40 });

  assert.deepEqual((await columnsOf({ language: "r", name: "gm" })).map((c) => c.name), ["gdp"]);
  tables.gm = [["gdp", "dbl"], ["life", "dbl"]];
  delay = 150;
  const started = Date.now();
  assert.deepEqual((await columnsOf({ language: "r", name: "gm" })).map((c) => c.name), ["gdp"]);
  assert.ok(Date.now() - started < 140, "it did not wait for the session");
  await wait(400);
  delay = 0;
  assert.deepEqual((await columnsOf({ language: "r", name: "gm" })).map((c) => c.name), ["gdp", "life"]);

  delay = 150;
  assert.equal(await columnsOf({ language: "r", name: "other" }), null, "nothing to fall back on");
});
