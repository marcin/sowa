// Człowiek nie musi tego czytać.

fn number(n: Int(α >= 0 && α <= 999999999)) -> String
  if n == 0
    return "zero"
  millions = group(n / 1000000, "milion", "miliony", "milionów")
  thousands = group(n / 1000 % 1000, "tysiąc", "tysiące", "tysięcy")
  return join((millions + thousands + below_1000(n % 1000)).filter(w => w != ""), " ")

fn amount(value: Money(α >= 0 && α <= 999999999)) -> String
  return amount_in(value, Pln)

fn amount_in(value: Money(α >= 0 && α <= 999999999), currency: Currency) -> String
  total = round(value, 2)
  whole = floor(total)
  cents = floor((total - whole) * 100)
  return units(whole, currency) + " " + pad_left(to_string(cents), 2, "0") + "/100"

fn currency(code: String) -> Currency | CurrencyError
  match upper(trim(code))
    "PLN" => return Pln
    "EUR" => return Eur
    "USD" => return Usd
    _ => return UnknownCurrency

// Liczba z nazwą waluty. Euro się nie odmienia, ale jest „jedno”, a nie „jeden”.
fn units(n: Int(α >= 0 && α <= 999999999), currency: Currency) -> String
  example units(21, Eur) == "dwadzieścia jeden euro"
  match currency
    Pln => return number(n) + " " + form(n, "złoty", "złote", "złotych")
    Usd => return number(n) + " " + form(n, "dolar", "dolary", "dolarów")
    Eur =>
      if n == 1
        return "jedno euro"
      return number(n) + " euro"

// Tysiące albo miliony: „dwa tysiące”, „pięć milionów”, a przy jednym samo „tysiąc”.
fn group(n: Int(α >= 0 && α < 1000), one: String, few: String, many: String) -> List<String>
  if n == 0
    return []
  if n == 1
    return [one]
  return below_1000(n) + [form(n, one, few, many)]

// Rzeczownik przy liczbie: 1 złoty, 2 złote, 5 złotych, 12 złotych, 22 złote.
fn form(n: Int(α >= 0), one: String, few: String, many: String) -> String
  example form(1, "złoty", "złote", "złotych") == "złoty"
  example form(12, "złoty", "złote", "złotych") == "złotych"
  example form(104, "złoty", "złote", "złotych") == "złote"
  if n == 1
    return one
  ones = n % 10
  tens = n / 10 % 10
  if ones >= 2 && ones <= 4 && tens != 1
    return few
  return many

// Słowa liczby poniżej 1000. Puste teksty odrzuca number.
fn below_1000(n: Int(α >= 0 && α < 1000)) -> List<String>
  example below_1000(120) == ["sto", "dwadzieścia", ""]
  example below_1000(300) == ["trzysta", ""]
  example below_1000(999) == ["dziewięćset", "dziewięćdziesiąt", "dziewięć"]
  hundreds = ["", "sto", "dwieście", "trzysta", "czterysta", "pięćset", "sześćset", "siedemset", "osiemset", "dziewięćset"]
  tens = ["", "", "dwadzieścia", "trzydzieści", "czterdzieści", "pięćdziesiąt", "sześćdziesiąt", "siedemdziesiąt", "osiemdziesiąt", "dziewięćdziesiąt"]
  ones = ["", "jeden", "dwa", "trzy", "cztery", "pięć", "sześć", "siedem", "osiem", "dziewięć", "dziesięć", "jedenaście", "dwanaście", "trzynaście", "czternaście", "piętnaście", "szesnaście", "siedemnaście", "osiemnaście", "dziewiętnaście"]
  rest = n % 100
  if rest < 20
    return [at(hundreds, n / 100), at(ones, rest)]
  return [at(hundreds, n / 100), at(tens, rest / 10), at(ones, rest % 10)]
