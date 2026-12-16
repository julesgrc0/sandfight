use sf_sim::{Material, MaterialKind, World};

pub const BODY_ROWS: i32 = 6;
pub const MAX_CLIMB: i32 = 3;
pub const MAX_STEP_DOWN: i32 = 1;
pub const JUMP_REACH: i32 = 8;

pub fn cell(world: &World, x: i32, y: i32) -> Material {
    if x < 0 || x >= world.width() || y >= world.height() {
        Material::Rock
    } else if y < 0 {
        Material::Empty
    } else {
        world.material(x, y)
    }
}

pub fn supports(material: Material) -> bool {
    matches!(material.kind(), MaterialKind::Static | MaterialKind::Powder)
        && material != Material::Leaves
}

pub fn is_liquid(material: Material) -> bool {
    material.kind() == MaterialKind::Liquid
}

pub fn clear_body(world: &World, x: i32, row: i32) -> bool {
    (row - BODY_ROWS + 1..=row).all(|y| !supports(cell(world, x, y)))
}

pub fn standing_row(world: &World, x: i32, from: i32) -> Option<i32> {
    (from - MAX_CLIMB..=from + MAX_STEP_DOWN)
        .find(|&y| supports(cell(world, x, y + 1)) && clear_body(world, x, y))
}

pub fn jump_row(world: &World, x: i32, from: i32) -> Option<i32> {
    (from - JUMP_REACH..from - MAX_CLIMB)
        .find(|&y| supports(cell(world, x, y + 1)) && clear_body(world, x, y))
}

pub fn dry_surface(world: &World, x: i32) -> Option<i32> {
    for y in 0..world.height() {
        let material = cell(world, x, y);
        if is_liquid(material) {
            return None;
        }
        if supports(material) {
            return (material != Material::Wood && y > 0).then_some(y - 1);
        }
    }
    None
}

pub fn water_row(world: &World, x: i32, from: i32) -> Option<i32> {
    let bottom = world.height() - 1;
    let mut row = from.clamp(0, bottom);
    while row > 0 && is_liquid(cell(world, x, row)) {
        row -= 1;
    }
    while row < bottom && !is_liquid(cell(world, x, row + 1)) && !supports(cell(world, x, row + 1))
    {
        row += 1;
    }
    (row < bottom && is_liquid(cell(world, x, row + 1))).then_some(row)
}

pub fn shore_side(world: &World, x: i32, row: i32, reach: i32) -> Option<f32> {
    (1..=reach).find_map(|distance| {
        [1, -1].into_iter().find_map(|side| {
            let column = x + side * distance;
            let inside = (0..world.width()).contains(&column);
            (inside && standing_row(world, column, row).is_some()).then_some(side as f32)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_world() -> World {
        let mut world = World::new(64, 64, 1);
        for y in 40..64 {
            for x in 0..64 {
                world.place(x, y, Material::Dirt);
            }
        }
        world
    }

    #[test]
    fn standing_row_sits_on_the_ground() {
        let world = flat_world();
        assert_eq!(standing_row(&world, 10, 39), Some(39));
        assert_eq!(standing_row(&world, 10, 38), Some(39));
        assert_eq!(standing_row(&world, 10, 20), None);
    }

    #[test]
    fn steps_above_the_climb_limit_block() {
        let mut world = flat_world();
        for y in 36..40 {
            world.place(20, y, Material::Dirt);
        }
        assert_eq!(standing_row(&world, 20, 39), None);
        assert!(jump_row(&world, 20, 39).is_some());
        world.place(21, 39, Material::Dirt);
        world.place(21, 38, Material::Dirt);
        world.place(21, 37, Material::Dirt);
        assert_eq!(standing_row(&world, 21, 39), Some(36));
    }

    #[test]
    fn leaves_do_not_support() {
        let mut world = flat_world();
        world.place(5, 30, Material::Leaves);
        assert!(!supports(Material::Leaves));
        assert!(clear_body(&world, 5, 33));
        assert_eq!(dry_surface(&world, 5), Some(39));
    }

    #[test]
    fn water_is_not_a_dry_surface() {
        let mut world = flat_world();
        for y in 40..50 {
            world.place(30, y, Material::Water);
        }
        assert_eq!(dry_surface(&world, 30), None);
        assert_eq!(water_row(&world, 30, 38), Some(39));
        assert_eq!(water_row(&world, 30, 45), Some(39));
    }

    #[test]
    fn shore_points_to_the_nearest_land() {
        let mut world = flat_world();
        for x in 20..40 {
            for y in 40..50 {
                world.place(x, y, Material::Water);
            }
        }
        assert_eq!(shore_side(&world, 24, 39, 60), Some(-1.0));
        assert_eq!(shore_side(&world, 36, 39, 60), Some(1.0));
    }
}
