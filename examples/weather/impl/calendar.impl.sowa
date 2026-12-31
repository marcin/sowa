// Wzór Zellera: styczeń i luty to w nim 13. i 14. miesiąc poprzedniego roku.
fn weekday(day: Day) -> String
  var year = part(day, 0)
  var month = part(day, 1)
  if month < 3
    year = year - 1
    month = month + 12
  number = part(day, 2) + 13 * (month + 1) / 5 + year + year / 4 - year / 100 + year / 400
  return at(["sob.", "niedz.", "pon.", "wt.", "śr.", "czw.", "pt."], number % 7)

fn part(day: Day, index: Int) -> Int
  return parse_int(at(split(day, "-"), index)) as Int or 0

fn day_and_month(day: Day) -> String
  parts = split(day, "-")
  return at(parts, 2) + "." + at(parts, 1)

fn day_of(moment: Moment) -> Day
  return at(split(moment, "T"), 0)

fn hour_and_minute(moment: Moment) -> String
  return at(split(moment, "T"), 1)
