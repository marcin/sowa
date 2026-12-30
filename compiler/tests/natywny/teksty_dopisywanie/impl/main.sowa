fn grow(piece: String, n: Int) -> String
  var x = ""
  var i = 0
  while i < n
    x = x + piece
    i = i + 1
  return x

fn bang(s: String) -> String
  var t = s
  t = t + "!"
  return t

type Box
  s: String

fn main(terminal: Terminal)
  for piece in ["", "a", "123456789012345", "1234567890123456", "12345678901234567", "ż", "日本語", "😀", "zażółć gęślą jaźń i jeszcze kawałek ponad miarę", "żółćżółć"]
    s = grow(piece, 9)
    terminal.write(to_string(len(s)) + " " + to_string(len(to_bytes(s))) + " [" + s + "]\n")
  var mix = ""
  var snaps = []
  for k in [0, 1, 2]
    for piece in ["", "a", "123456789012345", "1234567890123456", "12345678901234567", "ż", "日本語", "😀", "zażółć gęślą jaźń i jeszcze kawałek ponad miarę", "żółćżółć"]
      mix = mix + piece
      snaps = snaps + [mix]
      mix = mix + to_string(k)
  for s in snaps
    terminal.write(to_string(len(s)) + " " + s + "\n")
  var one = ""
  var all = []
  var i = 0
  while i < 130
    before = one
    one = one + to_string(i % 10)
    all = all + [before]
    i = i + 1
  for n in [0, 1, 14, 15, 16, 17, 95, 96, 97, 111, 112, 113, 129]
    terminal.write(to_string(len(at(all, n))) + " " + at(all, n) + "\n")
  terminal.write(one + "\n")
  var xk0 = grow("x", 0) + ""
  oldk0 = xk0
  listk0 = [xk0]
  boxk0 = Box(s: xk0)
  yk0 = bang(xk0)
  xk0 = xk0 + "+"
  midk0 = xk0
  xk0 = xk0 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk0 + "|" + at(listk0, 0) + "|" + boxk0.s + "|" + yk0 + "|" + midk0 + "|" + xk0 + "\n")
  var xk1 = grow("x", 0) + "a"
  oldk1 = xk1
  listk1 = [xk1]
  boxk1 = Box(s: xk1)
  yk1 = bang(xk1)
  xk1 = xk1 + "+"
  midk1 = xk1
  xk1 = xk1 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk1 + "|" + at(listk1, 0) + "|" + boxk1.s + "|" + yk1 + "|" + midk1 + "|" + xk1 + "\n")
  var xk2 = grow("x", 0) + "abcdefghijklmn"
  oldk2 = xk2
  listk2 = [xk2]
  boxk2 = Box(s: xk2)
  yk2 = bang(xk2)
  xk2 = xk2 + "+"
  midk2 = xk2
  xk2 = xk2 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk2 + "|" + at(listk2, 0) + "|" + boxk2.s + "|" + yk2 + "|" + midk2 + "|" + xk2 + "\n")
  var xk3 = grow("x", 0) + "abcdefghijklmno"
  oldk3 = xk3
  listk3 = [xk3]
  boxk3 = Box(s: xk3)
  yk3 = bang(xk3)
  xk3 = xk3 + "+"
  midk3 = xk3
  xk3 = xk3 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk3 + "|" + at(listk3, 0) + "|" + boxk3.s + "|" + yk3 + "|" + midk3 + "|" + xk3 + "\n")
  var xk4 = grow("x", 0) + "abcdefghijklmnop"
  oldk4 = xk4
  listk4 = [xk4]
  boxk4 = Box(s: xk4)
  yk4 = bang(xk4)
  xk4 = xk4 + "+"
  midk4 = xk4
  xk4 = xk4 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk4 + "|" + at(listk4, 0) + "|" + boxk4.s + "|" + yk4 + "|" + midk4 + "|" + xk4 + "\n")
  var xk5 = grow("x", 0) + "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopq"
  oldk5 = xk5
  listk5 = [xk5]
  boxk5 = Box(s: xk5)
  yk5 = bang(xk5)
  xk5 = xk5 + "+"
  midk5 = xk5
  xk5 = xk5 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk5 + "|" + at(listk5, 0) + "|" + boxk5.s + "|" + yk5 + "|" + midk5 + "|" + xk5 + "\n")
  var xk6 = grow("x", 0) + "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqr"
  oldk6 = xk6
  listk6 = [xk6]
  boxk6 = Box(s: xk6)
  yk6 = bang(xk6)
  xk6 = xk6 + "+"
  midk6 = xk6
  xk6 = xk6 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk6 + "|" + at(listk6, 0) + "|" + boxk6.s + "|" + yk6 + "|" + midk6 + "|" + xk6 + "\n")
  var xk7 = grow("x", 0) + "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefg"
  oldk7 = xk7
  listk7 = [xk7]
  boxk7 = Box(s: xk7)
  yk7 = bang(xk7)
  xk7 = xk7 + "+"
  midk7 = xk7
  xk7 = xk7 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk7 + "|" + at(listk7, 0) + "|" + boxk7.s + "|" + yk7 + "|" + midk7 + "|" + xk7 + "\n")
  var xk8 = grow("x", 0) + "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefgh"
  oldk8 = xk8
  listk8 = [xk8]
  boxk8 = Box(s: xk8)
  yk8 = bang(xk8)
  xk8 = xk8 + "+"
  midk8 = xk8
  xk8 = xk8 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk8 + "|" + at(listk8, 0) + "|" + boxk8.s + "|" + yk8 + "|" + midk8 + "|" + xk8 + "\n")
  var xk9 = grow("x", 0) + "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqr"
  oldk9 = xk9
  listk9 = [xk9]
  boxk9 = Box(s: xk9)
  yk9 = bang(xk9)
  xk9 = xk9 + "+"
  midk9 = xk9
  xk9 = xk9 + "ogon dłuższy niż piętnaście bajtów"
  terminal.write(oldk9 + "|" + at(listk9, 0) + "|" + boxk9.s + "|" + yk9 + "|" + midk9 + "|" + xk9 + "\n")
  var s0 = grow("", 1)
  keeps0 = s0
  s0 = s0 + s0
  terminal.write(s0 + "\n")
  s0 = s0 + "-" + s0
  terminal.write(s0 + "\n")
  s0 = s0 + s0 + s0
  terminal.write(s0 + "\n")
  s0 = s0 + "." + keeps0 + "." + s0 + "."
  terminal.write(s0 + " " + keeps0 + " " + to_string(len(s0)) + "\n")
  var s1 = grow("q", 1)
  keeps1 = s1
  s1 = s1 + s1
  terminal.write(s1 + "\n")
  s1 = s1 + "-" + s1
  terminal.write(s1 + "\n")
  s1 = s1 + s1 + s1
  terminal.write(s1 + "\n")
  s1 = s1 + "." + keeps1 + "." + s1 + "."
  terminal.write(s1 + " " + keeps1 + " " + to_string(len(s1)) + "\n")
  var s2 = grow("siedem!", 1)
  keeps2 = s2
  s2 = s2 + s2
  terminal.write(s2 + "\n")
  s2 = s2 + "-" + s2
  terminal.write(s2 + "\n")
  s2 = s2 + s2 + s2
  terminal.write(s2 + "\n")
  s2 = s2 + "." + keeps2 + "." + s2 + "."
  terminal.write(s2 + " " + keeps2 + " " + to_string(len(s2)) + "\n")
  var s3 = grow("piętnaście bajt", 1)
  keeps3 = s3
  s3 = s3 + s3
  terminal.write(s3 + "\n")
  s3 = s3 + "-" + s3
  terminal.write(s3 + "\n")
  s3 = s3 + s3 + s3
  terminal.write(s3 + "\n")
  s3 = s3 + "." + keeps3 + "." + s3 + "."
  terminal.write(s3 + " " + keeps3 + " " + to_string(len(s3)) + "\n")
  var s4 = grow("napis dłuższy niż piętnaście bajtów", 1)
  keeps4 = s4
  s4 = s4 + s4
  terminal.write(s4 + "\n")
  s4 = s4 + "-" + s4
  terminal.write(s4 + "\n")
  s4 = s4 + s4 + s4
  terminal.write(s4 + "\n")
  s4 = s4 + "." + keeps4 + "." + s4 + "."
  terminal.write(s4 + " " + keeps4 + " " + to_string(len(s4)) + "\n")
  var f = "rdzeń"
  f = upper(f) + "-" + f
  terminal.write(f + "\n")
  f = to_string(12345) + f + to_string(true)
  terminal.write(f + "\n")
  f = trim("   przycięty napis dłuższy niż bufor   ") + "/" + f
  terminal.write(f + "\n")
  g = join(["a", "b"], ",") + join(["c", "d"], ";") + f
  terminal.write(g + " " + f + "\n")
  f = "[" + f + "]"
  terminal.write(f + "\n")
  v0 = grow("", 1) + "0"
  v1 = grow("v", 1) + "1"
  v2 = grow("ośmbajtó", 1) + "2"
  v3 = grow("piętnaście bajt", 1) + "3"
  v4 = grow("szesnaście bajtów!", 1) + "4"
  v5 = grow("", 1) + "5"
  v6 = grow("v", 1) + "6"
  v7 = grow("ośmbajtó", 1) + "7"
  v8 = grow("piętnaście bajt", 1) + "8"
  v9 = grow("szesnaście bajtów!", 1) + "9"
  v10 = grow("", 1) + "10"
  v11 = grow("v", 1) + "11"
  v12 = grow("ośmbajtó", 1) + "12"
  v13 = grow("piętnaście bajt", 1) + "13"
  v14 = grow("szesnaście bajtów!", 1) + "14"
  v15 = grow("", 1) + "15"
  v16 = grow("v", 1) + "16"
  v17 = grow("ośmbajtó", 1) + "17"
  v18 = grow("piętnaście bajt", 1) + "18"
  v19 = grow("szesnaście bajtów!", 1) + "19"
  v20 = grow("", 1) + "20"
  v21 = grow("v", 1) + "21"
  v22 = grow("ośmbajtó", 1) + "22"
  v23 = grow("piętnaście bajt", 1) + "23"
  many = v0 + v1 + v2 + v3 + v4 + v5 + v6 + v7 + v8 + v9 + v10 + v11 + v12 + v13 + v14 + v15 + v16 + v17 + v18 + v19 + v20 + v21 + v22 + v23
  terminal.write(many + "\n")
  var acc = "start:"
  for r in [1, 2, 3]
    acc = acc + v0 + ", " + v1 + ", " + v2 + ", " + v3 + ", " + v4 + ", " + v5 + ", " + v6 + ", " + v7 + ", " + v8 + ", " + v9 + ", " + v10 + ", " + v11 + ", " + v12 + ", " + v13 + ", " + v14 + ", " + v15 + ", " + v16 + ", " + v17 + ", " + v18 + ", " + v19 + ", " + v20 + ", " + v21 + ", " + v22 + ", " + v23 + acc
    terminal.write(to_string(r) + " " + to_string(len(acc)) + " " + acc + "\n")
  var lit = "p"
  lit = lit + "0." + "1." + "2." + "3." + "4." + "5." + "6." + "7." + "8." + "9." + "10." + "11." + "12." + "13." + "14." + "15." + "16." + "17." + "18." + "19." + "20." + "21." + "22." + "23." + "24." + "25." + "26." + "27." + "28." + "29." + "30." + "31." + "32." + "33." + "34." + "35." + "36." + "37." + "38." + "39." + lit
  terminal.write(lit + "\n")
