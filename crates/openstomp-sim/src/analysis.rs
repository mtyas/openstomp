//! Numbers an engineer (or an AI agent) can read instead of listening.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Metrics {
    pub frames: usize,
    pub seconds: f32,
    pub peak: f32,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub dc_offset: f32,
    pub nan_count: usize,
    pub inf_count: usize,
    /// Samples at or beyond +-1.0 (would clip at the DAC).
    pub clip_count: usize,
    /// RMS in dBFS for roughly <250 Hz, 250 Hz-2 kHz, >2 kHz.
    pub band_rms_dbfs: [f32; 3],
    /// RMS in dBFS of the last 10% of the file: shows tails and decays.
    pub tail_rms_dbfs: f32,
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Simple first-order split into three bands; coarse on purpose, enough to see "darker/brighter".
fn band_rms(x: &[f32], sr: f32) -> [f32; 3] {
    let a_lo = 1.0 - (-2.0 * std::f32::consts::PI * 250.0 / sr).exp();
    let a_hi = 1.0 - (-2.0 * std::f32::consts::PI * 2000.0 / sr).exp();
    let (mut z_lo, mut z_hi) = (0.0f32, 0.0f32);
    let mut e = [0.0f64; 3];
    for &s in x {
        z_lo += a_lo * (s - z_lo);
        z_hi += a_hi * (s - z_hi);
        let lo = z_lo;
        let mid = z_hi - z_lo;
        let hi = s - z_hi;
        e[0] += (lo * lo) as f64;
        e[1] += (mid * mid) as f64;
        e[2] += (hi * hi) as f64;
    }
    let n = x.len().max(1) as f64;
    [0, 1, 2].map(|i| db((e[i] / n).sqrt() as f32))
}

impl Metrics {
    pub fn measure(left: &[f32], right: &[f32], sr: f32) -> Metrics {
        let frames = left.len().min(right.len());
        let mut peak = 0.0f32;
        let (mut sum, mut sumsq) = (0.0f64, 0.0f64);
        let (mut nan, mut inf, mut clip) = (0, 0, 0);
        for ch in [left, right] {
            for &s in &ch[..frames] {
                if s.is_nan() {
                    nan += 1;
                    continue;
                }
                if s.is_infinite() {
                    inf += 1;
                    continue;
                }
                peak = peak.max(s.abs());
                if s.abs() >= 1.0 {
                    clip += 1;
                }
                sum += s as f64;
                sumsq += (s * s) as f64;
            }
        }
        let count = (frames * 2).max(1) as f64;
        let mono: Vec<f32> = (0..frames).map(|i| 0.5 * (left[i] + right[i])).collect();
        let mono: Vec<f32> = mono.into_iter().map(|v| if v.is_finite() { v } else { 0.0 }).collect();
        let tail_start = frames - frames / 10;
        let tail = &mono[tail_start..];
        let tail_rms = (tail.iter().map(|v| (v * v) as f64).sum::<f64>() / tail.len().max(1) as f64).sqrt();
        Metrics {
            frames,
            seconds: frames as f32 / sr,
            peak,
            peak_dbfs: db(peak),
            rms_dbfs: db((sumsq / count).sqrt() as f32),
            dc_offset: (sum / count) as f32,
            nan_count: nan,
            inf_count: inf,
            clip_count: clip,
            band_rms_dbfs: band_rms(&mono, sr),
            tail_rms_dbfs: db(tail_rms as f32),
        }
    }
}
