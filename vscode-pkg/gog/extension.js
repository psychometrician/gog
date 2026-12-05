// extension.js — paint gog's words in VS Code and Positron.
//
// The coloring is a decoration laid over whatever the language's own
// highlighter and language server already show, so R, Python, Julia and
// JavaScript keep their grammar, their errors and their hover help. Which words
// to paint, and in which ink, is decided in src/scan.js; this file only keeps
// the paint in step with the editors on screen.

"use strict";

const vscode = require("vscode");
const { analyze, languageOf } = require("./src/scan");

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

function plotsInNotebook(notebook) {
  let plots = new Set();
  if (!notebook) return plots;
  for (let pass = 0; pass < 2; pass++) {
    for (const cell of notebook.getCells()) {
      if (cell.kind !== vscode.NotebookCellKind.Code) continue;
      plots = analyze(cell.document.getText(), cell.document.languageId, { plots }).plots;
    }
  }
  return plots;
}

function clear(editor) {
  for (const d of Object.values(decorations)) editor.setDecorations(d, []);
}

function paint(editor) {
  const document = editor.document;
  const { enabled, maxFileSize } = config();
  if (!enabled || !languageOf(document.languageId)) return clear(editor);
  const text = document.getText();
  if (text.length > maxFileSize) return clear(editor);

  const plots = plotsInNotebook(notebookOf(document));
  const { hits } = analyze(text, document.languageId, { plots });

  const ranges = Object.fromEntries(INKS.map((ink) => [ink, []]));
  for (const hit of hits) {
    ranges[hit.ink].push(new vscode.Range(document.positionAt(hit.from), document.positionAt(hit.to)));
  }
  for (const ink of INKS) editor.setDecorations(decorations[ink], ranges[ink]);
}

function paintAll() {
  for (const editor of vscode.window.visibleTextEditors) paint(editor);
}

// Typing repaints after a short pause rather than on every keystroke. A change
// in one notebook cell repaints every visible cell, since a plot named there may
// be joined in another.
function schedule(document) {
  const notebook = notebookOf(document);
  const key = notebook ? notebook.uri.toString() : document.uri.toString();
  clearTimeout(pending.get(key));
  pending.set(key, setTimeout(() => {
    pending.delete(key);
    for (const editor of vscode.window.visibleTextEditors) {
      const same = notebook ? notebookOf(editor.document) === notebook : editor.document === document;
      if (same) paint(editor);
    }
  }, 150));
}

function activate(context) {
  makeDecorations();
  context.subscriptions.push(
    vscode.window.onDidChangeVisibleTextEditors(paintAll),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.contentChanges.length) schedule(e.document);
    }),
    vscode.workspace.onDidOpenTextDocument(() => paintAll()),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration("gog.highlight")) return;
      makeDecorations();
      paintAll();
    }),
    vscode.commands.registerCommand("gog.toggleHighlighting", async () => {
      const c = vscode.workspace.getConfiguration("gog.highlight");
      await c.update("enabled", !c.get("enabled", true), vscode.ConfigurationTarget.Global);
    }),
    { dispose: () => { for (const d of Object.values(decorations)) d.dispose(); } },
  );
  paintAll();
}

function deactivate() {
  for (const t of pending.values()) clearTimeout(t);
  pending.clear();
}

module.exports = { activate, deactivate };
