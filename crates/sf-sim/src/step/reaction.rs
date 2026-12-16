use super::{Dice, Tick, age};
use crate::explode::CHAIN_BLAST_RADIUS;
use crate::{Cell, Material, MaterialKind, World};

const NEIGHBOURS: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

pub(super) fn burn(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let mut dice = tick.dice(x, y);
    let Some(aged) = age(cell) else {
        let ash = if dice.chance(1, 3) {
            Material::Smoke
        } else {
            Material::Empty
        };
        world.transform(x, y, ash, tick);
        return;
    };
    world.replace(x, y, aged);
    for (nx, ny) in neighbours(x, y) {
        let neighbour = world.material(nx, ny);
        if neighbour == Material::Water {
            world.transform(x, y, Material::Empty, tick);
            if dice.chance(1, 4) {
                world.transform(nx, ny, Material::Steam, tick);
            }
            return;
        }
        ignite(world, nx, ny, neighbour, &mut dice, tick);
    }
    if dice.chance(1, 2) {
        let side = tick.side(x, y, 1);
        world.rise(x, y, side, tick);
    }
}

pub(super) fn thaw(world: &mut World, x: i32, y: i32, tick: &Tick) {
    let near_fire = neighbours(x, y)
        .into_iter()
        .any(|(nx, ny)| world.material(nx, ny) == Material::Fire);
    if !near_fire {
        return;
    }
    if tick.dice(x, y).chance(1, 8) {
        world.transform(x, y, Material::Water, tick);
    } else {
        world.mark_around(x, y);
    }
}

pub(super) fn melt_snow(world: &mut World, x: i32, y: i32, tick: &Tick) -> bool {
    let near_heat = neighbours(x, y)
        .into_iter()
        .any(|(nx, ny)| matches!(world.material(nx, ny), Material::Fire | Material::Lava));
    if !near_heat {
        return false;
    }
    if tick.dice(x, y).chance(1, 8) {
        world.transform(x, y, Material::Water, tick);
        return true;
    }
    world.mark_around(x, y);
    false
}

pub(super) fn react_lava(world: &mut World, x: i32, y: i32, tick: &Tick) -> bool {
    let mut dice = tick.dice(x, y);
    let mut reactive = false;
    for (nx, ny) in neighbours(x, y) {
        match world.material(nx, ny) {
            Material::Water => {
                world.transform(x, y, Material::Obsidian, tick);
                world.transform(nx, ny, Material::Steam, tick);
                return true;
            }
            Material::Empty | Material::Lava => {}
            Material::Ice | Material::Snow => {
                reactive = true;
                if dice.chance(1, 8) {
                    world.transform(nx, ny, Material::Water, tick);
                }
            }
            neighbour => reactive |= ignite(world, nx, ny, neighbour, &mut dice, tick),
        }
    }
    if reactive {
        world.mark_around(x, y);
    }
    false
}

pub(super) fn react_acid(world: &mut World, x: i32, y: i32, tick: &Tick) -> bool {
    let mut dice = tick.dice(x, y);
    let mut reactive = false;
    for (nx, ny) in neighbours(x, y) {
        if !corrodible(world.material(nx, ny)) {
            continue;
        }
        reactive = true;
        if dice.chance(1, 8) {
            world.transform(nx, ny, Material::Empty, tick);
            if dice.chance(1, 2) {
                world.transform(x, y, Material::Empty, tick);
                return true;
            }
        }
    }
    if reactive {
        world.mark_around(x, y);
    }
    false
}

fn ignite(
    world: &mut World,
    x: i32,
    y: i32,
    target: Material,
    dice: &mut Dice,
    tick: &Tick,
) -> bool {
    let flammability = u32::from(target.props().flammability);
    if flammability == 0 {
        return false;
    }
    if target == Material::Gunpowder {
        world.transform(x, y, Material::Fire, tick);
        world.queue_explosion(x, y, CHAIN_BLAST_RADIUS);
    } else if dice.chance(flammability, 256) {
        world.transform(x, y, Material::Fire, tick);
    }
    true
}

fn corrodible(mat: Material) -> bool {
    !matches!(
        mat.kind(),
        MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
    ) && mat != Material::Acid
        && mat.props().hardness < 255
}

fn neighbours(x: i32, y: i32) -> [(i32, i32); 4] {
    NEIGHBOURS.map(|(dx, dy)| (x + dx, y + dy))
}
