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
    let hash = tick.hash(x, y);
    if cell.mat == Material::Lava && hash & 1 != 0 {
        if can_move(world, x, y, cell.mat) {
            world.mark_around(x, y);
        }
        return;
    }
    let fall_side = tick.side(x, y, 2);
    if world.fall(x, y, cell.mat, fall_side, tick) {
        return;
    }
    let flow_side = tick.side(x, y, 4);
    let dispersion = i32::from(cell.mat.props().dispersion);
    world.flow(x, y, flow_side, dispersion, tick);
}

fn can_move(world: &World, x: i32, y: i32, liquid: Material) -> bool {
    let dispersion = i32::from(liquid.props().dispersion);
    world.can_fall(x, y, liquid) || world.can_flow(x, y, dispersion)
}
