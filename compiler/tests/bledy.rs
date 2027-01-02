// Co sowa check zgłasza dla Float, Map, Bytes, bitów, Terminal, Files, ExecutableFiles, Window i Speaker, i że poprawne programy
// nie dostają błędów. Linia, która ma dać błąd, kończy się komentarzem `// błąd: fragment`;
// kilka fragmentów (także od kilku błędów w tej linii) rozdziela ` & `.
#[path = "wspolne/dropped.rs"]
mod dropped;
#[path = "wspolne/fields.rs"]
mod fields;
#[path = "wspolne/lambdas.rs"]
mod lambdas;
#[path = "wspolne/stored.rs"]
mod stored;
#[path = "wspolne/lost.rs"]
mod lost;
#[path = "wspolne/variants.rs"]
mod variants;
mod wspolne;
use std::collections::BTreeMap;
use wspolne::*;

const TOML: &str = r#"[project]
name = "bledy"
src  = "src"
impl = "impl"
docs = "docs"

[resources]
terminal = { type = "Terminal" }
files = { type = "Files", dir = "." }

[resources.test]
terminal = { type = "Terminal" }
files = { type = "Files", dir = "memory" }
"#;

const MAIN: &str = "fn main(terminal: Terminal, files: Files)\n";

// Błędy muszą stać dokładnie w oznaczonych liniach: każdy fragment w którymś błędzie swojej linii
// i każdy błąd z którymś fragmentem. Bez oznaczeń program ma przejść.
fn check(name: &str, program: &str) {
    let text = format!("{}  terminal.write(\"\")\n\n{}", MAIN, program);
    let files_of = [
        ("sowa.toml", TOML),
        ("src/main.sowa", MAIN),
        ("impl/main.impl.sowa", text.as_str()),
        ("docs/README.md", "# T\n"),
    ];
    let dir = files(name, &files_of);
    let out = sowa(&dir, &["check"], b"");

    let lines: Vec<&str> = text.lines().collect();
    let mut want: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some((_, marks)) = line.split_once("// błąd: ") {
            want.insert(i + 1, marks.split(" & ").map(str::trim).collect());
        }
    }
    let mut got: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    let mut wrong = vec![];
    for e in out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")) {
        match e
            .strip_prefix("impl/main.impl.sowa:")
            .and_then(|r| r.split_once(": "))
            .and_then(|(n, m)| Some((n.parse().ok()?, m)))
        {
            Some((n, m)) => got.entry(n).or_default().push(m),
            None => wrong.push(format!("błąd poza impl/main.impl.sowa: {}", e)),
        }
    }
    let code = |n: usize| lines.get(n - 1).copied().unwrap_or("").trim();
    for (&n, marks) in &want {
        match got.get(&n) {
            None => wrong.push(format!("brakuje błędu w linii {}: {}", n, code(n))),
            Some(errors) => {
                let all = marks.iter().all(|f| errors.iter().any(|e| e.contains(f)));
                if !all || !errors.iter().all(|e| marks.iter().any(|f| e.contains(f))) {
                    wrong.push(format!("inny błąd w linii {}: {}\n    jest: {}", n, code(n), errors.join("\n    jest: ")));
                }
            }
        }
    }
    for (&n, errors) in got.iter().filter(|(n, _)| !want.contains_key(n)) {
        wrong.push(format!("nadmiarowy błąd w linii {}: {}\n    {}", n, code(n), errors.join("\n    ")));
    }
    assert!(wrong.is_empty(), "{}:\n{}\n", name, wrong.join("\n"));
    assert_eq!(out.code, Some(if want.is_empty() { 0 } else { 1 }), "{}: {}", name, out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn money_nie_miesza_sie_z_float() {
    check(
        "mieszanie",
        r#"type R
  m: Money
  f: Float

fn operatory(m: Money, f: Float) -> Bool
  a = m + f // błąd: + & to_money
  b = f - m // błąd: - & to_float
  c = m * f // błąd: * & to_money
  d = f / m // błąd: / & to_float
  e = m == f // błąd: == & to_money
  g = f != m // błąd: != & to_float
  h = m < f // błąd: < & to_money
  i = f > m // błąd: > & to_float
  j = m <= f // błąd: <= & to_money
  k = f >= m // błąd: >= & to_float
  return true

fn kwota(m: Money) -> Money
  return m

fn ulamek(f: Float) -> Float
  return f

fn zle_parametry(m: Money, f: Float) -> Bool
  a = kwota(f) // błąd: kwota & Float & to_money
  b = ulamek(m) // błąd: ulamek & Money & to_float
  return true

fn zle_pola(m: Money, f: Float, r: R) -> Bool
  a = R(m: f, f: 1) // błąd: R.m & to_money
  b = R(m: 1, f: m) // błąd: R.f & to_float
  c = r with m: f // błąd: R.m & to_money
  d = r with f: m // błąd: R.f & to_float
  return true

fn zwraca_money(f: Float) -> Money
  return f // błąd: zwraca_money & to_money

fn zwraca_float(m: Money) -> Float
  return m // błąd: zwraca_float & to_float

fn zle_var(m: Money, f: Float, n: Int) -> Bool
  var a = m
  a = f // błąd: Float & to_money
  var b = f
  b = m // błąd: Money & to_float
  var c = f
  c = n // błąd: Float & Int & to_float
  return true

fn kwoty(xs: List<Money>) -> Int
  return len(xs)

fn zle_listy(fs: List<Float>) -> Int
  return kwoty(fs) // błąd: kwoty & List<Float> & to_money

fn kwoty_z_mapy(m: Map<String, Money>) -> Int
  return len(m)

fn zla_mapa(m: Map<String, Float>) -> Int
  return kwoty_z_mapy(m) // błąd: kwoty_z_mapy & Map<String, Float> & to_money

fn zla_lista_w_wyniku(f: Float) -> List<Money>
  return [f] // błąd: List<Float> & to_money

fn zly_slownik_w_wyniku(f: Float) -> Map<String, Money>
  return put(empty_map(), "a", f) // błąd: Map<String, Float> & to_money
"#,
    );
    check(
        "int",
        r#"type R
  m: Money
  f: Float

fn kwota(m: Money) -> Money
  return m

fn ulamek(f: Float) -> Float
  return f

fn dzialania(i: Int, m: Money, f: Float) -> Bool
  a = m + i - i * i / i
  b = i + f - i * i / i
  return a == i && i != b && a < i && i > b && i <= a && i >= b

fn miejsca(i: Int, r: R) -> R
  a = kwota(i)
  b = ulamek(i)
  c = r with m: i, f: i
  var d = a
  d = to_money(i, 2)
  d = 2
  var e = b
  e = 2
  return R(m: i, f: i)

fn zwraca_money(i: Int) -> Money
  return i

fn zwraca_float(i: Int) -> Float
  return i
"#,
    );
}

// Ten sam program dla obu typów: T to Money albo Float.
const LITERALY: &str = r#"type R
  pole: T

type Duzo = T(value > 0.5)

type Malo = T(value >= 0 && value <= 0.5)

fn daj(x: T) -> T
  return x

fn moze() -> T | NoKey
  return NoKey

fn parametr() -> T
  return daj(0.5)

fn pole(r: R) -> R
  a = R(pole: 0.5)
  return a with pole: 1.5

fn zwraca() -> T
  return 0.5

fn zwraca_w_unii(b: Bool) -> T | NoKey
  if b
    return 0.5
  return NoKey

fn lista(x: T) -> Bool
  a = [x, 0.5]
  b = [0.5, x]
  return sum(a) > sum(b)

fn lista_w_wyniku() -> List<T>
  return [0.5, 1, 2.5]

fn domyslna() -> T
  a = moze() as T or 0.5
  return a + 0.25

fn galezie() -> T
  match moze()
    T x => return x * 0.5
    NoKey => return 0.25

fn warunki(x: T, d: Duzo, m: Malo) -> Bool
  if x > 0.5 && 0.5 >= x
    return x == 0.5
  while x != 0.5
    return false
  return d > 0.5 && m <= 0.5

fn zawezone() -> Duzo
  return 1.5

fn lambdy(xs: List<T>) -> List<T>
  a = xs.filter(x => x > 0.5)
  return a.map(x => x * 0.5)

fn z_lambdy(xs: List<Int>) -> List<T>
  return xs.map(x => 0.5)

fn zaokraglenie(x: T) -> T
  return round(x * 0.5, 2) + round(0.125, 2)

fn suma(xs: List<T>) -> T
  return sum(xs) + 0.5

fn slownik(s: Map<String, T>) -> T
  a = put(s, "a", 0.5)
  return get(a, "a") as T or 0.5

fn zmienna(x: T) -> T
  var y = x
  y = 0.5
  return y + 0.5
"#;

#[test]
fn literal_z_kropka_bierze_typ_money_z_miejsca() {
    check("literal-money", &LITERALY.replace('T', "Money"));
}

#[test]
fn literal_z_kropka_bierze_typ_float_z_miejsca() {
    check("literal-float", &LITERALY.replace('T', "Float"));
}

#[test]
fn literal_z_kropka_bez_kontekstu_to_float() {
    check(
        "literal-bez-kontekstu",
        r#"fn kwota(m: Money) -> Money
  return m

fn parametr() -> Money
  x = 0.5
  return kwota(x) // błąd: kwota & Float & to_money

fn dzialanie(m: Money) -> Money
  x = 0.5
  return m * x // błąd: Float & to_money

fn zwrot() -> Money
  x = 0.5
  return x // błąd: zwrot & Float

fn akumulator(m: Money) -> Float
  var t = 0.0
  t = t + m // błąd: Float & Money
  return t

fn jawnie(m: Money) -> Money
  x = 0.5 as Money
  return m * x + to_money(1.5, 2)
"#,
    );
}

// Trzy miejsca, w których program po cichu liczył co innego, niż widać w kodzie.
#[test]
fn ciche_bledy() {
    check(
        "ciche",
        r#"fn a(net: Money, n: Int) -> Money
  var x = net
  x = n // błąd: x ma typ Money, a dostaje Int; napisz to_money(n, 2)
  return x / 2

fn b(net: Money, n: Int) -> Money
  var x = n
  x = net // błąd: zacznij od to_money(n, 2)
  return x / 2

fn c(net: Money, n: Int) -> List<Money>
  return [net, n] // błąd: lista łączy Int i Money; napisz to_money(n, 2)

fn d(xs: List<Money>, n: Int) -> List<Money>
  return xs + [n] // błąd: + łączy List<Int> i List<Money>; napisz to_money(n, 2)

fn e(m: Map<String, Money>, n: Int) -> Map<String, Money>
  return put(m, "a", n) // błąd: put: wartość słownika ma typ Money, a dostaje Int; napisz to_money(n, 2)

fn f(f: Float, n: Int) -> Float
  var x = n
  x = f // błąd: zacznij od to_float(n)
  return x / 2

fn g(xs: List<Int>) -> Int
  var sum = 0
  xs.map(x =>
    sum = sum + x // błąd: sum jest spoza lambdy map & napisz pętlę for
    return x
  )
  return sum

fn h(t: String, dd: Date) -> Date
  return t as Date or dd // błąd: datę z napisu daje parse_date(s)

fn i(t: String, dd: DateTime) -> DateTime
  return t as DateTime or dd // błąd: String nigdy nie jest DateTime

fn j(d: Date) -> Date
  return parse_date(d) as Date or d // błąd: parse_date bierze String

fn k(t: String) -> Date
  return parse_date(t) // błąd: obsłuż NotADate

fn l(xs: List<Money>) -> Money
  var x = len(xs)
  for m in xs
    x = x + m // błąd: zacznij od to_money(len(xs), 2)
  return x

fn m(db: Db) -> Int | DbError
  var n = 0
  r = db.transaction(tx =>
    n = 5 // błąd: n jest spoza lambdy transaction & `return`
    return 1
  )
  return n + (r as Int or 0)

fn o(xs: List<List<Int>>) -> List<List<Int>>
  return xs.map(x =>
    var n = 0
    ys = x.map(y =>
      n = y // błąd: n jest spoza lambdy map
      return y
    )
    n = 1
    return ys + [n]
  )
"#,
    );
}

// Bez błędu Int zostałby na liście Intem, a dzielenie takiego elementu po cichu gubiłoby ułamek.
#[test]
fn int_obok_float_wymaga_to_float() {
    check(
        "int-float-zle",
        r#"type Id = Int(value > 0)

type Udzial = Float(value > 0)

type Wagi = List<Float>

fn lista(n: Int, w: Float) -> List<Float>
  var xs = [0.5]
  xs = [n, w] // błąd: lista łączy Int i Float; napisz to_float(n)
  xs = [w, n] // błąd: lista łączy Int i Float; napisz to_float(n)
  xs = [len("abc"), w] // błąd: napisz to_float(len("abc"))
  return [3, w, n] // błąd: lista łączy Int i Float; napisz to_float(n)

fn z_warunkiem(id: Id, u: Udzial) -> List<Float>
  return [id, u] // błąd: lista łączy Int i Float; napisz to_float(id)

fn w_lambdzie(ns: List<Int>, w: Float) -> List<List<Float>>
  return ns.map(n => [n, w]) // błąd: lista łączy Int i Float; napisz to_float(n)

fn dodanie(n: Int, xs: Wagi) -> Wagi
  return xs + [n] // błąd: + łączy List<Int> i Wagi; napisz to_float(n)

fn z_lewej(n: Int, w: Float) -> List<Float>
  ns = [n]
  return ns + [w] // błąd: + łączy List<Int> i List<Float>; Int zamienia to_float(n)

fn w_petli(n: Int, xs: List<Float>) -> List<Float>
  var ys = []
  for x in xs
    ys = ys + [x]
    ys = ys + [n] // błąd: + łączy List<Int> i List<Float>; napisz to_float(n)
  return ys

fn zmienna(n: Int, ns: List<Int>) -> List<Float>
  var xs = [0.5]
  xs = [n] // błąd: xs ma typ List<Float>, a dostaje List<Int>; napisz to_float(n)
  xs = ns // błąd: xs ma typ List<Float>, a dostaje List<Int>; Int zamienia to_float(n)
  return xs

fn po_or(n: Int, m: Map<String, List<Float>>) -> List<Float>
  return get(m, "a") as List<Float> or [n] // błąd: po `or` stoi List<Int>, a ma być List<Float>; napisz to_float(n)

fn slownik(n: Int, m: Map<String, Float>) -> Map<String, Float>
  return put(m, "a", n) // błąd: put: wartość słownika ma typ Float, a dostaje Int; napisz to_float(n)

fn nowy_slownik(n: Int, w: Float) -> Float
  m = put(put(empty_map(), "a", w), "b", n) // błąd: put: wartość słownika ma typ Float, a dostaje Int; napisz to_float(n)
  return sum(values(m))

fn lista_w_slowniku(n: Int, m: Map<String, List<Float>>) -> Map<String, List<Float>>
  return put(m, "a", [n]) // błąd: put: wartość słownika ma typ List<Float>, a dostaje List<Int>; napisz to_float(n)
"#,
    );
    check(
        "int-float-dobre",
        r#"type Liczba = Int | Float

type Pudelko
  xs: List<Float>
  m: Map<String, Float>
  obie: List<Liczba>

// Literał obok Float sam jest Float, a zmienną zamienia to_float.
fn literaly(n: Int, w: Float) -> List<Float>
  var xs = [3, w, -1]
  xs = [1 + 2, 0.5] + [to_float(n)]
  return xs + [n + 0.5]

// Parametr, pole i wynik zamieniają Int na Float, także w liście i w słowniku.
fn granice(n: Int, ns: List<Int>, p: Pudelko) -> List<Float>
  nowe = Pudelko(xs: [n], m: put(empty_map(), "a", n), obie: [n, 0.5])
  inne = p with xs: ns
  if suma([n]) + suma(ns) > sum(nowe.xs + inne.xs)
    return ns
  return [n]

fn suma(xs: List<Float>) -> Float
  return sum(xs)

// Typ, który przyjmuje oba, zostawia Int Intem.
fn obie(n: Int, w: Float) -> List<Liczba>
  var xs = [] as List<Liczba>
  xs = [n, w]
  xs = xs + [n]
  m = put(put(empty_map(), "a", n), "b", w) as Map<String, Liczba>
  if len(m) > 2
    return [n, w]
  return xs
"#,
    );
}

// Parser kończy na pierwszym błędzie w pliku, więc każdy ma osobny program.
#[test]
fn dzialanie_po_or_wymaga_nawiasu() {
    check(
        "or-dodawanie",
        r#"fn f(m: Map<String, Int>) -> Int
  return get(m, "a") as Int or 0 + 1 // błąd: po `or` stoi jedna wartość & `(… or 0) + 1` & `… or (0 + 1)`
"#,
    );
    check(
        "or-porownanie",
        r#"fn f(t: String, n: Int) -> Bool
  return parse_int(t) as Int or n > 0 // błąd: po `or` stoi jedna wartość & `(… or n) > 0` & `… or (n > 0)`
"#,
    );
    check(
        "or-nastepna-linia",
        r#"fn f(t: String, b: Bool) -> Bool
  return parse_int(t) as Int or 0 // błąd: po `or` stoi jedna wartość & `(… or 0) == 1 && b` & `… or (0 == 1 && b)`
    == 1
    && b
"#,
    );
    check(
        "or-dobre",
        r#"fn przed(m: Map<String, Int>) -> Int
  return (get(m, "a") as Int or 0) + 1

fn po(m: Map<String, Int>, n: Int) -> Int
  return get(m, "a") as Int or (n + 1)

fn jedna(m: Map<String, Int>, xs: List<Int>) -> Int
  a = get(m, "a") as Int or -1
  b = get(m, "b") as Int or len(xs + [1])
  c = get(m, "c") as Int or get(m, "d") as Int or 0
  d = get(m, "e") as Int or return a + b
  return a + b + c + d
"#,
    );
}

// Typ literału w długim działaniu liczył się kiedyś sześciennie: 800 składników to było 17 s.
#[test]
fn dlugie_dzialanie_nie_spowalnia_check() {
    let sum = |a: &str, b: &str| vec![format!("{} + {}", a, b); 400].join(" + ");
    let program = format!(
        "fn kwota(m: Money) -> Money\n  return {}\n\nfn ulamek(f: Float) -> Float\n  return {}\n\nfn tekst(s: String) -> String\n  return {}\n",
        sum("m", "1.5"),
        sum("f", "1.5"),
        sum("s", "\"x\""),
    );
    let start = std::time::Instant::now();
    check("dlugie", &program);
    assert!(start.elapsed().as_secs() < 6, "sowa check: {:?}", start.elapsed());
}

#[test]
fn zle_klucze_slownika() {
    check(
        "klucze-typy",
        r#"type Punkt
  x: Int

type Ksztalt = Kolo | Prostokat(bok: Int)

type Zly
  m: Map<Money, Int> // błąd: Money & klucz

type Krotki
  m: Map<String> // błąd: Map<K, V>

type Alias = Map<Float, Int> // błąd: Float & klucz

fn k1(m: Map<Float, Int>) -> Int // błąd: Float & klucz
  return len(m)

fn k2(m: Map<Money, Int>) -> Int // błąd: Money & klucz
  return len(m)

fn k3(m: Map<List<Int>, Int>) -> Int // błąd: List & klucz
  return len(m)

fn k4(m: Map<Punkt, Int>) -> Int // błąd: Punkt & klucz
  return len(m)

fn k5(m: Map<Ksztalt, Int>) -> Int // błąd: Prostokat & klucz
  return len(m)

fn k6(m: Map<Bytes, Int>) -> Int // błąd: Bytes & klucz
  return len(m)

fn k7() -> Map<Float, Int> // błąd: Float & klucz
  return empty_map()

fn k8(m: Map<String>) -> Int // błąd: Map<K, V>
  return len(m)

fn k9() -> Map<String> // błąd: Map<K, V>
  return empty_map()
"#,
    );
    check(
        "klucze-operacje",
        r#"fn operacje(m: Map<String, Int>) -> Bool
  a = get(m, 1) // błąd: get & klucz & Int
  b = has_key(m, 1) // błąd: has_key & klucz & Int
  c = drop_key(m, 1) // błąd: drop_key & klucz & Int
  d = put(m, 1, 2) // błąd: put & klucz & Int
  e = put(m, "a", "b") // błąd: put & wartość & String
  f = put(m, 1, "b") // błąd: klucz & wartość
  return true

fn nowe(k: Money, f: Float, xs: List<Int>, fs: List<Float>) -> Bool
  a = put(empty_map(), k, 1) // błąd: put & Money & klucz
  b = put(empty_map(), 1.5, 1) // błąd: put & Float & klucz
  c = put(empty_map(), xs, 1) // błąd: put & List & klucz
  d = has_key(empty_map(), f) // błąd: has_key & Float & klucz
  e = group_by(fs, x => x) // błąd: group_by & Float & klucz
  g = group_by(xs, x => 1.5) // błąd: group_by & Float & klucz
  return true
"#,
    );
}

#[test]
fn dobre_klucze_slownika() {
    check(
        "klucze-dobre",
        r#"type Kolor = Czerwony | Zielony

fn proste(a: Map<String, Int>, b: Map<Int, Int>, c: Map<Bool, Int>) -> Int
  return len(a) + len(b) + len(c)

fn daty_i_warianty(a: Map<Date, Int>, b: Map<DateTime, Int>, c: Map<Kolor, Int>) -> Int
  return len(a) + len(b) + len(c)

fn zagniezdzone(a: Map<Kolor, List<Map<String, Money>>>) -> Int
  return len(a)

fn operacje() -> Int
  var m = empty_map()
  m = put(m, Czerwony, 1)
  a = get(m, Zielony) as Int or 0
  if has_key(m, Czerwony)
    m = drop_key(m, Czerwony)
  return a + len(keys(m)) + sum(values(m))

fn grupy(xs: List<Int>) -> Map<Bool, List<Int>>
  return group_by(xs, x => x > 0)
"#,
    );
}

#[test]
fn unie_w_slownikach_i_listach() {
    check(
        "unie-w-kolekcjach",
        r#"type Kolor = Czerwony | Zielony | Niebieski

type Punkt
  x: Int

type Odcinek
  a: Int
  b: Int

fn warianty_jako_klucze() -> Int
  var m = empty_map()
  m = put(m, Czerwony, 1)
  m = put(m, Zielony, 2)
  return get(m, Niebieski) as Int or len(keys(m))

fn warianty_jako_wartosci() -> Int
  var m = empty_map()
  m = put(m, "a", Czerwony)
  m = put(m, "b", Zielony)
  return len(values(m))

fn kolory(xs: List<Kolor>) -> Int
  return len(xs)

fn lista_wariantow() -> Int
  xs = [Czerwony, Niebieski]
  return kolory(xs) + kolory([Zielony, Czerwony])

fn jedno_albo_drugie(b: Bool) -> Punkt | Odcinek
  if b
    return Punkt(x: 1)
  return Odcinek(a: 1, b: 2)

fn ile(xs: List<Punkt | Odcinek>) -> Int
  return len(xs)

fn rekordy() -> Int
  var m = empty_map()
  m = put(m, "a", Punkt(x: 1))
  m = put(m, "b", Odcinek(a: 1, b: 2))
  xs = [Punkt(x: 1), Odcinek(a: 1, b: 2)]
  return len(m) + ile(xs) + ile(values(m))
"#,
    );
}

#[test]
fn nieznane_pola_i_warunki_w_typach() {
    check("pola-zle", fields::WRONG);
    check("pola-dobre", fields::RIGHT);
}

#[test]
fn zle_argumenty_funkcji_wbudowanych() {
    check(
        "wbudowane-liczba",
        r#"fn liczba(m: Map<String, Int>, xs: List<Int>, b: Bytes) -> Bool
  a1 = empty_map(1) // błąd: empty_map & argument
  a2 = get(m) // błąd: get & argument
  a3 = put(m, "a") // błąd: put & argument
  a4 = drop_key(m) // błąd: drop_key & argument
  a5 = has_key(m) // błąd: has_key & argument
  a6 = keys(m, m) // błąd: keys & argument
  a7 = values() // błąd: values & argument
  a8 = group_by(xs) // błąd: group_by & argument
  a9 = to_float(1, 2) // błąd: to_float & argument
  b1 = to_money(1.5) // błąd: to_money & argument
  b2 = parse_float("1", "2") // błąd: parse_float & argument
  b3 = floor(1.5, 1) // błąd: floor & argument
  b4 = abs(1, 2) // błąd: abs & argument
  m1 = min(1) // błąd: min & argument
  m2 = max(xs) // błąd: max & argument
  m3 = max(1, 2, 3) // błąd: max & argument
  m4 = parse_ints() // błąd: parse_ints & argument
  b5 = sqrt() // błąd: sqrt & argument
  b6 = to_bytes() // błąd: to_bytes & argument
  b7 = to_text(b, b) // błąd: to_text & argument
  b8 = to_hex() // błąd: to_hex & argument
  b9 = bytes([1], [2]) // błąd: bytes & argument
  c1 = bit_and(1) // błąd: bit_and & argument
  c2 = bit_or(1, 2, 3) // błąd: bit_or & argument
  c3 = bit_xor(1) // błąd: bit_xor & argument
  c4 = shift_left(1) // błąd: shift_left & argument
  c5 = shift_right(1) // błąd: shift_right & argument
  c6 = len(m, m) // błąd: len & argument
  c7 = at(b) // błąd: at & argument
  c8 = round(1.5) // błąd: round & argument
  c9 = sum() // błąd: sum & argument
  d1 = sort_by(xs) // błąd: sort_by & argument
  d2 = distinct(xs, xs) // błąd: distinct & argument
  d3 = contains("a") // błąd: contains & argument
  d4 = join(xs) // błąd: join & argument
  d5 = password_hash("a") // błąd: password_hash & argument
  d6 = password_matches("a", "b", "c") // błąd: password_matches & argument
  d7 = sha256(b, b) // błąd: sha256 & argument
  return true
"#,
    );
    check(
        "wbudowane-typy",
        r#"fn typy(m: Map<String, Int>, xs: List<Int>, b: Bytes, k: Money) -> Bool
  a1 = get(1, "a") // błąd: get & Map & Int
  a2 = get(xs, "a") // błąd: get & Map & List
  a3 = put(1, "a", 1) // błąd: put & Map & Int
  a4 = put(m, "a", 1.5) // błąd: put & wartość & Float
  a5 = drop_key("a", "a") // błąd: drop_key & Map & String
  a6 = has_key(1, "a") // błąd: has_key & Map & Int
  a7 = keys(xs) // błąd: keys & Map & List
  a8 = values("a") // błąd: values & Map & String
  a9 = group_by(1, x => x) // błąd: group_by & List & Int
  b1 = group_by(m, x => x) // błąd: group_by & List & Map
  b2 = to_float("a") // błąd: to_float & String
  b3 = to_float(true) // błąd: to_float & Bool
  b4 = to_money("a", 2) // błąd: to_money & String
  b5 = to_money(1.5, "a") // błąd: to_money & Int & String
  b6 = to_money(1.5, 1.5) // błąd: to_money & Int & Float
  b7 = to_money(k, 2) // błąd: to_money & Money & round(
  b8 = parse_float(1) // błąd: parse_float & String & Int
  b9 = floor("a") // błąd: floor & String
  c1 = abs("a") // błąd: abs & String
  c2 = sqrt("a") // błąd: sqrt & String
  c3 = sqrt(k) // błąd: sqrt & Money & sqrt(to_float(
  c4 = to_bytes(1) // błąd: to_bytes & String & Int
  c5 = to_text("a") // błąd: to_text & Bytes & String
  c6 = to_hex("a") // błąd: to_hex & Bytes & String
  c7 = bytes(1) // błąd: bytes & List & Int
  c8 = bit_and(1.5, 1) // błąd: bit_and & Int & Float
  c9 = bit_and(1, "a") // błąd: bit_and & Int & String
  d1 = bit_or(k, 1) // błąd: bit_or & Int & Money
  d2 = bit_or(1, 1.5) // błąd: bit_or & Int & Float
  d3 = bit_xor("a", 1) // błąd: bit_xor & Int & String
  d4 = bit_xor(1, true) // błąd: bit_xor & Int & Bool
  d5 = shift_left(1.5, 1) // błąd: shift_left & Int & Float
  d6 = shift_left(1, "a") // błąd: shift_left & Int & String
  d7 = shift_right(true, 1) // błąd: shift_right & Int & Bool
  d8 = shift_right(1, 1.5) // błąd: shift_right & Int & Float
  d9 = len(1) // błąd: len & Bytes & Int
  e1 = len(1.5) // błąd: len & Float
  e2 = at(m, 1) // błąd: at & Map
  e3 = at(b, "a") // błąd: at & Int & String
  e4 = at(1, 1) // błąd: at & Int
  e5 = round("a", 1) // błąd: round & String
  e6 = round(1.5, 1.5) // błąd: round & Int & Float
  e7 = sum(m) // błąd: sum & List & Map
  e8 = sum(b) // błąd: sum & List & Bytes
  f1 = sum(["a"]) // błąd: sum & String
  f2 = bytes([1.5]) // błąd: bytes & Float
  f3 = bytes(["a"]) // błąd: bytes & String
  f4 = group_by(xs, 1) // błąd: group_by & x =>
  f5 = sort_by(m, x => x) // błąd: sort_by & List & Map
  f6 = sort_by(b, x => x) // błąd: sort_by & List & Bytes
  f7 = distinct(m) // błąd: distinct & List & Map
  f8 = distinct(b) // błąd: distinct & List & Bytes
  g1 = contains(m, "a") // błąd: contains & Map & has_key
  g2 = contains(b, 1) // błąd: contains & Bytes & at(
  g3 = join(m, ",") // błąd: join & Map & keys(m)
  g4 = join(b, ",") // błąd: join & Bytes & to_text
  g5 = max("a", "b") // błąd: max & Int albo Money albo Float & String
  g6 = min(1, xs) // błąd: min & Int albo Money albo Float & List
  g7 = max(k, sqrt(2)) // błąd: max & Money i Float & to_money(
  g8 = parse_ints(5) // błąd: parse_ints & String & Int
  g9 = len(parse_ints("1 2")) // błąd: len & List<Int> | NotANumber & as List<Int> or
  g10 = password_hash(b, "a") // błąd: password_hash & String & Bytes
  g11 = password_hash("a", 1) // błąd: password_hash & String & Int
  g12 = password_matches("a", xs) // błąd: password_matches & String & List
  g13 = sha256("a") // błąd: sha256 & Bytes & String
  return true
"#,
    );
}

#[test]
fn funkcje_wbudowane_poprawnie() {
    check(
        "wbudowane-dobre",
        r#"fn slowniki(xs: List<Int>) -> Int
  var m = empty_map()
  m = put(m, "a", 1)
  a = get(m, "a") as Int or 0
  b = has_key(m, "a")
  m = drop_key(m, "a")
  c = keys(m)
  d = values(m)
  e = group_by(xs, x => x % 2)
  if b
    return a + len(c) + sum(d) + len(e)
  return len(m)

fn liczby(k: Money, f: Float, i: Int) -> Float
  a = to_float(k) + to_float(i) + to_float(f)
  b = to_money(f, 2) + to_money(i, 0)
  c = parse_float("1.5") as Float or 0.0
  d = floor(a) + floor(b) + floor(i)
  e = abs(f) + abs(c) + min(f, i) + max(1, f)
  g = abs(k) + abs(b) + min(k, 0.5) + max(i, k)
  h = abs(i) + max(d, i)
  j = sqrt(i) + sqrt(f)
  l = round(f, 2) + round(j, i)
  if g > k
    return a + c + e + j + l + to_float(h)
  return sum([f, 1.5]) + at([f], 0)

fn bajty(s: String, b: Bytes) -> String
  a = to_bytes(s) + b + bytes([0, 255])
  c = to_text(a) as String or ""
  d = bit_and(at(a, 0), 15) + bit_or(1, 2) + bit_xor(3, 4)
  e = shift_left(d, 2) + shift_right(d, 1) + len(a) + len(b) + len(c)
  if a == b
    return c
  return to_hex(a) + to_string(e)

fn listy(fs: List<Float>, ks: List<Money>, m: Map<String, Float>) -> String
  a = sort_by(fs, x => x)
  b = distinct(ks)
  c = sum(values(m)) + sum(a) + sqrt(at(fs, 0))
  d = contains(keys(m), "a")
  e = contains("abc", "b")
  if d && e
    return join(a.map(x => to_string(x)), ",")
  return join(keys(m), ",") + to_string(c) + to_string(sum(b))
"#,
    );
}

#[test]
fn zle_argumenty_metod_terminala_i_plikow() {
    check(
        "metody-terminal",
        r#"fn terminal_zle(terminal: Terminal)
  terminal.args("a") // błąd: Terminal.args & argument
  terminal.read("a") // błąd: Terminal.read & argument
  terminal.lines("a") // błąd: Terminal.lines & argument
  terminal.read_bytes("a") // błąd: Terminal.read_bytes & argument
  terminal.write() // błąd: Terminal.write & argument
  terminal.write("a", "b") // błąd: Terminal.write & argument
  terminal.write(1) // błąd: Terminal.write & String & Int
  terminal.write(1.5) // błąd: Terminal.write & String & Float
  terminal.write(to_bytes("a")) // błąd: Terminal.write & String & Bytes
  terminal.write_bytes() // błąd: Terminal.write_bytes & argument
  terminal.write_bytes("a") // błąd: Terminal.write_bytes & Bytes & String
  terminal.write_error() // błąd: Terminal.write_error & argument
  terminal.write_error(1) // błąd: Terminal.write_error & String & Int
  terminal.exit() // błąd: Terminal.exit & argument
  terminal.exit(1, 2) // błąd: Terminal.exit & argument
  terminal.exit("a") // błąd: Terminal.exit & Int & String
  terminal.exit(1.5) // błąd: Terminal.exit & Int & Float
  terminal.nieznana() // błąd: nie ma metody nieznana & write_error
"#,
    );
    check(
        "metody-files",
        r#"fn files_zle(files: Files) -> Bool
  a1 = files.read() // błąd: Files.read & argument
  a2 = files.read(1) // błąd: Files.read & String & Int
  a3 = files.lines("a", "b") // błąd: Files.lines & argument
  a4 = files.lines(1) // błąd: Files.lines & String & Int
  a5 = files.read_bytes() // błąd: Files.read_bytes & argument
  a6 = files.read_bytes(1) // błąd: Files.read_bytes & String & Int
  a7 = files.write("a") // błąd: Files.write & argument
  a8 = files.write(1, "b") // błąd: Files.write & String & Int
  a9 = files.write("a", to_bytes("b")) // błąd: Files.write & String & Bytes
  b1 = files.write_bytes("a") // błąd: Files.write_bytes & argument
  b2 = files.write_bytes(1, to_bytes("b")) // błąd: Files.write_bytes & String & Int
  b3 = files.write_bytes("a", "b") // błąd: Files.write_bytes & Bytes & String
  b4 = files.append("a") // błąd: Files.append & argument
  b5 = files.append("a", 1) // błąd: Files.append & String & Int
  b6 = files.list() // błąd: Files.list & argument
  b7 = files.list(1) // błąd: Files.list & String & Int
  b8 = files.remove("a", "b") // błąd: Files.remove & argument
  b9 = files.remove(1) // błąd: Files.remove & String & Int
  c1 = files.nieznana("a") // błąd: nie ma metody nieznana & append
  return true
"#,
    );
    check(
        "metody-executable-files",
        r#"fn output_zle(files: Files, output: ExecutableFiles) -> Bool
  a1 = output.write("a") // błąd: ExecutableFiles.write & argument
  a2 = output.write(1, to_bytes("b")) // błąd: ExecutableFiles.write & String & Int
  a3 = output.write("a", "b") // błąd: ExecutableFiles.write & Bytes & String
  a4 = output.read("a") // błąd: nie ma metody read; dostępne: write
  output.write("a", to_bytes("b")) // błąd: ExecutableFiles.write & try
  return zapis(files) // błąd: ExecutableFiles & Files

fn zapis(output: ExecutableFiles) -> Bool
  try output.write("a", to_bytes("b")) // błąd: try ExecutableFiles.write & NoFile, FileRefused
  return true
"#,
    );
    check(
        "metody-window",
        r#"fn window_zle(window: Window, terminal: Terminal) -> Bool
  window.show([1]) // błąd: Window.show & argument
  window.show(1, 1) // błąd: Window.show & List & Int
  window.show([1], "a") // błąd: Window.show & Int & String
  window.set_title() // błąd: Window.set_title & argument
  window.set_title(1) // błąd: Window.set_title & String & Int
  a1 = window.is_open(1) // błąd: Window.is_open & argument
  a2 = window.pressed("left") // błąd: Window.pressed & argument
  a3 = window.held("left") // błąd: Window.held & argument
  window.close() // błąd: nie ma metody close & is_open & held
  return klawisze(terminal) // błąd: Window & Terminal

fn klawisze(window: Window) -> Bool
  k = window.pressed()
  return contains(window.held(), "left") && window.is_open() && len(k) > 0
"#,
    );
    check(
        "metody-speaker",
        r#"fn speaker_zle(speaker: Speaker, window: Window) -> Int
  speaker.play() // błąd: Speaker.play & argument
  speaker.play([1], 2) // błąd: Speaker.play & argument
  speaker.play(1) // błąd: Speaker.play & List & Int
  a1 = speaker.play([1]) // błąd: Speaker.play
  speaker.stop() // błąd: nie ma metody stop & play
  return dobrze(window) // błąd: Speaker & Window

fn dobrze(speaker: Speaker) -> Int
  speaker.play([])
  speaker.play(samples: [0, 32767, -32768])
  return 1
"#,
    );
}

#[test]
fn metody_terminala_i_plikow_poprawnie() {
    check(
        "metody-dobre",
        r#"fn terminal_dobrze(terminal: Terminal) -> Int
  a = terminal.args()
  s = terminal.read()
  l = terminal.lines()
  b = terminal.read_bytes()
  terminal.write(s + join(a, " ") + join(l, ","))
  terminal.write_bytes(b)
  terminal.write_error("x")
  if len(a) > 1
    terminal.exit(2)
  return len(a)

fn files_dobrze(files: Files) -> String | NotText | FileError
  s = try files.read("a")
  l = try files.lines("a")
  b = try files.read_bytes("a")
  try files.write("b", s)
  try files.write_bytes("c", b)
  try files.append("b", join(l, ","))
  n = try files.list(".")
  try files.remove("b")
  return s + join(n, ",")
"#,
    );
}

#[test]
fn wynik_zapisu_nie_moze_zginac() {
    check(
        "zapis-pominiety",
        r#"fn pominiete(files: Files, b: Bool)
  files.write("a", "b") // błąd: Files.write & try
  files.write_bytes("a", to_bytes("b")) // błąd: Files.write_bytes & try
  files.append("a", "b") // błąd: Files.append & try
  files.remove("a") // błąd: Files.remove & try
  if b
    files.write("c", "d") // błąd: Files.write & try
"#,
    );
    check(
        "zapis-obsluzony",
        r#"fn przez_try(files: Files) -> FileSaved | FileError
  try files.write("a", "b")
  try files.write_bytes("a", to_bytes("b"))
  try files.append("a", "b")
  try files.remove("a")
  return FileSaved

fn przez_match(files: Files) -> Int
  match files.write("a", "b")
    FileSaved => return 1
    NoFile => return 2
    FileRefused => return 3

fn przez_return(files: Files, k: Int) -> FileSaved | FileError
  if k == 1
    return files.write("a", "b")
  if k == 2
    return files.write_bytes("a", to_bytes("b"))
  if k == 3
    return files.append("a", "b")
  return files.remove("a")
"#,
    );
}

// To samo dotyczy każdego wywołania, które może się nie udać. W teście taka linia jest sprawdzeniem (testy.rs).
#[test]
fn pominiety_blad() {
    const TYPES: &str = r#"type Failure = Empty | TooLong(limit: Int)
type Saving = Saved | DiskFull
type Found = Int | NoTask

fn save(s: String, db: Db) -> String | Failure
  if s == ""
    return Empty
  db.save("tasks", key: s, value: s)
  return s

fn store(s: String) -> Saving
  if s == ""
    return DiskFull
  return Saved

fn find(s: String) -> Found
  if s == ""
    return NoTask
  return 1

"#;
    let ignored = r#"fn wlasne(items: List<String>, db: Db) -> Int
  save("a", db) // błąd: save może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż Failure
  store("a") // błąd: wynik store ginie, a może to być Saved | DiskFull: obsłuż go przez `match`
  find("a") // błąd: wynik find ginie, a może to być Int | NoTask: obsłuż go przez `match`
  for s in items
    save(s, db) // błąd: obsłuż Failure
  if len(items) > 1
    save("b", db) // błąd: obsłuż Failure
  match find("a")
    Int n => save("c", db) // błąd: obsłuż Failure
    NoTask =>
      save("d", db) // błąd: obsłuż Failure
  all = items.map(s =>
    save(s, db) // błąd: obsłuż Failure
    return s
  )
  return len(all)

fn wbudowane(s: String, m: Map<String, Int>)
  parse_int(s) // błąd: parse_int może się nie udać, a wynik ginie: napisz `try` przed wywołaniem albo obsłuż NotANumber
  get(m, s) // błąd: get może się nie udać & obsłuż NoKey

fn listy(items: List<String>, db: Db)
  items.map(s => save(s, db)) // błąd: lista z map może zawierać Failure, a wynik ginie: napisz pętlę for
  items.map(s => store(s)) // błąd: lista z map może zawierać Saved, DiskFull

fn zasoby(db: Db, bank: Http, files: Files)
  bank.get("/") // błąd: Http.get może się nie udać, a wynik ginie: obsłuż HttpError
  bank.post("/", "x") // błąd: Http.post może się nie udać, a wynik ginie: obsłuż HttpError
  bank.put("/", "x") // błąd: Http.put może się nie udać, a wynik ginie: obsłuż HttpError
  bank.patch("/", "x") // błąd: Http.patch może się nie udać, a wynik ginie: obsłuż HttpError
  bank.delete("/") // błąd: Http.delete może się nie udać, a wynik ginie: obsłuż HttpError
  db.get<String>("tasks", key: "a") // błąd: Db.get może się nie udać, a wynik ginie: obsłuż NoRow
  files.read("a") // błąd: Files.read może się nie udać & NotText, FileError

fn transakcje(db: Db)
  db.transaction(tx => save("a", tx)) // błąd: Db.transaction może się nie udać, a wynik ginie: obsłuż DbError
  db.transaction(tx => tx.save("tasks", key: "a", value: "b")) // błąd: obsłuż DbError
  db.transaction(tx => // błąd: obsłuż DbError
    tx.delete("tasks", key: "a")
  )
"#;
    check("blad-pominiety", &format!("{}{}", TYPES, ignored));
    // Obsłużony błąd i wynik, który nie może być błędem.
    let handled = r#"fn obsluzone(items: List<String>, db: Db) -> Int | Failure | DbError
  try save("a", db)
  save("b", db) as String or return Empty
  if save("c", db) is Empty
    return 0
  match store("a")
    Saved => db.delete("tasks", key: "a")
    DiskFull => return 1
  for s in items
    try save(s, db)
  if db.transaction(tx => tx.delete("tasks", key: "a")) is DbError
    return 2
  _skipped = save("d", db)
  return db.transaction(tx => try save("e", tx)) as String | Failure or 3

fn zwykle(items: List<String>, files: Files, db: Db)
  length("a")
  either("a")
  items.map(s => length(s))
  db.all<String>("tasks")
  done()

fn length(s: String) -> Int
  return len(s)

fn either(s: String) -> Int | String
  return s

fn done() -> Saved
  return Saved
"#;
    check("blad-obsluzony", &format!("{}{}", TYPES, handled));
    // Na końcu drogi, która ma coś zwrócić, brakuje `return`, a nie `try`.
    let unreturned = r#"fn ostatnia(db: Db) -> String | Failure
  save("a", db) // błąd: ostatnia zwraca String | Failure, ale wynik tej linii ginie: napisz przed nią `return`

fn nazwana(s: String) -> Saving
  store(s) // błąd: nazwana zwraca Saving, ale wynik tej linii ginie: napisz przed nią `return`

fn w_galezi(s: String, db: Db) -> String | Failure
  if s == ""
    save("a", db) // błąd: w_galezi zwraca String | Failure, ale wynik tej linii ginie
  else
    return s

fn w_lambdzie(items: List<String>, db: Db) -> Int
  out = items.map(s =>
    save("b", db) // błąd: save może się nie udać
    save(s, db) // błąd: lambda w map ma zwrócić wartość, ale wynik tej linii ginie
  )
  return len(out)
"#;
    check("blad-bez-return", &format!("{}{}", TYPES, unreturned));
}

// Błędem bywa też rekord. Nie ginie ani w osobnej linii, ani użyty jako wartość.
#[test]
fn pominiety_blad_ktory_jest_rekordem() {
    check("rekord-zle", lost::WRONG);
    check("rekord-dobre", lost::RIGHT);
}

#[test]
fn for_tylko_po_liscie() {
    check(
        "for-zle",
        r#"fn po_slowniku(m: Map<String, Int>)
  for x in m // błąd: Map & keys
    y = x

fn po_bajtach(b: Bytes)
  for x in b // błąd: Bytes & at(
    y = x

fn po_tekscie(s: String)
  for x in s // błąd: String & chars
    y = x

fn po_liczbie(n: Int)
  for x in n // błąd: for & Int
    y = x

fn po_wierszach(files: Files)
  for x in files.lines("a") // błąd: for & FileRefused & try
    y = x

fn po_katalogu(files: Files)
  for x in files.list(".") // błąd: for & FileRefused & try
    y = x
"#,
    );
    check(
        "for-dobre",
        r#"fn z_terminala(terminal: Terminal)
  for line in terminal.lines()
    terminal.write(line)
  for a in terminal.args()
    terminal.write(a)

fn z_plikow(files: Files, path: String) -> Int | FileError
  var n = 0
  for line in try files.lines(path)
    n = n + len(line)
  for name in try files.list(path)
    n = n + len(name)
  return n

fn po_kluczach(m: Map<String, Int>) -> Int
  var s = 0
  for k in keys(m)
    s = s + (get(m, k) as Int or 0)
  for v in values(m)
    s = s + v
  return s
"#,
    );
}

#[test]
fn try_przed_files_wymaga_miejsca_na_bledy() {
    check(
        "try-zle",
        r#"fn nic(files: Files) -> String
  return try files.read("a") // błąd: NotText & NoFile & FileRefused

fn tylko_tekst(files: Files) -> String | NotText
  return try files.read("a") // błąd: NoFile & FileRefused

fn tylko_pliki(files: Files) -> String | FileError
  return try files.read("a") // błąd: tylko_pliki & NotText

fn jeden_wariant(files: Files) -> String | NoFile
  return try files.read("a") // błąd: NotText & FileRefused

fn wiersze(files: Files) -> List<String>
  return try files.lines("a") // błąd: NoFile & FileRefused

fn bajty(files: Files) -> Bytes
  return try files.read_bytes("a") // błąd: NoFile & FileRefused

fn katalog(files: Files) -> List<String>
  return try files.list("a") // błąd: NoFile & FileRefused

fn zapisy(files: Files) -> FileSaved
  try files.write("a", "b") // błąd: Files.write & FileRefused
  try files.write_bytes("a", to_bytes("b")) // błąd: Files.write_bytes & FileRefused
  try files.append("a", "b") // błąd: Files.append & FileRefused
  try files.remove("a") // błąd: Files.remove & FileRefused
  return FileSaved
"#,
    );
    check(
        "try-dobre",
        r#"fn tekst(files: Files) -> String | NotText | FileError
  s = try files.read("a")
  return s

fn same_warianty(files: Files) -> Int | NotText | NoFile | FileRefused
  b = try files.read_bytes("a")
  s = try files.read("b")
  n = try files.list(".")
  l = try files.lines("c")
  return len(b) + len(s) + len(n) + len(l)

fn wyzej(files: Files) -> String | NotText | FileError
  return try tekst(files)
"#,
    );
}

#[test]
fn try_przed_funkcja_wbudowana_wymaga_miejsca_na_blad() {
    check(
        "try-wbudowane-zle",
        r#"type Wiersz
  nazwa: String

fn bez_miejsca(t: String) -> Int
  return try parse_int(t) // błąd: try parse_int: wynik bez_miejsca nie obejmuje błędów NotANumber

fn inny_blad(m: Map<String, Int>) -> Int | NotANumber
  return try get(m, "a") // błąd: try get: wynik inny_blad nie obejmuje błędów NoKey

fn kwota(t: String) -> Money
  return try parse_money(t) // błąd: try parse_money: & NotANumber

fn ulamek(t: String) -> Float
  return try parse_float(t) // błąd: try parse_float: & NotANumber

fn tekst(b: Bytes) -> String
  return try to_text(b) // błąd: try to_text: & NotText

fn bez_wyniku(t: String)
  n = try parse_int(t) // błąd: funkcja bez_wyniku nie ma w wyniku miejsca na błędy NotANumber

fn inny_typ(t: String) -> String | NotANumber
  return try parse_int(t) // błąd: inny_typ zwraca String | NotANumber, a return daje Int

fn bez_bledu(t: String) -> String
  return try trim(t) // błąd: `try`: wynik trim nie ma wariantów błędu

fn konstruktor(t: String) -> Wiersz
  return try Wiersz(nazwa: t) // błąd: `try`: wynik Wiersz nie ma wariantów błędu

fn zmienna(t: String) -> Int | NotANumber
  r = parse_int(t)
  return try r // błąd: `try` stoi tylko przed wywołaniem funkcji

fn podpowiedz(t: String) -> Int
  return parse_int(t) // błąd: obsłuż NotANumber: `try` przed wywołaniem, `as Int or …` albo `match`
"#,
    );
    check(
        "try-wbudowane-dobre",
        r#"type Maly = Int(value < 10)

fn ze_slownika(m: Map<String, Int>) -> Int | NoKey
  x = try get(m, "a")
  return x

fn z_napisu(s: String) -> Float | NotANumber
  return try parse_float(s)

fn suma(ts: List<String>) -> Money | NotANumber
  var s = 0.00 as Money or 0
  for t in ts
    s = s + try parse_money(t)
  return s

fn maly(t: String) -> Maly | NotANumber
  return try parse_int(t) as Maly or 9

fn z_pliku(files: Files) -> Int | NotText | NotANumber | FileError
  return try parse_int(trim(try to_text(try files.read_bytes("a"))))
"#,
    );
}

// Lambda ze zmiennej może trafić do map tak samo jak ta wprost, więc `try` ma w niej ten sam skutek.
#[test]
fn try_w_lambdzie_dziala_tylko_wprost_w_transakcji() {
    check("try-zmienna-zle", stored::WRONG);
    check("try-zmienna-dobre", stored::RIGHT);
}

// Błąd oddany przez taką lambdę zostałby na liście, a funkcja liczyłaby dalej.
#[test]
fn try_nie_dziala_w_lambdzie_na_liscie() {
    check(
        "try-lambda",
        r#"fn liczba(t: String) -> Int | NotANumber
  return parse_int(t)

fn w_map(ts: List<String>) -> List<Int> | NotANumber
  return ts.map(t => try parse_int(t)) // błąd: `try` nie działa w lambdzie map & napisz pętlę for

fn przed_swoja(ts: List<String>) -> List<Int> | NotANumber
  return ts.map(t => try liczba(t)) // błąd: `try` nie działa w lambdzie map

fn w_bloku(ts: List<String>) -> List<Int> | NotANumber
  return ts.map(t =>
    n = try parse_int(t) // błąd: `try` nie działa w lambdzie map
    return n + 1
  )

fn w_filter(ts: List<String>) -> List<String> | NotANumber
  return ts.filter(t => try parse_int(t) > 1) // błąd: `try` nie działa w lambdzie filter

fn w_sort_by(ts: List<String>) -> List<String> | NotANumber
  return sort_by(ts, t => try parse_int(t)) // błąd: `try` nie działa w lambdzie sort_by

fn w_group_by(ts: List<String>) -> Map<Int, List<String>> | NotANumber
  return group_by(ts, t => try parse_int(t)) // błąd: `try` nie działa w lambdzie group_by

fn podpowiedz(ts: List<String>) -> List<String>
  return ts.filter(t => parse_int(t) > 1) // błąd: obsłuż NotANumber: `as Int or …` albo `match`

fn w_petli(ts: List<String>) -> List<Int> | NotANumber
  var ns = []
  for t in ts
    ns = ns + [try parse_int(t)]
  return ns.map(n => n + 1)
"#,
    );
}

// Takie `_` jest w każdym miejscu, w którym coś wiąże nazwę, więc żadne nie przepuści odczytu.
#[test]
fn pominietej_wartosci_nie_da_sie_odczytac() {
    for (name, program) in dropped::WRONG {
        check(name, program);
    }
}

#[test]
fn warianty_trzeba_obsluzyc() {
    check(
        "warianty-zle",
        r#"type R
  n: Int

fn liczba(x: Int) -> Int
  return x

fn dzialanie(m: Map<String, Int>) -> Int
  return get(m, "a") + 1 // błąd: NoKey

fn zwrot(m: Map<String, Int>) -> Int
  return get(m, "a") // błąd: NoKey

fn parametr(m: Map<String, Int>) -> Int
  return liczba(get(m, "a")) // błąd: NoKey

fn pole(m: Map<String, Int>) -> R
  return R(n: get(m, "a")) // błąd: R.n & NoKey

fn galezie(m: Map<String, Int>) -> Int
  match get(m, "a") // błąd: match & NoKey
    Int n => return n

fn nieznane(x: Int) -> Int
  if x is Nic // błąd: nieznany typ Nic
    return 1
  return x as Nic or 0 // błąd: nieznany typ Nic

fn poczta(mail: Mailer) // błąd: nieznany typ Mailer; pocztę wysyła biblioteka: sowa add https://github.com/sowalang/mailer
  return

fn ulamek(s: String) -> Float
  return parse_float(s) + 1.0 // błąd: NotANumber

fn tekst(b: Bytes) -> String
  return to_text(b) // błąd: NotText

fn plik(files: Files) -> String
  return files.read("a") // błąd: NotText & NoFile & FileRefused

fn bajty(files: Files) -> Bytes
  return files.read_bytes("a") // błąd: NoFile & FileRefused

fn plik_w_match(files: Files) -> Int
  match files.read("a") // błąd: match & NotText
    String s => return len(s)
    NoFile => return 0
    FileRefused => return 0
"#,
    );
    check(
        "warianty-dobre",
        r#"fn domyslna(m: Map<String, Int>) -> Int
  x = get(m, "a") as Int or return 0
  return x + (get(m, "b") as Int or 0)

fn galezie(m: Map<String, Int>) -> Int
  match get(m, "a")
    Int n => return n
    NoKey => return 0

fn po_warunku(m: Map<String, Int>) -> Int
  x = get(m, "a")
  if x is NoKey
    return 0
  return x + 1

fn dalej(m: Map<String, Int>) -> Int | NoKey
  return get(m, "a")

fn wiersze(files: Files) -> Int
  match files.lines("a")
    List l => return len(l)
    NoFile => return 0
    FileRefused => return 0
"#,
    );
}

// `as` nie przelicza wartości: bez błędu te zamiany dawałyby po cichu zawsze to, co stoi po `or`.
#[test]
fn as_ktore_nigdy_nie_pasuje() {
    check(
        "as-nigdy",
        r#"type Oceny = Map<String, Float>

type Udzial = Float(value >= 0 && value <= 1)

type Nazwa = String(len(value) > 0)

type Dane
  xs: List<Int>
  m: Oceny

fn zle_napisy(s: String, n: Nazwa) -> Int
  a = s as List<Int> or []
  b = s as Map<String, Int> or empty_map()
  c = s as Oceny or empty_map()
  k = s as Map<Int, String> or empty_map() // błąd: String nigdy nie jest słownikiem z kluczem Int & tylko String
  d = s as Bytes or to_bytes("") // błąd: String nigdy nie jest Bytes & to_bytes(s)
  e = s as Int or 0 // błąd: String nigdy nie jest Int & parse_int(s)
  g = n as Int(value > 0) or 1 // błąd: String nigdy nie jest Int & parse_int(s)
  return len(a) + len(b) + len(c) + len(d) + e + g + len(k)

fn zle_liczby(s: String, b: Bytes, x: Float, k: Money) -> String
  a = s as Float or 0 // błąd: String nigdy nie jest Float & parse_float(s)
  c = "0.5" as Udzial or 0 // błąd: String nigdy nie jest Float & parse_float(s)
  d = s as Money or 0 // błąd: String nigdy nie jest Money & parse_money(s)
  e = b as String or "" // błąd: Bytes nigdy nie jest String & to_text(b)
  g = x as Int or 0 // błąd: Float nigdy nie jest Int & floor(x)
  h = x as Money or 0 // błąd: Float nigdy nie jest Money & to_money(x, 2)
  i = k as Float or 0 // błąd: Money nigdy nie jest Float & to_float(x)
  return to_string(a) + to_string(c) + to_string(d) + e + to_string(g) + to_string(h) + to_string(i)

fn dobrze(s: String, files: Files, x: Float, i: Int) -> Int
  a = s as Dane or Dane(xs: [], m: empty_map())
  b = files.lines(s) as List<String> or []
  c = files.read_bytes(s) as Bytes or to_bytes("")
  d = get(put(empty_map(), "k", ["a"]), s) as List<String> or []
  e = parse_int(s) as Int(value > 0) or 1
  g = parse_float(s) as Udzial or 0
  h = x as Udzial or 0.5
  j = i as Float or 0
  k = i as Money or 0
  l = 0.5 as Money or 0
  m = 0.5 as Udzial or 0
  n = s as Nazwa or "x"
  o = to_text(c) as String or ""
  if g + h + j + m > 1 && k + l > 1
    return len(n) + len(o)
  return len(a.xs) + len(a.m) + len(b) + len(c) + len(d) + e
"#,
    );
}

#[test]
fn metody_i_nazwane_argumenty_z_przyzwyczajenia() {
    check(
        "metody-nazwy",
        r#"type Punkt
  x: Int

fn zle(s: String, m: Map<String, Int>, xs: List<Int>, p: Punkt, b: Bytes) -> String
  a = s.trim() // błąd: String nie ma metody trim & trim(x)
  c = m.get("a") // błąd: Map nie ma metody get & get(x, …)
  d = xs.len() // błąd: List nie ma metody len & len(x)
  e = xs.push(1) // błąd: lista nie ma metody push & map, filter, reverse
  g = s.lines() // błąd: String nie ma metody lines & listy
  h = p.norma() // błąd: Punkt nie ma metody norma & listy
  i = b.to_hex() // błąd: Bytes nie ma metody to_hex & to_hex(x)
  j = contains(sub: "a", s: s) // błąd: contains bierze argumenty po kolei, bez nazw
  k = put(value: 1, map: m, key: "a") // błąd: put bierze argumenty po kolei, bez nazw
  return to_string([a]) + to_string([c]) + to_string([d]) + to_string([e]) + to_string([g]) + to_string([h]) + to_string([i]) + to_string([j]) + to_string([k])

fn dobrze(xs: List<Int>, p: Punkt) -> Int
  ys = xs.map(x => x + p.x).filter(x => x > 0).reverse()
  return len(ys) + p.x
"#,
    );
}

#[test]
fn files_w_sowa_toml_potrzebuje_dir() {
    let main_impl = format!("{}  terminal.write(\"\")\n", MAIN);
    // Wiersze 9 i 13 sowa.toml to wpisy `files` w [resources] i [resources.test].
    let cases: [(&str, &str, &str, &[&str]); 2] = [
        (
            "brak",
            r#"{ type = "Files" }"#,
            r#"{ type = "Files", dir = "memory" }"#,
            &["sowa.toml:9: [resources] files: brakuje dir"],
        ),
        (
            "nie-tekst",
            r#"{ type = "Files", dir = 1 }"#,
            r#"{ type = "Files" }"#,
            &[
                "sowa.toml:9: [resources] files: dir musi być tekstem",
                "sowa.toml:13: [resources.test] files: brakuje dir",
            ],
        ),
    ];
    for (name, res, test, want) in cases {
        let toml = TOML
            .replace(r#"files = { type = "Files", dir = "." }"#, &format!("files = {}", res))
            .replace(r#"files = { type = "Files", dir = "memory" }"#, &format!("files = {}", test));
        let dir = files(
            &format!("dir-{}", name),
            &[
                ("sowa.toml", toml.as_str()),
                ("src/main.sowa", MAIN),
                ("impl/main.impl.sowa", main_impl.as_str()),
                ("docs/README.md", "# T\n"),
            ],
        );
        let out = sowa(&dir, &["check"], b"");
        let errors: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
        assert_eq!(errors.len(), want.len(), "{}: {}", name, out.stderr);
        assert!(want.iter().all(|w| errors.iter().any(|e| e.starts_with(w))), "{}: {}", name, out.stderr);
        assert_eq!(out.code, Some(1), "{}: {}", name, out.stderr);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Pola zasobów Files i ExecutableFiles; `static` ma te same reguły co w Server (serwer.rs).
#[test]
fn pola_files_i_executable_files() {
    const NO_DIR: &str = "brakuje dir, czyli katalogu z plikami, np. dir = \".\"";
    const BOTH: &str = "dir i static się wykluczają: static to katalog wbudowany w program, tylko do odczytu";
    let not_public = "static musi być katalogiem w impl/, np. \"impl/public\": wszystko, co w nim leży, widzi każdy";
    let cases: [(&str, &str, &[&str]); 12] = [
        ("Files", "static = \"impl/templates\"", &[]),
        ("Files", "dir = \".\", static = \"impl/templates\"", &[BOTH]),
        ("Files", "static = \"docs\"", &[not_public]),
        ("Files", "static = \"impl/brak\"", &["static wskazuje katalog, którego nie ma: impl/brak"]),
        ("Files", "static = \"impl/templates/a.txt\"", &["static musi być katalogiem, a jest plikiem"]),
        ("Files", "static = \"impl/link\"", &["static nie może prowadzić przez dowiązanie symboliczne"]),
        ("Files", "static = 1", &["static musi być katalogiem z plikami, np. \"impl/public\""]),
        ("Files", "statc = \"impl/templates\"", &["statc nie jest polem Files (są dir, static i only)", NO_DIR]),
        ("ExecutableFiles", "dir = \".\"", &[]),
        ("ExecutableFiles", "dir = 1", &["dir musi być tekstem, np. dir = \".\""]),
        ("ExecutableFiles", "dir = \".\", executable = true", &["executable nie jest polem ExecutableFiles (są dir i only)"]),
        ("ExecutableFiles", "static = \"impl/templates\"", &["static nie jest polem ExecutableFiles (są dir i only)", NO_DIR]),
    ];
    for (i, (ty, fields, want)) in cases.iter().enumerate() {
        let toml = format!("[project]\nname = \"p\"\n\n[resources]\ndata = {{ type = \"{}\", {} }}\n", ty, fields);
        let (src, code) = (format!("fn main(data: {})\n", ty), format!("fn main(data: {})\n  return\n", ty));
        let all = [("sowa.toml", &*toml), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code), ("impl/templates/a.txt", "a"), ("docs/README.md", "# P\n")];
        let dir = files(&format!("pola-{}", i), &all);
        std::os::unix::fs::symlink("templates", dir.join("impl/link")).unwrap();
        let out = sowa(&dir, &["check"], b"");
        let errors: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
        let want: Vec<String> = want.iter().map(|w| format!("sowa.toml:5: [resources] data: {}", w)).collect();
        assert_eq!(errors, want, "{} {}: {}", ty, fields, out.stderr);
        assert_eq!(out.code, Some(if want.is_empty() { 0 } else { 1 }), "{} {}", ty, fields);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn match_na_odczycie_pliku_w_obu_trybach() {
    let program = r#"  for p in ["jest.txt", "zly.bin", "brak.txt", "katalog"]
    match files.read(p)
      String s => terminal.write(p + " tekst " + s + "\n")
      FileError => terminal.write(p + " FileError\n")
      NotText => terminal.write(p + " NotText\n")
"#;
    let main_impl = format!("{}{}", MAIN, program);
    let dir = files(
        "odczyt",
        &[
            ("sowa.toml", TOML),
            ("src/main.sowa", MAIN),
            ("impl/main.impl.sowa", main_impl.as_str()),
            ("docs/README.md", "# T\n"),
            ("jest.txt", "abc"),
        ],
    );
    std::fs::write(dir.join("zly.bin"), [0xff, 0xfe]).unwrap();
    std::fs::create_dir(dir.join("katalog")).unwrap();
    // brak.txt to NoFile, a katalog to FileRefused: oba łapie gałąź FileError. Zły UTF-8 łapie tylko NotText.
    for args in [&["run"][..], &["run", "--release"]] {
        let out = sowa(&dir, args, b"");
        let got = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            got, "jest.txt tekst abc\nzly.bin NotText\nbrak.txt FileError\nkatalog FileError\n",
            "{:?}: {}",
            args, out.stderr
        );
        assert_eq!(out.code, Some(0), "{:?}: {}", args, out.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn wlasna_unia_z_wbudowanymi_bledami() {
    check(
        "unia-wbudowanych-zle",
        r#"type Zle = NotText(powod: String) | FileError // błąd: NotText jest już zdefiniowany
"#,
    );
    let program = r#"  for p in ["jest.txt", "zly.bin", "brak.txt"]
    terminal.write(opis(wczytaj(files, p)) + "\n")
  m = put(empty_map(), "a", 1)
  for k in ["a", "b", ""]
    terminal.write(liczba(daj(m, k)) + "\n")
  terminal.write(ile(wiersze(files, "jest.txt")) + ile(wiersze(files, "brak.txt")) + "\n")

type Blad = NotText | FileError

type Brak = NoKey | Pusty

type BladWierszy = FileError | ZlyWiersz(n: Int)

fn wczytaj(files: Files, p: String) -> String | Blad
  return try files.read(p)

fn opis(r: String | Blad) -> String
  match r
    String s => return "tekst " + s
    Blad b => return "Blad " + to_string(b)

fn daj(m: Map<String, Int>, k: String) -> Int | Brak
  if k == ""
    return Pusty
  return get(m, k)

fn liczba(x: Int | Brak) -> String
  match x
    Int n => return to_string(n)
    Brak b => return to_string(b)

fn wiersze(files: Files, p: String) -> Int | BladWierszy
  l = try files.lines(p)
  if len(l) == 1
    return ZlyWiersz(n: 1)
  return len(l)

fn ile(x: Int | BladWierszy) -> String
  match x
    Int n => return to_string(n)
    ZlyWiersz z => return " wiersz " + to_string(z.n)
    FileError => return " plik"
"#;
    let main_impl = format!("{}{}", MAIN, program);
    let dir = files(
        "unia-wbudowanych",
        &[
            ("sowa.toml", TOML),
            ("src/main.sowa", MAIN),
            ("impl/main.impl.sowa", main_impl.as_str()),
            ("docs/README.md", "# T\n"),
            ("jest.txt", "abc"),
        ],
    );
    std::fs::write(dir.join("zly.bin"), [0xff, 0xfe]).unwrap();
    let want = "tekst abc\nBlad NotText\nBlad NoFile\n1\nNoKey\nPusty\n wiersz 1 plik\n";
    for args in [&["run"][..], &["run", "--release"]] {
        let out = sowa(&dir, args, b"");
        assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{:?}: {}", args, out.stderr);
        assert_eq!(out.code, Some(0), "{:?}: {}", args, out.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// W funkcji wynik warunku w osobnej linii ginie. W teście taka linia jest sprawdzeniem (testy.rs).
#[test]
fn warunek_w_osobnej_linii() {
    check(
        "warunek",
        r#"type Kolor = Red | Green

fn porownania(n: Int, name: String, k: Kolor | NoValue)
  n == 1 // błąd: wynik tego warunku ginie: napisz przed nim `return` albo `if` lub przenieś go do testu
  name != "a" // błąd: ginie
  n >= 0 // błąd: ginie
  k is Kolor // błąd: ginie
  k is not NoValue // błąd: ginie
  not contains(name, "a") // błąd: ginie
  n > 0 && n < 9 // błąd: ginie
  len(name) == 0 || n == 0 // błąd: ginie

fn bloki(items: List<Int>, text: String) -> Int
  for n in items
    n == 1 // błąd: ginie
  var i = 0
  while i < 3
    i = i + 1
    i < 2 // błąd: ginie
  if i == 3
    i == 4 // błąd: ginie
  else
    i == 5 // błąd: ginie
  match parse_int(text)
    Int n => n == 1 // błąd: ginie
    NotANumber =>
      i == 6 // błąd: ginie
  n = parse_int(text) as Int or
    i == 7 // błąd: ginie
    return 0
  all = items.map(x =>
    x == 8 // błąd: ginie
    return x
  )
  return n + len(all)

fn uzyte(n: Int, items: List<Int>, terminal: Terminal) -> Bool
  small = n < 9
  if n == 1
    terminal.write("a")
  while n > 100
    return false
  some = items.filter(x => x == n)
  return small && len(some) > 0
"#,
    );
}

// Funkcja z `->` kończy się przez `return` na każdej drodze. Pętli nie da się przerwać, więc po `while true` nic nie trzeba.
#[test]
fn droga_bez_return() {
    check(
        "bez_return",
        r#"type Kolor = Red | Green
type Towar
  cena: Int
type Saved = Done

fn wartosc(n: Int) -> Int
  n * 2 // błąd: wartosc zwraca Int, ale wynik tej linii ginie: napisz przed nią `return`

fn wywolanie(n: Int) -> Int | BladWierszy
  wartosc(n) // błąd: wywolanie zwraca Int | BladWierszy, ale wynik tej linii ginie
type BladWierszy = Zly

fn lista(items: List<Int>) -> List<Int>
  items.map(x => x + 1) // błąd: wynik tej linii ginie

fn rekord(n: Int) -> Towar
  Towar(cena: n) // błąd: wynik tej linii ginie

fn warunek(n: Int) -> Bool
  n > 0 // błąd: wynik tego warunku ginie

fn bez_wyniku(terminal: Terminal)
  terminal.write("a")

fn instrukcje(n: Int, terminal: Terminal) -> Int
  if n == 1
    terminal.write("a") // błąd: instrukcje zwraca Int, ale tu kończy się bez `return`
  else
    if n == 2
      bez_wyniku(terminal) // błąd: tu kończy się bez `return`
    else
      var m = n
      m = m + 1 // błąd: tu kończy się bez `return`

fn sam_if(n: Int) -> Int
  if n > 0 // błąd: sam_if zwraca Int, ale gdy warunek tego `if` nie jest spełniony, kończy się bez `return`
    return n

fn galezie(k: Kolor) -> Int
  match k
    Red => 1 // błąd: wynik tej linii ginie
    Green =>
      if k is Red // błąd: gdy warunek tego `if` nie jest spełniony
        return 2

fn petle(items: List<Int>, n: Int) -> Int
  if n == 0
    for x in items // błąd: petle zwraca Int, ale po tej pętli kończy się bez `return`
      return x
  else
    while n > 1 // błąd: po tej pętli kończy się bez `return`
      return n

fn lambdy(items: List<Int>, n: Int) -> List<Int>
  a = items.map(x =>
    if x > 0 // błąd: lambda w map ma zwrócić wartość, ale gdy warunek tego `if` nie jest spełniony
      return x
  )
  b = items.filter(x =>
    y = x + n
    y * 2 // błąd: lambda w filter ma zwrócić wartość, ale wynik tej linii ginie
  )
  c = sort_by(items, x =>
    if x > 0
      return // błąd: return bez wartości, a lambda w sort_by ma ją zwrócić: napisz return <wartość>
    return x
  )
  return a + b + c

fn zapis(n: Int, db: Db) -> Int | DbError
  return db.transaction(tx =>
    tx.save("a", key: "b", value: n)
    if n > 0 // błąd: lambda w transaction ma zwrócić wartość, ale gdy warunek tego `if` nie jest spełniony
      return n
  )

fn po_or(text: String, terminal: Terminal) -> Int
  n = parse_int(text) as Int or
    terminal.write("zła liczba") // błąd: blok po `or` musi zakończyć się return
  return n

fn puste(n: Int) -> Towar
  if n > 0
    return // błąd: return bez wartości, a funkcja zwraca Towar: napisz return <wartość>
  m = parse_int("1") as Int or return // błąd: return bez wartości, a funkcja zwraca Towar
  return Towar(cena: m)
"#,
    );
    check(
        "z_return",
        r#"type Kolor = Red | Green

fn obie(n: Int, k: Kolor) -> Int
  if n > 0
    return n
  else
    match k
      Red => return 1
      Green =>
        if n == 0
          return 2
        return 3

fn bez_konca(n: Int) -> Int
  var i = n
  while true
    i = i + 1
    if i > 10
      return i

fn dalej_nie_dojdzie(n: Int) -> Int
  return n
  m = n + 1
  terminal_nic(m)

fn terminal_nic(n: Int)
  if n > 0
    return

fn zapis(n: Int, db: Db, terminal: Terminal) -> Int
  match db.transaction(tx =>
    if n == 0
      return
    tx.save("a", key: "b", value: n)
  )
    DbError => terminal.write("błąd")
    _ => terminal.write("zapisane")
  return n

fn po_or(text: String, terminal: Terminal) -> Int
  n = parse_int(text) as Int or
    terminal.write("zła liczba")
    return 0
  return n
"#,
    );
}

#[test]
fn podmiana_elementu_listy() {
    check(
        "podmiana",
        r#"type Kolor = Red | Green

type Pudlo
  items: List<Int>

fn bez_przypisania(xs: List<Int>, b: Bytes, p: Pudlo)
  replace_at(xs, 0, 1) // błąd: replace_at nie zmienia listy, tylko zwraca nową: napisz xs = replace_at(xs, …)
  replace_at(b, 0, 1) // błąd: napisz b = replace_at(b, …)
  replace_at(p.items, 0, 1) // błąd: wynik trzeba przypisać
  replace_at([1], 0, 1) // błąd: wynik trzeba przypisać

fn zly_element(xs: List<Int>, ls: List<List<Int>>, us: List<Int | String>, b: Bytes)
  a = replace_at(xs, 0, "a") // błąd: replace_at: element listy ma typ Int, a dostaje String
  c = replace_at(ls, 0, ["a"]) // błąd: replace_at: element listy ma typ List<Int>, a dostaje List<String>
  d = replace_at(us, 0, 1.5) // błąd: replace_at: element listy ma typ Int | String, a dostaje Float
  e = replace_at(b, 0, "a") // błąd: replace_at: bajt ma typ Int, a dostaje String

fn zle_argumenty(xs: List<Int>, m: Map<String, Int>, b: Bytes)
  a = replace_at(m, 0, 1) // błąd: replace_at bierze List albo Bytes, a dostaje Map
  c = replace_at("abc", 0, "x") // błąd: replace_at bierze List albo Bytes, a dostaje String
  d = replace_at(xs, "0", 1) // błąd: replace_at bierze Int, a dostaje String
  e = replace_at(xs, 0) // błąd: replace_at bierze 3 argumenty, a dostaje 2
  f = xs.replace_at(0, 1) // błąd: replace_at(x, …)

fn nieobsluzony_blad(xs: List<Int>, b: Bytes)
  a = replace_at(xs, parse_int("1"), 1) // błąd: replace_at dostaje Int | NotANumber; obsłuż NotANumber
  c = replace_at(b, 0, parse_int("1")) // błąd: replace_at dostaje Int | NotANumber; obsłuż NotANumber

fn wynik(xs: List<Int>) -> List<String>
  return replace_at(xs, 0, 1) // błąd: return daje List<Int>
"#,
    );
    check(
        "podmiana-dobra",
        r#"type Kolor = Red | Green

type Pudlo
  items: List<Int>

fn listy(xs: List<Int>, ls: List<List<Int>>, us: List<Int | String>, ks: List<Kolor>) -> List<Int>
  a = replace_at(us, 0, "a")
  b = replace_at(ls, 0, [])
  c = replace_at(ks, 0, Green)
  d = replace_at(xs, len(xs) - 1, parse_int("1") as Int or 0)
  return replace_at(d, len(a) + len(b) + len(c), 1)

fn kwoty(fs: List<Float>, ms: List<Money>) -> Money
  a = replace_at(fs, 0, 1)
  b = replace_at(ms, 0, 1.5)
  return at(b, 0) + to_money(at(a, 0), 2)

fn bajty(b: Bytes, p: Pudlo) -> Pudlo
  c = replace_at(b, 0, 255)
  return p with items: replace_at(p.items, 0, at(c, 0))
"#,
    );
}

#[test]
fn przyzwyczajenia_z_innych_jezykow() {
    for (i, (body, hint)) in [
        ("  x = m[\"a\"]", "at(xs, i) & get(m, k)"),
        ("  var xs = [1]\n  xs[0] = 2", "xs = replace_at(xs, i, x) & m = put(m, k, v)"),
        ("  x = {}", "empty_map()"),
        ("  n = len({\"a\": 1})", "empty_map()"),
        ("  x = Map()", "nieznana funkcja Map & empty_map()"),
        ("  for k, v in m @\n    n = 1", "for k in keys(m)"),
        ("  for (k, v) in m @\n    n = 1", "for k in keys(m)"),
        ("  n = len m", "wywołanie funkcji ma nawiasy: len("),
        ("  n = float(1)", "to_float(n) & parse_float(s)"),
        ("  n = int(1.5)", "floor(x) & parse_int(s)"),
        ("  n = 1 & 2", "bit_and(a, b) & `&&`"),
        ("  n = 1 | 2", "bit_or(a, b) & `||`"),
        ("  n = 1 ^ 2", "bit_xor(a, b)"),
        ("  n = ~1", "bit_xor(x, maska)"),
        ("  n = 1 << 2", "shift_left(a, n)"),
        ("  n = 8 >> 2", "shift_right(a, n)"),
        ("  n = 0xff", "dziesiętnie"),
        ("  n = 1e-3", "dziesiętnie"),
        ("  n = .5", "0.5"),
        ("  n = 5.", "po kropce musi być cyfra: 5.0"),
        ("  n = NaN", "nie ma NaN"),
        ("  print(\"x\")", "terminal.write"),
        ("  n = bytes(\"a\")", "to_bytes(s)"),
        ("  var s = empty_map()\n  put(s, \"a\", 1)", "napisz s = put(s, …)"),
        ("  for x in [1]\n    break", "nie ma break"),
        ("  for x in [1]\n    continue", "nie ma continue"),
    ]
    .into_iter()
    .enumerate()
    {
        // `@` wskazuje wiersz błędu; bez niego to ostatni wiersz.
        let marked = if body.contains('@') { body.replace('@', &format!("// błąd: {hint}")) } else { format!("{body} // błąd: {hint}") };
        let program = format!("fn a(m: Map<String, Int>)\n{marked}\n");
        check(&format!("nawyk-{i}"), &program);
    }
    check(
        "nawyk-return",
        r#"fn a(files: Files) -> Int | FileError
  for line in try files.lines("a")
    if line == "x"
      return // błąd: return bez wartości & Int
  return 1

fn b(files: Files) -> FileError
  for line in try files.lines("a") // błąd: po tej pętli kończy się bez `return`
    if line == "x"
      return // błąd: return bez wartości & FileError
"#,
    );
}

// Limit długości przykładu liczy linie od słowa example do ostatniej linii bloku, bez tego, co jest dalej.
#[test]
fn dlugosc_przykladu_bez_linii_po_nim() {
    let warnings = |name: &str, body: usize, after: &str| {
        let mut src = "fn main(terminal: Terminal)\n\nfn f(a: Int) -> Int\n  example\n".to_string();
        for n in 1..body {
            src += &format!("    x{n} = f({n})\n");
        }
        src += &format!("    f(1) == 1\n{after}");
        let mut code = "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn f(a: Int) -> Int\n  return a\n".to_string();
        if after.contains("fn g") {
            code += "\nfn g(a: Int) -> Int\n  return a\n";
        }
        let dir = files(
            &format!("dlugosc-{name}"),
            &[("sowa.toml", "[project]\nname = \"p\"\n"), ("docs/README.md", "# p\n"), ("src/main.sowa", &src), ("impl/main.impl.sowa", &code)],
        );
        let out = sowa(&dir, &["check"], b"");
        assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
        std::fs::remove_dir_all(dir).unwrap();
        format!("{}{}", out.text(), out.stderr)
    };
    let next = "fn g(a: Int) -> Int\n";
    for (i, after) in ["", "\n\n", next, &format!("\n{next}"), &format!("\n\n// Komentarz.\n{next}")].into_iter().enumerate() {
        let five = warnings(&format!("5-{i}"), 4, after);
        assert!(!five.contains("dłuższe scenariusze"), "{after:?}: {five}");
        let six = warnings(&format!("6-{i}"), 5, after);
        assert!(six.contains("przykład ma 6 linii"), "{after:?}: {six}");
    }
}

// Lambda nie jest zwykłą wartością, a zwykłej wartości nie da się wywołać jak lambdy.
#[test]
fn lambda_w_miejscu_wartosci() {
    check("lambda-zle", lambdas::without_main(lambdas::WRONG));
    check("lambda-dobre", lambdas::without_main(lambdas::RIGHT));
}

// Pole wariantu pilnuje swojego typu tak samo jak pole rekordu, a `with` nie dopisze pola, którego nie ma.
#[test]
fn pola_wariantow() {
    check("pola-wariantow-zle", variants::WRONG);
    check("pola-wariantow-dobre", variants::RIGHT);
}

// Uprawnienie ma jedną nazwę: tę z parametru. Można wywołać jego metodę albo przekazać je w parametrze.
#[test]
fn uprawnienie_ma_jedna_nazwe() {
    check(
        "jedna-nazwa",
        r#"
type Alias = Terminal

fn dobrze(t: Terminal, db: Db)
  t.write("a")
  pisz("b", t)
  pisz(t: t, s: "c")
  for x in [1, 2].map(n => n + 1)
    pisz(to_string(x), t)
  _a = db.transaction(tx => zapisz(tx))

fn pisz(s: String, t: Terminal)
  t.write(s)

fn zapisz(db: Db)
  db.save("k", key: "a", value: 1)

fn przypisanie(t: Terminal)
  a = t // błąd: t to uprawnienie (Terminal)
  a.write("")

// `_` nie da się odczytać (dropped.rs), ale wyjątku dla niego nie ma.
fn podkreslenie(t: Terminal)
  _ = t // błąd: t to uprawnienie (Terminal)

fn zmienna(t: Terminal)
  var a = t // błąd: t to uprawnienie (Terminal)
  a = t // błąd: t to uprawnienie (Terminal)
  a.write("")

fn dopasowanie(t: Terminal)
  match t // błąd: t to uprawnienie (Terminal)
    a => a.write("")

fn zamiana(t: Terminal, u: Terminal)
  a = t as Terminal or return // błąd: t to uprawnienie (Terminal)
  a.write("")
  (1 as Terminal or u).write("") // błąd: u to uprawnienie (Terminal)

fn lista(t: Terminal)
  for a in [t] // błąd: t to uprawnienie (Terminal)
    a.write("")
  at([t], 0).write("") // błąd: t to uprawnienie (Terminal)
  _ = [t].map(a => a.write("")) // błąd: t to uprawnienie (Terminal)

fn lambda(t: Terminal, db: Db)
  _ = [1].map(n => t) // błąd: t to uprawnienie (Terminal)
  _a = db.transaction(tx => tx) // błąd: tx to uprawnienie (Db)

fn typ(t: Terminal)
  unia(t) // błąd: t to uprawnienie (Terminal)
  alias(a: t) // błąd: t to uprawnienie (Terminal)
  pisz(to_string(t), t) // błąd: t to uprawnienie (Terminal)

fn unia(a: Terminal | String)
  match a
    Terminal b => b.write("")
    String => return

fn alias(a: Alias)
  a.write("")
"#,
    );
}
