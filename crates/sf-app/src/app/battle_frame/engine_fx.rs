use super::event_fx::{DROPS, FUMES, Fling, PUFF, WATER, fling, ground_tints, point};
use crate::effects::Effects;
use crate::graphics::{GraphicsSettings, ParticleLevel};
use crate::interp::Motion;
use crate::particles::{FLAME_COLORS, Grain, Particles};
use crate::ripples::{RippleMode, Ripples};
use crate::shot_fx::{SMOKE_COLORS, scaled};
use crate::staging::Cue;
use sf_assets::Rgba;
use sf_game::tuning::TANK_SPEED;
use sf_game::{Flyover, FlyoverKind, Game, JET_HEIGHT, Vehicle, VehicleKind, VehicleMotion};
use sf_sim::{Material, World};

const ROLL_TICKS: u64 = 4;
const WASH_TICKS: u64 = 3;
const WASH_HEIGHT: i32 = 30;
const LANDING_GRAINS: usize = 12;
const STREAK_WHITE: Rgba = Rgba::hex(0xfffaf0);
const STREAK_LIFE: f32 = 0.6;
const STREAK_GRAINS: u32 = 2;
const STREAK_SPACING: f32 = 2.0;
const JET_WIDTH: f32 = 32.0;
const JET_TIPS: [(f32, f32); 2] = [(7.0, 0.5), (9.0, JET_HEIGHT as f32 - 1.5)];
const JET_NOZZLE: (f32, f32) = (1.0, 7.0);
const BAY_GRAINS: usize = 4;
const DUST_PACE: f32 = 0.15;

pub(super) fn after_tick(
    game: &Game,
    motion: &Motion,
    particles: &mut Particles,
    effects: &mut Effects,
    ripples: &mut Ripples,
    graphics: GraphicsSettings,
) {
    let level = graphics.particles;
    for vehicle in game.vehicles() {
        let Some(before) = motion.previous_vehicle(vehicle.id) else {
            continue;
        };
        let dropped =
            before.motion == VehicleMotion::Parachute && vehicle.motion != VehicleMotion::Parachute;
        let mode = RippleMode {
            animated: graphics.animations,
            level,
        };
        let splashed = dropped
            && vehicle.kind == VehicleKind::Submarine
            && splash_down(particles, ripples, game.world(), vehicle, mode);
        if dropped && !splashed && vehicle.motion == VehicleMotion::Grounded {
            touch_down(particles, game.world(), vehicle, level);
            if graphics.animations {
                effects.staging_mut().cue(Cue::Spring {
                    vehicle: vehicle.id,
                    delay: 0,
                });
            }
        }
        if !graphics.animations {
            continue;
        }
        match (vehicle.kind, vehicle.motion) {
            (VehicleKind::Tank | VehicleKind::Borer, VehicleMotion::Grounded)
                if game.tick().is_multiple_of(ROLL_TICKS) && !vehicle.boring() =>
            {
                let travel = vehicle.pos.x.to_f32() - before.at.0;
                roll(particles, game.world(), vehicle, travel, level);
            }
            (VehicleKind::Helicopter, VehicleMotion::Flying)
                if game.tick().is_multiple_of(WASH_TICKS) =>
            {
                let mode = RippleMode {
                    animated: true,
                    level,
                };
                wash(particles, ripples, game.world(), vehicle, mode);
            }
            _ => {}
        }
    }
    for flyover in game.flyovers() {
        let center = flyover.center_hundredths(game.tick(), game.world().width()) as f32 / 100.0;
        let top = flyover.top(game.world().height()) as f32;
        if graphics.animations && matches!(flyover.kind, FlyoverKind::Strike { .. }) {
            streak(particles, flyover, (center, top), level);
        }
        if flyover.released_at.is_some_and(|at| at + 1 == game.tick()) {
            let height = match flyover.kind {
                FlyoverKind::Strike { .. } => JET_HEIGHT,
                _ => sf_game::CARGO_HEIGHT,
            };
            let at = (center, top + height as f32);
            fling(particles, at, BAY_GRAINS, &SMOKE_COLORS, PUFF, level);
        }
    }
}

fn touch_down(particles: &mut Particles, world: &World, vehicle: &Vehicle, level: ParticleLevel) {
    let rect = vehicle.rect();
    let tints = ground_tints(world, (vehicle.center().x, rect.max_y + 1));
    let floor = rect.max_y as f32 + 0.5;
    let half = LANDING_GRAINS / 2;
    for (column, side) in [(rect.min_x, -1.0), (rect.max_x + 1, 1.0)] {
        let skid = Fling {
            across: (side * 45.0, side * 15.0),
            ..PUFF
        };
        fling(particles, (column as f32, floor), half, &tints, skid, level);
    }
}

fn splash_down(
    particles: &mut Particles,
    ripples: &mut Ripples,
    world: &World,
    vehicle: &Vehicle,
    mode: RippleMode,
) -> bool {
    let rect = vehicle.rect();
    let columns = rect.min_x..=rect.max_x;
    let Some(surface) = (rect.min_y..=rect.max_y + 1).find(|&row| {
        columns
            .clone()
            .any(|column| world.material(column, row) == Material::Water)
    }) else {
        return false;
    };
    for column in [rect.min_x, vehicle.center().x, rect.max_x] {
        ripples.splash(column as f32, surface as f32, mode);
    }
    for column in columns {
        fling(
            particles,
            point(column, surface - 1),
            1,
            &WATER,
            DROPS,
            mode.level,
        );
    }
    true
}

fn roll(
    particles: &mut Particles,
    world: &World,
    vehicle: &Vehicle,
    travel: f32,
    level: ParticleLevel,
) {
    let pace = (travel.abs() / TANK_SPEED.to_f32()).min(1.0);
    if pace < DUST_PACE {
        return;
    }
    let rect = vehicle.rect();
    let (column, side) = if travel > 0.0 {
        (rect.min_x, -1.0)
    } else {
        (rect.max_x, 1.0)
    };
    let ground = rect.max_y + 1;
    let loose = matches!(
        world.material(column, ground),
        Material::Sand | Material::Snow
    );
    let tints = ground_tints(world, (column, ground));
    let spat = Fling {
        across: (side * 10.0 * pace, side * 28.0 * pace),
        ..PUFF
    };
    let at = (column as f32 + 0.5, rect.max_y as f32 + 0.5);
    fling(
        particles,
        at,
        if loose && pace > 0.5 { 2 } else { 1 },
        &tints,
        spat,
        level,
    );
}

fn surface_below(world: &World, column: i32, from: i32) -> Option<(i32, bool)> {
    (from..from + WASH_HEIGHT).find_map(|row| {
        let wet = world.material(column, row) == Material::Water;
        (wet || world.is_blocking(column, row)).then_some((row, wet))
    })
}

fn wash(
    particles: &mut Particles,
    ripples: &mut Ripples,
    world: &World,
    vehicle: &Vehicle,
    mode: RippleMode,
) {
    let column = vehicle.center().x;
    let Some((row, wet)) = surface_below(world, column, vehicle.rect().max_y + 1) else {
        return;
    };
    let tints = if wet {
        WATER.to_vec()
    } else {
        ground_tints(world, (column, row))
    };
    if wet {
        ripples.splash(column as f32, row as f32, mode);
    }
    for side in [-1.0, 1.0] {
        let blown = Fling {
            across: (side * 25.0, side * 60.0),
            ..if wet { DROPS } else { PUFF }
        };
        let at = point(column, row - 1);
        fling(particles, at, 1, &tints, blown, mode.level);
    }
}

fn streak(particles: &mut Particles, flyover: &Flyover, at: (f32, f32), level: ParticleLevel) {
    if level == ParticleLevel::None {
        return;
    }
    let (center, top) = at;
    let forward = if flyover.from_left { 1.0 } else { -1.0 };
    let place = |(x, y): (f32, f32)| (center + (x - JET_WIDTH / 2.0) * forward, top + y);
    for tip in JET_TIPS {
        let (x, y) = place(tip);
        for index in 0..scaled(STREAK_GRAINS as usize, level) {
            particles.emit(
                Grain {
                    x: x - forward * STREAK_SPACING * index as f32,
                    y,
                    vx: 0.0,
                    vy: 0.0,
                    age: 0.0,
                    life: STREAK_LIFE,
                    tint: STREAK_WHITE,
                    weight: 0.0,
                    drag: 0.0,
                    size: 1,
                },
                level,
            );
        }
    }
    let (x, y) = place(JET_NOZZLE);
    let flame = Grain {
        x,
        y,
        vx: -forward * particles.roll(30.0, 120.0),
        vy: particles.roll(-6.0, 6.0),
        age: 0.0,
        life: particles.roll(0.03, 0.09),
        tint: FLAME_COLORS[0],
        weight: 0.0,
        drag: 0.0,
        size: 2,
    };
    particles.emit(flame, level);
}

pub(super) fn smoulder(effects: &mut Effects, particles: &mut Particles, level: ParticleLevel) {
    for (x, y) in effects.staging_mut().take_puffs() {
        fling(particles, point(x, y), 2, &SMOKE_COLORS, FUMES, level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_core::IVec2;
    use sf_game::{DevCommand, DevPlane, TickInput};

    fn floor(material: Material) -> World {
        let mut world = World::new(120, 100, 1);
        for y in 60..100 {
            for x in 0..120 {
                world.place(x, y, material);
            }
        }
        world
    }

    fn vehicle(kind: VehicleKind, at: IVec2) -> Vehicle {
        let mut game = game_in_action();
        game.spawn_vehicle(kind, at);
        game.vehicles()[0].clone()
    }

    fn standing_tank() -> Vehicle {
        let mut tank = vehicle(VehicleKind::Tank, IVec2 { x: 40, y: 10 });
        let height = tank.rect().height();
        tank.pos.y = sf_core::Fx::from_int(60 - height);
        tank
    }

    fn rolled(material: Material, travel: f32, level: ParticleLevel) -> Particles {
        let mut particles = Particles::default();
        roll(
            &mut particles,
            &floor(material),
            &standing_tank(),
            travel,
            level,
        );
        particles
    }

    #[test]
    fn a_rolling_tank_throws_more_off_loose_ground_and_nothing_at_rest() {
        let level = ParticleLevel::Normal;
        assert_eq!(rolled(Material::Rock, 0.5, level).len(), 1);
        assert_eq!(rolled(Material::Sand, 0.5, level).len(), 2);
        assert_eq!(rolled(Material::Snow, -0.5, level).len(), 2);
        assert!(rolled(Material::Sand, 0.0, level).is_empty());
        assert!(rolled(Material::Sand, 0.5, ParticleLevel::None).is_empty());
        assert!(rolled(Material::Rock, 0.5, level).grains()[0].vx < 0.0);
        assert!(rolled(Material::Rock, -0.5, level).grains()[0].vx > 0.0);
    }

    #[test]
    fn the_rotor_blows_the_ground_and_ripples_the_water() {
        let blown = |world: World, y, level| {
            let (mut particles, mut ripples) = (Particles::default(), Ripples::new());
            let heli = vehicle(VehicleKind::Helicopter, IVec2 { x: 40, y });
            let mode = RippleMode {
                animated: true,
                level,
            };
            wash(&mut particles, &mut ripples, &world, &heli, mode);
            (particles.len(), ripples.waves().len())
        };
        let level = ParticleLevel::Normal;
        assert_eq!(blown(floor(Material::Rock), 35, level), (2, 0));
        assert_eq!(blown(floor(Material::Water), 35, level), (2, 1));
        assert_eq!(blown(floor(Material::Rock), 2, level), (0, 0));
        assert_eq!(blown(floor(Material::Rock), 35, ParticleLevel::None).0, 0);
    }

    #[test]
    fn a_parachuted_submarine_splashes_the_surface_across_its_hull() {
        let splashed = |material, level| {
            let (mut particles, mut ripples) = (Particles::default(), Ripples::new());
            let mut boat = vehicle(VehicleKind::Submarine, IVec2 { x: 40, y: 10 });
            boat.pos.y = sf_core::Fx::from_int(63 - boat.rect().height());
            let mode = RippleMode {
                animated: true,
                level,
            };
            let wet = splash_down(&mut particles, &mut ripples, &floor(material), &boat, mode);
            (wet, particles, ripples.waves().len(), boat.rect())
        };
        let (wet, particles, waves, hull) = splashed(Material::Water, ParticleLevel::Normal);
        assert!(wet);
        assert_eq!(waves, 3);
        assert_eq!(particles.len(), hull.width() as usize);
        let grains = particles.grains();
        assert!(grains.iter().all(|grain| grain.y == 59.5 && grain.vy < 0.0));
        for column in [hull.min_x, hull.max_x] {
            assert!(grains.iter().any(|grain| grain.x == column as f32 + 0.5));
        }
        assert!(splashed(Material::Water, ParticleLevel::None).1.is_empty());
        let (wet, particles, waves, _) = splashed(Material::Rock, ParticleLevel::Normal);
        assert!(!wet && particles.is_empty() && waves == 0);
    }

    #[test]
    fn a_dropped_charge_puffs_out_of_the_bay() {
        for kind in [DevPlane::Strike, DevPlane::Supply] {
            let mut game = game_in_action();
            game.apply_dev(DevCommand::Plane {
                kind,
                from_left: true,
                x: 120,
            });
            let graphics = GraphicsSettings {
                animations: false,
                particles: ParticleLevel::Normal,
                ..GraphicsSettings::default()
            };
            let (mut effects, mut ripples) = (Effects::new(), Ripples::new());
            let motion = Motion::new();
            let puffed = (0..900).any(|_| {
                game.step(&TickInput::default());
                let mut particles = Particles::default();
                after_tick(
                    &game,
                    &motion,
                    &mut particles,
                    &mut effects,
                    &mut ripples,
                    graphics,
                );
                particles.len() == BAY_GRAINS
            });
            assert!(puffed, "{kind:?}");
        }
    }

    #[test]
    fn a_strike_jet_leaves_two_streaks_and_a_flame() {
        let mut game = game_in_action();
        game.apply_dev(DevCommand::Plane {
            kind: DevPlane::Strike,
            from_left: true,
            x: 120,
        });
        for (level, grains) in [(ParticleLevel::Normal, 5), (ParticleLevel::None, 0)] {
            let mut particles = Particles::default();
            streak(&mut particles, &game.flyovers()[0], (60.0, 4.0), level);
            assert_eq!(particles.len(), grains);
        }
    }

    #[test]
    fn a_parachuted_vehicle_lands_in_a_ring_of_dust() {
        for (level, grains) in [(ParticleLevel::Normal, 12), (ParticleLevel::None, 0)] {
            let mut particles = Particles::default();
            touch_down(
                &mut particles,
                &floor(Material::Rock),
                &standing_tank(),
                level,
            );
            assert_eq!(particles.len(), grains);
        }
    }
}
