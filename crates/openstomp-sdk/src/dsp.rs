//! Small allocation-free DSP building blocks. All of them are plain structs with fixed storage,
//! safe to use inside `Effect::process`.

use libm::{cosf, expf, floorf, log10f, log1pf, powf, sinf, tanhf};

pub const PI: f32 = core::f32::consts::PI;
pub const TWO_PI: f32 = 2.0 * PI;

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    powf(10.0, db * 0.05)
}

#[inline]
pub fn lin_to_db(x: f32) -> f32 {
    20.0 * log10f(if x > 1e-9 { x } else { 1e-9 })
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// Map a 0..1 knob linearly onto `min..max`.
#[inline]
pub fn map_lin(x: f32, min: f32, max: f32) -> f32 {
    min + (max - min) * clamp01(x)
}

/// Map a 0..1 knob exponentially onto `min..max` (both must be > 0). Good for Hz and seconds.
#[inline]
pub fn map_exp(x: f32, min: f32, max: f32) -> f32 {
    min * powf(max / min, clamp01(x))
}

/// Flush tiny values to zero so feedback tails never reach slow denormal numbers.
#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if x > -1e-20 && x < 1e-20 {
        0.0
    } else {
        x
    }
}

/// Smooth saturation, output within -1..1.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    tanhf(x)
}

/// One-pole parameter smoother. Call `set_target` when a control changes and `next` per sample.
#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    value: f32,
    target: f32,
    coeff: f32,
}

impl Smoother {
    pub fn new(sample_rate: f32, time_ms: f32, init: f32) -> Self {
        let coeff = 1.0 - expf(-1.0 / (time_ms * 0.001 * sample_rate));
        Smoother { value: init, target: init, coeff }
    }
    #[inline]
    pub fn set_target(&mut self, t: f32) {
        self.target = t;
    }
    /// Jump to the target immediately.
    pub fn snap(&mut self) {
        self.value = self.target;
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.value += (self.target - self.value) * self.coeff;
        self.value
    }
    pub fn value(&self) -> f32 {
        self.value
    }
}

/// One-pole low-pass filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    a: f32,
    z: f32,
}

impl OnePole {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let mut f = OnePole { a: 0.0, z: 0.0 };
        f.set_cutoff(sample_rate, cutoff_hz);
        f
    }
    pub fn set_cutoff(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let fc = cutoff_hz.clamp(1.0, sample_rate * 0.49);
        self.a = 1.0 - expf(-TWO_PI * fc / sample_rate);
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }
}

/// RBJ biquad, transposed direct form II.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }
    fn prep(sample_rate: f32, freq: f32, q: f32) -> (f32, f32, f32) {
        let f = freq.clamp(10.0, sample_rate * 0.49);
        let w0 = TWO_PI * f / sample_rate;
        let alpha = sinf(w0) / (2.0 * q.max(0.05));
        (cosf(w0), alpha, w0)
    }
    pub fn set_lowpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let (c, alpha, _) = Self::prep(sample_rate, freq, q);
        self.set((1.0 - c) * 0.5, 1.0 - c, (1.0 - c) * 0.5, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }
    pub fn set_highpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let (c, alpha, _) = Self::prep(sample_rate, freq, q);
        self.set((1.0 + c) * 0.5, -(1.0 + c), (1.0 + c) * 0.5, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }
    /// Band-pass with constant 0 dB peak gain.
    pub fn set_bandpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let (c, alpha, _) = Self::prep(sample_rate, freq, q);
        self.set(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }
    /// Peaking EQ with `gain_db` of boost/cut.
    pub fn set_peaking(&mut self, sample_rate: f32, freq: f32, q: f32, gain_db: f32) {
        let (c, alpha, _) = Self::prep(sample_rate, freq, q);
        let a = powf(10.0, gain_db / 40.0);
        self.set(1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a);
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Fixed-size delay line with linear interpolation. `N` is the capacity in samples.
///
/// Use it read-then-write: `let d = line.read(n); line.write(x);` gives exactly `n` samples of
/// delay. Big lines make big structs: 32768 samples is 128 KiB per channel.
#[derive(Clone)]
pub struct DelayLine<const N: usize> {
    buf: [f32; N],
    w: usize,
}

impl<const N: usize> DelayLine<N> {
    pub const fn new() -> Self {
        DelayLine { buf: [0.0; N], w: 0 }
    }
    pub const fn capacity(&self) -> usize {
        N
    }
    #[inline]
    pub fn write(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w += 1;
        if self.w >= N {
            self.w = 0;
        }
    }
    /// Sample written `delay` writes ago (1.0 = the most recent). Clamped to 1..N-2.
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let d = delay.clamp(1.0, (N - 2) as f32);
        let di = floorf(d);
        let frac = d - di;
        let i = di as usize;
        let a = self.buf[(self.w + N - i) % N];
        let b = self.buf[(self.w + N - i - 1) % N];
        a + (b - a) * frac
    }
    pub fn clear(&mut self) {
        self.buf = [0.0; N];
    }
}

impl<const N: usize> Default for DelayLine<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Phase accumulator. `tick` returns the phase in 0..1 before advancing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lfo {
    phase: f32,
}

impl Lfo {
    pub fn new() -> Self {
        Lfo { phase: 0.0 }
    }
    #[inline]
    pub fn tick(&mut self, rate_hz: f32, sample_rate: f32) -> f32 {
        let p = self.phase;
        self.phase += rate_hz / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        p
    }
    pub fn phase(&self) -> f32 {
        self.phase
    }
}

/// Sine of a 0..1 phase, in -1..1.
#[inline]
pub fn sine(phase: f32) -> f32 {
    sinf(TWO_PI * phase)
}

/// DC blocker: a gentle high-pass.
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self::new()
    }
}

impl DcBlocker {
    /// About 38 Hz at 48 kHz, and in proportion at other rates.
    pub fn new() -> Self {
        DcBlocker { r: 0.995, x1: 0.0, y1: 0.0 }
    }
    /// The same corner frequency at any sample rate.
    pub fn with_cutoff(sample_rate: f32, cutoff_hz: f32) -> Self {
        DcBlocker { r: expf(-TWO_PI * cutoff_hz / sample_rate), x1: 0.0, y1: 0.0 }
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = flush_denormal(y);
        self.y1
    }
}

/// Peak envelope follower with separate attack and release times.
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeFollower {
    attack: f32,
    release: f32,
    env: f32,
}

impl EnvelopeFollower {
    pub fn new(sample_rate: f32, attack_ms: f32, release_ms: f32) -> Self {
        EnvelopeFollower {
            attack: 1.0 - expf(-1.0 / (attack_ms * 0.001 * sample_rate)),
            release: 1.0 - expf(-1.0 / (release_ms * 0.001 * sample_rate)),
            env: 0.0,
        }
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let a = if x < 0.0 { -x } else { x };
        let c = if a > self.env { self.attack } else { self.release };
        self.env += (a - self.env) * c;
        self.env = flush_denormal(self.env);
        self.env
    }
}

/// Allpass coefficients of the half-band filter, alternating between its two paths.
/// At 48 -> 96 kHz: flat to 20 kHz, 85 dB down from 28 kHz.
const HALF_BAND: [f32; 6] = [0.054217526, 0.19679797, 0.383087327, 0.573136411, 0.748720944, 0.91429371];

/// Half-band low-pass made of two allpass paths: 6 multiplies per sample at the lower rate.
#[derive(Clone, Copy, Debug, Default)]
struct HalfBand {
    x: [f32; 6],
    y: [f32; 6],
}

impl HalfBand {
    #[inline]
    fn paths(&mut self, a: f32, b: f32) -> (f32, f32) {
        let mut v = [a, b];
        for (i, c) in HALF_BAND.iter().enumerate() {
            let path = i % 2;
            let input = v[path];
            let out = c * (input - self.y[i]) + self.x[i];
            self.x[i] = input;
            self.y[i] = flush_denormal(out);
            v[path] = out;
        }
        (v[0], v[1])
    }
    /// One sample in, two samples out.
    #[inline]
    fn up(&mut self, x: f32) -> [f32; 2] {
        let (a, b) = self.paths(x, x);
        [a, b]
    }
    /// Two samples in, one sample out.
    #[inline]
    fn down(&mut self, x: [f32; 2]) -> f32 {
        let (a, b) = self.paths(x[1], x[0]);
        0.5 * (a + b)
    }
}

/// Runs a distortion at twice the sample rate, so the overtones it adds don't fold back down as
/// harsh, out-of-tune noise.
///
/// ```ignore
/// let y = self.os.process(x, |v| dsp::soft_clip(v * drive)); // the closure runs twice
/// ```
///
/// Do the dry/wet mix inside the closure too: both then have the same (tiny) delay.
#[derive(Clone, Copy, Debug, Default)]
pub struct Oversampler2x {
    up: HalfBand,
    down: HalfBand,
}

impl Oversampler2x {
    pub fn new() -> Self {
        Self::default()
    }
    #[inline]
    pub fn process(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        let [a, b] = self.up.up(x);
        let a = f(a);
        let b = f(b);
        self.down.down([a, b])
    }
}

/// Runs a part of an effect at half the sample rate. A delay line inside it holds twice the time in
/// the same memory; frequencies above a quarter of the sample rate are filtered out.
#[derive(Clone, Copy, Debug, Default)]
pub struct HalfRate {
    down: HalfBand,
    up: HalfBand,
    first: f32,
    pending: f32,
    second: bool,
}

impl HalfRate {
    pub fn new() -> Self {
        Self::default()
    }
    /// Call once per sample. `f` runs on every second call, with one sample at the lower rate.
    #[inline]
    pub fn process(&mut self, x: f32, f: impl FnOnce(f32) -> f32) -> f32 {
        if !self.second {
            self.second = true;
            self.first = x;
            return self.pending;
        }
        self.second = false;
        let y = f(self.down.down([self.first, x]));
        let [a, b] = self.up.up(y);
        self.pending = b;
        a
    }
}

/// [`soft_clip`] with much less aliasing: the average of the curve between two samples, instead of
/// its value at one ("antiderivative antialiasing"). Costs about as much as two `soft_clip` calls.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmoothClip {
    x1: f32,
    f1: f32,
}

impl SmoothClip {
    pub fn new() -> Self {
        Self::default()
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        // ln(cosh(x)), written so that it never overflows
        let a = if x < 0.0 { -x } else { x };
        let f = a + log1pf(expf(-2.0 * a)) - core::f32::consts::LN_2;
        let d = x - self.x1;
        let y = if d > -0.01 && d < 0.01 { tanhf(0.5 * (x + self.x1)) } else { (f - self.f1) / d };
        self.x1 = x;
        self.f1 = f;
        y
    }
}
