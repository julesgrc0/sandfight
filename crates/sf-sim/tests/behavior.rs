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
