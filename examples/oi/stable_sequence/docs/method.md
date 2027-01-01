# Metoda

Program liczy dla każdej liczby długość najdłuższego ciągu stabilnego, który się na niej kończy. Robi to {longest_stable}, od pierwszej liczby do ostatniej.

## Wystarczy jedna liczba na każdy dzielnik

Dwie liczby mają wspólny dzielnik większy od 1 wtedy, gdy dzieli je ta sama liczba pierwsza. Poprzednikiem liczby 12 może więc być tylko liczba podzielna przez 2 albo przez 3.

Liczb podzielnych przez 2 mogło być wcześniej dużo, ale wystarczy sprawdzić ostatnią z nich. Każde dwie mogą stać obok siebie, więc ciąg, który kończy się na wcześniejszej, da się przedłużyć o późniejszą. Na ostatniej kończy się zatem najdłuższy.

Program pamięta dla każdej liczby pierwszej numer ostatniej liczby, którą ona dzieli. Liczba do 100 000 000 ma najwyżej 8 różnych dzielników pierwszych, więc tyle jest sprawdzeń.

Przy każdej liczbie program zapisuje też numer jej poprzednika. Na końcu idzie po tych numerach wstecz od miejsca, w którym kończy się najdłuższy ciąg.

## Rozkład na czynniki

Liczba do 100 000 000, której nie dzieli żadna liczba pierwsza do 10 000, sama jest pierwsza albo równa 1. Takich dzielników do sprawdzenia jest 1229. To najdłuższa część pracy, ale każdą liczbę rozkłada się osobno, więc kompilator sam dzieli tę pętlę między rdzenie.

## Czego wynik nie gwarantuje

Gdy jest kilka najdłuższych ciągów, program wypisuje jeden z nich. Zadanie przyjmuje każdy, więc numery mogą być inne niż w pliku z odpowiedzią organizatorów.
