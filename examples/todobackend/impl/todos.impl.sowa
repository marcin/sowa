fn list_todos(db: DbRead) -> List<Todo>
  return sort_by(sort_by(db.all<Todo>("todos"), t => t.id), t => t.order)

fn find_todo(id: String, db: DbRead) -> Todo | InvalidId | NoTodo
  number = parse_int(id) as Int(α >= 0) or return InvalidId
  return db.get<Todo>("todos", key: to_string(number)) as Todo or return NoTodo

fn add_todo(input: NewTodo, db: Db) -> Todo | InvalidTitle | StorageFailed
  title = trim(input.title) as Title or return InvalidTitle
  match db.transaction(tx =>
    todo = Todo(
      id: next_id(tx),
      title: title,
      completed: input.completed as Bool or false,
      order: input.order as Int or 0,
    )
    return saved(todo, tx)
  )
    Todo todo => return todo
    DbError   => return StorageFailed

fn next_id(db: Db) -> Int(α > 0)
  last = db.get<Int>("counters", key: "todos") as Int(α >= 0) or 0
  db.save("counters", key: "todos", value: last + 1)
  return last + 1

fn saved(todo: Todo, db: Db) -> Todo
  db.save("todos", key: to_string(todo.id), value: todo)
  return todo

fn change_todo(id: String, patch: TodoPatch, db: Db) -> Todo | InvalidTitle | InvalidId | NoTodo
  todo = try find_todo(id, db)
  title = trim(patch.title as String or todo.title) as Title or return InvalidTitle
  completed = patch.completed as Bool or todo.completed
  order = patch.order as Int or todo.order
  return saved(todo with title: title, completed: completed, order: order, db)

fn toggle_todo(id: String, db: Db) -> Todo | InvalidId | NoTodo
  todo = try find_todo(id, db)
  return saved(todo with completed: not todo.completed, db)

fn delete_todo(id: String, db: Db) -> Todo | InvalidId | NoTodo
  todo = try find_todo(id, db)
  db.delete("todos", key: to_string(todo.id))
  return todo

fn delete_todos(db: Db) -> Int | StorageFailed
  match db.transaction(tx =>
    todos = tx.all<Todo>("todos")
    for todo in todos
      tx.delete("todos", key: to_string(todo.id))
    return len(todos)
  )
    Int count => return count
    DbError   => return StorageFailed
