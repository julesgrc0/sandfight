use crate::volume::Volume;
use raylib::core::error::LoadSoundError;
use raylib::prelude::*;
use sf_assets::Sfx;

pub struct SoundBank {
    device: &'static RaylibAudio,
    sounds: Vec<Sound<'static>>,
}

const LARGE_EXPLOSION_RADIUS: i32 = 20;

fn load_sound(audio: &'static RaylibAudio, sfx: Sfx) -> Result<Sound<'static>, LoadSoundError> {
    let wave = audio.new_wave_from_memory(".wav", &sfx.wav())?;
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
        let sounds: Result<Vec<_>, LoadSoundError> =
            Sfx::ALL.iter().map(|sfx| load_sound(audio, *sfx)).collect();
        match sounds {
            Ok(sounds) => Some(Self {
                device: audio,
                sounds,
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
