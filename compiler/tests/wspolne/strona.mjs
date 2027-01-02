// node strona.mjs KATALOG [canvas] [sound] [files]: uruchamia program z oknem na udawanej stronie, która daje mu
// tylko to, co stoi w argumentach. Po kolejnych obrazach strona naciska klawisze z KEYS, a po ósmym zamyka okno.
// Wypisuje wyjście programu, a po nim to, co widziała strona. Program działa dwa razy, z tymi samymi plikami.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Files } from "./pliki.mjs";

const [dir, ...given] = process.argv.slice(2);
const { run } = await import(pathToFileURL(resolve(dir, ".sowa/sowa.js")));
const app = await WebAssembly.compile(readFileSync(resolve(dir, ".sowa/app.wasm")));

const KEYS = {
  1: [["keydown", { key: "ArrowLeft", code: "ArrowLeft" }]],
  // Przytrzymany klawisz powtarza zdarzenie, Option zmienia znak, a Shift tylko wielkość litery.
  2: [["keydown", { key: "ArrowLeft", code: "ArrowLeft" }], ["keydown", { key: "å", code: "KeyA", altKey: true }], ["keydown", { key: "Ż", code: "KeyZ" }]],
  3: [["keyup", { key: "ArrowLeft", code: "ArrowLeft" }], ["keydown", { key: "F5", code: "F5" }], ["keydown", { key: "r", code: "KeyR", metaKey: true }]],
  // Naciśnięty i puszczony między dwoma obrazami.
  4: [["keydown", { key: " ", code: "Space" }], ["keyup", { key: " ", code: "Space" }]],
  5: [["blur", {}]],
  // Obraz 3x2 zajmuje na stronie 30x20 od punktu (10, 10). Drugi palec dotyka i puszcza, a mysz bez przycisku się nie liczy.
  6: [["pointerdown", { pointerId: 1, clientX: 35, clientY: 15 }], ["pointerdown", { pointerId: 2, clientX: 10, clientY: 29 }], ["pointerup", { pointerId: 2 }]],
  7: [["pointermove", { pointerId: 1, buttons: 1, clientX: 25, clientY: 25 }], ["pointermove", { pointerId: 3, buttons: 0, clientX: 15, clientY: 15 }]],
  // Tekst do udostępnienia czeka na podniesienie palca.
  8: [["pointerup", { pointerId: 1 }]],
};

const files = new Files([["inne/plik", "x"]]);

// Ekran 120 Hz: na jeden obraz programu wypadają dwie klatki, a na pierwsze trzy obrazy i na zamknięcie po jednej.
let clock, ticks;
globalThis.requestAnimationFrame = (f) => setImmediate(() => { ticks++; f(clock += 1000 / 120); });
globalThis.document = {};
const listeners = {};
globalThis.addEventListener = (type, f) => { listeners[type] = f; };
globalThis.innerWidth = 100;
// Schowek odmawia, tak jak przeglądarka bez zgody człowieka, a program działa dalej.
const given_to = (where) => (x) => { seen.push(`${where} ${x}`); return Promise.reject(new Error("odmowa")); };
Object.defineProperty(globalThis, "navigator", { value: {
  language: "pl-PL", clipboard: { writeText: given_to("schowek") }, share: ({ text }) => given_to("udostępnione")(text),
} });

// Element jest jeden, tak jak na stronie z przyciskiem „Uruchom jeszcze raz”, a za drugim razem karta jest na telefonie.
let seen;
const canvas = new EventTarget();
canvas.style = { width: "" };
for (let i = 0; i < 2; i++) {
  const phone = i === 1;
  globalThis.innerHeight = phone ? 100 : 51;
  globalThis.devicePixelRatio = phone ? 3 : 2;
  globalThis.matchMedia = (query) => ({ matches: phone && query === "(pointer: coarse)" });
  seen = [];
  globalThis.location = { hash: "#abc", href: "https://webid.pl/graj#abc" };
  globalThis.AudioContext = class {
    constructor({ sampleRate }) { Object.assign(this, { sampleRate, state: "running", currentTime: 1 }); }
    createBuffer(_, length) { const data = new Float32Array(length); return { length, getChannelData: () => data }; }
    createBufferSource() {
      return { connect() {}, start(at) { seen.push(`dźwięk ${Math.round(at * this.rate)} ${[...this.buffer.getChannelData(0)]}`); }, rate: this.sampleRate };
    }
    close() { seen.push("dźwięk zamknięty"); }
  };
  const window = new AbortController();
  let shown = 0, prevented = 0;
  Object.assign(canvas, {
    setPointerCapture() {}, getBoundingClientRect: () => ({ left: 10, top: 10, width: 30, height: 20 }),
    tabIndex: -1, focus() { seen.push("fokus"); },
    getContext: () => ({
      createImageData: (width, height) => ({ width, height, data: new Uint8ClampedArray(4 * width * height) }),
      putImageData({ data }) {
        shown++;
        if (shown === 1) seen.push(`obraz ${canvas.width}x${canvas.height} ${canvas.style.width} ${data}`);
        for (const [type, fields] of KEYS[shown] ?? []) {
          const e = Object.assign(new Event(type, { cancelable: true }), fields);
          canvas.dispatchEvent(e);
          if (e.defaultPrevented) prevented++;
        }
        // Kliknięty link do tej samej strony zmienia tylko część po #.
        if (shown === 5) {
          globalThis.location = { hash: "#def", href: "https://webid.pl/graj#def" };
          listeners.hashchange();
        }
        if (shown === 8) window.abort();
      },
    }),
  });
  clock = 1000;
  ticks = 0;
  const { code, output, errors } = await run(app, {
    env: { SOWA_LANG: process.env.SOWA_LANG ?? "" },
    canvas: given.includes("canvas") ? canvas : undefined,
    signal: window.signal,
    sound: given.includes("sound"),
    files: given.includes("files") ? files : undefined,
  });
  console.log(`${output}${errors}kod ${code}`);
  if (shown) seen.push(`obrazy ${shown}, klatki ${ticks}, tytuł ${document.title}, zatrzymane klawisze ${prevented}`);
  if (seen.length) console.log(seen.join("\n"));
}
if (given.includes("files")) console.log(JSON.stringify([...files]));
