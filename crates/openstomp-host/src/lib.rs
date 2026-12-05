//! Desktop host for OpenStomp firmware.
//!
//! * [`DynEffect`]: object-safe wrapper the emulator, CLI and plugin all use.
//! * [`create_builtin`]: the reference effects compiled into the host.
//! * [`Firmware`]: a firmware `cdylib` loaded from disk (copied to a temp file first, so the
//!   original can be rebuilt while it is loaded: that is what makes hot reload work on Windows).

mod firmware;

pub use firmware::Firmware;
pub use openstomp_sdk::{Context, Controls, Switch, ABI_VERSION, HW_SAMPLE_RATE, MAX_BLOCK, NUM_KNOBS};

use openstomp_sdk::rt::{rt_alloc_count, RtGuard};
use openstomp_sdk::{abi, Effect};
use serde::{Deserialize, Serialize};

/// Description of a firmware, as reported by the firmware itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EffectMeta {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub knobs: Vec<String>,
    pub expression: String,
    pub fsw2: String,
    /// `size_of` the effect state: delay lines etc. count here (a first estimate of RAM need).
    pub state_bytes: usize,
    pub abi_version: u32,
}

impl EffectMeta {
    pub fn knob_label(&self, i: usize) -> &str {
        self.knobs.get(i).map(|s| s.as_str()).unwrap_or("")
    }
}

/// Anything that can process audio like a firmware does.
pub trait DynEffect: Send {
    fn meta(&self) -> &EffectMeta;
    /// In place, `left.len() == right.len()`.
    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]);
    /// Heap operations observed inside `process` so far (0 is the goal).
    fn rt_allocs(&self) -> u64;
    /// True once the firmware panicked; it is then a passthrough.
    fn poisoned(&self) -> bool;
}

struct Builtin<E: Effect> {
    fx: E,
    meta: EffectMeta,
}

impl<E: Effect + Send> DynEffect for Builtin<E> {
    fn meta(&self) -> &EffectMeta {
        &self.meta
    }
    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let _g = RtGuard::enter();
        self.fx.process(ctx, left, right);
    }
    fn rt_allocs(&self) -> u64 {
        rt_alloc_count()
    }
    fn poisoned(&self) -> bool {
        false
    }
}

fn meta_of<E: Effect>() -> EffectMeta {
    let json = abi::describe_json::<E>();
    serde_json::from_str(&json).expect("describe_json produces valid JSON")
}

fn make<E: Effect + Send>(sr: f32) -> Box<dyn DynEffect> {
    Box::new(Builtin { fx: E::new(sr), meta: meta_of::<E>() })
}

macro_rules! builtins {
    ($($ty:ty),* $(,)?) => {
        /// Ids of the effects compiled into the host.
        pub fn builtin_ids() -> Vec<&'static str> {
            vec![$(<$ty as Effect>::INFO.id),*]
        }
        /// Metadata of every built-in effect.
        pub fn builtin_metas() -> Vec<EffectMeta> {
            vec![$(meta_of::<$ty>()),*]
        }
        /// Create a built-in effect by id.
        pub fn create_builtin(id: &str, sample_rate: f32) -> Option<Box<dyn DynEffect>> {
            $( if id == <$ty as Effect>::INFO.id { return Some(make::<$ty>(sample_rate)); } )*
            None
        }
    };
}

builtins!(
    openstomp_effects::Passthrough,
    openstomp_effects::Overdrive,
    openstomp_effects::Tremolo,
    openstomp_effects::Echo,
    openstomp_effects::Wah,
);

/// Load a firmware by built-in id or by path to a firmware library.
pub fn load(spec: &str, sample_rate: f32) -> Result<Box<dyn DynEffect>, String> {
    if let Some(fx) = create_builtin(spec, sample_rate) {
        return Ok(fx);
    }
    let path = std::path::Path::new(spec);
    if path.exists() {
        return Firmware::load(path, sample_rate).map(|f| Box::new(f) as Box<dyn DynEffect>);
    }
    Err(format!(
        "'{spec}' is neither a built-in effect ({}) nor an existing firmware library",
        builtin_ids().join(", ")
    ))
}

/// File extension firmware libraries use on this OS.
pub fn firmware_extension() -> &'static str {
    if cfg!(target_os = "windows") {
        "dll"
    } else if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    }
}
