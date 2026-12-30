// Uruchamia program zbudowany przez `sowa build --target wasm` w przeglądarce, w Node i w Bunie.
// `sowa` zapisuje ten plik obok programu, jako .sowa/sowa.js, więc nie poprawiaj go tam ręcznie.
//
//   import { load, run } from "./sowa.js";
//   const app = await load("app.wasm");
//   const { output, errors, code } = await run(app, { input: "Marta\n" });
//
// Program dostaje tylko to, co tu podasz. Nie widzi strony, sieci, ciasteczek ani plików.

// Pobiera program i kompiluje go. Wystarczy raz, a uruchamiać można go potem wiele razy.
export async function load(url) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`nie można pobrać ${url}: ${r.status}`);
  return WebAssembly.compile(await r.arrayBuffer());
}

// input: wejście terminala, tekst albo bajty; args: argumenty programu; env: zmienne środowiska (seed_env).
// write: funkcja, która dostaje kolejne kawałki wyjścia jako Uint8Array, np. gdy program wypisuje obraz.
// Bez niej całe wyjście jest w polu output wyniku.
export async function run(app, { input = "", args = [], env = {}, write } = {}) {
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
  };
  // Reszta WASI (pliki, katalogi) odpowiada, że nie działa.
  const missing = WebAssembly.Module.imports(app).filter((i) => !(i.name in host)).map((i) => [i.name, () => NOSYS]);
  const instance = await WebAssembly.instantiate(app, { wasi_snapshot_preview1: { ...Object.fromEntries(missing), ...host } });
  memory = instance.exports.memory;

  let code = 0;
  try {
    instance.exports._start();
  } catch (e) {
    if (e instanceof Exit) {
      code = e.code;
    } else if (e instanceof RangeError) {
      // Skończył się stos silnika JavaScriptu.
      code = 1;
      errors += "błąd programu: zbyt głęboka rekurencja\n";
    } else if (e instanceof WebAssembly.RuntimeError) {
      // Program nie zakończył się sam, więc kod jak po sygnale SIGABRT. Tak kończy się np. brak pamięci.
      code = 134;
      errors += `program przerwany: ${e.message}\n`;
    } else {
      throw e;
    }
  }
  if (out) output += out.decode();
  errors += err.decode();
  return { code, output, errors };
}

class Exit {
  constructor(code) {
    this.code = code;
  }
}
