# SPICE model of the analog front end

Simulates the **input** and **output** sheets of the KiCad schematic with ngspice. Component values
are read from the schematic's own netlist (`kicad-cli sch export netlist`), so the simulation
follows the design instead of a hand-copied circuit.

```
python hardware/sim/run.py     # needs KiCad 9 (ngspice.dll + kicad-cli), numpy, matplotlib
```

Writes `results/results.json` and three plots (`input_ac.png`, `output_ac.png`, `vmid_startup.png`).
Set `KICAD_DIR` / `NGSPICE_DLL` if KiCad is not in `C:\Program Files\KiCad\9.0`.

| File | Purpose |
|---|---|
| `ngspice.py` | ctypes wrapper around ngspice's shared library |
| `kicad_to_spice.py` | schematic netlist to SPICE elements, generic op-amp, diode model |
| `run.py` | test bench and scenarios |

## What the numbers are worth (read this first)
- **The op-amp is a generic behavioural model**, not TI's macromodel: GBW 16 MHz, open-loop gain
  114 dB, 100 ohm output resistance, output limited to 0.8 V from the rails. It has **no noise and
  no input common-mode limit**; the 4.5 nV/rtHz voltage noise is added as a 1.2 kohm series
  resistor in the noise runs. Op-amp current noise and 1/f noise are not included.
- **Codec input** is modelled as 10 kohm to 2.5 V, and full scale as 1 Vrms. Both are *derived*
  from datasheet examples, not stated by TI. The pad and attenuator results are only as good as
  that assumption.
- **Pickup** is a made-up humbucker (8 kohm, 3 H, 150 pF) with 500 pF of cable. Real pickups differ.
- Diodes are a generic 1N4148 model. Passives are ideal (no ESR, tolerances or temperature).
- It cannot say anything about layout, hum, RF pickup, WiFi coexistence, the buck converter's noise
  or how it sounds.

It is a check that the values in the schematic are self-consistent, not a prediction of measured
performance.

See [RESULTS.md](RESULTS.md) for the findings.
