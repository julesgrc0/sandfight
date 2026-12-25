use sf_sim::scenes::idle_terrain;
use sf_sim::{Material, World};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 360;
const SEED: u64 = 1;
const TICKS: usize = 600;

fn fill(world: &mut World, min_x: i32, min_y: i32, max_x: i32, max_y: i32, mat: Material) {
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            world.place(x, y, mat);
        }
    }
}

fn idle() -> World {
    idle_terrain(WIDTH, HEIGHT, SEED)
}

fn sand() -> World {
    let mut world = World::new(WIDTH, HEIGHT, SEED);
    fill(
        &mut world,
        0,
        0,
        WIDTH - 1,
        HEIGHT * 3 / 10 - 1,
        Material::Sand,
    );
    world
}

fn liquids() -> World {
    let mut world = World::new(WIDTH, HEIGHT, SEED);
    let bottom = HEIGHT * 3 / 10 - 1;
    let half = WIDTH / 2;
    fill(&mut world, 0, 0, half - 1, bottom, Material::Water);
    fill(&mut world, half, 0, WIDTH - 1, bottom, Material::Lava);
    world
}

fn run(mut world: World) -> u64 {
    for _ in 0..TICKS {
        world.step();
    }
    world.checksum()
}

#[test]
fn idle_scene_matches_golden_checksum() {
    assert_eq!(run(idle()), 14951566394714230139);
}

#[test]
fn sand_scene_matches_golden_checksum() {
    assert_eq!(run(sand()), 8396914874650613372);
}

#[test]
fn liquid_scene_matches_golden_checksum() {
    assert_eq!(run(liquids()), 5726440761395011934);
}
