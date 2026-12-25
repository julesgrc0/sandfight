use super::{Tick, reaction};
use crate::{Cell, Material, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    if cell.mat == Material::Snow && reaction::melt_snow(world, x, y, tick) {
        return;
    }
    world.fall(x, y, cell.mat, 1, tick);
}
