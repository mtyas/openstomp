# Schematic review, rev A draft

First review pass of the generated KiCad schematic, done by the same assistant that generated
it, so it is not an independent review. A human with analog and power-supply experience should
repeat it before any board is ordered.

## What was checked, and how
- **Connectivity:** exported the netlist with `kicad-cli` and read every net: power rails, I2C,
  I2S, USB, relay driver, jack detect, normalling, pads. Looked for single-node nets and floating
  pins. Only the optional display pins and the spare ADC pin are alone on their net (intended).
- **ERC:** 0 errors; 6 dangling-label warnings (display connector, spare ADC).
- **Footprints:** all 164 placed components have a footprint that exists in the KiCad 9 library and
  has a pad for every symbol pin that is wired. (This is mechanical: it does not say the footprint
  is the right physical part.)
- **Datasheets read and compared:** PCM3060 (TI SLAS533B), ESP32-S3-WROOM-1 v1.8, AP63205
  (Diodes), OPA1678 (TI), AP2112 (Diodes).

## Fixed in this pass
| # | Problem | Fix |
|---|---|---|
| 1 | **No I2C pull-ups** on SDA/SCL (the spec called for them; the first capture missed them) | 2.2k to 3V3D on the MCU sheet |
| 2 | Expression jack footprint had no pads for the switch contacts (`RN`, `TN`), so detection could not be wired on a board | Switched TRS footprint (Neutrik NJ5FD-V) |
| 3 | 0 dB level pad shipped open: with all three solder jumpers open there is no signal path | 0 dB jumper is now the bridged variant |
| 4 | Input fuse "500 mA hold" is marginal: worst case 5 V rail load (LDO 0.6 A + relays + codec) is about 470 mA at 9 V | 1 A hold |
| 5 | Sheet note called the OPA1678 "JFET-input" | Corrected to "low input bias (10 pA typ.)" |

## Confirmed against datasheets
- **PCM3060:** analog VCC 4.5-5.5 V, digital VDD 2.7-3.6 V; I2C mode when MODE is tied to DGND;
  single-ended outputs on VOUT+ with VOUT- open; 0.1u + 10u on VCOM; about 4.7u input coupling.
- **AP63205:** 3.8-32 V in, fixed 5 V, 2 A; EN may be tied to VIN; FB to the output; 4.7u / 10u /
  2x22u / 100n is its recommended set for 5 V; inductor DC rating at least 35 % above load.
- **OPA1678:** 4.5-36 V single supply, 10 pA typical input bias (so the 1 M bias resistor is
  fine), output swings to within 800 mV of the rails into 2k (our +/-1 V signal about 4.5 V is
  well inside).
- **AP2112:** 2.5-6 V in, 600 mA minimum, 1u X7R ceramics, EN up to 6 V (tying it to VIN is fine).
- **ESP32-S3-WROOM-1:** the GPIO map matches the module pin table; IO35-37 are PSRAM on the
  N16R8 and are left open; strapping pins IO3/45/46 are left open.

## Open issues (not fixed; need a decision or a measurement)
Ranked roughly by how likely they are to bite.

1. **+5V rail is about 4.6 V.** Two Schottky diodes OR the buck and USB VBUS. The codec's analog
   supply minimum is 4.5 V, and on USB alone (4.75 V minus a diode drop, minus the ferrite) the
   rail can fall below it. Options: an ideal-diode/P-FET OR-ing circuit, a 5.3 V buck output, or
   require the 9 V supply for the analog path.
2. **USB-powered current.** USB 2.0 allows 500 mA. WiFi peaks, relay coils and the LDO can exceed
   that. Needs either a current budget, a limit on the USB path, or "9 V required to run".
3. **3.3 V headroom.** The AP2112K guarantees 600 mA. ESP32-S3 WiFi TX peaks plus codec and LEDs
   may approach it. A 1 A LDO or a second buck would remove the question.
4. **Codec clocking.** SCKI1/SCKI2, BCK1/BCK2 and LRCK1/LRCK2 are tied together to one I2S master
   (the ESP32). I did not confirm in the datasheet that this is allowed, nor how the pin
   directions are selected in I2C mode. Read the clock section before layout.
5. **ESP32-S3 MCLK output** on GPIO8 via the GPIO matrix, at 12.288 MHz: not verified.
6. **Codec RST at power-up.** RST is driven by GPIO15 with a 100 nF to ground and no defined pull
   while the MCU boots. Add a pull resistor to a defined level, and check the datasheet's power-on
   reset requirements.
7. **Level-pad and output-attenuator values** assume a codec input of about 10 kOhm and full scale
   of about 1 Vrms, both *derived* from datasheet examples (the 3 Hz / 4.7u and 9.1k / 2 Vrms
   examples), not stated values. Measure on the perfboard.
8. **Jack switch conventions** (`SN` closed to `S` when unplugged, `TN` closed to `T`) are from the
   KiCad symbols, not from a chosen jack's datasheet. DET_INR / DET_OUTR / DET_EXPR polarity
   depends on it. The 6.35 mm footprints used are placeholders; the exact jack is not chosen.
9. **Input surge.** The 12 V TVS (SMAJ12A) will conduct on an unregulated adaptor that idles
   above about 13 V. Fine for a regulated 9 V pedal supply; document the allowed adaptor.
10. **VMID buffer stability** into a 47u reservoir behind 47 Ohm: simulated with a generic op-amp,
    settles in about 200 ms with no overshoot (see `hardware/sim/RESULTS.md`). Recheck with TI's
    macromodel or on the bench.
11. **Relay driver:** one BSS138 for two coils. Coil current depends on the relay chosen
    (Finder 30.22 footprint is a placeholder). Verify current, and that pickup works at 4.6 V.
12. **Analog rails are ferrite filters,** not low-noise regulators. Audio noise floor is unknown
    until measured. `+3V3A` is just a filtered branch of `+3V3D`.
13. **Missing on purpose:** MIDI in/out, the display connector, a status for power-good, rail
    sequencing, programming/test pads for IO3/45/46, USB isolator footprint, ESD on the audio
    jacks, and the second relay pole (unused).
14. **Output -20 dB jumper raises the low corner to about 31 Hz** (found by SPICE): the 51R shunt
    follows the 10u coupling capacitor. Use 47u there or move the attenuator ahead of it.
15. **Layout-dependent items** (ground strategy, antenna keep-out, star points, bulk placement) are
    not addressed because there is no PCB yet. The schematic uses one GND net for analog and
    digital; the plan is to separate them physically in layout.

## What this review cannot tell you
Whether it sounds good, whether the noise floor is acceptable, whether the buck is quiet enough, or
whether the WiFi radio coexists with the analog section. Those need hardware.
