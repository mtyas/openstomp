use openstomp_sim::check::check;
use openstomp_sim::scenario::{render, Action, Scenario};
use openstomp_sim::stimulus::Stimulus;
use openstomp_sim::{Pedal, PedalConfig};

fn pedal(id: &str) -> Pedal {
    Pedal::new(openstomp_host::create_builtin(id, 48_000.0).unwrap(), PedalConfig::default())
}

fn ramp(n: usize) -> Vec<f32> {
    (0..n).map(|i| ((i as f32 * 0.001).sin()) * 0.5).collect()
}

#[test]
fn latency_is_block_plus_codec_delay() {
    let p = pedal("passthrough");
    let cfg = p.config();
    assert_eq!(p.latency_samples(), cfg.block_size + cfg.codec_delay_samples);
}

#[test]
fn engaged_passthrough_is_input_delayed_by_latency() {
    let mut p = pedal("passthrough");
    let lat = p.latency_samples();
    let x = ramp(4800);
    let (l, _) = render(&mut p, &x, &x, &Scenario::default());
    for i in lat..x.len() {
        assert!((l[i] - x[i - lat]).abs() < 1e-6, "sample {i}");
    }
}

#[test]
fn bypass_is_bit_exact_after_the_relay_fade() {
    let mut p = pedal("overdrive");
    let x = ramp(9600);
    let mut sc = Scenario::default();
    sc.push(0.0, Action::Press { fsw: 1 }); // footswitch 1 = bypass
    let (l, r) = render(&mut p, &x, &x, &sc);
    assert!(!p.engaged());
    // 5 ms fade = 240 samples; after that the analog path is exact.
    for i in 400..x.len() {
        assert_eq!(l[i], x[i]);
        assert_eq!(r[i], x[i]);
    }
}

#[test]
fn dac_clips_at_full_scale() {
    let mut p = pedal("passthrough");
    let x = vec![2.0f32; 4800];
    let (l, _) = render(&mut p, &x, &x, &Scenario::default());
    assert!(l.iter().all(|v| v.abs() <= 1.0));
    assert_eq!(l[4000], 1.0);
}

#[test]
fn unplugged_right_input_is_normalled_from_left() {
    let mut p = pedal("passthrough");
    let x = ramp(4800);
    let silent = vec![0.0f32; 4800];
    let mut sc = Scenario::default();
    sc.push(0.0, Action::RightInput { connected: false });
    let (l, r) = render(&mut p, &x, &silent, &sc);
    assert_eq!(l, r);
}

#[test]
fn scenario_json_roundtrip() {
    let json = r#"{"events":[
        {"t":0.5,"action":"knob","index":1,"value":0.8},
        {"t":1.0,"action":"press","fsw":2},
        {"t":2.0,"action":"expression","value":null}]}"#;
    let sc = Scenario::from_json(json).unwrap();
    assert_eq!(sc.events.len(), 3);
    assert_eq!(sc.events[0].action, Action::Knob { index: 1, value: 0.8 });
    assert_eq!(sc.events[2].action, Action::Expression { value: None });
}

#[test]
fn every_builtin_passes_all_checks_without_failures() {
    let cfg = PedalConfig::default();
    for id in openstomp_host::builtin_ids() {
        let factory = |sr: f32| openstomp_host::load(id, sr);
        let report = check(id, &factory, &cfg);
        assert_eq!(report.failures, 0, "{id}: {:#?}", report.checks.iter().filter(|c| c.detail.len() > 0 && format!("{:?}", c.status) == "Fail").collect::<Vec<_>>());
    }
}

#[test]
fn tap_tempo_changes_echo_time() {
    // Two taps 0.25 s apart => repeats 0.25 s after an impulse (within a few ms).
    let mut p = pedal("echo");
    let sr = 48_000.0;
    let mut sc = Scenario::default();
    sc.push(0.0, Action::Knob { index: 3, value: 1.0 }); // mix
    sc.push(0.0, Action::Knob { index: 1, value: 0.0 }); // no feedback
    sc.push(0.10, Action::Press { fsw: 2 });
    sc.push(0.15, Action::Release { fsw: 2 });
    sc.push(0.35, Action::Press { fsw: 2 });
    sc.push(0.40, Action::Release { fsw: 2 });
    let mut input = Stimulus::Silence.generate(2.0, sr);
    input[(1.0 * sr) as usize] = 0.5;
    let (l, _) = render(&mut p, &input, &input, &sc);
    let lat = p.latency_samples();
    let start = (1.0 * sr) as usize + lat + 100;
    let (peak_i, _) = l[start..start + (0.6 * sr) as usize]
        .iter()
        .enumerate()
        .fold((0, 0.0f32), |a, (i, v)| if v.abs() > a.1 { (i, v.abs()) } else { a });
    let delay_s = (peak_i + 100) as f32 / sr;
    assert!((delay_s - 0.25).abs() < 0.02, "echo came after {delay_s}s");
}

/// Level of one frequency, with a Hann window.
fn tone_level(x: &[f32], freq: f64, sr: f64) -> f64 {
    let (mut s, mut c, mut w) = (0.0f64, 0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        let phase = std::f64::consts::TAU * freq * i as f64 / sr;
        s += h * *v as f64 * phase.sin();
        c += h * *v as f64 * phase.cos();
        w += h;
    }
    2.0 * (s * s + c * c).sqrt() / w
}

#[test]
fn overdrive_does_not_alias_audibly_at_full_drive() {
    let sr = 48_000.0;
    let freq = 4321.0;
    let mut p = pedal("overdrive");
    let mut sc = Scenario::default();
    sc.push(0.0, Action::Knob { index: 0, value: 1.0 });
    sc.push(0.0, Action::Knob { index: 1, value: 1.0 });
    sc.push(0.0, Action::Knob { index: 3, value: 1.0 });
    sc.push(0.0, Action::Expression { value: Some(1.0) });
    let x: Vec<f32> = (0..48_000).map(|i| 0.5 * (std::f64::consts::TAU * freq * i as f64 / sr).sin() as f32).collect();
    let (l, _) = render(&mut p, &x, &x, &sc);
    let tail = &l[24_000..];
    let fundamental = tone_level(tail, freq, sr);
    // Every overtone above 24 kHz, at the place it would fold back to.
    let mut folded = 0.0;
    for h in 6..200 {
        let f = (h as f64 * freq) % sr;
        let f = if f > sr / 2.0 { sr - f } else { f };
        if f > 20.0 && f < 18_000.0 {
            folded += tone_level(tail, f, sr).powi(2);
        }
    }
    let db = 10.0 * (folded / (fundamental * fundamental)).log10();
    assert!(db < -38.0, "folded overtones at {db:.1} dB");
}

#[test]
fn echo_reaches_its_full_time_at_every_sample_rate() {
    for sr in [44_100.0f32, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let cfg = PedalConfig { sample_rate: sr, ..PedalConfig::default() };
        let mut p = Pedal::new(openstomp_host::create_builtin("echo", sr).unwrap(), cfg);
        let mut sc = Scenario::default();
        sc.push(0.0, Action::Knob { index: 0, value: 1.0 }); // 0.65 s
        sc.push(0.0, Action::Knob { index: 1, value: 0.0 });
        sc.push(0.0, Action::Knob { index: 3, value: 1.0 });
        let n = (3.0 * sr) as usize;
        let click = (2.0 * sr) as usize; // after the time has settled
        let mut x = vec![0.0f32; n];
        for v in x[click..click + (0.002 * sr) as usize].iter_mut() {
            *v = 0.5;
        }
        let (l, _) = render(&mut p, &x, &x, &sc);
        let from = click + (0.1 * sr) as usize;
        let (at, level) = l[from..].iter().enumerate().fold((0, 0.0f32), |a, (i, v)| if v.abs() > a.1 { (i, v.abs()) } else { a });
        let secs = (from + at - click - p.latency_samples()) as f32 / sr;
        assert!(level > 0.2, "{sr} Hz: echo level {level}");
        assert!((secs - 0.65).abs() < 0.005, "{sr} Hz: echo after {secs} s");
    }
}

#[test]
fn bypass_can_be_lined_up_with_the_effect() {
    let cfg = PedalConfig { align_bypass: true, ..PedalConfig::default() };
    let mut p = Pedal::new(openstomp_host::create_builtin("passthrough", 48_000.0).unwrap(), cfg);
    let lat = p.latency_samples();
    let x = ramp(9600);
    let mut sc = Scenario::default();
    sc.push(0.05, Action::Press { fsw: 1 });
    sc.push(0.12, Action::Press { fsw: 1 });
    let (l, _) = render(&mut p, &x, &x, &sc);
    for i in lat..x.len() {
        assert!((l[i] - x[i - lat]).abs() < 1e-6, "sample {i}");
    }
}
