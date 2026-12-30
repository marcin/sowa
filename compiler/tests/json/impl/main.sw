type OfInt
  v: Int
type OfId
  v: Int(α > 0)
type OfFloat
  v: Float
type OfMoney
  v: Money
type OfString
  v: String
type OfTitle
  v: String(len(α) > 0)
type OfBool
  v: Bool
type OfDate
  v: Date
type OfUnion
  v: Int | String | Bool
type OfNoValue
  v: Int | NoValue
type OfNoField
  v: Int | NoField
type OfList
  v: List<Int>
type OfMap
  v: Map<String, Int>
type OfPoint
  v: Point
type OfShape
  v: Shape
type Row
  row: Map<String, Int | Bool | String | NoValue | List<Int>>

fn canonical(t: Tree) -> Tree | BadJson
  return to_json(t) as Tree or return BadJson

fn with_unknown(t: Tree) -> Tree | BadJson
  return ("{\"zzz\":[]," + drop_prefix(to_json(t), "{")) as Tree or return BadJson

fn stored(items: List<Item>, db: Db) -> List<Item>
  var n = 100000
  for item in items
    n = n + 1
    db.save("items", key: n, value: item)
  return db.all<Item>("items")

fn read_all(value: String) -> String
  a = read_one("{\"v\":" + value + "}")
  b = read_one("{\"zzz\":{},\"v\":" + value + "}")
  if a != b
    return " RÓŻNICA:" + a + " /" + b
  return a

fn read_one(t: String) -> String
  return of_int(t) + of_id(t) + of_float(t) + of_money(t) + of_string(t) + of_title(t) + of_bool(t) + of_date(t) + of_union(t) + of_novalue(t) + of_nofield(t) + of_list(t) + of_map(t) + of_point(t) + of_shape(t)

fn of_int(text: String) -> String
  x = text as OfInt or return ""
  return " Int=" + to_json(x.v)

fn of_id(text: String) -> String
  x = text as OfId or return ""
  return " Id=" + to_json(x.v)

fn of_float(text: String) -> String
  x = text as OfFloat or return ""
  return " Float=" + to_json(x.v)

fn of_money(text: String) -> String
  x = text as OfMoney or return ""
  return " Money=" + to_json(x.v)

fn of_string(text: String) -> String
  x = text as OfString or return ""
  return " String=" + to_json(x.v)

fn of_title(text: String) -> String
  x = text as OfTitle or return ""
  return " Title=" + to_json(x.v)

fn of_bool(text: String) -> String
  x = text as OfBool or return ""
  return " Bool=" + to_json(x.v)

fn of_date(text: String) -> String
  x = text as OfDate or return ""
  return " Date=" + to_json(x.v)

fn of_union(text: String) -> String
  x = text as OfUnion or return ""
  return " Union=" + to_json(x.v)

fn of_novalue(text: String) -> String
  x = text as OfNoValue or return ""
  return " NoValue=" + to_json(x.v)

fn of_nofield(text: String) -> String
  x = text as OfNoField or return ""
  return " NoField=" + to_json(x.v)

fn of_list(text: String) -> String
  x = text as OfList or return ""
  return " List=" + to_json(x.v)

fn of_map(text: String) -> String
  x = text as OfMap or return ""
  return " Map=" + to_json(x.v)

fn of_point(text: String) -> String
  x = text as OfPoint or return ""
  return " Point=" + to_json(x.v)

fn of_shape(text: String) -> String
  x = text as OfShape or return ""
  return " Shape=" + to_json(x.v)

fn main(db: Db, terminal: Terminal)
  for line in terminal.lines()
    if starts_with(line, "{\"row\"")
      match line as Row
        Row x => db.save("items", key: line, value: x.row)
        _ => terminal.write("zły wiersz " + line + "\n")
    else
      terminal.write(line + " →" + read_all(line) + "\n")
  terminal.write(to_json(db.all<Item>("items")) + "\n")
