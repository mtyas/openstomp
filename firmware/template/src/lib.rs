//! Starting point for an OpenStomp firmware: a tone-shaping boost.
//!
//! Try it:
//!   cargo build --release
//!   openstomp check  --firmware target/release/<name>.dll
//!   openstomp run    --firmware target/release/<name>.dll --stimulus chord -o out.wav --json
//! (the library is .so on Linux and .dylib on macOS)
//!
//! Edit `process`, rebuild, and the plugin hot-reloads the new library.

use openstomp_sdk::prelude::*;

pub struct Boost {
    level: Smoother,
    lowpass: [OnePole; 2],
}

impl Effect for Boost {
    const INFO: EffectInfo = EffectInfo {
        id: "boost",
        name: "Boost",
        author: "you",
        version: "0.1.0",
        description: "Clean boost with a treble roll-off. Knob 1 sets the gain (-12 to +18 dB), \
                      knob 2 the treble roll-off (1 kHz to 16 kHz). The expression pedal adds up to 12 dB.",
        knobs: ["Gain", "Treble", "", ""],
        expression: "Adds up to 12 dB of boost",
        fsw2: "",
    };

    fn new(sample_rate: f32) -> Self {
        Boost {
            level: Smoother::new(sample_rate, 10.0, 1.0),
            lowpass: [OnePole::new(sample_rate, 8000.0); 2],
        }
    }

    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let c = &ctx.controls;
        let extra_db = c.expression().unwrap_or(0.0) * 12.0;
        let gain_db = dsp::map_lin(c.knobs[0], -12.0, 18.0) + extra_db;
        self.level.set_target(dsp::db_to_lin(gain_db));
        let cutoff = dsp::map_exp(c.knobs[1], 1_000.0, 16_000.0);
        for f in self.lowpass.iter_mut() {
            f.set_cutoff(ctx.sample_rate, cutoff);
        }
        for i in 0..left.len() {
            let g = self.level.next();
            left[i] = self.lowpass[0].process(left[i]) * g;
            right[i] = self.lowpass[1].process(right[i]) * g;
        }
    }
}

// Makes this crate loadable by the emulator, the plugin and `openstomp check`.
openstomp_sdk::export_effect!(Boost);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_gain_at_default_is_finite() {
        let mut fx = Boost::new(48_000.0);
        let ctx = Context { sample_rate: 48_000.0, controls: Controls::default() };
        let mut l = [0.1f32; 64];
        let mut r = [0.1f32; 64];
        fx.process(&ctx, &mut l, &mut r);
        assert!(l.iter().all(|v| v.is_finite()));
    }
}
