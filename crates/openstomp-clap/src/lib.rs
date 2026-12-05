//! CLAP export of the OpenStomp emulator (MIT OR Apache-2.0). All behaviour is in
//! `openstomp-plugin-core`. This crate must never enable nih-plug's `vst3` feature.

use openstomp_plugin_core::nih::prelude::*;
use openstomp_plugin_core::{impl_plugin, nih};

impl_plugin!(OpenStompClap);

impl ClapPlugin for OpenStompClap {
    const CLAP_ID: &'static str = "io.github.mtyas.openstomp-emulator";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Emulator of the open OpenStomp guitar pedal. Loads and hot-reloads pedal firmware.");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::AudioEffect, ClapFeature::Stereo, ClapFeature::Distortion];
}

nih::nih_export_clap!(OpenStompClap);
