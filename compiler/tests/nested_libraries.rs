// Biblioteka używa innej biblioteki: typy i błędy przechodzą przez granicę, a wszystkie wersje wybiera aplikacja.
mod wspolne;
#[path = "wspolne/nested.rs"]
mod nested;
use nested::*;
use std::path::{Path, PathBuf};
use wspolne::*;

// Trzy projekty obok siebie, w których podane pliki zastępują domyślne.
fn repo(name: &str, changed: &[(&str, &str)]) -> PathBuf {
    let all = three(changed);
    let all: Vec<(&str, &str)> = all.iter().map(|(p, text)| (&p[..], &text[..])).collect();
    files(&format!("nested-{}", name), &all)
}

#[track_caller]
fn passes(dir: &Path, args: &[&str]) -> String {
    let out = sowa(dir, args, b"");
    assert_eq!(out.code, Some(0), "{:?} {}: {}{}", args, dir.display(), out.text(), out.stderr);
    out.text()
}

#[track_caller]
fn fails(dir: &Path, want: &str) {
    let out = sowa(dir, &["check"], b"");
    assert!(out.code == Some(1) && out.stderr.contains(want), "{}: brak {:?} w:\n{}{}", dir.display(), want, out.text(), out.stderr);
}

#[test]
fn types_and_errors_go_through() {
    let dir = repo("types", &[]);
    for sub in ["money", "shop", "app"] {
        for args in [&["check"][..], &["test"], &["test", "--release"]] {
            passes(&dir.join(sub), args);
        }
    }
    let app = dir.join("app");
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), OUT, "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
}

// Gdy nazwa biblioteki jest zajęta, każdy projekt nazywa ją po swojemu. Typ jest i tak ten sam.
#[test]
fn every_project_has_its_own_names() {
    let other = |s: &str, to: &str| s.replace("money.", to);
    let (shop_src, shop_impl) = (other(SHOP_SRC, "cash."), other(SHOP_IMPL, "cash."));
    let app_impl = other(APP_IMPL, "shop.").replace("shop.item(", "store.item(").replace("shop.half", "store.half").replace("shop.Item", "store.Item").replace("shop.NoName", "store.NoName");
    let shop = toml("shop", "cash = { path = \"../money\", name = \"money\" }", "");
    let app = toml("app", "store = { path = \"../shop\", name = \"shop\" }\nshop = { path = \"../money\", name = \"money\" }", MAIN);
    let dir = repo("names", &[
        ("shop/sowa.toml", &shop),
        ("shop/src/shop.sowa", &shop_src),
        ("shop/src/money/a.sowa", "type Local = Int\n"),
        ("shop/impl/shop.impl.sowa", &shop_impl),
        ("app/sowa.toml", &app),
        ("app/src/money/b.sowa", "type Local = Int\n"),
        ("app/src/shop/b.sowa", "type Local = Int\n"),
        ("app/impl/main.impl.sowa", &app_impl),
    ]);
    passes(&dir.join("shop"), &["test"]);
    // `shop` to w aplikacji money, choć ma ona katalog shop, więc nazwa jest zajęta.
    fails(&dir.join("app"), "shop");
    let text = app_impl.replace("shop.", "money_lib.");
    std::fs::write(dir.join("app/impl/main.impl.sowa"), text).unwrap();
    std::fs::write(dir.join("app/sowa.toml"), app.replace("\nshop = ", "\nmoney_lib = ")).unwrap();
    passes(&dir.join("app"), &["test"]);
    assert_eq!(passes(&dir.join("app"), &["run"]), OUT);
}

#[test]
fn app_has_every_library() {
    let only_shop = toml("app", SHOP, MAIN);
    let dir = repo("missing", &[("app/sowa.toml", &only_shop)]);
    let want = "sowa.toml:5: [libraries] shop: używa biblioteki money, a nie ma jej w sowa.toml; dopisz money = { path = \"../money\" }";
    fails(&dir.join("app"), want);
    // Biblioteka z innego katalogu: ścieżka w podpowiedzi liczy się od aplikacji.
    let deep = toml("app", "shop = { path = \"libs/shop\" }", MAIN);
    let dir = repo("missing-deep", &[
        ("app/sowa.toml", &deep),
        ("app/libs/shop/sowa.toml", &toml("shop", "money = { path = \"../../../money\" }", "")),
        ("app/libs/shop/src/shop.sowa", SHOP_SRC),
        ("app/libs/shop/impl/shop.impl.sowa", SHOP_IMPL),
    ]);
    fails(&dir.join("app"), "dopisz money = { path = \"../money\" }");
}

// Aplikacja nie musi wołać biblioteki, której używa tylko inna biblioteka, a jej funkcji dalej nie zasłania.
#[test]
fn library_used_only_by_a_library() {
    let app = APP_IMPL.replace("money.show(shop.half(i))", "to_string(shop.half(i).amount) + \" Pln\"");
    let dir = repo("only-inside", &[("app/impl/main.impl.sowa", &app)]);
    assert_eq!(passes(&dir.join("app"), &["run"]), OUT);
    let hides = format!("{}\nfn abs(n: Int) -> Int\n  return 0\n", app);
    std::fs::write(dir.join("app/impl/main.impl.sowa"), hides).unwrap();
    fails(&dir.join("app"), "abs zasłania funkcję wbudowaną, której używa biblioteka money");
}

// Nowsza wersja money używa biblioteki, której shop nie ma jeszcze u siebie. W aplikacji to działa.
#[test]
fn library_of_a_library_of_a_library() {
    let money = MONEY_IMPL.replace("return len(s)", "return tools.count(s)");
    let toml_of = |tools: &str| toml("app", &format!("{}\n{}{}", SHOP, MONEY, tools), MAIN);
    let dir = repo("three", &[
        ("money/sowa.toml", &toml("money", "tools = { path = \"../tools\" }", "")),
        ("money/impl/money.impl.sowa", &money),
        ("tools/sowa.toml", &toml("tools", "", "")),
        ("tools/src/tools.sowa", "fn count(s: String) -> Int(value >= 0)\n  example count(\"ab\") == 2\n"),
        ("tools/impl/tools.impl.sowa", "fn count(s: String) -> Int(value >= 0)\n  return len(s)\n"),
        ("app/sowa.toml", &toml_of("\ntools = { path = \"../tools\" }")),
    ]);
    assert_eq!(passes(&dir.join("app"), &["run"]), OUT);
    assert_eq!(passes(&dir.join("app"), &["run", "--release"]), OUT);
    passes(&dir.join("app"), &["test"]);
    fails(&dir.join("shop"), "sowa.toml:5: [libraries] money: używa biblioteki tools, a nie ma jej w sowa.toml");
    std::fs::write(dir.join("app/sowa.toml"), toml_of("")).unwrap();
    fails(&dir.join("app"), "sowa.toml:6: [libraries] money: używa biblioteki tools, a nie ma jej w sowa.toml; dopisz tools = { path = \"../tools\" }");
}

#[test]
fn wrong_entries_and_code() {
    // W kółko.
    let circle = toml("money", SHOP, "");
    let dir = repo("circle", &[("money/sowa.toml", &circle)]);
    fails(&dir.join("app"), "sowa.toml:5: [libraries] shop: biblioteki nie mogą używać się w kółko: shop → money → shop");
    // Zły wpis w bibliotece zgłasza aplikacja, z plikiem biblioteki.
    let bad = toml("shop", "cash = { path = \"../money\" }", "");
    let dir = repo("bad-entry", &[("shop/sowa.toml", &bad)]);
    let want = "sowa.toml:5: [libraries] cash: biblioteka w ../money nazywa się money, a w [libraries] musi mieć tę samą nazwę";
    fails(&dir.join("shop"), want);
    fails(&dir.join("app"), &format!("../shop/{}", want));
    // To, co wewnętrzne w money, jest wewnętrzne także dla shop.
    let inner = SHOP_IMPL.replace("if size(name) == 0", "if money.size(name) == 0");
    let dir = repo("inner", &[("shop/impl/shop.impl.sowa", &inner)]);
    let want = "impl/shop.impl.sowa:2: size jest wewnętrzna w bibliotece money";
    fails(&dir.join("shop"), want);
    fails(&dir.join("app"), &format!("../shop/{}", want));
    // Błąd w money zgłasza money, a nie jeszcze raz shop.
    let broken = MONEY_IMPL.replace("return len(s)", "return nieznana(s)");
    let dir = repo("broken", &[("money/impl/money.impl.sowa", &broken)]);
    let out = sowa(&dir.join("app"), &["check"], b"");
    assert_eq!(out.stderr.matches("nieznana funkcja nieznana").count(), 1, "{}", out.stderr);
    assert!(out.stderr.contains("../money/impl/money.impl.sowa:9:") && !out.stderr.contains("../shop/"), "{}", out.stderr);
}

// Uprawnienie idzie przez parametry: aplikacja → shop → money, a `only` wymienia obie biblioteki.
#[test]
fn capabilities_go_through_parameters() {
    let money = ("type Year = Int\n\nfn year(clock: Clock) -> Year\n", "fn year(clock: Clock) -> Year\n  return clock.today().year\n");
    let shop = ("fn next(clock: Clock) -> Int\n", "fn next(clock: Clock) -> Int\n  return money.year(clock) + 1\n");
    let app = "fn main(terminal: Terminal, clock: Clock)\n  terminal.write(to_string(shop.next(clock) > 2000))\n";
    let all = |only: &str| {
        let res = format!("{}clock = {{ type = \"Clock\"{} }}\n", MAIN, only);
        toml("app", &format!("{}\n{}", SHOP, MONEY), &res)
    };
    let dir = repo("caps", &[
        ("money/src/money.sowa", money.0),
        ("money/impl/money.impl.sowa", money.1),
        ("shop/src/shop.sowa", shop.0),
        ("shop/impl/shop.impl.sowa", shop.1),
        ("app/src/main.sowa", "fn main(terminal: Terminal, clock: Clock)\n"),
        ("app/impl/main.impl.sowa", app),
        ("app/sowa.toml", &all("")),
    ]);
    assert_eq!(passes(&dir.join("app"), &["run"]), "true");
    std::fs::write(dir.join("app/sowa.toml"), all(", only = [\"main\", \"shop\", \"money\"]")).unwrap();
    passes(&dir.join("app"), &["check"]);
    std::fs::write(dir.join("app/sowa.toml"), all(", only = [\"main\", \"shop\"]")).unwrap();
    fails(&dir.join("app"), "money");
}

// ---------- biblioteki z gita ----------

const HOST: &str = "https://przyklad.invalid/";

// Commity są stare, bo przed wydanym niedawno sowa add ostrzega.
fn git(dir: &Path, args: &[&str]) {
    git_at(dir, args, 1_767_225_600);
}

// Commit albo tag powstaje w sekundzie `at` od 1970.
fn git_at(dir: &Path, args: &[&str], at: u64) {
    let id = ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
    let mut c = std::process::Command::new("git");
    let out = c.arg("-C").arg(dir).args(id).args(args).env("GIT_COMMITTER_DATE", format!("{} +0000", at)).output().unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
}

// sowa ARGS w projekcie `project`; git zamiast z HOST pobiera z katalogów obok siebie.
fn online(dir: &Path, project: &str, args: &[&str]) -> Out {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(args).arg(dir.join(project)).env("GIT_ALLOW_PROTOCOL", "file").env("GIT_CONFIG_COUNT", "1");
    c.env("GIT_CONFIG_KEY_0", format!("url.file://{}/.insteadOf", dir.display())).env("GIT_CONFIG_VALUE_0", HOST);
    run(c, b"")
}

#[track_caller]
fn good(dir: &Path, project: &str, args: &[&str]) -> String {
    let out = online(dir, project, args);
    assert_eq!(out.code, Some(0), "{} {:?}: {}{}", project, args, out.text(), out.stderr);
    out.text()
}

#[track_caller]
fn bad(dir: &Path, project: &str, args: &[&str], want: &str) {
    let before = read(dir, project);
    let out = online(dir, project, args);
    assert!(out.code != Some(0) && out.stderr.contains(want), "{} {:?}: brak {:?} w:\n{}{}", project, args, want, out.text(), out.stderr);
    assert_eq!(read(dir, project), before);
}

fn read(dir: &Path, project: &str) -> String {
    std::fs::read_to_string(dir.join(project).join("sowa.toml")).unwrap()
}

// `sowa add` biblioteki `lib` w wersji `version`.
#[track_caller]
fn add(dir: &Path, project: &str, lib: &str, version: &str) -> String {
    good(dir, project, &["add", &format!("{}{}", HOST, lib), version])
}

// Wydaje to, co leży w katalogu projektu. Jedna zmiana w docs/ wystarcza, żeby każda wersja była innym commitem.
fn release(dir: &Path, lib: &str, version: &str) {
    let at = dir.join(lib);
    std::fs::create_dir_all(at.join("docs")).unwrap();
    std::fs::write(at.join("docs/README.md"), format!("# {} {}\n", lib, version)).unwrap();
    git(&at, &["add", "-A"]);
    git(&at, &["commit", "-q", "-m", version]);
    git(&at, &["tag", "-f", &format!("v{}", version)]);
}

// money 0.1.0 i 0.1.1, a shop 0.1.0 używa money 0.1.0. Aplikacja nie ma jeszcze bibliotek.
fn remote(name: &str) -> PathBuf {
    let dir = repo(&format!("git-{}", name), &[("shop/sowa.toml", &toml("shop", "", "")), ("app/sowa.toml", &toml("app", "", MAIN))]);
    for p in ["money", "shop", "app"] {
        std::fs::write(dir.join(p).join(".gitignore"), ".sowa/\n").unwrap();
        git(&dir.join(p), &["init", "-q"]);
    }
    release(&dir, "money", "0.1.0");
    release(&dir, "money", "0.1.1");
    add(&dir, "shop", "money", "0.1.0");
    release(&dir, "shop", "0.1.0");
    dir
}

// cart 0.1.0, druga biblioteka, która używa money 0.1.0.
fn cart(dir: &Path) {
    let code = "fn zero() -> String\n  return money.show(money.scale(money.Price(amount: 0, currency: money.Pln), 1.0))\n";
    for (path, text) in [("src/cart.sowa", "fn zero() -> String\n"), ("impl/cart.impl.sowa", code), ("sowa.toml", &toml("cart", "", "")), (".gitignore", ".sowa/\n")] {
        let at = dir.join("cart").join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    git(&dir.join("cart"), &["init", "-q"]);
    add(dir, "cart", "money", "0.1.0");
    release(dir, "cart", "0.1.0");
}

#[test]
fn add_brings_what_a_library_uses() {
    let dir = remote("add");
    git(&dir.join("app"), &["commit", "-q", "--allow-empty", "-m", "a"]);
    git(&dir.join("app"), &["add", "-A"]);
    git(&dir.join("app"), &["commit", "-q", "-m", "a"]);
    let said = good(&dir, "app", &["add", "https://przyklad.invalid/shop"]);
    assert!(said.contains("shop 0.1.0 z https://przyklad.invalid/shop"), "{}", said);
    assert!(said.contains("także money 0.1.0 z https://przyklad.invalid/money, bo używa jej shop"), "{}", said);
    let app = dir.join("app");
    for args in [&["check"][..], &["test"]] {
        passes(&app, args);
    }
    let fast = sowa(&app, &["run"], b"");
    assert_eq!(fast.text(), OUT, "{}", fast.stderr);
    same("sowa run", &fast, &sowa(&app, &["run", "--release"], b""));
    // Człowiek widzi w raporcie obie i wie, skąd wzięła się druga.
    let said = passes(&app, &["review", "--base", "HEAD"]);
    assert!(said.contains("nowa biblioteka https://przyklad.invalid/money 0.1.0, używa jej shop"), "{}", said);
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-q", "-m", "b"]);
    good(&dir, "app", &["check", "--ci", "--approved-at", "HEAD"]);
    // Praca w źródłach biblioteki: money ma w wersji aplikacji.
    passes(&app.join(".sowa/libs/shop-0.1.0"), &["test"]);
    std::fs::remove_dir_all(app.join(".sowa")).unwrap();
    good(&dir, "app", &["check"]);
    // Bez wpisu money nic nie pobiera jej po cichu.
    let text = read(&dir, "app");
    let without: String = text.lines().filter(|l| !l.starts_with("money = ")).map(|l| format!("{}\n", l)).collect();
    std::fs::write(app.join("sowa.toml"), &without).unwrap();
    fails(&app, "shop: używa money 0.1.0, a nie ma jej w sowa.toml; uruchom sowa add https://przyklad.invalid/money 0.1.0");
    add(&dir, "app", "money", "0.1.0");
    passes(&app, &["check"]);
}

// Nazwa zajęta w aplikacji: dopisana biblioteka dostaje inną, a shop dalej ją znajduje.
#[test]
fn add_when_the_name_is_taken() {
    let dir = remote("taken");
    std::fs::create_dir_all(dir.join("app/src/money")).unwrap();
    std::fs::write(dir.join("app/src/money/a.sowa"), "type Local = Int\n").unwrap();
    std::fs::write(dir.join("app/impl/main.impl.sowa"), APP_IMPL.replace("money.", "money_lib.")).unwrap();
    let said = add(&dir, "app", "shop", "0.1.0");
    assert!(said.contains("także money_lib 0.1.0") && read(&dir, "app").contains("name = \"money\" }"), "{}{}", said, read(&dir, "app"));
    assert_eq!(passes(&dir.join("app"), &["run"]), OUT);
}

#[test]
fn add_speaks_english() {
    let dir = remote("english");
    let shop = format!("{}shop", HOST);
    let said = good(&dir, "app", &["add", "--lang", "en", &shop]);
    assert!(said.contains("also money 0.1.0 from https://przyklad.invalid/money, because shop uses it"), "{}", said);
    release(&dir, "money", "1.0.0");
    bad(&dir, "app", &["add", "--lang", "en", &format!("{}money", HOST)], "shop uses money 0.1.0, and this command would change it to 1.0.0");
}

// Ostrzeżenie obejmuje też bibliotekę, której używa inna.
#[test]
fn add_warns_about_every_recent_version() {
    let dir = remote("recent");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let tag = |lib: &str, days: u64| git_at(&dir.join(lib), &["tag", "-f", "-a", "-m", "a", "v0.1.0", "v0.1.0"], now - days * 86_400 - 60);
    tag("money", 3);
    let shop = format!("{}shop", HOST);
    let said = good(&dir, "app", &["add", &shop]);
    assert!(said.contains("\nuwaga: wydane niedawno: money 0.1.0 (3 dni temu); "), "{}", said);
    std::fs::write(dir.join("app/sowa.toml"), toml("app", "", MAIN)).unwrap();
    tag("shop", 1);
    let said = good(&dir, "app", &["add", &shop]);
    assert!(said.contains("\nuwaga: wydane niedawno: shop 0.1.0 (1 dzień temu), money 0.1.0 (3 dni temu); "), "{}", said);
}

#[test]
fn versions_have_to_fit() {
    let dir = remote("versions");
    add(&dir, "shop", "money", "0.1.1");
    let said = good(&dir, "shop", &["review", "--base", "HEAD"]);
    assert!(said.contains("Wersja: 0.1.1 (ostatnia to 0.1.0), bo nie zmienia tego, co biblioteka obiecuje aplikacjom"), "{}", said);
    release(&dir, "shop", "0.1.1");
    release(&dir, "money", "1.0.0");
    // Aplikacja musi wtedy zmienić money razem z shop.
    add(&dir, "shop", "money", "1.0.0");
    let said = good(&dir, "shop", &["review", "--base", "HEAD"]);
    assert!(said.contains("Wersja: 0.1.2 (ostatnia to 0.1.1), bo może zepsuć aplikacje: money\n"), "{}", said);
    release(&dir, "shop", "0.1.2");
    cart(&dir);

    // Zgodna poprawka podnosi money sama, a starsza wersja już nie wystarcza.
    add(&dir, "app", "shop", "0.1.0");
    let old = read(&dir, "app");
    let said = add(&dir, "app", "shop", "0.1.1");
    assert!(said.contains("shop 0.1.0 → 0.1.1") && said.contains("także money 0.1.0 → 0.1.1"), "{}", said);
    passes(&dir.join("app"), &["test"]);
    let line = |text: &str, lib: &str| text.lines().find(|l| l.starts_with(lib)).unwrap().to_string();
    let now = read(&dir, "app");
    std::fs::write(dir.join("app/sowa.toml"), now.replace(&line(&now, "money"), &line(&old, "money"))).unwrap();
    fails(&dir.join("app"), "money: shop potrzebuje wersji 0.1.1 albo nowszej 0.x, a tu jest 0.1.0; uruchom sowa add https://przyklad.invalid/money 0.1.1");
    std::fs::write(dir.join("app/sowa.toml"), &now).unwrap();
    let money = format!("{}money", HOST);
    bad(&dir, "app", &["add", &money, "0.1.0"], "shop używa money 0.1.1, a to polecenie zmieniłoby ją na 0.1.0");
    // W górę podnosi razem z nią shop, który też jej używa.
    let said = add(&dir, "app", "money", "1.0.0");
    assert!(said.contains("także shop 0.1.1 → 0.1.2") && said.contains(", bo używa money"), "{}", said);
    passes(&dir.join("app"), &["test"]);
    std::fs::write(dir.join("app/sowa.toml"), &now).unwrap();

    // cart zostaje przy 0.x, więc nowy shop do niej nie pasuje.
    assert!(!add(&dir, "app", "cart", "0.1.0").contains("money 0.1"));
    bad(&dir, "app", &["add", &format!("{}shop", HOST), "0.1.2"], "cart używa money 0.1.0, a to polecenie zmieniłoby ją na 1.0.0");
    // Bez cart zmieniają się razem.
    let text = read(&dir, "app");
    std::fs::write(dir.join("app/sowa.toml"), text.replace(&format!("{}\n", line(&text, "cart")), "")).unwrap();
    let said = add(&dir, "app", "shop", "0.1.2");
    assert!(said.contains("także money 0.1.1 → 1.0.0"), "{}", said);
    passes(&dir.join("app"), &["test"]);
    // cart nie cofnie money. Te same dwie biblioteki wpisane ręcznie też do siebie nie pasują.
    bad(&dir, "app", &["add", &format!("{}cart", HOST)], "cart 0.1.0 potrzebuje money 0.1.0, a w sowa.toml jest 1.0.0");
    let both = read(&dir, "app").replace("\nmoney = ", &format!("\n{}\nmoney = ", line(&text, "cart")));
    std::fs::write(dir.join("app/sowa.toml"), both).unwrap();
    let out = online(&dir, "app", &["check"]);
    assert!(out.stderr.contains("i te wersje do siebie nie pasują; aplikacja ma jedną wersję biblioteki"), "{}", out.stderr);
}

// Gałąź to sprawa aplikacji: wystarcza każdej bibliotece, ale żadna nie może jej wydać u siebie.
#[test]
fn branch_only_in_the_app() {
    let dir = remote("branch");
    for lib in ["money", "shop"] {
        git(&dir.join(lib), &["branch", "-M", "main"]);
    }
    let (money, shop) = (format!("{}money", HOST), format!("{}shop", HOST));
    add(&dir, "app", "shop", "0.1.0");
    // 1.0.0 nie pasuje do shop, a ten sam kod z gałęzi tak: czy działa, powie sprawdzanie typów.
    release(&dir, "money", "1.0.0");
    bad(&dir, "app", &["add", &money], "shop używa money 0.1.0, a to polecenie zmieniłoby ją na 1.0.0");
    good(&dir, "app", &["add", &money, "--branch", "main"]);
    passes(&dir.join("app"), &["test"]);
    assert_eq!(passes(&dir.join("app"), &["run"]), OUT);
    // Dodanie shop jeszcze raz nie zamienia gałęzi na wydanie.
    let text = read(&dir, "app");
    add(&dir, "app", "shop", "0.1.0");
    assert!(read(&dir, "app") == text && text.contains("money\", branch = \"main\" }"), "{}", read(&dir, "app"));

    // Gałąź shop, która nie pasuje do nowego money, nie ma nowszej wersji do wyboru. Nowszy kod bierze człowiek.
    good(&dir, "app", &["add", &money, "0.1.0"]);
    good(&dir, "app", &["add", &shop, "--branch", "main"]);
    let advice = format!("shop używa money 0.1.0, a to polecenie zmieniłoby ją na 1.0.0; shop jest z gałęzi main, więc najpierw weź nowszy kod: sowa add {shop} --branch main albo wydaną wersję: sowa add {shop}\n");
    bad(&dir, "app", &["add", &money, "1.0.0"], &advice);
    std::fs::write(dir.join("app/sowa.toml"), text).unwrap();

    let want = format!("[libraries] money: biblioteka może używać tylko wydanych wersji innych bibliotek, a to gałąź main; uruchom sowa add {}", money);
    good(&dir, "shop", &["add", &money, "--branch", "main"]);
    let out = sowa(&dir.join("shop"), &["check"], b"");
    assert!(out.code == Some(1) && out.stderr.contains(&want) && !out.stderr.contains("uwaga"), "{}{}", out.text(), out.stderr);
    release(&dir, "shop", "0.1.1");
    bad(&dir, "app", &["add", &shop, "0.1.1"], &want);
    bad(&dir, "app", &["add", &shop, "--branch", "main"], &want);
}

#[test]
fn add_refuses_what_would_not_work() {
    let dir = remote("refuses");
    let shop = format!("{}shop", HOST);
    // Wpis, którego nie da się wczytać, nie przeszkadza w dodaniu innej biblioteki.
    let broken = "[libraries]\nstara = { git = \"https://przyklad.invalid/stara\", version = \"1.0.0\", hash = \"sha384-0\" }\n\n[resources]";
    std::fs::write(dir.join("app/sowa.toml"), toml("app", "", MAIN).replace("[resources]", broken)).unwrap();
    add(&dir, "app", "shop", "0.1.0");
    assert!(read(&dir, "app").contains("money = {"));
    std::fs::write(dir.join("app/sowa.toml"), toml("app", "", MAIN)).unwrap();
    std::fs::remove_dir_all(dir.join("app/.sowa")).unwrap();

    // Katalog obok biblioteki jest tylko u jej autora.
    std::fs::write(dir.join("shop/sowa.toml"), toml("shop", MONEY, "")).unwrap();
    release(&dir, "shop", "0.1.1");
    bad(&dir, "app", &["add", &shop, "0.1.1"], "biblioteka z gita może używać tylko bibliotek z gita, a ta jest w katalogu ../money");

    // W kółko: money 0.1.2 używa shop 0.1.0, a on używa money.
    std::fs::write(dir.join("money/sowa.toml"), toml("money", "", "")).unwrap();
    add(&dir, "money", "shop", "0.1.0");
    release(&dir, "money", "0.1.2");
    bad(&dir, "app", &["add", &format!("{}money", HOST), "0.1.2"], "biblioteki nie mogą używać się w kółko");

    // Autor money przesunął tag już po wydaniu shop.
    git(&dir.join("money"), &["tag", "-f", "v0.1.0", "v0.1.1"]);
    bad(&dir, "app", &["add", &shop, "0.1.0"], "wersja 0.1.0 z https://przyklad.invalid/money to nie ta, z którą powstało shop 0.1.0");
    // Aplikacja, która ma już przesuniętą wersję, też się o tym dowie.
    add(&dir, "app", "money", "0.1.0");
    bad(&dir, "app", &["add", &shop, "0.1.0"], "wersja 0.1.0 ma tu inny hash niż w sowa.toml biblioteki shop");
    assert!(!dir.join("app/.sowa/libs/shop-0.1.0").exists());
}

// ---------- sowa update ----------

// Podmienia fragment pliku w projekcie obok.
#[track_caller]
fn change(dir: &Path, file: &str, old: &str, new: &str) {
    let text = std::fs::read_to_string(dir.join(file)).unwrap();
    assert!(text.contains(old), "{}: brak {:?}", file, old);
    std::fs::write(dir.join(file), text.replace(old, new)).unwrap();
}

const LINE: &str = "\n  co się zmieniło: sowa review --base HEAD .sowa/libs/";
const TEST: &str = "czy program działa z nowymi wersjami: sowa test\n";

#[test]
fn update_takes_the_newest_compatible_versions() {
    let dir = remote("update");
    let app = dir.join("app");
    add(&dir, "app", "shop", "0.1.0");
    change(&dir, "app/sowa.toml", "\nmoney = ", "\n# ceny\nmoney = ");
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-q", "-m", "a"]);
    add(&dir, "shop", "money", "0.1.1");
    release(&dir, "shop", "0.1.2");
    // Numer porównuje się jako liczby, a niezgodna jest dopiero 1.0.0.
    for version in ["0.1.9", "0.2.0", "0.10.0", "1.0.0"] {
        release(&dir, "money", version);
    }
    let said = good(&dir, "app", &["update"]);
    let want = format!("shop 0.1.0 → 0.1.2 z {HOST}shop{LINE}shop-0.1.2\nmoney 0.1.0 → 0.10.0 z {HOST}money{LINE}money-0.10.0\n\
        nowsza, ale niezgodna: money 1.0.0 (jest 0.10.0); program może wymagać zmian: sowa add {HOST}money 1.0.0\n{TEST}");
    assert_eq!(said, want);
    assert!(read(&dir, "app").contains("\n# ceny\nmoney = "), "{}", read(&dir, "app"));
    passes(&app, &["test"]);
    let said = good(&dir, "app", &["review", "--base", "HEAD"]);
    assert!(said.contains(&format!("zmieniona biblioteka: {HOST}money 0.1.0  →  {HOST}money 0.10.0")), "{}", said);
    good(&dir, "app/.sowa/libs/money-0.10.0", &["review", "--base", "HEAD"]);

    // Drugi raz nie ma czego podnosić.
    let before = read(&dir, "app");
    let said = good(&dir, "app", &["update", "--lang", "en"]);
    let want = format!("no library has a newer compatible version\n\
        newer but not compatible: money 1.0.0 (now 0.10.0); the program may need changes: sowa add {HOST}money 1.0.0\n");
    assert_eq!(said, want);
    assert_eq!(read(&dir, "app"), before);
}

// Nowa funkcja w money nie wymaga nowego wydania shop, który money używa.
#[test]
fn new_function_does_not_need_new_releases() {
    let dir = remote("update-new-function");
    add(&dir, "app", "shop", "0.1.0");
    for (file, body) in [("money/src/money.sowa", ""), ("money/impl/money.impl.sowa", "  return Price(amount: 0, currency: Pln)\n")] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        std::fs::write(dir.join(file), format!("{}\nfn free() -> Price\n{}", text, body)).unwrap();
    }
    let said = passes(&dir.join("money"), &["review", "--base", "HEAD"]);
    assert!(said.ends_with("\nWersja: 0.1.2 (ostatnia to 0.1.1), bo daje aplikacjom więcej: free\n"), "{}", said);
    release(&dir, "money", "0.1.2");
    let said = good(&dir, "app", &["update"]);
    assert!(said.starts_with("money 0.1.0 → 0.1.2 ") && !said.contains("zostaje"), "{}", said);
    change(&dir, "app/impl/main.impl.sowa", "return \"pusta cena\"", "return \"pusta cena\" + money.show(money.free())");
    change(&dir, "app/src/main.sowa", "\"pusta cena\"", "\"pusta cena0 Pln\"");
    passes(&dir.join("app"), &["test"]);
}

// Nowa wersja, która nie pasuje, zostaje na boku i nie zatrzymuje pozostałych.
#[test]
fn update_keeps_what_does_not_fit() {
    let dir = remote("update-keeps");
    add(&dir, "app", "shop", "0.1.0");
    release(&dir, "money", "1.0.0");
    add(&dir, "shop", "money", "1.0.0");
    release(&dir, "shop", "0.1.1");
    let said = good(&dir, "app", &["update"]);
    let stays = format!("shop zostaje w wersji 0.1.0: shop 0.1.1 potrzebuje money 1.0.0, a ta wersja jest niezgodna z 0.1.1; program sam używa money, więc może wymagać zmian: sowa add {HOST}shop 0.1.1\n");
    assert!(said.starts_with("money 0.1.0 → 0.1.1 ") && said.contains(&stays), "{}", said);
    passes(&dir.join("app"), &["test"]);

    // Wersja z błędem.
    change(&dir, "money/impl/money.impl.sowa", "return len(s)", "return nieznana(s)");
    release(&dir, "money", "0.1.2");
    let before = read(&dir, "app");
    let said = good(&dir, "app", &["update"]);
    let broken = format!("money zostaje w wersji 0.1.1: {HOST}money 0.1.2 ma błędy:\n  impl/money.impl.sowa:9: ");
    assert!(said.contains(&broken) && said.contains(&stays) && !said.contains("sowa test"), "{}", said);
    assert_eq!(read(&dir, "app"), before);
}

// Nowe money nie działa ze starym shop, choć numer mówi, że powinno. Działa z nowym, a on potrzebuje już innej biblioteki.
#[test]
fn update_changes_libraries_together() {
    let dir = remote("update-together");
    add(&dir, "app", "shop", "0.1.0");
    for (path, text) in [("src/tools.sowa", "fn one() -> Int\n"), ("impl/tools.impl.sowa", "fn one() -> Int\n  return 1\n"), ("sowa.toml", &toml("tools", "", "")), (".gitignore", ".sowa/\n")] {
        let at = dir.join("tools").join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    git(&dir.join("tools"), &["init", "-q"]);
    release(&dir, "tools", "0.1.0");
    for file in ["money/src/money.sowa", "money/impl/money.impl.sowa"] {
        change(&dir, file, "fn scale(", "fn resize(");
    }
    change(&dir, "money/src/money.sowa", "example scale(", "example resize(");
    release(&dir, "money", "0.1.2");
    release(&dir, "money", "0.1.3");
    add(&dir, "shop", "money", "0.1.2");
    add(&dir, "shop", "tools", "0.1.0");
    change(&dir, "shop/impl/shop.impl.sowa", "money.scale(", "money.resize(");
    release(&dir, "shop", "0.1.1");
    let said = good(&dir, "app", &["update"]);
    let want = [format!("shop 0.1.0 → 0.1.1 z {HOST}shop\n"), format!("money 0.1.0 → 0.1.3 z {HOST}money\n"), format!("tools 0.1.0 z {HOST}tools, bo używa jej shop\n")];
    assert!(want.iter().all(|w| said.contains(w)) && !said.contains("zostaje"), "{}", said);
    passes(&dir.join("app"), &["test"]);
}

// Typy się zgadzają, ale shop woła money.scale z 0.5, a nowe money przyjmuje tylko liczby większe od 1.
#[test]
fn stricter_condition_blocks_a_library_that_breaks_it() {
    let dir = remote("stricter");
    add(&dir, "app", "shop", "0.1.0");
    let before = read(&dir, "app");
    for file in ["money/src/money.sowa", "money/impl/money.impl.sowa"] {
        change(&dir, file, "by: Float)", "by: Float(value > 1.0))");
    }
    change(&dir, "money/src/money.sowa", "0.5) == Price(amount: 2,", "2.0) == Price(amount: 8,");
    release(&dir, "money", "0.1.2");
    let why = ".sowa/libs/shop-0.1.0/impl/shop.impl.sowa:11: money.scale ma parametr by: Float(value > 1.0), a 0.5 nigdy nie pasuje";
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains(&format!("money zostaje w wersji 0.1.0: {}", why)) && !said.contains(" → "), "{}", said);
    bad(&dir, "app", &["add", &format!("{HOST}money"), "0.1.2"], why);
    assert_eq!(read(&dir, "app"), before);

    // Ten sam błąd w nowej wersji shop.
    add(&dir, "shop", "money", "0.1.2");
    release(&dir, "shop", "0.1.1");
    bad(&dir, "app", &["add", &format!("{HOST}shop"), "0.1.1"], &format!("{HOST}shop 0.1.1 ma błędy:\n  impl/shop.impl.sowa:11: money.scale ma parametr by"));

    // Poprawiony shop podnosi się razem z money.
    change(&dir, "shop/impl/shop.impl.sowa", "0.5)", "1.5)");
    release(&dir, "shop", "0.1.2");
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains("shop 0.1.0 → 0.1.2 ") && said.contains("money 0.1.0 → 0.1.2 ") && !said.contains("zostaje"), "{}", said);
    passes(&dir.join("app"), &["check"]);
}

// Aplikacja używa shop i cart, a money tylko przez nie.
fn two_users(name: &str) -> PathBuf {
    let dir = remote(name);
    cart(&dir);
    std::fs::write(dir.join("app/src/main.sowa"), "fn main(terminal: Terminal)\n").unwrap();
    let code = "fn main(terminal: Terminal)\n  match shop.item(\"x\", \"ab\")\n    shop.Item i => terminal.write(i.name + cart.zero() + \"\\n\")\n    _ => terminal.write(\"nic\\n\")\n";
    std::fs::write(dir.join("app/impl/main.impl.sowa"), code).unwrap();
    add(&dir, "app", "shop", "0.1.0");
    add(&dir, "app", "cart", "0.1.0");
    assert_eq!(passes(&dir.join("app"), &["run"]), "x0 Pln\n");
    dir
}

// Wydaje money `version` z inną nazwą funkcji scale i te biblioteki, które już jej używają.
fn renamed(dir: &Path, old: &str, new: &str, version: &str, users: &[(&str, &str)]) {
    for file in ["money/src/money.sowa", "money/impl/money.impl.sowa"] {
        change(dir, file, &format!("fn {}(", old), &format!("fn {}(", new));
    }
    change(dir, "money/src/money.sowa", &format!("example {}(", old), &format!("example {}(", new));
    release(dir, "money", version);
    for (lib, lib_version) in users {
        add(dir, lib, "money", version);
        change(dir, &format!("{}/impl/{}.impl.sowa", lib, lib), &format!("money.{}(", old), &format!("money.{}(", new));
        release(dir, lib, lib_version);
    }
}

// Żadnej z trzech bibliotek nie da się podnieść osobno, bo nowe money psuje stare shop i stare cart.
#[test]
fn libraries_that_block_each_other_change_together() {
    let dir = two_users("block");
    let app = dir.join("app");
    let first = read(&dir, "app");
    // Numer mówi, że wersje są zgodne, ale typy się nie zgadzają.
    renamed(&dir, "scale", "resize", "0.1.2", &[("shop", "0.1.1"), ("cart", "0.1.1")]);
    let said = good(&dir, "app", &["update"]);
    let want = [format!("shop 0.1.0 → 0.1.1 z {HOST}shop\n"), format!("cart 0.1.0 → 0.1.1 z {HOST}cart\n"), format!("money 0.1.0 → 0.1.2 z {HOST}money\n")];
    assert!(want.iter().all(|w| said.contains(w)) && !said.contains("zostaje"), "{}", said);
    assert_eq!(passes(&app, &["run"]), "x0 Pln\n");

    // To samo z sowa add: mówi, co zmienia poza biblioteką z polecenia i dlaczego.
    for (lib, also) in [("shop", "cart"), ("cart", "shop")] {
        std::fs::write(app.join("sowa.toml"), &first).unwrap();
        let said = add(&dir, "app", lib, "0.1.1");
        let want = [format!("{lib} 0.1.0 → 0.1.1 z {HOST}{lib}"), format!("\ntakże {also} 0.1.0 → 0.1.1 z {HOST}{also}, bo używa money"), format!("\ntakże money 0.1.0 → 0.1.2 z {HOST}money, bo używa jej {lib}")];
        assert!(want.iter().all(|w| said.contains(w)), "{}", said);
        passes(&app, &["check"]);
    }

    // Nowa pierwsza liczba: program nie woła money, więc sowa update zmienia ją razem z tymi, które ją wołają.
    renamed(&dir, "resize", "rescale", "1.0.0", &[("shop", "0.1.2"), ("cart", "0.1.2")]);
    let second = read(&dir, "app");
    let said = good(&dir, "app", &["update", "--lang", "en"]);
    assert!(said.contains(&format!("money 0.1.2 → 1.0.0 from {HOST}money, because ")) && !said.contains("stays") && !said.contains("not compatible"), "{}", said);
    assert!(said.contains("shop 0.1.1 → 0.1.2") && said.contains("cart 0.1.1 → 0.1.2"), "{}", said);
    assert_eq!(passes(&app, &["run"]), "x0 Pln\n");

    // Gdy woła ją sam, decyduje człowiek.
    std::fs::write(app.join("sowa.toml"), &second).unwrap();
    change(&dir, "app/impl/main.impl.sowa", "nic\\n\"", "nic\\n\" + money.show(money.Price(amount: 0, currency: money.Pln))");
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains("program sam używa money, więc może wymagać zmian: sowa add ") && !said.contains(" → "), "{}", said);
    assert_eq!(read(&dir, "app"), second);
    add(&dir, "app", "shop", "0.1.2");
    passes(&app, &["check"]);
}

// Nowy shop wymaga money 1.0.0, a jest już 1.0.1. Zepsute 0.1.2 jest wtedy starsze niż to, co wpisał shop.
#[test]
fn update_goes_to_the_newest_version_at_once() {
    let dir = two_users("at-once");
    change(&dir, "money/impl/money.impl.sowa", "return len(s)", "return nieznana(s)");
    release(&dir, "money", "0.1.2");
    change(&dir, "money/impl/money.impl.sowa", "return nieznana(s)", "return len(s)");
    renamed(&dir, "scale", "resize", "1.0.0", &[("shop", "0.1.1"), ("cart", "0.1.1")]);
    release(&dir, "money", "1.0.1");
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains(&format!("money 0.1.0 → 1.0.1 z {HOST}money, bo używa jej ")) && !said.contains("używa jej \n"), "{}", said);
    assert!(!said.contains("zostaje") && !said.contains("niezgodna"), "{}", said);
    assert_eq!(passes(&dir.join("app"), &["run"]), "x0 Pln\n");
    assert_eq!(good(&dir, "app", &["update"]), "żadna biblioteka nie ma nowszej zgodnej wersji\n");
}

#[test]
fn library_without_a_fitting_version_still_blocks() {
    let dir = two_users("still-blocks");
    let app = dir.join("app");
    renamed(&dir, "scale", "resize", "1.0.0", &[("shop", "0.1.1")]);
    let shop = format!("{HOST}shop");
    let blocked = "cart używa money 0.1.0, a to polecenie zmieniłoby ją na 1.0.0; najnowsza zgodna wersja cart z nią nie działa";
    bad(&dir, "app", &["add", &shop], blocked);
    // Nowsze cart jest, ale ma błąd.
    let code = std::fs::read_to_string(dir.join("cart/impl/cart.impl.sowa")).unwrap();
    change(&dir, "cart/impl/cart.impl.sowa", "money.scale(", "money.nieznana(");
    add(&dir, "cart", "money", "1.0.0");
    release(&dir, "cart", "0.1.1");
    bad(&dir, "app", &["add", &shop], &format!("{blocked}\n{HOST}cart 0.1.1 ma błędy:\n  impl/cart.impl.sowa:2: "));
    let before = read(&dir, "app");
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains("shop zostaje w wersji 0.1.0: cart używa money 0.1.0") && said.contains("money 0.1.0 → 0.1.1"), "{}", said);
    assert_ne!(read(&dir, "app"), before);
    passes(&app, &["check"]);

    // Biblioteki z katalogu nikt nie podniesie za człowieka.
    std::fs::write(dir.join("cart/impl/cart.impl.sowa"), code).unwrap();
    std::fs::write(dir.join("cart/sowa.toml"), toml("cart", "", "")).unwrap();
    add(&dir, "cart", "money", "0.1.0");
    let text: String = read(&dir, "app").lines().map(|l| if l.starts_with("cart = ") { "cart = { path = \"../cart\" }\n".to_string() } else { format!("{}\n", l) }).collect();
    std::fs::write(app.join("sowa.toml"), text).unwrap();
    bad(&dir, "app", &["add", &shop], &format!("cart używa money 0.1.0, a to polecenie zmieniłoby ją na 1.0.0; najpierw uruchom sowa add {HOST}money 1.0.0 ../cart"));
}

#[test]
fn update_leaves_the_rest_alone() {
    let dir = remote("update-rest");
    let app = dir.join("app");
    assert_eq!(good(&dir, "app", &["update"]), "w sowa.toml nie ma bibliotek z gita\n");
    // Gałąź zmienia tylko polecenie, które ją wpisało.
    git(&dir.join("money"), &["branch", "-M", "main"]);
    good(&dir, "app", &["add", &format!("{}money", HOST), "--branch", "main"]);
    add(&dir, "app", "shop", "0.1.0");
    let before = read(&dir, "app");
    let said = good(&dir, "app", &["update"]);
    assert_eq!(said, format!("żadna biblioteka nie ma nowszej zgodnej wersji\nmoney jest z gałęzi main; nowszy kod: sowa add {HOST}money --branch main\n"));
    assert_eq!(read(&dir, "app"), before);

    // Dzisiejsze wydanie ma to samo ostrzeżenie co przy sowa add.
    change(&dir, "shop/src/shop.sowa", "type Failure", "// nowe\ntype Failure");
    release(&dir, "shop", "0.1.1");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    git_at(&dir.join("shop"), &["tag", "-f", "-a", "-m", "a", "v0.1.1", "v0.1.1"], now - 86_400 - 60);
    let said = good(&dir, "app", &["update"]);
    assert!(said.contains(&format!("{TEST}uwaga: wydane niedawno: shop 0.1.1 (1 dzień temu); ")), "{}", said);

    // Bez listy wersji choć jednej biblioteki nic się nie zmienia, także w pozostałych.
    change(&dir, "app/sowa.toml", "przyklad.invalid/money\", branch = \"main\"", "przyklad.invalid/money\", branch = \"main\", x = 1");
    bad(&dir, "app", &["update"], "[libraries] money: biblioteka z gałęzi ma wpis");
    change(&dir, "app/sowa.toml", ", x = 1", "");
    release(&dir, "shop", "0.1.2");
    std::fs::rename(dir.join("shop"), dir.join("sklep")).unwrap();
    bad(&dir, "app", &["update"], &format!("nie da się pobrać listy wersji z {HOST}shop"));

    for args in [&["update", "money"][..], &["update", "--all"], &["update", ".", "."]] {
        let out = sowa(&app, args, b"");
        assert!(out.code == Some(2) && out.stderr == "użycie: sowa update [KATALOG]; jedną bibliotekę zmienia sowa add ADRES [WERSJA]\n", "{:?}: {}{}", args, out.text(), out.stderr);
    }
}
