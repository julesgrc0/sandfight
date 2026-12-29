use sf_core::{IRect, hash32};
use sf_sim::scenes::busy_scene;
use sf_sim::{Material, RayHit, SimEvent, World};

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn explosions_in(events: &[SimEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, SimEvent::Explosion { .. }))
        .count()
}

#[test]
fn explosion_clears_disc() {
    let mut world = World::new(64, 64, 50);
    let bounds = world.bounds();
    fill(&mut world, bounds, Material::Dirt);
    let report = world.explode(32, 32, 8);
    assert!(report.removed > 0);
    for y in 0..64 {
        for x in 0..64 {
            let (dx, dy) = (x - 32, y - 32);
            if dx * dx + dy * dy <= 25 {
                assert_ne!(world.material(x, y), Material::Dirt, "({x}, {y})");
            }
        }
    }
    assert_eq!(world.material(32, 5), Material::Dirt);
}

#[test]
fn explosion_spares_bedrock_and_body() {
    let mut world = World::new(32, 32, 51);
    let bounds = world.bounds();
    fill(&mut world, bounds, Material::Dirt);
    world.place(16, 16, Material::Bedrock);
    world.place(17, 16, Material::Body);
    world.place(15, 17, Material::Bedrock);
    world.explode(16, 16, 8);
    assert_eq!(world.material(16, 16), Material::Bedrock);
    assert_eq!(world.material(17, 16), Material::Body);
    assert_eq!(world.material(15, 17), Material::Bedrock);
}

#[test]
fn debris_lands_and_conserves_mass() {
    let mut world = World::new(96, 64, 52);
    fill(&mut world, IRect::new(0, 32, 95, 63), Material::Sand);
    let initial = world.count(Material::Sand);
    let report = world.explode(48, 36, 7);
    assert!(report.removed > 0);
    assert!(report.debris > 0);
    assert!(world.particle_count() > 0);
    for _ in 0..400 {
        world.step();
    }
    assert_eq!(world.particle_count(), 0);
    assert_eq!(
        world.count(Material::Sand),
        initial - report.removed as usize + report.debris as usize
    );
}

#[test]
fn explosion_near_edges_no_panic() {
    for radius in [0, 5, 5000] {
        for (x, y) in [
            (0, 0),
            (39, 0),
            (0, 29),
            (39, 29),
            (-100, -100),
            (i32::MAX, i32::MAX),
            (i32::MIN, 15),
        ] {
            let mut world = World::new(40, 30, 53);
            let bounds = world.bounds();
            fill(&mut world, bounds, Material::Dirt);
            world.explode(x, y, radius);
            for _ in 0..60 {
                world.step();
            }
        }
    }
    let mut tiny = World::new(1, 1, 54);
    tiny.place(0, 0, Material::Sand);
    tiny.explode(0, 0, 5000);
    tiny.step();
}

#[test]
fn explosion_ignites_flammable_cells_in_the_ring() {
    let mut world = World::new(40, 40, 55);
    fill(&mut world, IRect::new(10, 20, 29, 21), Material::Wood);
    let mut ignited = 0;
    for offset in 0..40 {
        let mut copy = world.clone();
        ignited += copy.explode(offset % 20 + 10, 26, 4).ignited;
    }
    assert!(ignited > 0);
}

#[test]
fn gunpowder_chains() {
    let mut world = World::new(80, 20, 56);
    fill(&mut world, IRect::new(10, 10, 49, 10), Material::Gunpowder);
    world.explode(10, 10, 3);
    let mut events = world.drain_events();
    for _ in 0..120 {
        world.step();
        events.extend(world.drain_events());
    }
    assert!(explosions_in(&events) >= 3, "{}", explosions_in(&events));
}

#[test]
fn raycast_hits_first_blocking() {
    let mut world = World::new(20, 10, 57);
    world.place(2, 5, Material::Rock);
    world.place(8, 5, Material::Rock);
    world.place(12, 5, Material::Rock);
    let is_rock = |mat| mat == Material::Rock;
    assert_eq!(
        world.raycast(2, 5, 18, 5, is_rock),
        Some(RayHit {
            x: 8,
            y: 5,
            mat: Material::Rock
        })
    );
    assert_eq!(world.raycast(13, 5, 18, 5, is_rock), None);
    assert_eq!(
        world.raycast(18, 5, 3, 5, is_rock).map(|hit| hit.x),
        Some(12)
    );
}

#[test]
fn raycast_stops_at_world_edge() {
    let world = World::new(10, 10, 58);
    assert_eq!(
        world.raycast(5, 5, 50, 5, |mat| mat == Material::Bedrock),
        Some(RayHit {
            x: 10,
            y: 5,
            mat: Material::Bedrock
        })
    );
    assert_eq!(
        world.raycast(5, 5, 50, 5, |mat| mat == Material::Rock),
        None
    );
}

#[test]
fn blocking_queries() {
    let mut world = World::new(10, 10, 59);
    world.place(3, 3, Material::Rock);
    world.place(4, 3, Material::Sand);
    world.place(5, 3, Material::Water);
    world.place(6, 3, Material::Body);
    assert!(world.is_blocking(3, 3));
    assert!(world.is_blocking(4, 3));
    assert!(!world.is_blocking(5, 3));
    assert!(world.is_blocking(6, 3));
    assert!(world.is_blocking(-1, 0));
    assert!(!world.rect_blocked(IRect::new(5, 3, 5, 5)));
    assert!(world.rect_blocked(IRect::new(2, 2, 3, 3)));
    assert!(world.rect_blocked(IRect::new(8, 8, 10, 10)));
    assert!(!world.rect_blocked(IRect::EMPTY));
    assert_eq!(
        world.count_in_rect(IRect::new(0, 0, 9, 9), |mat| mat != Material::Empty),
        4
    );
    assert_eq!(
        world.count_in_rect(IRect::new(-5, -5, 3, 3), |mat| mat == Material::Rock),
        1
    );
}

#[test]
fn spawn_blob_fills_only_empty_and_gas() {
    let mut world = World::new(20, 20, 60);
    world.place(10, 10, Material::Rock);
    world.place(11, 10, Material::Smoke);
    let filled = world.spawn_blob(10, 10, 2, Material::Water);
    assert_eq!(world.count(Material::Water) as u32, filled);
    assert_eq!(world.material(10, 10), Material::Rock);
    assert_eq!(world.material(11, 10), Material::Water);
    assert_eq!(world.count(Material::Smoke), 0);
}

#[test]
fn body_supports_sand() {
    let mut world = World::new(20, 40, 61);
    fill(&mut world, IRect::new(0, 38, 19, 39), Material::Rock);
    assert_eq!(world.stamp_body(IRect::new(8, 29, 12, 37)), 45);
    world.place(10, 5, Material::Sand);
    for _ in 0..200 {
        world.step();
    }
    assert_eq!(world.material(10, 28), Material::Sand);
    world.clear_bodies();
    assert_eq!(world.count(Material::Body), 0);
    for _ in 0..30 {
        world.step();
    }
    assert_eq!(world.material(10, 37), Material::Sand);
}

fn place_all(world: &mut World, cells: &[(i32, i32)], mat: Material) {
    for &(x, y) in cells {
        world.place(x, y, mat);
    }
}

fn solid_count(world: &World, cells: &[(i32, i32)]) -> usize {
    cells
        .iter()
        .filter(|&&(x, y)| world.material(x, y) != Material::Empty)
        .count()
}

#[test]
fn explosions_remove_loose_specks() {
    let mut world = World::new(64, 64, 60);
    let one = [(37, 32)];
    let three = [(27, 28), (28, 28), (29, 28)];
    let four = [(26, 36), (27, 36), (26, 37), (27, 37)];
    let five = [(28, 26), (29, 26), (30, 26), (31, 26), (32, 26)];
    let grounded = [(37, 36), (37, 37), (37, 38), (36, 38), (35, 38), (34, 38)];
    for cells in [&one[..], &three[..], &four[..], &five[..]] {
        place_all(&mut world, cells, Material::Dirt);
    }
    place_all(&mut world, &grounded, Material::Rock);
    for x in 30..=63 {
        world.place(x, 39, Material::Rock);
    }
    world.explode(32, 32, 4);
    assert_eq!(solid_count(&world, &one), 0);
    assert_eq!(solid_count(&world, &three), 0);
    assert_eq!(solid_count(&world, &four), 0);
    assert_eq!(solid_count(&world, &five), 0);
    assert_eq!(solid_count(&world, &grounded), grounded.len());
}

#[test]
fn loose_specks_far_from_the_blast_are_left_alone() {
    let mut world = World::new(64, 64, 61);
    world.place(5, 5, Material::Dirt);
    world.explode(48, 48, 4);
    assert_eq!(world.material(5, 5), Material::Dirt);
}

#[test]
fn loose_speck_cleanup_spares_liquids_and_unbreakable_cells() {
    let mut world = World::new(64, 64, 62);
    world.place(37, 32, Material::Water);
    world.place(38, 30, Material::Bedrock);
    world.place(27, 30, Material::Sand);
    world.place(26, 34, Material::Bedrock);
    world.place(27, 34, Material::Dirt);
    world.explode(32, 32, 4);
    assert_eq!(world.material(37, 32), Material::Water);
    assert_eq!(world.material(38, 30), Material::Bedrock);
    assert_eq!(world.material(27, 30), Material::Sand);
    assert_eq!(world.material(26, 34), Material::Bedrock);
    assert_eq!(world.material(27, 34), Material::Dirt);
}

#[test]
fn loose_specks_become_debris_particles() {
    let mut world = World::new(64, 64, 63);
    world.place(37, 32, Material::Dirt);
    world.explode(32, 32, 4);
    assert_eq!(world.particle_count(), 1);
}

#[test]
fn explosions_keep_their_exact_result() {
    let mut world = busy_scene(7);
    let (width, height) = (world.width() as u32, world.height() as u32);
    for shot in 0..40u32 {
        let x = (hash32(shot, 1, 0x51ed) % width) as i32;
        let y = (hash32(shot, 2, 0x51ed) % height) as i32;
        let radius = 6 + (hash32(shot, 3, 0x51ed) % 14) as i32;
        world.explode(x, y, radius);
        for _ in 0..3 {
            world.step();
        }
    }
    assert_eq!(world.checksum(), 5556115548400637517);
}
