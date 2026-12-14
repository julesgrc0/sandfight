use crate::{Material, World};

const BUSY_WIDTH: i32 = 480;
const BUSY_HEIGHT: i32 = 270;
const DIRT_TOP: i32 = 240;
const ROCK_TOP: i32 = 250;
const DUNE_LEFT: i32 = 20;
const DUNE_RIGHT: i32 = 170;
const DUNE_HEIGHT: i32 = 30;

const IDLE_SETTLE_LIMIT: u32 = 20_000;

const CALM_WIDTH: i32 = 128;
const CALM_HEIGHT: i32 = 96;
const CALM_FLOOR_TOP: i32 = 88;
const CALM_BASIN_TOP: i32 = 64;
const CALM_WATER_TOP: i32 = 72;
const CALM_SAND_TOP: i32 = 64;

fn fill(world: &mut World, min_x: i32, min_y: i32, max_x: i32, max_y: i32, mat: Material) {
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            world.place(x, y, mat);
        }
    }
}

pub fn busy_scene(seed: u64) -> World {
    let mut world = World::new(BUSY_WIDTH, BUSY_HEIGHT, seed);
    let last_x = BUSY_WIDTH - 1;
    let surface = DIRT_TOP - 1;
    fill(
        &mut world,
        0,
        ROCK_TOP,
        last_x,
        BUSY_HEIGHT - 1,
        Material::Rock,
    );
    fill(
        &mut world,
        0,
        DIRT_TOP,
        last_x,
        ROCK_TOP - 1,
        Material::Dirt,
    );
    let dune_middle = (DUNE_LEFT + DUNE_RIGHT) / 2;
    let dune_half_width = (DUNE_RIGHT - DUNE_LEFT) / 2;
    for x in DUNE_LEFT..=DUNE_RIGHT {
        let height = DUNE_HEIGHT - (x - dune_middle).abs() * DUNE_HEIGHT / dune_half_width;
        fill(&mut world, x, surface - height, x, surface, Material::Sand);
    }
    fill(&mut world, 189, 210, 189, surface, Material::Rock);
    fill(&mut world, 321, 210, 321, surface, Material::Rock);
    fill(&mut world, 190, 220, 320, surface, Material::Water);
    fill(&mut world, 190, 212, 320, 219, Material::Oil);
    fill(
        &mut world,
        340,
        surface - 3,
        370,
        surface,
        Material::Gunpowder,
    );
    fill(&mut world, 384, surface - 13, 399, surface, Material::Ice);
    fill(&mut world, 400, surface - 13, 415, surface, Material::Lava);
    fill(&mut world, 416, surface - 13, 430, surface, Material::Wood);
    fill(&mut world, 439, 220, 439, surface, Material::Rock);
    fill(&mut world, 461, 220, 461, surface, Material::Rock);
    fill(&mut world, 440, 225, 460, surface, Material::Acid);
    world
}

pub fn calm_scene(seed: u64) -> World {
    let mut world = World::new(CALM_WIDTH, CALM_HEIGHT, seed);
    let last_x = CALM_WIDTH - 1;
    let last_y = CALM_HEIGHT - 1;
    fill(
        &mut world,
        0,
        CALM_FLOOR_TOP,
        last_x,
        last_y,
        Material::Rock,
    );
    fill(
        &mut world,
        0,
        CALM_BASIN_TOP,
        0,
        CALM_FLOOR_TOP - 1,
        Material::Rock,
    );
    fill(
        &mut world,
        last_x,
        CALM_BASIN_TOP,
        last_x,
        CALM_FLOOR_TOP - 1,
        Material::Rock,
    );
    fill(
        &mut world,
        1,
        CALM_WATER_TOP,
        last_x - 1,
        CALM_FLOOR_TOP - 1,
        Material::Water,
    );
    fill(
        &mut world,
        1,
        CALM_SAND_TOP,
        last_x - 1,
        CALM_WATER_TOP - 1,
        Material::Sand,
    );
    world
}

pub fn sand_rain(width: i32, height: i32, seed: u64) -> World {
    let mut world = World::new(width, height, seed);
    fill(&mut world, 0, 0, width - 1, height / 3 - 1, Material::Sand);
    world
}

pub fn water_pool(width: i32, height: i32, seed: u64) -> World {
    let mut world = World::new(width, height, seed);
    let dam_x = width / 2;
    let surface = height / 2;
    fill(
        &mut world,
        0,
        surface,
        dam_x - 1,
        height - 1,
        Material::Water,
    );
    fill(
        &mut world,
        dam_x,
        surface,
        dam_x,
        height - 1,
        Material::Rock,
    );
    world
}

pub fn idle_terrain(width: i32, height: i32, seed: u64) -> World {
    let mut world = World::new(width, height, seed);
    let rock_top = height * 5 / 6;
    let dirt_top = height * 3 / 4;
    fill(
        &mut world,
        0,
        rock_top,
        width - 1,
        height - 1,
        Material::Rock,
    );
    fill(
        &mut world,
        0,
        dirt_top,
        width - 1,
        rock_top - 1,
        Material::Dirt,
    );
    let pile_middle = width / 2;
    let pile_half_width = width / 8;
    for x in pile_middle - pile_half_width..=pile_middle + pile_half_width {
        let pile_height = pile_half_width - (x - pile_middle).abs();
        fill(
            &mut world,
            x,
            dirt_top - pile_height,
            x,
            dirt_top - 1,
            Material::Sand,
        );
    }
    let mut steps = 0;
    while !world.is_settled() && steps < IDLE_SETTLE_LIMIT {
        world.step();
        steps += 1;
    }
    world
}
