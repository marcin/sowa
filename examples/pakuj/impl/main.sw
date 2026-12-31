// Człowiek nie musi tego czytać.

fn report(text: String) -> String
  data = to_bytes(text)
  return to_string(len(data)) + " → " + to_string(len(gzip.pack(data))) + "\n"

fn main(terminal: Terminal)
  terminal.write(report(terminal.read()))
