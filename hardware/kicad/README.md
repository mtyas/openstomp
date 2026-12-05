# KiCad schematic (rev A, draft)

Open `openstomp.kicad_pro` / `openstomp.kicad_sch` in KiCad 9. Hierarchy root plus four sheets.

| Sheet | State |
|---|---|
| `mcu` | Captured: ESP32-S3-WROOM-1 with the GPIO map, EN/BOOT, USB-C with ESD protection, VBUS sense, debug header, pull-ups |
| `codec` | Captured: PCM3060 (I2C mode, 5 V analog / 3.3 V digital supplies), clock series resistors, decoupling |
| `controls` | Captured: ADS1115 with 4 pots, expression jack with detect, footswitches, status LEDs |
| `power` | **Stub only.** Marks the rails as driven so ERC works. No regulators, fuse, reverse-polarity or USB OR-ing yet |
| Input buffers, output filters, bypass relays and their jacks | **Not captured yet** (spec sheets 4 and 5) |

## What this is, honestly
- **Generated and unreviewed.** The files come from `../tools/build_schematic.py`, which places
  library symbols and connects pins with net labels (no drawn wires). Connectivity is checked by
  KiCad's netlist export and ERC; the layout has not been looked at and needs tidying by hand.
- **ERC result:** 0 errors that matter. 2 errors remain by design (codec analog inputs are
  undriven until the input sheet exists), 13 dangling-label warnings (nets that belong to
  sheets not captured yet, plus the optional display), and library warnings if your KiCad does
  not have its standard symbol libraries configured.
- **Not verified:** capacitor values around the codec (VCOM and others) against the datasheet's
  application circuit, the codec clock-pin tying, footprints (several are placeholders), and
  component choices. Notes on the sheets mark each `[verify]`.
- **Design change from the first spec:** the codec analog supply is `+5VA` (datasheet: 4.5 to
  5.5 V), not 3.3 V. `DET_EXPR` is active-low when a plug is inserted (it has a pull-down).

## Regenerate
Edit `../tools/build_schematic.py`, then, with KiCad 9 installed:

```
python hardware/tools/build_schematic.py
kicad-cli sch erc openstomp.kicad_sch
```
(`KICAD_DIR` overrides the KiCad install path.) Once you start editing in KiCad, stop
regenerating: the generator overwrites these files.
