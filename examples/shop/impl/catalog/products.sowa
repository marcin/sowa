fn find(code: String) -> Product | LookupError
  for product in products()
    if product.code == code
      return product
  return Unknown

fn describe(product: Product) -> String
  return product.name + ", " + to_string(product.price) + " zł"

fn products() -> List<Product>
  return [
    Product(code: "kubek", name: "Kubek", price: 25),
    Product(code: "koszulka", name: "Koszulka", price: 79.90),
    Product(code: "plakat", name: "Plakat", price: 15.50)
  ]
