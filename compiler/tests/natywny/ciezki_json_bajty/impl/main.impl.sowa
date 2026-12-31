type Row
  id: Int
  name: String
  vals: List<Int>

type Doc
  rows: List<Row>

fn main(terminal: Terminal)
  var check = 0
  var r = 0
  while r < 22846
    var rows = []
    var i = 0
    while i < 60
      rows = rows + [Row(id: i, name: "wiersz " + to_string(i * r), vals: [i, i + 1, r])]
      i = i + 1
    s = to_json(Doc(rows: rows))
    back = s as Doc or Doc(rows: [])
    b = to_bytes(s)
    var all = b + b
    all = all + all
    t = to_text(b) as String or ""
    check = check + len(back.rows) + len(all) + len(to_hex(b)) + len(t)
    r = r + 1
  terminal.write(to_string(check) + "\n")
