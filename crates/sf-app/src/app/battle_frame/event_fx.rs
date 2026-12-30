use crate::effects::Effects;
use crate::graphics::{GraphicsSettings, ParticleLevel};
use crate::particles::{DUST_COLORS, FLAME_COLORS, Grain, Particles};
use crate::shot_fx::{SMOKE_COLORS, scaled};
use crate::staging::Wave;
use sf_assets::Rgba;
use sf_game::{Game, GameEvent, WeaponKind};

const SAND: [Rgba; 2] = [Rgba::hex(0xd9b46c), Rgba::hex(0xb38a4a)];
const WATER: [Rgba; 2] = [Rgba::hex(0x3fa0e0), Rgba::hex(0x7fd0e8)];
const ACID: [Rgba; 1] = [Rgba::hex(0x78c832)];
const ACID_FUMES: [Rgba; 1] = [Rgba::hex(0xb4e08c)];
const GOLD: [Rgba; 2] = [Rgba::hex(0xffd23f), Rgba::hex(0xfff0a0)];
const WOOD: [Rgba; 2] = [Rgba::hex(0x8a5a2b), Rgba::hex(0xb07a3c)];
const BLESSING_REACH: f32 = 16.0;
const BLESSING_WAVES: u32 = 3;
const BLESSING_DELAY_FRAMES: u32 = 6;
const WAVE_FRAMES: u32 = 24;
const FRAGMENT_REACH: f32 = 5.0;
const FRAGMENT_SPARKS: u32 = 8;
const MINE_REACH: f32 = 4.0;
const MINE_SPARKS: u32 = 6;
const MINE_TINT: Rgba = Rgba::hex(0xe0381f);
const FRAGMENT_TINT: Rgba = Rgba::hex(0xfffaf0);
const WALL_COLUMNS_PER_PAIR: i32 = 3;
const WALL_SHAKE: f32 = 2.0;

#[derive(Clone, Copy)]
struct Fling {
    across: (f32, f32),
    rise: (f32, f32),
    life: (f32, f32),
    weight: f32,
    drag: f32,
    size: u8,
}

const PLUME: Fling = Fling {
    across: (-30.0, 30.0),
    rise: (-90.0, -40.0),
    life: (0.4, 0.8),
    weight: 1.0,
    drag: 0.0,
    size: 1,
};
const DROPS: Fling = Fling {
    across: (-12.0, 12.0),
    rise: (-60.0, -30.0),
    life: (0.4, 0.8),
    weight: 1.0,
    drag: 0.0,
    size: 1,
};
const FUMES: Fling = Fling {
    across: (-10.0, 10.0),
    rise: (-24.0, -10.0),
    life: (0.6, 1.4),
    weight: -0.05,
    drag: 1.0,
    size: 2,
};
const LIGHT_FUMES: Fling = Fling { size: 1, ..FUMES };
const MOTES: Fling = Fling {
    across: (-18.0, 18.0),
    rise: (-36.0, -16.0),
    life: (0.6, 1.0),
    weight: -0.05,
    drag: 1.0,
    size: 1,
};
const PUFF: Fling = Fling {
    across: (-18.0, 18.0),
    rise: (-22.0, -6.0),
    life: (0.25, 0.5),
    weight: 0.4,
    drag: 1.0,
    size: 1,
};
const CHIPS: Fling = Fling {
    across: (-45.0, 45.0),
    rise: (-80.0, -25.0),
    life: (0.4, 0.8),
    weight: 1.0,
    drag: 0.0,
    size: 2,
};

fn fling(
    particles: &mut Particles,
    (x, y): (f32, f32),
    normal: usize,
    tints: &[Rgba],
    shape: Fling,
    level: ParticleLevel,
) {
    for index in 0..scaled(normal, level) {
        let grain = Grain {
            x,
            y,
            vx: particles.roll(shape.across.0, shape.across.1),
            vy: particles.roll(shape.rise.0, shape.rise.1),
            age: 0.0,
            life: particles.roll(shape.life.0, shape.life.1),
            tint: tints[index % tints.len()],
            weight: shape.weight,
            drag: shape.drag,
            size: shape.size,
        };
        particles.emit(grain, level);
    }
}

fn point(x: i32, y: i32) -> (f32, f32) {
    (x as f32 + 0.5, y as f32 + 0.5)
}

fn payload(particles: &mut Particles, at: (f32, f32), weapon: WeaponKind, level: ParticleLevel) {
    match weapon {
        WeaponKind::SandBomb => fling(particles, at, 16, &SAND, PLUME, level),
        WeaponKind::WaterBomb => crown(particles, at, 16, &WATER, level),
        WeaponKind::LavaCocktail => {
            fling(particles, at, 10, &FLAME_COLORS, PLUME, level);
            fling(particles, at, 6, &SMOKE_COLORS, FUMES, level);
        }
        WeaponKind::AcidFlask => {
            fling(particles, at, 12, &ACID, DROPS, level);
            fling(particles, at, 4, &ACID_FUMES, LIGHT_FUMES, level);
        }
        _ => {}
    }
}

fn crown(
    particles: &mut Particles,
    (x, y): (f32, f32),
    normal: usize,
    tints: &[Rgba],
    level: ParticleLevel,
) {
    let count = scaled(normal, level);
    for index in 0..count {
        let share = (index as f32 + 0.5) / count as f32;
        let (sin, cos) = (std::f32::consts::PI * share).sin_cos();
        let speed = particles.roll(50.0, 65.0);
        let grain = Grain {
            x,
            y,
            vx: cos * speed,
            vy: -sin * speed,
            age: 0.0,
            life: particles.roll(0.4, 0.8),
            tint: tints[index % tints.len()],
            weight: 1.0,
            drag: 0.0,
            size: 1,
        };
        particles.emit(grain, level);
    }
}

fn wave(effects: &mut Effects, at: (i32, i32), reach: f32, tint: Rgba, delay: u32) {
    effects.staging_mut().wave(Wave {
        at,
        reach,
        tint,
        delay,
        frames: WAVE_FRAMES,
    });
}

pub(super) fn show(
    particles: &mut Particles,
    effects: &mut Effects,
    game: &Game,
    graphics: GraphicsSettings,
    event: &GameEvent,
) {
    let level = graphics.particles;
    let moving = graphics.animations;
    match *event {
        GameEvent::Payload { x, y, weapon } => payload(particles, point(x, y), weapon, level),
        GameEvent::Blessing { x, y } => {
            if moving {
                for ring in 0..BLESSING_WAVES {
                    let delay = ring * BLESSING_DELAY_FRAMES;
                    wave(effects, (x, y), BLESSING_REACH, GOLD[0], delay);
                }
            }
            fling(particles, point(x, y), 16, &GOLD, MOTES, level);
        }
        GameEvent::Fragmented { x, y } => {
            if moving {
                wave(effects, (x, y), FRAGMENT_REACH, FRAGMENT_TINT, 0);
            }
            particles.sparks(
                (x, y),
                scaled(FRAGMENT_SPARKS as usize, level) as u32,
                level,
            );
        }
        GameEvent::MineTriggered { x, y } => {
            if moving {
                wave(effects, (x, y), MINE_REACH, MINE_TINT, 0);
            }
            particles.sparks((x, y), scaled(MINE_SPARKS as usize, level) as u32, level);
        }
        GameEvent::MinePlaced { x, y } => {
            fling(particles, point(x, y), 4, &DUST_COLORS, PUFF, level);
        }
        GameEvent::WallBuilt {
            left,
            right,
            bottom,
            ..
        } => {
            for column in (left..=right).step_by(WALL_COLUMNS_PER_PAIR as usize) {
                fling(
                    particles,
                    point(column, bottom),
                    2,
                    &DUST_COLORS,
                    PUFF,
                    level,
                );
            }
            if moving {
                effects.jolt(WALL_SHAKE);
            }
        }
        GameEvent::CrateDestroyed { x, y } => {
            fling(particles, point(x, y), 10, &WOOD, CHIPS, level);
        }
        GameEvent::CratePicked { unit, .. } => {
            if let Some(picker) = game.units().get(usize::from(unit)) {
                let center = picker.center();
                fling(particles, point(center.x, center.y), 8, &GOLD, MOTES, level);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_game::CrateKind;

    fn shown(event: &GameEvent, level: ParticleLevel, animations: bool) -> (Particles, Effects) {
        let game = game_in_action();
        let (mut particles, mut effects) = (Particles::default(), Effects::new());
        let graphics = GraphicsSettings {
            particles: level,
            animations,
            ..GraphicsSettings::default()
        };
        show(&mut particles, &mut effects, &game, graphics, event);
        (particles, effects)
    }

    fn grains(event: GameEvent) -> usize {
        assert!(
            shown(&event, ParticleLevel::None, true).0.is_empty(),
            "{event:?}"
        );
        shown(&event, ParticleLevel::Normal, true).0.len()
    }

    #[test]
    fn every_payload_shows_its_matter() {
        for weapon in [
            WeaponKind::SandBomb,
            WeaponKind::WaterBomb,
            WeaponKind::LavaCocktail,
            WeaponKind::AcidFlask,
        ] {
            let event = GameEvent::Payload {
                x: 40,
                y: 40,
                weapon,
            };
            assert_eq!(grains(event), 16, "{weapon:?}");
        }
    }

    #[test]
    fn water_opens_in_a_crown_and_sand_shoots_up() {
        let flung = |weapon| {
            let event = GameEvent::Payload {
                x: 40,
                y: 40,
                weapon,
            };
            shown(&event, ParticleLevel::Normal, true).0
        };
        let water = flung(WeaponKind::WaterBomb);
        let across: Vec<f32> = water.grains().iter().map(|grain| grain.vx).collect();
        assert!(across.iter().any(|vx| *vx > 30.0) && across.iter().any(|vx| *vx < -30.0));
        assert!(
            flung(WeaponKind::SandBomb)
                .grains()
                .iter()
                .all(|grain| grain.vy < 0.0 && grain.weight == 1.0)
        );
    }

    #[test]
    fn crates_mines_and_walls_throw_their_grains() {
        assert_eq!(grains(GameEvent::MinePlaced { x: 40, y: 40 }), 4);
        assert_eq!(grains(GameEvent::CrateDestroyed { x: 40, y: 40 }), 10);
        let picked = GameEvent::CratePicked {
            unit: 0,
            kind: CrateKind::Health,
        };
        assert_eq!(grains(picked), 8);
        let wall = GameEvent::WallBuilt {
            cells: 40,
            left: 30,
            right: 41,
            bottom: 50,
        };
        assert_eq!(grains(wall), 8);
        assert_eq!(grains(GameEvent::MineTriggered { x: 40, y: 40 }), 6);
        assert_eq!(grains(GameEvent::Fragmented { x: 40, y: 40 }), 8);
        assert_eq!(grains(GameEvent::Blessing { x: 40, y: 40 }), 16);
    }

    #[test]
    fn rings_need_animations() {
        for (event, rings) in [
            (GameEvent::Blessing { x: 4, y: 4 }, 3),
            (GameEvent::Fragmented { x: 4, y: 4 }, 1),
            (GameEvent::MineTriggered { x: 4, y: 4 }, 1),
        ] {
            let mut effects = shown(&event, ParticleLevel::Normal, true).1;
            effects.advance(13.0 / 60.0);
            assert_eq!(effects.staging().waves().count(), rings, "{event:?}");
            let mut still = shown(&event, ParticleLevel::Normal, false).1;
            still.advance(13.0 / 60.0);
            assert_eq!(still.staging().waves().count(), 0, "{event:?}");
        }
    }
}
