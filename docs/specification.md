# Specyfikacja i kod: człowiek zatwierdza specyfikację, agent pisze kod

Agent pisze szybciej, niż człowiek czyta. Przy dużych zmianach „człowiek czyta i zatwierdza” zamienia się w zatwierdzanie bez czytania. Dlatego w Sowie człowiek nie czyta kodu, tylko zatwierdza specyfikację, i to wtedy, gdy całość już działa:

| | |
|---|---|
| co czyta człowiek | specyfikację: typy, sygnatury z uprawnieniami, warunki wyniku, `desc`, `doc`, `why`, `example`, `property`, `proof`, dokumentację |
| kiedy | raz, gdy PR jest gotowy i testy przechodzą (zob. [Zatwierdzenie na końcu](#zatwierdzenie-na-końcu)) |
| układ plików | `src/` ze specyfikacją, `impl/` z ciałami funkcji, `tests/` z dalszymi testami |
| co chroni CODEOWNERS | `src/`, `docs/`, `sowa.toml`, `docs.lock` |
| co pilnuje ciał funkcji | kompilator, uprawnienia, testy, których agent nie może osłabić, i runtime |

Nie ma trybów ani ustawień. Kod wybranego modułu można czytać, ale to decyzja w CODEOWNERS, a nie w `sowa.toml` (zob. [Czytanie kodu](#czytanie-kodu)).

## Układ plików

Plik w `src/` to specyfikacja modułu. Są w nim typy, sygnatury, dokumentacja i przykłady, a nie ma ciał funkcji:

```
// src/invoice.sowa
fn totals(lines: List<Line>(len(value) > 0), discount: Percent) -> Totals(value.gross == value.net + value.vat)
  desc Sumy netto, VAT i brutto dla całej faktury.
  doc user/invoices.md#sumy-i-zaokrąglenia
  why decisions/001-vat-on-rate-total.md

  example totals([Line(name: "Usługa", quantity: 1, unit_net: 100, vat: Vat23)], 0)
    == Totals(net: 100, vat: 23, gross: 123)
  property totals(lines, discount).net <= totals(lines, 0).net
```

Plik o tej samej nazwie w `impl/`, z rozszerzeniem `.impl.sowa`, zawiera ciała. Powtarza linię `fn`, żeby dało się go czytać bez skakania między plikami, ale nie powtarza dokumentacji:

```
// impl/invoice.impl.sowa
fn totals(lines: List<Line>(len(value) > 0), discount: Percent) -> Totals(value.gross == value.net + value.vat)
  var net = 0
  var vat = 0
  for rate in distinct(lines.map(l => l.vat))
    ...
  return Totals(net: net, vat: vat, gross: net + vat)
```

Reguły:

- Sygnatura w `impl/` musi być identyczna jak w `src/`. Zmiana sygnatury w samym `impl/` to błąd kompilacji, więc agent musi zmienić też `src/`, a to wymaga zgody człowieka.
- `impl/` może mieć własne funkcje pomocnicze i typy. Są prywatne: spoza modułu widać tylko to, co jest w `src/`.
- Funkcja pomocnicza może mieć uprawnienie w parametrze, ale dostanie je tylko od funkcji z `src/`, która je ma. Moduł, w którego `src/` nie ma uprawnień, jest w całości czysty.
- Większy program ma katalogi: `src/sales/orders.sowa` i `impl/sales/orders.impl.sowa`. Z reszty programu pisze się `sales.total(x)` ([design.md](design.md#katalogi-w-src)).
- `example`, `property` i `proof` w `impl/` to własne testy agenta. Uruchamiają się, ale nie są specyfikacją i nie wymagają zgody.
- W `src/` stoją przykłady, które tłumaczą funkcję. Dalsze przypadki, scenariusze z kilku kroków i testy całego programu leżą w `tests/` ([design.md](design.md#testy-w-tests)). Człowiek ich nie czyta, ale zmiana albo usunięcie testu wymaga jego zgody.

## Zatwierdzenie na końcu

Specyfikacja zatwierdzana przed kodem kosztuje dwa razy: człowiek czyta pomysł, który nie wiadomo, czy zadziała, a w trakcie implementacji i tak coś się zmienia. Dlatego agent najpierw buduje, a człowiek zatwierdza raz, gdy całość działa:

1. Agent w jednym PR zmienia `src/`, `impl/` i `docs/`, aż testy przejdą. Specyfikacja zmienia się razem z kodem i nikt jej po drodze nie zatwierdza.
2. CI wkleja do PR wynik `sowa review --base main`. Człowiek sprawdza, że program działa, czyta listę zmian w znaczeniu i zatwierdza PR.
3. Po zatwierdzeniu agent może jeszcze poprawiać `impl/` i dopisywać testy w `tests/`. `sowa check --ci` sprawdza, czy od zatwierdzonego commitu nie zmienił się żaden plik z właścicielem w CODEOWNERS. Jeśli się zmienił, trzeba zatwierdzić jeszcze raz.

Zatwierdzanie gotowego kodu ma jedną pułapkę: specyfikacja jest już dopasowana do kodu, a agent mógł poluzować warunek, żeby test przeszedł. Tę pułapkę rozbraja `sowa review`. Porównuje z `main`, a nie z poprzednią wersją w PR, i każde osłabienie oraz każdy usunięty test stawia na górze, z kontrprzykładem. Człowiek nie musi śledzić, co działo się w PR. Widzi wynik netto. Szczegóły: [approval.md](approval.md#zatwierdzenie-na-końcu).

## Co zatwierdza człowiek

Tylko to, co leży w `src/`, `docs/`, `sowa.toml` i `docs.lock`, czyli wszystko poza ciałami funkcji:

- typy i warunki na nich, także warunki wyniku,
- sygnatury, razem z uprawnieniami, np. `mail: Mailer`,
- `desc`, `doc`, `why`,
- `example`, `property` i `proof` w `src/` oraz bloki `sowa` w `.md`, czyli testy, które agent musi spełnić,
- zasoby w `sowa.toml`, np. adres serwera pocztowego.

`sowa review` pokazuje zmiany w znaczeniu, uporządkowane od najbardziej ryzykownych, a nie w kolejności plików:

```
$ sowa review --base main

Specyfikacja (src/, docs/, sowa.toml): 5 zmian

  [1] uprawnienie     send_reminder  src/sending.sowa:24   nowa funkcja z Mailer (mail: smtp.firma.pl:587)
  [2] osłabienie      Percent        src/types.sowa:5      value <= 100  →  value <= 1000
                                                           dopuszcza np. 101
  [3] usunięty test   totals         src/invoice.sowa:50   property totals(lines, discount).net <= totals(lines, 0).net
  [4] rozszerzenie    read_nip       src/types.sowa:24     parametr: String(len(value) <= 20)  →  String
  [5] zwykłe          line_net       src/invoice.sowa:38   nowy example

Kod (impl/): 3 pliki, 120 linii, nie wymaga przeglądu.
  warunki wyniku: 3 udowodnione, 1 sprawdzany w runtime (format_number)
  testy: 14 przykładów, 3 właściwości na 300 generowanych danych
  mutacje wykryte przez testy: 41 z 44
```

Osłabienie rozpoznaje solver i pokazuje kontrprzykład. Gdy solver nie umie rozstrzygnąć, zmiana i tak trafia do osłabień. Kategorie i ich kolejność: [design.md](design.md#sowa-review).

## Izolacja kodu

Kod w `impl/` jest odizolowany na trzech poziomach:

1. **W repozytorium.** `impl/` nie ma właściciela w CODEOWNERS, więc zmiany w nim nie wymagają zgody człowieka. W PR jest domyślnie zwinięty (`linguist-generated` w `.gitattributes`), żeby recenzent widział tylko specyfikację.
2. **W kompilatorze.** Kod w `impl/` nie wyjdzie poza specyfikację: nie dostanie uprawnienia, którego nie ma w sygnaturze, nie doda wariantu błędu, nie osłabi warunku i nie wywoła kodu spoza Sowy. Uprawnienia nie da się utworzyć w kodzie, więc jedyne, jakie istnieją, to te z `[resources]` w `sowa.toml`. Kod spoza Sowy może być tylko w bibliotece z wpisem `rust = "…"` w `sowa.toml`, więc każda taka furtka jest zatwierdzana, a `sowa check` przypomina o niej za każdym razem ([libraries.md](libraries.md#kod-w-ruście)).
3. **W runtime.** `sowa run` uruchamia skompilowany program z uprawnieniami wziętymi z `[resources]`. Przy kompilacji do TypeScriptu i uruchamianiu w Deno: `--allow-net=smtp.firma.pl:587,localhost:5432` i nic więcej. To druga linia obrony, na wypadek błędu w kompilatorze.

Wyjątkiem są pliki strony z pola `static` ([design.md](design.md#serwer)). Leżą w `impl/`, ale skrypty wykonuje przeglądarka, a tam uprawnienia nie sięgają. Dlatego `sowa review` wymienia te pliki z nazwy, gdy się zmienią. Tak samo wymienia zmienione pliki, które `Files` ma wbudowane w program.

## Co blokuje zagrożenia w nieczytanym kodzie

| Zagrożenie | Co to blokuje |
|---|---|
| kod robi coś poza liczeniem | uprawnienia: bez `Db`, `Mailer` czy `Clock` w parametrach nie ma czym tego zrobić |
| kod wysyła dane nie tam, gdzie trzeba | uprawnienia z zasobem: każdy `Mailer` to serwer z `sowa.toml`, adresu nie da się podać w kodzie |
| prywatna funkcja w `impl/` po cichu używa zasobu | `only` przy zasobie: jego metodę wolno wywołać tylko w podanych modułach ([approval.md](approval.md#gdzie-wolno-używać-zasobu-only)) |
| wyciek danych wrażliwych | [`Secret`](design.md#tekst-którego-nie-pokazuje-opis-błędu-secret) ukrywa tekst w opisie błędu. Typ, którego nie da się wysłać ani zalogować poza funkcjami z `src/`, jest do ustalenia |
| furtka: kod spoza Sowy, `eval`, refleksja | brak w języku; kod w Ruście tylko w bibliotece z wpisem `rust = "…"`, z ostrzeżeniem przy każdym `sowa check` i z `rust.` przed każdym wywołaniem. Co ten kod robi, tego nic nie blokuje |
| nowa biblioteka | `[libraries]` w `sowa.toml`, pod CODEOWNERS i na górze `sowa review`; biblioteka w Sowie nie ma zasobów, a uprawnienie dostaje tylko w parametrze, od aplikacji ([libraries.md](libraries.md)) |
| operacje nieodwracalne | `Db` w sygnaturze i na górze `sowa review`; funkcja, która tylko czyta, ma `DbRead`. Osobne `DbDelete` odrzucone, bo `save` też nadpisuje bezpowrotnie ([rationale.md](rationale.md#inne-decyzje)) |
| kod liczy źle | typy z warunkami, warunki wyniku, `example`, `property` i `proof` w `src/`, których agent nie może osłabić; dane generowane z typów i mutacje |
| agent dopasowuje specyfikację do kodu | `sowa review` porównuje z `main` i stawia osłabienia z kontrprzykładem na górze; check wykrywa zmianę specyfikacji po zatwierdzeniu |

## Uprawnienia z zasobem

`effects Net` pozwalałoby wysłać cokolwiek dokądkolwiek. W Sowie funkcja dostaje uprawnienie do jednego zasobu:

```
fn send_invoice(invoice: Invoice, mail: Mailer) -> Sent | SendError
```

```toml
[resources]
mail = { type = "Mailer", server = "smtp.firma.pl:587" }
```

Uprawnienia nie da się utworzyć w kodzie, więc każdy `Mailer` w programie pochodzi od `main`, który dostaje go od runtime według `[resources]`. `mail.send(to, subject, body)` nie przyjmuje adresu serwera. Funkcji w rodzaju `http_post("https://gdzies.com", invoice)` nie ma, a `Http` jest przypięty do jednego adresu z `sowa.toml`. Człowiek zatwierdza raz: „faktury wolno wysyłać przez smtp.firma.pl”.

Reguły uprawnień: [design.md](design.md#uprawnienia).

## Specyfikacja, której agent nie osłabi

Jeśli agent pisze i kod, i testy, testy niczego nie dowodzą: agent może poprawić test, żeby przeszedł. Tu `example`, `property` i `proof` w `src/` oraz bloki `sowa` w `.md` są częścią specyfikacji, więc ich zmiana albo usunięcie wymaga zgody. Tak samo test, który raz trafił do `tests/`. Agent może tam dopisywać nowe, a robocze trzyma w `impl/`.

Sam `example` to słaba specyfikacja: sprawdza jeden przypadek, a kod można do niego dopasować. Dlatego specyfikacja ma cztery poziomy:

- **warunek wyniku**, np. `-> Totals(value.gross == value.net + value.vat)`: kompilator próbuje go udowodnić, a jeśli nie umie, sprawdza go w runtime; `sowa test` sprawdza go też na losowych danych,
- **`proof`**, np. `proof apply_discount(price, 0) == price`: warunek dla wszystkich danych; gdy kompilator go nie udowodni, `sowa check` kończy się błędem ([jak to działa](design.md#dowody-proof)),
- **`property`**, np. `property totals(lines, discount).net <= totals(lines, 0).net`: warunek dla dowolnych danych, sprawdzany na danych generowanych z typów,
- **`example`**: jeden konkretny przypadek, najłatwiejszy do przeczytania.

Do tego `sowa test`:

- **generuje dane z typów z warunkami**, np. dla `Percent`: 0, 25, 100 i losowe, i sprawdza na nich `property`, `proof` i warunki wyniku,
- **sprawdza testy mutacjami**: zmienia kod w `impl/` (np. `-` na `+`, `<` na `<=`) i sprawdza, czy któryś test to wykrywa. Wynik, np. „mutacje wykryte 41 z 44”, człowiek widzi w `sowa review` zamiast kodu. Niewykryte mutacje `sowa ask` zamienia na [pytania do człowieka](approval.md#sowa-ask-pytania-o-luki).

## Czego to nie załatwi

Błędów w logice, których specyfikacja nie opisuje, np. kto może oznaczyć fakturę jako zapłaconą. Człowiek ufa specyfikacji: jeśli ona ma dziurę, kod też ją ma. Rzeczy krytyczne trzeba wynosić do typów, np. `Invoice(value.owner == user.id)`, bo wtedy sprawdza je kompilator. Moduły, w których to nie wystarcza, można czytać (zob. niżej).

## Czytanie kodu

Kod wybranego modułu czyta się tak samo jak specyfikację, przez CODEOWNERS. Wystarczy dopisać plik:

```
# .github/CODEOWNERS
impl/numbering.impl.sowa     @marcin
```

```
# .gitattributes
impl/numbering.impl.sowa     -linguist-generated
```

Plik trafia wtedy pod ochronę i nie jest zwinięty w PR. Check z [Zatwierdzenia na końcu](#zatwierdzenie-na-końcu) obejmuje wszystkie pliki z właścicielem w CODEOWNERS, więc zmiana w `impl/numbering.impl.sowa` po zatwierdzeniu też wymaga ponownej zgody. W projekcie invoices tak czyta się numerację, bo numeracja bez luk to wymóg prawny, a jej poprawności nie da się wyrazić samym typem.

`sowa.toml` nic o tym nie wie. Nie ma trybu „cały projekt czytany”: kto chce czytać cały kod, dopisuje `impl/` do CODEOWNERS.

## Jak to robią inni

- **Ada** (`.ads` i `.adb`), **OCaml** (`.mli` i `.ml`), pliki nagłówkowe w C: specyfikacja modułu osobno od implementacji. Stąd układ `src/` i `impl/`, ale tam chodzi o kompilację i widoczność, a nie o to, kto co zatwierdza.
- **SPARK** (podzbiór Ady): kontrakty w specyfikacji, dowód, że ciało je spełnia. To najbliżej idei „zatwierdzasz specyfikację, a kompilator pilnuje reszty”.
- **Obiekty uprawnień** (E, [Pony](https://www.ponylang.io), [Austral](https://austral-lang.org), WASI): funkcja może zrobić tylko to, na co pozwalają wartości, które dostała. Stąd uprawnienia w parametrach.
- **Deno** (`--allow-net=host`): uprawnienia w runtime dla całego procesu. Sowa używa ich jako drugiej linii obrony.
- **Testy mutacyjne** ([Stryker](https://stryker-mutator.io), [PIT](https://pitest.org)) i **testy właściwości** (QuickCheck, [Hypothesis](https://hypothesis.works)): sprawdzanie, czy testy są dość mocne, i generowanie danych.
- **Śledzenie przepływu danych** (Jif, analiza taint): etykiety na danych wrażliwych. Stąd pomysł na `Secret` / `Pii`.

## Otwarte pytania

- Jakie uprawnienia mają dostawać [biblioteki w Ruście](libraries.md#kod-w-ruście), które z założenia łączą się z siecią albo bazą?
- Mocniejszy `Secret` / `Pii`, którego nie da się wysłać ani zalogować: typ opakowujący czy etykieta na polu? Które funkcje mogą je „odpakować”? Dziś `Secret` ukrywa tekst tylko w opisie błędu.
- Uprawnienia węższe niż baza: `Db(invoices)`, czyli tabela jako zasób?
- Czy `sowa check` ma wymagać minimalnego wyniku mutacji dla modułów, których nikt nie czyta?
- Czy ciała w `impl/` powinny w ogóle trafiać do repozytorium, czy mogą być generowane od nowa ze specyfikacji?
- Porównanie warunków solverem: jak często kończy się „nie udało się porównać” na prawdziwym kodzie? Jeśli za często, lista osłabień straci wartość.
