use crate::app::battle::terrain_palette;
use crate::effects::Effects;
use crate::graphics::{GraphicsSettings, ParticleLevel};
use crate::interp::Motion;
use crate::particles::{DUST_COLORS, FLAME_COLORS, Grain, Particles};
use crate::reactions::surroundings;
use crate::shot_fx::{ENERGY_COLORS, SMOKE_COLORS, scaled, unit_muzzle};
use crate::staging::{Cue, Wave};
use sf_assets::Rgba;
use sf_core::IRect;
use sf_game::tuning::GRAPPLE_RANGE;
use sf_game::{Game, GameEvent, Unit, WeaponKind, rope_center};
use sf_sim::World;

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
const LANDING_PALETTE_RADIUS: i32 = 2;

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

const SPARKLE: Fling = Fling {
    across: (-35.0, 35.0),
    rise: (-35.0, 35.0),
    life: (0.2, 0.45),
    weight: 0.0,
    drag: 3.0,
    size: 1,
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

fn feet(unit: &Unit) -> (f32, f32) {
    let rect = unit.rect();
    (
        (rect.min_x + rect.max_x + 1) as f32 / 2.0,
        rect.max_y as f32 + 0.5,
    )
}

fn unit_of(game: &Game, id: u8) -> Option<&Unit> {
    game.units().get(usize::from(id))
}

fn land(particles: &mut Particles, world: &World, rect: IRect, level: ParticleLevel) {
    if surroundings(world, rect).in_water {
        return;
    }
    let center = ((rect.min_x + rect.max_x + 1) / 2, rect.max_y + 1);
    let tints = terrain_palette(world, center, LANDING_PALETTE_RADIUS);
    let tints = if tints.is_empty() {
        DUST_COLORS.to_vec()
    } else {
        tints
    };
    let ground = rect.max_y as f32 + 0.5;
    for (column, side) in [(rect.min_x, -1.0), (rect.max_x + 1, 1.0)] {
        let skid = Fling {
            across: (side * 30.0, side * 12.0),
            ..PUFF
        };
        fling(particles, (column as f32, ground), 3, &tints, skid, level);
    }
}

fn depart(
    particles: &mut Particles,
    effects: &mut Effects,
    motion: &Motion,
    unit: &Unit,
    graphics: GraphicsSettings,
) {
    let Some((left, top)) = motion.previous_unit(unit.id) else {
        return;
    };
    let rect = unit.rect();
    let middle = (
        left + rect.width() as f32 / 2.0,
        top + rect.height() as f32 / 2.0,
    );
    if graphics.animations {
        effects.staging_mut().cue(Cue::Departed {
            unit: unit.id,
            left: left.floor() as i32,
            top: top.floor() as i32,
        });
    }
    fling(
        particles,
        middle,
        10,
        &ENERGY_COLORS,
        SPARKLE,
        graphics.particles,
    );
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
    motion: &Motion,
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
        GameEvent::UnitJumped { unit } => {
            if let Some(jumper) = unit_of(game, unit) {
                fling(particles, feet(jumper), 3, &DUST_COLORS, PUFF, level);
            }
        }
        GameEvent::UnitLanded { unit } => {
            if let Some(landed) = unit_of(game, unit) {
                land(particles, game.world(), landed.rect(), level);
            }
        }
        GameEvent::Teleported { unit } => {
            if let Some(gone) = unit_of(game, unit) {
                depart(particles, effects, motion, gone, graphics);
            }
        }
        GameEvent::TeleportFailed => {
            if let Some(stuck) = game.active_unit().and_then(|unit| unit_of(game, unit)) {
                let center = stuck.center();
                let at = point(center.x, center.y);
                fling(particles, at, 5, &SMOKE_COLORS, FUMES, level);
            }
        }
        GameEvent::CloneSpawned { unit } => {
            if let Some(caster) = unit_of(game, unit) {
                if moving {
                    effects.staging_mut().cue(Cue::Split { owner: unit });
                }
                let center = caster.center();
                let at = point(center.x, center.y);
                fling(particles, at, 8, &ENERGY_COLORS, SPARKLE, level);
            }
        }
        GameEvent::RopeMissed { unit } => {
            if let Some(thrower) = unit_of(game, unit).filter(|_| moving) {
                let center = rope_center(thrower);
                let from = (center.x.to_f32(), center.y.to_f32());
                let aim = unit_muzzle(thrower).aim;
                let reach = GRAPPLE_RANGE as f32;
                effects.staging_mut().cue(Cue::Cast {
                    from,
                    to: (from.0 + aim.0 * reach, from.1 + aim.1 * reach),
                });
            }
        }
        GameEvent::BuildingPlaced { id, .. } if moving => {
            effects.staging_mut().cue(Cue::Unfolding { building: id });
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
    use sf_sim::Material;

    fn shown(event: &GameEvent, level: ParticleLevel, animations: bool) -> (Particles, Effects) {
        let game = game_in_action();
        let (mut particles, mut effects) = (Particles::default(), Effects::new());
        let graphics = GraphicsSettings {
            particles: level,
            animations,
            ..GraphicsSettings::default()
        };
        let motion = Motion::new();
        show(
            &mut particles,
            &mut effects,
            &game,
            &motion,
            graphics,
            event,
        );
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
    fn a_jump_and_a_landing_raise_dust() {
        assert_eq!(grains(GameEvent::UnitJumped { unit: 0 }), 3);
        assert_eq!(grains(GameEvent::UnitLanded { unit: 0 }), 6);
        assert_eq!(grains(GameEvent::TeleportFailed), 5);
        assert_eq!(grains(GameEvent::CloneSpawned { unit: 0 }), 8);
    }

    #[test]
    fn a_landing_in_water_raises_nothing() {
        let rect = IRect::new(20, 20, 29, 33);
        let mut world = World::new(60, 60, 1);
        let mut particles = Particles::default();
        land(&mut particles, &world, rect, ParticleLevel::Normal);
        assert_eq!(particles.len(), 6);
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                world.place(x, y, Material::Water);
            }
        }
        particles.clear();
        land(&mut particles, &world, rect, ParticleLevel::Normal);
        assert!(particles.is_empty());
    }

    #[test]
    fn a_teleport_leaves_something_where_the_unit_was() {
        let game = game_in_action();
        let mut motion = Motion::new();
        motion.capture(&game);
        let event = GameEvent::Teleported { unit: 0 };
        for (level, grains) in [(ParticleLevel::Normal, 10), (ParticleLevel::None, 0)] {
            let (mut particles, mut effects) = (Particles::default(), Effects::new());
            let graphics = GraphicsSettings {
                particles: level,
                ..GraphicsSettings::default()
            };
            show(
                &mut particles,
                &mut effects,
                &game,
                &motion,
                graphics,
                &event,
            );
            assert_eq!(particles.len(), grains);
            assert!(matches!(
                effects.staging().cues().next(),
                Some((Cue::Departed { unit: 0, .. }, _))
            ));
        }
    }

    #[test]
    fn a_missed_rope_and_a_new_building_are_staged() {
        for event in [
            GameEvent::RopeMissed { unit: 0 },
            GameEvent::BuildingPlaced { id: 0, x: 4, y: 4 },
        ] {
            let effects = shown(&event, ParticleLevel::Normal, true).1;
            assert_eq!(effects.staging().cues().count(), 1, "{event:?}");
            let still = shown(&event, ParticleLevel::Normal, false).1;
            assert_eq!(still.staging().cues().count(), 0, "{event:?}");
        }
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
