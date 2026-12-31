use crate::app::battle::terrain_palette;
use crate::effects::Effects;
use crate::graphics::{GraphicsSettings, ParticleLevel};
use crate::interp::Motion;
use crate::particles::{DUST_COLORS, FLAME_COLORS, Grain, Particles};
use crate::reactions::surroundings;
use crate::shot_fx::{ENERGY_COLORS, SMOKE_COLORS, scaled, unit_muzzle};
use crate::skins::player_color;
use crate::staging::{Cue, LEAP_FRAMES, Wave};
use sf_assets::{NEUTRAL_TEAM, Rgba, Team};
use sf_core::IRect;
use sf_game::tuning::GRAPPLE_RANGE;
use sf_game::{Game, GameEvent, Unit, WeaponKind, rope_center};
use sf_sim::World;

const SAND: [Rgba; 2] = [Rgba::hex(0xd9b46c), Rgba::hex(0xb38a4a)];
pub(super) const WATER: [Rgba; 2] = [Rgba::hex(0x3fa0e0), Rgba::hex(0x7fd0e8)];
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
const HULL_DARK: Rgba = Rgba::hex(0x4a4a52);
const HULL_METAL: Rgba = Rgba::hex(0x82808a);
const WRECK_DEBRIS: usize = 14;
const WRECK_SMOKE_FRAMES: u32 = 150;
const RUIN_SMOKE_FRAMES: u32 = 90;
const FLARE: Fling = Fling {
    across: (-25.0, 25.0),
    rise: (-70.0, -30.0),
    life: (0.25, 0.55),
    weight: -0.05,
    drag: 2.0,
    size: 2,
};

#[derive(Clone, Copy)]
pub(super) struct Fling {
    pub(super) across: (f32, f32),
    pub(super) rise: (f32, f32),
    pub(super) life: (f32, f32),
    pub(super) weight: f32,
    pub(super) drag: f32,
    pub(super) size: u8,
}

pub(super) struct Stage<'a> {
    pub(super) game: &'a Game,
    pub(super) motion: &'a Motion,
    pub(super) teams: &'a [Team],
    pub(super) graphics: GraphicsSettings,
}

const PLUME: Fling = Fling {
    across: (-30.0, 30.0),
    rise: (-90.0, -40.0),
    life: (0.4, 0.8),
    weight: 1.0,
    drag: 0.0,
    size: 1,
};
pub(super) const DROPS: Fling = Fling {
    across: (-12.0, 12.0),
    rise: (-60.0, -30.0),
    life: (0.4, 0.8),
    weight: 1.0,
    drag: 0.0,
    size: 1,
};
pub(super) const FUMES: Fling = Fling {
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
pub(super) const PUFF: Fling = Fling {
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

pub(super) fn fling(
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

pub(super) fn point(x: i32, y: i32) -> (f32, f32) {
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

pub(super) fn ground_tints(world: &World, at: (i32, i32)) -> Vec<Rgba> {
    let tints = terrain_palette(world, at, LANDING_PALETTE_RADIUS);
    if tints.is_empty() {
        DUST_COLORS.to_vec()
    } else {
        tints
    }
}

fn wreck(
    particles: &mut Particles,
    effects: &mut Effects,
    stage: &Stage,
    vehicle: u8,
    at: (i32, i32),
) {
    let graphics = stage.graphics;
    let paint = stage
        .motion
        .previous_vehicle(vehicle)
        .and_then(|hull| hull.driver)
        .and_then(|driver| stage.game.units().get(usize::from(driver)))
        .map_or(NEUTRAL_TEAM.light, |unit| {
            player_color(stage.teams, unit.player)
        });
    let tints = [paint, HULL_DARK, HULL_METAL];
    let middle = point(at.0, at.1);
    fling(
        particles,
        middle,
        WRECK_DEBRIS,
        &tints,
        CHIPS,
        graphics.particles,
    );
    fling(
        particles,
        middle,
        10,
        &FLAME_COLORS,
        FLARE,
        graphics.particles,
    );
    if graphics.animations {
        effects.staging_mut().cue(Cue::Smoke {
            at,
            frames: WRECK_SMOKE_FRAMES,
        });
    }
}

fn board(effects: &mut Effects, motion: &Motion, unit: u8, vehicle: u8) {
    let Some((left, top)) = motion.previous_unit(unit) else {
        return;
    };
    let staging = effects.staging_mut();
    staging.cue(Cue::Leap {
        unit,
        vehicle,
        left: left.floor() as i32,
        top: top.floor() as i32,
    });
    staging.cue(Cue::Spring {
        vehicle,
        delay: LEAP_FRAMES,
    });
}

fn land(particles: &mut Particles, world: &World, rect: IRect, level: ParticleLevel) {
    if surroundings(world, rect).in_water {
        return;
    }
    let tints = ground_tints(world, ((rect.min_x + rect.max_x + 1) / 2, rect.max_y + 1));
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
    stage: &Stage,
    event: &GameEvent,
) {
    let Stage {
        game,
        motion,
        graphics,
        ..
    } = *stage;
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
        GameEvent::VehicleEntered { vehicle, unit } if moving => {
            board(effects, motion, unit, vehicle);
        }
        GameEvent::VehicleLeft { vehicle, unit } => {
            if let Some(left) = unit_of(game, unit) {
                fling(particles, feet(left), 4, &DUST_COLORS, PUFF, level);
            }
            if moving {
                effects.staging_mut().cue(Cue::Spring { vehicle, delay: 0 });
            }
        }
        GameEvent::VehicleDestroyed { vehicle, x, y } => {
            wreck(particles, effects, stage, vehicle, (x, y));
        }
        GameEvent::BuildingDestroyed { x, y, .. } => {
            let tints = [HULL_DARK, HULL_METAL];
            fling(particles, point(x, y), 8, &tints, CHIPS, level);
            if moving {
                effects.staging_mut().cue(Cue::Smoke {
                    at: (x, y),
                    frames: RUIN_SMOKE_FRAMES,
                });
            }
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
        let stage = Stage {
            game: &game,
            motion: &motion,
            teams: &[],
            graphics,
        };
        show(&mut particles, &mut effects, &stage, event);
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
            let stage = Stage {
                game: &game,
                motion: &motion,
                teams: &[],
                graphics,
            };
            show(&mut particles, &mut effects, &stage, &event);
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
    fn a_wreck_scatters_debris_and_flames_then_smokes() {
        let wreck = GameEvent::VehicleDestroyed {
            vehicle: 0,
            x: 40,
            y: 40,
        };
        assert_eq!(grains(wreck.clone()), 24);
        let ruin = GameEvent::BuildingDestroyed {
            x: 40,
            y: 40,
            kind: sf_game::BuildingKind::Turret,
        };
        assert_eq!(grains(ruin.clone()), 8);
        for (event, frames) in [(wreck, 150), (ruin, 90)] {
            let effects = shown(&event, ParticleLevel::Normal, true).1;
            assert_eq!(
                effects.staging().cues().next(),
                Some((
                    Cue::Smoke {
                        at: (40, 40),
                        frames,
                    },
                    0.0
                ))
            );
        }
    }

    #[test]
    fn getting_in_leaps_and_getting_out_kicks_dust() {
        let left = GameEvent::VehicleLeft {
            vehicle: 0,
            unit: 0,
        };
        assert_eq!(grains(left), 4);
        let game = game_in_action();
        let mut motion = Motion::new();
        motion.capture(&game);
        let mut effects = Effects::new();
        board(&mut effects, &motion, 0, 3);
        assert_eq!(effects.staging().cues().count(), 2);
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
