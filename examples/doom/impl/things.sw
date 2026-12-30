fn picture_name(kind: Int) -> String
  match to_string(kind)
    "5" => return "BKEYA0"
    "8" => return "BPAKA0"
    "10" => return "PLAYW0"
    "12" => return "PLAYW0"
    "15" => return "PLAYN0"
    "17" => return "CELPA0"
    "18" => return "POSSL0"
    "19" => return "SPOSL0"
    "20" => return "TROOM0"
    "21" => return "SARGN0"
    "24" => return "POL5A0"
    "26" => return "POL6A0"
    "43" => return "TRE1A0"
    "47" => return "SMITA0"
    "48" => return "ELECA0"
    "54" => return "TRE2A0"
    "60" => return "GOR4A0"
    "2001" => return "SHOTA0"
    "2002" => return "MGUNA0"
    "2003" => return "LAUNA0"
    "2004" => return "PLASA0"
    "2005" => return "CSAWA0"
    "2007" => return "CLIPA0"
    "2008" => return "SHELA0"
    "2010" => return "ROCKA0"
    "2011" => return "STIMA0"
    "2012" => return "MEDIA0"
    "2013" => return "SOULA0"
    "2014" => return "BON1A0"
    "2015" => return "BON2A0"
    "2018" => return "ARM1A0"
    "2019" => return "ARM2A0"
    "2023" => return "PSTRA0"
    "2028" => return "COLUA0"
    "2035" => return "BAR1A0"
    "2046" => return "BROKA0"
    "2047" => return "CELLA0"
    "2048" => return "AMMOA0"
    "2049" => return "SBOXA0"
    _ => return ""

fn is_solid(kind: Int) -> Bool
  return contains([26, 43, 47, 48, 54, 2028, 2035], kind)

fn is_item(kind: Int) -> Bool
  return picture_name(kind) != "" && (kind < 10 || kind == 17 || kind > 2000) && not is_solid(kind)

// Bit 2 to średni poziom trudności, a 16 to tylko gra wieloosobowa.
fn is_placed(thing: Thing) -> Bool
  return bit_and(thing.flags, 18) == 2
