# API

REST API z publicznego opisu [Todo-Backend](https://todobackend.com) i fragmenty HTML dla [HTMX](https://htmx.org). Wszystko poza stroną główną obsługuje {handle}.

| Zapytanie | Co robi | Odpowiedź |
|---|---|---|
| `GET /todos` | podaje listę zadań | 200 i lista |
| `POST /todos` | dodaje zadanie | 201 i zadanie |
| `DELETE /todos` | usuwa wszystkie zadania | 200 i `[]` |
| `GET /todos/7` | podaje jedno zadanie | 200 i zadanie |
| `PATCH /todos/7` | zmienia tylko podane pola | 200 i zadanie |
| `DELETE /todos/7` | usuwa zadanie | 204 |
| `GET /htmx/todos?filter=active` | podaje listę, całą albo z filtrem `active` lub `completed` | 200, `<ul>` i licznik |
| `POST /htmx/todos` | dodaje zadanie z pola `title` formularza | 200, `<ul>` i licznik |
| `PATCH /htmx/todos/7/toggle` | zmienia zrobione w niezrobione i odwrotnie | 200, `<li>` i licznik |
| `DELETE /htmx/todos/7` | usuwa zadanie | 200 i licznik |
| `GET /` | strona z `impl/public` | 200 |

## Zadanie

```json
{"id": 1, "title": "mleko", "completed": false, "order": 0, "url": "http://127.0.0.1:3000/todos/1"}
```

`POST` wymaga tylko `title`. `PATCH` zmienia pola, które dostał, a reszty nie rusza:

```sowa
added = handle(Request(method: Post, path: "/todos", query: "", body: "{\"title\": \"mleko\", \"order\": 5}"), db)
added == Created(body: view(Todo(id: 1, title: "mleko", completed: false, order: 5)))

changed = handle(Request(method: Patch, path: "/todos/1", query: "", body: "{\"completed\": true}"), db)
changed == Ok(body: view(Todo(id: 1, title: "mleko", completed: true, order: 5)))

handle(Request(method: Delete, path: "/todos/1", query: "", body: ""), db) == NoContent
handle(Request(method: Get, path: "/todos", query: "", body: ""), db) == Ok(body: [])
```

Lista idzie od najmniejszego `order`, a przy równych od najstarszego zadania ({list_todos}):

```sowa
late = try add_todo(NewTodo(title: "potem", completed: NoField, order: 2), db)
first = try add_todo(NewTodo(title: "najpierw", completed: NoField, order: 1), db)
second = try add_todo(NewTodo(title: "zaraz", completed: NoField, order: 1), db)
list_todos(db) == [first, second, late]
```

Numer usuniętego zadania nie wraca, więc stary adres nigdy nie pokaże innego zadania:

```sowa
milk = try add_todo(NewTodo(title: "mleko", completed: NoField, order: NoField), db)
delete_todos(db) == 1
bread = try add_todo(NewTodo(title: "chleb", completed: NoField, order: NoField), db)
bread.id == milk.id + 1
```

## Błędy

Błąd REST API to JSON z polami `code` i `message`:

| `code` | HTTP | Kiedy |
|---|---|---|
| `invalid_json` | 400 | treść nie jest JSON-em albo pole ma zły typ, np. `null` |
| `invalid_title` | 400 | tytuł jest pusty albo ma same spacje |
| `invalid_id` | 400 | numer w adresie nie jest liczbą |
| `not_found` | 404 | nie ma takiego zadania |
| `store_error` | 500 | baza nie zapisała zmiany |

```sowa
blank = handle(Request(method: Post, path: "/todos", query: "", body: "{\"title\": \"  \"}"), db)
blank == BadRequest(body: ApiError(code: "invalid_title", message: "title is required"))

missing = handle(Request(method: Delete, path: "/todos/1", query: "", body: ""), db)
missing == NotFound(body: ApiError(code: "not_found", message: "todo not found"))
```

`PATCH` z błędem niczego nie zmienia, także pól, które były poprawne:

```sowa
milk = try add_todo(NewTodo(title: "mleko", completed: NoField, order: NoField), db)
body = "{\"completed\": true, \"order\": null}"
handle(Request(method: Patch, path: "/todos/1", query: "", body: body), db) is BadRequest
find_todo("1", db) == milk
```

Pod `/htmx/` treścią błędu jest sam komunikat, np. `title required`, a pod nieznanym adresem 404 i `Not Found`.

## HTMX

{todo_item} to jeden wiersz listy. Tytuł wpisany jako HTML zostaje tekstem:

```sowa
todo_item(Todo(id: 1, title: "<b>mleko</b>", completed: true, order: 0)) == html"
  <li id="todo-1">
    <label><input type="checkbox" checked hx-patch="/htmx/todos/1/toggle" hx-target="closest li" hx-swap="outerHTML">&lt;b&gt;mleko&lt;/b&gt;</label>
    <button type="button" hx-delete="/htmx/todos/1" hx-target="closest li" hx-swap="outerHTML">x</button>
  </li>
  "
```

Do każdej odpowiedzi HTMX dołączony jest licznik niezrobionych zadań. HTMX wstawia go w stronę obok głównej podmiany (`hx-swap-oob`):

```html
<span id="todo-stats" hx-swap-oob="outerHTML">1 left</span>
```

## Adres i dostęp

Pełny adres zadania w `url` składa {view}. Publiczny adres serwera jest w niej wpisany na stałe, bo program nie wie, pod jakim adresem widzą go inni. Kto zmienia `listen` w `sowa.toml` albo stawia serwer za proxy, zmienia też {view}.

Serwer słucha tylko na tym komputerze, ale `cors = "*"` pozwala dowolnej stronie otwartej w przeglądarce czytać i zmieniać zadania. Wymagają tego publiczne testy Todo-Backend, które działają z innego adresu. W prawdziwej aplikacji wpisz adres swojej strony albo usuń `cors`: strona z `impl/public` go nie potrzebuje.
