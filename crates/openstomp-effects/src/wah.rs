use openstomp_sdk::prelude::*;

/// Wah driven by the expression pedal. Shows: expression input with a knob fallback.
pub struct Wah {
    bp: [Biquad; 2],
    pos: Smoother,
    q: Smoother,
    mix: Smoother,
    sr: f32,
}

impl Effect for Wah {
    const INFO: EffectInfo = EffectInfo {
        id: "wah",
        name: "Wah",
        author: "OpenStomp",
        version: "0.1.0",
        description: "Band-pass wah, 350 Hz to 2.2 kHz. The expression pedal sweeps it; with no pedal \
                      plugged in, knob 1 sets the position (a fixed 'cocked wah'). Knob 2 is Q, \
                      knob 3 the output level, knob 4 dry/wet mix.",
        knobs: ["Position (no pedal)", "Q", "Level", "Mix"],
        expression: "Sweeps the wah",
        fsw2: "",
    };

    fn new(sr: f32) -> Self {
        Wah {
            bp: [Biquad::default(); 2],
            pos: Smoother::new(sr, 15.0, 0.5),
            q: Smoother::new(sr, 15.0, 4.0),
            mix: Smoother::new(sr, 15.0, 1.0),
            sr,
        }
    }

    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let c = &ctx.controls;
        let sr = ctx.sample_rate;
        let _ = self.sr;
        self.pos.set_target(c.expression().unwrap_or(c.knobs[0]));
        self.q.set_target(dsp::map_lin(c.knobs[1], 1.5, 9.0));
        self.mix.set_target(c.knobs[3]);
        let level = dsp::db_to_lin(dsp::map_lin(c.knobs[2], -12.0, 12.0));
        // Update the filter every 16 samples: cheap, and the smoothers hide the steps.
        for (k, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let pos = self.pos.next();
            let q = self.q.next();
            let mix = self.mix.next();
            if k % 16 == 0 {
                let f = dsp::map_exp(pos, 350.0, 2200.0);
                for b in self.bp.iter_mut() {
                    b.set_bandpass(sr, f, q);
                }
            }
            let dl = *l;
            let dr = *r;
            let wl = self.bp[0].process(dl) * level;
            let wr = self.bp[1].process(dr) * level;
            *l = dl + (wl - dl) * mix;
            *r = dr + (wr - dr) * mix;
        }
    }
}
