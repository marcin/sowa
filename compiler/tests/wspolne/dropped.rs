// `_` to nie nazwa: pomija wartość, więc nie ma czego odczytać ani zmienić. Błąd zgłasza parser, który kończy na
// pierwszym, więc każdy przykład jest osobnym programem. Korzystają z tego bledy.rs i kompilator_w_sowie.rs,
// a poprawny program stoi w natywny/dropped_values.

pub const WRONG: &[(&str, &str)] = &[
    (
        "pominiete-odczyt",
        r#"fn f(n: Int) -> Int
  _ = n
  return _ + 1 // błąd: `_` pomija wartość, więc nie da się go odczytać
"#,
    ),
    (
        "pominiete-w-lambdzie",
        r#"fn f(xs: List<Int>) -> List<Int>
  return xs.map(_ => _ + 1) // błąd: `_` pomija wartość, więc nie da się go odczytać
"#,
    ),
    (
        "pominiete-w-petli",
        r#"fn f(xs: List<Int>) -> Int
  var sum = 0
  for _ in xs
    sum = sum + _ // błąd: `_` pomija wartość, więc nie da się go odczytać
  return sum
"#,
    ),
    (
        "pominiete-w-html",
        r#"fn f(name: String) -> Html
  _ = name
  return html"<b>{_}</b>" // błąd: `_` pomija wartość, więc nie da się go odczytać
"#,
    ),
    (
        "pominiete-metoda",
        r#"fn f(terminal: Terminal)
  _ = 1
  _.write("a") // błąd: `_` pomija wartość, więc nie da się go odczytać
"#,
    ),
    (
        "pominiete-var",
        r#"fn f(n: Int) -> Int
  var _ = n // błąd: `_` pomija wartość, więc nie ma przy nim `var`
  return n
"#,
    ),
    (
        "pominiete-bez-wyniku",
        r#"fn f(terminal: Terminal)
  _ = terminal.write("a") // błąd: Terminal.write nie ma wyniku, więc nie ma czego przypisać do _
  _ = terminal // błąd: terminal to uprawnienie (Terminal)
"#,
    ),
];
