fn send(to: String, body: String | Html, mailer: Mailer) -> String
  match mailer.send(to, "Temat: " + to, body)
    Sent => return "wysłano do " + to
    MailRejected => return "odrzucone " + to
    MailTimeout => return "czas " + to

fn all(xs: List<String>, mailer: Mailer) -> Int | MailError
  var n = 0
  for x in xs
    try mailer.send(x, "s", html"<b>{x}</b>")
    n = n + 1
  return n

fn main(terminal: Terminal, mailer: Mailer)
  terminal.write(send("a@b.pl", "treść wiadomości dłuższa niż piętnaście", mailer) + "\n")
  terminal.write(send("zły adres", html"<p>x</p>", mailer) + "\n")
  match all(["a@b.pl", "c@d.pl"], mailer)
    Int n => terminal.write(to_string(n) + "\n")
    _ => terminal.write("błąd\n")
