use openstomp_sdk::prelude::*;

/// Longest delay in samples (about 0.68 s at 48 kHz). 128 KiB per channel.
/// At 88.2 kHz and above the delay runs at a half or a quarter of the sample rate, so the same
/// memory holds the same time. Its repeats are darker than 12 kHz anyway.
const MAX_DELAY: usize = 32_768;

/// Stereo echo with damping and tap tempo. Shows: feedback loops, big fixed buffers,
/// footswitch 2, running a part at a lower rate.
pub struct Echo {
    dl: [DelayLine<MAX_DELAY>; 2],
    damp: [OnePole; 2],
    outer: [HalfRate; 2],
    inner: [HalfRate; 2],
    /// How many times the sample rate is halved for the delay: 0, 1 or 2.
    halvings: u32,
    time: Smoother,
    mix: Smoother,
    fb: Smoother,
    // tap tempo
    since_tap: u32,
    tapped_samples: Option<f32>,
    last_time_knob: f32,
}

impl Effect for Echo {
    const INFO: EffectInfo = EffectInfo {
        id: "echo",
        name: "Echo",
        author: "OpenStomp",
        version: "0.2.0",
        description: "Stereo echo, up to about 680 ms. Knob 1 time, knob 2 feedback, knob 3 damping \
                      (dark to bright repeats), knob 4 mix. Footswitch 2 is tap tempo (a tap longer \
                      than the maximum delay is ignored); turning knob 1 cancels the tapped time. \
                      Expression pedal controls mix.",
        knobs: ["Time", "Feedback", "Damping", "Mix"],
        expression: "Controls mix (overrides knob 4)",
        fsw2: "Tap tempo",
    };

    fn new(sr: f32) -> Self {
        let halvings = if sr <= 54_000.0 {
            0
        } else if sr <= 108_000.0 {
            1
        } else {
            2
        };
        Echo {
            dl: [DelayLine::new(), DelayLine::new()],
            damp: [OnePole::new(sr, 5000.0); 2],
            outer: [HalfRate::new(); 2],
            inner: [HalfRate::new(); 2],
            halvings,
            time: Smoother::new(sr, 80.0, 0.3 * sr),
            mix: Smoother::new(sr, 10.0, 0.3),
            fb: Smoother::new(sr, 10.0, 0.4),
            since_tap: u32::MAX,
            tapped_samples: None,
            last_time_knob: 0.5,
        }
    }

    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let c = &ctx.controls;
        let sr = ctx.sample_rate;
        let n = left.len() as u32;
        let ratio = (1u32 << self.halvings) as f32;
        let longest = (MAX_DELAY as f32 - 2.0) * ratio;

        // Tap tempo: the interval between presses becomes the delay time.
        if c.fsw2.pressed {
            if self.since_tap != u32::MAX && (self.since_tap as f32) < longest {
                self.tapped_samples = Some(self.since_tap as f32);
            }
            self.since_tap = 0;
        }
        if self.since_tap != u32::MAX {
            self.since_tap = self.since_tap.saturating_add(n);
        }

        // Turning the Time knob hands control back to the knob.
        if (c.knobs[0] - self.last_time_knob).abs() > 0.02 {
            self.tapped_samples = None;
            self.last_time_knob = c.knobs[0];
        }
        let knob_time = dsp::map_exp(c.knobs[0], 0.04, 0.65) * sr;
        let time = self.tapped_samples.unwrap_or(knob_time).min(longest);
        self.time.set_target(time);
        self.fb.set_target(dsp::map_lin(c.knobs[1], 0.0, 0.92));
        self.mix.set_target(c.expression().unwrap_or(c.knobs[3]));
        let cutoff = dsp::map_exp(c.knobs[2], 1200.0, 12_000.0);
        for d in self.damp.iter_mut() {
            d.set_cutoff(sr / ratio, cutoff);
        }

        for i in 0..left.len() {
            let t = self.time.next();
            let fb = self.fb.next();
            let mix = self.mix.next();
            let chans = [&mut left[i], &mut right[i]];
            for (ch, x) in chans.into_iter().enumerate() {
                let dry = *x;
                let line = &mut self.dl[ch];
                let damp = &mut self.damp[ch];
                let mut repeat = |x: f32| {
                    let echo = damp.process(line.read(t / ratio));
                    line.write(dsp::flush_denormal(x + echo * fb));
                    echo
                };
                let inner = &mut self.inner[ch];
                let echo = match self.halvings {
                    0 => repeat(dry),
                    1 => self.outer[ch].process(dry, repeat),
                    _ => self.outer[ch].process(dry, |x| inner.process(x, repeat)),
                };
                *x = dry + echo * mix;
            }
        }
    }
}
