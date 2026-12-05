//! Timed player actions ("turn knob 2 up at 3 s, tap footswitch 2 at 4 s") and offline rendering.

use crate::Pedal;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    /// `index` 0..=3, `value` 0..=1.
    Knob { index: usize, value: f32 },
    /// `value: null` unplugs the pedal.
    Expression { value: Option<f32> },
    Press { fsw: usize },
    Release { fsw: usize },
    /// Set bypass directly (true = effect on).
    Engage { on: bool },
    RightInput { connected: bool },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    /// Seconds from the start.
    pub t: f64,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Scenario {
    pub events: Vec<Event>,
}

impl Scenario {
    pub fn from_json(s: &str) -> Result<Scenario, String> {
        serde_json::from_str(s).map_err(|e| format!("bad scenario JSON: {e}"))
    }
    pub fn push(&mut self, t: f64, action: Action) {
        self.events.push(Event { t, action });
    }
    fn sort(&mut self) {
        self.events.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    }
}

pub fn apply(pedal: &mut Pedal, a: &Action) {
    match a {
        Action::Knob { index, value } => pedal.set_knob(*index, *value),
        Action::Expression { value } => pedal.set_expression(*value),
        Action::Press { fsw } => pedal.press(fsw.saturating_sub(1).min(1)),
        Action::Release { fsw } => pedal.release(fsw.saturating_sub(1).min(1)),
        Action::Engage { on } => pedal.set_engaged(*on),
        Action::RightInput { connected } => pedal.set_right_input_connected(*connected),
    }
}

/// Render stereo input through the pedal, applying scenario events at block boundaries.
/// Footswitch numbers in scenarios are 1-based as printed on the pedal (1 = bypass, 2 = firmware).
pub fn render(pedal: &mut Pedal, in_l: &[f32], in_r: &[f32], scenario: &Scenario) -> (Vec<f32>, Vec<f32>) {
    let mut sc = scenario.clone();
    sc.sort();
    let sr = pedal.config().sample_rate as f64;
    let block = pedal.config().block_size;
    let n = in_l.len().min(in_r.len());
    let mut out_l = vec![0.0f32; n];
    let mut out_r = vec![0.0f32; n];
    let mut next_event = 0;
    let mut pos = 0;
    while pos < n {
        let t = pos as f64 / sr;
        while next_event < sc.events.len() && sc.events[next_event].t <= t {
            apply(pedal, &sc.events[next_event].action);
            next_event += 1;
        }
        let len = (n - pos).min(block);
        pedal.process(
            &in_l[pos..pos + len],
            &in_r[pos..pos + len],
            &mut out_l[pos..pos + len],
            &mut out_r[pos..pos + len],
        );
        pos += len;
    }
    (out_l, out_r)
}
