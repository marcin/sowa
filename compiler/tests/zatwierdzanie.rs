// Zatwierdzanie specyfikacji: `sowa check --ci` ma zauważyć każdą zmianę po zatwierdzeniu i nie przyjąć
// zatwierdzenia od kogoś, kogo wcześniej zatwierdzona wersja nie wymienia.
mod wspolne;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

const TOML: &str = "[project]\nname = \"p\"\nsrc = \"src\"\nimpl = \"impl\"\ndocs = \"docs\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";
const SRC: &str = "fn main(terminal: Terminal)\n\nfn double(n: Int) -> Int\n  example double(2) == 4\n";
const IMPL: &str = "fn main(terminal: Terminal)\n  terminal.write(\"z kodu\\n\")\n\nfn double(n: Int) -> Int\n  return n * 2\n";

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "gpg.format=ssh"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, text: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", text]);
}

// Repozytorium z projektem w katalogu `p`. Obok leżą klucze i atrapa gh, a gałąź główna to `main`.
fn repo(name: &str, toml: &str) -> PathBuf {
    let dir = files(
        &format!("zatwierdzanie-{}", name),
        &[("p/sowa.toml", toml), ("p/docs/README.md", "# p\n"), ("p/src/main.sowa", SRC), ("p/impl/main.impl.sowa", IMPL), ("p/.gitignore", ".sowa/\n")],
    )
    .join("p");
    git(&dir, &["init", "-q", "-b", "main"]);
    commit(&dir, "projekt");
    dir
}

// `sowa check --ci` poza GitHubem albo z podanymi zmiennymi.
fn ci(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
    c.args(["check", "--ci"]).args(args).arg(dir);
    for (k, _) in std::env::vars().filter(|(k, _)| k.starts_with("GITHUB_") || k.starts_with("SOWA_A")) {
        c.env_remove(k);
    }
    c.envs(env.iter().copied());
    let out = run(c, b"");
    (out.code.unwrap(), out.text() + &out.stderr)
}

fn since_head(dir: &Path) -> (i32, String) {
    ci(dir, &["--approved-at", "HEAD"], &[])
}

#[track_caller]
fn refused(got: (i32, String), want: &str) {
    assert!(got.0 == 1 && got.1.contains(want), "kod {}, oczekiwane „{}” w:\n{}", got.0, want, got.1);
}

#[track_caller]
fn accepted(got: (i32, String)) {
    assert!(got.0 == 0, "kod {}:\n{}", got.0, got.1);
}

#[test]
fn polish_file_names() {
    let dir = repo("nazwy", TOML);
    write(&dir, "src/płatność.sowa", "fn next(n: Int) -> Int\n  example next(1) == 2\n  example next(2) == 3\n");
    write(&dir, "impl/płatność.impl.sowa", "fn next(n: Int) -> Int\n  return n + 1\n");
    write(&dir, "tests/główny.test.sowa", "test Dwa\n  1 + 1 == 2\n");
    commit(&dir, "nazwy");
    accepted(since_head(&dir));
    write(&dir, "src/płatność.sowa", "fn next(n: Int) -> Int\n  example next(1) == 2\n");
    refused(since_head(&dir), "src/płatność.sowa");
    git(&dir, &["checkout", "-q", "."]);
    std::fs::remove_file(dir.join("tests/główny.test.sowa")).unwrap();
    refused(since_head(&dir), "tests/główny.test.sowa: usunięty albo zmieniony test Dwa");
}

#[test]
fn directories_written_differently() {
    for (i, src) in ["./src", "src/", "impl/../src"].iter().enumerate() {
        let dir = repo(&format!("katalog{}", i), &TOML.replace("\"src\"", &format!("\"{}\"", src)).replace("\"docs\"", "\"./docs\""));
        accepted(since_head(&dir));
        write(&dir, "src/main.sowa", &SRC.replace("  example double(2) == 4\n", ""));
        refused(since_head(&dir), "src/main.sowa");
        git(&dir, &["checkout", "-q", "."]);
        write(&dir, "docs/README.md", "# p\n\nInaczej.\n");
        refused(since_head(&dir), "docs/README.md");
        git(&dir, &["checkout", "-q", "."]);
        write(&dir, "impl/main.impl.sowa", &IMPL.replace("n * 2", "n + n"));
        accepted(since_head(&dir));
    }
    // Dokumentacja w katalogu projektu: kod nadal można zmieniać.
    let dir = repo("katalog-docs", &TOML.replace("\"docs\"", "\".\""));
    write(&dir, "impl/main.impl.sowa", &IMPL.replace("n * 2", "n + n"));
    accepted(since_head(&dir));
    write(&dir, "docs/README.md", "# p\n\nInaczej.\n");
    refused(since_head(&dir), "docs/README.md");
    // Kod spoza projektu git pokazuje gdzie indziej.
    let dir = repo("katalog-obok", &TOML.replace("\"src\"", "\"../src\""));
    std::fs::rename(dir.join("src"), dir.join("../src")).unwrap();
    commit(&dir, "src obok");
    refused(since_head(&dir), "src = \"../src\" leży poza katalogiem projektu");
}

#[test]
fn links_and_submodules() {
    let dir = repo("dowiazanie", TOML);
    write(&dir, "shared/extra.sowa", "fn next(n: Int) -> Int\n  example next(1) == 2\n");
    write(&dir, "impl/extra.impl.sowa", "fn next(n: Int) -> Int\n  return n + 1\n");
    symlink("../shared/extra.sowa", dir.join("src/extra.sowa")).unwrap();
    commit(&dir, "dowiązanie");
    refused(since_head(&dir), "src/extra.sowa to dowiązanie");

    // Cały katalog jako dowiązanie.
    let dir = repo("dowiazanie-katalog", TOML);
    std::fs::rename(dir.join("src"), dir.join("shared")).unwrap();
    symlink("shared", dir.join("src")).unwrap();
    commit(&dir, "dowiązanie");
    refused(since_head(&dir), "src to dowiązanie");

    // Submoduł to w gicie jeden wpis z numerem commitu.
    let dir = repo("submodul", TOML);
    let head = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["update-index", "--add", "--cacheinfo", &format!("160000,{},src/lib", head)]);
    git(&dir, &["commit", "-qm", "submoduł"]);
    refused(since_head(&dir), "src/lib to submoduł");
}

#[test]
fn workflow() {
    let dir = repo("workflow", TOML);
    write(&dir, ".github/workflows/sowa.yml", "on: push\n");
    refused(since_head(&dir), ".github/workflows/sowa.yml");
}

// Podłożony gotowy program nie może działać zamiast kodu z repozytorium.
#[test]
fn built_program_in_git() {
    let dir = repo("gotowy", TOML);
    let out = sowa(&dir, &["run", "--release"], b"");
    assert_eq!((out.code, out.text()), (Some(0), "z kodu\n".into()), "{}", out.stderr);
    let exe = dir.join(".sowa/app_rs");
    std::fs::remove_file(&exe).unwrap();
    std::fs::write(&exe, "#!/bin/sh\necho podłożony\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(&dir, &["add", "-f", ".sowa"]);
    git(&dir, &["commit", "-qm", "gotowy program"]);
    refused(since_head(&dir), "git rm -r --cached .sowa");
    for cmd in ["run", "test", "build"] {
        let out = sowa(&dir, if cmd == "build" { &["build"] } else { &["run", "--release"] }, b"");
        assert!(out.code == Some(1) && out.stderr.contains("git rm -r --cached .sowa"), "{}: {}{}", cmd, out.text(), out.stderr);
    }
    // Interpreter niczego z .sowa/ nie bierze.
    let out = sowa(&dir, &["run"], b"");
    assert_eq!((out.code, out.text()), (Some(0), "z kodu\n".into()), "{}", out.stderr);
}

#[test]
fn hidden_characters_in_review() {
    let dir = repo("znaki", TOML);
    write(&dir, "tests/main.test.sowa", "test Zwykły\u{1b}[2K opis\u{200b}\n  \"\u{202e}a\" == \"\u{202e}a\"\n");
    commit(&dir, "test");
    std::fs::remove_file(dir.join("tests/main.test.sowa")).unwrap();
    let out = sowa(&dir, &["review", "--base", "HEAD"], b"");
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let text = out.text();
    assert!(!text.contains(['\u{1b}', '\u{202e}', '\u{200b}']), "{:?}", text);
    assert!(text.contains("Zwykły\\u{1b}[2K opis\\u{200b}"), "{}", text);
}

// Podpisy: klucze @anna, @agent i @nowy leżą obok projektu, a atrapa gh podaje ich części publiczne.
struct Signed {
    dir: PathBuf,
    path: String,
}

fn review_toml(approvers: &str) -> String {
    format!("{}\n[review]\nsign = true\napprovers = [{}]\n", TOML, approvers)
}

impl Signed {
    fn new(name: &str, toml: &str) -> Signed {
        let dir = repo(name, toml);
        let side = dir.parent().unwrap().to_path_buf();
        for who in ["anna", "agent", "nowy"] {
            let key = side.join(who);
            let made = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", who, "-f"]).arg(&key).status().unwrap();
            assert!(made.success());
            std::fs::copy(key.with_extension("pub"), side.join(format!("{}.keys", who))).unwrap();
        }
        let gh = side.join("bin/gh");
        write(
            &side,
            "bin/gh",
            "#!/bin/sh\n\
             side=$(cd \"$(dirname \"$0\")/..\" && pwd)\n\
             case \"$*\" in\n\
             *ssh_signing_keys*) who=${2#users/}; who=${who%/*}; [ -f \"$side/$who.keys\" ] || { echo 'gh: Not Found (HTTP 404)' >&2; exit 1; }; cut -d' ' -f1,2 \"$side/$who.keys\" ;;\n\
             */reviews*) cat \"$side/reviews\" ;;\n\
             *.head.sha*) git rev-parse HEAD ;;\n\
             *.base.ref*) echo main ;;\n\
             *) echo \"gh: $*\" >&2; exit 1 ;;\n\
             esac\n",
        );
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        write(&side, "reviews", "");
        let path = format!("{}:{}", side.join("bin").display(), std::env::var("PATH").unwrap());
        Signed { dir, path }
    }

    fn side(&self) -> &Path {
        self.dir.parent().unwrap()
    }

    fn approve(&self, who: &str) {
        let key = format!("user.signingkey={}", self.side().join(who).with_extension("pub").display());
        git(&self.dir, &["-c", &key, "commit", "-q", "--allow-empty", "-S", "-m", &format!("zatwierdzenie {}\n\nSowa-Approved: .", who)]);
    }

    fn toml(&self, text: &str) {
        write(&self.dir, "sowa.toml", text);
        commit(&self.dir, "sowa.toml");
    }

    fn check(&self, env: &[(&str, &str)]) -> (i32, String) {
        let mut all = vec![("PATH", self.path.as_str()), ("GITHUB_REPOSITORY", "x/y"), ("GITHUB_REF", "refs/heads/main")];
        all.extend(env);
        ci(&self.dir, &[], &all)
    }

    // Bieżący commit jako PR do gałęzi `main`.
    fn pr(&self) -> (i32, String) {
        self.check(&[("GITHUB_REF", "refs/pull/1/merge")])
    }

    fn branch(&self, name: &str, from: &str) {
        git(&self.dir, &["update-ref", "refs/remotes/origin/main", "main"]);
        git(&self.dir, &["checkout", "-q", "-b", name, from]);
    }

    fn reviewed(&self, who: &str) {
        let head = git(&self.dir, &["rev-parse", "HEAD"]);
        write(self.side(), "reviews", &format!("{}\tAPPROVED\t{}\n", who, head));
    }
}

#[test]
fn approver_added_by_themselves() {
    let r = Signed::new("podpis", &review_toml("\"@anna\""));
    refused(r.check(&[]), "nie ma ważnego zatwierdzenia");
    r.approve("anna");
    accepted(r.check(&[]));
    // Agent dopisuje siebie i sam to podpisuje, także drugi raz.
    r.toml(&review_toml("\"@anna\", \"@agent\""));
    r.approve("agent");
    refused(r.check(&[]), "podpis @agent");
    r.toml(&review_toml("\"@agent\""));
    r.approve("agent");
    refused(r.check(&[]), "nie ma na liście approvers zatwierdzonej wcześniej");
    // Ta sama zmiana podpisana przez kogoś z listy działa, a potem agent może już zatwierdzać.
    r.toml(&review_toml("\"@anna\", \"@agent\""));
    r.approve("anna");
    accepted(r.check(&[]));
    write(&r.dir, "src/main.sowa", &SRC.replace("== 4\n", "== 4\n  example double(3) == 6\n"));
    commit(&r.dir, "przykład");
    refused(r.check(&[]), "src/main.sowa");
    r.approve("agent");
    accepted(r.check(&[]));
}

#[test]
fn signing_turned_off() {
    let r = Signed::new("wylaczenie", &review_toml("\"@anna\""));
    r.approve("anna");
    r.toml(TOML);
    refused(r.check(&[]), "sowa.toml");
    r.approve("agent");
    refused(r.check(&[]), "sowa.toml");
    r.approve("anna");
    accepted(r.check(&[]));
}

// Zamiast anny na GitHubie jest nowy klucz albo nie ma już jej konta.
#[test]
fn lost_key() {
    let r = Signed::new("klucz", &review_toml("\"@anna\""));
    r.approve("anna");
    std::fs::copy(r.side().join("nowy.pub"), r.side().join("anna.keys")).unwrap();
    refused(r.check(&[]), "nie ma ważnego zatwierdzenia");
    r.approve("agent");
    refused(r.check(&[]), "nie ma ważnego zatwierdzenia");
    r.approve("nowy");
    accepted(r.check(&[]));

    let r = Signed::new("konto", &review_toml("\"@anna\""));
    r.approve("anna");
    std::fs::remove_file(r.side().join("anna.keys")).unwrap();
    r.toml(&review_toml("\"@nowy\""));
    r.approve("nowy");
    refused(r.check(&[]), "SOWA_APPROVERS");
    accepted(r.check(&[("SOWA_APPROVERS", "@nowy")]));
    refused(r.check(&[("SOWA_APPROVERS", "@agent")]), "nie ma ważnego zatwierdzenia");
}

#[test]
fn shallow_checkout() {
    let r = Signed::new("plytki", &review_toml("\"@anna\""));
    r.approve("anna");
    commit(&r.dir, "kod");
    let copy = r.side().join("kopia");
    git(r.side(), &["clone", "-q", "--depth=1", &format!("file://{}", r.dir.display()), copy.to_str().unwrap()]);
    let env = [("PATH", r.path.as_str()), ("GITHUB_REPOSITORY", "x/y"), ("GITHUB_REF", "refs/heads/main")];
    refused(ci(&copy, &[], &env), "fetch-depth: 0");
}

// Gałąź PR sprzed włączenia podpisu albo z własną listą nie omija listy z gałęzi głównej.
#[test]
fn pull_request_from_old_branch() {
    let r = Signed::new("stara-galaz", TOML);
    let start = git(&r.dir, &["rev-parse", "HEAD"]);
    r.toml(&review_toml("\"@anna\""));
    r.approve("anna");
    r.branch("bez-podpisu", &start);
    write(&r.dir, "src/main.sowa", &SRC.replace("  example double(2) == 4\n", ""));
    commit(&r.dir, "mniej przykładów");
    refused(r.pr(), "src/main.sowa");
    r.toml(&review_toml("\"@agent\""));
    r.approve("agent");
    refused(r.pr(), "podpis @agent");
    r.toml(&review_toml("\"@anna\""));
    r.approve("anna");
    accepted(r.pr());
    // PR tylko z kodem, gdy gałąź główna dostała w tym czasie nowe zatwierdzenie.
    git(&r.dir, &["checkout", "-q", "main"]);
    r.branch("sam-kod", "main");
    write(&r.dir, "impl/main.impl.sowa", &IMPL.replace("n * 2", "n + n"));
    commit(&r.dir, "kod");
    git(&r.dir, &["checkout", "-q", "main"]);
    write(&r.dir, "docs/README.md", "# p\n\nInaczej.\n");
    commit(&r.dir, "opis");
    r.approve("anna");
    git(&r.dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(&r.dir, &["checkout", "-q", "sam-kod"]);
    accepted(r.pr());
}

// Recenzja w PR: właścicieli wymienia CODEOWNERS z gałęzi głównej.
#[test]
fn owner_added_in_pull_request() {
    let r = Signed::new("wlasciciel", TOML);
    write(&r.dir, ".github/CODEOWNERS", "src/ @anna\n");
    commit(&r.dir, "właściciele");
    r.branch("zmiana", "main");
    write(&r.dir, ".github/CODEOWNERS", "src/ @anna @agent\n");
    write(&r.dir, "src/main.sowa", &SRC.replace("  example double(2) == 4\n", ""));
    commit(&r.dir, "nowy właściciel");
    r.reviewed("agent");
    let got = r.pr();
    assert!(got.0 == 0 && got.1.contains("nie ma jeszcze zatwierdzenia właściciela"), "{}: {}", got.0, got.1);
    r.reviewed("anna");
    let got = r.pr();
    assert!(got.0 == 0 && !got.1.contains("nie ma jeszcze"), "{}: {}", got.0, got.1);
    write(&r.dir, "src/main.sowa", SRC);
    commit(&r.dir, "zmiana po zatwierdzeniu");
    refused(r.pr(), "src/main.sowa");
    // Podpis włączony w PR nie zastępuje recenzji.
    r.toml(&review_toml("\"@agent\""));
    r.approve("agent");
    refused(r.pr(), "sowa.toml");
}

#[test]
fn approve_command() {
    let r = Signed::new("polecenie", &review_toml("\"@anna\""));
    let key = r.side().join("anna.pub");
    for (k, v) in [("user.name", "t"), ("user.email", "t@example.com"), ("gpg.format", "ssh"), ("user.signingkey", key.to_str().unwrap())] {
        git(&r.dir, &["config", k, v]);
    }
    let approve = || sowa(&r.dir, &["review", "--approve"], b"");
    let out = approve();
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    accepted(r.check(&[]));
    // Wyłączenie podpisu też zatwierdza się podpisem.
    r.toml(TOML);
    let out = approve();
    assert_eq!(out.code, Some(0), "{}{}", out.text(), out.stderr);
    accepted(r.check(&[]));
}
