// sowa check [--ci] | build | run [--fake NAZWA] | test [--mutate] | ask | review --base REF [--mutate] | review --approve
//   [--watch] [--release] [--native] [--bun] [--panic-abort] [KATALOG] [-- ARGUMENTY PROGRAMU]
//
// Kompilator czyta projekt (sowa.toml, src/, impl/, tests/, docs/) i sprawdza go. sowa test i sowa run
// wykonują program od razu w pamięci (vm.rs). sowa build i --release tłumaczą go na Rusta
// i kompilują rustc do pliku wykonywalnego w <projekt>/.sowa/. Z --native sowa run i sowa build same
// tworzą kod maszynowy (native/), na razie tylko na macOS na Apple Silicon: run wykonuje go w pamięci,
// a build zapisuje w .sowa/app. Z --bun powstaje jeden plik JavaScript, który uruchamia Bun.
// Ten backend jest przestarzały (Deprecated) i nie dostaje nowych funkcji.

// Pierwszy, bo makra t! z tego pliku używają wszystkie inne.
#[macro_use]
mod runtime;

mod algebra;
mod ask;
mod ast;
mod cases;
mod check;
mod ci;
mod codegen;
mod codegen_rs;
mod dirs;
mod docslock;
mod dump;
mod env;
mod lexer;
mod fuse;
mod gitlib;
mod graph;
mod html;
mod late;
mod library;
mod moves;
mod mutate;
#[cfg(sowa_native)]
mod native;
mod only;
mod parser;
mod project;
mod prove;
#[cfg(test)]
mod prove_random;
mod results;
mod returns;
mod review;
mod rtlib;
#[cfg(test)]
mod runtime_random;
mod rust;
mod rustlib;
mod sha384;
mod sign;
mod solver;
mod toml;
mod uses;
mod vm;
mod waits;
mod watch;

use crate::runtime::{pl, tr};
use ast::Diag;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn usage() -> &'static str {
    tr("usage: sowa <command> [DIRECTORY]

commands:
  check                 checks the project: types, signatures, permissions, docs and proofs (proof)
  build                 checks and compiles the program to .sowa/app_rs (with --native: .sowa/app,
                        with --bun: .sowa/app.js)
  run [--fake RESOURCE] [DIRECTORY] [-- ARGUMENTS]
                        checks and runs the program; --fake swaps a resource for the one in [resources.test],
                        and everything after -- goes to the program (terminal.args())
  test                  runs examples, property and proof, tests from tests/ and sowa blocks from docs/, and
                        checks result conditions on random data
  test --cases N        checks every result condition on N random cases instead of 10, and property on N when N
                        is above 100; to make it permanent, set [test] cases = N in sowa.toml
  test --mutate         after the tests, checks whether they catch small changes in the code from impl/
                        (+ to -, < to <=, n to n+1 and so on) and shows the changes they miss
  ask                   asks about what the spec leaves open: shows simple data, a result that no test
                        checks, and an example ready to paste; it writes nothing
  add URL [VERSION | --branch NAME] [DIRECTORY]
                        adds a library from git, e.g. https://github.com/sowalang/iban, to sowa.toml: its
                        version, commit and SHA-384 hash; without a version it takes the newest one; for
                        a library already listed it changes the version; it also adds the libraries that
                        this one uses; it runs nothing from any of them; with --branch it takes the
                        newest code from a branch, e.g. main, only for development: run it again to get
                        newer code, and sowa build needs a released version
  review --base REF     changes in the spec since REF (a branch or a commit), the riskiest first:
                        permission, weakened, deleted test, extended, ordinary;
                        in a library also \"breaks apps\" and the next version number;
                        with --mutate also mutation tests of functions from the changed impl/ files
  review --confirm-docs[=SECTION]
                        records in docs.lock that the docs (all that are waiting, or SECTION, e.g.
                        user/invoices.md#discount) were reviewed against the current signatures
  review --approve      approves the spec from HEAD with an empty commit signed with an SSH key
                        (with [review] sign = true, for work without PRs or on a single account)

check --ci also checks that the spec has not changed since the PR was approved and that no tests
  were removed from tests/ (adding them is fine): it reads the approval
  from the GitHub API through gh (GITHUB_REPOSITORY, GITHUB_REF, GH_TOKEN). --approved-at COMMIT
  gives the approved commit by hand and compares it with the working directory. With [review] sign = true
  the approval is the newest commit from review --approve with a valid signature of someone in approvers.
  Libraries from git are downloaded again by their version tags and compared with sowa.toml.

--watch with check, test and run repeats the command after every change in the project files; a running
  program is stopped and started again.
--release with test and run compiles through rustc first, like build. It takes longer, but heavy
  computations then run several times faster. Without --release, test and run start at once, without rustc.
--native with run and build uses Sowa's own compiler instead of rustc: the program is ready in milliseconds.
  This is new and for now works only on macOS on Apple Silicon.
--target wasm with build makes a WebAssembly program .sowa/app.wasm and, next to it, .sowa/sowa.js, which runs it
  in the browser, in Node and in Bun. A program with a window also gets a ready page .sowa/index.html. These resources
  work: Terminal, Clock, Random, Files, Window, Speaker and Threads. It needs rustc from rustup and, once, the command:
  rustup target add wasm32-wasip1.
--target js with build makes a JavaScript module .sowa/app.js with the functions from src/ that take no
  permissions, so that a web page can call them. --only total,discount picks the functions. It does not need rustc.
--bun (Deprecated) compiles to JS for Bun. This backend is deprecated and gets no new features.
--panic-abort (through rustc) is for a program with the Server resource: it is about 2% faster and about 10% smaller,
  but a panic in one request then stops the whole server. A program without a server ends on a panic anyway.
--lang pl prints messages in Polish. To keep it that way, set SOWA_LANG=pl. Programs written in Sowa read
  SOWA_LANG too.
--version prints the version of sowa.

DIRECTORY is the project directory or any directory below it (the current one by default).",
    "użycie: sowa <polecenie> [KATALOG]

polecenia:
  check                 sprawdza projekt: typy, sygnatury, uprawnienia, dokumentację i dowody (proof)
  build                 sprawdza i kompiluje program do .sowa/app_rs (z --native: .sowa/app,
                        z --bun: .sowa/app.js)
  run [--fake ZASÓB] [KATALOG] [-- ARGUMENTY]
                        sprawdza i uruchamia program; --fake podmienia zasób na ten z [resources.test],
                        a wszystko po -- dostaje program (terminal.args())
  test                  uruchamia przykłady, property i proof, testy z tests/ i bloki sowa z docs/, a warunki
                        wyniku sprawdza na losowych danych
  test --cases N        sprawdza każdy warunek wyniku na N losowych danych zamiast 10, a property na N, gdy N
                        jest większe od 100; na stałe ustawia to [test] cases = N w sowa.toml
  test --mutate         po testach sprawdza, czy wykrywają drobne zmiany w kodzie z impl/
                        (+ na -, < na <=, n na n+1 itd.) i pokazuje zmiany, których nie wykrywają
  ask                   pyta o to, czego nie rozstrzyga specyfikacja: podaje proste dane, wynik, którego
                        żaden test nie sprawdza, i gotowy example do dopisania; niczego nie zapisuje
  add ADRES [WERSJA | --branch NAZWA] [KATALOG]
                        dopisuje do sowa.toml bibliotekę z gita, np. https://github.com/sowalang/iban:
                        jej wersję, commit i hash SHA-384; bez wersji bierze najnowszą; wpisanej już
                        biblioteki zmienia wersję; dopisuje też biblioteki, których ta używa; niczego
                        z nich nie uruchamia; z --branch bierze najnowszy kod z gałęzi, np. main, tylko
                        na czas pracy: nowszy pobiera to samo polecenie, a sowa build wymaga wydanej wersji
  review --base REF     zmiany w specyfikacji względem REF (gałęzi albo commitu), od najbardziej
                        ryzykownej: uprawnienie, osłabienie, usunięty test, rozszerzenie, zwykłe;
                        w bibliotece także „psuje aplikacje” i numer następnej wersji;
                        z --mutate także testy mutacyjne funkcji ze zmienionych plików impl/
  review --confirm-docs[=OPIS]
                        zapisuje w docs.lock, że opisy (wszystkie oczekujące albo OPIS, np.
                        user/invoices.md#rabat) są przejrzane przy bieżących sygnaturach
  review --approve      zatwierdza specyfikację z HEAD pustym commitem podpisanym kluczem SSH
                        (przy [review] sign = true, praca bez PR albo na jednym koncie)

check --ci sprawdza też, czy od zatwierdzenia PR nie zmieniła się specyfikacja i czy nie ubyło
  testów w tests/ (dodawać je można): zatwierdzenie
  czyta z API GitHuba przez gh (GITHUB_REPOSITORY, GITHUB_REF, GH_TOKEN). --approved-at COMMIT
  podaje zatwierdzony commit ręcznie i porównuje go z katalogiem roboczym. Przy [review] sign = true
  zatwierdzeniem jest najnowszy commit z review --approve z ważnym podpisem osoby z approvers.
  Biblioteki z gita pobiera jeszcze raz po tagach wersji i porównuje z sowa.toml.

--watch przy check, test i run powtarza polecenie po każdej zmianie w plikach projektu; działający
  program zatrzymuje i uruchamia od nowa.
--release przy test i run kompiluje najpierw przez rustc, tak jak build. Trwa to dłużej, ale ciężkie
  obliczenia są potem kilka razy szybsze. Bez --release test i run ruszają od razu, bez rustc.
--native przy run i build wybiera własny kompilator Sowy zamiast rustc: program powstaje w milisekundach.
  To nowość, na razie tylko na macOS na Apple Silicon.
--target wasm przy build tworzy program WebAssembly .sowa/app.wasm i obok .sowa/sowa.js, który uruchamia go w
  przeglądarce, w Node i w Bunie. Dla programu z oknem tworzy też gotową stronę .sowa/index.html. Działają zasoby
  Terminal, Clock, Random, Files, Window, Speaker i Threads. Potrzebuje rustc z rustup i raz polecenia:
  rustup target add wasm32-wasip1.
--target js przy build tworzy moduł JavaScriptu .sowa/app.js z funkcjami z src/ bez uprawnień, żeby mogła je
  wołać strona. --only total,discount wybiera funkcje. Nie potrzebuje rustc.
--bun (Deprecated) kompiluje do JS dla Buna. Ten backend jest przestarzały i nie dostaje nowych funkcji.
--panic-abort (przez rustc) działa na program z zasobem Server: jest ok. 2% szybszy i ok. 10% mniejszy, ale
  panika w jednym żądaniu zatrzymuje wtedy cały serwer. Program bez serwera i tak kończy się przy panice.
--version wypisuje wersję sowa.

KATALOG to katalog projektu albo dowolny katalog pod nim (domyślnie bieżący).")
}

// Język komunikatów: --lang, a bez niego SOWA_LANG. Zostaje w SOWA_LANG, bo czyta ją też runtime i programy,
// które sowa uruchamia.
fn language(args: &mut Vec<String>) -> Result<(), String> {
    let mut lang = std::env::var("SOWA_LANG").unwrap_or_default();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--lang" && i + 1 < args.len() {
            args.remove(i);
            lang = args.remove(i);
        } else if let Some(l) = args[i].strip_prefix("--lang=") {
            lang = l.to_string();
            args.remove(i);
        } else {
            i += 1;
        }
    }
    if !["", "en", "pl"].contains(&lang.as_str()) {
        return Err(format!("unknown language {lang}: --lang and SOWA_LANG take en or pl"));
    }
    // SAFETY: to początek programu, więc działa jeden wątek.
    unsafe { std::env::set_var("SOWA_LANG", lang) };
    Ok(())
}

fn main() -> ExitCode {
    let mut args = vec![];
    // Po `--` stoją argumenty programu, więc sowa ich nie czyta, nawet gdy zaczynają się od `-`.
    let mut prog = None;
    for a in std::env::args_os().skip(1) {
        match (&mut prog, a.into_string()) {
            (Some(p), Ok(a)) => Vec::push(p, OsString::from(a)),
            (Some(p), Err(a)) => p.push(a),
            (None, Ok(a)) if a == "--" => prog = Some(vec![]),
            (None, Ok(a)) => args.push(a),
            (None, Err(a)) => {
                eprintln!("{}", t!("argument {} is not UTF-8 text", "argument {} nie jest tekstem UTF-8", a.display()));
                return ExitCode::from(2);
            }
        }
    }
    if let Err(e) = language(&mut args) {
        eprintln!("{}", e);
        return ExitCode::from(2);
    }
    let Some(cmd) = args.first().cloned() else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    if cmd == "dump" {
        let [_, stage, path] = &args[..] else {
            eprintln!("{}", tr("usage: sowa dump STAGE PATH", "użycie: sowa dump ETAP ŚCIEŻKA"));
            return ExitCode::from(2);
        };
        return match dump::run(stage, path) {
            Ok(s) => {
                use std::io::Write;
                let _ = std::io::stdout().write_all(s.as_bytes());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}", e);
                ExitCode::FAILURE
            }
        };
    }
    if cmd == "add" {
        return add(&args[1..]);
    }
    let mut fakes = vec![];
    let mut rust = true;
    let mut panic_abort = false;
    let mut watch = false;
    let mut dir = None;
    let mut o = Opts::default();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--base" | "--approved-at" if i + 1 < args.len() => {
                let v = Some(args[i + 1].clone());
                if args[i] == "--base" {
                    o.base = v;
                } else {
                    o.approved_at = v;
                }
                i += 2;
                continue;
            }
            a if a.starts_with("--base=") => o.base = Some(a["--base=".len()..].to_string()),
            a if a.starts_with("--approved-at=") => o.approved_at = Some(a["--approved-at=".len()..].to_string()),
            "--confirm-docs" => o.confirm = Some(o.confirm.take().unwrap_or_default()),
            a if a.starts_with("--confirm-docs=") => {
                o.confirm.get_or_insert_with(Vec::new).push(a["--confirm-docs=".len()..].to_string())
            }
            "--ci" => o.ci = true,
            "--approve" => o.approve = true,
            "--mutate" => o.mutate = true,
            a if a == "--cases" || a.starts_with("--cases=") => {
                let n = a.strip_prefix("--cases=").or_else(|| {
                    i += 1;
                    args.get(i).map(String::as_str)
                });
                o.cases = n.and_then(|n| n.parse().ok()).filter(|n| *n > 0);
                if o.cases.is_none() {
                    eprintln!("{}", tr("--cases: expected a whole number of 1 or more, e.g. --cases 100", "--cases: oczekiwano: liczba całkowita od 1, np. --cases 100"));
                    return ExitCode::from(2);
                }
            }
            "--release" => o.release = true,
            "--native" => o.native = true,
            a if a == "--target" || a.starts_with("--target=") => {
                let t = a.strip_prefix("--target=").or_else(|| {
                    i += 1;
                    args.get(i).map(String::as_str)
                });
                match t {
                    Some("wasm") => o.wasm = true,
                    Some("js") => o.js = true,
                    _ => {
                        eprintln!("{}", tr("--target: expected wasm or js, e.g. sowa build --target wasm", "--target: oczekiwano: wasm albo js, np. sowa build --target wasm"));
                        return ExitCode::from(2);
                    }
                }
            }
            a if a == "--only" || a.starts_with("--only=") => {
                let names = a.strip_prefix("--only=").or_else(|| {
                    i += 1;
                    args.get(i).map(String::as_str)
                });
                o.only = names.unwrap_or("").split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
                if o.only.is_empty() {
                    eprintln!("{}", tr("--only: expected function names, e.g. --only total,discount", "--only: oczekiwano: nazwy funkcji, np. --only total,discount"));
                    return ExitCode::from(2);
                }
            }
            "--fake" if i + 1 < args.len() => {
                fakes.push(args[i + 1].clone());
                i += 2;
                continue;
            }
            a if a.starts_with("--fake=") => fakes.push(a["--fake=".len()..].to_string()),
            // --rust to dawna nazwa domyślnego backendu.
            "--rust" => rust = true,
            "--bun" => rust = false,
            "--panic-abort" => panic_abort = true,
            "--watch" => watch = true,
            a if a.starts_with('-') => {
                eprintln!("{}", t!("unknown option {}\n\n{}", "nieznana opcja {}\n\n{}", a, usage()));
                return ExitCode::from(2);
            }
            a if dir.is_some() => {
                eprintln!("{}", t!("unexpected argument {} (the project directory is already given; program arguments go after --: sowa run DIRECTORY -- {})",
                    "nieoczekiwany argument {} (katalog projektu jest już podany; argumenty programu stoją po --: sowa run KATALOG -- {})", a, a));
                return ExitCode::from(2);
            }
            a => dir = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    match cmd.as_str() {
        "check" | "build" | "run" | "test" | "ask" | "review" => {}
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            return ExitCode::SUCCESS;
        }
        "version" | "--version" | "-V" => {
            println!("sowa {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{}", t!("unknown command {}\n\n{}", "nieznane polecenie {}\n\n{}", cmd, usage()));
            return ExitCode::from(2);
        }
    }
    if !fakes.is_empty() && cmd != "run" {
        eprintln!("{}", tr("--fake works only with sowa run", "--fake działa tylko z sowa run"));
        return ExitCode::from(2);
    }
    if prog.is_some() && !(cmd == "run" && rust) {
        eprintln!("{}", tr("program arguments after -- work only with sowa run (without --bun)", "argumenty programu po -- działają tylko z sowa run (bez --bun)"));
        return ExitCode::from(2);
    }
    if (o.ci || o.approved_at.is_some()) && cmd != "check" {
        eprintln!("{}", tr("--ci and --approved-at work only with sowa check", "--ci i --approved-at działają tylko z sowa check"));
        return ExitCode::from(2);
    }
    if o.approved_at.is_some() {
        o.ci = true;
    }
    if (o.base.is_some() || o.confirm.is_some() || o.approve) && cmd != "review" {
        eprintln!("{}", tr("--base, --confirm-docs and --approve work only with sowa review", "--base, --confirm-docs i --approve działają tylko z sowa review"));
        return ExitCode::from(2);
    }
    let modes = [o.base.is_some(), o.confirm.is_some(), o.approve].iter().filter(|x| **x).count();
    if cmd == "review" && modes != 1 {
        eprintln!("{}", t!("sowa review needs one of these options: --base REF, --confirm-docs or --approve\n\n{}",
            "sowa review potrzebuje jednej z opcji: --base REF, --confirm-docs albo --approve\n\n{}", usage()));
        return ExitCode::from(2);
    }
    if o.mutate && !(cmd == "test" && rust || o.base.is_some()) {
        eprintln!("{}", tr("--mutate works with sowa test (without --bun) and with sowa review --base REF", "--mutate działa z sowa test (bez --bun) i z sowa review --base REF"));
        return ExitCode::from(2);
    }
    if o.cases.is_some() && !(cmd == "test" && rust) {
        eprintln!("{}", tr("--cases works only with sowa test (without --bun)", "--cases działa tylko z sowa test (bez --bun)"));
        return ExitCode::from(2);
    }
    if o.release && !((cmd == "test" || cmd == "run") && rust && !o.mutate) {
        eprintln!("{}", tr("--release works with sowa test and sowa run (without --bun and --mutate)", "--release działa z sowa test i sowa run (bez --bun i --mutate)"));
        return ExitCode::from(2);
    }
    if panic_abort && !rust {
        eprintln!("{}", tr("--panic-abort does not work with --bun", "--panic-abort nie działa z --bun"));
        return ExitCode::from(2);
    }
    if o.native && !((cmd == "run" || cmd == "build") && rust && !o.release && !panic_abort) {
        eprintln!("{}", tr("--native works with sowa run and sowa build (without --release, --panic-abort and --bun)",
            "--native działa z sowa run i sowa build (bez --release, --panic-abort i --bun)"));
        return ExitCode::from(2);
    }
    if (o.wasm || o.js) && !(cmd == "build" && rust && !o.native && !panic_abort) {
        eprintln!("{}", tr("--target works with sowa build (without --native, --panic-abort and --bun)",
            "--target działa z sowa build (bez --native, --panic-abort i --bun)"));
        return ExitCode::from(2);
    }
    if !o.only.is_empty() && !o.js {
        eprintln!("{}", tr("--only works with sowa build --target js", "--only działa z sowa build --target js"));
        return ExitCode::from(2);
    }
    if o.native && !cfg!(sowa_native) {
        eprintln!("{}", tr("--native works for now only on macOS on Apple Silicon; run without --native",
            "--native działa na razie tylko na macOS na Apple Silicon; uruchom bez --native"));
        return ExitCode::from(2);
    }
    // --panic-abort to flaga rustc.
    o.release |= panic_abort;
    if watch {
        if !matches!(cmd.as_str(), "check" | "test" | "run") || o.ci {
            eprintln!("{}", tr("--watch works with sowa check (without --ci), sowa test and sowa run", "--watch działa z sowa check (bez --ci), sowa test i sowa run"));
            return ExitCode::from(2);
        }
        let mut rest: Vec<OsString> = args.into_iter().filter(|a| a != "--watch").map(OsString::from).collect();
        if let Some(p) = prog {
            rest.push("--".into());
            rest.extend(p);
        }
        let r = project::find_root(&dir)
            .ok_or_else(|| t!("no sowa.toml in {} or above", "nie ma sowa.toml w {} ani wyżej", dir.display()))
            .and_then(|root| watch::run(&root, &rest));
        if let Err(msg) = r {
            eprintln!("{}", msg);
        }
        return ExitCode::FAILURE;
    }
    o.prog = prog.unwrap_or_default();
    match run(&cmd, &dir, &fakes, rust, panic_abort, &o) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("{}", msg);
            ExitCode::FAILURE
        }
    }
}

fn add(args: &[String]) -> ExitCode {
    let mut args = args.to_vec();
    let at = args.iter().position(|a| a == "--branch").filter(|i| i + 1 < args.len());
    let branch = at.and_then(|i| args.drain(i..i + 2).next_back());
    let (version, dir) = match &args[..] {
        _ if args.iter().any(|a| a.starts_with("--")) || branch.is_some() && args.get(1).is_some_and(|v| gitlib::is_version(v)) => (None, Err(())),
        [_] => (None, Ok(".")),
        [_, v] if gitlib::is_version(v) => (Some(&v[..]), Ok(".")),
        [_, d] => (None, Ok(&d[..])),
        [_, v, d] if gitlib::is_version(v) => (Some(&v[..]), Ok(&d[..])),
        _ => (None, Err(())),
    };
    let Ok(dir) = dir.map(Path::new) else {
        eprintln!("{}", tr("usage: sowa add URL [VERSION | --branch NAME] [DIRECTORY], e.g. sowa add https://github.com/sowalang/iban 0.1.0",
            "użycie: sowa add ADRES [WERSJA | --branch NAZWA] [KATALOG], np. sowa add https://github.com/sowalang/iban 0.1.0"));
        return ExitCode::from(2);
    };
    if let Some(Err(msg)) = branch.as_deref().map(gitlib::branch_name) {
        eprintln!("{}", msg);
        return ExitCode::FAILURE;
    }
    let root = project::find_root(dir).ok_or_else(|| t!("no sowa.toml in {} or above", "nie ma sowa.toml w {} ani wyżej", dir.display()));
    match root.and_then(|root| gitlib::add(&root, &args[0], branch.as_deref().or(version))) {
        Ok(msg) => {
            println!("{}", msg);
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{}", msg);
            ExitCode::FAILURE
        }
    }
}

fn print_diags(kind: &str, ds: &[Diag]) {
    for d in ds {
        eprintln!("{}: {}", kind, d);
    }
}

// Kończy `sowa check` błędami dla warunków w typach, których kod nie spełnia, i dla linii `proof` bez dowodu,
// w miarę możliwości z danymi, dla których twierdzenie nie zachodzi. Na losowych danych kod może liczyć się
// bez końca, więc szukanie trwa najwyżej 2 sekundy.
fn refuse(proj: &project::Project, env: &env::Env, broken: Vec<Diag>, bad: Vec<(cases::Case, String)>) -> ! {
    let (claims, why): (Vec<_>, Vec<_>) = bad.into_iter().unzip();
    let found = std::sync::Mutex::new(vec![None; claims.len()]);
    std::thread::scope(|s| {
        let (done, wait) = std::sync::mpsc::channel();
        let (claims, found) = (&claims, &found);
        s.spawn(move || {
            // Kodu w Ruście sowa check nie uruchamia, więc nie szuka też danych, które go wołają.
            if !claims.is_empty() && !rustlib::used(proj) {
                vm::refute(env, claims, found);
            }
            let _ = done.send(());
        });
        let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
        let found = found.lock().unwrap();
        let text = |i: usize| match &found[i] {
            Some(x) => t!("proof does not hold{}", "proof nie zachodzi{}", x),
            None => why[i].clone(),
        };
        let mut errors: Vec<Diag> = claims.iter().enumerate().map(|(i, c)| Diag::new(&c.file, c.line, text(i))).collect();
        errors.extend(broken);
        errors.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        print_diags(tr("error", "błąd"), &errors);
        eprintln!("{}: {}", proj.name, plural(errors.len(), ["error", "errors"], ["błąd", "błędy", "błędów"]));
        std::process::exit(1)
    })
}

#[derive(Default)]
struct Opts {
    base: Option<String>,
    // Some(puste) = wszystkie oczekujące opisy.
    confirm: Option<Vec<String>>,
    ci: bool,
    approved_at: Option<String>,
    approve: bool,
    mutate: bool,
    // Zamiast [test] cases z sowa.toml.
    cases: Option<usize>,
    release: bool,
    // Własny kompilator (native/) zamiast vm.rs i rustc.
    native: bool,
    // Program WebAssembly zamiast programu dla tego systemu.
    wasm: bool,
    // Moduł JavaScriptu z funkcjami bez uprawnień.
    js: bool,
    // --only przy --target js: funkcje, które woła strona. Puste: wszystkie.
    only: Vec<String>,
    // Argumenty programu po `--`.
    prog: Vec<OsString>,
}

fn run(cmd: &str, dir: &Path, fakes: &[String], rust: bool, panic_abort: bool, o: &Opts) -> Result<ExitCode, String> {
    let root = project::find_root(dir).ok_or_else(|| t!("no sowa.toml in {} or above", "nie ma sowa.toml w {} ani wyżej", dir.display()))?;
    let rustc = (rust && (cmd == "build" && !o.native || o.release)).then(rust::Rustc::find);
    let mut proj = match project::load(&root) {
        Ok(p) => p,
        Err(ds) => {
            print_diags(tr("error", "błąd"), &ds);
            return Ok(if ask::Kept::get().is_some() { ExitCode::from(ask::UNKNOWN) } else { ExitCode::FAILURE });
        }
    };
    proj.cases = o.cases.unwrap_or(proj.cases);
    if matches!(cmd, "build" | "run") && !o.wasm && !o.js && library::is_library(&proj) {
        return Err(t!(
            "{}: this is a library, so there is no program to run; check it with sowa check and sowa test",
                "{}: to biblioteka, więc nie ma programu do uruchomienia; sprawdzają ją sowa check i sowa test",
            proj.name
        ));
    }
    if cmd == "build" {
        let bad = gitlib::unreleased(&proj);
        if !bad.is_empty() {
            print_diags(tr("error", "błąd"), &bad);
            return Ok(ExitCode::FAILURE);
        }
    }
    let env = env::Env::of(&proj);
    if cmd == "review" {
        return review(&proj, &env, o);
    }
    // Proces potomny sowa review: przykład ze starej wersji biblioteki.
    if cmd == "test" && let Some(k) = ask::Kept::get() {
        std::env::set_current_dir(&root).map_err(|e| format!("{}: {}", root.display(), e))?;
        return Ok(ExitCode::from(k.run(&proj, &env)));
    }
    // Proces potomny sowa ask, bez mutacji albo z nią.
    if cmd == "test" && let Some(f) = ask::target() {
        std::env::set_current_dir(&root).map_err(|e| format!("{}: {}", root.display(), e))?;
        // Porównanie wersji w sowa review działa bez tego kodu: nikt go jeszcze nie zatwierdził.
        if !ask::reviewing() {
            rustlib::load(&proj, &env)?;
        }
        let code = vm::probe(&proj, &env, &f, mutate::current(&proj, &env).as_ref());
        return Ok(ExitCode::from(code.clamp(0, 255) as u8));
    }
    // Proces potomny testów mutacyjnych: projekt sprawdził już sowa test --mutate.
    if cmd == "test" && let Some(m) = mutate::current(&proj, &env) {
        std::env::set_current_dir(&root).map_err(|e| format!("{}: {}", root.display(), e))?;
        rustlib::load(&proj, &env)?;
        let code = vm::run_tests(&proj, &env, &check::resource_names(&proj, "resources.test"), Some(&m));
        return Ok(ExitCode::from(code.clamp(0, 255) as u8));
    }
    let broken: Vec<Diag> = proj.libs.iter().flat_map(library::errors).collect();
    if !broken.is_empty() {
        print_diags(tr("error", "błąd"), &broken);
        eprintln!("{}", t!("{}: {} in libraries", "{}: {} w bibliotekach", proj.name, plural(broken.len(), ["error", "errors"], ["błąd", "błędy", "błędów"])));
        return Ok(ExitCode::FAILURE);
    }
    let mut errors: Vec<Diag> = env.diags.iter().map(|d| Diag::new(&d.file, d.line, d.msg.clone())).collect();
    let test_res = check::resource_names(&proj, "resources.test");
    // Generator i sprawdzanie tylko czytają program, więc idą równolegle.
    let (mut g, program, tests, (mut cerr, mut warns)) = std::thread::scope(|s| {
        // Sprawdzanie schodzi w głąb wyrażeń, a wątek ma domyślnie tylko 2 MB stosu.
        let checked = std::thread::Builder::new().stack_size(vm::NATIVE).spawn_scoped(s, || check::check(&proj, &env, !rust)).unwrap();
        let mut g = codegen::Gen::new(&env);
        let program = g.program();
        let tests = if matches!(cmd, "test" | "check" | "ask") {
            g.tests(&proj, &test_res)
        } else {
            String::new()
        };
        let checked = checked.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        (g, program, tests, checked)
    });
    errors.append(&mut g.diags);
    if !rust {
        eprintln!("{}", tr("warning: --bun is deprecated and gets no new features; run without --bun",
            "uwaga: --bun jest przestarzałe (Deprecated) i nie dostaje nowych funkcji; uruchom bez --bun"));
        errors.append(&mut g.not_in_bun);
        errors.append(&mut codegen::project_not_in_bun(&proj, &env));
    }
    warns.extend(docslock::warnings(&proj, &env));
    warns.splice(0..0, rustlib::warnings(&proj));
    warns.splice(0..0, gitlib::warnings(&proj));
    let (mut rerr, mut rwarn) = sign::diags(&proj);
    cerr.append(&mut rerr);
    warns.append(&mut rwarn);
    errors.append(&mut cerr);
    errors.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    errors.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.msg == b.msg);
    print_diags(tr("warning", "uwaga"), &warns);
    print_diags(tr("error", "błąd"), &errors);
    if !errors.is_empty() {
        eprintln!("{}: {}", proj.name, plural(errors.len(), ["error", "errors"], ["błąd", "błędy", "błędów"]));
        return Ok(ExitCode::FAILURE);
    }
    if cmd == "check" {
        let misfits = prove::misfits(&env);
        print_diags(tr("warning", "uwaga"), &misfits.unsure);
        let bad = prove::unproved(&proj, &env);
        if !misfits.broken.is_empty() || !bad.is_empty() {
            refuse(&proj, &env, misfits.broken, bad);
        }
    }
    if cmd == "check" && o.ci {
        gitlib::confirm(&proj)?;
        let msg = ci::verify(&proj, o.approved_at.as_deref())?;
        println!("{}", msg);
    }
    if cmd == "check" {
        let code = proj.files.iter().filter(|f| f.is_impl && !f.is_test).count();
        let spec = proj.files.iter().filter(|f| !f.is_impl).count();
        println!(
            "{}", t!("{}: OK ({}, {}, {}, {} in docs/)", "{}: w porządku ({}, {}, {}, {} w docs/)",
            proj.name,
            plural(spec, [".sowa file", ".sowa files"], ["plik .sowa", "pliki .sowa", "plików .sowa"]),
            plural(code, [".impl.sowa file", ".impl.sowa files"], ["plik .impl.sowa", "pliki .impl.sowa", "plików .impl.sowa"]),
            plural(proj.tests.len(), [".test.sowa file", ".test.sowa files"], ["plik .test.sowa", "pliki .test.sowa", "plików .test.sowa"]),
            plural(proj.docs.len(), ["file", "files"], ["plik", "pliki", "plików"])));
        return Ok(ExitCode::SUCCESS);
    }

    if o.wasm {
        let bad = not_in_wasm(&proj);
        if !bad.is_empty() {
            print_diags(tr("error", "błąd"), &bad);
            return Ok(ExitCode::FAILURE);
        }
        if library::is_library(&proj) && codegen_rs::js::functions(&proj, &env).is_empty() {
            return Err(t!(
                "{}: a web page has nothing to call: no function from src/{}.sowa is for JavaScript (docs/browser.md)",
                "{}: strona nie ma czego wołać: żadna funkcja z src/{}.sowa nie jest dla JavaScriptu (docs/browser.md)",
                proj.name, proj.name
            ));
        }
    }
    let out_dir = root.join(".sowa");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {}", out_dir.display(), e))?;
    if o.js {
        let mut fns = codegen_rs::js::functions(&proj, &env);
        if let Some(n) = o.only.iter().find(|n| !fns.iter().any(|d| d.name == **n)) {
            return Err(t!("--only: {} is not a function for JavaScript (docs/browser.md)", "--only: {} nie jest funkcją dla JavaScriptu (docs/browser.md)", n));
        }
        fns.retain(|d| o.only.is_empty() || o.only.contains(&d.name));
        if fns.is_empty() {
            return Err(t!("{}: no function in src/ is for JavaScript (docs/browser.md)", "{}: żadna funkcja z src/ nie jest dla JavaScriptu (docs/browser.md)", proj.name));
        }
        let mut g = codegen::Gen::new(&env);
        let js = g.web(&fns);
        g.diags.append(&mut g.not_in_bun);
        if !g.diags.is_empty() {
            print_diags(tr("error", "błąd"), &g.diags);
            return Err(tr("--only total,discount picks functions that do without it (docs/browser.md)",
                "--only total,discount wybiera funkcje, które się bez tego obejdą (docs/browser.md)").into());
        }
        let file = out_dir.join("app.js");
        std::fs::write(&file, js).map_err(|e| format!("{}: {}", file.display(), e))?;
        println!("{}", t!("{}: saved {}", "{}: zapisano {}", proj.name, file.display()));
        let names: Vec<&str> = fns.iter().map(|d| d.name.as_str()).collect();
        println!("{}", t!("{}: functions for JavaScript: {}", "{}: funkcje dla JavaScriptu: {}", proj.name, names.join(", ")));
        return Ok(ExitCode::SUCCESS);
    }
    if cmd == "ask" {
        print!("{}", ask::text(&proj, &env, &ask::run(&proj, &env)?));
        return Ok(ExitCode::SUCCESS);
    }
    if cmd == "test" && o.mutate {
        let r = mutate::run(&proj, &env, Default::default())?;
        print!("{}", r.baseline);
        print!("{}", mutate::text(&r, "  "));
        return Ok(ExitCode::SUCCESS);
    }
    // W pracy program i testy działają od razu, bez rustc.
    if rust && cmd != "build" && !o.release {
        check_fakes(&proj, fakes)?;
        std::env::set_current_dir(&root).map_err(|e| format!("{}: {}", root.display(), e))?;
        rustlib::load(&proj, &env)?;
        let code = if cmd == "test" {
            vm::run_tests(&proj, &env, &test_res, None)
        } else {
            runtime::set_args(o.prog.clone());
            #[cfg(sowa_native)]
            if o.native {
                match native::jit::run(&proj, &env, &check::resource_names(&proj, "resources"), fakes) {
                    Ok(code) => return Ok(ExitCode::from(code.clamp(0, 255) as u8)),
                    Err(e) => eprintln!("{}", t!("warning: {}; running without --native", "uwaga: {}; uruchamiam bez --native", e)),
                }
            }
            vm::run_main(&proj, &env, &check::resource_names(&proj, "resources"), fakes)
        };
        return Ok(ExitCode::from(code.clamp(0, 255) as u8));
    }
    #[cfg(sowa_native)]
    if cmd == "build" && o.native {
        check_fakes(&proj, fakes)?;
        let exe = out_dir.join("app");
        match native::build::build(&proj, &env, &check::resource_names(&proj, "resources"), fakes, &exe) {
            Ok(()) => {
                println!("{}", t!("{}: saved {}", "{}: zapisano {}", proj.name, exe.display()));
                return Ok(ExitCode::SUCCESS);
            }
            Err(e) => eprintln!("{}", t!("warning: {}; compiling through rustc", "uwaga: {}; kompiluję przez rustc", e)),
        }
    }
    if rust {
        let goal = match (o.wasm, panic_abort) {
            (true, _) => rust::Goal::Wasm,
            (_, true) => rust::Goal::PanicAbort,
            _ => rust::Goal::Usual,
        };
        let rustc = rustc.unwrap_or_else(rust::Rustc::find).get()?;
        ci::built_in_git(&root)?;
        let rust_libs = rustlib::build(&proj, &env, &rustc.0, &rustc.1)?;
        let mut g = codegen_rs::Gen::new(&env);
        let (exe, _lock) = if cmd == "test" {
            rust::compile(&out_dir, "test_rs", &g.tests_program(&proj, &test_res), goal, rustc, rust_libs)?
        } else {
            check_fakes(&proj, fakes)?;
            let (files, libs) = fuse::fused(&proj);
            let env = env::Env::build(files.iter().chain(&libs));
            let mut g = codegen_rs::Gen::new(&env);
            let name = if o.wasm { "app.wasm" } else { "app_rs" };
            rust::compile(&out_dir, name, &g.main_program(&proj, fakes, goal), goal, rustc, rust_libs)?
        };
        if cmd == "build" {
            println!("{}", t!("{}: saved {}", "{}: zapisano {}", proj.name, exe.display()));
            if o.wasm {
                let names: Vec<&str> = codegen_rs::js::functions(&proj, &env).iter().map(|d| d.name.as_str()).collect();
                if !names.is_empty() {
                    println!("{}", t!("{}: functions for JavaScript: {}", "{}: funkcje dla JavaScriptu: {}", proj.name, names.join(", ")));
                }
                let mut all = vec![("sowa.js", rust::WASM_HOST)];
                // Program z oknem ma od razu gotową stronę.
                if proj.toml.get("resources").is_some_and(|all| all.iter().any(|e| kind_of(e) == "Window")) {
                    all.push(("index.html", rust::WASM_PAGE));
                }
                for (name, text) in all {
                    let file = out_dir.join(name);
                    std::fs::write(&file, text).map_err(|e| format!("{}: {}", file.display(), e))?;
                    println!("{}", t!("{}: saved {}", "{}: zapisano {}", proj.name, file.display()));
                }
            }
            return Ok(ExitCode::SUCCESS);
        }
        // Program zastępuje proces `sowa`, więc zabicie `sowa` kończy też program. Osobny proces działałby
        // dalej, a serwer trzymałby port. Przy zastąpieniu system zwalnia też blokadę.
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let e = std::os::unix::process::CommandExt::exec(Command::new(&exe).args(&o.prog).current_dir(&root));
        return Err(format!("{}: {}", exe.display(), e));
    }
    let root_js = codegen::js_str(&proj.root.to_string_lossy());
    let (file, js) = if cmd == "test" {
        let spec = resources_json(&proj, "resources.test", &[])?;
        (
            out_dir.join("test.js"),
            format!("{}\n{}\nawait $run_tests($TESTS, {}, false);\n", program, tests, spec),
        )
    } else {
        let names = check::resource_names(&proj, "resources");
        check_fakes(&proj, fakes)?;
        let spec = resources_json(&proj, "resources", fakes)?;
        let names_js: Vec<String> = names.iter().map(|n| codegen::js_str(n)).collect();
        let entry = format!("await $run_main(f_main, [{}], {}, {});\n", names_js.join(", "), spec, root_js);
        (out_dir.join("app.js"), format!("{}\n{}", program, entry))
    };
    std::fs::write(&file, js).map_err(|e| format!("{}: {}", file.display(), e))?;
    if cmd == "build" {
        println!("{}", t!("{}: saved {}", "{}: zapisano {}", proj.name, file.display()));
        return Ok(ExitCode::SUCCESS);
    }
    let bun = find_bun().ok_or(tr("Bun not found: install it (https://bun.sh) or give its path in SOWA_BUN",
        "nie znaleziono Buna: zainstaluj go (https://bun.sh) albo podaj ścieżkę w SOWA_BUN"))?;
    let status = Command::new(&bun)
        .arg(&file)
        .current_dir(&root)
        .status()
        .map_err(|e| format!("{}: {}", bun.display(), e))?;
    Ok(if status.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn review(proj: &project::Project, env: &env::Env, o: &Opts) -> Result<ExitCode, String> {
    if let Some(base) = &o.base {
        let text = review::review(proj, env, base, o.mutate)?;
        print!("{}", text);
        // Na stderr, żeby skrypt i CI poznały brak zmian po pustym wyjściu.
        if text.is_empty() {
            eprintln!("{}", t!("{}: no changes since {}", "{}: bez zmian względem {}", proj.name, base));
        }
        return Ok(ExitCode::SUCCESS);
    }
    if o.approve {
        println!("{}", sign::approve(proj)?);
        return Ok(ExitCode::SUCCESS);
    }
    let only = o.confirm.clone().unwrap_or_default();
    let who = Command::new("git")
        .current_dir(&proj.root)
        .args(["config", "user.email"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or(tr("--confirm-docs: set git config user.email; docs.lock records who reviewed the docs",
            "--confirm-docs: ustaw git config user.email, docs.lock zapisuje, kto przejrzał opis"))?;
    let done = docslock::confirm(proj, env, &only, &who, &today())?;
    if done.is_empty() {
        println!("{}", t!("{}: nothing to confirm", "{}: nic do potwierdzenia", docslock::FILE));
    } else {
        println!("{}", t!("{}: reviewed by {}:", "{}: przejrzane przez {}:", docslock::FILE, who));
        for t in done {
            println!("  {}/{}", proj.docs_dir, t);
        }
    }
    Ok(ExitCode::SUCCESS)
}

// Dzisiejsza data UTC jako RRRR-MM-DD (algorytm dni cywilnych Howarda Hinnanta).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

// Typ zasobu z wpisu w sowa.toml.
fn kind_of(e: &toml::Entry) -> &str {
    match e.value.get("type") {
        Some(toml::Value::Str(s)) => s,
        _ => "",
    }
}

// Zasoby, których program WebAssembly nie ma skąd wziąć: sieć, baza i programy na dysku.
fn not_in_wasm(proj: &project::Project) -> Vec<Diag> {
    let entries = proj.toml.get("resources").map(Vec::as_slice).unwrap_or_default();
    let mut bad: Vec<Diag> = rustlib::warnings(proj)
        .into_iter()
        .map(|d| Diag::new(&d.file, d.line, tr("a library in Rust does not work with --target wasm yet", "biblioteka w Ruście nie działa jeszcze z --target wasm")))
        .collect();
    for e in entries {
        let why = match kind_of(e) {
            "Terminal" | "Clock" | "Random" | "Files" | "Window" | "Speaker" | "Threads" => continue,
            ty => t!("{} does not work in WebAssembly; these do: Terminal, Clock, Random, Files, Window, Speaker and Threads",
                "{} nie działa w WebAssembly; działają Terminal, Clock, Random, Files, Window, Speaker i Threads", ty),
        };
        bad.push(Diag::new("sowa.toml", e.line, t!("resource {}: {}", "zasób {}: {}", e.key, why)));
    }
    bad
}

fn check_fakes(proj: &project::Project, fakes: &[String]) -> Result<(), String> {
    let names = check::resource_names(proj, "resources");
    match fakes.iter().find(|f| !names.contains(f)) {
        Some(f) => Err(t!("--fake {}: no such resource in [resources]", "--fake {}: nie ma takiego zasobu w [resources]", f)),
        None => Ok(()),
    }
}

// „1 error”, „2 errors” albo „1 błąd”, „2 błędy”, „5 błędów”.
pub fn plural(n: usize, en: [&str; 2], pl_: [&str; 3]) -> String {
    let w = match n {
        _ if !pl() => en[(n != 1) as usize],
        1 => pl_[0],
        _ if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) => pl_[1],
        _ => pl_[2],
    };
    format!("{} {}", n, w)
}

fn find_bun() -> Option<PathBuf> {
    find_tool("SOWA_BUN", "bun", ".bun/bin/bun")
}

// Program ze zmiennej środowiska, potem z PATH, potem z katalogu domowego.
pub fn find_tool(var: &str, name: &str, in_home: &str) -> Option<PathBuf> {
    if let Ok(p) = std::env::var(var) {
        return Some(PathBuf::from(p));
    }
    if let Ok(path) = std::env::var("PATH") {
        for d in std::env::split_paths(&path) {
            let p = d.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let home = std::env::var("HOME").ok()?;
    let p = Path::new(&home).join(in_home);
    p.is_file().then_some(p)
}

fn value_json(v: &toml::Value) -> String {
    match v {
        toml::Value::Str(s) => codegen::js_str(s),
        toml::Value::Int(n) => n.to_string(),
        toml::Value::Bool(b) => b.to_string(),
        toml::Value::List(xs) => format!("[{}]", xs.iter().map(value_json).collect::<Vec<_>>().join(", ")),
        toml::Value::Table(kv) => {
            let items: Vec<String> = kv.iter().map(|(k, v)| format!("{}: {}", codegen::js_str(k), value_json(v))).collect();
            format!("{{{}}}", items.join(", "))
        }
    }
}

// Zasoby z sekcji jako obiekt JS; zasoby z `fakes` biorą opis z [resources.test].
fn resources_json(proj: &project::Project, section: &str, fakes: &[String]) -> Result<String, String> {
    let entries = proj.toml.get(section).cloned().unwrap_or_default();
    let test = proj.toml.get("resources.test").cloned().unwrap_or_default();
    let mut items = vec![];
    for e in &entries {
        let v = if fakes.contains(&e.key) {
            &test
                .iter()
                .find(|t| t.key == e.key)
                .ok_or_else(|| t!("--fake {}: it is not in [resources.test]", "--fake {}: nie ma go w [resources.test]", e.key))?
                .value
        } else {
            &e.value
        };
        items.push(format!("{}: {}", codegen::js_str(&e.key), value_json(v)));
    }
    Ok(format!("{{{}}}", items.join(", ")))
}
