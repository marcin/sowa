# Przemyślenia

Notatki z rozmowy, z której wziął się ten projekt: dlaczego tak, co odrzuciliśmy i co zostaje otwarte.

## Punkt wyjścia

Punktem wyjścia był wpis José Valima (twórcy Elixira) [„Evolving programming languages in the AI era”](https://dashbit.co/blog/evolving-ai-era) z 24.09.2026. Najważniejsze tezy:

- Nowe języki „dla agentów”, skupione na składni, rozwiązują dzisiejsze ograniczenia modeli. Dla modelu różnice w składni mają małe znaczenie.
- Agentom nie przeszkadza żmudność, więc jawne typy i sygnatury dają kompilatorowi więcej informacji za darmo.
- Warto łączyć poprawność z konstrukcji, analizę statyczną, gwarancje runtime'u i testy (w tym fuzzing).
- Zamiast LSP (pliki, linie, kolumny) lepsza jest baza danych programu z językiem zapytań.
- Zamiast debuggera lepszy jest obserwowalny runtime, który agent może odpytywać programowo.

Wniosek dla Sowy: prawdziwym problemem ery AI nie jest szybkość pisania, tylko **zaufanie do kodu, którego nie napisałeś**.

## Główne napięcia w projekcie

- **Brak danych treningowych.** Modele gorzej piszą w niszowych językach. Stąd znajoma składnia i mała specyfikacja, która w całości mieści się w kontekście agenta. Uwaga: język Vera pokazuje w benchmarkach przewagę nad Pythonem mimo zerowych danych treningowych, więc ten argument może być słabszy, niż zakładamy.
- **Rozwlekłość a czytelność.** Jawność pomaga w weryfikacji, ale zbyt dużo szumu utrudnia recenzję. Rozwiązanie: rygor na granicach, swoboda w środku.
- **Siła gwarancji a koszt.** Pełna weryfikacja formalna jest za droga dla typowego SaaS-a. Gwarancje są więc stopniowane: domyślnie typy i uprawnienia, opcjonalnie warunki wyniku i `property`, a dowody ([`proof`](#proof-trzeci-rodzaj-sprawdzenia-2026-12-30)) tylko dla wybranych twierdzeń.

## Jak doszliśmy do `α`

Od 2027-01-01 sprawdzana wartość nazywa się `value`, a nie `α` ([dlaczego](rationale-2027.md#value-zamiast-α-w-warunkach-typów-2027-01-01)). Własnej nazwy (`n => …`) już nie ma ([dlaczego](rationale-2027.md#w-warunku-typu-tylko-value-2027-01-01)). Ten opis i przykłady w starszych wpisach niżej zostały z `α`.

Po kolei rozważaliśmy te zapisy warunku „od 0 do 100”:

| Zapis | Dlaczego nie |
|---|---|
| `pct.between?(0, 100)` | trzeba wiedzieć, czy granice wchodzą w zakres |
| `0..100` | Ruby: 100 wchodzi, Rust: 100 nie wchodzi |
| `Int where 0 <= self <= 100` | `where` i `self` to dwa słowa do nauczenia |
| `Int from 0 to 100`, `above 0`, `at least 0` | trzeba pamiętać, że `above` nie obejmuje granicy, a `at least` obejmuje |
| `Int(0 <= x <= 100)` | w C, Javie i JS zapis łańcuchowy znaczy co innego (zawsze prawda) |
| `Int(x >= 0 && x <= 100)` | `x` koliduje ze zwykłymi zmiennymi |
| zarezerwować `x` | to jedna z najczęściej używanych nazw, a modele ciągle by jej używały |
| `_`, `it` | `it` to też może być zwykła zmienna; `_ > 0` czyta się gorzej |
| `$`, `?`, `@`, `#` | działają, ale nie wyglądają; `#` kojarzy się z komentarzem, `@` z adnotacją |
| `{x in Int \| x > 0}` | ładna notacja zbiorów, ale dłuższa |
| `Int(> 0, <= 100)` (sam operator) | krótkie, ale to druga forma zapisu i reguła „przecinek znaczy i” |
| **`Int(α >= 0 && α <= 100)`** | **wybrane** |

Dlaczego `α`:

- W zwykłym kodzie nikt nie nazywa tak zmiennych, więc nie ma kolizji.
- W matematyce często oznacza „dowolny element”.
- Brak klawisza nie jest problemem, skoro kod pisze głównie agent. A jak ktoś chce pisać z klawiatury, podaje własną nazwę (`n => ...`) albo używa `\a` w edytorze.
- Plik wygląda tak samo wszędzie: w edytorze, na GitHubie, w terminalu i na Slacku. Przy triku „w pliku `$`, na ekranie `α`” poza edytorem widać by było co innego.
- Jedna forma dla wszystkich warunków: `Money(α > 0)` i `List(len(α) > 0)` wyglądają tak samo, więc nie ma osobnej reguły dla prostych porównań.

Ogólna lekcja: skróty w stylu Ruby'ego sprawdzają się w zwykłym kodzie, ale w warstwie, którą się weryfikuje, jawność wygrywa z elegancją.

## Inne decyzje

- **`fn` zamiast `def` / `function` / `func`.** Krótkie, jednoznaczne i pasuje do typów w nawiasach. Najważniejsze, żeby w całym języku było jedno słowo.
- **Bez `let`, z `var`.** Porównaliśmy trzy warianty:

  | | stała | zmienna modyfikowalna | wada |
  |---|---|---|---|
  | tylko `var` (Go, stary JS) | `var pct = ...` | `var total = 0` | nie widać, co się zmienia; ginie gwarancja po `as Percent` |
  | `let` + `var` (Swift, Kotlin) | `let pct = ...` | `var total = 0` | słowo kluczowe w każdej linii, dwa słowa do odróżnienia |
  | **bez `let`, `var`** | `pct = ...` | `var total = 0` | **wybrane**; jedyny koszt: brak przesłaniania nazw |

  Bez `let` samo `=` byłoby niejednoznaczne (nowa nazwa czy nadpisanie?), dlatego nadpisanie wymaga `var`, a nieużywana nazwa to błąd. Brak przesłaniania (`input = input.trim()`) traktujemy jako plus, bo wymusza opisowe nazwy.
- **`as ... or` zamiast `as ... else`.** `else` bez `if` zaskakuje: czytelnik szuka warunku, a ten jest ukryty w `as`. Przeniesione do nowej linii wygląda jak osobny blok. `or` mieści się w jednej linii i czyta się jak zdanie („zamień albo zwróć błąd”), podobnie jak `open(...) or die` w Perlu i Rubym. Słowo jest wolne, bo do warunków logicznych używamy `&&` i `||`. Zwykły `if input is not Percent` zostaje jako alternatywa zbudowana tylko ze znanych konstrukcji.
- **Dokumentacja w języku, dłuższe teksty w `.md`.** `desc` to krótki tekst bez cudzysłowu (jedna linia albo blok z wcięciem), a `doc` i `why` to zawsze odnośniki do `.md`. Długie opisy i instrukcje dla użytkownika żyją w `.md`, bo tam łatwiej je pisać i czytać, a kompilator pilnuje, żeby odnośniki w obie strony nie były martwe. Droga do tego zapisu:

  | Zapis | Dlaczego nie |
  |---|---|
  | `doc "tekst"`, `doc` + blok, `doc see plik.md` | trzy formy jednego słowa, a `why see docs/...` jest długie; długie `why` w bloku przy kodzie rozprasza założenia po plikach |
  | `doc plik.md` obok `doc "tekst"` (bez `see`) | krócej, ale trzeba znać regułę „cudzysłów to tekst, bez cudzysłowu ścieżka” |
  | `why @decisions/002.md` | krótkie, ale trzeba wiedzieć, co znaczy `@` |
  | `why [decyzja 002](decisions/002.md)` | znajome z Markdowna, ale dłuższe |
  | `desc "tekst"` | cudzysłów nic nie dodaje, skoro po `desc` zawsze stoi tekst; do tego jedna linia to za mało |
  | **`desc tekst`, `doc plik.md`, `why plik.md`** | **wybrane**: po słowie widać, czy to tekst, czy odnośnik; `desc` na kilka linii to blok z wcięciem jak po `or`; ścieżki od katalogu `docs` z `sowa.toml` |

  `desc` w SQL-u znaczy „malejąco”, ale przy funkcji trudno to pomylić. Rozważaliśmy też `summary`.

  Nagłówek funkcji dzielą puste linie na trzy grupy: opis (`desc`, `doc`, `why`), przykłady (`example`, `property`), kod. Wcześniej była też czwarta grupa, `effects`, ale uprawnienia przeszły do parametrów (zob. niżej). Bez odstępów linie `why` zlewały się z pierwszą linią kodu. Przykłady były początkowo w grupie opisu, ale to kod, a nie tekst: `example apply_discount(100, 20) == 80` pod `why decyzje/...` zlewało się z odnośnikami, a przy trzech przykładach grupa robiła się długa. Z tego samego powodu przed `fn` zawsze stoi pusta linia: `desc` typu zlewał się z następnym `fn`. Typy, także z opisem, mogą stać jeden pod drugim, bo krótkie definicje czyta się razem.

  Długość `desc` i liczbę przykładów przy kodzie ograniczają limity z `sowa.toml` (`[limits]`, z wartościami domyślnymi w języku). Po przekroczeniu `sowa check`, a nie formatter, prosi o przeniesienie do `.md`. Żeby agent nie „naprawiał” ostrzeżenia usuwaniem przykładów, `sowa check` pokazuje przy funkcji wszystkie jej testy, z kodu i z `.md`. `{Symbol}` działa też w `desc` i wiąże sekcję `.md` z symbolem w `docs.lock`.

  Jak robią to inni:
  - Rust: `#![doc = include_str!("../README.md")]` wczytuje `.md` jako dokumentację, a bloki kodu uruchamia jako doctesty; rustdoc sprawdza linki do symboli,
  - Elixir: `@doc`, `@moduledoc File.read!(...)` z `@external_resource`, doctesty `iex>`,
  - Go: funkcje `Example` jako testy i dokumentacja,
  - Eiffel, Dafny: kontrakty trafiają do dokumentacji automatycznie,
  - Unison: dokumentacja jako wartość z typowanym kodem,
  - reqlan, Prove, Pact: nazwane wymagania lub bloki `intent` przypięte do kodu,
  - Cucumber / Gherkin: specyfikacja w języku naturalnym wykonywana jako testy.

  Wykrywania nieaktualnego opisu po zmianie sygnatury (`docs.lock`) nie znaleźliśmy w takiej formie nigdzie. To może być wyróżnik Sowy.
- **Uprawnienia jako parametry zamiast `effects`.** Funkcja, która wysyła e-mail, dostaje `mail: Tcp`, a funkcja, która czyta z bazy, `db: DbRead`. Uprawnienia nie da się utworzyć w kodzie, zwrócić z funkcji ani zapisać w polu rekordu, więc płynie tylko przez parametry od `main`, który dostaje je od runtime według `[resources]` w `sowa.toml`. Funkcja bez uprawnień i bez parametrów-funkcji jest czysta.

  | Wariant | Ocena |
  |---|---|
  | `effects Db.write, Net` przy funkcji i `[effects]` w `sowa.toml` (poprzednia wersja) | dwa miejsca do utrzymania; mapa „który plik ma jakie efekty” to osobna konfiguracja; funkcje wyższego rzędu wymagają wierszy efektów jak w Koce |
  | `effects Net(mail)` z zasobem | adres jest w sygnaturze, ale nadal jest globalna funkcja `mail_send(mail, ...)` i osobna polityka plików |
  | **uprawnienie jako parametr (`mail: Tcp`)** | **wybrane**: to zwykły parametr, więc nie ma nowej składni; czystość modułu widać z sygnatur w `src/`, bez konfiguracji; lambda przechwytuje uprawnienie, więc `each` i `map` nie potrzebują niczego; znane z object capabilities (E, Pony, Austral, WASI) |

  Koszt: dłuższe sygnatury i przekazywanie `db` przez kilka warstw. Formatter stawia uprawnienia na końcu listy parametrów, żeby było je łatwo znaleźć. Uprawnień w rekordach nie ma celowo: struktura „wszystkie zależności” zamieniłaby każdą funkcję, która ją dostaje, w funkcję, która może wszystko.

  Odrzucona została też lista modułów z uprawnieniami w `sowa.toml` (`[resources.files]`). Dublowałaby to, co i tak widać w sygnaturach w `src/`, a te są chronione przez CODEOWNERS. Późniejsze [`only` przy zasobie](#only-gdzie-wolno-używać-zasobu-2026-12-30) to co innego: ogranicza jeden konkretny zasób i obejmuje też funkcje prywatne z `impl/`.
- **Zatwierdzanie bez plików z zatwierdzeniami.** Wcześniej funkcje z `Net` albo `Db.write` trafiały do `effects.lock` (`approve = true`), a wybrane moduły do mapy efektów (`[review.files]`, `sowa effects`). Całość w [approval.md](approval.md).

  | Sposób | Ocena |
  |---|---|
  | plik `.lock` zapisywany przez `sowa review` | agent może uruchomić polecenie albo dopisać wiersz sam |
  | `effects.lock` z zatwierdzaniem funkcji po kolei | drugi mechanizm obok review PR; po tygodniu klika się bez czytania |
  | **review PR, `sowa review` w komentarzu i check, że po zatwierdzeniu specyfikacja się nie zmieniła** | **wybrane**: korzysta z review, które zespół i tak robi; jedyny plik z zatwierdzeniami to `docs.lock`, bo tekstu nie da się sprawdzić inaczej |
  | podpisany pusty commit | zostaje jako opcja przy pracy na jednym koncie (`[review] sign = true`) |
- **Zatwierdzenie na końcu, a nie specyfikacja przed kodem.** Człowiek zatwierdza PR raz, gdy całość działa, a po zatwierdzeniu `sowa check --ci` nie przepuszcza zmian w plikach z właścicielem w CODEOWNERS.

  | Wariant | Ocena |
  |---|---|
  | dwa PR-y: najpierw specyfikacja, potem kod | `main` przez chwilę ma specyfikację bez kodu; dwa review |
  | specyfikacja zatwierdzana w szkicu PR, zanim powstanie kod | człowiek czyta pomysł, który w trakcie implementacji i tak się zmieni, więc zatwierdza dwa razy, a za pierwszym razem na próżno |
  | „Dismiss stale approvals” włączone | każda poprawka w `impl/` kasuje zatwierdzenie, więc człowiek zatwierdza kod, którego nie czyta |
  | **zatwierdzenie na końcu i check na zmiany specyfikacji po nim** | **wybrane**: człowiek widzi działający program i zatwierdza wersję końcową |

  Pułapka zatwierdzania na końcu: specyfikacja jest już dopasowana do kodu, a agent mógł poluzować warunek, żeby test przeszedł. Rozbraja ją `sowa review --base main`: pokazuje zmianę netto względem `main`, a osłabienia i usunięte testy stawia na górze, z kontrprzykładem.
- **Drugi agent jako recenzent.** Jeden agent pisze, drugi, „pewniejszy” (inny model, bez prawa zapisu), sprawdza zmianę, zanim zobaczy ją człowiek. Szczegóły w [approval.md](approval.md#drugi-agent-jako-recenzent).

  | Wariant | Ocena |
  |---|---|
  | agent-recenzent zamiast człowieka | odrzucone: modele mają podobne ślepe plamy, więc błędy się nakładają; agent piszący może w PR przekonać recenzenta; recenzent nie wie, czego człowiek chciał, poza treścią zadania |
  | **agent-recenzent jako filtr** | **wybrane jako opcja**: sam zatwierdza zmiany z kategorii „rozszerzenie” i „zwykłe”, a przy uprawnieniu, osłabieniu i usuniętym teście pisze uwagi i czeka na człowieka |

  Dzięki stałym kategoriom w `sowa review` granicę między „agent może” a „tylko człowiek” wyznacza kompilator, a nie ocena recenzenta.
- **`sowa review` bez konfiguracji.** Kategorie mają stałą kolejność: uprawnienie, dane w bazie, osłabienie, usunięty test, rozszerzenie, zwykłe. Wcześniej ryzyko ustawiało się w `sowa.toml` (`[effects.rules]`, `approve`), ale nowe uprawnienie zawsze znaczy „kod może zrobić coś, czego wcześniej nie mógł”, więc nie ma czego ustawiać. Osłabienie rozpoznaje solver, sprawdzając, czy stary warunek wynika z nowego. Gdy nie umie rozstrzygnąć, zmiana trafia do osłabień: fałszywy alarm kosztuje mniej niż przepuszczone osłabienie. Podobnie działają buf breaking i cargo-semver-checks, ale z listą reguł zamiast solvera.
- **Warunek wyniku i `property` zamiast `ensures`.**

  | Wariant | Ocena |
  |---|---|
  | `ensures result <= total` pod sygnaturą | nowe słowo i nowa nazwa `result`; warunek oderwany od typu wyniku |
  | **`-> Money(α <= total)`** | **wybrane**: ta sama składnia co warunki w typach i na parametrach, `α` znaczy „wynik” |
  | `test property for all total, pct` | osobna konstrukcja z kwantyfikatorem |
  | **`property apply_discount(total, 0) == total`** | **wybrane**: wygląda jak `example`, tylko nazwy parametrów znaczą „dowolna wartość tego typu”; dane generują się z warunków na typach |

  Warunek wyniku, którego solver nie udowodni, nie jest błędem kompilacji. Zamienia się w sprawdzenie w runtime i w [testy na losowych danych](#warunki-wyniku-na-losowych-danych-2026-12-30), a `sowa review` pokazuje, które warunki są udowodnione, a które tylko sprawdzane. Dowodu wymaga dopiero osobna linia [`proof`](#proof-trzeci-rodzaj-sprawdzenia-2026-12-30). Niespełniony warunek w runtime to błąd programu, a nie wariant wyniku.
- **Człowiek nie czyta kodu.** Agent pisze więcej, niż człowiek przeczyta, więc „człowiek czyta i zatwierdza” kończy się zatwierdzaniem bez czytania. Uczciwiej jest powiedzieć wprost, co człowiek zatwierdza: specyfikację (typy, sygnatury z uprawnieniami, opisy, przykłady). Kod leży osobno, w `impl/`, a pilnują go kompilator, testy, których agent nie może osłabić, i uprawnienia. Szczegóły w [specification.md](specification.md).

  | Wariant | Ocena |
  |---|---|
  | jeden plik, ciała funkcji zwinięte w edytorze i w PR | CODEOWNERS działa na plikach, a nie na ich fragmentach, więc nie da się chronić sygnatur bez chronienia ciał |
  | osobny `spec.lock` z hashami sygnatur | więcej mechanizmu, a to samo daje CODEOWNERS na `src/` |
  | **`src/` ze specyfikacją, `impl/` z ciałami** | **wybrane**: granica w plikach, więc działa z CODEOWNERS, `.gitattributes` i zwykłym review PR; znane z Ady (`.ads`/`.adb`) i OCamla (`.mli`/`.ml`) |
  | tryby w `sowa.toml` (`mode = "spec"` albo `"code"`, `[review] read`) | odrzucone: dwa sposoby pracy to dwa razy więcej reguł; czytanie wybranego pliku to wpis w CODEOWNERS i `.gitattributes`, a `sowa.toml` nie musi o tym wiedzieć |

  Plik w `impl/` powtarza linię `fn`. To dublowanie, ale bez niego plik z ciałami nie dałby się czytać bez otwierania `src/` obok. Kompilator sprawdza, czy obie linie są identyczne.

  Pliki w `src/` i `impl/` mają te same nazwy, więc przy wspólnym rozszerzeniu w zakładkach edytora i w wynikach wyszukiwania nie widać, który jest który. Specyfikacja, czyli to, co czyta człowiek, ma najkrótszą nazwę, `.sowa`, a kod dłuższą:

  | Rozszerzenie kodu | Ocena |
  |---|---|
  | `.s` | asembler dla edytorów, GitHuba, `gcc` i `make` |
  | `.swa` | Vim nazywa tak pliki wymiany, a częsty wpis `*.sw?` w `.gitignore` pominąłby kod bez ostrzeżenia |
  | **`.impl.sowa`** | **wybrane**: samo mówi, że to Sowa i że to kod z `impl/`; edytor i GitHub znają wtedy jedno rozszerzenie, `.sowa`. Nazwa powtarza katalog (`impl/main.impl.sowa`), ale w zakładce edytora katalogu nie widać |
  | `.sw` | używane do 2026-12-31: krótkie, ale trzeba wiedzieć, co znaczy, a GitHub bierze je za język Sway |
  | `.sow`, `.sowb` | różnią się od `.sowa` jedną literą |
  | `.si` | w `.mli`, `.fsi` i `.pyi` `i` oznacza interfejs, czyli odwrotnie |
  | `.sb` | trzeba wiedzieć, że `b` to „body” |
  | `.impl` | samo się tłumaczy, ale nie jest krótsze i nie mówi, że to Sowa |

  Testy w `tests/` mają `.test.sowa`. Wcześniej miały samo `.sowa`, więc `src/main.sowa` i `tests/main.sowa` wyglądały w edytorze tak samo. Znaczenie takiej nazwy jest znane z `.test.ts`.

  Plik ze złym rozszerzeniem to błąd z podaną nową nazwą, bo pominięty bez ostrzeżenia test wyglądałby jak test, który przechodzi. `sowa review` czyta też commity ze starymi nazwami i nie pokazuje samej zmiany nazwy.

  Uprawnienia do sieci mają zasób (`Http` i `Tcp` do jednego adresu), bo w nieczytanym kodzie samo „sieć” znaczy „dowolny adres”.
- **Ścieżka w `Http` nie zmienia serwera.** Runtime sklejał `url` ze ścieżką. Gdy `url` kończył się na nazwie serwera, `api.get("@inny.pl/x")` wysyłało zapytanie na `inny.pl`, razem z tokenem z `token_env`. Tak samo działały `.inny.pl/x` (dłuższa nazwa) i `:8443/x` (inny port). Reguła w [design.md](design.md#zasoby-resources-w-sowatoml).

  | Wariant | Ocena |
  |---|---|
  | dopisać brakujący `/` | `:8443/x` to pomyłka albo atak, a runtime po cichu wysłałby coś innego, niż jest w kodzie |
  | skleić adres i sprawdzić, czy serwer jest ten sam | runtime musiałby czytać adres dokładnie tak jak libcurl, a z takich różnic biorą się luki ([CVE-2016-8624](https://curl.se/docs/CVE-2016-8624.html)) |
  | wymagać `/` | pełny adres w `sowa.toml`, np. webhook, potrzebuje pustej ścieżki, bo z `/` na końcu to inny adres |
  | błąd programu zamiast `HttpError` | ścieżka może zależeć od danych użytkownika, a `HttpError` program i tak obsługuje; `Files` też zwraca `FileRefused` |
  | **pusta albo od `/` lub `?`, inna to `HttpError`** | **wybrane**: wystarczy pierwszy znak; z atrapą tak samo, więc pomyłkę widać już w `sowa test` |

  Reguła pilnuje serwera, a nie katalogu: przy `url = "https://ksef.example/api"` ścieżka `/../x` trafia na `https://ksef.example/x`. Zawężenie `Http` do jednej ścieżki to nadal [otwarte pytanie](#otwarte-pytania).
- **Warianty z danymi: pola nazwane, bez rozpakowania.** `SentToKsef(reference: KsefReference, sent_at: DateTime)` ma pola jak rekord, a w `match` nazwa wiąże cały wariant: `SentToKsef s => s.reference`. Reguły w [design.md](design.md#warianty).

  | Wariant | Ocena |
  |---|---|
  | pola pozycyjne `SentToKsef(KsefReference, DateTime)` | krótko, ale w `match` i w konstruktorze nie widać, które pole jest które |
  | rozpakowanie w `match`: `SentToKsef(reference: r, sent_at: t) =>` | druga składnia do nauczenia; zmiana pól psuje każdy `match`, nawet ten, który ich nie używa |
  | **pola nazwane, nazwa na cały wariant (`SentToKsef s => s.reference`)** | **wybrane**: ten sam dostęp do pól co w rekordach; warunek w typie działa od razu: `Invoice(α.status is SentToKsef)` |

  Nazwy wariantów są unikalne w projekcie (a z [katalogami](#katalogi-w-src-2026-12-29) w katalogu), więc `Issued` czy `NoInvoice` wystarczy bez przedrostka typu. Koszt: dwie unie nie mogą mieć wariantu o tej samej nazwie, np. `Get` w aplikacji i we wbudowanym `Method` ([fakturownia_web](../examples/fakturownia_web/src/web.sowa)).
- **Zasoby w testach: `[resources.test]` i atrapa jako czysta funkcja.** Funkcja z `db: Db` albo `ksef: Http` musi mieć przykłady, bo inaczej najważniejsza ścieżka (formularz → zapis → wysyłka) nie ma testu. Przykład dostaje świeże zasoby z `[resources.test]`: bazę w pamięci, zatrzymany zegar, atrapę serwera. Reguły w [design.md](design.md#zasoby-w-testach-resourcestest).

  | Wariant | Ocena |
  |---|---|
  | mocki w kodzie testu (`mock(ksef).returns(...)`) | agent pisze i test, i mocka, więc może dopasować oba do kodu; mock w każdym teście osobno |
  | nagrane odpowiedzi (VCR, cassettes) | prawdziwe, ale nieczytelne dla człowieka i starzeją się; agent może nagrać odpowiedź, która pasuje do kodu |
  | **czysta funkcja `fn(HttpRequest) -> HttpResponse`** | **wybrane**: jedna atrapa na zasób; założenia o cudzym serwerze są w kilkunastu liniach, które człowiek czyta; zmiana atrapy to „usunięty test” w `sowa review`; nie potrzeba nowej konstrukcji. Najpierw stała w `src/` i `impl/`, od 2027-01-01 stoi [w `tests/`](#funkcje-tylko-do-testów-w-tests-2027-01-01) |

  Koszt: czysta atrapa nie pamięta poprzednich zapytań, więc nie opisze serwera ze stanem (zob. otwarte pytania). Pierwsza próba na [fakturownia_web](../examples/fakturownia_web/): atrapa ksef.pl ma 12 linii, a założenie o ponownej wysyłce trafiło do niej i do decyzji 002.
- **Kompilacja: liczenie referencji zamiast borrow checkera.** Pytanie brzmiało: czy Sowa może działać tak szybko jak Rust, a kompilować się szybciej. Rust zawdzięcza szybkość temu, że nie ma GC, a własność (`&`, `&mut`, czasy życia) sprawdza w kompilacji. Tyle że czasy życia trafiłyby do sygnatur w `src/`, a te czyta człowiek.

  | Wariant | Ocena |
  |---|---|
  | własność i pożyczanie jak w Ruście | odrzucone: `fn totals<'a>(lines: &'a [Line])` w specyfikacji to szum, który nic nie mówi o fakturach, a agent traciłby czas na walkę z borrow checkerem |
  | GC jak w Go albo w JVM | proste, ale z pauzami i większym zużyciem pamięci; tak działa pierwszy backend (TypeScript) |
  | **liczenie referencji z modyfikacją w miejscu (Perceus w Koce, Lean 4, Roc)** | **kierunek**: wartości są niezmienne, więc nie tworzą cykli; gdy licznik wynosi 1, `invoice with status: Paid` zmienia rekord w miejscu zamiast go kopiować; sygnatury zostają bez zmian |

  Co jeszcze przyspiesza program:
  - typy z warunkami usuwają sprawdzenia w runtime: indeks typu `Int(α >= 0 && α < len(xs))` nie potrzebuje sprawdzenia granic, a `Percent` nie wymaga walidacji w każdej funkcji,
  - uprawnienia nic nie kosztują: to zwykłe parametry, bez obsługi efektów w runtime,
  - czyste funkcje kompilator może bezpiecznie przestawiać, łączyć i liczyć równolegle.

  Dlaczego kompilacja może być szybsza niż w Ruście:
  - nie ma makr, więc nie trzeba ich rozwijać przed sprawdzeniem typów,
  - sygnatury są jawne, więc każdą funkcję sprawdza się osobno i równolegle,
  - `src/` działa jak `.mli` w OCamlu: zmiana w `impl/` nie wymaga ponownego sprawdzania modułów, które z niego korzystają,
  - generyki bez pełnej monomorfizacji w pracy (kształty jak w Go, GC shape stenciling), pełne kopie tylko w buildzie produkcyjnym,
  - dwa backendy: szybki (np. Cranelift) w pracy i LLVM w buildzie produkcyjnym.

  Nowy koszt, którego Rust nie ma, to solver. Ograniczenia:
  - warunki w arytmetyce liniowej, która jest rozstrzygalna i szybka; resztę sprawdza runtime,
  - wynik solvera w cache według hasha funkcji i jej zależności,
  - limit pracy solvera w jednostkach, a nie w sekundach (jak `--resource-limit` w Dafny), żeby wynik buildu nie zależał od szybkości maszyny. Po przekroczeniu limitu warunek sprawdza runtime, a `sowa review` to pokazuje.

  Realistyczny cel: kompilacja jak w Go, a działanie blisko Swifta albo Roca. W ciasnych pętlach liczbowych Sowa będzie wolniejsza od Rusta o koszt liczników. Kolejność: najpierw backend do TypeScriptu i Deno (szybko do działania, gotowe `--allow-net`), własny backend dopiero, gdy język się ustabilizuje.
- **Kompilator najpierw w Ruście, potem w Sowie.** Kompilator potrzebuje parsera, sprawdzania typów z warunkami, solvera, backendu TS, później WASM i szybkiego backendu w pracy, a do tego LSP.

  | Język | Ocena |
  |---|---|
  | TypeScript/Deno | najszybciej do prototypu, pierwszy backend i tak generuje TS, LSP w VS Code prawie za darmo; ale trudno o kompilację jak w Go, Z3 tylko przez WASM, brak Cranelift i wasmtime |
  | OCaml | klasyczny język do kompilatorów (pierwszy kompilator Rusta, Flow, Hack), `.mli`/`.ml` to `src/`/`impl/`, oficjalne bindingi Z3; mniejszy ekosystem, WASM i Cranelift do dorobienia |
  | Go | szybka kompilacja, tą drogą idzie TypeScript 7; brak typów sumowych, więc drzewo składni to interfejsy i `switch` na typie, co źle przekłada się na Sowę |
  | Zig, Haskell | Roc przeszedł z Rusta na Ziga, Haskell dobrze nadaje się do sprawdzania typów; Zig jest jeszcze niestabilny, a Haskella zna mało osób |
  | **Rust** | **wybrane**: warianty i `match` mają ten sam kształt co w Sowie, więc przepisanie kompilatora na Sowę to prawie tłumaczenie 1:1; biblioteki z planu są w Ruście: `z3` (solver), `cranelift` (backend w pracy), `wasmtime` ([kod użytkowników](#kod-użytkowników)), `salsa` (kompilacja przyrostowa jak w rust-analyzer); Gleam przeszedł podobną drogę: kompilator w Ruście generuje JS |

  Koszt: wolniejsze pisanie na początku i borrow checker.

  Droga do kompilatora w Sowie:

  1. Etap 0 w Ruście: parser, sprawdzanie uprawnień, `sowa review`, backend TS.
  2. Kompilator w Sowie jako zwykły projekt Sowy (`src/`, `impl/`, `sowa.toml`). To najlepszy test języka: kompilator dostaje tylko `files: Files`, więc z sygnatury widać, że niczego nie wysyła do sieci, a jego zmiany recenzuje `sowa review`.
  3. Bootstrap: etap 0 kompiluje kompilator w Sowie (etap 1), etap 1 kompiluje sam siebie (etap 2), a etapy 1 i 2 muszą dać identyczny wynik.
  4. Kompilator w Ruście zostaje wzorcem, dopóki wersja w Sowie nie przejdzie wszystkich testów, a potem się go zamraża. Go zrobił to w wersji 1.5, przechodząc z C na Go.

  Przed przepisaniem Sowa potrzebuje generyków i modułów. Słowniki (`Map`), `Files` i modyfikacja w miejscu, bez której każda zmiana w drzewie składni kopiowałaby całość, już są.

  Własny generator kodu (2026-12-30) jest już pisany pod to przepisanie. Kod pośredni to zwykłe rekordy i warianty bez wskaźników, a każdy etap to funkcja z danych w dane: drzewo → kod pośredni → krótszy kod pośredni → rozkazy → plik. Wejście i wyjście etapu da się wypisać (`SOWA_IR=1`), więc etapy można przenosić do Sowy po jednym i porównywać z wersją w Ruście bajt w bajt. Procesor zna tylko `arm.rs`, a format pliku tylko `image.rs`. Kompilator w Sowie nie będzie potrzebował rustc, tylko gotowego programu z runtime, który `sowa` już ma w sobie.

  Kompilator w Sowie (2026-12-30) jest w [compiler-sowa](../compiler-sowa/docs/compiler.md) i zbudował sam siebie: etapy 1, 2 i 3 są takie same co do bajtu. Krok 4 z tej listy trwa: wzorcem zostaje Rust, bo wersja w Sowie nie ma jeszcze `test`, `run`, `review`, `ask` ani dowodów. Co z tego wynikło:
  - Tłumaczenie prawie 1:1 się sprawdziło. Te same numery rejestrów i miejsc w ramce co w Ruście kosztowały trochę pracy, ale każdą różnicę było widać od razu w porównaniu tekstów, a nie dopiero w źle działającym programie.
  - Kompilator potrzebował dwóch rzeczy, których Sowa nie miała: plików wbudowanych w program (`static` w `Files`) i zapisu programów (`ExecutableFiles`).
  - Bez własnych generyków dało się napisać całość: `List<T>` i `Map<K, V>` wystarczyły, a moduły dały [katalogi](#katalogi-w-src-2026-12-29).
  - Najwięcej kłopotu z szybkością sprawiło ciche kopiowanie. `var g = s`, po którym kod jeszcze raz czyta `s`, kopiuje cały stan przy każdej zmianie, a `sowa check` o tym nie mówi. Program działa dobrze, tylko coraz wolniej, im więcej ma danych ([otwarte pytanie](#otwarte-pytania)).

  Odrzucone:
  - osobny, prostszy generator kodu dla wersji w Sowie: szybciej by powstał, ale nie byłoby z czym go porównać, a program wynikowy zależałby od tego, którym kompilatorem go zbudowano,
  - gotowe szablony programów w repozytorium: to 1,5 MB plików binarnych, których nikt nie przeczyta. Tworzy je `bootstrap.sh` ze źródeł w `compiler/`,
  - usunięcie kompilatora w Ruście: buduje bibliotekę uruchomieniową i szablony, a bootstrap zaczyna się od niego.

  Nie przepisywać za wcześnie: przy każdej zmianie składni trzeba wtedy poprawiać dwa kompilatory i łańcuch bootstrapu. Rust przepisał kompilator na siebie po około 5 latach, Go po 3. Dobry moment to chwila, gdy specyfikacja przestanie się zmieniać co tydzień.
- **Ruby: składnia tak, semantyka nie.** Z Ruby'ego warto wziąć brak średników i lekkość zapisu. Nie bierzemy monkey-patchingu, `method_missing`, metaprogramowania ani DSL-i, w których nie wiadomo, skąd bierze się metoda. Tą drogą poszły już Elixir (składnia z Ruby'ego, semantyka z Erlanga) i Crystal.
- **Jawne zamiast skrótów:**
  - `unless x` → `if not x`
  - `users.map(&:email)` → `users.map(u => u.email)`
  - `cache ||= load()` → jawny `if`
  - `user&.email` → `match` albo typ bez `nil`
  - `3.days.ago` → `clock.now() - days(3)`

- **Szybkość kompilatora i programu (2026-12-26).** Runtime w testach to osobna biblioteka, a kod testów kompiluje się bez optymalizacji ([compilation.md](compilation.md#pętla-zmiana--test)). Odrzucone:
  - osobny runtime także w `build` i `run`: tam liczy się szybkość programu, więc LLVM ma widzieć całość naraz,
  - testy bez optymalizacji na zwykłym stosie: rekurencja mieści się ok. 9 razy płycej, więc test mógłby paść tam, gdzie program działa. Testy dostały wątek z 80 MB stosu,
  - mutacje bez optymalizacji: ten sam program działa raz na każdego mutanta, więc liczy się czas działania,
  - błąd w `Box`, żeby `Result` był mniejszy: fib(40) był wolniejszy (0,52 zamiast 0,47 s),
  - własny generator kodu, jak w [Kovie](https://github.com/kovalang-org/kova): jej optymalizator i generator mają z testami ok. 51 tys. linii, a cały kompilator Sowy z runtime ok. 17 tys. (zmienione 2026-12-30, zob. „Własny kompilator bez rustc”).
- **`sowa test` i `sowa run` bez rustc (2026-12-26).** W pracy liczy się czas od zmiany do wyniku, a `sowa test` przez rustc nawet bez optymalizacji trwał 0,4–0,7 s. Kompilator zamienia program w pamięci na domknięcia Rusta i od razu go wykonuje, na tym samym runtime co gotowy program ([compilation.md](compilation.md#pętla-zmiana--test)). Wynik i komunikaty są te same, czego pilnuje `cargo test`. `rustc` zostaje w `sowa build` i `--release`. Zastępuje to testy przez rustc bez optymalizacji z punktu wyżej: były wolniejsze i w kompilacji, i w działaniu. Odrzucone:
  - Cranelift przez nocny rustc: front rustc i tak zajmuje ok. 0,5 s, a stabilny Rust go nie ma,
  - Cranelift jako biblioteka: szybszy program w pracy, ale kilkadziesiąt zależności i drugi pełny generator kodu, razem z liczeniem referencji i wywołaniami runtime. Można wrócić, gdy szybkość testów zacznie przeszkadzać,
  - własny kod maszynowy: osobno dla ARM i x86, a na macOS także podpisywanie pamięci wykonywalnej (zmienione 2026-12-30, zob. „Własny kompilator bez rustc”),
  - kod bajtowy z pętlą `match`: podobna szybkość jak przy domknięciach, a potrzebny jest dodatkowy format i jego dekoder,
  - Bun jako domyślny w testach: wymaga osobnego programu, a ttfx_decrypt liczył w nim 2,48 s,
  - osobny proces w tle (demon) i cache między uruchomieniami: cały projekt z 91 tys. linii sprawdza się i testuje w ok. 0,8 s, więc cache dałby mało, a mógłby pokazać stary wynik.
- **Szybkie `sowa build` i szybki gotowy program (2026-12-27).** Celem było wyprzedzenie [Blooda](../examples/bmd/docs/comparison.md). Każda funkcja Sowy to osobny plik Rusta, a rustc pamięta wynik dla każdego pliku, więc po zmianie kompiluje tylko to, co się zmieniło. Runtime jest gotową biblioteką w `sowa`. Zastępuje to `build` z całym programem w jednym pliku z punktu „Szybkość kompilatora i programu”. W programie tekst do 15 bajtów leży w samej wartości, wycinki i `chars(t)` nie kopiują tekstu, a warianty i unie są enumami Rusta. Język się nie zmienił. Odrzucone:
  - funkcje, które nie mogą się nie udać, bez `Result`: rekurencja byłaby szybsza niż w Bloodzie, ale błąd warunku w składniku unii znaczy „nie pasuje” i nie może kończyć programu. Do powrotu, gdy kompilator będzie umiał wskazać takie funkcje,
  - krótsze sprawdzanie zakresu `Int` (przesunięcie bitów zamiast dwóch porównań): rekurencja o 4% mniej instrukcji, ale pętle na liczbach o 15% więcej,
  - `Map` dla identyfikatorów nagłówków w bmd: tylko 4,5% mniej instrukcji, a program przestaje działać z `--bun`,
  - w bmd zdarzenia całego dokumentu w jednym rekordzie stanu: `sowa run` i `--bun` kopiowały wtedy całą listę przy każdej linii,
  - biblioteka standardowa Rusta w małych programach na macOS: dodaje ok. 300 KB i osobny wątek na duży stos. Zastępuje ją [ministd.rs](../compiler/src/ministd.rs), 480 linii. Na Linuksie i w programach z `Server`, `Files` albo `ExecutableFiles` zostaje zwykła,
  - szukanie znaku po 16 bajtów także na x86: nie było na czym tego zmierzyć, więc działa tam pętla po jednym bajcie.
- **Własny kompilator bez rustc (2026-12-30).** Z `--native` `sowa run` i `sowa build` same tworzą kod maszynowy ([compilation.md](compilation.md#własny-kompilator---native)). Wcześniej było to odrzucone jako za drogie: osobny generator dla każdego procesora i dziesiątki tysięcy linii, jak w Kovie. Zmieniły to trzy rzeczy. Runtime zostaje jeden i gotowy, więc generator tłumaczy tylko sam program. Linker nie jest potrzebny, bo kod dokłada się do gotowego programu z runtime. Wystarczyły proste etapy, z których każdy przechodzi funkcję raz. Całość ma ok. 10 tys. linii i zdejmuje z Sowy dwa ograniczenia: czekanie na rustc przy `sowa build` i 10 razy wolniejszy program w `sowa run`. Na razie jest tylko macOS z procesorem ARM. Własny kompilator jest opcjonalny, bo jest nowy: bez `--native` wszystko działa jak dotąd.

  Bezpieczeństwo pamięci nie opiera się na borrow checkerze, bo programu w Rust już nie ma. Daje je jedna zasada w kodzie pośrednim: każda wartość ma jednego właściciela, a zmienna, z której ją zabrano, jest pusta. Pilnują tego testy: te same programy wykonane czterema drogami, także losowe, oraz kompilator z kontrolą pamięci ([Testy pamięci](../compiler/README.md#testy-pamięci)). To słabsza gwarancja niż dowód: błąd w generatorze nadal może zepsuć pamięć, a programista w Sowie nie ma na to wpływu. Odrzucone:
  - Cranelift jako biblioteka: kilkadziesiąt zależności, wolniejsza kompilacja i kompilatora w Sowie nie dałoby się na nim oprzeć bez Rusta,
  - C i tcc albo clang: użytkownik musiałby mieć drugi kompilator, a clang jest dużo wolniejszy niż własny zapis rozkazów,
  - własny linker: wystarcza kopia gotowego programu z pustym miejscem na kod,
  - postać SSA i pełna optymalizacja: dłuższa kompilacja i dużo więcej kodu, a programy pomiarowe i tak wyprzedziły Blooda. Tam, gdzie liczy się każda milisekunda na tekście, zostaje rustc,
  - kod maszynowy także w `sowa test`: testy trwają kilka milisekund, a mutacje i `sowa ask` zmieniają program w pamięci, co z domknięciami jest prostsze,
  - Dyn jako rodzaj na zawsze: kompilator zgaduje typy zmiennych w kilku próbach, a pierwsza nie zna jeszcze typu elementów listy z `map`. Zmienna zostawała wtedy dynamiczna i ttfx_decrypt przepisywał całą listę przy każdym odczycie (2,2 s zamiast 0,07 s). Teraz takie zmienne ustala się od nowa, gdy reszta typów jest już znana,
  - `--native` od razu jako domyślny: generator ma kilka dni, działa na jednym systemie, a błąd w nim może zepsuć pamięć. Najpierw niech go sprawdzą prawdziwe programy,
  - własny kompilator włączany w `sowa.toml` albo zmienną środowiskową: z polecenia nie byłoby widać, który kompilator działa,
  - ciche przejście na rustc albo interpreter, gdy generator czegoś nie umie: `--native` mówi o tym w uwadze, bo czas i plik są inne.
- **Szybszy program: pętle na wielu rdzeniach (2026-12-30).** Celem był program szybszy od tego z [Blooda](../examples/bcsv/docs/comparison.md) także na dużych plikach. Program z `sowa build` sam dzieli długie pętle między rdzenie ([compilation.md](compilation.md#pętle-na-wielu-rdzeniach)). W kodzie nic się nie zmienia, bo jawne uprawnienia już mówią, która funkcja jest czysta. Kompilator łączy też pętlę, która buduje listę, z pętlą, która po niej przechodzi, a runtime szybciej dzieli i skleja teksty. Cel jest osiągnięty tylko częściowo. Sowa wygrywa w serwerze, w bmd na 30 MB i w 4 z 12 pomiarów bcsv. Przegrywa w liczeniu wierszy, w nagłówku, w `stats` i na większości pliku z cudzysłowami. Wygrane na dużych plikach CSV kosztują 7–12 razy więcej pracy procesora, a na jednym rdzeniu Blood jest szybszy. Odrzucone:
  - słowo w języku, np. `parallel for`: człowiek musiałby wiedzieć, kiedy wolno go użyć, a kompilator i tak to sprawdza,
  - stała liczba wątków: dla krótkich pętli za dużo, dla długich za mało. Liczba zależy od zmierzonej pracy,
  - atomowe liczniki odwołań: spowolniłyby każdy program, także na jednym rdzeniu,
  - samodzielne dzielenie pętli w serwerze: rdzenie są potrzebne innym zapytaniom. Autor może zlecić liczenie sam, przez [`threads.map`](rationale-2027.md#liczenie-w-serwerze-na-innych-rdzeniach-2027-01-01),
  - podział sumy `Float` w `stats`: inna kolejność dodawania daje inną ostatnią cyfrę,
  - `mmap` zamiast wczytania pliku: gdy inny program zmieni plik w trakcie, tekst przestałby być poprawnym UTF-8,
  - pełne LTO i cały program w jednym module: mały zysk, a budowanie trwa ponad 3 s,
  - wycinki pliku w warunkach `match` zamiast tekstów: psuły porównywanie wartości,
  - nieudokumentowany rejestr z numerem wątku: Apple może go zmienić,
  - wyższy priorytet wątków i ręczne instrukcje NEON przy szukaniu nazw: bez zysku.

  Czytanie dużego pliku kawałkami opisuje punkt o `chunks` niżej.
- **Duża lista w podzielonej pętli (2027-01-01).** Budowanie indeksu wyszukiwania z 68 tys. artykułów zajmowało 114 GB i 17 s, a na jednym wątku 6 GB i 5,5 s: każdy z ok. 170 kawałków pętli kopiował całe listy i trzymał je do końca. Teraz kopie mają limit, a pętla, która by go przekroczyła, idzie po kolei. Odrzucone:
  - brak podziału zawsze, gdy w stanie jest lista zmieniana przez `replace_at`: przy małej liście podział się opłaca (1 mln elementów i droga praca: 0,08 s zamiast 0,67 s),
  - limit zależny od pamięci komputera: ten sam program na dwóch komputerach zajmowałby różnie dużo,
  - ustawienie w `sowa.toml`: człowiek musiałby wiedzieć, jak działa podział.
- **Duże pliki po raz drugi (2026-12-31).** bmd na 30 MB przyspieszył z 76 do 36 ms, a `stats` w bcsv z 29 do 23,5 ms, i na plikach bez cudzysłowów Sowa przegrywa już tylko w `count` i `headers`. Najwięcej dały kod w `impl/`, który pozwala podzielić pętlę, lista kawałków tekstu jako same pozycje i zwolniona pamięć, która nie leży obok danych czytanych przez inne wątki ([compilation.md](compilation.md#pętle-na-wielu-rdzeniach)). Zasady dla następnych programów są w [optimizing-programs.md](optimizing-programs.md). Odrzucone:
  - `threads.map` w bmd i bcsv: korzysta z tych samych wątków co zwykła pętla, więc nic nie przyspiesza (18 i 18 ms), a wymagałby uprawnienia `Threads` w `src/`,
  - inna liczba wątków przy czytaniu pliku (3, 6, 8 zamiast 4) i przy szukaniu w tekście (9, 12 zamiast 6): bez zysku,
  - mniej pracy na wątek, czyli więcej wątków w krótkich pętlach: samo ich budzenie kosztuje więcej,
  - czytanie w bcsv wiersz po wierszu przez `files.lines()`: gubi różnicę między `\n`, `\r\n` i `\r`, a praca na pojedynczym wierszu nie dzieli się między rdzenie,
  - brak wspólnej puli zwolnionej pamięci: równie szybki, ale wątki brałyby w każdej pętli nową pamięć,
  - odstępy na stosie i między nowymi blokami pamięci: nie zmieniały czasu, bo przyczyną były bloki zwolnione wcześniej.
- **Duży plik kawałkami: `chunks` (2026-12-31).** Pętla po `files.chunks(path)` i `terminal.chunks()` dostaje po kilka MB całych linii. Dzięki temu `headers` w bcsv trwa na każdym pliku ok. 2 ms, a `count` i `stats` na 560 MB zajmują ok. 100 MB pamięci zamiast 680–930 MB i są szybsze niż w Bloodzie. Człowiek nie musi znać rozmiaru kawałka ani myśleć o przeciętych znakach. Ceną jest 2–5 ms na plikach ok. 60 MB, bo program częściej dzieli pracę między wątki. Odrzucone:
  - `lines` do CSV: gubi różnicę między `\n` i `\r\n`, a praca na pojedynczym wierszu nie dzieli się między rdzenie,
  - `List<String>` z `NotText` zamiast `Bytes`: błąd mógłby pojawić się dopiero w środku pętli, a typ listy nie umie tego powiedzieć. `Bytes` nadają się też do plików binarnych,
  - rozmiar kawałka jako argument: jeszcze jedna rzecz do zrozumienia przy czytaniu, a program nie ma z niej pożytku,
  - kawałki cięte w dowolnym miejscu: każdy program musiałby sam sklejać przecięte litery i linie,
  - stałe kawałki po 1 MB: za mało pracy na wiele rdzeni. Większe niż 8 MB (16–64 MB): więcej pamięci bez zysku na dużych plikach. Z 8 MB zeszliśmy potem do 4 MB (następny punkt).
- **bcsv wypisuje wynik na bieżąco (2026-12-31).** Wcześniej `select` i `filter` zbierały wynik w pamięci, żeby przy błędzie na końcu pliku nie wypisać połowy. Teraz wypisują go po każdym kawałku, tak jak Blood. Wynik może być większy niż pamięć: na 560 MB program zajmuje 51–83 MB zamiast 144–344, a pierwszy wiersz jest po 2 ms zamiast 141. Ceną jest słabsza obietnica w `src/`: po błędzie część wyniku jest już wypisana, więc trzeba sprawdzić kod wyjścia. Uprawnienia dalej ma tylko pętla po kawałkach, a liczenie jest w czystych funkcjach, więc dzieli się między rdzenie. Odrzucone:
  - wypisywanie na bieżąco tylko powyżej jakiegoś rozmiaru, tak jak robi oryginał: to samo wywołanie przy błędzie raz dawałoby początek wyniku, a raz nic,
  - zapis do pliku tymczasowego i wypisanie go na końcu: obietnica by została, ale program potrzebowałby uprawnienia do zapisu i miejsca na dysku.
- **Szybsze pliki z cudzysłowami w bcsv (2026-12-31).** `ends_inside` dzieli linię tylko po cudzysłowach i nie robi listy komórek, a `quoted_cell` kończy na szukanej komórce. `contains` z dwuznakowym tekstem nie woła porównania pamięci. Na 67 MB `count` trwa 20 ms zamiast 29, a `stats` 37 zamiast 57. Zmienił się tylko `impl/` i runtime. Odrzucone:
  - pętla po separatorach z osobną funkcją dla jednej komórki: `count` zwolnił z 30 do 33 ms, bo pętla z wołaniem funkcji programu robi najpierw listę dla wielu rdzeni,
  - osobna funkcja mówiąca tylko, czy komórka jest niedokończona, w miejsce `quoted_text`: 2–5% zysku za drugą wersję tych samych reguł,
  - `ends_with` w języku tylko po to: `contains` z dopisanym cudzysłowem daje tę samą odpowiedź.
- **Tekst z kawałka bez kopiowania (2026-12-31).** `to_text` na bajtach od 64 KB nie kopiuje ich, tylko sprawdza UTF-8 i daje tekst na tej samej pamięci. Przed każdym dużym blokiem pamięci jest 32 bajty miejsca na nagłówek tekstu. Kopia powstaje, gdy ktoś zmienia tekst albo bajty, a drugi z nich jest jeszcze używany. W kodzie w Sowie nic się nie zmieniło. Razem z mniejszym kawałkiem (4 MB) i odczytem jednej komórki zamiast całego wiersza `stats` w bcsv na 56 MB zużywa 82 ms procesora zamiast 123 i 27 MB pamięci zamiast 67. Kawałek 4 MB zamiast 8 MB to 13 MB mniej w `stats`, ale na 560 MB `select` trwa 175 ms zamiast 157. Odrzucone:
  - własny typ bajtów zamiast `Vec<u8>` w Ruście: zmiana w ok. 60 miejscach runtime dla jednego szybszego przejścia,
  - `Vec::from_raw_parts` na środku większego bloku: Rust oddaje pamięć pod adresem i z rozmiarem, które musi znać alokator, więc to błąd pamięci,
  - nagłówek tekstu za danymi albo przesunięcie danych w miejscu: tekst rośnie w tę stronę, a przesunięcie kosztuje tyle co kopia,
  - kawałki 1–3 MB: mniej pamięci (16–23 MB), ale `stats` na 560 MB trwa 214–407 ms zamiast 196.
- **Przykład `todobackend` (2026-12-28).** Kopia serwera z Blooda, żeby sprawdzić w Sowie JSON, bazę i stronę naraz oraz porównać szybkość ([porównanie](../examples/todobackend/docs/comparison.md)). Odrzucone:
  - numer zadania jako największy numer plus jeden: po usunięciu ostatniego zadania jego numer by wrócił, a stary link pokazałby inne zadanie. Numer daje licznik w bazie, podbijany w tej samej transakcji,
  - `url` zadania z adresu, pod który przyszło zapytanie: podaje go klient, więc do odpowiedzi mógłby trafić obcy adres. Adres jest wpisany w `view`, a `src/` pokazuje go w przykładzie,
  - zapisanie strony od nowa w Sowie: zgodność z oryginałem sprawdza się najłatwiej na tym samym pliku HTML,
  - tabela `WITHOUT ROWID` w SQLite: dodanie krótkiego zadania jest wtedy szybsze o 13–17%, ale przy rekordach po 1,5 KB trwa 1,5–1,9 raza dłużej, zmiana ponad 2 razy dłużej, a plik jest ponad 2 razy większy.
- **`Float` obok `Money` (2026-12-26).** Wcześniej `0.5` miało typ `Money`, więc średnia temperatur liczyła się jak kwota. Teraz liczba z kropką bierze typ z miejsca, a bez niego jest `Float`, bo taki jest w innych językach. `Money` i `Float` łączy się tylko przez `to_money(x, miejsca)` i `to_float(x)`. Odrzucone:
  - `Money` jako typ domyślny z osobnym zapisem dla `Float`: programy bez kwot (pomiary, grafika, statystyka) miałyby na każdym kroku nie ten typ,
  - automatyczna zamiana `Money` na `Float` w działaniach: kwota gubi grosze po cichu, a w sygnaturze tego nie widać,
  - przyrostki `0.5f` albo `0.5m`: jeszcze jeden znak do nauczenia, a typ i tak wynika z miejsca,
  - `NaN` i nieskończoność: błędny wynik rozlewa się po dalszych obliczeniach i wychodzi daleko od miejsca, w którym powstał. Dzielenie przez zero kończy program od razu, tak jak przy `Int`,
  - zapis z wykładnikiem (`1e21`) w `to_string`: w raporcie dla człowieka jest nieczytelny.
- **Słownik `Map<K, V>` (2026-12-26).** To wartość jak lista, obsługiwana funkcjami `get`, `put` i `keys`. Brak klucza to wariant `NoKey`, więc nie da się go przeoczyć. Odrzucone:
  - `m[k]`: czytelnik nie widzi, co się stanie, gdy klucza nie ma (błąd, `null`, wartość domyślna?),
  - literał `{"a": 1}`: nowa składnia, a w programach słownik prawie zawsze powstaje w pętli,
  - zmiana w miejscu (`m.put(k, v)`): lista, rekord i słownik zachowywałyby się różnie. Runtime i tak nie kopiuje słownika, którego nikt inny nie trzyma,
  - kolejność dowolna albo posortowana po kluczu: dowolna daje inny wynik przy każdym uruchomieniu, a sortowanie kosztuje i zaskakuje. Kolejność dodania widać w kodzie,
  - klucze `Float` i `Money`: `0.1 + 0.2` i `0.3` to różne klucze, a w `Money` `1.5` i `1.50` są równe,
  - `for k, v in m`: druga postać pętli. Wystarczy `for k in keys(m)`.
- **Brak wartości to wariant `NoValue` (2026-12-27).** W API z zewnątrz pola bywają puste (`"deadline": null`), a Sowa nie umiała ich odczytać. `deadline: String | NoValue` nie wymaga nowej składni i pasuje do `NoKey`, `NoRow` i `NoFile`. `null` i brak pola znaczą to samo, jak dla `Option` w Bloodzie i w Ruście z serde. Odrzucone:
  - nazwa `Null`: od razu widać związek z JSON-em, ale trzeba znać to pojęcie, a w innych językach `null` może pojawić się wszędzie,
  - `null` małą literą w typie: wyjątek od zasady, że warianty pisze się wielką literą,
  - `String?`: krótsze, ale to drugi zapis unii, a w `match` i tak potrzebna jest nazwa. Do powrotu, gdy w typowym rekordzie pustych pól będzie kilkanaście,
  - `deadline?: String`: działa tylko w rekordzie, a nie w wyniku funkcji ani w liście,
  - `Option<String>`: drugi mechanizm obok unii, trzeba znać `Some` i `None`,
  - dowolny własny wariant jako `null` (`String | NoDeadline`): przy dwóch wariantach bez danych nie wiadomo, który to `null`,
  - wartość domyślna (`deadline: String = ""`): „brak terminu” wygląda jak pusty tekst,
  - rozróżnianie `null` i braku pola w samym `NoValue`: potrzebuje go dopiero `PATCH`, a do tego jest `NoField` (niżej).
- **Budowa słownika w runtime (2026-12-26).** Lista wpisów w kolejności dodania i własna tablica z haszowaniem, która wskazuje miejsca w tej liście. Odrzucone:
  - `HashMap` z biblioteki Rusta obok listy wpisów: każdy klucz trzeba by trzymać dwa razy,
  - osobny typ Rusta dla każdego `Map<K, V>` w kodzie z rustc: nie obejmuje unii ani zawężeń, a maszyna wirtualna i tak potrzebuje postaci ogólnej. Słownik pamięta za to ostatnio sprawdzony typ, więc granica funkcji nie przegląda go od nowa.
- **Pliki i wiersz poleceń jako uprawnienia (2026-12-26).** `Files` widzi jeden katalog, a `Terminal` argumenty, wejście i wyjście. Błąd pliku to wariant, a nie wyjątek. Odrzucone:
  - osobny typ na leniwe wiersze albo słowo kluczowe: kolejne pojęcie do wyjaśnienia, a pętla wygląda tak samo. `for line in try files.lines(path)` czyta po jednym wierszu, a dla czytelnika to zwykła lista,
  - `read_line() -> String | EndOfInput`: każda pętla miałaby `while true` i `match`. Prostsze `read_line() -> String` weszło 2026-12-27, zob. niżej,
  - argumenty jako parametr `main`: byłby to drugi sposób podawania wejścia obok zasobów, a testy i tak biorą je z `[resources.test]`,
  - więcej wariantów `FileError` (brak praw, katalog zamiast pliku, pełny dysk): program prawie zawsze robi z nimi to samo. Osobno jest tylko `NoFile`, bo brak pliku bywa zwykłym przypadkiem,
  - zapis bez wyniku: pełny dysk wyszedłby dopiero przy odczycie. `sowa check` nie pozwala pominąć wyniku zapisu,
  - domyślny `dir = "."`: człowiek ma widzieć w `sowa.toml`, do czego program ma dostęp.

  Znane ograniczenia: zapis przerwany w połowie zostawia część pliku, granica `dir` nie chroni przed innym programem, który w tej samej chwili podmienia dowiązanie, a na macOS `A.txt` i `a.txt` to zwykle ten sam plik (w `memory` i na Linuksie dwa różne). Nazwę pliku spoza UTF-8, możliwą na Linuksie, `list` pokazuje ze znakiem `�`, więc takiego pliku nie da się otworzyć.
- **`ExecutableFiles`: zapis programów jako osobne uprawnienie (2026-12-30).** Program, który tworzy inne programy, ma to mieć w sygnaturze, tak jak dostęp do terminala: `fn build(code: Bytes, output: ExecutableFiles)`. Jest jedna metoda, `write`. Plik powstaje obok pod nazwą tymczasową i dopiero gotowy zastępuje stary. Przy zapisie w miejscu macOS zabijał nowy program, gdy stary jeszcze działał (3 próby na 3), a z `rename` ani razu. Odrzucone:
  - metoda w `Files`, np. `files.write_executable(…)`: z sygnatury z `files: Files` nie byłoby widać, że funkcja tworzy programy,
  - pole `executable = true` w zasobie `Files`: widać je tylko w `sowa.toml`, a w sygnaturze nadal jest `Files`,
  - prawo do uruchomienia dla każdego pliku: każdy program, który zapisuje raport, mógłby też zapisać program,
  - nazwa `Programs`: sugeruje uruchamianie programów, a to uprawnienie tylko zapisuje pliki, które można uruchomić,
  - nazwa `Executables`: skrót, który trzeba znać,
  - nazwa `Binaries`: myli się z dowolnymi bajtami,
  - nazwa `Installer`: niczego nie instaluje.

  Znane ograniczenie: `Files` nie zmienia praw istniejącego pliku, więc z tym samym katalogiem może podmienić treść programu, który już tam jest.
- **`static` w `Files` (2026-12-30).** Program z szablonami ma działać jako jeden plik. Pole, reguły i komunikaty są te same co w `Server`, więc nie ma nowego pojęcia. Odrzucone:
  - `dir` i `static` razem, czyli pliki z dysku przykrywające wbudowane: z kodu nie byłoby widać, skąd jest treść,
  - katalog poza `impl/`: agent zmienia szablony razem z kodem, więc zatwierdzanie ich zatrzymywałoby każdą zmianę.
- **Bez wpisów domyślnych w `sowa.toml` (2026-12-27).** `src`, `impl` i `docs` to domyślne katalogi, a `Terminal`, `Clock` i `Random` bez ustawień bierze się z parametrów `main` w `src/`. Wpis `terminal = { type = "Terminal" }` powtarzał tylko sygnaturę, którą człowiek i tak zatwierdza. `sowa review` dalej pokazuje nowy parametr `main` jako uprawnienie. Koszt: `sowa.toml` nie jest już pełną listą zasobów, pełna jest sygnatura `main`. Odrzucone:
  - krótszy wpis `terminal = {}`: nadal powtarza nazwę z `main`,
  - pominięcie samego `type` przy bazie albo serwerze: wpis z adresem ma być zrozumiały bez zaglądania do `main`,
  - domyślny zegar i losowanie w testach: przykłady dawałyby inny wynik przy każdym uruchomieniu,
  - `main` tylko w `impl/` jako źródło uprawnień: agent dałby je sobie sam.
- **`terminal.read_line() -> String` (2026-12-27).** Pytanie do człowieka i jedna odpowiedź. Bez tej metody najprostszy program `examples/hello` miał pętlę po `lines()` z `return` po pierwszym wierszu, co trudno wyjaśnić. Po końcu wejścia wynik to pusty tekst. Koszt: nie widać różnicy między pustym wierszem a końcem wejścia, a pętla `while`, która czeka na niepustą odpowiedź, po końcu wejścia się nie skończy. Do czytania wielu wierszy zostaje `for line in terminal.lines()`. Odrzucone:
  - wynik `String | EndOfInput`: `match` już w pierwszym programie, choć przy pytaniu do człowieka koniec wejścia prawie się nie zdarza,
  - `terminal.ask(pytanie)`: to samo, co `write` i `read_line`, więc druga droga do tego samego.
- **`Bytes` i funkcje na bitach (2026-12-26).** Odrzucone:
  - operatory `&`, `|`, `^`, `<<`, `>>`: `&` obok `&&` łatwo pomylić, a ich pierwszeństwo mało kto pamięta. `bit_and(a, b)` czyta się bez tej wiedzy, a potrzebne jest rzadko,
  - `bit_not` i gotowy obrót bitów: wynik zależy od szerokości liczby, której `Int` nie ma. Obrót 32-bitowy to dwie linie ([design.md](design.md#bajty-i-bity-bytes)),
  - typ `Byte`: wystarczy `Int` od 0 do 255,
  - bajty w tekście: `to_text` zwraca `String | NotText`, więc obraz nie trafi po cichu do `String`.
- **Zmiana elementu listy: `replace_at(xs, i, x)` (2026-12-30).** Bez tej funkcji program, który ciągle zmienia dużą tablicę (obraz w grze, plansza, sito), musiał składać listę od nowa po kolei albo trzymać punkty w słowniku. Obraz 320×200 rysowany kolumnami, jak w grze 3D, trwał ze słownikiem 2,18 ms, a z `replace_at` trwa 0,07 ms (Apple M3 Ultra, program z `sowa build`, najlepszy z 3 pomiarów; z `--native` 2,23 i 0,09 ms). Działa jak `put` w słowniku: zwraca nową wartość, a runtime zmienia starą w miejscu, gdy nikt inny jej nie trzyma. `at` i `replace_at` mają to samo słowo i tę samą zasadę: indeks poza listą to błąd programu. Odrzucone:
  - `xs[i] = x`: Sowa nie ma `[ ]` do indeksowania, a taki zapis wygląda na zmianę wspólnej listy, choć zmienia się tylko jedna zmienna,
  - `put` także dla listy: w słowniku `put` dodaje brakujący klucz, a w liście indeks poza nią musi być błędem, więc jedna nazwa znaczyłaby dwie rzeczy,
  - samo `replace`: kojarzy się z zamianą fragmentu tekstu i nie mówi, że chodzi o indeks,
  - osobny typ zmiennej tablicy: czytelnik musiałby wiedzieć, które wartości zmieniają się pod ręką,
  - `replace_at` dla tekstu: znak ma od 1 do 4 bajtów, więc podmiana i tak przesuwa resztę tekstu.
- **Okno: uprawnienie `Window` (2026-12-30).** Gra i program z rysunkiem potrzebują obrazu i klawiszy, a terminal nie pokaże punktów ani nie powie, że klawisz jest trzymany. Program oddaje gotowy obraz jako zwykłą listę liczb, więc rysowanie to czysta funkcja, którą sprawdza zwykły `example`. Odrzucone:
  - metody `line`, `rect`, `text` w `Window`: każda to kolejna rzecz do zapamiętania, a rysowanie przez uprawnienie trudniej sprawdzić w teście. Linie i napisy to zwykłe funkcje na liście,
  - `window.run(state, step, draw)`, w którym pętlę prowadzi runtime: czytelnik musiałby wiedzieć, kto i kiedy woła te funkcje. Zwykłe `while window.is_open()` widać w całości,
  - osobne `wait` albo zegar do pilnowania tempa: zapomniane daje grę, która na szybszym komputerze jest szybsza. Tempo jest więc częścią `show`,
  - wbudowany typ z wariantami `Left`, `Up`, `Space`: warianty nie mają przedrostka, więc te nazwy byłyby zajęte we wszystkich programach. Koszt tekstów: literówki `"rigth"` kompilator nie zauważy,
  - tytuł i rozmiar w `sowa.toml`: rozmiar wynika z obrazu, a tytuł zmienia się w trakcie, np. na liczbę punktów,
  - biblioteka do okien, np. SDL albo winit: programy musiałyby ją mieć obok siebie albo w środku. AppKit jest w każdym macOS i ładuje się dopiero, gdy program otwiera okno.
- **Szybkość i pamięć gry jak w Bloodzie (2026-12-31).** [Doom](https://github.com/sowalang/doom/blob/main/docs/porownanie.md) rysował klatkę wolniej niż program w Bloodzie i zajmował wiele razy więcej pamięci. Wystarczyły zmiany w kompilatorze ([compilation.md](compilation.md#pętle-po-listach)) i prostsze składanie tekstur w grze; w języku nic nie doszło. Odrzucone:
  - typ małych liczb, np. lista z bajtem albo dwoma na element: `Bytes` trzyma już jeden bajt na liczbę i tyle tu wystarcza, a każdy kolejny typ liczb czytelnik musiałby znać,
  - funkcja do kopiowania kawałka listy: zwykła pętla znaczy to samo, a kompilator sam robi z niej jedno kopiowanie,
  - mniejszy zapas zwolnionej pamięci (4 albo 1 MB zamiast 32): gdy rosnące listy biorą miejsce z zapasu, pamięć gry prawie się od tego nie zmienia, a filtr dużego pliku CSV był o 2–3% wolniejszy.
- **Dźwięk: uprawnienie `Speaker` (2026-12-30).** Program oddaje gotowe próbki jako zwykłą listę liczb, tak jak obraz w `Window`. Dźwięk liczy więc czysta funkcja, którą sprawdza zwykły `example`. Odrzucone:
  - `tone(hz, ms)`: wystarcza na sygnał, ale nie na szum, nagranie ani na zjazd, w którym nowy ton nie zaczyna fali od nowa. Dźwięk [Tasmana](https://github.com/sowalang/tasman1/blob/main/docs/ekrany.md#dźwięk) byłby tylko podobny do oryginału. Ton to krótka funkcja na liście,
  - dźwięk jako metoda `Window`: program bez okna też może grać, a z typu parametru nie byłoby widać, że gra wydaje dźwięki,
  - pliki WAV i MP3: dekoder w każdym programie. WAV da się przeczytać przez `read_bytes`,
  - podawanie liczby próbek na sekundę i stereo: jeszcze dwie rzeczy do zapamiętania przy każdym `play`. 44100 i mono wystarczają na początek,
  - `play`, które czeka na koniec: gra stałaby w miejscu. Skutek: program bez okna, który tylko gra, skończy się, zanim cokolwiek zabrzmi. Czy potrzebne jest osobne `wait()`, pokaże pierwszy taki program,
  - Audio Queue Services z macOS: kolejka, w której przez chwilę nic nie było, połyka następny dźwięk.
- **Bun przestarzały (2026-12-26).** Zgodność dwóch wykonań (bez rustc i przez rustc) wystarcza, a trzecie, `--bun`, trzeba by utrzymywać przy każdej nowej funkcji. Backend zostaje w kompilatorze, ale nie dostaje nowych funkcji ([compilation.md](compilation.md)). Zmienione 2027-01-01: [backendu już nie ma](rationale-2027.md#bez-backendu-dla-buna-2027-01-01).
- **Nawias przy działaniu po `or` (2026-12-27).** `get(m, k) as Int or 0 + 1` to błąd, który podaje oba zapisy: `(… or 0) + 1` i `… or (0 + 1)`. Czytający nie musi znać kolejności działań, a pomyłka w liczniku nie liczy już po cichu źle. Odrzucone:
  - po `or` całe wyrażenie, jak wcześniej: `or 0 + 1` dodawało jeden tylko wtedy, gdy klucza nie było,
  - `or` mocniejsze niż `+`: ten sam zapis zmieniłby znaczenie, a kolejność nadal trzeba by znać.
- **`Int` obok `Float` tylko przez `to_float` (2026-12-27).** Po `xs = [n, 0.5]` z `n = 3` działanie `at(xs, 0) / k` z `k = 2` dawało 1 zamiast 1.5, bez ostrzeżenia. Teraz `[n, 0.5]` to błąd, a tak samo `xs + [n]`, `put(m, "a", n)` i `[n]` po `or`. Odrzucone:
  - zamiana `Int` na `Float` bez zapisu: w kodzie nie widać, gdzie liczba się zmienia, a łączenie list musiałoby przeglądać całą listę,
  - sam opis w dokumentacji: dzielenie nadal po cichu ucinałoby ułamek.
- **Ta sama reguła dla `Money` i dla pierwszej wartości `var` (2026-12-29).** Po `var x = net` i `x = 3` wyrażenie `x / 2` dawało 1 zamiast 1,50, a `var x = n`, które dostawało kwotę tylko w jednej gałęzi `if`, w drugiej dzieliło całkowicie. Teraz literał jest tam kwotą, a `Int` z obliczeń to błąd z podpowiedzią `to_money(n, 2)`. Skutek uboczny: `var sum = 0`, do której pętla dodaje kwoty, trzyma `Money` od początku, więc suma pustej listy to `0.00`, a nie `0`. Odrzucone:
  - błąd także dla `var sum = 0`: najczęstszy zapis sumy wymagałby `0.00`, choć z kodu i tak widać, że to kwota,
  - zamiana `Int` na `Money` bez zapisu: z tego samego powodu co przy `Float`,
  - osobna reguła dla kwot: dwie reguły dla liczb to więcej do zapamiętania.
- **Przypisanie w lambdzie do `var` spoza niej to błąd (2026-12-29).** `xs.map(x => …)` z `sum = sum + x` w środku zostawiało na zewnątrz `sum` równe 0. Dotyczy każdej lambdy, także w `db.transaction`. Odrzucone:
  - zmiana zmiennej na zewnątrz, jak w JavaScripcie: `map` mógłby wtedy zmieniać wszystko dookoła, a w `web.serve` dwa żądania zmieniałyby tę samą zmienną naraz,
  - uwaga zamiast błędu: program z takim przypisaniem zawsze liczy co innego, niż widać w kodzie.
- **`parse_date(text) -> Date | NotADate` (2026-12-29).** `text as Date or …` zawsze dawało wartość po `or`, nawet dla `"2001-02-03"`. Teraz to błąd, tak jak `text as Int`. Odrzucone:
  - `as Date`, które czyta tekst: `as` sprawdza wartość, a nie ją przelicza,
  - wynik `NotANumber`: data to nie liczba, a nazwa błędu ma mówić, co się nie udało,
  - inne formaty (`3.02.2001`): kolejność dnia i miesiąca zależy od kraju.
- **`try` przed funkcjami wbudowanymi (2026-12-27).** `n = try parse_int(text)` działa tak samo jak przed funkcją z programu, więc znika wyjątek do zapamiętania. Odrzucone:
  - `try` tylko przed funkcjami z programu i metodami uprawnień: w zamian trzeba pisać `parse_int(text) as Int or return NotANumber` i powtarzać nazwę błędu,
  - `try` w lambdzie `map`, `filter`, `sort_by` i `group_by`: lambda nie może zakończyć funkcji, więc `ts.map(t => try parse_int(t))` dawało listę z błędem w środku, `[1, NotANumber]`. Teraz to błąd kompilacji z podpowiedzią, żeby napisać pętlę `for`. W `db.transaction(tx => …)` `try` zostaje, bo kończy transakcję, a jej wynik to ten błąd.
- **`NoField`, czyli pole, którego nie podano (2026-12-28).** W `PATCH` brak pola znaczy „nie ruszaj”, a `null` „usuń”, więc jeden `NoValue` nie wystarcza. `title: String | NoField` dopuszcza brak pola, a `String | NoValue | NoField` rozróżnia wszystkie trzy stany. To drugi wbudowany wariant, a nie nowa składnia. Odrzucone:
  - nazwa `Unchanged`, jak w `FieldPatch` Blooda: mówi, co program zrobi, a nie co było w danych,
  - osobny typ `FieldPatch<T>`: trzeba by go znać, a unia mówi to samo.
- **Czytanie danych z zewnątrz (2026-12-28).** Reguły, bez których złe dane przechodziły jako dobre albo zatrzymywały serwer ([design.md](design.md#dane-z-zewnątrz-json-i-formularz)):
  - niepusty tekst bez `=` nie jest formularzem. Wcześniej `PATCH` z treścią, która nie była JSON-em, czytał się jako rekord bez pól i kończył kodem 200. Odrzucone: wymaganie `=` w każdej części, bo adresy miewają `?debug&filter=active`, i odrzucanie formularza bez znanych pól, bo linki miewają dodatki w rodzaju `utm_source`,
  - liczba w cudzysłowie to w JSON-ie tekst. Wcześniej `{"order": "5"}` pasowało do `Int`, a przy `Int | String` tekst `"0123"` stawał się liczbą 123,
  - JSON i formularz mają najwyżej 1000 poziomów zagnieżdżenia. Wcześniej 1 MB nawiasów `[` zajmował ponad 300 MB pamięci. Blood i serde mają granicę 128. Dane z własnej bazy granicy nie mają,
  - czas odczytu nie zależy od tego, ilu typów trzeba spróbować. Wcześniej formularz `n.n.n…` o długości 16 KB czytał się 66 sekund, a przy unii dwóch rekordów, które zawierają same siebie, każdy poziom podwajał czas. Odrzucone: mniejsza granica głębokości, bo podwajanie zatrzymuje serwer już przy 30 poziomach.
- **Usuwanie przez `db.delete` (2026-12-28).** Wystarczy samo `Db`, a funkcja, która tylko czyta, bierze `DbRead`. Przy okazji kompilator sprawdza argumenty metod bazy, bo `db.save("tasks", id: 1, …)` bez żadnego błędu zapisywało wartość pod złym kluczem. Odrzucone:
  - osobne uprawnienie `DbDelete`: `save` też nadpisuje bezpowrotnie, więc podział obiecywałby ochronę, której nie ma,
  - wynik `Deleted | NoRow`: `save` wyniku nie ma, a o tym, czy było co usunąć, mówi wcześniejszy `get`,
  - `delete_all(kolekcja)`: potrzebne rzadko, a pętla po `all` w transakcji to cztery linie,
  - tabela `WITHOUT ROWID` w SQLite: przy rekordach po 100 B odczyt wszystkich jest szybszy o 13%, ale przy 1 KB trzy razy wolniejszy, a plik trzy razy większy.
- **`try` z błędem cofa transakcję (2027-01-01).** Wcześniej `try` w `db.transaction(tx => …)` kończył ją błędem, ale to, co zapisano przed nim, zostawało w bazie. Kto zna transakcje z innych języków, spodziewa się cofnięcia, a z kodu nie było widać, że jest inaczej. `return` i `or return` nadal zatwierdzają, także gdy zwracają błąd, więc `return save_all(tx)` zatwierdza, a `return try save_all(tx)` cofa. Odrzucone:
  - cofanie po każdym zwróconym błędzie: lambda nie ma zapisanego typu wyniku, więc nie wiadomo, co w niej jest błędem. `return NotFound` bywa zwykłą odpowiedzią po zapisie, np. do dziennika, a `try` zawsze znaczy „nie udało się”,
  - globalny znacznik „był `try` z błędem”, który sprawdza transakcja: lambda w zmiennej może mieć własny `try` (`f = x => try check(x)`), więc `xs.map(f)` w środku cofałoby transakcję, która się udała. Od 2027-01-01 `try` w takiej lambdzie to i tak błąd kompilacji.
- **`try` w lambdzie tylko wprost w `db.transaction` (2027-01-01).** `xs.map(x => try check(x))` było błędem, ale `f = x => try check(x)` i `xs.map(f)` przechodziło przez `sowa check`. Błąd zostawał wtedy na liście, a program przerywał się dopiero w działaniu. Tak samo było z lambdą pod drugą nazwą, na liście i w polu, a w `web.serve` klient dostawał kod 500. Teraz wystarczy spojrzeć na miejsce, w którym stoi lambda. Odrzucone:
  - zgoda na zmienną, która trafia tylko do `db.transaction`: czytający musiałby znaleźć każde użycie zmiennej, żeby wiedzieć, co kończy `try`. Taką lambdę można wpisać wprost,
  - błąd dopiero przy `xs.map(f)`: kompilator musiałby śledzić, dokąd trafia lambda, także przez drugą nazwę i listę, a błąd stałby daleko od `try`,
  - `try`, które z lambdy kończy całą funkcję: przy `xs.map(f)` nie byłoby widać, że funkcja może się w tym miejscu skończyć.
- **Rodzaj treści z typu `body` (2026-12-28).** `Html` wychodzi jako `text/html`, `String` jako `text/plain`, a reszta jako JSON. Wcześniej każda treść była HTML-em, więc skrypt wpisany przez użytkownika i odesłany w `String` działał w przeglądarce. Odrzucone:
  - pole `content_type` w odpowiedzi: jeszcze jedna rzecz do pomylenia przez agenta i do sprawdzenia przez człowieka,
  - `Bytes` w `body`: z samych bajtów nie wynika rodzaj pliku, więc to błąd kompilacji. Od 2027 plik wysyła się jako [`File` z nazwą](rationale-2027.md#pliki-w-odpowiedzi-serwera-2027-01-01).
- **Odpowiedzi serwera z gotowej listy (2026-12-28).** `Created`, `NoContent` i `InternalServerError` nazywają się jak kody HTTP, a nieznana nazwa to błąd kompilacji. Wcześniej nieznany wariant dawał po cichu 500, także `Unavailable` w invoices. Odrzucone:
  - `Response(status: 201, body: …)`: z typu w `src/` nie widać, co serwer może odpowiedzieć,
  - `MethodNotAllowed(allow: List<Method>)`: lista metod powtarzałaby tabelę adresów z `match`. Zła metoda na znanym adresie daje 404. [Zmienione w 2027](rationale-2027.md#nagłówki-i-ciasteczka-2027-01-01), bo wymaga tego MCP.
- **Przekierowanie na `//inny.example` to błąd programu (2027-01-01).** `design.md` obiecywał, że warunek `starts_with(value, "/")` zatrzyma przekierowanie na inną domenę, a taki adres przez niego przechodził. Teraz odrzuca go serwer, więc w każdym programie ten warunek znaczy to, co widać. Odrzucone:
  - dłuższy warunek w typie: o `//` i `/\` musiałby pamiętać autor każdego programu i każdy, kto czyta jego `src/`,
  - zamiana na `/inny.example` albo `/%2Finny.example`: użytkownik trafiałby na nieistniejącą stronę, a w logu nie byłoby dlaczego,
  - tylko własna domena w każdym `Redirect`: logowanie przez inny serwis i płatności potrzebują pełnego adresu.
- **`query` jako tekst (2026-12-28).** Czyta się go jak formularz: `req.query as TaskFilter or …`. Odrzucone: `query: Map<String, String>`, bo typ rekordu sprawdza nazwy i wartości, a słownik nie.
- **`cors` i `static` w `sowa.toml` (2026-12-28).** To, czy obca strona może wołać serwer i jaki katalog widzi świat, zatwierdza człowiek razem z adresem serwera. Odrzucone:
  - nagłówki CORS w programie: agent mógłby otworzyć API w nieczytanym `impl/`, a obsługę `OPTIONS` pisałoby się w każdym programie,
  - lista adresów w `cors`: na razie wystarcza jeden adres albo `"*"`,
  - strona w `html"…"`: kilkaset linii HTML-a i JavaScriptu w pliku `.sowa`,
  - `Files` i funkcja, która robi `Html` z pliku: program dostałby dostęp do dysku, a `Html` treść, której nie widać w kodzie,
  - dowolny katalog projektu: `static = "."` pokazałoby światu bazę. Katalog musi leżeć w `impl/` i nie może być dowiązaniem,
  - zatwierdzanie plików strony: zmieniają się często i są długie. `sowa review` wymienia je z nazwy, bo skryptów w przeglądarce nie ogranicza żadne uprawnienie.
- **Domyślny port serwera: 7777 (2026-12-30).** Bez `listen` serwer słucha na `127.0.0.1:7777`, a wcześniej na `127.0.0.1:8080`, czego dokumentacja nie mówiła. Port łatwo zapamiętać i rzadko jest zajęty na komputerze programisty. Używają go niektóre serwery gier. Odrzucone:
  - 8080, 8000, 5000 i 3000: często zajmują je inne narzędzia (Tomcat, serwer z Pythona, AirPlay na macOS, Node),
  - 7692, czyli SOWA na klawiaturze telefonu: trudniej zapamiętać,
  - domyślny adres `0.0.0.0`: program byłby widoczny w sieci, choć nikt tego nie wpisał.
- **Serwer na jednym wątku (2026-12-28).** Program dostaje zapytania po jednym, więc między `get` a `save` nie wejdzie inne. Od 2027-01-01 wyjątkiem jest zapytanie, które czeka na `Http`, `Tcp` albo `clock.sleep` ([rationale-2027.md](rationale-2027.md)). Połączenia obsługuje pętla zdarzeń (kqueue, epoll) i zostają otwarte. Mały program odpowiada teraz na 62 tys. zapytań na sekundę przez jedno połączenie i 158 tys. przez 64, a z wątkiem na każde połączenie i zamykaniem go po odpowiedzi było 15 i 26 tys. (Apple M3 Ultra, klient na tym samym komputerze). Koszt: długie liczenie poza [`threads.map`](rationale-2027.md#liczenie-w-serwerze-na-innych-rdzeniach-2027-01-01) wstrzymuje pozostałe zapytania, a same zapytania obsługuje jeden rdzeń. Kilka rdzeni daje od 2027-01-02 [`processes`](rationale-2027.md#kilka-procesów-serwera-2027-01-02), ale tylko w programie bez `Db` i plików. Odrzucone:
  - program w wielu wątkach albo procesach z `Db`: `get` i `save` bez transakcji dawałyby wyścigi, których z kodu nie widać,
  - `poll` zamiast kqueue i epoll: jeden kod na oba systemy, ale przy 1000 otwartych połączeń prototyp był 10 razy wolniejszy (5 wobec 53 tys. zapytań na sekundę).
- **Wspólny zapis w serwerze (2026-12-29).** Zatwierdzenie w SQLite trwa dłużej niż sam zapis, więc zapytania, które przyszły w tej samej chwili, serwer zatwierdza razem. Odpowiedzi wysyła dopiero potem, więc klient nie dowie się o zapisie, którego nie ma w bazie. Gdy coś się nie uda, serwer cofa całość i obsługuje te same zapytania od nowa, każde osobno. Może tak zrobić, bo żadna zmienna programu nie przeżywa zapytania, a przed każdym działaniem poza bazą (plik, `Http`, wiersz na ekranie) wspólny zapis jest przerywany. W programie i w języku nic się nie zmienia. Razem z dwiema następnymi decyzjami dodawanie w `todobackend` przyspieszyło przy 8 połączeniach z 38 do 75 tys. na sekundę. Ograniczenie: gdy razem z zapisem przyjdzie wolne zapytanie, odpowiedź na zapis czeka, aż ono się skończy, a baza jest przez ten czas zablokowana dla zapisów z innych programów. Odrzucone:
  - dobieranie do otwartego zapisu zapytań, które przyszły później: przy 8 połączeniach wolniej (50 zamiast 55 tys. dodań na sekundę), przy 64 prawie bez zmian (76 zamiast 73 tys.),
  - powrót do osobnych zapisów po każdym zapytaniu dłuższym niż 1 ms: takie trafiają się stale, więc nic nie zostawało z zysku. Teraz po wolnym zapytaniu serwer wraca do nich na sekundę tylko wtedy, gdy czekały na nie gotowe odpowiedzi,
  - aktywne czekanie na następne zapytanie: poniżej 1% zysku,
  - mniejsze strony bazy (1 KB): dodawanie szybsze o 5–13%, ale dłuższe rekordy zajmują wtedy osobne strony, a istniejące bazy i tak zostałyby przy starych,
  - `locking_mode = EXCLUSIVE`: gdy serwer działa, inny program nie otworzyłby bazy,
  - `synchronous = OFF`: zanik zasilania mógłby uszkodzić bazę.
- **Dziennik bazy w osobnym wątku (2026-12-29).** SQLite dopisuje zmiany do dziennika (WAL), a co 1000 stron przepisuje je do pliku bazy i czeka wtedy na dysk. Robił to co kilkaset zapisów jeden z nich i trwał sto razy dłużej niż inne. W serwerze robi to teraz osobny wątek, a zapis dopiero wtedy, gdy dziennik ma 16 MB. SQLite przed wersją 3.51.3 ma przy tym [błąd](https://www.sqlite.org/wal.html#walresetbug): może uszkodzić bazę, gdy jedno połączenie zapisuje, a drugie w tej samej chwili zaczyna przepisywać dziennik. macOS 15.7 ma wersję 3.43. Dlatego wątek dostaje zadanie dopiero wtedy, gdy już przy poprzednim zapisie nikt dziennika nie przepisywał. Ostatni zapis nie jest wtedy jeszcze przepisany, a takiego dziennika SQLite nie zaczyna od nowa. Przy ok. 785 tys. wymuszonych przestojów w najgorszym miejscu baza ani razu się nie uszkodziła. Nie chroni to przed innym programem, który pisze do tej samej bazy: na to pomaga tylko nowsze SQLite w systemie. Odrzucone:
  - zadanie dla wątku, gdy tylko jest wolny: ta wersja w próbie z przestojami uszkadzała bazę,
  - przepisywanie tylko w wątku: dziennik zaczyna się od nowa dopiero, gdy jest przepisany do końca, więc przy ciągłym zapisie urósł do 800 MB,
  - rzadsze przepisywanie bez wątku: zapis szybszy o jedną czwartą, ale zanik zasilania zabrałby cztery razy więcej ostatnich zmian.
- **Kolekcje w pamięci (2026-12-29).** `all` czytało przy każdym zapytaniu wszystkie wiersze z bazy i zamieniało je z JSON-a. Teraz kolekcja czytana drugi raz zostaje w pamięci, a zapisy ją poprawiają. Zmianę zrobioną przez inny program wykrywa `PRAGMA data_version`. Odhaczenie jednego z 1000 zadań przyspieszyło przy 8 połączeniach z 6 do 26 tys. na sekundę. Kolekcja powyżej 32 MB jest nadal czytana z bazy, żeby program nie zajął po cichu całej pamięci. Odrzucone:
  - `get` z pamięci: samo sprawdzenie, czy ktoś nie zmienił bazy, trwa 1,2 µs, a zwykły odczyt 1,7 µs,
  - kolekcja w pamięci od pierwszego odczytu: program, który czyta ją raz, traciłby na to czas,
  - `BTreeMap` zamiast posortowanej listy: program większy o 33 KB,
  - własna pamięć stron dla SQLite: ok. 100 wierszy `unsafe`. SQLite z macOS po każdym zapytaniu oddaje swoją pamięć i musi ją zbierać od nowa. Wystarczyło to wyłączyć: dodawanie przy 8 połączeniach przyspieszyło o 32%.

## Jak to robią inni

| | nazwa wartości | warunki na typach |
|---|---|---|
| Ruby | `\|n\|`, `_1`, `it` (3.4; `it` nie jest zarezerwowane, zmienna wygrywa) | tylko runtime (`validates`, dry-types) |
| Rust | zawsze własna (`\|n\|`) | runtime, biblioteki `nutype`, `deranged`; [Flux](https://github.com/flux-rs/flux) w kompilacji: `i32{v: 0 <= v && v <= 100}` |
| TypeScript | zawsze własna (`n =>`) | runtime: Zod, Valibot, ArkType (`type("0 <= number.integer <= 100")`); typy oznaczone (brand) jako obejście |

Sowa łączy domyślną nazwę jak w Rubym (`α`), własną nazwę jak w Ruście i TS, i sprawdzanie w kompilacji jak we Fluksie.

Jeśli trzeba czegoś w TS już dziś: pod względem czytelności wygrywa ArkType, a pod względem ekosystemu Zod z `.brand()`.

## Podobne projekty

Katalog [agentlanguages.dev](https://agentlanguages.dev) (stan na 21.09.2026) śledzi 42 projekty w trzech nurtach: składniowym, weryfikacyjnym i orkiestracyjnym. Sowa należy do nurtu weryfikacyjnego. Pełne tabele: [comparison.md](comparison.md).

- **Vera:** obowiązkowe kontrakty, Z3 z przejściem na sprawdzanie w runtime, wywołanie LLM jako typowany efekt.
- **Thermite:** klauzule `req` / `ens` / `fx`, poziom pewności każdego zobowiązania (Verus, Lean).
- **Vow:** „przysięgi” sprawdzane maszynowo, skill dla Claude Code.
- **Zero** (Vercel Labs): diagnostyka w JSON ze stałymi kodami i planami naprawy.
- **Boruna:** deterministyczne wykonanie z uprawnieniami i łańcuchy dowodowe.
- **MoonBit:** najdojrzalszy z nich.
- Pojedyncze elementy: Koka (efekty), Dafny, F\* i Lean (kontrakty), Unison (kod jako baza danych), Roc i Austral (capabilities), Elixir i Gleam (procesy).

Czym Sowa może się wyróżnić (to akcenty, a nie przełom):

- stopniowane gwarancje zamiast obowiązkowych kontraktów wszędzie,
- status recenzji jako część języka, powiązany z polityką wdrożeń,
- obserwowalny runtime do diagnozowania produkcji przez agenta,
- celowo znajoma, minimalistyczna składnia.

Uczciwie: realistyczna droga może też polegać na dodaniu efektów, kontraktów i śledzenia recenzji do istniejącego stosu (linter lub reguła w CI) zamiast budowania nowego języka.

## Dowody: czy iść drogą Rattle?

Propozycja z 26.12.2026, zrobiona 30.12.2026 jako [`proof`](#proof-trzeci-rodzaj-sprawdzenia-2026-12-30). [Rattle](https://github.com/anthropics/rattle) (Anthropic, 17.12.2026) to język podobny do Rusta, w którym kontrakty `requires` / `ensures` są dowodzone aż do bajtów x86. Pytanie brzmiało, czy dodać takie dowody do Sowy.

**Wniosek:** nie w tej postaci. Lepiej rozbudować dowody, które Sowa już ma: warunki wyniku dowodzone solverem, a bez dowodu sprawdzane w runtime.

| Wariant | Ocena |
|---|---|
| dowody pisane w osobnym języku, jak AnTT w Rattle | odrzucone: człowiek musiałby poznać drugi język; autorzy Rattle sami mają czytelność kontraktów wśród otwartych pytań |
| obowiązkowy dowód każdego warunku | odrzucone: 20 z 72 warunków w przykładach nadal nie ma dowodu, więc taki kod by się nie skompilował |
| dowód kompilatora aż do kodu maszynowego | odrzucone: Sowa jest dla zwykłych aplikacji, nie dla kerneli, a program i tak przechodzi przez rustc |
| **mocniejszy solver, a dowód wymagany tylko tam, gdzie ktoś o niego poprosi** | **zrobione**: bez nowej składni w kontraktach, a wymóg dotyczy jednej linii `proof`, a nie całego modułu |

Ile warunków wyniku w przykładach ma dowód według `sowa review`:

| Projekt | Stary solver | Nowy solver |
|---|---|---|
| fakturownia_web | 10 z 13 | 11 z 13 |
| invoices | 8 z 11 | 9 z 11 |
| shop | 2 z 4 | 4 z 4 |
| bcsv | 5 z 8 | 7 z 8 |
| weather | 4 z 16 | 11 z 16 |
| bmd | 4 z 14 | 6 z 14 |
| ttfx_decrypt | 1 z 2 | 1 z 2 |
| ttfx_decrypt_fast | 1 z 3 | 2 z 3 |
| todobackend | 1 z 1 | 1 z 1 |
| **razem** | **36 z 72** | **52 z 72** |

Co z tego wynika:

- **Dowód znajduje to, co testy pomijają.** `property line_net(line, 0) == line.unit_net * line.quantity` w [invoices](../examples/invoices/src/invoice.sowa) przechodzi 100 losowych przypadków, a jest fałszywa: dla ceny 0,005 i ilości 1 wynik to 0,01, bo `line_net` zaokrągla do grosza.
- **Dowód nie naprawia słabego kontraktu.** `line_net` z ciałem `return 0` spełnia `Money(α >= 0)`. Wykrywają to dopiero przykłady i testy, więc dowody ich nie zastąpią.

Co z propozycji jest zrobione:

1. **Mnożenie i `round`: tak.** Iloczyn liczb nieujemnych jest nieujemny, a `round` tego nie zmienia. `line_net` ma teraz dowód.
2. **Kwoty poniżej grosza: tylko dla `proof`.** Gdy nie ma dowodu, `sowa check` szuka kontrprzykładu także wśród ułamków grosza. `property` nadal losuje pełne grosze.
3. **Zmienne `var` i pętle: częściowo.** Dowód zna wartość `var` poza pętlą, a w pętli wie tylko, jakiego rodzaju jest wartość. To nadal główny powód słabego wyniku `bmd`.
4. **Wymóg dowodu: tak**, jako `proof`.

Jeśli solver kiedyś nie wystarczy, agent mógłby pisać lematy w `impl/`, a człowiek dalej czytałby tylko `src/`.

## Warunki wyniku na losowych danych (2026-12-30)

[Założenia](design.md#warunek-wyniku) od początku mówiły, że warunek wyniku sprawdzają też testy na wylosowanych danych, a kompilator robił to tylko w runtime, gdy funkcję coś wywołało. Teraz robi to `sowa test`. Człowiek nie pisze nic nowego: `-> Money(α <= total)` jest od razu testem na 10 zestawach parametrów.

Pierwsze uruchomienie na przykładach znalazło dwa miejsca, w których typ parametru dopuszczał za dużo:

- `invoices`: `format_number(year: Int, …) -> InvoiceNumber` dla roku 99999 zwracało `FV/99999/0001`, a numer ma mieć rok z czterech cyfr. Do tej funkcji prowadzi adres strony, więc `/invoices/99999/1` kończyło się błędem programu zamiast odpowiedzią 404. Rok jest teraz `Int(α >= 2000 && α <= 9999)`.
- `bmd`: `skip_gap(cells, start: Int) -> Int(α >= start)` dla ujemnego `start` kończyło się błędem programu, bo `cell` nie przyjmuje ujemnego indeksu. Kod nigdy tak nie woła, ale sygnatura na to pozwalała.

Ten sam błąd był w przykładzie z założeń: `apply_discount(total: Money, …) -> Money(α <= total)` jest fałszywe dla kwot ujemnych.

| Pytanie | Wybór | Odrzucone |
|---|---|---|
| które funkcje | ze `src/`, bo ich warunki czyta i zatwierdza człowiek | także prywatne z `impl/`: w próbie wszystkie 7 niepowodzeń to warunki, których pilnuje kod wołający (np. `position` w `weather`), a dopisanie ich do typu dałoby sprawdzenie w każdym obrocie pętli |
| warunki udowodnione | też losowane: reguła jest prosta, a test kontroluje solver | tylko nieudowodnione: żeby wiedzieć, co było sprawdzone, trzeba by znać możliwości solvera |
| błąd programu w środku funkcji | niezdany test, tak jak w `property` | pomijanie: `total / parts` dla `parts = 0` przeszłoby bez słowa |
| funkcje z `Db` i innymi uprawnieniami | bez losowych danych | pusta baza dla każdego przypadku: `last_invoice_seq` zawsze zwracałoby 0, a `pay_from_bank` prawie zawsze błąd, więc test niewiele by mówił |
| warunek, którego losowe dane nie sprawdziły | nazwa funkcji w podsumowaniu (`niesprawdzone: html_tag_end`) | błąd: nie ma czego poprawić w kodzie; milczenie: człowiek myślałby, że warunek jest sprawdzony |
| przypadek bez końca, np. `fib(847)` | po 5 s koniec testów i dane tego przypadku | brak limitu: `sowa test` wisiałoby bez słowa, choć nikt nie napisał testu z takimi danymi; pominięcie funkcji: wynik zależałby od szybkości komputera |

Generator kwot okazał się za słaby. Liczba ujemna trafiała się w 0,7% losowań, więc błąd widoczny tylko dla kwot ujemnych 100 przypadków znajdowało w 24 próbach na 60. Teraz wśród typowych kwot są dwie ujemne, a kwota z warunkiem częściej trafia na granicę. Ten sam pomiar daje 60 na 60.

### Ile zestawów parametrów

Najpierw było 100, tak jak w `property`. Teraz jest 10, bo te wywołania są automatyczne i nikt o nie nie prosił, a funkcja może być wolna: przy warunku na funkcji z pętlą na milion obrotów `sowa test` trwa 29 ms zamiast 254 ms. Dla szybkich funkcji różnicy prawie nie ma (13 przykładów razem: 90 i 96 ms). Liczbę zmienia `--cases N` albo `[test] cases = N`.

| Pytanie | Wybór | Odrzucone |
|---|---|---|
| co z `property` i `proof` | zawsze co najmniej 100, a większe `cases` podnosi też ich liczbę | ta sama liczba dla wszystkich: `cases = 20`, dopisane po to, żeby wzmocnić warunki wyniku, po cichu osłabiłoby `property` ze 100 do 20; bez wpływu na `property`: `--cases 1000` nie szukałoby w niej dokładniej; dwa klucze: więcej do nauczenia |
| gdzie na stałe | `[test]` w `sowa.toml` | `[limits]`: to limity długości opisów; zmienna środowiskowa: ustawienie, którego nie widać w projekcie |
| mniejsza liczba w `sowa.toml` | w `sowa review` jako „usunięty test” | „zwykłe”: agent mógłby ukryć niezdany warunek na dole raportu |
| jakie dane | trzy pierwsze zestawy skrajne, reszta losowa | same losowe: przy 10 zestawach błąd widoczny tylko dla zera wychodził w 77 funkcjach na 200 |

Próba: po 200 funkcji z każdym rodzajem błędu. W tabeli jest liczba funkcji, w których `sowa test` go znalazło.

| Błąd widoczny tylko, gdy | 10 losowych | 10, w tym 3 skrajne | 100, w tym 3 skrajne |
|---|---|---|---|
| `n == 0` | 77 | 200 | 200 |
| `a == b` | 102 | 200 | 200 |
| kwota jest ujemna | 115 | 200 | 200 |
| lista jest pusta | 187 | 200 | 200 |
| `n` jest od 4000 do 6000 | 151 | 137 | 200 |
| `n == 100` | 73 | 57 | 195 |
| `pct == 37` | 16 | 11 | 102 |

Skrajne zestawy wystarczają na błędy na brzegach. Błąd przy jednej wartości ze środka zakresu 10 zestawów zwykle pominie. Testy mutacyjne przykładów wykrywają przy 10 tyle samo co przy 100.

`sowa review` nadal pisze o takich warunkach „sprawdzane w runtime”, bo nie uruchamia testów.

## `proof`: trzeci rodzaj sprawdzenia (2026-12-30)

`example` sprawdza jeden przypadek, `property` 100 losowych. Brakowało trzeciego poziomu: wszystkie. Pomysł jest z [Rattle](#dowody-czy-iść-drogą-rattle), ale bez pisania dowodów. W `proof` stoi samo twierdzenie, a dowodu szuka `sowa check` ([założenia](design.md#dowody-proof)).

| Pytanie | Wybór | Odrzucone |
|---|---|---|
| co się oznacza | jedną linię przy funkcji | cały moduł albo plik w `sowa.toml`: w jednym pliku stoją zwykle twierdzenia, które da się udowodnić, obok takich, których się nie da (np. `invoice.sowa` w `invoices`), a przy samej funkcji nie byłoby widać, co ma dowód |
| kto pisze dowód | nikt, szuka go kompilator | dowody i lematy w osobnym języku: druga rzecz do nauczenia; niezmienniki pętli: nowa składnia, którą trzeba by poznać, żeby czytać kod |
| brak dowodu | błąd `sowa check` | ostrzeżenie albo ciche przejście na losowe dane: `proof` znaczyłby wtedy to samo co `property`, a człowiek czytałby go jak gwarancję |
| co widać przy błędzie | dane, dla których twierdzenie jest fałszywe, a gdy ich nie ma, powód | samo „nie umiem udowodnić”: agent nie wie, czy poprawić kod, czy twierdzenie |
| co obejmuje dowód | także to, że po drodze nic nie przerwie programu | samo twierdzenie: `total / parts >= 0` miałoby dowód, choć dla `parts = 0` program się przerywa |
| liczby poza zakresem | poza dowodem | górna granica przy każdej liczbie: sygnatury zapełniłyby się warunkami, których nikt nie potrzebuje |
| limit szukania | w krokach | w sekundach: ten sam kod raz by się kompilował, a raz nie, zależnie od komputera |
| solver | własny, ok. 3500 linii razem z przechodzeniem przez kod | Z3: osobny program do zainstalowania, a wynik zależałby od jego wersji |
| `sowa test` | liczy `proof` na losowych danych, tak jak `property` | pominięcie: pomyłki w solverze nic by nie wykryło |
| udowodniony warunek wyniku | runtime dalej go sprawdza | usunięcie sprawdzenia: pomyłka w solverze trafiłaby na produkcję |

**Do czego się nadaje.** W przykładach było 11 linii `property`. Dowód mają 3 i te są teraz `proof`: rabat 0% i 100% oraz kwota netto wysyłana do KSeF. Z pozostałych jedna jest fałszywa (`line_net` z sekcji o Rattle), a reszta dotyczy HTML, adresów i sum liczonych w pętli. `property` więc zostaje.

**Skąd wiadomo, że dowody są prawdziwe.** Fałszywy dowód byłby gorszy niż jego brak, bo człowiek przestaje wtedy patrzeć. Dlatego test układa losowe programy i twierdzenia, a wszystko, co kompilator udowodnił, liczy na losowych danych. W ostatniej próbie było 4800 programów i 100 837 dowodów, żaden fałszywy. Osobno psuliśmy po jednej z 16 reguł, np. zaokrąglanie w złą stronę. Każdą taką zmianę wykrywa zestaw fałszywych twierdzeń z `compiler/tests/proof/zle`.

Losowe programy sprawdzają tylko to, co generator umie ułożyć, więc fałszywych dowodów szukaliśmy też ręcznie i agentami. Wyszły cztery rodzaje pomyłek:

- **Kod, który przerywa program.** Dowód miały `trim(n) == trim(n)` z liczbą `n` i `len() == len()`, bo obie strony są takie same. Teraz linia `proof` przechodzi to samo sprawdzenie typów co ciało funkcji, a dowód wymaga właściwej liczby argumentów.
- **Dane, których nie ma.** O wartości typu `Int(α > 0 && α < 0)` dało się udowodnić wszystko. Teraz `proof`, którego nie sprawdza żadna wartość, jest błędem.
- **Warunek typu ze zmienną.** `xs is List<Int(α < n)>` dla dwóch różnych `n` był dla dowodu tym samym warunkiem.
- **Różne typy tej samej wartości.** Lista `[-1]` pasuje do `List<Money(α > 0)> | List<Int>` tylko jako druga, a dowód brał warunki pierwszej.

Każdy z tych przypadków jest teraz w stałym zestawie twierdzeń, a dwa ostatnie układa też generator.

**Na później:**

- Pętle. Dowód wie o wyniku pętli tylko to, co mówi typ. Najwięcej dałyby fakty, które zachodzą po każdym obrocie, znalezione bez pomocy człowieka.
- `Float` i treść tekstów. Dla `Float` trzeba by uwzględnić błędy zaokrągleń, a dla tekstów osobny solver.
- Elementy listy po zmianie typu. Gdy funkcja z wynikiem `List<Int>` zwraca `xs.filter(x => x > 0)`, dowód wie, że wynik nie jest dłuższy niż `xs`, ale nie pamięta, że jego elementy są dodatnie. Wystarczy wpisać to w typ wyniku: `List<Int(α > 0)>`.

## Aplikacja webowa

Próba: czy w Sowie da się napisać prostą aplikację webową. Szkic leży w przykładzie [invoices](../examples/invoices/): `src/web.sowa`, `impl/web.impl.sowa` i `main` z `web: Server`. Aplikacja ma formularz nowej faktury, stronę faktury i przycisk wysyłki e-mailem. Druga, pełniejsza próba to [fakturownia_web](../examples/fakturownia_web/): wystawienie, zapis w bazie i wysyłka do ksef.pl, napisane tak, jakby pisał je agent, z [wynikiem `sowa review`](../examples/fakturownia_web/PR.md) dla człowieka.

Wniosek: da się, a uprawnienia pasują do weba lepiej niż do reszty przykładu. Brakuje jednak kilku konstrukcji, bez których aplikacji nie da się napisać, i części biblioteki standardowej.

Co pasuje:

- **Zapytanie i odpowiedź to zwykłe wartości.** `handle(req, db, clock, mail) -> Response` to zwykła funkcja, a routing (`route(method, path) -> Route`) jest czysty i ma przykłady w `src/`. Serwer tylko zamienia HTTP na `Request` i `Response` na HTTP.
- **Uprawnienia per adres.** Komplet ma tylko `handle`. Strona faktury (`get_invoice`) dostaje samo `DbRead`, a zapis formularza (`post_invoice`) nie dostaje połączenia z pocztą. Recenzent widzi w `src/`, że wyświetlenie faktury niczego nie zapisze ani nie wyśle. W typowym frameworku każdy handler ma dostęp do wszystkiego.
- **Bez nowych reguł w `main`.** `web.serve(req => handle(req, db, clock, mail))` korzysta z reguły o lambdach: `serve` może zrobić tylko to, co przekazana funkcja.
- **Błędy na odpowiedzi przez `match`.** Nowy wariant w `IssueError` nie skompiluje się, dopóki nie dostanie komunikatu w `error_message`. Założenie „komunikaty powstają w interfejsie” ma teraz konkretne miejsce.
- **Równoległe zapytania bez wyścigów w pamięci.** Wartości są niezmienne i nie ma zmiennych globalnych, więc jedyny wspólny stan to baza. Numerację chroni transakcja.
- **`async` z sygnatury (propozycja).** W backendzie TS funkcja z uprawnieniem kompiluje się do `async`, a czysta do zwykłej. Nikt nie pisze `await`, a „kolorowanie funkcji” wynika z tego, co już stoi w sygnaturze.
- **`property` jako test bezpieczeństwa.** `not contains(to_string(form_page(form, messages)), "<script")` sprawdza escapowanie na dowolnych danych z formularza.

Czego brakuje:

| Luka | W szkicu | Uwagi |
|---|---|---|
| ~~warianty z danymi~~ | `ShowInvoice(number: InvoiceNumber)`, `Ok(body: Html)` | **w specyfikacji** ([Warianty](design.md#warianty)); razem z błędami z danymi, np. `InvalidLine(position: 2, field: LineQuantity)` |
| `match` na kilku wartościach i na liście | `match method, segments(path)` z `["invoices", year, seq]` | alternatywa to łańcuch `if`, czytelny gorzej |
| `_` w `match` | `_ => return UnknownPath` | kłóci się z regułą, że nowy wariant psuje niepełny `match`; propozycja: `_` tylko dla typów bez skończonej listy wariantów (`String`, `List`, `Int`), nigdy dla unii |
| ~~blok po `=>`~~ | dwie linie w gałęzi `route` | **w specyfikacji** ([Warianty](design.md#warianty)) |
| odczyt formularza i JSON | `req.body as InvoiceForm or ...` | `as` z tekstu na rekord, dekoder generuje kompilator z typu (bez makr, jak `derive` w Ruście); `as` mówi tylko „nie pasuje”, a formularz potrzebuje błędu przy polu, dlatego `InvoiceForm` trzyma tekst, a sprawdza go `read_buyer`; lista pozycji w formularzu HTML to nazwy `lines[0].name` albo JSON |
| ~~lista i słownik na najwyższym poziomie JSON-a~~ | `body as List<Task>`, `body as Map<String, List<String>>` | **w specyfikacji** ([Dane z zewnątrz](design.md#dane-z-zewnątrz-json-i-formularz)); wiele API zwraca gołe `[...]`, a błędy pól jako obiekt z dowolnymi kluczami. Odrzucone: `{}` jako pusta lista (tak czyta się pole listy z formularza), bo odpowiedź z błędem wyglądałaby jak brak danych |
| HTML | `html"..."` z `{...}` | wstawiony tekst escapowany według miejsca (treść, atrybut, adres), jak w `html/template` w Go; zwykłe napisy nie mają interpolacji, a literały wieloliniowe nie mają reguł wcięć |
| ~~uprawnienie `Server`~~ | `web = { type = "Server", listen = "0.0.0.0:8080" }` | **w specyfikacji** ([Serwer](design.md#serwer)); przy Deno to kolejny adres w `--allow-net` |
| ~~testy funkcji z uprawnieniami~~ | `post_invoice` bez `example` | **w specyfikacji** ([`[resources.test]`](design.md#zasoby-w-testach-resourcestest)); w fakturownia_web cały przepływ przez `handle` jest testem w instrukcji |
| zapytania do bazy | `find_invoice` bez ciała | `get` i `all` są **w specyfikacji** ([Baza](design.md#baza)): typowane i zawsze parametryzowane (bez SQL injection), wiersz zamieniany na rekord z warunkami. Zostają filtr, sortowanie i liczenie po stronie bazy |
| sesje, logowanie, CSRF | nie ma | dziś każdy może wystawić fakturę; [ciasteczka, ochrona przed obcą stroną](design.md#nagłówki-i-ciasteczka), [losowe klucze](design.md#losowanie) i [skróty haseł](design.md#hasła) są **w specyfikacji** |
| `as` na unii | `parse_int(year) as Int(α >= 2000)` | `as` zawęża `Int \| NotANumber` do `Int` z warunkiem |

Przy okazji wyszedł słaby typ. Naturalna `property route(Get, invoice_path(number)) == ShowInvoice(number: number)` nie przejdzie, bo `InvoiceNumber` wymaga tylko prefiksu „FV/”: generator poda np. `"FV/x"`, a `route` zwróci `UnknownPath`. Typ powinien opisywać cały format, np. `matches(α, "FV/[0-9]{4}/[0-9]{4,}")`. W invoices tego nie poprawiono, bo to zmiana w numeracji, której kod czyta człowiek. W fakturownia_web typ opisuje już cały format i `property` przechodzi. To dobry argument za `property`: jedna linia pokazała lukę w specyfikacji, której nie wychwycił żaden przykład.

Poza próbą zostały: strumieniowanie, WebSockety i przesyłanie plików.

Warianty z danymi, blok po `=>` i `[resources.test]` są już w specyfikacji. Następny krok: `match` na listach i `_`, a potem biblioteka standardowa (`html"..."`, odczyt formularza i JSON, API bazy, `Server`, `Http`).

## Kod użytkowników

Pomysł na później: klient aplikacji pisze w Sowie własną regułę, np. rabat, a serwer ją kompiluje i uruchamia albo kompiluje do WASM. Pytanie: czy łatwo dodać to jako opcję kompilatora?

Wniosek: dostęp do bazy, sieci i plików Sowa blokuje prawie za darmo, bo uprawnień nie da się utworzyć w kodzie. Pętli bez końca i zużycia pamięci typy nie powstrzymają, ale robią to [limity programu](design.md#limity-programu-program-w-sowatoml) (od 2027-01-01). Błędu w samym kompilatorze nie powstrzyma ani jedno, ani drugie. To wymaga backendu WASM.

**Co już jest:** limity czasu i pamięci całego programu, `[program]` w `sowa.toml` i zmienne `SOWA_MAX_*` ([opis](design.md#limity-programu-program-w-sowatoml)). Działają w zwykłym programie, bez WASM, i zatrzymują pętlę bez końca oraz program połykający pamięć. Nie chronią przed błędem w kompilatorze ani przed biblioteką w Ruście, więc reszta tej sekcji jest nadal aktualna.

Odrzucone sposoby pilnowania limitów:

- **sprawdzanie czasu w pętlach i funkcjach programu** – spowalnia każdy program, także bez limitów, a zapytanie do bazy albo sieci i tak by go nie sprawdziło,
- **liczenie pamięci w alokatorze** – alokator jest na gorącej ścieżce, a nie widzi pamięci, której sam nie przydzielił, np. stosu i bibliotek,
- **zwykłe deklaracje funkcji strażnika na macOS** – każdy symbol przywiązany przy ładowaniu wydłużał start każdego programu o kilka mikrosekund (razem ok. 25 µs z 1,2 ms), więc strażnik szuka ich przez `dlsym` dopiero przy limicie,
- **`setrlimit`** – na macOS nie ogranicza zajętej pamięci, limit adresów koliduje z dużym stosem programu, a limit czasu liczy tylko czas procesora; program kończy się też bez czytelnego komunikatu.

### Tryb `--sandbox`

```
sowa build --sandbox --api host/src --target wasm user/impl
```

Gospodarz daje `src/`, a użytkownik pisze `impl/`. Podział na specyfikację i kod jest więc gotowym interfejsem wtyczek:

```
fn discount_rule(order: Order) -> Percent
  desc Rabat dla zamówienia, reguła klienta.

  example discount_rule(Order(items: [], total: 0)) == 0
```

Kompilator w tym trybie:

- sprawdza, że `impl/` ma dokładnie te sygnatury co `src/` gospodarza, jak przy zwykłym projekcie,
- nie przyjmuje `main` ani `[resources]`, więc uprawnienia przychodzą tylko od gospodarza, przez parametry, np. `log: Log`,
- nie przyjmuje `extern fn`, bo kod spoza Sowy to jedyna droga obok uprawnień,
- sprawdza warunki wyniku w runtime tam, gdzie ich nie udowodni: użytkownik nie zwróci rabatu 150%, bo wynik to `Percent`,
- uruchamia przykłady gospodarza jako testy kodu użytkownika.

Warunek po stronie języka: biblioteka standardowa nie ma żadnej globalnej funkcji z efektem. Czas daje tylko `clock: Clock`, losowość tylko `random: Random`.

Po stronie kompilatora to kilka dni pracy, gdy działa już sprawdzanie uprawnień.

### Czego typy nie dadzą

| Zagrożenie | Co pomaga | Uwagi |
|---|---|---|
| pętla bez końca, głęboka rekursja | limit pracy (fuel) i czasu | pętla bez końca też jest czysta; w wasmtime to konfiguracja (fuel, epoch interruption) |
| zużycie pamięci | limit pamięci instancji WASM | w backendzie TS tylko przez osobny proces albo worker |
| kompilator jako cel ataku | limit pracy solvera w jednostkach (już w planie), limity dla parsera i sprawdzania typów | głębokie zagnieżdżenia i duże generyki mogą zablokować kompilację |
| błąd w sprawdzaniu uprawnień | WASM bez importów albo tylko z importami od gospodarza | kod fizycznie nie wykona wejścia-wyjścia, nawet przy błędzie kompilatora |
| wyciek danych w wyniku | gospodarz przekazuje tylko dane, które użytkownik może zobaczyć | czysta funkcja nadal może zwrócić to, co dostała |
| nadużycie uprawnień od gospodarza | limity po stronie gospodarza, np. liczba wpisów w `log` | typ mówi, co kod może, a nie ile razy |

Właściwą granicą jest WASM bez importów. Typy są drugą warstwą: użytkownik dostaje czytelny błąd od razu, np. „ta funkcja nie ma `Http`”, zamiast awarii przy uruchomieniu.

### Backend

| Wariant | Ocena |
|---|---|
| backend TS w tym samym procesie co gospodarz | odrzucone: obcy kod w V8 w jednym procesie to nie piaskownica |
| backend TS w osobnym workerze Deno bez uprawnień, z timeoutem | wystarczy na reguły pisane przez własnych klientów; za słabe przy wrogim kodzie od wielu klientów naraz |
| **WASM bez importów, z limitem fuel i pamięci** | **kierunek**: granica niezależna od kompilatora; działa na serwerze i w przeglądarce |

Backend TS ma powstać pierwszy, więc przez jakiś czas tryb `--sandbox` da tylko sprawdzenie w kompilatorze i worker. Pełna gwarancja przyjdzie z backendem WASM.

Dodatkowa zaleta: kod bez `Clock` i `Random` jest deterministyczny. Wynik można cache'ować, a zgłoszony błąd odtworzyć na tych samych danych.

## Szkice na później

```
query callers(charge)
  where takes Http
  and not tested
```
Zapytania o strukturę programu. To samo zapytanie może działać jako reguła w CI.

```
@origin(agent: "claude", reviewed: false)
fn migrate_users(db: Db)
```
Przykładowa polityka: funkcja z `Db` nie trafi na produkcję bez `reviewed: true`.

```
process InvoiceWorker supervised(restart: 3/min)
  state: Queue<InvoiceId> observable
```
Izolowane procesy z supervisorem. Stan `observable` jest odpytywalny na żywo. W serwerze zamiast takiego procesu jest [`background`](rationale-2027.md#praca-w-tle-obok-serwera-2027-01-02).

### Operator `|>` (2027-01-02)

Do przemyślenia na kiedyś. Operator z Elixira podaje wartość z lewej jako pierwszy argument funkcji z prawej. Kilka wywołań czyta się wtedy od góry do dołu, a nie od środka. Dziś w [kompilatorze w Sowie](../compiler-sowa/impl/tidy/tidy.impl.sowa) jest:

```
return tidy.work.closed(shorten(rotate(tidy.choose.choose(early(parity_all(used))))))
```

Z operatorem byłoby:

```
return used
  |> parity_all()
  |> early()
  |> tidy.choose.choose()
  |> rotate()
  |> shorten()
  |> tidy.work.closed()
```

Od metod różni się tym, że dalej widać, z którego pliku jest funkcja.

Dlaczego nie teraz:

- **Rzadko by się przydał.** Trzy lub więcej wywołań jedno w drugim mają 4 z 956 linii w przykładzie z fakturami i 152 z 21 828 w kompilatorze w Sowie.
- **To drugi zapis tego samego.** `total(x)` i `x |> total()` znaczyłyby to samo, a Sowa chce [jednego sposobu na jedną rzecz](design.md).
- **Jest prostszy sposób:** zmienna na każdy krok. Jej nazwa mówi, co już policzono.

Pytania, gdyby wrócić do tematu:

- Czy `x |> f()` z jednym krokiem to błąd, żeby prosty przypadek miał jeden zapis?
- Co robi `try` w środku, gdy krok może zwrócić błąd?
- Jak wejść w metodę listy, np. `filter`, skoro nie jest funkcją?
- Czy `|>` nie myli się z `|` w typach (`Order | NotFound`)?

Wrócić, gdy takich linii będzie dużo w zwykłej aplikacji, a nie tylko w kompilatorze.

## Pytania o luki w specyfikacji (2026-12-29)

Opis: [approval.md](approval.md#sowa-ask-pytania-o-luki). Lista mutacji, które przeżyły (`mark_paid: != → ==`), mówi coś tylko temu, kto czyta kod w `impl/`. `sowa ask` zamienia ją na pytanie o dane i wynik. Odrzucone:

- **Dopisywanie przykładów do `src/` przez polecenie:** obecny wynik może być błędem, a wtedy specyfikacja by go utrwaliła. Przykład wchodzi dopiero po odpowiedzi człowieka.
- **Pytania w `sowa review`:** review ma pokazywać tylko zmiany i mieścić się na ekranie. Pytania dotyczą też kodu, którego PR nie zmienia, i trwają dłużej.
- **Pytania układane przez model językowy:** wynik byłby za każdym razem inny, a model mógłby pytać o coś, co test już sprawdza. Tu każde pytanie ma dowód: zmianę w kodzie, której testy nie widzą.
- **Wszystkie pytania naraz:** w `examples/bmd` jest ich ponad 40. Nikt nie odpowie na tyle z uwagą, więc widać 5, najpierw o różne funkcje i o inny rodzaj wyniku.
- **Pytania o wynik samego mutanta („czy ma być 6?”):** człowiek ma ocenić program, a nie jego zepsutą wersję. Wynik mutanta stoi obok jako wyjaśnienie, skąd pytanie.

Do rozstrzygnięcia: scenariusze z kilku wywołań (np. druga faktura w roku), wyniki typu `Html` i czy CI ma wklejać pytania do PR razem z `sowa review`.

## Zmienione wyniki w `sowa review` (2026-12-30)

Opis: [approval.md](approval.md#zmienione-wyniki). Punkt wyjścia: większości funkcji w `src/` człowiek nie będzie czytał, bo to technika, a nie decyzje. Ktoś musiałby jednak rozstrzygnąć, co jest decyzją, a agent mógłby ważną regułę ukryć. Porównanie wyników działa bez względu na to, gdzie leży kod. Odrzucone:

- **Agent oznacza ważne funkcje:** ten, kogo sprawdzamy, wybierałby, co sprawdzamy.
- **Przenoszenie techniki do `impl/` bez porównania wyników:** `src/` byłoby krótsze, ale zmiana reguły przeniesionej do `impl/` nie zostawiłaby śladu w raporcie.
- **Pokazywanie zmienionego kodu z `impl/`:** wraca czytanie kodu, a refaktoryzacja wygląda tak samo jak zmiana reguły.
- **Te same dane co w `sowa ask`, czyli z jednej wersji kodu:** próba na `bmd` tego nie wykryła. Po dopisaniu `"data"` do dozwolonych schematów w `is_safe_url` raport pisał „bez różnic”. Teraz dane powstają z liczb i tekstów obu wersji, najczęściej z tych, które są tylko w jednej, a tekst z kodu jest też wstawiany w teksty z przykładów (`data://x.pl`).

Ograniczenia: rzadki przypadek bez śladu w kodzie, nowa funkcja, zapisy do bazy i wysłane dane.

Do rozstrzygnięcia: czy skoro zmiana wyniku i tak jest widoczna, można odchudzić `src/` do funkcji, które człowiek chce czytać; czy porównywać także scenariusze z `tests/`, żeby objąć zapisy do bazy.

## Użycie zasobów w `sowa review` (2026-12-30)

Opis: [approval.md](approval.md#użycie-zasobów). Uprawnienie mówi, z jakim serwerem wolno się łączyć, ale nie, co tam wolno wysłać. Odrzucone:

- **Zapisywanie użycia w czasie testów:** pokazałoby tylko to, co uruchomił test, a ukryte wywołanie pod rzadkim warunkiem by przeszło. Z kodu widać wszystkie wywołania.
- **Tylko wywołania metod (`ksef.post`):** ścieżkę i dane może liczyć inna funkcja, więc samo wywołanie się nie zmienia. Stąd lista funkcji, od których zależą dane.
- **Pokazywanie całego kodu funkcji z uprawnieniami:** to znowu czytanie kodu.
- **Terminal, zegar, losowość i okno:** nie wynoszą danych ani nic trwale nie zmieniają, a `terminal.write` zagłuszyłby resztę.

Do rozstrzygnięcia:

- ~~**Druga nazwa uprawnienia.**~~ Rozstrzygnięte: `kopia = ksef`, `[ksef]` i `match ksef` to błąd w obu kompilatorach ([Uprawnienie bez drugiej nazwy](#uprawnienie-bez-drugiej-nazwy-2026-12-30)).
- **Dozwolone ścieżki w `sowa.toml`**, np. `paths = ["/invoices"]` przy `Http` i podkatalog tylko do odczytu przy `Files`. Wtedy inną ścieżkę zatrzymałby runtime, a nie uwaga człowieka.

## Biblioteki (2026-12-27)

Opis: [libraries.md](libraries.md). Odrzucone:

- **`import` na początku pliku:** druga lista tego samego co w `sowa.toml`, a przy wywołaniu i tak trzeba sprawdzić, skąd jest funkcja. `slownie.amount(x)` mówi to od razu.
- **Import samych nazw (`amount(x)` bez przedrostka):** nazwy z biblioteki mogłyby kolidować z nazwami aplikacji, a nowa wersja biblioteki mogłaby ją zepsuć samym dodaniem funkcji.
- **Słowo `pub`:** w `src/` trzeba by czytać każdą funkcję, żeby poznać, co biblioteka udostępnia. Wystarczy jeden plik o nazwie biblioteki.
- **Skracanie nazwy w aplikacji (`s = { path = "../slownie" }`):** ta sama biblioteka miałaby w każdej aplikacji inną nazwę. Wyjątek (2026-12-29): gdy nazwę ma już katalog albo inna biblioteka, [nadaje się inną](libraries.md#gdy-nazwa-jest-zajęta) z jawnym `name`. Bez tego dwóch cudzych bibliotek o tej samej nazwie nie dałoby się użyć razem.
- **Pierwszeństwo przy tej samej nazwie (wygrywa katalog albo biblioteka):** dodanie katalogu `sales` po cichu zmieniłoby znaczenie istniejących `sales.total(x)`.
- **Stały znacznik biblioteki (`lib.sales.total(x)`, `@sales.total(x)`):** każde wywołanie byłoby dłuższe z powodu rzadkiego konfliktu.
- **Publiczny rejestr pakietów:** konta, podszywanie się pod nazwy i przejęte paczki to osobny problem. Wystarczają katalog i [git z hashem](#biblioteki-z-gita-2027-01-01).
- **Zasoby w `sowa.toml` biblioteki:** biblioteka sama dałaby sobie dostęp do sieci. Zasoby przyznaje tylko aplikacja.
- **Przykłady biblioteki uruchamiane w aplikacji:** wydłużałyby testy aplikacji, a sprawdzają kod, którego ona nie zmienia. Uruchamia je `sowa test` w bibliotece.
- **Pojedynczy wariant biblioteki we własnym typie (`type Problem = slownie.UnknownCurrency | BadId`):** gdy biblioteka doda wariant błędu, typ aplikacji po cichu by go nie objął. Cały typ (`slownie.CurrencyError`) obejmuje go, a `match` od razu pokazuje brak.
- **Nazwa biblioteki w JSON-ie i w `to_string` (`"slownie.Eur"`):** nazwa z `sowa.toml` trafiłaby do bazy i do API, a przeniesienie typu do biblioteki zepsułoby zapisane dane. Ceną jest zakaz dwóch wariantów o tej samej nazwie w jednym polu.
- **Warianty biblioteki bez przedrostka w `match` (`Eur =>`):** typ jest znany, więc dałoby się je odgadnąć, ale nazwa mogłaby znaczyć też wariant aplikacji. Czytający musiałby znać typ wyrażenia nad `match`.

## Katalogi w `src/` (2026-12-29)

Duży program potrzebuje podkatalogów. Reguła jest podobna do tej dla bibliotek: przedrostek z kropką, bez `import` ([design.md](design.md#katalogi-w-src), przykład [shop](../examples/shop/)). Kto umie przeczytać `slownie.amount(x)`, umie też `sales.orders.total(x)`. Odrzucone:

- **Jedna przestrzeń nazw mimo katalogów (tak było na początku):** dwa katalogi nie mogły mieć funkcji `find`, więc nazwy puchły do `find_product` i `find_stock_level`, a przy wywołaniu nie było widać, gdzie szukać definicji.
- **`import` na początku pliku:** żeby wiedzieć, skąd jest `total(x)`, trzeba wrócić na górę pliku, a w diffie tej góry często nie widać. Agent musiałby też pilnować listy importów.
- **Nazwy ze `src/` do przesłonięcia w katalogu:** `Quantity` w jednym pliku znaczyłoby co innego niż w drugim, a z samego kodu nie byłoby tego widać.

Koszty:

- Nazwa katalogu zajmuje nazwę zmiennej, tak jak nazwa biblioteki. Przy katalogu `orders` nie ma zmiennej `orders`.
- Przeniesienie funkcji do innego pliku w katalogu zmienia jej nazwę w całym programie, a `sowa review` pokazuje je jako usuniętą i nową funkcję.
- Każdy katalog widzi każdy inny. Nie da się zapisać, że `catalog` nie może używać `sales`.

### Katalogi w katalogach (2027-01-02)

Na początku był jeden poziom, z uwagą „do sprawdzenia na dużym programie”. W aplikacji webowej ten jeden poziom zajmują od razu działy (`billing/`, `crm/`), a raporty w dużym dziale też chcą własnego katalogu. Dlatego liczy się każdy katalog. Reguła jest ta sama, co dla jednego poziomu. Odrzucone:

- **Jeden poziom i biblioteki:** biblioteka ma własne `sowa.toml`, wersję i testy. To za dużo na trzy pliki z raportami, które i tak znają typy aplikacji.
- **Drugi poziom tylko dla porządku, bez wpływu na nazwę:** `billing.total` mogłoby leżeć w `billing/`, `billing/reports/` albo `billing/old/`, a czytający musiałby szukać.
- **Nazwa od bieżącego katalogu (w `billing/` samo `reports.sales.total`):** ta sama funkcja miałaby dwie nazwy, a `reports` w dwóch działach znaczyłoby co innego.
- **Wielkie litery (`Billing::Reports`, jak w Ruby):** wielka litera w Sowie znaczy typ albo wariant, a na dysku i tak stoi `billing/reports`.
- **Limit głębokości:** długa nazwa sama zniechęca, a limit trzeba by znać.

### Nazwa pliku w nazwie (2027-01-02)

Najpierw liczyły się same katalogi: `total` z `src/billing/reports/sales.sowa` to było `billing.reports.total(x)`. Z wywołania nie było widać pliku, a w aplikacji webowej katalog działu ma ich kilka (`invoice`, `invoice_store`, `invoice_controller`). W przykładzie z fakturami dotyczyło to 25 z 49 nazw spoza własnego działu. Drugi plik w katalogu nie mógł też mieć własnego `total`. Teraz nazwa to cała ścieżka: `billing.reports.sales.total(x)`.

Typ zwykle nazywa się jak plik, więc `billing.invoice.Invoice` powtarzałoby to samo słowo. Pisze się `billing.Invoice`, a plik i tak widać. Dłuższy zapis też działa, bo wynika wprost z reguły o ścieżce i błąd w tym miejscu niczego by nie uczył.

Jak robią to inni: w Go liczy się sam katalog i pliku nie widać. W Rails, Elixirze i Zigu główny typ nazywa się jak plik. W Ruście i w Gleam wychodzi powtórzenie (`invoice::Invoice`, `invoice.Invoice`), które ludzie omijają importami. Odrzucone:

- **Same katalogi (jak w Go):** krócej, a plik można podzielić bez zmian w reszcie programu. Ale plik dzieli się rzadko i robi to agent, a czytający szuka definicji przy każdym czytaniu.
- **Umowa z `_` (`billing.invoice_total`):** nazwa pliku w nazwie funkcji bez sprawdzenia przez kompilator. Kto jej nie dotrzyma, wprowadzi czytającego w błąd.
- **Nazwa pliku dopiero od dwóch poziomów katalogów:** `billing.total(x)` i `billing.reports.sales.total(x)` znaczyłyby co innego zależnie od głębokości, a dołożenie katalogu zmieniałoby regułę. Małe programy i tak nic nie tracą: pliki wprost w `src/` nie mają przedrostka.
- **`::` zamiast kropki (`billing::invoice::total(x)`):** w Ruście odróżnia ścieżkę od pola. W Sowie nazwy katalogu nie może mieć zmienna, więc kropka jest jednoznaczna, a drugi znak to jeszcze jedna rzecz do wiedzenia. Biblioteki też mają kropkę.
- **Zakaz dłuższej formy `billing.invoice.Invoice`:** błąd za nazwę, która jest jednoznaczna i zgodna z regułą.
- **Skracanie także funkcji (`sales.discount(x)` z `sales/discount.sowa`):** `sales.discount` byłoby naraz funkcją i plikiem, więc `sales.discount.percent(x)` wyglądałoby jak pole wyniku.
- **Nazwy z sąsiednich plików w katalogu bez przedrostka:** krócej, ale nowa funkcja w jednym pliku psułaby drugi, a w dużym dziale znów nie byłoby widać, gdzie szukać.

Koszty: wywołania są dłuższe (`billing.reports.sales.total(x)`), a skrót mają tylko typy ([niżej](#krótka-nazwa-typu-2027-01-02)). Podział pliku w katalogu zmienia nazwy w całym programie.

### Krótka nazwa typu (2027-01-02)

W aplikacji webowej ten sam typ stoi w wielu miejscach: `type Response = … | Redirect(to: soweb.LocalPath, …)`. Przedrostek za każdym razem mówi to samo. Linia `type LocalPath = soweb.LocalPath` była już w języku, ale działała tylko w sygnaturach: `LocalPath(…)` i `match` chciały pełnej nazwy, a typ z własnego katalogu nie mógł mieć krótkiej nazwy wcale. Teraz to druga nazwa tego samego typu ([design.md](design.md#krótka-nazwa-typu)). Nie ma nowej składni, a skąd jest typ, mówi jedno miejsce w `src/`, które człowiek i tak czyta.

Ta sama linia w publicznym pliku biblioteki mówi, co ona oddaje ze swoich katalogów. Rust robi tak przez `pub use`, Gleam przez `import m.{type T}`, Elixir przez `alias`, a C# przez `global using X = …`. Odrzucone:

- **Lista w `sowa.toml`:** czytający kod musiałby wiedzieć, że ma zajrzeć do innego pliku, a własnych katalogów w ogóle tam nie ma.
- **Główne typy, które biblioteka ogłasza bez przedrostka:** nowa wersja biblioteki mogłaby zająć nazwę z aplikacji i ją zepsuć, a w aplikacji nie byłoby widać, skąd jest `Response`.
- **Warianty razem z typem (`type Kind = soweb.Kind` daje też `Line`):** nowy wariant w bibliotece wprowadzałby nową nazwę do aplikacji, a `Line` nie dałoby się znaleźć w `src/`. Jedna linia to jedna nazwa.
- **Cały publiczny katalog biblioteki (`src/soweb/`):** z zewnątrz nazwy byłyby dłuższe (`soweb.forms.Form`), a układ plików stałby się częścią umowy z aplikacjami.
- **Krótkie nazwy funkcji:** przy `find(code)` nie byłoby widać, gdzie szukać. Typ rozpoznaje się po samej nazwie, a funkcję po tym, skąd jest.

Koszty: `Product` i `catalog.Product` to dwa zapisy jednego typu. Dlatego komunikaty zawsze podają pełną nazwę, a `sowa review` nie liczy zamiany jednej na drugą jako zmiany w teście.

## Typy nie mają metod (2027-01-02)

Pisze się `billing.invoice.total(invoice)`, a nie `invoice.total()`. Metody mają tylko listy (`map`, `filter`, `reverse`) i uprawnienia (`db.query(...)`). Podobnie jest w Elixirze: `Invoice.total(invoice)`. Powody:

- **Widać, gdzie jest kod.** Nazwa funkcji to ścieżka do pliku ([wyżej](#nazwa-pliku-w-nazwie-2027-01-02)). Przy `invoice.total()` trzeba najpierw ustalić typ zmiennej.
- **Jest jeden zapis.** Z metodami działałoby i `total(invoice)`, i `invoice.total()`.
- **Nie ma pytania, czyja to metoda.** Faktura w PDF to `invoice.to_pdf()` czy `pdf.from(invoice)`? W Rails takie rzeczy trafiają do modelu, aż ma tysiące linii.
- **Nic nie jest ukryte.** W Rails `invoice.client` może po cichu zapytać bazę. W Sowie to zwykłe pole, a zapytanie widać po `db` w nawiasie.

Koszty: zapis jest dłuższy, a kilka wywołań naraz czyta się od środka: `c(b(a(x)))`. Na to drugie jest [szkic `|>`](#operator--2027-01-02).

W przykładzie z fakturami metody niewiele by skróciły. Z 58 wywołań z nazwą pliku tylko 5 bierze typ z tego samego pliku, np. `accounts.company.nip_text(nip)`. Reszta bierze kwotę, datę, tekst, zapytanie HTTP albo typ z innego pliku.

Odrzucone:

- **Metody w bloku typu (jak w Ruby i Swifcie):** tracą wszystko z listy wyżej, a zyskują krótszy zapis.
- **`x.f()` jako drugi zapis `f(x)` (jak w D i Nimie):** ta sama funkcja miałaby dwa zapisy, a z krótszego nie byłoby widać pliku.

## Testy w `tests/` i test całego programu (2026-12-30)

Przy kilku testach na funkcję `src/` jest czytelny, przy czterdziestu już nie: człowiek ma zatwierdzać specyfikację, a przewija przypadki brzegowe. Testy z `impl/` nie wystarczą, bo agent może je dowolnie zmieniać. Stąd trzecie miejsce: człowiek go nie czyta, ale testu nie da się po cichu osłabić ([design.md](design.md#testy-w-tests)). Odrzucone:

- **Wszystkie testy w `.md`:** dobre dla przykładu, który udowadnia decyzję. Czterdzieści przypadków brzegowych zasypałoby dokumentację tak samo jak `src/`.
- **Plik testów obok specyfikacji (`src/sales/orders_test.sowa`, jak w Go):** `src/` przestaje być tym, co człowiek czyta w całości, a CODEOWNERS wymagałby zgody na każdy nowy test.
- **Zgoda na każdą zmianę w `tests/`:** agent po zatwierdzeniu nie mógłby dopisać testu do naprawionego błędu. Projekt, który tego chce, dopisuje `tests/` do CODEOWNERS.
- **Wejście i wyjście programu w plikach `.in` i `.out`:** żeby zrozumieć jeden test, trzeba otworzyć trzy pliki.
- **Wejście tylko w `[resources.test]`:** jedno na cały projekt, więc nie da się sprawdzić dobrej i złej odpowiedzi.
- **`terminal.type("Marta")`, a potem `terminal.printed()`:** ukryty stan terminala, a z testu nie widać, kiedy program się zaczął i skończył. `run_main` dostaje wejście i oddaje wynik jak każda funkcja.
- **Własna funkcja `run_main` w programie:** zasłaniałaby wbudowaną, więc kod z `impl/` mógłby podmienić wynik testów. To błąd kompilacji.
- **`test` w `src/`:** scenariusz opisuje kilka funkcji naraz, więc specyfikacja znowu by puchła. To, co człowiek ma przeczytać, może stać w bloku `sowa` w `.md`, obok opisu.

Do rozstrzygnięcia: przestawienie zegara w środku testu („po 30 dniach faktura jest przeterminowana”), pliki wejściowe z katalogu testów, wspólne dane dla kilku testów (dziś każdy test w [scenarios.test.sowa](../examples/invoices/tests/scenarios.test.sowa) powtarza ten sam formularz) i uruchamianie programu z `Server` razem z prawdziwym żądaniem HTTP.

## Funkcje tylko do testów w `tests/` (2027-01-01)

Atrapa serwera miała sygnaturę w `src/`, a ciało w `impl/`, tak jak każda funkcja programu. Przy czytaniu `impl/fakes.impl.sowa` padło pytanie: „to jest do czegoś w programie, czy tylko do testów?”. Skoro trzeba pytać, miejsce jest złe. Teraz cała atrapa stoi w `tests/`, a `src/` i `impl/` nie mogą jej wołać ([design.md](design.md#funkcje-tylko-do-testów)). Ta sama reguła daje funkcje pomocnicze, wspólne dla kilku testów. Odrzucone:

- **Sygnatura w `src/`, ciało w `impl/` z właścicielem w CODEOWNERS (tak było):** kod testowy wygląda jak kod programu, a każda atrapa potrzebuje wyjątku w CODEOWNERS i w `.gitattributes`. W `tests/` wyjątek nie jest potrzebny, bo zmiana testu i tak wymaga zgody.
- **Dopisek w nazwie, np. `_fake`, albo słowo przed `fn`:** kompilator nie pilnuje nazwy, a nowe słowo to kolejna rzecz do nauczenia. Katalog `tests/` każdy już zna.
- **Sygnatura w `src/`, ciało w `tests/`:** specyfikacja dalej opisywałaby coś, czego w programie nie ma, a jedną atrapę czytałoby się w dwóch plikach.
- **Atrapa prosto z biblioteki (`fake = "postgres.fake"`):** biblioteka nie zna zapytań aplikacji. Aplikacja ma w `tests/` swoją funkcję, która woła `postgres.fake` z listą odpowiedzi.
- **Typy w `tests/`:** na razie żaden test ich nie potrzebował.

Koszt: biblioteka z atrapą w `impl/` nie przechodzi `sowa check`, więc [postgres](https://github.com/sowalang/postgres) trzeba było wydać jeszcze raz, z atrapą w `tests/`.

## Opis błędu w `sowa run` (2026-12-30)

Błąd z samą treścią („dzielenie przez zero”) nie mówi, gdzie szukać, więc agent dopisuje wydruki i uruchamia program jeszcze raz. `sowa run` podaje od razu miejsce, linię, dane i drogę do `main` ([README](../compiler/README.md#użycie)), w takim samym układzie jak niezdany test, więc człowiek i agent czytają to samo. Droga powstaje dopiero wtedy, gdy błąd wychodzi z kolejnych funkcji. Wywołania kosztują tyle co przedtem, a ciasna pętla jest o ok. 3–6% wolniejsza. Odrzucone:

- **Numer linii zapisywany przy każdej instrukcji:** płaciłby za to każdy program, także ten bez błędów.
- **Sprawdzanie błędu osobno w każdym wywołaniu:** najprostsze w kompilatorze, ale rekurencja była o ok. 30% wolniejsza i mieściła się na stosie o ponad jedną trzecią płytsza.
- **Kopia parametrów na początku funkcji,** żeby zawsze było co pokazać: lista zmieniana w miejscu byłaby za każdym razem kopiowana. Zamiast tego parametr, do którego funkcja tylko zagląda, zostaje do jej końca, a oddany dalej jest opisany jako zużyty.
- **To samo w programie z `sowa build`:** działa u innych, więc dane użytkowników trafiałyby do logu. Zostaje sama treść, a miejsce ma dać odtworzenie nagrania ([pomysł](todo/todo-2026-12-28.md)).
- **Osobny format dla agenta, np. JSON:** dwa opisy tego samego, a tekst jest krótszy i agent czyta go bez kłopotu.

Nagłówków i ciasteczek opis nie pokazuje, bo są w nich hasła. Od 2027-01-01 dotyczy to też wartości, którą program podał dalej: wcześniej `Cookies(…)` było ukryte, ale zaraz pod nim stało `user_of(key = "…")` z całym kluczem sesji. Runtime zna wartości z bieżącego żądania i zamienia je w opisie na `…`. Odrzucone:

- **Osobny typ na hasła, np. `Secret`:** pewniejszy, bo śledziłby też to, co z hasła policzono, ale to nowe pojęcie dla każdego, kto czyta kod. Pomysł [zostaje na liście](todo/todo-2026-12-28.md).
- **Ukrywanie parametrów o nazwach `key`, `token` albo `password`:** zależałoby od nazwy, którą wybrał agent.
- **Ukrywanie wszystkich tekstów:** opis straciłby to, po co powstał, czyli dane, na których program się przerwał.

## WebAssembly (2026-12-30)

`sowa build --target wasm` ma uruchamiać programy w Sowie na stronie. Najwięcej dał wybór najkrótszej drogi: ten sam wygenerowany Rust i ten sam runtime co przy `sowa build`, więc program zachowuje się tak samo.

| Wariant | Ocena |
|---|---|
| **rustc z `wasm32-wasip1` i mały `sowa.js`** | **wybrane**: jeden generator, jeden runtime, a `sowa.js` to jeden plik bez zależności, który człowiek może przeczytać |
| `wasm32-unknown-unknown` | odrzucone: `std` nie ma tam wejścia, zegara ani argumentów, więc runtime potrzebowałby drugiej wersji tych części |
| własny kompilator (`--native`) z drugim generatorem dla WASM | odłożone: usunąłby rustc, ale runtime i tak kompiluje rustc, a generator to dużo pracy |
| gotowy moduł `node:wasi` zamiast `sowa.js` | odrzucone: nie działa w przeglądarce, a w Node 22 kończył się awarią przy dużym wyjściu |
| brakujące zasoby dopiero jako błąd w działaniu | odrzucone: program z `Db` zbudowałby się i zawiódł dopiero u użytkownika strony; błąd przy budowaniu ma linię `sowa.toml` |
| `Files` z dysku przez WASI | odrzucone: w przeglądarce nie ma dysku, a sprawdzanie, że ścieżka nie wychodzi z katalogu, używa funkcji, której WASI nie ma. Zamiast tego katalog jest w pamięci programu, a strona trzyma jego kopię w `localStorage` |

`Window` i `Speaker` działają w przeglądarce bez zmian w programie. Pętla gry nie oddaje sterowania, a strona narysuje obraz dopiero wtedy, gdy program stanie. Dlatego `show` wstrzymuje cały program do następnej klatki przez JSPI (`WebAssembly.Suspending`), które od września 2026 mają wszystkie duże przeglądarki. Odrzucone:

- **Worker i wspólna pamięć (`SharedArrayBuffer`):** działa w starszych przeglądarkach, ale serwer musi wysyłać dwa dodatkowe nagłówki (COOP i COEP), więc zwykły serwer plików by nie wystarczył.
- **Asyncify:** przerabia gotowy program tak, żeby umiał stanąć. Program jest większy i wolniejszy, a do budowania potrzeba dodatkowego narzędzia.
- **Funkcja „jedna klatka” zamiast pętli:** ten sam program musiałby wyglądać inaczej na komputerze i na stronie.
- **Zgoda na obraz, dźwięk i pliki bez pytania strony:** program dostaje tylko to, co strona poda w `run`, tak jak `main` dostaje tylko to, co stoi w `sowa.toml`.

To jeszcze nie jest piaskownica dla [kodu użytkowników](#kod-użytkowników): brakuje limitu czasu i pamięci. Pojedynczą funkcję [można już zawołać](#wołanie-funkcji-z-javascriptu-2027-01-01).

## Wołanie funkcji z JavaScriptu (2027-01-01)

`run` uruchamia cały program i zwraca to, co wypisał. Formularzowi na stronie wystarczy jedna funkcja, np. rabat albo sprawdzenie numeru, i to ta sama, którą liczy serwer. Dlatego `load` daje też funkcje: `app.sales.discount.percent(12)`.

| Wariant | Ocena |
|---|---|
| **wszystkie funkcje z `src/` bez uprawnień** | **wybrane**: nic nowego w języku, a `src/` i tak jest tym, co człowiek zatwierdza |
| słowo w Sowie przy funkcji dla strony (`export`) | odrzucone: nowa rzecz do nauczenia, a sygnatura mówi już wszystko |
| lista funkcji w `sowa.toml` | odrzucone: trzeba by ją pilnować osobno. Wróci, jeśli rozmiar programu okaże się problemem |
| także funkcje z `impl/` | odrzucone: strona zależałaby od czegoś, czego nikt nie zatwierdza i co agent może zmienić |
| funkcje z uprawnieniami, z zasobem podanym przez JavaScript | odłożone: najpierw `Http` na stronie |
| argumenty wprost jako liczby WASM, a JSON tylko dla rekordów | odrzucone: dwie drogi zamiast jednej, a ok. 2 µs na wywołanie wystarcza |
| błąd jako wynik `{ error }` zamiast wyjątku | odrzucone: łatwo go pominąć. Błędy z typu wyniku (`\| Unknown`) są zwykłym wynikiem, a wyjątek to zły argument albo błąd programu |
| nazwa parametru tylko w treści wyjątku | odrzucone: formularz musiałby jej szukać w tekście, który zależy od języka komunikatów. Jest w `e.param`, tylko gdy zły argument podała strona |
| `Money` jako tekst | odrzucone: inaczej niż w JSON-ie z serwera. Kwota, której liczba w JavaScripcie nie zapisze co do grosza, to błąd |

## Uprawnienie bez drugiej nazwy (2026-12-30)

`sowa check` przepuszczał `kopia = ksef` i potem `kopia.post(...)`, choć według [design.md](design.md#uprawnienia) uprawnienie przechodzi tylko przez parametry. To samo dało się zrobić przez `match`, `as`, `or`, listę, pętlę i lambdę.

| Wariant | Ocena |
|---|---|
| **nazwa uprawnienia tylko przed metodą albo w argumencie, którego parametr jest uprawnieniem** | **wybrane**: jedna reguła zamyka wszystkie drogi, a w przykładach i w `compiler-sowa` nie trzeba było nic zmieniać |
| zakaz tylko dla `kopia = ksef` | odrzucone: zostają `match`, lista i lambda |
| kompilator śledzi drugie nazwy | odrzucone: człowiek też musiałby je śledzić przy czytaniu |
| wyjątek dla `_ = ksef`, żeby uciszyć uwagę o nieużywanym parametrze | odrzucone: `_` da się potem odczytać, więc `_.post(...)` obchodziłoby zakaz |

## `only`: gdzie wolno używać zasobu (2026-12-30)

Sygnatura mówi, że funkcja dostaje `Http`, ale nie mówi, który to serwer. Agent może też w `impl/` dopisać prywatną funkcję, która wysyła coś nowego przez zasób dostępny w tym miejscu. `only = ["ksef"]` przy zasobie mówi człowiekowi, które pliki wystarczy obserwować, a resztę odrzuca kompilator. Reguła działa dlatego, że uprawnienie nie ma drugiej nazwy: kompilator przechodzi od `main` za argumentami wywołań i zna każde miejsce, do którego zasób dochodzi.

| Wariant | Ocena |
|---|---|
| **`only = [...]` przy zasobie, zakaz wywołania metody poza listą** | **wybrane**: jedno pole w pliku, który człowiek i tak zatwierdza; dotyczy konkretnego zasobu |
| zakaz także przekazywania zasobu dalej | odrzucone: na liście musiałby stać `main` i każda warstwa po drodze, więc lista przestałaby mówić, kto naprawdę używa zasobu |
| lista dla typu, np. wszystkie `Http` | odrzucone: jeden dozwolony serwer otwierałby pozostałe |
| osobna sekcja „moduł → zasoby” | odrzucone: to samo w drugim miejscu, daleko od adresu zasobu |
| lista funkcji zamiast modułów | odrzucone: funkcje prywatne zmieniają się często, a wtedy każda zmiana wymaga zgody na `sowa.toml` |
| wzorce i całe katalogi (`"tax/*"`) | odrzucone na razie: nowy plik w katalogu dostawałby zasób bez decyzji człowieka |
| obowiązkowe `only` | odrzucone: w małym programie to tylko dodatkowy wpis |

Literówka w nazwie pola (`onyl`) po cichu wyłączałaby ochronę, dlatego nieznane pole jest teraz błędem przy każdym typie zasobu. Wcześniej `Db`, `DbRead`, `Http`, `Mailer`, `Clock` i `Random` je pomijały.

`only` nie sprawdza, co moduł z listy robi z zasobem. Możliwy następny krok to lista ścieżek przy `Http`.

## Gra z 1995 roku w oknie (2026-12-30)

[tasman](https://github.com/sowalang/tasman1) to gra przepisana z Turbo Pascala. Krok gry daje polecenia: wypełnij, postaw obrazek, postaw punkty, poczekaj, zagraj dźwięk. Osobna funkcja rozkłada je na klatki okna.

- **Polecenia zamiast całych klatek:** krok gry to kilka poleceń, a nie 224 000 punktów. Pauzy i dźwięki leżą między nimi, więc krok Tasmana w trzech obrazkach to zwykła lista, którą widać w `example`.
- **Czas liczony klatkami, a nie zegarem:** `show` trzyma 60 klatek na sekundę, więc klatka to 50/3 ms. Pokaz jest dzięki temu zwykłą funkcją, a test przechodzi przez 10 sekund gry od razu.
- **Serwer i strona z JavaScriptem, odrzucone:** pierwsza wersja działała tak, zanim powstało `Window`. Malowanie, klawisze i dźwięk były w JavaScripcie, więc połowy gry nie sprawdzał żaden test.
- **Porównanie obrazków PNG w testach, odrzucone:** 13 klatek w repozytorium i dekoder PNG tylko dla testów. Skrót to jedna liczba, a różnicę i tak ogląda się na ekranie.

## Wątki (2026-12-31)

Sowa ma być językiem ogólnego zastosowania, więc program musi umieć robić kilka rzeczy naraz: pobierać wiele stron, liczyć na wszystkich rdzeniach, a kiedyś liczyć na karcie graficznej. Pierwszy krok to `threads.map` ([design.md](design.md#wątki)). `Threads` jest uprawnieniem jak `Http`, więc z sygnatury widać, która funkcja pracuje w kilku wątkach.

Wyścigów nie ma, bo wartości w Sowie się nie zmieniają, a lambda nie zmienia zmiennych z zewnątrz. Zostają skutki uboczne, dlatego w lambdzie wolno tylko `Http`: tam czekanie trwa najdłużej, a kolejność zapytań rzadko coś znaczy.

| Wariant | Ocena |
|---|---|
| **`threads.map` z wynikami w kolejności listy** | **wybrane**: kto zna `map`, umie to przeczytać; wynik jest taki sam jak po kolei, więc testy nie zależą od wątków |
| tylko samodzielne dzielenie pętli przez kompilator | nie wystarcza: pętli z `Http` podzielić nie wolno, bo z kodu nie widać, że autor zgadza się na inną kolejność zapytań |
| dowolne uprawnienia w lambdzie | odrzucone: zapisy w bazie i teksty na ekranie byłyby za każdym razem w innej kolejności |
| `Mutex` i wspólne zmienne | odrzucone: o zamku trzeba pamiętać przy każdym użyciu, a z kodu nie widać, że go brakuje |
| jeden zamek na cały program, jak GIL w Pythonie | odrzucone: pomaga przy czekaniu, ale nie przy liczeniu |
| atomowe liczniki odwołań | odrzucone: spowolniłyby każdy program, także bez wątków |
| `async` i `await` | odrzucone: dzielą funkcje na dwa rodzaje, a czytelnik musi wiedzieć, który jest który |
| powtarzanie nieudanych zapytań | odrzucone: drugie `post` mogłoby wystawić drugą fakturę |
| liczba wątków w kodzie | odrzucone: zależy od komputera, a nie od programu |

Obliczenia dzieli ten sam mechanizm co [pętle na wielu rdzeniach](compilation.md#pętle-na-wielu-rdzeniach). Zapytania obsługuje jeden wątek: gdy jedno czeka na odpowiedź, liczy się następny element.

Pomiary na M3 Ultra (28 rdzeni):

| Program | Jeden wątek | Zwykłe `map` | `threads.map` |
|---|---|---|---|
| 200 razy rekurencyjne `fib(30)`–`fib(34)` | 2,1 s | 2,1 s | 0,23 s |
| liczby pierwsze do 20 mln ([examples/primes](../examples/primes/)) | 3,3 s | 0,46 s | 0,44 s |
| 2 elementy, w każdym długa pętla | 2,1 s | 0,28 s | 0,28 s |
| 40 zapytań, każde po 0,2 s | 8,4 s | 8,4 s | 0,6 s |

„Jeden wątek” to `SOWA_THREADS=1`. Zwykłe `map` też bywa szybkie, bo kompilator sam dzieli [długie pętle](compilation.md#pętle-na-wielu-rdzeniach) w lambdzie. `threads.map` pomaga przy zapytaniach i tam, gdzie takich pętli nie ma, np. w rekurencji.

Programy bez `Threads` nie zwolniły: w bmd, bcsv i ttfx_decrypt różnica czasu przed zmianą i po niej to najwyżej 1,5%, czyli tyle, co między kolejnymi uruchomieniami. Programy z `--native` są większe o najwyżej 17 kB.

Ograniczenia:

- **Obliczenia w lambdzie z `Http` idą po kolei.** Gdy trwają kilka sekund, zapytania innych elementów mogą w tym czasie przekroczyć swój limit 10 s. Lepiej najpierw pobrać, a potem liczyć w drugim `threads.map` bez `Http`.
- **Gdy kompilator nie umie podzielić obliczeń**, bo lambda używa czegoś, co nie jest bezpieczne w wątkach, liczą się po kolei. `sowa build` ostrzega o tym i mówi, dlaczego. To uwaga, a nie błąd, bo wynik jest ten sam.
- **Kilka elementów z pętlami w środku.** W wątku pętla idzie po kolei, więc dwa elementy zajęłyby tylko dwa rdzenie. Gdy elementów jest najwyżej połowa tego, co wątków, a w lambdzie są pętle do podzielenia, pierwszy element liczy wątek programu razem z jego pętlami. Potem program wybiera szybszy sposób dla reszty. Gdy pętle okażą się krótkie, ta próba kosztuje najwyżej czas jednego elementu.
- **Za głęboka rekurencja w lambdzie z `Http`** kończy program zawsze, ale na Linuksie i w programie z `Server`, `Files` albo `ExecutableFiles` bez komunikatu.

Dalszy plan, każdy krok osobno i z pomiarem:

1. Zadanie w tle: `task = threads.start(() => train(data))`, a potem `task.wait()`. Zadanie kończy się najpóźniej razem z funkcją, która je uruchomiła. To liczenie na innym rdzeniu. Wysyłkę w tle obok serwera robi już [`background`](rationale-2027.md#praca-w-tle-obok-serwera-2027-01-02).
2. Kolejka `Queue<T>`: wspólny stan trzyma jedno zadanie, a inne do niego piszą. Zakleszczenie nadal będzie możliwe.
3. Serwer, który obsługuje inne zapytania, gdy jedno czeka na `Http`: **zrobione** ([rationale-2027.md](rationale-2027.md)).
4. Liczenie na karcie graficznej: najpierw tablice `Float32`, potem działania na całych tablicach, a na końcu uprawnienie `Gpu`.

## Biblioteki w Ruście (2026-12-31)

Opis: [libraries.md](libraries.md#kod-w-ruście). Język ogólnego zastosowania nie może czekać, aż ktoś napisze w Sowie gzip, obrazy i kryptografię, a w Ruście to wszystko już jest. Ceną jest kod, którego kompilator nie sprawdza. Dlatego taki kod jest tylko w bibliotece, widać go w `sowa.toml`, a ostrzeżenia nie da się wyłączyć.

Specyfikacja w `src/` jest taka sama jak bez Rusta. Przepisanie biblioteki na Sowę zmienia w aplikacji tylko słowo w `sowa.toml` i przedrostek w kodzie.

Przed biblioteką w Ruście stoi w kodzie `rust.`: `rust.gzip.pack(data)`. [Stały znacznik biblioteki](#biblioteki-2026-12-27) został odrzucony, bo wydłużał każde wywołanie z powodu rzadkiego konfliktu. Tu powód jest inny: czytający widzi w miejscu wywołania, że dalej nie sprawdza już kompilator, i nie musi zaglądać do `sowa.toml`. Bibliotek w Ruście ma być mało, więc dłuższy zapis nie przeszkadza.

Odrzucone:

- **Zwykłe `gzip.pack(data)`:** tak było w pierwszej wersji. Aplikacji nie trzeba by zmieniać po przepisaniu biblioteki, ale w kodzie nic nie odróżniałoby jej od sprawdzonej.
- **`Rust.` albo `RUST.`:** od wielkiej litery zaczynają się typy i warianty, a wszystko, co stoi przed kropką jako miejsce (katalog, biblioteka), jest małymi literami.
- **`rust` zajęte w każdym programie:** program bez takiej biblioteki straciłby zwykłą nazwę bez powodu.
- **`rust` jako zmienna obok `rust.gzip`:** `rust.gzip` znaczyłoby raz pole zmiennej, a raz bibliotekę.
- **`extern fn` w `src/` aplikacji:** nowa składnia, a kod w Ruście mógłby być w każdym programie. Biblioteka daje mu jedno miejsce i specyfikację, którą i tak trzeba napisać.
- **Lista pakietów w `sowa.toml` (`crates = { flate2 = "1.1" }`):** powtarzałaby `Cargo.toml`, a wersje i sumy i tak są w `Cargo.lock`. Programista Rusta zna te pliki, a jego narzędzia działają w `rust/` bez zmian.
- **`path` także dla bibliotek w Ruście:** ktoś, kto czyta `sowa.toml`, nie zobaczyłby różnicy między kodem sprawdzonym a niesprawdzonym.
- **Wywoływanie pakietów z crates.io wprost, bez nakładki:** ich typy (generyki, pożyczki, traity) nie mają odpowiedników w Sowie, a specyfikację i tak musi ktoś napisać.
- **Ręczny interfejs C (`extern "C"`) pisany przez autora biblioteki:** łatwo w nim zepsuć pamięć. Nakładkę generuje kompilator, a autor pisze zwykłe `pub fn`.
- **Wyłączanie ostrzeżenia w `sowa.toml`:** agent wyłączyłby je razem z dodaniem biblioteki, a człowiek zobaczyłby je raz.
- **Ciała w `impl/` obok `rust/`:** przydałoby się przy stopniowym przepisywaniu, ale z samej specyfikacji nie byłoby widać, które funkcje są sprawdzone.

Odłożone:

- **Pakiety skompilowane do WebAssembly i uruchamiane w piaskownicy:** kod nie sięgnąłby do plików ani sieci, więc ostrzeżenie nie byłoby potrzebne. Program musiałby jednak mieć w sobie środowisko WebAssembly, a część pakietów (z kodem w C albo z wątkami) się tak nie skompiluje. To najlepszy następny krok, jeśli takich bibliotek będzie dużo.
- **Listy, rekordy, `Money` i błędy z polami:** najpierw okaże się, czego brakuje w prawdziwych bibliotekach.
- **Sieć i baza:** biblioteka powinna dostać uprawnienie w parametrze, ale kod w Ruście i tak może je ominąć.
- **`--target wasm`.**

## Biblioteki z gita (2027-01-01)

Opis: [libraries.md](libraries.md#z-gita), przykład: [transfer](../examples/transfer/) z biblioteką [iban](https://github.com/sowalang/iban). Żaden system nie ma wszystkiego, więc każda część pochodzi z innego:

| Skąd | Co bierzemy | Czego nie |
|---|---|---|
| [Zig](https://ziglang.org/devlog/2026/) | adres i hash w pliku projektu, źródła pobierane przy pierwszym budowaniu | – |
| [Go](https://go.dev/blog/supply-chain) | biblioteka to adres repozytorium, bez kont i nazw do zajęcia; ta sama wersja ma zawsze tę samą treść | publicznego dziennika sum: potrzebuje serwera, a dziś wystarcza ponowne pobranie w CI |
| [Elm](https://discourse.elm-lang.org/t/semver-enforcement/9263) | numer wersji wynika z porównania publicznych typów ([u nas](libraries.md#numer-wersji) razem z warunkami i przykładami) | rejestru |
| [Unison](https://unison-lang.org/blog/reducing-churn) | o tożsamości kodu decyduje hash treści | kodu poza plikami: git i edytor przestają działać |
| Cargo | sumy kontrolne w repozytorium, a źródła poza nim | `build.rs`, czyli obcego kodu uruchamianego przy budowaniu, i osobnego pliku lock |
| [RubyGems](https://socket.dev/blog/rubygems-adds-bundler-cooldown) | odczekanie kilku dni przed nową wersją, [u nas jako ostrzeżenie](#świeża-wersja-i-przykłady-ze-starej) | kodu uruchamianego przy instalacji |
| npm | nauczkę: skrypty instalacyjne [wyłączyło domyślnie](https://blogs.abhipanseriya.dev/blog/npm-v12-turns-off-install-scripts-every-other-package-manager-got-there-first) dopiero w wersji 12 | setek małych zależności pośrednich |

Własne są dwie rzeczy, które daje sam język. Biblioteka w Sowie nie ma własnych uprawnień, więc przejęta sama nie wykradnie danych: połączy się najwyżej z serwerem, który aplikacja dała jej w parametrze. A `sowa review` porównuje znaczenie dwóch wersji, więc człowiek czyta kilka linii zamiast całego diffa.

Odrzucone:

- **Źródła w repozytorium aplikacji, w `libs/`:** tak było do 2027-01-01. Budowanie nigdy nie potrzebowało sieci, ale PR aplikacji pokazywał cudze pliki: w pierwszym programie na [soweb](https://github.com/sowalang/soweb) 35 z 59 plików i 1912 z 2931 linii. Człowiek ma czytać swój kod, a zmianę biblioteki w `sowa review` i pod linkiem do GitHuba.
- **Wspólny katalog na źródła w katalogu domowym:** oszczędza jedno pobranie na projekt, ale dokłada miejsce, o którym trzeba wiedzieć. `.sowa/` już jest i można je zawsze usunąć.
- **Dwa sposoby naraz, z `libs/` i bez:** czytający musiałby wiedzieć, który obowiązuje.
- **Sam commit, bez własnego hasha:** git liczy go domyślnie przez SHA-1, a dla SHA-1 umiano już zrobić dwa różne pliki z tym samym skrótem. Nasz hash da się też policzyć bez gita.
- **SHA-256:** nadal bezpieczny i dopuszczony przez [NIST](https://csrc.nist.gov/projects/crypto-transitions/timelines). SHA-384 jest na zapas: spełnia też ostrzejsze wymagania CNSA 2.0, a kosztuje dłuższą linię w `sowa.toml`.
- **Podpis zamiast hasha:** podpis mówi, kto wydał wersję, a hash, że to dokładnie te pliki, które ktoś przejrzał. Kto przejmie klucz autora, podpisze też zły kod. Do tego P-256, na którym [stoi dziś Sigstore](https://github.com/sigstore/cosign/issues/5269), i Ed25519 NIST wycofuje [po 2027 roku](https://csrc.nist.gov/projects/crypto-transitions/timelines). Hash nie ma klucza, więc ta zmiana go nie dotyczy.
- **Własna implementacja ML-DSA w kompilatorze:** błąd w niej byłby groźniejszy niż brak podpisu. Podpisy ma sprawdzać `ssh-keygen`, tak jak przy `sowa review --approve`.
- **Skompilowane biblioteki w wydaniu albo w repozytorium:** nikt ich nie przeczyta, a [zysk jest mały](libraries.md#gdzie-jest-skompilowana-biblioteka).
- **Osobny plik lock:** dwa miejsca z tą samą informacją. Wersja w `sowa.toml` jest dokładna, więc nie ma czego wyliczać.
- **Zakresy wersji (`^1.0`):** program mógłby dostać kod, którego nikt nie zatwierdził.
- **Gałąź albo commit zamiast wersji w zbudowanym programie:** z `sowa.toml` nie byłoby widać, czy coś jest nowsze. Commit [obok wersji](#wpis-bez-commita-2027-01-02) też nie jest potrzebny. Gałąź wolno wpisać [na czas pracy](#gałąź-na-czas-pracy).
- **Nowe pobranie zamiast błędu, gdy pliki nie zgadzają się z hashem:** zniknęłyby zmiany, które ktoś zrobił tam ręcznie.
- **Adresy `http://`, `ssh://` i `git@…`:** pierwszy da się podmienić po drodze, a pozostałe nie działają u kogoś bez klucza. Kto woli klucz, ustawia to w gicie (`insteadOf`).
- **Nazwy `sowa-iban` i `lib-iban`:** w kodzie stałoby `sowa_iban.read(…)` albo repozytorium nazywałoby się inaczej niż biblioteka.
- **Pierwsze wydanie od razu jako 1.0.0:** tak agent wydał [soai](https://github.com/sowalang/soai), a po zmianie nazwy 2.0.0, choć używał jej jeden program. Tak samo `postgres` miał 2.0.3 po jednym dniu, a `iban`, `search` i `slownie` zaczęły od 1.0.0. Numer obiecywał stabilność, której nikt nie sprawdził. Dlatego [zaczyna się od 0.0.1](libraries.md#od-001-do-100), a o 1.0.0 decyduje człowiek.

Koszty:

- Świeży klon aplikacji przy pierwszym poleceniu potrzebuje sieci i gita. Gdy zniknie repozytorium biblioteki albo tag wersji, nie zbuduje się wcale. Kto ma już źródła w `.sowa/libs/`, pracuje dalej, ale `sowa check --ci` nie przejdzie.
- Typ z biblioteki nie pilnuje wszystkiego. `iban.Iban` sprawdza tylko zapis, a sumę kontrolną sprawdza dopiero `iban.read`, bo warunek typu nie może wołać funkcji.

### Wpis bez commita (2027-01-02)

Do tego dnia wpis miał też pole `commit`, a źródła pobierały się z niego. Zostały `version` i `hash`, bo commit niczego nie dodawał:

- **Treści pilnuje hash.** Z innego commita z tymi samymi plikami powstaje ten sam program, a inne pliki zatrzyma hash.
- **Miejsce wskazuje tag.** `v0.1.0` mówi człowiekowi więcej niż 40 znaków, także w linku do różnicy: `compare/refs/tags/v0.1.0...refs/tags/v0.2.0`. Bez `refs/tags/` GitHub pokazałby gałąź o nazwie `v0.1.0`, gdy autor taką ma, a Sowa pobiera tag.
- **Podstawić dało się więcej.** GitHub pod adresem repozytorium oddaje też commity z jego forków, więc `sowa check --ci` musiał porównywać commit z tagiem. Po tagu cudzy fork się nie pobierze.

Tak samo robią Go (wersja i suma) i Zig (adres i hash). Linia jest krótsza o 53 znaki, a przy zmianie wersji człowiek porównuje o jeden długi ciąg mniej.

Koszt: gdy ktoś przesunie albo usunie tag, świeży klon się nie zbuduje. Z commitem zbudowałby się na starej treści, a błąd pokazałby dopiero `sowa check --ci`. Na GitHubie zapobiegają temu [niezmienne wydania](libraries.md#jak-wydać).

Odrzucone:

- **Błąd przy starym wpisie z `commit`:** każda aplikacja i biblioteka musiałaby zmienić `sowa.toml`, a hash i tak mówi wszystko. Pole jest pomijane i znika przy następnej zmianie wpisu.
- **Wersja i commit, bez hasha:** commit to SHA-1, a git nie sprawdza plików, które leżą już w `.sowa/libs/`.

### Gałąź na czas pracy

Poprawka w bibliotece przydaje się aplikacji, zanim ktoś ją wyda. Bez tego zostawało wydawanie wersji tylko po to, żeby coś wypróbować, albo klon biblioteki obok aplikacji i wpis `path`. Wpis `branch = "main"` bierze najnowszy kod, a `sowa build` go nie przyjmuje ([opis](libraries.md#niewydany-kod-z-gałęzi)).

Odrzucone:

- **Commit i hash obok gałęzi:** program dałoby się zbudować, ale każdy nowy commit w bibliotece zmieniałby `sowa.toml` aplikacji. Kto chce dokładnie tego kodu, wydaje wersję.
- **Wersja bez hasha:** program dałoby się zbudować, a przesuniętego tagu nikt by nie zauważył.
- **Pytanie o nowy commit przy każdym poleceniu:** pytanie GitHuba trwa około 0,5 s, a całe `sowa check` programu [tasks](../examples/tasks/) 0,02 s. Do tego kod zmieniałby się sam w środku pracy.
- **`sowa add ADRES main`, bez `--branch`:** drugie słowo, które nie jest wersją, to już katalog projektu. Literówka w nazwie katalogu pobierałaby gałąź.
- **Ostrzeżenie zamiast błędu w `sowa build`:** ostrzeżenie łatwo przeoczyć, a nikt by potem nie wiedział, z czego powstał program na serwerze.

### Numer wersji

Numer podaje `sowa review`, a reguły są w [libraries.md](libraries.md#numer-wersji). W Cargo i npm wybiera go autor, więc zależy od tego, czy pamiętał o wszystkim. Elm liczy go z typów, a Sowa ma w sygnaturze także warunki i przykłady, więc widzi np. ostrzejszy warunek parametru.

Każde wydanie zwiększa numer o 0.0.1, a po 0.0.9 jest 0.1.0. Nikt nie musi się zastanawiać, którą liczbę podnieść. Zgodność mówi sama pierwsza liczba. Do 2027-01-02 w 0.x mówiła ją środkowa, a takie wersje do siebie nie pasowały. Po dodaniu `bcrypt_matches` do `crypto` (0.1 → 0.2) trzeba było wydać od nowa `soweb` i `postgres`, a po dodaniu szyfrowania (0.2 → 0.3) jeszcze raz, choć stare funkcje `crypto` się nie zmieniły. Ponieważ aplikacja ma każdą bibliotekę w jednej wersji, musiała też zmienić wszystkie naraz. W ciągu jednej doby dało to sześć PR-ów, które tylko podnosiły wersje. Dart nazywa to [version lock](https://dart.dev/tools/pub/versioning): nikt nie może zrobić pierwszego kroku, bo zmusza on do zmiany wszystkich pozostałych.

Ceną jest to, że w 0.x numer nie ostrzega przed zmianą, która psuje aplikacje. Zastępują go trzy rzeczy. `sowa review` w bibliotece mówi, że zmiana może zepsuć aplikacje, i AI samo takiej nie wydaje. `sowa add` i `sowa update` sprawdzają, czy typy bibliotek razem z warunkami pasują do siebie, i w razie błędu zostawiają starą wersję. Kod samej aplikacji sprawdza `sowa check`. Zdanie o decyzji człowieka wypisuje sam raport, bo agent w repozytorium biblioteki nie widzi zasad Sowy. W bibliotece zostaje też czasem stara funkcja obok nowej, aż człowiek zgodzi się ją usunąć.

Odrzucone:

- **W 0.x niezgodność w środkowej liczbie, tak jak w [Cargo](https://doc.rust-lang.org/cargo/reference/semver.html#change-categories):** tak było do 2027-01-02. Środkowa liczba rośnie teraz także po dziewiątym zwykłym wydaniu, więc co dziesiąte blokowałoby wszystkie aplikacje i biblioteki, które danej używają.
- **1.0.0 po 0.9.9:** 1.0.0 znaczy, że funkcje się już nie zmienią, a dziewięćdziesiąt dziewięć wydań tego nie obiecuje.
- **Od 1.0.0 środkowa liczba po nowej funkcji:** numer mówiłby, że doszła funkcja, ale byłyby to dwie reguły zamiast jednej. Co się zmieniło, mówi `sowa review`.
- **Osobne polecenie (`sowa release`):** porównanie i tak robi `sowa review`, a PR biblioteki ma już jego wynik w opisie.
- **Numer względem gałęzi z `--base`:** gdy na `main` czeka niewydana zmiana, która psuje aplikacje, następny PR z samą poprawką dostałby 1.0.2.
- **Blokada złego numeru w `sowa add`:** `sowa add` pobiera jedną wersję i nie zna poprzednich. Aplikacja ma dokładną wersję i hash, a zmianę pokazuje jej `sowa review`, więc zły numer niczego po cichu nie zmieni.
- **1.0.0 po 0.x, gdy zmiana psuje aplikacje:** raport proponowałby numer, o którym [decyduje człowiek](libraries.md#od-001-do-100).
- **Zmieniony `example` jako zwykła poprawka, gdy naprawia błąd:** Sowa nie odróżni poprawki od zmiany zdania. Przykład w publicznym pliku to obietnica, więc raport pisze, że zmiana może zepsuć aplikacje. Przypadki brzegowe stoją w `tests/` i tego nie robią.
- **Mniejsza waga nowego pola w rekordzie, który aplikacja tylko czyta:** aplikacja może go tworzyć, choćby w swoich testach, a wtedy brakuje jej pola.

### Biblioteki, które używają innych

Opis: [libraries.md](libraries.md#biblioteka-która-używa-innej). Bez tego framework nie mógł sam sięgnąć do `postgres` i każda aplikacja musiała łączyć jedno z drugim. Aplikacja wymienia w `sowa.toml` wszystkie biblioteki, także pośrednie, każdą w jednej wersji. Człowiek widzi więc w jednym pliku cały cudzy kod, który trafia do programu.

Odrzucone:

- **Biblioteki pośrednie bez wpisu w `sowa.toml`:** krócej, ale nowa pojawiałaby się w programie po cichu. Tak setki pakietów trafiają do projektów w npm.
- **Lista pośrednich w osobnym pliku lock:** nikt go nie czyta, a to w nim stałaby większość cudzego kodu.
- **Kilka wersji jednej biblioteki naraz, tak jak w Cargo i npm:** konfliktów byłoby mniej, ale `money.Price` z jednej wersji nie pasowałby do `money.Price` z drugiej, a czytający nie widziałby dlaczego. Poprawka błędu w jednej nie naprawiałaby drugiej.
- **Dokładnie ta wersja, którą ma biblioteka:** każda poprawka w `money` wymagałaby nowego wydania wszystkich bibliotek, które jej używają. Wpis biblioteki to więc najmniejsza wersja, tak jak w Go, a wybiera aplikacja.
- **Najnowsza pasująca wersja:** aplikacja dostałaby kod, z którym autor biblioteki jej nie sprawdzał, i to inny każdego dnia. `sowa add` bierze najniższą, która wystarcza wszystkim.
- **Katalog obok w bibliotece z gita:** u kogoś innego tego katalogu nie ma.

Koszty:

- Gdy dwie biblioteki używają niezgodnych wersji trzeciej, aplikacja czeka, aż jedna z nich wyda nową. Gdy ta już jest, `sowa add` i `sowa update` [zmieniają wszystkie razem](rationale-2027.md#biblioteki-które-się-blokują). Przejście na niezgodną wersję psuje więc aplikacje i tak liczy je [numer wersji](libraries.md#numer-wersji).
- W 0.x pierwsza liczba jest ta sama, więc o tym, że dwie biblioteki nie pasują do jednej wersji trzeciej, mówią dopiero typy w `sowa check`.
- `sowa.toml` jest dłuższy, a po usunięciu biblioteki linie tych, których używała, zostają.

### Świeża wersja i przykłady ze starej

Opis: [świeża wersja](libraries.md#świeża-wersja) i [przykłady ze starej wersji](libraries.md#przykłady-ze-starej-wersji). `sowa add` tylko patrzy na datę, a kod uruchamia dopiero `sowa review`, tak jak przy porównaniu wyników.

Odrzucone:

- **Przykłady starej wersji uruchamiane w `sowa add`:** tak było w planie. Cudzy kod ruszałby wtedy już przy dodawaniu, zanim ktokolwiek zobaczy, co się zmieniło. Autor biblioteki dowiadywałby się też za późno, bo dopiero po wydaniu. W `sowa review` widzi to w PR, jeszcze przed nowym numerem.
- **Blokada świeżych wersji:** zatrzymałaby też pilną poprawkę. Potrzebny byłby wyjątek, a agent szybko nauczyłby się go dopisywać.
- **Data z API GitHuba:** tej autor nie ustawi, ale działałaby tylko z jednym serwisem, wymagałaby dodatkowego zapytania z limitem i nie ma jej dla samego tagu, bez wydania.
- **Ostrzeżenie w `sowa check`:** zniknęłoby samo po kilku dniach, więc wynik zależałby od dnia, a nie od kodu.
- **Tylko przykłady usunięte albo zmienione:** gdy przykład zostaje w `src/`, a kod przestaje go spełniać, mówi to już `sowa test`. Ale wtedy `sowa review` podawał numer z samą poprawką, a aplikacja nie uruchamia testów biblioteki.

## PostgreSQL i `Tcp` (2027-01-01)

Biblioteka [postgres](https://github.com/sowalang/postgres) ma w Sowie cały protokół bazy, razem z logowaniem. Ma własne repozytorium, a aplikacja dodaje ją przez `sowa add`. Do kompilatora doszło tylko uprawnienie [`Tcp`](design.md#połączenie-z-serwerem-tcp): bajty w obie strony i TLS. Z tego samego uprawnienia można zbudować klienta innej bazy. Wyniki obok innych sterowników: [pomiary](https://github.com/sowalang/postgres/blob/main/docs/porownanie.md).

Odrzucone:

- **PostgreSQL wbudowany w kompilator (`Db` z adresem `postgres://`):** każda następna baza wymagałaby zmiany w kompilatorze. `Db` ma poza tym proste operacje bez SQL, a przy PostgreSQL chodzi właśnie o SQL.
- **Nakładka na sterownik z Rusta:** kod, którego kompilator nie sprawdza, miałby dostęp do sieci i do hasła.
- **Własny TLS w Sowie:** kryptografię i listę zaufanych urzędów ma już system i to on ją poprawia.
- **Połączenie bez TLS z opcją w `sowa.toml`:** hasło albo dane poszłyby otwartym tekstem przez jedno słowo w pliku. Sieć prywatna nie jest wyjątkiem, zob. otwarte pytania.
- **Hasło w `url`:** trafiłoby do repozytorium.
- **Nazwa `pg` (wersje 1.0.0 i 1.0.1):** skrót trzeba znać, a `postgres.query(…)` rozumie każdy. Tak samo nazywają się [klienty innych usług](libraries.md#jak-wydać).
- **`postgres_client`:** taka biblioteka prawie zawsze jest klientem, więc dopisek niczego nie mówi. Ma go rzadszy przypadek, serwer.
- **Wiele wierszy przez `insert … select unnest(…)`:** ponad dwa razy wolniej niż `COPY`, którego używa `insert_all`.
- **Wyniki w formacie binarnym:** liczby czyta się szybciej, ale każdy typ PostgreSQL trzeba by dekodować osobno, a nieznany byłby błędem. W formacie tekstowym każdy typ jest czytelny, a JSON powstaje przez kopiowanie.
- **`send` zamiast `push` i `ask`:** nazwa nie mówi, czy program czeka na odpowiedź.
- **Większy bufor gniazda (512 KB–4 MB):** zmierzony, nic nie daje.
- **Wynik od razu jako `List<List<Value>>`:** przy milionie wierszy powstawałyby miliony wartości, których program zwykle nie potrzebuje. `json(rows) as List<Task>` daje rekordy, a `ints` i pozostałe całe kolumny.

### Kilka połączeń w serwerze

Serwer otwiera do 10 połączeń z jednym zasobem `Tcp`, a każda rozmowa, od `open()` do `done()`, ma swoje. Zapytanie SQL, które liczy długo, nie wstrzymuje więc innych żądań. Poza serwerem połączenie jest nadal jedno.

Zapytania na sekundę w serwerze z lokalnym PostgreSQL (Apple M3 Ultra, klient na tym samym komputerze):

| Co | Jedno połączenie z bazą | Do 10 |
|---|---:|---:|
| zapytanie SQL, które trwa 100 ms, 10 klientów | 10 | 98 |
| krótki `select`, 32 klientów | 29 tys. | 56 tys. |
| strona bez bazy, gdy 4 klientów czeka na długie zapytania | 2 | 53 tys. |
| krótki `select`, 1 klient | 19,7 tys. | 18,6 tys. |

Odrzucone:

- **Jedno połączenie, a reszta w kolejce:** szybkie żądanie czekałoby na wolne zapytanie kogoś innego, tak jak przedtem.
- **Połączenie na całe żądanie, a nie na rozmowę:** żądanie, które po zapytaniu do bazy czeka 5 s na `Http`, trzymałoby połączenie bez potrzeby.
- **Bez limitu:** tysiąc żądań naraz otworzyłby tysiąc połączeń, a PostgreSQL przyjmuje domyślnie 100.
- **Osobny limit czasu na wolne połączenie:** jeszcze jedna liczba do zapamiętania. Kolejkę kończy `max_request_seconds`, tak jak każde inne czekanie.
- **Ponowne wysłanie pytania, gdy serwer zamknął połączenie w tej samej chwili:** nie da się odróżnić pytania, którego serwer nie dostał, od takiego, które wykonał, a nie zdążył odpowiedzieć. `insert` mógłby zapisać się dwa razy. Poza tym nowe połączenie wymaga logowania, a to umie tylko biblioteka.

## Przykłady w osobnych repozytoriach (2027-01-01)

`slownie`, `doom` i `tasman` mają własne repozytoria w [sowalang](https://github.com/sowalang), z historią zmian. W `examples/` zostaje to, co uczy języka, i to, czego potrzebują testy kompilatora.

- **`slownie`** to prawdziwa biblioteka, więc pobiera się ją z gita, tak jak każdą inną.
- **`doom` i `tasman`** to całe gry: ponad 2 MB plików i jedna trzecia kodu w przykładach. Kompilator nadal ich pilnuje: CI buduje i testuje je w wersji zapisanej w `sowa.yml`, a test zgodności obu kompilatorów bierze je przez `SOWA_PROJEKTY`.

Odrzucone:

- **Wszystkie przykłady osobno:** zmiana składni dotyczy często kilkunastu przykładów naraz. W jednym repozytorium to jeden PR.
- **Submoduły gita:** kto sklonuje repozytorium bez dodatkowej opcji, zobaczy puste katalogi.
- **Najnowsza wersja gier w CI:** zmiana w grze psułaby PR, który nie ma z nią nic wspólnego.
- **Angielska nazwa dla `slownie` (`in_words`, `spell`):** biblioteka zna tylko polską odmianę, a angielska nazwa obiecywałaby inne języki. Rzeczy znane wszędzie mają nazwy angielskie, dlatego `kwota` to teraz `amount`, a `pakuj` to `pack`.

## Licencja (2027-01-01)

Kompilator, przykłady, biblioteki `iban`, `postgres` i `slownie` i gra `doom` są na licencji MIT. Kod i grafika z cudzych projektów zachowują własne noty w plikach `LICENSE`. Gra `tasman` ma zastrzeżone wszystkie prawa: należą do Marcina i Magdaleny Stefaniak.

- **Koszt:** w każdym zbudowanym programie są kawałki Sowy, a MIT każe dołączać notę do kopii kodu. Kto rozdaje taki program, powinien więc dodać notę z `LICENSE`.
- **Odrzucone: Apache 2.0 z wyjątkiem LLVM.** Zwalnia z tej noty i daje prawo do patentów osób, które dodały kod, ale ma ok. 215 linii zamiast 21 i jest mniej znana.
- **Odrzucone: samo Apache 2.0.** Ma ten sam koszt co MIT, a do tego nie da się go łączyć z programami tylko na GPLv2.

## Komunikaty po angielsku i po polsku (2027-01-01)

Kto trafia na Sowę z sowalang.org albo z GitHuba, zwykle nie zna polskiego, a pierwsze, co widzi po zbudowaniu kompilatora, to jego komunikaty. Dlatego `sowa` pisze domyślnie po angielsku, a po polsku z `--lang pl` albo z `SOWA_LANG=pl`. README jest po angielsku, a polska wersja jest w [README.pl.md](../README.pl.md).

- **Oba teksty stoją obok siebie w kodzie**: `t!("unknown name {}", "nieznana nazwa {}", name)` w Ruście i `Text(en: …, pl: …)` w kompilatorze w Sowie. Kto zmienia komunikat, widzi od razu drugi, a brak jednego z nich to błąd kompilacji.
- **Język wybiera się przy wypisywaniu.** Gotowy program jest w obu językach ten sam co do bajtu, bo ma w sobie oba teksty i sam czyta `SOWA_LANG`.
- **Słowa języka i nazwy z kodu się nie zmieniają**, więc `desc`, `example`, `Money` i `property` wyglądają w obu wersjach tak samo.
- **Kompilator w Sowie zna tylko `--lang`**, bo program w Sowie nie widzi zmiennych środowiskowych.

Odrzucone:

- **Tylko angielski:** program napisany dla polskich użytkowników, np. faktury, pokazywałby im błędy po angielsku, a testy kompilatora trzeba by przepisać.
- **Język z ustawień systemu (`LANG`):** ten sam program dawałby na dwóch komputerach różne wyniki, a agent i CI porównują je dosłownie.
- **Osobne pliki z tłumaczeniami i klucze w kodzie:** przy czytaniu kompilatora nie widać, co zobaczy człowiek, a brakujące tłumaczenie wychodzi dopiero w działaniu.
- **Zamiana gotowych komunikatów na wyjściu:** wzorce musiałyby rozpoznać wstawione nazwy i kod, więc po zmianie polskiego tekstu tłumaczenie po cichu by znikało.
- **Język jako parametr każdej funkcji kompilatora:** dodałby parametr do setek funkcji, a potrzebują go tylko miejsca, które coś wypisują.

## Warunki w typach w `sowa check` (2027-01-01)

`design.md` obiecywał, że kompilator nie przepuści wartości, dla której nie da się udowodnić warunku. W praktyce `sowa check` sprawdzał tylko podstawę typu, więc `discount(200, 150)` przechodziło, a program przerywał się dopiero w tym miejscu. Teraz argumenty, pola rekordów i wyniki sprawdza ten sam solver co `proof`.

| Pytanie | Decyzja | Odrzucone i dlaczego |
|---|---|---|
| wartość na pewno zła | błąd | uwaga: program i tak przerwie się tu za każdym razem, więc nie ma czego przepuszczać |
| nie wiadomo | uwaga, a warunku pilnuje program | błąd, tak jak obiecywał `design.md`: solver nie zna tekstów, `Float` ani danych z bazy, więc poprawny kod trzeba by obudowywać `as … or` z gałęzią, która nigdy się nie wykona |
| kiedy „na pewno” | warunek jest złamany na każdej ścieżce, która dochodzi do tego miejsca | na którejkolwiek ścieżce: solver nie zawsze widzi, że ścieżka jest niemożliwa, więc błąd mógłby stać przy dobrym kodzie |
| pętle | kompilator sam zgaduje, że liczba albo długość rośnie, maleje lub nie jest ujemna, i sprawdza to po obrocie | niezmienniki pisane ręcznie: nowa składnia i więcej do czytania; brak domysłów: uwaga przy każdym liczniku `i = i + 1` |
| wynik bez dowodu | bez uwagi, widać go w `sowa review` | uwaga także w `check`: to samo w dwóch miejscach |
| `tests/` | pominięte | sprawdzanie: test może celowo wołać funkcję ze złą wartością |
| sprawdzenie w programie | zostaje także tam, gdzie dowód jest | usunięcie: pomyłka w solverze trafiłaby na produkcję |
| `pct: Int(pct >= 0)` | błąd z podpowiedzią, że wartość to `value` | druga nazwa tej samej wartości: dwa zapisy jednego warunku; dotąd `check` to przyjmował, a program przerywał się przy każdym wywołaniu |

Kompilator w Sowie nie ma solvera, więc tych błędów i uwag jeszcze nie daje.

## Otwarte pytania

- **Warunek typu, który woła funkcję:** `type Iban = String(checksum_ok(value))` dałby typ, którego nie da się zrobić ze złą sumą kontrolną. Dziś warunek używa tylko funkcji wbudowanych. Czy dopuścić czyste funkcje z tego samego pliku, skoro solver ich nie rozumie, a czytelnik musiałby zajrzeć do ich opisu?
- **`Tcp` i PostgreSQL:** czy dopuścić połączenie bez TLS z serwerem w sieci prywatnej albo w Dockerze (dziś trzeba mu dać certyfikat)? Jak zapisać transakcję, w której następne zapytanie zależy od wyniku poprzedniego? Czy liczbę połączeń serwera (10) trzeba ustawiać w `sowa.toml`, np. gdy z jednej bazy korzysta kilkanaście programów?
- **Katalogi:** czy `src/` i `impl/` z tymi samymi nazwami plików nie mylą się w edytorze? Wariant: `spec/` i `impl/`. Kompilator już to umie (`src = "spec"` w `[project]`), chodzi o domyślną nazwę. Czy `sowa review` ma rozpoznawać przeniesioną funkcję?
- **Bloki:** wcięcia (jak w przykładach), `{ }` czy `do ... end`? W rozmowie pojawiały się wszystkie trzy.
- **Błędy:** tylko typowane warianty (`InvalidDiscount`) czy także `error("tekst")`? Przykłady używają wariantów, bo tak działa `match`.
- **Uprawnienia:** czy wbudowane (`Db`, `DbRead`, `Clock`, `Random`, `Log`, `Http`, `Tcp`, `Server`, `Files`, `ExecutableFiles`, `Terminal`, `Window`, `Speaker`, `Threads`) wystarczą? Czy można tworzyć własne, np. zawężając `Http` do jednej ścieżki? Pełna lista operacji (`clock.today()`, `log.write(...)`, `db.transaction(...)`)? Kolejne pytania w [specification.md](specification.md#otwarte-pytania).
- **`[resources]` w `sowa.toml`:** jak podać sekrety, np. hasło do bazy albo token do ksef.pl? W fakturownia_web jest szkic `token_env = "KSEF_TOKEN"`. Czy runtime ma ukrywać sekret przed kodem (kod dostaje `Http` z tokenem, ale nie widzi tokenu)?
- **`[resources.test]`:**
  - schemat bazy w pamięci: skąd wiadomo, jakie są tabele, i czy te same migracje co na produkcji?
  - serwery ze stanem, np. ksef.pl, które za drugim razem odpowiadają inaczej: atrapa jako `fn(HttpRequest, state) -> (HttpResponse, state)`?
  - czy przykład może zmienić zegar w trakcie, np. „po 30 dniach faktura jest przeterminowana”?
- **Zatwierdzanie:** pytania w [approval.md](approval.md#otwarte-pytania).
- **Weryfikacja:** co sprawdzać statycznie, a co w runtime? Dla argumentów, pól i wyników [rozstrzygnięte](#warunki-w-typach-w-sowa-check-2027-01-01): `if input >= 0 && input <= 100` wystarczy. Otwarte zostaje, czy projekt może zażądać błędu zamiast uwagi, gdy nie wiadomo.
- **`value` w typach złożonych:** jak zapisać warunek na polu wewnątrz typu z warunkiem, np. `Order(value.items: List(len(value) > 0))`? Który `value` jest który?
- **Liczby:**
  - ile miejsc ma dzielenie i kiedy zaokrągla się `total * pct / 100`? Dziś `/` na `Money` liczy z 20 miejscami, a zaokrągla dopiero `round`.
- **Duże pliki binarne:** `files.chunks` kończy kawałek po `\n`. Plik binarny bez tego bajtu jest więc jednym dużym kawałkiem. Czy potrzebne są też kawałki o stałej długości?
- **Uprawnienia w długich łańcuchach wywołań:** czy przekazywanie `db` przez kilka warstw nie zaśmieci sygnatur na tyle, że agent zacznie dawać `Db` wszędzie „na zapas”? Może ostrzeżenie o nieużywanym uprawnieniu.
- **Warunki wyniku sprawdzane w runtime:** czy niespełniony warunek na produkcji ma przerywać program, czy tylko logować?
- **`property` dla złożonych typów:** jak generować dane dla rekordów z warunkami na polach, np. `Invoice(value.status == Issued)`?
- **Granice dowodzenia:** czy ograniczyć warunki do arytmetyki liniowej? Dziś solver rozumie też `total * pct / 100`, a wymóg dowodu to [linia `proof`](#proof-trzeci-rodzaj-sprawdzenia-2026-12-30). Otwarte zostają pętle: czy da się z nich wyciągnąć więcej bez pisania niezmienników?
- **`or` z wartością domyślną:** czy `input as Percent or 0` nie połyka po cichu błędnych danych? Może dopuszczać tylko `return` i blok.
- **Wartości limitów:** czy 3 linie `desc`, 3 przykłady i 5 linii na przykład to dobre wartości domyślne? Sprawdzić na większym kodzie.
- **`docs.lock`:** jaki ostateczny format? Zatwierdzanie opisane w [approval.md](approval.md), tam też kolejne otwarte pytania.
- **Renderowanie `{Percent}`:** w jakim języku (polski, angielski)? Skąd brać tłumaczenia? Jak wyrenderować warunek z wywołaniem funkcji, np. `{Nip}` z `nip_checksum_ok(value)`? Może wtedy brać `desc` typu.
- **Z przykładowego projektu [invoices](../examples/invoices/):**
  - typy z polami: `type Line` z polami w bloku z wcięciem?
  - generyki: `List<Line>`? Jak łączą się z warunkami (`List<Line>(len(value) > 0)`)?
  - argumenty nazwane: `Line(name: "A", quantity: 1)`, czy obowiązkowe?
  - kopia z jednym zmienionym polem: `invoice with status: Paid`? Rozstrzygnięte: wartość pola to całe wyrażenie do przecinka, więc `p with ok: p.n >= 0` znaczy `p with ok: (p.n >= 0)`.
  - moduły: czy wszystkie pliki w `src/` to jedna przestrzeń nazw (jak pakiet w Go), czy potrzebne są importy? Rozstrzygnięte: pliki wprost w `src/` to jedna przestrzeń nazw, a rzeczy z katalogu i z biblioteki używa się z jego nazwą, bez importów ([katalogi](#katalogi-w-src-2026-12-29), [libraries.md](libraries.md)).
  - transakcje: operacja na `Db` z lambdą (`db.transaction(tx => ...)`) czy osobna konstrukcja? Rozstrzygnięte: operacja z lambdą ([Baza](design.md#baza)).
  - manifest projektu: `sowa.toml`, jakie pola?
  - łamanie długich sygnatur i `example` na kilka linii.
  - nagłówek pliku: hash obejmuje sygnatury całego pliku, więc ostrzeżenie o nieaktualnym opisie pojawi się przy każdej zmianie w pliku. Czy to nie za często? Może tylko zmiana uprawnień?
- **Specyfikacja i kod** (zob. [specification.md](specification.md#otwarte-pytania)):
  - jakie uprawnienia dostają biblioteki w Ruście, które łączą się z siecią albo bazą? Sam zapis rozstrzygnięty: [Biblioteki w Ruście](#biblioteki-w-ruście-2026-12-31),
  - `Secret` / `Pii` dla danych wrażliwych: typ opakowujący czy etykieta na polu?
  - zasoby dla bazy: `Db` zawężony do jednej tabeli?
  - czy `impl/` musi powtarzać sygnatury, czy wystarczy sama nazwa funkcji?
- **Kompilacja:** własny generator kodu (`--native`) działa na macOS z procesorem ARM. Po czym poznać, że może być domyślny? Co następne: Linux na ARM (ten sam zapis rozkazów, inny format pliku), czy x86-64 (nowy zapis rozkazów)? Czy liczenie referencji wystarczy przy bibliotekach spoza Sowy, które mogą tworzyć cykle? Jaki domyślny limit pracy solvera? [Kompilator w Sowie](../compiler-sowa/docs/compiler.md) już buduje sam siebie. Kiedy ma się stać głównym? Dopóki są dwa, każda zmiana w języku wymaga poprawki w obu. Runtime zostaje w Ruście, więc rustc jest potrzebny do zbudowania `sowa`, ale nie do kompilacji programów. Czy etap 0 w Ruście utrzymywać dalej, np. do bootstrapu na nowej platformie?
- **Ciche kopiowanie:** czy `sowa check` ma uwagę, gdy zmiana listy, słownika albo rekordu w pętli kopiuje całość, bo ktoś jeszcze trzyma starą wartość? W kompilatorze w Sowie to główny powód wolnych miejsc, a z kodu tego nie widać. Kompilator już wie, który odczyt jest ostatni, więc może to wypisać. Trudność: uwaga ma się pojawiać tylko tam, gdzie kopia naprawdę kosztuje.
- **`match` na liście z błędem:** wynik `List<Task> | DbError` nie ma wzorca dla listy (`List<Task> tasks =>`), więc trzeba użyć `try` albo `as List<Task> or …`. Dodać taki wzorzec?
- **`%XX` w ścieżce:** `segments` zostawia `%20`, więc nazwy ze spacją albo polskimi znakami trzeba rozwinąć samemu. Propozycja: `segments` rozwija `%XX` w każdej części po podzieleniu ścieżki.
- **Aplikacja webowa:** co zostało z [próby](#aplikacja-webowa): logowanie (w języku jest już wszystko, czego potrzebuje), filtr i sortowanie po stronie bazy, przesyłanie plików i `Bytes` w odpowiedzi, np. PDF.
- **Kod użytkowników:** czy kompilacja cudzego kodu Sowy na serwerze albo do WASM to osobny tryb kompilatora (bez `main`, bez `[resources]`, z limitami)? Czy pierwszy backend (TS) wystarczy do czasu WASM? Jakie domyślne limity fuel i pamięci? Czy użytkownik widzi błędy kompilatora po polsku? Zob. [Kod użytkowników](#kod-użytkowników).
- **Z przykładu [ttfx_decrypt](../examples/ttfx_decrypt/)** (propozycje, kompilator już je obsługuje; szczegóły w [README](../examples/ttfx_decrypt/README.md#propozycje-do-decyzji)):
  - `while warunek` z blokiem: przyjąć, czy wystarczy `for` po zakresie i rekurencja?
  - `Random` z `int(min, max)` i `choice(lista)`, ziarno z `seed` albo `seed_env`. Bez ziarna losuje system, a nie zegar: z przybliżonej chwili startu dałoby się odtworzyć wszystkie liczby (2027-01-01).
  - `terminal.exit(code)`: czy kod wyjścia ma raczej wynikać z wyniku `main`?
  - wbudowane `at`, `join`, `split`, `chars`, `char`: nazwy i czy `at` poza listą to błąd programu, czy `Option`?
  - pauza, żeby tempo animacji ustawiać w Sowie. Rozstrzygnięte: [`clock.sleep(ms)`](design.md#pauza-clocksleep).
- **Komentarze:** `//` czy `--`? (Nie `#`.)
