use super::Tick;
use crate::{Cell, World};

pub(super) fn update(world: &mut World, x: i32, y: i32, cell: Cell, tick: &Tick) {
    let first_side = tick.side(x, y, 1);
    world.fall(x, y, cell.mat, first_side, tick);
}
