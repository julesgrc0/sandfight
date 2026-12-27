use sf_core::hash32;
use sf_sim::scenes::{busy_scene, idle_terrain};
use sf_sim::{Material, World};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 360;
const SEED: u64 = 1;
const TICKS: usize = 600;
const CHECKPOINTS: [usize; 4] = [1, 10, 60, 600];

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

fn trail(mut world: World, disturb: impl Fn(&mut World, usize)) -> Vec<u64> {
    let mut checksums = Vec::new();
    for tick in 1..=CHECKPOINTS[CHECKPOINTS.len() - 1] {
        disturb(&mut world, tick);
        world.step();
        if CHECKPOINTS.contains(&tick) {
            checksums.push(world.checksum());
        }
    }
    checksums
}

fn patchwork(width: i32, height: i32, seed: u32) -> World {
    let mut world = World::new(width, height, SEED);
    for y in 0..height {
        for x in 0..width {
            let pick = hash32(x as u32, y as u32, seed) as usize % Material::COUNT;
            world.place(x, y, Material::ALL[pick]);
        }
    }
    world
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

#[test]
fn busy_scene_matches_golden_checksums() {
    assert_eq!(
        trail(busy_scene(SEED), |_, _| {}),
        [
            1568575267202831813,
            6764169875222419543,
            7357097145051810164,
            11353542430393582267
        ]
    );
}

#[test]
fn bombed_scene_matches_golden_checksums() {
    let bombed = trail(busy_scene(7), |world, tick| {
        if tick % 20 == 0 {
            world.explode((tick * 37 % 480) as i32, (tick * 53 % 270) as i32, 12);
        }
    });
    assert_eq!(
        bombed,
        [
            17094362330378019295,
            12062456003732660988,
            12946199440368489220,
            8415232340388838296
        ]
    );
}

#[test]
fn patchwork_of_every_material_matches_golden_checksums() {
    assert_eq!(
        trail(patchwork(203, 131, 5), |_, _| {}),
        [
            4062710706426124269,
            16307637802784438042,
            14820717547794794570,
            12649223526393250586
        ]
    );
}
