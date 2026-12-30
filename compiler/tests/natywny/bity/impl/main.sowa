fn rotl(x: Int, n: Int) -> Int
  low = bit_and(x, shift_left(1, 32 - n) - 1)
  return bit_or(shift_left(low, n), shift_right(x, 32 - n))

fn p(t: Terminal, n: Int)
  t.write(to_string(n) + "\n")

fn main(terminal: Terminal)
  m = 9007199254740991
  p(terminal, bit_and(m, 12345))
  p(terminal, bit_or(0, m))
  p(terminal, bit_xor(m, 255))
  p(terminal, shift_left(1, 52))
  p(terminal, shift_right(m, 52))
  p(terminal, shift_right(m, 100))
  p(terminal, shift_left(0, 100))
  p(terminal, rotl(305419896, 7))
  var h = 2166136261
  for b in [1, 2, 3, 250, 251]
    h = bit_and(bit_xor(h, b) * 403, 4294967295)
  p(terminal, h)
