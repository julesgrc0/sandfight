use super::{Tick, can_displace, reaction};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let transformed = match cell.mat {
        Material::Lava => reaction::lava_solidifies(world, x, y, tick),
        Material::Acid => reaction::acid_is_spent(world, x, y, tick),
        _ => false,
    };
    if transformed {
        return;
    }
    let hash = tick.hash(x, y);
    if cell.mat == Material::Lava && hash & 1 != 0 {
        if can_move(world, x, y, cell.mat) {
            world.mark_around(x, y);
        }
        return;
    }
    let fall_side = if hash & 2 == 0 { -1 } else { 1 };
    if world.fall(x, y, cell.mat, fall_side, tick) {
        return;
    }
    let flow_side = if hash & 4 == 0 { -1 } else { 1 };
    let dispersion = i32::from(cell.mat.props().dispersion);
    world.flow(x, y, flow_side, dispersion, tick);
}

fn can_move(world: &World, x: i32, y: i32, liquid: Material) -> bool {
    (-1..=1).any(|dx| can_displace(liquid, world.material(x + dx, y + 1)))
        || world.material(x - 1, y) == Material::Empty
        || world.material(x + 1, y) == Material::Empty
}
