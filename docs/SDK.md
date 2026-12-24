# OpenStomp firmware SDK

A firmware is one Rust type that implements `openstomp_sdk::Effect`. The same source runs in the
CLI emulator, in the CLAP/VST3 plugin and (once the board exists) on the pedal.

## Quick start

```powershell
cargo install --path crates/openstomp-cli      # or use target/release/openstomp
openstomp new my-fuzz                           # creates ./my-fuzz from the template
cd my-fuzz
cargo build --release
openstomp check --firmware target/release/my_fuzz.dll
openstomp run   --firmware target/release/my_fuzz.dll --stimulus chord -o out.wav --json
```
Then load `target/release/my_fuzz.dll` in the plugin (type the path, tick "watch file") and every
`cargo build` hot-reloads. On Linux the library is `.so`, on macOS `.dylib`.

## Licensing your firmware
The SDK is `MIT OR Apache-2.0`, so firmware you build with it can be open or closed, free or
sold, under any licence. Keep the SDK's copyright notices if you redistribute SDK source. The
CLAP plugin and standalone emulator are permissive too; only the VST3 build of the emulator is
GPL-3.0, and it just loads your compiled library through the C ABI.

## The API

```rust
pub trait Effect: Sized + 'static {
    const INFO: EffectInfo;                                   // name, knob labels, description
    fn new(sample_rate: f32) -> Self;                         // may allocate
    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]);   // in place
}
```

`ctx.controls` (`Controls`) is sampled once per block:

| field | meaning |
|---|---|
| `knobs[0..4]` | 0.0..=1.0 |
| `expression()` | `Some(0..1)` if a pedal is plugged in (heel 0, toe 1), else `None` |
| `fsw2.down / pressed / released` | footswitch 2; `pressed`/`released` are one-block pulses |
| `engaged` | effect is on (footswitch 1). The host does the audible bypass; you only see the state |
| `in_r_connected` | false = only the left input has a cable (the host copies L into R) |
| `out_r_connected` | false = mono output; fold down if you want |

Footswitch 1 and the bypass relay are owned by the system on purpose: a buggy firmware can never
leave the player without a bypass.

### DSP helpers (`openstomp_sdk::dsp`, no heap, no_std)
`Smoother`, `OnePole`, `Biquad` (low/high/band-pass, peaking), `DelayLine<N>`, `Lfo`, `DcBlocker`,
`EnvelopeFollower`, `map_lin`, `map_exp`, `db_to_lin`, `lin_to_db`, `soft_clip`, `flush_denormal`.

* `Oversampler2x` runs a distortion at twice the sample rate, and `SmoothClip` is `soft_clip` with
  less aliasing. Use both for high drive (see `overdrive`).
* `HalfRate` runs a part of an effect at half the sample rate, so a delay line holds twice the time
  in the same memory (see `echo` at 88.2 kHz and above).
* `DcBlocker::with_cutoff` keeps its corner frequency at any sample rate; `new()` is about 38 Hz at 48 kHz.

### Reference firmwares (`crates/openstomp-effects`)
| id | shows |
|---|---|
| `passthrough` | the minimum |
| `overdrive` | mapping, smoothing, per-channel filters, expression as a boost, 2x oversampling |
| `tremolo` | LFO, stereo spread, expression on rate |
| `echo` | big fixed delay buffers, feedback, footswitch 2 as tap tempo, delay at a lower rate |
| `wah` | expression pedal with a knob fallback, filter updates every 16 samples |

## Rules for `process()`
1. No allocation (hidden ones too: `Vec::push`, `Box::new`, `String`, `format!`, `println!`).
2. No locks, no I/O, no sleeping, no panics.
3. Block length is any value 1..=256. Do not assume 32. Do not assume 48 kHz.
4. State lives in the struct; big buffers are fixed arrays. Mind struct size: it is reported as
   `state_bytes` and checked against a budget.
5. Smooth every audible control. Keep output finite. Flush denormals in feedback paths.
6. The DAC clips at +-1.0. Leave headroom or limit.

`openstomp check` tests rules 1, 3 and 5 automatically, plus: metadata, silence in/out, extreme
and random controls (220+ changes), default level, DC offset, memory, CPU estimate, block-size
independence, other sample rates, mono input and bypass clicks.

## What the emulator models (and what it does not)
Modelled: right-input normalling, 24-bit ADC/DAC with hard clip at full scale, fixed-size firmware
blocks (default 32), latency of one block plus a codec delay, footswitch-1 relay bypass with a 5 ms
crossfade to the analog dry path, footswitch-2 edge events, expression pedal plugged/unplugged.

**Placeholders, not measurements** (no hardware exists yet): the 32-sample block, 24-sample codec
delay, 24-bit converters and especially the CPU number. CPU % on the device is `host time x
--device-slowdown` (default 15) and will be replaced by a real benchmark. Memory budgets (256 KiB
"comfortable", 6 MiB maximum) are planning figures.

Not modelled: analog input stage noise/headroom, codec noise floor, USB audio, WiFi/Bluetooth,
flash/NVS storage. These arrive as the hardware is characterised.

## CLI reference
```
openstomp list [--json]
openstomp describe (--effect ID | --firmware PATH) [--json]
openstomp run   (--effect ID | --firmware PATH)
             [-i in.wav | --stimulus pluck|chord|sine|noise|impulse|silence --seconds 6]
             [--knob N=V]... [--expr 0..1] [--press FSW@SECONDS]... [--bypassed]
             [--scenario file.json] [-o out.wav] [--block 32] [--sample-rate 48000]
             [--input-gain-db 0] [--device-slowdown 15] [--json]
openstomp check (--effect ID | --firmware PATH) [--json]      # exit code 1 on any failure
openstomp new NAME [--dir PATH] [--sdk-path PATH]
```
Knob numbers are 1..4 as on the panel; footswitch numbers are 1 (bypass) and 2 (firmware).

### Scenario file
Timed player actions, applied at block boundaries:
```json
{ "events": [
  { "t": 0.0, "action": "knob", "index": 0, "value": 0.2 },
  { "t": 2.0, "action": "knob", "index": 0, "value": 0.9 },
  { "t": 1.0, "action": "press", "fsw": 2 },
  { "t": 1.1, "action": "release", "fsw": 2 },
  { "t": 3.0, "action": "expression", "value": 0.5 },
  { "t": 4.0, "action": "expression", "value": null },
  { "t": 5.0, "action": "engage", "on": false },
  { "t": 5.5, "action": "right_input", "connected": false }
] }
```
(`index` here is 0-based: 0..3. `fsw` is 1-based.)

## Reading the metrics (`openstomp run --json`)
| field | use |
|---|---|
| `output.peak_dbfs`, `clip_count` | headroom; `clip_count > 0` means the DAC would clip |
| `output.rms_dbfs` vs `input.rms_dbfs` | overall gain |
| `output.band_rms_dbfs` `[low <250 Hz, mid, high >2 kHz]` | compare against input to see darker/brighter |
| `output.tail_rms_dbfs` | reverb/delay tail: last 10% of the file; use a long `--seconds` with silence at the end |
| `output.dc_offset` | should be near 0 |
| `nan_count`, `inf_count` | must be 0 |
| `latency_ms` | modelled round trip (block + codec delay) |
| `cpu.device_estimate` | fraction of one core on the device if the slow-down guess is right; keep under 0.5 |
| `realtime_allocs` | must be 0 |

These numbers say what a signal did; they cannot say whether it sounds good. Listen to the WAV or
the plugin for that.

## Using an AI agent
Give the agent `docs/FIRMWARE_AGENTS.md` (also written into every `openstomp new` crate as
`AGENTS.md`) and the repository's `docs/SDK.md`. The loop it should follow: edit `src/lib.rs`,
`cargo build --release`, `openstomp check --json`, `openstomp run --json` with the knob/expression/
footswitch settings that exercise the idea, then report measurements honestly. A ready prompt:

> Write an OpenStomp firmware: <describe the effect and what each knob, the expression pedal
> and footswitch 2 should do>. Follow AGENTS.md. Build it, run `openstomp check --json` until there
> are no failures, then run it on the `chord` and `pluck` stimuli at knob settings 0, 0.5 and 1 and
> summarise the measurements.

## ABI for loadable firmware
`export_effect!(MyType)` exports C symbols (`openstomp_abi_version`, `openstomp_describe`,
`openstomp_create`, `openstomp_process`, `openstomp_destroy`, `openstomp_state_bytes`, `openstomp_rt_allocs`,
`openstomp_poisoned`; see `crates/openstomp-sdk/src/abi.rs`). Firmware written in C or C++ can export
the same symbols. `Context` and `Controls` are `#[repr(C)]`. The ABI version is checked on load.
A panic inside `process` mutes that firmware (passthrough) instead of crashing the host.

## Running on the device (not built yet)
The SDK crate is `no_std` without the `std` feature, with fixed-size state and a `libm`
dependency, so the same `Effect` type can be linked into the pedal runtime. That runtime (I2S
engine, knob/expression ADC, relay, USB audio, WiFi/BLE, OTA) is the ESP32-S3 firmware in the plan.
Until it exists, the emulator is the definition of the contract.
