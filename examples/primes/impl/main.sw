fn main(terminal: Terminal, threads: Threads)
  terminal.write(to_string(primes_below(20000000, threads)) + "\n")

fn primes_below(end: Int, threads: Threads) -> Int
  counts = threads.map(starts(end, 100000), from => count_primes(from, smaller(from + 100000, end)))
  return sum(counts)

fn smaller(a: Int, b: Int) -> Int
  if a < b
    return a
  return b

fn starts(end: Int, size: Int) -> List<Int>
  var out = []
  var from = 0
  while from < end
    out = out + [from]
    from = from + size
  return out

fn count_primes(from: Int, to: Int) -> Int
  var count = 0
  var n = from
  while n < to
    if is_prime(n)
      count = count + 1
    n = n + 1
  return count

fn is_prime(n: Int) -> Bool
  if n < 2
    return false
  var d = 2
  while d * d <= n
    if n % d == 0
      return false
    d = d + 1
  return true
