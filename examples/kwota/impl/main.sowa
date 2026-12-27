// Człowiek nie musi tego czytać.

type Total = Money(α >= 0 && α <= 999999999)

fn summary(total: Money(α >= 0 && α <= 999999999), currency: slownie.Currency) -> String
  return "Do zapłaty: " + to_string(total) + " " + symbol(currency) + " (słownie: " + slownie.amount_in(total, currency) + ")"

fn symbol(currency: slownie.Currency) -> String
  match currency
    slownie.Pln => return "zł"
    slownie.Eur => return "€"
    slownie.Usd => return "$"

fn main(terminal: Terminal)
  terminal.write("Kwota: ")
  match parse_money(terminal.read_line())
    NotANumber => terminal.write_error("to nie jest liczba\n")
    Money m =>
      total = m as Total or return terminal.write_error("kwota spoza zakresu\n")
      terminal.write("Waluta (PLN, EUR, USD): ")
      match slownie.currency(terminal.read_line())
        slownie.UnknownCurrency => terminal.write_error("nie znam tej waluty\n")
        slownie.Currency c => terminal.write(summary(total, c) + "\n")
