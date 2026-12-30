// node wasm.mjs KATALOG [ARGUMENTY]: uruchamia KATALOG/.sowa/app.wasm przez .sowa/sowa.js jak zwykły program.
// Program z `Files` dostaje kopię plików z KATALOG.
import { readdirSync, readFileSync, writeSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Files } from "./pliki.mjs";

const [dir, ...args] = process.argv.slice(2);
const { run } = await import(pathToFileURL(resolve(dir, ".sowa/sowa.js")));
const app = await WebAssembly.compile(readFileSync(resolve(dir, ".sowa/app.wasm")));
const files = new Files();
for (const e of readdirSync(dir, { recursive: true, withFileTypes: true })) {
  const path = join(e.parentPath, e.name);
  if (e.isFile() && !path.includes(".sowa/")) files.set(path.slice(join(dir, "/").length), readFileSync(path, "latin1"));
}
const send = (fd, bytes) => {
  for (let i = 0; i < bytes.length; ) i += writeSync(fd, bytes, i);
};
const { code, errors } = await run(app, { input: readFileSync(0), args, env: process.env, files, write: (b) => send(1, b) });
send(2, new TextEncoder().encode(errors));
process.exitCode = code;
