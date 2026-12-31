fn is_prim(name: String) -> Bool
  return name == "Int" || name == "Money" || name == "Float" || name == "String" || name == "Bool"
    || name == "Html" || name == "Date" || name == "DateTime" || name == "Bytes"

fn is_cap(name: String) -> Bool
  return name == "Db" || name == "DbRead" || name == "Clock" || name == "Http" || name == "Mailer"
    || name == "Server" || name == "Random" || name == "Terminal" || name == "Files"
    || name == "ExecutableFiles" || name == "Window" || name == "Speaker" || name == "Threads"

fn key_types() -> List<String>
  return ["Int", "String", "Bool", "Date", "DateTime"]

fn is_builtin_type(name: String) -> Bool
  return is_prim(name) || is_cap(name) || name == "List" || name == "Map" || builtin_record(name) is not NoKey
    || builtin_union(name) is not NoKey

fn builtin_record(name: String) -> List<BuiltinField> | NoKey
  match name
    "HttpRequest" =>
      return [
        BuiltinField(name: "method", shape: "Method"),
        BuiltinField(name: "path", shape: "String"),
        BuiltinField(name: "body", shape: "String")
      ]
    "HttpResponse" => return [BuiltinField(name: "status", shape: "Int"), BuiltinField(name: "body", shape: "String")]
    "ProgramResult" =>
      return [
        BuiltinField(name: "output", shape: "String"),
        BuiltinField(name: "errors", shape: "String"),
        BuiltinField(name: "code", shape: "Int")
      ]
    _ => return NoKey

fn builtin_union(name: String) -> List<String> | NoKey
  match name
    "Method" => return ["Get", "Post", "Put", "Patch", "Delete"]
    "MailError" => return ["MailRejected", "MailTimeout"]
    "FileError" => return ["NoFile", "FileRefused"]
    _ => return NoKey

fn builtin_fn(name: String) -> BuiltinFn | NoKey
  match name
    "segments" => return BuiltinFn(arity: 1, lambda: false)
    "parse_int" => return BuiltinFn(arity: 1, lambda: false)
    "parse_money" => return BuiltinFn(arity: 1, lambda: false)
    "parse_date" => return BuiltinFn(arity: 1, lambda: false)
    "to_string" => return BuiltinFn(arity: 1, lambda: false)
    "to_json" => return BuiltinFn(arity: 1, lambda: false)
    "round" => return BuiltinFn(arity: 2, lambda: false)
    "sum" => return BuiltinFn(arity: 1, lambda: false)
    "distinct" => return BuiltinFn(arity: 1, lambda: false)
    "sort_by" => return BuiltinFn(arity: 2, lambda: true)
    "len" => return BuiltinFn(arity: 1, lambda: false)
    "trim" => return BuiltinFn(arity: 1, lambda: false)
    "remove" => return BuiltinFn(arity: 2, lambda: false)
    "drop_prefix" => return BuiltinFn(arity: 2, lambda: false)
    "pad_left" => return BuiltinFn(arity: 3, lambda: false)
    "starts_with" => return BuiltinFn(arity: 2, lambda: false)
    "contains" => return BuiltinFn(arity: 2, lambda: false)
    "matches" => return BuiltinFn(arity: 2, lambda: false)
    "only_digits" => return BuiltinFn(arity: 1, lambda: false)
    "nip_checksum_ok" => return BuiltinFn(arity: 1, lambda: false)
    "valid_email" => return BuiltinFn(arity: 1, lambda: false)
    "lower" => return BuiltinFn(arity: 1, lambda: false)
    "upper" => return BuiltinFn(arity: 1, lambda: false)
    "at" => return BuiltinFn(arity: 2, lambda: false)
    "replace_at" => return BuiltinFn(arity: 3, lambda: false)
    "join" => return BuiltinFn(arity: 2, lambda: false)
    "chars" => return BuiltinFn(arity: 1, lambda: false)
    "char" => return BuiltinFn(arity: 1, lambda: false)
    "split" => return BuiltinFn(arity: 2, lambda: false)
    "parse_float" => return BuiltinFn(arity: 1, lambda: false)
    "to_float" => return BuiltinFn(arity: 1, lambda: false)
    "to_money" => return BuiltinFn(arity: 2, lambda: false)
    "floor" => return BuiltinFn(arity: 1, lambda: false)
    "abs" => return BuiltinFn(arity: 1, lambda: false)
    "sqrt" => return BuiltinFn(arity: 1, lambda: false)
    "empty_map" => return BuiltinFn(arity: 0, lambda: false)
    "get" => return BuiltinFn(arity: 2, lambda: false)
    "put" => return BuiltinFn(arity: 3, lambda: false)
    "drop_key" => return BuiltinFn(arity: 2, lambda: false)
    "has_key" => return BuiltinFn(arity: 2, lambda: false)
    "keys" => return BuiltinFn(arity: 1, lambda: false)
    "values" => return BuiltinFn(arity: 1, lambda: false)
    "group_by" => return BuiltinFn(arity: 2, lambda: true)
    "bytes" => return BuiltinFn(arity: 1, lambda: false)
    "to_bytes" => return BuiltinFn(arity: 1, lambda: false)
    "to_text" => return BuiltinFn(arity: 1, lambda: false)
    "to_hex" => return BuiltinFn(arity: 1, lambda: false)
    "bit_and" => return BuiltinFn(arity: 2, lambda: false)
    "bit_or" => return BuiltinFn(arity: 2, lambda: false)
    "bit_xor" => return BuiltinFn(arity: 2, lambda: false)
    "shift_left" => return BuiltinFn(arity: 2, lambda: false)
    "shift_right" => return BuiltinFn(arity: 2, lambda: false)
    _ => return NoKey

fn builtin_try(name: String) -> BuiltinTry | NoKey
  match name
    "parse_int" => return BuiltinTry(result: "Int", error: "NotANumber")
    "parse_money" => return BuiltinTry(result: "Money", error: "NotANumber")
    "parse_float" => return BuiltinTry(result: "Float", error: "NotANumber")
    "parse_date" => return BuiltinTry(result: "Date", error: "NotADate")
    "to_text" => return BuiltinTry(result: "String", error: "NotText")
    "get" => return BuiltinTry(result: "", error: "NoKey")
    _ => return NoKey

fn cap_methods(cap: String) -> List<String>
  match cap
    "Db" => return ["get", "all", "save", "delete", "transaction"]
    "DbRead" => return ["get", "all"]
    "Clock" => return ["now", "today"]
    "Http" => return ["post", "get"]
    "Mailer" => return ["send"]
    "Server" => return ["serve"]
    "Random" => return ["int", "choice"]
    "Terminal" => return ["args", "read", "read_line", "lines", "read_bytes", "chunks", "write", "write_bytes", "write_error", "exit"]
    "Files" => return ["read", "lines", "read_bytes", "chunks", "write", "write_bytes", "append", "list", "remove"]
    "ExecutableFiles" => return ["write"]
    "Window" => return ["is_open", "show", "set_title", "pressed", "held"]
    "Speaker" => return ["play"]
    "Threads" => return ["map"]
    _ => return []

fn list_methods() -> List<String>
  return ["map", "filter", "reverse"]

fn io_method(cap: String, method: String) -> IoMethod | NoKey
  match cap, method
    "Terminal", "args" => return IoMethod(params: [], result: ["List<String>"])
    "Terminal", "read" => return IoMethod(params: [], result: ["String"])
    "Terminal", "read_line" => return IoMethod(params: [], result: ["String"])
    "Terminal", "lines" => return IoMethod(params: [], result: ["List<String>"])
    "Terminal", "read_bytes" => return IoMethod(params: [], result: ["Bytes"])
    "Terminal", "chunks" => return IoMethod(params: [], result: ["List<Bytes>"])
    "Terminal", "write" => return IoMethod(params: ["text"], result: [])
    "Terminal", "write_bytes" => return IoMethod(params: ["bytes"], result: [])
    "Terminal", "write_error" => return IoMethod(params: ["text"], result: [])
    "Terminal", "exit" => return IoMethod(params: ["code"], result: [])
    "Files", "read" => return IoMethod(params: ["path"], result: ["String", "NotText", "FileError"])
    "Files", "lines" => return IoMethod(params: ["path"], result: ["List<String>", "FileError"])
    "Files", "read_bytes" => return IoMethod(params: ["path"], result: ["Bytes", "FileError"])
    "Files", "chunks" => return IoMethod(params: ["path"], result: ["List<Bytes>", "FileError"])
    "Files", "write" => return IoMethod(params: ["path", "text"], result: ["FileSaved", "FileError"])
    "Files", "write_bytes" => return IoMethod(params: ["path", "bytes"], result: ["FileSaved", "FileError"])
    "Files", "append" => return IoMethod(params: ["path", "text"], result: ["FileSaved", "FileError"])
    "Files", "list" => return IoMethod(params: ["path"], result: ["List<String>", "FileError"])
    "Files", "remove" => return IoMethod(params: ["path"], result: ["FileSaved", "FileError"])
    "ExecutableFiles", "write" => return IoMethod(params: ["path", "bytes"], result: ["FileSaved", "FileError"])
    "Window", "is_open" => return IoMethod(params: [], result: ["Bool"])
    "Window", "show" => return IoMethod(params: ["pixels", "width"], result: [])
    "Window", "set_title" => return IoMethod(params: ["text"], result: [])
    "Window", "pressed" => return IoMethod(params: [], result: ["List<String>"])
    "Window", "held" => return IoMethod(params: [], result: ["List<String>"])
    "Speaker", "play" => return IoMethod(params: ["samples"], result: [])
    _, _ => return NoKey

fn db_method(method: String) -> List<String> | NoKey
  match method
    "get" => return ["collection", "key"]
    "all" => return ["collection"]
    "save" => return ["collection", "key", "value"]
    "delete" => return ["collection", "key"]
    "transaction" => return ["work"]
    _ => return NoKey

fn cap_try(cap: String, method: String) -> List<String>
  match cap, method
    "Mailer", "send" => return ["MailError"]
    "Files", "read" => return ["NotText", "FileError"]
    "Files", "lines" => return ["FileError"]
    "Files", "read_bytes" => return ["FileError"]
    "Files", "chunks" => return ["FileError"]
    "Files", "write" => return ["FileError"]
    "Files", "write_bytes" => return ["FileError"]
    "Files", "append" => return ["FileError"]
    "Files", "list" => return ["FileError"]
    "Files", "remove" => return ["FileError"]
    "ExecutableFiles", "write" => return ["FileError"]
    _, _ => return []

fn cap_tries() -> List<String>
  return [
    "Mailer.send",
    "Files.read",
    "Files.lines",
    "Files.read_bytes",
    "Files.write",
    "Files.write_bytes",
    "Files.append",
    "Files.list",
    "Files.remove",
    "ExecutableFiles.write"
  ]

fn run_main_args() -> List<BuiltinField>
  return [BuiltinField(name: "args", shape: "List<String>"), BuiltinField(name: "input", shape: "String")]
