fn add(out: Out, words: List<Int>) -> Out
  return out with words: out.words + words

fn add_call(out: Out, symbol: Symbol) -> Out
  place = len(out.words)
  return add((out with refs: out.refs + [Reference(at: place, page: false, symbol: symbol)]), [2483027968]) // 94000000

fn add_address(out: Out, d: Int, symbol: Symbol) -> Out
  place = len(out.words)
  // adrp 90000000 i add 91000000
  words = [2415919104 + d, 2432696320 + d * 32 + d]
  return add((out with refs: out.refs + [Reference(at: place, page: true, symbol: symbol)]), words)

fn add_jump(out: Out, to: Int) -> Out
  place = len(out.words)
  return add((out with patches: out.patches + [Skip(at: place, to: to)]), [jump_word()])
