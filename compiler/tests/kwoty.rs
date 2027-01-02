// Literał całkowity w miejscu na kwotę albo Float, lambda ze swoją zmienną i parse_date dają to samo
// w programie wykonanym od razu i przez rustc.
mod wspolne;
use wspolne::*;
#[path = "wspolne/literaly.rs"]
mod literaly;
#[path = "wspolne/variants.rs"]
mod variants;

const PROGRAM: &str = r#"fn literal_po(net: Money) -> Money
  var x = net
  x = 3
  return x / 2

fn literal_przed(net: Money, b: Bool) -> Money
  var x = 3
  if b
    x = net
  return x / 2

fn lancuch(xs: List<Money>) -> Money
  var x = 0
  var y = 1
  for m in xs
    y = x + 1
    x = x + m
  return y / 2

fn przypisany(net: Money, b: Bool) -> Money
  var x = 0
  x = 5
  if b
    x = net
  return x / 2

fn ulamek(f: Float, b: Bool) -> Float
  var x = 3
  if b
    x = f
  return x / 2

fn lista(net: Money) -> Money
  var xs = [3]
  xs = xs + [net]
  return at(xs, 0) / 2

fn slownik(net: Money) -> Money
  var m = empty_map()
  m = put(m, "a", 3)
  m = put(m, "b", net)
  return (get(m, "a") as Money or 0) / 2

fn pusta(net: Money) -> Money
  var xs = []
  xs = xs + [3]
  xs = xs + [net]
  return at(xs, 0) / 2

fn suma(xs: List<Money>) -> Money
  var sum = 0
  for x in xs
    sum = sum + x
  return sum

fn wynik(n: Int) -> Money
  return n / 2

fn stala(net: Money) -> Money
  return 1 / 2 * net

fn lokalna(xs: List<Int>) -> List<Int>
  return xs.map(x =>
    var y = x
    y = y + 1
    return y
  )

fn data(t: String) -> String
  match parse_date(t)
    NotADate => return "zła"
    d => return to_string(d)

fn data2(t: String, d: Date) -> Date
  return parse_date(t) as Date or d

fn data3(t: String) -> Date | NotADate
  return try parse_date(t)

fn main(terminal: Terminal)
  n = 0.01 as Money
  out = [literal_po(n), literal_przed(n, false), lancuch([n]), lancuch([]), przypisany(n, false), lista(n), slownik(n), pusta(n), suma([]), suma([n]), wynik(3), stala(3)]
  for x in out
    terminal.write(to_string(x) + "\n")
  terminal.write(to_string(ulamek(0.5, false)) + "\n")
  terminal.write(to_json(lokalna([1, 2])) + "\n")
  for t in ["2001-02-03", " 2024-02-29 ", "2023-02-29", "", "2001-2-3", "2001-02-03T10:00", "żółw-żółw"]
    terminal.write(data(t) + "\n")
  d = parse_date("2020-01-01") as Date or return
  terminal.write(to_string(data2("x", d)) + " " + to_string(data2("1999-12-31", d)) + "\n")
  match data3("nie")
    NotADate => terminal.write("NotADate\n")
    e => terminal.write(to_string(e))
"#;

const OUT: &str = "1.50\n\
1.50\n\
0.50\n\
0.50\n\
2.50\n\
1.50\n\
1.50\n\
1.50\n\
0.00\n\
0.01\n\
1.50\n\
1.50\n\
1.5\n\
[2,3]\n\
2001-02-03\n\
2024-02-29\n\
zła\n\
zła\n\
zła\n\
zła\n\
zła\n\
2020-01-01 1999-12-31\n\
NotADate\n\
";

#[test]
fn literal_bierze_typ_z_miejsca() {
    let main = "fn main(terminal: Terminal)\n";
    let toml = "[project]\nname = \"kwoty\"\n";
    let dir = files("kwoty", &[("sowa.toml", toml), ("src/main.sowa", main), ("impl/main.impl.sowa", PROGRAM), ("docs/README.md", "# K\n")]);
    let fast = sowa(&dir, &["run"], b"");
    assert_eq!(fast.code, Some(0), "{}", fast.stderr);
    assert_eq!(fast.text(), OUT);
    same("sowa run", &fast, &sowa(&dir, &["run", "--release"], b""));
    std::fs::remove_dir_all(dir).unwrap();
}

// W List<Int | Money> literał zostaje Int także obok kwoty, tak samo jak zmienna Int.
#[test]
fn literal_zostaje_gdy_lista_przyjmuje_oba() {
    same_everywhere("literaly", literaly::PROJECT, literaly::OUT);
}

// `x with cost: 2.5`, gdy x ma kilka wariantów: literał bierze typ pola, ale nie psuje żadnego wariantu.
#[test]
fn literal_w_polu_kilku_wariantow() {
    same_everywhere("literaly-wariantow", variants::LITERALS, variants::LITERALS_OUT);
}

fn same_everywhere(name: &str, project: &[(&str, &str)], out: &str) {
    let dir = files(name, project);
    let vm = sowa(&dir, &["run"], b"");
    assert_eq!(vm.code, Some(0), "{}", vm.stderr);
    assert_eq!(vm.text(), out);
    for exe in build(&dir) {
        same(&exe.display().to_string(), &vm, &run(std::process::Command::new(&exe), b""));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Literał w miejscu na kwotę mutuje się tak jak każda inna liczba w kodzie.
#[test]
fn literal_kwoty_ma_mutanta() {
    let spec = "fn fee(price: Money) -> Money\n  example fee(1) == 6\n\nfn main(terminal: Terminal)\n";
    let body = "fn fee(price: Money) -> Money\n  if price > 100\n    return 0\n  return price + 5\n\nfn main(terminal: Terminal)\n  terminal.write(\"\")\n";
    let toml = "[project]\nname = \"mutanty\"\n";
    let dir = files("mutanty", &[("sowa.toml", toml), ("src/a.sowa", spec), ("impl/a.impl.sowa", body), ("docs/README.md", "# M\n")]);
    let out = sowa(&dir, &["test", "--mutate"], b"").text();
    // 5 → 6 i + → - wykrywa przykład, a granicy 100 i kwoty 0 nie sprawdza nic.
    assert!(out.contains("fee: 100 → 101") && out.contains("fee: 0 → 1") && !out.contains("fee: 5 → 6"), "{}", out);
    std::fs::remove_dir_all(dir).unwrap();
}
