type Price = Money(α > 0)
type Item
  price: Price

fn main(terminal: Terminal)
  i = Item(price: 2)
  terminal.write(to_string(i.price) + "\n")
  j = i with price: i.price - 2
  terminal.write(to_string(j.price) + "\n")
