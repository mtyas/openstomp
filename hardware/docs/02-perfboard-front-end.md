# OpenStomp: perfboard analog front-end plan

**Purpose.** Settle the analog values (input buffer, level pads, output filter, bias, power) on the bench before the PCB. It needs **no ESP32 and no codec**. A USB audio interface stands in for the converters, so what you measure is the analog stage alone.

Everything here is a starting point. Values marked `[tune]` are what the experiments are meant to decide. Part numbers are candidates.

---

## 1. Goals and pass/fail targets

| Question the bench must answer | How | Target |
|---|---|---|
| Which input buffer: JFET op-amp or discrete JFET? | Build both, measure noise, distortion, headroom | Lowest noise with clean headroom (about 4 Vpp or better on 9 V) |
| Does it load a pickup correctly (1 MΩ, no treble loss)? | Sweep through a pickup-like source impedance | Within ±0.5 dB to 15 kHz with a 100 kΩ source |
| Which level pad settings keep a hot pickup from clipping the converter? | Measure the output swing for hot and quiet sources | Hot humbucker under full scale, quiet single coil still well above the noise floor |
| What output low-pass and buffer values work? | Measure with the spec of the real codec input in mind | Flat to 20 kHz, strong attenuation above 40 kHz |
| Is the 9 V supply noisy? | Compare battery, a pedal supply and the real buck rail | No added hum or whine above the stage's own noise |
| Does a USB connection to a computer add hum? | Connect everything to a PC and an amp | Document the hum, test the ground-lift and isolator ideas |

Write results in the table in section 9 as you go.

---

## 2. Shopping list (about 15–25 parts types; cost roughly $30–60 plus test gear you may already own)

**Active parts**
| Qty | Part | Notes |
|---|---|---|
| 3 each | TL072, OPA1642, OPA1678 (DIP or SOIC-to-DIP adapters) | Compare as input and output buffers. TL072 is the baseline |
| 3 | J201 or 2N5457 (JFET) | Discrete buffer. Buy a few, they vary |
| 1 | NE5532 or equivalent | Optional output driver comparison |
| 1 | 78L09 / or a 9 V bench supply | If you want a regulated 9 V |
| 2 | 1N4148 or BAT54 diodes | Input clamps |

**Passives** (metal film 1% resistors, film capacitors for the signal path)
- Resistors: 100 Ω, 220 Ω, 470 Ω, 1 kΩ, 2.2 kΩ, 4.7 kΩ, 10 kΩ, 47 kΩ, 100 kΩ, 1 MΩ (2 of each)
- Film capacitors: 47 nF, 100 nF, 220 nF; ceramic or C0G: 100 pF, 470 pF, 1 nF, 2.2 nF, 4.7 nF
- Electrolytics or tantalum for coupling: 10 µF, 47 µF, 100 µF (and one 10 µF film or good bipolar for a coupling-cap comparison)
- Trimmer pots: 10 kΩ, 100 kΩ, 1 MΩ
- Three-position switch, or jumpers, for the level pad

**Hardware**
- Perfboard (solder-pad, not stripboard, for flexible grounding), IC sockets, wire, a 9 V battery clip, DC barrel jack, two 6.35 mm mono jacks, one 3.5 mm or 6.35 mm to your interface cable
- A small metal box or a copper-clad sheet as a shield (very useful for noise tests)
- A real guitar or bass, and one or two expression pedals from different brands (for the expression test later)

**Test gear**
- A USB audio interface with **at least one instrument/high-Z input and one line input and output**, preferably 24-bit. This is your measuring ADC and DAC.
- Software: **REW (Room EQ Wizard)** for sweeps, THD and noise, or another audio analyser. Audacity for quick spectrum checks.
- A digital multimeter. An oscilloscope is helpful but not required.
- A 9 V battery and a bench supply or a typical pedal power adaptor.

---

## 3. Safety and good practice
- Work from a **9 V battery or a bench supply**, never anything higher, and never plug the rig into mains-powered amps without checking the ground path.
- Power off before changing connections. Use sockets for ICs so you can swap parts.
- Keep wires short, especially around the input. Mount the input jack at the edge of the board.
- **Calibrate first**: connect the interface's output to its own input and record the loopback result. All other measurements are relative to this.

---

## 4. Circuits to build

All stages sit on a single 9 V rail with a 4.5 V bias (`VMID`). Signals are AC-coupled.

### 4.1 Bias and power (build first)
```
+9V ─ F: 10 Ω ─┬─ C 100 µF ─ C 100 nF ─► +9V_A
               └─► (to GND)
+9V_A ─ R 47 kΩ ─┬─ R 47 kΩ ─ GND
                 ├─ C 47 µF to GND
                 └─► op-amp (spare half, unity buffer) ─► VMID (4.5 V), 10 µF to GND at its output
```
Check: `VMID` is within 0.1 V of half the supply and has very low noise (you will test it in section 7).

### 4.2 Input buffer A: op-amp (build one channel, socketed op-amp)
```
Jack tip ─ R1 1 kΩ ─┬─ C1 100 nF film ─┬─► op-amp + input
                    C2 100 pF to GND   R2 1 MΩ to VMID
Op-amp configured as a unity-gain buffer (output tied to − input),
output ─ R3 100 Ω ─ C3 10 µF ─► level pad
Optional: BAT54/1N4148 clamps from the input to +9V_A and GND (small-signal protection)
```
Try: **TL072, OPA1642, OPA1678**, and **47 nF vs 100 nF vs 220 nF** for C1 (a smaller value cuts bass; 100 nF with 1 MΩ gives about 1.6 Hz).

### 4.3 Input buffer B: discrete JFET (build one channel)
```
Jack tip ─ R1 1 kΩ ─ C1 100 nF film ─┬─► JFET gate
                                      R2 1 MΩ to VMID
JFET (J201 or 2N5457): drain to +9V_A (100 nF to GND), source ─ R4 to GND
source ─ C3 10 µF ─► level pad
```
Choose **R4 so the source sits near mid-supply** `[tune]`: start at 10 kΩ and adjust with a trimmer, aiming for roughly the same DC level as `VMID` plus the gate-source drop. The JFET bias point varies between parts, so measure each device.

### 4.4 Level pad (between buffer output and your interface input)
Three taps, selected by a switch or jumpers `[tune]`:

| Setting | Series R | Shunt R to ground | Attenuation |
|---|---|---|---|
| 0 dB | 0 Ω | none | 0 dB |
| −10 dB | 10 kΩ | 4.7 kΩ | about −10 dB |
| −20 dB | 9.1 kΩ | 1 kΩ | about −20 dB |

These assume a light load. The real codec's input impedance will change the ratios, so re-measure with a 10 kΩ load resistor to ground at the pad output. Later, replace that with the codec's actual input impedance from the datasheet `[verify]`.

### 4.5 Output stage
```
Source (use your interface line output as a stand-in for the codec output)
  ─ C4 10 µF ─ R5 1 kΩ ─┬─ buffer (op-amp, unity or gain trim) ─ R6 100 Ω ─ C5 10 µF ─► output jack
                        C6 to GND (low-pass)
```
Try C6 values **1 nF, 2.2 nF, 4.7 nF** with R5 = 1 kΩ (corner about 160 kHz, 72 kHz, 34 kHz). Compare also **R5 = 470 Ω** and a second-order option (two RC stages) `[tune]`. Measure the response with loads of **10 kΩ and 1 kΩ**, and with 1 m and 5 m of cable.

---

## 5. Perfboard layout rules
1. **One ground point** (star). Run input-stage ground back to it separately from the power and output grounds.
2. Place the **input jack and input buffer at one end** and the output stage at the other. Keep the 1 MΩ node short and away from long wires.
3. Decouple every op-amp with 100 nF at its supply pins, plus 10 µF per board section.
4. Put the bias network away from the input.
5. Use sockets so parts swap quickly. Mount the board on standoffs inside a metal box connected to ground for the noise tests.
6. Label every node and keep a photo log.

---

## 6. Test setup
1. **Loopback calibration** in REW: interface output to its input. Save the response, noise floor and distortion.
2. **Signal source:** interface line output through a resistive attenuator to feed the buffer input at guitar-like levels (for example 10 mV, 100 mV, 1 V). Use a 10 kΩ and a 100 kΩ source resistor to emulate a pickup's source impedance (a rough stand-in) `[tune]`.
3. **Load:** interface line input through the level pad, with a 10 kΩ resistor to ground at the pad output.
4. **Supplies:** run each test on the battery first, then on a pedal power adaptor, then on a bench supply.

---

## 7. Experiments (do in this order)

**E1: Bias and power**
- Measure `VMID` and the supply with a multimeter. Note ripple on a scope or through the interface if you can.
- Record noise on `VMID` (AC-coupled into the interface with a 1:1 attenuator).

**E2: Input buffer comparison (A vs B)**
- Shorted input (through 1 kΩ), pad at 0 dB: record noise floor with A-weighting, and unweighted. Repeat for each op-amp and the JFET.
- 1 kHz sine at 10 mV, 100 mV, 1 V, 2 V peak: record THD and THD+N, and clipping level (the swing at which THD reaches 1%).
- Frequency sweep from 10 Hz to 40 kHz with 10 kΩ and 100 kΩ source resistors: record the loss at 10 kHz and 15 kHz.
- Note the input impedance with a series resistor test (drop across 1 MΩ).

**E3: Input capacitor and bias**
- Compare 47 nF, 100 nF and 220 nF, and a film capacitor against a ceramic X7R, for audible/measurable microphonics and distortion at low level.
- Tap the board, the jacks and the capacitors gently with a pen while listening, to check for microphonic noise.

**E4: Level pad**
- With a guitar or a recorded test file played through a loop, measure the loudest and quietest practical signals at each pad setting. Hot humbucker peaks can reach several volts. Decide which setting is the default `[tune]`.
- Record what the codec's full-scale input will need `[verify from datasheet]`; this decides the final pad values.

**E5: Output filter and buffer**
- Sweep from 20 Hz to 80 kHz (set your interface to 96 or 192 kHz so you can see the roll-off) with each C6 value. Record −3 dB point, and attenuation at 40 kHz and 80 kHz.
- Measure with 10 kΩ and 1 kΩ loads and with long cable. Check for stability (ringing on a 10 kHz square wave).
- Measure noise and THD with the buffer set for unity and for modest gain.

**E6: Power supply comparison**
- Repeat the noise measurement on the battery, a pedal supply and a switch-mode bench supply. Record any whine or hum.
- Add the 10 Ω + 100 µF filter in front of the stages and compare.

**E7: Real-world hum**
- Connect the interface to a PC by USB and the output to a guitar amp. Listen for hum. Try: ground lift on the output, a different USB port or cable, a powered hub, and battery-powered operation.
- Record which fixes work. This decides whether the PCB needs a USB isolator footprint or ground-lift switch (rev A includes both footprints).

**E8: Expression input (optional, same board)**
- Build the TRS wiring with a 3.3 V reference stand-in (a regulator or a battery divider) and read the wiper with a multimeter or the interface's DC-coupled input if it supports it.
- Try a Boss/Roland-style pedal and a Moog or Yamaha-style pedal. Record which terminal is the wiper and the resistance range of each, to confirm the tip/ring swap and the 1 MΩ pull-down values.

---

## 8. Decision rules for the schematic
| Result | Decision |
|---|---|
| Op-amp noise within 3 dB of the JFET and cleaner distortion | Use the op-amp buffer (easier to produce) |
| JFET is clearly quieter or sounds better | Use the discrete JFET with a trimmer for R4 at rev A, then fix the value |
| Hot signals clip at 0 dB | Make −10 dB the default pad and keep the others as options |
| Output noise above the codec's capability | Strengthen the low-pass or move to a second-order filter |
| Supply noise audible | Add the extra LC/RC filter and a separate regulator for the analog section |
| USB hum present | Populate the isolator footprint or ship a ground-lift switch |

---

## 9. Results sheet (fill in)

| Test | Configuration | Result | Pass? | Notes |
|---|---|---|---|---|
| Loopback noise floor (interface) | | | | |
| VMID level / noise | | | | |
| Buffer noise A-weighted | TL072 | | | |
| | OPA1642 | | | |
| | OPA1678 | | | |
| | J201 | | | |
| THD+N at 100 mV / 1 V | each buffer | | | |
| Clipping level | each buffer | | | |
| HF loss, 100 kΩ source | each buffer | | | |
| Level pad ratios (loaded) | 0 / −10 / −20 dB | | | |
| Output −3 dB, 40 kHz, 80 kHz | C6 = 1 / 2.2 / 4.7 nF | | | |
| Supply comparison | battery / pedal supply / bench | | | |
| USB hum | fixes tried | | | |
| Expression wiring | pedal brands | | | |

Take the final values from this sheet into the schematic spec (sheets 4, 5 and 6) before ordering the PCB.

---

## 10. Suggested schedule (part-time)
| Week | Work |
|---|---|
| 1 | Order parts and gear. Build the bias and power section (E1). Calibrate loopback |
| 2 | Build both input buffers on the same board, run E2 and E3 |
| 3 | Level pad and output stage, run E4 and E5 |
| 4 | Power and hum tests (E6, E7), expression tests (E8). Fill in results. Update the schematic spec |
