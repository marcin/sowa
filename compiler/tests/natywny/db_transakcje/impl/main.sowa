type Acc
  money: Int

fn move(db: Db, a: String, b: String, n: Int) -> String | NoRow | DbError
  return db.transaction(tx =>
    x = tx.get<Acc>("acc", key: a) as Acc or return NoRow
    tx.save("acc", key: a, value: x with money: x.money - n)
    y = tx.get<Acc>("acc", key: b) as Acc or return NoRow
    tx.save("acc", key: b, value: y with money: y.money + n)
    return "przelano " + to_string(n)
  )

fn state(db: Db) -> String
  return join(db.all<Acc>("acc").map(x => to_string(x.money)), " ")

fn main(terminal: Terminal, db: Db)
  for k in ["a", "b"]
    db.save("acc", key: k, value: Acc(money: 100))
  terminal.write(to_json(move(db, "a", "b", 30)) + "\n")
  terminal.write(state(db) + "\n")
  terminal.write(to_json(move(db, "a", "nie ma", 30)) + "\n")
  terminal.write(state(db) + "\n")
  note = "zewnętrzna wartość w lambdzie transakcji"
  res = db.transaction(tx =>
    tx.save("acc", key: "c", value: Acc(money: len(note)))
    y = tx.get<Acc>("acc", key: "zz")
    match y
      Acc v => return v.money
      NoRow => return 0 - len(note)
  )
  terminal.write(to_json(res) + "\n")
  terminal.write(state(db) + "\n")
  z = 0
  match db.transaction(tx =>
    tx.save("acc", key: "a", value: Acc(money: 1))
    return 10 / z
  )
    Int n => terminal.write(to_string(n) + "\n")
    DbError => terminal.write("cofnięte " + state(db) + "\n")
