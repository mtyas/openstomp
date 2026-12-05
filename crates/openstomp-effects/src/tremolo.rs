use openstomp_sdk::prelude::*;

/// Stereo tremolo / auto-pan. Shows: LFO use, expression mapped to a rate, mono and stereo behaviour.
pub struct Tremolo {
    lfo: Lfo,
    depth: Smoother,
}

impl Effect for Tremolo {
    const INFO: EffectInfo = EffectInfo {
        id: "tremolo",
        name: "Tremolo",
        author: "OpenStomp",
        version: "0.1.0",
        description: "Amplitude tremolo. Knob 1 rate (0.5-12 Hz), knob 2 depth, knob 3 wave shape \
                      (sine to square-ish), knob 4 stereo spread (0 = tremolo, 1 = auto-pan). \
                      Expression pedal sweeps the rate.",
        knobs: ["Rate", "Depth", "Shape", "Spread"],
        expression: "Sweeps rate (overrides knob 1)",
        fsw2: "",
    };

    fn new(sr: f32) -> Self {
        Tremolo { lfo: Lfo::new(), depth: Smoother::new(sr, 20.0, 0.5) }
    }

    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let c = &ctx.controls;
        let rate_knob = c.expression().unwrap_or(c.knobs[0]);
        let rate = dsp::map_exp(rate_knob, 0.5, 12.0);
        self.depth.set_target(c.knobs[1]);
        let shape = c.knobs[2];
        let spread = c.knobs[3] * 0.5; // 0..0.5 of a cycle between channels
        let sr = ctx.sample_rate;
        for i in 0..left.len() {
            let p = self.lfo.tick(rate, sr);
            let depth = self.depth.next();
            let gl = Self::gain(p, shape, depth);
            let mut pr = p + spread;
            if pr >= 1.0 {
                pr -= 1.0;
            }
            let gr = Self::gain(pr, shape, depth);
            left[i] *= gl;
            right[i] *= gr;
        }
    }
}

impl Tremolo {
    #[inline]
    fn gain(phase: f32, shape: f32, depth: f32) -> f32 {
        // Blend a sine with a squashed (squarer) version of itself.
        let s = dsp::sine(phase);
        let sq = dsp::soft_clip(s * (1.0 + shape * 8.0)) / dsp::soft_clip(1.0 + shape * 8.0);
        let lfo = s + (sq - s) * shape; // -1..1
        let uni = 0.5 + 0.5 * lfo; // 0..1
        1.0 - depth * (1.0 - uni)
    }
}
