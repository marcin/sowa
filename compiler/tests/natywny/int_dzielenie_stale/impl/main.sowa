fn show(n: Int, k: Int) -> String
  return to_string(n / k) + " " + to_string(n % k)

fn by0(n: Int) -> String
  return to_string(n / 1) + " " + to_string(n % 1)

fn by1(n: Int) -> String
  return to_string(n / 2) + " " + to_string(n % 2)

fn by2(n: Int) -> String
  return to_string(n / 4) + " " + to_string(n % 4)

fn by3(n: Int) -> String
  return to_string(n / 8) + " " + to_string(n % 8)

fn by4(n: Int) -> String
  return to_string(n / 16) + " " + to_string(n % 16)

fn by5(n: Int) -> String
  return to_string(n / 1024) + " " + to_string(n % 1024)

fn by6(n: Int) -> String
  return to_string(n / 65536) + " " + to_string(n % 65536)

fn by7(n: Int) -> String
  return to_string(n / 4294967296) + " " + to_string(n % 4294967296)

fn by8(n: Int) -> String
  return to_string(n / 4503599627370496) + " " + to_string(n % 4503599627370496)

fn by9(n: Int) -> String
  return to_string(n / 3) + " " + to_string(n % 3)

fn by10(n: Int) -> String
  return to_string(n / 5) + " " + to_string(n % 5)

fn by11(n: Int) -> String
  return to_string(n / 7) + " " + to_string(n % 7)

fn by12(n: Int) -> String
  return to_string(n / 10) + " " + to_string(n % 10)

fn by13(n: Int) -> String
  return to_string(n / 100) + " " + to_string(n % 100)

fn by14(n: Int) -> String
  return to_string(n / 1000000007) + " " + to_string(n % 1000000007)

fn by15(n: Int) -> String
  return to_string(n / 9007199254740991) + " " + to_string(n % 9007199254740991)

fn by16(n: Int) -> String
  return to_string(n / -1) + " " + to_string(n % -1)

fn by17(n: Int) -> String
  return to_string(n / -2) + " " + to_string(n % -2)

fn by18(n: Int) -> String
  return to_string(n / -4) + " " + to_string(n % -4)

fn by19(n: Int) -> String
  return to_string(n / -8) + " " + to_string(n % -8)

fn by20(n: Int) -> String
  return to_string(n / -1024) + " " + to_string(n % -1024)

fn by21(n: Int) -> String
  return to_string(n / -4503599627370496) + " " + to_string(n % -4503599627370496)

fn by22(n: Int) -> String
  return to_string(n / -3) + " " + to_string(n % -3)

fn by23(n: Int) -> String
  return to_string(n / -10) + " " + to_string(n % -10)

fn by24(n: Int) -> String
  return to_string(n / -9007199254740991) + " " + to_string(n % -9007199254740991)

fn main(terminal: Terminal)
  nums = [0, 1, -1, 2, -2, 3, -3, 7, -7, 8, -8, 9, -9, 15, -15, 16, -16, 17, -17, 1023, -1023, 1024, -1024, 1025, -1025, 2147483648, -2147483649, 4503599627370496, -4503599627370496, 4503599627370497, -4503599627370497, 9007199254740991, -9007199254740991, 9007199254740990, -9007199254740990]
  for n in nums
    terminal.write(to_string(n) + ": " + by0(n) + "," + by1(n) + "," + by2(n) + "," + by3(n) + "," + by4(n) + "," + by5(n) + "," + by6(n) + "," + by7(n) + "," + by8(n) + "," + by9(n) + "," + by10(n) + "," + by11(n) + "," + by12(n) + "," + by13(n) + "," + by14(n) + "," + by15(n) + "," + by16(n) + "," + by17(n) + "," + by18(n) + "," + by19(n) + "," + by20(n) + "," + by21(n) + "," + by22(n) + "," + by23(n) + "," + by24(n) + "\n")
  ks = [1, 2, 4, 8, 16, 1024, 65536, 4294967296, 4503599627370496, 3, 5, 7, 10, 100, 1000000007, 9007199254740991, -1, -2, -4, -8, -1024, -4503599627370496, -3, -10, -9007199254740991]
  for n in nums
    var line = ""
    for k in ks
      line = line + show(n, k) + ";"
    terminal.write(line + "\n")
  var h = -9007199254740991
  var steps = 0
  while h != 0
    terminal.write(to_string(h % 2) + to_string(h % 8) + " ")
    h = h / 8
    steps = steps + 1
  terminal.write(to_string(steps) + "\n")
