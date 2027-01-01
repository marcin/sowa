# Metoda

Spotkania przepadają z dwóch powodów:

- Zablokowane miasto nie przyjmuje gości, a jego mieszkańcy nie wyjeżdżają. Przy `n` miastach to zawsze `2 · (n − 1)` spotkań.
- Bez tego miasta kraj może się rozpaść na części, między którymi nie da się przejechać. Część, która ma `s` miast, traci spotkania z pozostałymi `n − 1 − s` miastami, czyli `s · (n − 1 − s)` wyjazdów w jedną stronę.

Trzeba więc dla każdego miasta znać wielkość części, na które rozpada się bez niego kraj. Robi to {lost_meetings}.

## Jedno przejście zamiast osobnego dla każdego miasta

Program przechodzi kraj w głąb: z miasta 1 jedzie do sąsiada, w którym jeszcze nie był, z niego do następnego, a gdy nie ma dokąd jechać, wraca. Do każdego miasta wchodzi raz, z jednego poprzednika. Miasta odwiedzone po wejściu do miasta `c`, a przed powrotem z niego, to gałąź `c`.

Żadna droga nie łączy dwóch różnych gałęzi, które wychodzą z tego samego miasta, bo przejście pojechałoby nią od razu. Z gałęzi można więc wyjechać tylko do miasta, przez które przejście do niej doszło.

Dla każdej gałęzi program liczy jej wielkość i najwcześniej odwiedzone miasto, do którego prowadzi z niej droga. Jeśli nie jest ono wcześniejsze niż poprzednik `c`, to zablokowany poprzednik odcina całą gałąź `c`. Wszystkie nieodcięte miasta tworzą razem jeszcze jedną część.

Całość zajmuje tyle kroków, ile jest razem miast i dróg.

## Bez wywołań w głąb

Przejście w głąb zwykle pisze się jako funkcję, która woła samą siebie. W kraju, w którym 100 000 miast leży przy jednej drodze, byłoby to 100 000 wywołań naraz. Program pamięta zamiast tego poprzednika każdego miasta i wraca po tych zapisach. Wielkości gałęzi liczy potem, w kolejności odwrotnej do odwiedzania.

## Czego program nie liczy

Zadanie gwarantuje, że z każdego miasta da się dojechać do każdego innego. Gdy tak nie jest, program kończy się komunikatem i niczego nie liczy.
