use sf_core::IRect;
use sf_sim::{Material, SimEvent, World};

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn walled_box(width: i32, height: i32, seed: u64) -> World {
    let mut world = World::new(width, height, seed);
    fill(
        &mut world,
        IRect::new(0, 0, width - 1, height - 1),
        Material::Bedrock,
    );
    fill(
        &mut world,
        IRect::new(1, 1, width - 2, height - 2),
        Material::Empty,
    );
    world
}

fn run(world: &mut World, steps: u32) {
    for _ in 0..steps {
        world.step();
    }
}

#[test]
fn lava_and_water_make_obsidian_and_steam() {
    let mut world = World::new(8, 8, 30);
    fill(&mut world, IRect::new(2, 7, 5, 7), Material::Lava);
    fill(&mut world, IRect::new(2, 6, 5, 6), Material::Water);
    world.step();
    assert_eq!(world.count(Material::Obsidian), 4);
    assert_eq!(world.count(Material::Steam), 4);
    assert_eq!(world.count(Material::Lava), 0);
    assert_eq!(world.count(Material::Water), 0);
}

#[test]
fn steam_condenses_back_to_water() {
    let mut world = walled_box(20, 20, 32);
    fill(&mut world, IRect::new(1, 13, 10, 17), Material::Steam);
    assert_eq!(world.count(Material::Steam), 50);
    run(&mut world, 3000);
    assert_eq!(world.count(Material::Steam), 0);
    assert_eq!(world.count(Material::Water), 50);
}

#[test]
fn smoke_disappears() {
    let mut world = World::new(30, 30, 34);
    fill(&mut world, IRect::new(10, 20, 19, 24), Material::Smoke);
    assert_eq!(world.count(Material::Smoke), 50);
    run(&mut world, 1000);
    assert_eq!(world.count(Material::Smoke), 0);
    assert_eq!(world.count(Material::Empty), 30 * 30);
}

#[test]
fn fire_burns_wood_and_dies_out() {
    let mut world = World::new(32, 12, 36);
    fill(&mut world, IRect::new(0, 10, 31, 11), Material::Rock);
    fill(&mut world, IRect::new(6, 7, 25, 9), Material::Wood);
    fill(&mut world, IRect::new(7, 10, 10, 10), Material::Fire);
    assert_eq!(world.count(Material::Wood), 60);
    run(&mut world, 3000);
    assert_eq!(world.count(Material::Fire), 0);
    assert!(world.count(Material::Wood) < 60);
}

#[test]
fn water_extinguishes_fire() {
    let mut world = World::new(10, 10, 38);
    fill(&mut world, IRect::new(0, 5, 9, 9), Material::Water);
    world.place(5, 9, Material::Fire);
    let water = world.count(Material::Water);
    world.step();
    assert_eq!(world.count(Material::Fire), 0);
    assert_eq!(
        world.count(Material::Water) + world.count(Material::Steam),
        water
    );
}

#[test]
fn acid_eats_rock_and_is_consumed() {
    let mut world = World::new(20, 20, 40);
    fill(&mut world, IRect::new(0, 12, 19, 19), Material::Rock);
    fill(&mut world, IRect::new(4, 8, 15, 11), Material::Acid);
    let rock = world.count(Material::Rock);
    let acid = world.count(Material::Acid);
    run(&mut world, 2000);
    assert!(world.count(Material::Rock) < rock);
    assert!(world.count(Material::Acid) < acid);
}

#[test]
fn reaction_candidates_keep_themselves_awake() {
    let sealed_in_rock = |cells: &[(i32, i32, Material)]| {
        let mut world = World::new(9, 9, 41);
        fill(&mut world, IRect::new(0, 0, 8, 8), Material::Rock);
        for &(x, y, mat) in cells {
            world.place(x, y, mat);
        }
        run(&mut world, 1000);
        world
    };
    let burnt = sealed_in_rock(&[(4, 4, Material::Lava), (4, 3, Material::Wood)]);
    assert_eq!(burnt.count(Material::Wood), 0);
    let thawed = sealed_in_rock(&[(4, 4, Material::Lava), (4, 5, Material::Ice)]);
    assert_eq!(thawed.count(Material::Ice), 0);
    let corroded = sealed_in_rock(&[(4, 4, Material::Acid)]);
    assert_eq!(corroded.count(Material::Acid), 0);
    assert!(corroded.count(Material::Rock) < 80);
}

#[test]
fn ice_melts_near_lava() {
    let mut world = World::new(12, 8, 42);
    fill(&mut world, IRect::new(0, 7, 11, 7), Material::Rock);
    fill(&mut world, IRect::new(2, 4, 4, 6), Material::Ice);
    fill(&mut world, IRect::new(5, 4, 7, 6), Material::Lava);
    fill(&mut world, IRect::new(8, 3, 8, 6), Material::Rock);
    let ice = world.count(Material::Ice);
    run(&mut world, 200);
    assert!(world.count(Material::Ice) < ice);
    assert!(world.count(Material::Obsidian) > 0);
}

#[test]
fn gunpowder_ignition_emits_explosion_event() {
    let mut world = World::new(10, 10, 44);
    world.place(5, 9, Material::Gunpowder);
    world.place(4, 9, Material::Fire);
    let mut events = Vec::new();
    for _ in 0..10 {
        world.step();
        events.extend(world.drain_events());
    }
    assert!(
        events.contains(&SimEvent::Explosion {
            x: 5,
            y: 9,
            radius: 4
        }),
        "{events:?}"
    );
}

#[test]
fn explosion_queue_releases_at_most_64_per_tick() {
    let mut world = World::new(100, 4, 46);
    fill(&mut world, IRect::new(0, 3, 99, 3), Material::Gunpowder);
    fill(&mut world, IRect::new(0, 2, 99, 2), Material::Fire);
    let blasts = |columns: std::ops::Range<i32>| -> Vec<SimEvent> {
        columns
            .map(|x| SimEvent::Explosion { x, y: 3, radius: 4 })
            .collect()
    };
    world.step();
    assert_eq!(world.drain_events(), blasts(0..64));
    world.step();
    assert_eq!(world.drain_events(), blasts(64..100));
    world.step();
    assert!(world.drain_events().is_empty());
}

#[test]
fn long_run_ephemeral_cells_expire() {
    let mut world = walled_box(24, 24, 48);
    for y in 1..23 {
        for x in 1..23 {
            let mat = match (x + y) % 3 {
                0 => Material::Fire,
                1 => Material::Smoke,
                _ => Material::Steam,
            };
            world.place(x, y, mat);
        }
    }
    run(&mut world, 10_000);
    assert_eq!(world.tick(), 10_000);
    assert_eq!(world.count(Material::Fire), 0);
    assert_eq!(world.count(Material::Smoke), 0);
    assert_eq!(world.count(Material::Steam), 0);
    let remaining = world.count(Material::Bedrock)
        + world.count(Material::Empty)
        + world.count(Material::Water);
    assert_eq!(remaining, 24 * 24);
}

#[test]
fn ice_next_to_fire_thaws_into_water() {
    let mut world = walled_box(7, 7, 36);
    fill(&mut world, IRect::new(1, 1, 5, 5), Material::Fire);
    world.place(3, 3, Material::Ice);
    run(&mut world, 25);
    assert_eq!(world.count(Material::Ice), 0);
}

#[test]
fn snow_falls_and_piles_on_the_ground() {
    let mut world = World::new(20, 20, 40);
    fill(&mut world, IRect::new(0, 19, 19, 19), Material::Rock);
    world.place(10, 2, Material::Snow);
    run(&mut world, 60);
    assert_eq!(world.count(Material::Snow), 1);
    assert_eq!(world.material(10, 18), Material::Snow);
}

#[test]
fn snow_melts_next_to_fire() {
    let mut world = World::new(12, 12, 41);
    fill(&mut world, IRect::new(0, 11, 11, 11), Material::Rock);
    fill(&mut world, IRect::new(3, 10, 8, 10), Material::Snow);
    fill(&mut world, IRect::new(3, 8, 8, 9), Material::Fire);
    run(&mut world, 200);
    assert!(world.count(Material::Snow) < 6);
    assert!(world.count(Material::Water) > 0);
}

#[test]
fn snow_melts_on_lava() {
    let mut world = World::new(12, 12, 42);
    fill(&mut world, IRect::new(0, 11, 11, 11), Material::Rock);
    fill(&mut world, IRect::new(3, 10, 8, 10), Material::Lava);
    fill(&mut world, IRect::new(3, 9, 8, 9), Material::Snow);
    run(&mut world, 300);
    assert_eq!(world.count(Material::Snow), 0);
}
