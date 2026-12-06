// extension.js — paint gog's words in VS Code and Positron.
//
// The coloring is a decoration laid over whatever the language's own
// highlighter and language server already show, so R, Python, Julia and
// JavaScript keep their grammar, their errors and their hover help. Which words
// to paint, and in which ink, is decided in src/scan.js; this file only keeps
// the paint in step with the editors on screen.

"use strict";

const vscode = require("vscode");
const { analyze, notebookContext, languageOf } = require("./src/scan");

const INKS = ["table", "mark", "channel", "transform", "refine", "operator"];

let decorations = {};
const pending = new Map();

function config() {
  const c = vscode.workspace.getConfiguration("gog.highlight");
  return {
    enabled: c.get("enabled", true),
    bold: c.get("bold", true),
    maxFileSize: c.get("maxFileSize", 1000000),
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
    { dispose: () => { for (const d of Object.values(decorations)) d.dispose(); } },
  );
  paintAll();
}

function deactivate() {
  for (const t of pending.values()) clearTimeout(t);
  pending.clear();
}

module.exports = { activate, deactivate };
