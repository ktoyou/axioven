// Execute one Axioven WASI Preview 1 command without ambient directory grants.
import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

if (process.argv.length !== 3) {
  console.error("Usage: node tools/run-wasm.mjs FILE.wasm");
  process.exit(2);
}
const wasi = new WASI({ version: "preview1", args: ["app"], returnOnExit: true });
const bytes = readFileSync(process.argv[2]);
const { instance } = await WebAssembly.instantiate(bytes, wasi.getImportObject());
process.exitCode = wasi.start(instance);
