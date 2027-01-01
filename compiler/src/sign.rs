// Zatwierdzanie podpisanym commitem, przy pracy bez PR albo na jednym koncie ([review] sign = true).
//
// `sowa review --approve` robi pusty commit na bieżącej gałęzi, podpisany kluczem SSH z git config,
// z wierszem `Sowa-Approved: <katalog projektu>`. Commit zatwierdza drzewo plików, na którym
// stoi, a podpis obejmuje to drzewo i rodzica, więc przeniesiony albo przepisany commit traci
// ważność. `sowa check --ci` szuka najnowszego takiego commitu z ważnym podpisem osoby
// z [review] approvers i sprawdza, czy od niego zmieniła się specyfikacja.
//
// Listę approvers zmienia się w sowa.toml, więc nowa lista działa dopiero od zatwierdzenia, które podpisał
// ktoś z poprzedniej. Dlatego zatwierdzenia sprawdza się po kolei, od pierwszego: pierwsze musi podpisać ktoś
// z jego własnej listy, a każde następne ktoś z listy zatwierdzonej przed nim. Tak samo jest z wyłączeniem
// `sign`. SOWA_APPROVERS (np. "@anna, @piotr") zastępuje te listy, gdy ktoś woli trzymać je poza repozytorium.
//
// Klucze do sprawdzenia podpisu nie mogą pochodzić z repozytorium, bo agent mógłby dopisać
// swój. `@login` bierze klucze do podpisu z konta na GitHubie (zmiana wymaga uprawnienia
// admin:ssh_signing_key, którego zwykły token nie ma). Adres e-mail bierze klucz z pliku
// allowed_signers spoza repozytorium: SOWA_ALLOWED_SIGNERS albo git config gpg.ssh.allowedSignersFile.

use crate::runtime::{pl, tr};
use crate::ast::Diag;
use crate::ci::{changed, run, short, verdict, visible_to_git};
use crate::gitlib::Temp;
use crate::project::Project;
use crate::toml::{Doc, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::{Command, Stdio};

pub const TRAILER: &str = "Sowa-Approved";

#[derive(Clone, Default)]
pub struct Review {
    pub sign: bool,
    pub approvers: Vec<String>,
}

pub fn config(toml: &Doc) -> Review {
    let es = toml.get("review").cloned().unwrap_or_default();
    let get = |k: &str| es.iter().find(|e| e.key == k).map(|e| e.value.clone());
    let approvers = match get("approvers") {
        Some(Value::List(xs)) => xs
            .iter()
            .filter_map(|x| if let Value::Str(s) = x { Some(s.clone()) } else { None })
            .collect(),
        Some(Value::Str(s)) => vec![s],
        _ => vec![],
    };
    Review {
        sign: matches!(get("sign"), Some(Value::Bool(true))),
        approvers,
    }
}

// Błędy i uwagi do [review] dla `sowa check`.
pub fn diags(p: &Project) -> (Vec<Diag>, Vec<Diag>) {
    let (mut errs, mut warns) = (vec![], vec![]);
    let Some(es) = p.toml.get("review") else {
        return (errs, warns);
    };
    for e in es {
        let ok = match (e.key.as_str(), &e.value) {
            ("approvers", Value::List(xs)) => {
                if xs.iter().any(|x| !matches!(x, Value::Str(s) if valid_approver(s))) {
                    errs.push(Diag::new(
                        "sowa.toml",
                        e.line,
                        tr("[review] approvers: each entry is a GitHub \"@login\" or an e-mail address", "[review] approvers: każdy wpis to \"@login\" z GitHuba albo adres e-mail"),
                    ));
                }
                true
            }
            ("sign", Value::Bool(_)) => true,
            ("agent", Value::Str(_)) => {
                warns.push(Diag::new("sowa.toml", e.line, tr("[review] agent: a second reviewing agent does not work yet", "[review] agent: drugi agent-recenzent jeszcze nie działa")));
                true
            }
            ("approvers" | "sign" | "agent", _) => {
                let want = match e.key.as_str() {
                    "approvers" => tr("a list of texts", "lista tekstów"),
                    "sign" => tr("true or false", "true albo false"),
                    _ => tr("a text", "tekst"),
                };
                errs.push(Diag::new("sowa.toml", e.line, t!("[review] {}: expected {}", "[review] {}: oczekiwano: {}", e.key, want)));
                true
            }
            _ => false,
        };
        if !ok {
            errs.push(Diag::new("sowa.toml", e.line, t!("[review] {}: unknown key (approvers, sign, agent)", "[review] {}: nieznany klucz (approvers, sign, agent)", e.key)));
        }
    }
    let cfg = config(&p.toml);
    if cfg.sign && cfg.approvers.is_empty() {
        let line = es.iter().find(|e| e.key == "sign").map(|e| e.line).unwrap_or(0);
        errs.push(Diag::new("sowa.toml", line, tr("[review] sign = true needs approvers: who can approve", "[review] sign = true potrzebuje approvers: kto może zatwierdzać")));
    }
    (errs, warns)
}

fn valid_approver(s: &str) -> bool {
    let login = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    match s.strip_prefix('@') {
        Some(l) => login(l),
        None => s.contains('@') && !s.contains(char::is_whitespace),
    }
}

// Katalog projektu względem korzenia repozytorium: "examples/invoices" albo ".".
fn project_path(p: &Project) -> Result<String, String> {
    let pre = run(&p.root, "git", &["rev-parse", "--show-prefix"])?;
    let pre = pre.trim().trim_end_matches('/');
    Ok(if pre.is_empty() { ".".into() } else { pre.into() })
}

fn git_config(root: &Path, key: &str) -> Option<String> {
    run(root, "git", &["config", key]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn approve(p: &Project) -> Result<String, String> {
    // Wyłączenie podpisu też trzeba zatwierdzić podpisem.
    if !config(&p.toml).sign && !history(p, None)?.approvals.iter().any(|a| a.cfg.sign) {
        return Err(tr("--approve: approving with a signature is off; sowa.toml needs:\n  [review]\n  approvers = [\"@login\"]\n  sign      = true",
            "--approve: zatwierdzanie podpisem jest wyłączone; w sowa.toml potrzebne:\n  [review]\n  approvers = [\"@login\"]\n  sign      = true").into());
    }
    visible_to_git(p)?;
    let dirty: Vec<String> = changed(p, "HEAD", None)?.into_iter().filter(|f| crate::ci::is_spec(p, f)).collect();
    if !dirty.is_empty() {
        return Err(t!(
            "--approve: approval covers the spec in a commit, and these files have changes outside it:\n{}\n  first commit or undo the changes",
                "--approve: zatwierdza się specyfikację z commitu, a te pliki mają zmiany poza nim:\n{}\n  najpierw commit albo cofnięcie zmian",
            dirty.iter().map(|f| format!("    {}", f)).collect::<Vec<_>>().join("\n")
        ));
    }
    if git_config(&p.root, "gpg.format").as_deref() != Some("ssh") || git_config(&p.root, "user.signingkey").is_none() {
        return Err(tr("--approve: an approval is a commit signed with an SSH key, and git has no such key set:\n  \
             git config gpg.format ssh\n  \
             git config user.signingkey ~/.ssh/id_ed25519_sk.pub\n  \
             the key must ask for confirmation on every use (a hardware key or ssh-add -c)",
            "--approve: zatwierdzenie to commit podpisany kluczem SSH, a git nie ma go ustawionego:\n  \
             git config gpg.format ssh\n  \
             git config user.signingkey ~/.ssh/id_ed25519_sk.pub\n  \
             klucz musi wymagać potwierdzenia przy każdym użyciu (klucz sprzętowy albo ssh-add -c)")
            .into());
    }
    let path = project_path(p)?;
    let head = run(&p.root, "git", &["rev-parse", "HEAD"])?;
    let msg = t!("sowa: approve the spec of {}\n\n{}: {}\n", "sowa: zatwierdzenie specyfikacji {}\n\n{}: {}\n", p.name, TRAILER, path);
    // commit-tree nie rusza indeksu: do commitu nie trafi nic, co ktoś dodał przez git add.
    // Podpis może pytać o potwierdzenie w terminalu, więc stdin i stderr idą do użytkownika.
    let out = Command::new("git")
        .current_dir(&p.root)
        .args(["commit-tree", "-S", "HEAD^{tree}", "-p", "HEAD", "-m", &msg])
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("git: {}", e))?;
    if !out.status.success() {
        return Err(tr("--approve: git did not sign, so there is no approval", "--approve: git nie złożył podpisu, zatwierdzenia nie ma").into());
    }
    let new = String::from_utf8_lossy(&out.stdout).trim().to_string();
    run(&p.root, "git", &["update-ref", "-m", "sowa review --approve", "HEAD", &new, head.trim()])?;
    Ok(t!(
        "{}: approved the spec in commit {} (signed with {})\n  after git push, sowa check --ci will accept this state",
            "{}: zatwierdzono specyfikację w commicie {} (podpis z {})\n  po git push sowa check --ci przyjmie ten stan",
        p.name,
        short(&new),
        git_config(&p.root, "user.signingkey").unwrap_or_default()
    ))
}

// Plik allowed_signers dla git i osoby, których klucz stoi pod daną nazwą. Nazwą jest numer klucza, a nie osoba,
// bo git podaje tylko pierwszą pasującą nazwę, a jeden klucz może należeć do dwóch wpisów, np. starego i nowego adresu.
struct Signers {
    text: String,
    who: HashMap<String, Vec<String>>,
    missing: Vec<String>,
}

fn signers(p: &Project, approvers: &BTreeSet<String>) -> Result<Signers, String> {
    let mut keys: Vec<(String, Vec<String>)> = vec![];
    let mut missing = vec![];
    let file = std::env::var("SOWA_ALLOWED_SIGNERS").ok().or_else(|| git_config(&p.root, "gpg.ssh.allowedSignersFile"));
    let local = file.as_ref().and_then(|f| {
        let f = f.strip_prefix("~/").map(|r| format!("{}/{}", std::env::var("HOME").unwrap_or_default(), r)).unwrap_or(f.clone());
        std::fs::read_to_string(f).ok()
    });
    for a in approvers {
        let mut found = vec![];
        if let Some(login) = a.strip_prefix('@') {
            let list = match run(&p.root, "gh", &["api", &format!("users/{}/ssh_signing_keys", login), "--jq", ".[].key"]) {
                Ok(list) => list,
                // Konta z dawnej listy może już nie być.
                Err(e) if e.contains("HTTP 404") => String::new(),
                Err(e) => return Err(t!("--ci: cannot fetch the signing keys of @{} from GitHub\n  {}", "--ci: nie da się pobrać kluczy do podpisu @{} z GitHuba\n  {}", login, e)),
            };
            found.extend(list.lines().map(str::trim).filter(|k| !k.is_empty()).map(|k| format!("namespaces=\"git\" {}", k)));
        } else if let Some(src) = &local {
            for l in src.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let Some((who, rest)) = l.split_once(char::is_whitespace) else { continue };
                if who.split(',').any(|w| w == a) {
                    found.push(rest.trim().to_string());
                }
            }
        }
        if found.is_empty() {
            missing.push(a.clone());
        }
        for k in found {
            match keys.iter_mut().find(|(x, _)| *x == k) {
                Some((_, who)) => who.push(a.clone()),
                None => keys.push((k, vec![a.clone()])),
            }
        }
    }
    let mut out = Signers { text: String::new(), who: HashMap::new(), missing };
    for (i, (key, who)) in keys.into_iter().enumerate() {
        // Certyfikat ma w sobie nazwę osoby i git porównuje ją z plikiem.
        let name = if key.contains("cert-authority") { who[0].clone() } else { format!("klucz{}", i) };
        out.text += &format!("{} {}\n", name, key);
        out.who.insert(name, who);
    }
    Ok(out)
}

// Commit z Sowa-Approved dla tego projektu.
#[derive(Default)]
struct Approval {
    id: String,
    cfg: Review,            // [review] z sowa.toml w tym commicie
    signed: bool,           // ma podpis, choćby nieznanym kluczem
    who: Vec<String>,       // osoby, których klucz złożył dobry podpis
    before: BTreeSet<usize>, // ważne zatwierdzenia w jego historii
}

struct History {
    commits: Vec<(String, Vec<String>, Option<usize>)>, // commit, jego rodzice i numer zatwierdzenia; rodzice pierwsi
    base: usize, // tyle pierwszych commitów jest w gałęzi docelowej PR
    approvals: Vec<Approval>,
}

// Historia bieżącego commitu, a w PR najpierw gałęzi docelowej.
fn history(p: &Project, base: Option<&str>) -> Result<History, String> {
    let path = project_path(p)?;
    let format = format!("--format=%H%x09%P%x09%(trailers:key={},valueonly,separator=%x09)", TRAILER);
    let log = |range: &[&str]| run(&p.root, "git", &[&["log", "--topo-order", "--reverse", &format], range].concat());
    let (old, new) = match base {
        Some(b) => (log(&[b])?, log(&["HEAD", "--not", b])?),
        None => (String::new(), log(&["HEAD"])?),
    };
    let mut h = History { commits: vec![], base: old.lines().count(), approvals: vec![] };
    for l in old.lines().chain(new.lines()) {
        let mut f = l.split('\t');
        let (id, parents) = (f.next().unwrap_or_default().to_string(), f.next().unwrap_or_default());
        let n = f.any(|t| t.trim() == path).then_some(h.approvals.len());
        if n.is_some() {
            let toml = run(&p.root, "git", &["show", &format!("{}:./sowa.toml", id)]).ok().and_then(|t| crate::toml::parse(&t).ok());
            let mut cfg = toml.map(|t| config(&t)).unwrap_or_default();
            cfg.approvers.retain(|a| valid_approver(a));
            h.approvals.push(Approval { id: id.clone(), cfg, ..Approval::default() });
        }
        h.commits.push((id, parents.split(' ').filter(|x| !x.is_empty()).map(str::to_string).collect(), n));
    }
    Ok(h)
}

// Zatwierdzenia, od których zależy bieżący commit.
#[derive(Clone, Default)]
struct Chain {
    valid: BTreeSet<usize>, // ważne; kilka tylko wtedy, gdy scalono gałęzie, z których każda ma swoje
    first: BTreeSet<usize>, // podpisane, ale nie wiadomo przez kogo, np. bo klucz zniknął z konta
}

fn in_list(a: &Approval, list: &[String]) -> bool {
    a.who.iter().any(|w| list.contains(w))
}

// Listy approvers, na których musi być podpisujący następne zatwierdzenie.
fn lists<'a>(h: &'a History, c: &Chain) -> Vec<&'a [String]> {
    let from = if c.valid.is_empty() { &c.first } else { &c.valid };
    from.iter().map(|x| &h.approvals[*x].cfg).filter(|c| c.sign).map(|c| &c.approvers[..]).collect()
}

// Przechodzi commity po kolei i dla każdego zatwierdzenia sprawdza, czy podpisała je osoba z listy
// obowiązującej tuż przed nim. `at` zbiera to, co jest ważne w każdym commicie, a `start` ważne jest na początku.
fn walk(h: &mut History, fixed: Option<&[String]>, from: usize, start: &Chain, at: &mut HashMap<String, Chain>) {
    for i in from..h.commits.len() {
        let (id, parents, n) = &h.commits[i];
        let (id, n, mut c) = (id.clone(), *n, start.clone());
        for x in parents.iter().filter_map(|x| at.get(x)) {
            c.valid.extend(&x.valid);
            c.first.extend(&x.first);
        }
        // Zatwierdzenie zastąpione nowszym na jednej z gałęzi już się nie liczy.
        let old: BTreeSet<usize> = c.valid.iter().flat_map(|v: &usize| &h.approvals[*v].before).copied().collect();
        c.valid.retain(|v| !old.contains(v));
        if let Some(n) = n {
            let a = &h.approvals[n];
            let mut lists = fixed.map_or_else(|| lists(h, &c), |list| vec![list]);
            if lists.is_empty() {
                lists.push(&a.cfg.approvers);
            }
            if lists.iter().all(|l| in_list(a, l)) {
                h.approvals[n].before = old.union(&c.valid).copied().collect();
                c.valid = [n].into();
            } else if a.signed && c.valid.is_empty() && c.first.is_empty() {
                c.first = [n].into();
            }
        }
        at.insert(id, c);
    }
}

// Gałąź z własnym pierwszym zatwierdzeniem nie przegłosuje pozostałych: osobę z każdego zatwierdzenia
// muszą mieć na liście wszystkie inne.
fn agreed(h: &History, c: &Chain) -> Chain {
    let fits = |v: &usize, x: &usize| v == x || !h.approvals[*x].cfg.sign || in_list(&h.approvals[*v], &h.approvals[*x].cfg.approvers);
    let valid: BTreeSet<usize> = c.valid.iter().filter(|v| c.valid.iter().all(|x| fits(v, x))).copied().collect();
    if valid.is_empty() && !c.valid.is_empty() {
        return Chain { valid, first: c.valid.clone() };
    }
    Chain { valid, first: c.first.clone() }
}

// Zatwierdzenia ważne w commicie `head` i to, czy historia wymaga podpisu.
fn current(h: &mut History, fixed: Option<&[String]>, head: &str, base: Option<(String, &Review)>) -> (Chain, bool) {
    let mut at = HashMap::new();
    walk(h, fixed, 0, &Chain::default(), &mut at);
    let end = |h: &History, at: &HashMap<String, Chain>, id: &str| match at.get(id) {
        Some(c) if fixed.is_none() => agreed(h, c),
        c => c.cloned().unwrap_or_default(),
    };
    let own = end(h, &at, head);
    let Some((base, review)) = base else {
        let on = !lists(h, &own).is_empty();
        return (own, on);
    };
    // Gałąź PR mogła odejść przed włączeniem podpisu albo przed zmianą listy. Dlatego to, co jest tylko w niej,
    // sprawdza się tak, jakby zaczynało się od bieżącej gałęzi docelowej.
    let mut target = end(h, &at, &base);
    let known = |v: &&usize| target.valid.iter().any(|x| x == *v || h.approvals[*x].before.contains(v));
    let old: BTreeSet<usize> = own.valid.iter().filter(known).copied().collect();
    if review.sign && target.valid.is_empty() && target.first.is_empty() {
        target.first.insert(h.approvals.len());
        h.approvals.push(Approval { cfg: review.clone(), ..Approval::default() });
    }
    let on = !lists(h, &target).is_empty() || !lists(h, &own).is_empty();
    walk(h, fixed, h.base, &target, &mut at);
    let mut c = end(h, &at, head);
    // Zatwierdzenie z gałęzi docelowej sprzed odejścia nadal się liczy, gdy specyfikacja jest taka jak w nim.
    c.valid.extend(old);
    (c, on)
}

// Wersja --ci dla [review] sign = true. None, gdy projekt nie wymaga podpisu.
// `base` to gałąź docelowa PR z jej [review].
pub fn verify(p: &Project, base: Option<(&str, &Review)>) -> Result<Option<String>, String> {
    let now = config(&p.toml);
    let sign = now.sign || base.is_some_and(|(_, r)| r.sign);
    let mut h = history(p, base.map(|(b, _)| b))?;
    if !sign && !h.approvals.iter().any(|a| a.cfg.sign) {
        return Ok(None);
    }
    if run(&p.root, "git", &["rev-parse", "--is-shallow-repository"])? == "true" {
        return Err(tr("error: the repository does not have the full history, so its approvals are not visible (the checkout is too shallow)\n      needed: fetch-depth: 0",
            "błąd: w repozytorium nie ma pełnej historii, więc nie widać w niej zatwierdzeń (za płytki checkout)\n      potrzebne fetch-depth: 0").into());
    }
    let fixed: Option<Vec<String>> = std::env::var("SOWA_APPROVERS").ok().filter(|s| !s.trim().is_empty()).map(|s| s.split(',').map(|a| a.trim().to_string()).collect());
    if let Some(bad) = fixed.iter().flatten().find(|a| !valid_approver(a)) {
        return Err(t!("SOWA_APPROVERS: {:?} is neither a GitHub \"@login\" nor an e-mail address", "SOWA_APPROVERS: {:?} to nie \"@login\" z GitHuba ani adres e-mail", bad));
    }
    let people: BTreeSet<String> = match &fixed {
        Some(list) => list.iter().cloned().collect(),
        None => h.approvals.iter().flat_map(|a| &a.cfg.approvers).chain(&now.approvers).chain(base.iter().flat_map(|(_, r)| &r.approvers)).cloned().collect(),
    };
    let keys = signers(p, &people)?;
    if keys.text.is_empty() {
        return Err(t!(
            "error: no keys to check the signature ({})\n      \
             @login: Signing keys in the GitHub account; e-mail: a file from SOWA_ALLOWED_SIGNERS",
                "błąd: nie ma kluczy do sprawdzenia podpisu ({})\n      \
             @login: klucze do podpisu (Signing keys) na koncie GitHuba; e-mail: plik z SOWA_ALLOWED_SIGNERS",
            keys.missing.join(", ")
        ));
    }
    signatures(p, &mut h, &keys)?;
    let id = |commit: &str| run(&p.root, "git", &["rev-parse", commit]);
    let (c, on) = current(&mut h, fixed.as_deref(), &id("HEAD")?, base.map(|(b, r)| Ok::<_, String>((id(b)?, r))).transpose()?);
    if !sign && !on {
        return Ok(None);
    }
    // Najnowszy podpis, który się nie liczy, zwykle tłumaczy, czemu check nie przechodzi.
    let refused = h.approvals.iter().enumerate().skip(c.valid.last().map_or(0, |v| v + 1)).rfind(|(i, a)| !a.who.is_empty() && !c.valid.contains(i));
    let why = refused.map_or(String::new(), |(_, a)| {
        t!(
            "\n      the signature of {} in {} does not count: this person is not in the approvers list approved earlier\n      \
             if nobody from that list can sign any more, give the list in SOWA_APPROVERS in the CI settings",
                "\n      podpis {} z {} się nie liczy: tej osoby nie ma na liście approvers zatwierdzonej wcześniej\n      \
             gdy nikt z tamtej listy nie może już podpisać, podaj listę w SOWA_APPROVERS w ustawieniach CI",
            a.who.join(", "), short(&a.id)
        )
    });
    let mut wrong = None;
    for v in c.valid.iter().rev() {
        let a = &h.approvals[*v];
        match verdict(p, &t!("{}, signed by {}", "{}, podpis {}", short(&a.id), a.who.join(", ")), &a.id, None) {
            Ok(text) => return Ok(Some(text)),
            Err(e) => wrong = wrong.or(Some(e.replace(tr("a new approval of the PR", "ponowne zatwierdzenie PR"), tr("a new approval: sowa review --approve", "ponowne zatwierdzenie: sowa review --approve")))),
        }
    }
    let none = || {
        t!(
            "error: the spec of {} has no valid approval (a {} commit signed by someone from [review] approvers)\n      \
             needed: sowa review --approve and git push",
                "błąd: specyfikacja {} nie ma ważnego zatwierdzenia (commit {} z podpisem osoby z [review] approvers)\n      \
             potrzebne: sowa review --approve i git push",
            p.name, TRAILER
        )
    };
    Err(wrong.unwrap_or_else(none) + &why)
}

// Sprawdza podpisy wszystkich zatwierdzeń jednym wywołaniem gita.
fn signatures(p: &Project, h: &mut History, keys: &Signers) -> Result<(), String> {
    if h.approvals.is_empty() {
        return Ok(());
    }
    let tmp = Temp::new()?;
    let file = tmp.0.join("signers");
    std::fs::write(&file, &keys.text).map_err(|e| format!("{}: {}", file.display(), e))?;
    let cfg = format!("gpg.ssh.allowedSignersFile={}", file.display());
    // %G?: G to dobry podpis znanego klucza, N to brak podpisu; %GS: nazwa klucza z allowed_signers.
    let mut args = vec!["-c", &cfg, "log", "--no-walk=unsorted", "--format=%H%x09%G?%x09%GS"];
    args.extend(h.approvals.iter().map(|a| a.id.as_str()));
    let out = run(&p.root, "git", &args)?;
    for l in out.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let Some(a) = h.approvals.iter_mut().find(|a| a.id == f[0]) else { continue };
        let sig = f.get(1).copied().unwrap_or("N");
        a.signed = sig != "N";
        if sig == "G" {
            a.who = f.get(2).and_then(|k| keys.who.get(*k)).cloned().unwrap_or_default();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approvers() {
        assert!(valid_approver("@anna"));
        assert!(valid_approver("@anna-kowalska"));
        assert!(valid_approver("reviewer@intum.com"));
        assert!(!valid_approver("@"));
        assert!(!valid_approver("@org/zespol"));
        assert!(!valid_approver("anna"));
        assert!(!valid_approver("x y@z"));
    }

    // Historia: (rodzice, zatwierdzenie: kto podpisał i lista approvers z tego commitu; pusta wyłącza sign).
    // Podpisujący „?” to klucz, którego już nie ma. Wynik: numery commitów z ważnym zatwierdzeniem.
    fn valid(commits: &[(&[usize], Option<(&str, &[&str])>)], fixed: Option<&[&str]>) -> Vec<usize> {
        let texts = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut h = History { commits: vec![], base: 0, approvals: vec![] };
        for (i, (parents, approval)) in commits.iter().enumerate() {
            let n = approval.map(|(who, list)| {
                let who = if who == "?" { vec![] } else { texts(&[who]) };
                h.approvals.push(Approval { id: i.to_string(), cfg: Review { sign: !list.is_empty(), approvers: texts(list) }, signed: true, who, before: BTreeSet::new() });
                h.approvals.len() - 1
            });
            h.commits.push((i.to_string(), parents.iter().map(|x| x.to_string()).collect(), n));
        }
        let fixed = fixed.map(texts);
        let c = current(&mut h, fixed.as_deref(), &(commits.len() - 1).to_string(), None).0;
        c.valid.iter().map(|v| h.approvals[*v].id.parse().unwrap()).collect()
    }

    #[test]
    fn approval_order() {
        let (a, ab, b, both): (&[&str], &[&str], &[&str], &[&str]) = (&["@a"], &["@a", "@b"], &["@b"], &["@b", "@a"]);
        // Zwykła kolejność: nową osobę dopisuje ktoś z listy i od tej chwili ona też może zatwierdzać.
        assert_eq!(valid(&[(&[], Some(("@a", a))), (&[0], Some(("@a", ab))), (&[1], Some(("@b", ab)))], None), [2]);
        // Dopisany sam siebie nie zatwierdzi, także w dwóch krokach.
        assert_eq!(valid(&[(&[], Some(("@a", a))), (&[0], Some(("@b", ab))), (&[1], Some(("@b", b)))], None), [0]);
        // Odwołana osoba już nie zatwierdza, a wcześniejsze zatwierdzenia zostają.
        assert_eq!(valid(&[(&[], Some(("@b", ab))), (&[0], Some(("@a", a))), (&[1], Some(("@b", ab)))], None), [1]);
        // Klucz pierwszej osoby zniknął: jej nowy klucz działa, a cudzy nie.
        assert_eq!(valid(&[(&[], Some(("?", a))), (&[0], Some(("@a", a)))], None), [1]);
        assert_eq!(valid(&[(&[], Some(("?", a))), (&[0], Some(("@b", ab)))], None), []);
        // Gałąź z własnym początkiem, scalona do głównej, też nie pomaga.
        let side: &[(&[usize], Option<(&str, &[&str])>)] = &[(&[], None), (&[0], Some(("@a", a))), (&[0], Some(("@b", both))), (&[2, 1], None)];
        assert_eq!(valid(side, None), [1]);
        assert_eq!(valid(&[side, &[(&[3], Some(("@b", b)))]].concat(), None), [1]);
        assert_eq!(valid(&[side, &[(&[3], Some(("@a", a)))]].concat(), None), [4]);
        // Dwie gałęzie z zatwierdzeniami osób z tej samej listy.
        assert_eq!(valid(&[(&[], Some(("@a", ab))), (&[0], Some(("@a", ab))), (&[0], Some(("@b", ab))), (&[1, 2], None)], None), [1, 2]);
        // Zatwierdzone wyłączenie kończy kolejność, a następne włączenie zaczyna nową.
        assert_eq!(valid(&[(&[], Some(("@a", a))), (&[0], Some(("@a", &[]))), (&[1], Some(("@b", b)))], None), [2]);
        assert_eq!(valid(&[(&[], Some(("@a", a))), (&[0], Some(("@b", &[])))], None), [0]);
        // Lista spoza repozytorium zastępuje tamte.
        assert_eq!(valid(&[(&[], Some(("@a", a))), (&[0], Some(("@b", b)))], Some(&["@b"])), [1]);
    }
}
