use crate::arsenal::{rifle_ray_among, xray_end};
use crate::game::{Game, aim_direction, homing_of, launch_projectile};
use crate::projectile::{Projectile, ProjectileStep, step_projectile_among};
use crate::rope::hook_point;
use crate::tuning::{GRAPPLE_RANGE, RIFLE_RANGE};
use crate::unit::Unit;
use crate::vehicle::tank::shell;
use crate::vehicle::{Vehicle, VehicleKind};
use crate::weapon::{Behavior, WeaponKind};
use sf_core::{Fx, FxVec2, IVec2};
use sf_sim::World;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trajectory {
    pub points: Vec<IVec2>,
    pub impact: Option<IVec2>,
}

pub fn aim_trajectory(
    game: &Game,
    shooter: &Unit,
    weapon: WeaponKind,
    power: u32,
    max_ticks: u32,
) -> Trajectory {
    let tank = game
        .vehicle_of(shooter.id)
        .filter(|vehicle| vehicle.kind == VehicleKind::Tank);
    let projectile = tank.map_or_else(
        || Projectile {
            homing: homing_of(weapon, game.target()),
            ..launch_projectile(shooter, weapon, power, game.fuse_seconds())
        },
        |tank| shell(tank, shooter.id),
    );
    projectile_trajectory(
        game.world(),
        game.units(),
        game.vehicles(),
        game.wind(),
        projectile,
        max_ticks,
    )
}

pub(crate) fn projectile_trajectory(
    world: &World,
    units: &[Unit],
    vehicles: &[Vehicle],
    wind: i32,
    mut projectile: Projectile,
    max_ticks: u32,
) -> Trajectory {
    let mut points = Vec::new();
    for _ in 0..max_ticks {
        match step_projectile_among(&mut projectile, world, units, vehicles, &[], wind) {
            ProjectileStep::Flying => points.push(projectile.pos.floor()),
            ProjectileStep::Impact(at) => {
                points.push(at);
                return Trajectory {
                    points,
                    impact: Some(at),
                };
            }
            ProjectileStep::Lost => break,
        }
    }
    Trajectory {
        points,
        impact: None,
    }
}

pub fn sight_line(game: &Game, shooter: &Unit, reach: Option<i32>) -> (IVec2, IVec2) {
    let from = shooter.center();
    let direction = aim_direction(shooter);
    if game.selected_weapon().behavior() == Behavior::Beam {
        let end = xray_end(game.world(), from, direction);
        let cut = reach.map(|reach| {
            (FxVec2::from_ints(from.x, from.y) + direction.scale(Fx::from_int(reach))).floor()
        });
        return (from, cut.map_or(end, |cut| nearest(from, cut, end)));
    }
    let grapple = game.selected_weapon().behavior() == Behavior::Grapple;
    let range = if grapple { GRAPPLE_RANGE } else { RIFLE_RANGE };
    let limit = reach.unwrap_or(range).min(range);
    let end = (FxVec2::from_ints(from.x, from.y) + direction.scale(Fx::from_int(limit))).floor();
    let hit = if grapple {
        hook_point(game.world(), from, direction).map(|anchor| anchor.hook)
    } else {
        rifle_ray_among(
            game.world(),
            game.units(),
            game.vehicles(),
            shooter.id,
            from,
            direction,
        )
    };
    (from, hit.map_or(end, |cell| nearest(from, cell, end)))
}

fn nearest(from: IVec2, a: IVec2, b: IVec2) -> IVec2 {
    let distance = |cell: IVec2| (cell.x - from.x).pow(2) + (cell.y - from.y).pow(2);
    if distance(a) <= distance(b) { a } else { b }
}
