// `files.chunks` i `terminal.chunks`: kawałki złożone razem to dokładnie plik albo wejście, każdy oprócz
// ostatniego kończy się po \n, a pamięć nie rośnie z plikiem. Oczekiwane wyjścia pochodzą z danych, bo wspólny
// błąd w runtime.rs dawałby we wszystkich wykonaniach to samo.
mod wspolne;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use wspolne::*;

// Program na wszystkie sposoby; gotowe także z kawałkiem po jednej linii (SOWA_THREADS=test).
fn both(dir: &Path, exes: &[PathBuf], prog: &[&str]) -> Vec<Command> {
    let mut all = vec![];
    for args in RUNS {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sowa"));
        c.args(*args).arg(dir).arg("--").args(prog).current_dir(dir);
        all.push(c);
    }
    for (exe, threads) in exes.iter().flat_map(|e| [(e, ""), (e, "test")]) {
        let mut c = Command::new(exe);
        c.args(prog).current_dir(dir).env("SOWA_THREADS", threads);
        all.push(c);
    }
    all
}

fn check(dir: &Path, exes: &[PathBuf], prog: &[&str], input: &[u8], want: &[u8]) {
    for c in both(dir, exes, prog) {
        let what = format!("{c:?}");
        let o = run(c, input);
        assert_eq!((o.code, o.stderr.as_str()), (Some(0), ""), "{what}");
        assert!(o.stdout == want, "{what}: {} bajtów zamiast {}", o.stdout.len(), want.len());
    }
}

// Linie losowej długości; `long` to najdłuższa. Bajty bywają spoza UTF-8, a przed \n bywa \r.
fn data(rng: &mut Rng, size: usize, long: u64, end: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(size + long as usize);
    while out.len() < size {
        for _ in 0..rng.next() % long {
            out.push(match rng.next() % 40 {
                0 => b'\r',
                1 => 0xff,
                x => b'a' + (x % 26) as u8,
            });
        }
        out.push(b'\n');
    }
    if !end {
        out.extend("ż bez końca".as_bytes());
    }
    out
}

#[test]
fn kawalki_zlozone_razem_to_caly_plik() {
    let dir = project("kawalki", "pliki");
    let exes = build(&dir);
    let mut rng = Rng(11);
    let mut all = vec![vec![], b"\n".to_vec(), b"a".to_vec(), b"a\r\n\r\n\n\xff\nz\r".to_vec(), "ż\n".repeat(3).into_bytes()];
    // Granice: pierwszy kawałek ma ok. 64 KB, drugi 2 MB, następne 8 MB, a duże czyta kilka wątków.
    for n in [65535, 65536, 65537] {
        all.push([vec![b'a'; n - 1], b"\n".to_vec()].concat());
        all.push([vec![b'a'; n - 1], b"\nb\n".to_vec()].concat());
        all.push(vec![b'a'; n]);
    }
    all.push(data(&mut rng, 3 << 20, 60, false));
    // Linia dłuższa niż kawałek.
    all.push([data(&mut rng, 1000, 60, true), vec![b'x'; 5 << 20], b"\nkoniec\n".to_vec()].concat());
    for (i, d) in all.iter().enumerate() {
        fs::write(dir.join("d"), d).unwrap();
        for how in ["copy", "list", "kept"] {
            check(&dir, &exes, &[how, "d"], b"", d);
        }
        check(&dir, &exes, &["input"], d, &[d, &b"|0"[..]].concat());
        check(&dir, &exes, &["input_list"], d, d);
        let (first, rest) = d.split_at(d.iter().position(|b| *b == b'\n').map_or(d.len(), |k| k + 1));
        // read_line daje tekst, więc pierwszy wiersz musi być poprawny; dalej bajty są dowolne.
        if std::str::from_utf8(first).is_ok() {
            let line = String::from_utf8_lossy(first);
            let line = line.strip_suffix('\n').map_or(&*line, |l| l.strip_suffix('\r').unwrap_or(l));
            check(&dir, &exes, &["rest"], d, &[line.as_bytes(), b"|", rest, b"|"].concat());
        }
        if d.len() < 100 {
            let twice = |d: &[u8], one: &[u8]| [d, one].concat();
            let lines: Vec<&[u8]> = d.split_inclusive(|b| *b == b'\n').collect();
            // Z SOWA_THREADS=test kawałkiem jest linia, więc obrotów jest więcej niż w zwykłym programie.
            for (k, c) in both(&dir, &exes, &["pairs", "d"]).into_iter().enumerate() {
                let test = k >= RUNS.len() && (k - RUNS.len()) % 2 == 1;
                let want = if test { lines.iter().flat_map(|l| twice(d, l)).collect() } else { twice(d, d) };
                assert!(run(c, b"").stdout == want, "plik {i}, wykonanie {k}");
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

// Kawałek kończy się po całej linii, a rozmiary rosną, żeby początek pliku był od razu.
#[test]
fn kawalek_konczy_sie_po_linii() {
    let dir = project("kawalki", "rozmiary");
    let exes = build(&dir);
    let line = "0123456789abcde\r\n";
    let d = line.repeat(12 << 16);
    fs::write(dir.join("d"), &d).unwrap();
    for (k, c) in both(&dir, &exes, &["sizes", "d"]).into_iter().enumerate() {
        let text = run(c, b"").text();
        let sizes: Vec<usize> = text.lines().map(|x| x.parse().unwrap()).collect();
        assert_eq!(sizes.iter().sum::<usize>(), d.len());
        assert!(sizes.iter().all(|n| n % line.len() == 0), "{sizes:?}");
        if k >= RUNS.len() && (k - RUNS.len()) % 2 == 1 {
            assert!(sizes.iter().all(|n| *n == line.len()));
        } else {
            assert_eq!(sizes.len(), 4, "{sizes:?}");
            assert!(sizes[0] <= 1 << 16 && sizes[1] <= 2 << 20 && sizes[2] <= 8 << 20, "{sizes:?}");
        }
    }
    check_error(&dir, &exes);
    fs::remove_dir_all(dir).unwrap();
}

fn check_error(dir: &Path, exes: &[PathBuf]) {
    check(dir, exes, &["copy", "brak"], b"", b"NoFile");
    check(dir, exes, &["list", "brak"], b"", b"NoFile");
    check(dir, exes, &["copy", "docs"], b"", b"FileRefused");
    check(dir, exes, &["copy", "../d"], b"", b"FileRefused");
    // Plik zmieniany w pętli: kopia jest z jej początku. Każde wykonanie dostaje plik od nowa.
    let d = "ala ma kota\n".repeat(20000);
    for c in both(dir, exes, &["change", "e"]) {
        fs::write(dir.join("e"), &d).unwrap();
        let what = format!("{c:?}");
        assert!(run(c, b"").text() == d, "{what}");
        assert!(fs::read_to_string(dir.join("e")).unwrap().starts_with(&(d.clone() + "dopisane\n")), "{what}");
    }
    // Katalog zamiast pliku na wejściu.
    for how in ["input", "input_sizes"] {
        for mut c in both(dir, exes, &[how]) {
            let o = c.stdin(fs::File::open(dir).unwrap()).output().unwrap();
            assert_eq!(bare(&String::from_utf8_lossy(&o.stderr)), "błąd programu: terminal.chunks: błąd odczytu\n");
            assert_eq!((o.status.code(), o.stdout.as_slice()), (Some(1), &b""[..]));
        }
    }
    // Wejście będące plikiem idzie inną drogą niż potok: duży kawałek czyta kilka wątków, a read_line przed
    // pętlą zostawia plik w środku.
    let d = data(&mut Rng(5), 12 << 20, 90, false);
    let d = [&b"nag\r\n"[..], &d].concat();
    fs::write(dir.join("f"), &d).unwrap();
    for (how, want) in [("input", [&d, &b"|0"[..]].concat()), ("rest", [b"nag|", &d[5..], b"|"].concat())] {
        for mut c in both(dir, exes, &[how]) {
            let o = c.stdin(fs::File::open(dir.join("f")).unwrap()).output().unwrap();
            assert!(o.stdout == want && o.stderr.is_empty(), "{c:?}: {} bajtów zamiast {}", o.stdout.len(), want.len());
        }
    }
}

// Zwykłe `return` z pętli zostawia resztę niewczytaną, a wejście jest po niej puste, tak jak po `lines`.
#[test]
fn return_z_petli() {
    let dir = project("kawalki", "return");
    let exes = build(&dir);
    fs::write(dir.join("d"), "a\n").unwrap();
    check(&dir, &exes, &["first", "d"], b"", b"2");
    check(&dir, &exes, &["input_first"], b"a\n", b"2|");
    check(&dir, &exes, &["input_first"], b"", b"0|");
    let o = sowa(&dir, &["test"], b"");
    assert_eq!(o.code, Some(0), "{}{}", o.text(), o.stderr);
    fs::remove_dir_all(dir).unwrap();
}
