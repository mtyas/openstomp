# OpenStomp

An open guitar pedal: ESP32-S3, stereo in/out, expression input, 4 knobs, 2 footswitches, WiFi, Bluetooth and USB audio, with an open firmware SDK and a software emulator. Inspired by the M-VAVE FM-1 (not affiliated). **Planning stage: the software emulator works; the hardware is a design on paper, nothing has been built.**

Site: https://mtyas.github.io/openstomp/ · Hardware docs: [hardware/](hardware/README.md)

## Software: emulator, SDK and plugin

Software side of the open OpenStomp guitar pedal (stereo in/out, expression input, 4 knobs, two
footswitches). Write firmware once, test it on your computer, run it on the pedal later.

* `crates/openstomp-sdk` — the firmware API (`no_std`)
* `crates/openstomp-effects` — five reference firmwares
* `crates/openstomp-host` — loads firmware, with hot reload
* `crates/openstomp-sim` — the virtual pedal and the automated `check`
* `crates/openstomp-cli` — the `openstomp` command
* `crates/openstomp-plugin-core` — the emulator plugin itself (GUI, hot reload, audio glue), format-independent
* `crates/openstomp-clap` — CLAP plugin + standalone app (permissive)
* `crates/openstomp-vst3` — VST3 plugin, **GPL-3.0**, its own Cargo workspace
* `firmware/template` — copied by `openstomp new`
* `docs/` — SDK.md (start here), ARCHITECTURE.md, FIRMWARE_AGENTS.md (for AI agents)

## Build and try

```powershell
cargo build --release
cargo test --release
./target/release/openstomp list
./target/release/openstomp check --effect echo
./target/release/openstomp run --effect echo --stimulus pluck --knob 4=0.5 -o echo.wav --json
```

Plugin (downloads the nih-plug GUI stack on first build):

```powershell
cargo xtask bundle openstomp-clap --release        # CLAP in target/bundled (permissive)
cargo run --release -p openstomp-clap --bin openstomp-standalone

# VST3 is a separate GPL-3.0 workspace; build it from its own folder:
cd crates/openstomp-vst3
cargo xtask bundle openstomp-vst3 --release        # VST3 in the same bundled folder
```

The window is the pedal, and scales when you drag its corner. Drag, scroll or type any value (Shift for
fine steps, double-click for the default, right-click for a menu). Controls the firmware doesn't use, or
the expression pedal has taken over, are drawn faintly. The picture shows the last four seconds in and out.

Windows note: if the linker fails with LNK1104 on a long path, set `target-dir` in
`.cargo/config.toml` to a short folder.

## Status
Working and tested: SDK, reference firmwares, host (built-in and DLL firmware), virtual pedal,
`check`, `run`, `new`, with integration tests. Plugin: has its own audio tests, and CI runs the built
CLAP in clap-validator and the VST3 in pluginval on Windows, macOS and Linux; not yet tried in a DAW. No hardware exists yet, so latency, CPU and memory figures are labelled estimates.

## Licence
* SDK, effects, host, simulator, CLI, firmware template, the plugin core, the **CLAP plugin** and the
  standalone app: `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`). Firmware you write can
  use any licence.
* `crates/openstomp-vst3` (VST3 plugin): `GPL-3.0-or-later` (`crates/openstomp-vst3/LICENSE-GPL`), because
  nih-plug's VST3 wrapper links `vst3-sys` (GPL-3.0). It is a separate Cargo workspace so that
  feature unification can never pull that code into the other crates. Checked on the built
  files: the CLAP binary contains no VST3 entry point; the VST3 binary contains no CLAP one.
* `hardware/` (docs, data and future design files): `CERN-OHL-P-2.0` (`hardware/LICENSE-CERN-OHL-P-2.0`), a permissive open-hardware licence.

Copyright (c) 2026 mtyas and contributors.
