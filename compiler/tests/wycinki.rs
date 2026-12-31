// W pętli `while` program z rustc czyta i podmienia listy przez wycinek, trzyma referencje do pól i sprawdza
// zakres Float dopiero na końcu działania. Wynik i błąd muszą zostać takie same jak w interpreterze.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"wycinki\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const MAIN: &str = "fn main(terminal: Terminal)\n";

// Każdy program na wszystkich drogach: ten sam kod wyjścia i to samo wyjście, a przy błędzie ta sama treść.
fn all(name: &str, code: &str, want: (i32, &str, &str)) {
    let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", MAIN), ("impl/main.impl.sowa", code)]);
    let check = |what: &str, o: Out| {
        assert_eq!((o.code, o.text().as_str()), (Some(want.0), want.1), "{name}, {what}: {}", o.stderr);
        assert!(o.stderr.contains(want.2), "{name}, {what}: {}", o.stderr);
    };
    for args in RUNS {
        check(&args.join(" "), sowa(&dir, args, b""));
    }
    for exe in build(&dir) {
        check(&exe.display().to_string(), run(std::process::Command::new(&exe), b""));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

const LOOPS: &str = r#"type Shape
  name: String
  sizes: List<Int>

type Drawing
  shape: Shape
  scale: Int

// Lista, którą trzyma ktoś jeszcze, zostaje bez zmian.
fn doubled(xs: List<Int>) -> List<Int>
  var out = xs
  var i = 0
  while i < len(out)
    out = replace_at(out, i, at(out, i) * 2)
    i = i + 1
  return out

fn smoothed(xs: List<Float>) -> List<Float>
  var out = xs
  var round = 0
  while round < 2
    var i = 1
    while i + 1 < len(xs)
      out = replace_at(out, i, (at(out, i - 1) + at(out, i + 1)) / 2.0)
      i = i + 1
    round = round + 1
  return out

fn inverted(b: Bytes) -> Bytes
  var out = b
  var i = 0
  while i < 3
    out = replace_at(out, i, 255 - at(out, i))
    i = i + 1
  return out

// Pętla kończy się w środku, a podmiana jest tylko w jednej gałęzi.
fn first_free(xs: List<Int>) -> List<Int>
  var out = xs
  var i = 0
  while i < len(xs)
    if at(out, i) == 0
      out = replace_at(out, i, 9)
      return out
    i = i + 1
  return out

fn total(drawing: Drawing) -> Int
  sizes = drawing.shape.sizes
  name = drawing.shape.name
  var sum = len(name)
  var i = 0
  while i < len(sizes)
    sum = sum + at(sizes, i) * drawing.scale
    i = i + 1
  return sum

fn main(terminal: Terminal)
  xs = [1, 2, 3]
  terminal.write(to_json(doubled(xs)) + to_json(xs) + to_json(doubled([])) + "\n")
  fs = [0.0, 8.0, 0.0, 8.0]
  terminal.write(to_json(smoothed(fs)) + to_json(fs) + "\n")
  b = bytes([0, 1, 255, 7])
  terminal.write(to_json([0, 1, 2, 3].map(i => at(inverted(b), i))) + to_json([0, 1, 2, 3].map(i => at(b, i))) + "\n")
  terminal.write(to_json(first_free([1, 0, 0])) + to_json(first_free([1, 2])) + "\n")
  drawing = Drawing(shape: Shape(name: "koło", sizes: [1, 2, 3]), scale: 10)
  terminal.write(to_string(total(drawing)) + " " + drawing.shape.name + "\n")
"#;

#[test]
fn petle_daja_to_samo() {
    all("wycinki-petle", LOOPS, (0, "[2,4,6][1,2,3][]\n[0,2,5,8][0,8,0,8]\n[255,254,0,7][0,1,255,7]\n[1,9,0][1,2]\n64 koło\n", ""));
}

// Program, który wypisuje wynik pętli, o ile pętla nie przerwie go błędem.
fn looped(setup: &str, step: &str) -> String {
    format!("fn main(terminal: Terminal)\n{setup}  var i = 0\n  while i < 9\n{step}    i = i + 1\n  terminal.write(\"koniec\\n\")\n")
}

#[test]
fn bledy_w_petli_sa_te_same() {
    let xs = "  var xs = [1, 2, 3]\n  var sum = 0\n";
    let big = "  var xs = [1, 2, 3]\n  var sum = 9007199254740991\n";
    let b = "  var b = bytes([1, 2, 3])\n  var sum = 0\n";
    let f = &format!("  big = 15{}.0\n  var y = 0.0\n", "0".repeat(307));
    let cases: &[(&str, &str, &str, &str)] = &[
        ("odczyt", xs, "    sum = sum + at(xs, i)\n", "at: indeks 3 poza listą o długości 3"),
        ("suma", xs, "    sum = sum + at(xs, i + 1)\n", "at: indeks 3 poza listą o długości 3"),
        ("ujemny", xs, "    sum = sum + at(xs, i - 1)\n", "at: indeks -1 poza listą o długości 3"),
        ("zakres", big, "    sum = at(xs, sum + 1)\n", "poza zakresem"),
        ("podmiana", xs, "    xs = replace_at(xs, i, at(xs, 0) + 1)\n", "replace_at: indeks 3 poza listą o długości 3"),
        ("bajt", b, "    sum = sum + at(b, i + 1)\n", "indeks 3 poza"),
        ("bajty", b, "    b = replace_at(b, i, 5)\n", "replace_at: indeks 3 poza bajtami o długości 3"),
        ("za-duzy-bajt", b, "    b = replace_at(b, i, i + 255)\n", "256"),
        // Środek działania wychodzi poza zakres, a dalsze kroki dałyby 0 albo liczbę w zakresie.
        ("float", f, "    y = (big + big) - big\n", "poza zakresem"),
        ("float-razy", f, "    y = (big * 10.0) * 0.0\n", "poza zakresem"),
        ("float-roznica", f, "    y = (big + big) - (big + big)\n", "poza zakresem"),
        ("float-dziel", f, "    y = 1.0 / (big + big)\n", "poza zakresem"),
        ("float-zero", f, "    y = (big + big) - 1.0 / y\n", "poza zakresem"),
    ];
    // Każdy program ma własny katalog, więc budują się naraz po cztery.
    for part in cases.chunks(4) {
        std::thread::scope(|s| {
            for (name, setup, step, err) in part {
                s.spawn(move || all(&format!("wycinki-{name}"), &looped(setup, step), (1, "", err)));
            }
        });
    }
}
