use crate::calendar::{Holiday, Theme};
use crate::gfx::{color, faded};
use crate::graphics::ParticleLevel;
use crate::look::Look;
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_game::Season;

pub const WEATHER_MAX: usize = 160;
const FIREFLY_DIVISOR: usize = 2;
const FIREFLY_SIZE: i32 = 2;
const FAR_SHARE: u32 = 2;
const FAR_ALPHA: f32 = 0.6;
const WRAP_MARGIN: f32 = 4.0;
const SWAY_SPEED: f32 = 1.3;
const SPEED_JITTER: u32 = 8;

pub(crate) const SNOW: [u32; 2] = [0xfffaf0, 0xdce8f4];
pub(crate) const LEAVES: [u32; 4] = [0xe88030, 0xd0502a, 0xf0b040, 0xa84020];
const DARK_LEAVES: [u32; 3] = [0xff8a1f, 0x7a3a2a, 0x4a4a52];
pub(crate) const PETALS: [u32; 3] = [0xffa0d0, 0xfffaf0, 0xffc8e0];
const HEARTS: [u32; 2] = [0xe0381f, 0xffa0d0];
const FIREFLIES: [u32; 2] = [0xffe066, 0xd8ff7a];

const HEART_CELLS: [(i32, i32); 5] = [(0, 0), (2, 0), (0, 1), (1, 1), (2, 1)];
const HEART_TIP: (i32, i32) = (1, 2);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Snow,
    Leaves,
    DarkLeaves,
    Petals,
    Hearts,
    Fireflies,
}

impl WeatherKind {
    pub fn of(theme: Theme) -> WeatherKind {
        match theme {
            Theme::Season(Season::Hiver) => WeatherKind::Snow,
            Theme::Season(Season::Automne) => WeatherKind::Leaves,
            Theme::Season(Season::Printemps) => WeatherKind::Petals,
            Theme::Season(Season::Ete) => WeatherKind::Fireflies,
            Theme::Holiday(Holiday::Noel | Holiday::NouvelAn) => WeatherKind::Snow,
            Theme::Holiday(Holiday::Halloween) => WeatherKind::DarkLeaves,
            Theme::Holiday(Holiday::Paques) => WeatherKind::Petals,
            Theme::Holiday(Holiday::SaintValentin) => WeatherKind::Hearts,
            Theme::Holiday(Holiday::FeteNationale) => WeatherKind::Fireflies,
        }
    }

    pub fn of_look(look: Look) -> WeatherKind {
        WeatherKind::of(match look.holiday {
            Some(holiday) => Theme::Holiday(holiday),
            None => Theme::Season(look.season),
        })
    }

    fn palette(self) -> &'static [u32] {
        match self {
            WeatherKind::Snow => &SNOW,
            WeatherKind::Leaves => &LEAVES,
            WeatherKind::DarkLeaves => &DARK_LEAVES,
            WeatherKind::Petals => &PETALS,
            WeatherKind::Hearts => &HEARTS,
            WeatherKind::Fireflies => &FIREFLIES,
        }
    }

    fn fall_speed(self) -> f32 {
        match self {
            WeatherKind::Snow => 9.0,
            WeatherKind::Leaves | WeatherKind::DarkLeaves => 7.0,
            WeatherKind::Petals | WeatherKind::Hearts => 5.0,
            WeatherKind::Fireflies => 0.0,
        }
    }

    fn sway(self) -> f32 {
        match self {
            WeatherKind::Snow => 3.0,
            WeatherKind::Leaves | WeatherKind::DarkLeaves => 9.0,
            WeatherKind::Petals | WeatherKind::Hearts => 6.0,
            WeatherKind::Fireflies => 5.0,
        }
    }
}

fn level_percent(level: ParticleLevel) -> usize {
    match level {
        ParticleLevel::None => 0,
        ParticleLevel::Reduced => 40,
        ParticleLevel::Normal => 70,
        ParticleLevel::Many => 100,
    }
}

#[derive(Copy, Clone, Debug)]
struct Mote {
    x: f32,
    y: f32,
    speed: f32,
    phase: f32,
    tint: usize,
    far: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Dot {
    pub x: i32,
    pub y: i32,
    pub color: Rgba,
    pub heart: bool,
    pub size: i32,
}

pub struct Weather {
    kind: WeatherKind,
    motes: Vec<Mote>,
    state: u32,
    clock: f32,
}

impl Weather {
    pub fn new(kind: WeatherKind, seed: u64) -> Weather {
        Weather {
            kind,
            motes: Vec::new(),
            state: (seed as u32 ^ (seed >> 32) as u32) | 1,
            clock: 0.0,
        }
    }

    pub fn kind(&self) -> WeatherKind {
        self.kind
    }

    pub fn set_kind(&mut self, kind: WeatherKind) {
        if kind != self.kind {
            self.kind = kind;
            self.motes.clear();
        }
    }

    pub fn len(&self) -> usize {
        self.motes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.motes.is_empty()
    }

    pub fn target(kind: WeatherKind, level: ParticleLevel, density_percent: usize) -> usize {
        let count = WEATHER_MAX * level_percent(level) * density_percent.min(100) / 10_000;
        match kind {
            WeatherKind::Fireflies => count / FIREFLY_DIVISOR,
            _ => count,
        }
        .min(WEATHER_MAX)
    }

    fn next(&mut self) -> u32 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.state = value;
        value
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }

    fn spawn(&mut self, size: (f32, f32), anywhere: bool) -> Mote {
        let x = self.unit() * size.0;
        let y = if anywhere || self.kind == WeatherKind::Fireflies {
            self.unit() * size.1
        } else {
            -WRAP_MARGIN
        };
        let jitter = 1.0 + (self.next() % SPEED_JITTER) as f32 / SPEED_JITTER as f32;
        let far = self.next().is_multiple_of(FAR_SHARE);
        let tint = self.next() as usize % self.kind.palette().len();
        let phase = self.unit() * std::f32::consts::TAU;
        let depth = if far { 0.6 } else { 1.0 };
        Mote {
            x,
            y,
            speed: self.kind.fall_speed() * jitter * 0.6 * depth,
            phase,
            tint,
            far,
        }
    }

    pub fn advance(
        &mut self,
        dt: f32,
        wind: f32,
        size: (f32, f32),
        level: ParticleLevel,
        density_percent: usize,
    ) {
        let wanted = Weather::target(self.kind, level, density_percent);
        self.motes.truncate(wanted);
        while self.motes.len() < wanted {
            let mote = self.spawn(size, true);
            self.motes.push(mote);
        }
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        let clock = self.clock;
        let sway = self.kind.sway();
        let drifting = self.kind == WeatherKind::Fireflies;
        let mut respawn = Vec::new();
        for (index, mote) in self.motes.iter_mut().enumerate() {
            let swing = (clock * SWAY_SPEED + mote.phase).sin();
            if drifting {
                mote.x += swing * sway * dt;
                mote.y += (clock * 0.9 + mote.phase * 2.0).cos() * sway * 0.6 * dt;
                mote.x = mote.x.rem_euclid(size.0.max(1.0));
                mote.y = mote.y.rem_euclid(size.1.max(1.0));
                continue;
            }
            mote.y += mote.speed * dt;
            mote.x += (swing * sway + wind) * dt;
            mote.x = mote.x.rem_euclid(size.0.max(1.0));
            if mote.y > size.1 + WRAP_MARGIN {
                respawn.push(index);
            }
        }
        for index in respawn {
            self.motes[index] = self.spawn(size, false);
        }
    }

    pub fn dots(&self) -> impl Iterator<Item = Dot> + '_ {
        let palette = self.kind.palette();
        let clock = self.clock;
        let firefly = self.kind == WeatherKind::Fireflies;
        let heart = self.kind == WeatherKind::Hearts;
        self.motes.iter().map(move |mote| {
            let base = Rgba::hex(palette[mote.tint % palette.len()]);
            let mut alpha = if mote.far { FAR_ALPHA } else { 1.0 };
            if firefly {
                alpha *= 0.65 + 0.35 * (clock * 2.0 + mote.phase).sin();
            }
            Dot {
                x: mote.x.floor() as i32,
                y: mote.y.floor() as i32,
                color: faded(base, alpha),
                heart: heart && !mote.far,
                size: if firefly { FIREFLY_SIZE } else { 1 },
            }
        })
    }

    pub fn draw(
        &self,
        d: &mut impl RaylibDraw,
        to_screen: &dyn Fn(i32, i32) -> (i32, i32),
        pixel: i32,
    ) {
        for dot in self.dots() {
            let tint = color(dot.color);
            if dot.heart {
                for (dx, dy) in HEART_CELLS.iter().chain(std::iter::once(&HEART_TIP)) {
                    let at = to_screen(dot.x + dx, dot.y + dy);
                    d.draw_rectangle(at.0, at.1, pixel, pixel, tint);
                }
            } else {
                let at = to_screen(dot.x, dot.y);
                d.draw_rectangle(at.0, at.1, pixel * dot.size, pixel * dot.size, tint);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{GraphicsSettings, Preset};

    const AREA: (f32, f32) = (300.0, 200.0);

    #[test]
    fn weather_kind_follows_the_theme() {
        let of = |theme| WeatherKind::of(theme);
        assert_eq!(of(Theme::Season(Season::Hiver)), WeatherKind::Snow);
        assert_eq!(of(Theme::Holiday(Holiday::Noel)), WeatherKind::Snow);
        assert_eq!(of(Theme::Holiday(Holiday::NouvelAn)), WeatherKind::Snow);
        assert_eq!(of(Theme::Season(Season::Automne)), WeatherKind::Leaves);
        assert_eq!(
            of(Theme::Holiday(Holiday::Halloween)),
            WeatherKind::DarkLeaves
        );
        assert_eq!(of(Theme::Season(Season::Printemps)), WeatherKind::Petals);
        assert_eq!(of(Theme::Holiday(Holiday::Paques)), WeatherKind::Petals);
        assert_eq!(
            of(Theme::Holiday(Holiday::SaintValentin)),
            WeatherKind::Hearts
        );
        assert_eq!(of(Theme::Season(Season::Ete)), WeatherKind::Fireflies);
        assert_eq!(
            of(Theme::Holiday(Holiday::FeteNationale)),
            WeatherKind::Fireflies
        );
    }

    #[test]
    fn weather_never_exceeds_its_cap() {
        for kind in [
            WeatherKind::Snow,
            WeatherKind::Leaves,
            WeatherKind::Fireflies,
        ] {
            let mut weather = Weather::new(kind, 7);
            for _ in 0..600 {
                weather.advance(1.0 / 60.0, 2.0, AREA, ParticleLevel::Many, 100);
                assert!(weather.len() <= WEATHER_MAX);
                assert!(weather.dots().count() <= WEATHER_MAX);
            }
        }
        assert_eq!(
            Weather::target(WeatherKind::Snow, ParticleLevel::Many, 100),
            WEATHER_MAX
        );
        assert!(
            Weather::target(WeatherKind::Snow, ParticleLevel::Many, 50)
                < Weather::target(WeatherKind::Snow, ParticleLevel::Many, 100)
        );
    }

    #[test]
    fn weather_is_off_in_economy_preset() {
        let level = GraphicsSettings::for_preset(Preset::Economy, false).particles;
        let mut weather = Weather::new(WeatherKind::Snow, 3);
        for _ in 0..60 {
            weather.advance(1.0 / 60.0, 0.0, AREA, level, 100);
        }
        assert!(weather.is_empty());
        assert_eq!(weather.dots().count(), 0);
    }

    #[test]
    fn weather_stays_inside_its_area_and_falls() {
        let mut weather = Weather::new(WeatherKind::Snow, 11);
        for _ in 0..1200 {
            weather.advance(1.0 / 60.0, 3.0, AREA, ParticleLevel::Normal, 100);
            for dot in weather.dots() {
                assert!((0..=AREA.0 as i32).contains(&dot.x));
                assert!(dot.y <= AREA.1 as i32 + WRAP_MARGIN as i32 + 1);
            }
        }
    }
}
