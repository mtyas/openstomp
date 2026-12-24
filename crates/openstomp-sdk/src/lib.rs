//! # OpenStomp firmware SDK
//!
//! A firmware ("effect") for the OpenStomp pedal is one type that implements [`Effect`].
//! The same code runs on the emulator, in the CLAP/VST3 plugin and (later) on the device.
//!
//! ```ignore
//! use openstomp_sdk::prelude::*;
//!
//! pub struct Gain;
//!
//! impl Effect for Gain {
//!     const INFO: EffectInfo = EffectInfo {
//!         id: "gain", name: "Gain", author: "you", version: "0.1.0",
//!         description: "Knob 1 sets the level.",
//!         knobs: ["Level", "", "", ""], expression: "", fsw2: "",
//!     };
//!     fn new(_sample_rate: f32) -> Self { Gain }
//!     fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
//!         let g = dsp::db_to_lin(dsp::map_lin(ctx.controls.knobs[0], -24.0, 12.0));
//!         for (l, r) in left.iter_mut().zip(right.iter_mut()) { *l *= g; *r *= g; }
//!     }
//! }
//! openstomp_sdk::export_effect!(Gain);   // only needed for loadable firmware (feature "std")
//! ```
//!
//! ## Real-time rules (the emulator's `check` command tests most of these)
//! * `process` must not allocate, lock, block, print or do I/O.
//! * `process` receives 1..=[`MAX_BLOCK`] frames. The device uses 32 or 64 at 48 kHz.
//! * Do not assume 48 kHz: use `ctx.sample_rate`. (The device is fixed at 48 kHz; the emulator
//!   may run elsewhere.)
//! * All state lives in the struct. Large buffers (delay lines) are fixed-size arrays.
//! * Never panic. A panic mutes the effect (the host falls back to passthrough).
#![no_std]

#[cfg(feature = "std")]
extern crate std;

pub mod dsp;

#[cfg(feature = "std")]
pub mod abi;
#[cfg(feature = "std")]
pub mod rt;

/// Version of the C ABI between a loadable firmware and the host. Bumped on breaking changes.
pub const ABI_VERSION: u32 = 1;
/// Number of front-panel knobs.
pub const NUM_KNOBS: usize = 4;
/// Largest block ever passed to `process`.
pub const MAX_BLOCK: usize = 256;
/// Sample rate of the real hardware.
pub const HW_SAMPLE_RATE: f32 = 48_000.0;

/// State of one footswitch, already debounced.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switch {
    /// Held down right now.
    pub down: bool,
    /// Went down since the previous block (one-block pulse).
    pub pressed: bool,
    /// Went up since the previous block (one-block pulse).
    pub released: bool,
}

/// Everything the player can touch, sampled once per block.
///
/// Footswitch 1 is owned by the runtime: it toggles bypass (relay + crossfade), so a faulty
/// firmware can never trap the player in a dead pedal. Firmware sees the result in `engaged`.
/// Footswitch 2 is free for the firmware to use.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// The four knobs, 0.0..=1.0 (fully counter-clockwise .. fully clockwise).
    pub knobs: [f32; NUM_KNOBS],
    /// Expression pedal, 0.0 (heel) ..= 1.0 (toe). Only meaningful if `expression_connected`.
    pub expression: f32,
    /// Something is plugged into the expression jack.
    pub expression_connected: bool,
    /// Footswitch 2.
    pub fsw2: Switch,
    /// The effect is switched on (not bypassed). The effect still runs when bypassed so that
    /// delay tails and state stay warm; the host handles the audible switch.
    pub engaged: bool,
    /// Right input jack has a cable. When false the host copies left into right.
    pub in_r_connected: bool,
    /// Right output jack has a cable (mono-out players: fold down if you like).
    pub out_r_connected: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            knobs: [0.5; NUM_KNOBS],
            expression: 0.0,
            expression_connected: false,
            fsw2: Switch::default(),
            engaged: true,
            in_r_connected: true,
            out_r_connected: true,
        }
    }
}

impl Controls {
    /// Expression pedal position if one is plugged in.
    pub fn expression(&self) -> Option<f32> {
        if self.expression_connected {
            Some(self.expression)
        } else {
            None
        }
    }
}

/// Passed to every `process` call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub sample_rate: f32,
    pub controls: Controls,
}

/// Static description of a firmware. Labels are shown next to the knobs in the emulator/plugin
/// and are read by AI tooling, so make them short and meaningful. Use "" for unused controls.
#[derive(Clone, Copy, Debug)]
pub struct EffectInfo {
    /// Unique lowercase id, e.g. `"tape-echo"`.
    pub id: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    pub version: &'static str,
    /// One or two sentences: what it does and how the controls map.
    pub description: &'static str,
    pub knobs: [&'static str; NUM_KNOBS],
    /// What the expression pedal does ("" if unused).
    pub expression: &'static str,
    /// What footswitch 2 does ("" if unused).
    pub fsw2: &'static str,
}

/// A firmware. Implement this and (for loadable firmware) call [`export_effect!`].
pub trait Effect: Sized + 'static {
    const INFO: EffectInfo;

    /// Build the effect. May allocate/initialise freely. Called off the audio thread.
    fn new(sample_rate: f32) -> Self;

    /// Process one block in place: `left`/`right` hold the dry input on entry and must hold the
    /// output on exit. `left.len() == right.len()`, between 1 and [`MAX_BLOCK`].
    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]);
}

/// Convenient imports for firmware authors.
pub mod prelude {
    pub use crate::dsp::{
        self, Biquad, DcBlocker, DelayLine, EnvelopeFollower, HalfRate, Lfo, OnePole, Oversampler2x, SmoothClip, Smoother,
    };
    pub use crate::{Context, Controls, Effect, EffectInfo, Switch, MAX_BLOCK, NUM_KNOBS};
}
