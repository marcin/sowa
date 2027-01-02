# Tetris

## Klawisze

| Klawisz | Co robi |
|---|---|
| strzałki w lewo i w prawo | przesuwają klocek |
| strzałka w górę | obraca klocek w prawo |
| strzałka w dół | przyspiesza opadanie, dopóki jest wciśnięta |
| spacja | upuszcza klocek na sam dół |
| Enter | po końcu gry zaczyna nową |
| Esc | zamyka okno |

## Przyciski

Pod planszą jest pięć przycisków dla palca albo myszy ({with_buttons}). Każdy zastępuje klawisz ({keys_at}), od lewej: w lewo, w prawo, szybciej w dół, upuść i obróć. Po końcu gry jest tam jeden przycisk, który zaczyna nową. Nie sięga pod „upuść”, żeby szybkie stukanie nie zaczęło od razu nowej gry.

## Punkty

Pełny wiersz znika ({clear_lines}). Im więcej wierszy zniknie naraz, tym więcej punktów, a na wyższym poziomie wszystko liczy się wielokrotnie ({points}).

```sowa
points(1, 1) == 100
points(2, 1) == 300
points(3, 1) == 500
points(4, 1) == 800
points(4, 3) == 2400
```

Co 10 wierszy zaczyna się nowy poziom i klocki spadają szybciej.

## Dźwięki

| Kiedy ({tones}) | Co słychać |
|---|---|
| klocek ląduje | krótki, niski stuk |
| znikają wiersze | tyle coraz wyższych tonów, ile wierszy |
| koniec gry | cztery opadające tony |

Przesuwanie, obracanie i opadanie klocka są ciche.
