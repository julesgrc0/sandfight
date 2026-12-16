use super::{Tick, reaction};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    if cell.mat == Material::Snow && reaction::melt_snow(world, x, y, tick) {
        return;
    }
    let first_side = tick.side(x, y, 1);
    world.fall(x, y, cell.mat, first_side, tick);
}
