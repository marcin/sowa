fn main(terminal: Terminal)
  var fs = [1.5, -2.0, 3]
  fs = fs + [4]
  fs = fs + [0.25, 7]
  terminal.write(to_json(fs) + " " + to_string(sum(fs)) + "\n")
  terminal.write(to_json(sort_by(fs, x => x)) + "\n")
  terminal.write(to_json(fs.map(x => x * 2)) + to_json(fs.filter(x => x > 1)) + to_json(fs.reverse()) + "\n")
  terminal.write(to_json(distinct([1.0, 2.0, 1, 2.5])) + "\n")
  var bs = [true, false]
  bs = bs + [true]
  bs = bs + bs.map(b => not b)
  terminal.write(to_json(bs) + to_json(distinct(bs)) + to_json(bs.filter(b => b)) + to_json(sort_by(bs, b => to_string(b))) + "\n")
  var ss = ["beta", "", "alfa", "żuk", "zebra", "długi tekst ponad piętnaście bajtów"]
  ss = ss + ["alfa"]
  ss = ss + [ss + [""] == ss + [""]].map(b => to_string(b))
  terminal.write(join(sort_by(ss, s => s), "|") + "\n")
  terminal.write(join(sort_by(ss, s => len(s)), "|") + "\n")
  terminal.write(join(distinct(ss), "|") + "\n")
  terminal.write(join(ss.map(s => "<" + s + ">"), "") + "\n")
  terminal.write(join(ss.map(s => upper(s)), "|") + "\n")
  terminal.write(join(ss.filter(s => len(s) > 3).map(s => s + s), "|") + "\n")
  terminal.write(join(ss.reverse(), "|") + "\n")
  terminal.write(at(ss, 5) + "\n")
  first = at(ss, 0)
  ss = ss.map(s => s + "!")
  terminal.write(first + " " + join(ss, "") + "\n")
  words = split("raz dwa trzy raz dwa raz", " ")
  terminal.write(join(distinct(words), ",") + " " + to_string(len(words.filter(w => w == "raz"))) + "\n")
  terminal.write(to_json(words.map(w => len(w))) + "\n")
