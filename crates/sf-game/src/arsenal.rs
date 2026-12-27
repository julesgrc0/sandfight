use crate::game::{Game, Phase, aim_direction};
use crate::path::line_walk;
use crate::tuning::{
    FIST_REACH, LAUNCH_OFFSET, RIFLE_RANGE, UNIT_HEIGHT, UNIT_WIDTH, WALL_THICKNESS, XRAY_RANGE,
};
use crate::unit::Unit;
use crate::vehicle::Vehicle;
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, World};

pub fn rifle_ray(
    world: &World,
    units: &[Unit],
    shooter: u8,
    from: IVec2,
    dir: FxVec2,
) -> Option<IVec2> {
    rifle_ray_among(world, units, &[], shooter, from, dir)
}

pub(crate) fn rifle_ray_among(
    world: &World,
    units: &[Unit],
    vehicles: &[Vehicle],
    shooter: u8,
    from: IVec2,
    dir: FxVec2,
) -> Option<IVec2> {
    let end = (FxVec2::from_ints(from.x, from.y) + dir.scale(Fx::from_int(RIFLE_RANGE))).floor();
    for cell in line_walk(from, end) {
        if !world.in_bounds(cell.x, cell.y) {
            return None;
        }
        if world.is_blocking(cell.x, cell.y)
            || inside_other_unit(units, shooter, cell)
            || inside_vehicle(vehicles, from, cell)
        {
            return Some(cell);
        }
    }
    None
}

fn inside_other_unit(units: &[Unit], shooter: u8, cell: IVec2) -> bool {
    units.iter().any(|unit| {
        unit.alive && unit.exposed() && unit.id != shooter && unit.rect().contains(cell.x, cell.y)
    })
}

fn inside_vehicle(vehicles: &[Vehicle], from: IVec2, cell: IVec2) -> bool {
    vehicles
        .iter()
        .map(Vehicle::rect)
        .any(|rect| !rect.contains(from.x, from.y) && rect.contains(cell.x, cell.y))
}

pub fn xray_targets(units: &[Unit], shooter: u8, from: IVec2, to: IVec2) -> Vec<usize> {
    let cells: Vec<IVec2> = line_walk(from, to).collect();
    units
        .iter()
        .enumerate()
        .filter(|(_, unit)| {
            unit.alive
                && unit.exposed()
                && unit.id != shooter
                && cells
                    .iter()
                    .any(|cell| unit.rect().contains(cell.x, cell.y))
        })
        .map(|(index, _)| index)
        .collect()
}

pub fn xray_end(world: &World, from: IVec2, dir: FxVec2) -> IVec2 {
    let far = (FxVec2::from_ints(from.x, from.y) + dir.scale(Fx::from_int(XRAY_RANGE))).floor();
    line_walk(from, far)
        .take_while(|cell| world.in_bounds(cell.x, cell.y))
        .last()
        .unwrap_or(from)
}

pub(crate) fn fist_reach(puncher: &Unit) -> IRect {
    let sign = puncher.facing.sign();
    let center = puncher.center();
    let near = center.x + sign;
    let far = center.x + sign * FIST_REACH;
    let rect = puncher.rect();
    IRect::new(near.min(far), rect.min_y, near.max(far), rect.max_y)
}

pub fn fist_targets(units: &[Unit], puncher: &Unit) -> Vec<usize> {
    let reach = fist_reach(puncher);
    units
        .iter()
        .enumerate()
        .filter(|(_, unit)| {
            unit.alive
                && unit.exposed()
                && unit.id != puncher.id
                && !unit.rect().intersect(&reach).is_empty()
        })
        .map(|(index, _)| index)
        .collect()
}

pub fn wall_line(unit: &Unit) -> (IVec2, IVec2) {
    let center = FxVec2::from_ints(unit.center().x, unit.center().y);
    let direction = aim_direction(unit);
    let length = WeaponKind::RockWall.spec().radius;
    let from = (center + direction.scale(Fx::from_int(LAUNCH_OFFSET))).floor();
    let to = (center + direction.scale(Fx::from_int(LAUNCH_OFFSET + length))).floor();
    (from, to)
}

pub(crate) fn wall_of(world: &World, units: &[Unit], builder: &Unit) -> Vec<IVec2> {
    let (from, to) = wall_line(builder);
    wall_cells(world, units, from, to)
}

pub fn wall_preview(game: &Game) -> Option<Vec<IVec2>> {
    if game.phase() != Phase::Action || game.selected_weapon() != WeaponKind::RockWall {
        return None;
    }
    let unit = game.units().get(usize::from(game.active_unit()?))?;
    let ready = unit.alive && game.vehicle_of(unit.id).is_none() && game.may_shoot(unit.id);
    ready.then(|| wall_of(game.world(), game.units(), unit))
}

pub fn wall_cells(world: &World, units: &[Unit], from: IVec2, to: IVec2) -> Vec<IVec2> {
    let mut cells = Vec::new();
    for origin in line_walk(from, to) {
        for dy in 0..WALL_THICKNESS {
            for dx in 0..WALL_THICKNESS {
                let cell = IVec2 {
                    x: origin.x + dx,
                    y: origin.y + dy,
                };
                if is_open_to_a_wall(world, cell)
                    && !inside_living_unit(units, cell)
                    && !cells.contains(&cell)
                {
                    cells.push(cell);
                }
            }
        }
    }
    cells
}

fn is_open_to_a_wall(world: &World, cell: IVec2) -> bool {
    world.in_bounds(cell.x, cell.y)
        && (world.material(cell.x, cell.y) == Material::Body || !world.is_blocking(cell.x, cell.y))
}

fn inside_living_unit(units: &[Unit], cell: IVec2) -> bool {
    units
        .iter()
        .any(|unit| unit.alive && unit.exposed() && unit.rect().contains(cell.x, cell.y))
}

pub fn teleport_rect(world: &World, units: &[Unit], mover: u8, target: IVec2) -> Option<IVec2> {
    let top_left = IVec2 {
        x: target.x - UNIT_WIDTH / 2,
        y: target.y - (UNIT_HEIGHT - 1),
    };
    let rect = IRect::from_pos_size(top_left.x, top_left.y, UNIT_WIDTH, UNIT_HEIGHT);
    let free = !world.rect_blocked(rect)
        && units
            .iter()
            .filter(|unit| unit.alive && unit.exposed() && unit.id != mover)
            .all(|unit| unit.rect().intersect(&rect).is_empty());
    free.then_some(top_left)
}
