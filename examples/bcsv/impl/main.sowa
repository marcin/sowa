fn main(terminal: Terminal, files: Files)
  match read_request(terminal.args())
    Failed f => fail(f.message, terminal)
    ShowHelp => terminal.write(help_text())
    ShowVersion => terminal.write("bcsv 0.1.3\n")
    Work w => run(w, terminal, files)

fn run(work: Work, terminal: Terminal, files: Files)
  match read_source(work.source, terminal, files)
    NotUtf8 => fail(source_name(work.source) + ": not UTF-8 text", terminal)
    NoFile => fail(source_name(work.source) + ": No such file or directory", terminal)
    FileRefused => fail(source_name(work.source) + ": cannot read this file", terminal)
    String text =>
      match answer(work.command, text, work.headers, work.dialect)
        Failed f => fail(f.message, terminal)
        String out => terminal.write(out)

fn source_name(source: Source) -> String
  match source
    Stdin => return "stdin"
    InFile f => return f.path

fn read_source(source: Source, terminal: Terminal, files: Files) -> String | ReadError | FileError
  match source
    Stdin => return to_text(terminal.read_bytes()) as String or return NotUtf8
    InFile f =>
      match files.read(f.path)
        NotText => return NotUtf8
        FileError e => return e
        String text => return text

fn fail(message: String, terminal: Terminal)
  terminal.write_error("bcsv: " + message + "\n")
  terminal.exit(2)
