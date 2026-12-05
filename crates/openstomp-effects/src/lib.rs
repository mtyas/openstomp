//! Reference firmwares. Read these before writing your own: each one shows a different part of
//! the SDK (control mapping, smoothing, feedback, expression, footswitch 2).
#![no_std]

mod echo;
mod overdrive;
mod passthrough;
mod tremolo;
mod wah;

pub use echo::Echo;
pub use overdrive::Overdrive;
pub use passthrough::Passthrough;
pub use tremolo::Tremolo;
pub use wah::Wah;
