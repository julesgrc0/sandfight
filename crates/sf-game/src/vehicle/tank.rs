use crate::game::Game;
use crate::input::Buttons;
use crate::tuning::{TANK_STEP_UP, TANK_TICKS_PER_CELL, TRACK_DEPTH, TRACK_SHADES};
use crate::unit::Facing;
use crate::vehicle::{VehicleMotion, flooded};
use sf_core::{FxVec2, IRect, IVec2};
use sf_sim::{Cell, Material, World};

fn climb(world: &World, rect: IRect, direction: i32) -> Option<IVec2> {
    (0..=TANK_STEP_UP)
        .map(|rise| IVec2 {
            x: rect.min_x + direction,
            y: rect.min_y - rise,
        })
        .find(|cell| {
            !world.rect_blocked(IRect::from_pos_size(
                cell.x,
                cell.y,
                rect.width(),
                rect.height(),
            ))
        })
}

fn mark_tracks(world: &mut World, rect: IRect) {
    for x in rect.min_x..=rect.max_x {
        let surface = (1..=TRACK_DEPTH)
            .map(|depth| rect.max_y + depth)
            .find(|&y| world.material(x, y) != Material::Empty);
        let Some(y) = surface else {
            continue;
        };
        let cell = world.get(x, y);
        let mat = match cell.mat {
            Material::Grass => Material::Dirt,
            Material::Snow | Material::Sand => cell.mat,
            _ => continue,
        };
        let shade = TRACK_SHADES[x.rem_euclid(TRACK_SHADES.len() as i32) as usize];
        world.set(x, y, Cell { mat, shade, ..cell });
    }
}

impl Game {
    pub(crate) fn drive_tank(&mut self, index: usize, buttons: Buttons) {
        let direction = i32::from(buttons.contains(Buttons::RIGHT))
            - i32::from(buttons.contains(Buttons::LEFT));
        if direction == 0 {
            return;
        }
        let tank = &mut self.vehicles[index];
        tank.facing = if direction < 0 {
            Facing::Left
        } else {
            Facing::Right
        };
        let rect = tank.rect();
        if tank.motion != VehicleMotion::Grounded || flooded(&self.world, rect) {
            return;
        }
        tank.clock = tank.clock.saturating_add(1);
        if tank.clock < TANK_TICKS_PER_CELL {
            return;
        }
        tank.clock = 0;
        match climb(&self.world, rect, direction) {
            Some(cell) => {
                tank.pos = FxVec2::from_ints(cell.x, cell.y);
                let moved = tank.rect();
                mark_tracks(&mut self.world, moved);
            }
            None => self.topple(rect, direction),
        }
    }
}
