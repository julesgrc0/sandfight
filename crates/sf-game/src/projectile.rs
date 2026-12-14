use crate::path::line_walk;
use crate::tuning::{
    GRAVITY, OWNER_GRACE_TICKS, PROJECTILE_MAX_SPEED, PROJECTILE_MAX_TICKS, WIND_ACCEL_PER_UNIT,
};
use crate::unit::Unit;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{FxVec2, IVec2};
use sf_sim::World;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Projectile {
    pub weapon: WeaponKind,
    pub owner: u8,
    pub pos: FxVec2,
    pub vel: FxVec2,
    pub age: u32,
    pub fuse: Option<u32>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ProjectileStep {
    Flying,
    Impact(IVec2),
    Lost,
}

pub fn step_projectile(
    projectile: &mut Projectile,
    world: &World,
    units: &[Unit],
    wind: i32,
) -> ProjectileStep {
    projectile.age += 1;
    if projectile.age > PROJECTILE_MAX_TICKS {
        return ProjectileStep::Lost;
    }
    if let Some(fuse) = projectile.fuse {
        let remaining = fuse.saturating_sub(1);
        projectile.fuse = Some(remaining);
        if remaining == 0 {
            return ProjectileStep::Impact(projectile.pos.floor());
        }
    }
    accelerate(projectile, wind);
    let start = projectile.pos.floor();
    let target = (projectile.pos + projectile.vel).floor();
    let mut last = start;
    for cell in line_walk(start, target) {
        if cell.x < 0 || cell.x >= world.width() {
            return ProjectileStep::Lost;
        }
        if cell.y >= world.height() {
            return ProjectileStep::Impact(last);
        }
        if cell.y >= 0 && hits_anything(projectile, world, units, cell) {
            return ProjectileStep::Impact(cell);
        }
        last = cell;
    }
    projectile.pos += projectile.vel;
    ProjectileStep::Flying
}

fn accelerate(projectile: &mut Projectile, wind: i32) {
    projectile.vel.y += GRAVITY;
    if projectile.weapon.spec().wind {
        projectile.vel.x += WIND_ACCEL_PER_UNIT * wind;
    }
    projectile.vel.x = projectile
        .vel
        .x
        .clamp(-PROJECTILE_MAX_SPEED, PROJECTILE_MAX_SPEED);
    projectile.vel.y = projectile
        .vel
        .y
        .clamp(-PROJECTILE_MAX_SPEED, PROJECTILE_MAX_SPEED);
}

fn hits_anything(projectile: &Projectile, world: &World, units: &[Unit], cell: IVec2) -> bool {
    world.is_blocking(cell.x, cell.y)
        || units.iter().any(|unit| {
            unit.alive
                && unit.rect().contains(cell.x, cell.y)
                && (unit.id != projectile.owner || projectile.age > OWNER_GRACE_TICKS)
        })
}
