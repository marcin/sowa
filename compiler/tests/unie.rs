// Który wariant unii ma wartość: liczby, kwoty, listy, słowniki i typy z warunkiem, we wszystkich trybach.
// Ten sam kod sprawdza zapis do tekstu i JSON-a, gdy typ jest znany przed uruchomieniem.
mod wspolne;
use wspolne::*;

const CODE: &str = r#"fn main(terminal: Terminal)
  // Literał wziąłby typ z miejsca (Float), a wynik funkcji zostaje Int.
  whole = len("a")
  terminal.write(kinds([whole, 1.5, "a", true, NoValue, to_bytes("b"), [1, 2], put(empty_map(), "k", 1)]) + "\n")
  terminal.write(other([whole, 2.5, 2.0]) + "\n")
  terminal.write(small([3, 30, "3"]) + "\n")
  terminal.write(money([1.25, "1.25", [1.25]]) + "\n")
  terminal.write(texts(7, 1.0, "ż\"\n", true) + "\n")

type Kind = Int | Float | String | Bool | NoValue | Bytes | List<Int> | Map<String, Int>
type Other = Float | Int
type Few = Int(α >= 0 && α <= 9)
type Small = Few | String | Int
type Price = Money | String | List<Money>

fn kinds(all: List<Kind>) -> String
  return join(all.map(x => kind(x)), " ")

fn kind(x: Kind) -> String
  match x
    Int n => return "i" + to_string(n)
    Float n => return "f" + to_string(n)
    String s => return "s" + s
    Bool b => return "b" + to_string(b)
    NoValue => return "brak"
    Bytes b => return "x" + to_hex(b)
    List l => return "l" + to_string(len(l))
    Map m => return "m" + to_string(len(keys(m)))

fn other(all: List<Other>) -> String
  return join(all.map(x => one_other(x)), " ")

fn one_other(x: Other) -> String
  match x
    Float n => return "f" + to_json(n)
    Int n => return "i" + to_json(n)

fn small(all: List<Small>) -> String
  return join(all.map(x => one_small(x)), " ")

fn one_small(x: Small) -> String
  match x
    Few n => return "mała" + to_string(n)
    String s => return "s" + s
    Int n => return "duża" + to_string(n)

fn money(all: List<Price>) -> String
  return join(all.map(x => price(x)), " ")

fn price(x: Price) -> String
  match x
    Money m => return "m" + to_string(m)
    String s => return "s" + s
    List l => return "l" + to_json(l)

fn texts(n: Int, f: Float, s: String, b: Bool) -> String
  return join([to_string(n), to_string(f), to_json(s), to_json(n), to_json(f), to_json(b), to_json([s]), to_string(b)], " ")
"#;

#[test]
fn wariant_unii() {
    let dir = files("unie", &[("sowa.toml", "[project]\nname = \"unie\"\n"), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", CODE)]);
    let vm = sowa(&dir, &["run"], b"");
    assert_eq!(vm.code, Some(0), "{}", vm.stderr);
    for exe in build(&dir) {
        same(&exe.display().to_string(), &vm, &run(std::process::Command::new(&exe), b""));
    }
    let want = [
        "i1 f1.5 sa btrue brak x62 l2 m1",
        "f1 f2.5 f2",
        "mała3 duża30 s3",
        "m1.25 s1.25 l[1.25]",
        r#"7 1 "ż\"\n" 7 1 true ["ż\"\n"] true"#,
    ];
    assert_eq!(vm.text().lines().collect::<Vec<_>>(), want);
}
