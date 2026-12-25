//! OpenStomp emulator plugin, format-independent part (MIT OR Apache-2.0).
//!
//! The CLAP and standalone exports live in `openstomp-clap` (permissive); the VST3 export lives in
//! the separate GPL-3.0 workspace `openstomp-vst3`. This crate only needs `nih_plug` without its
//! `vst3` feature, so it never links GPL code. Each format crate calls [`impl_plugin!`] to get
//! its own local plugin type that forwards to [`Core`] (Rust's orphan rule needs a local type
//! for the format-specific trait, and the VST3 trait exists only in the GPL build).
//!
//! The plugin window is the pedal. Pick a built-in firmware or type the path of a firmware
//! library (`.dll`/`.so`/`.dylib` built with `openstomp new`); with "Reload on change" on, the plugin
//! reloads it whenever `cargo build` rewrites it.
//!
//! Threading: the GUI thread loads firmware and hands it to the audio thread through a
//! `try_lock` slot, and the audio thread hands the old one back the same way, so the audio
//! thread never waits for a lock, loads a library or frees a firmware.

use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use openstomp_host::{DynEffect, EffectMeta};
use openstomp_sim::{Pedal, PedalConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

mod window;

const DEFAULT_FIRMWARE: &str = "overdrive";

/// The window's picture of the sound: this many levels, 60 a second.
const SCOPE_LEN: usize = 240;

/// The latest input and output levels, written by the audio thread and read by the window.
struct Scope {
    input: [AtomicU32; SCOPE_LEN],
    output: [AtomicU32; SCOPE_LEN],
    next: AtomicU32,
}

impl Scope {
    fn new() -> Self {
        Scope {
            input: std::array::from_fn(|_| AtomicU32::new(0)),
            output: std::array::from_fn(|_| AtomicU32::new(0)),
            next: AtomicU32::new(0),
        }
    }
    fn push(&self, input: f32, output: f32) {
        let i = self.next.load(Ordering::Relaxed) as usize % SCOPE_LEN;
        self.input[i].store(input.to_bits(), Ordering::Relaxed);
        self.output[i].store(output.to_bits(), Ordering::Relaxed);
        self.next.store(((i + 1) % SCOPE_LEN) as u32, Ordering::Release);
    }
    /// Input and output level number `i`, oldest first.
    fn get(&self, i: usize) -> (f32, f32) {
        let at = (self.next.load(Ordering::Acquire) as usize + i) % SCOPE_LEN;
        (f32::from_bits(self.input[at].load(Ordering::Relaxed)), f32::from_bits(self.output[at].load(Ordering::Relaxed)))
    }
}

/// Shared between the GUI thread and the audio thread.
struct Shared {
    scope: Scope,
    /// The firmware panicked and is now a passthrough.
    poisoned: AtomicBool,
    incoming: Mutex<Option<Box<dyn DynEffect>>>,
    outgoing: Mutex<Vec<Box<dyn DynEffect>>>,
    meta: Mutex<Option<EffectMeta>>,
    status: Mutex<String>,
    sample_rate: AtomicU32,
    cpu_bits: AtomicU32,
    latency_samples: AtomicU32,
    allocs: AtomicU32,
}

impl Shared {
    fn new() -> Self {
        Shared {
            scope: Scope::new(),
            poisoned: AtomicBool::new(false),
            incoming: Mutex::new(None),
            outgoing: Mutex::new(Vec::new()),
            meta: Mutex::new(None),
            status: Mutex::new(String::new()),
            sample_rate: AtomicU32::new(48_000f32.to_bits()),
            cpu_bits: AtomicU32::new(0),
            latency_samples: AtomicU32::new(0),
            allocs: AtomicU32::new(0),
        }
    }
    fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }
    fn set_status(&self, s: impl Into<String>) {
        if let Ok(mut g) = self.status.lock() {
            *g = s.into();
        }
    }
    /// GUI thread: load a firmware and queue it for the audio thread.
    fn load(&self, spec: &str) -> bool {
        match openstomp_host::load(spec, self.sample_rate()) {
            Ok(fx) => {
                let meta = fx.meta().clone();
                if let Ok(mut m) = self.meta.lock() {
                    *m = Some(meta.clone());
                }
                if let Ok(mut inc) = self.incoming.lock() {
                    *inc = Some(fx);
                }
                self.set_status(format!("loaded {} v{}", meta.name, meta.version));
                true
            }
            Err(e) => {
                self.set_status(format!("load failed: {e}"));
                false
            }
        }
    }
    /// GUI thread: free firmware the audio thread has finished with.
    fn drain_outgoing(&self) {
        if let Ok(mut o) = self.outgoing.lock() {
            o.clear();
        }
    }
}

#[derive(Params)]
pub struct PedalParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
    /// Built-in id or firmware file path; restored with the DAW project.
    #[persist = "firmware"]
    firmware: Arc<Mutex<String>>,

    #[id = "knob1"]
    pub knob1: FloatParam,
    #[id = "knob2"]
    pub knob2: FloatParam,
    #[id = "knob3"]
    pub knob3: FloatParam,
    #[id = "knob4"]
    pub knob4: FloatParam,
    #[id = "expr"]
    pub expression: FloatParam,
    #[id = "exprc"]
    pub expression_connected: BoolParam,
    #[id = "engage"]
    pub engaged: BoolParam,
    #[id = "fsw2"]
    pub fsw2: BoolParam,
    #[id = "inr"]
    pub right_input: BoolParam,
    #[id = "pad"]
    pub input_pad_db: FloatParam,
}

fn percent(p: FloatParam) -> FloatParam {
    p.with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn knob(name: &str) -> FloatParam {
    percent(FloatParam::new(name, 0.5, FloatRange::Linear { min: 0.0, max: 1.0 }))
}

impl Default for PedalParams {
    fn default() -> Self {
        PedalParams {
            editor_state: EguiState::from_size(640, 480),
            firmware: Arc::new(Mutex::new(DEFAULT_FIRMWARE.to_string())),
            knob1: knob("Knob 1"),
            knob2: knob("Knob 2"),
            knob3: knob("Knob 3"),
            knob4: knob("Knob 4"),
            expression: percent(FloatParam::new("Expression", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })),
            expression_connected: BoolParam::new("Expression pedal plugged in", false),
            engaged: BoolParam::new("Footswitch 1 (effect on)", true),
            fsw2: BoolParam::new("Footswitch 2", false),
            right_input: BoolParam::new("Right input plugged in", true),
            input_pad_db: FloatParam::new("Input pad", 0.0, FloatRange::Linear { min: -20.0, max: 0.0 })
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
        }
    }
}

pub struct Core {
    params: Arc<PedalParams>,
    shared: Arc<Shared>,
    pedal: Option<Pedal>,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    prev_fsw2: bool,
    pending_old: Option<Box<dyn DynEffect>>,
    /// Levels since the last one given to the window: input, output, samples so far
    levels: (f32, f32, u32),
}

impl Default for Core {
    fn default() -> Self {
        Core {
            params: Arc::new(PedalParams::default()),
            shared: Arc::new(Shared::new()),
            pedal: None,
            in_l: Vec::new(),
            in_r: Vec::new(),
            prev_fsw2: false,
            pending_old: None,
            levels: (0.0, 0.0, 0),
        }
    }
}

impl Core {
    pub fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    pub fn editor(&mut self) -> Option<Box<dyn Editor>> {
        window::create(self.params.clone(), self.shared.clone())
    }

    pub fn initialize<P: Plugin>(&mut self, config: &BufferConfig, context: &mut impl InitContext<P>) -> bool {
        // Hosts only accept a new latency while they activate the plugin, so not from process().
        // Swapping the firmware doesn't change it.
        let latency = self.start(config.sample_rate, config.max_buffer_size as usize);
        context.set_latency_samples(latency);
        true
    }

    /// Get ready to play: load the chosen firmware (or the default, if its file is gone).
    /// Returns the latency in samples.
    fn start(&mut self, sr: f32, max_block: usize) -> u32 {
        self.shared.sample_rate.store(sr.to_bits(), Ordering::Relaxed);
        let cap = max_block.max(1);
        self.in_l = vec![0.0; cap];
        self.in_r = vec![0.0; cap];

        let spec = self.params.firmware.lock().map(|g| g.clone()).unwrap_or_else(|_| DEFAULT_FIRMWARE.into());
        // A firmware still waiting was made for the old sample rate.
        if let Ok(mut inc) = self.shared.incoming.lock() {
            *inc = None;
        }
        let fx = openstomp_host::load(&spec, sr)
            .or_else(|e| {
                self.shared.set_status(format!("load failed, playing {DEFAULT_FIRMWARE} instead: {e}"));
                openstomp_host::load(DEFAULT_FIRMWARE, sr)
            })
            .expect("built-in firmware always loads");
        if let Ok(mut m) = self.shared.meta.lock() {
            *m = Some(fx.meta().clone());
        }
        let cfg = PedalConfig { sample_rate: sr, align_bypass: true, ..PedalConfig::default() };
        let pedal = Pedal::new(fx, cfg);
        let latency = pedal.latency_samples() as u32;
        self.shared.latency_samples.store(latency, Ordering::Relaxed);
        self.pedal = Some(pedal);
        latency
    }

    pub fn reset(&mut self) {
        self.prev_fsw2 = false;
    }

    pub fn process(&mut self, buffer: &mut Buffer) -> ProcessStatus {
        let channels = buffer.as_slice();
        if channels.len() < 2 {
            return ProcessStatus::Normal;
        }
        let (a, b) = channels.split_at_mut(1);
        self.render(&mut *a[0], &mut *b[0]);
        ProcessStatus::Normal
    }

    /// One block, in place.
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let Some(pedal) = self.pedal.as_mut() else { return };

        // Hand the previous firmware back to the GUI thread to free it.
        if let Some(old) = self.pending_old.take() {
            match self.shared.outgoing.try_lock() {
                Ok(mut o) => o.push(old),
                Err(_) => self.pending_old = Some(old),
            }
        }
        // Take a newly loaded firmware, if any (never blocks).
        if self.pending_old.is_none() {
            if let Ok(mut inc) = self.shared.incoming.try_lock() {
                if let Some(new) = inc.take() {
                    self.pending_old = Some(pedal.replace_effect(new));
                }
            }
        }

        let p = &self.params;
        pedal.set_knob(0, p.knob1.value());
        pedal.set_knob(1, p.knob2.value());
        pedal.set_knob(2, p.knob3.value());
        pedal.set_knob(3, p.knob4.value());
        pedal.set_expression(if p.expression_connected.value() { Some(p.expression.value()) } else { None });
        pedal.set_right_input_connected(p.right_input.value());
        pedal.set_engaged(p.engaged.value());
        pedal.set_input_gain_db(p.input_pad_db.value());
        let fsw2 = p.fsw2.value();
        if fsw2 && !self.prev_fsw2 {
            pedal.press(1);
        }
        if !fsw2 && self.prev_fsw2 {
            pedal.release(1);
        }
        self.prev_fsw2 = fsw2;

        let n = left.len().min(right.len()).min(self.in_l.len());
        self.in_l[..n].copy_from_slice(&left[..n]);
        self.in_r[..n].copy_from_slice(&right[..n]);
        pedal.process(&self.in_l[..n], &self.in_r[..n], &mut left[..n], &mut right[..n]);

        if self.params.editor_state.is_open() {
            let every = (self.shared.sample_rate() / 60.0).max(1.0) as u32;
            let hears_right = self.params.right_input.value();
            for i in 0..n {
                let input = self.in_l[i].abs().max(if hears_right { self.in_r[i].abs() } else { 0.0 });
                let (a, b, count) = self.levels;
                self.levels = (a.max(input), b.max(left[i].abs()).max(right[i].abs()), count + 1);
                if self.levels.2 >= every {
                    self.shared.scope.push(self.levels.0, self.levels.1);
                    self.levels = (0.0, 0.0, 0);
                }
            }
        }

        self.shared.poisoned.store(pedal.effect().poisoned(), Ordering::Relaxed);
        let cpu = pedal.cpu();
        self.shared.cpu_bits.store(cpu.device_estimate.to_bits(), Ordering::Relaxed);
        self.shared.allocs.store(pedal.effect().rt_allocs() as u32, Ordering::Relaxed);
    }
}

/// Re-export so format crates and [`impl_plugin!`] use the exact same nih-plug.
pub use nih_plug as nih;

/// Define the format-specific plugin type `$ty`. Call once per format crate, then add that
/// format's trait impl (`ClapPlugin` or `Vst3Plugin`) for `$ty`.
#[macro_export]
macro_rules! impl_plugin {
    ($ty:ident) => {
        pub struct $ty {
            core: $crate::Core,
        }

        impl ::core::default::Default for $ty {
            fn default() -> Self {
                $ty { core: $crate::Core::default() }
            }
        }

        impl $crate::nih::prelude::Plugin for $ty {
            const NAME: &'static str = "OpenStomp Emulator";
            const VENDOR: &'static str = "OpenStomp";
            const URL: &'static str = "https://github.com/mtyas/openstomp";
            const EMAIL: &'static str = "";
            const VERSION: &'static str = env!("CARGO_PKG_VERSION");

            const AUDIO_IO_LAYOUTS: &'static [$crate::nih::prelude::AudioIOLayout] =
                &[$crate::nih::prelude::AudioIOLayout {
                    main_input_channels: ::core::num::NonZeroU32::new(2),
                    main_output_channels: ::core::num::NonZeroU32::new(2),
                    ..$crate::nih::prelude::AudioIOLayout::const_default()
                }];
            const MIDI_INPUT: $crate::nih::prelude::MidiConfig = $crate::nih::prelude::MidiConfig::None;
            const MIDI_OUTPUT: $crate::nih::prelude::MidiConfig = $crate::nih::prelude::MidiConfig::None;

            type SysExMessage = ();
            type BackgroundTask = ();

            fn params(&self) -> ::std::sync::Arc<dyn $crate::nih::prelude::Params> {
                self.core.params()
            }

            fn editor(
                &mut self,
                _async_executor: $crate::nih::prelude::AsyncExecutor<Self>,
            ) -> ::core::option::Option<::std::boxed::Box<dyn $crate::nih::prelude::Editor>> {
                self.core.editor()
            }

            fn initialize(
                &mut self,
                _layout: &$crate::nih::prelude::AudioIOLayout,
                config: &$crate::nih::prelude::BufferConfig,
                context: &mut impl $crate::nih::prelude::InitContext<Self>,
            ) -> bool {
                self.core.initialize::<Self>(config, context)
            }

            fn reset(&mut self) {
                self.core.reset()
            }

            fn process(
                &mut self,
                buffer: &mut $crate::nih::prelude::Buffer,
                _aux: &mut $crate::nih::prelude::AuxiliaryBuffers,
                _context: &mut impl $crate::nih::prelude::ProcessContext<Self>,
            ) -> $crate::nih::prelude::ProcessStatus {
                self.core.process(buffer)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn core_with(params: PedalParams, firmware: &str) -> Core {
        *params.firmware.lock().unwrap() = firmware.to_string();
        let mut core = Core { params: Arc::new(params), ..Core::default() };
        core.start(RATE, 512);
        core
    }

    fn sine(from: usize, n: usize) -> Vec<f32> {
        (from..from + n).map(|i| 0.4 * (i as f32 * 0.05).sin()).collect()
    }

    /// Plays `blocks` of `size` samples of a sine and returns the left output.
    fn play(core: &mut Core, blocks: usize, size: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for b in 0..blocks {
            let mut l = sine(b * size, size);
            let mut r = l.clone();
            core.render(&mut l, &mut r);
            out.extend(l);
        }
        out
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |a, v| a.max(v.abs()))
    }

    #[test]
    fn every_builtin_makes_sound_at_every_rate_and_block_size() {
        for id in openstomp_host::builtin_ids() {
            for rate in [44_100.0, 96_000.0, 192_000.0] {
                let mut core = core_with(PedalParams::default(), id);
                core.start(rate, 512);
                for size in [1, 31, 512] {
                    let out = play(&mut core, 8192 / size, size);
                    assert!(out.iter().all(|v| v.is_finite()), "{id} at {rate}");
                    assert!(peak(&out[4096..]) > 0.01, "{id} at {rate} is silent");
                }
            }
        }
    }

    #[test]
    fn latency_is_true_and_survives_a_firmware_swap() {
        let mut core = core_with(PedalParams::default(), "passthrough");
        let latency = core.start(RATE, 512) as usize;
        let input = sine(0, 512);
        let (mut l, mut r) = (input.clone(), input.clone());
        core.render(&mut l, &mut r);
        for i in latency..512 {
            assert!((l[i] - input[i - latency]).abs() < 1e-5, "sample {i}");
        }
        for id in openstomp_host::builtin_ids() {
            assert!(core.shared.load(id));
            play(&mut core, 2, 512);
            core.shared.drain_outgoing();
            assert_eq!(core.pedal.as_ref().unwrap().latency_samples(), latency, "{id}");
        }
    }

    #[test]
    fn bypass_keeps_the_same_latency() {
        let params = PedalParams { engaged: BoolParam::new("Footswitch 1 (effect on)", false), ..PedalParams::default() };
        let mut core = core_with(params, "overdrive");
        let out = play(&mut core, 8, 512);
        let latency = core.pedal.as_ref().unwrap().latency_samples();
        let input = sine(0, out.len());
        for i in 1000..out.len() {
            assert!((out[i] - input[i - latency]).abs() < 1e-6, "sample {i}");
        }
    }

    #[test]
    fn input_pad_lowers_the_level() {
        let pad = FloatParam::new("Input pad", -20.0, FloatRange::Linear { min: -20.0, max: 0.0 });
        let mut plain = core_with(PedalParams::default(), "passthrough");
        let mut padded = core_with(PedalParams { input_pad_db: pad, ..PedalParams::default() }, "passthrough");
        let ratio = peak(&play(&mut padded, 8, 512)) / peak(&play(&mut plain, 8, 512));
        assert!((ratio - 0.1).abs() < 0.001, "{ratio}");
    }

    #[test]
    fn missing_firmware_falls_back_to_the_default() {
        let mut core = core_with(PedalParams::default(), "/no/such/firmware.so");
        assert!(peak(&play(&mut core, 8, 512)) > 0.01);
        assert_eq!(core.shared.meta.lock().unwrap().as_ref().unwrap().id, DEFAULT_FIRMWARE);
        assert!(core.shared.status.lock().unwrap().contains("load failed"));
    }

    #[test]
    fn firmware_can_be_swapped_while_playing() {
        let mut core = core_with(PedalParams::default(), "passthrough");
        play(&mut core, 4, 64);
        assert!(core.shared.load("tremolo"));
        assert!(!core.shared.load("nonsense"));
        play(&mut core, 4, 64);
        assert_eq!(core.pedal.as_ref().unwrap().effect().meta().id, "tremolo");
        assert_eq!(core.shared.outgoing.lock().unwrap().len(), 1);
        core.shared.drain_outgoing();
        assert!(core.shared.outgoing.lock().unwrap().is_empty());
    }

    #[test]
    fn the_picture_keeps_the_latest_levels_in_order() {
        let scope = Scope::new();
        for i in 0..SCOPE_LEN + 10 {
            scope.push(i as f32, -(i as f32));
        }
        assert_eq!(scope.get(0), (10.0, -10.0));
        assert_eq!(scope.get(SCOPE_LEN - 1), ((SCOPE_LEN + 9) as f32, -((SCOPE_LEN + 9) as f32)));
    }

    #[test]
    fn the_window_knows_which_knobs_the_expression_pedal_replaces() {
        let replaced = |id: &str| -> Vec<usize> {
            let metas = openstomp_host::builtin_metas();
            let meta = metas.iter().find(|m| m.id == id).expect("built in");
            (0..4).filter(|&i| window::pedal_replaces(meta, i)).collect()
        };
        assert_eq!(replaced("echo"), [3]);
        assert_eq!(replaced("tremolo"), [0]);
        assert_eq!(replaced("wah"), [0]);
        assert!(replaced("overdrive").is_empty());
    }

    #[test]
    fn values_read_and_type_as_percent_and_db() {
        let p = PedalParams::default();
        assert_eq!(p.knob1.normalized_value_to_string(0.5, true), "50 %");
        assert_eq!(p.knob1.string_to_normalized_value("25"), Some(0.25));
        assert_eq!(p.knob1.string_to_normalized_value("25 %"), Some(0.25));
        assert_eq!(p.input_pad_db.string_to_normalized_value("-10 dB"), Some(0.5));
    }
}
