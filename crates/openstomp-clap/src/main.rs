// Standalone app: same emulator, own window and audio device (permissive build, no VST3 code).
use openstomp_plugin_core::nih::prelude::*;
use openstomp_plugin_core::{impl_plugin, nih};

impl_plugin!(OpenStompStandalone);

impl ClapPlugin for OpenStompStandalone {
    const CLAP_ID: &'static str = "io.github.mtyas.openstomp-emulator-standalone";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("OpenStomp emulator, standalone.");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo];
}

fn main() {
    nih::nih_export_standalone::<OpenStompStandalone>();
}
