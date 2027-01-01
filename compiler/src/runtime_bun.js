// Część runtime tylko dla Buna: uprawnienia, serwer i testy. Dokleja się ją pod runtime.js.
import { Database } from "bun:sqlite";

// ---------- metody: listy i uprawnienia ----------

async function $call(o, name, pos, named, targs, line) {
  const arg = (i, key) => (key && named[key] !== undefined ? named[key] : pos[i]);
  if (Array.isArray(o)) {
    switch (name) {
      case "map": { const out = []; for (const x of o) out.push(await pos[0](x)); return out; }
      case "filter": { const out = []; for (const x of o) if ($bool(await pos[0](x))) out.push(x); return out; }
      case "reverse": return [...o].reverse();
    }
  } else if (o && o.$cap) {
    const m = o[name];
    if (typeof m === "function" && !(o.$cap === "DbRead" && name !== "get" && name !== "all")) {
      return await m.call(o, arg, targs);
    }
  }
  throw new $TypeErr($t(`line ${line}: ${$show(o)} has no method ${name}`, `linia ${line}: ${$show(o)} nie ma metody ${name}`));
}

$b.sort_by = async (xs, fn) => {
  const keyed = [];
  for (const x of xs) keyed.push([await fn(x), x]);
  return keyed.sort((a, b) => $cmp(a[0], b[0])).map((k) => k[1]);
};

function $is_sqlite_err(e) {
  return !!e && (e.name === "SQLiteError" || e.constructor?.name === "SQLiteError" || String(e.code || "").startsWith("SQLITE"));
}

function $mkdb(path) {
  const sql = new Database(path, { create: true });
  if (path !== ":memory:") sql.exec("PRAGMA journal_mode = WAL");
  sql.exec("CREATE TABLE IF NOT EXISTS sowa_kv (collection TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (collection, key))");
  const st = {
    get: sql.query("SELECT value FROM sowa_kv WHERE collection = ?1 AND key = ?2"),
    all: sql.query("SELECT value FROM sowa_kv WHERE collection = ?1 ORDER BY key"),
    save: sql.query("INSERT INTO sowa_kv (collection, key, value) VALUES (?1, ?2, ?3) ON CONFLICT (collection, key) DO UPDATE SET value = excluded.value"),
  };
  const shared = { sql, st, lock: Promise.resolve(), sp: 0 };
  return $db_handle(shared, 0);
}

// Transakcje na jednym połączeniu idą po kolei; zagnieżdżona transakcja to SAVEPOINT.
function $db_handle(sh, depth) {
  return {
    $cap: "Db",
    get(arg, targs) {
      const row = sh.st.get.get(arg(0, "collection"), $disp(arg(1, "key")));
      if (!row) return $V.NoRow;
      try { return $from_json(targs[0] || $P.Any, $jparse(row.value), "db"); } catch (e) {
        if (e instanceof $TypeErr) return $V.DbError;
        throw e;
      }
    },
    all(arg, targs) {
      return sh.st.all.all(arg(0, "collection")).map((r) => $from_json(targs[0] || $P.Any, $jparse(r.value), "db"));
    },
    save(arg) {
      sh.st.save.run(arg(0, "collection"), $disp(arg(1, "key")), $json(arg(2, "value")));
    },
    async transaction(arg) {
      const fn = arg(0);
      const run = async () => {
        const name = `sp${++sh.sp}`;
        sh.sql.exec(`SAVEPOINT ${name}`);
        try {
          const tx = $db_handle(sh, depth + 1);
          const r = await fn(tx);
          if (tx.$tried) sh.sql.exec(`ROLLBACK TO ${name}`);
          sh.sql.exec(`RELEASE ${name}`);
          return r;
        } catch (e) {
          sh.sql.exec(`ROLLBACK TO ${name}`);
          sh.sql.exec(`RELEASE ${name}`);
          if ($is_sqlite_err(e)) return $V.DbError;
          throw e;
        }
      };
      if (depth > 0) return run();
      const p = sh.lock.then(run);
      sh.lock = p.catch(() => {});
      return p;
    },
  };
}

function $now_dt() {
  const d = new Date();
  return new $DateTime(d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds());
}
function $mkclock(fixed) {
  const now = fixed ? $parse_dt(fixed) : null;
  return {
    $cap: "Clock",
    now() { return now || $now_dt(); },
    today() { const t = now || $now_dt(); return new $Date(t.y, t.mo, t.d); },
  };
}

// Adres do logu, jak w runtime.rs: po `?` bywają hasła i kody.
const $no_query = (path) => path.replace(/\?[^]*/, "?…");
function $mkhttp(spec) {
  const send = async (method, path, body) => {
    // Jak w runtime.rs: ścieżka z innym początkiem, np. `@inny.pl/x`, mogłaby zmienić serwer.
    if (!/^([/?]|$)/.test(path)) {
      console.error($t(`[sowa] Http: path ${JSON.stringify($no_query(path))} does not start with / or ?, so it could change the server`, `[sowa] Http: ścieżka ${JSON.stringify($no_query(path))} nie zaczyna się od / ani ?, więc mogłaby zmienić serwer`));
      return $V.HttpError;
    }
    if (spec.fake) {
      const fake = $FNS[spec.fake];
      if (!fake) throw new $TypeErr($t(`there is no fake ${spec.fake}`, `nie ma atrapy ${spec.fake}`));
      return await fake($mk("HttpRequest", { method: $V[method], path, body }));
    }
    const headers = { "content-type": "application/json" };
    if (spec.token_env && process.env[spec.token_env]) headers.authorization = `Bearer ${process.env[spec.token_env]}`;
    try {
      const r = await fetch(spec.url.replace(/\/$/, "") + path, {
        method: method.toUpperCase(),
        headers,
        body: method === "Get" ? undefined : body,
        redirect: "manual",
        signal: AbortSignal.timeout(10000),
      });
      return $mk("HttpResponse", { status: r.status, body: await r.text() });
    } catch (e) {
      console.error(`[sowa] ${$no_query(spec.url + path)}: ${e.message}`);
      return $V.HttpError;
    }
  };
  return {
    $cap: "Http",
    post(arg) { return send("Post", arg(0, "path"), arg(1, "body")); },
    get(arg) { return send("Get", arg(0, "path"), ""); },
  };
}

// Bun nie ma klienta SMTP, więc w tym backendzie działa tylko server = "memory".
function $mkmailer(spec) {
  if (!spec.server) throw new $TypeErr($t("Mailer: server is missing in sowa.toml", "Mailer: brak server w sowa.toml"));
  return {
    $cap: "Mailer",
    send(arg) {
      if (spec.server === "memory") return $V.Sent;
      console.error($t(`[sowa] smtp ${spec.server}: only the Rust backend can send mail`, `[sowa] smtp ${spec.server}: wysyłka działa tylko w backendzie Rust`));
      return $V.MailTimeout;
    },
  };
}

const $STATUS = { Ok: 200, Redirect: 303, BadRequest: 400, NotFound: 404, BadGateway: 502 };
const $METHODS = { GET: "Get", HEAD: "Get", POST: "Post", PUT: "Put", PATCH: "Patch", DELETE: "Delete" };

function $mkserver(spec) {
  const listen = spec.listen || "127.0.0.1:7777";
  const i = listen.lastIndexOf(":");
  const hostname = listen.slice(0, i), port = Number(listen.slice(i + 1));
  return {
    $cap: "Server",
    async serve(arg) {
      const handler = arg(0);
      const reqType = $T.Request && $T.Request.k === "rec" ? "Request" : "HttpRequest";
      const server = Bun.serve({
        hostname,
        port,
        async fetch(r) {
          const url = new URL(r.url);
          const t0 = performance.now();
          let status = 500;
          try {
            const method = $METHODS[r.method];
            if (!method) return new Response("", { status: (status = 405) });
            const req = $mk(reqType, { method: $V[method], path: url.pathname, body: method === "Get" ? "" : await r.text() });
            const res = await handler(req);
            const name = res && res.$v;
            status = $STATUS[name] || 500;
            // Przeglądarka czyta `\` jak `/`, a adres po `//` to inna strona, choć wygląda jak ścieżka w tej aplikacji.
            if (name === "Redirect" && /^[\/\\]{2}/.test(res.to)) {
              status = 500;
              const to = $show(res.to.replace(/\?.*$/s, "?…"));
              throw new $TypeErr($t(`the redirect to ${to} would leave this site; start a full address with https://`, `przekierowanie na ${to} prowadzi na inną stronę; pełny adres zacznij od https://`));
            }
            const headers = { "content-type": "text/html; charset=utf-8" };
            if (name === "Redirect") {
              // Spacje, znaki sterujące i spoza ASCII jako %XX, tak jak w backendzie Rust. Tabulator przeglądarka by usunęła, więc `/<tab>/inny.example` też prowadziłoby na inną stronę.
              const location = [...new TextEncoder().encode(res.to)].map((b) => b > 32 && b < 127 ? String.fromCharCode(b) : "%" + b.toString(16).toUpperCase().padStart(2, "0")).join("");
              return new Response("", { status, headers: { location } });
            }
            const body = res && res.body !== undefined ? (res.body instanceof $Html ? res.body.s : $disp(res.body)) : "";
            if (!$STATUS[name]) console.error($t(`[sowa] unknown response: ${$show(res)}`, `[sowa] nieznana odpowiedź: ${$show(res)}`));
            return new Response(r.method === "HEAD" ? null : body, { status, headers });
          } catch (e) {
            console.error($t(`[sowa] program error: ${e instanceof $TypeErr ? e.message : e.stack}`, `[sowa] błąd programu: ${e instanceof $TypeErr ? e.message : e.stack}`));
            return new Response($t("Program error.", "Błąd programu."), { status: 500, headers: { "content-type": "text/plain; charset=utf-8" } });
          } finally {
            console.log(`${r.method} ${url.pathname} → ${status} (${(performance.now() - t0).toFixed(1)} ms)`);
          }
        },
      });
      console.log(`Sowa: ${$t("server at", "serwer na")} http://${hostname === "0.0.0.0" ? "localhost" : hostname}:${server.port}`);
      return new Promise(() => {});
    },
  };
}

// Random: xoshiro256++ z ziarnem rozwiniętym przez SplitMix64, ten sam co w ttfx,
// więc przy tym samym seed obie implementacje losują te same liczby.
const $U64 = (1n << 64n) - 1n;
function $rotl64(x, k) { return ((x << k) | (x >> (64n - k))) & $U64; }
function $mkrandom(seed) {
  let sm = BigInt.asUintN(64, BigInt(seed ?? 0));
  const split = () => {
    sm = (sm + 0x9e3779b97f4a7c15n) & $U64;
    let z = sm;
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & $U64;
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & $U64;
    return z ^ (z >> 31n);
  };
  let [s0, s1, s2, s3] = seed === undefined ? crypto.getRandomValues(new BigUint64Array(4)) : [split(), split(), split(), split()];
  const next = () => {
    const r = ($rotl64((s0 + s3) & $U64, 23n) + s0) & $U64;
    const t = (s1 << 17n) & $U64;
    s2 ^= s0; s3 ^= s1; s1 ^= s2; s0 ^= s3; s2 ^= t;
    s3 = $rotl64(s3, 45n);
    return r;
  };
  const below = (n) => {
    const bits = Math.max(n === 1 ? 0 : (n - 1).toString(2).length, 1);
    const shift = BigInt(64 - bits);
    for (;;) { const r = Number(next() >> shift); if (r < n) return r; }
  };
  return {
    $cap: "Random",
    int(arg) {
      const lo = arg(0, "min"), hi = arg(1, "max");
      if (!Number.isInteger(lo) || !Number.isInteger(hi) || lo > hi) throw new $TypeErr($t(`random.int: empty range ${lo}..${hi}`, `random.int: pusty przedział ${lo}..${hi}`));
      return lo + below(hi - lo + 1);
    },
    choice(arg) {
      const xs = arg(0, "list");
      if (!Array.isArray(xs) || xs.length === 0) throw new $TypeErr($t(`random.choice: empty list`, `random.choice: pusta lista`));
      return xs[below(xs.length)];
    },
  };
}

// Terminal: całe stdin naraz i stdout z buforem; $run_main opróżnia bufor na końcu.
const $flushes = [];
function $mkterminal() {
  const fs = require("node:fs");
  let buf = [], size = 0;
  const flush = () => { if (size) { fs.writeSync(1, buf.join("")); buf = []; size = 0; } };
  $flushes.push(flush);
  return {
    $cap: "Terminal",
    async read() { return await Bun.stdin.text(); },
    write(arg) {
      const t = arg(0, "text");
      buf.push(t); size += t.length;
      if (size > 1 << 16) flush();
    },
    exit(arg) { flush(); process.exit(arg(0, "code")); },
  };
}

function $mkres(spec, root) {
  switch (spec.type) {
    case "Db": {
      const url = spec.url || "memory";
      if (url === "memory") return $mkdb(":memory:");
      if (url.startsWith("sqlite:")) {
        const p = url.slice("sqlite:".length);
        return $mkdb(p.startsWith("/") ? p : root + "/" + p);
      }
      throw new $TypeErr($t(`Db: unsupported address ${url} (only sqlite:file and memory)`, `Db: nieobsługiwany adres ${url} (tylko sqlite:plik i memory)`));
    }
    case "Clock": return $mkclock(spec.now);
    case "Http": return $mkhttp(spec);
    case "Mailer": return $mkmailer(spec);
    case "Server": return $mkserver(spec);
    case "Random": return $mkrandom(spec.seed ?? (spec.seed_env ? process.env[spec.seed_env] : undefined));
    case "Terminal": return $mkterminal();
  }
  throw new $TypeErr($t(`unknown resource ${spec.type}`, `nieznany zasób ${spec.type}`));
}

async function $run_main(main, names, specs, root) {
  const args = names.map((n) => $mkres(specs[n], root));
  try {
    await main(...args);
    for (const f of $flushes) f();
  } catch (e) {
    for (const f of $flushes) f();
    console.error($t(`program error: ${e instanceof $TypeErr ? e.message : e.stack}`, `błąd programu: ${e instanceof $TypeErr ? e.message : e.stack}`));
    process.exit(1);
  }
}

// ---------- testy ----------

function $check(v, src, line) {
  if (v !== true) throw new $Fail($t(`${src}\n    result: ${$show(v)}`, `${src}\n    wynik: ${$show(v)}`));
}
// Krok testu, który z definicji nic nie zwraca.
function $check_done(v, src, line) {
  if (v !== undefined) $check(v, src, line);
}
function $check_eq(a, b, src, line) {
  if (!$eq(a, b)) throw new $Fail($t(`${src}\n    left side:  ${$show(a)}\n    right side: ${$show(b)}`, `${src}\n    lewa strona:  ${$show(a)}\n    prawa strona: ${$show(b)}`));
}
function $check_is(a, d, neg, src, line) {
  if ($is(d, a) === neg) throw new $Fail($t(`${src}\n    value: ${$show(a)}`, `${src}\n    wartość: ${$show(a)}`));
}

function $rng(seed) {
  let s = seed >>> 0;
  const next = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  return {
    f: next,
    int: (lo, hi) => lo + Math.floor(next() * (hi - lo + 1)),
    pick: (a) => a[Math.floor(next() * a.length)],
  };
}
function $hash(s) {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.codePointAt(0), 16777619);
  return h >>> 0;
}

const $STR_POOL = ["", "a", "Usługa", "Zażółć gęślą jaźń", "<script>alert(1)</script>", "a&b", '"cudzysłów"', "'", " spacja ", "FV/2026/0001", "1234563218", "x".repeat(201)];
const $CHARS = "abcXYZ019 ąęłśżź<>&\"'/-.@";

function $rand_str(g, lo = 0, hi = 12) {
  const n = g.int(lo, hi);
  let s = "";
  for (let i = 0; i < n; i++) s += g.pick([...$CHARS]);
  return s;
}

// Mały generator tekstu z wyrażenia regularnego: znaki, klasy [...], \d, kwantyfikatory {n}, {n,}, {n,m}, ?, *, +.
function $gen_re(re, g) {
  let i = 0, out = "";
  if (re[i] === "^") i++;
  while (i < re.length) {
    if (re[i] === "$" && i === re.length - 1) break;
    let chars;
    if (re[i] === "[") {
      const j = re.indexOf("]", i);
      const body = re.slice(i + 1, j);
      chars = [];
      for (let k = 0; k < body.length; k++) {
        if (body[k + 1] === "-" && k + 2 < body.length) {
          for (let c = body.charCodeAt(k); c <= body.charCodeAt(k + 2); c++) chars.push(String.fromCharCode(c));
          k += 2;
        } else chars.push(body[k]);
      }
      i = j + 1;
    } else if (re[i] === "\\") {
      const c = re[i + 1];
      chars = c === "d" ? [..."0123456789"] : [c];
      i += 2;
    } else {
      chars = [re[i]];
      i++;
    }
    let lo = 1, hi = 1;
    const q = /^\{(\d+)(,(\d*))?\}/.exec(re.slice(i));
    if (q) {
      lo = +q[1];
      hi = q[2] ? (q[3] ? +q[3] : lo + 3) : lo;
      i += q[0].length;
    } else if (re[i] === "?") { lo = 0; hi = 1; i++; }
    else if (re[i] === "*") { lo = 0; hi = 4; i++; }
    else if (re[i] === "+") { lo = 1; hi = 4; i++; }
    const n = g.int(lo, hi);
    for (let k = 0; k < n; k++) out += g.pick(chars);
  }
  return out;
}

function $gen_base(d, g, h, depth) {
  const r = $resolve(d);
  if (r.k === "prim") {
    switch (r.n) {
      case "Int": {
        if (h.min !== undefined || h.max !== undefined) {
          const lo = h.min !== undefined ? Math.ceil(Number(h.min)) + (h.min_ex && Number.isInteger(Number(h.min)) ? 1 : 0) : Number(h.max) - 1000;
          const hi = h.max !== undefined ? Math.floor(Number(h.max)) - (h.max_ex && Number.isInteger(Number(h.max)) ? 1 : 0) : lo + 1000;
          return g.f() < 0.2 ? g.pick([lo, hi]) : g.int(lo, hi);
        }
        break;
      }
      case "Money": {
        if (h.min !== undefined || h.max !== undefined) {
          const lo = h.min !== undefined ? Number(h.min) : Number(h.max) - 1000;
          const hi = h.max !== undefined ? Number(h.max) : lo + 1000;
          const cents = g.int(Math.ceil(lo * 100), Math.floor(hi * 100));
          return $div(cents, $dec("100"));
        }
        break;
      }
      case "String": {
        if (h.re) return $gen_re(h.re, g);
        if (h.digits) {
          const n = h.len !== undefined ? h.len : g.int(1, 12);
          let s = "";
          for (let i = 0; i < n; i++) s += String(g.int(0, 9));
          return s;
        }
        if (h.email) return `${$rand_str(g, 1, 6).replace(/[\s@<>&"']/g, "") || "a"}@firma.pl`;
        if (h.prefix !== undefined) return h.prefix + $rand_str(g);
        if (h.len !== undefined || h.minlen !== undefined || h.maxlen !== undefined) {
          const lo = h.len ?? h.minlen ?? 0, hi = h.len ?? Math.min(h.maxlen ?? lo + 12, lo + 30);
          return g.f() < 0.3 ? g.pick($STR_POOL) : $rand_str(g, lo, hi);
        }
        break;
      }
    }
  }
  if (r.k === "list" && (h.len !== undefined || h.minlen !== undefined || h.maxlen !== undefined)) {
    const lo = h.len ?? h.minlen ?? 0, hi = h.len ?? Math.min(h.maxlen ?? lo + 3, lo + 3);
    const n = g.int(lo, hi);
    const out = [];
    for (let i = 0; i < n; i++) out.push($gen(r.e, g, depth + 1));
    return out;
  }
  return $gen(d, g, depth);
}

function $resolve(d) {
  for (let i = 0; i < 20; i++) {
    if (d.k === "ref") d = $lookup(d.n);
    else if (d.k === "named") d = d.d;
    else break;
  }
  return d;
}

function $gen(d, g, depth = 0) {
  switch (d.k) {
    case "prim":
      switch (d.n) {
        case "Int": return g.f() < 0.3 ? g.pick([0, 1, -1, 2, 7, 42, 100, 2026]) : g.int(-1000, 10000);
        case "Money": return g.f() < 0.3 ? $dec(g.pick(["0", "0.01", "1", "33.33", "100", "999999.99"])) : $div(g.int(-10000, 1000000), $dec("100"));
        case "String": return g.f() < 0.5 ? g.pick($STR_POOL) : $rand_str(g);
        case "Bool": return g.f() < 0.5;
        case "Html": return new $Html($esc($rand_str(g)));
        case "Date": { const y = g.int(2000, 2030), m = g.int(1, 12); return new $Date(y, m, g.int(1, 28)); }
        case "DateTime": { const y = g.int(2000, 2030), m = g.int(1, 12); return new $DateTime(y, m, g.int(1, 28), g.int(0, 23), g.int(0, 59), g.int(0, 59)); }
      }
      break;
    case "list": {
      const n = depth > 3 ? g.int(0, 1) : g.int(0, 4);
      const out = [];
      for (let i = 0; i < n; i++) out.push($gen(d.e, g, depth + 1));
      return out;
    }
    case "ref": return $gen($lookup(d.n), g, depth);
    case "named": return $gen(d.d, g, depth);
    case "rec": {
      const fs = {};
      for (const [f, fd] of d.f) fs[f] = $gen(fd, g, depth + 1);
      return $mk(d.n, fs);
    }
    case "var": {
      const fs = $VD[d.n];
      if (!fs) return $V[d.n];
      const o = {};
      for (const [f, fd] of fs) o[f] = $gen(fd, g, depth + 1);
      return $mkv(d.n, o);
    }
    case "union": return $gen(g.pick(d.a), g, depth);
    case "refine": {
      for (let i = 0; i < 2000; i++) {
        try {
          const x = $conform(d.b, $gen_base(d.b, g, d.h || {}, depth), "");
          if (d.c(x) === true) return x;
        } catch (e) {
          if (!(e instanceof $TypeErr)) throw e;
        }
      }
      throw new $TypeErr($t(`property: no random value of type ${d.src} was found`, `property: nie udało się wylosować wartości typu ${d.src}`));
    }
  }
  throw new $TypeErr($t(`property: cannot make a random value of type ${$tname(d)}`, `property: nie da się wylosować wartości typu ${$tname(d)}`));
}

function $test_res(spec) {
  const R = {};
  for (const n of Object.keys(spec)) R[n] = $mkres(spec[n], ".");
  return R;
}

function $explain(e) {
  if (e instanceof $Fail) return e.message;
  if (e instanceof $Ret) return $t(`try: the result is the error ${$show(e.v)}`, `try: wynik to błąd ${$show(e.v)}`);
  if (e instanceof $TypeErr) return $t(`program error: ${e.message}`, `błąd programu: ${e.message}`);
  return $t(`error: ${e && e.stack ? e.stack : e}`, `błąd: ${e && e.stack ? e.stack : e}`);
}

// Wartości parametrów jednego przypadku. Dla `hi: Int(value > lo)` pechowe lo może nie zostawić miejsca
// na hi, więc wtedy losujemy od pierwszego parametru.
function $gen_case(gens, g, vals) {
  let tries = 0;
  for (let i = 0; i < gens.length; i++) {
    const [n, type] = gens[i];
    try {
      vals[n] = $gen(type(vals), g);
    } catch (e) {
      if (i === 0 || tries++ >= 20) throw e;
      for (const k in vals) delete vals[k];
      i = -1;
    }
  }
}

async function $run_tests(tests, spec, quiet) {
  const passed = { example: 0, property: 0, proof: 0, doc: 0, test: 0 };
  const failed = [];
  for (const t of tests) {
    const where = `${t.file}:${t.line}`;
    if (t.kind === "property" || t.kind === "proof") {
      const g = $rng($hash(where));
      let ok = true;
      for (let i = 0; i < 100 && ok; i++) {
        let vals;
        try {
          vals = {};
          $gen_case(t.gens, g, vals);
          await t.run($test_res(spec), vals);
        } catch (e) {
          ok = false;
          const shown = vals ? Object.entries(vals).map(([k, x]) => `\n    ${k} = ${$show(x)}`).join("") : "";
          failed.push(`${where}: ${t.kind} ${t.src}\n    ${$t("case", "przypadek")} ${i + 1} ${$t("of", "ze")} 100:${shown}\n    ${$explain(e).replace(/\n/g, "\n    ")}`);
        }
      }
      if (ok) passed[t.kind]++;
    } else {
      try {
        await t.run($test_res(spec));
        passed[t.kind]++;
      } catch (e) {
        const what = { doc: $t("sowa block", "blok sowa"), test: `test ${t.src}` }[t.kind] ?? $t("example", "przykład");
        failed.push(`${where}: ${what}${t.fn ? " (" + t.fn + ")" : ""}\n    ${$explain(e)}`);
      }
    }
  }
  for (const f of failed) console.log(`${$t("FAIL", "BŁĄD")} ${f}\n`);
  const total = tests.length;
  const cases = $t("(100 cases each)", "(po 100 przypadków)");
  const proof = passed.proof ? `, proof: ${passed.proof} ${cases}` : "";
  const scenarios = tests.some((t) => t.kind === "test") ? `, ${$t("tests", "testy")}: ${passed.test}` : "";
  const summary = `${$t("examples", "przykłady")}: ${passed.example}, property: ${passed.property} ${cases}${proof}, ${$t("sowa blocks in docs/", "bloki sowa w docs/")}: ${passed.doc}${scenarios}`;
  if (failed.length) {
    console.log($t(`${failed.length} of ${total} tests fail. Passing: ${summary}`, `${failed.length} z ${total} testów nie przechodzi. Przechodzą: ${summary}`));
    process.exit(1);
  }
  console.log($t(`All tests pass (${total}): ${summary}`, `Wszystkie testy przechodzą (${total}): ${summary}`));
}
