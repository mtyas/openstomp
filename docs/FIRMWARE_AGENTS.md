# Instructions for AI agents writing OpenStomp firmware

You are writing one Rust crate that implements `openstomp_sdk::Effect`. It is built as a `cdylib`
and run by the emulator. Work in this loop and do not skip the check step.

1. Read `src/lib.rs` (a complete working example) and the SDK docs: `docs/SDK.md` in the OpenStomp repository.
2. Edit `src/lib.rs`. Keep `INFO` accurate: knob labels, expression and footswitch-2 behaviour.
3. `cargo build --release`
4. `openstomp check --firmware target/release/<crate_name>.<dll|so|dylib> --json`
   Fix every `fail`. Read every `warn` and fix it unless you can explain why it is fine.
5. `openstomp run --firmware <lib> --stimulus chord --knob 1=0.2 --knob 1=0.9 --json -o out.wav`
   Check the metrics against what the effect should do (see "Reading the metrics" in docs/SDK.md).
   Try each knob at 0.0, 0.5 and 1.0, with and without `--expr 0.5`, and with `--press 2@1.0`.
6. Report what you changed and what the checks said. Do not claim the effect sounds good; you
   cannot hear it. Report measurements.

## Hard rules for `process()`
* No allocation or hidden allocation: no `Vec::push`, `Box::new`, `String`, `format!`, `println!`, `clone()` of heap types.
* No locks, no I/O, no `std::time`, no `thread::sleep`, no panics (avoid `unwrap`, indexing without bounds, division by zero).
* Block length is 1..=256 frames. Do not assume 32. Do not assume 48 kHz: use `ctx.sample_rate`.
* All state lives in the struct with fixed size. Big buffers are `DelayLine<N>` or `[f32; N]`.
* Smooth every control that changes sound (`dsp::Smoother`) or you will get zipper noise.
* Output must stay finite. Guard divisions, clamp feedback below 1.0, flush denormals in feedback loops (`dsp::flush_denormal`).
* Footswitch 1 and the bypass relay belong to the system. Use footswitch 2 (`ctx.controls.fsw2`) for your own function.
* If the output can exceed 0 dBFS, limit it (`dsp::soft_clip`) or lower the level; the DAC clips.

## Device budget (estimates, not measurements yet)
* Plan for under 50% of one CPU core on the device. `check` prints an estimate; it is a rough
  guess from desktop timing.
* State above 256 KiB lives in external RAM; above 6 MiB does not fit.
