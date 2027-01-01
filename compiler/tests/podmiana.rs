// replace_at(xs, i, x): lista albo bajty z jednym zmienionym elementem. Interpreter, własny kompilator i rustc
// muszą dać to samo, także gdy lista zmienia typ elementów. Komunikaty check są w bledy.rs, a programy
// z zapisanym wyjściem w natywny/podmiana_*.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"podmiana\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const MAIN: &str = "fn main(terminal: Terminal)\n";

const TYPES: &str = r#"fn floats(xs: List<Float>) -> List<Float>
  return replace_at(xs, 0, 1)

fn mixed(xs: List<Int | String>) -> List<Int | String>
  var a = replace_at(xs, 0, "nowy tekst dłuższy niż piętnaście bajtów")
  a = replace_at(a, 1, 5)
  return a

fn main(terminal: Terminal)
  terminal.write(to_json(floats([1.5, 2.5])) + "\n")
  terminal.write(to_json(mixed([1, "b", 3])) + "\n")
  terminal.write(to_json(mixed([1, 2, 3])) + "\n")
  var a = [1, 2]
  a = replace_at(a, 0, "a")
  terminal.write(to_json(a) + "\n")
  var b = [1, 2]
  b = replace_at(b, 1, 2.5)
  terminal.write(to_json(b) + "\n")
  var c = [[1], [2]]
  c = replace_at(c, 1, [])
  c = replace_at(c, 0, ["x"])
  terminal.write(to_json(c) + "\n")
  var d = []
  for i in [1, 2, 3]
    d = d + [i]
  for i in [0, 1, 2]
    d = replace_at(d, i, at(d, 2 - i) * 10)
  terminal.write(to_json(d) + "\n")
  terminal.write(to_json(replace_at(["a", "b"], 0, "c").map(x => x + "!")) + "\n")
  terminal.write(to_json(replace_at(at([[1, 2]], 0), 0, 3)) + "\n")
"#;

const TYPES_OUT: &str = r#"[1,2.5]
["nowy tekst dłuższy niż piętnaście bajtów",5,3]
["nowy tekst dłuższy niż piętnaście bajtów",5,3]
["a",2]
[1,2.5]
[["x"],[]]
[30,20,300]
["c!","b!"]
[3,2]
"#;

#[test]
fn zmiana_typu_elementow() {
    let dir = files("podmiana-typy", &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", TYPES)]);
    for args in RUNS {
        let o = sowa(&dir, args, b"");
        assert_eq!((o.code, o.text().as_str()), (Some(0), TYPES_OUT), "{args:?}: {}", o.stderr);
    }
    for exe in build(&dir) {
        let o = run(std::process::Command::new(&exe), b"");
        assert_eq!((o.code, o.text().as_str()), (Some(0), TYPES_OUT), "{}: {}", exe.display(), o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Gdyby każda podmiana kopiowała listę, 400 tysięcy podmian w liście tej długości skopiowałoby ponad 1 TB, a tak
// trwa ułamek sekundy. To samo dotyczy listy w polu rekordu zmienianej przez `with` i bajtów.
const IN_PLACE: &str = r#"type Image
  width: Int
  pixels: List<Int>

fn main(terminal: Terminal)
  n = 400000
  var xs = []
  while len(xs) < n
    xs = xs + [len(xs)]
  var image = Image(width: 1, pixels: xs + [0])
  var b = bytes(xs.map(x => x % 256))
  var i = 0
  while i < n
    xs = replace_at(xs, i, n - i)
    image = image with pixels: replace_at(image.pixels, i, i + 1)
    b = replace_at(b, i, 7)
    i = i + 1
  terminal.write(to_string(at(xs, 0) + at(xs, n - 1)) + " " + to_string(at(image.pixels, n - 1)) + " " + to_string(at(b, n - 1)) + "\n")
"#;

#[test]
fn bez_kopiowania_calej_listy() {
    let dir = files("podmiana-w-miejscu", &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", IN_PLACE)]);
    let check = |what: &str, go: &dyn Fn() -> Out| {
        let start = std::time::Instant::now();
        let o = go();
        assert_eq!((o.code, o.text().as_str()), (Some(0), "400001 400000 7\n"), "{what}: {}", o.stderr);
        assert!(start.elapsed().as_secs() < 10, "{what}: podmiana kopiuje listę, trwało {:?}", start.elapsed());
    };
    for args in RUNS {
        check(&args.join(" "), &|| sowa(&dir, args, b""));
    }
    for exe in build(&dir) {
        check(&exe.display().to_string(), &|| run(std::process::Command::new(&exe), b""));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Dowód zna długość i elementy listy po podmianie. Indeks spoza listy przerywa program, więc twierdzenie bez
// warunku na indeks jest fałszywe.
#[test]
fn dowody() {
    let src = "type Percent = Int(value >= 0 && value <= 100)

fn first_set(xs: List<Percent>(len(value) > 0), x: Percent) -> List<Percent>
  desc Podmienia pierwszy element.
  proof len(first_set(xs, x)) == len(xs)
  proof sum(first_set(xs, x)) >= 0
  proof first_set([1, 2], 5) == [5, 2]

fn first_byte(b: Bytes(len(value) > 0), x: Int(value >= 0 && value <= 255)) -> Bytes
  desc Podmienia pierwszy bajt.
  proof len(first_byte(b, x)) == len(b)

fn changed(xs: List<Int>, i: Int, b: Bytes) -> List<Int>
  desc Same fałszywe twierdzenia.
  proof len(changed(xs, i, b)) == len(xs)
  proof len(xs) == 0 || len(replace_at(b, 0, 5)) == len(b)
  proof len(b) == 0 || len(replace_at(b, 0, i)) == len(b)
  proof len(xs) == 0 || sum(replace_at(xs, 0, i)) == sum(xs)
  proof len(xs) == 0 || replace_at(xs, 0, 1) == xs
";
    let imp = "fn first_set(xs: List<Percent>(len(value) > 0), x: Percent) -> List<Percent>
  return replace_at(xs, 0, x)

fn first_byte(b: Bytes(len(value) > 0), x: Int(value >= 0 && value <= 255)) -> Bytes
  return replace_at(b, 0, x)

fn changed(xs: List<Int>, i: Int, b: Bytes) -> List<Int>
  return replace_at(xs, i, len(b))
";
    let dir = files("podmiana-dowody", &[("sowa.toml", "[project]\nname = \"app\"\n"), ("src/app.sowa", src), ("impl/app.impl.sowa", imp)]);
    let out = sowa(&dir, &["check"], b"");
    let got: Vec<&str> = out.stderr.lines().filter_map(|l| l.strip_prefix("błąd: ")).collect();
    let want: Vec<String> = (15..20).map(|n| format!("src/app.sowa:{n}: proof nie zachodzi")).collect();
    assert_eq!((out.code, got), (Some(1), want.iter().map(String::as_str).collect()), "{}", out.stderr);
    assert!(out.stderr.contains("błąd programu: replace_at: indeks"), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}
