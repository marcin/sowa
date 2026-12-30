# Reguły

Plansza ma 10×10 pól. Za planszą jest trawa: nic na nią nie spada i nic się od niej nie odbija.

## Co się rusza

W jednym ruchu gra przegląda pola od prawego dolnego rogu do lewego górnego.

- Moneta, kamień i nitrogliceryna spadają na puste pole pod sobą. Gdy spadną na Tasmana, Tasman ginie.
- Gdy leżą na rzeczy, a obok i pod skosem jest pusto, zsuwają się: najpierw w prawo, potem w lewo. Z trawy i z Tasmana nic się nie zsuwa.
- Popchnięty kamień toczy się w tę samą stronę. Od kamienia, monety i muru się odbija.
- Nitrogliceryna wybucha, gdy spadnie na coś twardego albo gdy coś spadnie na nią. Znikają cztery pola obok, bez muru. Sąsiednia nitrogliceryna wybucha w następnym ruchu.

```sowa
drawing(items_of(physics(new_board(level_items(["$", " ", " "])))), 1, 3) == [" ", "$", " "]
```

## Znaczniki pól

W oryginale to, że rzecz spada, toczy się albo zaraz wybuchnie, jest zapisane przy polu, a nie przy rzeczy. Nowa rzecz na tym samym polu dziedziczy więc znacznik. Plansze z 1995 roku były układane i sprawdzane z tą własnością, dlatego została.

## Tasman

Tasman wchodzi na trawę, puste pole, monetę i wyjście. Kamień i nitroglicerynę pcha w bok, gdy za nimi jest pusto. Wyjście kończy planszę dopiero po zebraniu wszystkich monet. Wcześniej Tasman na nim ginie, a planszę zaczyna się od nowa klawiszem ESC.

## Tempo

Oryginał nie miał stałego tempa: pętla gry kręciła się tak szybko, jak umiał komputer. Tutaj ma 5000 obiegów na sekundę. Rzeczy ruszają się co tyle obiegów, ile wynosi spowolnienie planszy, a kamień toczy się nie częściej niż co 100 obiegów.

Moneta daje 10 punktów, a każde 3 sekundy zabierają 5. Po śmierci wracają punkty z początku planszy.
