# Biblioteki

Biblioteka to kod w Sowie, którego używa kilka aplikacji. Ten opis mówi, jak ją zrobić, jak jej użyć i co człowiek przy tym zatwierdza. Na razie działa najprostsza wersja: biblioteka leży w katalogu obok aplikacji i ma tylko czyste funkcje. Reszta jest w [planie](#plan).

Przykład: biblioteka [slownie](../examples/slownie/) zapisuje kwotę słownie, a program [kwota](../examples/kwota/) jej używa.

## Jak użyć

Aplikacja wymienia bibliotekę w `sowa.toml`:

```toml
[libraries]
slownie = { path = "../slownie" }
```

i woła jej funkcje z nazwą biblioteki:

```
fn summary(total: Money(α >= 0 && α <= 999999999)) -> String
  return "Do zapłaty: " + to_string(total) + " zł (słownie: " + slownie.amount(total) + ")"
```

Nie ma `import`. Skąd jest funkcja, widać w miejscu wywołania. `path` liczy się od katalogu z `sowa.toml` aplikacji.

## Jak zrobić

Biblioteka to zwykły projekt Sowy bez funkcji `main` i bez `[resources]`:

```
slownie/
  sowa.toml            # [project] name = "slownie"
  src/slownie.sowa     # publiczne funkcje: sygnatury, desc, example
  impl/slownie.sowa    # ciała i funkcje pomocnicze
```

- **Publiczny jest jeden plik: `src/<nazwa>.sowa`.** Kto chce wiedzieć, co biblioteka umie, czyta tylko jego. Funkcje z innych plików w `src/` i z `impl/` są wewnętrzne i aplikacja ich nie zawoła.
- **Nazwa** z `[project]` musi być taka sama jak w `[libraries]` aplikacji. Składa się z małych liter a-z, cyfr i `_`, bo stoi w kodzie przed kropką.
- **`sowa check` i `sowa test`** działają w katalogu biblioteki jak w każdym projekcie. `sowa run` i `sowa build` kończą się błędem, bo nie ma programu do uruchomienia.

## Co sprawdza kompilator

- `sowa check`, `test`, `run` i `build` w aplikacji najpierw sprawdzają każdą bibliotekę. Błąd w niej ma ścieżkę od aplikacji: `../slownie/impl/slownie.sowa:12`.
- Warunki w sygnaturze biblioteki obowiązują na granicy: `slownie.amount(-1)` przerywa program tak samo jak własna funkcja.
- Funkcja wewnętrzna albo nieznana to błąd kompilacji. Przy nieznanej komunikat podaje, jakie funkcje są publiczne.
- Zmienna, parametr ani parametr lambdy nie może nazywać się jak biblioteka.
- Funkcja aplikacji nie może zasłonić funkcji wbudowanej, której używa biblioteka. Inaczej aplikacja po cichu zmieniłaby jej działanie. Poza tym nazwy z aplikacji i z biblioteki nie kolidują.
- Przykłady biblioteki uruchamia `sowa test` w jej katalogu, a nie w aplikacji. Testy mutacyjne aplikacji też pomijają jej kod.

## Uprawnienia

Biblioteka nie ma zasobów, więc sama nie dostanie sieci, bazy ani zegara. Dziś nie może też wziąć uprawnienia w parametrze. Wszystkie jej funkcje są czyste: mogą źle policzyć, ale niczego nie wyślą ani nie zapiszą.

## Zatwierdzanie

`[libraries]` stoi w `sowa.toml`, czyli pod CODEOWNERS. Nowa albo zmieniona biblioteka jest w `sowa review` na górze listy, przy uprawnieniach:

```
  [1] uprawnienie     slownie    sowa.toml:7       nowa biblioteka ../slownie
```

Biblioteka ma własną specyfikację i zatwierdza się ją osobno: `sowa review --base main` w jej katalogu.

**Ograniczenie:** `sowa review` i `sowa check --ci` w aplikacji nie patrzą na zmiany w plikach biblioteki. Zmiana w `../slownie/src/` nie unieważnia zatwierdzenia aplikacji. Dlatego `src/` i `sowa.toml` biblioteki powinny mieć właściciela w CODEOWNERS, a CI powinno uruchamiać `sowa check --ci` i `sowa test` także w jej katalogu.

## Czego jeszcze nie ma

`sowa check` zgłasza błąd, gdy biblioteka:

- definiuje typ. Sygnatury używają więc typów wbudowanych, także z warunkiem: `Int(α >= 0)`,
- bierze uprawnienie w parametrze,
- używa innej biblioteki.

Biblioteka nie działa też z `--bun`, a odnośnik `{slownie.amount}` w dokumentacji nie jest rozpoznawany.

## Plan

W tej kolejności. Nic z tej listy jeszcze nie działa.

1. **Typy w bibliotece:** `slownie.Currency` w sygnaturach i w `match`.
2. **Uprawnienia w parametrach:** najpierw `Http` i `Clock`. Aplikacja przekazuje swój zasób, więc widać, dokąd biblioteka się łączy. `Db` dopiero wtedy, gdy da się je zawęzić do wybranych tabel.
3. **Biblioteki z gita:** `{ git = "...", version = "1.2.0", hash = "..." }`. Źródła trafiają do `libs/` w repozytorium aplikacji, więc budowanie nie potrzebuje sieci, a zmiana w bibliotece jest w diffie.
4. **`sowa update`:** przed zmianą wersji uruchamia publiczne przykłady starej wersji na nowym kodzie i pokazuje różnicę w specyfikacji. Osobna kategoria w `sowa review` pokaże zmiany, które psują aplikację, np. ostrzejszy warunek parametru.
5. **Biblioteki używające bibliotek:** aplikacja wymienia wszystkie, także pośrednie, każdą w jednej wersji.

Nie ma w planie publicznego rejestru pakietów. Powody i inne odrzucone warianty są w [przemyslenia.md](przemyslenia.md#biblioteki-2026-12-27).
