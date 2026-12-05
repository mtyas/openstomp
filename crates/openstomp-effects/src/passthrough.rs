use openstomp_sdk::prelude::*;

/// Does nothing. The smallest possible firmware; start here.
pub struct Passthrough;

impl Effect for Passthrough {
    const INFO: EffectInfo = EffectInfo {
        id: "passthrough",
        name: "Passthrough",
        author: "OpenStomp",
        version: "0.1.0",
        description: "Audio goes straight through. Controls are ignored.",
        knobs: ["", "", "", ""],
        expression: "",
        fsw2: "",
    };

    fn new(_sample_rate: f32) -> Self {
        Passthrough
    }

    fn process(&mut self, _ctx: &Context, _left: &mut [f32], _right: &mut [f32]) {}
}
