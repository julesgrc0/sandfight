use super::{Tick, age};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let Some(aged) = age(cell) else {
        world.transform(x, y, residue(cell.mat), tick);
        return;
    };
    world.replace(x, y, aged);
    let hash = tick.hash(x, y);
    let rise_side = if hash & 1 == 0 { -1 } else { 1 };
    if world.rise(x, y, rise_side, tick) {
        return;
    }
    let flow_side = if hash & 2 == 0 { -1 } else { 1 };
    let dispersion = i32::from(cell.mat.props().dispersion);
    world.flow(x, y, flow_side, dispersion, tick);
}

fn residue(gas: Material) -> Material {
    if gas == Material::Steam {
        Material::Water
    } else {
        Material::Empty
    }
}
