//! `cargo xtask bundle openstomp-vst3 --release`
//!
//! nih-plug's stock xtask finds the workspace root by taking the *outermost* ancestor with a
//! Cargo.toml. This workspace sits inside the permissive OpenStomp workspace on purpose (so the two
//! can never share features), so that heuristic would pick the wrong one. We set the directory
//! ourselves and call the same build/bundle functions the stock xtask uses.

use std::path::PathBuf;
use std::process::Command;

fn main() -> nih_plug_xtask::Result<()> {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    std::env::set_current_dir(&here)?;

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("bundle") => {}
        _ => {
            eprintln!("usage: cargo xtask bundle openstomp-vst3 [--release] [cargo build args]");
            std::process::exit(2);
        }
    }
    let package = args.next().unwrap_or_else(|| "openstomp-vst3".into());
    let rest: Vec<String> = args.collect();

    let out = Command::new("cargo").args(["metadata", "--no-deps", "--format-version", "1"]).output()?;
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let target_dir = PathBuf::from(meta["target_directory"].as_str().expect("target_directory"));

    nih_plug_xtask::build(&[package.clone()], &rest)?;
    nih_plug_xtask::bundle(&target_dir, &package, &rest, false)?;
    Ok(())
}
