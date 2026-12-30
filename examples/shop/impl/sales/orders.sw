fn total(line: Line) -> Money(α >= 0)
  full = line.product.price * line.quantity
  return round(full * (100 - discount(line.quantity)) / 100, 2)

fn describe(line: Line) -> String
  return catalog.describe(line.product) + " x " + to_string(line.quantity) + " = " + to_string(total(line)) + " zł"
