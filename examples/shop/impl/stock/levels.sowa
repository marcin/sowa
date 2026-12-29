fn left_after(code: String, quantity: Quantity) -> Int(α >= 0) | StockError
  have = level(code)
  if have < quantity
    return TooFew(left: have)
  return have - quantity

fn level(code: String) -> Int(α >= 0)
  match code
    "kubek" => return 8
    "koszulka" => return 100
    "plakat" => return 3
    _ => return 0
