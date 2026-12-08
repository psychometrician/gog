#!/usr/bin/env node
// `npx grammar-of-graphics jupyter`: the command this package installs. The
// work is in `src/jupyter.js`, where the tests can reach it.
import { main } from "../src/jupyter.js";

process.exitCode = main();
