// Runtime Sowy w JavaScripcie dla `sowa build --target js` (codegen_js.rs). Ma dawać to samo co runtime.rs,
// a zna tylko to, co jest tu: bez uprawnień oraz bez Float, Map i Bytes.
// Wartości: Int to liczba JS, Money to Dec (bigint ze skalą 20), String, Bool, Html, Date, DateTime,
// lista to tablica, rekord to {$r: "Nazwa", ...pola}, wariant to {$v: "Nazwa", ...pola}.

// ---------- błędy ----------

// return z bloku `or` i z `try`: łapie go najbliższa funkcja albo lambda.
class $Ret {
  constructor(v) { this.v = v; }
}
// Wartość niezgodna z typem: błąd programu.
class $TypeErr extends Error {}
const $FAIL = Symbol("fail");

// Komunikaty są po angielsku, a z SOWA_LANG=pl po polsku.
const $lang = globalThis.process?.env.SOWA_LANG ?? globalThis.document?.documentElement.lang;
const $t = (en, pl) => ($lang === "pl" ? pl : en);

// ---------- liczby ----------

const $SC = 20n;
const $S = 10n ** $SC;

// Zakres jak w Ruście: i128 z 20 miejscami po przecinku.
const $MAX = 2n ** 127n - 1n;

class Dec {
  constructor(m) {
    if (m > $MAX || m < -$MAX - 1n) throw new $TypeErr($t("amount out of range", "kwota poza zakresem"));
    this.m = m;
  }
}

function $dec(s) {
  const t = String(s).trim();
  const m = /^(-)?(\d+)(?:\.(\d+))?$/.exec(t);
  if (!m) throw new $TypeErr($t(`not an amount: ${JSON.stringify(t)}`, `to nie jest kwota: ${JSON.stringify(t)}`));
  if (BigInt(m[2]) >= $MAX / $S) throw new $TypeErr($t(`amount out of range: ${t}`, `kwota poza zakresem: ${t}`));
  const frac = (m[3] || "").slice(0, Number($SC)).padEnd(Number($SC), "0");
  const v = BigInt(m[2]) * $S + BigInt(frac || "0");
  return new Dec(m[1] ? -v : v);
}

function $isnum(x) { return typeof x === "number" || x instanceof Dec; }
function $D(x) {
  if (x instanceof Dec) return x;
  if (typeof x === "number") return new Dec(BigInt(x) * $S);
  throw new $TypeErr($t(`expected a number, found ${$show(x)}`, `oczekiwano liczby, jest ${$show(x)}`));
}
function $int(n) {
  if (!Number.isSafeInteger(n)) throw new $TypeErr($t(`number out of range for Int: ${n}`, `liczba poza zakresem Int: ${n}`));
  return n;
}

// Zaokrąglenie połówek od zera do `places` miejsc.
function $round_dec(d, places) {
  const unit = 10n ** ($SC - BigInt(Math.min(Math.max(places, 0), 20)));
  const neg = d.m < 0n;
  const a = neg ? -d.m : d.m;
  let q = a / unit;
  if ((a % unit) * 2n >= unit) q += 1n;
  const r = q * unit;
  return new Dec(neg ? -r : r);
}

function $dec_text(d, min_places, max_places) {
  let x = d;
  if (max_places !== undefined) x = $round_dec(d, max_places);
  const neg = x.m < 0n;
  const a = neg ? -x.m : x.m;
  const ip = a / $S;
  let fp = (a % $S).toString().padStart(Number($SC), "0");
  if (max_places !== undefined) fp = fp.slice(0, max_places);
  fp = fp.replace(/0+$/, "");
  while (fp.length < min_places) fp += "0";
  const s = ip.toString() + (fp ? "." + fp : "");
  return (neg && /[1-9]/.test(s) ? "-" : "") + s;
}

function $add(a, b) {
  if (typeof a === "string" && typeof b === "string") return a + b;
  if (Array.isArray(a) && Array.isArray(b)) return [...a, ...b];
  if (typeof a === "number" && typeof b === "number") return $int(a + b);
  if ($isnum(a) && $isnum(b)) return new Dec($D(a).m + $D(b).m);
  throw new $TypeErr($t(`cannot add ${$show(a)} and ${$show(b)}`, `nie da się dodać ${$show(a)} i ${$show(b)}`));
}
function $sub(a, b) {
  if (typeof a === "number" && typeof b === "number") return $int(a - b);
  if ($isnum(a) && $isnum(b)) return new Dec($D(a).m - $D(b).m);
  throw new $TypeErr($t(`cannot subtract ${$show(b)} from ${$show(a)}`, `nie da się odjąć ${$show(b)} od ${$show(a)}`));
}
function $mul(a, b) {
  if (typeof a === "number" && typeof b === "number") return $int(a * b);
  if ($isnum(a) && $isnum(b)) return new Dec(($D(a).m * $D(b).m) / $S);
  throw new $TypeErr($t(`cannot multiply ${$show(a)} and ${$show(b)}`, `nie da się pomnożyć ${$show(a)} i ${$show(b)}`));
}
function $div(a, b) {
  if (typeof a === "number" && typeof b === "number") {
    if (b === 0) throw new $TypeErr($t("division by zero", "dzielenie przez zero"));
    return Math.trunc(a / b);
  }
  if ($isnum(a) && $isnum(b)) {
    const d = $D(b).m;
    if (d === 0n) throw new $TypeErr($t("division by zero", "dzielenie przez zero"));
    return new Dec(($D(a).m * $S) / d);
  }
  throw new $TypeErr($t(`cannot divide ${$show(a)} by ${$show(b)}`, `nie da się podzielić ${$show(a)} przez ${$show(b)}`));
}
function $mod(a, b) {
  if (typeof a === "number" && typeof b === "number" && b !== 0) return a % b;
  throw new $TypeErr($t(`remainder works only on Int: ${$show(a)} % ${$show(b)}`, `reszta z dzielenia tylko dla Int: ${$show(a)} % ${$show(b)}`));
}
function $neg(a) {
  if (typeof a === "number") return -a;
  if (a instanceof Dec) return new Dec(-a.m);
  throw new $TypeErr($t(`cannot negate ${$show(a)}`, `nie da się zanegować ${$show(a)}`));
}

// ---------- daty ----------

class $Date {
  constructor(y, m, d) { this.y = y; this.m = m; this.d = d; }
  key() { return this.y * 10000 + this.m * 100 + this.d; }
}
class $DateTime {
  constructor(y, mo, d, h, mi, s) { Object.assign(this, { y, mo, d, h, mi, s }); }
  key() { return ((((this.y * 100 + this.mo) * 100 + this.d) * 100 + this.h) * 100 + this.mi) * 100 + this.s; }
}
const $p2 = (n) => String(n).padStart(2, "0");
function $date_text(d) { return `${String(d.y).padStart(4, "0")}-${$p2(d.m)}-${$p2(d.d)}`; }
function $dt_text(t, sep) { return `${String(t.y).padStart(4, "0")}-${$p2(t.mo)}-${$p2(t.d)}${sep}${$p2(t.h)}:${$p2(t.mi)}:${$p2(t.s)}`; }
function $valid_date(y, m, d) {
  if (m < 1 || m > 12 || d < 1) return false;
  return d <= new Date(Date.UTC(y, m, 0)).getUTCDate();
}
function $parse_date(s) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (!m || !$valid_date(+m[1], +m[2], +m[3])) throw new $TypeErr($t(`not a date: ${JSON.stringify(s)}`, `to nie jest data: ${JSON.stringify(s)}`));
  return new $Date(+m[1], +m[2], +m[3]);
}
function $parse_dt(s) {
  const m = /^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}):(\d{2})(?::(\d{2}))?$/.exec(s);
  if (!m || !$valid_date(+m[1], +m[2], +m[3]) || +m[4] > 23 || +m[5] > 59 || +(m[6] || 0) > 59)
    throw new $TypeErr($t(`not a date with time: ${JSON.stringify(s)}`, `to nie jest data z godziną: ${JSON.stringify(s)}`));
  return new $DateTime(+m[1], +m[2], +m[3], +m[4], +m[5], +(m[6] || 0));
}

// ---------- Html ----------

class $Html {
  constructor(s) { this.s = s; }
}
function $raw(s) { return new $Html(s); }
function $esc(s) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}
function $html_part(x) {
  if (x instanceof $Html) return x.s;
  if (Array.isArray(x)) return x.map($html_part).join("");
  return $esc($disp(x));
}
// Atrybut w cudzysłowie, adres i całe atrybuty: jak html_attr, html_url i html_tag w runtime.rs.
function $html_attr(x) {
  if (Array.isArray(x)) return x.map($html_attr).join("");
  return x instanceof $Html ? x.s.split("&").map($esc).join("&") : $esc($disp(x));
}
function $html_url(x) {
  if (Array.isArray(x)) return x.map($html_url).join("");
  const scheme = /^([^/?#:]*):/.exec($disp(x));
  const ok = !scheme || /^(https?|mailto|tel)$/i.test(scheme[1].replace(/[\0- ]/g, ""));
  return ok ? $html_attr(x) : "about:invalid";
}
function $html_tag(x, before) {
  if (Array.isArray(x)) return x.reduce((out, y) => out + $html_tag(y, before + out), "");
  if (!(x instanceof $Html)) throw new $TypeErr($t(`only Html with attributes can go in an html"..." tag, e.g. html" checked", not ${$show(x)}`, `w tagu html"..." można wstawić tylko Html z atrybutami, np. html" checked", a jest ${$show(x)}`));
  const why = $wrong_attrs(x.s);
  if (why) throw new $TypeErr($t(`cannot put ${$show(x)} in an html"..." tag: ${why}`, `w tagu html"..." nie można wstawić ${$show(x)}: ${why}`));
  return (/^[^ \t\n\f\r]/.test(x.s) && /[^ \t\n\f\r]$/.test(before) ? " " : "") + x.s;
}
function $wrong_attrs(h) {
  const trim = (s) => s.replace(/^[ \t\n\f\r]+/, "");
  let s = trim(h);
  while (s) {
    const name = /^[A-Za-z0-9_-]*/.exec(s)[0];
    let rest = s.slice(name.length);
    if (/^(on|hx-on)|^(href|src|action|formaction|data|srcdoc)$/i.test(name)) return $t(`attribute ${name} must be written directly in the tag`, `atrybut ${name} musi stać wprost w tagu`);
    if (rest[0] === "=") {
      const value = /^=("[^"<>]*"|'[^'<>]*')/.exec(rest);
      if (!value) return $t(`the value of attribute ${name} must be in quotes`, `wartość atrybutu ${name} musi stać w cudzysłowie`);
      rest = rest.slice(value[0].length);
    }
    s = trim(rest);
    if (!name || (s && s.length === rest.length)) return $t("these are not attributes", "to nie są atrybuty");
  }
  return "";
}
function $html(parts) { return new $Html(parts.reduce((out, [put, x]) => out + put(x, out), "")); }

// ---------- wyświetlanie ----------

// Nazwa bez nazwy biblioteki: `Pln` dla `slownie.Pln`. Taka jest w to_string i w JSON-ie.
const $own = (n) => n.slice(n.lastIndexOf(".") + 1);

// to_string: tekst dla człowieka.
function $disp(x) {
  if (typeof x === "string") return x;
  if (typeof x === "number" || typeof x === "boolean") return String(x);
  if (x instanceof Dec) return $dec_text(x, 2, 2);
  if (x instanceof $Date) return $date_text(x);
  if (x instanceof $DateTime) return $dt_text(x, " ");
  if (x instanceof $Html) return x.s;
  return $show(x, $own);
}

// Zapis wartości w komunikatach: jak w kodzie Sowy. `safe`: bez wartości pól typu Secret.
function $show(x, own = (n) => n, safe = false) {
  if (x === undefined) return $t("(no value)", "(brak wartości)");
  if (x === null) return "null";
  if (typeof x === "string") return JSON.stringify(x);
  if (typeof x === "number" || typeof x === "boolean") return String(x);
  if (x instanceof Dec) return $dec_text(x, 2);
  if (x instanceof $Date) return $date_text(x);
  if (x instanceof $DateTime) return $dt_text(x, "T");
  if (x instanceof $Html) return `html${JSON.stringify(x.s)}`;
  if (Array.isArray(x)) return `[${x.map((y) => $show(y, own, safe)).join(", ")}]`;
  if (typeof x === "function") return $t("(function)", "(funkcja)");
  const name = x.$r || x.$v;
  if (name) {
    const fs = Object.keys(x).filter((k) => k[0] !== "$");
    if (fs.length === 0) return own(name);
    return `${own(name)}(${fs.map((k) => `${k}: ${safe && $is_text(x[k]) && $secret_field(x, k) ? "…" : $show(x[k], own, safe)}`).join(", ")})`;
  }
  return String(x);
}

// ---------- porównania ----------

function $eq(a, b) {
  if (a === b) return true;
  if ($isnum(a) && $isnum(b)) return $D(a).m === $D(b).m;
  if (a instanceof $Date && b instanceof $Date) return a.key() === b.key();
  if (a instanceof $DateTime && b instanceof $DateTime) return a.key() === b.key();
  if (a instanceof $Html && b instanceof $Html) return a.s === b.s;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => $eq(x, b[i]));
  if (a && b && typeof a === "object" && typeof b === "object" && (a.$r || a.$v)) {
    if (a.$r !== b.$r || a.$v !== b.$v) return false;
    const ka = Object.keys(a), kb = Object.keys(b);
    return ka.length === kb.length && ka.every((k) => $eq(a[k], b[k]));
  }
  return false;
}

// Kolejność znaków jak w Ruście. Znak spoza podstawowych 65536 to w JavaScripcie dwie jednostki od D800 do DFFF,
// a jest większy także od znaków od E000.
function $cmp_text(a, b) {
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) {
    const x = a.charCodeAt(i), y = b.charCodeAt(i);
    if (x === y) continue;
    const [p, q] = [x, y].map((c) => c >= 0xd800 && c < 0xe000);
    return p === q ? Math.sign(x - y) : p ? 1 : -1;
  }
  return Math.sign(a.length - b.length);
}
function $cmp(a, b) {
  if (typeof a === "number" && typeof b === "number") return a < b ? -1 : a > b ? 1 : 0;
  if ($isnum(a) && $isnum(b)) {
    const x = $D(a).m, y = $D(b).m;
    return x < y ? -1 : x > y ? 1 : 0;
  }
  if (typeof a === "string" && typeof b === "string") return $cmp_text(a, b);
  if ((a instanceof $Date && b instanceof $Date) || (a instanceof $DateTime && b instanceof $DateTime)) {
    return Math.sign(a.key() - b.key());
  }
  throw new $TypeErr($t(`cannot compare ${$show(a)} and ${$show(b)}`, `nie da się porównać ${$show(a)} i ${$show(b)}`));
}

function $bool(x) {
  if (typeof x !== "boolean") throw new $TypeErr($t(`expected Bool, found ${$show(x)}`, `oczekiwano Bool, jest ${$show(x)}`));
  return x;
}
function $iter(x) {
  if (!Array.isArray(x)) throw new $TypeErr($t(`for works on a list, not on ${$show(x)}`, `for działa na liście, a dostał ${$show(x)}`));
  return x;
}

// ---------- typy w runtime ----------

const $P = {
  Int: { k: "prim", n: "Int" },
  Money: { k: "prim", n: "Money" },
  String: { k: "prim", n: "String" },
  Bool: { k: "prim", n: "Bool" },
  Html: { k: "prim", n: "Html" },
  Date: { k: "prim", n: "Date" },
  DateTime: { k: "prim", n: "DateTime" },
  Any: { k: "any" },
};
const $list = (e) => ({ k: "list", e });
const $ref = (n) => ({ k: "ref", n });
const $var = (n) => ({ k: "var", n });
const $union = (a) => ({ k: "union", a });
const $refine = (b, c, src) => ({ k: "refine", b, c, src });
const $rec = (n, f) => ({ k: "rec", n, f });
const $named = (n, d) => ({ k: "named", n, d });

const $T = {};
const $VD = {};
const $V = {};

$T.Secret = $named("Secret", $P.String);
$T.HttpRequest = $rec("HttpRequest", [["method", $ref("Method")], ["path", $P.String], ["body", $P.String]]);
$T.HttpResponse = $rec("HttpResponse", [["status", $P.Int], ["body", $P.String]]);
$T.Method = $named("Method", $union(["Get", "Post", "Put", "Patch", "Delete"].map($var)));
$T.MailError = $named("MailError", $union(["MailRejected", "MailTimeout"].map($var)));
for (const n of ["Get", "Post", "Put", "Patch", "Delete", "HttpError", "DbError", "NoRow", "NotANumber", "Sent", "MailRejected", "MailTimeout", "NoField", "NoValue"]) $VD[n] = null;

function $init_variants() {
  for (const n of Object.keys($VD)) if ($VD[n] === null) $V[n] = Object.freeze({ $v: n });
}

function $lookup(n) {
  const d = $T[n];
  if (!d) throw new $TypeErr($t(`unknown type ${n}`, `nieznany typ ${n}`));
  return d;
}

function $tname(d) {
  switch (d.k) {
    case "any": return "Any";
    case "prim": return d.n;
    case "list": return `List<${$tname(d.e)}>`;
    case "ref": case "var": case "rec": case "named": return d.n;
    case "union": return d.a.map($tname).join(" | ");
    case "refine": return d.src;
  }
  return "?";
}

function $prim_is(n, v) {
  switch (n) {
    case "Int": return Number.isInteger(v);
    case "Money": return v instanceof Dec || Number.isInteger(v);
    case "String": return typeof v === "string";
    case "Bool": return typeof v === "boolean";
    case "Html": return v instanceof $Html;
    case "Date": return v instanceof $Date;
    case "DateTime": return v instanceof $DateTime;
  }
  return false;
}

// `is` i dopasowanie w match.
function $is(d, v) {
  switch (d.k) {
    case "any": return true;
    case "prim": return $prim_is(d.n, v);
    case "list": return Array.isArray(v) && v.every((x) => $is(d.e, x));
    case "ref": return $is($lookup(d.n), v);
    case "named": return $is(d.d, v);
    case "rec": return !!v && v.$r === d.n;
    case "var": return !!v && v.$v === d.n;
    case "union": return d.a.some((a) => $is(a, v));
    case "refine": {
      if (!$is(d.b, v)) return false;
      try { return d.c($conform(d.b, v, "")) === true; } catch (e) { if (e instanceof $TypeErr) return false; throw e; }
    }
  }
  return false;
}

// Czy to typ oparty na Secret: błąd nie pokazuje jego wartości. Typ może zawierać sam siebie, więc do każdej nazwy
// zagląda raz.
function $secret(d, seen = new Set()) {
  switch (d.k) {
    case "ref":
      if (d.n === "Secret") return true;
      if (seen.has(d.n) || !$T[d.n]) return false;
      seen.add(d.n);
      return $secret($T[d.n], seen);
    case "named": return d.n === "Secret" || $secret(d.d, seen);
    case "list": return $secret(d.e, seen);
    case "refine": return $secret(d.b, seen);
    case "union": return d.a.some((a) => $secret(a, seen));
  }
  return false;
}
const $is_text = (x) => typeof x === "string" || (Array.isArray(x) && x.some($is_text));
function $secret_field(x, field) {
  const fs = x.$r ? $T[x.$r]?.f : $VD[x.$v];
  return !!fs && fs.some(([f, d]) => f === field && $secret(d));
}
const $show_safe = (x) => $show(x, undefined, true);
// Wartość w błędzie, sprawdzana z typem d.
const $show_as = (d, v) => ($is_text(v) && $secret(d) ? "…" : $show_safe(v));

// Sprawdza wartość z typem i zwraca ją po zamianie Int na Money. Rzuca błąd programu.
function $conform(d, v, what) {
  const fail = (why) => {
    // „f: parameter x” stoi w programie, a program jest ten sam w obu językach.
    const at = what && $t(what, what.replace(": parameter ", ": parametr "));
    throw new $TypeErr(`${at ? at + ": " : ""}${$show_as(d, v)} ${$t("is not", "nie jest")} ${$tname(d)}${why ? " (" + why + ")" : ""}`);
  };
  switch (d.k) {
    case "any": return v;
    case "prim":
      if (!$prim_is(d.n, v)) fail();
      if (d.n === "Money") return $D(v);
      return v;
    case "list":
      if (!Array.isArray(v)) fail();
      return v.map((x, i) => $conform(d.e, x, `${what}[${i}]`));
    case "ref": return $conform($lookup(d.n), v, what);
    case "named":
    case "union": {
      const x = $fits(d, v);
      if (x === $FAIL) fail();
      return x;
    }
    case "rec": if (!v || v.$r !== d.n) fail(); return v;
    case "var": if (!v || v.$v !== d.n) fail(); return v;
    case "refine": {
      const x = $conform(d.b, v, what);
      if (d.c(x) !== true) fail($t("condition", "warunek"));
      return x;
    }
  }
  fail();
}

// To samo sprawdzenie bez komunikatu: $FAIL, gdy wartość nie pasuje. Unia próbuje wariantów po kolei,
// a komunikat zawiera całą wartość, więc składany przy każdej próbie kosztowałby tyle, ile ma ona danych.
function $fits(d, v) {
  switch (d.k) {
    case "any": return v;
    case "prim":
      if (!$prim_is(d.n, v)) return $FAIL;
      return d.n === "Money" ? $D(v) : v;
    case "list": {
      if (!Array.isArray(v)) return $FAIL;
      const out = [];
      for (const x of v) {
        const y = $fits(d.e, x);
        if (y === $FAIL) return $FAIL;
        out.push(y);
      }
      return out;
    }
    case "ref":
      try { d = $lookup(d.n); } catch (e) { if (e instanceof $TypeErr) return $FAIL; throw e; }
      return $fits(d, v);
    case "named": return $fits(d.d, v);
    case "rec": return v && v.$r === d.n ? v : $FAIL;
    case "var": return v && v.$v === d.n ? v : $FAIL;
    case "union":
      for (const a of d.a) {
        const x = $fits(a, v);
        if (x !== $FAIL) return x;
      }
      return $FAIL;
    case "refine": {
      const x = $fits(d.b, v);
      if (x === $FAIL) return $FAIL;
      try { return d.c(x) === true ? x : $FAIL; } catch (e) { if (e instanceof $TypeErr) return $FAIL; throw e; }
    }
  }
  return $FAIL;
}

function $as(d, v) {
  try {
    if (typeof v === "string") {
      const r = $target_rec(d);
      if (r) {
        const json = /^(?:(?!\ufeff)[\s\x85])*[{[]/.test(v);
        return $conform(d, json ? $from_json(r, $jparse(v), "json") : $from_json(r, $form_parse(v), "form"), "");
      }
    }
    return $conform(d, v, "");
  } catch (e) {
    if (e instanceof $TypeErr) return $FAIL;
    throw e;
  }
}
function $as_strict(d, v, src) {
  const r = $as(d, v);
  if (r === $FAIL) throw new $TypeErr($t(`${$show_as(d, v)} as ${src}: the value does not fit the type`, `${$show_as(d, v)} as ${src}: wartość nie pasuje do typu`));
  return r;
}
// Rekord, na który `as` zamienia tekst (przez zawężenia i nazwy typów).
function $target_rec(d) {
  for (let i = 0; i < 20; i++) {
    if (d.k === "ref") d = $lookup(d.n);
    else if (d.k === "named") d = d.d;
    else if (d.k === "refine") d = d.b;
    else break;
  }
  return d.k === "rec" ? d : null;
}

function $mk(n, fields) {
  const d = $lookup(n);
  const out = { $r: n };
  for (const [f, fd] of d.f) {
    if (!(f in fields)) throw new $TypeErr($t(`${n}: missing field ${f}`, `${n}: brak pola ${f}`));
    out[f] = $conform(fd, fields[f], `${n}.${f}`);
  }
  for (const k of Object.keys(fields)) if (!d.f.some(([f]) => f === k)) throw new $TypeErr($t(`${n} has no field ${k}`, `${n} nie ma pola ${k}`));
  return out;
}
function $mkv(n, fields) {
  const fs = $VD[n];
  if (!fs) throw new $TypeErr($t(`${n} has no fields`, `${n} nie ma pól`));
  const out = { $v: n };
  for (const [f, fd] of fs) {
    if (!(f in fields)) throw new $TypeErr($t(`${n}: missing field ${f}`, `${n}: brak pola ${f}`));
    out[f] = $conform(fd, fields[f], `${n}.${f}`);
  }
  for (const k of Object.keys(fields)) if (!fs.some(([f]) => f === k)) throw new $TypeErr($t(`${n} has no field ${k}`, `${n} nie ma pola ${k}`));
  return out;
}
function $fields_of(v) {
  const o = {};
  for (const k of Object.keys(v)) if (k[0] !== "$") o[k] = v[k];
  return o;
}
function $with(v, upd) {
  if (v && v.$r) return $mk(v.$r, { ...$fields_of(v), ...upd });
  if (v && v.$v) return $mkv(v.$v, { ...$fields_of(v), ...upd });
  throw new $TypeErr($t(`with works on a record, not on ${$show(v)}`, `with działa na rekordzie, a dostał ${$show(v)}`));
}

function $f(o, name) {
  if (o instanceof $Date) {
    const m = { year: o.y, month: o.m, day: o.d }[name];
    if (m !== undefined) return m;
  } else if (o instanceof $DateTime) {
    const m = { year: o.y, month: o.mo, day: o.d, hour: o.h, minute: o.mi, second: o.s }[name];
    if (m !== undefined) return m;
  } else if (o && typeof o === "object" && name[0] !== "$" && Object.prototype.hasOwnProperty.call(o, name)) {
    return o[name];
  }
  throw new $TypeErr($t(`${$show(o)} has no field ${name}`, `${$show(o)} nie ma pola ${name}`));
}

function $isv(v, n) { return !!v && v.$v === n; }
function $try(v, rest) {
  if ($is(rest, v)) throw new $Ret(v);
  return v;
}
// Wyjście z lambdy przez `return` w wyrażeniu albo `try`.
function $leave(e) {
  if (!(e instanceof $Ret)) throw e;
  return e.v;
}
function $nomatch(vals, file, line) {
  throw new $TypeErr($t(`${file}:${line}: match has no branch for ${vals.map($show_safe).join(", ")}`, `${file}:${line}: match bez pasującej gałęzi dla ${vals.map($show_safe).join(", ")}`));
}
function $orblock_end() {
  throw new $TypeErr($t("the block after `or` must end with return", "blok po `or` musi zakończyć się return"));
}

// ---------- JSON i formularze ----------

class $JNum {
  constructor(t) { this.t = t; }
}

const $no_field = () => new $TypeErr($t("NoField can be written as JSON only as a field of a record or variant", "NoField da się zapisać w JSON tylko jako pole rekordu albo wariantu"));
function $json(x) {
  if (typeof x === "string") return JSON.stringify(x);
  if (typeof x === "number" || typeof x === "boolean") return String(x);
  if (x instanceof Dec) return $dec_text(x, 2);
  if (x instanceof $Date) return JSON.stringify($date_text(x));
  if (x instanceof $DateTime) return JSON.stringify($dt_text(x, "T"));
  if (x instanceof $Html) return JSON.stringify(x.s);
  if (Array.isArray(x)) return `[${x.map($json).join(",")}]`;
  if ($isv(x, "NoValue")) return "null";
  if ($isv(x, "NoField")) throw $no_field();
  if (x && (x.$r || x.$v)) {
    const fs = Object.entries($fields_of(x));
    if (x.$v && fs.length === 0) return JSON.stringify($own(x.$v));
    const all = fs.filter(([, v]) => !$isv(v, "NoField")).map(([k, v]) => `${JSON.stringify(k)}:${$json(v)}`);
    if (x.$v) all.unshift(`"$v":${JSON.stringify($own(x.$v))}`);
    return `{${all.join(",")}}`;
  }
  throw new $TypeErr($t(`cannot be written as JSON: ${$show(x)}`, `nie da się zapisać w JSON: ${$show(x)}`));
}

// Tyle samo poziomów czyta runtime.rs.
const $DEPTH = 1000;
function $deep(n) {
  if (n > $DEPTH) throw new $TypeErr($t(`the data has more than ${$DEPTH} levels of nesting`, `dane mają więcej niż ${$DEPTH} poziomów zagnieżdżenia`));
}

// JSON z liczbami jako tekst, żeby kwoty nie traciły groszy.
function $jparse(s) {
  let i = 0;
  const bad = () => { throw new $TypeErr($t(`invalid JSON at position ${i}`, `niepoprawny JSON na pozycji ${i}`)); };
  const number = /-?(?:0(?!\d)|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/y;
  const ws = () => { while (i < s.length && " \t\r\n".includes(s[i])) i++; };
  const val = (deep) => {
    ws();
    const c = s[i];
    if (c === "{" || c === "[") $deep(deep);
    if (c === "{") {
      i++; const o = Object.create(null); ws();
      if (s[i] === "}") { i++; return o; }
      for (;;) {
        ws(); if (s[i] !== '"') bad();
        const k = str(); ws(); if (s[i] !== ":") bad(); i++;
        o[k] = val(deep + 1); ws();
        if (s[i] === ",") { i++; continue; }
        if (s[i] === "}") { i++; return o; }
        bad();
      }
    }
    if (c === "[") {
      i++; const a = []; ws();
      if (s[i] === "]") { i++; return a; }
      for (;;) {
        a.push(val(deep + 1)); ws();
        if (s[i] === ",") { i++; continue; }
        if (s[i] === "]") { i++; return a; }
        bad();
      }
    }
    if (c === '"') return str();
    number.lastIndex = i;
    const m = number.exec(s);
    if (m) { i += m[0].length; return new $JNum(m[0]); }
    for (const [w, v] of [["true", true], ["false", false], ["null", null]]) {
      if (s.startsWith(w, i)) { i += w.length; return v; }
    }
    bad();
  };
  const str = () => {
    let j = i + 1;
    while (j < s.length && s[j] !== '"') j += s[j] === "\\" ? 2 : 1;
    if (j >= s.length) bad();
    let r;
    try { r = JSON.parse(s.slice(i, j + 1)); } catch { bad(); }
    i = j + 1;
    return r.toWellFormed();
  };
  const v = val(1); ws();
  if (i !== s.length) bad();
  return v;
}

// buyer_name=Firma&lines[0].name=Usługa → {buyer_name: "Firma", lines: [{name: "Usługa"}]}
// Obiekty bez prototypu, bo klucz `__proto__` z adresu strony zmieniałby inaczej wszystkie obiekty.
function $form_parse(s) {
  if (s && !s.includes("=")) throw new $TypeErr($t("the text is neither JSON nor a form", "tekst nie jest JSON-em ani formularzem"));
  const root = Object.create(null);
  const dec = (x) => {
    try { return decodeURIComponent(x.replace(/\+/g, " ")); } catch { throw new $TypeErr($t("invalid form encoding", "niepoprawne kodowanie formularza")); }
  };
  for (const pair of s.split("&")) {
    if (!pair) continue;
    const eq = pair.indexOf("=");
    const key = dec(eq < 0 ? pair : pair.slice(0, eq));
    const value = eq < 0 ? "" : dec(pair.slice(eq + 1));
    const path = [];
    for (const m of key.matchAll(/([^.[\]]+)|\[(\d+)\]/g)) path.push(m[1] ?? (m[2].replace(/^0+(?=.)/, "")));
    if (path.length === 0) continue;
    $deep(path.length);
    let o = root;
    for (let k = 0; k < path.length - 1; k++) {
      const p = path[k];
      if (o[p] === undefined || typeof o[p] !== "object") o[p] = Object.create(null);
      o = o[p];
    }
    o[path[path.length - 1]] = value;
  }
  return root;
}

// Lista z JSON-a to tylko `[...]`. Lista z formularza to obiekt z kluczami 0, 1, ...
function $as_array(j, mode) {
  if (Array.isArray(j)) return j;
  if (mode === "form" && j && typeof j === "object" && !(j instanceof $JNum)) {
    const ks = Object.keys(j);
    if (ks.every((k) => /^\d+$/.test(k))) return ks.sort((a, b) => a - b).map((k) => j[k]);
  }
  return null;
}

function $from_json(d, j, mode) {
  const bad = () => { throw new $TypeErr($t(`the data does not fit ${$tname(d)}: ${$j_text(j)}`, `dane nie pasują do ${$tname(d)}: ${$j_text(j)}`)); };
  switch (d.k) {
    case "any": return j;
    case "prim": {
      const text = j instanceof $JNum ? j.t : typeof j === "number" ? String(j) : typeof j === "string" && mode === "form" ? j : null;
      switch (d.n) {
        case "Int":
          if (text !== null && /^-?\d+$/.test(text)) return $int(Number(text));
          bad();
        case "Money":
          if (text !== null || typeof j === "string") return $dec(text ?? j);
          bad();
        case "String": if (typeof j === "string") return j; bad();
        case "Bool": if (typeof j === "boolean") return j; bad();
        case "Date": if (typeof j === "string") return $parse_date(j); bad();
        case "DateTime": if (typeof j === "string") return $parse_dt(j); bad();
        case "Html": bad();
      }
      bad();
    }
    case "list": {
      const a = $as_array(j, mode);
      if (!a) bad();
      return a.map((x) => $from_json(d.e, x, mode));
    }
    case "ref": return $from_json($lookup(d.n), j, mode);
    case "named": return $from_json(d.d, j, mode);
    case "refine": return $conform(d, $from_json(d.b, j, mode), "");
    case "rec": {
      if (!j || typeof j !== "object" || Array.isArray(j) || j instanceof $JNum) bad();
      return $mk(d.n, $read_fields(d.n, d.f, j, mode));
    }
    case "var": {
      const fs = $VD[d.n];
      if (!fs) { if (d.n === "NoValue" ? j === null : j === $own(d.n) && j !== "NoField") return $V[d.n]; bad(); }
      if (!j || j.$v !== $own(d.n)) bad();
      return $mkv(d.n, $read_fields(d.n, fs, j, mode));
    }
    case "union":
      for (const a of d.a) {
        try { return $from_json(a, j, mode); } catch (e) { if (!(e instanceof $TypeErr)) throw e; }
      }
      bad();
  }
  bad();
}
// Początek danych w komunikacie.
function $j_text(j) {
  const text = (x) => {
    if (x instanceof $JNum) return x.t;
    if (Array.isArray(x)) return `[${x.map(text).join(",")}]`;
    if (x === null || typeof x !== "object") return JSON.stringify(x) ?? "null";
    return `{${Object.entries(x).filter(([, y]) => y !== undefined).map(([k, y]) => `${JSON.stringify(k)}:${text(y)}`).join(",")}}`;
  };
  const t = text(j);
  return t.length > 200 ? `${t.slice(0, 200)}…` : t;
}
// Pole, którego nie ma w danych, to NoField albo NoValue, jeśli typ je dopuszcza, a inaczej błąd. Lista jest wtedy
// pusta tylko w formularzu, który pustej listy nie umie zapisać.
function $read_fields(n, fs, j, mode) {
  const out = {};
  for (const [f, fd] of fs) {
    const x = Object.hasOwn(j, f) ? j[f] : undefined;
    const none = x === undefined && ["NoField", "NoValue"].find((n) => $allows(fd, n));
    if (x !== undefined) out[f] = $from_json(fd, x, mode);
    else if (none) out[f] = $V[none];
    else if (mode === "form" && $target_list(fd)) out[f] = $conform(fd, [], f);
    else throw new $TypeErr($t(`${n}: missing field ${f}`, `${n}: brak pola ${f}`));
  }
  return out;
}
// Czy typ dopuszcza wariant n.
function $allows(d, n) {
  if (d.k === "ref") return $allows($lookup(d.n), n);
  if (d.k === "named") return $allows(d.d, n);
  if (d.k === "refine") return $allows(d.b, n);
  return d.k === "union" ? d.a.some((a) => $allows(a, n)) : d.k === "var" && d.n === n;
}
function $target_list(d) {
  for (let i = 0; i < 20; i++) {
    if (d.k === "ref") d = $lookup(d.n);
    else if (d.k === "named") d = d.d;
    else if (d.k === "refine") d = d.b;
    else break;
  }
  return d.k === "list";
}

// ---------- funkcje wbudowane ----------

// Odstępy jak w Ruście: także U+0085, a przy liczbach bez U+FEFF.
const $trim = (s) => (s.includes("\x85") ? s.replace(/^[\s\x85]+|[\s\x85]+$/g, "") : s.trim());
const $number = (s) => (s.includes("\ufeff") ? "" : $trim(s));

const $b = {
  segments: (p) => p.split("/").filter((s) => s !== ""),
  parse_int: (s) => {
    const t = $number(s);
    if (!/^-?\d+$/.test(t) || !Number.isSafeInteger(Number(t))) return $V.NotANumber;
    return Number(t);
  },
  parse_money: (s) => {
    const t = $number(s).replace(",", ".");
    if (!/^-?\d+(\.\d+)?$/.test(t)) return $V.NotANumber;
    // Ten sam zakres co w Ruście: i128 z 20 miejscami po przecinku.
    if (BigInt(t.replace(/^-|\..*/g, "")) >= 1701411834604692317n) return $V.NotANumber;
    return $dec(t);
  },
  to_string: (x) => $disp(x),
  to_json: (x) => $json(x),
  round: (x, places) => (x instanceof Dec ? $round_dec(x, places) : x),
  sum: (xs) => xs.reduce((a, b) => $add(a, b), 0),
  distinct: (xs) => {
    const out = [];
    for (const x of xs) if (!out.some((y) => $eq(x, y))) out.push(x);
    return out;
  },
  len: (x) => (typeof x === "string" ? [...x].length : Array.isArray(x) ? x.length : $len_err(x)),
  trim: (s) => $trim(s),
  lower: (s) => s.toLowerCase(),
  upper: (s) => s.toUpperCase(),
  remove: (s, part) => s.split(part).join(""),
  drop_prefix: (s, p) => (s.startsWith(p) ? s.slice(p.length) : s),
  pad_left: (s, n, ch) => s.padStart(n, ch),
  starts_with: (s, p) => s.startsWith(p),
  contains: (s, part) => (Array.isArray(s) ? s.some((x) => $eq(x, part)) : s.includes(part)),
  matches: (s, re) => $regex(re).test(s),
  only_digits: (s) => /^[0-9]+$/.test(s),
  nip_checksum_ok: (s) => {
    if (!/^[0-9]{10}$/.test(s)) return false;
    const w = [6, 5, 7, 2, 3, 4, 5, 6, 7];
    const sum = w.reduce((a, x, i) => a + x * Number(s[i]), 0);
    return sum % 11 === Number(s[9]);
  },
  valid_email: (s) => /^[^\s\x85@]+@[^\s\x85@]+\.[^\s\x85@]+$/.test(s),
  at: (xs, i) => {
    if (!Array.isArray(xs)) throw new $TypeErr($t(`at works on a list, not on ${$show(xs)}`, `at działa na liście, a dostał ${$show(xs)}`));
    if (!Number.isInteger(i) || i < 0 || i >= xs.length) throw new $TypeErr($t(`at: index ${i} is outside a list of length ${xs.length}`, `at: indeks ${i} poza listą o długości ${xs.length}`));
    return xs[i];
  },
  join: (xs, sep) => xs.join(sep),
  split: (s, sep) => (sep === "" ? s.split("").map((x) => x.toWellFormed()) : s.split(sep)),
  chars: (s) => [...s],
  char: (code) => {
    if (!Number.isInteger(code) || code < 0 || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) {
      throw new $TypeErr($t(`char: ${code} is not a character code`, `char: ${code} nie jest kodem znaku`));
    }
    return String.fromCodePoint(code);
  },
  sort_by: (xs, fn) => xs.map((x) => [fn(x), x]).sort((a, b) => $cmp(a[0], b[0])).map((k) => k[1]),
  min: (a, b) => $pick("min", a, b),
  max: (a, b) => $pick("max", a, b),
  abs: (x) => (x instanceof Dec ? new Dec(x.m < 0n ? -x.m : x.m) : Math.abs(x)),
  to_money: (x) => $D(x),
  replace_at: (xs, i, x) => {
    $b.at(xs, i);
    return xs.with(i, x);
  },
  // Metody list.
  map: (xs, fn) => xs.map((x) => fn(x)),
  filter: (xs, fn) => xs.filter((x) => $bool(fn(x))),
  reverse: (xs) => [...xs].reverse(),
};
function $len_err(x) { throw new $TypeErr($t(`len works on a text and a list, not on ${$show(x)}`, `len działa na tekście i liście, a dostał ${$show(x)}`)); }

const $regexes = new Map();
function $regex(re) {
  let r = $regexes.get(re);
  if (!r) { r = new RegExp($js_regex(re), "u"); $regexes.set(re, r); }
  return r;
}
// Ten sam wzorzec w zapisie JavaScriptu, który zwykłych znaków `\-`, `{` i `]` bez zmiany nie przyjmuje.
function $js_regex(re) {
  const char = (c) => {
    const x = c.length > 1 && c[0] === "\\" ? ({ n: "\n", t: "\t", r: "\r" }[c[1]] ?? c.slice(1)) : c;
    return `\\u{${x.codePointAt(0).toString(16)}}`;
  };
  const set = (items) => items.replace(/\\[dDwWsS]|(\\.|.)(?:-(\\.|.))?/gsu, (all, a, b) => (a ? char(a) + (b ? "-" + char(b) : "") : all === "\\s" ? "\\s\\x85" : all));
  return re.replace(/\[(\^?)(\]?(?:\\.|[^\]\\])*)\]|\{\d+(?:,\d*)?\}|\\[dDwWsS]|(\\.|[{}\]])/gsu,
    (all, not, items, c) => (items !== undefined ? `[${not}${set(items)}]` : c ? char(c) : all.toLowerCase() === "\\s" ? `[${all === "\\S" ? "^" : ""}\\s\\x85]` : all));
}
function $pick(name, a, b) {
  const first = name === "max" ? $cmp(a, b) >= 0 : $cmp(a, b) <= 0;
  const x = first ? a : b;
  return a instanceof Dec || b instanceof Dec ? $D(x) : x;
}

// ---------- funkcje dla strony ----------

// Wartość dla JavaScriptu, w tym samym kształcie co w JSON-ie. `+ 0` zamienia -0 na 0.
function $to_js(x) {
  if (typeof x === "number") return x + 0;
  if (typeof x !== "object") return x;
  if (x instanceof Dec) {
    // Liczba w JavaScripcie ma ok. 16 cyfr, więc w większej kwocie zgubiłaby grosze.
    if ((x.m < 0n ? -x.m : x.m) > BigInt(Number.MAX_SAFE_INTEGER) * ($S / 100n)) {
      throw new $TypeErr($t(`the amount ${$show(x)} is too large for JavaScript`, `kwota ${$show(x)} jest za duża dla JavaScriptu`));
    }
    return Number($dec_text(x, 2));
  }
  if (x instanceof $Date) return $date_text(x);
  if (x instanceof $DateTime) return $dt_text(x, "T");
  if (x instanceof $Html) return x.s;
  if (Array.isArray(x)) return x.map($to_js);
  if (x.$v === "NoValue") return null;
  if (x.$v === "NoField") throw $no_field();
  const fields = Object.entries($fields_of(x));
  if (x.$v && fields.length === 0) return $own(x.$v);
  const out = x.$v ? { $v: $own(x.$v) } : {};
  for (const [k, y] of fields) if (!$isv(y, "NoField")) out[k] = $to_js(y);
  return out;
}

// Funkcja z src/ dla strony. Błąd programu to wyjątek, a gdy winny jest argument ze strony, jego nazwa jest w e.param.
function $export(fn, name, params) {
  return (...args) => {
    let param;
    try {
      const values = [];
      for (const [i, [p, type]] of params.entries()) {
        param = p;
        values.push($argument(type(...values), args[i], `${name}: ${$t("parameter", "parametr")} ${p}: `));
      }
      param = undefined;
      return $to_js(fn(...values));
    } catch (e) {
      // Przepełniony stos to RangeError, a w Firefoksie InternalError.
      const deep = e instanceof RangeError || e.name === "InternalError";
      if (!deep && !(e instanceof $TypeErr)) throw e;
      const text = deep ? $t("recursion is too deep", "zbyt głęboka rekurencja") : e.message;
      const out = new Error($t("program error: ", "błąd programu: ") + text);
      if (param !== undefined) out.param = param;
      throw out;
    }
  };
}
function $argument(type, x, what) {
  if (x === undefined) throw new $TypeErr(what + $t("no value", "brak wartości"));
  try {
    return $conform(type, $from_json(type, x, "json"), "");
  } catch (e) {
    if (e instanceof $TypeErr) e.message = what + e.message;
    throw e;
  }
}
