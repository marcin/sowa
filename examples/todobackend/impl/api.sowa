fn main(db: Db, web: Server)
  web.serve(req => handle(req, db))

fn handle(req: Request, db: Db) -> Response
  match req.method, segments(req.path)
    Get,    ["todos"]                       => return Ok(body: list_todos(db).map(t => view(t)))
    Post,   ["todos"]                       => return post_todo(req.body, db)
    Delete, ["todos"]                       => return clear_todos(db)
    Get,    ["todos", id]                   => return get_todo(id, db)
    Patch,  ["todos", id]                   => return patch_todo(id, req.body, db)
    Delete, ["todos", id]                   => return remove_todo(id, db)
    Get,    ["htmx", "todos"]               => return Ok(body: todo_list(req.query, db))
    Post,   ["htmx", "todos"]               => return post_form(req.body, db)
    Patch,  ["htmx", "todos", id, "toggle"] => return toggle_item(id, db)
    Delete, ["htmx", "todos", id]           => return remove_item(id, db)
    _ => return NotFound(body: "Not Found")

// ---------- REST API ----------

fn view(todo: Todo) -> TodoView
  return TodoView(
    id: todo.id,
    title: todo.title,
    completed: todo.completed,
    order: todo.order,
    url: "http://127.0.0.1:3000/todos/" + to_string(todo.id),
  )

fn api_error(error: TodoError) -> Response
  match error
    InvalidTitle  => return BadRequest(body: ApiError(code: "invalid_title", message: "title is required"))
    InvalidId     => return BadRequest(body: ApiError(code: "invalid_id", message: "invalid todo id"))
    NoTodo        => return NotFound(body: ApiError(code: "not_found", message: "todo not found"))
    StorageFailed => return InternalServerError(body: ApiError(code: "store_error", message: "could not save, try again"))

fn invalid_json(message: String) -> Response
  return BadRequest(body: ApiError(code: "invalid_json", message: message))

fn get_todo(id: String, db: DbRead) -> Response
  match find_todo(id, db)
    Todo todo => return Ok(body: view(todo))
    TodoError e => return api_error(e)

fn post_todo(body: String, db: Db) -> Response
  input = body as NewTodo or
    return invalid_json("expected title (text) and optional completed (true or false) and order (integer)")
  match add_todo(input, db)
    Todo todo => return Created(body: view(todo))
    TodoError e => return api_error(e)

fn patch_todo(id: String, body: String, db: Db) -> Response
  patch = body as TodoPatch or
    return invalid_json("expected any of: title (text), completed (true or false), order (integer)")
  match change_todo(id, patch, db)
    Todo todo => return Ok(body: view(todo))
    TodoError e => return api_error(e)

fn remove_todo(id: String, db: Db) -> Response
  match delete_todo(id, db)
    Todo => return NoContent
    TodoError e => return api_error(e)

fn clear_todos(db: Db) -> Response
  match delete_todos(db)
    Int           => return Ok(body: [])
    StorageFailed => return api_error(StorageFailed)

// ---------- fragmenty HTML dla HTMX ----------

type FilterQuery
  filter: String | NoField

type TodoForm
  title: String | NoField

fn filtered(todos: List<Todo>, query: String) -> List<Todo>
  form = query as FilterQuery or return todos
  match form.filter
    "active"    => return todos.filter(t => not t.completed)
    "completed" => return todos.filter(t => t.completed)
    _           => return todos

fn todo_list(query: String, db: DbRead) -> Html
  todos = list_todos(db)
  return html"
    <ul id="todo-list">
      {filtered(todos, query).map(t => todo_item(t))}
    </ul>
    {stats(todos)}
    "

fn stats(todos: List<Todo>) -> Html
  left = len(todos.filter(t => not t.completed))
  return html"
    <span id="todo-stats" hx-swap-oob="outerHTML">{left} left</span>
    "

fn todo_item(todo: Todo) -> Html
  path = "/htmx/todos/" + to_string(todo.id)
  var checked = html""
  if todo.completed
    checked = html" checked"
  return html"
    <li id="todo-{todo.id}">
      <label><input type="checkbox"{checked} hx-patch="{path}/toggle" hx-target="closest li" hx-swap="outerHTML">{todo.title}</label>
      <button type="button" hx-delete="{path}" hx-target="closest li" hx-swap="outerHTML">x</button>
    </li>
    "

fn text_error(error: TodoError) -> Response
  match error
    InvalidTitle  => return BadRequest(body: "title required")
    InvalidId     => return BadRequest(body: "invalid id")
    NoTodo        => return NotFound(body: "not found")
    StorageFailed => return api_error(StorageFailed)

fn post_form(body: String, db: Db) -> Response
  form = body as TodoForm or return BadRequest(body: "invalid form")
  title = form.title as String or ""
  match add_todo(NewTodo(title: title, completed: NoField, order: NoField), db)
    Todo => return Ok(body: todo_list("", db))
    TodoError e => return text_error(e)

fn toggle_item(id: String, db: Db) -> Response
  match toggle_todo(id, db)
    Todo todo => return Ok(body: html"{todo_item(todo)}{stats(list_todos(db))}")
    TodoError e => return text_error(e)

fn remove_item(id: String, db: Db) -> Response
  match delete_todo(id, db)
    Todo => return Ok(body: stats(list_todos(db)))
    TodoError e => return text_error(e)
