// Uprawnienie Files: katalog na dysku i w pamięci, od razu (vm.rs) i przez rustc. Wszędzie mają wyjść te
// same wyniki, komunikaty i kod wyjścia. Oczekiwane wyniki są tu wpisane, bo wspólny błąd w runtime.rs
// dawałby we wszystkich wykonaniach to samo.
mod wspolne;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

// Kopia projektu pliki/ z podanym `dir` i program zbudowany przez rustc.
fn built(name: &str, dir: &str) -> PathBuf {
    let p = project("pliki", name);
    set_dir(&p, &format!("dir = {:?}", dir));
    let o = sowa(&p, &["build"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    p
}

fn set_dir(p: &Path, dir: &str) {
    let toml = fs::read_to_string(p.join("sowa.toml")).unwrap();
    let line = toml.lines().find(|l| l.starts_with("files ")).unwrap();
    fs::write(p.join("sowa.toml"), toml.replacen(line, &format!("files = {{ type = \"Files\", {} }}", dir), 1)).unwrap();
}

// Te same polecenia od razu i przez rustc. `fresh` ustawia katalog na nowo przed każdym uruchomieniem.
fn both(p: &Path, what: &str, script: &str, fresh: &dyn Fn()) -> Out {
    fresh();
    let vm = sowa(p, &["run"], script.as_bytes());
    fresh();
    let mut c = Command::new(p.join(".sowa/app_rs"));
    c.current_dir(p);
    let rs = run(c, script.as_bytes());
    same(what, &vm, &rs);
    vm
}

// Polecenia i ich wyniki po kolei, na jednym katalogu.
fn check(p: &Path, what: &str, table: &[(&str, &str)], fresh: &dyn Fn()) {
    let script: String = table.iter().map(|(c, _)| format!("{}\n", c)).collect();
    let o = both(p, what, &script, fresh);
    let out = o.text();
    for (i, ((c, want), got)) in table.iter().zip(out.lines()).enumerate() {
        assert_eq!(got, *want, "{}: polecenie {} `{}`", what, i + 1, c);
    }
    assert_eq!((o.code, o.stderr.as_str(), out.lines().count()), (Some(0), "", table.len()), "{}", what);
}

fn empty(dir: PathBuf) -> impl Fn() {
    move || {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
    }
}

#[test]
fn katalog_na_dysku_i_w_pamieci_dziala_tak_samo() {
    let name = |n: usize, c: &str| c.repeat(n);
    let (ok_x, long_x) = (format!("read|{}", name(255, "x")), format!("read|{}", name(256, "x")));
    let (ok_a, long_a) = (format!("write|{}|x", name(127, "ą")), format!("write|{}|x", name(128, "ą")));
    let table: Vec<(&str, &str)> = vec![
        // Pusty katalog.
        ("list|", "[]"),
        ("list|.", "[]"),
        ("list|brak", "NoFile"),
        ("read|a.txt", "NoFile"),
        ("lines|a.txt", "NoFile"),
        ("read_bytes|a.txt", "NoFile"),
        ("remove|a.txt", "NoFile"),
        ("each|a.txt|list,", "NoFile"),
        // Zapis, dopisanie i nadpisanie krótszą treścią.
        ("write|a.txt|ala ma~kota", "FileSaved"),
        ("read|a.txt", r#""ala ma\nkota""#),
        ("lines|a.txt", r#"["ala ma","kota"]"#),
        ("append|a.txt|~i psa~", "FileSaved"),
        ("read|a.txt", r#""ala ma\nkota\ni psa\n""#),
        ("lines|a.txt", r#"["ala ma","kota","i psa"]"#),
        ("read_bytes|a.txt", "bajty 616c61206d610a6b6f74610a69207073610a"),
        ("write|a.txt|krótko", "FileSaved"),
        ("read|a.txt", r#""krótko""#),
        // Pusty plik.
        ("write|pusty|", "FileSaved"),
        ("read|pusty", r#""""#),
        ("lines|pusty", "[]"),
        ("read_bytes|pusty", "bajty "),
        ("each|pusty|list,", "od do"),
        // Brakujące katalogi powstają przy zapisie.
        ("write|g/h/i/j.txt|głęboko", "FileSaved"),
        ("append|n/o/p.txt|dopisane do nowego", "FileSaved"),
        ("read|n/o/p.txt", r#""dopisane do nowego""#),
        ("list|", r#"["a.txt","g/","n/","pusty"]"#),
        ("list|g", r#"["h/"]"#),
        ("list|g/", r#"["h/"]"#),
        ("list|./g/h/../h", r#"["i/"]"#),
        ("list|g/h/i", r#"["j.txt"]"#),
        ("read|g/h/i/j.txt", r#""głęboko""#),
        ("read|g/./h//i/j.txt", r#""głęboko""#),
        ("read|g/h/i/j.txt/", r#""głęboko""#),
        // Katalog w miejscu pliku i plik w miejscu katalogu.
        ("read|g", "FileRefused"),
        ("read|g/", "FileRefused"),
        ("lines|g", "FileRefused"),
        ("each|g|list,", "FileRefused"),
        ("read_bytes|g", "FileRefused"),
        ("write|g|x", "FileRefused"),
        ("write_bytes|g|1", "FileRefused"),
        ("append|g|x", "FileRefused"),
        ("remove|g", "FileRefused"),
        ("remove|", "FileRefused"),
        ("remove|.", "FileRefused"),
        ("read|", "FileRefused"),
        ("write||x", "FileRefused"),
        ("list|a.txt", "FileRefused"),
        ("read|a.txt/x", "FileRefused"),
        ("write|a.txt/x|1", "FileRefused"),
        ("append|a.txt/x|1", "FileRefused"),
        ("write|a.txt/x/y/z|1", "FileRefused"),
        ("list|a.txt/x", "FileRefused"),
        ("remove|a.txt/x", "FileRefused"),
        ("read|brak/x", "NoFile"),
        ("remove|brak/x", "NoFile"),
        ("list|", r#"["a.txt","g/","n/","pusty"]"#),
        // Wyjście poza katalog przez `..`; `..` w środku katalogu działa.
        ("read|../a.txt", "FileRefused"),
        ("lines|../a.txt", "FileRefused"),
        ("each|../a.txt|list,", "FileRefused"),
        ("read_bytes|../a.txt", "FileRefused"),
        ("write|../b.txt|x", "FileRefused"),
        ("write_bytes|../b.txt|1", "FileRefused"),
        ("append|../b.txt|x", "FileRefused"),
        ("list|..", "FileRefused"),
        ("remove|../a.txt", "FileRefused"),
        ("read|g/../../a.txt", "FileRefused"),
        ("read|../dane/a.txt", "FileRefused"),
        ("read|g/../a.txt", r#""krótko""#),
        ("read|brak/../a.txt", r#""krótko""#),
        ("read|/a.txt", "FileRefused"),
        ("write|/sowa-poza|x", "FileRefused"),
        ("list|/", "FileRefused"),
        // Bajty, które nie są tekstem.
        ("write_bytes|zle.bin|255,254,0,65", "FileSaved"),
        ("read|zle.bin", "NotText"),
        ("read_bytes|zle.bin", "bajty fffe0041"),
        ("append|zle.bin|B", "FileSaved"),
        ("read_bytes|zle.bin", "bajty fffe004142"),
        ("write_bytes|bin/ok.bin|65,66,10,67", "FileSaved"),
        ("read|bin/ok.bin", r#""AB\nC""#),
        ("write_bytes|crlf|97,13,10,98,13,13,10,10,99,13", "FileSaved"),
        ("read|crlf", r#""a\r\nb\r\r\n\nc\r""#),
        ("lines|crlf", r#"["a","b\r","","c\r"]"#),
        ("write_bytes|bom|239,187,191,97", "FileSaved"),
        ("read_bytes|bom", "bajty efbbbf61"),
        ("copy|bin/ok.bin|kopia/c.bin", "FileSaved"),
        ("read_bytes|kopia/c.bin", "bajty 41420a43"),
        ("copy|brak|kopia/d.bin", "NoFile"),
        ("copy|zle.bin|g", "FileRefused"),
        ("tree|", "a.txt bin/ok.bin bom crlf g/h/i/j.txt kopia/c.bin n/o/p.txt pusty zle.bin"),
        // Usunięty plik znika, a jego katalog zostaje.
        ("list|kopia", r#"["c.bin"]"#),
        ("remove|kopia/c.bin", "FileSaved"),
        ("list|kopia", "[]"),
        ("remove|kopia/c.bin", "NoFile"),
        // Kolejność nazw nie zależy od systemu.
        ("write|s/Ż|1", "FileSaved"),
        ("write|s/ą|1", "FileSaved"),
        ("write|s/Z|1", "FileSaved"),
        ("write|s/a|1", "FileSaved"),
        ("write|s/a.|1", "FileSaved"),
        ("write|s/a0/b|1", "FileSaved"),
        ("write|s/a-|1", "FileSaved"),
        ("write|s/_|1", "FileSaved"),
        ("write|s/.ukryty|1", "FileSaved"),
        ("write|s/dwa słowa|1", "FileSaved"),
        ("list|s", r#"[".ukryty","Z","_","a","a-","a.","a0/","dwa słowa","ą","Ż"]"#),
        // Nazwy, których system by nie przyjął.
        (&ok_x, "NoFile"),
        (&long_x, "FileRefused"),
        (&ok_a, "FileSaved"),
        (&long_a, "FileRefused"),
        ("read|a\0b", "FileRefused"),
        ("write|a\0b|x", "FileRefused"),
        // Zmiana pliku w pętli po jego wierszach: pętla widzi treść ze swojego początku.
        ("write|p|1~2~3", "FileSaved"),
        ("each|p|append,p,x", "od 1=FileSaved 2=FileSaved 3=FileSaved do"),
        ("read|p", r#""1\n2\n3xxx""#),
        ("each|p|write,p,nowe~i dalej", "od 1=FileSaved 2=FileSaved 3xxx=FileSaved do"),
        ("each|p|read_bytes,p", "od nowe=bajty 6e6f77650a692064616c656a i dalej=bajty 6e6f77650a692064616c656a do"),
        ("each|p|remove,p", "od nowe=FileSaved i dalej=NoFile do"),
        ("write|p|a~b", "FileSaved"),
        ("each|p|write_bytes,p,49", "od a=FileSaved b=FileSaved do"),
        ("read|p", r#""1""#),
        ("remove|p", "FileSaved"),
        ("each|p|list,s", "NoFile"),
        // return ze środka pętli i dwie pętle po tym samym pliku naraz.
        ("write|p|1~stop~2", "FileSaved"),
        ("each|p|write,p,3", "od 1=FileSaved stop"),
        ("each|p|write,p,1~stop", "od 3=FileSaved do"),
        ("each|p|lines,p", r#"od 1=["1","stop"] stop"#),
    ];
    // Dwa zbudowane programy; budowanie to większość czasu tego testu.
    let (disk, mem) = std::thread::scope(|s| {
        let mem = s.spawn(|| built("pamiec", "memory"));
        (built("dysk", "dane"), mem.join().unwrap())
    });
    let clean = empty(disk.join("dane"));
    check(&disk, "dysk", &table, &clean);
    check(&mem, "pamięć", &table, &|| ());
    assert!(!mem.join("memory").exists(), "katalog w pamięci nie zostawia śladu na dysku");
    assert!(!disk.join("a.txt").exists() && !disk.join("b.txt").exists() && !Path::new("/sowa-poza").exists());
    links(&disk);
    no_rights(&disk);
    big_file(&disk);
    big_file(&mem);
    bad_text(&disk);
    bad_text(&mem);
    bad_dir(&disk);
    let _ = fs::remove_dir_all(&disk);
    let _ = fs::remove_dir_all(&mem);
}

// Dowiązanie działa, gdy jego cel leży w katalogu; na zewnątrz i donikąd nie prowadzi.
fn links(p: &Path) {
    let clean = empty(p.join("dane"));
    let poza = p.join("poza");
    let safe = || {
        assert_eq!(fs::read_to_string(poza.join("tajne.txt")).unwrap(), "tajne");
        assert_eq!(fs::read_dir(&poza).unwrap().count(), 1, "nic nie powstało poza katalogiem");
    };
    let fresh = || {
        if poza.exists() {
            safe();
        }
        clean();
        for d in ["dane/k", "dane2", "poza"] {
            fs::create_dir_all(p.join(d)).unwrap();
        }
        for (f, t) in [("dane/a.txt", "a"), ("dane/k/b.txt", "b"), ("dane2/c.txt", "c"), ("poza/tajne.txt", "tajne")] {
            fs::write(p.join(f), t).unwrap();
        }
        for (link, to) in [
            ("do-srodka", "a.txt"),
            ("katalog", "k"),
            ("k/w-gore", ".."),
            ("na-zewnatrz", "../poza/tajne.txt"),
            ("kat-zewnatrz", "../poza"),
            ("przez-dwa", "kat-zewnatrz/tajne.txt"),
            ("donikad", "brak.txt"),
            ("donikad-zewnatrz", "../poza/nowy.txt"),
            ("petla", "petla"),
        ] {
            symlink(to, p.join("dane").join(link)).unwrap();
        }
        symlink(p.join("dane/a.txt"), p.join("dane/pelna")).unwrap();
        symlink(poza.join("tajne.txt"), p.join("dane/pelna-zewnatrz")).unwrap();
    };
    let at = |c: &str, f: &str| c.replace('@', p.join(f).to_str().unwrap());
    let (in_dir, new_in_dir) = (at("read|@", "dane/a.txt"), at("write|@|n", "dane/nowy/n.txt"));
    let (out_read, out_write, out_list) = (at("read|@", "poza/tajne.txt"), at("write|@|x", "poza/nowy.txt"), at("list|@", "poza"));
    let near = at("read|@", "dane2/c.txt");
    let table = [
        ("read|do-srodka", r#""a""#),
        ("read|pelna", r#""a""#),
        ("read|katalog/b.txt", r#""b""#),
        ("read|k/w-gore/a.txt", r#""a""#),
        ("list|katalog", r#"["b.txt","w-gore"]"#),
        // Dowiązanie do katalogu nie ma `/`, więc przejście całego drzewa zawsze się kończy.
        ("list|k", r#"["b.txt","w-gore"]"#),
        ("tree|", "a.txt do-srodka donikad donikad-zewnatrz k/b.txt k/w-gore kat-zewnatrz katalog na-zewnatrz pelna pelna-zewnatrz petla przez-dwa"),
        ("write|do-srodka|a2", "FileSaved"),
        ("read|a.txt", r#""a2""#),
        ("append|katalog/nowy.txt|n", "FileSaved"),
        ("read|k/nowy.txt", r#""n""#),
        // Na zewnątrz.
        ("read|na-zewnatrz", "FileRefused"),
        ("lines|na-zewnatrz", "FileRefused"),
        ("each|na-zewnatrz|list,", "FileRefused"),
        ("read_bytes|na-zewnatrz", "FileRefused"),
        ("write|na-zewnatrz|x", "FileRefused"),
        ("append|na-zewnatrz|x", "FileRefused"),
        ("write_bytes|na-zewnatrz|1", "FileRefused"),
        ("read|pelna-zewnatrz", "FileRefused"),
        ("read|przez-dwa", "FileRefused"),
        ("list|kat-zewnatrz", "FileRefused"),
        ("read|kat-zewnatrz/tajne.txt", "FileRefused"),
        ("read|kat-zewnatrz/brak.txt", "FileRefused"),
        ("write|kat-zewnatrz/nowy.txt|x", "FileRefused"),
        ("write|kat-zewnatrz/n/o/wy.txt|x", "FileRefused"),
        ("remove|kat-zewnatrz/tajne.txt", "FileRefused"),
        ("copy|a.txt|kat-zewnatrz/kopia", "FileRefused"),
        // Donikąd i w kółko.
        ("read|donikad", "FileRefused"),
        ("write|donikad|x", "FileRefused"),
        ("write|donikad-zewnatrz|x", "FileRefused"),
        ("append|donikad-zewnatrz|x", "FileRefused"),
        ("read|petla", "FileRefused"),
        ("write|petla|x", "FileRefused"),
        ("list|petla", "FileRefused"),
        // Usunięcie dotyczy samego dowiązania.
        ("remove|na-zewnatrz", "FileSaved"),
        ("remove|kat-zewnatrz", "FileSaved"),
        ("remove|petla", "FileSaved"),
        ("remove|donikad", "FileSaved"),
        ("remove|do-srodka", "FileSaved"),
        ("read|a.txt", r#""a2""#),
        // Pełna ścieżka działa tylko do tego katalogu.
        (&in_dir, r#""a2""#),
        (&new_in_dir, "FileSaved"),
        ("read|nowy/n.txt", r#""n""#),
        (&out_read, "FileRefused"),
        (&out_write, "FileRefused"),
        (&out_list, "FileRefused"),
        (&near, "FileRefused"),
        ("read|../dane2/c.txt", "FileRefused"),
        ("read|/etc/passwd", "FileRefused"),
    ];
    check(p, "dowiązania", &table, &fresh);
    safe();
}

// Brak praw do pliku i do katalogu. Root ma dostęp mimo to, więc wtedy nie ma czego sprawdzać.
fn no_rights(p: &Path) {
    let clean = empty(p.join("dane"));
    let mode = |f: &str, m: u32| {
        let _ = fs::set_permissions(p.join("dane").join(f), fs::Permissions::from_mode(m));
    };
    let open = || {
        mode("do-odczytu", 0o755);
        mode("zamkniety-katalog", 0o755);
    };
    let fresh = || {
        open();
        clean();
        for f in ["zamkniety", "do-odczytu/stary", "zamkniety-katalog/x"] {
            let f = p.join("dane").join(f);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, "s").unwrap();
        }
        mode("zamkniety", 0);
        mode("do-odczytu", 0o555);
        mode("zamkniety-katalog", 0);
    };
    fresh();
    if fs::read(p.join("dane/zamkniety")).is_err() {
        let table = [
            ("read|zamkniety", "FileRefused"),
            ("lines|zamkniety", "FileRefused"),
            ("each|zamkniety|list,", "FileRefused"),
            ("read_bytes|zamkniety", "FileRefused"),
            ("write|zamkniety|x", "FileRefused"),
            ("append|zamkniety|x", "FileRefused"),
            ("read|do-odczytu/stary", r#""s""#),
            ("write|do-odczytu/nowy|x", "FileRefused"),
            ("remove|do-odczytu/stary", "FileRefused"),
            ("list|zamkniety-katalog", "FileRefused"),
            ("read|zamkniety-katalog/x", "FileRefused"),
            ("list|", r#"["do-odczytu/","zamkniety","zamkniety-katalog/"]"#),
        ];
        check(p, "brak praw", &table, &fresh);
    }
    open();
}

// Plik większy niż bufor czytnika, zmieniany w pętli po jego wierszach: pętla widzi starą treść do końca.
fn big_file(p: &Path) {
    let clean = empty(p.join("dane"));
    let line = "abcdefghij".repeat(1000);
    let text = format!("{}~", line).repeat(20);
    let write = format!("write|d|{}", text);
    for (cmd, first, next, after) in [
        ("append,d,x", "FileSaved", "FileSaved", format!("{:?}", text.replace('~', "\n") + &"x".repeat(20))),
        ("write,d,x", "FileSaved", "FileSaved", r#""x""#.into()),
        ("write_bytes,d", "nieznane polecenie", "nieznane polecenie", format!("{:?}", text.replace('~', "\n"))),
        ("remove,d", "FileSaved", "NoFile", "NoFile".into()),
    ] {
        let turns: Vec<String> = (0..20).map(|i| format!("{}={}", line, if i == 0 { first } else { next })).collect();
        let want = format!("od {} do", turns.join(" "));
        let after = after.replace("\\\\", "\\");
        for how in ["each", "all"] {
            let c = format!("{}|d|{}", how, cmd);
            check(p, &c, &[(&write, "FileSaved"), (&c, &want), ("read|d", &after)], &clean);
        }
    }
    // Zewnętrzna pętla ma stale 20 wierszy, a wewnętrzna od drugiego obrotu także wiersz z dopisanymi `x`.
    let (mut sum, mut added) = (0, 0);
    for _ in 0..20 {
        let turns = 20 + (added > 0) as usize;
        sum += turns * line.len() + 20 * line.len() + added;
        added += turns;
    }
    check(p, "dwie pętle", &[(&write, "FileSaved"), ("pairs|d", &sum.to_string())], &clean);
}

// Wiersz, który nie jest tekstem, to błąd programu z numerem wiersza i podpowiedzią.
fn bad_text(p: &Path) {
    let clean = empty(p.join("dane"));
    for c in ["lines|k/zle", "each|k/zle|list,", "all|k/zle|list,"] {
        let o = both(p, c, &format!("write_bytes|k/zle|97,10,98,10,255,10,99\n{}\nlist|\n", c), &clean);
        assert_eq!(o.text(), "FileSaved\n", "{}", c);
        assert_eq!(o.stderr, "błąd programu: files.lines(k/zle): wiersz 3 nie jest tekstem UTF-8 (surowe bajty daje read_bytes)\n");
        assert_eq!(o.code, Some(1), "{}", c);
    }
}

// Program z dir = "dane": katalogu nie ma, jest plikiem albo dowiązaniem do katalogu.
fn bad_dir(p: &Path) {
    let dane = p.join("dane");
    let gone = || {
        let _ = fs::remove_file(&dane);
        let _ = fs::remove_dir_all(&dane);
    };
    let o = both(p, "brak katalogu", "list|\n", &gone);
    assert_eq!((o.code, o.text().as_str()), (Some(1), ""));
    assert_eq!(o.stderr, "błąd programu: Files: nie ma katalogu dane (dir w sowa.toml)\n");
    let file = || {
        gone();
        fs::write(&dane, "x").unwrap();
    };
    let o = both(p, "plik zamiast katalogu", "list|\n", &file);
    assert_eq!((o.code, o.text().as_str()), (Some(1), ""));
    assert_eq!(o.stderr, "błąd programu: Files: dane to plik, a dir w sowa.toml ma być katalogiem\n");
    let link = || {
        gone();
        let _ = fs::remove_dir_all(p.join("inne"));
        fs::create_dir_all(p.join("inne")).unwrap();
        symlink("inne", &dane).unwrap();
    };
    check(p, "dir jest dowiązaniem", &[("write|k/a|1", "FileSaved"), ("list|", r#"["k/"]"#), ("read|../sowa.toml", "FileRefused")], &link);
    assert!(p.join("inne/k/a").exists());
}

#[test]
fn dir_ukosnik_daje_caly_dysk() {
    let p = built("caly", "/");
    let f = p.join("nowe/a.txt");
    let f = f.to_str().unwrap();
    let (write, read, short) = (format!("write|{}|a~b", f), format!("lines|{}", f), format!("lines|{}", &f[1..]));
    let table = [(write.as_str(), "FileSaved"), (&read, r#"["a","b"]"#), (&short, r#"["a","b"]"#), ("read|/../../brak-sowa", "NoFile"), ("read|/brak-sowa", "NoFile")];
    check(&p, "dir = /", &table, &|| ());
    let _ = fs::remove_dir_all(&p);
}

#[test]
fn przyklady_projektu_i_brak_dir() {
    let p = project("pliki", "przyklady");
    for args in [&["check"][..], &["test"], &["test", "--release"]] {
        let o = sowa(&p, args, b"");
        assert_eq!(o.code, Some(0), "{:?}: {}{}", args, o.text(), o.stderr);
    }
    set_dir(&p, "args = []");
    for args in [&["run"][..], &["run", "--release"]] {
        let o = sowa(&p, args, b"list|\n");
        assert_eq!((o.code, o.text().as_str()), (Some(1), ""), "{:?}: {}", args, o.stderr);
        assert!(o.stderr.contains("Files: brak dir w sowa.toml (katalog z plikami, np. dir = \"dane\")"), "{:?}: {}", args, o.stderr);
    }
    let _ = fs::remove_dir_all(&p);
}
