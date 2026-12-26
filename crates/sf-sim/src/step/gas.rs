use super::{Tick, age};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let Some(aged) = age(cell) else {
        world.transform(x, y, residue(cell.mat), tick);
        return;
    };
    world.replace(x, y, aged);
    if world.rise(x, y, 1, tick) {
        return;
    }
    world.flow(x, y, 2, cell.mat.dispersion(), tick);
}

fn residue(gas: Material) -> Material {
    if gas == Material::Steam {
        Material::Water
    } else {
        Material::Empty
    }
}
