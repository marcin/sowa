# Sprzedaż

## Rabat za ilość

Rabat ({sales.discount.percent}) zależy od liczby sztuk jednego produktu, a nie od wartości zamówienia:

| Sztuk | Rabat |
|---|---|
| 1–9 | brak |
| 10–49 | 5% |
| 50 i więcej | 10% |

```sowa
sales.discount.percent(49) == 5
```
