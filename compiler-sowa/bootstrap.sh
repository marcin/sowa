#!/bin/sh
# Kompilator w Sowie kompiluje sam siebie. Etap 1 buduje kompilator w Ruście, etap 2 buduje etap 1,
# a etap 3 buduje etap 2. Wszystkie trzy programy mają być takie same co do bajtu.
# Działa na macOS na Apple Silicon. Gotowy kompilator to compiler-sowa/.sowa/app.
set -eu
cd "$(dirname "$0")/.."

fail() {
  echo "bootstrap: $1" >&2
  exit 1
}

# Podpis programu zawiera nazwę pliku, więc każdy etap powstaje jako .sowa/app, a potem trafia do kopii.
stage() {
  echo "etap $1: $2 build compiler-sowa"
  rm -f compiler-sowa/.sowa/app
  "$2" build --native compiler-sowa 2>"$log" || {
    grep -v '^uwaga: ' "$log" >&2
    fail "etap $1 się nie zbudował"
  }
  [ -f compiler-sowa/.sowa/app ] || fail "etap $1 nie zapisał compiler-sowa/.sowa/app"
  cp compiler-sowa/.sowa/app "compiler-sowa/.sowa/etap$1"
}

same() {
  cmp "compiler-sowa/.sowa/etap$1" "compiler-sowa/.sowa/etap$2" || fail "etapy $1 i $2 się różnią"
}

mkdir -p compiler-sowa/.sowa
log=compiler-sowa/.sowa/bootstrap.log

echo "kompilator w Ruście: cargo build --release"
(cd compiler && cargo build --release --quiet) || fail "kompilator w Ruście się nie zbudował"
rust=compiler/target/release/sowa
"$rust" dump template compiler-sowa/impl/templates || fail "nie ma szablonów programu"

stage 1 "$rust"
stage 2 compiler-sowa/.sowa/etap1
stage 3 compiler-sowa/.sowa/etap2
same 2 3
same 1 2
echo "bootstrap: etapy 1, 2 i 3 są takie same"
