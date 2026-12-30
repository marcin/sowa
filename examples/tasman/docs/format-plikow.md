# Pliki gry

Pliki gry leżą w `impl/dane`. Obrazki i plansze to oryginały z 1995 roku, bez żadnej zmiany. Litery są w osobnych plikach tekstowych.

## Obrazki MST

Plik zaczyna się od `MSt VertigO szerokość wysokość `, a dalej idą punkty, wiersz po wierszu. Kolor to jedna cyfra szesnastkowa. Litera po kolorze powtarza go: `p` ma po sobie jedną cyfrę, `r` dwie, `s` trzy, `t` cztery, `u` pięć, `w` sześć, `x` siedem, a `y` osiem.

```sowa
decode_mst("0a3p4b", 7) == ["0", "a", "3", "3", "3", "3", "3"]
```

`TAS.MST` to arkusz 561×112 ze wszystkimi obrazkami 51×31, tytułem i numerem wersji. `TASMAN.MST` ma dwie buzie i napis „KONIEC”, każdy obrazek w osobnym wierszu.

## Czcionki

Każdy krój pisma to plik tekstowy, który da się czytać i poprawiać w edytorze:

| Plik | Do czego |
|---|---|
| `male.txt` | zwykłe napisy, znaki 8×8 |
| `przyciski.txt` | napisy na przyciskach, wysokość 20 |
| `pionowe.txt` | napis „Test” z boku, obrócony o ćwierć koła w lewo |

Znak zaczyna się od wiersza `znak`, numeru i samego znaku. Potem idą jego wiersze: `#` to punkt, a `.` tło. Pusty wiersz oddziela znaki.

```
znak 49 1
..##....
.###....
..##....
..##....
..##....
..##....
######..
........
```

- `przyciski.txt` i `pionowe.txt` mają tylko te znaki, których gra używa. Znaku, którego nie ma w pliku, nie widać.
- Zero w `male.txt` wygląda jak litera O, tak jak na ekranach oryginału.
- Kształty są takie same jak na ekranie w 1995 roku. Oryginał brał je z plików Turbo Pascala i z karty graficznej. Tych plików tu nie ma: podręcznik pozwala dołączać je do własnych programów, ale nie wiadomo, czy także do takiego, którego nie skompilował Turbo Pascal.

## Plansze ETP

Jedna plansza zajmuje 122 bajty: 110 numerów rzeczy (100 pól i zapas), spowolnienie w dwóch bajtach, długość kodu i 7 liter kodu, numer planszy w dwóch bajtach. Własne plansze mają ten sam zapis i trafiają do `plansze/tasman.etp`, więc plik gry się nie zmienia.
