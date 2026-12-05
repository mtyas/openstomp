//! `openstomp check`: an automated review of a firmware. Designed to be run in a loop by a person or
//! an AI agent: every check has a stable name, a status and a one-line explanation.

use crate::analysis::Metrics;
use crate::scenario::{render, Action, Scenario};
use crate::stimulus::{Lcg, Stimulus};
use crate::{Pedal, PedalConfig};
use openstomp_host::DynEffect;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckResult {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub firmware: String,
    pub passed: usize,
    pub warnings: usize,
    pub failures: usize,
    pub checks: Vec<CheckResult>,
}

/// Rough budgets. All are ESTIMATES for planning, not measured limits of the real hardware.
pub const SRAM_COMFORT_BYTES: usize = 256 * 1024;
pub const PSRAM_LIMIT_BYTES: usize = 6 * 1024 * 1024;

type Factory<'a> = &'a dyn Fn(f32) -> Result<Box<dyn DynEffect>, String>;

fn push(v: &mut Vec<CheckResult>, name: &'static str, status: Status, detail: impl Into<String>) {
    v.push(CheckResult { name, status, detail: detail.into() });
}

fn run(factory: Factory, cfg: &PedalConfig, stim: Stimulus, secs: f32, sc: &Scenario) -> Result<(Metrics, Vec<f32>, Vec<f32>, Pedal), String> {
    let fx = factory(cfg.sample_rate)?;
    let mut pedal = Pedal::new(fx, cfg.clone());
    let input = stim.generate(secs, cfg.sample_rate);
    let (l, r) = render(&mut pedal, &input, &input, sc);
    let m = Metrics::measure(&l, &r, cfg.sample_rate);
    Ok((m, l, r, pedal))
}

fn set_all(sc: &mut Scenario, t: f64, knobs: [f32; 4], expr: Option<f32>) {
    for (i, v) in knobs.iter().enumerate() {
        sc.push(t, Action::Knob { index: i, value: *v });
    }
    sc.push(t, Action::Expression { value: expr });
}

pub fn check(label: &str, factory: Factory, cfg: &PedalConfig) -> Report {
    let mut res: Vec<CheckResult> = Vec::new();
    let empty = Scenario::default();

    // 1. loads + metadata
    match factory(cfg.sample_rate) {
        Err(e) => {
            push(&mut res, "loads", Status::Fail, e);
            return finish(label, res);
        }
        Ok(fx) => {
            let m = fx.meta();
            let mut problems = Vec::new();
            if m.id.is_empty() || !m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                problems.push("id must be lowercase letters, digits and '-'");
            }
            if m.name.is_empty() {
                problems.push("name is empty");
            }
            if m.description.len() < 20 {
                problems.push("description should explain what the controls do");
            }
            if m.knobs.len() != 4 {
                problems.push("need exactly 4 knob labels (use \"\" for unused)");
            }
            if problems.is_empty() {
                push(&mut res, "metadata", Status::Pass, format!("{} v{} by {}", m.name, m.version, m.author));
            } else {
                push(&mut res, "metadata", Status::Warn, problems.join("; "));
            }
            let used: Vec<&str> = m.knobs.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect();
            push(&mut res, "loads", Status::Pass, format!("{} knobs labelled: {}", used.len(), used.join(", ")));
        }
    }

    // 2. silence in -> silence out
    match run(factory, cfg, Stimulus::Silence, 1.0, &empty) {
        Ok((m, ..)) => {
            if m.nan_count + m.inf_count > 0 {
                push(&mut res, "silence", Status::Fail, "NaN/Inf from silent input");
            } else if m.peak_dbfs > -80.0 {
                push(&mut res, "silence", Status::Warn, format!("silent input gives {:.1} dBFS output (hiss/oscillation/DC?)", m.peak_dbfs));
            } else {
                push(&mut res, "silence", Status::Pass, "silent in, silent out");
            }
        }
        Err(e) => push(&mut res, "silence", Status::Fail, e),
    }

    // 3. finite output across extreme and random controls
    {
        let mut sc = Scenario::default();
        let mut t = 0.0;
        let extremes: [[f32; 4]; 6] = [[0.0; 4], [1.0; 4], [0.0, 1.0, 0.0, 1.0], [1.0, 0.0, 1.0, 0.0], [0.5; 4], [1.0, 1.0, 1.0, 0.0]];
        for e in extremes {
            for expr in [None, Some(0.0), Some(1.0)] {
                set_all(&mut sc, t, e, expr);
                t += 0.25;
            }
        }
        let mut rng = Lcg::new(7);
        for _ in 0..24 {
            let k = [0, 1, 2, 3].map(|_| 0.5 + 0.5 * rng.next_f32());
            set_all(&mut sc, t, k, if rng.next_f32() > 0.0 { Some(0.5 + 0.5 * rng.next_f32()) } else { None });
            for fsw in [1, 2] {
                if rng.next_f32() > 0.5 {
                    sc.push(t, Action::Press { fsw });
                    sc.push(t + 0.05, Action::Release { fsw });
                }
            }
            t += 0.25;
        }
        let secs = t as f32 + 1.0;
        match run(factory, cfg, Stimulus::Chord, secs, &sc) {
            Ok((m, _, _, p)) => {
                if m.nan_count + m.inf_count > 0 {
                    push(&mut res, "finite_output", Status::Fail, format!("{} NaN/Inf samples with extreme or random controls", m.nan_count + m.inf_count));
                } else if p.effect().poisoned() {
                    push(&mut res, "finite_output", Status::Fail, "firmware panicked and was muted");
                } else {
                    push(&mut res, "finite_output", Status::Pass, format!("{} control changes, peak {:.1} dBFS", sc.events.len(), m.peak_dbfs));
                }
                if m.peak > 4.0 {
                    push(&mut res, "stable_gain", Status::Fail, format!("output reached {:.1} dBFS: likely unstable feedback", m.peak_dbfs));
                } else if m.peak >= 1.0 {
                    push(&mut res, "headroom_extremes", Status::Warn, format!("peaks {:.1} dBFS with extreme settings (clips at the DAC)", m.peak_dbfs));
                } else {
                    push(&mut res, "headroom_extremes", Status::Pass, format!("peak {:.1} dBFS with extreme settings", m.peak_dbfs));
                }
            }
            Err(e) => push(&mut res, "finite_output", Status::Fail, e),
        }
    }

    // 4. default level sanity
    match run(factory, cfg, Stimulus::Chord, 4.0, &empty) {
        Ok((m, _, _, p)) => {
            if m.peak_dbfs > 0.0 {
                push(&mut res, "default_level", Status::Warn, format!("default settings clip ({:.1} dBFS)", m.peak_dbfs));
            } else if m.rms_dbfs < -60.0 {
                push(&mut res, "default_level", Status::Warn, format!("default settings are almost silent ({:.1} dBFS RMS)", m.rms_dbfs));
            } else {
                push(&mut res, "default_level", Status::Pass, format!("peak {:.1} dBFS, RMS {:.1} dBFS", m.peak_dbfs, m.rms_dbfs));
            }
            if m.dc_offset.abs() > 0.01 {
                push(&mut res, "dc_offset", Status::Warn, format!("DC offset {:.3}", m.dc_offset));
            } else {
                push(&mut res, "dc_offset", Status::Pass, format!("DC offset {:.4}", m.dc_offset));
            }

            // 5. real-time allocations
            let allocs = p.effect().rt_allocs();
            if allocs == 0 {
                push(&mut res, "realtime_alloc", Status::Pass, "no heap use inside process()");
            } else {
                push(&mut res, "realtime_alloc", Status::Fail, format!("{allocs} heap operations inside process(): remove Vec/Box/String/format!/println! from the audio path"));
            }

            // 6. memory
            let bytes = p.effect().meta().state_bytes;
            let kib = bytes as f32 / 1024.0;
            if bytes > PSRAM_LIMIT_BYTES {
                push(&mut res, "memory", Status::Fail, format!("state is {kib:.0} KiB; the plan budgets about {} KiB of PSRAM", PSRAM_LIMIT_BYTES / 1024));
            } else if bytes > SRAM_COMFORT_BYTES {
                push(&mut res, "memory", Status::Warn, format!("state is {kib:.0} KiB: needs PSRAM (internal RAM comfort is about {} KiB)", SRAM_COMFORT_BYTES / 1024));
            } else {
                push(&mut res, "memory", Status::Pass, format!("state is {kib:.1} KiB"));
            }

            // 7. CPU
            let c = p.cpu();
            let est = c.device_estimate;
            let detail = format!(
                "host {:.2}% of one core; ~{:.0}% on the device at the assumed {}x slow-down (a guess, not a measurement)",
                c.host_load * 100.0,
                est * 100.0,
                p.config().device_slowdown
            );
            let st = if est > 1.0 { Status::Fail } else if est > 0.5 { Status::Warn } else { Status::Pass };
            push(&mut res, "cpu_estimate", st, detail);
        }
        Err(e) => push(&mut res, "default_level", Status::Fail, e),
    }

    // 8. block size independence
    {
        let mut outs: Vec<(usize, Vec<f32>)> = Vec::new();
        let mut ok = true;
        let mut panicked = Vec::new();
        for bs in [1usize, 7, 32, 64, 256] {
            let mut c = cfg.clone();
            c.block_size = bs;
            match run(factory, &c, Stimulus::Chord, 2.0, &empty) {
                Ok((_, l, _, p)) => {
                    if p.effect().poisoned() {
                        panicked.push(bs.to_string());
                    }
                    outs.push((bs, l));
                }
                Err(_) => ok = false,
            }
        }
        if !panicked.is_empty() {
            push(&mut res, "no_panic", Status::Fail, format!("process() panicked with block size(s) {} (check indexing and slice lengths, never assume block == 32)", panicked.join(", ")));
        }
        if !ok || outs.is_empty() {
            push(&mut res, "block_sizes", Status::Fail, "could not run with all block sizes");
        } else {
            // Latency differs with block size in the sim, so compare after removing it by aligning on the fixed part.
            let reference = outs.iter().find(|(b, _)| *b == 32).map(|(_, l)| l.clone()).unwrap_or_default();
            let mut worst = f32::MIN;
            let mut worst_bs = 0;
            for (bs, l) in &outs {
                if *bs == 32 {
                    continue;
                }
                let shift = (*bs as isize) - 32;
                let mut num = 0.0f64;
                let mut den = 0.0f64;
                for i in 0..l.len() {
                    let j = i as isize - shift;
                    if j < 0 || j as usize >= reference.len() {
                        continue;
                    }
                    let d = (l[i] - reference[j as usize]) as f64;
                    num += d * d;
                    den += (reference[j as usize] as f64).powi(2);
                }
                let rel = 10.0 * ((num / den.max(1e-12)).max(1e-12)).log10() as f32;
                if rel > worst {
                    worst = rel;
                    worst_bs = *bs;
                }
            }
            if worst > -40.0 {
                push(&mut res, "block_sizes", Status::Warn, format!("output depends on block size (difference {worst:.0} dB at block {worst_bs}). Update controls per sample or smooth them; do not assume 32 frames"));
            } else {
                push(&mut res, "block_sizes", Status::Pass, format!("blocks of 1, 7, 32, 64, 256 agree (worst difference {worst:.0} dB)"));
            }
        }
    }

    // 9. other sample rates
    {
        let mut bad = Vec::new();
        for sr in [44_100.0f32, 96_000.0] {
            let mut c = cfg.clone();
            c.sample_rate = sr;
            match run(factory, &c, Stimulus::Chord, 1.5, &empty) {
                Ok((m, ..)) => {
                    if m.nan_count + m.inf_count > 0 || m.peak > 4.0 {
                        bad.push(format!("{sr:.0} Hz unstable"));
                    }
                }
                Err(e) => bad.push(e),
            }
        }
        if bad.is_empty() {
            push(&mut res, "sample_rates", Status::Pass, "stable at 44.1 kHz and 96 kHz (use ctx.sample_rate, not constants)");
        } else {
            push(&mut res, "sample_rates", Status::Warn, bad.join("; "));
        }
    }

    // 10. mono input behaviour (right jack unplugged)
    {
        let mut sc = Scenario::default();
        sc.push(0.0, Action::RightInput { connected: false });
        match run(factory, cfg, Stimulus::Chord, 2.0, &sc) {
            Ok((m, ..)) if m.nan_count + m.inf_count == 0 => push(&mut res, "mono_input", Status::Pass, "works with only the left input connected"),
            Ok(_) => push(&mut res, "mono_input", Status::Fail, "NaN/Inf with a mono input"),
            Err(e) => push(&mut res, "mono_input", Status::Fail, e),
        }
    }

    // 11. footswitch 1 bypass is clean
    {
        let mut sc = Scenario::default();
        sc.push(0.5, Action::Press { fsw: 1 });
        sc.push(1.5, Action::Press { fsw: 1 });
        match run(factory, cfg, Stimulus::Sine, 2.5, &sc) {
            Ok((m, l, ..)) => {
                let mut max_step = 0.0f32;
                for w in l.windows(2) {
                    max_step = max_step.max((w[1] - w[0]).abs());
                }
                if m.nan_count > 0 {
                    push(&mut res, "bypass_switching", Status::Fail, "NaN around bypass switching");
                } else if max_step > 0.25 {
                    push(&mut res, "bypass_switching", Status::Warn, format!("sample-to-sample jump of {max_step:.2} around bypass switching (click)"));
                } else {
                    push(&mut res, "bypass_switching", Status::Pass, format!("largest sample step {max_step:.3}"));
                }
            }
            Err(e) => push(&mut res, "bypass_switching", Status::Fail, e),
        }
    }

    finish(label, res)
}

fn finish(label: &str, checks: Vec<CheckResult>) -> Report {
    let count = |s: Status| checks.iter().filter(|c| c.status == s).count();
    Report {
        firmware: label.to_string(),
        passed: count(Status::Pass),
        warnings: count(Status::Warn),
        failures: count(Status::Fail),
        checks,
    }
}
