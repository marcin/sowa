type R
  a: Int
  s: String

fn p0() -> Int
  return 7

fn p1(a: Int) -> Int
  return a

fn p5(a: Int, b: Float, c: String, d: Bool, e: Money) -> String
  return to_string(a) + " " + to_string(b) + " " + c + " " + to_string(d) + " " + to_string(e)

fn p8(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int) -> Int
  return a - 2 * b + 3 * c - 4 * d + 5 * e - 6 * f + 7 * g - 8 * h

fn p9(a: Float, b: Float, c: Float, d: Float, e: Float, f: Float, g: Float, h: Float, i: Float) -> Float
  return a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9

fn p14(a: Int, b: String, c: Float, d: R, e: List<Int>, f: Int, g: Float, h: String, i: Int, j: Bool, k: Money, l: Int, m: String, n: Float) -> String
  return to_string(a) + b + to_string(c) + d.s + to_string(d.a) + to_json(e) + to_string(f) + to_string(g) + h + to_string(i) + to_string(j) + to_string(k) + to_string(l) + m + to_string(n)

fn mix(x: Float, n: Int, y: Float, m: Int, z: Float) -> Float
  return x * 10000 + to_float(n) * 1000 + y * 100 + to_float(m) * 10 + z

fn say(t: Terminal, s: String) -> Int
  t.write(s)
  return len(s)

fn three(a: Int, b: Int, c: Int) -> String
  return to_string(a) + to_string(b) + to_string(c)

fn main(terminal: Terminal)
  terminal.write(to_string(p0() + p1(p0()) + p1(a: 2)) + "\n")
  terminal.write(p5(1, 2, "trzy", true, 4.5) + "\n")
  terminal.write(p5(e: 1, d: false, c: "c jest długim tekstem", b: 0.5, a: -1) + "\n")
  terminal.write(to_string(p8(1, 2, 3, 4, 5, 6, 7, 8)) + "\n")
  terminal.write(to_string(p9(1, 1.5, 1, 2.5, 1, 1, 1, 1, 0.5)) + "\n")
  r = R(a: 5, s: "rekord z długim tekstem w polu")
  terminal.write(p14(1, "b", 2.5, r, [3], 4, 5, "h", 6, true, 7, 8, "m", 9) + "\n")
  terminal.write(p14(a: p1(1), n: 1.25, m: r.s, l: 2, k: 3, j: false, i: 4, h: r.s, g: 5, f: 6, e: [r.a, r.a], d: r, c: 7, b: r.s) + "\n")
  terminal.write(to_string(mix(1.5, 2, 3.5, 4, 5.5)) + "\n")
  terminal.write(to_string(mix(z: 1, x: 2, m: 3, y: 4, n: 5)) + "\n")
  terminal.write(three(c: say(terminal, "c"), a: say(terminal, "aa"), b: say(terminal, "bbb")) + "\n")
  terminal.write(three(say(terminal, "x"), say(terminal, "yy"), say(terminal, "zzz")) + "\n")
