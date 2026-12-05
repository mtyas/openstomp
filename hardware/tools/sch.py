"""Tiny KiCad 9 schematic writer: places library symbols and connects pins by net labels.

Every pin that has a net gets a global label (or a power symbol for supply rails) at its exact
endpoint, so no wires are needed. Layout is machine-made and meant to be tidied in KiCad.
"""
import uuid, re
import kicad_lib as K

NS = uuid.UUID("6f0c1d5e-0b57-4c0e-9a55-0a1b2c3d4e5f")
def uid(*parts): return str(uuid.uuid5(NS, "/".join(map(str, parts))))

# Supply rails drawn as power symbols: net name -> library power symbol used for the drawing.
POWER = {"GND": "GND", "+3V3D": "+3V3", "+3V3A": "+3V3", "+5VA": "+5V", "+5V": "+5V", "VBUS": "+5V", "+9V": "+9V", "+9VA": "+9V"}
FX = "(effects (font (size 1.27 1.27)))"
FXH = "(effects (font (size 1.27 1.27)) hide)"

def snap(v, g=2.54): return round(round(v / g) * g, 4)

def q(s):
    s = str(s).replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return '"' + s + '"'
def f(v): return ("%.4f" % v).rstrip("0").rstrip(".")

_libsyms = {}
def lib_symbol(libid):
    """Return the s-expression text for lib_symbols, flattened if the symbol extends another."""
    if libid in _libsyms: return _libsyms[libid]
    lib, name = libid.split(":")
    sym = K.find_symbol(lib, name)
    parent = K.extends(sym)
    if parent:
        base = K.find_symbol(lib, parent)
        merged = [x for x in base]
        props = {x[1]: x for x in sym if isinstance(x, list) and x and x[0] == "property"}
        out = []
        for x in merged:
            if isinstance(x, list) and x and x[0] == "property" and x[1] in props:
                out.append(props[x[1]])
            else:
                out.append(x)
        txt = K.tostr(out)
        txt = txt.replace('"%s_' % parent, '"%s_' % name)
        sym = K.parse(txt)
    sym = list(sym)
    sym[1] = q(libid)
    txt = K.tostr(sym)
    # sub-symbols keep the bare name: Name_0_1, Name_1_1
    _libsyms[libid] = txt
    return txt

class Pin:
    pass

class Sheet:
    def __init__(self, filename, title, root_uuid, sheet_uuid, project="openstomp", paper="A3"):
        self.filename, self.title, self.project, self.paper = filename, title, project, paper
        self.root_uuid, self.sheet_uuid = root_uuid, sheet_uuid
        self.items, self.used, self.refs = [], set(), {}
        self.n = 0

    # ---- helpers
    def _id(self, *p):
        self.n += 1
        return uid(self.filename, self.n, *p)

    def _path(self):
        return "/" + self.root_uuid + ("/" + self.sheet_uuid if self.sheet_uuid else "")

    def label(self, net, x, y, angle):
        just = {0: "left", 90: "left", 180: "right", 270: "right"}[angle]
        self.items.append(
            f'(global_label {q(net)} (shape bidirectional) (at {f(x)} {f(y)} {angle}) (fields_autoplaced yes)'
            f' (effects (font (size 1.27 1.27)) (justify {just})) (uuid {q(self._id("gl", net))})'
            f' (property "Intersheetrefs" "${{INTERSHEET_REFS}}" (at {f(x)} {f(y)} 0) {FXH}))')

    def wire(self, x1, y1, x2, y2):
        self.items.append(f'(wire (pts (xy {f(x1)} {f(y1)}) (xy {f(x2)} {f(y2)})) (stroke (width 0) (type default)) '
                          f'(uuid {q(self._id("w"))}))')

    def noconnect(self, x, y):
        self.items.append(f'(no_connect (at {f(x)} {f(y)}) (uuid {q(self._id("nc"))}))')

    def text(self, s, x, y, size=1.8):
        self.items.append(f'(text {q(s)} (exclude_from_sim no) (at {f(x)} {f(y)} 0) '
                          f'(effects (font (size {size} {size})) (justify left top)) (uuid {q(self._id("t"))}))')

    def _symbol(self, libid, ref, value, fp, x, y, pinnets=None, unit=1, hide_ref=False, extra=None, power=False):
        lib, name = libid.split(":")
        pl = [p for p in K.pins(K.find_symbol(lib, K.extends(K.find_symbol(lib, name)) or name)) ]
        pins = [p for p in pl if p["unit"] in (0, unit)]
        u = self._id("sym", ref)
        props = [("Reference", ref, hide_ref or power), ("Value", value, False), ("Footprint", fp or "", True),
                 ("Datasheet", "", True), ("Description", "", True)]
        for k, v in (extra or {}).items(): props.append((k, v, True))
        s = [f'(symbol (lib_id {q(libid)}) (at {f(x)} {f(y)} 0) (unit {unit}) (exclude_from_sim no) '
             f'(in_bom {"no" if power else "yes"}) (on_board {"no" if power else "yes"}) (dnp no) (uuid {q(u)})']
        for i, (k, v, h) in enumerate(props):
            s.append(f'(property {q(k)} {q(v)} (at {f(x + 2.54)} {f(y - 2.54 - i * 1.27)} 0) '
                     f'(effects (font (size 1.27 1.27)){" hide" if h else ""}))')
        for p in pins:
            s.append(f'(pin {q(p["number"])} (uuid {q(self._id("pin", ref, p["number"]))}))')
        s.append(f'(instances (project {q(self.project)} (path {q(self._path())} (reference {q(ref)}) (unit {unit}))))')
        s.append(")")
        self.items.append(" ".join(s))
        self.used.add(libid)
        return pins

    def place(self, libid, ref, value, fp, x, y, nets=None, nc=(), unit=1):
        """Place a symbol at (x, y) in mm. nets: {pin number or pin name: net}. nc: pin numbers/names left open."""
        nets = nets or {}
        x, y = snap(x), snap(y)
        pins = self._symbol(libid, ref, value, fp, x, y, unit=unit)
        hit = set()
        for p in pins:
            px, py = x + p["x"], y - p["y"]
            key = p["number"] if p["number"] in nets else (p["name"] if p["name"] in nets else None)
            if key is not None:
                hit.add(key); self.connect(nets[key], px, py, p["angle"])
            elif p["number"] in nc or p["name"] in nc:
                hit.add(p["number"] if p["number"] in nc else p["name"]); self.noconnect(px, py)
        missing = [k for k in list(nets) + list(nc) if k not in hit]
        if missing:
            raise KeyError(f"{ref} {libid}: no such pin(s) {missing}")
        self.refs[ref] = (libid, value)

    def connect(self, net, px, py, pin_angle):
        if net in POWER:
            self.power(net, px, py)
        else:
            self.label(net, px, py, (pin_angle + 180) % 360)

    def power(self, net, x, y):
        sym = POWER[net]
        self.n += 1
        ref = "#PWR%03d" % (len(self.items) + 1)
        ref = "#PWR" + uid(self.filename, "pwr", self.n)[:6]
        self._symbol("power:" + sym, ref, net, "", x, y, power=True)

    # convenience: two-terminal parts with pin1 on top, pin2 on bottom
    def two(self, libid, ref, value, fp, x, y, n1, n2):
        self.place(libid, ref, value, fp, x, y, {"1": n1, "2": n2})

    def render(self):
        syms = "\n".join(lib_symbol(l) for l in sorted(self.used))
        body = "\n".join(self.items)
        return (f'(kicad_sch (version 20250114) (generator "openstomp-gen") (generator_version "1")\n'
                f'(uuid {q(self.sheet_uuid or self.root_uuid)})\n(paper {q(self.paper)})\n'
                f'(title_block (title {q(self.title)}) (rev "A-draft") (company "mtyas and contributors") '
                f'(comment 1 "Machine-generated draft: connectivity by net labels, layout needs tidying") '
                f'(comment 2 "Licence: CERN-OHL-P-2.0"))\n'
                f'(lib_symbols\n{syms}\n)\n{body}\n(sheet_instances (path "/" (page "1")))\n(embedded_fonts no)\n)\n')

def root_sheet(root_uuid, sheets, project="openstomp"):
    """sheets: list of (name, filename, sheet_uuid)"""
    out = [f'(kicad_sch (version 20250114) (generator "openstomp-gen") (generator_version "1")\n(uuid {q(root_uuid)})\n(paper "A3")\n'
           f'(title_block (title "OpenStomp rev A (draft)") (rev "A-draft") (company "mtyas and contributors") '
           f'(comment 1 "Hierarchy root. Signals connect between sheets by global labels."))\n(lib_symbols)\n']
    out.append('(text "OpenStomp rev A: schematic capture in progress.\\nSee hardware/README.md for what is and is not captured." '
               '(exclude_from_sim no) (at 25.4 20.32 0) (effects (font (size 2.5 2.5)) (justify left top)) (uuid %s))' % q(uid("root", "t")))
    for i, (name, fn, su) in enumerate(sheets):
        x, y = 25.4 + (i % 3) * 100, 50.8 + (i // 3) * 40
        out.append(f'(sheet (at {f(x)} {f(y)}) (size 60 15.24) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) '
                   f'(fields_autoplaced yes) (stroke (width 0.1524) (type solid)) (fill (color 0 0 0 0.0)) (uuid {q(su)})\n'
                   f'(property "Sheetname" {q(name)} (at {f(x)} {f(y - 0.7)} 0) (effects (font (size 1.27 1.27)) (justify left bottom)))\n'
                   f'(property "Sheetfile" {q(fn)} (at {f(x)} {f(y + 16.5)} 0) (effects (font (size 1.27 1.27)) (justify left top)))\n'
                   f'(instances (project {q(project)} (path {q("/" + root_uuid)} (page {q(str(i + 2))}))))\n)')
    out.append('(sheet_instances (path "/" (page "1")))\n(embedded_fonts no)\n)\n')
    return "\n".join(out)
