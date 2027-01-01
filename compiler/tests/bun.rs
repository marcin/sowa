// Backend dla Buna jest przestarzały (Deprecated): program z nowymi funkcjami języka ma dostać z --bun
// błąd kompilacji z plikiem i linią. Test nie uruchamia Buna.
mod wspolne;
use wspolne::*;

const TOML: &str = "[project]\nname = \"bun\"\nsrc = \"src\"\nimpl = \"impl\"\n\n[resources]\nterminal = { type = \"Terminal\" }\n";

fn check(name: &str, src: &str, imp: &str) -> (Out, Out) {
    let dir = files(name, &[("sowa.toml", TOML), ("src/main.sowa", src), ("impl/main.impl.sowa", imp)]);
    let r = (sowa(&dir, &["check"], b""), sowa(&dir, &["check", "--bun"], b""));
    std::fs::remove_dir_all(dir).unwrap();
    r
}

#[test]
fn nowe_funkcje_z_bun_to_blad_kompilacji() {
    let (rust, bun) = check(
        "bun-nowe",
        "fn main(terminal: Terminal)\n\nfn half(x: Float) -> Float\n",
        "fn half(x: Float) -> Float\n  return x * 0.5\n\nfn main(terminal: Terminal)\n  m = put(empty_map(), \"a\", bit_and(6, 3))\n  for line in terminal.lines()\n    terminal.write(to_string(len(m)) + line + to_string(half(1)))\nfn install(output: ExecutableFiles) -> Int\n  return 1\nfn draw(window: Window) -> Int\n  return 1\nfn beep(speaker: Speaker) -> Int\n  return 1\nfn rest(clock: Clock)\n  clock.sleep(1)\n",
    );
    assert_eq!(rust.code, Some(0), "{}", rust.stderr);
    assert_eq!(bun.code, Some(1), "{}", bun.stderr);
    assert!(bun.stderr.starts_with("uwaga: --bun jest przestarzałe (Deprecated)"), "{}", bun.stderr);
    for (at, name) in [
        ("impl/main.impl.sowa:1", "Float"),
        ("impl/main.impl.sowa:2", "Float"),
        ("impl/main.impl.sowa:5", "put"),
        ("impl/main.impl.sowa:5", "empty_map"),
        ("impl/main.impl.sowa:5", "bit_and"),
        ("impl/main.impl.sowa:6", "metody lines"),
        ("impl/main.impl.sowa:8", "ExecutableFiles"),
        ("impl/main.impl.sowa:10", "Window"),
        ("impl/main.impl.sowa:12", "Speaker"),
        ("impl/main.impl.sowa:15", "metody sleep"),
    ] {
        let want = format!("błąd: {}: backend dla Buna jest przestarzały i nie zna {}; uruchom bez --bun\n", at, name);
        assert!(bun.stderr.contains(&want), "brak {:?} w:\n{}", want, bun.stderr);
    }
}

#[test]
fn dawne_funkcje_z_bun_nadal_sie_kompiluja() {
    let (rust, bun) = check(
        "bun-dawne",
        "fn main(terminal: Terminal)\n\nfn half(x: Money) -> Money\n",
        "fn half(x: Money) -> Money\n  return round(x * 0.5, 2)\n\nfn main(terminal: Terminal)\n  terminal.write(terminal.read() + to_string(half(3)))\n",
    );
    assert_eq!(rust.code, Some(0), "{}", rust.stderr);
    assert_eq!(bun.code, Some(0), "{}", bun.stderr);
}

#[test]
fn podmiana_elementu_listy_z_bun_to_blad_kompilacji() {
    let (rust, bun) = check(
        "bun-podmiana",
        "fn main(terminal: Terminal)\n",
        "fn main(terminal: Terminal)\n  terminal.write(to_json(replace_at([1, 2], 0, 3)))\n",
    );
    assert_eq!(rust.code, Some(0), "{}", rust.stderr);
    assert_eq!(bun.code, Some(1), "{}", bun.stderr);
    let want = "błąd: impl/main.impl.sowa:2: backend dla Buna jest przestarzały i nie zna replace_at; uruchom bez --bun\n";
    assert!(bun.stderr.contains(want), "{}", bun.stderr);
}

#[test]
fn min_max_i_parse_ints_z_bun_to_blad_kompilacji() {
    for call in ["min(1, 2)", "max(1, 2)", "parse_ints(\"1 2\") as List<Int> or []"] {
        let main = format!("fn main(terminal: Terminal)\n  terminal.write(to_json({call}))\n");
        let (rust, bun) = check("bun-min-max", "fn main(terminal: Terminal)\n", &main);
        assert_eq!(rust.code, Some(0), "{}", rust.stderr);
        assert_eq!(bun.code, Some(1), "{}", bun.stderr);
        let name = call.split('(').next().unwrap();
        let want = format!("błąd: impl/main.impl.sowa:2: backend dla Buna jest przestarzały i nie zna {name}; uruchom bez --bun\n");
        assert!(bun.stderr.contains(&want), "{}", bun.stderr);
    }
}
