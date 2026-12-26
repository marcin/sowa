fn main(terminal: Terminal)
  n = parse_int(trim(terminal.read())) as Int or 0
  sizes = [len(local(n)), len(through_call(n)), in_field(n).total, len(in_step(n).names), len(window(n)), len(nested(n))]
  terminal.write(join(sizes.map(x => to_string(x)), " ") + "\n")
  text = to_json(in_step(n))
  back = text as State
  terminal.write(to_string(back == in_field(n)) + " " + to_string(to_json(back) == text) + "\n")

fn local(n: Int) -> Map<String, Int>
  var counts = empty_map()
  var i = 0
  while i < n
    word = "k" + to_string(i)
    counts = put(counts, word, (get(counts, word) as Int or 0) + 1)
    i = i + 1
  return counts

fn added(counts: Map<String, Int>, word: String) -> Map<String, Int>
  return put(counts, word, (get(counts, word) as Int or 0) + 1)

fn through_call(n: Int) -> Map<String, Int>
  var counts = empty_map()
  var i = 0
  while i < n
    counts = added(counts, "k" + to_string(i))
    i = i + 1
  return counts

fn in_field(n: Int) -> State
  var state = State(counts: empty_map(), names: [], total: 0)
  var i = 0
  while i < n
    word = "k" + to_string(i)
    state = state with counts: put(state.counts, word, (get(state.counts, word) as Int or 0) + 1), names: state.names + [word], total: state.total + 1
    i = i + 1
  return state

fn step(state: State, word: String) -> State
  seen = get(state.counts, word) as Int or 0
  return state with counts: added(state.counts, word), names: state.names + [word], total: state.total + seen + 1

fn in_step(n: Int) -> State
  var state = State(counts: empty_map(), names: [], total: 0)
  var i = 0
  while i < n
    state = step(state, "k" + to_string(i))
    i = i + 1
  return state

fn window(n: Int) -> Map<Int, Int>
  var m = empty_map()
  var i = 0
  while i < n
    m = put(m, i, i)
    if i >= 1000
      m = drop_key(m, i - 1000)
    i = i + 1
  return m

fn nested(n: Int) -> Map<Int, Map<Int, Int>>
  var m = empty_map()
  var i = 0
  while i < n
    k = i % 3
    one = get(m, k) as Map<Int, Int> or empty_map()
    m = put(m, k, put(one, i, i))
    i = i + 1
  return m
