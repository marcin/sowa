// sowa ask: pytania o wyniki, których nie sprawdza żaden test, i gotowe przykłady do dopisania.
mod wspolne;
use std::path::Path;
use wspolne::*;

const TOML: &str = "[project]\nname = \"pytania\"\n\n[resources]\ndb = { type = \"Db\", url = \"sqlite:main.db\" }\n\n[resources.test]\ndb = { type = \"Db\", url = \"memory\" }\nclock = { type = \"Clock\", now = \"2026-09-27T10:00:00\" }\n";

// Projekt z jednym plikiem specyfikacji i jednym plikiem kodu.
fn small(name: &str, spec: &str, body: &str) -> std::path::PathBuf {
    let main = "fn main(terminal: Terminal, db: Db, clock: Clock)\n  terminal.write(\"\")\n";
    files(
        name,
        &[
            ("sowa.toml", TOML),
            ("src/a.sowa", spec),
            ("src/main.sowa", "fn main(terminal: Terminal, db: Db, clock: Clock)\n"),
            ("impl/a.impl.sowa", body),
            ("impl/main.impl.sowa", main),
        ],
    )
}

fn ask(dir: &Path) -> String {
    let o = sowa(dir, &["ask"], b"");
    assert_eq!(o.code, Some(0), "{}", o.stderr);
    o.text()
}

// Pierwszy proponowany przykład: linie po „dopisz pod fn” aż do „Jeśli nie”.
fn example(text: &str) -> String {
    let (_, rest) = text.split_once("dopisz pod fn").expect(text);
    let (_, rest) = rest.split_once('\n').unwrap();
    let (code, _) = rest.split_once("   Jeśli nie").expect(text);
    code.lines().map(|l| format!("  {}\n", l.strip_prefix("     ").unwrap())).collect()
}

const PAY_SPEC: &str = "// Czy wpłata pokrywa cenę.
fn paid(price: Money, amount: Money) -> Bool
  desc Zamówienie jest opłacone, gdy wpłata pokrywa całą cenę.
  example paid(100, 0) == false
";
const PAY_IMPL: &str = "fn paid(price: Money, amount: Money) -> Bool\n  return amount >= price\n";

// Dopisana odpowiedź usuwa pytanie, a samo polecenie niczego w projekcie nie zmienia.
#[test]
fn odpowiedz_usuwa_pytanie() {
    let dir = small("ask-pay", PAY_SPEC, PAY_IMPL);
    let mut spec = PAY_SPEC.to_string();
    let mut asked = 0;
    loop {
        let t = ask(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("src/a.sowa")).unwrap(), spec);
        if t.contains("nie mam pytań") {
            break;
        }
        assert!(t.contains("1. paid  src/a.sowa:2\n"), "{}", t);
        assert!(t.contains("desc: „Zamówienie jest opłacone, gdy wpłata pokrywa całą cenę.”"), "{}", t);
        assert!(t.contains("po zmianie >= → > w impl/a.impl.sowa:2\n   wynik to false, a testy dalej przechodzą."), "{}", t);
        spec += &example(&t);
        std::fs::write(dir.join("src/a.sowa"), &spec).unwrap();
        asked += 1;
        assert!(asked < 4, "{}", t);
    }
    assert!(asked > 0);
    let left: Vec<_> = std::fs::read_dir(dir.join(".sowa")).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("ask-")).collect();
    assert!(left.is_empty());
    let m = sowa(&dir, &["test", "--mutate"], b"");
    assert!(m.text().contains("mutacje wykryte przez testy: 1 z 1"), "{}", m.text());
}

// Te same pytania za każdym razem.
#[test]
fn pytania_sa_powtarzalne() {
    let dir = small("ask-same", PAY_SPEC, PAY_IMPL);
    assert_eq!(ask(&dir), ask(&dir));
}

// Kwotę z ułamkiem grosza widać tylko tu: w kodzie nie ma zaokrąglenia, które mutacja mogłaby zmienić.
#[test]
fn ulamek_grosza() {
    let spec = "fn half(price: Money) -> Money\n  example half(10) == 5\n";
    let imp = "fn half(price: Money) -> Money\n  return price * 0.5\n";
    let dir = small("ask-cent", spec, imp);
    let t = ask(&dir);
    assert!(t.contains("To kwota z ułamkiem grosza."), "{}", t);
    std::fs::write(dir.join("src/a.sowa"), spec.to_string() + &example(&t)).unwrap();
    let t = ask(&dir);
    assert!(!t.contains("ułamkiem grosza"), "{}", t);
}

// Zmiana w funkcji z impl/ daje pytanie o funkcję ze specyfikacji, która ją wywołuje. Wartość z datą
// tworzy inna funkcja ze specyfikacji.
#[test]
fn wartosc_z_innej_funkcji() {
    let spec = "type Order
  number: Int
  created: Date

type OrderError = EmptyOrder | TooBig

fn new_order(number: Int, clock: Clock) -> Order | OrderError
  example new_order(0, clock) == EmptyOrder
  example (try new_order(1, clock)).number == 1

fn label(order: Order) -> String
";
    let imp = "fn new_order(number: Int, clock: Clock) -> Order | OrderError
  if number <= 0
    return EmptyOrder
  if number > 1000
    return TooBig
  return Order(number: number, created: clock.today())

fn label(order: Order) -> String
  return \"Z/\" + to_string(next(order.number))

fn next(n: Int) -> Int
  return n + 7
";
    let dir = small("ask-date", spec, imp);
    let t = ask(&dir);
    assert!(t.contains(". label  src/a.sowa:"), "{}", t);
    assert!(t.contains("order = try new_order("), "{}", t);
}

// Mutant w pętli bez końca i funkcja z plikową bazą nie blokują polecenia. Plik bazy nie powstaje.
#[test]
fn petla_i_plikowa_baza() {
    let spec = "type Row\n  id: Int\n\nfn sum_to(n: Int) -> Int\n  example sum_to(0) == 0\n\nfn put(n: Int, db: Db) -> Int\n";
    let imp = "fn sum_to(n: Int) -> Int
  var sum = 0
  var i = 0
  while i < n
    i = i + 1
    sum = sum + i
  return sum

fn put(n: Int, db: Db) -> Int
  db.save(\"rows\", key: to_string(n), value: Row(id: n))
  return n + 1
";
    let dir = small("ask-loop", spec, imp);
    std::fs::write(dir.join("sowa.toml"), TOML.replace("\"memory\"", "\"sqlite:dane.db\"")).unwrap();
    let t0 = std::time::Instant::now();
    let t = ask(&dir);
    assert!(t0.elapsed().as_secs() < 60);
    assert!(t.contains("sum_to("), "{}", t);
    assert!(!t.contains(". put "), "{}", t);
    assert!(!dir.join("dane.db").exists());
}

// Gdy testy nie przechodzą, najpierw trzeba poprawić kod.
#[test]
fn najpierw_testy() {
    let spec = PAY_SPEC.replace("== false", "== true");
    let dir = small("ask-fail", &spec, PAY_IMPL);
    let o = sowa(&dir, &["ask"], b"");
    assert_ne!(o.code, Some(0), "{}", o.text());
    assert!(!o.text().contains("Czy obecny wynik"), "{}", o.text());
}
