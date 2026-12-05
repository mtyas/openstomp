# KiCad schematic (rev A, draft)

Review findings and open issues: [REVIEW.md](REVIEW.md).

Open `openstomp.kicad_pro` / `openstomp.kicad_sch` in KiCad 9. Hierarchy root plus six sheets (the whole signal and power path is drafted).

| Sheet | State |
|---|---|
| `mcu` | Captured: ESP32-S3-WROOM-1 with the GPIO map, EN/BOOT, USB-C with ESD protection, VBUS sense, debug header, pull-ups |
| `codec` | Captured: PCM3060 (I2C mode, 5 V analog / 3.3 V digital supplies), clock series resistors, decoupling |
| `controls` | Captured: ADS1115 with 4 pots, expression jack with detect, footswitches, status LEDs |
| `input` | Captured: two switched jacks (R normalled from L), RF filter, JFET-input op-amp buffers, solder-jumper level pads (0 / -10 / -20 dB), coupling to the codec, plus a VMID reference |
| `output` | Captured: coupling, low-pass, op-amp buffers, level jumper, non-latching DPDT bypass relays driven by an N-FET with flyback diode, output jacks |
| `power` | Captured: 9 V DC jack, polyfuse, P-FET reverse protection, 12 V TVS, AP63205 5 V buck, USB VBUS OR-ing, AP2112K 3.3 V LDO, ferrite-filtered +9VA / +5VA / +3V3A |

## What this is, honestly
- **Generated and unreviewed.** The files come from `../tools/build_schematic.py`, which places
  library symbols and connects pins with net labels (no drawn wires). Connectivity is checked by
  KiCad's netlist export and ERC; the layout has not been looked at and needs tidying by hand.
- **ERC result:** 0 errors. 6 dangling-label warnings (the optional display connector and the
  spare analog input, which have no connector yet), plus library warnings if your KiCad does not
  have its standard symbol libraries configured. ERC cannot tell you the analog design is right.
- **Power choices:** the AP63205 buck uses the datasheet's recommended set for 5 V (4.7u, 10u in, 2x22u out, 100n boot; datasheet read directly). The AP2112K-3.3, the 10 V gate zener, polyfuse and ferrite values are my picks and are **not** checked against their datasheets.
- **Known weaknesses:** the 5 V OR-ing diodes leave about 4.6 V on +5V, which is marginal for the codec's 4.5 V minimum (worse on USB alone); the AP2112K is 600 mA against a WiFi-heavy load; the analog rails are ferrite filters, not low-noise regulators; there is no power-good or sequencing. Measure before trusting.
- **Not verified:** the codec clock-pin tying, the level-pad and output-attenuator values (they
  assume a codec input of about 10 kOhm and full scale of about 1 Vrms, both derived from
  datasheet examples, not stated values), op-amp stability driving the 47u VMID reservoir, relay
  coil current vs the BSS138, jack switch wiring, footprints (several are placeholders), and part
  choices. Notes on the sheets mark each `[verify]`.
- **Datasheet-backed:** single-ended outputs on VOUT+ with VOUT- open; 0.1u + 10u on VCOM, VCC and
  VDD; about 4.7u input coupling.
- **Not simulated:** nothing here has been run in SPICE or on a bench. Build the perfboard front
  end (`../docs/02-perfboard-front-end.md`) and measure before trusting the analog values.
- **Design changes from the first spec:** low-leakage 1N4148 clamps instead of Schottky (the 1M bias resistor would see their leakage); series-resistor level pads sized for the codec's input impedance; codec input coupling 4.7u; VMID reference lives on the input sheet; the codec analog supply is `+5VA` (datasheet: 4.5 to
  5.5 V), not 3.3 V. `DET_EXPR` is active-low when a plug is inserted (it has a pull-down).

## Regenerate
Edit `../tools/build_schematic.py`, then, with KiCad 9 installed:

```
python hardware/tools/build_schematic.py
kicad-cli sch erc openstomp.kicad_sch
```
(`KICAD_DIR` overrides the KiCad install path.) Once you start editing in KiCad, stop
regenerating: the generator overwrites these files.
