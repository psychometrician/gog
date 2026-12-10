// extension.js — paint gog's words in VS Code and Positron, and complete what
// a gog sentence names.
//
// The coloring is a decoration laid over whatever the language's own
// highlighter and language server already show, so R, Python, Julia and
// JavaScript keep their grammar, their errors and their hover help. Which words
// to paint, and in which ink, is decided in src/scan.js; this file only keeps
// the paint in step with the editors on screen.
//
// The completion adds to the language server's list what only gog can know:
// the columns of the table a sentence names, and what `style()` takes. What a
// position wants is decided in src/complete.js; this file finds the columns,
// from a Positron session (src/session.js), the book's tables, or the first
// line of a file the script reads.

"use strict";

const fs = require("fs");
const os = require("os");
const path = require("path");
const vscode = require("vscode");
const { analyze, notebookContext, languageOf, bookAt, hoverText, LANGUAGES } = require("./src/scan");
const {
  contextAt, columnItems, settingItems, valueItems, bookTableItems, bookColumns, fileColumns,
} = require("./src/complete");
const { createSessionColumns } = require("./src/session");

const INKS = ["table", "mark", "channel", "transform", "refine", "operator"];

let decorations = {};
const pending = new Map();
// The words painted in each document at its last paint, for the hover. A
// document is keyed by itself, so a closed one is not kept alive by this.
const painted = new WeakMap();

function config() {
  const c = vscode.workspace.getConfiguration("gog.highlight");
  return {
    enabled: c.get("enabled", true),
    bold: c.get("bold", true),
    maxFileSize: c.get("maxFileSize", 1000000),
    hover: vscode.workspace.getConfiguration("gog.hover").get("enabled", true),
    completion: vscode.workspace.getConfiguration("gog.completion").get("enabled", true),
  };
}

// One decoration type per ink. The colors are theme colors (`gog.mark` and so
// on), so a light or dark theme picks its own default and a user can override
// any of them in `workbench.colorCustomizations`.
function makeDecorations() {
  for (const d of Object.values(decorations)) d.dispose();
  const { bold } = config();
  decorations = {};
  for (const ink of INKS) {
    decorations[ink] = vscode.window.createTextEditorDecorationType({
      color: new vscode.ThemeColor(`gog.${ink}`),
      fontWeight: bold ? "600" : undefined,
      rangeBehavior: vscode.DecorationRangeBehavior.ClosedClosed,
    });
  }
}

// A notebook cell is its own document, but a plot assigned in one cell is
// joined in another, so the cells of a notebook share what they know.
function notebookOf(document) {
  if (document.uri.scheme !== "vscode-notebook-cell") return null;
  return vscode.workspace.notebookDocuments.find((nb) =>
    nb.getCells().some((cell) => cell.document === document)) || null;
}

// What a notebook's cells share (the plots assigned in them, and the words its
// JavaScript cells import), read from every code cell. A repaint builds this
// once per notebook and hands it to each visible cell. Built once per cell, the
// cost grows with the cells on screen times the cells in the notebook, and it
// is paid on the extension host every extension shares.
function contextOf(notebook) {
  const cells = notebook.getCells()
    .filter((cell) => cell.kind === vscode.NotebookCellKind.Code)
    .map((cell) => ({ text: cell.document.getText(), languageId: cell.document.languageId }));
  return notebookContext(cells);
}

function clear(editor) {
  for (const d of Object.values(decorations)) editor.setDecorations(d, []);
}

// `shared` is the notebook's context for a cell, or nothing for a document of
// its own.
function paint(editor, shared) {
  const document = editor.document;
  const { enabled, maxFileSize } = config();
  if (!enabled || !languageOf(document.languageId)) return clear(editor);
  const text = document.getText();
  if (text.length > maxFileSize) return clear(editor);

  const { hits } = analyze(text, document.languageId, shared || {});
  painted.set(document, { version: document.version, hits });

  const ranges = Object.fromEntries(INKS.map((ink) => [ink, []]));
  for (const hit of hits) {
    ranges[hit.ink].push(new vscode.Range(document.positionAt(hit.from), document.positionAt(hit.to)));
  }
  for (const ink of INKS) editor.setDecorations(decorations[ink], ranges[ink]);
}

// Paint the given editors, building each notebook's context once.
function paintEditors(editors) {
  const contexts = new Map();
  for (const editor of editors) {
    const notebook = notebookOf(editor.document);
    if (notebook && !contexts.has(notebook)) contexts.set(notebook, contextOf(notebook));
    paint(editor, notebook ? contexts.get(notebook) : null);
  }
}

function paintAll() {
  paintEditors(vscode.window.visibleTextEditors);
}

// Typing repaints after a short pause rather than on every keystroke. A change
// in one notebook cell repaints every visible cell, since a plot named there may
// be joined in another.
function schedule(document) {
  const notebook = notebookOf(document);
  if (notebook) return scheduleNotebook(notebook);
  const key = document.uri.toString();
  clearTimeout(pending.get(key));
  pending.set(key, setTimeout(() => {
    pending.delete(key);
    paintEditors(vscode.window.visibleTextEditors.filter((e) => e.document === document));
  }, 150));
}

function scheduleNotebook(notebook) {
  const key = notebook.uri.toString();
  clearTimeout(pending.get(key));
  pending.set(key, setTimeout(() => {
    pending.delete(key);
    paintEditors(vscode.window.visibleTextEditors.filter((e) => notebookOf(e.document) === notebook));
  }, 150));
}

// The hover adds a link to the place in the book that teaches the word, beside
// the language's own help for it. It reads the words painted at the last paint
// and reads the document again only when it has changed since, or when the
// coloring is off and nothing was painted.
function hits(document) {
  const seen = painted.get(document);
  if (seen && seen.version === document.version) return seen.hits;
  const notebook = notebookOf(document);
  const { hits } = analyze(document.getText(), document.languageId,
    notebook ? contextOf(notebook) : {});
  painted.set(document, { version: document.version, hits });
  return hits;
}

function hover(document, position) {
  const { hover: on, maxFileSize } = config();
  if (!on || !languageOf(document.languageId)) return null;
  if (document.getText().length > maxFileSize) return null;
  const entry = bookAt(hits(document), document.offsetAt(position));
  if (!entry) return null;
  const range = new vscode.Range(document.positionAt(entry.from), document.positionAt(entry.to));
  return new vscode.Hover(new vscode.MarkdownString(hoverText(entry)), range);
}

// ---------------------------------------------------------------------------
// Completion
// ---------------------------------------------------------------------------

// Positron's API, which reads a running session's tables; absent in VS Code.
let sessionColumns = null;

// The code cells of a notebook, with the place of one cell among them.
function cellsOf(notebook, document) {
  const cells = notebook.getCells().filter((cell) => cell.kind === vscode.NotebookCellKind.Code);
  return {
    cells: cells.map((cell) => ({ text: cell.document.getText(), languageId: cell.document.languageId })),
    cellIndex: cells.findIndex((cell) => cell.document === document),
  };
}

// The columns on the first line of a file a script reads, found beside the
// document or in a workspace folder. Only the first 64 KB are read.
function readFileColumns(file, document, notebook) {
  const base = notebook ? notebook.uri : document.uri;
  const named = file.replace(/^~(?=\/)/, os.homedir());
  const dirs = [];
  if (base.scheme === "file") dirs.push(path.dirname(base.fsPath));
  for (const folder of vscode.workspace.workspaceFolders || []) {
    if (folder.uri.scheme === "file") dirs.push(folder.uri.fsPath);
  }
  const candidates = path.isAbsolute(named) ? [named] : dirs.map((dir) => path.join(dir, named));
  for (const candidate of candidates) {
    let fd;
    try {
      fd = fs.openSync(candidate, "r");
      const buffer = Buffer.alloc(65536);
      const n = fs.readSync(fd, buffer, 0, buffer.length, 0);
      return fileColumns(buffer.toString("utf8", 0, n));
    } catch {
      // Not there; try the next place.
    } finally {
      if (fd !== undefined) fs.closeSync(fd);
    }
  }
  return null;
}

// The columns for a column context, and where they came from: the session's
// table by that name first, then the book's table or the file the script
// shows it was read from.
async function columnsFor(context, document, notebook) {
  const { table, source } = context;
  if (!table) return null;
  if (table.name && sessionColumns && context.lang !== "js") {
    const columns = await sessionColumns({
      language: context.lang, name: table.name, notebookUri: notebook ? notebook.uri : undefined,
    });
    if (columns && columns.length) return { columns, origin: `${table.name} in the session` };
  }
  if (source && source.book) {
    const columns = bookColumns(source.book);
    if (columns) return { columns, origin: `gog_table("${source.book}")` };
  }
  if (source && source.file) {
    const columns = readFileColumns(source.file, document, notebook);
    if (columns && columns.length) return { columns, origin: source.file };
  }
  return null;
}

const ITEM_KIND = {
  column: vscode.CompletionItemKind.Field,
  setting: vscode.CompletionItemKind.Property,
  value: vscode.CompletionItemKind.EnumMember,
  book_table: vscode.CompletionItemKind.Struct,
};

async function complete(document, position) {
  const { completion, maxFileSize } = config();
  if (!completion || !languageOf(document.languageId)) return undefined;
  const text = document.getText();
  if (text.length > maxFileSize) return undefined;
  const notebook = notebookOf(document);
  const shared = notebook ? { ...contextOf(notebook), ...cellsOf(notebook, document) } : {};
  const context = contextAt(text, document.languageId, document.offsetAt(position), shared);
  if (!context) return undefined;

  let items = [];
  if (context.kind === "column") {
    const found = await columnsFor(context, document, notebook);
    if (found) items = columnItems(context, found.columns, found.origin);
  } else if (context.kind === "setting") {
    items = settingItems(context);
  } else if (context.kind === "value") {
    items = valueItems(context);
  } else if (context.kind === "book_table") {
    items = bookTableItems(context);
  }
  return items.map((item, i) => {
    const out = new vscode.CompletionItem(item.label, ITEM_KIND[context.kind]);
    out.insertText = item.insert.includes("$1") ? new vscode.SnippetString(item.insert) : item.insert;
    out.range = new vscode.Range(document.positionAt(item.from), document.positionAt(item.to));
    if (item.filter) out.filterText = item.filter;
    out.detail = item.detail;
    if (item.documentation) out.documentation = new vscode.MarkdownString(item.documentation);
    // Before the language server's own items, in the order found (a table's
    // columns as the table holds them).
    out.sortText = " " + String(i).padStart(4, "0");
    // A setting that takes one of a few words opens their list once its
    // quotes are written.
    if (item.values) out.command = { command: "editor.action.triggerSuggest", title: "" };
    return out;
  });
}

// The toggle writes where the setting is already set, most specific first, so
// a value in the workspace or the folder does not hide the change.
async function toggle() {
  const editor = vscode.window.activeTextEditor;
  const c = vscode.workspace.getConfiguration("gog.highlight", editor ? editor.document.uri : undefined);
  const seen = c.inspect("enabled") || {};
  const target = seen.workspaceFolderValue !== undefined ? vscode.ConfigurationTarget.WorkspaceFolder
    : seen.workspaceValue !== undefined ? vscode.ConfigurationTarget.Workspace
    : vscode.ConfigurationTarget.Global;
  await c.update("enabled", !c.get("enabled", true), target);
}

function activate(context) {
  makeDecorations();
  try {
    const positron = typeof globalThis.acquirePositronApi === "function" ? globalThis.acquirePositronApi() : null;
    if (positron && positron.runtime && positron.runtime.getSessionVariables) {
      sessionColumns = createSessionColumns(positron);
    }
  } catch {
    sessionColumns = null;
  }
  context.subscriptions.push(
    vscode.window.onDidChangeVisibleTextEditors(paintAll),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.contentChanges.length) schedule(e.document);
    }),
    vscode.workspace.onDidOpenTextDocument(() => paintAll()),
    // A cell added, removed or moved changes what the other cells know.
    vscode.workspace.onDidChangeNotebookDocument((e) => {
      if (e.contentChanges.length) scheduleNotebook(e.notebook);
    }),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration("gog.highlight")) return;
      makeDecorations();
      paintAll();
    }),
    vscode.commands.registerCommand("gog.toggleHighlighting", toggle),
    vscode.languages.registerHoverProvider(LANGUAGES.map((language) => ({ language })), { provideHover: hover }),
    vscode.languages.registerCompletionItemProvider(LANGUAGES.map((language) => ({ language })),
      { provideCompletionItems: complete }, ".", ":", "(", ",", "\"", "'"),
    { dispose: () => { for (const d of Object.values(decorations)) d.dispose(); } },
  );
  paintAll();
}

function deactivate() {
  for (const t of pending.values()) clearTimeout(t);
  pending.clear();
}

module.exports = { activate, deactivate };
