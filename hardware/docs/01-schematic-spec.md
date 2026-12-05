# OpenStomp rev A: ESP32-S3 schematic specification

This is the capture-ready design for the KiCad schematic. It lists sheets, nets, pin assignments, part choices and starting values.

**Honest limits.**
- I could not retrieve the PCM3060 pin table or the Espressif design-guideline numbers during research. The codec is therefore described **by pin function, not pin number**. Capture the symbol from the TI datasheet (SLAS533B, `ti.com/lit/gpn/PCM3060`) and the typical-application figure in it, and follow those over anything here.
- `[verify]` marks a value or part that must be checked against a datasheet before you order boards. `[tune]` marks a value that needs bench measurement.
- Part numbers are candidates, not a checked BOM.

Reference documents: ESP32-S3-WROOM-1 datasheet, ESP Hardware Design Guidelines (ESP32-S3), TI PCM3060 datasheet and the SLAU220 evaluation-module schematic.

---

## 1. Sheet list

| Sheet | Contents |
|---|---|
| 1 Power | 9 V input, protection, 5 V buck, 3.3 V digital, 3.3 V analog (and 5 V analog if the codec needs it), mid-rail bias |
| 2 MCU | ESP32-S3-WROOM-1 module, EN/boot, decoupling, USB-C, programming header |
| 3 Codec | PCM3060 (or alternate), I2S, I2C, clocks, reference decoupling |
| 4 Input | Left/right instrument inputs, switched jacks, buffers, level pads |
| 5 Output | Reconstruction filters, output buffers, bypass relays, jacks |
| 6 Controls | 4 pots, expression input, footswitches, LEDs, ADC |
| 7 Optional | MIDI in, display connector, debug header |

---

## 2. Sheet 1: Power

```
DC jack (2.1 mm, centre-negative: tip = GND, sleeve = +9 V as seen at jack)
   │
   ├─ F1 resettable fuse (about 500 mA hold) ─ Q1 P-FET reverse-polarity ─ D1 TVS (12 V class, e.g. SMBJ12A) ─► +9V_IN
   │
   +9V_IN ──► C 100 µF bulk + 10 µF ceramic
        ├──► U1: 9 V → 5 V buck, ≥ 1 A, low EMI ───────────────► +5V
        ├──► op-amp rail for sheets 4/5 (L1 ferrite + 100 µF + 100 nF) ► +9V_A
        └──► relay coil rail (via +5V or +9V_A depending on relay)
   +5V ─┬─ D2 Schottky-OR with USB VBUS (no back-feed to USB) 
        ├─► U2: 3.3 V digital, ≥ 1 A (buck or LDO, e.g. TLV75533 class) ─► +3V3_D
        └─► U3: low-noise 3.3 V analog LDO (e.g. LT3042 or TPS7A20 class) + ferrite ─► +3V3_A
   +9V_A ─► R divider 2 × 10 kΩ → 4.5 V, buffered by a spare op-amp, 47 µF → VMID (bias for AC-coupled stages)
```

Design notes:
- **Isolate analog and digital supplies.** `+3V3_A` and `+9V_A` feed only sheets 3, 4 and 5. A ferrite bead plus capacitors separates them from the switching rails.
- **Current budget.** Idle about 150 mA at 9 V; WiFi bursts raise 3.3 V demand to 300–500 mA `[verify against module datasheet]`. Size U1 and U2 for peaks, and add at least 220 µF bulk on `+3V3_D` to smooth bursts.
- **Buck input rating.** A 9 V adaptor can deliver more than 9 V unregulated. Choose a buck rated well above that (for example 18 V or higher) `[verify]`.
- **Codec supply.** The PCM3060 analog and digital supply voltages must come from its datasheet. If the analog section needs 5 V, run it from a filtered `+5V_A` instead of `+3V3_A` `[verify]`. The ESP32 I/O stays at 3.3 V; the codec digital I/O level must match 3.3 V.
- **USB power.** Diode-OR VBUS into `+5V`. Add a divider (100 kΩ / 47 kΩ) from VBUS to a GPIO to detect USB presence.
- **Soft start and sequencing.** Enable `+3V3_A` and the relay rail only after `+3V3_D` is stable (use the PG pin or an RC enable delay).

---

## 3. Sheet 2: MCU

**Part:** ESP32-S3-WROOM-1-N16R8 (16 MB flash, 8 MB octal PSRAM).

| Item | Value |
|---|---|
| Decoupling | 10 µF + 100 nF at the module 3V3 pin, placed at the pad |
| EN | 10 kΩ pull-up to 3V3, 1 µF to GND, plus a reset button to GND `[verify against design guideline]` |
| GPIO0 (BOOT) | Button to GND, 10 kΩ pull-up. Holding it low at reset enters ROM download mode, which works over USB |
| Strapping pins | GPIO0, GPIO3, GPIO45, GPIO46. Leave GPIO3, 45, 46 unconnected or with test pads only |
| Antenna | Place the module at a board edge with the antenna overhanging, with no copper, jacks or metal enclosure nearby `[verify keep-out dimensions in datasheet]` |

**USB-C (sheet 2):**
- CC1 and CC2 each 5.1 kΩ to GND (marks the pedal as a device).
- D+ → GPIO20, D− → GPIO19, with ESD array **USBLC6-2SC6**, and 22 Ω series resistors if the guideline calls for them `[verify]`.
- VBUS through the diode-OR, with a 10 µF capacitor.
- Shield to chassis ground through 1 MΩ and 4.7 nF (only if the enclosure is metal and chassis is defined). Otherwise tie to GND `[tune]`.
- Footprints for an optional USB isolator (ADuM3160-class) on the data lines, populated only if ground-loop hum appears. The isolated side would need its own 5 V.

**Debug:** 6-pin header with 3V3, GND, EN, GPIO0, UART TX (GPIO43), UART RX (GPIO44).

### 3.1 ESP32-S3 pin assignment

| GPIO | Net | Notes |
|---|---|---|
| 0 | BOOT | Strapping. Button, 10 kΩ pull-up |
| 1 | EXPR_ADC | ADC1. RC filter, protection |
| 2 | SPARE_ADC | ADC1. Second expression or battery sense |
| 3 | NC | Strapping, test pad only |
| 4 | VBUS_SENSE | ADC1. Divider from VBUS |
| 5 | DET_EXPR | Expression jack switch contact |
| 6 | DET_INR | Right input jack switch contact |
| 7 | DET_OUTR | Right output jack switch contact |
| 8 | I2S_MCLK | To codec SCKI |
| 9 | I2S_BCLK | To codec BCK |
| 10 | I2S_WS | To codec LRCK |
| 11 | I2S_DOUT | ESP32 → codec DAC input |
| 12 | I2S_DIN | Codec ADC output → ESP32 |
| 13 | I2C_SDA | Codec, ADS1115, optional display |
| 14 | I2C_SCL | 2.2 kΩ pull-ups to 3V3 `[tune]` |
| 15 | CODEC_RST | To codec RST (it has an internal pull-down per the datasheet snippet) |
| 16 | RELAY_EN | Gate of the relay driver FET |
| 17 | FSW1 | Bypass footswitch, 10 kΩ pull-up, 100 nF debounce |
| 18 | FSW2 | Second footswitch |
| 19 | USB_D− | Native USB |
| 20 | USB_D+ | Native USB |
| 21 | LED_STATUS | PWM, through resistor |
| 33, 34 | not on the module | GPIO33 and GPIO34 are not brought out on the WROOM-1 (datasheet v1.8 pin table) |
| 35, 36, 37 | reserved | Octal PSRAM on the R8 variants |
| 38 | LED2 / RGB | Second LED or addressable LED |
| 39 | DISP_SCK | Optional display. Also JTAG fallback |
| 40 | DISP_MOSI | |
| 41 | DISP_DC | |
| 42 | DISP_CS | |
| 43 | UART0_TX | Console, or MIDI out |
| 44 | UART0_RX | MIDI in through an opto-isolator (solder jumper) |
| 45 | NC | Strapping (VDD_SPI), leave alone |
| 46 | NC | Strapping, leave alone |
| 47 | DISP_RST / BL | Optional |
| 48 | ADS_RDY | ADS1115 ALERT/RDY |

This leaves GPIO 1–10 on ADC1, which stays usable while WiFi is on. ADC2 pins are not used for analog readings. `[verify the ADC2/WiFi restriction for the S3 in the ESP-IDF docs]`

---

## 4. Sheet 3: Codec

**Part:** PCM3060PW (TSSOP-28). Pin-compatible alternates do not exist, so a different codec means a different symbol and footprint.

Connect by function (pin numbers from the datasheet):

| Codec function | Connects to |
|---|---|
| System clock input (SCKI) | I2S_MCLK (GPIO8) through a 33 Ω series resistor. At 48 kHz use 256 × fs = 12.288 MHz `[verify the supported ratios: 256, 384, 512, 768 fs]` |
| BCK, LRCK | I2S_BCLK, I2S_WS, with the **ESP32 as I2S master** and the codec as slave |
| DIN (DAC data in) | I2S_DOUT (GPIO11) |
| DOUT (ADC data out) | I2S_DIN (GPIO12) |
| Control interface | I2C mode: MODE (pin 28) tied directly to DGND; MC/SCL (pin 1) to GPIO14, MD/SDA (pin 2) to GPIO13, MS/ADR (pin 27) sets the address (TI datasheet SLAS533B) |
| RST | CODEC_RST (GPIO15), 100 nF to GND |
| VINL, VINR | Sheet 4 outputs |
| VOUTL, VOUTR | Sheet 5 inputs |
| Reference / common-mode pins | Capacitors exactly as in the datasheet's typical-application circuit |
| Supplies and grounds | Per datasheet. Separate analog and digital ground pins join at one point under the chip |

Design notes:
- Place the bypass capacitors at the pins first, then route.
- Keep I2S traces short, away from the input stage, with series resistors (33 Ω) at the ESP32 end on BCLK, WS and DOUT.
- MCLK from the ESP32 should come from a clean clock source. Measure jitter. If the converter noise is poor, add a dedicated 12.288 MHz oscillator to SCKI and use the ESP32 in slave mode, which changes the I2S roles. Keep a footprint for the oscillator `[tune]`.
- Check the codec's ADC and DAC group delay in the datasheet, so you know how much of the latency budget it takes.

---

## 5. Sheet 4: Instrument input (one channel shown; repeat for R)

```
Jack tip ─ R1 1 kΩ ─┬─ C1 100 nF film ─┬─ U4A non-inverting input (JFET-input op-amp)
(switched jack)     C2 100 pF to GND   R2 1 MΩ to VMID
                                      D3/D4 clamp to rails (or small-signal diodes)
U4A: unity-gain buffer, output through R3 100 Ω ─► level pad ─► C3 10 µF ─► codec VIN
Level pad: three-position switch or solder jumpers selecting 0 dB, −10 dB, −20 dB   [tune]
```

Starting values (all `[tune]`):
- **Input high-pass:** 100 nF with 1 MΩ gives about 1.6 Hz. Fine for guitar and bass.
- **RF filter:** 1 kΩ with 100 pF gives about 1.6 MHz and keeps radio pickup out of the buffer.
- **Op-amp:** try OPA1642 or OPA1678 class, TL072 as a baseline for comparison. Powered from `+9V_A` with the signal biased at `VMID` (about 4.5 V). Keep rail decoupling at the op-amp pins.
- **Codec drive level:** match the codec's full-scale input from its datasheet and set the pad so a hot humbucker does not clip the converter while quiet single coils still fill the range `[verify the PCM3060 full-scale input]`.
- **Right-channel normalling:** use a switched jack so that the left signal feeds the right buffer when nothing is plugged into R. The switch contact also drives DET_INR.

---

## 6. Sheet 5: Output, bypass, jacks (one channel shown)

```
Codec VOUT ─ C4 10 µF ─ R4 1 kΩ ─┬─ U5A buffer (op-amp, gain trim) ─ R5 100 Ω ─ C5 10 µF ─► relay NO contact
                                C6 2.2 nF to GND (low-pass, about 72 kHz) [tune]
Relay COM ─► output jack tip.   Relay NC ─► input jack tip (true bypass path, from before the buffer)
```

- **Low-pass:** a simple RC at the codec output addresses the high-frequency noise some Daisy builders saw on newer codec revisions. Replace with a second-order filter if measurement shows leakage of converter noise `[tune]`.
- **Relays:** two **non-latching DPDT signal relays** (one per channel), coil driven by an N-FET from RELAY_EN, with a flyback diode. Non-latching means the pedal is in bypass when unpowered. Coil current is paid only while the effect is engaged. A latching relay with a power-fail reset circuit is the alternative if current draw matters.
- **DPDT use:** one pole switches the output jack between the effect output and the bypass path. The second pole switches the input load, so the effect input is disconnected in bypass if you want true bypass `[decide]`.
- **Click control:** mute the DAC for a few milliseconds around relay changes, and bring the relay in only after the DAC output has settled.
- **Output level:** provide a trim or a switch for instrument level and line level.

---

## 7. Sheet 6: Controls

**Pots (4):** each a 10 kΩ linear pot between `+3V3_A` (filtered) and GND, wiper through 1 kΩ and 100 nF to an ADS1115 channel (AIN0–AIN3). ADS1115 on I2C (address 0x48), ALERT/RDY to GPIO48. Smooth and add hysteresis in software.

**Expression input (TRS 6.35 mm):**
- Sleeve → GND. One of tip/ring → 3.3 V reference through a 1 kΩ resistor. The other → wiper input.
- A solder jumper or firmware option swaps the tip and ring roles (brands differ).
- Wiper path: 1 kΩ series, 100 nF to GND, then GPIO1 (ADC1). Add clamp protection (small-signal diodes to 3V3 and GND) and a 1 MΩ pull-down so an unplugged jack reads cleanly `[tune]`.
- Switch contact on the jack → GPIO5 to detect a pedal.
- `GPIO2` carries a second analog input footprint for an optional external ADC.

**Footswitches:** SPST momentary, 10 kΩ pull-up, 100 nF to ground, 1 kΩ series for ESD. Debounce in software.

**LEDs:** status LED on GPIO21 through a current-limit resistor; second LED or addressable LED on GPIO38.

---

## 8. Sheet 7: Optional blocks

- **MIDI in:** 3.5 mm TRS-A jack, 220 Ω resistors, 6N138-class opto-isolator, output to GPIO44 through a solder jumper.
- **Display connector:** 8-pin FFC or header with SPI on GPIO39–42, reset/backlight on GPIO47, 3V3 and GND.
- **Test points:** `+9V_IN`, `+5V`, `+3V3_D`, `+3V3_A`, `VMID`, I2S lines, codec VINL/VOUTL, and both ADC outputs.
- **Mounting and chassis ground:** 4 mounting holes, with a chassis-ground pad tied to GND through a footprint for a resistor and capacitor in parallel `[tune]`.

---

## 9. Candidate parts (all `[verify]` before ordering)

| Ref | Function | Candidate |
|---|---|---|
| U_MCU | Module | ESP32-S3-WROOM-1-N16R8 |
| U_CODEC | Codec | PCM3060PW (TSSOP-28) |
| U_ADC | Pot ADC | ADS1115 (MSOP-10) |
| U4/U5 | Input and output op-amps | OPA1642 / OPA1678 (compare with TL072) |
| U_USB | ESD | USBLC6-2SC6 |
| U1 | 9 V → 5 V buck | Any ≥ 1 A, 18 V+ input, low-noise part |
| U2 | 3.3 V digital | TLV75533-class LDO, or a buck |
| U3 | 3.3 V analog | LT3042 or TPS7A20-class |
| Q1 | Reverse protection | P-channel MOSFET, ≥ 20 V |
| K1/K2 | Bypass relays | DPDT signal relay, 3–5 V coil |
| J_USB | USB-C | 16-pin USB 2.0 receptacle |
| J_IN/J_OUT | Audio jacks | 6.35 mm switched mono jacks (4) |
| J_EXP | Expression | 6.35 mm switched stereo (TRS) jack |
| RV1–4 | Pots | 9 mm panel pots, 10 kΩ linear |
| SW1/2 | Footswitches | Momentary SPST, panel mount |

---

## 10. Rev A checklist before you order boards

1. Capture the codec from the TI datasheet and confirm supply voltages, full-scale input, clock ratios, I2C mode pins, and group delay.
2. Check ESP32-S3-WROOM-1 pin table for your exact module: strapping pins, GPIO33/34 with octal PSRAM, USB pins, and the antenna keep-out.
3. Confirm the 9 V buck input rating and the 3.3 V peak current.
4. Build and measure the input and output stages on perfboard (Phase 2 of the plan) before committing component values.
5. Run ERC in KiCad, then a review pass against the ESP32-S3 schematic checklist from Espressif.
6. Put test points on every rail and signal in section 8.
7. Decide: latching or non-latching relays, true bypass or buffered bypass, external or on-chip ADC for the expression input.
