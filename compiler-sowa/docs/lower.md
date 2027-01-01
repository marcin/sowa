# Tłumaczenie drzewa na kod pośredni

Katalog `lower` przenosi `compiler/src/native/{func,data,lower,expr,call,flow,program}.rs`. Pliki mają te same
nazwy, a `lower.rs` jest podzielony na `lower_kinds` (rodzaje i układy w pamięci), `lower_values` (wartości
i pomocnicy runtime), `lower_vars` (zmienne, drogi), `lower_types` (opisy typów, domknięcia, `return`)
i `lower_funcs` (sygnatury, `fix`, zadania). Typy są w `src/lower/state.sowa`, a małe wspólne funkcje w `base.impl.sowa`.

Nad każdą funkcją stoi miejsce w Ruście, np. `// expr.rs:414`. Funkcja bez treści ma zaślepkę, która wywołuje `bug`.

## Stan

- `c: Ctx` to wszystko, co się nie zmienia: `Env`, funkcje programu (`sig_of`) i numery pomocników.
- `s: Low` to wszystko, co się zmienia. Funkcja bierze `s`, a oddaje nowy stan. W treści: `var g = s`.
- Kolejność argumentów: `c`, `s`, reszta. Bez `c`, gdy funkcja go nie potrzebuje.
- Funkcja, która tylko czyta rodzaje, bierze `s.kinds`.

Kod musi powstawać w tej samej kolejności co w Ruście: numery rejestrów, etykiet, miejsc w ramce, unii i opisów
nadaje kolejność wywołań. Dotyczy to też `iter().all(…)` i `any(…)`, które kończą się wcześniej, oraz argumentów
liczonych w środku wywołania.

### Jak oddać stan i wynik

1. **Nowy numer.** Funkcja oddaje sam `Low`, a numer czyta się osobno:

   | Rust | Sowa |
   | --- | --- |
   | `let r = self.b.int()` | `r = next_reg(g)`, potem `g = new_int(g)` |
   | `let r = self.call(…)` z wynikiem | `g = call_r(c, g, …)`, potem `r = last_reg(g)` |
   | `let m = self.temp(k)` | `g = temp(g, k)`, potem `m = last_place(g)` |
   | trzy razy `self.b.label()` | `yes = next_label(g)`, `g = labels(g, 3)`, dalej `yes + 1` i `yes + 2` |
   | `self.b.hold(…)` | `g = hold(g, …)`, potem `last_tok(g)` |
   | `let c = self.b.clean()` | `id = clean_id(g)`, potem `g = risk(g)` |
   | nowy rejestr i instrukcja | `g = int_ins(g, Load(…, d: next_reg(g), …))` |

2. **Wartość, którą da się policzyć przed zmianą stanu**, ma parę funkcji: `a = addr_of(g, m)`, a zaraz potem
   `g = addr(g, m)`. Tak samo `reg_of` i `reg`, `way_done` i `way_end`.
3. **Reszta** oddaje rekord `Made…`. Zawsze w trzech wierszach, w tej kolejności:

   ```text
   r = ex(c, g, e)
   v = r.value
   g = r.state
   ```

### Co jest szybkie

Kompilator zmienia listę albo słownik w miejscu tylko wtedy, gdy nikt inny ich nie trzyma. Dlatego:

- Najpierw wyjmij z `Made…` wartości, a stan przekaż na końcu. Gdy `r.value` jest czytane dopiero po użyciu
  `r.state`, każde dopisanie do listy kopiuje całą listę.
- Nie trzymaj starego stanu. Po `g = f(g, …)` nikt nie może już czytać `s`.
- Nie pisz zagnieżdżonych `with`. Zmianę w środku robi osobna funkcja: `s with gen: add_reg(s.gen, x)`.
- W słowniku trzymaj tylko liczby, teksty i małe rekordy, a duże wartości na liście obok, np. `func_at` i `func_list`.
- Do nazw używaj `names.find_fn`, `names.find_type` i `names.find_variant`.
- Argument z `keys(…)` ma nieznany rodzaj i zmusza całe wywołanie do kopiowania argumentów, więc nazwy zbioru
  bierz przez `sorted_names`.

## Domknięcia

Rust przekazuje fragment kodu jako domknięcie. W Sowie jest początek, zwykły kod i koniec, a to, co domknięcie
pamiętało, leży w rekordzie.

| Rust | Początek | Koniec | Rekord |
| --- | --- | --- | --- |
| `ways(n, \|g, i\| …)` | `ways_of`, przed każdą drogą `way_begin` | po drodze `way_done` i `way_end`, na końcu `ways_end` i `start(end)` | `Ways` |
| `merge(…)` | `merge_of`, przed każdą drogą `way_begin(g, m.ways)` | po drodze `merge_way`, na końcu `merge_end` | `Merge` |
| `aside(…)` | `aside_of` | `aside_end` | `Aside` |
| `each(l, \|g, …\| …)` | `each_begin` | `each_end` | `Loop` |
| `applied(…)` | `applied_begin` | `close_scope` | brak |
| `closure(…)` | `captured`, `closure_begin` | `closure_end`, `closure_value` | `Outer` |
| `fix(name, \|g\| …)` | `fix(c, s, Job)`; treść wybiera `try_job` | | `Job` |
| `b.save()` | `held = g.gen.kept` | `restore(g, held)` | lista |

Pętla, która zmienia zmienne, zaczyna się od `before_loop` i `empties`, a kończy przez `set_empties`.

## Klucze

Rust rozpoznaje wyrażenia i typy po adresie. Tutaj:

- Wyrażenie ma `Expr.id`, a kopia wyrażenia ten sam numer.
- Rodzaj zapamiętany w `note` ma klucz `note_key(e.id, część)`. Części wylicza opis tej funkcji. Parametr funkcji
  numer `i` ma klucz `−(i + 1)`, a zmienna z wzorca `pattern_key`.
- `views` zawiera `Expr.id` prawej strony przypisania.
- Typ ma miejsce, czyli tekst: `placed(shape, miejsce)`. Miejsca są takie: `e<id>` (`as` i `is`), `e<id>.t<i>` (typ
  z `<…>` metody), `try<id>`, `p<funkcja>.<i>`, `r<funkcja>`, `t<typ>.<i>` (człon), `f<typ>.<i>` (pole) i `n<nazwa>`
  (`name_type`). Człon i argument typu dopisują `.<i>`, co robią `alts` i `type_args`.

## Czego kompilator nie umie

`Err(String)` i `odd` z Rusta to `cannot(s, powód)`: liczy się pierwszy powód, a kod powstaje dalej. Po każdym
zadaniu sprawdza to `run_jobs`, a `lower_program` oddaje `CannotLower`. Tam, gdzie Rust ma `unreachable!` albo
`panic!`, jest `bug(s, opis)`.

## Pola stanu

`Gen`, czyli jedna funkcja:

- `kept`: wartości do zwolnienia, od najstarszej. `toks`: ostatni nadany numer.
- `clean_ids`: listy zwalniania, które już są w `cleans`.
- `placed`: numer miejsca z ostatniego `place` albo `temp`.
- `used`: bloki, do których prowadzi skok. `start` nieużywanego bloku zamyka kod (`open`).
- `risks`: ile razy kod mógł zgłosić błąd. Czyta to `risky`.
- `soft_label`, `soft_held`: w warunku typu miejsce skoku działania poza zakresem i liczba trzymanych wartości, przy
  której wolno skoczyć. −1 to brak.

`Low`, czyli cały program:

- `moved`: odczyty, które zabierają wartość (moves.rs). `views`: przypisania, które mogą tylko pokazywać na element listy.
- `stay_expr`, `stay_var`: w `x = x + …` odczyt x, który zostawia tekst w zmiennej, i numer tej zmiennej. −1 to brak.
- `tys`: rodzaje z `note`. `again`: rodzaj się zmienił, więc `fix` tłumaczy funkcję jeszcze raz. `guessed`: jakaś
  zmienna miała rodzaj, zanim był znany rodzaj elementów jej listy.
- `ty_ids`: miejsce typu na numer opisu. `within`: początek tego miejsca w warunku typu, bo Rust ma osobną
  kopię warunku dla każdego miejsca, w którym sprawdza typ. `reps`, `boxes`, `envs`: `kind_key` na numer opisu zwalniania.
- `todo` i `todo_count`: stos zadań. Zawiera numery z `jobs`, bo lista w Sowie nie umie oddać ostatniego elementu.
- `anys`: numery wersji funkcji, które część argumentów dostają jako `KDyn` i same sprawdzają ich typy. Klucz to numer
  funkcji i wskazane argumenty.
- `odd`: czego kompilator nie umie.

## Inne nazwy niż w Ruście

Nazwa musi być jedna w katalogu i różna od wbudowanych:

| Rust | Sowa | Rust | Sowa |
| --- | --- | --- | --- |
| `b.*` z func.rs | bez `b.` | `call.rs at` | `at_call` |
| `not` | `not_cmp` | `call.rs sort_by` | `sort_call` |
| `items`, `len` | `items_at`, `list_len` | `call.rs bits` | `bits_call` |
| `list`, `with` | `list_value`, `with_fields` | `call.rs number` | `number_call` |
| `right`, `table` | `right_side`, `parts_table` | `copy_loop` | `copy_steps` |
| `append` | `append_list` | `match_`, `test` | `match_stmt`, `test_pattern` |
| `return_`, `try_` | `return_value`, `try_call` | `bind`, `item` | `bind_pattern`, `item_of` |
| `job`, `txt` | `run_job`, `text_desc` | `lower` | `lower_program` |

## Przykłady

- `shared` w `expr.impl.sowa`: pole, które ma każdy człon unii. Pokazuje `ways` z wynikiem, `Made…` i etykiety.
- `mapped` w `call.impl.sowa`: `each`, `applied` i lambda wklejona w pętlę, z rodzajem wyniku z `note`.
- `if_stmt` i `while_stmt` w `flow.impl.sowa`: warunek, drogi i zmienne puste po obrocie pętli.

## Sprawdzanie

```text
sowa-wzor build --native compiler-sowa
compiler-sowa/.sowa/app dump ir PROJEKT      porównaj z: sowa-wzor dump ir PROJEKT
compiler-sowa/.sowa/app dump data PROJEKT    porównaj z: sowa-wzor dump data PROJEKT
```

Zaślepka na drodze programu daje jeden wiersz `błąd: …` z nazwą brakującej funkcji.
