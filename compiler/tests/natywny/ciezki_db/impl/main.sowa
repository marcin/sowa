type Note
  text: String
  tags: List<String>

fn main(terminal: Terminal, db: Db)
  var check = 0
  var r = 0
  while r < 199188
    k = "klucz " + to_string(r % 50)
    db.save("notes", key: k, value: Note(text: "notatka o sporej długości " + to_string(r), tags: ["a", "b"]))
    n = db.get<Note>("notes", key: k) as Note or return
    check = check + len(n.text)
    if r % 100 == 0
      check = check + len(db.all<Note>("notes"))
    r = r + 1
  terminal.write(to_string(check) + "\n")
