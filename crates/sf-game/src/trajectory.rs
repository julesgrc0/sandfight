use crate::arsenal::rifle_ray;
use crate::game::{Game, aim_direction, launch_projectile};
use crate::projectile::{ProjectileStep, step_projectile};
use crate::tuning::RIFLE_RANGE;
use crate::unit::Unit;
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IVec2};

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
    let mut projectile = launch_projectile(shooter, weapon, power, game.fuse_seconds());
    let mut points = Vec::new();
    for _ in 0..max_ticks {
        match step_projectile(&mut projectile, game.world(), game.units(), game.wind()) {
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
    let limit = reach.unwrap_or(RIFLE_RANGE).min(RIFLE_RANGE);
    let end = (FxVec2::from_ints(from.x, from.y) + direction.scale(Fx::from_int(limit))).floor();
    let hit = rifle_ray(game.world(), game.units(), shooter.id, from, direction);
    let nearest = |a: IVec2, b: IVec2| {
        let distance = |cell: IVec2| (cell.x - from.x).pow(2) + (cell.y - from.y).pow(2);
        if distance(a) <= distance(b) { a } else { b }
    };
    (from, hit.map_or(end, |cell| nearest(cell, end)))
}
