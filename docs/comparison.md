# Porównanie z innymi językami

## Sowa a popularne języki

| Język | Warunki na typach (0–100) | Efekty w sygnaturze | Błędy | Zmienne | Null | „Magia” | GC |
|---|---|---|---|---|---|---|---|
| [**Rust**](https://www.rust-lang.org) | nie ma w języku; `nutype` w runtime, [Flux](https://github.com/flux-rs/flux) (badawczy) | nie ma (tylko `unsafe`, `async`) | `Result<T, E>`, `?`, wyczerpujący `match` | `let` stała, `let mut` zmienna | brak, jest `Option` | makra | nie |
| [**Go**](https://go.dev) | nie ma | nie ma | `(T, error)`, ręczne `if err != nil`, brak sum typów | `:=` / `var`, wszystko zmienne | `nil` | mało | tak |
| [**TypeScript**](https://www.typescriptlang.org) | nie ma; Zod / ArkType w runtime, typy oznaczone (brand) | nie ma | `throw`, unie typów, wyczerpanie przez trik z `never` | `const` / `let` | `strictNullChecks` | średnio (pod spodem JS) | tak |
| [**Python**](https://www.python.org) | nie ma; Pydantic w runtime | nie ma | wyjątki | `x = 1`, bez deklaracji, wszystko zmienne | `None` | dużo (dekoratory, metaklasy) | tak |
| [**Ruby**](https://www.ruby-lang.org) | nie ma; `validates`, dry-types w runtime | nie ma | wyjątki | `x = 1`, bez deklaracji, wszystko zmienne | `nil` | bardzo dużo (monkey-patching, `method_missing`) | tak |
| [**Elixir**](https://elixir-lang.org) | strażniki `when` w runtime | nie ma, ale procesy izolują stan | `{:ok, x}` / `{:error, e}`, `with ... else` | dane niezmienne, nazwy można przepinać | `nil` | makra | tak (BEAM) |
| [**Kotlin**](https://kotlinlang.org) | nie ma | nie ma (`suspend` częściowo) | wyjątki, klasy `sealed` | `val` stała, `var` zmienna | `?` w typie | mało | tak |
| [**Swift**](https://www.swift.org) | nie ma | częściowo: `throws`, `async` | `throws` (typowane), `Result`, wyczerpujący `switch` | `let` / `var` | `?` w typie (`Optional`) | mało | ARC |
| **Sowa** | **`Int(value >= 0 && value <= 100)`, sprawdzane w kompilacji** | **uprawnienia jako parametry (`db: Db`, `mail: Mailer`), sprawdzane w kompilacji** | typ wyniku `A \| B`, `try`, wyczerpujący `match` | **`x = 1` stała, `var` zmienna** | brak; puste pole ma w typie `NoValue` | zero | otwarte |

Ciekawe podobieństwa:

- **Zmienne:** zapis `pct = ...` wygląda jak w Rubym i Pythonie, ale działa jak `val` w Kotlinie. W żadnym z tych języków nie ma dokładnie takiej kombinacji.
- **`as ... or`:** to ten sam problem, który Swift rozwiązuje przez `guard let x = ... else { return }`, a Elixir przez `with ... else`. Sowa wybiera krótszą, jednoliniową formę.
- **Warunki i uprawnienia w sygnaturze:** żaden popularny język nie ma obu naraz. Najbliżej są Swift (`throws`, `async`) i Rust (`Result`).

## Sowa a języki projektowane w erze AI

Dane pochodzą z katalogu [agentlanguages.dev](https://agentlanguages.dev) (stan na 21.09.2026, 42 projekty). Tabela obejmuje projekty najbliższe Sowie. Linki prowadzą do repozytoriów (dla Prove i MoonBit do stron projektu). Rattle dopisany osobno 26.12.2026, spoza katalogu.

| Język | Nurt | Kluczowa idea | Weryfikacja | ★ | Dojrzałość | Wspólne z Sową |
|---|---|---|---|---|---|---|
| [**NanoLang**](https://github.com/jordanhubbard/nanolang) | weryfikacyjny | testy „cienie” przy kodzie, 193 twierdzenia w Coq | Coq | 629 | działa | nacisk na sprawdzalność |
| [**Vera**](https://github.com/aallan/vera) | weryfikacyjny | obowiązkowe kontrakty, typowane odwołania zamiast nazw, wywołania LLM jako efekt | Z3 | 414 | działa | kontrakty i efekty |
| [**Aver**](https://github.com/jasisz/aver) | weryfikacyjny | „AI pisze, człowiek przegląda kontrakty i intencję”: efekty, `verify`, bloki `decision`, widok kontraktów `aver context`, dozwolone hosty w `aver.toml` | eksport do Lean 4 i Dafny | 60 | działa | **ta sama teza** |
| [**Thermite**](https://github.com/dollspace-gay/Thermite) | weryfikacyjny | kontrakty najpierw (`req` / `ens` / `fx`), generuje Rusta | Verus, Lean | 54 | działa | niemal ta sama sygnatura |
| [**Rattle**](https://github.com/anthropics/rattle) (Anthropic) | weryfikacyjny | podobny do Rusta, kontrakty `requires` / `ensures` dowodzone aż do bajtów x86 ([co z tego jest w Sowie](rationale.md#proof-trzeci-rodzaj-sprawdzenia-2026-12-30)) | AnTT (własny asystent dowodzenia) | – | wczesna (podgląd badawczy) | kontrakty |
| [**AILANG**](https://github.com/sunholo-data/ailang) | weryfikacyjny | efekty jako uprawnienia, inferencja typów HM, kod pisany przez AI | typy | 34 | działa | efekty |
| [**Vow**](https://github.com/vow-lang/vow) | weryfikacyjny | sprawdzane maszynowo „przysięgi” | ESBMC (bounded model checking) | 8 | działa | kontrakty |
| [**Intent**](https://github.com/lhaig/intent) | weryfikacyjny | warunki wejścia i wyjścia, wiele języków docelowych | Z3 | 7 | działa | kontrakty |
| [**Prove**](https://prove.botwork.se) | weryfikacyjny | intencja najpierw, **typy z warunkami** | typy z warunkami | – | działa | **najbliżej `Int(value ...)`** |
| [**Zero**](https://github.com/vercel-labs/zerolang) (Vercel Labs) | weryfikacyjny | diagnostyka w JSON, bardzo małe pliki wykonywalne | – | 5,4 tys.+ | wczesna | czytelne błędy dla agenta |
| [**MoonBit**](https://www.moonbitlang.com) | weryfikacyjny | próbkowanie tokenów świadome semantyki (ICSE 2024) | typy | – | najdojrzalszy | znajoma składnia |
| [**Mog**](https://github.com/voltropy/mog) | składniowy | operatory bez priorytetów, uprawnienia, specyfikacja na 3,2 tys. tokenów | – | 142 | działa | mała specyfikacja |
| [**Lume**](https://github.com/mavboas/lume) | składniowy | domyślnie niezmienne | – | 1 | wczesna | stałe domyślnie |
| [**Boruna**](https://github.com/escapeboy/boruna) | orkiestracyjny | deterministyczne wykonanie, łańcuchy dowodowe z hashami | polityki | 5 | działa | pochodzenie i recenzja kodu |
| [**Lumen**](https://github.com/alliecatowo/lumen) | orkiestracyjny | kod w Markdownie, efekty algebraiczne | `@deterministic` | 1 | działa | efekty |

Sowa ma działający kompilator (do Rusta, kodu maszynowego i WebAssembly), kilkanaście przykładowych programów i kompilator napisany w niej samej. Jest wczesna: składnia może się jeszcze zmieniać.

## Sowa a przegląd kodu z agenta

Tu Sowa ma najwięcej własnego. Tabela zestawia każdą z tych rzeczy z tym, co jest najbliżej.

| Co | Sowa | Najbliżej | Różnica |
|---|---|---|---|
| człowiek czyta specyfikację, a nie kod | `src/` ze specyfikacją pod CODEOWNERS, `impl/` zwinięty w PR ([specyfikacja](specification.md)) | Aver: `aver context` pokazuje same kontrakty; Ada/SPARK (`.ads`), OCaml (`.mli`) | w Averze to widok, a agent może po cichu zmienić kontrakt; w Adzie i OCamlu podział służy kompilacji; w Sowie to granica zatwierdzania, a kod nie wyjdzie poza specyfikację |
| lista decyzji zamiast diffu | `sowa review`: nowe uprawnienie, osłabiony warunek z kontrprzykładem z solvera, usunięty test, od najbardziej ryzykownych | CODEOWNERS (ścieżki), [cargo-vet](https://github.com/mozilla/cargo-vet) (zależności), [buf breaking](https://buf.build/docs/breaking/) i [cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks) (zmiany API) | tamte widzą pliki, biblioteki albo kształt API, a Sowa znaczenie warunków i uprawnień |
| kiedy człowiek zatwierdza | raz, gdy PR działa; po zatwierdzeniu `sowa check --ci` nie przepuszcza zmian specyfikacji, a poprawki w `impl/` tak | GitHub: „Dismiss stale approvals” | GitHub kasuje zatwierdzenie po każdym commicie albo po żadnym; Sowa odróżnia zmianę specyfikacji od zmiany kodu |
| dokąd wolno wysłać dane | `mail: Mailer` w parametrze, serwer w `[resources]` w `sowa.toml`; uprawnienia nie da się utworzyć w kodzie; runtime pozwala tylko na te adresy | Aver: `[effects.Http] hosts` w `aver.toml`; Deno: `--allow-net`; object capabilities (E, Pony, Austral, WASI) | w Averze i Deno lista hostów dotyczy całego programu i działa dopiero w runtime; języki z capabilities mają ten sam mechanizm, ale bez zatwierdzania: w Sowie nowe uprawnienie zawsze jest na górze `sowa review` |
| które moduły mogą łączyć się z siecią albo bazą | widać z sygnatur w `src/`: moduł bez uprawnień w parametrach jest czysty, bez osobnej konfiguracji | lintery importów ([dependency-cruiser](https://github.com/sverweij/dependency-cruiser), ArchUnit) | lintery sprawdzają importy, a w Sowie bez parametru nie ma czym wysłać, więc wywołania pośrednie też są objęte |
| testy, których agent nie osłabi | `example`, `property`, `proof` i warunki wyniku w `src/` są specyfikacją, więc ich zmiana wymaga zgody; wynik testów mutacyjnych w `sowa review` | Aver i Vera: przykłady przy funkcji; [Stryker](https://stryker-mutator.io), [PIT](https://pitest.org): mutacje | tam agent może przepisać test, żeby przeszedł; w Sowie to zmiana specyfikacji |
| opis, który się nie zdezaktualizuje | `docs.lock` wskazuje akapity do przejrzenia po zmianie sygnatury | doctesty w Ruście, Elixirze, Pythonie; Vera uruchamia przykłady z dokumentacji w CI | doctesty sprawdzają kod w opisie, a nie tekst; wykrywania nieaktualnego tekstu nie ma w żadnym z przejrzanych projektów |
| proces, którego nie da się obejść po cichu | `sowa check` sprawdza, czy CODEOWNERS obejmuje `src/`, `docs/`, `sowa.toml` i `docs.lock` | brak | |

## Wnioski

- **Gwarancje typów opierają się na sprawdzonych pomysłach.** Kontrakty, efekty, uprawnienia jako wartości i typy z warunkami działają już w kilku projektach z tabel wyżej, z kompilatorami i solverami. Sowa nie musi więc udowadniać, że to w ogóle działa. Swoją nowość wnosi w tym, jak człowiek zatwierdza kod.
- **Czytelność to słaba przewaga.** Większość tych projektów optymalizuje pod model: typowane odwołania zamiast nazw, JSON zamiast tekstu, jednoznakowe instrukcje. Sowa projektuje składnię pod recenzenta: `value`, stałe bez słowa kluczowego z `var`, `as ... or`, zero skrótów. Składnię łatwo jednak skopiować.
- **Wyróżnia ją to, że zatwierdzanie jest egzekwowane.** W Sowie specyfikacja jest granicą: kod nie wyjdzie poza nią, a jej zmiana nie wejdzie bez zgody człowieka. Tego połączenia nie ma w żadnym z przejrzanych projektów.
- **Popularność i dojrzałość:** ponad tysiąc gwiazdek ma tylko kilka projektów z tabel. Reszta to projekty z kilkuset gwiazdkami lub mniej.

## Czego nie ma w innych językach

Porównanie objęło popularne języki i kilkadziesiąt projektów języków dla AI (tabele wyżej). W Sowie zatwierdzanie jest egzekwowane, czego nie ma w żadnym z przejrzanych projektów:

1. **Specyfikacja to granica, a nie widok.** Człowiek zatwierdza `src/` przez CODEOWNERS, `impl/` jest w PR zwinięty, a kompilator nie pozwala kodowi wyjść poza specyfikację. W OCamlu (`.mli`) i Adzie (`.ads`) podział plików służy kompilacji, a w Sowie odpowiedzialności. Kod wybranego modułu możesz też czytać: wystarczy dopisać go do CODEOWNERS. [Specyfikacja i kod](specification.md)
2. **Zatwierdzasz raz, działającą całość.** Nie czytasz pomysłu, który za godzinę się zmieni. Agent buduje, aż testy przejdą, a ty zatwierdzasz wersję końcową. Po zatwierdzeniu `sowa check --ci` pilnuje, że specyfikacja już się nie zmieni, a poprawki w `impl/` nie wymagają ponownej zgody. [Zatwierdzanie](approval.md)
3. **Lista decyzji zamiast diffu.** Nowe uprawnienie, luźniejszy warunek w typie, usunięty test: `sowa review` wyciąga je z całej zmiany i ustawia na górze. Czy warunek jest luźniejszy, rozstrzyga solver i pokazuje kontrprzykład („dopuszcza 101”). Zwykły diff pokazuje to tak samo jak zmianę nazwy zmiennej.
4. **Uprawnienia jako zwykłe parametry.** `mail: Mailer` w sygnaturze znaczy „ten jeden serwer z `sowa.toml`”, a funkcja bez takich parametrów jest czysta. Nie trzeba osobnej konfiguracji architektury: z sygnatur w `src/` widać, który moduł może wysyłać, a który tylko liczy. Pole `only` przy zasobie mówi, [w których modułach wolno go używać](approval.md#gdzie-wolno-używać-zasobu-only). Deno ma listę dozwolonych hostów, ale dla całego programu i dopiero w runtime. Języki z object capabilities (E, Pony, Austral) znają ten pomysł. Sowa łączy go z zatwierdzaniem: nowe uprawnienie zawsze jest na górze listy.
5. **Testy, których agent nie osłabi.** `example`, `property`, `proof` i warunki wyniku (`-> Money(value <= total)`) w `src/` są częścią specyfikacji, więc agent nie poprawi testu, żeby przeszedł. `proof` kompilator udowadnia dla wszystkich danych, a `property` i warunki wyniku sprawdza na losowych, generowanych z typów. Testy mutacyjne (`--mutate`) pokazują, ile drobnych zmian w kodzie testy wykrywają, a których nie. `sowa ask` zamienia te niewykryte na [pytania do człowieka](approval.md#sowa-ask-pytania-o-luki) z gotowym `example`.
6. **Opisy, które nie zestarzeją się po cichu.** Doctesty (Rust, Elixir) sprawdzają kod w dokumentacji, ale nie tekst. Gdy zmieni się sygnatura, `docs.lock` wskaże akapity, które trzeba przejrzeć. Odnośniki z kodu do `.md` i `{Symbol}` w `.md` sprawdza kompilator.
7. **Proces, którego nie da się obejść po cichu.** `sowa check` sprawdza też sam proces: czy CODEOWNERS obejmuje `src/`, `docs/`, `sowa.toml` i `docs.lock`. Bez tego wszystkie powyższe zabezpieczenia byłyby tylko umową.
