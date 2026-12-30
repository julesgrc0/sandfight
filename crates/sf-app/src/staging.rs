use crate::anim::ease_out_cubic;
use sf_assets::Rgba;

pub const FRAME_SECONDS: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub at: (i32, i32),
    pub reach: f32,
    pub tint: Rgba,
    pub delay: u32,
    pub frames: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveLook {
    pub radius: f32,
    pub alpha: f32,
}

fn progress(age: f32, frames: u32) -> f32 {
    age / (frames as f32 * FRAME_SECONDS)
}

impl Wave {
    pub fn look(&self, age: f32) -> Option<WaveLook> {
        let spent = progress(age - self.delay as f32 * FRAME_SECONDS, self.frames);
        (0.0..1.0).contains(&spent).then(|| WaveLook {
            radius: self.reach * ease_out_cubic(spent),
            alpha: 1.0 - spent * spent,
        })
    }

    fn over(&self, age: f32) -> bool {
        progress(age - self.delay as f32 * FRAME_SECONDS, self.frames) >= 1.0
    }
}

#[derive(Default)]
pub struct Staging {
    waves: Vec<(Wave, f32)>,
}

impl Staging {
    pub fn wave(&mut self, wave: Wave) {
        self.waves.push((wave, 0.0));
    }

    pub fn waves(&self) -> impl Iterator<Item = (&Wave, WaveLook)> {
        self.waves
            .iter()
            .filter_map(|(wave, age)| Some((wave, wave.look(*age)?)))
    }

    pub fn advance(&mut self, dt: f32) {
        for (_, age) in &mut self.waves {
            *age += dt;
        }
        self.waves.retain(|(wave, age)| !wave.over(*age));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAVE: Wave = Wave {
        at: (0, 0),
        reach: 16.0,
        tint: Rgba::hex(0xffd23f),
        delay: 6,
        frames: 24,
    };

    #[test]
    fn a_wave_waits_then_widens_then_ends() {
        assert_eq!(WAVE.look(0.0), None);
        let start = WAVE.look(6.0 * FRAME_SECONDS + 1e-4).expect("start");
        assert!(start.radius < 1.0 && start.alpha > 0.99);
        let middle = WAVE.look(18.0 * FRAME_SECONDS).expect("middle");
        assert!(middle.radius > 8.0 && middle.radius < 16.0);
        assert!((middle.alpha - 0.75).abs() < 1e-4);
        assert_eq!(WAVE.look(31.0 * FRAME_SECONDS), None);
    }

    #[test]
    fn finished_waves_are_forgotten() {
        let mut staging = Staging::default();
        staging.wave(WAVE);
        staging.advance(29.0 * FRAME_SECONDS);
        assert_eq!(staging.waves().count(), 1);
        staging.advance(2.0 * FRAME_SECONDS);
        assert_eq!(staging.waves.len(), 0);
    }
}
