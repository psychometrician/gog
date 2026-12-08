// Jupyter, for JavaScript: the notebook kernel gog's `show()` draws into.
//
//     npx grammar-of-graphics jupyter
//
// R, Python and Julia reach a notebook through a kernel their own community
// registers (IRkernel, ipykernel, IJulia). JavaScript's is tslab, and its own
// `tslab install` writes a kernel that starts the command `tslab`, which fails
// in two common setups (ruled 2026-12-08, to spare a newcomer both):
//
//   * on Windows, `tslab` is `tslab.cmd`, a batch file, and VS Code starts a
//     kernel without a shell, so the notebook stops with `spawn EINVAL`;
//   * `tslab` is a command only when tslab is installed globally, and a global
//     install on a Mac with Node.js from nodejs.org needs `sudo`.
//
// So this writes the kernel itself: `node` and the full path of the tslab
// installed in the reader's folder. Nothing global is installed and no batch
// file is started. It replaces the kernel `tslab install` names `jslab`, so
// the list of kernels shows one JavaScript, not two.
//
// It needs neither Python nor the `jupyter` command, which is often not on
// Windows' PATH: the folder Jupyter reads kernels from is fixed by Jupyter's
// own rule, written out in `jupyterDataDir()`.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

// The name tslab gives its JavaScript kernel, kept so this replaces that one.
export const KERNEL_NAME = "jslab";

// The folder Jupyter keeps a user's kernels under, by `jupyter_data_dir()` in
// jupyter_core 5: `JUPYTER_DATA_DIR` when set; the platformdirs folder when
// `JUPYTER_PLATFORM_DIRS` asks for it; otherwise one fixed folder per system.
export function jupyterDataDir(env = process.env, platform = process.platform, home = os.homedir()) {
  if (env.JUPYTER_DATA_DIR) return env.JUPYTER_DATA_DIR;
  const platformDirs = ["1", "true", "yes", "on"].includes(String(env.JUPYTER_PLATFORM_DIRS ?? "").toLowerCase());
  const xdg = () => path.join(env.XDG_DATA_HOME || path.join(home, ".local", "share"), "jupyter");
  if (platform === "darwin") {
    return platformDirs
      ? path.join(home, "Library", "Application Support", "jupyter")
      : path.join(home, "Library", "Jupyter");
  }
  if (platform === "win32") {
    if (platformDirs && env.LOCALAPPDATA) return path.win32.join(env.LOCALAPPDATA, "jupyter");
    if (env.APPDATA) return path.win32.join(env.APPDATA, "jupyter");
    return path.win32.join(home, ".jupyter", "data");
  }
  return xdg();
}

// The tslab installed where the command is run, or beside this package. Its
// start script is read from its own `package.json`, so a tslab that moves the
// script is still found.
export function findTslab(folder = process.cwd()) {
  const places = [path.join(folder, "package.json"), fileURLToPath(import.meta.url)];
  for (const from of places) {
    let manifest;
    try {
      manifest = createRequire(from).resolve("tslab/package.json");
    } catch {
      continue;
    }
    const bin = JSON.parse(fs.readFileSync(manifest, "utf8")).bin;
    const script = typeof bin === "string" ? bin : bin?.tslab;
    if (script) return path.join(path.dirname(manifest), script);
  }
  return null;
}

// `node` as the reader's PATH names it, so the kernel keeps working when Node.js
// is upgraded: Homebrew's `node` is a link that moves to each new version, while
// the path the running process reports is the version it was started from.
export function findNode(env = process.env, platform = process.platform) {
  const exe = platform === "win32" ? "node.exe" : "node";
  const dirs = (env.PATH || env.Path || "").split(platform === "win32" ? ";" : ":").filter(Boolean);
  for (const dir of dirs) {
    const candidate = path.join(dir, exe);
    try {
      if (fs.statSync(candidate).isFile()) return candidate;
    } catch {
      // not in this folder
    }
  }
  return process.execPath;
}

// The kernel's description, as Jupyter reads it: tslab started by `node`, in
// JavaScript mode, with the connection file Jupyter names in place of
// `{connection_file}`.
export function kernelSpec(node, tslab) {
  return {
    argv: [node, tslab, "kernel", "--config-path", "{connection_file}", "--js"],
    display_name: "JavaScript",
    language: "javascript",
  };
}

// Write the kernel, and return where it went. `null` when there is no tslab to
// start, which the command reports with what to install.
export function registerKernel({ folder = process.cwd(), env = process.env } = {}) {
  const tslab = findTslab(folder);
  if (!tslab) return null;
  const dir = path.join(jupyterDataDir(env), "kernels", KERNEL_NAME);
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, "kernel.json");
  const replaced = fs.existsSync(file);
  const spec = kernelSpec(findNode(env), tslab);
  fs.writeFileSync(file, JSON.stringify(spec, null, 2) + "\n", "utf8");
  return { file, tslab, node: spec.argv[0], replaced };
}

const USAGE = `Usage: npx grammar-of-graphics jupyter

  jupyter   Make the JavaScript kernel for Jupyter notebooks, so that
            show(plot) draws each plot under its cell. Run it in the folder
            where you ran \`npm install tslab grammar-of-graphics\`.
`;

// The command line. Returns the exit status, so a test can run it in-process.
export function main(args = process.argv.slice(2), out = console.log, err = console.error) {
  const [command] = args;
  if (command === undefined || command === "help" || command === "--help" || command === "-h") {
    out(USAGE);
    return 0;
  }
  if (command !== "jupyter" || args.length > 1) {
    err(`gog: \`${args.join(" ")}\` is not a command here.\n\n${USAGE}`);
    return 1;
  }
  const made = registerKernel();
  if (!made) {
    err(
      "gog: there is no tslab in this folder, so there is no kernel to make. " +
        "Install it here first, `npm install tslab grammar-of-graphics`, then run " +
        "`npx grammar-of-graphics jupyter` again in the same folder."
    );
    return 1;
  }
  out(
    `${made.replaced ? "Replaced" : "Made"} the JavaScript kernel: ${made.file}\n` +
      `It starts ${made.tslab}\nwith ${made.node}.\n\n` +
      "In a notebook, choose the kernel named JavaScript. If VS Code was open, " +
      "restart it first, so that it reads the new kernel."
  );
  return 0;
}
