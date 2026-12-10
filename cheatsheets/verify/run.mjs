// Runs one edition's code in JavaScript: draws each card, evaluates each other piece.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [root, work, jobsFile] = process.argv.slice(2);
const gog = await import(pathToFileURL(join(root, "js-pkg", "gog", "src", "index.js")));

const scope = { ...gog };
for (const file of readdirSync(work)) {
  if (!file.endsWith(".json") || ["python.json", "julia.json", "javascript.json"].includes(file)) continue;
  scope[file.slice(0, -5)] = JSON.parse(readFileSync(join(work, file), "utf8"));
}
const names = Object.keys(scope).filter((name) => /^[A-Za-z_$][\w$]*$/.test(name));
const run = (code) => new Function(...names, `return (${code});`)(...names.map((n) => scope[n]));

const out = join(work, "javascript");
for (const job of JSON.parse(readFileSync(jobsFile, "utf8"))) {
  let said = null;
  for (const attempt of job.tries) {
    try {
      if (job.draw) writeFileSync(join(out, job.id + ".svg"), gog.render_svg(run(attempt)));
      else { run(`[${attempt}]`); writeFileSync(join(out, job.id + ".ok"), ""); }
      said = null;
      break;
    } catch (error) {
      said = `${error.name}: ${error.message}`;
    }
  }
  if (said) writeFileSync(join(out, job.id + ".err"), said);
}
