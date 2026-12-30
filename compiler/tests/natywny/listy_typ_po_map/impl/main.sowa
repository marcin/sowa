// Lista z map czytana w lambdzie z return: at, sum i with nie mogą przepisywać całej listy przy każdym elemencie.
fn main(terminal: Terminal)
  var numbers = []
  while len(numbers) < 20000
    numbers = numbers + [len(numbers)]
  frames = numbers.map(n => [n, n + 1])
  lengths = frames.map(f => sum(f))
  var cells = numbers.map(n => Cell(order: n, frame: 0))
  var left = 3
  while left > 0
    cells = cells.map(c =>
      if c.order > 19000
        return c
      own = at(frames, c.order)
      if c.frame >= len(own) - 1
        return c with frame: at(lengths, c.order)
      return c with frame: at(own, c.frame) % 2
    )
    left = left - 1
  terminal.write(to_string(sum(cells.map(c => c.frame))) + " " + to_json(cells.filter(c => c.order % 5000 == 1)) + "\n")
