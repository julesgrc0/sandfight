use sf_core::IRect;
use sf_sim::{Cell, Material, World};

#[test]
fn oob_access_never_panics() {
    let mut world = World::new(32, 16, 1);
    let (width, height) = (world.width(), world.height());
    let outside = [
        (-1, 0),
        (0, -1),
        (width, 0),
        (0, height),
        (i32::MIN, i32::MAX),
        (i32::MAX, i32::MIN),
    ];
    let untouched = world.checksum();
    for (x, y) in outside {
        assert!(!world.in_bounds(x, y));
        assert_eq!(world.get(x, y).mat, Material::Bedrock);
        assert_eq!(world.material(x, y), Material::Bedrock);
        world.set(
            x,
            y,
            Cell {
                mat: Material::Sand,
                ..Cell::EMPTY
            },
        );
        world.place(x, y, Material::Water);
    }
    assert_eq!(world.checksum(), untouched);
    assert_eq!(world.active_chunks(), 0);
}

#[test]
fn new_world_is_settled() {
    let world = World::new(200, 100, 3);
    assert!(world.is_settled());
    assert_eq!(world.active_chunks(), 0);
    assert_eq!(world.count(Material::Empty), 200 * 100);
}

#[test]
fn sizes_are_clamped_to_one() {
    let world = World::new(0, -7, 3);
    assert_eq!((world.width(), world.height()), (1, 1));
    assert_eq!(world.bounds(), IRect::new(0, 0, 0, 0));
    assert_eq!(world.count(Material::Empty), 1);
}

#[test]
fn static_cells_go_to_sleep() {
    let mut world = World::new(128, 128, 5);
    world.place(10, 10, Material::Rock);
    assert!(world.active_chunks() >= 1);
    world.step();
    assert_eq!(world.last_stats().active_chunks, 1);
    assert_eq!(world.last_stats().visited_cells, 9);
    for _ in 0..2 {
        world.step();
    }
    assert_eq!(world.active_chunks(), 0);
    assert!(world.is_settled());
    assert_eq!(world.material(10, 10), Material::Rock);
}

#[test]
fn changes_wake_every_overlapped_chunk() {
    let mut world = World::new(128, 128, 5);
    world.place(64, 64, Material::Rock);
    assert_eq!(world.active_chunks(), 4);
    world.step();
    assert_eq!(world.last_stats().active_chunks, 4);
    assert_eq!(world.last_stats().visited_cells, 9);
    assert_eq!(world.active_chunks(), 0);
}

#[test]
fn odd_sizes_step_cleanly() {
    for (width, height) in [(1, 1), (100, 37), (65, 65)] {
        let mut world = World::new(width, height, 9);
        let corners = [
            (0, 0),
            (width - 1, 0),
            (0, height - 1),
            (width - 1, height - 1),
        ];
        for (x, y) in corners {
            world.place(x, y, Material::Sand);
        }
        let sand = world.count(Material::Sand);
        for _ in 0..200 {
            world.step();
        }
        assert_eq!(world.count(Material::Sand), sand, "{width}x{height}");
    }
}

#[test]
fn checksum_tracks_content() {
    let mut a = World::new(64, 48, 11);
    let mut b = World::new(64, 48, 11);
    assert_eq!(a.checksum(), b.checksum());
    a.place(5, 7, Material::Rock);
    assert_ne!(a.checksum(), b.checksum());
    b.place(5, 7, Material::Rock);
    assert_eq!(a.checksum(), b.checksum());
    assert_ne!(World::new(64, 48, 12).checksum(), b.checksum());
    assert_ne!(
        World::new(48, 64, 11).checksum(),
        World::new(64, 48, 11).checksum()
    );
    a.step();
    assert_ne!(a.checksum(), b.checksum());
}

#[test]
fn checksum_covers_shade_and_life() {
    let sand = Cell {
        mat: Material::Sand,
        ..Cell::EMPTY
    };
    let mut plain = World::new(8, 8, 1);
    let mut shaded = World::new(8, 8, 1);
    let mut aged = World::new(8, 8, 1);
    plain.set(2, 2, sand);
    shaded.set(2, 2, Cell { shade: 1, ..sand });
    aged.set(2, 2, Cell { life: 1, ..sand });
    assert_ne!(plain.checksum(), shaded.checksum());
    assert_ne!(plain.checksum(), aged.checksum());
}

#[test]
fn set_drops_step_flags() {
    let mut world = World::new(8, 8, 1);
    let flagged = Cell {
        mat: Material::Sand,
        flags: Cell::FLAG_MOVED | Cell::FLAG_CLOCK,
        ..Cell::EMPTY
    };
    world.set(3, 3, flagged);
    assert_eq!(
        world.get(3, 3),
        Cell {
            flags: 0,
            ..flagged
        }
    );
}

#[test]
fn wake_all_activates_every_chunk() {
    let mut world = World::new(130, 70, 2);
    world.wake_all();
    assert_eq!(world.active_chunks(), 6);
    assert!(!world.is_settled());
    world.step();
    assert_eq!(world.last_stats().active_chunks, 6);
    assert_eq!(world.last_stats().visited_cells, 130 * 70);
    assert_eq!(world.active_chunks(), 0);
}

#[test]
fn wake_rect_is_clipped_to_the_world() {
    let mut world = World::new(130, 70, 2);
    world.wake_rect(IRect::new(-500, -500, -1, -1));
    assert_eq!(world.active_chunks(), 0);
    world.wake_rect(IRect::new(60, 60, 70, 65));
    assert_eq!(world.active_chunks(), 4);
    world.step();
    assert_eq!(world.last_stats().visited_cells, 11 * 6);
}

fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

fn cells_of(world: &World, mat: Material) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    for y in 0..world.height() {
        for x in 0..world.width() {
            if world.material(x, y) == mat {
                found.push((x, y));
            }
        }
    }
    found
}

#[test]
fn sand_falls_to_floor() {
    let mut world = World::new(16, 16, 4);
    world.place(5, 0, Material::Sand);
    for _ in 0..20 {
        world.step();
    }
    assert_eq!(world.material(5, 15), Material::Sand);
    assert_eq!(world.count(Material::Sand), 1);
}

#[test]
fn sand_forms_a_pile() {
    let mut world = World::new(17, 12, 6);
    for _ in 0..9 {
        world.place(8, 0, Material::Sand);
        for _ in 0..3 {
            world.step();
        }
    }
    for _ in 0..200 {
        world.step();
    }
    let sand = cells_of(&world, Material::Sand);
    let on_floor = sand.iter().filter(|&&(_, y)| y == 11).count();
    assert_eq!(sand.len(), 9);
    assert!(on_floor >= 3, "{on_floor} grains on the floor");
    assert!(sand.iter().all(|&(_, y)| y >= 8), "{sand:?}");
}

#[test]
fn sand_sinks_through_water() {
    let mut world = World::new(8, 10, 8);
    fill(&mut world, IRect::new(0, 6, 7, 9), Material::Water);
    fill(&mut world, IRect::new(2, 3, 5, 4), Material::Sand);
    let water = world.count(Material::Water);
    for _ in 0..300 {
        world.step();
    }
    let sand = cells_of(&world, Material::Sand);
    assert_eq!(sand.len(), 8);
    assert!(sand.iter().all(|&(_, y)| y >= 6), "{sand:?}");
    assert_eq!(world.count(Material::Water), water);
}

#[test]
fn sand_falls_through_smoke_and_rests_on_lava() {
    let mut world = World::new(5, 8, 12);
    fill(&mut world, IRect::new(0, 7, 4, 7), Material::Lava);
    fill(&mut world, IRect::new(2, 2, 2, 5), Material::Smoke);
    world.place(2, 0, Material::Sand);
    for _ in 0..30 {
        world.step();
    }
    assert_eq!(world.material(2, 6), Material::Sand);
    assert_eq!(world.count(Material::Lava), 5);
}

#[test]
fn powders_never_leave_the_world() {
    let mut world = World::new(30, 20, 10);
    for x in 0..30 {
        world.place(x, 0, Material::Sand);
        world.place(x, 19, Material::Sand);
    }
    for y in 0..20 {
        world.place(0, y, Material::Sand);
        world.place(29, y, Material::Sand);
    }
    let sand = world.count(Material::Sand);
    for _ in 0..300 {
        world.step();
    }
    assert_eq!(world.count(Material::Sand), sand);
}

#[test]
fn water_levels_out() {
    let mut world = World::new(40, 10, 14);
    fill(&mut world, IRect::new(0, 0, 2, 9), Material::Water);
    for _ in 0..600 {
        world.step();
    }
    let water = cells_of(&world, Material::Water);
    assert_eq!(water.len(), 30);
    assert!(water.iter().all(|&(_, y)| y == 9), "{water:?}");
}

#[test]
fn oil_floats_on_water() {
    let mut world = World::new(10, 12, 16);
    fill(&mut world, IRect::new(0, 8, 9, 11), Material::Oil);
    fill(&mut world, IRect::new(0, 4, 9, 7), Material::Water);
    for _ in 0..600 {
        world.step();
    }
    let oil = cells_of(&world, Material::Oil);
    let water = cells_of(&world, Material::Water);
    assert_eq!((oil.len(), water.len()), (40, 40));
    let deepest_oil = oil.iter().map(|&(_, y)| y).max();
    let highest_water = water.iter().map(|&(_, y)| y).min();
    assert!(deepest_oil < highest_water, "oil {oil:?} water {water:?}");
}

#[test]
fn lava_flows_slower_than_water() {
    let reach = |mat: Material| {
        let mut world = World::new(60, 6, 18);
        fill(&mut world, IRect::new(0, 3, 2, 5), mat);
        for _ in 0..60 {
            world.step();
        }
        let cells = cells_of(&world, mat);
        assert_eq!(cells.len(), 9);
        cells.iter().map(|&(x, _)| x).max().unwrap_or(0)
    };
    let water = reach(Material::Water);
    let lava = reach(Material::Lava);
    assert!(water > lava, "water reached {water}, lava reached {lava}");
}

#[test]
fn liquids_conserve_mass() {
    let mut world = World::new(32, 32, 20);
    for y in 4..28 {
        for x in 2..30 {
            let mat = if (x + y) % 2 == 0 {
                Material::Water
            } else {
                Material::Oil
            };
            world.place(x, y, mat);
        }
    }
    let water = world.count(Material::Water);
    let oil = world.count(Material::Oil);
    for _ in 0..1000 {
        world.step();
    }
    assert_eq!(world.count(Material::Water), water);
    assert_eq!(world.count(Material::Oil), oil);
}

#[test]
fn liquids_flow_to_the_farthest_empty_cell_within_dispersion() {
    for (mat, open_reach) in [(Material::Water, 5), (Material::Oil, 4)] {
        let mut open = World::new(12, 10, 22);
        open.place(0, 9, mat);
        open.step();
        assert_eq!(
            open.material(open_reach, 9),
            mat,
            "{mat:?} on an open floor"
        );
        let mut walled = World::new(12, 10, 22);
        walled.place(0, 9, mat);
        walled.place(3, 9, Material::Rock);
        walled.step();
        assert_eq!(walled.material(2, 9), mat, "{mat:?} before a wall");
    }
}

#[test]
fn lava_stays_awake_while_it_can_move() {
    let mut world = World::new(8, 30, 24);
    world.place(3, 0, Material::Lava);
    for _ in 0..300 {
        world.step();
    }
    let lava = cells_of(&world, Material::Lava);
    assert_eq!(lava.len(), 1);
    assert_eq!(lava[0].1, 29, "{lava:?}");
}

#[test]
fn active_chunks_counts_chunks_woken_during_the_tick() {
    let mut world = World::new(64, 128, 25);
    world.place(10, 62, Material::Sand);
    world.step();
    assert_eq!(world.last_stats().active_chunks, 2);
}

#[test]
fn paint_respects_clip() {
    let mut world = World::new(20, 20, 40);
    let clip = IRect::new(5, 5, 9, 9);
    let changed = world.paint_circle(7, 7, 10, Material::Sand, clip);
    assert_eq!(changed, 25);
    assert_eq!(world.count(Material::Sand), 25);
    assert_eq!(world.material(4, 7), Material::Empty);
    assert_eq!(world.material(5, 5), Material::Sand);
}

#[test]
fn paint_never_overwrites_bedrock_or_body() {
    let mut world = World::new(12, 12, 41);
    world.place(5, 5, Material::Bedrock);
    world.place(6, 5, Material::Body);
    world.paint_circle(5, 5, 3, Material::Sand, world.bounds());
    world.paint_circle(5, 5, 3, Material::Empty, world.bounds());
    assert_eq!(world.material(5, 5), Material::Bedrock);
    assert_eq!(world.material(6, 5), Material::Body);
}

#[test]
fn paint_radius_zero_is_one_cell() {
    let mut world = World::new(12, 12, 42);
    assert_eq!(
        world.paint_circle(5, 5, 0, Material::Sand, world.bounds()),
        1
    );
    assert_eq!(
        world.paint_circle(8, 8, -4, Material::Sand, world.bounds()),
        1
    );
    assert_eq!(world.count(Material::Sand), 2);
}

#[test]
fn paint_huge_radius_is_clipped() {
    let mut world = World::new(30, 20, 43);
    let changed = world.paint_circle(-50, -50, 10_000, Material::Sand, world.bounds());
    assert_eq!(changed, 600);
    assert_eq!(world.count(Material::Sand), 600);
}

#[test]
fn paint_returns_changed_count() {
    let mut world = World::new(30, 30, 44);
    let first = world.paint_circle(15, 15, 5, Material::Water, world.bounds());
    assert!(first > 0);
    assert_eq!(first as usize, world.count(Material::Water));
    assert_eq!(
        world.paint_circle(15, 15, 5, Material::Water, world.bounds()),
        0
    );
    assert_eq!(
        world.paint_circle(15, 15, 5, Material::Empty, world.bounds()),
        first
    );
}

#[test]
fn paint_line_covers_every_step_of_the_line() {
    let mut world = World::new(30, 30, 45);
    let changed = world.paint_line(2, 3, 20, 12, 1, Material::Dirt, world.bounds());
    assert_eq!(changed as usize, world.count(Material::Dirt));
    for (x, y) in [(2, 3), (11, 7), (20, 12)] {
        assert_eq!(world.material(x, y), Material::Dirt);
    }
}

#[test]
fn paint_line_around_leaves_the_kept_material_alone() {
    let mut world = World::new(30, 30, 45);
    let kept = IRect::new(8, 0, 12, 29);
    world.paint_line(10, 0, 10, 29, 2, Material::Wood, kept);
    let wood = world.count(Material::Wood);
    let line = [(2, 6), (20, 6)];
    let mut plain = world.clone();
    let all = plain.paint_line(2, 6, 20, 6, 2, Material::Sand, plain.bounds());
    let changed = world.paint_line_around(line, 2, Material::Sand, world.bounds(), Material::Wood);
    assert_eq!(world.count(Material::Wood), wood);
    assert_eq!(changed as usize, world.count(Material::Sand));
    assert!(changed > 0 && changed < all);
    assert_eq!(
        world.paint_line_around(line, 2, Material::Empty, world.bounds(), Material::Wood),
        changed
    );
    assert_eq!(world.count(Material::Wood), wood);
}

#[test]
fn only_a_moving_liquid_is_not_at_rest() {
    let mut world = World::new(128, 128, 5);
    assert!(world.liquids_at_rest());
    world.place(10, 10, Material::Sand);
    world.place(20, 10, Material::Smoke);
    assert!(world.active_chunks() > 0);
    assert!(world.liquids_at_rest());
    for x in 39..=41 {
        world.place(x, 41, Material::Rock);
    }
    world.place(39, 40, Material::Rock);
    world.place(41, 40, Material::Rock);
    world.place(40, 40, Material::Water);
    assert!(!world.liquids_at_rest());
    for _ in 0..600 {
        world.step();
    }
    assert!(world.is_settled());
    assert!(world.liquids_at_rest());
}
