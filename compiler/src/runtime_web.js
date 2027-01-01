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

// Wartość dla JavaScriptu, w tym samym kształcie co w JSON-ie.
function $to_js(x) {
  if (x === null || typeof x !== "object") return x;
  if (x instanceof Dec) return Number($dec_text(x, 2));
  if (x instanceof $Date) return $date_text(x);
  if (x instanceof $DateTime) return $dt_text(x, "T");
  if (x instanceof $Html) return x.s;
  if (Array.isArray(x)) return x.map($to_js);
  if (x.$v === "NoValue") return null;
  const names = Object.keys(x).filter((k) => k[0] !== "$" && x[k]?.$v !== "NoField");
  if (x.$v && Object.keys(x).length === 1) return x.$v;
  const out = x.$v ? { $v: x.$v } : {};
  for (const k of names) out[k] = $to_js(x[k]);
  return out;
}

// Funkcja z src/ dla strony. Zły argument rzuca wyjątek, a jego nazwa jest w e.param.
function $export(fn, name, params) {
  return (...args) => {
    const values = params.map(([param, type], i) => {
      try {
        return $from_json(type(), args[i], "json");
      } catch (e) {
        if (e instanceof $TypeErr) {
          e.param = param;
          e.message = `${name}: ${$t("parameter", "parametr")} ${param}: ${e.message}`;
        }
        throw e;
      }
    });
    return $to_js(fn(...values));
  };
}
