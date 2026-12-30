fn half_turn() -> Float
  return 3.141592653589793

fn sine(angle: Float) -> Float
  var x = angle
  while x > half_turn()
    x = x - 2.0 * half_turn()
  while x < 0.0 - half_turn()
    x = x + 2.0 * half_turn()
  var r = abs(x)
  if r > half_turn() / 2.0
    r = half_turn() - r
  q = r * r
  s = r * (1.0 - q * (1.0 / 6.0 - q * (1.0 / 120.0 - q * (1.0 / 5040.0 - q / 362880.0))))
  if x < 0.0
    return 0.0 - s
  return s

fn cosine(angle: Float) -> Float
  return sine(angle + half_turn() / 2.0)

fn arc_tangent(x: Float) -> Float
  if x < 0.0
    return 0.0 - arc_tangent(0.0 - x)
  if x > 1.0
    return half_turn() / 2.0 - arc_tangent(1.0 / x)
  root = 1.7320508075688772
  if x > 0.2679491924311227
    return 0.5235987755982989 + small_arc((x * root - 1.0) / (root + x))
  return small_arc(x)

fn small_arc(y: Float) -> Float
  q = y * y
  return y * (1.0 - q * (1.0 / 3.0 - q * (1.0 / 5.0 - q * (1.0 / 7.0 - q * (1.0 / 9.0 - q * (1.0 / 11.0 - q / 13.0))))))
