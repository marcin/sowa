// Część runtime tylko dla przeglądarki. Dokleja się ją pod runtime.js. Nie ma tu uprawnień, więc nic nie
// czeka i zamiast async są zwykłe funkcje.

$VD.NoField = $VD.NoValue = null;

Object.assign($b, {
  sort_by: (xs, fn) => xs.map((x) => [fn(x), x]).sort((a, b) => $cmp(a[0], b[0])).map((k) => k[1]),
  min: (a, b) => $pick("min", a, b),
  max: (a, b) => $pick("max", a, b),
  abs: (x) => (x instanceof Dec ? new Dec(x.m < 0n ? -x.m : x.m) : Math.abs(x)),
  to_money: (x) => $D(x),
  replace_at: (xs, i, x) => {
    $b.at(xs, i);
    return xs.with(i, x);
  },
});
function $pick(name, a, b) {
  const first = name === "max" ? $cmp(a, b) >= 0 : $cmp(a, b) <= 0;
  const x = first ? a : b;
  return a instanceof Dec || b instanceof Dec ? $D(x) : x;
}

function $call(xs, name, [fn]) {
  switch (name) {
    case "map": return xs.map((x) => fn(x));
    case "filter": return xs.filter((x) => $bool(fn(x)));
    case "reverse": return [...xs].reverse();
  }
}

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
