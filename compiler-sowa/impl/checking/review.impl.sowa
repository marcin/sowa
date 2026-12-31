fn check_review(project: load.Project) -> Checked
  entries = load.section(project.toml, "review")
  var errors = []
  var warnings = []
  for e in entries
    message = entry_error(e)
    if message != ""
      errors = errors + [diag("sowa.toml", e.line, "[review] " + e.key + ": " + message)]
    if e.key == "agent" && e.value is load.TomlText
      warnings = warnings + [diag("sowa.toml", e.line, "[review] agent: drugi agent-recenzent jeszcze nie działa")]
  signs = entries.filter(e => e.key == "sign")
  if len(signs) == 0 || at(signs, 0).value != load.TomlBool(value: true) || has_approvers(entries)
    return Checked(errors: errors, warnings: warnings)
  message = "[review] sign = true potrzebuje approvers: kto może zatwierdzać"
  return Checked(errors: errors + [diag("sowa.toml", at(signs, 0).line, message)], warnings: warnings)

fn entry_error(e: load.TomlEntry) -> String
  match e.key
    "approvers" =>
      match e.value
        load.TomlList l =>
          if len(l.items.filter(x => not is_approver(x))) > 0
            return "każdy wpis to \"@login\" z GitHuba albo adres e-mail"
          return ""
        _ => return "oczekiwano: lista tekstów"
    "sign" =>
      if e.value is load.TomlBool
        return ""
      return "oczekiwano: true albo false"
    "agent" =>
      if e.value is load.TomlText
        return ""
      return "oczekiwano: tekst"
    _ => return "nieznany klucz (approvers, sign, agent)"

fn is_approver(value: load.TomlValue) -> Bool
  match value
    load.TomlText t =>
      if starts_with(t.text, "@")
        login = drop_prefix(t.text, "@")
        return login != "" && all_in(login, "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-")
      return contains(t.text, "@") && len(chars(t.text).filter(c => syntax.is_white(c))) == 0
    _ => return false

// Liczy się pierwszy wpis approvers, także pojedynczy tekst, choć ma zły typ.
fn has_approvers(entries: List<load.TomlEntry>) -> Bool
  given = entries.filter(e => e.key == "approvers")
  if len(given) == 0
    return false
  match at(given, 0).value
    load.TomlList l => return len(l.items.filter(x => x is load.TomlText)) > 0
    load.TomlText => return true
    _ => return false
