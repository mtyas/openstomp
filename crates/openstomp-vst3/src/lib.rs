//! VST3 export of the OpenStomp emulator (GPL-3.0-or-later). Behaviour lives in
//! `openstomp-plugin-core`; this crate only adds the VST3 identity and the exporter.

use openstomp_plugin_core::nih::prelude::*;
use openstomp_plugin_core::{impl_plugin, nih};

impl_plugin!(OpenStompVst3);

impl Vst3Plugin for OpenStompVst3 {
    const VST3_CLASS_ID: [u8; 16] = *b"OpenStompEmu0001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nih::nih_export_vst3!(OpenStompVst3);
