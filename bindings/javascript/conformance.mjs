// A közös tesztkészlet lefuttatása a WebAssembly-változaton. Használat: node conformance.mjs <pkg mappa>
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { runCases } from "./cases.mjs";

const pkg = resolve(process.argv[2]);
const core = await import(pathToFileURL(`${pkg}/everyname.js`));
core.initSync({ module: readFileSync(`${pkg}/everyname_bg.wasm`) });
const load = (f) => JSON.parse(readFileSync(new URL(`../../testdata/${f}.json`, import.meta.url)));

const results = runCases(core, { names: load("names"), keys: load("keys"), invalid: load("invalid"), hostile: load("hostile") });
const failed = results.filter((r) => r.problems.length);
for (const r of failed) console.error(`${r.group}/${r.id}: ${r.problems.join("; ")}`);
console.log(`JavaScript: ${results.length} eset, ${failed.length} hiba`);
process.exitCode = failed.length ? 1 : 0;
