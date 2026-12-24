//! The virtual OpenStomp.
//!
//! [`Pedal`] models everything between the jacks and the firmware: the right-input normalling,
//! the ADC/DAC (bit depth, hard clipping at full scale), the fixed-size processing block and the
//! latency it causes, the footswitch-1 bypass with a relay-style crossfade, and the footswitch
//! edge events. It also measures how long the firmware takes.
//!
//! **What is modelled from data and what is a guess.** The block size (32), sample rate (48 kHz)
//! and 24-bit converters are plan targets, not measurements: no hardware exists yet. The codec
//! group delay and the device slow-down factor are placeholders. Update [`PedalConfig::default`]
//! once the first board has been measured.

pub mod analysis;
pub mod check;
pub mod scenario;
pub mod stimulus;
pub mod wav;

use openstomp_host::{Context, Controls, DynEffect, Switch, NUM_KNOBS};
use std::time::Instant;

/// Static properties of the virtual hardware.
#[derive(Clone, Debug)]
pub struct PedalConfig {
    pub sample_rate: f32,
    /// Frames per firmware call. The device is expected to use 32 or 64.
    pub block_size: usize,
    /// Extra converter + filter delay in samples, on top of one block of DMA buffering.
    /// PLACEHOLDER until measured.
    pub codec_delay_samples: usize,
    pub adc_bits: u32,
    pub dac_bits: u32,
    /// Input level pad in dB (the real pedal will have a 0/-10/-20 dB switch).
    pub input_gain_db: f32,
    /// How many times slower the device CPU is than this computer, for the CPU estimate.
    /// PLACEHOLDER: a guess for an ESP32-S3 against a desktop CPU; replace with a measurement.
    pub device_slowdown: f32,
    /// Crossfade time of the bypass relay, in milliseconds.
    pub bypass_fade_ms: f32,
    /// Delay the bypassed signal like the effect. The real pedal doesn't: its bypass is an analog wire.
    /// The plugin does, because it reports its latency and the host moves the track to match.
    pub align_bypass: bool,
}

impl Default for PedalConfig {
    fn default() -> Self {
        PedalConfig {
            sample_rate: 48_000.0,
            block_size: 32,
            codec_delay_samples: 24,
            adc_bits: 24,
            dac_bits: 24,
            input_gain_db: 0.0,
            device_slowdown: 15.0,
            bypass_fade_ms: 5.0,
            align_bypass: false,
        }
    }
}

/// Running CPU statistics for the firmware's `process` calls.
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuStats {
    /// Smoothed fraction of real time used on this computer (1.0 = whole core).
    pub host_load: f32,
    pub host_peak: f32,
    /// `host_load * device_slowdown`: the number to compare against 1.0 (100%).
    pub device_estimate: f32,
    pub device_peak_estimate: f32,
    pub blocks: u64,
}

/// The pedal. Not real-time safe to construct; `process` is allocation-free.
pub struct Pedal {
    cfg: PedalConfig,
    effect: Box<dyn DynEffect>,
    controls: Controls,
    engaged: bool,
    // events waiting for the next block
    fsw1_presses: u32,
    fsw2_press: bool,
    fsw2_release: bool,
    // bypass crossfade: 0 = effect, 1 = dry (analog bypass)
    bypass_mix: f32,
    // latency lines for the wet path
    lat_l: Vec<f32>,
    lat_r: Vec<f32>,
    lat_pos: usize,
    // the same for the dry path, only used with `align_bypass`
    dry_l: Vec<f32>,
    dry_r: Vec<f32>,
    // scratch
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    cpu: CpuStats,
}

impl Pedal {
    pub fn new(effect: Box<dyn DynEffect>, cfg: PedalConfig) -> Self {
        let lat = cfg.block_size + cfg.codec_delay_samples;
        let cap = openstomp_host::MAX_BLOCK;
        Pedal {
            cfg,
            effect,
            controls: Controls::default(),
            engaged: true,
            fsw1_presses: 0,
            fsw2_press: false,
            fsw2_release: false,
            bypass_mix: 0.0,
            lat_l: vec![0.0; lat],
            lat_r: vec![0.0; lat],
            lat_pos: 0,
            dry_l: vec![0.0; lat],
            dry_r: vec![0.0; lat],
            buf_l: vec![0.0; cap],
            buf_r: vec![0.0; cap],
            cpu: CpuStats::default(),
        }
    }

    pub fn config(&self) -> &PedalConfig {
        &self.cfg
    }
    pub fn effect(&self) -> &dyn DynEffect {
        self.effect.as_ref()
    }
    pub fn effect_mut(&mut self) -> &mut dyn DynEffect {
        self.effect.as_mut()
    }
    /// Swap the firmware (hot reload). Control state and bypass are kept.
    pub fn replace_effect(&mut self, effect: Box<dyn DynEffect>) -> Box<dyn DynEffect> {
        std::mem::replace(&mut self.effect, effect)
    }

    /// Analog-in to analog-out latency of the effect path, in samples.
    pub fn latency_samples(&self) -> usize {
        self.lat_l.len()
    }
    pub fn latency_ms(&self) -> f32 {
        self.latency_samples() as f32 / self.cfg.sample_rate * 1000.0
    }
    pub fn cpu(&self) -> CpuStats {
        self.cpu
    }
    pub fn engaged(&self) -> bool {
        self.engaged
    }
    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    // ---- the player's hands ----

    pub fn set_knob(&mut self, index: usize, value: f32) {
        if index < NUM_KNOBS {
            self.controls.knobs[index] = value.clamp(0.0, 1.0);
        }
    }
    /// `None` = nothing plugged into the expression jack.
    pub fn set_expression(&mut self, value: Option<f32>) {
        match value {
            Some(v) => {
                self.controls.expression = v.clamp(0.0, 1.0);
                self.controls.expression_connected = true;
            }
            None => self.controls.expression_connected = false,
        }
    }
    /// The input pad, in dB. Real-time safe.
    pub fn set_input_gain_db(&mut self, db: f32) {
        self.cfg.input_gain_db = db;
    }
    pub fn set_right_input_connected(&mut self, connected: bool) {
        self.controls.in_r_connected = connected;
    }
    pub fn set_right_output_connected(&mut self, connected: bool) {
        self.controls.out_r_connected = connected;
    }
    /// Press footswitch 1 (bypass) or 2 (firmware). `index` is 0 or 1.
    pub fn press(&mut self, index: usize) {
        match index {
            0 => self.fsw1_presses += 1,
            1 => {
                self.fsw2_press = true;
                self.controls.fsw2.down = true;
            }
            _ => {}
        }
    }
    pub fn release(&mut self, index: usize) {
        if index == 1 {
            self.fsw2_release = true;
            self.controls.fsw2.down = false;
        }
    }
    pub fn set_engaged(&mut self, engaged: bool) {
        self.engaged = engaged;
    }

    // ---- audio ----

    /// Process any number of frames. Splits into firmware blocks of `block_size` internally.
    pub fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut pos = 0;
        while pos < n {
            let len = (n - pos).min(self.cfg.block_size).min(self.buf_l.len());
            self.block(
                &in_l[pos..pos + len],
                &in_r[pos..pos + len],
                &mut out_l[pos..pos + len],
                &mut out_r[pos..pos + len],
            );
            pos += len;
        }
    }

    fn quantize(x: f32, bits: u32) -> f32 {
        let x = x.clamp(-1.0, 1.0);
        if bits >= 32 {
            return x;
        }
        let scale = (1u64 << (bits - 1)) as f32;
        (x * scale).round() / scale
    }

    fn block(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let len = in_l.len();
        let sr = self.cfg.sample_rate;

        // Footswitch events become one-block pulses.
        for _ in 0..self.fsw1_presses {
            self.engaged = !self.engaged;
        }
        self.fsw1_presses = 0;
        let mut c = self.controls;
        c.engaged = self.engaged;
        c.fsw2.pressed = self.fsw2_press;
        c.fsw2.released = self.fsw2_release;
        self.fsw2_press = false;
        self.fsw2_release = false;
        let _: Switch = c.fsw2;

        // Jack normalling, then ADC.
        let gain = 10f32.powf(self.cfg.input_gain_db / 20.0);
        for i in 0..len {
            let l = in_l[i];
            let r = if c.in_r_connected { in_r[i] } else { l };
            self.buf_l[i] = Self::quantize(l * gain, self.cfg.adc_bits);
            self.buf_r[i] = Self::quantize(r * gain, self.cfg.adc_bits);
        }

        // Firmware.
        let ctx = Context { sample_rate: sr, controls: c };
        let t0 = Instant::now();
        self.effect.process(&ctx, &mut self.buf_l[..len], &mut self.buf_r[..len]);
        let dt = t0.elapsed().as_secs_f32();
        let budget = len as f32 / sr;
        let load = dt / budget;
        self.cpu.blocks += 1;
        self.cpu.host_load += (load - self.cpu.host_load) * 0.05;
        // Ignore the first blocks: cold caches and page faults make a misleading peak.
        if self.cpu.blocks > 64 {
            self.cpu.host_peak = self.cpu.host_peak.max(load);
        }
        self.cpu.device_estimate = self.cpu.host_load * self.cfg.device_slowdown;
        self.cpu.device_peak_estimate = self.cpu.host_peak * self.cfg.device_slowdown;

        // DAC, converter + DMA latency, and the relay crossfade against the analog dry path.
        let target = if self.engaged { 0.0 } else { 1.0 };
        let step = 1.0 / (self.cfg.bypass_fade_ms * 0.001 * sr).max(1.0);
        let lat = self.lat_l.len();
        for i in 0..len {
            let wl = Self::quantize(self.buf_l[i], self.cfg.dac_bits);
            let wr = Self::quantize(self.buf_r[i], self.cfg.dac_bits);
            let mut dry_l = in_l[i];
            let mut dry_r = if c.in_r_connected { in_r[i] } else { in_l[i] };
            let (dl, dr) = if lat == 0 {
                (wl, wr)
            } else {
                let p = self.lat_pos;
                let o = (self.lat_l[p], self.lat_r[p]);
                self.lat_l[p] = wl;
                self.lat_r[p] = wr;
                if self.cfg.align_bypass {
                    std::mem::swap(&mut self.dry_l[p], &mut dry_l);
                    std::mem::swap(&mut self.dry_r[p], &mut dry_r);
                }
                self.lat_pos = if p + 1 >= lat { 0 } else { p + 1 };
                o
            };
            if self.bypass_mix < target {
                self.bypass_mix = (self.bypass_mix + step).min(target);
            } else if self.bypass_mix > target {
                self.bypass_mix = (self.bypass_mix - step).max(target);
            }
            let m = self.bypass_mix;
            out_l[i] = dl * (1.0 - m) + dry_l * m;
            out_r[i] = dr * (1.0 - m) + dry_r * m;
        }
    }
}
