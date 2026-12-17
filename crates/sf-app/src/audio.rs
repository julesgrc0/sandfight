use crate::volume::Volume;
use raylib::core::error::LoadSoundError;
use raylib::prelude::*;
use sf_assets::{SAMPLE_RATE, Sfx, SynthParams, encode_wav, render};

pub struct SoundBank {
    device: &'static RaylibAudio,
    sounds: Vec<Sound<'static>>,
    preview: Option<Sound<'static>>,
}

const LARGE_EXPLOSION_RADIUS: i32 = 20;

fn load_sound(
    audio: &'static RaylibAudio,
    params: &SynthParams,
) -> Result<Sound<'static>, LoadSoundError> {
    let bytes = encode_wav(&render(params), SAMPLE_RATE);
    let wave = audio.new_wave_from_memory(".wav", &bytes)?;
    audio.new_sound_from_wave(&wave)
}

impl SoundBank {
    pub fn new() -> Option<Self> {
        let device = match RaylibAudio::init_audio_device() {
            Ok(device) => device,
            Err(error) => {
                log::warn!("audio indisponible : {error}");
                return None;
            }
        };
        let audio: &'static RaylibAudio = Box::leak(Box::new(device));
        let sounds: Result<Vec<_>, LoadSoundError> = Sfx::ALL
            .iter()
            .map(|sfx| load_sound(audio, &sfx.params()))
            .collect();
        match sounds {
            Ok(sounds) => Some(Self {
                device: audio,
                sounds,
                preview: None,
            }),
            Err(error) => {
                log::warn!("sons indisponibles : {error}");
                None
            }
        }
    }

    pub fn set_volume(&self, volume: Volume) {
        self.device.set_master_volume(volume.gain());
    }

    pub fn play(&self, sfx: Sfx) {
        let index = Sfx::ALL.iter().position(|candidate| *candidate == sfx);
        if let Some(sound) = index.and_then(|index| self.sounds.get(index)) {
            sound.play();
        }
    }

    pub fn replace(&mut self, sfx: Sfx, params: &SynthParams) {
        let index = Sfx::ALL.iter().position(|candidate| *candidate == sfx);
        let Some(slot) = index.and_then(|index| self.sounds.get_mut(index)) else {
            return;
        };
        match load_sound(self.device, params) {
            Ok(sound) => *slot = sound,
            Err(error) => log::warn!("son non remplacé : {error}"),
        }
    }

    pub fn preview(&mut self, params: &SynthParams) {
        match load_sound(self.device, params) {
            Ok(sound) => {
                sound.play();
                self.preview = Some(sound);
            }
            Err(error) => log::warn!("aperçu indisponible : {error}"),
        }
    }

    pub fn click(&self) {
        self.play(Sfx::UiClick);
    }

    pub fn paint(&self) {
        self.play(Sfx::Paint);
    }

    pub fn explosion(&self, radius: i32) {
        if radius < LARGE_EXPLOSION_RADIUS {
            self.play(Sfx::ExplosionSmall);
        } else {
            self.play(Sfx::ExplosionLarge);
        }
    }
}
