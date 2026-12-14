use raylib::core::error::LoadSoundError;
use raylib::prelude::*;
use sf_assets::Sfx;

pub struct SoundBank {
    click: Sound<'static>,
    paint: Sound<'static>,
    explosion_small: Sound<'static>,
    explosion_large: Sound<'static>,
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
        let bank = (|| {
            Ok::<_, LoadSoundError>(Self {
                click: load_sound(audio, Sfx::UiClick)?,
                paint: load_sound(audio, Sfx::Paint)?,
                explosion_small: load_sound(audio, Sfx::ExplosionSmall)?,
                explosion_large: load_sound(audio, Sfx::ExplosionLarge)?,
            })
        })();
        match bank {
            Ok(bank) => Some(bank),
            Err(error) => {
                log::warn!("sons indisponibles : {error}");
                None
            }
        }
    }

    pub fn click(&self) {
        self.click.play();
    }

    pub fn paint(&self) {
        self.paint.play();
    }

    pub fn explosion(&self, radius: i32) {
        if radius < LARGE_EXPLOSION_RADIUS {
            self.explosion_small.play();
        } else {
            self.explosion_large.play();
        }
    }
}
