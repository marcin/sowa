fn main(terminal: Terminal)
  for t in ["", "-", "0", "-0", "007", "+5", " 5", "12a", "9007199254740991", "9007199254740992", "-9007199254740991", "99999999999999999999", "1.5", "liczba dłuższa niż piętnaście"]
    r = parse_int(t)
    n = parse_int(t) as Int or (0 - 1)
    terminal.write(t + " → " + to_string(r is Int) + " " + to_string(n) + " " + to_string(parse_int(t + "0") as Int or 77) + "\n")
