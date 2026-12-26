# Pętla po wierszach

Projekt testowy z `compiler/tests/terminal.rs`. Każda funkcja robi to samo dwa razy: czyta plik
wiersz po wierszu (`for line in try files.lines(name)`) i najpierw wczytuje całą listę
(`xs = try files.lines(name)`). Program wypisuje dla każdego pliku oba wyniki.
