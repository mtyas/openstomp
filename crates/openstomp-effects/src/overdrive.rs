use openstomp_sdk::prelude::*;

/// Tanh overdrive with a tone control. Shows: control mapping, smoothing, per-channel state, 2x
/// oversampling.
///
/// Note for authors: a plain waveshaper aliases at high drive (a high note gets a harsh, out-of-tune
/// partner). Here the whole effect runs at twice the sample rate with an antialiased curve, which
/// lowers that by about 30 dB at full drive. The dry signal goes the same way, so the mix stays in
/// phase.
pub struct Overdrive {
    drive: Smoother,
    level: Smoother,
    mix: Smoother,
    tone: [OnePole; 2],
    hp: [DcBlocker; 2],
    clip: [SmoothClip; 2],
    os: [Oversampler2x; 2],
}

impl Effect for Overdrive {
    const INFO: EffectInfo = EffectInfo {
        id: "overdrive",
        name: "Overdrive",
        author: "OpenStomp",
        version: "0.2.0",
        description: "Tanh overdrive. Knob 1 drive, knob 2 tone (dark to bright), knob 3 output level, \
                      knob 4 dry/wet mix. An expression pedal adds extra drive.",
        knobs: ["Drive", "Tone", "Level", "Mix"],
        expression: "Adds drive (boost pedal)",
        fsw2: "",
    };

    fn new(sr: f32) -> Self {
        Overdrive {
            drive: Smoother::new(sr, 10.0, 1.0),
            level: Smoother::new(sr, 10.0, 1.0),
            mix: Smoother::new(sr, 10.0, 1.0),
            tone: [OnePole::new(2.0 * sr, 3000.0); 2],
            hp: [DcBlocker::with_cutoff(2.0 * sr, 38.0); 2],
            clip: [SmoothClip::new(); 2],
            os: [Oversampler2x::new(); 2],
        }
    }

    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let c = &ctx.controls;
        let boost = c.expression().unwrap_or(0.0);
        let drive_db = dsp::map_lin(c.knobs[0] * 0.8 + boost * 0.2, 0.0, 40.0);
        self.drive.set_target(dsp::db_to_lin(drive_db));
        self.level.set_target(dsp::db_to_lin(dsp::map_lin(c.knobs[2], -24.0, 6.0)));
        self.mix.set_target(c.knobs[3]);
        let cutoff = dsp::map_exp(c.knobs[1], 800.0, 12_000.0);
        for t in self.tone.iter_mut() {
            t.set_cutoff(2.0 * ctx.sample_rate, cutoff);
        }
        for i in 0..left.len() {
            let drive = self.drive.next();
            let level = self.level.next();
            let mix = self.mix.next();
            // Compensate for drive so the knob changes character more than loudness.
            let comp = 1.0 / dsp::soft_clip(drive * 0.5).max(0.2);
            let chans = [&mut left[i], &mut right[i]];
            for (ch, x) in chans.into_iter().enumerate() {
                let clip = &mut self.clip[ch];
                let tone = &mut self.tone[ch];
                let hp = &mut self.hp[ch];
                *x = self.os[ch].process(*x, |dry| {
                    let wet = clip.process(dry * drive) * comp * 0.5;
                    let wet = hp.process(tone.process(wet)) * level;
                    dry + (wet - dry) * mix
                });
            }
        }
    }
}
