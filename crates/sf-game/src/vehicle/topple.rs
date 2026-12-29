use crate::event::GameEvent;
use crate::game::Game;
use crate::tuning::{TANK_STEP_UP, TOPPLE_CELLS, TOPPLE_REACH, TOPPLE_THICKNESS};
use sf_core::{IRect, IVec2};
use sf_sim::{Cell, Material, SPECK_SIZE, World};
use std::collections::BTreeSet;

fn rigid(material: Material) -> bool {
    matches!(
        material,
        Material::Wood | Material::Rock | Material::Dirt | Material::Ice | Material::Obsidian
    )
}

fn obstacle(world: &World, x: i32, y: i32) -> bool {
    world.is_blocking(x, y) && !matches!(world.material(x, y), Material::Grass | Material::Leaves)
}

fn front_column(tank: IRect, direction: i32) -> i32 {
    if direction > 0 {
        tank.max_x + 1
    } else {
        tank.min_x - 1
    }
}

struct Foot {
    base: i32,
    seeds: Vec<IVec2>,
}

fn foot(world: &World, tank: IRect, direction: i32) -> Option<Foot> {
    let front = front_column(tank, direction);
    let mut base = tank.max_y;
    let mut seeds = Vec::new();
    for y in (tank.min_y..=tank.max_y).rev() {
        let first = (0..=TOPPLE_THICKNESS)
            .map(|step| front + direction * step)
            .find(|&x| obstacle(world, x, y));
        let Some(first) = first else {
            continue;
        };
        let run = (0..=TOPPLE_THICKNESS)
            .take_while(|&step| rigid(world.material(first + direction * step, y)))
            .count() as i32;
        if run > TOPPLE_THICKNESS || obstacle(world, first + direction * run, y) {
            if y <= tank.max_y - TANK_STEP_UP {
                return None;
            }
            base = y - 1;
            seeds.clear();
            continue;
        }
        if first == front {
            seeds.push(IVec2 { x: first, y });
        }
    }
    (!seeds.is_empty()).then_some(Foot { base, seeds })
}

fn carries(from: Material, to: Material) -> bool {
    match to {
        Material::Leaves => matches!(from, Material::Wood | Material::Leaves),
        _ => rigid(to) && from != Material::Leaves,
    }
}

fn connected(world: &World, tank: IRect, direction: i32, foot: &Foot) -> Option<Vec<IVec2>> {
    let front = front_column(tank, direction);
    let mut seen = BTreeSet::new();
    let mut open = Vec::new();
    for seed in &foot.seeds {
        if seen.insert((seed.x, seed.y)) {
            open.push((seed.x, seed.y));
        }
    }
    while let Some((x, y)) = open.pop() {
        let from = world.material(x, y);
        for (nx, ny) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))) {
            if ny <= foot.base
                && (nx - front).abs() <= TOPPLE_REACH
                && !tank.contains(nx, ny)
                && world.in_bounds(nx, ny)
                && carries(from, world.material(nx, ny))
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

fn bounding(cells: &[IVec2]) -> Option<IRect> {
    cells
        .iter()
        .map(|cell| IRect::new(cell.x, cell.y, cell.x, cell.y))
        .reduce(|all, one| all.union(&one))
}

impl Game {
    fn vacant(&self, at: IVec2, moving: Material, taken: &[IRect]) -> bool {
        let held = self.world.material(at.x, at.y);
        self.world.in_bounds(at.x, at.y)
            && (held == Material::Empty || (held == Material::Leaves && rigid(moving)))
            && !taken.iter().any(|rect| rect.contains(at.x, at.y))
    }

    pub(crate) fn topple(&mut self, tank: IRect, direction: i32) {
        let Some(foot) = foot(&self.world, tank, direction) else {
            return;
        };
        let Some(cells) = connected(&self.world, tank, direction, &foot) else {
            return;
        };
        if cells.iter().all(|cell| cell.y > tank.max_y - TANK_STEP_UP) {
            return;
        }
        let Some(pivot_x) = pivot(&cells, direction) else {
            return;
        };
        let base = foot.base;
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
        let mut laid: Vec<(IVec2, Cell)> = lifted
            .into_iter()
            .map(|(at, cell)| {
                let x = pivot_x + direction * (1 + base - at.y);
                let y = base - (pivot_x - at.x) * direction;
                (IVec2 { x, y }, cell)
            })
            .collect();
        sf_core::sort_by_rank(&mut laid, |&(at, _)| {
            [i64::from(at.x), -i64::from(at.y), 0, 0]
        });
        for (mut at, cell) in laid {
            if !self.vacant(at, cell.mat, &taken) {
                continue;
            }
            while self.vacant(
                IVec2 {
                    x: at.x,
                    y: at.y + 1,
                },
                cell.mat,
                &taken,
            ) {
                at.y += 1;
            }
            self.world.set(at.x, at.y, cell);
        }
        if let Some(felled) = bounding(&cells) {
            self.world
                .loosen_specks(felled.expand(SPECK_SIZE as i32 + 1));
        }
        self.events.push(GameEvent::Toppled {
            x: pivot_x,
            y: base,
            cells: cells.len() as u32,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Buttons;
    use crate::map_options::{Climate, Vegetation};
    use crate::settings::{GameSettings, TerrainMode};
    use crate::vehicle::VehicleKind;

    const SEEDS: u64 = 60;
    const APPROACH: i32 = 36;
    const DRIVE_TICKS: u32 = 600;

    struct Trunk {
        left: i32,
        right: i32,
        ground: i32,
    }

    fn wood_height(world: &World, x: i32, ground: i32) -> i32 {
        (1..ground)
            .take_while(|&up| world.material(x, ground - up) == Material::Wood)
            .count() as i32
    }

    fn footing(world: &World, x: i32) -> Option<i32> {
        (0..world.height()).find(|&y| {
            world.is_blocking(x, y)
                && !matches!(
                    world.material(x, y),
                    Material::Wood | Material::Leaves | Material::Grass
                )
        })
    }

    fn trunks(world: &World) -> Vec<Trunk> {
        let tall: Vec<(i32, i32)> = (0..world.width())
            .filter_map(|x| {
                let ground = (1..world.height()).find(|&y| {
                    world.material(x, y - 1) == Material::Wood
                        && !matches!(world.material(x, y), Material::Wood | Material::Leaves)
                        && wood_height(world, x, y) >= 8
                })?;
                Some((x, ground))
            })
            .collect();
        tall.chunk_by(|a, b| b.0 == a.0 + 1)
            .filter(|columns| (2..=3).contains(&columns.len()))
            .map(|columns| Trunk {
                left: columns[0].0,
                right: columns[columns.len() - 1].0,
                ground: columns[0].1,
            })
            .collect()
    }

    fn felled(world: &World) -> World {
        let mut bare = world.clone();
        for y in 0..world.height() {
            for x in 0..world.width() {
                if matches!(world.material(x, y), Material::Wood | Material::Leaves) {
                    bare.place(x, y, Material::Empty);
                }
            }
        }
        bare
    }

    fn approach(game: &Game, trunk: &Trunk) -> Option<(bool, usize)> {
        let start = trunk.left - APPROACH;
        if start < 0 {
            return None;
        }
        let top = (start..start + 24)
            .filter_map(|x| footing(game.world(), x))
            .min()?
            - 14;
        let mut game = game.clone();
        game.spawn_vehicle(VehicleKind::Tank, IVec2 { x: start, y: top })?;
        for _ in 0..200 {
            game.step_vehicles(Buttons::empty());
        }
        let parked = game.vehicles().first()?.rect();
        if parked.max_x >= trunk.left - 6 || (parked.max_y + 1 - trunk.ground).abs() > 6 {
            return None;
        }
        let mut late_falls = 0;
        for tick in 0..DRIVE_TICKS {
            game.drive_tank(0, Buttons::RIGHT);
            game.step_vehicles(Buttons::empty());
            let falls = game
                .drain_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Toppled { .. }))
                .count();
            if tick >= DRIVE_TICKS / 2 {
                late_falls += falls;
            }
        }
        let end = game.vehicles().first()?.rect();
        Some((end.min_x > trunk.right, late_falls))
    }

    #[test]
    fn the_tank_fells_generated_trees() {
        let (mut reached, mut crossed, mut stuck_falls) = (0, 0, 0);
        for climate in [Climate::Temperate, Climate::Frozen] {
            let mut settings = GameSettings {
                terrain: TerrainMode::Generated,
                ..GameSettings::default()
            };
            settings.map.climate = climate;
            settings.map.vegetation = Vegetation::Dense;
            settings.map.structures = crate::map_options::Structures::None;
            for seed in 0..SEEDS {
                let (map, _) = crate::mapgen::generate_scene(&settings, 2, seed);
                let real = Game::new(settings.clone(), 2, &map, seed);
                let bare = Game::new(settings.clone(), 2, &felled(&map), seed);
                for trunk in trunks(&map) {
                    if !matches!(approach(&bare, &trunk), Some((true, _))) {
                        continue;
                    }
                    let Some((passed, late_falls)) = approach(&real, &trunk) else {
                        continue;
                    };
                    reached += 1;
                    crossed += usize::from(passed);
                    if !passed {
                        stuck_falls += late_falls;
                    }
                }
            }
        }
        assert!(reached >= 100, "{reached}");
        assert!(crossed * 10 >= reached * 9, "{crossed} of {reached}");
        assert_eq!(stuck_falls, 0);
    }
}
