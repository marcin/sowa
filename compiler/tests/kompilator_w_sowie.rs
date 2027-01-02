// Kompilator napisany w Sowie (compiler-sowa/) musi robić to samo co ten w Ruście: zbudować sam siebie
// i przykłady, z tym samym plikiem programu co do bajtu i z tymi samymi komunikatami.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RUST: &str = env!("CARGO_BIN_EXE_sowa");

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn run(program: &Path, args: &[&str], dir: &Path) -> Output {
    Command::new(program).args(args).current_dir(dir).output().unwrap_or_else(|e| panic!("{}: {e}", program.display()))
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn sprawdzenie_i_przyklady() {
    for command in ["check", "test"] {
        let o = run(Path::new(RUST), &[command, "compiler-sowa"], &repo());
        assert!(o.status.success(), "sowa {command} compiler-sowa:\n{}", text(&o));
    }
}

#[path = "wspolne/background.rs"]
mod background;
#[path = "wspolne/directories.rs"]
mod directories;
#[path = "wspolne/dropped.rs"]
mod dropped;
#[path = "wspolne/fields.rs"]
mod fields;
#[path = "wspolne/html.rs"]
mod html;
#[path = "wspolne/http.rs"]
mod http;
#[path = "wspolne/lambdas.rs"]
mod lambdas;
#[path = "wspolne/literaly.rs"]
mod literaly;
#[path = "wspolne/lost.rs"]
mod lost;
#[path = "wspolne/nested.rs"]
mod nested;
#[path = "wspolne/only.rs"]
mod only;
#[path = "wspolne/short_names.rs"]
mod short_names;
#[path = "wspolne/stored.rs"]
mod stored;
#[path = "wspolne/transakcje.rs"]
mod transakcje;
#[path = "wspolne/tried.rs"]
mod tried;
#[path = "wspolne/variants.rs"]
mod variants;
#[path = "wspolne/watki.rs"]
mod watki;

// Własny generator kodu działa na razie tylko na macOS na Apple Silicon.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod bootstrap {
    use super::*;
    use std::fs;

    // Z .sowa/ tylko biblioteki z gita.
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
            if entry.file_name() == ".sowa" {
                let libs = entry.path().join("libs");
                if libs.is_dir() {
                    copy(&libs, &to.join(".sowa/libs"));
                }
                continue;
            }
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    // Projekty w katalogu i w jego grupach, np. examples/hello i examples/oi/skates. Do środka projektu nie zagląda,
    // bo w .sowa/libs/ są biblioteki.
    fn projects(dir: &Path, folder: &str) -> Vec<String> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir.join(folder)).unwrap().map(|e| e.unwrap()) {
            let path = format!("{folder}/{}", entry.file_name().to_str().unwrap());
            if entry.path().join("sowa.toml").is_file() {
                out.push(path);
            } else if entry.file_type().unwrap().is_dir() {
                out.extend(projects(dir, &path));
            }
        }
        out
    }

    fn write(dir: &Path, project: &str, files: &[(&str, &str)]) {
        for (path, content) in files {
            let file = dir.join(project).join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
    }

    fn write_all(dir: &Path, project: &str, files: &super::nested::Files) {
        let files: Vec<(&str, &str)> = files.iter().map(|(p, text)| (&p[..], &text[..])).collect();
        write(dir, project, &files);
    }

    // Komunikaty muszą być takie same w obu językach.
    const LANGUAGES: [&str; 2] = ["en", "pl"];

    // Buduje projekt i oddaje program (albo nic, gdy się nie zbudował), kod i komunikaty.
    fn build(compiler: &Path, project: &str, lang: &str, dir: &Path) -> (Option<Vec<u8>>, Option<i32>, String) {
        let app = dir.join(project).join(".sowa/app");
        let _ = fs::remove_file(&app);
        let o = run(compiler, &["build", "--native", "--lang", lang, project], dir);
        (fs::read(&app).ok(), o.status.code(), String::from_utf8_lossy(&o.stderr).into_owned())
    }

    // Kod wyjścia i komunikaty z check.
    fn check(compiler: &Path, project: &str, lang: &str, dir: &Path) -> (Option<i32>, String) {
        let o = run(compiler, &["check", "--lang", lang, project], dir);
        (o.status.code(), text(&o))
    }

    // Oba kompilatory mają powiedzieć to samo. Oddaje, czy projekt ma błąd.
    fn same_check(sowa: &Path, project: &str, lang: &str, dir: &Path) -> bool {
        let want = check(Path::new(RUST), project, lang, dir);
        let got = check(sowa, project, lang, dir);
        assert_eq!(got.0, want.0, "{project}: kod wyjścia\n{}", got.1);
        assert_eq!(got.1, want.1, "{project}: komunikaty");
        let polish = want.1.lines().find(|l| lang == "en" && l.contains(|c| "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".contains(c)));
        assert!(polish.is_none(), "{project}: polski tekst w angielskim komunikacie: {}", polish.unwrap());
        want.0 != Some(0)
    }

    #[test]
    fn buduje_sam_siebie_i_przyklady() {
        let dir = std::env::temp_dir().join(format!("sowa-bootstrap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy(&repo().join("compiler-sowa"), &dir.join("compiler-sowa"));
        copy(&repo().join("examples"), &dir.join("examples"));
        // Duże programy z osobnych repozytoriów, np. SOWA_PROJEKTY=$HOME/doom:$HOME/tasman
        for p in std::env::split_paths(&std::env::var_os("SOWA_PROJEKTY").unwrap_or_default()).filter(|p| !p.as_os_str().is_empty()) {
            assert!(p.join("sowa.toml").is_file(), "SOWA_PROJEKTY: w {} nie ma sowa.toml", p.display());
            copy(&p, &dir.join("examples").join(p.file_name().unwrap()));
        }
        write(&dir, "examples", LOCAL_LIBRARY);
        // `try` w lambdzie z db.transaction kończy ją inaczej niż w funkcji.
        write(&dir, "examples/tried", super::tried::PROJECT);
        for (name, files) in super::nested::right() {
            write_all(&dir, &format!("examples/{name}"), &files);
        }
        for (name, files, _) in super::directories::right().into_iter().chain(super::short_names::right()) {
            write_all(&dir, &format!("examples/{name}"), &files);
        }
        let templates = dir.join("compiler-sowa/impl/templates");
        fs::create_dir_all(&templates).unwrap();
        let o = run(Path::new(RUST), &["dump", "template", "compiler-sowa/impl/templates"], &dir);
        assert!(o.status.success(), "sowa dump template:\n{}", text(&o));

        // Etap 1 buduje kompilator w Ruście, a etap 2 etap 1. Gdy są równe, każdy następny też będzie taki sam.
        let (first, _, said) = build(Path::new(RUST), "compiler-sowa", "pl", &dir);
        let first = first.unwrap_or_else(|| panic!("etap 1 się nie zbudował:\n{said}"));
        let sowa = dir.join("etap1");
        fs::copy(dir.join("compiler-sowa/.sowa/app"), &sowa).unwrap();
        let (second, _, said) = build(&sowa, "compiler-sowa", "pl", &dir);
        let second = second.unwrap_or_else(|| panic!("etap 2 się nie zbudował:\n{said}"));
        assert!(first == second, "etapy 1 i 2 się różnią");

        let mut examples = projects(&dir, "examples");
        examples.sort();
        assert!(!examples.is_empty());
        // Brakujące biblioteki z gita pobiera tylko kompilator w Ruście i wypisuje to raz.
        for e in &examples {
            check(Path::new(RUST), e, "pl", &dir);
        }
        for (e, lang) in examples.iter().flat_map(|e| LANGUAGES.map(|l| (e, l))) {
            // Bibliotek w Ruście kompilator w Sowie nie dołącza, ale sprawdza je i mówi to samo.
            if e == "examples/pack" {
                assert_eq!(check(&sowa, e, lang, &dir), check(Path::new(RUST), e, lang, &dir), "{e}: check");
                let (_, code, said) = build(&sowa, e, lang, &dir);
                let why = match lang {
                    "pl" => "biblioteka gzip jest w Ruście, a ten kompilator jej nie dołączy",
                    _ => "library gzip is in Rust, and this compiler cannot add it",
                };
                assert!(code == Some(1) && said.contains(why), "{e}: {said}");
                continue;
            }
            let want = build(Path::new(RUST), e, lang, &dir);
            let got = build(&sowa, e, lang, &dir);
            assert_eq!(got.1, want.1, "{e}: kod wyjścia\n{}", got.2);
            assert_eq!(got.2, want.2, "{e}: komunikaty");
            assert!(got.0 == want.0, "{e}: inny plik programu");
            // Biblioteka nie ma programu, więc porównać można tylko sprawdzenie.
            if want.0.is_none() {
                let want = check(Path::new(RUST), e, lang, &dir);
                assert!(want.0 == Some(0), "{e}: przykład ma błąd, więc nie ma czego porównać\n{}", want.1);
                assert_eq!(check(&sowa, e, lang, &dir), want, "{e}: check");
            }
        }
        // [program] trafia do nagłówka danych programu, także max_request_seconds przy serwerze.
        // Literały w liście na kilka rodzajów liczb mają ten sam typ w obu kompilatorach.
        // Każda wartość w html"..." ma w obu to samo miejsce, a w złym miejscu ten sam błąd.
        let (right, (wrong, _)) = (super::html::right(), super::html::wrong());
        let right = [("sowa.toml", TOML), ("src/main.sowa", super::html::SPEC), ("impl/main.impl.sowa", &*right)];
        let wrong = [("sowa.toml", TOML), ("src/main.sowa", super::html::SPEC), ("impl/main.impl.sowa", &*wrong)];
        let (fields_right, fields_wrong) = (format!("{CODE}\n{}", super::fields::RIGHT), format!("{CODE}\n{}", super::fields::WRONG));
        let fields_right = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*fields_right)];
        let fields_wrong = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*fields_wrong)];
        let (stored_right, stored_wrong) = (format!("{CODE}\n{}", super::stored::RIGHT), format!("{CODE}\n{}", super::stored::WRONG));
        let (lost_right, lost_wrong) = (format!("{CODE}\n{}", super::lost::RIGHT), format!("{CODE}\n{}", super::lost::WRONG));
        let lost_right = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*lost_right)];
        let lost_wrong = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*lost_wrong)];
        let (variants_right, variants_wrong) = (format!("{CODE}\n{}", super::variants::RIGHT), format!("{CODE}\n{}", super::variants::WRONG));
        let variants_right = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*variants_right)];
        let variants_wrong = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*variants_wrong)];
        let stored_right = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*stored_right)];
        let stored_wrong = [("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &*stored_wrong)];
        for (name, files) in LIMITS.iter().copied().chain([("literaly", super::literaly::PROJECT), ("html-dobre", &right), ("min-max", MIN_MAX), ("pola-dobre", &fields_right), ("try-dobre", &stored_right), ("rekord-dobre", &lost_right), ("pola-wariantow-dobre", &variants_right), ("literaly-wariantow", super::variants::LITERALS), ("http-dobre", super::http::GOOD), ("tlo-dobre", super::background::GOOD)]) {
            write(&dir, name, files);
            for lang in LANGUAGES {
                let want = build(Path::new(RUST), name, lang, &dir);
                let got = build(&sowa, name, lang, &dir);
                assert!(want.0.is_some(), "{name}: {}", want.2);
                assert_eq!((got.1, got.2), (want.1, want.2), "{name}");
                assert!(got.0 == want.0, "{name}: inny plik programu");
            }
        }
        for (name, files) in BROKEN.iter().copied().chain([("html-zle", &wrong[..]), ("pola-zle", &fields_wrong), ("try-zle", &stored_wrong), ("rekord-zle", &lost_wrong), ("pola-wariantow-zle", &variants_wrong), ("tlo-zle", super::background::BAD)]) {
            write(&dir, name, files);
            for lang in LANGUAGES {
                let failed = same_check(&sowa, name, lang, &dir);
                assert!(failed, "{name}: ten projekt ma mieć błąd");
            }
        }
        for (name, program) in super::dropped::WRONG {
            write(&dir, name, &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", &format!("{CODE}\n{program}"))]);
            for lang in LANGUAGES {
                assert!(same_check(&sowa, name, lang, &dir), "{name}: ten projekt ma mieć błąd");
            }
        }
        write(&dir, "biblioteka-z-galezi", BRANCH);
        for lang in LANGUAGES {
            let failed = same_check(&sowa, "biblioteka-z-galezi", lang, &dir);
            let want = build(Path::new(RUST), "biblioteka-z-galezi", lang, &dir);
            assert!(!failed && want.0.is_none() && want.1 == Some(1), "{}", want.2);
            assert_eq!(build(&sowa, "biblioteka-z-galezi", lang, &dir), want);
        }
        for (name, files) in super::nested::wrong() {
            write_all(&dir, name, &files);
            // W .sowa/libs/ też: biblioteka w aplikacji dostaje jej wersje innych bibliotek.
            let inside = files.iter().filter_map(|(p, _)| p.strip_suffix("/sowa.toml"));
            for (project, lang) in inside.flat_map(|p| LANGUAGES.map(|l| (p, l))) {
                let failed = same_check(&sowa, &format!("{name}/{project}"), lang, &dir);
                assert!(failed || project != "app", "{name}: aplikacja ma mieć błąd");
            }
        }
        for (name, files, _) in super::directories::wrong() {
            write_all(&dir, &format!("dirs/{name}"), &files);
            for lang in LANGUAGES {
                let failed = same_check(&sowa, &format!("dirs/{name}"), lang, &dir);
                assert!(failed, "{name}: ten projekt ma mieć błąd");
            }
        }
        for (name, files, _) in super::short_names::wrong() {
            write_all(&dir, &format!("short/{name}"), &files);
            for lang in LANGUAGES {
                let failed = same_check(&sowa, &format!("short/{name}"), lang, &dir);
                assert!(failed, "{name}: ten projekt ma mieć błąd");
            }
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    // Biblioteka w Sowie z katalogu obok: typ, błąd i funkcja użyte w aplikacji.
    const LOCAL_LIBRARY: &[(&str, &str)] = &[
        ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
        ("lib/src/lib.sowa", "type Size = Small | Big\ntype SizeError = Negative\n\nfn size(n: Int) -> Size | SizeError\n"),
        ("lib/impl/lib.impl.sowa", "fn size(n: Int) -> Size | SizeError\n  if n < 0\n    return Negative\n  return limit(n)\n\nfn limit(n: Int) -> Size\n  if n < 10\n    return Small\n  return Big\n"),
        ("lib_app/sowa.toml", "[project]\nname = \"lib_app\"\n\n[libraries]\nlib = { path = \"../lib\" }\n"),
        ("lib_app/src/main.sowa", "fn main(terminal: Terminal)\n"),
        ("lib_app/impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(name(12) + name(-1) + \"\\n\")\n\nfn name(n: Int) -> String\n  match lib.size(n)\n    lib.Negative => return \"ujemna\"\n    lib.Size s => return to_string(s)\n"),
    ];

    const TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
    const LIBRARY: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { path = \"lib\" }\n";
    const SPEC: &str = "fn main(terminal: Terminal)\n";
    const CODE: &str = "fn main(terminal: Terminal)\n  terminal.write(\"\")\n";

    // Biblioteka w Ruście ze wszystkim, czego nie może mieć.
    const RUST_SPEC: &str = "type Kind = Good | Bad(code: Int)\ntype Err = Big | Small\ntype P\n  x: Int\n\nfn a(xs: List<Int>) -> Int\nfn b(x: Int)\nfn c(x: Int) -> Int | Bad\nfn d(x: Int) -> Int | String\nfn e(x: Int, h: Http) -> P\nfn f(x: Float(value >= 0.5)) -> Float(value >= 0.25) | Err\nfn g(x: Int) -> Err\nfn h(x: Kind) -> Int | Kind\nfn i(x: Nope) -> Int\nfn dup(x: Int, x: Int) -> Int\n";
    const RUST_ENTRIES: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib/\" }\nlib = { rust = \"lib\" }\nq = { path = \"lib\", name = \"lib\" }\ns = { rust = \"s\" }\nx = { rust = \"lib\" }\ny = { rust = \"lib\", path = \"lib\" }\n";

    const TOKEN_TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nrnd = { type = \"Random\" }\n";
    const WEB_MAIN: &str = "fn main(terminal: Terminal, web: Server)\n";
    const WEB_MAIN_CODE: &str = "fn main(terminal: Terminal, web: Server)\n  terminal.write(\"\")\n";
    const LIMITS: &[(&str, &[(&str, &str)])] = &[
        (
            "request-body-bytes",
            &[
                ("sowa.toml", WEB_TOML),
                ("src/web.sowa", "type Request\n  body: Upload\n\ntype Upload = Bytes(len(value) > 0)\n\ntype Response = Ok(body: File) | Accepted\n\nfn main(web: Server)\n\nfn handle(req: Request) -> Response\n"),
                ("impl/web.impl.sowa", "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  if at(req.body, 0) == 0\n    return Accepted\n  return Ok(body: File(name: \"a.bin\", content: req.body))\n"),
            ],
        ),
        ("lambda-dobre", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", super::lambdas::RIGHT)]),
        (
            "limity",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[program]\nmax_seconds = 10\nmax_memory_mb = 1000000000\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
            ],
        ),
        (
            "limit-zapytania",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nweb = { type = \"Server\" }\n\n[program]\nmax_request_seconds = 3\n"),
                ("src/main.sowa", "fn main(terminal: Terminal, web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal, web: Server)\n  terminal.write(\"\")\n"),
            ],
        ),
        // processes i log = false też idą do nagłówka, za limitami.
        ("procesy", &[("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nweb = { type = \"Server\", processes = 4, log = false }\n"), ("src/main.sowa", WEB_MAIN), ("impl/main.impl.sowa", WEB_MAIN_CODE)]),
        ("jeden-proces", &[("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nweb = { type = \"Server\", processes = 1, log = true }\n"), ("src/main.sowa", WEB_MAIN), ("impl/main.impl.sowa", WEB_MAIN_CODE)]),
        ("limit-tresci", &[("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nweb = { type = \"Server\", max_body_mb = 20 }\n"), ("src/main.sowa", WEB_MAIN), ("impl/main.impl.sowa", WEB_MAIN_CODE)]),
        (
            "bez-logu-z-limitem",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\nweb = { type = \"Server\", log = false }\n\n[program]\nmax_seconds = 10\n"),
                ("src/main.sowa", WEB_MAIN),
                ("impl/main.impl.sowa", WEB_MAIN_CODE),
            ],
        ),
        (
            "klucz",
            &[
                ("sowa.toml", TOKEN_TOML),
                ("src/main.sowa", "fn main(terminal: Terminal, rnd: Random)\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal, rnd: Random)\n  terminal.write(rnd.token() + to_string(len(rnd.token())))\n"),
            ],
        ),
        (
            "zegar",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n"),
                ("src/main.sowa", "fn main(terminal: Terminal, clock: Clock)\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal, clock: Clock)\n  terminal.write(to_string(clock.utc()) + to_string(clock.utc().year))\n  start = clock.elapsed_ms()\n  terminal.write(to_string(round(clock.elapsed_ms() - start, 3)))\n"),
            ],
        ),
        (
            "password",
            &[
                ("sowa.toml", TOKEN_TOML),
                ("src/main.sowa", "fn save(hash: String) -> String\nfn main(terminal: Terminal, rnd: Random)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn save(hash: String) -> String\n  return hash\n\nfn main(terminal: Terminal, rnd: Random)\n  hash = password_hash(\"a\", rnd.token())\n  \
                     terminal.write(save(hash) + to_string(password_matches(\"a\", hash)) + join([\"b\"].map(x => password_hash(x, rnd.token())), \"\"))\n",
                ),
            ],
        ),
        // Liczenie skrótu to w serwerze czekanie, więc zapis po nim jest inny niż zwykły.
        (
            "password-server",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Db\", url = \"memory\" }\nrnd = { type = \"Random\" }\nweb = { type = \"Server\" }\n"),
                ("src/main.sowa", "type Request\n  body: String\n\ntype Response = Ok(body: Int)\n\nfn handle(req: Request, db: Db, rnd: Random) -> Response\nfn main(db: Db, rnd: Random, web: Server)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn handle(req: Request, db: Db, rnd: Random) -> Response\n  old = db.get<Int>(\"docs\", key: \"k\") as Int or 0\n  hash = password_hash(req.body, rnd.token())\n  \
                     db.save(\"docs\", key: \"k\", value: old + len(hash))\n  return Ok(body: old)\n\nfn main(db: Db, rnd: Random, web: Server)\n  web.serve(req => handle(req, db, rnd))\n",
                ),
            ],
        ),
        // Typ z `is` w warunku innego typu: każde miejsce użycia ma w danych programu własny opis.
        (
            "typ-w-warunku",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "type Size = Int(value >= 1 && value <= 9 && value % 2 == 1)\ntype Table\n  rows: Int\n  cols: Int\ntype Square = Table(value.rows == value.cols && value.rows is Size)\n\nfn main(terminal: Terminal)\nfn square(size: Size) -> Square(value.rows == size) | Int\nfn area(square: Square) -> Int\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  match square(3)\n    Square s => terminal.write(to_string(area(s)) + \"\\n\")\n    Int n => terminal.write(to_string(n))\n\nfn square(size: Size) -> Square(value.rows == size) | Int\n  t = Table(rows: size, cols: size)\n  if t is Square\n    return t\n  return 0\n\nfn area(square: Square) -> Int\n  return square.rows * square.cols\n",
                ),
            ],
        ),
        // Zmienna value obok typu z warunkiem.
        (
            "value-obok-typu",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "type Small = Int(value >= 0 && value <= 9)\ntype Names = List<String>(len(value) > 0)\n\nfn main(terminal: Terminal)\nfn first(names: Names) -> String(len(value) > 0) | NoValue\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  value = 7 as Small or 1\n  terminal.write(to_string(own(value)) + \"\\n\")\n  match first([\"długie imię na początku\", \"b\"])\n    String s => terminal.write(s + \"\\n\")\n    NoValue => terminal.write(\"brak\\n\")\n\nfn own(start: Small) -> Int\n  var sum = start\n  for n in [start, 2].filter(n => n is Int(value > 1 && value < 9))\n    sum = sum + n\n  return sum\n\nfn first(names: Names) -> String(len(value) > 0) | NoValue\n  value = at(names, 0) as String(len(value) > 0) or return NoValue\n  return value\n",
                ),
            ],
        ),
        ("pominiete", DROPPED),
        ("sha256", SHA256),
    ];
    // Programy, które natywny.rs uruchamia.
    const DROPPED: &[(&str, &str)] = &[
        ("sowa.toml", include_str!("natywny/dropped_values/sowa.toml")),
        ("src/main.sowa", include_str!("natywny/dropped_values/src/main.sowa")),
        ("impl/main.impl.sowa", include_str!("natywny/dropped_values/impl/main.impl.sowa")),
    ];
    const SHA256: &[(&str, &str)] = &[
        ("sowa.toml", include_str!("natywny/sha256/sowa.toml")),
        ("src/main.sowa", include_str!("natywny/sha256/src/main.sowa")),
        ("impl/main.impl.sowa", include_str!("natywny/sha256/impl/main.impl.sowa")),
    ];
    const MIN_MAX: &[(&str, &str)] = &[
        ("sowa.toml", include_str!("natywny/mniejsza_i_wieksza/sowa.toml")),
        ("src/main.sowa", include_str!("natywny/mniejsza_i_wieksza/src/main.sowa")),
        ("impl/main.impl.sowa", include_str!("natywny/mniejsza_i_wieksza/impl/main.impl.sowa")),
    ];
    const LIMITS_TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[test]\ncases = 0\n\n[program]\nmax_second = 1\nmax_seconds = 0\nmax_memory_mb = \"1\"\nmax_memory_mb = 1000000001\nmax_request_seconds = 2\n";

    // Projekty z błędem: nazwa i pliki.
    // Zła lista w only, only w [resources.test] i literówki w polach.
    const ONLY_TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\", only = [] }\nksef = { type = \"Http\", url = \"https://ksef.example\", only = [\"main\", \"brak\"] }\ngus = { type = \"Http\", url = \"https://gus.example\", onyl = [\"main\"] }\ndb = { type = \"Db\", url = \"memory\", only = \"main\" }\nrnd = { type = \"Random\", sed = 1, only = [1] }\n\n[resources.test]\ndb = { type = \"Db\", url = \"memory\", only = [\"main\"] }\n";
    // Biblioteka z gałęzi: check przechodzi z ostrzeżeniem, a build nie.
    const BRANCH: &[(&str, &str)] = &[
        ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { git = \"https://e.pl/lib.git\", branch = \"main\" }\nx = { git = \"https://e.pl/x\", branch = \"fix/x-1\", name = \"lib\" }\n"),
        ("src/main.sowa", SPEC),
        ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(to_string(lib.double(x.double(2))))\n"),
        (".sowa/libs/lib-main/sowa.toml", "[project]\nname = \"lib\"\n"),
        (".sowa/libs/lib-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
        (".sowa/libs/lib-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
        (".sowa/libs/lib-main/.branch", "https://e.pl/lib main\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
        (".sowa/libs/x-fix~x-1/sowa.toml", "[project]\nname = \"lib\"\n"),
        (".sowa/libs/x-fix~x-1/src/lib.sowa", "fn double(n: Int) -> Int\n"),
        (".sowa/libs/x-fix~x-1/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
        (".sowa/libs/x-fix~x-1/.branch", "https://e.pl/x fix/x-1\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
    ];

    const ONLY_SPEC: &str = "fn main(terminal: Terminal, ksef: Http, gus: Http, db: Db, rnd: Random)\n";

    // Adresy Tcp: dobre, złe i z hasłem. Parametry main też się nie zgadzają, ale liczą się komunikaty o adresach.
    const TCP_TOML: &str = r#"[project]
name = "app"

[resources]
a1 = { type = "Tcp", url = "postgres://127.0.0.1:5432/sklep", login_env = "LOGIN", ca = "ca.pem" }
a2 = { type = "Tcp", url = "redis://[::1]:6379" }
a3 = { type = "Tcp", url = "x://jan@host:1?a@b:c/d" }
a4 = { type = "Tcp", url = "x://host:0080#a" }
b1 = { type = "Tcp" }
b2 = { type = "Tcp", url = "127.0.0.1:5432" }
b3 = { type = "Tcp", url = "postgres://127.0.0.1" }
b4 = { type = "Tcp", url = "postgres://127.0.0.1:" }
b5 = { type = "Tcp", url = "postgres://127.0.0.1:0" }
b6 = { type = "Tcp", url = "postgres://127.0.0.1:65536" }
b7 = { type = "Tcp", url = "postgres://127.0.0.1:+80" }
b8 = { type = "Tcp", url = "postgres://:80" }
b9 = { type = "Tcp", url = "postgres://::1:80" }
c1 = { type = "Tcp", url = "Postgres://host:80" }
c2 = { type = "Tcp", url = "://host:80" }
c3 = { type = "Tcp", url = "x://ho st:80" }
c4 = { type = "Tcp", url = "x://host:80/łąka" }
c5 = { type = "Tcp", url = "" }
c6 = { type = "Tcp", url = 5 }
c7 = { type = "Tcp", url = "x://host:99999999999999999999" }
c8 = { type = "Tcp", url = "x://[:80" }
c9 = { type = "Tcp", url = "x://[]:80" }
d1 = { type = "Tcp", url = "postgres://jan:tajne@host:5432" }
d2 = { type = "Tcp", url = "postgres://jan:ta@jne@host:5432/x" }
d3 = { type = "Tcp", url = "postgres://jan:tajne@host" }
d4 = { type = "Tcp", url = "postgres://host:5432", haslo = "x", login = "LOGIN" }

[resources.test]
a1 = { type = "Tcp" }
a2 = { type = "Tcp", url = "zle" }
a3 = { type = "Tcp", fake = "brak" }
a4 = { type = "Tcp", fake = "zla" }
b1 = { type = "Tcp", fake = "dobra", url = "x://a:b@host:1" }
b2 = { type = "Http", fake = "dobra" }
"#;

    // Biblioteka z uprawnieniami: tylko Http, Tcp i Clock. Zasoby testowe mają te same reguły co w aplikacji.
    const CAPS_LIB: &str = "[project]\nname = \"lib\"\n\n[resources.test]\ndb = { type = \"Tcp\" }\nother = { type = \"Tcp\", fake = \"answer\", hsot = \"x\" }\nweb = { type = \"Http\", fake = \"answer\" }\n";
    const CAPS_SPEC: &str = "fn ask(db: Tcp, web: Http, clock: Clock) -> Bytes | TcpError\n  example ask(db, web, clock) == to_bytes(\"a\")\n  example ask(other, web, nieznana) == to_bytes(\"a\")\n\nfn bad(base: Db, files: Files, t: Terminal)\n\nfn answer(sent: Bytes) -> Bytes\n";
    const CAPS_CODE: &str = "fn ask(db: Tcp, web: Http, clock: Clock) -> Bytes | TcpError\n  return db.ask(to_bytes(\"a\"))\n\nfn bad(base: Db, files: Files, t: Terminal)\n  t.write(\"\")\n\nfn answer(sent: Bytes) -> Bytes\n  return sent\n";
    const TCP_APP: &str = "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Tcp\", url = \"x://host:1\", only = [\"main\"] }\nother = { type = \"Tcp\", url = \"x://host:1\", only = [\"lib\", \"nie_ma\"] }\n\n[libraries]\nlib = { path = \"lib\" }\n";

    // Serwer z błędami w nagłówkach, ciasteczkach i odpowiedziach.
    const WEB_TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nweb = { type = \"Server\" }\n";
    const WEB_CODE: &str = "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  return Accepted\n";

    // Drogi bez `return`: w funkcji, w lambdzie, w bloku po `or` i w funkcji pomocniczej w tests/.
    const RETURN_TOML: &str = "[project]\nname = \"app\"\n\n[resources]\nweb = { type = \"Server\" }\ndb = { type = \"Db\" }\n";
    const RETURN_SPEC: &str = "type Kolor = Red | Green\ntype Towar\n  cena: Int\ntype BladWierszy = Zly\n\nfn main(web: Server, db: Db)\nfn wartosc(n: Int) -> Int\n";
    const RETURN_CODE: &str = r#"fn main(web: Server, db: Db)
  web.serve(req =>
    if req.path == "/"
      return
    zapis(1, db)
  )

fn wartosc(n: Int) -> Int
  n * 2

fn wywolanie(n: Int) -> Int | BladWierszy
  wartosc(n)

fn lista(items: List<Int>) -> List<Int>
  items.map(x => x + 1)

fn rekord(n: Int) -> Towar
  Towar(cena: n)

fn warunek(n: Int) -> Bool
  n > 0

fn bez_wyniku(terminal: Terminal)
  terminal.write("a")

fn instrukcje(n: Int, terminal: Terminal) -> Int
  if n == 1
    terminal.write("a")
  else
    if n == 2
      bez_wyniku(terminal)
    else
      var m = n
      m = m + 1

fn sam_if(n: Int) -> Int
  if n > 0
    return n

fn galezie(k: Kolor) -> Int
  match k
    Red => 1
    Green =>
      if k is Red
        return 2

fn petle(items: List<Int>, n: Int) -> Int
  if n == 0
    for x in items
      return x
  else
    while n > 1
      return n

fn lambdy(items: List<Int>, n: Int) -> List<Int>
  a = items.map(x =>
    if x > 0
      return x
  )
  b = items.filter(x =>
    y = x + n
    y * 2
  )
  c = sort_by(items, x =>
    if x > 0
      return
    return x
  )
  return a + b + c

fn zapis(n: Int, db: Db) -> Int | DbError
  return db.transaction(tx =>
    tx.save("a", key: "b", value: n)
    if n > 0
      return n
  )

fn po_or(text: String, terminal: Terminal) -> Int
  n = parse_int(text) as Int or
    terminal.write("zła liczba")
  return n

fn puste(n: Int) -> Towar
  if n > 0
    return
  m = parse_int("1") as Int or return
  return Towar(cena: m)

fn poprawna(k: Kolor, n: Int) -> Int
  var i = n
  while true
    i = i + 1
    if i > 10
      match k
        Red => return i
        Green => return n
"#;
    const RETURN_TEST: &str = "fn helper(n: Int) -> Int\n  if n > 0\n    return wartosc(n)\n\ntest Pomocnicza\n  helper(1) == 2\n";

    const BROKEN: &[(&str, &[(&str, &str)])] = &[
        // Pola processes i log przy serwerze.
        (
            "procesy-zero",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nweb = { type = \"Server\", processes = 0, log = 1 }\n"),
                ("src/main.sowa", "fn main(web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(web: Server)\n  return\n"),
            ],
        ),
        (
            "procesy-tekst",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nweb = { type = \"Server\", processes = \"auto\", log = \"no\", max_body_mb = 0, proceses = 2 }\n"),
                ("src/main.sowa", "fn main(web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(web: Server)\n  return\n"),
            ],
        ),
        (
            "procesy-z-db",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Db\" }\nweb = { type = \"Server\", processes = 2 }\n"),
                ("src/main.sowa", "fn main(db: Db, web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(db: Db, web: Server)\n  return\n"),
            ],
        ),
        (
            "procesy-z-plikami",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\ndisk = { type = \"Files\", dir = \"data\" }\ntools = { type = \"ExecutableFiles\", dir = \"data\" }\nweb = { type = \"Server\", processes = 2 }\n"),
                ("src/main.sowa", "fn main(disk: Files, tools: ExecutableFiles, web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(disk: Files, tools: ExecutableFiles, web: Server)\n  return\n"),
            ],
        ),
        (
            "procesy-z-oknem",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nwindow = { type = \"Window\" }\nweb = { type = \"Server\", processes = 2 }\n"),
                ("src/main.sowa", "fn main(window: Window, web: Server)\n"),
                ("impl/main.impl.sowa", "fn main(window: Window, web: Server)\n  return\n"),
            ],
        ),
        // Wynik window.size() to WindowSize z polami width i height, a ta nazwa jest zajęta.
        (
            "rozmiar-okna",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nwindow = { type = \"Window\" }\n"),
                ("src/main.sowa", "type WindowSize\n  width: Int\n\nfn main(window: Window)\n"),
                ("impl/main.impl.sowa", "fn main(window: Window)\n  size = window.size()\n  _a = size.width + size.height\n  _b = size.depth\n  _c = size.width + \"a\"\n  _d = window.size(1)\n"),
            ],
        ),
        ("lambda-zle", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", super::lambdas::WRONG)]),
        (
            "droga-bez-return",
            &[
                ("sowa.toml", RETURN_TOML),
                ("src/main.sowa", RETURN_SPEC),
                ("impl/main.impl.sowa", RETURN_CODE),
                ("tests/main.test.sowa", RETURN_TEST),
            ],
        ),
        // W funkcji, także w tests/, wynik warunku ginie. W `example` i w `test` to sprawdzenie, więc nie ma błędu.
        (
            "warunek-w-osobnej-linii",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "fn main(terminal: Terminal)\nfn twice(n: Int) -> Int\n  example\n    for x in [1, 2]\n      twice(x) == x + x\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn twice(n: Int) -> Int\n  n != 7\n  n >= 0 && n < 9 || n == 20\n  not (n == 3)\n  n is Int(value > 0)\n  for x in [1, 2]\n    if x == 1\n      x == n\n  all = [1, 2].map(x =>\n    x < n\n    return x\n  )\n  n + len(all) == 4\n  return n * 2\n",
                ),
                ("tests/main.test.sowa", "fn helper(n: Int) -> Int\n  twice(n) == 5\n  return n\n\ntest Pomocnicza\n  for x in [1, 2]\n    helper(x) == x\n"),
            ],
        ),
        // Do wersji 0.3.1 poczta była wbudowana. Komunikat mówi, skąd ją wziąć.
        (
            "wbudowana-poczta",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nmail = { type = \"Mailer\", server = \"smtp.example:587\", from = \"a@example.com\" }\n"),
                ("src/main.sowa", "fn main(mail: Mailer)\n"),
                ("impl/main.impl.sowa", "fn main(mail: Mailer)\n  _a = mail.send(\"b@example.com\", \"t\", html\"b\") as Sent or\n    return\n  other(mail)\n\nfn other(mail: Mailer)\n  return\n"),
            ],
        ),
        // Wynik, który może być błędem, ginie w osobnej linii funkcji, także w tests/. W `test` to sprawdzenie.
        (
            "pominiety-blad",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\ndb = { type = \"Db\", url = \"memory\" }\nbank = { type = \"Http\", url = \"https://bank.example\" }\nfiles = { type = \"Files\", dir = \"data\" }\n"),
                ("src/main.sowa", "type Failure = Empty | TooLong(limit: Int)\ntype Saving = Saved | DiskFull\n\nfn main(terminal: Terminal, db: Db, bank: Http, files: Files)\n\nfn save(s: String, db: Db) -> String | Failure\n\nfn store(s: String) -> Saving\n\nfn length(s: String) -> Int\n\nfn last(s: String, db: Db) -> String | Failure\n\nfn branch(s: String) -> Saving\n\nfn block(s: String, db: Db) -> Int\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal, db: Db, bank: Http, files: Files)\n  save(\"a\", db)\n  store(\"a\")\n  length(\"a\")\n  [\"a\"].map(s => save(s, db))\n  [\"a\"].map(s => store(s))\n  [\"a\"].map(s => length(s))\n  [\"a\"].map(s =>\n    save(s, db)\n    return 1\n  )\n  db.transaction(tx => save(\"a\", tx))\n  db.transaction(tx => tx.delete(\"tasks\", key: \"a\"))\n  db.get<String>(\"tasks\", key: \"a\")\n  db.all<String>(\"tasks\")\n  bank.get(\"/\")\n  bank.post(\"/\", \"x\")\n  files.read(\"a\")\n  files.write(\"a\", \"b\")\n  parse_int(\"x\")\n  get(put(empty_map(), \"a\", 1), \"a\")\n  if save(\"b\", db) is Empty\n    save(\"c\", db)\n  _a = save(\"d\", db)\n  terminal.write(\"\")\n\nfn save(s: String, db: Db) -> String | Failure\n  if s == \"\"\n    return Empty\n  try save(\"\", db)\n  return s\n\nfn store(s: String) -> Saving\n  return Saved\n\nfn length(s: String) -> Int\n  return len(s)\n\nfn last(s: String, db: Db) -> String | Failure\n  save(s, db)\n\nfn branch(s: String) -> Saving\n  if s == \"\"\n    store(s)\n  else\n    return Saved\n\nfn block(s: String, db: Db) -> Int\n  out = [s].map(x =>\n    save(x, db)\n    save(x, db)\n  )\n  a = save(s, db) as String or\n    save(s, db)\n  return len(out) + len(a)\n",
                ),
                ("tests/main.test.sowa", "fn helper(s: String) -> Int\n  parse_int(s)\n  return 1\n\ntest Pomocnicza\n  helper(\"x\") == 1\n  store(\"a\")\n"),
            ],
        ),
        (
            "naglowki",
            &[
                ("sowa.toml", WEB_TOML),
                (
                    "src/web.sowa",
                    "type Headers\n  authorization: NoField | String\n  Cookie: String | NoField\n  wiek: Int | NoField\n  größe: String\n  long: String(len(value) > 0) | NoField\n\ntype Cookies\n  session: String\n  cookie: String | NoField\n\ntype Jar\n  a: String | NoField | NoValue\n\ntype Request\n  adres: String\n  headers: Headers\n  cookies: Cookies\n\ntype Response = Ok(cookies: Cookies, body: Bytes, kod: Int) | NoContent(cookies: String) | Accepted\n  | Redirect(to: String, cookies: Jar) | NotFound(cookies: Jar | NoValue) | MethodNotAllowed(body: String)\n  | Forbidden(allow: List<Method>) | Unauthorized(body: String, cookies: List<Cookies>) | Teapot\n\nfn main(web: Server)\n\nfn handle(req: Request) -> Response\n",
                ),
                ("impl/web.impl.sowa", WEB_CODE),
            ],
        ),
        (
            "request-body",
            &[
                ("sowa.toml", WEB_TOML),
                ("src/web.sowa", "type Request\n  path: Bytes\n  query: Int\n  body: List<Int>\n\ntype Response = Accepted\n\nfn main(web: Server)\n\nfn handle(req: Request) -> Response\n"),
                ("impl/web.impl.sowa", WEB_CODE),
            ],
        ),
        (
            "naglowki-bez-rekordu",
            &[
                ("sowa.toml", WEB_TOML),
                ("src/web.sowa", "type Kind = A | B\n\ntype Request\n  headers: Map<String, String>\n  cookies: Kind\n\ntype Response = MethodNotAllowed(allow: List<String>) | Accepted(cookies: Kind)\n\nfn main(web: Server)\n"),
                ("impl/web.impl.sowa", "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: Request) -> Response\n  return MethodNotAllowed(allow: [])\n"),
            ],
        ),
        // Plik z programu: odpowiedź serwera i pola wbudowanego rekordu.
        (
            "file",
            &[
                ("sowa.toml", "[project]\nname = \"file\"\n"),
                ("src/main.sowa", "fn main(terminal: Terminal)\n\ntype Form\n  files: List<File>\n\nfn size(file: File) -> Int\n\nfn read(data: Bytes) -> File | NoKey\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(to_string(size(File(name: \"a.pdf\", content: bytes([1])))))\n\nfn read(data: Bytes) -> File | NoKey\n  if len(data) == 0\n    return NoKey\n  return File(name: \"a\", content: data)\n\nfn size(file: File) -> Int\n  a = Form(files: [file])\n  b = Form(files: [read(file.content)])\n  c = Form(files: file)\n  m = File(name: 7, content: \"tekst\")\n  n = file with name: 1\n  o = file with content: to_bytes(\"x\"), size: 2\n  p = File(name: \"a\")\n  q = HttpResponse(status: \"200\", body: 7)\n  return len(file.content) + file.name + file.size\n"),
            ],
        ),
        (
            "file-name",
            &[("sowa.toml", "[project]\nname = \"file\"\n"), ("src/main.sowa", "type File\n  name: String\n")],
        ),
        (
            "file-in-response",
            &[
                ("sowa.toml", WEB_TOML),
                ("src/web.sowa", "type Response = Ok(body: File | Html) | Created(body: Bytes) | NotFound(body: String | Bytes)\n\nfn main(web: Server)\n"),
                ("impl/web.impl.sowa", "fn main(web: Server)\n  web.serve(req => handle(req))\n\nfn handle(req: HttpRequest) -> Response\n  return Ok(body: File(name: req.path, content: to_bytes(req.body)))\n"),
            ],
        ),
        (
            "wariant-wbudowany",
            &[
                ("sowa.toml", "[project]\nname = \"wariant\"\n"),
                ("src/main.sowa", "type Blad = NotText(line: Int) | Inny\n\nfn zla(b: Blad) -> Blad\n"),
                ("impl/main.impl.sowa", "fn zla(b: Blad) -> Blad\n  return b\n"),
            ],
        ),
        (
            "password-errors",
            &[
                ("sowa.toml", TOKEN_TOML),
                ("src/main.sowa", "fn main(terminal: Terminal, rnd: Random)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal, rnd: Random)\n  a = password_hash(\"a\")\n  b = password_hash(1, rnd.token())\n  c = password_matches(\"a\", [b]) + 1\n  \
                     d = password_matches(\"a\", \"b\", \"c\")\n  terminal.write(a + password_hash(\"a\", \"b\") * 2 + password_hashes(\"a\") + to_string(c) + to_string(d) + to_hex(sha256(\"a\")) + sha256())\n",
                ),
            ],
        ),
        (
            "zly-klucz",
            &[
                ("sowa.toml", TOKEN_TOML),
                ("src/main.sowa", "fn main(terminal: Terminal, rnd: Random)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal, rnd: Random)\n  terminal.write(rnd.token(16))\n  n = rnd.token() + 1\n  key = rnd.token\n  terminal.write(rnd.tokens() + key + to_string(n))\n",
                ),
            ],
        ),
        (
            "zly-zegar",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n"),
                ("src/main.sowa", "fn main(terminal: Terminal, clock: Clock)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal, clock: Clock)\n  n = clock.utc() + 1\n  terminal.write(clock.utc(2) + clock.utcnow() + to_string(n))\n  took: Int = clock.elapsed_ms(1)\n  terminal.write(clock.elapsed_ms() + to_string(took))\n",
                ),
            ],
        ),
        (
            "tcp-adresy",
            &[
                ("sowa.toml", TCP_TOML),
                ("src/main.sowa", "fn main(a1: Tcp, b2: Tcp)\nfn zla(req: HttpRequest) -> HttpResponse\nfn dobra(sent: Bytes) -> Bytes\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(a1: Tcp, b2: Tcp)\n  a1.close()\n  b2.close()\n\nfn zla(req: HttpRequest) -> HttpResponse\n  return HttpResponse(status: 200, body: req.body)\n\nfn dobra(sent: Bytes) -> Bytes\n  return sent\n",
                ),
            ],
        ),
        (
            "tcp-metody",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\ndb = { type = \"Tcp\", url = \"x://host:1\" }\n"),
                ("src/main.sowa", "fn main(db: Tcp)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(db: Tcp)\n  db.start_tls()\n  db.ask(\"a\")\n  db.ask()\n  db.remember(1, to_bytes(\"a\"))\n  db.send(to_bytes(\"a\"))\n  x = db.close()\n  n = len(db.ask(to_bytes(\"a\")))\n  a = try db.nonce()\n  b = try db.more()\n  c = db.url() + 1\n  other = db\n  match db.open()\n    Bool => _ = n\n  _ = db.recall(key: \"a\", bytes: a)\n  if db.login()\n    _ = b\n",
                ),
            ],
        ),
        (
            "slice",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  b = to_bytes(\"abc\")\n  a = slice(\"abc\", 0, 1)\n  c = slice(b, \"0\", 1)\n  d = slice(b, 0, 1.5)\n  e = slice(b, 0)\n  f = slice(b, 0, 1, 2)\n  g = slice()\n  h = slice([1, 2], 0, 1)\n  i = slice(b, 0, 1) + \"x\"\n  j = slice(from: 0, b, 1)\n  terminal.write(slice(b, 0, 1))\n",
                ),
            ],
        ),
        (
            "zle-min-max",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  price = to_money(2.5, 2)\n  x = sqrt(2)\n  a = max(1)\n  b = min(1, 2, 3)\n  c = max(\"a\", \"b\")\n  d = min(1, [2])\n  e = max(price, x)\n  f = min(x, 0.5 as Money)\n  g = max(a: 1, b: 2)\n  h = max(parse_int(\"1\"), 2)\n  i = parse_ints(5)\n  j = parse_ints()\n  k = len(parse_ints(\"1 2\"))\n  l = try parse_ints(\"1\")\n  m = max(price, 1) + x\n  n = min(x, 1) + price\n  o = max(1, 2) + \"a\"\n  terminal.write(max(1, 2))\n  for p in parse_ints(\"1\")\n    terminal.write(to_string(p))\n\nfn cents(price: Money, x: Float) -> Money\n  return max(x, 0.5) + min(price, 0.5)\n\nfn whole(price: Money) -> Int\n  return max(price, 1)\n",
                ),
            ],
        ),
        // Kawałek z `chunks` ma typ `Bytes`, więc zły typ zgłasza już `check`.
        (
            "kawalek-to-bytes",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  for chunk in terminal.chunks()\n    a = chunk + 1\n    b = chunk + \"x\"\n    terminal.write(chunk)\n  terminal.write(\"koniec\")\n",
                ),
            ],
        ),
        (
            "nazwa-w-warunku",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "fn main(terminal: Terminal)\n\nfn own(pct: Int(pct >= 0)) -> Int\n  property own(pct) == pct\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn own(pct: Int(pct >= 0)) -> Int\n  return pct\n\nfn later(low: Int(value <= high), high: Int) -> Int\n  return high - low\n",
                ),
            ],
        ),
        (
            "wlasna-nazwa-w-warunku",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "type Even = Int(n => n % 2 == 0)\n\nfn main(terminal: Terminal)\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn first(xs: List<Int>(\n  xs => len(xs) > 0)) -> Int\n  return at(xs, 0)\n"),
            ],
        ),
        // Dawna nazwa sprawdzanej wartości. W tekście i w komentarzu to zwykła litera.
        (
            "alfa",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "type Small = Int(α <= 9)\n\nfn main(terminal: Terminal)\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  // α\n  terminal.write(\"α\")\n\nfn own(n: Int) -> Int\n  α = n\n  return n\n"),
            ],
        ),
        // Drugie value widoczne w warunku: parametr i zmienna.
        (
            "value-w-warunku",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", "type Span\n  value: Int\n  top: Int(value > 3)\ntype Small = Int(value <= 9)\n\nfn main(terminal: Terminal)\n\nfn result(value: Int) -> Int(value >= 0)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  terminal.write(\"\")\n\nfn result(value: Int) -> Int(value >= 0)\n  return 1\n\nfn own(value: Int(value >= 0)) -> Small | NoValue\n  return value as Small or return NoValue\n\nfn second(value: Int, x: Int(value <= 9)) -> Int\n  return x\n\nfn local(n: Int) -> Int\n  value = n as Int(value > 2) or 3\n  small = n as Int(value > 2) or 3\n  return small + value\n",
                ),
            ],
        ),
        // Funkcje z ciałem w tests/ są tylko do testów: src/ i impl/ ich nie wołają, a atrapa musi tam stać.
        (
            "funkcje-do-testow",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\na = { type = \"Tcp\", url = \"x://host:1\" }\nb = { type = \"Tcp\", url = \"x://host:1\" }\nc = { type = \"Http\", url = \"https://a.example\", only = [\"fakes\"] }\n\n[resources.test]\na = { type = \"Tcp\", fake = \"echo\" }\nb = { type = \"Tcp\", fake = \"twice\" }\nc = { type = \"Http\", fake = \"echo\" }\n"),
                ("src/main.sowa", "fn main(a: Tcp, b: Tcp, c: Http)\n\nfn twice(n: Int) -> Int\n  desc Jak {sample}.\n  example twice(1) == sample(2)\n  property twice(n) == sample(n)\n"),
                (
                    "impl/main.impl.sowa",
                    "fn main(a: Tcp, b: Tcp, c: Http)\n  a.close()\n  b.close()\n\nfn twice(n: Int) -> Int\n  xs = [1, 2].map(x => sample(x))\n  if sample(n) == 1\n    return orders.fakes.start()\n  return secret() + len(xs)\n\nfn secret() -> Int\n  return 1\n",
                ),
                ("src/orders/total.sowa", "fn total() -> Int\n"),
                ("impl/orders/total.impl.sowa", "fn total() -> Int\n  return start() + secret()\n"),
                (
                    "tests/fakes.test.sowa",
                    "fn echo(sent: Bytes) -> Bytes\n  desc Odsyła to, co dostaje.\n  why brak.md\n  return sent\n\nfn sample(n: Int) -> Int\n  desc Woła {nieznana} i funkcję prywatną.\n  example sample(1) == 1\n  example sample(2) == 1\n  example sample(3) == 1\n  example sample(4) == \"a\"\n  return secret() + missing(n)\n",
                ),
                (
                    "tests/main.test.sowa",
                    "fn sample(n: Int) -> Int\n  example sample(1) == 1\n\nfn echo(sent: Bytes) -> Bytes\n  return sent\n\nfn twice(n: Int) -> Int\n  return n\n\nfn secret() -> Int\n  return 2\n\nfn main(a: Tcp)\n  a.close()\n\ntest Woła funkcję do testów\n  sample(1) == 1\n  orders.fakes.start() == 1\n",
                ),
                ("tests/orders/fakes.test.sowa", "fn start() -> Int\n  return orders.total.total()\n\ntest Katalog\n  start() == 1\n"),
            ],
        ),
        (
            "funkcje-do-testow-zly-katalog",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("tests/a/Old/fakes.test.sowa", "fn start() -> Int\n  return 1\n"),
                ("tests/Old/fakes.test.sowa", "fn start() -> Int\n  return 1\n"),
            ],
        ),
        (
            "funkcje-do-testow-opis-i-typ",
            &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", CODE), ("tests/a.test.sowa", "desc Atrapy.\n\nfn start() -> Int\n  return 1\n"), ("tests/b.test.sowa", "type A = Int\n")],
        ),
        // Atrapa z biblioteki stoi w jej src/, więc aplikacja musi ją opakować.
        (
            "atrapa-z-biblioteki",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\na = { type = \"Tcp\", url = \"x://host:1\" }\nb = { type = \"Tcp\", url = \"x://host:1\" }\n\n[resources.test]\na = { type = \"Tcp\", fake = \"lib.echo\" }\nb = { type = \"Tcp\", fake = \"own\" }\n\n[libraries]\nlib = { path = \"lib\" }\n"),
                ("src/main.sowa", "fn main(a: Tcp, b: Tcp)\n"),
                ("impl/main.impl.sowa", "fn main(a: Tcp, b: Tcp)\n  a.send(lib.hidden(to_bytes(\"a\")))\n  b.close()\n"),
                ("tests/main.test.sowa", "fn own(sent: Bytes) -> Bytes\n  return lib.echo(sent)\n\nfn lib.echo(sent: Bytes) -> Bytes\n  return sent\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n\n[resources.test]\ndb = { type = \"Tcp\", fake = \"hidden\" }\n"),
                ("lib/src/lib.sowa", "fn echo(sent: Bytes) -> Bytes\n"),
                ("lib/impl/lib.impl.sowa", "fn echo(sent: Bytes) -> Bytes\n  return sent\n"),
                ("lib/tests/lib.test.sowa", "fn hidden(sent: Bytes) -> Bytes\n  return echo(sent)\n\ntest Atrapa\n  hidden(to_bytes(\"a\")) == to_bytes(\"a\")\n"),
            ],
        ),
        ("uprawnienia-w-bibliotece", &[("sowa.toml", CAPS_LIB), ("src/lib.sowa", CAPS_SPEC), ("impl/lib.impl.sowa", CAPS_CODE)]),
        (
            "aplikacja-z-uprawnieniami-w-bibliotece",
            &[
                ("sowa.toml", LIBRARY),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("lib/sowa.toml", CAPS_LIB),
                ("lib/src/lib.sowa", CAPS_SPEC),
                ("lib/impl/lib.impl.sowa", CAPS_CODE),
            ],
        ),
        (
            "biblioteka-z-zasobami",
            &[
                ("sowa.toml", LIBRARY),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n\n[resources]\ndb = { type = \"Tcp\", url = \"x://host:1\" }\n"),
                ("lib/src/lib.sowa", "fn one() -> Int\n"),
                ("lib/impl/lib.impl.sowa", "fn one() -> Int\n  return 1\n"),
            ],
        ),
        // W bibliotece przykłady i testy znają zasoby z [resources.test] razem z typem.
        (
            "zasoby-testowe-biblioteki",
            &[
                ("sowa.toml", "[project]\nname = \"lib\"\n\n[resources.test]\ndb = { type = \"Tcp\", url = \"x://host:1\" }\nweb = { type = \"Http\", url = \"https://a.example\" }\n"),
                ("src/lib.sowa", "fn price(db: Tcp, x: Money) -> Money\n  example price(db, 1.5) == 1.5\n  example price(web, 1.5) == 1.5\n"),
                ("impl/lib.impl.sowa", "fn price(db: Tcp, x: Money) -> Money\n  db.done()\n  return x\n"),
                (
                    "tests/lib.test.sowa",
                    "fn price(db: Tcp, x: Money) -> Money\n  example price(db, 2.5) == 2.5\n  example price(web, 2.5) == 2.5\n\ntest \"adres\"\n  db.url() == 1\n  price(db, 0.5) == 0.5\n  price(web, 0.5) == 0.5\n",
                ),
            ],
        ),
        // Biblioteka jest w only jednym modułem, także gdy metodę woła jej plik w głębi.
        (
            "only-z-biblioteka",
            &[
                ("sowa.toml", TCP_APP),
                ("src/main.sowa", "fn main(db: Tcp, other: Tcp)\n"),
                ("impl/main.impl.sowa", "fn main(db: Tcp, other: Tcp)\n  other.close()\n  lib.one(db)\n  lib.one(other)\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "fn one(db: Tcp)\n"),
                ("lib/src/deep/two.sowa", "fn two(db: Tcp)\n"),
                ("lib/impl/lib.impl.sowa", "fn one(db: Tcp)\n  db.done()\n  deep.two.two(db)\n"),
                ("lib/impl/deep/two.impl.sowa", "fn two(db: Tcp)\n  db.close()\n"),
            ],
        ),
        ("only-w-kodzie", super::only::ONLY),
        ("http-zle", super::http::BAD),
        ("czekanie-w-transakcji", super::transakcje::WAITS),
        ("zle-limity", &[("sowa.toml", LIMITS_TOML), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", CODE)]),
        ("watki", super::watki::BAD),
        (
            "biblioteki-z-gita-zle-wpisy",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\na = { git = \"https://e.pl/a\" }\nb = { git = 5 }\nc = { git = \"https://e.pl/a\", path = \"c\" }\nd = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\", path = \"d\" }\nD = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\ne = { git = \"http://e.pl/e\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nf = { git = \"https://e.pl/lib\", version = \"1.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\ng = { git = \"https://e.pl/lib\", version = \"01.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nh = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha256-00\" }\ni = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\ni = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nlib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14ex\" }\nother = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nlib_lib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\", name = \"lib\" }\nj = { git = \"https://e.pl/lib\", version = \"1.0.0\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nk = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be8643\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nl = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = 5, hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\nm = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be8643\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                // Bez katalogów kompilator w Ruście pobierałby te biblioteki z sieci. Wpisy j bez commita i k z dawnym,
                // tu skróconym, czyta się tak samo.
                (".sowa/libs/i-1.0.0/README.md", ""),
                (".sowa/libs/j-1.0.0/README.md", ""),
                (".sowa/libs/k-1.0.0/README.md", ""),
                (".sowa/libs/lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-1.0.0/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/other-1.0.0/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/other-1.0.0/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/other-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib_lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib_lib-1.0.0/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib_lib-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
            ],
        ),
        (
            "biblioteki-z-galezi-zle-wpisy",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\na = { branch = \"main\" }\nb = { git = \"https://e.pl/lib\", branch = 5 }\nc = { git = 5, branch = \"main\" }\nd = { git = \"https://e.pl/lib\", branch = \"main\", version = \"1.0.0\" }\ne = { git = \"https://e.pl/lib\", branch = \"main\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\" }\nf = { git = \"https://e.pl/lib\", branch = \"main\", name = 5 }\nG = { git = \"https://e.pl/lib\", branch = \"main\" }\nh = { git = \"http://e.pl/lib\", branch = \"main\" }\ni = { git = \"https://e.pl/lib\", branch = \"1.0.0\" }\nj = { git = \"https://e.pl/lib\", branch = \"\" }\nk = { git = \"https://e.pl/lib\", branch = \"a~b\" }\nl = { git = \"https://e.pl/lib\", branch = \"main\", name = \"lib\" }\nm = { git = \"https://e.pl/lib\", branch = \"main\", name = \"lib\" }\nn = { git = \"https://e.pl/lib\", branch = \"main\", name = \"lib\" }\nlib = { git = \"https://e.pl/lib/\", branch = \"fix/x-1\" }\no = { path = \"o\", branch = \"main\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                (".sowa/libs/l-main/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/l-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/l-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/m-main/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/m-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/m-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 3\n"),
                (".sowa/libs/m-main/.branch", "https://e.pl/lib main\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
                (".sowa/libs/n-main/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/n-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/n-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/n-main/.branch", "https://e.pl/other main\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
                (".sowa/libs/lib-fix~x-1/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-fix~x-1/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-fix~x-1/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib-fix~x-1/.branch", "https://e.pl/lib fix/x-1\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
            ],
        ),
        (
            "biblioteka-z-wpisem-galezi",
            &[
                ("sowa.toml", "[project]\nname = \"Shop\"\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", branch = \"main\" }\n"),
                ("src/shop.sowa", "fn four() -> Int\n"),
                ("impl/shop.impl.sowa", "fn four() -> Int\n  return lib.double(2)\n"),
                (".sowa/libs/lib-main/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib-main/.branch", "https://e.pl/lib main\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
            ],
        ),
        (
            "biblioteka-w-aplikacji-z-wpisem-galezi",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nshop = { path = \"shop\" }\nlib = { git = \"https://e.pl/lib\", branch = \"main\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("shop/sowa.toml", "[project]\nname = \"shop\"\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", branch = \"main\" }\n"),
                ("shop/src/shop.sowa", "fn four() -> Int\n"),
                ("shop/impl/shop.impl.sowa", "fn four() -> Int\n  return lib.double(2)\n"),
                (".sowa/libs/lib-main/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-main/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-main/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib-main/.branch", "https://e.pl/lib main\n3be86432e676bf70343824511d2974b6e34a3e38\nsha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\n"),
            ],
        ),
        (
            "biblioteka-z-gita-w-ruscie",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-8928bdbdfe19c8bf03574a41e1c9637f3be2d2fa58f509107fe312aa9ba46ac78a23057ad7e91100fd376f072f13386b\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                (".sowa/libs/lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-1.0.0/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-1.0.0/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                (".sowa/libs/lib-1.0.0/rust/Cargo.lock", ""),
            ],
        ),
        (
            "biblioteka-z-gita-poza-hashem",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-1d3f3f270bb530da1d647ab38bf85ddef255cd89af459598d3a5a0617fc9b8d6304bf67a9a98ecaf618a6fea1e71447c\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                (".sowa/libs/lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\nsrc = \"../../../other\"\n"),
                (".sowa/libs/lib-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                ("other/lib.sowa", "fn double(n: Int) -> Int\n"),
            ],
        ),
        (
            "biblioteka-z-gita-ukryte-zrodla",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-3514c9ce0caa84651c5dd17a96c073028433c330f976c09ca71d939bc5fb5b2629ded0fa45566c55ad4e855c24d03059\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                (".sowa/libs/lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\nsrc = \".src\"\n"),
                (".sowa/libs/lib-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib-1.0.0/.src/lib.sowa", "fn double(n: Int) -> Int\n"),
            ],
        ),
        (
            "biblioteka-z-gita-nowa-linia",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { git = \"https://e.pl/lib\", version = \"1.0.0\", commit = \"3be86432e676bf70343824511d2974b6e34a3e38\", hash = \"sha384-6b147ed3c83dcae9c7167c7feb3f57f378ac817db0000a224c8daef432c08486597e53a1fbbd87379c8ff6093e4d14e5\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                (".sowa/libs/lib-1.0.0/sowa.toml", "[project]\nname = \"lib\"\n"),
                (".sowa/libs/lib-1.0.0/src/lib.sowa", "fn double(n: Int) -> Int\n"),
                (".sowa/libs/lib-1.0.0/impl/lib.impl.sowa", "fn double(n: Int) -> Int\n  return n * 2\n"),
                (".sowa/libs/lib-1.0.0/docs/a\nb.md", ""),
            ],
        ),
        (
            "only-w-toml",
            &[
                ("sowa.toml", ONLY_TOML),
                ("src/main.sowa", ONLY_SPEC),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal, ksef: Http, gus: Http, db: Db, rnd: Random)\n  terminal.write(\"\")\n"),
            ],
        ),
        (
            "biblioteka-w-ruscie",
            &[
                ("sowa.toml", "[project]\nname = \"lib\"\n"),
                ("src/lib.sowa", RUST_SPEC),
                ("src/other.sowa", "fn other(x: Int) -> Int\n"),
                ("impl/lib.impl.sowa", "fn a(xs: List<Int>) -> Int\n  return 1\n"),
                ("rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
            ],
        ),
        (
            "aplikacja-z-biblioteka-w-ruscie",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib\" }\n"),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(rust.lib.half(0.5))\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "fn half(x: Float(value >= 0.5)) -> Float(value >= 0.25)\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
            ],
        ),
        (
            "przedrostek-rust",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib\" }\n"),
                ("src/main.sowa", "type Mine = lib.Err | rust.lib.Err | rust.lib.Big | rust.s.Err | rust.lib.Nope\nfn main(terminal: Terminal)\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "type Err = Big | Small\nfn half(x: Int) -> Int | Err\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(rust.lib.nope(1))\n  terminal.write(rust.lib.half)\n  terminal.write(rust.lib.half<Int>(1))\n  terminal.write(rust.lib.Nope)\n"),
            ],
        ),
        (
            "przedrostek-rust-w-kodzie",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib\" }\ns = { path = \"s\" }\n"),
                ("src/main.sowa", "type Mine = lib.Err | rust.s.Good | Other\nfn main(terminal: Terminal)\nfn f(rust: Int, lib: Int) -> Int | rust.lib.Err\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "type Err = Big | Small\nfn half(x: Int) -> Int | Err\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
                ("s/sowa.toml", "[project]\nname = \"s\"\n"),
                ("s/src/s.sowa", "type Good = Int(value > 0)\nfn one() -> Int\n"),
                ("s/impl/s.impl.sowa", "fn one() -> Int\n  return 1\n"),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  terminal.write(to_string(lib.half(1)))\n  terminal.write(to_string(rust.s.one()))\n  terminal.write(rust)\n  match rust.lib.half(1)\n    lib.Big => terminal.write(\"\")\n    rust.lib.Big => terminal.write(\"\")\n    Int s => terminal.write(\"\")\n\nfn f(rust: Int, lib: Int) -> Int | rust.lib.Err\n  return rust.lib.half(lib)\n"),
            ],
        ),
        (
            "katalog-rust",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib\" }\n"),
                ("src/main.sowa", SPEC),
                ("src/rust/a.sowa", "type Local = Int\n"),
                ("src/lib/a.sowa", "type Other = Int\n"),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "type Err = Big | Small\nfn half(x: Int) -> Int | Err\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
                ("impl/main.impl.sowa", CODE),
            ],
        ),
        (
            "biblioteka-rust",
            &[
                ("sowa.toml", "[project]\nname = \"app\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n\n[libraries]\nlib = { rust = \"lib\" }\nrust = { path = \"s\" }\n"),
                ("src/main.sowa", SPEC),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "type Err = Big | Small\nfn half(x: Int) -> Int | Err\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
                ("impl/main.impl.sowa", CODE),
            ],
        ),
        (
            "wpisy-z-rust",
            &[
                ("sowa.toml", RUST_ENTRIES),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "fn one() -> Int\n"),
                ("lib/rust/Cargo.toml", "[package]\nname = \"lib\"\n"),
                ("lib/rust/Cargo.lock", ""),
                ("s/sowa.toml", "[project]\nname = \"s\"\n"),
                ("s/src/s.sowa", "fn one() -> Int\n"),
                ("s/impl/s.impl.sowa", "fn one() -> Int\n  return 1\n"),
            ],
        ),
        ("sowa-w-impl", &[("sowa.toml", TOML), ("src/main.sowa", SPEC), ("impl/main.sowa", CODE)]),
        (
            "zle-rozszerzenia",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                ("src/a/b.impl.sowa", ""),
                ("src/a.test.sowa", ""),
                ("tests/c.impl.sowa", ""),
                ("tests/a/d.sowa", ""),
                ("impl/e.test.sowa", ""),
                ("impl/main.impl.sowa", CODE),
            ],
        ),
        (
            "test-w-zlym-pliku",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                ("src/a.sowa", "fn one() -> Int\n"),
                ("impl/main.impl.sowa", CODE),
                ("impl/a.impl.sowa", "fn one() -> Int\n  return 1\n"),
                ("tests/b.test.sowa", "fn one() -> Int\n  example one() == 1\n"),
            ],
        ),
        (
            "sowa-w-bibliotece",
            &[
                ("sowa.toml", LIBRARY),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", CODE),
                ("lib/sowa.toml", "[project]\nname = \"lib\"\n"),
                ("lib/src/lib.sowa", "fn one() -> Int\n"),
                ("lib/impl/lib.sowa", "fn one() -> Int\n  return 1\n"),
            ],
        ),
        (
            "klucz-w-json",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                ("impl/main.impl.sowa", "fn main(terminal: Terminal)\n  m = \"{}\" as Map<Int, String> or return\n  terminal.write(to_string(len(m)))\n"),
            ],
        ),
        (
            "druga-nazwa-uprawnienia",
            &[
                ("sowa.toml", TOML),
                ("src/main.sowa", SPEC),
                (
                    "impl/main.impl.sowa",
                    "fn main(terminal: Terminal)\n  a = terminal\n  a.write(\"\")\n  for b in [terminal]\n    b.write(\"\")\n  match terminal\n    c => c.write(\"\")\n  put(t: terminal)\n  _ = terminal\n  any(terminal)\n\nfn put(t: Terminal)\n  t.write(\"\")\n\nfn any(x: Terminal | String)\n  _ = x\n",
                ),
            ],
        ),
    ];
}
