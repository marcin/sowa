type Small = Int(α < 10)
type R
  a: Small
  b: List<Small>

fn main(terminal: Terminal)
  for s in ["{\"a\":1,\"b\":[2,3]}", "{\"a\":11,\"b\":[]}", "{\"a\":1,\"b\":[20]}", "{\"a\":1,\"b\":[1],\"c\":0}"]
    r = s as R or
      terminal.write("zły: " + s + "\n")
      return
    terminal.write(to_json(r) + "\n")
