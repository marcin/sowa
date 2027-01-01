#!/usr/bin/env python3
"""Sprawdza, czy zmiana w kompilatorze nie spowalnia programów w Sowie.

    python3 compiler/tests/szybkosc.py [--base origin/main] [--raport PLIK]

Buduje dwa kompilatory: z miejsca, w którym gałąź odeszła od --base, i z bieżącego katalogu. Oba kompilują
te same programy. Porównywana jest liczba instrukcji procesora, bo czas na zajętym komputerze zmienia się
o kilkanaście procent, a ona o ułamek procenta. Na Linuksie liczy ją valgrind, na macOS /usr/bin/time -l.

Kod 1 oznacza, że coś jest wolniejsze niż pozwala LIMIT. --raport zapisuje tabelę tylko z tym, co się
zmieniło; gdy nic się nie zmieniło, pliku nie ma.
"""

import argparse
import io
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import time
from concurrent.futures import ThreadPoolExecutor

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(REPO, "compiler", "target", "szybkosc")
MAC = sys.platform == "darwin"
JOBS = min(8, os.cpu_count() or 1)
REPEAT = 3

# Procent instrukcji: od SHOW zmiana trafia do raportu, powyżej LIMIT sprawdzenie nie przechodzi.
SHOW, LIMIT = 1.0, 3.0
# Sam kompilator ma dużo takich słowników, więc jego wyniki wahają się trochę bardziej.
SHOW_COMPILER, LIMIT_COMPILER = 2.0, 5.0
# Czas na wszystkich rdzeniach jest niedokładny. Ma wykryć tylko pętlę, która przestała się dzielić.
LIMIT_TIME = 1.5

# Od czego zależy szybkość. Bez zmian w tych plikach nie ma czego mierzyć.
SOURCES = ["compiler/src", "compiler/build.rs", "compiler/Cargo.toml", "compiler/Cargo.lock", "compiler/tests/szybkosc.py"]


def csv(rows):
    lines = [f'{i},"produkt {i * 7919 % 1000}",{i * 104729 % 100000 / 100}\n' for i in range(rows)]
    return ("id,name,price\n" + "".join(lines)).encode()


def markdown(kb):
    with open(os.path.join(REPO, "docs", "design.md"), "rb") as f:
        text = f.read()
    return text * (kb * 1024 // len(text) + 1)


def text(lines):
    return "".join(f"wiersz {i}: {'abcdefghij' * (i % 6 + 1)}\n" for i in range(lines)).encode()


# nazwa, projekt, argumenty, dane (na stdin i w pliku dane.txt), ich wielkość, czy mierzyć też czas na rdzeniach
EXAMPLES = [
    ("bmd", "examples/bmd", [], markdown, 4000, True),
    ("bcsv stats", "examples/bcsv", ["stats", "3", "dane.txt"], csv, 200_000, True),
    ("bcsv filter", "examples/bcsv", ["filter", "3", ">", "500", "dane.txt"], csv, 200_000, False),
    ("ttfx_decrypt", "examples/ttfx_decrypt", [], text, 30, False),
]


class Failed(Exception):
    pass


def git(*args):
    p = subprocess.run(["git", "-C", REPO, *args], capture_output=True)
    if p.returncode != 0:
        raise Failed("git " + " ".join(args) + ": " + p.stderr.decode(errors="replace").strip())
    return p.stdout


def compilers(sha):
    """Katalogi z kodem i gotowe kompilatory: stary i nowy. Stary zostaje w target/ na następny raz."""
    old = os.path.join(OUT, sha)
    if not os.path.isdir(old):
        part = old + ".part"
        shutil.rmtree(part, ignore_errors=True)
        with tarfile.open(fileobj=io.BytesIO(git("archive", sha, "compiler", "compiler-sowa", "examples"))) as t:
            t.extractall(part, filter="data")
        os.rename(part, old)

    def cargo(tree):
        d = os.path.join(tree, "compiler")
        env = {**os.environ, "CARGO_TARGET_DIR": os.path.join(d, "target")}
        p = subprocess.run(["cargo", "build", "--release"], cwd=d, env=env, capture_output=True)
        if p.returncode != 0:
            raise Failed(f"cargo build w {d}:\n" + p.stderr.decode(errors="replace"))
        return tree, os.path.join(d, "target", "release", "sowa")

    with ThreadPoolExecutor(2) as pool:
        return list(pool.map(cargo, [old, REPO]))


def build(work, project, native, trees):
    """Program zbudowany starym i nowym kompilatorem z tego samego kodu. None: stary go nie zbuduje."""

    def one(side, compiler, tree):
        # „stary” i „nowy” mają tyle samo liter: długość ścieżki zmienia położenie danych w pamięci.
        d = os.path.join(work, "native" if native else "rustc", side, os.path.basename(project))
        shutil.rmtree(d, ignore_errors=True)
        shutil.copytree(os.path.join(tree, project), d, ignore=shutil.ignore_patterns(".sowa"))
        p = subprocess.run([compiler, "build"] + (["--native"] if native else []) + ["."], cwd=d, capture_output=True)
        return p, os.path.join(d, ".sowa", "app" if native else "app_rs")

    (old_tree, old), (new_tree, new) = trees
    p, new_app = one("nowy", new, new_tree)
    if p.returncode != 0:
        raise Failed(f"nowy kompilator nie buduje {project}:\n" + (p.stdout + p.stderr).decode(errors="replace"))
    # Gdy kod programu używa nowej składni, stary kompilator dostaje swoją wersję.
    for tree in (new_tree, old_tree):
        if os.path.isdir(os.path.join(tree, project)):
            p, old_app = one("stary", old, tree)
            if p.returncode == 0:
                return old_app, new_app
    return None


def execute(cmd, cwd, stdin, env):
    p = subprocess.run(cmd, cwd=cwd, input=stdin, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env={**os.environ, "SEED": "1", **env})
    if p.returncode != 0:
        raise Failed(f"{' '.join(cmd)}: kod {p.returncode}\n" + p.stderr.decode(errors="replace")[-2000:])
    return p.stderr


def instructions(cmd, cwd, stdin):
    """Najmniejsza liczba instrukcji na jednym wątku z kilku uruchomień. Słowniki układają klucze losowo,
    więc pojedynczy wynik bywa o 2% większy, a najmniejszy jest prawie stały."""
    if MAC:
        cmd, pattern = ["/usr/bin/time", "-l"] + cmd, rb"(\d+)\s+instructions retired"
    else:
        tool = ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null"]
        cmd, pattern = tool + cmd, rb"I\s+refs:\s+([\d,]+)"
    found = []
    for _ in range(REPEAT):
        m = re.search(pattern, execute(cmd, cwd, stdin, {"SOWA_THREADS": "1"}))
        if not m:
            raise Failed("brak liczby instrukcji: " + " ".join(cmd))
        found.append(int(m[1].replace(b",", b"")))
    return min(found)


def fastest(apps, args, cwd, stdin):
    """Najkrótszy czas starego i nowego programu na wszystkich rdzeniach, uruchamianych na przemian."""
    best = [float("inf")] * 2
    for turn in range(11):
        for i, app in enumerate(apps):
            start = time.monotonic()
            execute([app] + args, cwd, stdin, {})
            # Pierwsze uruchomienie nowego pliku jest wolniejsze, bo system go dopiero wczytuje.
            if turn > 0:
                best[i] = min(best[i], time.monotonic() - start)
    return best


def number(x, digits=1):
    return f"{x:,.{digits}f}".replace(",", " ").replace(".", ",")


def percent(old, new):
    return (new / old - 1) * 100


def measure(trees):
    """Wiersze (nazwa, było, jest, jednostka, od ilu % pokazać, od ilu % błąd) i uwagi o rosnących danych."""
    work = os.path.join(OUT, "praca")
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    heavy = sorted(n for n in os.listdir(os.path.join(REPO, "compiler/tests/natywny")) if n.startswith("ciezki_"))
    projects = ["compiler/tests/natywny/" + n for n in heavy] + sorted({e[1] for e in EXAMPLES})
    # --native działa tylko na macOS na Apple Silicon, więc CI go nie mierzy.
    modes = [False, True] if MAC and platform.machine() == "arm64" else [False]
    targets = [(p, native) for native in modes for p in projects]

    start = time.monotonic()
    with ThreadPoolExecutor(JOBS) as pool:
        apps = dict(zip(targets, pool.map(lambda t: build(work, *t, trees), targets)))
        for (project, _), pair in apps.items():
            if pair is None:
                print(f"{project}: stary kompilator go nie zbuduje, więc nie ma z czym porównać")

        print(f"programy: {time.monotonic() - start:.0f} s", flush=True)

        jobs, growth = [], []
        for (project, native), pair in apps.items():
            if pair is None:
                continue
            suffix = " --native" if native else ""
            if project.startswith("compiler/"):
                stdin = b""
                if os.path.isfile(os.path.join(REPO, project, "wejscie.txt")):
                    with open(os.path.join(REPO, project, "wejscie.txt"), "rb") as f:
                        stdin = f.read()
                jobs.append((os.path.basename(project) + suffix, [[a] for a in pair], [work] * 2, stdin, SHOW, LIMIT))
            for name, example, args, data, size, _ in EXAMPLES:
                if example != project:
                    continue
                for n in (size, 2 * size):
                    cwd = os.path.join(work, f"{data.__name__}_{n}")
                    if not os.path.isdir(cwd):
                        os.makedirs(cwd)
                        with open(os.path.join(cwd, "dane.txt"), "wb") as f:
                            f.write(data(n))
                    with open(os.path.join(cwd, "dane.txt"), "rb") as f:
                        stdin = f.read()
                    jobs.append((f"{name}{suffix}, {'mniejsze' if n == size else 'większe'} dane", [[a] + args for a in pair], [cwd] * 2, stdin, SHOW, LIMIT))
                growth.append((name + suffix, len(jobs) - 2, len(jobs) - 1))
        for command in ("check", "test"):
            # Kompilator w Sowie to największy program, jaki mamy. Jak wyżej: nowa składnia, więc swoja wersja.
            (old_tree, old), (new_tree, new) = trees
            same = subprocess.run([old, "check", "compiler-sowa"], cwd=new_tree, capture_output=True).returncode == 0
            jobs.append((f"sowa {command} compiler-sowa", [[old, command, "compiler-sowa"], [new, command, "compiler-sowa"]],
                         [new_tree if same else old_tree, new_tree], b"", SHOW_COMPILER, LIMIT_COMPILER))

        # Liczba instrukcji nie zależy od tego, co jeszcze robi komputer, więc programy działają równolegle.
        runs = [(j[1][i], j[2][i], j[3]) for j in jobs for i in (0, 1)]
        start = time.monotonic()
        counts = list(pool.map(lambda r: instructions(*r), runs))
        print(f"liczenie instrukcji: {time.monotonic() - start:.0f} s", flush=True)
    rows = [(j[0], counts[2 * i], counts[2 * i + 1], j[4], j[5]) for i, j in enumerate(jobs)]
    notes = []
    for name, small, big in growth:
        was, now = (rows[big][k] / rows[small][k] for k in (1, 2))
        if now > was + 0.2:
            notes.append(f"`{name}`: na dwa razy większych danych {number(now)} raza więcej instrukcji, a było {number(was)}. Szukaj pętli w pętli.")

    times = []
    for name, project, args, data, size, threads in EXAMPLES:
        if threads and apps[project, False]:
            cwd = os.path.join(work, f"{data.__name__}_{2 * size}")
            with open(os.path.join(cwd, "dane.txt"), "rb") as f:
                times.append((name, *fastest(apps[project, False], args, cwd, f.read())))
    return rows, times, notes


def main():
    ap = argparse.ArgumentParser(description="Czy zmiana w kompilatorze nie spowalnia programów.")
    ap.add_argument("--base", default="origin/main", help="gałąź, z którą porównać")
    ap.add_argument("--raport", metavar="PLIK", help="tabela zmian w Markdown; bez zmian pliku nie ma")
    opt = ap.parse_args()
    if not MAC and not shutil.which("valgrind"):
        raise Failed("brak programu valgrind (apt-get install valgrind)")
    sha = git("merge-base", opt.base, "HEAD").decode().strip()[:12]
    if not git("diff", "--name-only", sha, "--", *SOURCES) and not git("ls-files", "--others", "--exclude-standard", "--", *SOURCES):
        print(f"kompilator bez zmian od {sha}, nie ma czego mierzyć")
        return 0

    start = time.monotonic()
    trees = compilers(sha)
    print(f"kompilatory: {time.monotonic() - start:.0f} s", flush=True)
    rows, times, notes = measure(trees)

    table, slower = [], []
    print(f"\n{'mln instrukcji, jeden wątek':42} {'było':>10} {'jest':>10}   zmiana")
    for name, old, new, show, limit in rows:
        change = percent(old, new)
        bad = change > limit
        print(f"{name:42} {number(old / 1e6):>10} {number(new / 1e6):>10} {change:+7.2f}%{'  ZA WOLNO' if bad else ''}")
        if abs(change) >= show:
            shown = ("+" if change > 0 else "−") + number(abs(change)) + "%"
            table.append(f"| {name} | {number(old / 1e6)} mln | {number(new / 1e6)} mln | {f'**{shown}**' if bad else shown} |")
        if bad:
            slower.append(f"{name} (limit {number(limit, 0)}%)")
    print(f"\n{'ms, wszystkie rdzenie':42} {'było':>10} {'jest':>10}")
    for name, old, new in times:
        bad = new > old * LIMIT_TIME
        print(f"{name:42} {number(old * 1e3):>10} {number(new * 1e3):>10}{'  ZA WOLNO' if bad else ''}")
        if bad:
            table.append(f"| {name}, czas na wszystkich rdzeniach | {number(old * 1e3)} ms | {number(new * 1e3)} ms | **{number(new / old)} raza dłużej** |")
            slower.append(f"{name} na wszystkich rdzeniach (limit {number(LIMIT_TIME)} raza)")
    for note in notes:
        print(note)
    print(f"\nrazem {time.monotonic() - start:.0f} s")

    if opt.raport and (table or notes):
        with open(opt.raport, "w") as f:
            head = git("rev-parse", "--short", "HEAD").decode().strip()
            f.write(f"## Szybkość\n\nTe same programy z kompilatora z `{opt.base.removeprefix('origin/')}` ({sha[:7]}) i z tej zmiany ({head}): "
                    "liczba instrukcji procesora na jednym wątku.\n\n")
            f.write("| Program | Było | Jest | Zmiana |\n|---|---|---|---|\n" + "\n".join(table) + "\n")
            f.write("".join(f"\n{note}\n" for note in notes))
            if slower:
                f.write("\n**Za wolno:** " + ", ".join(slower) + ". Popraw kompilator. Jeśli zmiana jest warta tej ceny, napisz w opisie PR "
                        "dlaczego. Scala ją wtedy administrator.\n")
    if slower:
        print("za wolno: " + ", ".join(slower))
    return 1 if slower else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failed as e:
        print(f"błąd: {e}", file=sys.stderr)
        sys.exit(2)
