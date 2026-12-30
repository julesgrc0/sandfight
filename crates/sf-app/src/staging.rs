use crate::anim::ease_out_cubic;
use sf_assets::Rgba;
use sf_game::UNIT_WIDTH;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Departed { unit: u8, left: i32, top: i32 },
    Split { owner: u8 },
    Cast { from: (f32, f32), to: (f32, f32) },
    Unfolding { building: u8 },
}

impl Cue {
    fn frames(&self) -> u32 {
        match self {
            Cue::Departed { .. } => DEPARTURE_FRAMES,
            Cue::Split { .. } => SPLIT_FRAMES,
            Cue::Cast { .. } => CAST_FRAMES,
            Cue::Unfolding { .. } => UNFOLD_FRAMES,
        }
    }
}

const DEPARTURE_FRAMES: u32 = 14;
const SPLIT_FRAMES: u32 = 14;
const CAST_FRAMES: u32 = 16;
const UNFOLD_FRAMES: u32 = 12;
const DEPARTURE_WIDTH: (f32, f32) = (UNIT_WIDTH as f32, 1.0);
const DEPARTURE_HEIGHT: f32 = 24.0;
const UNFOLD_FROM: f32 = 0.3;
const UNFOLD_OVERSHOOT: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub width: f32,
    pub height: f32,
    pub alpha: f32,
}

pub fn departure_column(progress: f32) -> Column {
    Column {
        width: DEPARTURE_WIDTH.0
            + (DEPARTURE_WIDTH.1 - DEPARTURE_WIDTH.0) * ease_out_cubic(progress),
        height: DEPARTURE_HEIGHT,
        alpha: 1.0 - progress.clamp(0.0, 1.0),
    }
}

pub fn split_slide(progress: f32) -> (f32, f32) {
    let progress = progress.clamp(0.0, 1.0);
    (ease_out_cubic(progress), progress)
}

pub fn cast_reach(progress: f32) -> f32 {
    1.0 - (2.0 * progress.clamp(0.0, 1.0) - 1.0).abs()
}

pub fn unfold_height(progress: f32) -> f32 {
    let back = progress.clamp(0.0, 1.0) - 1.0;
    let eased = 1.0 + (UNFOLD_OVERSHOOT + 1.0) * back.powi(3) + UNFOLD_OVERSHOOT * back.powi(2);
    UNFOLD_FROM + (1.0 - UNFOLD_FROM) * eased
}

#[derive(Default)]
pub struct Staging {
    waves: Vec<(Wave, f32)>,
    cues: Vec<(Cue, f32)>,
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

    pub fn cue(&mut self, cue: Cue) {
        self.cues.push((cue, 0.0));
    }

    pub fn cues(&self) -> impl DoubleEndedIterator<Item = (Cue, f32)> + '_ {
        self.cues
            .iter()
            .map(|&(cue, age)| (cue, progress(age, cue.frames())))
    }

    pub fn splitting(&self, owner: u8) -> Option<f32> {
        self.cues()
            .rev()
            .find_map(|(cue, progress)| (cue == Cue::Split { owner }).then_some(progress))
    }

    pub fn unfolding(&self, building: u8) -> Option<f32> {
        self.cues()
            .rev()
            .find_map(|(cue, progress)| (cue == Cue::Unfolding { building }).then_some(progress))
    }

    pub fn advance(&mut self, dt: f32) {
        for (_, age) in &mut self.cues {
            *age += dt;
        }
        self.cues
            .retain(|&(cue, age)| progress(age, cue.frames()) < 1.0);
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
    fn the_departure_column_thins_and_fades() {
        let (start, middle, end) = (
            departure_column(0.0),
            departure_column(0.5),
            departure_column(1.0),
        );
        assert_eq!((start.width, start.alpha), (UNIT_WIDTH as f32, 1.0));
        assert!(middle.width < start.width && middle.alpha == 0.5);
        assert_eq!((end.width, end.alpha, end.height), (1.0, 0.0, 24.0));
    }

    #[test]
    fn a_clone_slides_out_from_faint_to_solid() {
        assert_eq!(split_slide(0.0), (0.0, 0.0));
        let (share, alpha) = split_slide(0.5);
        assert!(share > 0.5 && alpha == 0.5);
        assert_eq!(split_slide(1.0), (1.0, 1.0));
    }

    #[test]
    fn a_missed_rope_goes_out_and_comes_back() {
        assert_eq!(
            (cast_reach(0.0), cast_reach(0.5), cast_reach(1.0)),
            (0.0, 1.0, 0.0)
        );
    }

    #[test]
    fn a_building_unfolds_from_its_base_with_a_small_overshoot() {
        assert!((unfold_height(0.0) - 0.3).abs() < 1e-5);
        assert!(unfold_height(0.75) > 1.0 && unfold_height(0.75) < 1.15);
        assert!((unfold_height(1.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn cues_end_after_their_frames() {
        let mut staging = Staging::default();
        staging.cue(Cue::Split { owner: 1 });
        staging.cue(Cue::Unfolding { building: 2 });
        assert_eq!(staging.splitting(1), Some(0.0));
        assert_eq!(staging.splitting(0), None);
        staging.advance(13.0 * FRAME_SECONDS);
        assert_eq!(staging.unfolding(2), None);
        assert!(staging.splitting(1).is_some());
        staging.advance(2.0 * FRAME_SECONDS);
        assert_eq!(staging.splitting(1), None);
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
