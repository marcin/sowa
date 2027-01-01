#!/usr/bin/env bash
# Czy zmiana w kompilatorze spowalnia programy: tools/speed/run.sh [--base origin/main] [--report PLIK]
#
# Buduje dwa kompilatory, z miejsca, w którym gałąź odeszła od --base, i z bieżącego katalogu. Oba kompilują te
# same programy, a skrypt liczy ich instrukcje procesora. Kod 1: coś jest za wolne. Kod 2: nie udało się zmierzyć.
# --report zapisuje Markdown ze zmianami; gdy zmian nie ma, pliku też nie ma.
#
# Tu jest tylko uruchamianie, bo program w Sowie nie może uruchamiać innych. Dane, limity i raport są w src/.
set -euo pipefail
export LC_ALL=C SEED=1
cd "$(dirname "$0")/../.."
repo=$PWD base=origin/main report=
cores=$(getconf _NPROCESSORS_ONLN)

fail() { echo "speed: $*" >&2; exit 2; }
export -f fail

while [ $# -gt 0 ]; do
  case $1 in
    --base) base=$2; shift 2 ;;
    --report) report=$2; shift 2 ;;
    *) fail "nieznana opcja $1" ;;
  esac
done

sha=$(git merge-base "$base" HEAD) || fail "nie ma gałęzi $base"
sources=(compiler/src compiler/build.rs compiler/Cargo.toml compiler/Cargo.lock tools/speed)
if git diff --quiet "$sha" -- "${sources[@]}" && [ -z "$(git ls-files --others --exclude-standard -- "${sources[@]}")" ]; then
  echo "kompilator bez zmian od ${sha:0:7}, nie ma czego mierzyć"
  exit 0
fi
[ "$(uname)" = Darwin ] || command -v valgrind > /dev/null || fail "brak programu valgrind"

# Stary kompilator zostaje w target/ na następny raz.
before=$repo/compiler/target/speed/$sha
if [ ! -d "$before" ]; then
  mkdir -p "$before.part"
  git archive "$sha" compiler compiler-sowa examples | tar -x -C "$before.part"
  mv "$before.part" "$before"
fi
export repo before
compiler() { (cd "$1/compiler" && env -u CARGO_TARGET_DIR cargo build --release --quiet) || fail "nie buduje się kompilator w $1"; }
compiler "$before" & older=$!
compiler "$repo"
wait $older || exit 2
sowa=$repo/compiler/target/release/sowa
echo "kompilatory: $SECONDS s"

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
export work

# build PROJEKT TRYB STRONA: kod jest dla obu sprzed zmiany, bo pytanie brzmi, czy wolniejsze są dotychczasowe programy.
# Gdy nowy kompilator go nie przyjmuje, bo zmienił się język, dostaje kod z bieżącego katalogu.
# Katalogi old i new mają nazwy tej samej długości, bo długość ścieżki zmienia położenie danych w pamięci.
build() {
  local flag= tree=$before dir=$work/$2/$3/${1##*/}
  [ "$2" = rustc ] || flag=--native
  [ "$3" = old ] || tree=$repo
  for code in "$before" "$repo"; do
    rm -rf "${dir:?}"
    cp -R "$code/$1" "$dir"
    if (cd "$dir" && rm -rf .sowa && "$tree/compiler/target/release/sowa" build $flag .) > "$dir.log" 2>&1; then return; fi
    [ "$3" = new ] || break
  done
  cat "$dir.log" >&2
  fail "$3: nie buduje się $1"
}

# count PROGRAM|STRONA|KATALOG|WEJŚCIE|POLECENIE: liczba instrukcji na jednym wątku.
# Wejście idzie z pliku. Przy potoku system przełącza programy tysiące razy i dolicza im swoje instrukcje.
count() {
  local name side dir input command out n
  IFS='|' read -r name side dir input command <<< "$1"
  set -f
  cd "$dir"
  if [ "$(uname)" = Darwin ]; then
    out=$(SOWA_THREADS=1 /usr/bin/time -l $command 2>&1 > /dev/null < "$input") || fail "$command: $out"
    n=$(awk '/instructions retired/ { print $1 }' <<< "$out")
  else
    out=$(SOWA_THREADS=1 valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null $command 2>&1 > /dev/null < "$input") || fail "$command: $out"
    n=$(sed -n 's/.*I *refs: *//p' <<< "$out" | tr -d ,)
  fi
  [ -n "$n" ] || fail "$command: brak liczby instrukcji"
  echo "count;$name;$side;$n" >> "$work/results"
}
export -f build count

# Każda linia wejścia to jedno wywołanie funkcji, po tyle naraz, ile jest rdzeni.
each() { tr '\n' '\0' | xargs -0 -n 1 -P "$cores" bash -c "$1" _ || exit 2; }

# Ścieżki projektów nie mają spacji, a argumenty programów też nie, więc wystarczy podział na słowa.
examples="examples/bmd examples/bcsv examples/ttfx_decrypt"
heavy=$(cd "$before" && ls -d compiler/tests/natywny/ciezki_*)
# --native działa tylko na macOS na Apple Silicon, więc CI go nie mierzy.
modes=rustc
[ "$(uname -sm)" != "Darwin arm64" ] || modes="rustc native"
for mode in $modes; do
  mkdir -p "$work/$mode/old" "$work/$mode/new"
  for p in $heavy $examples; do echo "$p $mode old"; echo "$p $mode new"; done
done | each 'build $1'
echo "programy: $SECONDS s"

# Dane w dwóch wielkościach: druga jest dwa razy większa i pokazuje, czy liczba instrukcji nie rośnie za szybko.
mkdir -p "$work/bmd" "$work/csv" "$work/text" "$work/bmd ×2" "$work/csv ×2" "$work/text ×2"
make() { "$sowa" run tools/speed -- "$@" || fail "nie ma danych: $*"; }
make repeat 4000 < docs/design.md > "$work/bmd/data.txt"
make repeat 8000 < docs/design.md > "$work/bmd ×2/data.txt"
make csv 200000 > "$work/csv/data.txt"
make csv 400000 > "$work/csv ×2/data.txt"
make text 30 > "$work/text/data.txt"
make text 60 > "$work/text ×2/data.txt"

list_jobs() {
  local mode side p dir app suffix input x
  for mode in $modes; do
    app=.sowa/app_rs suffix=
    [ $mode = rustc ] || { app=.sowa/app; suffix=" --native"; }
    for side in old new; do
      dir=$work/$mode/$side
      for p in $heavy; do
        input=/dev/null
        [ ! -f "$before/$p/wejscie.txt" ] || input=$before/$p/wejscie.txt
        p=${p##*/}
        echo "$p$suffix|$side|$work|$input|$dir/$p/$app"
      done
      for x in "" " ×2"; do
        echo "bmd$suffix$x|$side|$work/bmd$x|data.txt|$dir/bmd/$app"
        echo "bcsv stats$suffix$x|$side|$work/csv$x|data.txt|$dir/bcsv/$app stats 3 data.txt"
        echo "bcsv filter$suffix$x|$side|$work/csv$x|data.txt|$dir/bcsv/$app filter 3 > 500 data.txt"
        echo "ttfx_decrypt$suffix$x|$side|$work/text$x|data.txt|$dir/ttfx_decrypt/$app"
      done
    done
  done
  # Kompilator w Sowie to największy program, jaki mamy.
  for side in old new; do
    dir=$repo
    [ $side = new ] || dir=$before
    for p in check test; do echo "sowa $p|$side|$work/$side|/dev/null|$dir/compiler/target/release/sowa $p compiler-sowa"; done
  done
}
mkdir "$work/old" "$work/new"
cp -R "$before/compiler-sowa" "$work/old/"
cp -R "$before/compiler-sowa" "$work/new/"
if ! (cd "$work/new" && "$sowa" check compiler-sowa) > /dev/null 2>&1; then
  rm -r "$work/new/compiler-sowa"
  cp -R compiler-sowa "$work/new/"
fi

# Liczba instrukcji nie zależy od tego, co jeszcze robi komputer, więc programy działają równolegle.
list_jobs > "$work/jobs"
each 'count "$1"' < "$work/jobs"
# Słowniki układają klucze losowo i czasem dokładają instrukcji. Program, który się zmienił, liczymy jeszcze dwa razy.
"$sowa" run tools/speed -- unclear < "$work/results" > "$work/again"
if [ -s "$work/again" ]; then
  awk -F'|' 'NR == FNR { again[$0]; next } $1 in again' "$work/again" "$work/jobs" > "$work/more"
  cat "$work/more" "$work/more" | each 'count "$1"'
fi
echo "instrukcje: $SECONDS s"

# time_both PROGRAM KATALOG POLECENIE: czas na wszystkich rdzeniach, stary i nowy na przemian. Pierwszy raz się nie
# liczy, bo system dopiero wczytuje plik.
TIMEFORMAT=%3R
time_both() {
  local name=$1 dir=$2 turn side t
  shift 2
  for turn in 0 1 2 3 4 5 6 7 8 9 10; do
    for side in old new; do
      t=$(cd "$dir" && { time "$work/rustc/$side/$1" "${@:2}" < data.txt > /dev/null 2>&1; } 2>&1) || fail "$1: kod błędu"
      [ $turn = 0 ] || echo "time;$name;$side;$((10#${t/./}))" >> "$work/results"
    done
  done
}
time_both bmd "$work/bmd ×2" bmd/.sowa/app_rs
time_both "bcsv stats" "$work/csv ×2" bcsv/.sowa/app_rs stats 3 data.txt
echo "razem: $SECONDS s"
echo

[ -z "$report" ] || {
  "$sowa" run tools/speed -- report "${base#origin/}" "${sha:0:7}" "$(git rev-parse --short HEAD)" < "$work/results" > "$report" || fail "nie ma raportu"
  [ -s "$report" ] || rm "$report"
}
"$sowa" run tools/speed -- table < "$work/results"
