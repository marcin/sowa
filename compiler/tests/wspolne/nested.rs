// Programy, w których biblioteka używa innej biblioteki. Te same projekty sprawdza kompilator w Ruście
// (nested_libraries.rs) i porównanie obu kompilatorów (kompilator_w_sowie.rs).
#![allow(dead_code)]
use std::io::Write;
use std::process::{Command, Stdio};

pub type Files = Vec<(String, String)>;

// money ← shop ← app, a app woła też money wprost.
pub const MONEY_SRC: &str = r#"type Amount = Int(value >= 0)
type Currency = Pln | Eur | Other(code: String)
type Bad = Empty | TooBig(max: Int)

type Price
  amount: Amount
  currency: Currency

fn parse(s: String) -> Price | Bad
  example parse("") == Empty
  example parse("abc") == Price(amount: 3, currency: Pln)

fn show(p: Price) -> String
  example show(Price(amount: 3, currency: Eur)) == "3 Eur"

fn scale(p: Price, by: Float) -> Price
  example scale(Price(amount: 4, currency: Pln), 0.5) == Price(amount: 2, currency: Pln)
"#;
pub const MONEY_IMPL: &str = r#"fn parse(s: String) -> Price | Bad
  if s == ""
    return Empty
  if len(s) > 9
    return TooBig(max: 9)
  return Price(amount: size(s), currency: Pln)

fn size(s: String) -> Amount
  return len(s)

fn show(p: Price) -> String
  return to_string(p.amount) + " " + to_string(p.currency)

fn scale(p: Price, by: Float) -> Price
  return Price(amount: abs(floor(to_float(p.amount) * by)), currency: p.currency)
"#;
pub const SHOP_SRC: &str = r#"type Item
  name: String
  price: money.Price

type Failure = money.Bad | NoName

fn item(name: String, price: String) -> Item | Failure
  example item("", "a") == NoName
  example item("x", "") == money.Empty
  example item("x", "ab") == Item(name: "x", price: money.Price(amount: 2, currency: money.Pln))

fn half(i: Item) -> money.Price
"#;
pub const SHOP_IMPL: &str = r#"fn item(name: String, price: String) -> Item | Failure
  if size(name) == 0
    return NoName
  return Item(name: name, price: try money.parse(price))

fn size(s: String) -> Int
  return len(s)

fn half(i: Item) -> money.Price
  match i.price.currency
    money.Pln => return money.scale(i.price, 0.5)
    money.Eur => return i.price
    money.Other => return i.price
"#;
pub const APP_SRC: &str = r#"fn main(terminal: Terminal)

fn text(name: String, price: String) -> String
  example text("x", "abcd") == "2 Pln"
  example text("x", "") == "pusta cena"
"#;
pub const APP_IMPL: &str = r#"fn main(terminal: Terminal)
  for p in ["", "abcd", "abcdefghijk"]
    terminal.write(text("x", p) + "\n")
  terminal.write(text("", "a") + "\n")

fn text(name: String, price: String) -> String
  match shop.item(name, price)
    shop.Item i => return money.show(shop.half(i))
    shop.NoName => return "bez nazwy"
    money.Empty => return "pusta cena"
    money.TooBig t => return "najwyżej " + to_string(t.max)
"#;
pub const OUT: &str = "pusta cena\n2 Pln\nnajwyżej 9\nbez nazwy\n";

pub fn toml(name: &str, libs: &str, more: &str) -> String {
    let libs = if libs.is_empty() { String::new() } else { format!("\n[libraries]\n{}\n", libs) };
    format!("[project]\nname = \"{}\"\n{}{}", name, libs, more)
}

pub const MAIN: &str = "\n[resources]\nterminal = { type = \"Terminal\" }\n";
pub const MONEY: &str = "money = { path = \"../money\" }";
pub const SHOP: &str = "shop = { path = \"../shop\" }";

// Trzy projekty obok siebie, w których podane pliki zastępują domyślne.
pub fn three(changed: &[(&str, &str)]) -> Files {
    let (money, shop) = (toml("money", "", ""), toml("shop", MONEY, ""));
    let app = toml("app", &format!("{}\n{}", SHOP, MONEY), MAIN);
    let mut all = vec![
        ("money/sowa.toml", &money[..]),
        ("money/src/money.sowa", MONEY_SRC),
        ("money/impl/money.impl.sowa", MONEY_IMPL),
        ("shop/sowa.toml", &shop),
        ("shop/src/shop.sowa", SHOP_SRC),
        ("shop/impl/shop.impl.sowa", SHOP_IMPL),
        ("app/sowa.toml", &app),
        ("app/src/main.sowa", APP_SRC),
        ("app/impl/main.impl.sowa", APP_IMPL),
    ];
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.extend(changed);
    all.iter().map(|(p, text)| (p.to_string(), text.to_string())).collect()
}

// ---------- biblioteki z gita, już pobrane do .sowa/libs/ ----------

fn sha384(text: &str) -> String {
    let mut c = Command::new("shasum").args(["-a", "384"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()[..96].to_string()
}

pub struct Git {
    key: &'static str,
    version: &'static str,
    files: Vec<(&'static str, String)>,
}

impl Git {
    pub fn new(key: &'static str, version: &'static str, libs: &str, src: &str, code: &str) -> Git {
        let (src_path, impl_path) = match key {
            "money" => ("src/money.sowa", "impl/money.impl.sowa"),
            "shop" => ("src/shop.sowa", "impl/shop.impl.sowa"),
            _ => ("src/store.sowa", "impl/store.impl.sowa"),
        };
        let files = vec![(impl_path, code.to_string()), ("sowa.toml", toml(key, libs, "")), (src_path, src.to_string())];
        Git { key, version, files }
    }

    pub fn entry(&self) -> String {
        let mut lines: Vec<(&str, String)> = self.files.iter().map(|(p, text)| (*p, sha384(text))).collect();
        lines.sort();
        let all: String = lines.iter().map(|(p, h)| format!("{}  {}\n", h, p)).collect();
        pinned(self.key, self.version, &sha384(&all))
    }

    fn put(&self, out: &mut Files) {
        for (p, text) in &self.files {
            out.push((format!("app/.sowa/libs/{}-{}/{}", self.key, self.version, p), text.clone()));
        }
    }
}

pub fn pinned(key: &str, version: &str, hash: &str) -> String {
    let commit = "3be86432e676bf70343824511d2974b6e34a3e38";
    format!("{} = {{ git = \"https://e.pl/{}\", version = \"{}\", commit = \"{}\", hash = \"sha384-{}\" }}", key, key, version, commit, hash)
}

pub fn money(version: &'static str) -> Git {
    Git::new("money", version, "", MONEY_SRC, MONEY_IMPL)
}

pub fn shop(libs: &str) -> Git {
    Git::new("shop", "0.1.0", libs, SHOP_SRC, SHOP_IMPL)
}

// Aplikacja z bibliotekami z gita. Wpisy w jej sowa.toml stoją w tej samej kolejności.
pub fn from_git(libs: &[&Git]) -> Files {
    let entries: Vec<String> = libs.iter().map(|l| l.entry()).collect();
    let app = toml("app", &entries.join("\n"), MAIN);
    let mut out: Files = [("app/sowa.toml", &app[..]), ("app/src/main.sowa", APP_SRC), ("app/impl/main.impl.sowa", APP_IMPL)]
        .map(|(p, text)| (p.to_string(), text.to_string()))
        .into();
    for l in libs {
        l.put(&mut out);
    }
    out
}

// ---------- przypadki do porównania obu kompilatorów ----------

pub fn right() -> Vec<(&'static str, Files)> {
    let cash = |s: &str| s.replace("money.", "cash.");
    let tools = [
        ("money/sowa.toml", toml("money", "tools = { path = \"../tools\" }", "")),
        ("money/impl/money.impl.sowa", MONEY_IMPL.replace("return len(s)", "return tools.count(s)")),
        ("shop/sowa.toml", toml("shop", &format!("{}\ntools = {{ path = \"../tools\" }}", MONEY), "")),
        ("tools/sowa.toml", toml("tools", "", "")),
        ("tools/src/tools.sowa", "fn count(s: String) -> Int(value >= 0)\n".to_string()),
        ("tools/impl/tools.impl.sowa", "fn count(s: String) -> Int(value >= 0)\n  return len(s)\n".to_string()),
        ("app/sowa.toml", toml("app", &format!("tools = {{ path = \"../tools\" }}\n{}\n{}", SHOP, MONEY), MAIN)),
    ];
    let tools: Vec<(&str, &str)> = tools.iter().map(|(p, text)| (*p, &text[..])).collect();
    let m = money("0.3.1");
    vec![
        ("nested", three(&[])),
        (
            "nested-names",
            three(&[
                ("shop/sowa.toml", &toml("shop", "cash = { path = \"../money\", name = \"money\" }", "")),
                ("shop/src/shop.sowa", &cash(SHOP_SRC)),
                ("shop/src/money/a.sowa", "type Local = Int\n"),
                ("shop/impl/shop.impl.sowa", &cash(SHOP_IMPL)),
            ]),
        ),
        ("nested-three", three(&tools)),
        ("nested-git", from_git(&[&shop(&m.entry()), &m])),
        ("nested-git-newer", from_git(&[&shop(&m.entry()), &money("0.4.0")])),
    ]
}

// Aplikacja ma w każdym błąd. Pozostałe katalogi z sowa.toml też mają dać to samo w obu kompilatorach.
pub fn wrong() -> Vec<(&'static str, Files)> {
    let app = |libs: &str| toml("app", libs, MAIN);
    let both = format!("{}\n{}", SHOP, MONEY);
    let store = |libs: &str| Git::new("store", "0.2.0", libs, "fn one() -> Int\n", "fn one() -> Int\n  return 1\n");
    let entry = |version| money(version).entry();
    let other_hash = pinned("money", "0.3.1", &"0".repeat(96));
    vec![
        ("nested-missing", three(&[("app/sowa.toml", &app(SHOP))])),
        // Nazwę money ma już katalog aplikacji, więc podpowiedź daje inną.
        (
            "nested-missing-taken",
            three(&[
                ("app/sowa.toml", &app(SHOP)),
                ("app/src/main.sowa", "fn main(terminal: Terminal)\n"),
                ("app/src/money/a.sowa", "type Local = Int\n"),
                ("app/impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n"),
            ]),
        ),
        (
            "nested-missing-deep",
            three(&[
                ("app/sowa.toml", &app("shop = { path = \"libs/./shop\" }")),
                ("app/libs/shop/sowa.toml", &toml("shop", "money = { path = \"../../../money\" }", "")),
                ("app/libs/shop/src/shop.sowa", SHOP_SRC),
                ("app/libs/shop/impl/shop.impl.sowa", SHOP_IMPL),
            ]),
        ),
        ("nested-circle", three(&[("money/sowa.toml", &toml("money", SHOP, ""))])),
        ("nested-itself", three(&[("money/sowa.toml", &toml("money", MONEY, ""))])),
        ("nested-bad-name", three(&[("shop/sowa.toml", &toml("shop", "cash = { path = \"../money\" }", ""))])),
        ("nested-bad-form", three(&[("shop/sowa.toml", &toml("shop", "money = { path = 5 }\na = { git = \"https://e.pl/a\" }", ""))])),
        (
            "nested-twice",
            three(&[("shop/sowa.toml", &toml("shop", &format!("{}\n{}\ncash = {{ path = \"../shop/../money\", name = \"money\" }}", MONEY, MONEY), ""))]),
        ),
        ("nested-twice-in-app", three(&[("app/sowa.toml", &app(&format!("{}\ncash = {{ path = \"../money\", name = \"money\" }}", both)))])),
        ("nested-inner", three(&[("shop/impl/shop.impl.sowa", &SHOP_IMPL.replace("if size(name) == 0", "if money.size(name) == 0"))])),
        ("nested-unknown-type", three(&[("shop/src/shop.sowa", &SHOP_SRC.replace("type Failure = money.Bad", "type Failure = money.Nope"))])),
        ("nested-broken", three(&[("money/impl/money.impl.sowa", &MONEY_IMPL.replace("return len(s)", "return unknown(s)"))])),
        ("nested-broken-both", three(&[
            ("money/impl/money.impl.sowa", &MONEY_IMPL.replace("return len(s)", "return s")),
            ("shop/impl/shop.impl.sowa", &SHOP_IMPL.replace("return len(s)", "return s")),
        ])),
        ("nested-hides", three(&[("app/impl/main.impl.sowa", &format!("{}\nfn abs(n: Int) -> Int\n  return 0\n", APP_IMPL))])),
        ("nested-unhandled", three(&[("app/impl/main.impl.sowa", &APP_IMPL.replace("    money.Empty => return \"pusta cena\"\n", ""))])),
        (
            "nested-rust",
            three(&[
                ("shop/src/shop.sowa", "fn half(x: Int) -> Int\n"),
                ("shop/impl/shop.impl.sowa", ""),
                ("shop/rust/Cargo.toml", "[package]\nname = \"shop\"\n"),
                ("shop/rust/Cargo.lock", ""),
                ("app/sowa.toml", &app(&format!("shop = {{ rust = \"../shop\" }}\n{}", MONEY))),
            ]),
        ),
        ("nested-git-missing", from_git(&[&shop(&entry("0.3.1"))])),
        ("nested-git-old", from_git(&[&shop(&entry("0.3.10")), &money("0.3.9")])),
        ("nested-git-series", from_git(&[&shop(&entry("0.3.1")), &store(&entry("1.0.0")), &money("1.0.0")])),
        ("nested-git-series-missing", from_git(&[&shop(&entry("1.3.1")), &store(&entry("2.0.0"))])),
        ("nested-git-newest", from_git(&[&shop(&entry("1.3.1")), &store(&entry("1.10.0")), &money("1.9.0")])),
        ("nested-git-hash", from_git(&[&shop(&other_hash), &money("0.3.1")])),
        ("nested-git-path", from_git(&[&shop(MONEY), &money("0.3.1")])),
    ]
}
