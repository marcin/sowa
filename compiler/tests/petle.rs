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
    let dir = files(name, &[("sowa.toml", &toml), ("src/main.sowa", "fn main(terminal: Terminal)\n"), ("impl/main.sowa", code)]);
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
    let dir = files("petle_plik", &[("sowa.toml", toml), ("src/main.sowa", "fn main(terminal: Terminal, files: Files)\n"), ("impl/main.sowa", READING)]);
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
