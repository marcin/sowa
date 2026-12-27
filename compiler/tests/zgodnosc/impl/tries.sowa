fn tried(text: String, m: Map<String, Int>) -> Int | NotANumber | NoKey
  return try parse_int(text) + try get(m, text)

// `try` w transakcji kończy transakcję, a ta zwraca błąd.
fn in_transaction(text: String, db: Db) -> Int | NotANumber | DbError
  return db.transaction(tx =>
    n = try parse_int(text)
    tx.save("tries", key: text, value: n)
    return n + 1
  )
