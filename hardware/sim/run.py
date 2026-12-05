"""SPICE checks of the analog front end (input and output sheets), using values from the schematic.

    python hardware/sim/run.py            # needs KiCad 9 (netlist export + ngspice.dll), numpy, matplotlib

Writes hardware/sim/results/*.png and results.json. See hardware/sim/README.md for what the
numbers do and do not mean (generic op-amp model, assumed source/load models).
"""
import json, os, sys, tempfile
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kicad_to_spice as S
from ngspice import NgSpice

OUT = os.path.join(HERE, "results")
os.makedirs(OUT, exist_ok=True)
tmp = os.path.join(tempfile.gettempdir(), "openstomp_sim.net")
S.export_netlist(tmp)
COMPS = S.load(tmp)
sp = NgSpice()
R = {}  # results

# Test-bench assumptions (labelled in the README; none of these are measured):
PICKUP = dict(rdc=8e3, l=3.0, c_pickup=150e-12)    # humbucker-ish: 8k, 3 H
CABLE_C = 500e-12                                   # about 5 m of guitar cable
CODEC_ZIN = 10e3                                    # derived from datasheet's 4.7 uF / 3 Hz example
CODEC_VCOM = 2.5                                    # 0.5 * VCC


def bench(*, pickup=True, rsrc=0.0, zin=CODEC_ZIN, close=(), rdac=100.0, rload=1e6, cload=200e-12,
          ro=100.0, extra="", rail=9.0, ac_dac=True):
    els = S.build(COMPS, close=close, opamp_ro=ro)
    t = ["* openstomp analog front end", S.DIODE, S.OPAMP, *els]
    t.append(f"Vrail p9va 0 {rail}")
    if pickup:
        t += [f"Vin in_src 0 DC 0 AC 1", f"Rdc in_src n1 {PICKUP['rdc']}", f"Lp n1 in_tip_l {PICKUP['l']}",
              f"Cpk n1 0 {PICKUP['c_pickup']}", f"Ccab in_tip_l 0 {CABLE_C}"]
    else:
        t += ["Vin in_src 0 DC 0 AC 1", f"Rs in_src in_tip_l {max(rsrc, 1e-3)}"]
    t += ["Rnorm in_tip_l in_tip_r 1m"]                       # right jack unplugged: normalled from left
    for c in "lr":
        t += [f"Rzin_{c} adc_in{c} cv_{c} {zin}", f"Vcv_{c} cv_{c} 0 {CODEC_VCOM}"]
        t += [f"Vdac_{c} dsrc_{c} 0 DC {CODEC_VCOM} AC {1 if ac_dac and c == 'l' else 0}",
              f"Rdac_{c} dsrc_{c} dac_out{c}_p {max(rdac, 1e-3)}"]
        t += [f"Rload_{c} out_d_{c} 0 {rload}", f"Cload_{c} out_d_{c} 0 {cload}"]
    t.append(extra)
    return "\n".join(t)


def ac(netlist, sweep="dec 40 0.1 10Meg"):
    sp.load(netlist + f"\n.ac {sweep}\n.end\n")
    sp.cmd("run")
    f = sp.vec("frequency").real
    return f, sp


def mag_db(x): return 20 * np.log10(np.maximum(np.abs(x), 1e-30))


def corner(f, g_db, ref_db, level=-3.0, rising=True):
    """first frequency where gain crosses ref+level (from the low side if rising)."""
    d = g_db - (ref_db + level)
    idx = np.where(np.sign(d[:-1]) != np.sign(d[1:]))[0]
    if not len(idx): return None
    i = idx[0] if rising else idx[-1]
    return float(np.interp(0, [d[i], d[i + 1]] if d[i] < d[i + 1] else [d[i + 1], d[i]], [np.log10(f[i]), np.log10(f[i + 1])] if d[i] < d[i + 1] else [np.log10(f[i + 1]), np.log10(f[i])]) if False else 10 ** (np.log10(f[i]) + (0 - d[i]) * (np.log10(f[i + 1]) - np.log10(f[i])) / (d[i + 1] - d[i])))


# ------------------------------------------------------------------ 1. DC operating point
sp.load(bench() + "\n.op\n.end\n")
sp.cmd("op")
dc = {n: float(sp.vec(f"v({n})")[0]) for n in
      ("vmid_ref", "vmid_buf", "vmid", "in_b_l", "buf_l", "pad_q_l", "adc_inl", "dac_outl_p", "out_a_l", "out_b_l", "obuf_l", "out_c_l", "out_d_l")}
R["dc_op"] = dc

# ------------------------------------------------------------------ 2. input AC (ideal and pickup source)
fig, axs = plt.subplots(1, 2, figsize=(11, 4))
for name, kw in (("ideal 1 ohm source", dict(pickup=False, rsrc=1.0)), ("humbucker 3 H / 8 k + 5 m cable", dict(pickup=True))):
    f, _ = ac(bench(**kw))
    buf, adc = mag_db(sp.vec("v(buf_l)")), mag_db(sp.vec("v(adc_inl)"))
    ref = float(np.interp(np.log10(1000), np.log10(f), adc))
    axs[0].semilogx(f, buf, label=f"buffer out, {name}")
    axs[1].semilogx(f, adc, label=f"codec input, {name}")
    R.setdefault("input_ac", {})[name] = dict(
        gain_1k_buf_db=float(np.interp(np.log10(1000), np.log10(f), buf)), gain_1k_codec_db=ref,
        hp_3db_codec_hz=corner(f, adc, ref, -3, True), lp_3db_codec_hz=corner(f, adc, ref, -3, False),
        peak_db_vs_1k=float(np.max(adc[(f > 100) & (f < 20000)]) - ref),
        peak_hz=float(f[(f > 100) & (f < 20000)][np.argmax(adc[(f > 100) & (f < 20000)])]))
for a, t in zip(axs, ("buffer output", "codec input (0 dB pad, 10 k load)")):
    a.set_xlim(1, 1e6); a.set_ylim(-40, 15); a.grid(True, which="both", alpha=.3); a.set_title(t)
    a.set_xlabel("Hz"); a.set_ylabel("dB re source"); a.legend(fontsize=7)
fig.tight_layout(); fig.savefig(os.path.join(OUT, "input_ac.png"), dpi=110); plt.close(fig)

# ------------------------------------------------------------------ 3. level pads vs codec input impedance
pads = {}
for pad, jp in (("0 dB", None), ("-10 dB", "JP2"), ("-20 dB", "JP3")):
    pads[pad] = {}
    for zin in (5e3, 10e3, 20e3):
        # JP1 is bridged in the schematic; open it by listing only the wanted jumper as closed.
        nl = bench(pickup=False, rsrc=1.0, zin=zin, close=(jp,) if jp else ())
        if jp:  # remove the always-bridged 0 dB jumper for this case
            nl = "\n".join(l for l in nl.splitlines() if not l.startswith("RJP1 "))
        f, _ = ac(nl, "dec 10 100 10k")
        g = float(np.interp(np.log10(1000), np.log10(f), mag_db(sp.vec("v(adc_inl)"))))
        pads[pad][f"{int(zin / 1e3)}k"] = g
R["pad_gain_db_at_1k"] = pads

# ------------------------------------------------------------------ 4. input noise
def noise_total(netlist, node, lo=20, hi=20000):
    sp.load(netlist + f"\n.noise v({node}) Vin dec 40 1 200k\n.end\n")
    sp.cmd("run")
    sp.cmd("setplot noise1")
    f, n = sp.vec("frequency").real, sp.vec("onoise_spectrum").real
    m = (f >= lo) & (f <= hi)
    return float(np.sqrt(np.trapezoid(n[m] ** 2, f[m]))), f, n

# op-amp voltage noise (4.5 nV/rtHz) is modelled as a resistor in series with the + input; the
# generic op-amp model has none, so add it for the noise runs only.
OPN = "\n".join(l for l in [])
def with_opamp_noise(nl):
    out = []
    for l in nl.splitlines():
        if l.startswith("XU5_1 "):
            a = l.split()
            a[1] = "n_opn_l"
            out += [" ".join(a), "Ropn_l in_b_l n_opn_l 1222"]
        else:
            out.append(l)
    return "\n".join(out)

fs_rms = 1.0  # codec full scale, about 1 Vrms (derived from datasheet example: 9.1k adds to 2 Vrms)
noise = {}
for name, kw in (("input shorted (1 ohm)", dict(pickup=False, rsrc=1.0)), ("humbucker 8k + cable", dict(pickup=True))):
    nl = with_opamp_noise(bench(**kw))
    tot, f, n = noise_total(nl, "adc_inl")
    noise[name] = dict(total_uVrms_20_20k=tot * 1e6, dbfs=20 * np.log10(tot / fs_rms),
                       dynamic_range_db=-20 * np.log10(tot / fs_rms))
R["input_noise"] = noise
R["codec_adc_snr_db_datasheet"] = "95 min / 99 typ (A-weighted, TI SLAS533B)"

# ------------------------------------------------------------------ 5. large input signal (clamps, headroom)
def tran(netlist, step, stop, extra=""):
    sp.load(netlist + f"\n{extra}\n.tran {step} {stop}\n.end\n")
    sp.cmd("run")
    return sp.vec("time").real

big = {}
for amp in (1.0, 2.0, 2.5, 3.0, 5.0):
    nl = bench(pickup=False, rsrc=1.0).replace("Vin in_src 0 DC 0 AC 1", f"Vin in_src 0 SIN(0 {amp} 1k)")
    t = tran(nl, "5u", "6m")
    m = t > 3e-3
    bufv, inb = sp.vec("v(buf_l)")[m], sp.vec("v(in_b_l)")[m]
    big[f"{amp:g} V peak"] = dict(buf_min=float(bufv.min()), buf_max=float(bufv.max()),
                                  in_b_min=float(inb.min()), in_b_max=float(inb.max()))
R["large_signal_input"] = big

# ------------------------------------------------------------------ 6. VMID start-up vs op-amp output resistance
fig, ax = plt.subplots(figsize=(7, 4)); vm = {}
for ro in (50.0, 100.0, 300.0, 1000.0):
    nl = bench(pickup=False, rsrc=1.0, ro=ro).replace("Vrail p9va 0 9", "Vrail p9va 0 PWL(0 0 1m 9 5 9)")
    t = tran(nl, "100u", "1.5")
    v = sp.vec("v(vmid)")
    final = v[-1]
    settle = t[np.where(np.abs(v - 4.5) > 0.09)[0][-1]]
    vm[f"Ro={int(ro)} ohm"] = dict(final_v=float(final), overshoot_mv=float((v.max() - final) * 1e3), settle_to_within_2pct_ms=float(settle * 1e3))
    ax.plot(t * 1e3, v, label=f"Ro={int(ro)} ohm")
ax.set_xlabel("ms"); ax.set_ylabel("VMID (V)"); ax.set_title("VMID start-up, +9VA ramps in 1 ms"); ax.grid(alpha=.3); ax.legend()
fig.tight_layout(); fig.savefig(os.path.join(OUT, "vmid_startup.png"), dpi=110); plt.close(fig)
R["vmid_startup"] = vm

# ------------------------------------------------------------------ 7. output stage
fig, ax = plt.subplots(figsize=(7, 4)); outr = {}
for name, kw in (("1 Mohm amp input, level jumper open", dict(rload=1e6, close=())),
                 ("10 kohm line input, level jumper open", dict(rload=1e4, close=())),
                 ("1 Mohm amp input, -20 dB jumper closed", dict(rload=1e6, close=("JP7",))),
                 ("10 kohm line input, -20 dB jumper closed", dict(rload=1e4, close=("JP7",)))):
    f, _ = ac(bench(pickup=False, rsrc=1.0, **kw))
    g = mag_db(sp.vec("v(out_d_l)"))   # re 1 V from the DAC source (full-scale ac amplitude is set below)
    g1k = float(np.interp(np.log10(1000), np.log10(f), g))
    outr[name] = dict(gain_1k_db=g1k, hp_3db_hz=corner(f, g, g1k, -3, True), lp_3db_hz=corner(f, g, g1k, -3, False))
    ax.semilogx(f, g, label=name)
ax.set_xlim(1, 1e6); ax.set_ylim(-45, 5); ax.grid(True, which="both", alpha=.3); ax.legend(fontsize=7)
ax.set_xlabel("Hz"); ax.set_ylabel("dB re DAC output"); ax.set_title("output stage, DAC to relay contact")
fig.tight_layout(); fig.savefig(os.path.join(OUT, "output_ac.png"), dpi=110); plt.close(fig)
R["output_ac"] = outr

# full-scale transient: 1.41 Vrms DAC output at 1 kHz
nl = bench(pickup=False, rsrc=1.0, rload=1e4).replace("Vdac_l dsrc_l 0 DC 2.5 AC 1", "Vdac_l dsrc_l 0 SIN(2.5 2.0 1k)")
t = tran(nl, "5u", "6m"); m = t > 3e-3
R["output_fullscale_10k"] = dict(
    obuf_swing_v=[float(sp.vec("v(obuf_l)")[m].min()), float(sp.vec("v(obuf_l)")[m].max())],
    out_d_peak_v=float(np.abs(sp.vec("v(out_d_l)")[m]).max()))

# output noise (DAC source off), output unloaded
tot, f, n = noise_total(with_opamp_noise(bench(pickup=False, rsrc=1.0)).replace("Vdac_l dsrc_l 0 DC 2.5 AC 1", "Vdac_l dsrc_l 0 DC 2.5 AC 1"), "out_d_l")
R["output_noise_uVrms_20_20k_buffer_and_resistors"] = tot * 1e6

json.dump(R, open(os.path.join(OUT, "results.json"), "w"), indent=2)
print(json.dumps(R, indent=2))
