type Task
  id: Int
  title: String(len(α) > 0)
type Few = List<Task>(len(α) < 3)
type Labels = Map<String, List<String>>

fn ints(text: String) -> String
  return to_json(text as List<Int> or return "nie lista")

fn few(text: String) -> String
  return to_json(text as Few or return "nie Few")

fn labels(text: String) -> String
  return to_json(text as Labels or return "nie Labels")

fn narrow(x: String | List<Int>) -> Int
  xs = x as List<Int> or return -1
  return len(xs)

fn nested(depth: Int) -> String
  var text = ""
  var left = depth
  while left > 0
    text = "[" + text + "]"
    left = left - 1
  return text

type Deep = List<Deep>

fn deep(depth: Int) -> String
  xs = nested(depth) as Deep or return "za głęboko"
  return "lista " + to_string(len(xs))

fn main(terminal: Terminal)
  for text in ["[1, 2]", " \n[]", "[1, \"2\"]", "[1.5]", "[1", "[1] x", "{}", "{\"0\": 1}", "null", "", "a=1"]
    terminal.write(ints(text) + "\n")
  for text in ["[{\"id\": 1, \"title\": \"a\", \"x\": []}]", "[{\"id\": 1, \"title\": \"\"}]", "[{\"id\": 1}]", "{\"id\": 1, \"title\": \"a\"}"]
    terminal.write(few(text) + "\n")
  for text in ["{\"title\": [\"puste\"], \"x\": []}", "{}", "{\"title\": \"puste\"}", "[]", "", "title=a"]
    terminal.write(labels(text) + "\n")
  for x in [narrow([1, 2]), narrow("[1, 2, 3]"), narrow("a")]
    terminal.write(to_string(x) + "\n")
  terminal.write(deep(1000) + "\n" + deep(1001) + "\n")
