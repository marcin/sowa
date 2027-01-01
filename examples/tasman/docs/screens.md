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

## Klatki i klawisze

Okno pokazuje 60 klatek na sekundę. Polecenia gry mają między sobą przerwy, więc każda klatka maluje tylko te, na które przyszedł czas. Sekunda gry to zawsze 60 klatek, dlatego na zbyt wolnym komputerze gra zwalnia, a nie przeskakuje.

- Klawisz naciśnięty w trakcie pokazu czeka na jego koniec. Czekać może najwyżej 15 klawiszy, tak jak w DOS-ie.
- Przytrzymana strzałka powtarza się po pół sekundy, co 92 ms, tak jak klawiatura w DOS-ie. Nie zbiera się na zapas, więc Tasman staje od razu po jej puszczeniu.
- `Tab` zastępuje `F10`, bo okno Sowy nie podaje klawiszy funkcyjnych.

```sowa
game_key("tab", ["option", "tab"]) == "Alt+F10"
```

## Trawa

Trawa ma trzy obrazki, wybierane losowo dla każdego pola. Losowanie jest przepisane z Turbo Pascala i zaczyna od zera, tak jak w oryginale, więc pierwsza plansza po uruchomieniu wygląda zawsze tak samo.

## Porównanie z oryginałem

Oryginalna gra była uruchomiona w emulatorze DOSBox-X, a każda zmiana ekranu zapisana jako klatka: jeden bajt na punkt, wiersz po wierszu. Skrót klatki zaczyna się od zera i dla każdego punktu wynosi `(skrót * 257 + kolor) % 1000000007`. Ten sam skrót liczy {checksum} z ekranu namalowanego przez tę wersję.

`tests/canvas.test.sowa` zawiera skróty klatek oryginału. Gdy test nie przechodzi, zmienił się co najmniej jeden punkt.

```sowa
checksum(screen_after(["Escape", "i"], data, own)) == 587642558
```

## Dźwięk

Gra używała głośnika w komputerze przez procedury `Sound` i `NoSound` z Turbo Pascala. Brzmią dwa miejsca:

| Kiedy | Dźwięk |
|---|---|
| początek planszy | 11 tonów po 50 ms: 1000, 900, 800 Hz i tak dalej do 0 |
| Tasman ginie | zjazd z 1000 Hz do 0, co 1 ms o 1 Hz niżej, a potem 100 ms ciszy |

- **Głośnik ma tylko dwa położenia**, więc słychać falę prostokątną. Częstotliwość to 1193181 taktów na sekundę podzielone przez całkowitą liczbę taktów na okres, np. 1193 dla 1000 Hz.
- **`Sound` poniżej 19 Hz nic nie robi:** dalej brzmi poprzedni ton. Ostatni ton na początku planszy to więc znowu 100 Hz, a zjazd kończy się na 19 Hz.
- **Zmiana tonu nie zaczyna fali od nowa.** Nowy ton działa od najbliższej zmiany położenia głośnika.
- **W trakcie dźwięku gra stoi**, tak jak w oryginale.
