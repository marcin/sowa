// Programy z krótkimi nazwami typów: `type Form = ui.Form` w src/. Te same projekty sprawdza kompilator w Ruście
// (short_names.rs) i porównanie obu kompilatorów (kompilator_w_sowie.rs).
#![allow(dead_code)]

pub type Files = Vec<(String, String)>;

pub const APP: &str = "[project]\nname = \"app\"\n\n[libraries]\nui = { path = \"lib\" }\n";
pub const MAIN_SRC: &str = r#"type Form = ui.Form
type Field = ui.Field
type Line = ui.Line
type Choice = ui.Choice
type Option = ui.Option
type LocalPath = ui.Path
type Client = crm.Client
type Paid = billing.invoice.Paid

fn form(n: Int) -> Form
  desc Zob. {Form}, {Line} i {ui.Kind}.
  example form(3) == Form(name: "f", fields: [Field(name: "x", kind: Line(max: 3)), Field(name: "y", kind: Choice(options: [Option(value: "a")]))])

fn limits(form: Form) -> List<Int>
  example limits(form(3)) == [3, 1]

fn go(to: LocalPath) -> String
  example go("/a") == "-> /a"

fn main(terminal: Terminal)
"#;
pub const MAIN_IMPL: &str = r#"fn main(terminal: Terminal)
  invoice = billing.Invoice(who: Client(name: "Ala"), status: Paid(day: 7))
  terminal.write(crm.client.hello(invoice.who) + " " + to_string(billing.invoice.paid(invoice)) + " " + ui.title(form(2)) + "\n")
  terminal.write(go("/x") + " " + to_string(invoice) + "\n")
  terminal.write(to_json(form(4)) + "\n")

fn form(n: Int) -> Form
  return Form(name: "f", fields: [Field(name: "x", kind: Line(max: n)), Field(name: "y", kind: Choice(options: [Option(value: "a")]))])

fn limits(form: Form) -> List<Int>
  return form.fields.map(f => size(f.kind))

fn size(kind: ui.Kind) -> Int
  match kind
    Line l => return l.max
    ui.Choice c => return len(c.options)

fn go(to: LocalPath) -> String
  return "-> " + to
"#;
pub const CLIENT_SRC: &str = "type Client\n  name: String\n\nfn hello(c: Client) -> String\n  example hello(Client(name: \"Ola\")) == \"Ola!\"\n";
pub const CLIENT_IMPL: &str = "fn hello(c: Client) -> String\n  return c.name + \"!\"\n";
// Krótka nazwa z pliku w katalogu obowiązuje w tym pliku.
pub const INVOICE_SRC: &str = r#"type Invoice
  who: Client
  status: Status

type Status = Paid(day: Int) | Open

type Buyer = crm.Client

fn paid(i: Invoice) -> Int
  example paid(Invoice(who: Buyer(name: "x"), status: Paid(day: 3))) == 3
  example paid(Invoice(who: crm.Client(name: "x"), status: Open)) == 0
"#;
pub const INVOICE_IMPL: &str = "fn paid(i: Invoice) -> Int\n  match i.status\n    Paid p => return p.day\n    Open => return 0\n";
pub const TEST: &str = r#"fn form(n: Int) -> Form
  example len(form(0).fields) == 2

test Faktura
  billing.invoice.paid(billing.Invoice(who: Client(name: "a"), status: Paid(day: 5))) == 5
  name(Client(name: "b")) == "b"
  Form(name: "f", fields: [Field(name: "x", kind: Line(max: 1))]) != form(1)

fn name(c: Client) -> String
  return c.name
"#;
// Krótka nazwa wariantu z pliku w katalogu: w tym pliku, w jego impl/ i tests/ także jako wartość bez pól.
pub const BRUSH_SRC: &str = r#"desc Pędzel.

type Circle = shapes.form.Circle

fn name(shape: shapes.form.Shape) -> String
  desc Nazwa kształtu.
  example name(Circle) == "koło"
  example name(shapes.form.Square) == "kwadrat"

fn first() -> shapes.form.Shape
  example first() == Circle
"#;
pub const BRUSH_IMPL: &str = r#"fn name(shape: shapes.form.Shape) -> String
  if shape == Circle
    return "koło"
  match shape
    Circle => return "koło"
    shapes.form.Square => return "kwadrat"

fn first() -> shapes.form.Shape
  return Circle
"#;
pub const BRUSH_TEST: &str = "test Pierwszy jest kołem\n  name(first()) == \"koło\"\n  [Circle, shapes.form.Square].map(s => name(s)) == [\"koło\", \"kwadrat\"]\n";

fn brush(changed: &[(&str, &str)]) -> Files {
    let brush = [
        ("src/shapes/form.sowa", "desc Kształty.\n\ntype Shape = Circle | Square\n"),
        ("src/paint/brush.sowa", BRUSH_SRC),
        ("impl/paint/brush.impl.sowa", BRUSH_IMPL),
        ("tests/paint/brush.test.sowa", BRUSH_TEST),
    ];
    let mut all = brush.to_vec();
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    project(&[&all[..], changed].concat())
}

pub const DOCS: &str = "# app\n\n{Form}, {Client}, {Line} i {crm.Client}\n\n```sowa\ncrm.client.hello(Client(name: \"Ewa\")) == \"Ewa!\"\n```\n";

// Biblioteka trzyma typy w katalogach, a krótkie nazwy w publicznym pliku.
pub const LIB_SRC: &str = r#"type Form = forms.input.Form
type Field = forms.fields.Entry
type Kind = forms.fields.Kind
type Line = forms.fields.Line
type Choice = forms.fields.Choice
type Option = forms.fields.Option
type Path = web.paths.LocalPath

fn title(form: Form) -> String
  desc Zob. {Form} i {forms.fields.Entry}.
  example title(Form(name: "a", fields: [])) == "a (0)"

fn limit(kind: Kind) -> Int
  example limit(Line(max: 5)) == 5
"#;
pub const LIB_IMPL: &str = r#"fn title(form: Form) -> String
  return form.name + " (" + to_string(forms.input.count(form)) + ")"

fn limit(kind: Kind) -> Int
  match kind
    Line l => return l.max
    forms.fields.Choice c => return len(c.options)
"#;
pub const LIB_FORM: &str = "type Form\n  name: String\n  fields: List<forms.fields.Entry>\n\nfn count(form: Form) -> Int\n  example count(Form(name: \"a\", fields: [])) == 0\n";
pub const LIB_FORM_IMPL: &str = "fn count(form: Form) -> Int\n  return len(form.fields)\n";
pub const LIB_FIELDS: &str = "type Entry\n  name: String\n  kind: Kind\n\ntype Kind = Line(max: Int) | Choice(options: List<Option>)\n\ntype Option\n  value: String\n";

const ALL: [(&str, &str); 16] = [
    ("sowa.toml", APP),
    ("docs/README.md", DOCS),
    ("src/main.sowa", MAIN_SRC),
    ("impl/main.impl.sowa", MAIN_IMPL),
    ("tests/main.test.sowa", TEST),
    ("src/crm/client.sowa", CLIENT_SRC),
    ("impl/crm/client.impl.sowa", CLIENT_IMPL),
    ("src/billing/invoice.sowa", INVOICE_SRC),
    ("impl/billing/invoice.impl.sowa", INVOICE_IMPL),
    ("lib/sowa.toml", "[project]\nname = \"ui\"\n"),
    ("lib/src/ui.sowa", LIB_SRC),
    ("lib/impl/ui.impl.sowa", LIB_IMPL),
    ("lib/src/forms/input.sowa", LIB_FORM),
    ("lib/impl/forms/input.impl.sowa", LIB_FORM_IMPL),
    ("lib/src/forms/fields.sowa", LIB_FIELDS),
    ("lib/src/web/paths.sowa", "type LocalPath = String(starts_with(value, \"/\"))\n"),
];

// Biblioteka, w której publicznym pliku brakuje linii, i aplikacja, która jej jeszcze nie używa.
fn unnamed(line: &str) -> Files {
    let (src, body) = ("fn main(terminal: Terminal)\n", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n");
    let mut all = project(&[("src/main.sowa", src), ("impl/main.impl.sowa", body), ("lib/src/ui.sowa", &change(LIB_SRC, line, ""))]);
    all.retain(|(p, _)| p.starts_with("lib/") || p == "sowa.toml" || p.ends_with("main.sowa") || p.ends_with("main.impl.sowa"));
    all
}

// Program z biblioteką, w którym podane pliki zastępują domyślne.
pub fn project(changed: &[(&str, &str)]) -> Files {
    let mut all = ALL.to_vec();
    all.retain(|(p, _)| !changed.iter().any(|(q, _)| p == q));
    all.iter().chain(changed).map(|(p, text)| (p.to_string(), text.to_string())).collect()
}

fn change(text: &str, from: &str, to: &str) -> String {
    let out = text.replace(from, to);
    assert_ne!(out, text, "nie ma {from}");
    out
}

// Biblioteka `shop` oddaje typy z `money`, a ta typ z `metal`. Aplikacja może je mieć pod innymi nazwami.
fn passed_on(libraries: &str, src: &str, body: &str, call: &str) -> Files {
    let toml = format!("[project]\nname = \"app\"\n\n[libraries]\nshop = {{ path = \"libs/shop\" }}\n{libraries}");
    let all = [
        ("sowa.toml", &*toml),
        ("src/main.sowa", &*format!("{src}\nfn main(terminal: Terminal)\n")),
        ("impl/main.impl.sowa", &*format!("fn main(terminal: Terminal)\n  terminal.write({call})\n\n{body}")),
        ("libs/shop/sowa.toml", "[project]\nname = \"shop\"\n\n[libraries]\nmoney = { path = \"../money\" }\n"),
        ("libs/shop/src/shop.sowa", "type Price = money.Amount\ntype Free = money.Free\ntype Coin = money.Coin\n\nfn price(n: Int) -> Price\n  example price(0) == Free\n  example price(2) == money.Paid(coins: [Coin(value: 2)])\n"),
        ("libs/shop/impl/shop.impl.sowa", "fn price(n: Int) -> Price\n  if n == 0\n    return Free\n  return money.Paid(coins: [Coin(value: n)])\n"),
        ("libs/money/sowa.toml", "[project]\nname = \"money\"\n\n[libraries]\nmetal = { path = \"../metal\" }\n"),
        ("libs/money/src/money.sowa", "type Amount = Free | Paid(coins: List<Coin>)\ntype Coin = metal.Coin\n"),
        ("libs/metal/sowa.toml", "[project]\nname = \"metal\"\n"),
        ("libs/metal/src/metal.sowa", "type Coin = round.Coin\n"),
        ("libs/metal/src/round/coin.sowa", "type Coin\n  value: Int\n"),
    ];
    all.iter().map(|(p, text)| (p.to_string(), text.to_string())).collect()
}

// Nazwa, pliki i to, co program wypisuje.
pub fn right() -> Vec<(&'static str, Files, &'static str)> {
    let out = concat!(
        "Ala! 7 f (2)\n",
        "-> /x Invoice(who: Client(name: \"Ala\"), status: Paid(day: 7))\n",
        "{\"name\":\"f\",\"fields\":[{\"name\":\"x\",\"kind\":{\"$v\":\"Line\",\"max\":4}},{\"name\":\"y\",\"kind\":{\"$v\":\"Choice\",\"options\":[{\"value\":\"a\"}]}}]}\n"
    );
    // Krótka nazwa krótkiej nazwy.
    let chain = change(MAIN_SRC, "crm.Client\n", "people.all.Who\n");
    // Zmienna i pole mogą nazywać się jak typ, bo typ nie jest wartością.
    let variable = change(MAIN_IMPL, "  return \"-> \" + to", "  Form = \"-> \"\n  return Form + to");
    // Typ biblioteki ma w niej dwie nazwy.
    let twice = change(LIB_SRC, "type Kind =", "type Sheet = forms.input.Form\ntype Row = forms.fields.Entry\ntype Kind =");
    let twice_main = change(MAIN_SRC, "ui.Form", "ui.Sheet");
    let twice_impl = change(MAIN_IMPL, "Field(name: \"y\"", "ui.Row(name: \"y\"");
    // Katalogi o nazwach bibliotek, więc w aplikacji biblioteki nazywają się inaczej.
    let mut named = passed_on(
        "cash = { path = \"libs/money\", name = \"money\" }\ngold = { path = \"libs/metal\", name = \"metal\" }\n",
        "type Coin = cash.Coin\n\nfn start(n: Int) -> cash.Amount\n  example start(0) == shop.Free\n  example start(1) == cash.Paid(coins: [shop.Coin(value: 1)])\n",
        "fn start(n: Int) -> cash.Amount\n  match shop.price(n)\n    shop.Free => return cash.Free\n    cash.Paid p => return p\n",
        "to_string([shop.price(0), cash.Paid(coins: [Coin(value: 5)]), cash.Paid(coins: [gold.Coin(value: 6)])])",
    );
    named.extend(["src/money/all.sowa", "src/metal/all.sowa"].map(|p| (p.to_string(), "type Local = Int\n".to_string())));
    vec![
        ("short", project(&[]), out),
        (
            "short-chain",
            project(&[("src/main.sowa", &chain), ("src/people/all.sowa", "type Who = people.more.Who\n"), ("src/people/more.sowa", "type Who = crm.client.Client\n")]),
            out,
        ),
        ("short-variable", project(&[("impl/main.impl.sowa", &variable)]), out),
        ("short-twice", project(&[("lib/src/ui.sowa", &twice), ("src/main.sowa", &twice_main), ("impl/main.impl.sowa", &twice_impl)]), out),
        (
            "short-passed-on",
            passed_on("money = { path = \"libs/money\" }\nmetal = { path = \"libs/metal\" }\n", "type Coin = shop.Coin\ntype Free = shop.Free\n\nfn start() -> shop.Price\n  example start() == Free\n", "fn start() -> shop.Price\n  return Free\n", "to_string([shop.price(0), shop.price(3)]) + to_string(Coin(value: 1))"),
            "[Free, Paid(coins: [Coin(value: 3)])]Coin(value: 1)",
        ),
        ("short-passed-on-named", named, "[Free, Paid(coins: [Coin(value: 5)]), Paid(coins: [Coin(value: 6)])]"),
        ("short-variant-in-directory", brush(&[]), out),
    ]
}

// Nazwa, pliki i fragment komunikatu.
pub fn wrong() -> Vec<(&'static str, Files, &'static str)> {
    let mut out = Vec::new();
    for (name, from, to, want) in [
        ("bez-pliku", "crm.Client", "crm.Clinet", "src/main.sowa:7: w src/crm nie ma typu Clinet"),
        ("bez-miejsca", "crm.Client", "foo.Client", "src/main.sowa:7: nieznany typ foo.Client"),
        ("bez-typu", "ui.Form", "ui.Frm", "src/main.sowa:1: biblioteka ui nie ma typu Frm"),
        ("kolko", "type Client = crm.Client", "type Client = crm.other.Two", "src/main.sowa:7: nieznany typ crm.other.Two"),
        ("wbudowana", "type LocalPath", "type Int = ui.Path\ntype LocalPath", "src/main.sowa:6: typ Int jest wbudowany"),
        ("powtorzona", "type LocalPath", "type Form = ui.Path\ntype LocalPath", "src/main.sowa:6: typ Form jest już zdefiniowany w src/main.sowa"),
        ("w-unii", "type LocalPath", "type Mine = Line | Other\ntype LocalPath", "Line to wariant z innego miejsca; do własnego typu wpisz cały typ ui.Kind"),
    ] {
        let other = [("src/main.sowa", &*change(MAIN_SRC, from, to)), ("src/crm/other.sowa", "type Two = crm.more.Three\n"), ("src/crm/more.sowa", "type Three = crm.other.Two\n")];
        out.push((name, project(&other[..if name == "kolko" { 3 } else { 1 }]), want));
    }
    for (name, from, to, want) in [
        ("zly-argument", "Option(value:", "Option(val:", "ui.Option: brak pól value"),
        ("zly-typ", "Line(max: n)", "Line(max: \"n\")", "impl/main.impl.sowa:8"),
        ("nie-wszystko", "    ui.Choice c => return len(c.options)\n", "", "match nie obsługuje: ui.Choice"),
        ("nazwa-zmiennej", "  return \"-> \" + to", "  Line = \"-> \"\n  return Line + to", "Line to nazwa wariantu; zmień nazwę zmiennej"),
        ("typ-jako-wartosc", "  return \"-> \" + to", "  return \"-> \" + Form", "nieznana nazwa Form"),
    ] {
        out.push((name, project(&[("impl/main.impl.sowa", &change(MAIN_IMPL, from, to))]), want));
    }
    // Ta nazwa należy już do typu z crm, więc inny katalog nie może nadać jej innego znaczenia.
    let other = format!("type Client = Small | Big\n\n{INVOICE_SRC}");
    out.push(("inny-katalog", project(&[("src/billing/invoice.sowa", &other)]), "Client jest już wprost w src/, więc w katalogu billing musi nazywać się inaczej"));
    let other = change(INVOICE_SRC, "| Open", "| Open | Line");
    out.push(("inny-wariant", project(&[("src/billing/invoice.sowa", &other)]), "src/billing/invoice.sowa:5: Line to wariant z innego miejsca; do własnego typu wpisz cały typ ui.Kind"));
    // Krótka nazwa z pliku w katalogu nie obowiązuje w innym pliku. Zmienna nie może się tak nazywać.
    let other = change(MAIN_IMPL, "  return \"-> \" + to", "  return \"-> \" + to_string(Circle) + to");
    out.push(("inny-plik", brush(&[("impl/main.impl.sowa", &other)]), "impl/main.impl.sowa:19: nieznana nazwa Circle; jest shapes.form.Circle"));
    let other = change(BRUSH_IMPL, "  return Circle", "  Circle = 3\n  return shapes.form.Circle");
    out.push(("zmienna-w-katalogu", brush(&[("impl/paint/brush.impl.sowa", &other)]), "impl/paint/brush.impl.sowa:9: Circle to nazwa wariantu; zmień nazwę zmiennej"));
    // Typ albo wariant, do którego aplikacja nie dotrze.
    for (name, from, want) in [
        ("brak-typu", "type Option = forms.fields.Option\n", "forms.fields.Option jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; dopisz w src/ui.sowa: type Option = forms.fields.Option"),
        ("brak-wariantu", "type Choice = forms.fields.Choice\n", "forms.fields.Choice jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; dopisz w src/ui.sowa: type Choice = forms.fields.Choice"),
        ("brak-pola", "type Field = forms.fields.Entry\n", "forms.fields.Entry jest wewnętrzny, a używa go publiczna specyfikacja biblioteki; dopisz w src/ui.sowa: type Entry = forms.fields.Entry"),
    ] {
        out.push((name, unnamed(from), want));
    }
    // O bibliotece, która źle używa innej, mówi jeden komunikat.
    let mut other = passed_on("money = { path = \"libs/money\" }\nmetal = { path = \"libs/metal\" }\n", "", "", "\"\"");
    for (path, text) in &mut other {
        if path == "libs/shop/src/shop.sowa" {
            *text = change(text, "money.Amount", "money.Amout");
        }
    }
    out.push(("w-bibliotece", other, "libs/shop/src/shop.sowa:1: biblioteka money nie ma typu Amout"));
    out.push(("katalog-biblioteki", project(&[("src/main.sowa", &change(MAIN_SRC, "ui.Form", "ui.forms.input.Form"))]), "src/main.sowa:1: biblioteka ui nie ma typu forms.input.Form"));
    out
}
