fn read_number(text: String) -> Float | NotANumber
  // Zwykły zapis czyta parse_float. Sam pomija spacje na brzegach, więc trzeba sprawdzić, czy ich nie było.
  simple = parse_float(text)
  if simple is not NotANumber && trim(text) == text
    return simple
  if not matches(text, "^[+-]?([0-9]+[.]?[0-9]*|[.][0-9]+)([eE][+-]?[0-9]+)?$")
    return NotANumber
  // Zostają zapisy, których parse_float nie zna: plus oraz kropka bez cyfr z jednej strony.
  body = drop_prefix(drop_prefix(text, "+"), "-")
  var full = "0" + body
  if matches(body, "[.]([eE]|$)")
    full = join(split(full, "."), ".0")
  if starts_with(text, "-")
    full = "-" + full
  return parse_float(full)

fn number_order(a: String, b: String) -> Order | NotANumber
  x = try read_number(a)
  y = try read_number(b)
  if x < y
    return Before
  if x > y
    return After
  // Float gubi końcowe cyfry długich liczb całkowitych, więc przy remisie rozstrzygają same cyfry.
  digits_a = drop_prefix(drop_prefix(a, "+"), "-")
  digits_b = drop_prefix(drop_prefix(b, "+"), "-")
  if not only_digits(digits_a) || not only_digits(digits_b)
    return Same
  if x < 0.0
    return digits_order(digits_b, digits_a)
  return digits_order(digits_a, digits_b)

fn digits_order(a: String, b: String) -> Order
  short_a = drop_zeros(a)
  short_b = drop_zeros(b)
  if len(short_a) < len(short_b) || (len(short_a) == len(short_b) && short_a < short_b)
    return Before
  if short_a == short_b
    return Same
  return After

fn number_text(x: Float) -> String
  text = to_string(x)
  size = abs(x)
  if size >= 10000000000000000.0
    digits = drop_prefix(text, "-")
    return sign(x) + mantissa(digits) + "e" + to_string(len(digits) - 1)
  if size < 0.0001 && size > 0.0
    decimals = drop_prefix(drop_prefix(text, "-"), "0.")
    digits = drop_zeros(decimals)
    return sign(x) + mantissa(digits) + "e-" + to_string(len(decimals) - len(digits) + 1)
  if contains(text, ".")
    return text
  return text + ".0"

fn sign(x: Float) -> String
  if x < 0.0
    return "-"
  return ""

// Cyfry bez zer na końcu, z kropką po pierwszej.
fn mantissa(digits: String) -> String
  var out = ""
  var zeros = ""
  for digit in chars(digits)
    if digit == "0"
      zeros = zeros + digit
    else
      if len(out) == 1
        out = out + "."
      out = out + zeros + digit
      zeros = ""
  return out

fn drop_zeros(text: String) -> String
  var out = text
  while starts_with(out, "0")
    out = drop_prefix(out, "0")
  return out
