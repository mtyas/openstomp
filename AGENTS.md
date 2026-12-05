# Agent guide for this repository

Two kinds of task:

**Writing a firmware** (an effect for the pedal): read `docs/FIRMWARE_AGENTS.md` and `docs/SDK.md`,
create it with `openstomp new <name>`, and follow the build, `openstomp check --json`, `openstomp run --json`
loop. Report measurements, not opinions about the sound.

**Changing the platform** (SDK, simulator, host, plugin):
* `cargo build --release && cargo test --release` must pass; the plugin crates are built
  separately with `cargo build --release -p openstomp-clap`. The GPL VST3 export lives in its own
  workspace (`crates/openstomp-vst3`) and must never become a dependency of any other crate: that is
  what keeps everything else permissive. Do not add `vst3` to nih-plug's features outside it.
* Anything the firmware can call is API: `openstomp-sdk` changes need a docs/SDK.md update and, if the
  C ABI changes, a bump of `ABI_VERSION`.
* The simulator's hardware numbers (block size, codec delay, converter bits, device slow-down,
  memory budgets) are labelled placeholders. Do not present them as measurements; update them only
  from real measurements of a board.
* Keep `process()` paths allocation-free; `openstomp check` has a test for that.
