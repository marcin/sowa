// node funkcje.mjs KATALOG WYRAŻENIE...: liczy wyrażenia, w których `app` to program z load z .sowa/sowa.js.
// Każdy wynik to jedna linia: JSON albo komunikat wyjątku i, po złym argumencie, nazwa parametru.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [dir, ...all] = process.argv.slice(2);
const { load, run } = await import(pathToFileURL(resolve(dir, ".sowa/sowa.js")));
const env = { SOWA_LANG: process.env.SOWA_LANG ?? "" };
const app = await load(readFileSync(resolve(dir, ".sowa/app.wasm")), { env });
for (const text of all) {
  try {
    console.log(JSON.stringify(await new Function("app", "run", `return ${text}`)(app, run)));
  } catch (e) {
    console.log(`${e.name}: ${e.message}${e.param ? ` [${e.param}]` : ""}`);
  }
}
