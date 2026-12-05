# Open Guitar Pedal: Design Plan

Working title: **OpenStomp** (stereo in/out, expression input, 4 knobs, WiFi + Bluetooth + USB audio, open firmware SDK).

**How to read this document.** Items marked **[src]** come from the web research listed at the end. Items marked **[eng]** are standard engineering practice or my own judgment, and you should check them against datasheets. Items marked **[verify]** are things I could not confirm.

---

## 1. What the research found

### 1.1 The FM-1 is probably not an ESP32 **[src]**
- M-VAVE released **FM-1 Open** in Oct 2026. It contains an SDK, a browser workbench with a simulator, and official firmware. Source: `github.com/m-vave/fm1_open`.
- **Licence:** the application source is GPLv3 with an "SDK linking exception". The **device engine is a closed binary SDK** under separate terms.
- **Toolchain:** the build uses the **JieLi toolchain 2.5.3 (PI32v2 clang, r3 CPU target)**, plus WASI SDK for the web simulator. This points to a **JieLi (Zhuhai Jieli) PI32-family SoC**, a common cheap Bluetooth audio chip. No page names the exact chip, RAM, flash or codec **[verify]**.
- **Flashing:** done from the browser workbench over USB. The protocol is not documented in what I read.
- **Connectivity:** BLE MIDI in and out, USB MIDI, DIN MIDI in. **USB audio is not mentioned anywhere I found [verify]**. If your FM-1 enumerates as a USB audio device, confirm that on your own unit.
- Community firmwares exist: Felucca, Groove OS and others.

**What this means for you:**
1. "Same chip as the FM-1" would mean a JieLi part with a partly closed SDK and a Windows-only toolchain. That works against an *open* pedal. **Do not copy that platform.**
2. The FM-1 is a good model for the **developer experience**: browser workbench, simulator, flash from a web page, and community firmware. Copy that approach.
3. Do not copy FM-1 Open code into a permissively licensed project. It is GPLv3 with extra terms.

### 1.1b Update: chip supplied by you, and the FM1_AudioBase repo
You supplied: **JieLi AC791N / AC7911B8, 32-bit dual-core pi32v2**. That matches the toolchain finding above. I could not find those part numbers on the repo pages themselves, which only say "JieLi AC79, pi32v2", so the exact variants rest on your information.

`github.com/stevexfer/FM1_AudioBase` (GPL-3.0-only, v0.1, "very early development") is community firmware for the FM-1 itself. What it shows **[src]**:
- **USB audio works** on the FM-1: one function with a 48 kHz 16-bit stereo play stream and a record stream, plus USB-MIDI and TRS MIDI in.
- **App API** is three C functions: `app_init`, `app_frame` (about 66 Hz) and `app_audio` (an interrupt, 256 frames per call, interleaved ±32767 samples). A second core with an FPU is available through `fw_core1_run`.
- **Constraints:** no float in the audio interrupt file, no malloc or libc, no flash writes while audio runs, watchdog about 8 s.
- **Flashing:** over USB-MIDI (SysEx) from Chrome/Edge or a Python script, with USB rescue and bootloader modes. This is the "browser flasher" model recommended in section 5.5.
- **Not documented:** CPU clock, total RAM and flash, codec part, any analog **input** path, BLE details, and pin map. The audio callback only receives and returns output samples.

**Consequences for the pedal:**
1. The FM-1 is an output-only synth design. Nothing public shows an instrument ADC path, so a guitar pedal on this chip would need a board design from JieLi's own AC79 SDK and datasheets, which are not public in what I found.
2. The 256-frame block is about 5.3 ms at 48 kHz before any codec delay, which is already above the 3 ms round-trip target. A custom AC79 design might use smaller blocks, but that is unverified.
3. The closed engine, Linux-only toolchain, and missing hardware docs remain. The ESP32-S3 recommendation stands.
4. **Useful reuse:** the app model, the web/MIDI flasher and the rescue modes are good templates for your SDK. If you want the FM-1 itself to act as a cheap effects test bench through its USB audio, that is feasible but limited to 16-bit, 48 kHz.

### 1.2 Prior art for an open DSP pedal **[src]**
| Project | What it is | Use for you |
|---|---|---|
| **Cleveland Music Co. Hothouse** + `HothouseExamples` | Daisy Seed pedal kit, stereo capable, input and output buffering, power filtering. Open repos at `clevelandmusicco/open-source-pedals` | Closest to what you want. Study its I/O buffer and power design. It has no wireless. |
| **PedalPCB Terrarium** | Daisy Seed pedal board with 6 pots, 4 toggles, 2 footswitches | Control layout reference |
| **GuitarML Seed / FunBox / DaisySeedProjects** | Open firmware, KiCad files, neural effects | Effect ideas and code reuse |
| **Daisy Seed rev 7 note** | Builders reported output noise after the codec changed. A simple low-pass at the output fixed it | Plan an output reconstruction filter |
| **adaand00/Hypersonic** | Work-in-progress ESP32-S3 audio platform with overdrive, compression, wah, rotary and echo | Closest ESP32-S3 prior art. Read its I2S and codec choices. |
| **Elektor Audio DSP FX Processor** | ESP32 with ADAU1701 DSP | Alternative architecture (external DSP) |
| **Notre Dame guitar effects (ESP32 + WM8960)** | University report | Proof that ESP32 + I2S codec guitar effects work, with latency noted as an area to improve |
| **JonasNorling/guitarboard** | STM32 with WM8731 | Codec wiring reference |
| **Chrismettal/PedalDev** | Pedal dev platform | Look at enclosure and layout ideas |

The searches turned up **no complete open ESP32-S3 pedal with a stereo codec, expression input, USB audio and wireless**. That gap is your opportunity.

### 1.3 ESP32 facts relevant to audio **[src]**
- Espressif's `esp_device_uac` component (built on TinyUSB) turns an ESP32-S3 or P4 into a **USB Audio Class device**. It supports configurable sample rate, up to 8 speaker channels and 4 mic channels, volume and mute, and an asynchronous **feedback endpoint**. Use ESP-IDF, not the Arduino core, which does not build TinyUSB audio.
- Espressif's own figures: most audio-effect modules use **under 1% CPU on an S3 at 240 MHz**. The heaviest, a multiband compressor, uses under 5%. Simple effects are easy. Heavy ones such as neural amps and long convolution reverb are the real limit.
- The S3 and P4 both have PIE vector instructions that help DSP. The P4 is faster and aimed at multimedia. **The P4 has no built-in WiFi or Bluetooth** (it needs a companion chip such as an ESP32-C6) **[eng]**.
- ESP-IDF recommends the Audio PLL clock for accurate I2S rates.
- Hackaday and forum reports suggest USB adds most of the latency in USB-based designs. A direct I2S codec avoids that.
- No source gave measured round-trip latency for ESP32 + codec at 48 kHz. **You must measure it yourself.**
- An "ESP32-S31" appeared in a 2026 comparison article. I did not verify it. Check Espressif's roadmap before you commit.

---

## 2. Requirements

**Must have**
- Stereo in and stereo out (4 × 6.35 mm jacks). Right input is normalled to left when unplugged (switched jack).
- Expression pedal input (TRS jack, configurable polarity).
- 4 knobs, at least 1 bypass footswitch, status LED.
- WiFi, Bluetooth (BLE MIDI plus control), USB-C with **USB audio** (class compliant, no driver on Windows 10+, macOS, Linux, iOS).
- Standard 9 V DC centre-negative power, with USB-C as a bench or fallback supply.
- Open hardware (KiCad) and an open firmware SDK. Anyone should be able to write and flash effects.
- Unbrickable. There must always be a way to recover.

**Targets**
| Item | Target |
|---|---|
| Sample rate | 48 kHz (96 kHz stretch) |
| Converter | 24-bit |
| Round-trip latency (analog in to analog out) | **under 3 ms**, ideally about 2 ms |
| Dynamic range | 100 dB or better A-weighted on the analog path (aim; budget codecs reach about 90–95 dB) |
| Input impedance | 1 MΩ (guitar). Line-level mode optional |
| Idle current at 9 V | under 150 mA |
| Bypass | Relay-based true bypass that falls back to bypass when unpowered |

**Optional (v2)**: small OLED or colour LCD, MIDI TRS-A input, second footswitch (tap tempo), SD card for IRs.

---

## 3. Key architectural decisions

### 3.1 Processor: recommend **ESP32-S3** for v1 **[eng]**
| Option | Pros | Cons |
|---|---|---|
| **ESP32-S3** (dual LX7, 240 MHz, PIE) | WiFi + BLE 5 built in, native USB OTG, big ecosystem, cheap, certified modules, UAC component exists | USB is Full Speed only. Modest DSP power. WiFi can cause jitter if the audio path is careless. |
| ESP32-P4 + ESP32-C6 | 400 MHz dual core, more RAM and vector power, USB High Speed | Two chips, more complex board, newer software, higher cost |
| RP2350 (Pico 2 W style) | Cheap, FPU, PIO flexible I2S, wireless via a separate chip | Less RAM, USB Full Speed, weaker wireless stack |
| STM32H7 (Daisy Seed class) | Best DSP per pound, large DSP library | No wireless, no USB audio out of the box, more work to add them |
| Teensy 4.x class (i.MX RT) | 600 MHz, USB High Speed, Audio Library | No wireless |

**Decision:** build v1 on the **ESP32-S3-WROOM-1 module, N16R8 (16 MB flash, 8 MB octal PSRAM)**. Keep the audio engine behind a hardware abstraction layer so a P4 or STM32 port is possible later.

Note: the octal PSRAM on the R8 variants uses GPIO 35–37, so those pins are unavailable. Plan the pin map around that.

### 3.2 Audio converter: external codec, not the ESP32 ADC/DAC **[eng]**
The S3 has no usable audio DAC, and its ADC is far too noisy. Use an I2S codec.

| Codec | Notes |
|---|---|
| **PCM3060** (my first pick) | 24-bit stereo, about 100 dB class, 3.3 V, simple, line-level in and out. The Daisy Seed moved to a codec change at rev 7 (the noise report above), so check which part and why before you copy any circuit **[verify]** |
| **TLV320AIC3254** | Flexible, has PGAs and a built-in miniDSP, good specs. Harder to configure. |
| ES8388 | Cheap, common on ESP dev boards, about 90 dB. Good for **bring-up and Phase 1**, probably not the final part |
| WM8960 / WM8731 | Proven in hobby designs, but WM8731 is dated |
| ADAU1761 | Needs SigmaStudio tooling. Skip for an open platform. |

**Plan:** prototype with an off-the-shelf codec breakout (ES8388 or WM8960) to prove the software, then lay out the real board around PCM3060 or TLV320AIC3254. Decide after you measure noise on both.

### 3.3 Clocking **[eng]**
- The codec must be **I2S master or fed an MCLK from a good source**. Preferably the ESP32 supplies MCLK from the Audio PLL (check jitter), or use a dedicated 24.576 MHz oscillator to the codec and treat the ESP32 as an I2S slave.
- The USB host clock is independent of the codec clock. Use **UAC2 asynchronous mode with the feedback endpoint** (the Espressif component supports this) and an asynchronous sample-rate buffer. Pre-fill about half a buffer to avoid clicks.

### 3.4 USB audio design **[eng + src]**
- Full Speed USB is plenty: stereo 24-bit at 48 kHz is about 2.3 Mbit/s each way, and 96 kHz still fits.
- Present a **composite device**: UAC2 with **4 channels in** (dry L/R + wet L/R, so people can record dry and re-amp) and 2 channels out (re-amp input), plus **USB MIDI**, plus an optional vendor or WebUSB interface for a configuration page.
- Selectable USB modes: *USB audio off* (pure pedal), *wet out*, *dry + wet out*, *re-amp*.
- Since the S3 has one USB port that is shared with its serial/JTAG function, keep the **ROM download mode** reachable (see 7.5).

### 3.5 Wireless without hurting audio **[eng]**
- Pin the audio task to **core 1** at the highest priority, and put WiFi/BT and the web server on core 0.
- Put audio code in IRAM and keep audio working buffers in internal SRAM. Use PSRAM only for delay lines, reverb tails and IRs, and benchmark it.
- Flash writes (OTA, NVS) disable the cache briefly. Keep audio ISRs and DMA callbacks in IRAM, and do not run flash operations while audio is live unless you test it.
- Use a **WiFi access-point mode** with a captive-portal web UI for editing presets, plus station mode for home networks. Treat WiFi as a control channel, never as the audio path.
- Use **BLE MIDI** (NimBLE stack) for control, and optionally a Bluetooth LE Audio or A2DP sink later. Do not promise Bluetooth audio streaming in v1.

---

## 4. Hardware design

### 4.1 Block diagram
```
9V DC ──► reverse/ESD/fuse ──► buck 5V ──► LDO 3.3V (digital) ──► ESP32-S3
                          │              └► LDO 3.3V (analog, ferrite isolated) ──► codec AVDD
                          └► mid-rail 4.5V buffer (op-amp bias)
USB-C ──► ESD ──► D+/D− ──► ESP32-S3 native USB   (VBUS diode-OR into 5V, no back-feed)

Instrument L/R ─► switched jacks ─► input buffer (1 MΩ, JFET op-amp) ─► gain/atten ─► codec ADC
                                                                                  │ I2S
Codec DAC ─► reconstruction LPF ─► output buffer ─► relay bypass mux ─► out jacks ◄┘ ESP32-S3
Input jack ─────────────────────────────────────────► relay (true bypass path)
Expression TRS ─► RC filter ─► ADC (ADS1115 or on-chip ADC1)
4 pots ─► RC filter ─► ADC
Footswitch(es), LEDs, latching relay driver, jack-detect lines ─► GPIO
```

### 4.2 Analog input **[eng]**
- 1 MΩ input with a JFET-input op-amp (the TL072 class is the classic, but choose a lower-noise part such as OPA1642, OPA1678 or similar). A discrete JFET buffer is also valid; forum opinion is split on sound, so **try both on the bench**.
- Add input protection (series resistor, clamp diodes or TVS) and an RF filter.
- Scale for the codec: a hot humbucker can exceed 2 V peak. Provide a **trim or input-level switch** (for example -10 dB / 0 dB / +10 dB) done with a switched resistor pad, or use a codec with a PGA.
- Keep the first stage on a quiet analog rail, and AC-couple into the codec at its bias point.

### 4.3 Analog output **[eng]**
- Codec output goes through a second-order reconstruction low-pass, then a buffer with output level trim, then to the jacks. This addresses the high-frequency noise that Daisy rev 7 builders reported.
- Add a series resistor and DC-blocking cap on the jack. Support both instrument level and line level (switch).

### 4.4 Bypass **[eng]**
- **Latching DPDT relays** (or a pair), one for each channel, driven by the S3 through a driver. A latching type holds its state when powered off, but guarantee that the power-off state is *bypass* using a relay that defaults to bypass on loss of power, or use a non-latching relay with the bypass at the unpowered position.
- Add a click-free mute and a short crossfade in software around relay switching.
- Optional second mode: DSP "buffered bypass" with analog dry path.

### 4.5 Expression input **[eng]**
- Use a 6.35 mm **TRS** jack: 3.3 V reference to one terminal, wiper to the other, and ground on the sleeve. Different brands wire tip and ring differently, so add a **solder jumper or firmware option to swap tip and ring**, and use a switched jack to detect that a pedal is plugged in.
- The on-chip ADC of the ESP32 is noisy and nonlinear. Use an external 16-bit ADC (ADS1115 or similar) over I2C, or oversample and filter heavily. Add an RC filter and a series resistor for protection.
- Calibrate heel and toe in firmware and store it in NVS.

### 4.6 Knobs and switches **[eng]**
- Four 9 mm or 16 mm panel pots (B/linear) as voltage dividers between analog 3.3 V and ground. Read them with the external ADC (same chip as expression, or a 4:1 mux), with RC filtering and software smoothing and hysteresis.
- Alternative: detented encoders with push switches. They are noise-free and can be remapped, but a pedal player expects a physical position. Offer a footprint for both if space allows.
- Use momentary footswitches (SPST) for bypass and a second function (tap, preset). Debounce in software.
- Add an RGB or two-colour LED for state.

### 4.7 Power **[eng]**
- Standard 9 V, centre negative, 2.1 mm. Provide reverse-polarity protection (P-FET), a resettable fuse, and TVS.
- Budget about 300–500 mA peaks from WiFi on the 3.3 V rail. Many pedal supplies are 100–500 mA, so **cap the 9 V draw (design for under 250 mA) and test with WiFi transmit bursts**, using bulk capacitance to smooth them.
- Separate the digital 3.3 V (buck then LDO) from the analog 3.3 V (LDO plus ferrite, or a dedicated low-noise regulator). Switching noise is the most common cause of a noisy digital pedal.
- Op-amp rails: either a single 9 V supply with a buffered 4.5 V mid-rail (simplest) or generate a split rail with a charge pump for more headroom.
- USB VBUS: diode-OR into the 5 V rail so USB can power the unit on the bench, with no back-feed into a 9 V adaptor.

### 4.8 Grounding and USB noise **[eng]**
- A USB connection to a computer plus audio to an amp often causes **ground-loop hum**. Options: (a) a USB isolator (ADuM3160 class) on the data lines, with VBUS not used for power, (b) ground-lift switch on the outputs, (c) transformer or balanced DI as an accessory. Include footprints for (a) and (b) on rev A and decide after testing.
- Use a 4-layer board: top signals, solid ground, power, bottom signals. Keep the analog section on one side, route digital away from the input buffer, and use a single star-ground join under the codec.
- Add ESD protection on jacks and USB (USBLC6-2 class), and a common-mode choke on USB if noise tests need it.

### 4.9 ESP32-S3 pin budget **[eng]**
| Function | Pins |
|---|---|
| I2S (MCLK, BCLK, WS, DOUT, DIN) | 5 |
| Codec control I2C (shared with ADC) | 2 |
| USB D+/D− | 2 (GPIO19/20) |
| Footswitches | 2 |
| LEDs | 2–3 |
| Relay set/reset | 2 |
| Jack-detect (R in, R out, expression) | 3 |
| Optional display (SPI) | 4–5 |
| Optional MIDI UART | 1–2 |
| Boot button (GPIO0) and reset | 2 |

This fits comfortably. Avoid strapping pins and 35–37 on the R8 module.

### 4.10 Enclosure **[eng]**
- A **Hammond 1590BB** (about 119 × 94 mm) fits 4 pots, 2 footswitches, 4 audio jacks, and the rest. A 1590DD is roomier. Start with a 3D-printed prototype shell and drilling templates, and publish the aluminium drill template with the design.
- Side jacks for in/out, with the top row for expression, USB-C and DC.

---

## 5. Firmware and SDK architecture

### 5.1 Stack
- **ESP-IDF 5.x** (C/C++), FreeRTOS, TinyUSB (via `esp_device_uac` plus MIDI), NimBLE, `esp_http_server`, dual-partition OTA with rollback, NVS for settings.
- Keep a clean separation:
  - `hal/` (I2S, codec driver, ADC, GPIO, relay, USB)
  - `engine/` (audio callback, scheduler, parameter smoothing, CPU meter)
  - `fx/` (effects)
  - `ui/` (knobs, footswitch, LED, optional display)
  - `net/` (WiFi, web UI, BLE MIDI, OTA)
  - `sdk/` (the public API that developers use)

### 5.2 Audio engine **[eng]**
- Process in blocks of **32 or 64 samples at 48 kHz** (0.67 ms or 1.33 ms), double-buffered with I2S DMA. Pick the block size after measuring.
- The audio callback must **never allocate memory, take a mutex, or log**. Communicate with other tasks through lock-free queues.
- Smooth every parameter (one-pole or ramp) to avoid zipper noise.
- Include a built-in **cycle counter and CPU meter** (`esp_cpu_get_cycle_count`) and a watchdog that drops to bypass if the callback overruns.
- Use float for clarity where the FPU suffices, and `esp-dsp` / PIE routines for filters, FFT and FIR (**check the S3's float support and benchmark it** **[verify]**).

### 5.3 Effect API (the open SDK) **[eng]**
A small C++ interface that is easy to port and simulate:
```cpp
struct ParamDesc { const char* name; float min, max, def; /* curve, unit */ };

class Effect {
public:
  virtual void init(float sampleRate, int maxBlock) = 0;
  virtual int  paramCount() const = 0;
  virtual const ParamDesc& param(int i) const = 0;
  virtual void setParam(int i, float v) = 0;        // already smoothed by host if requested
  virtual void process(const float* const* in, float* const* out, int nframes) = 0; // stereo
  virtual ~Effect() {}
};
```
- Knob and expression mapping is data (JSON) so users can assign any knob, expression input or MIDI CC to any parameter without code.
- Presets as JSON in flash, editable from the web UI and over BLE.
- Memory: each effect declares its needs (internal RAM, PSRAM) so the host can check before loading.

### 5.4 Reusing existing DSP **[src + eng]**
- **DaisySP** (MIT licensed, portable C++) provides filters, oscillators, delays, reverb and more with little hardware dependence. It is a quick source of effects.
- **Faust** can generate C++ and has an ESP32 target. It is a good route for people who write effects in a DSP language.
- **GuitarML / RTNeural** for small neural models. A full neural amp is likely too heavy for the S3; treat it as a **P4 or later goal [verify with a benchmark]**.
- Cabinet impulse responses: short (256–1024 tap) partitioned convolution with PIE-accelerated FFT should be feasible on the S3. Benchmark early.

### 5.5 Distribution and the "FM-1 style" developer experience
1. **Desktop/WASM simulator**: build the same effect code natively and for the browser, with a virtual knob panel and audio in/out from the browser. M-VAVE's workbench is the model **[src]**.
2. **Browser flasher** (WebUSB or Web Serial with `esp-web-tools`) so users can flash firmware from a web page without installing anything.
3. **Firmware per effect** in v1: effects are compiled into the image. Switching effects means flashing another image, or having several effects in one image and selecting by preset.
4. **Loadable effects (research task for v2)**: the ESP-IDF ELF loader component or a small plugin format could let users add effects without reflashing. Real-time DSP in an interpreter (WASM) is likely too slow, so prefer native code. **[verify feasibility]**
5. Publish a template repository with CI (GitHub Actions) that builds firmware and runs host-native unit tests for the DSP.

### 5.6 Recovery and safety **[eng]**
- Partition table: factory app + two OTA slots + NVS + user data (presets, IRs). OTA must verify signatures or at least hashes, and roll back if the new image does not mark itself healthy.
- **Boot-button recovery**: holding GPIO0 low at reset starts the ESP32-S3's **ROM USB download mode**, which works with a bare chip over the native USB pins. This makes the pedal effectively unbrickable.
- Hold a footswitch at power-up for safe mode (bypass only, WiFi AP with recovery page).
- Consider secure boot and flash encryption as optional hardening, but leave them off by default for an open platform, since they can make users' flashing harder. Document the choice.

---

## 6. Licensing and legal **[eng]**
- **Hardware:** CERN-OHL-S (strong) or CERN-OHL-P (permissive). **Firmware core:** pick **MIT or Apache-2.0** if you want commercial builders to adopt it, or **GPLv3** if you want to protect openness. ESP-IDF is Apache-2.0, so both are compatible. Documentation: CC-BY-SA.
- **USB IDs:** do not reuse the Espressif or M-VAVE IDs. Use a **pid.codes** VID/PID (free for open source) for the pre-release, and buy your own USB-IF vendor ID if you will sell commercially.
- **Radio and EMC:** use a **pre-certified ESP32-S3-WROOM module**, which covers the radio part but **not** the finished product. If you sell it, you still need EMC and safety conformity for your region (FCC Part 15, CE under RED/EMC, RoHS, WEEE). Do pre-compliance testing before a production run.
- If you reuse any code from FM-1 Open or other GPL projects, keep their licences and notices. A clean-room approach is safer.

---

## 7. Development roadmap

### Phase 0: Decisions (1 week)
- Freeze requirements (section 2), processor (S3), codec shortlist, and block size target.
- Create the repo structure: `hardware/`, `firmware/`, `sdk/`, `sim/`, `docs/`, `web/`.
- **Done when:** a one-page spec and a repo exist.

### Phase 1: Audio bring-up on dev boards (3–5 weeks)
- Hardware: an ESP32-S3 dev board (with PSRAM) plus a codec breakout (ES8388 or WM8960 board), and a line-level test rig.
- Tasks: I2S full-duplex at 48 kHz, codec init over I2C, loopback passthrough, then a few effects (gain, delay, reverb, simple overdrive). Add the cycle counter and measure headroom.
- Measure **round-trip latency** with an impulse loopback and a scope or sound card (record the click out and back).
- Turn on WiFi and BLE under load and confirm there are **no dropouts**.
- Add USB audio (`esp_device_uac`), test on Windows, macOS, Linux and iOS, and test feedback and clock drift for 30+ minutes.
- **Done when:** passthrough at 2–3 ms latency, 30 minutes of clean audio with WiFi and USB active, and CPU budget numbers recorded.

### Phase 2: Analog front-end prototype (3–6 weeks, overlaps Phase 1)
- Build the input buffer, output stage, level scaling and reconstruction filter on perfboard or a small test PCB. Test both an op-amp and a discrete JFET input.
- Measure noise floor, THD+N, frequency response, headroom with real pickups, and hum from USB.
- Use a good audio interface with measurement software (REW or similar) as your analyser. A budget analyser is enough for comparing designs.
- Test the expression wiring with real pedals from two or three brands.
- **Done when:** analog path meets the targets in section 2 (or you know why not), and the codec choice is final.

### Phase 3: PCB rev A (4–6 weeks)
- KiCad schematic and 4-layer layout from the validated prototypes (sections 4.1–4.9). Order a few boards with assembly (for example JLCPCB), keeping through-hole jacks and pots hand-soldered for the first run.
- Include test points for each rail, I2S lines and the analog path. Add jumpers for experiments (ground lift, USB isolator, tip/ring swap).
- Design review checklist: strapping pins, USB layout (90 Ω differential), the antenna keep-out zone for the module, decoupling, return paths, and a power-up sequence.
- **Done when:** boards arrive, power up cleanly and pass the Phase 1 tests on the real hardware.

### Phase 4: Firmware platform (6–10 weeks)
- Implement the HAL, engine, effect API, knob and expression mapping, presets, relay bypass, and the footswitch UI.
- Add the web UI over WiFi, BLE MIDI, OTA with rollback, and USB modes.
- Add the recovery paths in 5.6 and test them by deliberately breaking images.
- **Done when:** the pedal runs 3–5 reference effects, can be configured from a phone, and survives a bad OTA.

### Phase 5: SDK, simulator and docs (4–6 weeks)
- Release the template repo, the host/WASM simulator, the browser flasher, the API docs, and a tutorial: "write your first effect in 30 minutes".
- Port two or three open effects (DaisySP-based) as examples and invite outside contributors.
- **Done when:** someone who has not seen the project builds and flashes a custom effect from the docs alone.

### Phase 6: Rev B, compliance and release (6–12 weeks)
- Fix rev A issues, run EMC pre-compliance scans, test heat and power with WiFi streaming, then do a small batch (10–50 units) for beta builders.
- Decide between a **kit** (like Hothouse) and a **finished product**, and settle the licences and USB IDs.

Rough timeline: **6–9 months part-time** to a beta batch (my estimate; it depends heavily on how much analog tuning rev A needs).

---

## 8. Test plan **[eng]**
| Test | Method | Pass target |
|---|---|---|
| Round-trip latency | Impulse loopback | under 3 ms |
| Noise floor / dynamic range | Shorted input, A-weighted | 90–100 dB class |
| THD+N | 1 kHz sine at nominal level | under 0.01–0.05% |
| Frequency response | Sweep | within ±0.5 dB 20 Hz–20 kHz |
| Dropouts | 1 hour with WiFi scan, BLE connected, USB streaming | zero |
| CPU headroom | Worst-case effect | callback uses less than 70% of block time |
| USB clock drift | Long record on each OS | no clicks or buffer slip over 1 hour |
| Power | Peak and idle at 9 V, brown-out test | no audio glitch or reset on WiFi bursts |
| Hum | USB connected to PC, amp connected | below audible level, or documented fix |
| Unpowered | Remove power | signal passes in bypass |
| Recovery | Corrupt app, bad OTA, hold-boot | always recoverable |
| Real-world | Guitar, bass, synth, expression pedals from several brands | no surprises |

---

## 9. Rough bill of materials (estimate only, check current prices) **[eng]**
| Item | Approx. cost |
|---|---|
| ESP32-S3-WROOM-1 N16R8 | $5–8 |
| Codec (PCM3060 / TLV320AIC3254) | $3–7 |
| Op-amps, passives, regulators | $5–8 |
| Latching relays (2) + drivers | $3–6 |
| Jacks, pots, footswitches, DC jack, USB-C | $10–15 |
| PCB + assembly share | $8–20 (low volume) |
| Enclosure + knobs | $10–15 |
| **Total** | **roughly $45–80 at prototype volume** |

---

## 10. Risks and mitigations
| Risk | Why it matters | Mitigation |
|---|---|---|
| WiFi or BT disturbs audio timing | Glitches, clicks | Core pinning, IRAM, internal-RAM buffers, stress tests in Phase 1 |
| Cheap-codec noise | A pedal that hisses is a failed pedal | Measure two codecs in Phase 2 before the PCB |
| USB clock drift | Clicks or buffer slip | Async UAC2 feedback, pre-fill, long soak test |
| USB ground-loop hum | Real complaint on every USB pedal | Isolator footprint, ground-lift switch |
| Not enough CPU for ambitious effects | Limits neural amps | Keep HAL portable, plan a P4 variant, publish measured limits |
| Power supply limits (pedal supplies) | WiFi peaks reset the board | Bulk caps, current cap, test on common supplies |
| Open-SDK maintenance load | Projects stall without docs | Keep the API small, automate CI, write the tutorial early |
| Regulatory cost | Selling radios needs compliance | Certified module, pre-compliance, or sell as a kit |
| New silicon (P4, S31) changes the plan | Vendor roadmap uncertainty | Check Espressif's current line-up at Phase 0 |

---

## 11. Immediate next steps (this week)
1. Order: ESP32-S3 dev board with 8 MB PSRAM, two codec breakouts (an ES8388 or WM8960 board and a TLV320AIC3254 or PCM3060 board if you can find one), a few TL072/OPA1642 op-amps and a small perfboard.
2. Read the Hypersonic repo and the Hothouse open-source files to see their I/O stage and pinouts.
3. Run Espressif's `usb_uac` example on the S3 to prove USB audio, and a basic I2S passthrough, both in the same week.
4. Open your FM-1 and check whether it enumerates as a USB audio device and which chip it uses (photograph the board). That settles the [verify] items in 1.1.
5. Decide how open the licences should be (section 6) before the first public commit.

---

## Sources
- M-VAVE FM-1 Open: [synthanatomy.com](https://synthanatomy.com/2026/10/m-vave-fm-1-open-the-green-light-for-custom-firmware-and-community-hacks.html), [synthtopia.com](https://synthtopia.com/content/2026/10/20/m-vave-officially-opens-fm-1-firmware-to-developers-with-new-workbench-sdk), repo `github.com/m-vave/fm1_open`, [Adafruit FM-1 flasher](https://learn.adafruit.com/fm-1-firmware-flasher)
- ESP32 audio projects: [Hypersonic](https://github.com/adaand00/Hypersonic), [Elektor Audio DSP FX](https://www.elektormagazine.com/index.php/labs/audio-dsp-fx-processor), [Notre Dame report](https://seniordesign.ee.nd.edu/2023/DesignTeams/guitar/Guitar%20Effects%20Final%20Report%20-%20Google%20Docs.pdf), [guitarboard (STM32/WM8731)](https://www.github.com/JonasNorling/guitarboard)
- Daisy pedals: [Hothouse kit](https://forum.electro-smith.com/t/hothouse-dsp-pedal-kit/5631), [HothouseExamples](https://github.imc.re/clevelandmusicco/HothouseExamples/wiki), [open-source-pedals](https://mygithub.libinneed.workers.dev/clevelandmusicco/open-source-pedals), [GuitarML Seed](https://github.com/GuitarML/Seed), [FunBox](https://github.com/GuitarML/FunBox), [PedalDev](https://github.com/Chrismettal/PedalDev), [Daisy pedal hardware summary](https://forum.electro-smith.com/t/summary-of-daisy-seed-guitar-pedal-hardware-options/7336)
- USB audio: [Espressif USB Device UAC](https://docs.espressif.com/projects/esp-iot-solution/en/latest/usb/usb_device/usb_device_uac.html), [TinyUSB guide](https://docs.espressif.com/projects/esp-iot-solution/en/latest/usb/usb_overview/tinyusb_guide.html), [arduino-esp32 issue 12053](https://github.com/espressif/arduino-esp32/issues/12053)
- ESP32 DSP: [ESP-Audio-Effects](https://www.espressif.com/en/solutions/audio-solutions/esp-audio-effects), [ESP-IDF I2S](https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-reference/peripherals/i2s.html), [ESP-DSP benchmarks](https://docs.espressif.com/projects/esp-dsp/en/latest/esp-dsp-benchmarks.html), [PIE intro](https://developer.espressif.com/blog/2024/12/pie-introduction/), [S31 vs S3 vs P4](https://www.elecrow.com/blog/esp32-s31-vs-s3-vs-p4-complete-2026-selection-guide.html)
- Input buffers: [element14 JFET buffer](https://community.element14.com/challenges-projects/element14-presents/dc-to-daylight/w/documents/27759/how-to-use-a-jfet-as-a-buffer-in-a-guitar-distortion-pedal----dc-to-daylight-16), [Linear Systems JFET buffer](https://www.linearsystems.com/post/build-a-classic-jfet-buffer-pedal)
