#!/usr/bin/env python3
"""Uruchamia małe programy w Sowie z tego katalogu i porównuje stdout, stderr i kod wyjścia.

  run.py KOMPILATOR [--tryb run|build|vm|release] [--tylko NAZWA] [--jobs N] [--pamiec]

run i build to własny kompilator (`--native`), vm to zwykłe `sowa run`, a release to rustc.

Każdy program to katalog z sowa.toml, src/, impl/ i plikami:
  oczekiwane.txt  stdout
  blad.txt        stderr (brak pliku: pusty)
  kod.txt         kod wyjścia (brak pliku: 0)
  wejscie.txt     stdin
  argumenty.txt   argumenty programu, po jednym w wierszu
  fake.txt        zasoby z atrapą (`--fake`); `sowa build` nie ma tej opcji,
                  więc w trybie build taki program idzie przez `run --release`
  nie_release.txt dlaczego program nie pasuje do trybu release (plik wyłącza go tam);
                  nie_release_linux.txt robi to samo tylko na Linuksie
  pamiec_mb.txt   limit szczytowego RSS; sprawdzany z --pamiec

Program jest zawsze kopiowany do osobnego katalogu tymczasowego.
--tylko bierze program o dokładnie tej nazwie, a gdy takiego nie ma, wszystkie, które ją zawierają.
--pamiec uruchamia tylko programy z pamiec_mb.txt i mierzy sam program
(w trybie release buduje go najpierw, żeby nie mierzyć rustc).
"""

import argparse
import difflib
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
LIMIT_S = 60


def read(path, default=b""):
    try:
        with open(path, "rb") as f:
            return f.read()
    except FileNotFoundError:
        return default


def execute(cmd, cwd, stdin, deadline):
    """Zwraca (kod, stdout, stderr, szczyt RSS w MB); kod None oznacza przekroczony czas."""
    with tempfile.TemporaryFile() as i, tempfile.TemporaryFile() as o, tempfile.TemporaryFile() as e:
        i.write(stdin)
        i.seek(0)
        p = subprocess.Popen(cmd, cwd=cwd, stdin=i, stdout=o, stderr=e, start_new_session=True)
        pause = 0.001
        timed_out = False
        while True:
            pid, status, usage = os.wait4(p.pid, os.WNOHANG)
            if pid:
                break
            if time.monotonic() > deadline:
                timed_out = True
                os.killpg(p.pid, signal.SIGKILL)
                _, status, usage = os.wait4(p.pid, 0)
                break
            time.sleep(pause)
            pause = min(pause * 2, 0.05)
        p.returncode = os.waitstatus_to_exitcode(status)
        o.seek(0)
        e.seek(0)
        # ru_maxrss: bajty na macOS, kilobajty na Linuksie
        mb = usage.ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024)
        return None if timed_out else p.returncode, o.read(), e.read(), mb


def diff(name, want, got):
    a = want.decode(errors="replace").splitlines(keepends=True)
    b = got.decode(errors="replace").splitlines(keepends=True)
    lines = list(difflib.unified_diff(a, b, f"oczekiwane {name}", f"otrzymane {name}"))
    out = "".join(l if l.endswith("\n") else l + "\\ (brak końca wiersza)\n" for l in lines[:40])
    if len(lines) > 40:
        out += f"... (jeszcze {len(lines) - 40} wierszy różnic)\n"
    return out or f"{name}: różnica w bajtach: {want[:200]!r} != {got[:200]!r}\n"


def one(name, compiler, mode, memory):
    src = os.path.join(HERE, name)
    deadline = time.monotonic() + LIMIT_S
    with tempfile.TemporaryDirectory(prefix="sowa-natywny-") as tmp:
        d = os.path.join(tmp, "p")
        shutil.copytree(src, d, ignore=shutil.ignore_patterns(".sowa"))
        args = [a for a in read(os.path.join(src, "argumenty.txt")).decode().split("\n") if a]
        stdin = read(os.path.join(src, "wejscie.txt"))
        fakes = read(os.path.join(src, "fake.txt")).decode().split()
        build = not fakes and (mode == "build" or (memory and mode == "release"))
        if build:
            code, out, err, _ = execute([compiler, "build"] + ([] if mode == "release" else ["--native"]) + ["."], d, b"", deadline)
            if code != 0:
                return name, False, f"sowa build: kod {code}\n" + (out + err).decode(errors="replace"), None
            cmd = [next(p for p in (os.path.join(d, ".sowa", n) for n in ("app", "app_rs")) if os.path.exists(p))] + args
        else:
            cmd = [compiler, "run"]
            if mode != "vm":
                cmd.append("--native" if mode == "run" else "--release")
            for f in fakes:
                cmd += ["--fake", f]
            cmd += [".", "--"] + args
        code, out, err, mb = execute(cmd, d, stdin, deadline)
    # Starsze wersje curl piszą „Couldn't”, nowsze „Could not”.
    err = err.replace(b"Could not connect to server", b"Couldn't connect to server")

    report = ""
    if code is None:
        report += f"przekroczony limit {LIMIT_S} s\n"
    want_code = int(read(os.path.join(src, "kod.txt"), b"0"))
    if code is not None and code != want_code:
        report += f"kod wyjścia: oczekiwany {want_code}, otrzymany {code}\n"
    for label, file, got in (("stdout", "oczekiwane.txt", out), ("stderr", "blad.txt", err)):
        want = read(os.path.join(src, file))
        if want != got:
            report += diff(label, want, got)
    peak = None
    if memory:
        limit = float(read(os.path.join(src, "pamiec_mb.txt")))
        peak = (mb, limit)
        if mb > limit:
            report += f"pamięć: szczyt {mb:.1f} MB przekracza limit {limit:.0f} MB\n"
    return name, not report, report, peak


def main():
    ap = argparse.ArgumentParser(description="Testy generatora kodu: programy z oczekiwanym wyjściem.")
    ap.add_argument("kompilator", help="ścieżka do programu sowa")
    ap.add_argument("--tryb", choices=["run", "build", "vm", "release"], default="run")
    ap.add_argument("--tylko", metavar="NAZWA")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1, metavar="N")
    ap.add_argument("--pamiec", action="store_true", help="szczyt RSS ciężkich programów")
    opt = ap.parse_args()

    compiler = shutil.which(opt.kompilator) or opt.kompilator
    compiler = os.path.abspath(compiler)
    if not os.path.isfile(compiler):
        ap.error(f"nie ma kompilatora: {compiler}")
    names = sorted(n for n in os.listdir(HERE) if os.path.isfile(os.path.join(HERE, n, "sowa.toml")))
    if opt.tylko:
        names = [opt.tylko] if opt.tylko in names else [n for n in names if opt.tylko in n]
    if opt.pamiec:
        names = [n for n in names if os.path.isfile(os.path.join(HERE, n, "pamiec_mb.txt"))]
    if opt.tryb == "release":
        files = ["nie_release.txt"] + (["nie_release_linux.txt"] if sys.platform == "linux" else [])
        names = [n for n in names if not any(os.path.isfile(os.path.join(HERE, n, f)) for f in files)]
    if not names:
        ap.error("żaden program nie pasuje")

    start = time.monotonic()
    failed = []
    # pomiar pamięci po kolei, żeby programy sobie nie przeszkadzały
    jobs = 1 if opt.pamiec else max(1, opt.jobs)
    with ThreadPoolExecutor(jobs) as pool:
        for name, ok, report, peak in pool.map(lambda n: one(n, compiler, opt.tryb, opt.pamiec), names):
            if peak:
                print(f"{name:32} szczyt {peak[0]:8.1f} MB  (limit {peak[1]:.0f} MB)", flush=True)
            if not ok:
                failed.append(name)
                print(f"=== BŁĄD {name}\n{report}", flush=True)
    print(f"tryb {opt.tryb}: {len(names) - len(failed)}/{len(names)} zgodnych, {time.monotonic() - start:.1f} s")
    if failed:
        print("niezgodne: " + " ".join(failed))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
