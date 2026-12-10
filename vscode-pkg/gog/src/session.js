// session.js — the columns of a table held by a running session, in Positron.
//
// Positron gives an extension what its Variables pane shows: a session's
// variables, and the children of one, which for a table are its columns with
// their types. Reading them runs nothing in the session. Measured on Positron
// 2026.11 with R 4.6 and Python 3.14 (pandas): a table is listed with
// `kind: "table"`, its children are its columns (`dbl [142]`, `str [142]`,
// `float64 [142]`), and each call takes a few milliseconds. Two things differ
// between the kernels: a variable's access key is its name in R and a JSON
// object in Python, so the key is always read from the listing; and a name the
// session does not hold gives an empty list in R and an error in Python.
//
// A busy session answers only once it is idle: while R ran a four-second
// call, the request waited three and a half seconds. A list of completions
// cannot wait that long, so each request has a short limit. Past it, the last
// answer for that table is used, and the request goes on in the background to
// replace it, so the next list has the session's columns again.
//
// Outside Positron there is no such API, and the extension never starts a
// session or runs code to find a table's columns.

"use strict";

const LATE = Symbol("late");

/**
 * @param {object} api  Positron's API, from `acquirePositronApi()`
 * @param {object} [options]
 * @param {number} [options.timeout]  milliseconds to wait for the session
 * @returns {(request: {language: string, name: string, notebookUri?: object}) =>
 *   Promise<{name: string, type: string}[] | null>}
 */
function createSessionColumns(api, { timeout = 400 } = {}) {
  const runtime = api.runtime;
  const cache = new Map();

  // A notebook's own session, when the request comes from a notebook. Otherwise
  // the console session in the language, the one in front first.
  async function sessionFor(language, notebookUri) {
    if (notebookUri) {
      const own = runtime.getNotebookSession ? await runtime.getNotebookSession(notebookUri) : null;
      return own && own.runtimeMetadata.languageId === language ? own : null;
    }
    const front = await runtime.getForegroundSession();
    if (front && front.runtimeMetadata.languageId === language) return front;
    const all = await runtime.getActiveSessions();
    const same = all.filter((s) => s.runtimeMetadata.languageId === language);
    return same.find((s) => s.metadata.sessionMode === "console") || same[0] || null;
  }

  async function columnsIn(session, name) {
    const id = session.metadata.sessionId;
    const variables = (await runtime.getSessionVariables(id)).flat();
    const table = variables.find((v) => v.display_name === name);
    if (!table || !table.has_children || !["table", "map"].includes(table.kind)) return null;
    const children = (await runtime.getSessionVariables(id, [[table.access_key]])).flat();
    return children.map((c) => ({ name: c.display_name, type: c.display_type }));
  }

  return async function columnsOf({ language, name, notebookUri }) {
    let key = null;
    const work = (async () => {
      const session = await sessionFor(language, notebookUri);
      if (!session) return null;
      key = `${session.metadata.sessionId}\u0000${name}`;
      const columns = await columnsIn(session, name);
      cache.set(key, columns);
      return columns;
    })();
    let timer;
    const late = new Promise((resolve) => { timer = setTimeout(() => resolve(LATE), timeout); });
    try {
      const got = await Promise.race([work, late]);
      if (got === LATE) {
        work.catch(() => {});
        return key && cache.has(key) ? cache.get(key) : null;
      }
      return got;
    } catch {
      return null;
    } finally {
      clearTimeout(timer);
    }
  };
}

module.exports = { createSessionColumns };
