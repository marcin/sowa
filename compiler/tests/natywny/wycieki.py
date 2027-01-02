#!/usr/bin/env python3
"""Szuka wycieków i użycia zwolnionej pamięci w programach z tego katalogu.

  RUSTFLAGS="--cfg sowa_guard" cargo build --release --target-dir target/guard
  wycieki.py target/guard/release/sowa [KATALOG] [--prog N]

Tak zbudowany kompilator liczy bloki pamięci, a zwolniony blok zapisuje bajtami 0xdb i nie używa go drugi raz.
Program, który czyta zwolnioną pamięć, kończy się więc sygnałem albo złym wynikiem, a po zwykłym końcu
wiadomo, ile bloków zostało. Program działa dwa razy z rzędu i liczy się drugi raz: przy pierwszym powstają
rzeczy, które zostają do końca procesu, np. bufor wyjścia.
Program przerwany przez terminal.exit albo zbyt głęboką rekurencję niczego nie zwalnia, bo proces i tak się kończy.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
# LEFT to polski komunikat, a Sowa bez tego ustawienia pisze po angielsku.
ENV = {**os.environ, "SOWA_LANG": "pl"}
LEFT = re.compile("\nPAMIĘĆ: zostało (-?\\d+) bloków\n".encode())


def read(path):
    try:
        with open(path, "rb") as f:
            return f.read()
    except FileNotFoundError:
        return b""


def one(compiler, src):
    with tempfile.TemporaryDirectory(prefix="sowa-wycieki-") as tmp:
        d = os.path.join(tmp, "p")
        shutil.copytree(src, d, ignore=shutil.ignore_patterns(".sowa"))
        cmd = [compiler, "run", "--native"]
        for f in read(os.path.join(src, "fake.txt")).decode().split():
            cmd += ["--fake", f]
        cmd += [d, "--"] + [a for a in read(os.path.join(src, "argumenty.txt")).decode().split("\n") if a]
        try:
            r = subprocess.run(cmd, input=read(os.path.join(src, "wejscie.txt")), capture_output=True, timeout=60, env=ENV)
        except subprocess.TimeoutExpired:
            return "przekroczony czas", None
    left = LEFT.findall(r.stderr)
    err = LEFT.sub(b"", r.stderr)
    same = r.returncode == int(read(os.path.join(src, "kod.txt")) or 0) and r.stdout.startswith(read(os.path.join(src, "oczekiwane.txt")))
    if not same:
        return f"inny wynik, kod {r.returncode}: {err.decode(errors='replace')[:200]}", None
    return None, int(left[-1]) if left else None


def main():
    ap = argparse.ArgumentParser(description="Wycieki pamięci w programach z katalogu natywny.")
    ap.add_argument("kompilator")
    ap.add_argument("katalog", nargs="?", default=HERE)
    ap.add_argument("--prog", type=int, default=2, metavar="N", help="tyle bloków może zostać")
    opt = ap.parse_args()
    names = sorted(n for n in os.listdir(opt.katalog) if os.path.isfile(os.path.join(opt.katalog, n, "sowa.toml")))
    compiler = os.path.abspath(opt.kompilator)
    bad, cut, clean = [], [], 0
    with ThreadPoolExecutor(8) as pool:
        for name, (error, left) in zip(names, pool.map(lambda n: one(compiler, os.path.join(opt.katalog, n)), names)):
            if error or (left is not None and abs(left) > opt.prog):
                bad.append(name)
                print(f"BŁĄD {name}: {error or f'zostało {left} bloków'}")
            elif left is None:
                cut.append(name)
            else:
                clean += 1
    print(f"bez wycieków: {clean}, przerwane przed końcem: {len(cut)} ({' '.join(cut)}), błędy: {len(bad)}")
    if not clean and not bad:
        sys.exit("BŁĄD: żaden program nie podał, ile bloków zostało; zbuduj kompilator z --cfg sowa_guard")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
