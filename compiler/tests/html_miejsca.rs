// html"...": wartość od obcego klienta nie staje się kodem ani atrybutem. Gdzie escapowanie tego nie da,
// sowa check zgłasza błąd. Ten sam wynik daje `sowa run`, rustc i kompilator natywny.
#[path = "wspolne/html.rs"]
mod html;
mod wspolne;
use html::{RIGHT, SPEC, WRONG, right, wrong};
use wspolne::{Out, build, files, run, sowa};

fn project(name: &str, code: &str) -> std::path::PathBuf {
    let toml = format!("[project]\nname = \"{name}\"\n");
    files(name, &[("sowa.toml", &toml), ("src/main.sowa", SPEC), ("impl/main.impl.sowa", code)])
}

fn everywhere(dir: &std::path::Path) -> Vec<Out> {
    let mut outs = vec![sowa(dir, &["run"], b"")];
    for app in build(dir) {
        outs.push(run(std::process::Command::new(app), b""));
    }
    outs
}

#[test]
fn places_that_cannot_be_escaped() {
    let (code, lines) = wrong();
    let out = sowa(&project("html-zle", &code), &["check"], b"");
    let errors: Vec<&str> = out.stderr.lines().filter(|l| l.starts_with("błąd: ")).collect();
    for ((html, want), line) in WRONG.iter().zip(&lines) {
        // Błąd przy wartości stoi w jej linii, a niezamknięty tag w linii z `return`.
        let at = |n: usize| format!("błąd: impl/main.impl.sowa:{n}: ");
        let got = errors.iter().find(|e| e.starts_with(&at(*line)) || e.starts_with(&at(line + 1)));
        assert!(got.is_some_and(|e| e.contains(want)), "{html}\n  ma być: {want}\n  jest: {got:?}\n{}", out.stderr);
    }
    assert_eq!(errors.len(), WRONG.len(), "{}", out.stderr);
}

#[test]
fn escaped_by_place() {
    let dir = project("html-dobre", &right());
    let mut outs = everywhere(&dir);
    // Przestarzały backend, ale html"..." nadal zna.
    if std::process::Command::new("bun").arg("--version").output().is_ok() {
        outs.push(sowa(&dir, &["run", "--bun"], b""));
    }
    for out in outs {
        let text = out.text().replace("disabled\n>", "disabled>");
        assert_eq!(text.lines().count(), RIGHT.len(), "{}", out.stderr);
        for ((html, x, want), got) in RIGHT.iter().zip(text.lines()) {
            assert_eq!(got, *want, "{html} z {x}");
        }
    }
}

// Typu tej wartości check nie zna albo jej treść zależy od danych: błąd zgłasza działający program.
#[test]
fn attributes_from_html() {
    for (i, (attrs, want)) in [
        ("html\" onclick='a'\"", "atrybut onclick musi stać wprost w tagu"),
        ("html\" href='{x}'\"", "atrybut href musi stać wprost w tagu"),
        ("html\" class={x}\"", "wartość atrybutu class musi stać w cudzysłowie"),
        ("html\"><script>\"", "nie kończy się"),
        ("html\"{x}\"", "to nie są atrybuty"),
        ("html\"a='1'b='2'\"", "to nie są atrybuty"),
    ]
    .into_iter()
    .enumerate()
    {
        let code = format!("fn page(x: String) -> Html\n  a = {attrs}\n  return html\"<p{{a}}>{{x}}</p>\"\n\nfn main(terminal: Terminal)\n  terminal.write(to_string(page(\"a:b\")))\n");
        let dir = project(&format!("html-atrybuty-{i}"), &code);
        if i == 3 {
            let out = sowa(&dir, &["check"], b"");
            assert!(out.stderr.contains(want), "{attrs}: {}", out.stderr);
            continue;
        }
        for out in everywhere(&dir) {
            assert!(out.code != Some(0) && out.stderr.contains(want), "{attrs}: {:?} {}{}", out.code, out.text(), out.stderr);
        }
    }
}
