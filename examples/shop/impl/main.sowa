fn sell(code: String, quantity: Quantity) -> String | catalog.Unknown | stock.TooFew
  product = try catalog.find(code)
  left = try stock.left_after(code, quantity)
  line = sales.Line(product: product, quantity: quantity)
  return sales.describe(line) + ", zostało: " + to_string(left)

fn main(terminal: Terminal)
  terminal.write("Kod produktu (kubek, koszulka, plakat): ")
  code = terminal.read_line()
  terminal.write("Liczba sztuk: ")
  match parse_int(terminal.read_line())
    NotANumber => terminal.write_error("to nie jest liczba\n")
    Int n =>
      quantity = n as Quantity or return terminal.write_error("liczba sztuk to od 1 do 1000\n")
      match sell(code, quantity)
        catalog.Unknown => terminal.write_error("nie ma takiego produktu\n")
        stock.TooFew few => terminal.write_error("w magazynie zostało: " + to_string(few.left) + "\n")
        String receipt => terminal.write(receipt + "\n")
