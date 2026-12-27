use crate::event::GameEvent;
use crate::game::Game;
use crate::tuning::{TOPPLE_CELLS, TOPPLE_THICKNESS};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};
use std::collections::BTreeSet;

fn toppleable(world: &World, x: i32, y: i32) -> bool {
    matches!(
        world.material(x, y),
        Material::Wood
            | Material::Leaves
            | Material::Rock
            | Material::Dirt
            | Material::Ice
            | Material::Obsidian
    )
}

fn solid(world: &World, x: i32, y: i32) -> bool {
    world.is_blocking(x, y) && world.material(x, y) != Material::Grass
}

fn front_seeds(world: &World, tank: IRect, direction: i32) -> Option<Vec<IVec2>> {
    let front = if direction > 0 {
        tank.max_x + 1
    } else {
        tank.min_x - 1
    };
    let mut seeds = Vec::new();
    for y in tank.min_y..=tank.max_y {
        let first = (0..=TOPPLE_THICKNESS)
            .map(|step| front + direction * step)
            .find(|&x| solid(world, x, y));
        let Some(first) = first else {
            continue;
        };
        let run = (0..=TOPPLE_THICKNESS)
            .take_while(|&step| toppleable(world, first + direction * step, y))
            .count() as i32;
        if run > TOPPLE_THICKNESS || solid(world, first + direction * run, y) {
            return None;
        }
        if first == front {
            seeds.push(IVec2 { x: first, y });
        }
    }
    (!seeds.is_empty()).then_some(seeds)
}

fn connected(world: &World, tank: IRect, seeds: &[IVec2]) -> Option<Vec<IVec2>> {
    let mut seen: BTreeSet<(i32, i32)> = seeds.iter().map(|cell| (cell.x, cell.y)).collect();
    let mut open: Vec<(i32, i32)> = seen.iter().copied().collect();
    while let Some((x, y)) = open.pop() {
        for (nx, ny) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))) {
            if ny <= tank.max_y
                && !tank.contains(nx, ny)
                && toppleable(world, nx, ny)
                && seen.insert((nx, ny))
            {
                if seen.len() > TOPPLE_CELLS {
                    return None;
                }
                open.push((nx, ny));
            }
        }
    }
    Some(seen.into_iter().map(|(x, y)| IVec2 { x, y }).collect())
}

fn pivot(cells: &[IVec2], direction: i32) -> Option<i32> {
    let lowest = cells.iter().map(|cell| cell.y).max()?;
    cells
        .iter()
        .filter(|cell| cell.y == lowest)
        .map(|cell| cell.x)
        .max_by_key(|&x| x * direction)
}

impl Game {
    pub(crate) fn topple(&mut self, tank: IRect, direction: i32) {
        let Some(seeds) = front_seeds(&self.world, tank, direction) else {
            return;
        };
        let Some(cells) = connected(&self.world, tank, &seeds) else {
            return;
        };
        let Some(pivot_x) = pivot(&cells, direction) else {
            return;
        };
        let base = tank.max_y;
        let lifted: Vec<_> = cells
            .iter()
            .map(|&at| (at, self.world.get(at.x, at.y)))
            .collect();
        for &at in &cells {
            self.world.place(at.x, at.y, Material::Empty);
        }
        let taken: Vec<IRect> = self
            .units
            .iter()
            .filter(|unit| unit.alive && unit.exposed())
            .map(|unit| unit.rect())
            .chain(self.vehicles.iter().map(|vehicle| vehicle.rect()))
            .collect();
        for (at, cell) in lifted {
            let x = pivot_x + direction * (1 + base - at.y);
            let y = base - (pivot_x - at.x) * direction;
            if self.world.in_bounds(x, y)
                && self.world.material(x, y) == Material::Empty
                && !taken.iter().any(|rect| rect.contains(x, y))
            {
                self.world.set(x, y, cell);
            }
        }
        self.events.push(GameEvent::Toppled {
            x: pivot_x,
            y: base,
            cells: cells.len() as u32,
        });
    }
}
