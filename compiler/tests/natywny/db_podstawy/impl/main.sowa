type User
  name: String
  age: Int
  tags: List<String>
  born: Date
  balance: Money

fn show(t: Terminal, db: Db, k: String)
  match db.get<User>("users", key: k)
    User u => t.write(k + " " + u.name + " " + to_string(u.age) + " " + join(u.tags, ",") + " " + to_string(u.born) + " " + to_string(u.balance) + "\n")
    NoRow => t.write(k + " brak\n")

fn names(db: DbRead) -> List<String>
  return db.all<User>("users").map(u => u.name)

fn older(db: Db, k: String) -> Int | NoRow
  u = db.get<User>("users", key: k) as User or return NoRow
  db.save("users", key: k, value: u with age: u.age + 1)
  return u.age + 1

fn main(terminal: Terminal, db: Db)
  d = parse_date("1990-05-05") as Date or return
  a = User(name: "Ala z bardzo długim nazwiskiem", age: 30, tags: ["x", "y"], born: d, balance: 12.34)
  show(terminal, db, "a")
  db.save("users", key: "a", value: a)
  db.save("users", key: "b", value: a with name: "Bob", tags: [], balance: -0.01)
  show(terminal, db, "a")
  show(terminal, db, "b")
  db.save("users", key: "a", value: a with age: 31)
  show(terminal, db, "a")
  terminal.write(to_json(names(db)) + "\n")
  terminal.write(to_json(older(db, "b")) + "\n")
  terminal.write(to_json(older(db, "zz")) + "\n")
  show(terminal, db, "b")
  db.delete("users", key: "a")
  db.delete("users", key: "nie ma")
  show(terminal, db, "a")
  terminal.write(to_json(names(db)) + "\n")
  var i = 0
  while i < 30
    db.save("users", key: to_string(i), value: a with age: i)
    i = i + 1
  us = db.all<User>("users")
  terminal.write(to_string(len(us)) + " " + to_string(sum(us.map(u => u.age))) + " " + to_json(us.map(u => u.age)) + "\n")
  terminal.write(to_json(db.all<User>("pusta")) + "\n")
  db.save("n", key: "x", value: [1, 2, 3])
  xs = db.get<List<Int>>("n", key: "x") as List<Int> or []
  terminal.write(to_json(xs + [4]) + "\n")
