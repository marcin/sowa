# Metoda

Program nie przydziela łyżew. Po każdej zmianie sprawdza tylko, czy przydział istnieje. Robi to {enough_skates}.

## Kiedy łyżew starczy

Osoby ze stopami w rozmiarach od `a` do `b` mogą nosić tylko łyżwy od `a` do `b + spare`. To `b − a + 1 + spare` rozmiarów, po `pairs` par. Gdy takich osób jest więcej niż tych par, dla kogoś zabraknie.

Działa to też w drugą stronę: jeśli żaden taki zakres nie ma za dużo osób, łyżew starczy dla wszystkich. To twierdzenie Halla. Mówi ono o dowolnych grupach osób, ale tu wystarczy sprawdzić zakresy kolejnych rozmiarów:

- Gdy grupa ma lukę i łyżwy z obu stron luki się nie pokrywają, każdą stronę można sprawdzić osobno.
- Gdy się pokrywają, dołożenie osób z luki nie dodaje żadnych nowych łyżew, więc pełny zakres jest surowszym sprawdzeniem.

## Jedna liczba zamiast wszystkich zakresów

Nadmiar w rozmiarze stopy to liczba osób minus `pairs`. Warunek dla zakresu od `a` do `b` mówi wtedy, że suma nadmiarów nie przekracza `spare · pairs`. Prawa strona jest zawsze ta sama, więc wystarczy znać największą sumę nadmiarów po kolejnych rozmiarach.

Trzyma ją drzewo. Każdy węzeł opisuje kilka kolejnych rozmiarów czterema liczbami: sumą wszystkich nadmiarów, największą sumą od lewego brzegu, największą do prawego brzegu i największą w dowolnym miejscu. Liczby węzła wynikają z liczb jego dwóch części, a największa suma w całym klubie jest w korzeniu.

Zmiana w jednym rozmiarze dotyczy tylko węzłów, które go zawierają. Przy 200 000 rozmiarów jest ich 19, więc 500 000 zmian to ok. 9,5 mln kroków.

## Sprawdzenie

[club.test.sowa](../tests/club.test.sowa) porównuje ten wynik z prawdziwym rozdawaniem łyżew w małych, losowych klubach: od najmniejszej stopy, każdemu najmniejszą pasującą parę.
