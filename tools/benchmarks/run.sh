#!/usr/bin/env bash
# Sowa na tle innych języków w publicznych benchmarkach: tools/benchmarks/run.sh [--sowa KOMPILATOR]
#
# Pobiera programy z dwóch benchmarków, zawsze z tych samych commitów, buduje je z ich ustawieniami i mierzy obok
# programów z examples/benchmarks. Pomija języki, których nie ma na tym komputerze. Trwa ok. 2 minut.
#
# Tu jest tylko uruchamianie, bo program w Sowie nie może uruchamiać innych. Dane i tabela są w src/.
set -euo pipefail
export LC_ALL=en_US.UTF-8
cd "$(dirname "$0")/../.."
repo=$PWD sowa=$PWD/compiler/target/release/sowa

fail() { echo "benchmarks: $*" >&2; exit 2; }
has() { command -v "$1" > /dev/null; }

while [ $# -gt 0 ]; do
  case $1 in
    --sowa) sowa=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2 ;;
    *) fail "nieznana opcja $1" ;;
  esac
done
[ -x "$sowa" ] || (cd compiler && cargo build --release --quiet) || fail "nie buduje się kompilator"

# Pobrane i zbudowane programy zostają w target/ na następny raz.
home=$repo/compiler/target/benchmarks
mkdir -p "$home/bin"
download() {
  [ ! -d "$home/$1" ] || return 0
  git init -q "$home/$1.part"
  git -C "$home/$1.part" fetch -q --depth 1 "$2" "$3" && git -C "$home/$1.part" checkout -q FETCH_HEAD || fail "nie pobiera się $2"
  mv "$home/$1.part" "$home/$1"
}
download speed-comparison https://github.com/niklas-heer/speed-comparison 99f1ae5ff9eadc3672588a1f33f4155da12e715e
download related_post_gen https://github.com/zupat/related_post_gen 0e328c3b07b1f31e93bbbedfd336e0fd8a21bf5f
leibniz=$home/speed-comparison/src
related=$home/related_post_gen/implementations

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
make() { "$sowa" run tools/benchmarks -- "$@" || fail "nie działa: $*"; }

build_sowa() {
  cp -R "examples/benchmarks/$1" "$work/$1"
  (cd "$work/$1" && rm -rf .sowa && "$sowa" build .) > "$work/$1.log" 2>&1 || { cat "$work/$1.log" >&2; fail "nie buduje się $1"; }
}
build_sowa leibniz & one=$!
build_sowa related_posts & two=$!
bin=$home/bin
if has clang; then
  clang -O3 -flto -march=native -mtune=native -fomit-frame-pointer -fno-signed-zeros -fno-trapping-math -fassociative-math "$leibniz/leibniz.c" -o "$bin/leibniz_c"
  clang -O3 -std=c11 "$related/c/main.c" -o "$bin/related_c"
fi
if has rustc; then
  rustc -C opt-level=3 -C target-cpu=native -C lto=fat -C codegen-units=1 -C panic=abort "$leibniz/leibniz.rs" -o "$bin/leibniz_rust"
  for p in rust rust_con; do (cd "$related/$p" && cargo build --release --quiet) || fail "nie buduje się $p"; done
fi
if has javac; then javac -d "$bin" "$leibniz/leibniz.java"; fi
if has swift; then (cd "$related/swift" && swift build -c release) > "$work/swift.log" 2>&1 || { cat "$work/swift.log" >&2; fail "nie buduje się swift"; }; fi
wait $one || exit 2
wait $two || exit 2
echo "programy: $SECONDS s" >&2

# run TABELA KOLUMNA JĘZYK PRÓBY KATALOG POLECENIE…: jeden pomiar to jedna linia w pliku tabeli.
TIMEFORMAT=%3Rs
run() {
  local table=$1 column=$2 language=$3 dir=$4 t
  shift 4
  case $table in
    # Cały program od startu do końca, jak w speed-comparison.
    leibniz) t=$(cd "$dir" && { time "$@" > /dev/null 2>&1; } 2>&1) || fail "$language: kod błędu" ;;
    # Samo liczenie, bez czytania i zapisu JSON-a, jak w related_post_gen. Ten czas wypisuje sam program.
    *) t=$(cd "$dir" && "$@" 2>&1 | sed -n 's/.*(w\/o IO)[^0-9]*\([0-9.]*\) *\([mµ]*s\).*/\1\2/p') ;;
  esac
  [ -n "$t" ] || fail "$language: brak czasu"
  echo "$column;$language;$t" >> "$work/$table.txt"
}

# Programy działają po kolei i na przemian. Obok siebie Swift, Node i Bun były o 7–11% wolniejsze.
echo 1000000000 > "$work/rounds.txt"
steps="1 mld kroków"
for _ in 1 2 3; do
  run leibniz "$steps" Sowa "$work" "$work/leibniz/.sowa/app_rs"
  ! has clang || run leibniz "$steps" C "$work" "$bin/leibniz_c"
  ! has rustc || run leibniz "$steps" Rust "$work" "$bin/leibniz_rust"
  ! has javac || run leibniz "$steps" Java "$work" java -cp "$bin" leibniz
  ! has node || run leibniz "$steps" Node "$work" node "$leibniz/leibniz.js"
  ! has bun || run leibniz "$steps" Bun "$work" bun run "$leibniz/leibniz.js"
done
echo "leibniz: $SECONDS s" >&2

# Programy z related_post_gen czytają ../../posts.json, a program w Sowie posts.json.
for size in 5000 20000 60000; do
  column="$((size / 1000)) tys."
  top=$work/$size dir=$work/$size/implementations/x
  mkdir -p "$dir"
  make posts $size > "$top/posts.json"
  for _ in 1 2 3 4 5; do
    run one "$column" Sowa "$top" env SOWA_THREADS=1 "$work/related_posts/.sowa/app_rs"
    run all "$column" Sowa "$top" "$work/related_posts/.sowa/app_rs"
    ! has clang || run one "$column" C "$dir" "$bin/related_c"
    ! has rustc || run one "$column" Rust "$dir" "$related/rust/target/release/rust"
    ! has rustc || run all "$column" Rust "$dir" "$related/rust_con/target/release/rust_rayon"
  done
  # Na największych danych te programy liczą sekundami, więc jeden pomiar wystarczy.
  for _ in $([ $size = 60000 ] && echo 1 || echo 1 2 3); do
    ! has swift || run one "$column" Swift "$dir" "$related/swift/.build/release/related"
    ! has node || run one "$column" Node "$dir" node "$related/js/node.js"
    ! has bun || run one "$column" Bun "$dir" bun "$related/js/bun.js"
  done
  ! has rustc || cmp "$top/related_posts_sowa.json" "$top/related_posts_rust.json" || fail "Sowa ma inny wynik niż Rust"
done
echo "podobne wpisy: $SECONDS s" >&2

# Python i Ruby liczą nawet pół minuty, więc działają naraz i po jednym razie.
pids=
slow() {
  ! has "$1" || run "${@:2}" &
  pids="$pids $!"
}
slow python3 leibniz "$steps" Python "$work" python3 "$leibniz/leibniz.py"
slow ruby leibniz "$steps" Ruby "$work" ruby --yjit --yjit-call-threshold=1 "$leibniz/leibniz.rb"
for size in 5000 20000; do
  column="$((size / 1000)) tys."
  dir=$work/$size/implementations/x
  slow python3 one "$column" Python "$dir" python3 "$related/python/related.py"
  slow ruby one "$column" Ruby "$dir" ruby "$related/ruby/related.rb"
done
for p in $pids; do wait "$p" || exit 2; done
echo "razem: $SECONDS s" >&2

echo "Szereg Leibniza, jeden wątek:"; echo
make table < "$work/leibniz.txt"
echo; echo "Podobne wpisy, jeden wątek:"; echo
make table < "$work/one.txt"
echo; echo "Podobne wpisy, wszystkie rdzenie:"; echo
make table < "$work/all.txt"
