// Uruchamia program zbudowany przez `sowa build --target wasm` w przeglądarce, w Node i w Bunie.
// `sowa` zapisuje ten plik obok programu, jako .sowa/sowa.js, więc nie poprawiaj go tam ręcznie.
//
//   import { load, run } from "./sowa.js";
//   const app = await load("app.wasm");
//   const { output, errors, code } = await run(app, { input: "Marta\n" });
//
// Program z oknem rysuje na elemencie <canvas>:
//
//   await run(app, { canvas: document.querySelector("canvas"), sound: true, files: localStorage });
//
// Funkcje z src/, które nie mają uprawnień, można też wołać wprost, bez uruchamiania programu:
//
//   app.apply_discount(200, 25)
//
// Program dostaje tylko to, co tu podasz. Nie widzi strony, sieci, ciasteczek ani plików.

// Pobiera program i kompiluje go. Wystarczy raz, a uruchamiać można go potem wiele razy.
// source: adres albo, np. w Node, bajty pliku app.wasm. env: zmienne środowiska dla funkcji programu; z
// { SOWA_LANG: "pl" } ich komunikaty są po polsku.
export async function load(source, { env = {} } = {}) {
  let bytes = source;
  if (typeof source === "string" || source instanceof URL) {
    const r = await fetch(source);
    if (!r.ok) throw new Error(`${inPolish(env) ? "nie można pobrać" : "cannot load"} ${source}: ${r.status}`);
    bytes = await r.arrayBuffer();
  }
  const app = await WebAssembly.compile(bytes);
  return Object.assign(app, functions(app, env));
}

const inPolish = (env) => env.SOWA_LANG === "pl";

// Funkcje programu: app.total(…), a z src/sales/orders.sowa app.sales.orders.total(…). Argumenty i wynik mają taki kształt
// jak w JSON-ie. Zły argument i błąd programu to wyjątek z tym samym komunikatem co w `sowa run`.
function functions(app, env) {
  const all = Object.create(null);
  let host, exports;
  const call = (name, args) => {
    // JSON.stringify nie daje nowych linii. Z undefined wychodzi pusta linia, czyli brak argumentu.
    const lines = args.map((x) => JSON.stringify(x)).join("\n");
    if (!exports) {
      host = connect(app, { env });
      exports = new WebAssembly.Instance(app, host.imports).exports;
      host.start(exports.memory);
    }
    let code;
    try {
      code = exports[name](host.give(new TextEncoder().encode(lines)));
    } catch (e) {
      // Przerwany program zostawia pamięć w nieznanym stanie, więc następne wywołanie dostanie nową.
      exports = null;
      throw new Error(host.end(e).errors.trimEnd());
    }
    const text = host.answer();
    if (code === 0) return JSON.parse(text);
    if (code === 1) throw new Error(text);
    // Zły argument: pierwsza linia to nazwa parametru.
    const end = text.indexOf("\n");
    throw Object.assign(new Error(text.slice(end + 1)), { param: text.slice(0, end) });
  };
  for (const { name } of WebAssembly.Module.exports(app)) {
    if (!name.startsWith("sowa:")) continue;
    // `sales.orders.total` to all.sales.orders.total.
    const dirs = name.slice(5).split(".");
    const own = dirs.pop();
    const place = dirs.reduce((at, dir) => at[dir] ??= Object.create(null), all);
    place[own] = (...args) => call(name, args);
  }
  return all;
}

// input: wejście terminala, tekst albo bajty; args: argumenty programu; env: zmienne środowiska (seed_env).
// Z env { SOWA_LANG: "pl" } komunikaty są po polsku, a bez tego po angielsku.
// write: funkcja, która dostaje kolejne kawałki wyjścia jako Uint8Array, np. gdy program wypisuje obraz.
// Bez niej całe wyjście jest w polu output wyniku.
// canvas: element, na którym rysuje Window i z którego bierze klawisze; signal: AbortSignal, który zamyka okno.
// sound: true pozwala grać (Speaker). files: gdzie trzymać pliki z Files z dir, np. localStorage.
export async function run(app, options = {}) {
  const host = connect(app, options);
  // Program z oknem czeka w show na następną klatkę, a z clock.sleep na koniec snu, i strona musi wtedy działać.
  // Umożliwia to JSPI: obietnica zwrócona programowi wstrzymuje go, a start programu też zwraca obietnicę.
  const { sowa, wasi_snapshot_preview1: wasi } = host.imports;
  const uses = (name) => WebAssembly.Module.imports(app).some((i) => i.name === name);
  if (uses("window_show") && !WebAssembly.Suspending) {
    throw new Error(inPolish(options.env ?? {})
      ? "ta przeglądarka jest za stara na programy z oknem; działają Chrome i Edge od 137, Firefox od 153 i Safari od 27"
      : "this browser is too old for programs with a window; Chrome and Edge 137, Firefox 153 and Safari 27 or newer work");
  }
  const waits = WebAssembly.Suspending && (uses("window_show") || uses("poll_oneoff"));
  if (waits) {
    sowa.window_show = new WebAssembly.Suspending(sowa.window_show);
    wasi.poll_oneoff = new WebAssembly.Suspending(wasi.poll_oneoff);
  }
  const { exports } = await WebAssembly.instantiate(app, host.imports);
  host.start(exports.memory);
  try {
    if (waits) await WebAssembly.promising(exports._start)();
    else exports._start();
  } catch (e) {
    return host.end(e);
  }
  return host.end();
}

// To, co program dostaje od strony: importy i to, co z nich zostało na koniec.
function connect(app, { input = "", args = [], env = {}, write, canvas, signal, sound = false, files }) {
  const polish = inPolish(env);
  const text = new TextEncoder();
  const stdin = typeof input === "string" ? text.encode(input) : input;
  const out = write ? null : new TextDecoder();
  const err = new TextDecoder();
  let at = 0, output = "", errors = "", memory;

  // Pamięć programu może się powiększyć, a wtedy stare widoki są puste. Dlatego widok powstaje za każdym razem.
  const bytes = (p, n) => new Uint8Array(memory.buffer, p >>> 0, n >>> 0);
  const view = () => new DataView(memory.buffer);
  const put = (p, n) => view().setUint32(p >>> 0, n, true);

  // Lista napisów zakończonych zerem: najpierw program pyta o rozmiar, a potem o treść.
  const list = (items) => {
    const all = items.map((x) => text.encode(x + "\0"));
    return {
      sizes: (count, size) => {
        put(count, all.length);
        put(size, all.reduce((n, x) => n + x.length, 0));
        return 0;
      },
      get: (pointers, to) => {
        for (const x of all) {
          put(pointers, to);
          bytes(to, x.length).set(x);
          pointers += 4;
          to += x.length;
        }
        return 0;
      },
    };
  };
  // Program podaje kilka kawałków pamięci naraz. `f` zwraca, ile bajtów z kawałka wzięła albo zapisała.
  const pieces = (p, count, done, f) => {
    let sum = 0;
    for (let i = 0; i < count; i++) {
      const piece = bytes(view().getUint32((p >>> 0) + 8 * i, true), view().getUint32((p >>> 0) + 8 * i + 4, true));
      const n = f(piece);
      sum += n;
      if (n < piece.length) break;
    }
    put(done, sum);
    return 0;
  };

  const argv = list(["app", ...args]);
  const environ = list(Object.entries(env).map(([k, v]) => `${k}=${v}`));
  const BADF = 8, NOSYS = 52, SPIPE = 70;
  const host = {
    args_sizes_get: argv.sizes,
    args_get: argv.get,
    environ_sizes_get: environ.sizes,
    environ_get: environ.get,
    clock_time_get: (clock, _precision, to) => {
      const ms = clock === 0 ? Date.now() : performance.now();
      view().setBigUint64(to >>> 0, BigInt(Math.round(ms * 1e6)), true);
      return 0;
    },
    random_get: (p, n) => {
      // Przeglądarka daje najwyżej 65536 bajtów naraz.
      for (let i = 0; i < n; i += 65536) crypto.getRandomValues(bytes(p + i, Math.min(65536, n - i)));
      return 0;
    },
    fd_read: (fd, p, count, done) => fd !== 0 ? BADF : pieces(p, count, done, (to) => {
      const part = stdin.subarray(at, at + to.length);
      to.set(part);
      at += part.length;
      return part.length;
    }),
    fd_write: (fd, p, count, done) => fd !== 1 && fd !== 2 ? BADF : pieces(p, count, done, (from) => {
      if (fd === 2) errors += err.decode(from, { stream: true });
      else if (write) write(from.slice());
      else output += out.decode(from, { stream: true });
      return from.length;
    }),
    fd_fdstat_get: (fd, to) => {
      if (fd > 2) return BADF;
      bytes(to, 24).fill(0);
      // Potok, a nie terminal: program wypisuje większymi kawałkami.
      bytes(to, 1)[0] = 6;
      return 0;
    },
    fd_seek: () => SPIPE,
    fd_close: () => 0,
    fd_prestat_get: () => BADF,
    proc_exit: (code) => {
      throw new Exit(code);
    },
    // clock.sleep: program czeka tylko na jeden zegar.
    poll_oneoff: (wait, to, _count, done) => {
      const end = performance.now() + Number(view().getBigUint64((wait >>> 0) + 24, true)) / 1e6;
      const woken = () => {
        bytes(to, 32).fill(0);
        bytes(to, 8).set(bytes(wait, 8));
        put(done, 1);
        return 0;
      };
      if (WebAssembly.Suspending) return sleepUntil(end).then(woken);
      // Starszy silnik nie umie wstrzymać programu, więc strona czeka razem z nim. Atomics.wait nie zajmuje
      // procesora, ale na stronie, poza workerem, jest zabronione.
      try {
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, end - performance.now());
      } catch {}
      while (performance.now() < end);
      return woken();
    },
  };
  // Reszta WASI (pliki, katalogi) odpowiada, że nie działa.
  const missing = WebAssembly.Module.imports(app).filter((i) => !(i.name in host)).map((i) => [i.name, () => NOSYS]);

  // Okno, dźwięk i pliki. Program odbiera wynik dłuższy niż liczba przez take.
  let result;
  const give = (x) => (result = x).length;
  const string = (p, n) => new TextDecoder().decode(bytes(p, n));
  const window = canvas ? openWindow(canvas, signal) : null;
  const speaker = sound ? openSpeaker() : null;
  // Treść pliku to tekst, w którym każdy znak jest jednym bajtem, bo localStorage trzyma tylko teksty.
  let answer;
  const page = {
    answer: (p, n) => { answer = string(p, n); },
    take: (to) => bytes(to, result.length).set(result),
    window_open: () => window ? 1 : 0,
    window_is_open: () => window.isOpen() ? 1 : 0,
    window_show: (p, count, width) => window.show(new Uint32Array(memory.buffer, p >>> 0, count), width),
    window_title: (p, n) => window.title(string(p, n)),
    window_keys: (what) => give(text.encode([window.pressed, window.held, window.touched, window.fingers][what]().join("\0"))),
    window_size: (what) => window.size()[what],
    window_language: () => give(text.encode(navigator.language ?? "")),
    window_link: () => give(text.encode(window.link())),
    window_share: (p, n) => window.share(string(p, n)),
    speaker_open: () => speaker ? 1 : 0,
    speaker_play: (p, count) => speaker.play(new Int16Array(memory.buffer, p >>> 0, count)),
    files_open: () => files ? 1 : 0,
    files_list: (p, n) => {
      const dir = string(p, n) + "/";
      const names = Array.from({ length: files.length }, (_, i) => files.key(i)).filter((k) => k.startsWith(dir));
      return give(text.encode(names.map((k) => k.slice(dir.length)).join("\0")));
    },
    files_read: (p, n) => give(Uint8Array.from(files.getItem(string(p, n)) ?? "", (c) => c.charCodeAt(0))),
    files_write: (p, n, data, size) => {
      let content = "";
      for (const b of bytes(data, size)) content += String.fromCharCode(b);
      try {
        files.setItem(string(p, n), content);
        return 1;
      } catch {
        // Skończyło się miejsce, które przeglądarka daje stronie.
        return 0;
      }
    },
    files_remove: (p, n) => files.removeItem(string(p, n)),
  };
  return {
    imports: { wasi_snapshot_preview1: { ...Object.fromEntries(missing), ...host }, sowa: page },
    start: (m) => { memory = m; },
    give,
    answer: () => answer,
    // e: wyjątek, którym program się skończył.
    end: (e) => {
      window?.end();
      speaker?.end();
      let code = 0;
      if (e instanceof Exit) {
        code = e.code;
      } else if (e instanceof RangeError) {
        // Skończył się stos silnika JavaScriptu.
        code = 1;
        errors += polish ? "błąd programu: zbyt głęboka rekurencja\n" : "program error: recursion is too deep\n";
      } else if (e instanceof WebAssembly.RuntimeError) {
        // Program nie zakończył się sam, więc kod jak po sygnale SIGABRT. Tak kończy się np. brak pamięci.
        code = 134;
        errors += `${polish ? "program przerwany" : "program aborted"}: ${e.message}\n`;
      } else if (e) {
        throw e;
      }
      if (out) output += out.decode();
      errors += err.decode();
      return { code, output, errors };
    },
  };
}

// setTimeout nie przyjmuje więcej niż 2^31 - 1 ms.
async function sleepUntil(end) {
  for (let ms; (ms = end - performance.now()) > 0;) await new Promise((r) => setTimeout(r, Math.min(ms, 2 ** 31 - 1)));
}

class Exit {
  constructor(code) {
    this.code = code;
  }
}

// Klawisze nazywają się tak samo jak w programie na macOS; reszta nazywa się jak jej znak, małą literą.
const KEYS = {
  ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", " ": "space", Enter: "enter",
  Escape: "escape", Tab: "tab", Backspace: "backspace", Shift: "shift", Control: "control", Alt: "option",
};
function keyName(e) {
  if (KEYS[e.key]) return KEYS[e.key];
  // Option na Macu zmienia znak (a → å), a program ma dostać sam klawisz.
  const plain = e.altKey && /^(?:Key|Digit)(.)$/.exec(e.code);
  if (plain) return plain[1].toLowerCase();
  // Dłuższe nazwy, np. F5, to klawisze bez znaku.
  return [...e.key].length === 1 ? e.key.toLowerCase() : null;
}

// Elementy, którym rozmiar wpisał ten moduł.
const fitted = new WeakSet();

function openWindow(canvas, signal) {
  const FRAME = 1000 / 60;
  const picture = canvas.getContext("2d", { alpha: false });
  const listeners = new AbortController();
  // Kod klawisza → nazwa: puszczony klawisz ma czasem inny znak, bo zmienił się Shift.
  const held = new Map();
  // Rozmiar wpisany w style elementu przez stronę, a nie przez poprzednie uruchomienie: wtedy strona sama
  // decyduje o powiększeniu.
  const ownSize = canvas.style.width !== "" && !fitted.has(canvas);
  let pressed = [], image, pixels, next = 0, shown = false;
  const on = (type, f) => canvas.addEventListener(type, f, { signal: listeners.signal });
  on("keydown", (e) => {
    const name = keyName(e);
    // Skróty z Command należą do przeglądarki.
    if (!name || e.metaKey) return;
    // Inaczej strzałki i spacja przewijałyby stronę. Skróty z Control mają też działać w przeglądarce.
    if (!e.ctrlKey) e.preventDefault();
    if (held.has(e.code)) return;
    held.set(e.code, name);
    pressed.push(name);
  });
  on("keyup", (e) => {
    // Gdy trzyma się Command, o puszczeniu innych klawiszy macOS nie mówi.
    if (e.key === "Meta") held.clear();
    held.delete(e.code);
  });
  on("blur", () => held.clear());
  // Numer palca → punkt obrazu, na którym jest. Mysz z wciśniętym przyciskiem to też palec.
  const fingers = new Map();
  let touched = [];
  const point = (e) => {
    const box = canvas.getBoundingClientRect();
    const x = Math.floor((e.clientX - box.left) * canvas.width / box.width);
    const y = Math.floor((e.clientY - box.top) * canvas.height / box.height);
    fingers.delete(e.pointerId);
    if (x < 0 || y < 0 || x >= canvas.width || y >= canvas.height) return;
    fingers.set(e.pointerId, y * canvas.width + x);
    if (e.type === "pointerdown") touched.push(y * canvas.width + x);
  };
  on("pointerdown", (e) => {
    canvas.focus();
    canvas.setPointerCapture(e.pointerId);
    point(e);
  });
  on("pointermove", (e) => { if (e.buttons) point(e); });
  // Ile pikseli ekranu ma jeden piksel CSS: na telefonie zwykle 3, a na Macu 2.
  const density = () => globalThis.devicePixelRatio || 1;
  const phone = () => globalThis.matchMedia?.("(pointer: coarse)").matches;
  // Człowiek może zamknąć „Udostępnij”, a strona bez https nie ma schowka. Program działa wtedy dalej.
  const send = (text) => (phone() && navigator.share ? navigator.share({ text }) : navigator.clipboard?.writeText(text))?.catch(() => {});
  // Tekst do udostępnienia, który czeka na podniesienie palca: dopiero ono jest dla przeglądarki zgodą człowieka.
  let waiting = null;
  for (const type of ["pointerup", "pointercancel"]) {
    on(type, (e) => {
      fingers.delete(e.pointerId);
      if (type === "pointerup" && waiting !== null) send(waiting);
      waiting = null;
    });
  }
  // Adres strony jest linkiem do czegoś w programie, gdy ma część po #.
  let link = "";
  const visit = () => { if (globalThis.location?.hash) link = location.href; };
  visit();
  addEventListener("hashchange", visit, { signal: listeners.signal });
  // Inaczej palec przewijałby i powiększał stronę.
  canvas.style.touchAction = "none";

  const resize = (width, height) => {
    canvas.width = width;
    canvas.height = height;
    image = picture.createImageData(width, height);
    pixels = new Uint32Array(image.data.buffer);
    fit();
  };
  // Obraz jest powiększony jak w aplikacji: na komputerze o największą całkowitą liczbę pikseli ekranu, która mieści
  // się w karcie, a na telefonie aż wypełni całą szerokość albo wysokość. Większy od karty jest zmniejszony. Gdy
  // strona sama wpisała rozmiar w style elementu, on zostaje.
  const fit = () => {
    if (!image || ownSize) return;
    const most = Math.min(innerWidth / image.width, innerHeight / image.height) * density();
    fitted.add(canvas);
    canvas.style.width = `${image.width * (most < 1 || phone() ? most : Math.floor(most)) / density()}px`;
    canvas.style.imageRendering = most < 1 ? "auto" : "pixelated";
  };
  addEventListener("resize", fit, { signal: listeners.signal });
  return {
    isOpen: () => !signal?.aborted,
    held: () => [...new Set(held.values())],
    pressed: () => pressed.splice(0),
    fingers: () => [...fingers.values()],
    touched: () => touched.splice(0),
    size: () => (ownSize ? [canvas.clientWidth, canvas.clientHeight] : [innerWidth, innerHeight]).map((n) => Math.floor(n * density())),
    title: (text) => { document.title = text; },
    share: (text) => { if (fingers.size) waiting = text; else send(text); },
    link: () => {
      const now = link;
      link = "";
      return now;
    },
    end: () => listeners.abort(),
    show: async (colors, width) => {
      if (signal?.aborted) return;
      const height = colors.length / width;
      if (image?.width !== width || image.height !== height) resize(width, height);
      // 0xRRGGBB na bajty R, G, B, A.
      for (let i = 0; i < colors.length; i++) {
        const c = colors[i];
        pixels[i] = 0xff000000 | (c & 0xff) << 16 | c & 0xff00 | c >> 16;
      }
      picture.putImageData(image, 0, 0);
      if (!shown) {
        shown = true;
        if (canvas.tabIndex < 0) canvas.tabIndex = 0;
        canvas.focus({ preventScroll: true });
      }
      // Najwyżej 60 obrazów na sekundę, także na szybszym ekranie. Po przerwie nikt nie nadrabia zaległych.
      let now;
      do now = await frame(signal); while (now < next - 2 && !signal?.aborted);
      next = Math.max(next, now - FRAME) + FRAME;
    },
  };
}
// Najbliższa klatka strony. W schowanej karcie klatek nie ma, więc czeka też na zamknięcie okna.
function frame(signal) {
  return new Promise((done) => {
    const close = () => done(performance.now());
    signal?.addEventListener("abort", close, { once: true });
    requestAnimationFrame((now) => {
      signal?.removeEventListener("abort", close);
      done(now);
    });
  });
}

function openSpeaker() {
  const RATE = 44100;
  // Bez głośników program działa dalej, tylko po cichu.
  if (!globalThis.AudioContext) return { play: () => {}, end: () => {} };
  const audio = new AudioContext({ sampleRate: RATE });
  const listeners = new AbortController();
  // Przeglądarka pozwala grać dopiero po kliknięciu albo klawiszu.
  const wake = () => audio.resume();
  for (const type of ["keydown", "pointerdown"]) {
    addEventListener(type, wake, { capture: true, signal: listeners.signal });
  }
  // Numer próbki, na której kończy się to, co już czeka na zagranie.
  let end = 0;
  return {
    play: (samples) => {
      // Dźwięk sprzed pozwolenia przepada; inaczej zagrałby cały naraz później niż obraz.
      if (audio.state !== "running") return;
      const part = audio.createBuffer(1, samples.length, RATE);
      const to = part.getChannelData(0);
      for (let i = 0; i < samples.length; i++) to[i] = samples[i] / 32768;
      const source = audio.createBufferSource();
      source.buffer = part;
      source.connect(audio.destination);
      // Po ciszy 50 ms zapasu, żeby spóźniona klatka nie przerwała dźwięku.
      const now = Math.ceil(audio.currentTime * RATE);
      if (end < now) end = now + RATE / 20;
      source.start(end / RATE);
      end += samples.length;
    },
    end: () => {
      listeners.abort();
      audio.close();
    },
  };
}
