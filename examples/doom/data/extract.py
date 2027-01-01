"""Wycina z pełnego WAD-a jedną mapę i tylko to, czego ona używa.

    python3 -I extract.py freedoom1.wad E1M1 e1m1.wad

Lumpy zostają takie, jakie były. Wyjątkiem są PNAMES i TEXTURE1: zostają w nich
tylko tekstury użyte na mapie i łaty, z których się składają.
"""
import struct
import sys

SEQUENCES = [  # tekstury i podłogi, które się przełączają same
    ["NUKAGE1", "NUKAGE2", "NUKAGE3"], ["FWATER1", "FWATER2", "FWATER3", "FWATER4"],
    ["LAVA1", "LAVA2", "LAVA3", "LAVA4"], ["BLOOD1", "BLOOD2", "BLOOD3"],
    ["SLADRIP1", "SLADRIP2", "SLADRIP3"], ["BFALL1", "BFALL2", "BFALL3", "BFALL4"],
    ["SFALL1", "SFALL2", "SFALL3", "SFALL4"], ["WFALL1", "WFALL2", "WFALL3", "WFALL4"],
    ["FIREBLU1", "FIREBLU2"], ["BLODGR1", "BLODGR2", "BLODGR3", "BLODGR4"],
]
SPRITES = {  # rodzaj rzeczy na mapie -> obrazek
    5: "BKEY", 6: "YKEY", 13: "RKEY", 38: "RSKU", 39: "YSKU", 40: "BSKU",
    2001: "SHOT", 2002: "MGUN", 2003: "LAUN", 2004: "PLAS", 2005: "CSAW", 2006: "BFUG",
    2007: "CLIP", 2008: "SHEL", 2010: "ROCK", 2011: "STIM", 2012: "MEDI", 2013: "SOUL",
    2014: "BON1", 2015: "BON2", 2018: "ARM1", 2019: "ARM2", 2022: "PINV", 2023: "PSTR",
    2024: "PINS", 2025: "SUIT", 2026: "PMAP", 2028: "COLU", 2035: "BAR1", 2045: "PVIS",
    2046: "BROK", 2047: "CELL", 2048: "AMMO", 2049: "SBOX", 8: "BPAK", 17: "CELP",
    10: "PLAYW", 12: "PLAYW", 15: "PLAYN", 18: "POSSL", 19: "SPOSL", 20: "TROOM", 21: "SARGN",
    24: "POL5", 25: "POL1", 26: "POL6", 27: "POL4", 28: "POL2", 29: "POL3", 60: "GOR4", 34: "CAND", 35: "CBRA", 41: "CEYE",
    43: "TRE1", 44: "TBLU", 45: "TGRN", 46: "TRED", 47: "SMIT", 48: "ELEC", 54: "TRE2",
    55: "SMBT", 56: "SMGT", 57: "SMRT", 30: "COL1", 31: "COL2", 32: "COL3", 33: "COL4",
}


def name(raw):
    return raw.split(b"\0")[0].decode("ascii").upper()


def main(source, map_name, target):
    wad = open(source, "rb").read()
    count, offset = struct.unpack_from("<ii", wad, 4)
    lumps = []
    for i in range(count):
        at, size, raw = struct.unpack_from("<ii8s", wad, offset + 16 * i)
        lumps.append((name(raw), wad[at:at + size]))
    names = [lump[0] for lump in lumps]
    data = dict(lumps)

    start = max(i for i, n in enumerate(names) if n == map_name)
    parts = dict(lumps[start + 1:start + 11])
    walls, flats = {"SKY1"}, set()
    for i in range(0, len(parts["SIDEDEFS"]), 30):
        for at in (4, 12, 20):
            walls.add(name(parts["SIDEDEFS"][i + at:i + at + 8]))
    for i in range(0, len(parts["SECTORS"]), 26):
        for at in (4, 12):
            flats.add(name(parts["SECTORS"][i + at:i + at + 8]))
    sprites = set()
    for i in range(0, len(parts["THINGS"]), 10):
        kind = struct.unpack_from("<H", parts["THINGS"], i + 6)[0]
        if kind in SPRITES:
            sprites.add(SPRITES[kind])
    for group in (walls, flats):
        for wall in list(group):
            if wall[:3] in ("SW1", "SW2"):
                group.update(["SW1" + wall[3:], "SW2" + wall[3:]])
            for sequence in SEQUENCES:
                if wall in sequence:
                    group.update(sequence)

    patches = [name(data["PNAMES"][4 + 8 * i:12 + 8 * i])
               for i in range(struct.unpack_from("<i", data["PNAMES"])[0])]
    textures, used = [], []
    for table in ("TEXTURE1", "TEXTURE2"):
        raw = data.get(table, b"\0\0\0\0")
        for i in range(struct.unpack_from("<i", raw)[0]):
            at = struct.unpack_from("<i", raw, 4 + 4 * i)[0]
            if name(raw[at:at + 8]) not in walls:
                continue
            size = struct.unpack_from("<h", raw, at + 20)[0]
            entry = bytearray(raw[at:at + 22 + 10 * size])
            for j in range(size):
                patch = patches[struct.unpack_from("<h", entry, 22 + 10 * j + 4)[0]]
                if patch not in used:
                    used.append(patch)
                struct.pack_into("<h", entry, 22 + 10 * j + 4, used.index(patch))
            textures.append(bytes(entry))
    pnames = struct.pack("<i", len(used)) + b"".join(p.encode().ljust(8, b"\0") for p in used)
    table, at = struct.pack("<i", len(textures)), 4 + 4 * len(textures)
    for entry in textures:
        table += struct.pack("<i", at)
        at += len(entry)
    table += b"".join(textures)

    kept, inside = [], ""
    for i, (lump, content) in enumerate(lumps):
        if lump in ("F_START", "S_START"):
            inside = lump[0]
        marker = lump in ("F_START", "F_END", "S_START", "S_END", "P_START", "P_END")
        if start <= i <= start + 10 or marker or lump in ("PLAYPAL", "COLORMAP"):
            kept.append((lump, content))
        elif lump == "PNAMES":
            kept.append((lump, pnames))
        elif lump == "TEXTURE1":
            kept.append((lump, table))
        elif inside == "F" and lump in flats or inside == "S" and any(lump.startswith(s) for s in sprites):
            kept.append((lump, content))
        elif not inside and lump in used and names[i + 1:].count(lump) == 0:
            kept.append((lump, content))
        if lump in ("F_END", "S_END"):
            inside = ""
    body, directory = b"", b""
    for lump, content in kept:
        directory += struct.pack("<ii8s", 12 + len(body), len(content), lump.encode())
        body += content
    with open(target, "wb") as out:
        out.write(struct.pack("<4sii", b"IWAD", len(kept), 12 + len(body)) + body + directory)
    print(f"{target}: {len(kept)} lumpów, {len(textures)} tekstur, {len(used)} łat, "
          f"{12 + len(body) + len(directory)} bajtów")


main(*sys.argv[1:])
