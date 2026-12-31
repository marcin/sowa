fn shrink(xs: List<Int>) -> List<Int>(len(α) > len(xs))
  var ys = xs
  if len(xs) > 2
    ys = []
  else
    ys = ys + [0]
  return ys

fn main(terminal: Terminal)
  terminal.write(to_json(shrink([1])) + "\n")
  terminal.write(to_json(shrink([1, 2, 3])) + "\n")
