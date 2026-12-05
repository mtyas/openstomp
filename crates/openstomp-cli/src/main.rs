//! `openstomp`: command line for the OpenStomp emulator. Every command can print JSON (`--json`) so
//! scripts and AI agents can read the results.

use clap::{Args, Parser, Subcommand};
use openstomp_sim::analysis::Metrics;
use openstomp_sim::check::{check, Status};
use openstomp_sim::scenario::{render, Action, Scenario};
use openstomp_sim::stimulus::Stimulus;
use openstomp_sim::{wav, Pedal, PedalConfig};
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

// Counts heap use inside firmware `process` calls (see `openstomp check`).
#[global_allocator]
static ALLOC: openstomp_sdk::rt::RtAlloc = openstomp_sdk::rt::RtAlloc;

#[derive(Parser)]
#[command(name = "openstomp", version, about = "OpenStomp pedal emulator and firmware toolkit")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the built-in reference firmwares.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show a firmware's description, knob labels and memory use.
    Describe {
        #[command(flatten)]
        fw: FwArg,
        #[arg(long)]
        json: bool,
    },
    /// Run audio through a firmware and report what came out.
    Run(RunArgs),
    /// Automated review: stability, real-time rules, memory, CPU estimate, bypass, block sizes.
    Check {
        #[command(flatten)]
        fw: FwArg,
        #[command(flatten)]
        hw: HwArgs,
        #[arg(long)]
        json: bool,
    },
    /// Create a new firmware crate from the template.
    New {
        /// Crate name, e.g. my-fuzz
        name: String,
        /// Where to create it (default: ./<name>)
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Path to the openstomp-sdk crate (default: the one this binary was built from)
        #[arg(long)]
        sdk_path: Option<PathBuf>,
    },
}

#[derive(Args, Clone)]
struct FwArg {
    /// Built-in id (see `openstomp list`)
    #[arg(long, conflicts_with = "firmware")]
    effect: Option<String>,
    /// Path to a firmware library (.dll / .so / .dylib)
    #[arg(long)]
    firmware: Option<PathBuf>,
}

impl FwArg {
    fn spec(&self) -> Result<String, String> {
        match (&self.effect, &self.firmware) {
            (Some(e), None) => Ok(e.clone()),
            (None, Some(p)) => Ok(p.to_string_lossy().into_owned()),
            _ => Err("give --effect <id> or --firmware <path>".into()),
        }
    }
}

#[derive(Args, Clone)]
struct HwArgs {
    #[arg(long, default_value_t = 48_000.0)]
    sample_rate: f32,
    /// Frames per firmware call (the device is expected to use 32 or 64)
    #[arg(long, default_value_t = 32)]
    block: usize,
    /// Input level pad in dB
    #[arg(long, default_value_t = 0.0)]
    input_gain_db: f32,
    /// Assumed device-vs-desktop CPU slow-down for the CPU estimate (a placeholder until measured)
    #[arg(long, default_value_t = 15.0)]
    device_slowdown: f32,
}

impl HwArgs {
    fn config(&self) -> PedalConfig {
        PedalConfig {
            sample_rate: self.sample_rate,
            block_size: self.block.clamp(1, openstomp_sdk::MAX_BLOCK),
            input_gain_db: self.input_gain_db,
            device_slowdown: self.device_slowdown,
            ..PedalConfig::default()
        }
    }
}

#[derive(Args)]
struct RunArgs {
    #[command(flatten)]
    fw: FwArg,
    #[command(flatten)]
    hw: HwArgs,
    /// Input WAV file. Without it a built-in stimulus is used.
    #[arg(long, short = 'i')]
    input: Option<PathBuf>,
    /// pluck | chord | sine | noise | impulse | silence
    #[arg(long, default_value = "chord")]
    stimulus: String,
    /// Length of the built-in stimulus in seconds
    #[arg(long, default_value_t = 6.0)]
    seconds: f32,
    /// Write the result as a stereo 32-bit float WAV
    #[arg(long, short = 'o')]
    output: Option<PathBuf>,
    /// Set a knob at t=0: INDEX=VALUE, index 1..4, value 0..1 (repeatable)
    #[arg(long = "knob", value_name = "N=V")]
    knobs: Vec<String>,
    /// Plug in an expression pedal at this position (0..1)
    #[arg(long, value_name = "0..1")]
    expr: Option<f32>,
    /// Footswitch press at time: FSW@SECONDS, fsw 1 (bypass) or 2 (firmware) (repeatable)
    #[arg(long = "press", value_name = "FSW@S")]
    presses: Vec<String>,
    /// Start bypassed
    #[arg(long)]
    bypassed: bool,
    /// JSON file with timed events (see docs/SDK.md)
    #[arg(long)]
    scenario: Option<PathBuf>,
    /// Print metrics as JSON
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    // Firmware effects can have large state; build and run everything on a big stack.
    let handle = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(real_main)
        .expect("spawn main thread");
    match handle.join() {
        Ok(code) => code,
        Err(_) => ExitCode::from(101),
    }
}

fn real_main() -> ExitCode {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Cmd::List { json } => cmd_list(json),
        Cmd::Describe { fw, json } => cmd_describe(&fw, json),
        Cmd::Run(a) => cmd_run(a),
        Cmd::Check { fw, hw, json } => cmd_check(&fw, &hw, json),
        Cmd::New { name, dir, sdk_path } => cmd_new(&name, dir, sdk_path),
    };
    match res {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_list(as_json: bool) -> Result<ExitCode, String> {
    let metas = openstomp_host::builtin_metas();
    if as_json {
        println!("{}", serde_json::to_string_pretty(&metas).map_err(|e| e.to_string())?);
    } else {
        for m in metas {
            println!("{:<12} {}", m.id, m.name);
            println!("             {}", m.description);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_describe(fw: &FwArg, as_json: bool) -> Result<ExitCode, String> {
    let fx = openstomp_host::load(&fw.spec()?, 48_000.0)?;
    let m = fx.meta();
    if as_json {
        println!("{}", serde_json::to_string_pretty(m).map_err(|e| e.to_string())?);
    } else {
        println!("{} ({}) v{} by {}", m.name, m.id, m.version, m.author);
        println!("{}", m.description);
        for (i, k) in m.knobs.iter().enumerate() {
            println!("  knob {}: {}", i + 1, if k.is_empty() { "-" } else { k });
        }
        println!("  expression: {}", if m.expression.is_empty() { "-" } else { &m.expression });
        println!("  footswitch 2: {}", if m.fsw2.is_empty() { "-" } else { &m.fsw2 });
        println!("  state: {:.1} KiB", m.state_bytes as f32 / 1024.0);
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_kv(s: &str) -> Result<(usize, f32), String> {
    let (a, b) = s.split_once('=').ok_or_else(|| format!("expected N=V, got '{s}'"))?;
    let n: usize = a.trim().parse().map_err(|_| format!("bad knob number '{a}'"))?;
    let v: f32 = b.trim().parse().map_err(|_| format!("bad value '{b}'"))?;
    if !(1..=4).contains(&n) {
        return Err(format!("knob number must be 1..4, got {n}"));
    }
    Ok((n - 1, v))
}

fn cmd_run(a: RunArgs) -> Result<ExitCode, String> {
    let cfg = a.hw.config();
    let spec = a.fw.spec()?;
    let fx = openstomp_host::load(&spec, cfg.sample_rate)?;
    let name = fx.meta().name.clone();
    let mut pedal = Pedal::new(fx, cfg.clone());

    let (in_l, in_r) = match &a.input {
        Some(p) => {
            let audio = wav::read(p)?;
            if audio.sample_rate as f32 != cfg.sample_rate {
                return Err(format!(
                    "input is {} Hz but the pedal runs at {} Hz; pass --sample-rate {} or resample the file",
                    audio.sample_rate, cfg.sample_rate, audio.sample_rate
                ));
            }
            (audio.left, audio.right)
        }
        None => {
            let stim = Stimulus::parse(&a.stimulus)
                .ok_or_else(|| format!("unknown stimulus '{}', choose one of {}", a.stimulus, Stimulus::NAMES.join(", ")))?;
            let m = stim.generate(a.seconds, cfg.sample_rate);
            (m.clone(), m)
        }
    };

    let mut sc = match &a.scenario {
        Some(p) => Scenario::from_json(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)?,
        None => Scenario::default(),
    };
    for k in &a.knobs {
        let (index, value) = parse_kv(k)?;
        sc.push(0.0, Action::Knob { index, value });
    }
    if let Some(v) = a.expr {
        sc.push(0.0, Action::Expression { value: Some(v) });
    }
    for p in &a.presses {
        let (f, t) = p.split_once('@').ok_or_else(|| format!("expected FSW@SECONDS, got '{p}'"))?;
        let fsw: usize = f.parse().map_err(|_| format!("bad footswitch '{f}'"))?;
        let t: f64 = t.parse().map_err(|_| format!("bad time '{t}'"))?;
        if !(1..=2).contains(&fsw) {
            return Err("footswitch must be 1 or 2".into());
        }
        sc.push(t, Action::Press { fsw });
        sc.push(t + 0.05, Action::Release { fsw });
    }
    if a.bypassed {
        sc.push(0.0, Action::Engage { on: false });
    }

    let (out_l, out_r) = render(&mut pedal, &in_l, &in_r, &sc);
    let input_metrics = Metrics::measure(&in_l, &in_r, cfg.sample_rate);
    let out_metrics = Metrics::measure(&out_l, &out_r, cfg.sample_rate);
    if let Some(p) = &a.output {
        wav::write(p, cfg.sample_rate as u32, &out_l, &out_r)?;
    }
    let cpu = pedal.cpu();
    let allocs = pedal.effect().rt_allocs();
    if a.json {
        let v = json!({
            "firmware": name,
            "sample_rate": cfg.sample_rate,
            "block_size": cfg.block_size,
            "latency_samples": pedal.latency_samples(),
            "latency_ms": pedal.latency_ms(),
            "input": input_metrics,
            "output": out_metrics,
            "cpu": {
                "host_load": cpu.host_load, "host_peak": cpu.host_peak,
                "device_estimate": cpu.device_estimate, "device_peak_estimate": cpu.device_peak_estimate,
                "note": "device numbers assume --device-slowdown and are not measurements",
            },
            "realtime_allocs": allocs,
            "output_file": a.output.as_ref().map(|p| p.display().to_string()),
        });
        println!("{}", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?);
    } else {
        println!("{name}: {} frames at {} Hz, block {}, latency {:.2} ms", out_metrics.frames, cfg.sample_rate, cfg.block_size, pedal.latency_ms());
        println!("  input : peak {:.1} dBFS, rms {:.1} dBFS", input_metrics.peak_dbfs, input_metrics.rms_dbfs);
        println!(
            "  output: peak {:.1} dBFS, rms {:.1} dBFS, dc {:.4}, bands low/mid/high {:.1}/{:.1}/{:.1} dBFS, tail {:.1} dBFS",
            out_metrics.peak_dbfs, out_metrics.rms_dbfs, out_metrics.dc_offset,
            out_metrics.band_rms_dbfs[0], out_metrics.band_rms_dbfs[1], out_metrics.band_rms_dbfs[2], out_metrics.tail_rms_dbfs
        );
        println!("  nan/inf {}/{}, clipped samples {}", out_metrics.nan_count, out_metrics.inf_count, out_metrics.clip_count);
        println!("  cpu: host {:.2}%, device estimate ~{:.0}% (assumed {}x slow-down)", cpu.host_load * 100.0, cpu.device_estimate * 100.0, cfg.device_slowdown);
        println!("  heap operations in process(): {allocs}");
        if let Some(p) = &a.output {
            println!("  wrote {}", p.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_check(fw: &FwArg, hw: &HwArgs, as_json: bool) -> Result<ExitCode, String> {
    let spec = fw.spec()?;
    let cfg = hw.config();
    let factory = |sr: f32| openstomp_host::load(&spec, sr);
    let report = check(&spec, &factory, &cfg);
    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    } else {
        for c in &report.checks {
            let tag = match c.status {
                Status::Pass => "PASS",
                Status::Warn => "WARN",
                Status::Fail => "FAIL",
            };
            println!("[{tag}] {:<18} {}", c.name, c.detail);
        }
        println!("{} passed, {} warnings, {} failures", report.passed, report.warnings, report.failures);
    }
    Ok(if report.failures > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

fn cmd_new(name: &str, dir: Option<PathBuf>, sdk_path: Option<PathBuf>) -> Result<ExitCode, String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("name must be letters, digits, '-' or '_'".into());
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from(name));
    if dir.exists() {
        return Err(format!("{} already exists", dir.display()));
    }
    let sdk = sdk_path.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../openstomp-sdk"));
    let sdk = std::fs::canonicalize(&sdk).map_err(|e| format!("cannot find the SDK at {}: {e} (use --sdk-path)", sdk.display()))?;
    let sdk_str = sdk.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
    std::fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;

    let cargo = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n# Your firmware is yours: pick any licence. The SDK is MIT OR Apache-2.0.\n# license = \"...\"\n\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n\n[dependencies]\nopenstomp-sdk = {{ path = \"{sdk_str}\", features = [\"std\"] }}\n\n[profile.release]\nopt-level = 3\nlto = \"thin\"\n"
    );
    std::fs::write(dir.join("Cargo.toml"), cargo).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("src/lib.rs"), include_str!("../../../firmware/template/src/lib.rs")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("AGENTS.md"), include_str!("../../../docs/FIRMWARE_AGENTS.md")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".gitignore"), "target/\n").map_err(|e| e.to_string())?;
    println!("created {}", dir.display());
    println!("next:  cd {} && cargo build --release", dir.display());
    println!("       openstomp check --firmware target/release/{}.{}", name.replace('-', "_"), openstomp_host::firmware_extension());
    Ok(ExitCode::SUCCESS)
}
