# Założenia raportu

## Format pliku

Wiersz to `stacja;temperatura`, np. `Kraków;12.5`. Stacja nie jest pusta, a temperatura to liczba z kropką. Wiersz w innej postaci program pomija i podaje jego numer na stderr, bo jeden błędny odczyt nie może zablokować całego raportu.

```sowa
parse_reading("Kraków") == BadLine
parse_reading(";12.5") == BadLine
parse_reading("Kraków;12.5;13") == BadLine
```

## Raport

Raport ma jeden wiersz na stację, alfabetycznie: najniższa, średnia i najwyższa temperatura, zaokrąglone do jednego miejsca.

```sowa
stats = add_reading(empty_map(), Reading(station: "Kraków", temperature: 10))
report(stats) == "Kraków: od 10 do 10, średnio 10\n"
```

## Pamięć

Program trzyma w pamięci tylko podsumowania stacji ({Stats}), a nie odczyty. Plik może więc być dowolnie duży.
