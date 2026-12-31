fn main(terminal: Terminal, files: Files)
  match read_request(terminal.args())
    Failed f => fail(f.message, terminal)
    ShowHelp => terminal.write(help_text())
    ShowVersion => terminal.write("bcsv 0.1.3\n")
    Work w => run(w, terminal, files)

fn run(work: Work, terminal: Terminal, files: Files)
  match read_and_answer(work, terminal, files)
    NotUtf8 => fail(source_name(work.source) + ": not UTF-8 text", terminal)
    NoFile => fail(source_name(work.source) + ": No such file or directory", terminal)
    FileRefused => fail(source_name(work.source) + ": cannot read this file", terminal)
    Failed f => fail(f.message, terminal)
    pieces =>
      for piece in pieces
        terminal.write(piece)

fn source_name(source: Source) -> String
  match source
    Stdin => return "stdin"
    InFile f => return f.path

fn fail(message: String, terminal: Terminal)
  terminal.write_error("bcsv: " + message + "\n")
  terminal.exit(2)
