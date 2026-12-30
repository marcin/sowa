# Ekrany

Gra rysowała w trybie 640×350 z 16 kolorami. Ta wersja rysuje to samo, punkt po punkcie. Pilnuje tego [porównanie z oryginałem](#porównanie-z-oryginałem).

## Kolejność ekranów

„Poczekaj chwile”, potem tytuł, na którym Tasman przejeżdża z taczką. Dowolny klawisz przerywa przejazd.

- `I`: informacje, `S`: gra, `E`: edytor, `F10`: koniec.
- Przed grą trzeba podać kod planszy albo cyfrę 1–9.
- Po planszy jest następna, a po ostatniej zdanie, że nie ma więcej, i tytuł.
- W edytorze strzałki przesuwają kursor, cyfry wybierają rzecz, a spacja ją stawia. `Alt+Z` pyta o spowolnienie i kod, a potem każe przejść własną planszę. Przejdzie ją gracz, to może ją zapisać.

```sowa
step(first_step([]).state, "e", 0, []).state.mode == Editing
```

## Trawa

Trawa ma trzy obrazki, wybierane losowo dla każdego pola. Losowanie jest przepisane z Turbo Pascala i zaczyna od zera, tak jak w oryginale, więc pierwsza plansza po uruchomieniu wygląda zawsze tak samo.

## Porównanie z oryginałem

Oryginalna gra była uruchomiona w emulatorze DOSBox-X, a każda zmiana ekranu zapisana jako klatka: jeden bajt na punkt, wiersz po wierszu. Skrót klatki zaczyna się od zera i dla każdego punktu wynosi `(skrót * 257 + kolor) % 1000000007`. Ten sam skrót liczy {checksum} z ekranu namalowanego przez tę wersję.

`tests/canvas.sowa` zawiera skróty klatek oryginału. Gdy test nie przechodzi, zmienił się co najmniej jeden punkt.

```sowa
checksum(screen_after(["Escape", "i"], data, own)) == 587642558
```
