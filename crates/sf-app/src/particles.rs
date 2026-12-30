use crate::graphics::ParticleLevel;
use sf_assets::{Rgba, palette_color};

pub const GRAVITY: f32 = 220.0;
const SPARK_KEYS: [char; 2] = ['m', 'z'];
const SPARK_SPEED: f32 = 60.0;
pub const MIN_LIFE_SECONDS: f32 = 0.35;
pub const MAX_LIFE_SECONDS: f32 = 0.9;
const FADE_FRACTION: f32 = 0.3;
const MIN_SPEED: f32 = 18.0;
const SPEED_PER_RADIUS: f32 = 2.4;
const SAMPLE_COLORS: usize = 8;
pub const FLAME_INTERVAL_SECONDS: f32 = 0.1;
pub const FLAME_LIFE_SECONDS: f32 = 0.4;
pub const DUST_COLORS: [Rgba; 3] = [
    Rgba::hex(0xd9b46c),
    Rgba::hex(0xb38a4a),
    Rgba::hex(0xb4b0b0),
];
pub const FLAME_COLORS: [Rgba; 2] = [
    Rgba {
        r: 255,
        g: 140,
        b: 30,
        a: 255,
    },
    Rgba {
        r: 255,
        g: 210,
        b: 60,
        a: 255,
    },
];
pub const FALLBACK_COLOR: Rgba = Rgba {
    r: 194,
    g: 160,
    b: 96,
    a: 255,
};

#[derive(Clone, Debug)]
pub struct XorShift {
    state: u32,
}

impl XorShift {
    pub fn new(seed: u32) -> XorShift {
        XorShift {
            state: if seed == 0 { 0x9e37_79b9 } else { seed },
        }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub life: f32,
    pub tint: Rgba,
    pub weight: f32,
    pub drag: f32,
    pub size: u8,
}

impl Grain {
    pub fn alpha(&self) -> f32 {
        let remaining = 1.0 - self.age / self.life;
        (remaining / FADE_FRACTION).clamp(0.0, 1.0)
    }
}

pub fn palette_from_rgba(pixels: &[u8]) -> Vec<Rgba> {
    let opaque: Vec<Rgba> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] == 255)
        .map(|pixel| Rgba {
            r: pixel[0],
            g: pixel[1],
            b: pixel[2],
            a: 255,
        })
        .collect();
    if opaque.is_empty() {
        return Vec::new();
    }
    let stride = (opaque.len() / SAMPLE_COLORS).max(1);
    opaque
        .into_iter()
        .step_by(stride)
        .take(SAMPLE_COLORS)
        .collect()
}

#[derive(Clone, Debug)]
pub struct Particles {
    grains: Vec<Grain>,
    rng: XorShift,
    flame_clock: f32,
    trail_clock: f32,
    trail_step: u32,
}

impl Default for Particles {
    fn default() -> Particles {
        Particles::new(0x2545_f491)
    }
}

impl Particles {
    pub fn new(seed: u32) -> Particles {
        Particles {
            grains: Vec::new(),
            rng: XorShift::new(seed),
            flame_clock: 0.0,
            trail_clock: 0.0,
            trail_step: 0,
        }
    }

    pub fn grains(&self) -> &[Grain] {
        &self.grains
    }

    pub fn len(&self) -> usize {
        self.grains.len()
    }

    pub fn is_empty(&self) -> bool {
        self.grains.is_empty()
    }

    pub fn clear(&mut self) {
        self.grains.clear();
    }

    pub(crate) fn retain_mut(&mut self, keep: impl FnMut(&mut Grain) -> bool) {
        self.grains.retain_mut(keep);
    }

    pub fn burst(
        &mut self,
        center: (i32, i32),
        radius: i32,
        palette: &[Rgba],
        level: ParticleLevel,
    ) {
        let room = level.cap().saturating_sub(self.grains.len());
        let count = level.for_blast(radius).min(room);
        let fallback = [FALLBACK_COLOR];
        let palette = if palette.is_empty() {
            &fallback
        } else {
            palette
        };
        let top_speed = MIN_SPEED + SPEED_PER_RADIUS * radius.max(1) as f32;
        for _ in 0..count {
            let angle = self.rng.between(0.0, std::f32::consts::PI);
            let speed = self.rng.between(0.3, 1.0) * top_speed;
            let tint = palette[self.rng.next_u32() as usize % palette.len()];
            let spread = radius.max(1) as f32 * 0.5;
            self.grains.push(Grain {
                x: center.0 as f32 + self.rng.between(-spread, spread),
                y: center.1 as f32 + self.rng.between(-spread, spread) * 0.5,
                vx: angle.cos() * speed,
                vy: -angle.sin() * speed,
                age: 0.0,
                life: self.rng.between(MIN_LIFE_SECONDS, MAX_LIFE_SECONDS),
                tint,
                weight: 1.0,
                drag: 0.0,
                size: 1,
            });
        }
    }

    pub fn ignite(
        &mut self,
        dt: f32,
        level: ParticleLevel,
        heads: impl IntoIterator<Item = (f32, f32)> + Clone,
    ) {
        self.flame_clock += dt.max(0.0);
        while self.flame_clock >= FLAME_INTERVAL_SECONDS {
            self.flame_clock -= FLAME_INTERVAL_SECONDS;
            for head in heads.clone() {
                self.flames(head, level);
            }
        }
    }

    fn flames(&mut self, head: (f32, f32), level: ParticleLevel) {
        let wanted = match level {
            ParticleLevel::None => 0,
            ParticleLevel::Reduced => 1,
            ParticleLevel::Normal | ParticleLevel::Many => 2 + (self.rng.next_u32() & 1) as usize,
        };
        let count = wanted.min(level.cap().saturating_sub(self.grains.len()));
        for _ in 0..count {
            let tint = FLAME_COLORS[(self.rng.next_u32() & 1) as usize];
            self.grains.push(Grain {
                x: head.0 + self.rng.between(-2.0, 2.0),
                y: head.1,
                vx: self.rng.between(-6.0, 6.0),
                vy: self.rng.between(-70.0, -40.0),
                age: 0.0,
                life: FLAME_LIFE_SECONDS,
                tint,
                weight: 1.0,
                drag: 0.0,
                size: 1,
            });
        }
    }

    pub fn sparks(&mut self, at: (i32, i32), count: u32, level: ParticleLevel) {
        let palette: Vec<Rgba> = SPARK_KEYS.into_iter().filter_map(palette_color).collect();
        for index in 0..count {
            let Some(&tint) = palette.get(index as usize % palette.len().max(1)) else {
                return;
            };
            let grain = Grain {
                x: at.0 as f32,
                y: at.1 as f32,
                vx: self.rng.between(-SPARK_SPEED, SPARK_SPEED),
                vy: self.rng.between(-SPARK_SPEED, 0.0),
                age: 0.0,
                life: self.rng.between(MIN_LIFE_SECONDS, MAX_LIFE_SECONDS),
                tint,
                weight: 1.0,
                drag: 0.0,
                size: 1,
            };
            self.emit(grain, level);
        }
    }

    pub(crate) fn roll(&mut self, low: f32, high: f32) -> f32 {
        self.rng.between(low, high)
    }

    pub(crate) fn emit(&mut self, grain: Grain, level: ParticleLevel) {
        if self.grains.len() < level.cap() {
            self.grains.push(grain);
        }
    }

    pub(crate) fn trail_steps_due(&mut self, dt: f32, interval: f32) -> std::ops::Range<u32> {
        self.trail_clock += dt.max(0.0);
        let first = self.trail_step;
        while self.trail_clock >= interval {
            self.trail_clock -= interval;
            self.trail_step = self.trail_step.wrapping_add(1);
        }
        first..self.trail_step
    }

    pub fn advance(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        for grain in &mut self.grains {
            grain.age += dt;
            grain.vy += GRAVITY * grain.weight * dt;
            let slowed = (-grain.drag * dt).exp();
            grain.vx *= slowed;
            grain.vy *= slowed;
            grain.x += grain.vx * dt;
            grain.y += grain.vy * dt;
        }
        self.grains.retain(|grain| grain.age < grain.life);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAND: Rgba = Rgba {
        r: 10,
        g: 20,
        b: 30,
        a: 255,
    };

    fn burst(level: ParticleLevel) -> Particles {
        let mut particles = Particles::new(7);
        particles.burst((50, 50), 20, &[SAND], level);
        particles
    }

    #[test]
    fn burning_units_emit_flames() {
        let mut particles = Particles::new(5);
        particles.ignite(0.1, ParticleLevel::Normal, [(30.0, 40.0)]);
        assert!((2..=3).contains(&particles.len()));
        for grain in particles.grains() {
            assert_eq!(grain.life, FLAME_LIFE_SECONDS);
            assert!(grain.tint.r == 255 && grain.tint.g >= 140 && grain.tint.b <= 60);
            assert!(grain.vy < 0.0);
        }
        particles.ignite(0.04, ParticleLevel::Normal, [(30.0, 40.0)]);
        assert!((2..=3).contains(&particles.len()));
        particles.advance(0.5);
        assert!(particles.is_empty());
        let mut silent = Particles::new(5);
        silent.ignite(1.0, ParticleLevel::None, [(30.0, 40.0)]);
        assert!(silent.is_empty());
        let mut reduced = Particles::new(5);
        reduced.ignite(0.1, ParticleLevel::Reduced, [(30.0, 40.0), (50.0, 40.0)]);
        assert_eq!(reduced.len(), 2);
    }

    #[test]
    fn counts_follow_the_level() {
        assert_eq!(burst(ParticleLevel::None).len(), 0);
        assert_eq!(burst(ParticleLevel::Reduced).len(), 9);
        assert_eq!(burst(ParticleLevel::Normal).len(), 24);
        assert_eq!(burst(ParticleLevel::Many).len(), 60);
    }

    #[test]
    fn small_blasts_throw_fewer_grains() {
        let grains = |radius| {
            let mut particles = Particles::new(7);
            particles.burst((50, 50), radius, &[SAND], ParticleLevel::Normal);
            particles.len()
        };
        assert_eq!(grains(1), 2);
        assert_eq!(grains(10), 24);
        assert_eq!(grains(48), 24);
    }

    #[test]
    fn the_global_cap_is_never_exceeded() {
        let mut particles = Particles::new(3);
        for _ in 0..100 {
            particles.burst((10, 10), 30, &[SAND], ParticleLevel::Many);
            assert!(particles.len() <= ParticleLevel::Many.cap());
        }
        assert_eq!(particles.len(), ParticleLevel::Many.cap());
        let mut small = Particles::new(3);
        for _ in 0..100 {
            small.burst((10, 10), 30, &[SAND], ParticleLevel::Reduced);
        }
        assert_eq!(small.len(), ParticleLevel::Reduced.cap());
    }

    #[test]
    fn grains_take_the_terrain_colors() {
        let particles = burst(ParticleLevel::Normal);
        assert!(particles.grains().iter().all(|grain| grain.tint == SAND));
        let mut fallback = Particles::new(1);
        fallback.burst((0, 0), 5, &[], ParticleLevel::Reduced);
        assert!(
            fallback
                .grains()
                .iter()
                .all(|grain| grain.tint == FALLBACK_COLOR)
        );
    }

    #[test]
    fn grains_fall_and_expire_in_real_time() {
        for rate in [30, 60, 144] {
            let mut particles = burst(ParticleLevel::Many);
            let dt = 1.0 / rate as f32;
            for _ in 0..(rate as f32 * (MAX_LIFE_SECONDS + 0.1)) as usize {
                particles.advance(dt);
            }
            assert!(particles.is_empty(), "{rate}");
        }
    }

    #[test]
    fn gravity_pulls_grains_down() {
        let mut particles = Particles::new(5);
        particles.burst((0, 0), 10, &[SAND], ParticleLevel::Reduced);
        let before: Vec<f32> = particles.grains().iter().map(|grain| grain.vy).collect();
        particles.advance(0.1);
        for (grain, old) in particles.grains().iter().zip(before) {
            assert!(grain.vy > old);
        }
    }

    #[test]
    fn same_seed_gives_the_same_grains() {
        assert_eq!(
            burst(ParticleLevel::Normal).grains(),
            burst(ParticleLevel::Normal).grains()
        );
    }

    #[test]
    fn random_values_stay_in_range() {
        let mut rng = XorShift::new(0);
        for _ in 0..1000 {
            let value = rng.between(2.0, 3.0);
            assert!((2.0..3.0).contains(&value));
        }
    }

    #[test]
    fn fade_applies_only_at_the_end_of_life() {
        let mut grain = Grain {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            age: 0.0,
            life: 1.0,
            tint: SAND,
            weight: 1.0,
            drag: 0.0,
            size: 1,
        };
        assert_eq!(grain.alpha(), 1.0);
        grain.age = 0.9;
        assert!(grain.alpha() < 0.5);
    }

    #[test]
    fn palette_keeps_opaque_pixels_only() {
        let pixels = [0, 0, 0, 0, 5, 6, 7, 255, 0, 0, 0, 0, 8, 9, 10, 255];
        let palette = palette_from_rgba(&pixels);
        assert_eq!(palette.len(), 2);
        assert_eq!((palette[0].r, palette[1].g), (5, 9));
        assert!(palette_from_rgba(&[0, 0, 0, 0]).is_empty());
        assert!(palette_from_rgba(&[]).is_empty());
    }
}
