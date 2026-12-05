# Architecture

```
firmware (your crate)                 openstomp-sdk            no_std: Effect, Controls, dsp, C ABI macro
  or built-in effects ───────────────► openstomp-effects        reference firmwares (no_std)
                 │
                 ▼
          openstomp-host                 loads built-ins or a firmware .dll/.so (copy-to-temp, hot reload)
                 │
                 ▼
          openstomp-sim                  virtual pedal: jacks, codec, block size, latency, bypass relay,
                 │                    footswitches, CPU/RAM estimates, scenarios, metrics, `check`
        ┌────────┴─────────┐
        ▼                  ▼
   openstomp-cli        plugin crates    egui front panel, hot reload (see right)
   (`openstomp`)                          openstomp-plugin-core  Core: GUI, hot reload, audio glue (no GPL)
                                       ├─ openstomp-clap   CLAP + standalone        MIT OR Apache-2.0
                                       └─ openstomp-vst3   VST3 (own workspace)     GPL-3.0-or-later
```

* **One contract.** `Effect::process(ctx, left, right)` in place. Everything else (bypass, codec,
  latency, jacks) belongs to the runtime so firmware stays small and cannot break the pedal.
* **Same code everywhere.** The SDK is `no_std` + `libm`; the `std` feature adds only the
  host-side pieces (C ABI export, JSON description, allocation checker).
* **Loadable firmware.** `cdylib` + `export_effect!`; the host copies the library to a temp file
  before loading, so the build output can be overwritten while loaded (Windows).
* **Real-time hygiene in the host.** The plugin's audio thread never locks (it uses `try_lock`
  hand-over slots), never loads a library and never frees a firmware.

## Open decisions
* **Licence (decided).** Everything is `MIT OR Apache-2.0` except the VST3 export, which is
  `GPL-3.0-or-later` because nih-plug's VST3 wrapper links `vst3-sys` (GPL-3.0). Firmware written
  against the SDK can be closed or open, under any licence its author chooses.
  *How the split works:* `openstomp-plugin-core` depends on nih-plug with `default-features = false`
  (no `vst3`), and `impl_plugin!` generates a small plugin type in each format crate (Rust's
  orphan rule needs a local type, and `Vst3Plugin` exists only with the `vst3` feature).
  `openstomp-vst3` is its own Cargo workspace inside `crates/openstomp-vst3`, because Cargo unifies
  features across one workspace build: in a shared workspace, `cargo build --workspace` would
  switch `vst3` on for the CLAP plugin too. Its own xtask sets the working directory itself since
  nih-plug's stock xtask picks the outermost `Cargo.toml`.
  Loading a separately built firmware library through the C ABI is not expected to make that
  firmware GPL, but this is not legal advice. The hardware licence (CERN-OHL) is a separate decision.
* **Device runtime language.** Rust (`esp-hal` / `esp-idf-svc`) keeps the SDK literally shared;
  C++ with a C ABI shim is the fallback if Xtensa Rust tooling is a problem.
* **Loadable firmware on the device.** On the pedal, firmware will most likely be linked into the
  image and flashed; true dynamic loading is a research item.
* **Per-effect parameters.** Today a firmware has 4 knobs + expression + footswitch 2. A richer
  parameter system (menus, presets, MIDI CC maps) is not designed yet.

## Known limits of this first version
* The plugin GUI and hot reload were compiled and started but not exercised in a real DAW.
* Plugin builds fetch `nih-plug` from git (default branch); pin a revision for reproducibility.
* VST3 is built as an effect; MIDI input is not wired up.
* The `.cargo/config.toml` target directory points at a temporary path; change it.
