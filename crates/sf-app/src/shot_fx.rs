use crate::graphics::ParticleLevel;
use crate::particles::{DUST_COLORS, FLAME_COLORS, Grain, Particles};
use sf_assets::Rgba;
use sf_game::{Facing, Load, Unit, Vehicle, WeaponKind};

pub const TRAIL_INTERVAL_SECONDS: f32 = 0.03;
const SHARD_LIFE: (f32, f32) = (0.08, 0.2);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShotFx {
    Gunshot,
    Launcher,
    Toss,
    Energy,
    Swing,
    Dust,
    Flare,
    Spray,
    Quiet,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Muzzle {
    pub at: (f32, f32),
    pub aim: (f32, f32),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Trail {
    Rocket,
    Bomb,
    Fuse,
    Fire,
    Holy,
    Shed(Rgba),
    None,
}

const MUZZLE_REACH: f32 = 8.0;
const TRAIL_DRIFT: f32 = 0.1;
const FUSE_SPARK_EVERY: u32 = 3;
const SHED_EVERY: u32 = 3;
const SHED_LIFE: f32 = 0.5;
const HOLY_LIFE: (f32, f32) = (0.2, 0.45);
const HOLY_GOLD: [Rgba; 2] = [Rgba::hex(0xffd23f), Rgba::hex(0xfff0a0)];
const SHED_SAND: Rgba = Rgba::hex(0xd9b46c);
const SHED_WATER: Rgba = Rgba::hex(0x3fa0e0);
const SHED_ACID: Rgba = Rgba::hex(0x78c832);
const SMOKE_LIFE: (f32, f32) = (0.6, 1.4);
const DUST_LIFE: (f32, f32) = (0.25, 0.5);
const CASING_LIFE: f32 = 0.6;
const SMOKE_WEIGHT: f32 = -0.05;
const SMOKE_DRAG: f32 = 2.0;
const SPARK_DRAG: f32 = 4.0;
const SWING_REACH: f32 = 3.0;
const SWING_ARC: f32 = std::f32::consts::FRAC_PI_3;
const WHITE: Rgba = Rgba::hex(0xfffaf0);
const YELLOW: Rgba = Rgba::hex(0xffd23f);
const ORANGE: Rgba = Rgba::hex(0xff8a1f);
const RED: Rgba = Rgba::hex(0xe0381f);
const CYAN: Rgba = Rgba::hex(0x7fd0e8);
pub(crate) const SMOKE_COLORS: [Rgba; 2] = [Rgba::hex(0xb4b0b0), Rgba::hex(0x82808a)];
const GUN_COLORS: [Rgba; 2] = [WHITE, YELLOW];
pub(crate) const ENERGY_COLORS: [Rgba; 2] = [CYAN, WHITE];
const FIST_COLORS: [Rgba; 2] = [RED, WHITE];
const BAT_COLORS: [Rgba; 1] = [WHITE];
const FLARE_COLORS: [Rgba; 2] = [RED, ORANGE];

pub fn shot_fx(weapon: WeaponKind) -> ShotFx {
    match weapon {
        WeaponKind::Rifle | WeaponKind::MachineGun => ShotFx::Gunshot,
        WeaponKind::Rocket | WeaponKind::HomingMissile | WeaponKind::GrenadeLauncher => {
            ShotFx::Launcher
        }
        WeaponKind::Grenade
        | WeaponKind::FragGrenade
        | WeaponKind::BlessedGrenade
        | WeaponKind::Banana
        | WeaponKind::SandBomb
        | WeaponKind::WaterBomb
        | WeaponKind::LavaCocktail
        | WeaponKind::AcidFlask
        | WeaponKind::Dynamite
        | WeaponKind::Mine
        | WeaponKind::Sheep => ShotFx::Toss,
        WeaponKind::XRay
        | WeaponKind::Teleporter
        | WeaponKind::Clone
        | WeaponKind::Bubble
        | WeaponKind::TimePill => ShotFx::Energy,
        WeaponKind::Fist | WeaponKind::Bat => ShotFx::Swing,
        WeaponKind::Drill
        | WeaponKind::RockWall
        | WeaponKind::Girder
        | WeaponKind::Turret
        | WeaponKind::Stairs
        | WeaponKind::Fort
        | WeaponKind::Interceptor
        | WeaponKind::Tesla
        | WeaponKind::Fan => ShotFx::Dust,
        WeaponKind::Airstrike | WeaponKind::Napalm | WeaponKind::AtomicBomb => ShotFx::Flare,
        WeaponKind::Grapple => ShotFx::Quiet,
    }
}

fn aim_of(degrees: f32, facing: Facing) -> (f32, f32) {
    let radians = degrees.to_radians();
    let side = match facing {
        Facing::Right => 1.0,
        Facing::Left => -1.0,
    };
    (radians.cos() * side, -radians.sin())
}

pub fn vehicle_muzzle(vehicle: &Vehicle) -> Muzzle {
    let at = vehicle.muzzle();
    Muzzle {
        at: (at.x as f32, at.y as f32),
        aim: aim_of(vehicle.aim_tenths as f32 / 10.0, vehicle.facing),
    }
}

pub fn unit_muzzle(unit: &Unit) -> Muzzle {
    let center = unit.center();
    let aim = aim_of(unit.aim_degrees as f32, unit.facing);
    Muzzle {
        at: (
            center.x as f32 + aim.0 * MUZZLE_REACH,
            center.y as f32 + aim.1 * MUZZLE_REACH,
        ),
        aim,
    }
}

pub fn muzzle_toward(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0.hypot(along.1);
    if length <= MUZZLE_REACH {
        return to;
    }
    let share = MUZZLE_REACH / length;
    (from.0 + along.0 * share, from.1 + along.1 * share)
}

pub fn trail_of(weapon: WeaponKind, load: Load) -> Trail {
    match load {
        Load::Shell => return Trail::Bomb,
        Load::Cruise(_) => return Trail::Rocket,
        Load::Shard | Load::Bullet | Load::Banana | Load::Girder(_) | Load::Kit(_) => {
            return Trail::None;
        }
        Load::Weapon => {}
    }
    match weapon {
        WeaponKind::Rocket | WeaponKind::HomingMissile | WeaponKind::Airstrike => Trail::Rocket,
        WeaponKind::AtomicBomb | WeaponKind::GrenadeLauncher => Trail::Bomb,
        WeaponKind::Grenade | WeaponKind::FragGrenade | WeaponKind::Dynamite => Trail::Fuse,
        WeaponKind::BlessedGrenade => Trail::Holy,
        WeaponKind::Napalm => Trail::Fire,
        WeaponKind::SandBomb => Trail::Shed(SHED_SAND),
        WeaponKind::WaterBomb => Trail::Shed(SHED_WATER),
        WeaponKind::LavaCocktail => Trail::Shed(FLAME_COLORS[0]),
        WeaponKind::AcidFlask => Trail::Shed(SHED_ACID),
        _ => Trail::None,
    }
}

pub(crate) fn scaled(normal: usize, level: ParticleLevel) -> usize {
    match level {
        ParticleLevel::None => 0,
        ParticleLevel::Reduced => normal.div_ceil(2),
        ParticleLevel::Normal => normal,
        ParticleLevel::Many => (normal * 3).div_ceil(2),
    }
}

fn pick(tints: &[Rgba], index: usize) -> Rgba {
    tints[index % tints.len()]
}

fn turned((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

fn grain(at: (f32, f32), velocity: (f32, f32), life: f32, tint: Rgba) -> Grain {
    Grain {
        x: at.0,
        y: at.1,
        vx: velocity.0,
        vy: velocity.1,
        age: 0.0,
        life,
        tint,
        weight: 0.0,
        drag: 0.0,
        size: 1,
    }
}

fn smoke(at: (f32, f32), velocity: (f32, f32), life: f32, tint: Rgba, size: u8) -> Grain {
    Grain {
        weight: SMOKE_WEIGHT,
        drag: SMOKE_DRAG,
        size,
        ..grain(at, velocity, life, tint)
    }
}

impl Particles {
    pub fn drill(&mut self, face: &Muzzle, palette: &[Rgba], rocky: bool, level: ParticleLevel) {
        if level == ParticleLevel::None {
            return;
        }
        let tints = if palette.is_empty() {
            &DUST_COLORS[..]
        } else {
            palette
        };
        for index in 0..scaled(5, level) {
            let velocity = self.spray(face.aim, (15.0, 40.0), 0.6);
            let life = self.roll(DUST_LIFE.0, DUST_LIFE.1);
            let chip = grain(face.at, velocity, life, pick(tints, index));
            self.emit(
                Grain {
                    weight: 0.5,
                    ..chip
                },
                level,
            );
        }
        if self.roll(0.0, 1.0) < 0.5 {
            let velocity = self.drift(face.aim, (6.0, 14.0));
            let life = self.roll(SMOKE_LIFE.0, SMOKE_LIFE.1);
            self.emit(smoke(face.at, velocity, life, DUST_COLORS[0], 2), level);
        }
        if rocky {
            let at = (face.at.0 as i32, face.at.1 as i32);
            self.sparks(at, scaled(3, level) as u32, level);
        }
    }

    pub fn shoot(&mut self, muzzle: &Muzzle, fx: ShotFx, level: ParticleLevel) {
        match fx {
            ShotFx::Gunshot => self.gunshot(muzzle, level),
            ShotFx::Launcher => self.launch(muzzle, level),
            ShotFx::Toss => self.dust(muzzle, 3, level),
            ShotFx::Energy => self.energy(muzzle, level),
            ShotFx::Swing => self.swing(muzzle, &BAT_COLORS, level),
            ShotFx::Dust => self.dust(muzzle, 6, level),
            ShotFx::Flare => self.flare(muzzle, level),
            ShotFx::Spray => self.water_spray(muzzle, level),
            ShotFx::Quiet => {}
        }
    }

    pub fn shoot_weapon(&mut self, muzzle: &Muzzle, weapon: WeaponKind, level: ParticleLevel) {
        if weapon == WeaponKind::Fist {
            self.swing(muzzle, &FIST_COLORS, level);
        } else {
            self.shoot(muzzle, shot_fx(weapon), level);
        }
    }

    pub fn trail(
        &mut self,
        dt: f32,
        level: ParticleLevel,
        flights: impl IntoIterator<Item = ((f32, f32), (f32, f32), Trail)>,
    ) {
        let steps = self.trail_steps_due(dt, TRAIL_INTERVAL_SECONDS);
        if steps.is_empty() || level == ParticleLevel::None {
            return;
        }
        let flights: Vec<_> = flights.into_iter().collect();
        for step in steps {
            for &(at, velocity, trail) in &flights {
                self.puff(at, velocity, trail, step, level);
            }
        }
    }

    fn puff(
        &mut self,
        at: (f32, f32),
        velocity: (f32, f32),
        trail: Trail,
        step: u32,
        level: ParticleLevel,
    ) {
        let back = (-velocity.0 * TRAIL_DRIFT, -velocity.1 * TRAIL_DRIFT);
        let life = self.roll(SMOKE_LIFE.0, SMOKE_LIFE.1);
        let flash = self.roll(SHARD_LIFE.0, SHARD_LIFE.1);
        let tint = pick(&SMOKE_COLORS, step as usize);
        let flame = pick(&FLAME_COLORS, step as usize);
        match trail {
            Trail::Rocket => {
                self.emit(smoke(at, back, life, tint, 2), level);
                self.emit(grain(at, back, flash, flame), level);
            }
            Trail::Bomb => self.emit(smoke(at, back, life, tint, 1), level),
            Trail::Fuse if step.is_multiple_of(FUSE_SPARK_EVERY) => {
                self.emit(grain(at, back, flash, YELLOW), level);
            }
            Trail::Fire => self.emit(grain(at, back, flash, flame), level),
            Trail::Holy => {
                let velocity = (self.roll(-14.0, 14.0), self.roll(-14.0, 14.0));
                let life = self.roll(HOLY_LIFE.0, HOLY_LIFE.1);
                let gold = pick(&HOLY_GOLD, step as usize);
                self.emit(grain(at, velocity, life, gold), level);
            }
            Trail::Shed(matter) if step.is_multiple_of(SHED_EVERY) => {
                let drop = grain(at, back, SHED_LIFE, matter);
                self.emit(
                    Grain {
                        weight: 1.0,
                        ..drop
                    },
                    level,
                );
            }
            Trail::Fuse | Trail::Shed(_) | Trail::None => {}
        }
    }

    fn spray(&mut self, aim: (f32, f32), speed: (f32, f32), spread: f32) -> (f32, f32) {
        let (x, y) = turned(aim, self.roll(-spread, spread));
        let speed = self.roll(speed.0, speed.1);
        (x * speed, y * speed)
    }

    fn drift(&mut self, aim: (f32, f32), speed: (f32, f32)) -> (f32, f32) {
        let speed = self.roll(speed.0, speed.1);
        (
            aim.0 * speed + self.roll(-2.0, 2.0),
            aim.1 * speed + self.roll(-2.0, 2.0),
        )
    }

    fn gunshot(&mut self, muzzle: &Muzzle, level: ParticleLevel) {
        for index in 0..scaled(5, level) {
            let velocity = self.spray(muzzle.aim, (40.0, 90.0), 0.25);
            let life = self.roll(SHARD_LIFE.0, SHARD_LIFE.1);
            let shard = grain(muzzle.at, velocity, life, pick(&GUN_COLORS, index));
            self.emit(
                Grain {
                    drag: SPARK_DRAG,
                    ..shard
                },
                level,
            );
        }
        for index in 0..scaled(2, level) {
            let velocity = self.drift(muzzle.aim, (6.0, 14.0));
            let life = self.roll(SMOKE_LIFE.0, SMOKE_LIFE.1);
            let tint = pick(&SMOKE_COLORS, index);
            self.emit(smoke(muzzle.at, velocity, life, tint, 1), level);
        }
        for _ in 0..scaled(1, level) {
            let velocity = (
                -muzzle.aim.0 * self.roll(15.0, 30.0),
                self.roll(-60.0, -35.0),
            );
            let casing = grain(muzzle.at, velocity, CASING_LIFE, YELLOW);
            self.emit(
                Grain {
                    weight: 1.0,
                    ..casing
                },
                level,
            );
        }
    }

    fn launch(&mut self, muzzle: &Muzzle, level: ParticleLevel) {
        for index in 0..scaled(8, level) {
            let velocity = self.spray(muzzle.aim, (30.0, 70.0), 0.35);
            let life = self.roll(SHARD_LIFE.0, SHARD_LIFE.1);
            let tint = pick(&FLAME_COLORS, index);
            self.emit(grain(muzzle.at, velocity, life, tint), level);
        }
        let puffs = scaled(10, level);
        let behind = (puffs * 3).div_ceil(5);
        for index in 0..puffs {
            let speed = if index < behind {
                (-40.0, -12.0)
            } else {
                (8.0, 20.0)
            };
            let velocity = self.drift(muzzle.aim, speed);
            let life = self.roll(SMOKE_LIFE.0, SMOKE_LIFE.1);
            let tint = pick(&SMOKE_COLORS, index);
            self.emit(smoke(muzzle.at, velocity, life, tint, 2), level);
        }
    }

    fn dust(&mut self, muzzle: &Muzzle, normal: usize, level: ParticleLevel) {
        for index in 0..scaled(normal, level) {
            let velocity = self.spray(muzzle.aim, (10.0, 30.0), 0.8);
            let life = self.roll(DUST_LIFE.0, DUST_LIFE.1);
            let speck = grain(muzzle.at, velocity, life, pick(&DUST_COLORS, index));
            self.emit(
                Grain {
                    weight: 0.5,
                    ..speck
                },
                level,
            );
        }
    }

    fn water_spray(&mut self, muzzle: &Muzzle, level: ParticleLevel) {
        for index in 0..scaled(16, level) {
            let velocity = self.spray(muzzle.aim, (25.0, 65.0), 0.7);
            let life = self.roll(DUST_LIFE.0, DUST_LIFE.1);
            let drop = grain(muzzle.at, velocity, life, pick(&ENERGY_COLORS, index));
            self.emit(
                Grain {
                    weight: 1.0,
                    ..drop
                },
                level,
            );
        }
    }

    fn energy(&mut self, muzzle: &Muzzle, level: ParticleLevel) {
        for index in 0..scaled(6, level) {
            let velocity = self.spray(muzzle.aim, (15.0, 35.0), std::f32::consts::PI);
            let life = self.roll(SHARD_LIFE.0, SHARD_LIFE.1);
            let tint = pick(&ENERGY_COLORS, index);
            self.emit(grain(muzzle.at, velocity, life, tint), level);
        }
    }

    fn swing(&mut self, muzzle: &Muzzle, tints: &[Rgba], level: ParticleLevel) {
        let count = scaled(5, level);
        for index in 0..count {
            let along = index as f32 / count.saturating_sub(1).max(1) as f32;
            let (x, y) = turned(muzzle.aim, SWING_ARC * (2.0 * along - 1.0));
            let at = (muzzle.at.0 + x * SWING_REACH, muzzle.at.1 + y * SWING_REACH);
            let life = self.roll(SHARD_LIFE.0, SHARD_LIFE.1);
            self.emit(
                grain(at, (x * 20.0, y * 20.0), life, pick(tints, index)),
                level,
            );
        }
    }

    fn flare(&mut self, muzzle: &Muzzle, level: ParticleLevel) {
        for index in 0..scaled(8, level) {
            let velocity = (self.roll(-6.0, 6.0), self.roll(-30.0, -15.0));
            let life = self.roll(SMOKE_LIFE.0, SMOKE_LIFE.1);
            let puff = smoke(muzzle.at, velocity, life, pick(&FLARE_COLORS, index), 1);
            self.emit(Grain { drag: 1.0, ..puff }, level);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::IVec2;

    const RIGHT: Muzzle = Muzzle {
        at: (50.0, 50.0),
        aim: (1.0, 0.0),
    };
    const LEFT: Muzzle = Muzzle {
        at: (50.0, 50.0),
        aim: (-1.0, 0.0),
    };

    fn shot(muzzle: &Muzzle, fx: ShotFx, level: ParticleLevel) -> Particles {
        let mut particles = Particles::new(11);
        particles.shoot(muzzle, fx, level);
        particles
    }

    #[test]
    fn every_weapon_has_a_shot_effect() {
        for weapon in WeaponKind::ALL {
            let quiet = shot_fx(weapon) == ShotFx::Quiet;
            assert_eq!(quiet, weapon == WeaponKind::Grapple, "{weapon:?}");
            let grains = shot(&RIGHT, shot_fx(weapon), ParticleLevel::Normal);
            assert_eq!(grains.is_empty(), quiet, "{weapon:?}");
        }
    }

    #[test]
    fn no_level_no_grain() {
        for weapon in WeaponKind::ALL {
            let mut particles = Particles::new(2);
            particles.shoot_weapon(&RIGHT, weapon, ParticleLevel::None);
            assert!(particles.is_empty(), "{weapon:?}");
        }
        let mut particles = Particles::new(2);
        particles.trail(
            1.0,
            ParticleLevel::None,
            [((5.0, 5.0), (10.0, 0.0), Trail::Rocket)],
        );
        assert!(particles.is_empty());
    }

    #[test]
    fn counts_follow_the_level() {
        let count = |level| shot(&RIGHT, ShotFx::Launcher, level).len();
        assert_eq!(count(ParticleLevel::None), 0);
        assert_eq!(count(ParticleLevel::Reduced), 9);
        assert_eq!(count(ParticleLevel::Normal), 18);
        assert_eq!(count(ParticleLevel::Many), 27);
    }

    #[test]
    fn a_left_shot_spits_left() {
        let particles = shot(&LEFT, ShotFx::Gunshot, ParticleLevel::Normal);
        let shards: Vec<f32> = particles
            .grains()
            .iter()
            .filter(|grain| grain.life <= SHARD_LIFE.1)
            .map(|grain| grain.vx)
            .collect();
        assert_eq!(shards.len(), 5);
        assert!(shards.iter().sum::<f32>() < 0.0);
    }

    #[test]
    fn a_fist_swings_red_and_a_bat_white() {
        let red = Rgba::hex(0xe0381f);
        let tints = |weapon| {
            let mut particles = Particles::new(4);
            particles.shoot_weapon(&RIGHT, weapon, ParticleLevel::Normal);
            assert_eq!(particles.len(), 5);
            particles
                .grains()
                .iter()
                .map(|grain| grain.tint)
                .collect::<Vec<_>>()
        };
        assert!(tints(WeaponKind::Fist).contains(&red));
        assert!(!tints(WeaponKind::Bat).contains(&red));
    }

    #[test]
    fn smoke_rises() {
        let mut particles = shot(&RIGHT, ShotFx::Launcher, ParticleLevel::Normal);
        let smoke = |particles: &Particles| {
            particles
                .grains()
                .iter()
                .filter(|grain| grain.size == 2)
                .map(|grain| grain.y)
                .collect::<Vec<f32>>()
        };
        let before = smoke(&particles);
        assert_eq!(before.len(), 10);
        for _ in 0..50 {
            particles.advance(0.01);
        }
        let after = smoke(&particles);
        assert_eq!(after.len(), 10);
        for (now, then) in after.iter().zip(before) {
            assert!(*now < then, "{now} {then}");
        }
    }

    #[test]
    fn a_long_burst_stays_under_the_cap() {
        for level in [ParticleLevel::Reduced, ParticleLevel::Many] {
            let mut particles = Particles::new(3);
            for _ in 0..500 {
                particles.shoot(&RIGHT, ShotFx::Gunshot, level);
                particles.trail(0.05, level, [((5.0, 5.0), (10.0, 0.0), Trail::Rocket)]);
                assert!(particles.len() <= level.cap());
            }
            assert_eq!(particles.len(), level.cap());
        }
    }

    #[test]
    fn a_thrown_bomb_sheds_its_matter_every_third_step() {
        for weapon in [
            WeaponKind::SandBomb,
            WeaponKind::WaterBomb,
            WeaponKind::LavaCocktail,
            WeaponKind::AcidFlask,
        ] {
            let trail = trail_of(weapon, Load::Weapon);
            assert!(matches!(trail, Trail::Shed(_)), "{weapon:?}");
            let flown = |level| {
                let mut particles = Particles::new(6);
                for _ in 0..9 {
                    particles.trail(
                        TRAIL_INTERVAL_SECONDS,
                        level,
                        [((80.0, 40.0), (100.0, 0.0), trail)],
                    );
                }
                particles
            };
            assert_eq!(flown(ParticleLevel::Normal).len(), 3, "{weapon:?}");
            assert!(
                flown(ParticleLevel::Normal)
                    .grains()
                    .iter()
                    .all(|g| g.weight == 1.0)
            );
            assert!(flown(ParticleLevel::None).is_empty());
        }
    }

    #[test]
    fn launched_grenades_smoke_and_the_blessed_one_sparkles_gold() {
        assert_eq!(
            trail_of(WeaponKind::GrenadeLauncher, Load::Weapon),
            Trail::Bomb
        );
        assert_eq!(
            trail_of(WeaponKind::BlessedGrenade, Load::Weapon),
            Trail::Holy
        );
        let mut particles = Particles::new(6);
        particles.trail(
            TRAIL_INTERVAL_SECONDS * 2.5,
            ParticleLevel::Normal,
            [((80.0, 40.0), (100.0, 0.0), Trail::Holy)],
        );
        assert_eq!(particles.len(), 2);
        assert!(
            particles
                .grains()
                .iter()
                .all(|g| HOLY_GOLD.contains(&g.tint))
        );
    }

    #[test]
    fn a_rocket_leaves_smoke_behind_it() {
        let mut particles = Particles::new(6);
        let trail = trail_of(WeaponKind::Rocket, Load::Weapon);
        particles.trail(
            TRAIL_INTERVAL_SECONDS,
            ParticleLevel::Normal,
            [((80.0, 40.0), (200.0, 0.0), trail)],
        );
        assert_eq!(particles.len(), 2);
        assert!(particles.grains().iter().any(|grain| grain.size == 2));
        for grain in particles.grains() {
            assert_eq!((grain.x, grain.y), (80.0, 40.0));
            assert!(grain.vx < 0.0);
        }
        particles.trail(1.0, ParticleLevel::Normal, []);
        assert_eq!(particles.len(), 2);
    }

    #[test]
    fn a_fuse_sparks_one_step_in_three() {
        let mut particles = Particles::new(6);
        for _ in 0..9 {
            particles.trail(
                TRAIL_INTERVAL_SECONDS,
                ParticleLevel::Normal,
                [((8.0, 4.0), (0.0, 0.0), Trail::Fuse)],
            );
        }
        assert_eq!(particles.len(), 3);
    }

    #[test]
    fn a_rolling_mine_leaves_nothing() {
        let mut particles = Particles::new(6);
        let trail = trail_of(WeaponKind::Mine, Load::Weapon);
        assert_eq!(trail, Trail::None);
        particles.trail(1.0, ParticleLevel::Many, [((8.0, 4.0), (30.0, 0.0), trail)]);
        assert!(particles.is_empty());
    }

    #[test]
    fn fragments_leave_no_trail() {
        for load in [Load::Shard, Load::Bullet, Load::Banana] {
            assert_eq!(trail_of(WeaponKind::FragGrenade, load), Trail::None);
        }
        assert_eq!(trail_of(WeaponKind::Rocket, Load::Shell), Trail::Bomb);
        assert_eq!(trail_of(WeaponKind::Airstrike, Load::Weapon), Trail::Rocket);
        assert_eq!(trail_of(WeaponKind::AtomicBomb, Load::Weapon), Trail::Bomb);
        assert_eq!(trail_of(WeaponKind::Napalm, Load::Weapon), Trail::Fire);
    }

    #[test]
    fn the_muzzle_follows_the_aim_and_the_facing() {
        let mut unit = Unit::new(0, 0, IVec2 { x: 40, y: 40 }, 100);
        let center = unit.center();
        unit.aim_degrees = 0;
        unit.facing = Facing::Left;
        let muzzle = unit_muzzle(&unit);
        assert_eq!(muzzle.at, (center.x as f32 - 8.0, center.y as f32));
        assert_eq!(muzzle.aim.0, -1.0);
        unit.facing = Facing::Right;
        unit.aim_degrees = 90;
        let up = unit_muzzle(&unit);
        assert!((up.at.1 - (center.y as f32 - 8.0)).abs() < 0.01);
    }
}
