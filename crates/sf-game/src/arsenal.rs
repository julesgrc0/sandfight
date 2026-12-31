use crate::building::Building;
use crate::event::GameEvent;
use crate::game::{Game, Phase, aim_direction};
use crate::path::line_walk;
use crate::projectile::{GirderLean, Surroundings};
use crate::tuning::{
    FIST_REACH, GIRDER_LENGTH, GIRDER_RANGE, GIRDER_THICKNESS, GIRDER_UNFOLD_TICKS, LAUNCH_OFFSET,
    RIFLE_RANGE, UNIT_HEIGHT, UNIT_WIDTH, WALL_THICKNESS, XRAY_RANGE,
};
use crate::unit::{Facing, Unit};
use crate::vehicle::Vehicle;
use crate::weapon::{Behavior, WeaponKind};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};

pub fn rifle_ray(
    world: &World,
    units: &[Unit],
    shooter: u8,
    from: IVec2,
    dir: FxVec2,
) -> Option<IVec2> {
    rifle_ray_among(&Surroundings::open(world, units, 0), shooter, from, dir)
}

pub(crate) fn rifle_ray_among(
    around: &Surroundings,
    shooter: u8,
    from: IVec2,
    dir: FxVec2,
) -> Option<IVec2> {
    let &Surroundings {
        world,
        units,
        vehicles,
        buildings,
        ..
    } = around;
    let end = range_end(from, dir);
    for cell in line_walk(from, end) {
        if !world.in_bounds(cell.x, cell.y) {
            return None;
        }
        if world.is_blocking(cell.x, cell.y)
            || inside_other_unit(units, shooter, cell)
            || inside_hull(vehicles.iter().map(Vehicle::rect), from, cell)
            || inside_hull(buildings.iter().map(Building::rect), from, cell)
        {
            return Some(cell);
        }
    }
    None
}

pub(crate) fn range_end(from: IVec2, dir: FxVec2) -> IVec2 {
    (FxVec2::from_ints(from.x, from.y) + dir.scale(Fx::from_int(RIFLE_RANGE))).floor()
}

fn inside_other_unit(units: &[Unit], shooter: u8, cell: IVec2) -> bool {
    units.iter().any(|unit| {
        unit.alive && unit.exposed() && unit.id != shooter && unit.rect().contains(cell.x, cell.y)
    })
}

fn inside_hull(mut hulls: impl Iterator<Item = IRect>, from: IVec2, cell: IVec2) -> bool {
    hulls.any(|rect| !rect.contains(from.x, from.y) && rect.contains(cell.x, cell.y))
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

pub(crate) fn wall_of(game: &Game, builder: &Unit) -> Vec<IVec2> {
    let (from, to) = wall_line(builder);
    let built = |cell: &IVec2| {
        game.buildings()
            .iter()
            .any(|building| building.rect().contains(cell.x, cell.y))
    };
    let mut cells = wall_cells(game.world(), game.units(), from, to);
    cells.retain(|cell| !built(cell));
    cells
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallPreview {
    pub cells: Vec<IVec2>,
    pub allowed: bool,
}

pub fn wall_preview(game: &Game, hovered: Option<IVec2>) -> Option<WallPreview> {
    if game.phase() != Phase::Action {
        return None;
    }
    let unit = game.units().get(usize::from(game.active_unit()?))?;
    let ready = unit.alive && game.vehicle_of(unit.id).is_none() && game.may_shoot(unit.id);
    if !ready {
        return None;
    }
    match game.selected_weapon() {
        WeaponKind::RockWall => Some(WallPreview {
            cells: wall_of(game, unit),
            allowed: true,
        }),
        WeaponKind::Girder => {
            let target = game.target().or(hovered)?;
            Some(match girder_of(game, unit, target) {
                Some(cells) => WallPreview {
                    cells,
                    allowed: true,
                },
                None => WallPreview {
                    cells: girder_bar(girder_lean(unit), target)
                        .into_iter()
                        .filter(|cell| game.world().in_bounds(cell.x, cell.y))
                        .collect(),
                    allowed: false,
                },
            })
        }
        WeaponKind::Stairs => {
            let target = game.target().or(hovered)?;
            Some(match game.stairs_of(unit, target) {
                Some(cells) => WallPreview {
                    cells,
                    allowed: true,
                },
                None => WallPreview {
                    cells: game.stair_outline(unit, target),
                    allowed: false,
                },
            })
        }
        WeaponKind::Fort => {
            let plan = game.fort_plan(unit);
            Some(WallPreview {
                cells: plan.cells.into_iter().map(|(cell, _)| cell).collect(),
                allowed: plan.allowed,
            })
        }
        weapon => {
            let Behavior::Build(kind) = weapon.behavior() else {
                return None;
            };
            let target = game.target().or(hovered)?;
            let site = kind.site(target).intersect(&game.world().bounds());
            Some(WallPreview {
                cells: (site.min_y..=site.max_y)
                    .flat_map(|y| (site.min_x..=site.max_x).map(move |x| IVec2 { x, y }))
                    .collect(),
                allowed: game.may_build(unit, kind, target),
            })
        }
    }
}

fn girder_solids(game: &Game) -> impl Iterator<Item = IRect> + '_ {
    game.vehicles()
        .iter()
        .map(Vehicle::rect)
        .chain(game.crates().iter().map(|supply| supply.rect()))
        .chain(game.buildings().iter().map(Building::rect))
}

pub(crate) fn girder_of(game: &Game, builder: &Unit, target: IVec2) -> Option<Vec<IVec2>> {
    girder_cells(
        game.world(),
        game.units(),
        girder_solids(game),
        builder,
        target,
    )
}

pub(crate) fn girder_cells(
    world: &World,
    units: &[Unit],
    solids: impl Iterator<Item = IRect>,
    builder: &Unit,
    target: IVec2,
) -> Option<Vec<IVec2>> {
    let from = builder.center();
    let (dx, dy) = (target.x - from.x, target.y - from.y);
    if i64::from(dx).pow(2) + i64::from(dy).pow(2) > i64::from(GIRDER_RANGE).pow(2) {
        return None;
    }
    let bar = girder_bar(girder_lean(builder), target);
    let covers = |rect: IRect| bar.iter().any(|cell| rect.contains(cell.x, cell.y));
    if girder_obstacles(units, solids).any(covers) {
        return None;
    }
    let cells: Vec<IVec2> = bar
        .into_iter()
        .filter(|cell| is_open_to_a_girder(world, *cell))
        .collect();
    (!cells.is_empty()).then_some(cells)
}

fn girder_obstacles<'a>(
    units: &'a [Unit],
    solids: impl Iterator<Item = IRect> + 'a,
) -> impl Iterator<Item = IRect> + 'a {
    units
        .iter()
        .filter(|unit| unit.alive && unit.exposed())
        .map(Unit::rect)
        .chain(solids)
}

pub(crate) struct UnfoldingGirder {
    pub(crate) lean: GirderLean,
    pub(crate) center: IVec2,
    pub(crate) step: u32,
}

pub(crate) fn unfolding_cells(game: &Game, girder: &UnfoldingGirder) -> Vec<IVec2> {
    let obstacles: Vec<IRect> = girder_obstacles(game.units(), girder_solids(game)).collect();
    let (along_x, along_y) = girder.lean.axis();
    let squared_length = i64::from(along_x * along_x + along_y * along_y);
    let reach = i64::from(girder.step * girder.step)
        * i64::from(GIRDER_LENGTH * GIRDER_LENGTH)
        * squared_length;
    let whole = i64::from(GIRDER_UNFOLD_TICKS * GIRDER_UNFOLD_TICKS);
    girder_bar(girder.lean, girder.center)
        .into_iter()
        .filter(|cell| {
            let x = 2 * (cell.x - girder.center.x) + 1;
            let y = 2 * (cell.y - girder.center.y) + 1;
            let along = i64::from(x * along_x + y * along_y);
            along * along * whole <= reach
                && is_open_to_a_girder(game.world(), *cell)
                && !obstacles.iter().any(|rect| rect.contains(cell.x, cell.y))
        })
        .collect()
}

pub(crate) fn girder_rock_cells(world: &World, lean: GirderLean, center: IVec2) -> Vec<IVec2> {
    girder_bar(lean, center)
        .into_iter()
        .filter(|cell| {
            world.in_bounds(cell.x, cell.y) && world.material(cell.x, cell.y) == Material::Rock
        })
        .collect()
}

pub(crate) fn wall_built(cells: &[IVec2]) -> GameEvent {
    let columns = cells.iter().map(|cell| cell.x);
    GameEvent::WallBuilt {
        cells: cells.len() as u32,
        left: columns.clone().min().unwrap_or(0),
        right: columns.max().unwrap_or(0),
        bottom: cells.iter().map(|cell| cell.y).max().unwrap_or(0),
    }
}

pub(crate) fn girder_lean(builder: &Unit) -> GirderLean {
    let steps = (builder.aim_degrees * 2 + 45).div_euclid(90);
    match (steps, builder.facing) {
        (0, _) => GirderLean::Flat,
        (1, Facing::Right) | (-1, Facing::Left) => GirderLean::Rising,
        (1, Facing::Left) | (-1, Facing::Right) => GirderLean::Falling,
        _ => GirderLean::Upright,
    }
}

fn girder_bar(lean: GirderLean, center: IVec2) -> Vec<IVec2> {
    let (along_x, along_y) = lean.axis();
    let squared_length = along_x * along_x + along_y * along_y;
    let max_along = GIRDER_LENGTH * GIRDER_LENGTH * squared_length;
    let max_across = GIRDER_THICKNESS * GIRDER_THICKNESS * squared_length;
    let span = -GIRDER_LENGTH / 2 - 1..=GIRDER_LENGTH / 2;
    span.clone()
        .flat_map(|dy| span.clone().map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| {
            let (x, y) = (2 * dx + 1, 2 * dy + 1);
            let along = x * along_x + y * along_y;
            let across = x * along_y - y * along_x;
            along * along < max_along && across * across < max_across
        })
        .map(|(dx, dy)| IVec2 {
            x: center.x + dx,
            y: center.y + dy,
        })
        .collect()
}

fn is_open_to_a_girder(world: &World, cell: IVec2) -> bool {
    world.in_bounds(cell.x, cell.y)
        && matches!(
            world.material(cell.x, cell.y).kind(),
            MaterialKind::Empty | MaterialKind::Liquid
        )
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
