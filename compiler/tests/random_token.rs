// `random.token()`: w programie klucz daje system, nawet gdy Random ma ziarno, a w testach ziarno, żeby każde
// uruchomienie testów było takie samo. Wygląd klucza we wszystkich trybach sprawdza natywny/losowy_klucz.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"klucz\"\n\n[resources]\nrandom = { type = \"Random\", seed = 1 }\n\n[resources.test]\nrandom = { type = \"Random\", seed = 1 }\n";
const IMPL: &str = "fn key(random: Random) -> String\n  return random.token()\n\nfn main(terminal: Terminal, random: Random)\n  \
                    terminal.write(to_string(random.int(1, 1000000)) + \" \" + key(random) + \"\\n\")\n";

fn spec(expected: &str) -> String {
    format!("fn key(random: Random) -> String\n  desc Nowy klucz.\n\n  example key(random) == \"{expected}\"\n\nfn main(terminal: Terminal, random: Random)\n")
}

#[test]
fn klucz_w_programie_daje_system() {
    let dir = files("klucz-program", &[("sowa.toml", TOML), ("src/main.sowa", &spec("")), ("impl/main.impl.sowa", IMPL)]);
    let mut all = vec![];
    for how in [&["run"][..], &["run", "--fake", "random"]] {
        for _ in 0..2 {
            let o = sowa(&dir, how, b"");
            assert_eq!(o.code, Some(0), "{}", o.stderr);
            all.push(o.text());
        }
    }
    for exe in build(&dir) {
        for _ in 0..2 {
            all.push(run(std::process::Command::new(&exe), b"").text());
        }
    }
    let (numbers, mut keys): (Vec<&str>, Vec<&str>) = all.iter().map(|x| x.trim_end().split_once(' ').unwrap()).unzip();
    assert!(numbers.iter().all(|n| *n == numbers[0]), "{all:?}");
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n, "{all:?}");
}

#[test]
fn klucz_w_testach_daje_ziarno() {
    let want = "3cdp7qfpna7wsbc7avkxx5dzwwnf7ri7";
    for (name, expected, code) in [("klucz-dobry", want, 0), ("klucz-zly", "a", 1)] {
        let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", &spec(expected)), ("impl/main.impl.sowa", IMPL)]);
        for how in [&["test"][..], &["test", "--release"]] {
            let o = sowa(&dir, how, b"");
            assert_eq!(o.code, Some(code), "{}{}", o.text(), o.stderr);
        }
    }
}
