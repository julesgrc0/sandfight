use crate::graphics::ParticleLevel;
use sf_sim::{Material, World};

pub const MAX_RIPPLES: usize = 32;
pub const SPLASH_SPEED: f32 = 12.0;
pub const SPLASH_SECONDS: f32 = 0.8;
pub const WAKE_SPEED: f32 = 6.0;
pub const WAKE_SECONDS: f32 = 0.4;
const WAKE_LIFE_SECONDS: f32 = 0.5;
const SURFACE_REACH: i32 = 12;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ripple {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub speed: f32,
    pub life: f32,
}

impl Ripple {
    pub fn reach(&self) -> f32 {
        self.speed * self.age
    }

    pub fn alpha(&self) -> f32 {
        (1.0 - self.age / self.life).clamp(0.0, 1.0)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RippleMode {
    pub animated: bool,
    pub level: ParticleLevel,
}

impl RippleMode {
    fn enabled(self) -> bool {
        self.animated && self.level != ParticleLevel::None
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Swimmer {
    pub unit: u8,
    pub wet: bool,
    pub floating: bool,
    pub moving: bool,
    pub x: f32,
    pub surface: f32,
}

#[derive(Copy, Clone, Debug, Default)]
struct Wake {
    seen: bool,
    wet: bool,
    elapsed: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Ripples {
    waves: Vec<Ripple>,
    wakes: Vec<Wake>,
}

impl Ripples {
    pub fn new() -> Ripples {
        Ripples::default()
    }

    pub fn waves(&self) -> &[Ripple] {
        &self.waves
    }

    pub fn clear(&mut self) {
        self.waves.clear();
        self.wakes.clear();
    }

    pub fn splash(&mut self, x: f32, surface: f32, mode: RippleMode) {
        self.push(x, surface, (SPLASH_SPEED, SPLASH_SECONDS), mode);
    }

    fn push(&mut self, x: f32, y: f32, (speed, life): (f32, f32), mode: RippleMode) {
        if !mode.enabled() {
            return;
        }
        if self.waves.len() >= MAX_RIPPLES {
            self.waves.remove(0);
        }
        self.waves.push(Ripple {
            x,
            y,
            age: 0.0,
            speed,
            life,
        });
    }

    pub fn observe(&mut self, swimmer: Swimmer, mode: RippleMode, dt: f32) {
        let index = usize::from(swimmer.unit);
        if self.wakes.len() <= index {
            self.wakes.resize(index + 1, Wake::default());
        }
        let wake = &mut self.wakes[index];
        let was_wet = if wake.seen { wake.wet } else { swimmer.wet };
        wake.seen = true;
        wake.wet = swimmer.wet;
        let swimming = swimmer.wet && swimmer.floating && swimmer.moving;
        let mut ride = false;
        if swimming {
            wake.elapsed += dt.max(0.0);
            if wake.elapsed >= WAKE_SECONDS {
                wake.elapsed -= WAKE_SECONDS;
                ride = true;
            }
        } else {
            wake.elapsed = 0.0;
        }
        if swimmer.wet && !was_wet {
            self.splash(swimmer.x, swimmer.surface, mode);
        } else if ride {
            self.push(
                swimmer.x,
                swimmer.surface,
                (WAKE_SPEED, WAKE_LIFE_SECONDS),
                mode,
            );
        }
    }

    pub fn advance(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        for wave in &mut self.waves {
            wave.age += dt;
        }
        self.waves.retain(|wave| wave.age < wave.life);
    }
}

pub fn surface_row(world: &World, x: i32, from_row: i32) -> Option<i32> {
    let x = x.clamp(0, world.width() - 1);
    let mut row = (0..=SURFACE_REACH)
        .map(|rise| from_row - rise)
        .find(|&row| world.material(x, row) == Material::Water)?;
    while row > 0 && world.material(x, row - 1) == Material::Water {
        row -= 1;
    }
    Some(row)
}

pub fn blast_surface(world: &World, x: i32, y: i32, radius: i32) -> Option<i32> {
    (y - radius..=y + radius).find(|&row| {
        world.material(x, row) == Material::Water && world.material(x, row - 1) != Material::Water
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::Cell;

    const MODE: RippleMode = RippleMode {
        animated: true,
        level: ParticleLevel::Normal,
    };

    fn swimmer(wet: bool, moving: bool) -> Swimmer {
        Swimmer {
            unit: 0,
            wet,
            floating: wet,
            moving,
            x: 40.0,
            surface: 100.0,
        }
    }

    #[test]
    fn entering_water_starts_a_ripple() {
        let mut ripples = Ripples::new();
        ripples.observe(swimmer(false, false), MODE, 0.016);
        assert!(ripples.waves().is_empty());
        ripples.observe(swimmer(true, false), MODE, 0.016);
        assert_eq!(ripples.waves().len(), 1);
        let wave = ripples.waves()[0];
        assert_eq!((wave.x, wave.y), (40.0, 100.0));
        assert_eq!(wave.speed, 12.0);
        ripples.observe(swimmer(true, false), MODE, 0.016);
        assert_eq!(ripples.waves().len(), 1);
    }

    #[test]
    fn units_already_in_water_do_not_splash_when_first_seen() {
        let mut ripples = Ripples::new();
        ripples.observe(swimmer(true, false), MODE, 0.016);
        assert!(ripples.waves().is_empty());
    }

    #[test]
    fn moving_swimmers_leave_a_small_wake_every_400_milliseconds() {
        let mut ripples = Ripples::new();
        ripples.observe(swimmer(true, true), MODE, 0.0);
        for _ in 0..4 {
            ripples.observe(swimmer(true, true), MODE, 0.1);
        }
        assert_eq!(ripples.waves().len(), 1);
        assert!(ripples.waves()[0].speed < SPLASH_SPEED);
        ripples.observe(swimmer(true, false), MODE, 0.3);
        ripples.observe(swimmer(true, true), MODE, 0.3);
        assert_eq!(ripples.waves().len(), 1);
    }

    #[test]
    fn ripples_fade_and_expire() {
        let mut ripples = Ripples::new();
        ripples.splash(10.0, 20.0, MODE);
        assert_eq!(ripples.waves()[0].alpha(), 1.0);
        ripples.advance(0.4);
        let wave = ripples.waves()[0];
        assert!((wave.alpha() - 0.5).abs() < 0.001);
        assert!((wave.reach() - 4.8).abs() < 0.001);
        ripples.advance(0.5);
        assert!(ripples.waves().is_empty());
    }

    #[test]
    fn ripples_are_capped() {
        let mut ripples = Ripples::new();
        for index in 0..100 {
            ripples.splash(index as f32, 20.0, MODE);
        }
        assert_eq!(ripples.waves().len(), MAX_RIPPLES);
        assert_eq!(ripples.waves()[MAX_RIPPLES - 1].x, 99.0);
    }

    #[test]
    fn no_ripples_without_animations() {
        let mut ripples = Ripples::new();
        for mode in [
            RippleMode {
                animated: false,
                level: ParticleLevel::Many,
            },
            RippleMode {
                animated: true,
                level: ParticleLevel::None,
            },
        ] {
            ripples.splash(10.0, 20.0, mode);
            ripples.observe(swimmer(false, false), mode, 0.1);
            ripples.observe(swimmer(true, true), mode, 0.5);
            assert!(ripples.waves().is_empty());
        }
    }

    fn pond() -> World {
        let mut world = World::new(20, 40, 1);
        for y in 20..30 {
            for x in 0..20 {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
            }
        }
        world
    }

    #[test]
    fn the_surface_is_the_top_of_the_water_column() {
        let world = pond();
        assert_eq!(surface_row(&world, 5, 26), Some(20));
        assert_eq!(surface_row(&world, 5, 20), Some(20));
        assert_eq!(surface_row(&world, 5, 10), None);
        assert_eq!(blast_surface(&world, 5, 18, 4), Some(20));
        assert_eq!(blast_surface(&world, 5, 5, 4), None);
    }
}
