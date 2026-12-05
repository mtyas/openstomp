//! Built-in test signals, so nobody needs a guitar recording to try a firmware.

/// Deterministic noise generator (no dependencies, same result everywhere).
pub struct Lcg(u64);

impl Lcg {
    pub fn new(seed: u64) -> Self {
        Lcg(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
    }
    /// Uniform in -1..1.
    pub fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32 / (1u64 << 23) as f32) - 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stimulus {
    /// A plucked A2 (110 Hz) every second.
    Pluck,
    /// An E-minor strum every two seconds.
    Chord,
    Sine,
    Noise,
    Impulse,
    Silence,
}

impl Stimulus {
    pub fn parse(s: &str) -> Option<Stimulus> {
        Some(match s {
            "pluck" => Stimulus::Pluck,
            "chord" => Stimulus::Chord,
            "sine" => Stimulus::Sine,
            "noise" => Stimulus::Noise,
            "impulse" => Stimulus::Impulse,
            "silence" => Stimulus::Silence,
            _ => return None,
        })
    }
    pub const NAMES: &'static [&'static str] = &["pluck", "chord", "sine", "noise", "impulse", "silence"];

    /// Mono signal of `seconds` at `sr`, peak at most about -6 dBFS.
    pub fn generate(self, seconds: f32, sr: f32) -> Vec<f32> {
        let n = (seconds * sr) as usize;
        let mut out = vec![0.0f32; n];
        match self {
            Stimulus::Silence => {}
            Stimulus::Sine => {
                for (i, o) in out.iter_mut().enumerate() {
                    *o = 0.5 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / sr).sin();
                }
            }
            Stimulus::Noise => {
                let mut r = Lcg::new(1);
                for o in out.iter_mut() {
                    *o = 0.3 * r.next_f32();
                }
            }
            Stimulus::Impulse => {
                if n > 0 {
                    out[0] = 0.5;
                }
            }
            Stimulus::Pluck => {
                let mut t = 0.0;
                while t < seconds {
                    add_pluck(&mut out, (t * sr) as usize, 110.0, 0.5, sr, t as u64 + 1);
                    t += 1.0;
                }
            }
            Stimulus::Chord => {
                let notes = [82.41f32, 123.47, 164.81, 196.0, 246.94, 329.63];
                let mut t = 0.0;
                while t < seconds {
                    for (k, f) in notes.iter().enumerate() {
                        let start = ((t + 0.035 * k as f32) * sr) as usize;
                        add_pluck(&mut out, start, *f, 0.16, sr, (t as u64) * 10 + k as u64 + 1);
                    }
                    t += 2.0;
                }
            }
        }
        out
    }
}

/// Karplus-Strong plucked string, added into `out` starting at `start`.
fn add_pluck(out: &mut [f32], start: usize, freq: f32, amp: f32, sr: f32, seed: u64) {
    let period = (sr / freq).round().max(2.0) as usize;
    let mut line = vec![0.0f32; period];
    let mut r = Lcg::new(seed);
    for v in line.iter_mut() {
        *v = r.next_f32();
    }
    let mut idx = 0;
    let mut prev = 0.0f32;
    for o in out.iter_mut().skip(start) {
        let cur = line[idx];
        let avg = 0.5 * (cur + prev) * 0.9965;
        line[idx] = avg;
        prev = cur;
        idx += 1;
        if idx == period {
            idx = 0;
        }
        *o += cur * amp;
        if cur.abs() < 1e-5 && avg.abs() < 1e-5 {
            break;
        }
    }
}
