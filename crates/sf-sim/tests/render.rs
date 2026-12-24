use sf_core::IRect;
use sf_sim::{Cell, Material, World, cell_rgba};

fn covered(rects: &[IRect], x: i32, y: i32) -> bool {
    rects.iter().any(|rect| rect.contains(x, y))
}

#[test]
fn first_take_is_full_world() {
    let mut world = World::new(100, 70, 70);
    assert_eq!(world.take_render_dirty(), vec![world.bounds()]);
    assert!(world.take_render_dirty().is_empty());
    let mut restored = World::from_snapshot(&world.snapshot()).unwrap();
    assert_eq!(restored.take_render_dirty(), vec![restored.bounds()]);
}

#[test]
fn render_dirty_tracks_falling_sand() {
    let mut world = World::new(130, 70, 71);
    world.take_render_dirty();
    world.place(70, 5, Material::Sand);
    let mut visited = vec![(70, 5)];
    for _ in 0..3 {
        world.step();
        for y in 0..70 {
            for x in 0..130 {
                if world.material(x, y) == Material::Sand {
                    visited.push((x, y));
                }
            }
        }
    }
    let dirty = world.take_render_dirty();
    assert!(dirty.len() <= 6);
    for (x, y) in visited {
        assert!(covered(&dirty, x, y), "({x}, {y})");
    }
    assert!(world.take_render_dirty().is_empty());
}

#[test]
fn render_dirty_reports_at_most_one_rect_per_chunk() {
    let mut world = World::new(130, 130, 72);
    world.take_render_dirty();
    world.place(1, 1, Material::Rock);
    world.place(60, 60, Material::Rock);
    world.place(100, 5, Material::Rock);
    let dirty = world.take_render_dirty();
    assert_eq!(dirty.len(), 2);
    assert!(dirty.contains(&IRect::new(1, 1, 60, 60)));
    assert!(dirty.contains(&IRect::new(100, 5, 100, 5)));
}

#[test]
fn write_rgba_layout() {
    let mut world = World::new(4, 4, 73);
    world.place(1, 1, Material::Rock);
    let mut out = vec![9; 3];
    world.write_rgba(IRect::new(1, 1, 2, 1), &mut out);
    assert_eq!(out.len(), 8);
    assert_eq!(out[7], 0);
    assert_eq!(out[3], 255);
    world.write_rgba(IRect::new(-5, -5, 100, 100), &mut out);
    assert_eq!(out.len(), 64);
}

#[test]
fn fire_dims_with_life() {
    let bright = cell_rgba(Cell {
        mat: Material::Fire,
        shade: 0,
        life: 40,
        flags: 0,
    });
    let dim = cell_rgba(Cell {
        mat: Material::Fire,
        shade: 0,
        life: 4,
        flags: 0,
    });
    let sum = |color: [u8; 4]| color[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
    assert!(sum(dim) < sum(bright));
    assert_eq!(bright[3], dim[3]);
    let rock = Cell::spawn(Material::Rock, 0, 0, 1);
    assert_eq!(
        cell_rgba(rock),
        Material::Rock.props().colors[usize::from(rock.shade)]
    );
}

#[test]
fn a_body_in_the_open_leaves_nothing_to_repaint() {
    let mut world = World::new(64, 64, 1);
    world.take_render_dirty();
    assert_eq!(world.stamp_body(IRect::from_pos_size(10, 10, 6, 12)), 72);
    world.clear_bodies();
    assert!(world.take_render_dirty().is_empty());
}

#[test]
fn a_body_that_hides_smoke_is_repainted() {
    let mut world = World::new(64, 64, 1);
    world.place(12, 14, Material::Smoke);
    world.take_render_dirty();
    world.stamp_body(IRect::from_pos_size(10, 10, 6, 12));
    assert_eq!(world.take_render_dirty(), vec![IRect::new(12, 14, 12, 14)]);
}
