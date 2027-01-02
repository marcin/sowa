# Opis PR w Sowie

Zwykły PR pokazuje zmienione linie, a to, co z nich wynika, człowiek musi zgadnąć. Sowa umie to powiedzieć sama: czy kod dostał nowe uprawnienie, czy warunek jest luźniejszy, czy ubył test i dla jakich danych wynik jest inny. PR w projekcie i w bibliotece w Sowie ma to pokazywać, żeby człowiek zatwierdzał zmianę bez czytania kodu w `impl/`.

Zasady dotyczą projektów z `examples/`, bibliotek z [github.com/sowalang](https://github.com/sowalang) i każdego innego projektu w Sowie.

## Układ

1. **Po co jest zmiana**, w jednym albo dwóch zdaniach. Przy poprawce błędu najlepiej tabela: dane, było, jest.
2. **Do przejrzenia**: tylko to, o czym decyduje człowiek (niżej).
3. **Co się zmieniło**, z punktu widzenia kogoś, kto używa programu albo biblioteki.
4. **Wynik Sowy**: dosłowny wynik poleceń.
5. **Sprawdzone poza Sową**, np. pomiary i próby na prawdziwych danych. Tylko gdy były.

Sekcji bez treści się nie pisze, także „bez zmian” i „nie dotyczy”.

## Do przejrzenia

| Co | Co napisać |
|---|---|
| nowe uprawnienie, zasób albo limit | po co jest potrzebne i co kod z nim robi |
| [dane w bazie](approval.md#dane-w-bazie), które nie pasują do nowego typu | co zamienia stare wartości i kiedy się uruchamia, a gdy nic, to dlaczego nie trzeba |
| osłabienie, usunięty albo zmieniony test | dlaczego nie dało się inaczej |
| inny wynik dla tych samych danych | czy tak miało być |
| zmiana w `src/` | co funkcja obiecuje teraz, a czego nie obiecywała |
| „psuje aplikacje” (w [bibliotece](libraries.md#numer-wersji)) | co musi zmienić aplikacja i dlaczego nie dało się inaczej |
| nowa [funkcja tylko do testów](design.md#funkcje-tylko-do-testów), np. atrapa serwera | jak się nazywa i w którym jest pliku |
| opisy, które `sowa check` zgłasza jako nieprzejrzane | ich lista |
| pytania z [`sowa ask`](approval.md#sowa-ask-pytania-o-luki) | dane i obecny wynik, bez własnej odpowiedzi |

Pozycje z raportu `sowa review` podawaj z ich numerem, np. „[2] `Percent` do 1000, bo…”. Każde uprawnienie, osłabienie, usunięty test i wiersz „dane w bazie” z raportu musi mieć tu swoje zdanie.

## Wynik Sowy

````markdown
## Wynik Sowy

```
$ sowa check
search: w porządku (1 plik .sowa, 1 plik .impl.sowa, 1 plik .test.sowa, 0 plików w docs/)

$ sowa test --release
Wszystkie testy przechodzą (26): przykłady: 12, …

$ sowa review --base main
Specyfikacja (src/, docs/, tests/, sowa.toml): 2 zmiany

  [1] zwykłe          find  src/search.sowa:32          zmieniony desc
  [2] zwykłe          test  tests/search.test.sowa:52   3 nowe testy
…
```
````

- **Wklejaj dosłownie**, z poleceniem w pierwszej linii. Nie streszczaj i nie wycinaj linii, które wyglądają źle. Wielokropki wyżej skracają tylko ten przykład.
- **Cały wynik w jednym języku.** Domyślnie Sowa pisze po angielsku. Gdy opis PR jest po polsku, ustaw `SOWA_LANG=pl`, tak jak w przykładzie wyżej.
- **Wynik jest z ostatniego commitu w PR.** Po zmianie w kodzie, testach albo specyfikacji uruchom polecenia jeszcze raz i popraw opis.
- **Gdy coś nie przechodzi**, PR zostaje szkicem, a w opisie jest treść błędu.
- **Gdy CI samo dodaje komentarz z `sowa review`**, tak jak w tym repozytorium dla `examples/` i `tools/`, nie wklejaj raportu drugi raz. Wystarczą `check` i `test`.
- **Raport dłuższy niż ok. 60 linii** włóż w `<details>`. Uprawnienia i osłabienia są i tak wyżej, w „Do przejrzenia”.
- **„Bez różnic na losowych danych” to nie dowód.** Jeśli wiesz, dla jakich danych wynik się zmienił, napisz to pod raportem.

### Mutacje

Przed oddaniem PR uruchom `sowa review --base main --mutate`. Lista obejmuje całe zmienione pliki, więc zwykle są na niej także stare luki. Liczą się tylko mutacje w liniach zmienionych w tym PR. Do każdej dopisz test, a jeśli mutacja nie zmienia wyniku, napisz w opisie dlaczego. Jeśli test pokaże, że wynik jest zły, popraw kod.

## Opis nie zastępuje CI

Wynik w opisie wkleja agent, więc człowiek musi mu wierzyć. Gwarancję daje dopiero `sowa check --ci` jako wymagany check ([zatwierdzanie](approval.md#zatwierdzenie-na-końcu)). Gdy repozytorium nie ma CI, człowiek może sprawdzić to samo jednym poleceniem na gałęzi PR: `sowa review --base main`.

## Link w każdej bibliotece

Biblioteka ma własne repozytorium, więc agent, który w niej pracuje, nie widzi tego pliku ani `AGENTS.md` Sowy. Dlatego README każdej biblioteki ma część „Zmiany w bibliotece” z pełnym adresem tych zasad:

````markdown
## Zmiany w bibliotece

```sh
sowa check
sowa test
sowa review --base main
```

Wynik tych poleceń wklej do opisu PR. Resztę opisu, czyli co ma przejrzeć człowiek, tłumaczy [Opis PR w Sowie](https://github.com/sowalang/sowa/blob/main/docs/pull-requests.md).
````

Zasad się do biblioteki nie kopiuje, bo kopia szybko by się zestarzała.

## Numer wersji biblioteki

Nowa biblioteka zaczyna od 0.1.0, a następny numer podaje [`sowa review`](libraries.md#numer-wersji). AI samo zwiększa tylko ostatnią liczbę, zawsze o 1: po 0.1.0 jest 0.1.1. Środkową i pierwszą zmienia dopiero na wyraźną prośbę człowieka. Gdy raport podaje wyższy numer, a zmiany nie da się zrobić bez psucia aplikacji, AI pisze to w opisie PR i nie wydaje wersji ([zasady](libraries.md#od-010-do-100)).

## Przykłady

- [sowalang/search#2](https://github.com/sowalang/search/pull/2): poprawka w bibliotece.
- [fakturownia_web](../examples/fakturownia_web/PR.md): cała aplikacja w jednym PR, z nowymi uprawnieniami i listą mutacji.
