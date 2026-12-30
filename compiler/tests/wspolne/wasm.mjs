// node wasm.mjs KATALOG [ARGUMENTY]: uruchamia KATALOG/.sowa/app.wasm przez .sowa/sowa.js jak zwykły program.
import { readFileSync, writeSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [dir, ...args] = process.argv.slice(2);
const { run } = await import(pathToFileURL(resolve(dir, ".sowa/sowa.js")));
const app = await WebAssembly.compile(readFileSync(resolve(dir, ".sowa/app.wasm")));
const send = (fd, bytes) => {
  for (let i = 0; i < bytes.length; ) i += writeSync(fd, bytes, i);
};
const { code, errors } = await run(app, { input: readFileSync(0), args, env: process.env, write: (b) => send(1, b) });
send(2, new TextEncoder().encode(errors));
process.exitCode = code;
