// node funkcje.mjs PLIK WYRAŻENIE...: liczy wyrażenia, w których `app` to app.wasm z load z sowa.js obok albo moduł app.js.
// Każdy wynik to jedna linia: JSON albo komunikat wyjątku i, po złym argumencie, nazwa parametru.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [file, ...all] = process.argv.slice(2);
const wasm = file.endsWith(".wasm");
const main = await import(pathToFileURL(resolve(file, wasm ? "../sowa.js" : "")));
const env = { SOWA_LANG: process.env.SOWA_LANG ?? "" };
const app = wasm ? await main.load(readFileSync(file), { env }) : main;
for (const text of all) {
  try {
    console.log(JSON.stringify(await new Function("app", "run", `return ${text}`)(app, main.run)));
  } catch (e) {
    console.log(`${e.name}: ${e.message}${e.param ? ` [${e.param}]` : ""}`);
  }
}
