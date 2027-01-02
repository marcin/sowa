// Pętle podzielone między wątki i pętle połączone (codegen_rs/par.rs, fuse.rs): program zbudowany przez
// rustc ma dać to samo co `sowa run`, przy każdej liczbie wątków. SOWA_THREADS=test dzieli każdą pętlę na
// bardzo małe kawałki, więc działa tu każda ścieżka, także ta dla kawałka, który źle zgadł stan.
mod wspolne;
use std::path::Path;
use std::process::Command;
use wspolne::{Out, bare, files, project, run, sowa};

const THREADS: [&str; 5] = ["1", "2", "7", "20", "test"];

fn built(dir: &Path, threads: &str) -> Out {
    let mut c = Command::new(dir.join(".sowa/app_rs"));
    c.env("SOWA_THREADS", threads).current_dir(dir);
    run(c, b"")
}

// Wynik jak w `sowa run` przy każdej liczbie wątków. Oddaje kod wygenerowanych funkcji.
fn same(dir: &Path) -> String {
    let plain = sowa(dir, &["run"], b"");
    let b = sowa(dir, &["build"], b"");
    assert_eq!(b.code, Some(0), "{}", b.stderr);
    for n in THREADS {
        let out = built(dir, n);
        assert_eq!(out.text(), plain.text(), "SOWA_THREADS={n}");
        assert_eq!(out.stderr, bare(&plain.stderr), "SOWA_THREADS={n}");
        assert_eq!(out.code, plain.code, "SOWA_THREADS={n}");
    }
    let mut code = String::new();
    for e in std::fs::read_dir(dir.join(".sowa/app_rs.d")).unwrap() {
        let p = e.unwrap().path();
        if p.file_name().unwrap().to_string_lossy().starts_with("f_") {
            code += &std::fs::read_to_string(p).unwrap();
        }
    }
    code
}

fn one(name: &str, code: &str) -> String {
    let toml = format!("[project]\nname = \"{name}\"\n");
    let dir = files(name, &[("sowa.toml", &toml), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", code)]);
    same(&dir)
}

#[test]
fn te_same_wyniki_przy_kazdej_liczbie_watkow() {
    let code = same(&project("natywny/petle_rownolegle", "petle"));
    // Bez tego test mógłby przechodzić, choć żadna pętla nie jest podzielona.
    for part in ["par::each(", "par::each_after(", "par::each_link(", "par::Memo", "par::Tail(", "seek(", "holes_(", "starts_(", "__fused("] {
        assert!(code.contains(part), "w kodzie programu brakuje {part}");
    }
}

// Błąd ma być ten z najwcześniejszego obrotu, choć inne wątki trafiają na swoje wcześniej.
const FAILING: &str = r#"
fn part(line: String, at_most: Int) -> Int
  var sum = 0
  for word in split(line, " ")
    sum = sum + 100 / (at_most - len(word))
  return sum

fn all(lines: List<String>) -> String
  var out = []
  for line in lines
    out = out + [part(line, 7)]
  return join(out.map(n => to_string(n)), ",")

fn lines(count: Int, bad: Int) -> List<String>
  var out = []
  var i = 0
  while i < count
    if i >= bad
      out = out + ["a siedem7 " + to_string(i)]
    else
      out = out + ["ab cd " + to_string(i)]
    i = i + 1
  return out

fn main(terminal: Terminal)
  terminal.write(all(lines(900, 900)) + "\n")
  terminal.write(all(lines(900, BAD)) + "\n")
"#;

#[test]
fn blad_w_srodku_petli() {
    for bad in ["0", "1", "450", "899"] {
        let code = one(&format!("petle_blad_{bad}"), &FAILING.replace("BAD", bad));
        assert!(code.contains("par::each("));
    }
}

// Pętla połączona liczy na przemian to, co dwie osobne liczyłyby po kolei. Gdy obie kończą się błędem,
// program ma pokazać ten z pierwszej.
const JOINED: &str = r#"
fn sizes(text: String, wrong: Int) -> List<Int>
  var out = []
  for line in split(text, "\n")
    out = out + [1000 / (len(line) - wrong)]
  return out

fn total(text: String, wrong: Int, other: Int) -> Int
  var sum = 0
  for size in sizes(text, wrong)
    sum = sum + 7 % (size - other)
  return sum

fn main(terminal: Terminal)
  text = "a\nbb\nccc\ndddd\neeeee"
  terminal.write(to_string(total(text, 9, 1)) + "\n")
  terminal.write(to_string(total(text, WRONG, OTHER)) + "\n")
"#;

#[test]
fn blad_w_petli_polaczonej() {
    // Błąd tylko w pierwszej, tylko w drugiej i w obu, z drugą wcześniej.
    for (wrong, other) in [("4", "1"), ("9", "-200"), ("5", "-250")] {
        let code = one(&format!("petle_razem_{wrong}"), &JOINED.replace("WRONG", wrong).replace("OTHER", other));
        assert!(code.contains("__fused("));
    }
}

// Rekurencja głębsza niż stos wątku: kawałek ma się wycofać, a pętla policzyć się w wątku głównym.
const DEEP: &str = r#"
fn deep(n: Int) -> Int
  if n == 0
    return 0
  return 1 + deep(n - 1)

fn all(count: Int, top: Int) -> Int
  var out = []
  var i = 0
  while i < count
    out = out + [deep((i * 7919) % top)]
    i = i + 1
  return len(out) + at(out, count - 1)

fn main(terminal: Terminal)
  terminal.write(to_string(all(64, 60000)) + "\n")
"#;

#[test]
fn gleboka_rekurencja_w_petli() {
    let code = one("petle_gleboko", DEEP);
    assert!(code.contains("par::each("));
}

// W wątku krótka pętla z licznikiem pyta o przerwanie raz na 64 obroty, a każda inna w każdym. `spin` na
// początku kawałka dostaje z przypuszczenia pętlę na lata, więc bez pytania program by się nie skończył.
const ASKS: &str = r#"
fn spin(turns: Int) -> Int
  var x = 1
  var n = 0
  while n < turns
    x = (x * 31 + 7) % 1000003
    n = n + 1
  return x

fn down(from: Int) -> Int
  var x = 1
  var n = from
  while n > 0
    x = (x * 31 + n) % 1000003
    n = n - 3
  return x

fn wide(turns: Int) -> Int
  var x = 1
  var n = 0
  while n < turns
    x = (x * 31 + n) % 1000003
    n = n + 64
  return x

// Licznik maleje, a pętla czeka na większy, więc kończy ją dopiero `return`.
fn sinking(from: Int) -> Int
  var x = 1
  var n = from
  while n < 1000
    x = (x * 31 + 7) % 1000003
    n = n - 1
    if n < 0 - 100
      return x
  return x

// Pętla zmienia listę, więc warunek liczy się na końcu obrotu.
fn marked(places: List<Int>, from: Int) -> Bytes
  var out = bytes(places)
  var n = from
  while n < len(places)
    out = replace_at(out, at(places, n), (at(out, at(places, n)) + n) % 256)
    n = n + 1
  return out

fn halves(from: Int) -> Int
  var n = from
  var x = 0
  while n > 1
    n = n / 2
    x = x + n % 2
  return x

fn calling(turns: Int) -> Int
  var x = 1
  var n = 0
  while n < turns
    x = x + halves(n)
    n = n + 1
  return x

// Po kolei `start` nigdy nie trafia na place >= 5.
fn turns(mode: String, place: Int) -> Int
  if mode == "start" && place >= 5
    return 4000000000000000
  return 200

fn all(count: Int, places: List<Int>) -> List<Int>
  var out = []
  var mode = "start"
  var i = 0
  while i < count
    place = i % 50
    short = sinking(i % 90) + at(marked(places, i), i % 200)
    result = spin(turns(mode, place)) + down(i % 150) + wide(i * 64) + halves(i) + calling(i % 70) + short
    out = out + [result]
    if place == 4 && result > 0
      mode = "middle"
    if place == 49 && result > 0
      mode = "start"
    i = i + 1
  return out

fn main(terminal: Terminal)
  var places = []
  var i = 0
  while i < 500
    places = places + [i * 7 % 200]
    i = i + 1
  terminal.write(to_json(all(300, places)) + "\n")
"#;

#[test]
fn krotka_petla_rzadziej_pyta_o_przerwanie() {
    let code = one("petle_pytania", ASKS);
    assert!(code.contains("par::each"), "{code}");
    for (part, count) in [
        ("if v_n & 63 < 1 { par::check_turns(64)?; }", 3),
        ("if v_n & 63 < 3 { par::check_turns(21)?; }", 1),
        ("par::check()?;", 3),
        // Obroty do następnego pytania w osobnej pętli: w `spin` i w `marked`, a w `sinking` nie, bo licznik maleje.
        ("let leg = (v_n | 63).saturating_add(1).min(", 2),
        ("while v_n < leg {", 1),
        ("if !(v_n < leg) { break; } }", 1),
    ] {
        assert_eq!(code.matches(part).count(), count, "{part}\n{code}");
    }
}

// `contains` na liście nie przeszkadza w podziale pętli na wątki.
const MEMBERS: &str = r#"
type Spot
  x: Int
  name: String

fn group(i: Int) -> String
  return to_string(i % 97)

fn taken(count: Int, skip: List<Int>, names: List<String>, spots: List<Spot>) -> List<Int>
  var out = []
  var i = 0
  while i < count
    name = group(i)
    if not contains(skip, i % 211) && (contains(names, name) || contains(spots, Spot(x: i % 13, name: name)))
      out = out + [i]
    i = i + 1
  return out

fn main(terminal: Terminal)
  spots = [Spot(x: 3, name: "5"), Spot(x: 12, name: "96")]
  terminal.write(to_json(taken(40000, [1, 5, 210], ["7", "90"], spots)) + "\n")
"#;

#[test]
fn contains_na_liscie_w_watkach() {
    let code = one("petle_contains", MEMBERS);
    assert!(code.contains("par::each"), "{code}");
}

// Plik większy niż próg czytania w kawałkach: znak na granicy kawałka i zły bajt w różnych miejscach.
const READING: &str = r#"
fn main(terminal: Terminal, files: Files)
  text = files.read("dane.txt")
  match text
    String s => terminal.write(to_string(len(s)) + " " + to_string(len(split(s, "ż"))) + "\n")
    _ => terminal.write("zły plik\n")
"#;

#[test]
fn duzy_plik_na_granicach_kawalkow() {
    let toml = "[project]\nname = \"petle_plik\"\n\n[resources]\nfiles = { type = \"Files\", dir = \".\" }\n";
    let dir = files("petle_plik", &[("sowa.toml", toml), ("src/main.sowa", "fn main(terminal: Terminal, files: Files)\n"), ("impl/main.impl.sowa", READING)]);
    let file = dir.join("dane.txt");
    std::fs::write(&file, "x").unwrap();
    let b = sowa(&dir, &["build"], b"");
    assert_eq!(b.code, Some(0), "{}", b.stderr);
    // Każde przesunięcie stawia granicę kawałka w innym miejscu znaku.
    for shift in 0..4 {
        let good = "a".repeat(shift) + &"żół€𝄞".repeat(900_000);
        std::fs::write(&file, &good).unwrap();
        let want = format!("{} {}\n", good.chars().count(), 900_001);
        for n in THREADS {
            assert_eq!(built(&dir, n).text(), want, "przesunięcie {shift}, SOWA_THREADS={n}");
        }
        for at in [0, good.len() / 3, good.len() - 1] {
            let mut bad = good.clone().into_bytes();
            bad[at] = 0xff;
            std::fs::write(&file, &bad).unwrap();
            for n in ["1", "20"] {
                assert_eq!(built(&dir, n).text(), "zły plik\n", "bajt {at}, SOWA_THREADS={n}");
            }
        }
    }
}

// Pętla z krokami sprawdzonymi raz przed pętlą (codegen_rs/steps.rs) daje te same wyniki i ten sam błąd
// w tym samym obrocie co pętla ze sprawdzaniem w każdym kroku.
const STEPS: &str = r#"
fn marked(before: List<Int>, start: Int, step: Int, end: Int) -> List<Int>
  var out = before
  var v = start
  var i = 0
  while i < end
    out = replace_at(out, i, v)
    v = v + step
    i = i + 2
  return out

fn masked(texels: Bytes, before: List<Int>, start: Int, step: Int) -> List<Int>
  var out = before
  var v = start
  var i = 0
  while i < len(before) && i < 6
    out = replace_at(out, i, at(texels, 1 + bit_and(shift_right(v, 1), 2) + bit_and(v, 1)))
    v = v + step
    i = i + 1
  return out

fn capped(before: List<Int>, start: Int, step: Int, end: Int) -> List<Int>
  var out = before
  var v = start
  var i = 0
  while i < end
    out = replace_at(out, i, v)
    v = v + step
    if v > 5
      v = v - 5
    i = i + 1
  return out

fn counted(from: Int, end: Int) -> Int
  var i = from
  var turns = 0
  while i < end && turns < 10
    i = i + 1
    turns = turns + 1
  return i

fn main(terminal: Terminal)
  zeros = [0, 0, 0, 0, 0, 0, 0]
  big = 9007199254740000
  terminal.write(to_string(marked(zeros, 5, -3, 7)) + "\n")
  terminal.write(to_string(marked(zeros, 5, 3, -7)) + "\n")
  terminal.write(to_string(marked(zeros, big, 300, 6)) + "\n")
  terminal.write(to_string(marked(zeros, -big, -300, 6)) + "\n")
  terminal.write(to_string(masked(bytes([9, 8, 7, 6, 5]), zeros, 3, 3)) + "\n")
  terminal.write(to_string(masked(bytes([9, 8, 7, 6, 5]), [], -3, 3)) + "\n")
  terminal.write(to_string(capped(zeros, 1, 4, 7)) + "\n")
  terminal.write(to_string(counted(9007199254740989, 9007199254740991)) + "\n")
LAST
"#;

#[test]
fn kroki_sprawdzone_raz_przed_petla() {
    let last = [
        "",
        "marked(zeros, big, 300, 7)",       // za duża suma w ostatnim obrocie
        "marked(zeros, -big, -400, 7)",     // to samo w dół
        "marked(zeros, 0, 1, 9)",           // zły numer, zanim skończy się pętla
        "masked(bytes([1, 2, 3, 4, 5]), zeros, -3, 3)", // ujemna liczba w shift_right
        "masked(bytes([1, 2, 3, 4, 5]), zeros, 3, -2)", // ujemna dopiero w trzecim obrocie
        "masked(bytes([1, 2]), zeros, 3, 1)", // numer spoza bajtów, suma trzech liczb
        "capped(zeros, big, big, 7)",
    ];
    std::thread::scope(|s| {
        for (i, call) in last.iter().enumerate() {
            s.spawn(move || {
                let line = if call.is_empty() { String::new() } else { format!("  terminal.write(to_string({call}) + \"\\n\")") };
                let code = one(&format!("kroki{i}"), &STEPS.replace("LAST", &line));
                for part in ["steps_ok(", "step_on(", "not_neg(", "byte_add3("] {
                    assert!(code.contains(part), "w kodzie programu brakuje {part}");
                }
            });
        }
    });
}

// Kawałek listy przepisany albo wypełniony przed pętlą jednym ruchem.
const RUNS: &str = r#"
fn copied(before: Bytes, start: Int, end: Int, source: Bytes, from: Int) -> Bytes
  var out = before
  var i = start
  var j = from
  while i < end
    out = replace_at(out, i, at(source, j))
    i = i + 1
    j = j + 1
  return out

// Kroki w odwrotnej kolejności i liczniki potrzebne po pętli.
fn moved(before: List<Int>, start: Int, end: Int, source: List<Int>, from: Int) -> List<Int>
  var out = before
  var i = start
  var j = from
  while i < end
    out = replace_at(out, i, at(source, j))
    j = j + 1
    i = i + 1
  return out + [i, j]

fn same_place(before: List<Int>, start: Int, source: List<Int>) -> List<Int>
  var out = before
  var i = start
  while i < len(out)
    out = replace_at(out, i, at(source, i))
    i = i + 1
  return out + [i]

fn painted(before: Bytes, start: Int, end: Int, value: Int) -> Bytes
  var out = before
  var i = start
  while i < end
    out = replace_at(out, i, value)
    i = i + 1
  return out

// Pętla w pętli: lista jest już wycinkiem pętli zewnętrznej.
fn squares(before: List<Int>, width: Int) -> List<Int>
  var out = before
  var y = 0
  while y < 3 && at(out, 1) < 100
    out = replace_at(out, 0, y)
    var x = y * width + 1
    end = y * width + width
    while x < end
      out = replace_at(out, x, y)
      x = x + 1
    y = y + 1
  return out

fn text(b: Bytes) -> String
  var out = ""
  var i = 0
  while i < len(b)
    out = out + to_string(at(b, i)) + " "
    i = i + 1
  return out + "\n"

fn main(terminal: Terminal)
  zeros = bytes([0, 0, 0, 0, 0, 0])
  numbers = [1, 2, 3, 4, 5, 6]
  letters = bytes([9, 8, 7, 6, 5])
  terminal.write(text(copied(zeros, 1, 5, letters, 0)))
  terminal.write(text(copied(letters, 0, 4, letters, 1)))
  terminal.write(text(copied(zeros, 5, 5, letters, 99)))
  terminal.write(text(copied(zeros, 7, 2, letters, -4)))
  terminal.write(to_string(moved(numbers, 2, 6, numbers, 0)) + "\n")
  terminal.write(to_string(moved(numbers, 9, 6, numbers, 7)) + "\n")
  terminal.write(to_string(same_place([0, 0, 0], 1, numbers)) + "\n")
  terminal.write(text(painted(zeros, 2, 6, 255)))
  terminal.write(text(painted(zeros, 6, 2, 256)))
  terminal.write(to_string(squares(numbers + numbers, 4)) + "\n")
  terminal.write(to_string(numbers) + text(zeros) + text(letters + letters))
LAST
"#;

#[test]
fn kawalek_listy_jednym_kopiowaniem() {
    let last = [
        "",
        "len(copied(zeros, 1, 7, letters, 0))",  // za daleko w obu, najpierw kończy się źródło
        "len(copied(zeros, 3, 7, letters, 0))",  // za daleko w liście
        "len(copied(zeros, 0, 3, letters, 3))",  // za daleko w źródle
        "len(copied(zeros, -1, 3, letters, 0))", // ujemny numer w liście
        "len(copied(zeros, 0, 3, letters, -1))", // ujemny numer w źródle
        "len(copied(zeros, 0, 9007199254740991, letters, 0))",
        "len(copied(zeros, 0, 3, letters, 9007199254740991))",
        "len(copied(zeros, -9007199254740991, 9007199254740991, letters, 0))",
        "moved(numbers, 4, 7, numbers, 0)",
        "same_place([0, 0, 0, 0], 1, [1, 2])",
        "len(painted(zeros, 2, 4, 256))",
        "len(painted(zeros, 2, 4, -1))",
        "len(painted(zeros, 2, 7, 1))",
        "len(painted(zeros, 6, 7, 256))", // zły numer i zła liczba naraz
        "squares(numbers, 4)",
    ];
    std::thread::scope(|s| {
        for (i, call) in last.iter().enumerate() {
            s.spawn(move || {
                let line = if call.is_empty() { String::new() } else { format!("  terminal.write(to_string({call}) + \"\\n\")") };
                let code = one(&format!("kawalek{i}"), &RUNS.replace("LAST", &line));
                for part in ["run_copy(", "run_fill(", "run_fill_bytes("] {
                    assert!(code.contains(part), "w kodzie programu brakuje {part}");
                }
            });
        }
    });
}

// Lista z kolejnych kawałków dużego tekstu pamięta tylko ich pozycje (near i spush_part w runtime.rs). Gdy kawałki
// nie leżą obok siebie albo są zmienione, zostaje zwykłą listą. Tekst ma ponad 64 KB, bo od tylu to działa.
const PIECES: &str = r#"
// Pętlę bez wywołania funkcji kompilator zostawia na jednym wątku.
fn size(line: String) -> Int
  return len(line)

fn kept(lines: List<String>, least: Int, before: List<String>) -> List<String>
  var out = before
  for line in lines
    if size(line) >= least
      out = out + [line]
  return out

fn changed(lines: List<String>, which: String) -> List<String>
  var out = []
  for line in lines
    if size(line) == size(which) && line == which
      out = out + ["[" + line + "]"]
    else
      out = out + [line]
  return out

fn doubled(lines: List<String>) -> List<String>
  var out = []
  for line in lines
    out = out + [line]
    if size(line) == 3
      out = out + [line]
  return out

fn two(lines: List<String>) -> String
  var short = []
  var long = []
  for line in lines
    if size(line) < 5
      short = short + [line]
    else
      long = long + [line]
  return join(short, "\n") + "|" + join(long, "\n")

fn numbered(count: Int, gap: String) -> String
  var out = ""
  var i = 0
  while i < count
    out = out + to_string(i * i) + gap
    if i % 5 == 0
      out = out + gap + "żółw i 🦉" + gap
    if i % 11 == 0
      out = out + "dłuższa linia, która nie mieści się w środku " + to_string(i) + gap
    i = i + 1
  return out

fn show(terminal: Terminal, name: String, xs: List<String>)
  more = xs + ["koniec", ""]
  terminal.write(name + " " + to_string(len(xs)) + " " + to_string(xs == more) + "\n")
  terminal.write(join(xs, "\n") + "\n" + join(xs, ";") + "\n" + join(more, "") + "\n")

fn main(terminal: Terminal)
  for gap in ["\n", ";", "\t\t", "ż"]
    text = numbered(6000, gap)
    lines = split(text, gap)
    show(terminal, "wszystkie", kept(lines, 0, []))
    show(terminal, "bez pustych", kept(lines, 1, []))
    show(terminal, "długie", kept(lines, 20, []))
    show(terminal, "żadna", kept(lines, 1000, []))
    show(terminal, "po innych", kept(lines, 0, ["a", "b"]))
    show(terminal, "zmienione", changed(lines, "25"))
    show(terminal, "zmieniona pierwsza", changed(lines, "0"))
    show(terminal, "podwójne", doubled(lines))
    show(terminal, "od środka", kept(split(drop_prefix(text, "0" + gap + gap), gap), 0, []))
    show(terminal, "drugi raz", kept(kept(lines, 0, []), 2, []))
    terminal.write(two(lines) + "\n")
"#;

#[test]
fn lista_kawalkow_duzego_tekstu() {
    let code = one("kawalki", PIECES);
    for part in ["= near(", "= kept("] {
        assert!(code.contains(part), "w kodzie programu brakuje {part}");
    }
}

// W tekście ponad 2 MB jednego znaku szukają wątki, każdy w swojej części po 256 KB.
const SEARCH: &str = r#"
fn letters(count: Int) -> String
  if count == 0
    return ""
  half = letters(count / 2)
  if count % 2 == 1
    return half + half + "a"
  return half + half

fn found(text: String, mark: String) -> String
  if contains(text, mark)
    return "jest"
  return "brak"

fn main(terminal: Terminal)
  var a = "abcdefgh"
  while len(a) < 2200000
    a = a + a
  terminal.write(found(a, "x") + found(a, "h") + to_string(contains(a, "x")) + to_string(contains(a, "a")) + "\n")
  for at in [0, 262143, 262144, 262145, 524287, 524288, 2097151, 2097152, len(a)]
    text = letters(at) + "x" + letters(len(a) - at)
    terminal.write(found(text, "x") + found(text, "y") + to_string(contains(text, "x")) + to_string(contains(text, "y")) + "\n")
"#;

#[test]
fn jeden_znak_w_duzym_tekscie() {
    one("szukanie", SEARCH);
}

// Bytes doklejane wprost i przez funkcję, która do nich tylko dopisuje, też powstają w wątkach.
const BYTES: &str = r#"
fn with_number(out: Bytes, n: Int) -> Bytes
  if n % 3 == 0
    return out
  return out + to_bytes(to_string(n)) + to_bytes(",")

fn numbers(count: Int) -> Bytes
  var out = bytes([])
  var i = 0
  while i < count
    out = with_number(out, i * 7919)
    out = out + bytes([bit_and(i, 63) + 32])
    i = i + 1
  return out

fn sizes(all: Bytes, count: Int) -> List<String>
  var out = []
  var i = 0
  while i < count
    out = out + [part(all, i)]
    i = i + 1
  return out

fn part(all: Bytes, from: Int) -> String
  return to_json(to_text(slice(all, from, from + 5)) as String or "?")

fn main(terminal: Terminal)
  all = numbers(3000)
  terminal.write((to_text(all) as String or "?") + "\n")
  terminal.write(join(sizes(all, 3000), "") + "\n")
"#;

#[test]
fn bajty_w_petli() {
    let code = one("petle_bajty", BYTES);
    assert_eq!(code.matches("par::each(").count(), 2, "{code}");
}

// Skrót liczony runda po rundzie nigdy nie trafi na wcześniejszy stan, więc dzielenie tylko by go spowolniło.
const CHAIN: &str = r#"
type State
  a: Int
  b: Int

fn mixed(s: State, n: Int) -> State
  var t = s
  for k in [1, 2, 3, 4, 5, 6, 7, 8]
    t = State(a: bit_and(t.b * 31 + k, 65535), b: bit_xor(t.a, n))
  return t

fn rounds(count: Int) -> State
  var s = State(a: 1, b: 2)
  var i = 0
  while i < count
    s = mixed(s, i)
    i = i + 1
  return s

fn main(terminal: Terminal)
  terminal.write(to_json(rounds(5000)) + "\n")
"#;

#[test]
fn lancuch_liczb_zostaje_w_jednym_watku() {
    let code = one("petle_lancuch", CHAIN);
    assert!(!code.contains("par::each"), "{code}");
}

// Pętle z dużą listą w stanie. Kawałek, który ją zmienia, musi mieć własną kopię, więc przy podziale pamięć
// rosła kiedyś razem z liczbą kawałków: 114 GB zamiast 6 GB przy budowaniu indeksu wyszukiwania.
const BIG: &str = r#"
fn main(terminal: Terminal)
  terminal.write(to_string(check(marked(SIZE))) + "\n")
  terminal.write(to_string(check(placed(SIZE))) + "\n")
  terminal.write(to_string(check(counted(SIZE))) + "\n")
  terminal.write(to_string(check(seeded(SIZE, 0))) + "\n")
  terminal.write(to_string(check(seeded(SIZE, LIMIT))) + "\n")

fn check(xs: List<Int>) -> Int
  var out = len(xs)
  for x in xs
    out = (out * 31 + x) % 1000003
  return out

fn zeros(size: Int) -> List<Int>
  var out = []
  var i = 0
  while i < size
    out = out + [0]
    i = i + 1
  return out

fn mix(seed: Int, turns: Int) -> Int
  var x = seed
  var n = 0
  while n < turns
    x = (x * 31 + 7) % 1000003
    n = n + 1
  return x

// Numer i przechodzi z obrotu do obrotu i nigdzie nie wraca do zera.
fn marked(size: Int) -> List<Int>
  var slots = zeros(size)
  var ends = []
  for n in zeros(size / 100)
    ends = ends + [(len(ends) + 1) * 100 + n]
  var i = 0
  for end in ends
    while i < end
      if at(slots, i * 7919 % size) == 0
        slots = replace_at(slots, i * 7919 % size, i)
      i = i + 1
  return slots

// Każdy obrót zmienia element listy, której nie czyta.
fn placed(size: Int) -> List<Int>
  var slots = zeros(size)
  var i = 0
  while i < size
    slots = replace_at(slots, i * 7919 % size, mix(i, 20))
    i = i + 1
  return slots

// Zmiana listy jest tania, a droga praca tylko dopisuje.
fn counted(size: Int) -> List<Int>
  var slots = zeros(size)
  var out = []
  var i = 0
  while i < size
    place = i * 7919 % 1000
    slots = replace_at(slots, place, at(slots, place) + 1)
    out = out + [mix(i + at(slots, place), 60)]
    i = i + 1
  return out

// Lista, która tylko rośnie, ale pętla czyta jej koniec.
fn seeded(size: Int, bad: Int) -> List<Int>
  var seeds = [1]
  var out = []
  var i = 0
  while i < size
    seed = (at(seeds, len(seeds) - 1) * 31 + i) % 1000003
    seeds = seeds + [seed]
    out = out + [mix(seed, 60) + 100 / (bad - len(seeds))]
    i = i + 1
  return out + [at(seeds, size / 2), len(seeds)]
"#;

#[test]
fn duza_lista_w_stanie() {
    let code = one("petle_duza_lista", &BIG.replace("SIZE", "20000").replace("LIMIT", "-5"));
    for part in ["par::each_after(", "par::each_link(", "par::Exact(", "par::Tail("] {
        assert!(code.contains(part), "w kodzie programu brakuje {part}");
    }
    // Dzielenie przez zero w środku: kawałek z błędem liczy jeszcze raz wątek programu, od prawdziwej listy.
    one("petle_duza_lista_blad", &BIG.replace("SIZE", "20000").replace("LIMIT", "13000"));
}

unsafe extern "C" {
    fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut [i64; 18]) -> i32;
}

// Szczyt pamięci programu w MB.
fn peak(dir: &Path, threads: &str) -> i64 {
    let mut c = Command::new(dir.join(".sowa/app_rs"));
    let child = c.env("SOWA_THREADS", threads).stdout(std::process::Stdio::null()).spawn().unwrap();
    let (mut status, mut usage) = (0, [0; 18]);
    // SAFETY: struct rusage ma w systemach 64-bitowych 18 takich pól, a ru_maxrss jest piąte.
    unsafe { wait4(child.id() as i32, &mut status, 0, &mut usage) };
    assert_eq!(status, 0);
    usage[4] / if cfg!(target_os = "macos") { 1 << 20 } else { 1 << 10 }
}

#[test]
fn duza_lista_nie_mnozy_pamieci() {
    let toml = "[project]\nname = \"petle_pamiec\"\n";
    let code = BIG.replace("SIZE", "1000000").replace("LIMIT", "-5");
    let dir = files("petle_pamiec", &[("sowa.toml", toml), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.impl.sowa", &code)]);
    let b = sowa(&dir, &["build"], b"");
    assert_eq!(b.code, Some(0), "{}", b.stderr);
    let (one, many) = (peak(&dir, "1"), peak(&dir, "16"));
    assert!(one < 300 && many < 1200, "1 wątek: {one} MB, 16 wątków: {many} MB");
    eprintln!("1 wątek: {one} MB, 16 wątków: {many} MB");
}

// Kilka elementów dopisanych naraz, filter i Float w tekście.
const SEVERAL: &str = r#"fn main(terminal: Terminal)
  terminal.write(join(numbers(3000).map(n => to_string(n)), ",") + "\n")
  terminal.write(join(numbers(300).map(n => to_string(n * 2)), ",") + "\n")
  terminal.write(join(labels(3000), ",") + "\n")
  terminal.write(join(small(3000).map(n => to_string(n)), ",") + "\n")
  terminal.write(to_string(levels(3000)) + "\n")
  terminal.write(join(sizes(300).map(n => to_string(n)), ",") + "\n")

fn work(n: Int) -> Int
  var out = n
  var i = 0
  while i < 50
    out = (out * 31 + i) % 1000003
    i = i + 1
  return out

fn numbers(count: Int) -> List<Int>
  var out = []
  var i = 0
  while i < count
    x = work(i)
    out = out + [x, i, x]
    i = i + 1
  return out

fn labels(count: Int) -> List<String>
  var out = []
  var i = 0
  while i < count
    name = to_string(work(i))
    half = to_string(to_float(i) / 2.0)
    out = out + [name, half]
    i = i + 1
  return out

fn small(count: Int) -> List<Int>
  var out = []
  var i = 0
  while i < count
    x = work(i)
    out = out + [x, i].filter(n => n < 1000 + x % 2)
    i = i + 1
  return out

fn levels(count: Int) -> Float
  var level = 0.0
  var out = 0
  var i = 0
  while i < count
    x = work(i)
    if x % 50 == 0
      level = to_float(x)
    if level > 1000.0
      out = out + 1
    i = i + 1
  return to_float(out) + level

fn sizes(count: Int) -> List<Int>
  var out = []
  var i = 0
  while i < count
    out = out + [total(i), i]
    i = i + 1
  return out

fn total(n: Int) -> Int
  return sum([n, work(n)])
"#;

#[test]
fn kilka_elementow_dopisanych_naraz() {
    let code = one("petle_kilka", SEVERAL);
    for part in ["lext(", "sext(", "lfilter("] {
        assert!(code.contains(part), "w kodzie programu brakuje {part}");
    }
    let dir = files("petle_powody", &[
        ("sowa.toml", "[project]\nname = \"petle_powody\"\n"),
        ("src/main.sowa", "fn main(terminal: Terminal)\n"),
        ("impl/main.impl.sowa", SEVERAL),
    ]);
    // Powód mówi nazwami z Sowy, a nie nazwami z runtime.
    for (lang, want) in [
        ("pl", ["labels: pętla równoległa", "levels: pętla zwykła, bo zmienna z Float przechodzi z obrotu do obrotu", "numbers: pętla równoległa",
            "sizes: pętla zwykła, bo w wątkach nie działa jeszcze: sum (w funkcji total)", "small: pętla równoległa"]),
        ("en", ["labels: parallel loop", "levels: plain loop, because a variable with Float passes from turn to turn", "numbers: parallel loop",
            "sizes: plain loop, because these do not work in threads yet: sum (in function total)", "small: parallel loop"]),
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_sowa")).args(["build"]).arg(&dir).env("SOWA_PAR", "1").env("SOWA_LANG", lang).output().unwrap();
        let said = String::from_utf8(o.stderr).unwrap();
        let mut said: Vec<&str> = said.lines().filter(|l| l.contains(": p")).collect();
        said.sort();
        assert_eq!(said, want);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// `for`, które podmienia elementy innej listy, i przeskakiwanie bajtów. Lista ma od 0 do 20 elementów, bo `for`
// idzie po osiem, a reszta osobno. Lista `zeros` jest potrzebna do końca, więc podmiana nie może jej zmienić.
const PICKED: &str = r#"fn counted(places: List<Int>, zeros: Bytes) -> Bytes
  var out = zeros
  for place in places
    out = replace_at(out, place, at(out, place) + 1)
  return out

fn summed(places: List<Int>, zeros: List<Int>) -> List<Int>
  var out = zeros
  var turn = 0
  for place in places
    if at(zeros, place) == 0
      out = replace_at(out, place, at(out, place) + turn)
    turn = turn + 1
  return out

fn until(places: List<Int>, zeros: List<Int>, last: Int) -> List<Int>
  var out = zeros
  for place in places
    out = replace_at(out, place, 7)
    if place == last
      return out
  return out

fn grid(rows: List<List<Int>>, zeros: Bytes) -> Bytes
  var out = zeros
  for row in rows
    for place in row
      out = replace_at(out, place, at(out, place) + 1)
  return out

fn below(b: Bytes, x: Int, from: Int) -> Int
  var i = from
  while i < len(b) && at(b, i) < x
    i = i + 1
  return i

fn at_most(b: Bytes, x: Int, from: Int) -> Int
  var i = from
  while i < len(b) && at(b, i) <= x
    i = i + 1
  return i

fn above(b: Bytes, x: Int, from: Int) -> Int
  var i = from
  while i < len(b) && x < at(b, i)
    i = i + 1
  return i

fn at_least(b: Bytes, x: Int, from: Int) -> Int
  var i = from
  while i < len(b) && x <= at(b, i)
    i = i + 1
  return i

fn equal(b: Bytes, x: Int, from: Int) -> Int
  var i = from
  while i < len(b) && at(b, i) == x
    i = i + 1
  return i

fn other(b: Bytes, from: Int) -> Int
  var i = from
  while i < len(b) && at(b, i) != 0
    i = i + 1
  return i

fn skipped(b: Bytes, x: Int, from: Int) -> List<Int>
  return [below(b, x, from), at_most(b, x, from), above(b, x, from), at_least(b, x, from), equal(b, x, from), other(b, from)]

fn places(count: Int) -> List<Int>
  var out = []
  var i = 0
  while i < count
    out = out + [i * 3 % 10]
    i = i + 1
  return out

fn run_of(byte: Int, count: Int) -> Bytes
  var out = bytes([])
  var i = 0
  while i < count
    out = out + bytes([byte])
    i = i + 1
  return out

fn main(terminal: Terminal)
  none = bytes([0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
  zeros = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
  full = bytes([255, 255, 255, 255, 255, 255, 255, 255, 255, 255])
  var count = 0
  while count <= 20
    terminal.write(to_string(counted(places(count), none)) + to_string(summed(places(count), zeros)) + to_string(until(places(count), zeros, 2)) + "\n")
    count = count + 1
  terminal.write(to_string(counted([], full)) + to_string(grid([places(3), [], places(17)], none)) + to_string(none) + to_string(zeros) + "\n")
  for size in [0, 1, 7, 8, 9, 63, 64, 71, 72, 73, 136, 137, 200]
    b = run_of(5, size) + bytes([0, 255]) + run_of(5, 3)
    for x in [-9007199254740991, -1, 0, 5, 6, 255, 256, 9007199254740991]
      terminal.write(to_string(skipped(b, x, 0) + skipped(b, x, size) + skipped(b, x, size + 1) + skipped(b, x, size + 9)) + "\n")
LAST
"#;

#[test]
fn podmiana_w_petli_for_i_przeskakiwanie_bajtow() {
    let last = [
        "",
        "counted([1, 2, 3, 10, 4, 5, 6, 7, 8], none)", // zły numer w środku ósemki
        "counted([1, 2, 3, 4, 5, 6, 7, 8, 9, -1], none)", // w reszcie
        "counted([1, 2, 3, 4], full)",                 // bajt ponad 255
        "counted([0], bytes([]))",
        "summed([1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 10], zeros)",
        "below(none, 5, -1)",
        "other(none, -3)",
    ];
    std::thread::scope(|s| {
        for (i, call) in last.iter().enumerate() {
            s.spawn(move || {
                let line = if call.is_empty() { String::new() } else { format!("  terminal.write(to_string({call}) + \"\\n\")") };
                let code = one(&format!("podmiana-for{i}"), &PICKED.replace("LAST", &line));
                assert!(code.contains("chunks_exact(8)"), "pętla for nie idzie po osiem");
                assert_eq!(code.matches(" = skip_bytes(").count(), 6, "pętla po bajtach nie jest jednym wywołaniem");
            });
        }
    });
}

// Zmienna ustawiana na początku każdego obrotu pętli wewnętrznej nie jest potrzebna w następnym, także gdy ta
// pętla jest w innej. Lista ze słownika przechodzi więc do put bez kopiowania.
const GROUPED: &str = r#"fn grouped(rows: List<List<String>>) -> Map<String, List<Int>>
  var found = empty_map()
  var number = 0
  for row in rows
    for word in row
      numbers = get(found, word) as List<Int> or []
      found = put(found, word, numbers + [number])
    number = number + 1
  return found

// Tu lista z poprzedniego obrotu jest jeszcze potrzebna, więc musi zostać.
fn before(rows: List<List<String>>) -> List<List<String>>
  var out = []
  var last = ["-"]
  for row in rows
    for word in row
      next = last + [word]
      out = out + [last]
      if word != "b"
        last = next
  return out + [last]

fn main(terminal: Terminal)
  rows = [["a", "b"], [], ["b", "c", "a"], ["a"]]
  terminal.write(to_string(grouped(rows)) + to_string(before(rows)) + to_string(rows) + "\n")
"#;

#[test]
fn zagniezdzona_petla_nie_kopiuje_listy() {
    let code = one("zagniezdzona", GROUPED);
    assert!(code.contains("lpush(v_numbers, "), "{code}");
}
