"""Minimal KiCad s-expression reader: extracts symbols and pin geometry from .kicad_sym files."""
import re, os
KICAD = os.environ.get("KICAD_DIR", r"C:\Program Files\KiCad\9.0")
SYM = os.path.join(KICAD, "share", "kicad", "symbols")

def parse(text):
    tok = re.findall(r'"(?:\\.|[^"\\])*"|\(|\)|[^\s()"]+', text)
    pos = 0
    def rd():
        nonlocal pos
        t = tok[pos]; pos += 1
        if t == "(":
            lst = []
            while tok[pos] != ")":
                lst.append(rd())
            pos += 1
            return lst
        return t
    out = rd()
    return out

def unq(s): return s[1:-1] if isinstance(s, str) and s.startswith('"') else s

_cache = {}
def lib(name):
    if name not in _cache:
        _cache[name] = parse(open(os.path.join(SYM, name + ".kicad_sym"), encoding="utf-8").read())
    return _cache[name]

def find_symbol(libname, sym):
    for e in lib(libname):
        if isinstance(e, list) and e and e[0] == "symbol" and unq(e[1]) == sym:
            return e
    raise KeyError(f"{libname}:{sym}")

def tostr(e):
    if isinstance(e, list): return "(" + " ".join(tostr(x) for x in e) + ")"
    return e

def pins(sym):
    """list of dict(number,name,x,y,angle,type) in library coordinates (y up), incl. sub-units"""
    res = []
    def walk(e, unit):
        for x in e:
            if isinstance(x, list) and x:
                if x[0] == "symbol":
                    m = re.search(r'_(\d+)_(\d+)"$', x[1])
                    walk(x, int(m.group(1)) if m else unit)
                elif x[0] == "pin":
                    d = {"type": x[1], "unit": unit}
                    for y in x:
                        if isinstance(y, list):
                            if y[0] == "at": d["x"], d["y"], d["angle"] = float(y[1]), float(y[2]), int(float(y[3]))
                            elif y[0] == "name": d["name"] = unq(y[1])
                            elif y[0] == "number": d["number"] = unq(y[1])
                    res.append(d)
                else: walk(x, unit)
    walk(sym, 0)
    return res

def extends(sym):
    for x in sym:
        if isinstance(x, list) and x and x[0] == "extends": return unq(x[1])
    return None
