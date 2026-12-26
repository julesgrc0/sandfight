use super::{Map, Tally, first_solid, island_columns};
use crate::MapSize;
use crate::mapgen::BEDROCK_ROWS;
use sf_sim::{Material, World};

pub(super) const CAVE_SEEDS: u64 = 50;
const SEALED_MAPS_PERCENT: usize = 90;
const MAX_SEALED_PERCENT: usize = 10;
const GALLERY_DEPTH: i32 = 12;
const CRUST_ROWS: i32 = 20;
const LAYERS: usize = 3;
const LEAST_HOLLOW_PERCENT: usize = 20;
const LEAST_HOLLOW_PERCENT_ON_SMALL_MAPS: usize = 4;
const MOST_HOLLOW_PERCENT: usize = 65;

fn soil_top(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| {
            matches!(
                world.material(x, y),
                Material::Dirt
                    | Material::Rock
                    | Material::Sand
                    | Material::Grass
                    | Material::Bedrock
            )
        })
        .unwrap_or(world.height())
}

struct Air {
    reached: Vec<bool>,
}

fn open_air(world: &World) -> Air {
    let (width, height) = (world.width(), world.height());
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut reached = vec![false; (width * height) as usize];
    let mut stack = Vec::new();
    for x in 0..width {
        let top = soil_top(world, x);
        for y in 0..=(top + 1).min(height - 1) {
            if world.material(x, y) == Material::Empty && !reached[index(x, y)] {
                reached[index(x, y)] = true;
                stack.push((x, y));
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if nx < 0 || ny < 0 || nx >= width || ny >= height {
                continue;
            }
            if world.material(nx, ny) == Material::Empty && !reached[index(nx, ny)] {
                reached[index(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }
    }
    Air { reached }
}

fn underground_cells(world: &World) -> impl Iterator<Item = (i32, i32)> + '_ {
    (0..world.width()).flat_map(move |x| {
        let top = soil_top(world, x);
        (top + 2..world.height()).map(move |y| (x, y))
    })
}

pub(super) fn caves_fill_every_depth_without_swallowing_the_ground(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let floor = world.height() - BEDROCK_ROWS;
    let mut ground = [0usize; LAYERS];
    let mut hollow = [0usize; LAYERS];
    for x in island_columns(world) {
        let Some((surface, _)) = first_solid(world, x) else {
            continue;
        };
        let top = surface + CRUST_ROWS;
        for y in top..floor {
            let layer = (y - top) as usize * LAYERS / (floor - top) as usize;
            ground[layer] += 1;
            hollow[layer] += usize::from(world.material(x, y) == Material::Empty);
        }
    }
    let least = if size == MapSize::Small {
        LEAST_HOLLOW_PERCENT_ON_SMALL_MAPS
    } else {
        LEAST_HOLLOW_PERCENT
    };
    for (layer, (&hollow, &ground)) in hollow.iter().zip(&ground).enumerate() {
        assert!(
            hollow * 100 >= ground * least,
            "{size:?} {seed} layer {layer}: {hollow} of {ground}"
        );
        assert!(
            hollow * 100 <= ground * MOST_HOLLOW_PERCENT,
            "{size:?} {seed} layer {layer}: {hollow} of {ground}"
        );
    }
}

pub(super) fn lava_only_fills_local_basins(map: &Map, tally: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let width = world.width();
    let island = island_columns(world).len() as i32;
    let mut total = 0;
    for y in 0..world.height() {
        let lava = (0..width)
            .filter(|&x| world.material(x, y) == Material::Lava)
            .count() as i32;
        assert!(lava * 3 <= island, "{size:?} {seed} row {y}: {lava}");
        total += lava;
    }
    tally.with_lava += usize::from(total > 0);
    let zone = world.height() - world.height() / 6;
    for y in 0..zone {
        for x in 0..width {
            assert_ne!(world.material(x, y), Material::Lava, "{size:?} {seed}");
        }
    }
}

pub(super) fn some_map_holds_lava(tally: &Tally) {
    let with_lava = tally.with_lava;
    assert!(with_lava > 0);
}

pub(super) fn no_usable_cave_is_sealed_off(map: &Map, tally: &mut Tally) {
    let world = map.world();
    let air = open_air(world);
    let (mut hollow, mut sealed) = (0usize, 0usize);
    for (x, y) in underground_cells(world) {
        if world.material(x, y) == Material::Empty {
            hollow += 1;
            sealed += usize::from(!air.reached[(y * world.width() + x) as usize]);
        }
    }
    if sealed * 100 <= hollow * MAX_SEALED_PERCENT {
        tally.healthy += 1;
    }
}

pub(super) fn most_maps_have_open_caves(tally: &Tally) {
    let healthy = tally.healthy;
    assert!(
        healthy * 100 >= CAVE_SEEDS as usize * SEALED_MAPS_PERCENT,
        "{healthy} of {CAVE_SEEDS}"
    );
}

pub(super) fn the_cave_network_opens_to_the_surface(map: &Map, _: &mut Tally) {
    let (seed, world) = (map.seed, map.world());
    let air = open_air(world);
    let reaches_a_gallery = underground_cells(world).any(|(x, y)| {
        y > soil_top(world, x) + GALLERY_DEPTH && air.reached[(y * world.width() + x) as usize]
    });
    assert!(reaches_a_gallery, "seed {seed}");
}
