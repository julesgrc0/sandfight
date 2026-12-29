mod decimal;
mod presets;
mod sound_file;
mod synth;
mod wav;

pub const SAMPLE_RATE: u32 = 44_100;

pub use presets::Sfx;
pub use sound_file::{SoundFileError, parse_sounds, write_sounds};
pub use synth::{
    PARAM_FIELDS, ParamField, SynthParams, Wave, duration_s, envelope_track, frequency_track,
    render,
};
pub use wav::encode_wav;
