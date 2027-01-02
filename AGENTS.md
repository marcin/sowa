# Sowa

Projekt języka programowania na erę AI: specyfikacja, przykłady i najprostszy kompilator (`compiler/`, w Ruście) do Rusta, a z `--native` od razu do kodu maszynowego.

Przed pracą przeczytaj:
- docs/design.md – zasady i ustalona składnia (źródło prawdy)
- docs/rationale.md – uzasadnienia, odrzucone warianty, otwarte pytania
- docs/rationale-2027.md – dalszy ciąg z 2027 roku, na razie propozycje
- docs/approval.md – jak człowiek zatwierdza zmiany agenta (zatwierdzenie na końcu, sowa review, docs.lock, CODEOWNERS)
- docs/pull-requests.md – jak opisać PR w projekcie i w bibliotece w Sowie: co ma przejrzeć człowiek i wynik `sowa check`, `sowa test` i `sowa review`
- docs/specification.md – specyfikacja w src/ (pliki .sowa), kod w impl/ (.impl.sowa), testy w tests/ (.test.sowa), uprawnienia jako parametry
- docs/libraries.md – biblioteki: `[libraries]` w sowa.toml, co jest publiczne, ograniczenia i plan
- docs/optimizing-programs.md – jak od razu pisać szybkie programy w Sowie i jak mierzyć
- docs/comparison.md – porównanie z innymi językami
- docs/assessment.md – ocena projektu i proponowany następny krok (prototyp checkera)
- examples/*.sowa – przykłady; muszą być zgodne z docs/design.md

Zasady przy zmianach:
- Kryterium nadrzędne: jak najmniej wiedzy potrzebnej człowiekowi do przeczytania kodu.
- Nie wprowadzaj nowej składni w przykładach bez dopisania jej do design.md albo do otwartych pytań.
- Decyzje odrzucone wraz z powodem zapisuj w rationale.md.
- W PR (opis, komentarze i raporty z CI) pisz tylko o tym, co się zmieniło. Nie wymieniaj projektów, plików ani sekcji „bez zmian”. Gdy raport nie ma zmian, nie dodawaj go wcale.
- Dokumentacja jest po polsku. Wyjątkiem jest `README.md`: jest po angielsku, a polska wersja to `README.pl.md`. Zmianę w jednym zrób też w drugim. Po angielsku jest też cały `examples/hello`, bo to pierwszy program, który ktoś uruchamia po instalacji.
- Komunikaty Sowy są po angielsku, a polski tekst to ich tłumaczenie (`--lang pl` albo `SOWA_LANG=pl`). Nowy napisz od razu w obu językach: w Ruście `t!("unknown name {}", "nieznana nazwa {}", name)` albo `tr("…", "…")`, a w kompilatorze w Sowie `Text(en: …, pl: …)`. Angielski tekst jest krótki, małą literą i bez kropki na końcu. W nowych testach sprawdzaj angielski tekst: uruchom program z `SOWA_LANG=en`, jak `all_end_together` w `compiler/tests/server_processes.rs`. Starsze testy sprawdzają polski, bo `.cargo/config.toml` ustawia `SOWA_LANG=pl`, a oba języki sprawdzają `compiler/tests/jezyk.rs` i `kompilator_w_sowie.rs`.
- W przykładach, dokumentacji i testach, także w bibliotekach, używaj adresów z domeny `webid.pl`, np. `db.webid.pl` i `biuro@webid.pl` ([dlaczego](README.pl.md#adresy-w-przykładach)).
- Nowe pliki i katalogi nazywaj po angielsku, np. `docs/libraries.md`, `examples/server/src/parcels.sowa` i `tools/speed/run.sh`. Treść `.md` jest na razie po polsku. Kiedyś przepiszemy ją też na angielski.
- Są dwa kompilatory: `compiler/` w Ruście (wzorzec) i `compiler-sowa/` w Sowie ([opis](compiler-sowa/docs/compiler.md)). Mają dawać te same programy co do bajtu i te same komunikaty z `check` i `build`. Zmianę w jednym zrób też w drugim; pilnuje tego `compiler/tests/kompilator_w_sowie.rs` na macOS na Apple Silicon.
- Zmiana w kompilatorze nie może spowalniać programów. Przed PR uruchom `tools/speed/run.sh` ([co mierzy](docs/performance.md#czy-zmiana-w-kompilatorze-nie-spowalnia-programów)). Nie podnoś limitów, żeby przeszedł.
- Nowa wersja Sowy zwiększa tylko ostatnią liczbę, także gdy psuje programy: po 0.3.0 jest 0.3.1, a potem 0.3.2. Środkową i pierwszą zmień tylko na wyraźną prośbę człowieka ([jak wydać](compiler/README.md#nowa-wersja)). Biblioteki mają własną zasadę, niżej.
- Narzędzia pisz w Sowie, w `tools/`. W powłoce zostaw tylko to, czego Sowa nie umie, np. uruchamianie innych programów.
- Pracuj we własnym worktree w `../sowa-worktree/<nazwa>` (obok głównego repo), a nie w katalogu tymczasowym ani w głównym repo: `git worktree add -b <gałąź> ../sowa-worktree/<nazwa> origin/main`. Cudzych worktree nie zmieniaj i nie usuwaj.

W projektach w Sowie (np. examples/invoices) i w bibliotekach z github.com/sowalang:
- Opis PR pisz według docs/pull-requests.md: najpierw to, co ma przejrzeć człowiek, a niżej dosłowny wynik `sowa check`, `sowa test` i `sowa review --base main`. Po zmianie w kodzie odśwież go.
- README każdej biblioteki linkuje do https://github.com/sowalang/sowa/blob/main/docs/pull-requests.md. Gdy tworzysz bibliotekę albo zmieniasz taką, która tego linku nie ma, dodaj go.
- Nową bibliotekę wydaj jako 0.0.1, a każdą następną wersję z numerem większym o 0.0.1: po 0.0.1 jest 0.0.2, a po 0.0.9 jest 0.1.0. Następny numer podaje `sowa review`. Pierwszą liczbę zmień tylko na wyraźną prośbę człowieka, więc po 0.9.9 jest 0.10.0. Gdy `sowa review` pisze, że zmiana może zepsuć aplikacje, zrób ją tak, żeby stare użycia działały, np. dodaj nową funkcję obok starej. Gdy się nie da, nie wydawaj, tylko napisz to w opisie PR i poczekaj na decyzję (docs/libraries.md, „Od 0.0.1 do 1.0.0”).
- Pracuj w jednym PR: zmieniaj `src/`, `impl/`, `tests/` i `docs/`, aż testy przejdą. Człowiek zatwierdza PR raz, gdy całość działa.
- Po zatwierdzeniu PR zmieniaj już tylko `impl/` i dopisuj testy w `tests/`. Zmieniony albo usunięty test z `tests/`, a także zmiana w `src/`, `docs/`, `sowa.toml` albo `docs.lock` unieważnia zatwierdzenie (`sowa check --ci`).
- Nie osłabiaj warunków w typach i w wynikach i nie zmieniaj ani nie usuwaj `example`, `property` i `proof` w `src/`, żeby przeszły testy. Zamiana `proof` na `property` to też osłabienie. To samo dotyczy testów, które już są w `tests/`. Popraw kod.
- Kod w `impl/` pisz od razu według docs/optimizing-programs.md. Nie zmieniaj `src/` tylko dla szybkości.
- W `src/` trzymaj 1–3 przykłady, które tłumaczą funkcję. Przypadki brzegowe, naprawione błędy, scenariusze (`test`) i testy całego programu (`run_main`) dopisuj w `tests/`, a robocze testy, także funkcji prywatnych, w `impl/`.
- Atrapy serwerów (`fake` w `[resources.test]`) i funkcje pomocnicze tylko do testów pisz w całości w `tests/`, np. w `tests/fakes.test.sowa`, a nie w `src/` ani `impl/`. Nową wypisz w opisie PR, bo człowiek ją czyta.
- Gdy osłabienie specyfikacji jest naprawdę potrzebne, napisz w opisie PR dlaczego. `sowa review` i tak pokaże je na górze.
- Nie edytuj `docs.lock` i nie uruchamiaj `sowa review --approve`. Zatwierdza człowiek.
- Nie zmieniaj `[resources]`, `[limits]` ani `[program]` w `sowa.toml`. Jeśli uważasz, że trzeba, zaproponuj zmianę człowiekowi.
- Gdy `sowa check` zgłasza nieprzejrzane opisy, wypisz je w opisie PR.
