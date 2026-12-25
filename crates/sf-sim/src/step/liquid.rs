use super::{Tick, reaction};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let consumed = match cell.mat {
        Material::Lava => reaction::react_lava(world, x, y, tick),
        Material::Acid => reaction::react_acid(world, x, y, tick),
        _ => false,
    };
    if consumed {
        return;
    }
    if cell.mat == Material::Lava {
        if !can_move(world, x, y, cell.mat) {
            return;
        }
        if tick.hash(x, y) & 1 != 0 {
            world.mark_around(x, y);
            return;
        }
    }
    if !world.fall(x, y, cell.mat, 2, tick) {
        world.flow(x, y, 4, cell.mat.dispersion(), tick);
    }
}

fn can_move(world: &World, x: i32, y: i32, liquid: Material) -> bool {
    world.can_fall(x, y, liquid) || world.can_flow(x, y, liquid.dispersion())
}
