use crate::building::{Building, Hunt, Kit, gust_at};
use crate::path::line_walk;
use crate::tuning::{
    CRUISE_ALTITUDE_PERCENT, CRUISE_SPEED, GIRDER_MAX_FLIGHT_TICKS, GIRDER_MIN_FLIGHT_TICKS,
    GIRDER_THROW_SPEED, GIRDER_UNFOLD_TICKS, GRAVITY, GRENADE_RESTITUTION, HOMING_FREE_TICKS,
    HOMING_GUIDED_TICKS, HOMING_SPEED, HOMING_TURN_DEGREES, INTERCEPT_SLOWDOWN, OWNER_GRACE_TICKS,
    PROJECTILE_MAX_SPEED, PROJECTILE_MAX_TICKS, REST_SPEED, SHARD_GRACE_TICKS, SHELL_GRAVITY,
    SHELL_SPEED, STAIRS_UNFOLD_TICKS, WIND_ACCEL_PER_UNIT, WIND_MACHINE_SHOVE,
};
use crate::unit::Unit;
use crate::vehicle::Vehicle;
use crate::walker::Walker;
use crate::weapon::{Behavior, WeaponKind};
use serde::{Deserialize, Serialize};
use sf_core::{Angle, Fx, FxVec2, IVec2};
use sf_sim::World;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Projectile {
    pub weapon: WeaponKind,
    pub owner: u8,
    pub pos: FxVec2,
    pub vel: FxVec2,
    pub age: u32,
    pub fuse: Option<u32>,
    pub load: Load,
    pub homing: Option<IVec2>,
    pub hunted: Option<Hunt>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Load {
    Weapon,
    Shard,
    Shell,
    Bullet,
    Cruise(u8),
    Banana,
    Girder(GirderLean),
    Kit(Kit),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GirderLean {
    Flat,
    Rising,
    Falling,
    Upright,
}

impl GirderLean {
    pub fn axis(self) -> (i32, i32) {
        match self {
            GirderLean::Flat => (1, 0),
            GirderLean::Rising => (1, -1),
            GirderLean::Falling => (1, 1),
            GirderLean::Upright => (0, 1),
        }
    }
}

pub(crate) fn girder_ball(owner: u8, from: IVec2, target: IVec2, lean: GirderLean) -> Projectile {
    lobbed(
        owner,
        from,
        target,
        WeaponKind::Girder,
        Load::Girder(lean),
        GIRDER_UNFOLD_TICKS,
    )
}

pub(crate) fn kit_ball(
    owner: u8,
    from: IVec2,
    target: IVec2,
    weapon: WeaponKind,
    kit: Kit,
) -> Projectile {
    let load = Load::Kit(kit);
    lobbed(owner, from, target, weapon, load, unfold_ticks(load))
}

fn unfold_ticks(load: Load) -> u32 {
    match load {
        Load::Girder(_) => GIRDER_UNFOLD_TICKS,
        Load::Kit(Kit::Stairs(_)) => STAIRS_UNFOLD_TICKS,
        _ => 0,
    }
}

fn lobbed(
    owner: u8,
    from: IVec2,
    target: IVec2,
    weapon: WeaponKind,
    load: Load,
    unfold: u32,
) -> Projectile {
    let (dx, dy) = (target.x - from.x, target.y - from.y);
    let distance = (i64::from(dx).pow(2) + i64::from(dy).pow(2)).isqrt() as i32;
    let flight = ((distance / GIRDER_THROW_SPEED) as u32)
        .clamp(GIRDER_MIN_FLIGHT_TICKS, GIRDER_MAX_FLIGHT_TICKS);
    let steps = flight as i32;
    let fall = GRAVITY * (steps * (steps + 1) / 2);
    Projectile {
        weapon,
        owner,
        pos: FxVec2::from_ints(from.x, from.y),
        vel: FxVec2::new(Fx::from_int(dx) / steps, (Fx::from_int(dy) - fall) / steps),
        age: 0,
        fuse: Some(flight + unfold),
        load,
        homing: Some(target),
        hunted: None,
    }
}

fn step_lobbed(projectile: &mut Projectile) -> ProjectileStep {
    let remaining = projectile.fuse.map_or(0, |fuse| fuse.saturating_sub(1));
    projectile.fuse = Some(remaining);
    let target = projectile.homing.unwrap_or(projectile.pos.floor());
    let unfold = unfold_ticks(projectile.load);
    if remaining >= unfold {
        projectile.vel.y += GRAVITY;
        projectile.pos += projectile.vel;
    } else {
        projectile.pos = FxVec2::from_ints(target.x, target.y);
        projectile.vel = FxVec2::ZERO;
    }
    if remaining == 0 {
        ProjectileStep::Impact(target)
    } else {
        ProjectileStep::Flying
    }
}

impl Load {
    pub fn is_fragment(self) -> bool {
        matches!(self, Load::Shard | Load::Banana)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ProjectileStep {
    Flying,
    Impact(IVec2),
    Lost,
}

pub(crate) struct Surroundings<'a> {
    pub(crate) world: &'a World,
    pub(crate) units: &'a [Unit],
    pub(crate) vehicles: &'a [Vehicle],
    pub(crate) walkers: &'a [Walker],
    pub(crate) buildings: &'a [Building],
    pub(crate) wind: i32,
}

impl<'a> Surroundings<'a> {
    pub(crate) fn open(world: &'a World, units: &'a [Unit], wind: i32) -> Surroundings<'a> {
        Surroundings {
            world,
            units,
            vehicles: &[],
            walkers: &[],
            buildings: &[],
            wind,
        }
    }
}

pub fn step_projectile(
    projectile: &mut Projectile,
    world: &World,
    units: &[Unit],
    wind: i32,
) -> ProjectileStep {
    step_projectile_among(projectile, &Surroundings::open(world, units, wind))
}

pub(crate) fn step_projectile_past(
    projectile: &mut Projectile,
    world: &World,
    units: &[Unit],
    buildings: &[Building],
    wind: i32,
) -> ProjectileStep {
    let around = Surroundings {
        buildings,
        ..Surroundings::open(world, units, wind)
    };
    step_projectile_among(projectile, &around)
}

pub(crate) fn step_projectile_among(
    projectile: &mut Projectile,
    around: &Surroundings,
) -> ProjectileStep {
    let &Surroundings {
        world,
        units,
        vehicles,
        walkers,
        buildings,
        wind,
    } = around;
    projectile.age += 1;
    if matches!(projectile.load, Load::Girder(_) | Load::Kit(_)) {
        return step_lobbed(projectile);
    }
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
    let stride = if projectile.hunted.is_some() {
        projectile.vel.scale(Fx::from_ratio(1, INTERCEPT_SLOWDOWN))
    } else {
        if matches!(projectile.load, Load::Cruise(_)) {
            cruise(projectile, world.height());
        } else {
            fly(projectile, wind);
            blow(
                projectile,
                gust_at(buildings, world, projectile.pos.floor()),
            );
        }
        projectile.vel
    };
    let start = projectile.pos.floor();
    let target = (projectile.pos + stride).floor();
    let mut last = start;
    for cell in line_walk(start, target) {
        if cell.x < 0 || cell.x >= world.width() {
            return ProjectileStep::Lost;
        }
        if projectile.fuse.is_some() {
            if is_blocked(world, cell.x, cell.y) {
                bounce(projectile, world, start, last, cell);
                return ProjectileStep::Flying;
            }
        } else {
            if cell.y >= world.height() {
                return ProjectileStep::Impact(last);
            }
            if cell.y >= 0
                && !is_harmless(projectile)
                && (hits_anything(projectile, world, units, cell)
                    || hits_vehicle(projectile, units, vehicles, cell)
                    || hits_clone(projectile, walkers, cell)
                    || hits_building(projectile, units, buildings, cell))
            {
                return ProjectileStep::Impact(cell);
            }
        }
        last = cell;
    }
    projectile.pos += stride;
    arrival(projectile).map_or(ProjectileStep::Flying, ProjectileStep::Impact)
}

fn cruise(projectile: &mut Projectile, height: i32) {
    let Some(target) = projectile.homing else {
        return;
    };
    let ceiling = (height * CRUISE_ALTITUDE_PERCENT / 100).min(target.y);
    let at = projectile.pos.floor();
    let climbing = projectile.vel.y < Fx::ZERO && at.y > ceiling;
    let plunging = projectile.vel.y > Fx::ZERO;
    let (x, y) = if climbing {
        (0, -(at.y - ceiling).min(CRUISE_SPEED))
    } else if !plunging && at.x != target.x {
        ((target.x - at.x).clamp(-CRUISE_SPEED, CRUISE_SPEED), 0)
    } else {
        (0, (target.y - at.y).clamp(1, CRUISE_SPEED))
    };
    projectile.vel = FxVec2::from_ints(x, y);
}

fn arrival(projectile: &Projectile) -> Option<IVec2> {
    let target = projectile.homing?;
    let plunging = projectile.vel.y > Fx::ZERO;
    (matches!(projectile.load, Load::Cruise(_)) && plunging && projectile.pos.floor().y >= target.y)
        .then_some(target)
}

fn is_harmless(projectile: &Projectile) -> bool {
    projectile.load.is_fragment() && projectile.age <= SHARD_GRACE_TICKS
}

fn is_blocked(world: &World, x: i32, y: i32) -> bool {
    y >= world.height() || (y >= 0 && world.is_blocking(x, y))
}

fn bounce(projectile: &mut Projectile, world: &World, start: IVec2, last: IVec2, cell: IVec2) {
    projectile.pos += FxVec2::from_ints(last.x - start.x, last.y - start.y);
    let flip_x = cell.x != last.x && is_blocked(world, cell.x, last.y);
    let flip_y = cell.y != last.y && is_blocked(world, last.x, cell.y);
    let both = !flip_x && !flip_y;
    if flip_x || both {
        projectile.vel.x = -projectile.vel.x;
    }
    if flip_y || both {
        projectile.vel.y = -projectile.vel.y;
    }
    let restitution = if projectile.weapon.behavior() == Behavior::Placed {
        Fx::ZERO
    } else {
        GRENADE_RESTITUTION
    };
    projectile.vel.x = damped(projectile.vel.x, restitution);
    projectile.vel.y = damped(projectile.vel.y, restitution);
}

fn damped(speed: Fx, restitution: Fx) -> Fx {
    let scaled = speed * restitution;
    if scaled.abs() < REST_SPEED {
        Fx::ZERO
    } else {
        scaled
    }
}

fn fly(projectile: &mut Projectile, wind: i32) {
    let guided = HOMING_FREE_TICKS + 1..=HOMING_FREE_TICKS + HOMING_GUIDED_TICKS;
    match projectile
        .homing
        .filter(|_| guided.contains(&projectile.age))
    {
        Some(target) => steer(projectile, target),
        None => accelerate(projectile, wind),
    }
}

fn steer(projectile: &mut Projectile, target: IVec2) {
    let wanted = (FxVec2::from_ints(target.x, target.y) - projectile.pos).normalized();
    let heading = projectile.vel.normalized();
    if wanted == FxVec2::ZERO && heading == FxVec2::ZERO {
        return;
    }
    let turn = Angle::from_degrees(HOMING_TURN_DEGREES);
    let aligned = heading == FxVec2::ZERO || heading.dot(wanted) >= turn.cos();
    let direction = if wanted == FxVec2::ZERO {
        heading
    } else if aligned {
        wanted
    } else {
        let side = if heading.x * wanted.y - heading.y * wanted.x < Fx::ZERO {
            -turn.sin()
        } else {
            turn.sin()
        };
        FxVec2::new(
            heading.x * turn.cos() - heading.y * side,
            heading.x * side + heading.y * turn.cos(),
        )
        .normalized()
    };
    projectile.vel = direction.scale(HOMING_SPEED);
}

fn accelerate(projectile: &mut Projectile, wind: i32) {
    if projectile.load == Load::Bullet {
        return;
    }
    let (gravity, drift, limit) = if projectile.load == Load::Shell {
        (SHELL_GRAVITY, false, SHELL_SPEED)
    } else {
        let drift = projectile.weapon.spec().wind || projectile.weapon == WeaponKind::HomingMissile;
        (GRAVITY, drift, PROJECTILE_MAX_SPEED)
    };
    projectile.vel.y += gravity;
    if drift {
        projectile.vel.x += WIND_ACCEL_PER_UNIT * wind;
    }
    projectile.vel.x = projectile.vel.x.clamp(-limit, limit);
    projectile.vel.y = projectile.vel.y.clamp(-limit, limit);
}

fn blow(projectile: &mut Projectile, gust: i32) {
    if gust == 0 || projectile.load == Load::Bullet {
        return;
    }
    let limit = if projectile.load == Load::Shell {
        SHELL_SPEED
    } else {
        PROJECTILE_MAX_SPEED
    };
    projectile.vel.x = (projectile.vel.x + WIND_MACHINE_SHOVE * gust).clamp(-limit, limit);
}

fn hits_anything(projectile: &Projectile, world: &World, units: &[Unit], cell: IVec2) -> bool {
    world.is_blocking(cell.x, cell.y)
        || units.iter().any(|unit| {
            unit.alive
                && unit.exposed()
                && unit.rect().contains(cell.x, cell.y)
                && (unit.id != projectile.owner
                    || (projectile.load != Load::Bullet && projectile.age > OWNER_GRACE_TICKS))
        })
}

fn hits_vehicle(
    projectile: &Projectile,
    units: &[Unit],
    vehicles: &[Vehicle],
    cell: IVec2,
) -> bool {
    let owner = units.iter().find(|unit| unit.id == projectile.owner);
    let fresh = projectile.age <= OWNER_GRACE_TICKS;
    vehicles.iter().any(|vehicle| {
        let rect = vehicle.rect();
        let launched_from = vehicle.driver == Some(projectile.owner)
            || owner.is_some_and(|unit| !unit.rect().intersect(&rect).is_empty());
        let own_fire = (projectile.load == Load::Bullet
            && vehicle.driver == Some(projectile.owner))
            || projectile.load == Load::Cruise(vehicle.id);
        rect.contains(cell.x, cell.y) && !own_fire && !(fresh && launched_from)
    })
}

fn hits_building(
    projectile: &Projectile,
    units: &[Unit],
    buildings: &[Building],
    cell: IVec2,
) -> bool {
    let owner = units.iter().find(|unit| unit.id == projectile.owner);
    let fresh = projectile.age <= OWNER_GRACE_TICKS;
    let from = projectile.pos.floor();
    buildings.iter().map(Building::rect).any(|rect| {
        let launched_from = owner.is_some_and(|unit| !unit.rect().intersect(&rect).is_empty());
        rect.contains(cell.x, cell.y) && !rect.contains(from.x, from.y) && !(fresh && launched_from)
    })
}

fn hits_clone(projectile: &Projectile, walkers: &[Walker], cell: IVec2) -> bool {
    projectile.load == Load::Bullet
        && walkers
            .iter()
            .any(|walker| walker.body.rect().contains(cell.x, cell.y))
}
