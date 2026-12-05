"""Turn the KiCad schematic's own netlist into SPICE elements for the analog sheets.

The values come from the schematic, so the simulation tracks the design instead of a copy of it.
Only passives, diodes, op-amps and solder jumpers are converted. Everything else (ICs, jacks,
relays) is outside the model: the test bench in run.py drives and loads the boundary nets.
"""
import os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "tools"))
import kicad_lib as K

KICAD_CLI = os.path.join(K.KICAD, "bin", "kicad-cli.exe")
SCH = os.path.join(HERE, "..", "kicad", "openstomp.kicad_sch")

MULT = {"p": 1e-12, "n": 1e-9, "u": 1e-6, "µ": 1e-6, "m": 1e-3, "k": 1e3, "K": 1e3, "M": 1e6, "G": 1e9}


def value(s):
    """KiCad value text ('4.7u', '1M', '100n film', '2.2k') to a float. Note 'M' is mega here."""
    tok = s.split()[0]
    m = re.match(r"^([0-9]*\.?[0-9]+)\s*([pnuµmkKMG]?)", tok)
    if not m:
        raise ValueError(f"cannot parse value {s!r}")
    return float(m.group(1)) * MULT.get(m.group(2), 1.0)


def node(name):
    if name == "GND":
        return "0"
    return re.sub(r"[^0-9A-Za-z_]", lambda m: {"+": "p", "-": "m"}.get(m.group(), "_"), name).lower()


def export_netlist(path):
    subprocess.run([KICAD_CLI, "sch", "export", "netlist", "--format", "kicadsexpr", "-o", path, SCH],
                   check=True, capture_output=True)


def load(path):
    t = K.parse(open(path, encoding="utf-8").read())
    comps = {}
    for c in [x for x in t if x[0] == "components"][0][1:]:
        d = {"ref": K.unq(c[1][1]), "pins": {}}
        for y in c[2:]:
            if y[0] == "value": d["value"] = K.unq(y[1])
            elif y[0] == "libsource": d["lib"], d["part"] = K.unq(y[1][1]), K.unq(y[2][1])
            elif y[0] == "sheetpath": d["sheet"] = K.unq(y[1][1]).strip("/")
        comps[d["ref"]] = d
    for n in [x for x in t if x[0] == "nets"][0][1:]:
        name = K.unq([y for y in n if y[0] == "name"][0][1])
        for y in n:
            if y[0] == "node":
                comps[K.unq(y[1][1])]["pins"][K.unq(y[2][1])] = name
    return comps


# generic op-amp built from the OPA1678 datasheet numbers (GBW 16 MHz, AOL 114 dB, output
# within 0.8 V of the rails into 2k, 10 pF-class input capacitance). NOT the TI macromodel.
OPAMP = """
.subckt opa inp inn out vp vm params: gbw=16e6 a0=5e5 ro=100 vsw=0.8
Rin inp inn 100Meg
Cp inp 0 4p
Cn inn 0 4p
G1 0 x inp inn 1
R1 x 0 {a0}
C1 x 0 {1/(6.283185*gbw/a0*a0)}
Bm mid 0 V=(v(vp)+v(vm))/2
Bo y 0 V=v(mid)+(v(x)-v(mid))/pow(1+pow(abs(v(x)-v(mid))/(abs(v(vp)-v(vm))/2-vsw),8),0.125)
Ro y out {ro}
.ends
"""


def build(comps, sheets=("Input", "Output"), close=None, opamp_ro=100.0):
    """Return SPICE element lines. close: refs of solder jumpers to treat as closed (others open)
    on top of the 'bridged' ones."""
    close = set(close or ())
    lines, amps = [], {}
    for ref, c in comps.items():
        if c.get("sheet") not in sheets:
            continue
        lib, part, p = c.get("lib"), c.get("part"), c["pins"]
        if lib == "Device" and part in ("R",):
            if "RELAY_EN" in p.values():
                continue  # relay gate pull-down
            lines.append(f"R{ref} {node(p['1'])} {node(p['2'])} {max(value(c['value']), 1e-3)}")
        elif lib == "Device" and part in ("C", "C_Polarized"):
            lines.append(f"C{ref} {node(p['1'])} {node(p['2'])} {value(c['value'])}")
        elif lib == "Device" and part == "D":
            if "RELAY_DRV" in p.values():
                continue  # relay flyback diode: not part of the audio path
            # Device:D pin 1 = cathode, pin 2 = anode
            lines.append(f"D{ref} {node(p['2'])} {node(p['1'])} D1N4148")
        elif lib == "Jumper":
            closed = part.endswith("Bridged") or ref in close
            if closed:
                lines.append(f"R{ref} {node(p['1'])} {node(p['2'])} 1m")
        elif lib == "Amplifier_Operational":
            amps.setdefault(ref, {}).update(p)
    for ref, p in amps.items():
        vp, vm = node(p["8"]), node(p["4"])
        for unit, (ip, im, o) in {1: ("3", "2", "1"), 2: ("5", "6", "7")}.items():
            lines.append(f"X{ref}_{unit} {node(p[ip])} {node(p[im])} {node(p[o])} {vp} {vm} opa ro={opamp_ro}")
    return lines


DIODE = ".model D1N4148 D(Is=2.52n Rs=0.568 N=1.752 Cjo=4p M=0.4 tt=20n Bv=100 Ibv=100u)\n"
