# Widok

Widok ma do 80 znaków szerokości. Od góry:

- **Nagłówek**: miejsce, kod kraju i czas miejscowy.
- **Teraz**: rysunek ({picture}), temperatura i cztery dane. Strzałka przy wietrze pokazuje, dokąd wieje.
- **Najbliższe 24 godziny**: jeden słupek na godzinę. Najniższy słupek to najniższa temperatura, a nie zero. Obie skrajne temperatury są podpisane po lewej. Pod słupkami jest szansa opadów od 0 do 100%. Gdy wszędzie jest zero, tego wiersza nie ma.
- **Siedem dni**: pasek od najniższej do najwyższej temperatury dnia, na jednej skali dla całego tygodnia. Po prawej suma opadów.

Kolor słupka i paska oznacza temperaturę: fiolet to mróz, błękit i zieleń to chłód, żółć to ciepło, a czerwień to upał. To samo widać z długości i z liczb, więc bez kolorów widok też da się odczytać. Kolory są z palety 256 kolorów i nadają się na ciemne i na jasne tło.

Cały widok z atrap, bez kolorów ({plain}):

```sowa
split(plain(try weather("Kraków", geocoding, forecasts)), "\n") == [
  "",
  "  Kraków, PL   sob. 18.04, 14:15",
  "",
  "   ▄   ▀   ▄                    trochę chmur",
  "     ▄█▀▀▄▄       ▀█  █▀█ ██    odczuwalna  16°",
  "  ▀▄▄▀███████▄     █  █▀█       wiatr       ↗ 12 km/h",
  "  ▀▀▀▀▀▀▀▀▀▀▀▀▀   ▀▀▀ ▀▀▀       wilgotność  48%",
  "                                ciśnienie   1014 hPa",
  "",
  "  Najbliższe 24 godziny   szansa opadów do 85%",
  "",
  "    19° ▄▄ ██ ██ ██ ▄▄                                                    ▄▄ ▄▄",
  "        ██ ██ ██ ██ ██ ▄▄                                           ▄▄ ██ ██ ██",
  "        ██ ██ ██ ██ ██ ██ ▄▄                                     ▄▄ ██ ██ ██ ██",
  "        ██ ██ ██ ██ ██ ██ ██ ██ ▄▄ ▄▄                         ▄▄ ██ ██ ██ ██ ██",
  "        ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ▄▄ ▄▄             ▄▄ ██ ██ ██ ██ ██ ██",
  "     6° ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ▄▄ ▄▄ ▄▄ ██ ██ ██ ██ ██ ██ ██",
  "        14       17       20       23       02       05       08       11      ",
  "  opady       ▁▁ ▂▂ ▄▄ ▆▆ ▇▇ ▆▆ ▅▅ ▃▃ ▂▂ ▁▁                         ▁▁ ▁▁ ▁▁ ▁▁",
  "",
  "  Siedem dni",
  "",
  "  dziś   18.04  deszcz                 5° ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄ 19°         4,2 mm",
  "  niedz. 19.04  trochę chmur            6° ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄ 20°       ",
  "  pon.   20.04  bezchmurnie              8° ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄ 23°   ",
  "  wt.    21.04  pochmurno                  10° ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄ 25°   0,3 mm",
  "  śr.    22.04  burza                        12° ▄▄▄▄▄▄▄▄▄▄▄ 21°      12,6 mm",
  "  czw.   23.04  mgła                 4° ▄▄▄▄▄▄▄▄▄▄ 12°               ",
  "  pt.    24.04  śnieg         -2° ▄▄▄▄▄▄▄▄▄ 5°                         2,1 mm",
  "",
  "  Dane: Open-Meteo.com (CC BY 4.0)",
  "",
  "",
]
```
