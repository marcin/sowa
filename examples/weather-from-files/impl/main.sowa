fn main(terminal: Terminal, files: Files)
  match terminal.args()
    [path] =>
      match read_stats(path, files, terminal)
        NoFile => fail("nie ma pliku " + path, terminal)
        FileRefused => fail("nie można czytać " + path, terminal)
        Map stats => terminal.write(report(stats))
    _ => fail("użycie: sowa run examples/weather-from-files -- PLIK", terminal)

fn fail(message: String, terminal: Terminal)
  terminal.write_error(message + "\n")
  terminal.exit(1)
