mod presets;
mod synth;
mod wav;

pub const SAMPLE_RATE: u32 = 44_100;

pub use presets::Sfx;
pub use synth::{SynthParams, Wave, render};
pub use wav::encode_wav;
