// sowa check --ci: czy specyfikacja nie zmieniła się po zatwierdzeniu PR.
//
// Zatwierdzenie to ostatnia recenzja APPROVED od właściciela z CODEOWNERS, czytana z API GitHuba
// przez `gh`. Od zatwierdzonego commitu do bieżącej głowy PR mogą się zmieniać tylko pliki bez
// właściciela, czyli zwykle impl/, a w tests/ mogą przybywać testy. Zmiana w src/, docs/, sowa.toml, docs.lock albo w pliku
// z właścicielem wymaga ponownego zatwierdzenia. Z --approved-at COMMIT zatwierdzony commit
// podaje się ręcznie, a porównanie idzie z katalogiem roboczym, bez GitHuba. Z [review] sign = true
// zatwierdzeniem jest podpisany commit (src/sign.rs), a nie recenzja PR.
//
// Kto może zatwierdzać, mówi wersja sprzed zmiany, a nie ta, którą sprawdzamy: CODEOWNERS z gałęzi
// docelowej albo approvers z ostatniej zatwierdzonej wersji. Inaczej agent dopisałby tam siebie.

use crate::runtime::{pl, tr};
use crate::cases;
use crate::check::glob_match;
use crate::parser::parse_tests;
use crate::project::{self, Project};
use crate::review::visible;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use std::process::Command;

pub fn run(root: &Path, prog: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(prog)
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {}", prog, e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("{} {}: {}", prog, args.join(" "), err));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

// Nazwy plików z polecenia gita z opcją -z. Bez niej git bierze nazwę z polską literą w cudzysłów i zapisuje
// literę jako \305\202, więc plik nie pasowałby do src/ i jego zmiany nikt by nie zauważył.
fn names(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    Ok(run(root, "git", args)?.split('\0').filter(|f| !f.is_empty()).map(str::to_string).collect())
}

// Katalog z sowa.toml zapisany tak, jak ścieżki w gicie: "./src/" to "src", a "." to "". None, gdy leży poza projektem.
fn in_git(dir: &str) -> Option<String> {
    let mut out = vec![];
    for c in Path::new(dir).components() {
        match c {
            Component::Normal(x) => out.push(x.to_str()?),
            Component::CurDir => {}
            Component::ParentDir => drop(out.pop()?),
            _ => return None,
        }
    }
    Some(out.join("/"))
}

// Czy `path` to katalog `dir` albo coś w nim. Sam katalog jest w gicie plikiem, gdy to dowiązanie albo submoduł.
fn under(path: &str, dir: &str) -> bool {
    in_git(dir).is_none_or(|d| d.is_empty() || path.strip_prefix(&d).is_some_and(|r| r.is_empty() || r.starts_with('/')))
}

// GitHub bierze pierwszy, który istnieje.
pub const OWNERS: [&str; 3] = [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"];

// Pliki projektu, których zmiana wymaga zgody właściciela.
pub fn is_spec(p: &Project, path: &str) -> bool {
    // Przy docs = "." w dokumentacji leży cały projekt, ale kod i testy nadal nią nie są.
    let code = [(&p.impl_dir, project::CODE), (&p.tests_dir, project::TESTS)];
    let under_spec = |dir: &str| {
        let inner = |d: &str| in_git(d) != in_git(dir) && in_git(d).is_some_and(|d| under(&d, dir));
        under(path, dir) && !code.iter().any(|(d, ext)| path.ends_with(ext) && under(path, d) && inner(d))
    };
    path == "sowa.toml"
        || path == crate::docslock::FILE
        || under_spec(&p.src_dir)
        || under_spec(&p.docs_dir)
        // Kodu w Ruście kompilator nie sprawdza, więc musi go przeczytać człowiek.
        || p.rust && under(path, "rust")
        // Workflow uruchamia to sprawdzenie, więc jego zmiana mogłaby je wyłączyć.
        || under(path, ".github")
        || OWNERS.contains(&path)
        || p.codeowners.iter().any(|(pat, _)| glob_match(pat, path))
}

// Porównanie z zatwierdzoną wersją widzi tylko to, co git ma pod ścieżkami projektu. Gdy treść pliku leży gdzie
// indziej albo program może powstać z czegoś innego niż kod, zmiana przeszłaby bez śladu.
pub fn visible_to_git(p: &Project) -> Result<(), String> {
    let dirs = [("src", &p.src_dir), ("impl", &p.impl_dir), ("tests", &p.tests_dir), ("docs", &p.docs_dir)];
    for (key, dir) in dirs {
        if in_git(dir).is_none() {
            return Err(t!("error: sowa.toml: {} = \"{}\" is outside the project directory, so changes there after the approval are not visible",
                "błąd: sowa.toml: {} = \"{}\" leży poza katalogiem projektu, więc nie widać tam zmian po zatwierdzeniu", key, dir));
        }
    }
    // Wiersz: „tryb hash etap<TAB>ścieżka”. 120000 to dowiązanie, a 160000 submoduł.
    for line in names(&p.root, &["ls-files", "--stage", "-z"])? {
        let Some((mode, path)) = line.split_once('\t') else { continue };
        let what = match mode.split(' ').next() {
            Some("120000") => tr("a symlink", "dowiązanie"),
            Some("160000") => tr("a submodule", "submoduł"),
            _ => continue,
        };
        let inside = |d: &str| under(path, d) || in_git(d).is_some_and(|d| under(&d, path));
        if is_spec(p, path) || dirs.iter().any(|(_, d)| inside(d)) {
            return Err(t!(
                "error: {} is {}: git sees its address and not its content, so changes there after the approval are not visible\n      \
                 needed: ordinary files",
                    "błąd: {} to {}: git widzi jego adres, a nie treść, więc nie widać tam zmian po zatwierdzeniu\n      \
                 potrzebne zwykłe pliki",
                name(path),
                what
            ));
        }
    }
    built_in_git(&p.root)
}

// Gotowy program w .sowa/ uruchamia się bez kompilacji, gdy źródła się nie zmieniły. Podłożony w repozytorium
// działałby więc zamiast kodu, który ktoś zatwierdził. Poza gitem nie ma czego sprawdzać.
pub fn built_in_git(root: &Path) -> Result<(), String> {
    match names(root, &["ls-files", "-z", "--", ":(icase).sowa"]) {
        Ok(files) if !files.is_empty() => Err(t!(
            "error: {} is in git, and .sowa/ is compiler output: the program from there would run instead of the code in the repository\n      \
             needed: git rm -r --cached .sowa and the line .sowa/ in .gitignore",
                "błąd: {} jest w gicie, a .sowa/ to wynik kompilacji: program stamtąd działałby zamiast kodu z repozytorium\n      \
             potrzebne: git rm -r --cached .sowa i wiersz .sowa/ w .gitignore",
            name(&files[0])
        )),
        _ => Ok(()),
    }
}

// Nazwa pliku do komunikatu, zawsze w jednej linii.
fn name(path: &str) -> String {
    visible(path).replace('\n', "\\n")
}

// Zmienione pliki projektu (ścieżki od katalogu projektu) między `from` a `to`,
// a bez `to` między `from` a katalogiem roboczym, razem z nowymi plikami spoza gita.
pub fn changed(p: &Project, from: &str, to: Option<&str>) -> Result<Vec<String>, String> {
    let root = &p.root;
    for c in [Some(from), to].into_iter().flatten() {
        if run(root, "git", &["cat-file", "-e", &format!("{}^{{commit}}", c)]).is_err() {
            return Err(t!(
                "error: commit {} is not in the repository (the checkout is too shallow or there was a force-push)\n      \
                 needed: fetch-depth: 0 or a new approval of the PR",
                    "błąd: nie ma commitu {} w repozytorium (za płytki checkout albo force-push)\n      \
                 potrzebne fetch-depth: 0 albo ponowne zatwierdzenie PR",
                short(c)
            ));
        }
    }
    // Bez --no-renames plik przeniesiony z tests/ byłby tylko pod nową nazwą i nikt by nie sprawdził jego starych testów.
    // --ignore-submodules=none, bo .gitmodules może kazać gitowi pomijać zmiany w submodule.
    let mut args = vec!["diff", "-z", "--name-only", "--no-renames", "--ignore-submodules=none", "--relative", from];
    if let Some(t) = to {
        args.push(t);
    }
    let mut out = names(root, &args)?;
    if to.is_none() {
        out.extend(names(root, &["ls-files", "-z", "--others", "--exclude-standard"])?);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn short(c: &str) -> &str {
    if c.len() > 7 && c.chars().all(|x| x.is_ascii_hexdigit()) {
        &c[..7]
    } else {
        c
    }
}

// Testy z zatwierdzonego commitu, których w plikach z tests/ już nie ma albo mają inną treść.
fn lost_tests(p: &Project, files: &[String], from: &str, to: Option<&str>) -> Vec<String> {
    let dir = in_git(&p.tests_dir).filter(|d| !d.is_empty()).map_or(String::new(), |d| format!("{}/", d));
    let files: Vec<&String> = files.iter().filter(|f| f.starts_with(&dir) && f.ends_with(".sowa") && !is_spec(p, f)).collect();
    let at = |c: &str, f: &str| run(&p.root, "git", &["show", &format!("{}:./{}", c, f)]).ok();
    let texts = |f: &str, src: Option<String>| -> Option<Vec<cases::Text>> {
        let Some(src) = src else { return Some(vec![]) };
        let lines: Vec<String> = src.lines().map(str::to_string).collect();
        let module = crate::project::without_ext(&f[dir.len()..]);
        parse_tests(&src, f, module).ok().map(|x| cases::texts(&x, &lines))
    };
    // Test przeniesiony do innego pliku w tests/ dalej jest.
    let new: Vec<cases::Text> = files
        .iter()
        .filter_map(|f| texts(f, to.map_or_else(|| std::fs::read_to_string(p.root.join(f)).ok(), |c| at(c, f))))
        .flatten()
        .collect();
    let mut out = vec![];
    for f in files {
        match texts(f, at(from, f)) {
            Some(old) => out.extend(old.iter().filter(|t| !new.iter().any(|n| n.covers(t))).map(|t| {
                let what = if t.shown.is_empty() { &t.owner } else { &t.shown };
                let gone = if t.kind == cases::BODY { tr("deleted or changed", "usunięte albo zmienione") } else { tr("deleted or changed", "usunięty albo zmieniony") };
                format!("{}: {} {} {}", name(f), gone, t.kind, what)
            })),
            // Zatwierdzony plik nie daje się odczytać, więc nie wiadomo, czego w nim ubyło.
            None => out.push(name(f)),
        }
    }
    out
}

// Zmiany od zatwierdzonego commitu `from` do `to` albo do katalogu roboczego. `approved` to skrót
// commitu, czasem z dopiskiem, np. „3f2a91c, podpis @anna”.
pub fn verdict(p: &Project, approved: &str, from: &str, to: Option<&str>) -> Result<String, String> {
    let files = changed(p, from, to)?;
    let lost = lost_tests(p, &files, from, to);
    let spec: Vec<String> = files.iter().filter(|f| is_spec(p, f)).map(|f| name(f)).chain(lost).collect();
    if spec.is_empty() {
        return Ok(t!("{}: the spec has not changed since the approval ({})", "{}: specyfikacja bez zmian od zatwierdzenia ({})", p.name, approved));
    }
    let list: Vec<String> = spec.iter().map(|f| format!("        {}", f)).collect();
    Err(t!(
        "error: the spec changed after the approval (approved at {})\n{}\n      needed: a new approval of the PR",
            "błąd: specyfikacja zmieniła się po zatwierdzeniu (zatwierdzone na {})\n{}\n      potrzebne ponowne zatwierdzenie PR",
        approved,
        list.join("\n")
    ))
}

pub fn verify(p: &Project, approved_at: Option<&str>) -> Result<String, String> {
    visible_to_git(p)?;
    if let Some(c) = approved_at {
        let sha = run(&p.root, "git", &["rev-parse", "--short", c]).unwrap_or_else(|_| c.to_string());
        return verdict(p, &sha, c, None);
    }
    let repo = std::env::var("GITHUB_REPOSITORY").ok();
    let (Some(repo), Some(pr)) = (&repo, pr_number()) else {
        if let Some(done) = crate::sign::verify(p, None)? {
            return Ok(done);
        }
        repo.ok_or(tr("--ci works in GitHub Actions (GITHUB_REPOSITORY); elsewhere pass --approved-at COMMIT",
            "--ci działa w GitHub Actions (GITHUB_REPOSITORY); poza nim podaj --approved-at COMMIT"))?;
        return Ok(t!("{}: this is not a PR, --ci has nothing to check", "{}: to nie jest PR, --ci nie ma czego sprawdzać", p.name));
    };
    let base = base(p, repo, &pr)?;
    let review = in_base(p, &base, "sowa.toml").and_then(|t| crate::toml::parse(&t).ok()).map(|t| crate::sign::config(&t)).unwrap_or_default();
    match crate::sign::verify(p, Some((&base, &review)))? {
        Some(done) if review.sign => Ok(done),
        // Podpis włączony dopiero w tym PR nie zastępuje recenzji. Inaczej po zgodzie w PR agent dopisałby
        // [review] ze swoim kluczem i sam zatwierdził resztę.
        _ => by_review(p, repo, &pr, &base),
    }
}

// Zatwierdzenie recenzją: ostatnie APPROVED właściciela w PR.
fn by_review(p: &Project, repo: &str, pr: &str, base: &str) -> Result<String, String> {
    let root = &p.root;
    let reviews = run(
        root,
        "gh",
        &[
            "api",
            "--paginate",
            &format!("repos/{}/pulls/{}/reviews", repo, pr),
            "--jq",
            ".[] | [.user.login, .state, .commit_id] | @tsv",
        ],
    )?;
    let none = || {
        Ok(t!(
            "{}: PR #{} has no approval from an owner in CODEOWNERS yet, the check starts after it",
                "{}: PR #{} nie ma jeszcze zatwierdzenia właściciela z CODEOWNERS, sprawdzenie ruszy po nim",
            p.name, pr
        ))
    };
    if !reviews.lines().any(|l| l.split('\t').nth(1) == Some("APPROVED")) {
        return none();
    }
    // Projekt, który dopiero powstaje, nie ma wcześniejszych właścicieli.
    let new = OWNERS.iter().all(|f| in_base(p, base, f).is_none());
    let list = if new { p.codeowners.clone() } else { project::codeowners(|f| in_base(p, base, f)) };
    let Some(approved) = latest_approval(&reviews, &owners(p, &list, repo)?) else { return none() };
    let head = run(root, "gh", &["api", &format!("repos/{}/pulls/{}", repo, pr), "--jq", ".head.sha"])?;
    verdict(p, short(&approved), &approved, Some(head.trim()))
}

// Gałąź, do której idzie PR. Przy pull_request_review GitHub nie ustawia GITHUB_BASE_REF.
fn base(p: &Project, repo: &str, pr: &str) -> Result<String, String> {
    let name = match std::env::var("GITHUB_BASE_REF").ok().filter(|b| !b.is_empty()) {
        Some(b) => b,
        None => run(&p.root, "gh", &["api", &format!("repos/{}/pulls/{}", repo, pr), "--jq", ".base.ref"])?,
    };
    let at = format!("refs/remotes/origin/{}", name);
    run(&p.root, "git", &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", at)])
        .map_err(|_| t!("error: branch origin/{} is not in the repository (the checkout is too shallow)\n      needed: fetch-depth: 0",
            "błąd: nie ma gałęzi origin/{} w repozytorium (za płytki checkout)\n      potrzebne fetch-depth: 0", name))?;
    Ok(at)
}

// Plik projektu z gałęzi docelowej; None, gdy tam go nie ma.
fn in_base(p: &Project, base: &str, file: &str) -> Option<String> {
    run(&p.root, "git", &["show", &format!("{}:./{}", base, file)]).ok()
}

// Commit z ostatniego zatwierdzenia właściciela. Wiersze: login, stan, commit (chronologicznie).
// Liczy się ostatni rozstrzygający stan każdej osoby; komentarz bez decyzji go nie zmienia,
// a późniejsze CHANGES_REQUESTED albo DISMISSED unieważnia jej zatwierdzenie.
fn latest_approval(reviews: &str, owners: &[String]) -> Option<String> {
    let mut last: BTreeMap<String, (usize, String, String)> = BTreeMap::new();
    for (i, l) in reviews.lines().enumerate() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 3 || !matches!(c[1], "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED") {
            continue;
        }
        last.insert(c[0].to_lowercase(), (i, c[1].to_string(), c[2].to_string()));
    }
    last.iter()
        .filter(|(who, (_, st, _))| st == "APPROVED" && owners.contains(*who))
        .max_by_key(|(_, (i, _, _))| *i)
        .map(|(_, (_, _, c))| c.clone())
}

// Numer PR z GITHUB_REF (refs/pull/N/merge), a w razie potrzeby z pliku zdarzenia.
fn pr_number() -> Option<String> {
    if let Ok(r) = std::env::var("GITHUB_REF") {
        if let Some(n) = r.strip_prefix("refs/pull/").and_then(|x| x.split('/').next()) {
            return Some(n.to_string());
        }
    }
    let ev = std::fs::read_to_string(std::env::var("GITHUB_EVENT_PATH").ok()?).ok()?;
    let at = ev.find("\"pull_request\"")?;
    let rest = &ev[at..];
    let n = rest.find("\"number\"")?;
    let digits: String = rest[n + 8..]
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    (!digits.is_empty()).then_some(digits)
}

// Loginy właścicieli z CODEOWNERS, małymi literami; zespoły @org/zespół rozwija API.
fn owners(p: &Project, list: &project::Owners, repo: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut all: Vec<&String> = list.iter().flat_map(|(_, os)| os.iter()).collect();
    all.sort();
    all.dedup();
    for o in all {
        let Some(o) = o.strip_prefix('@') else { continue };
        match o.split_once('/') {
            Some((org, team)) => {
                let members = run(
                    &p.root,
                    "gh",
                    &["api", "--paginate", &format!("orgs/{}/teams/{}/members", org, team), "--jq", ".[].login"],
                )
                .map_err(|e| {
                    t!(
                        "--ci: cannot read the members of team @{} ({}): the token needs read:org\n  {}",
                            "--ci: nie da się odczytać członków zespołu @{} ({}): token potrzebuje read:org\n  {}",
                        o, repo, e
                    )
                })?;
                out.extend(members.lines().map(|l| l.trim().to_lowercase()));
            }
            None => out.push(o.to_lowercase()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert!(under("src/a.sowa", "src") && under("src/a.sowa", "./src/") && under("src", "src") && under("a", "."));
        assert!(!under("src2/a.sowa", "src") && !under("impl/a.sowa", "./src"));
        assert_eq!(in_git("./a/../src/"), Some("src".into()));
        assert_eq!(in_git("../src"), None);
        assert_eq!(in_git("/src"), None);
    }

    #[test]
    fn approval() {
        let owners = vec!["anna".to_string(), "piotr".to_string()];
        let r = "agent\tAPPROVED\taaa\nAnna\tAPPROVED\tbbb\npiotr\tCOMMENTED\tccc\n";
        assert_eq!(latest_approval(r, &owners), Some("bbb".into()));
        let r = "anna\tAPPROVED\tbbb\nanna\tCHANGES_REQUESTED\tccc\n";
        assert_eq!(latest_approval(r, &owners), None);
        let r = "anna\tAPPROVED\tbbb\npiotr\tAPPROVED\tddd\n";
        assert_eq!(latest_approval(r, &owners), Some("ddd".into()));
        assert_eq!(latest_approval("agent\tAPPROVED\taaa\n", &owners), None);
    }
}
