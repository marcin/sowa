# Pliki gry

Gra czyta oryginalne pliki z 1995 roku, bez żadnej zmiany. Leżą w `impl/dane`.

## Obrazki MST

Plik zaczyna się od `MSt VertigO szerokość wysokość `, a dalej idą punkty, wiersz po wierszu. Kolor to jedna cyfra szesnastkowa. Litera po kolorze powtarza go: `p` ma po sobie jedną cyfrę, `r` dwie, `s` trzy, `t` cztery, `u` pięć, `w` sześć, `x` siedem, a `y` osiem.

```sowa
decode_mst("0a3p4b", 7) == ["0", "a", "3", "3", "3", "3", "3"]
```

`TAS.MST` to arkusz 561×112 ze wszystkimi obrazkami 51×31, tytułem i numerem wersji. `TASMAN.MST` ma dwie buzie i napis „KONIEC”, każdy obrazek w osobnym wierszu.

## Czcionki

Znaki 8×8 są w dwóch plikach: litery w `EGAVGA.BGI`, sterowniku ekranu Turbo Pascala, od bajtu 4991, a reszta w `FONT8.BIN`, kopii czcionki z karty graficznej. W obu jest po 8 bajtów na znak, każdy bajt to wiersz, a najstarszy bit jest z lewej. Zero wygląda jak litera O, tak jak na ekranach oryginału.

`LITT.CHR` i `LCOM.CHR` to czcionki kreskowe Turbo Pascala. Od bajtu 128 jest nagłówek: liczba znaków (129), pierwszy znak (132), miejsce kresek (133). Od bajtu 144 idzie tablica miejsc znaków, a po niej tablica szerokości. Kreska to dwa bajty, x i y, po 7 bitów ze znakiem. Najstarsze bity mówią, co zrobić: oba zera kończą znak, sam pierwszy przesuwa pióro, a drugi rysuje.

Dwa szczegóły decydują o zgodności co do punktu: szerokość każdego znaku jest zaokrąglana w dół osobno, a kreska zawsze biegnie z góry na dół.

## Plansze ETP

Jedna plansza zajmuje 122 bajty: 110 numerów rzeczy (100 pól i zapas), spowolnienie w dwóch bajtach, długość kodu i 7 liter kodu, numer planszy w dwóch bajtach. Własne plansze mają ten sam zapis i trafiają do `plansze/tasman.etp`, więc plik gry się nie zmienia.
