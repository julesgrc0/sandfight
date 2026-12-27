use crate::mapgen::sea_level;
use crate::tuning::{DROP_MIN_SPACING, UNIT_HEIGHT, UNIT_WIDTH};
use sf_core::{IRect, IVec2, Rng};
use sf_profile::Name;
use sf_sim::{Material, MaterialKind, World};

const CANDIDATES_PER_UNIT: u32 = 64;
const FALLBACK_X: i32 = 2;
const MARGIN: i32 = 2;

pub fn land_span(world: &World) -> (i32, i32) {
    let last_column = world.width() - 1;
    let first = (0..=last_column).find(|&x| is_land_column(world, x));
    let last = (0..=last_column).rev().find(|&x| is_land_column(world, x));
    if sf_profile::ENABLED {
        let from_left = first.map_or(world.width(), |x| x + 1);
        let from_right = last.map_or(world.width(), |x| last_column - x + 1);
        sf_profile::counter(Name::ReliefColumns, (from_left + from_right) as u32);
    }
    first.zip(last).unwrap_or((0, last_column))
}

fn is_land_column(world: &World, x: i32) -> bool {
    let level = sea_level(world.height());
    let slab = |material: Material| matches!(material, Material::Ice | Material::Snow);
    (0..level)
        .map(|y| world.material(x, y))
        .find(|&material| {
            !slab(material)
                && !matches!(
                    material.kind(),
                    MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
                )
        })
        .is_some_and(|material| !matches!(material, Material::Water | Material::Lava))
}

pub fn is_sea_column(world: &World, x: i32) -> bool {
    (0..sea_level(world.height())).all(|y| {
        matches!(
            world.material(x, y).kind(),
            MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
        )
    })
}

fn is_dry(world: &World, x: i32, width: i32) -> bool {
    (x..x + width).all(|column| !is_sea_column(world, column))
}

fn is_over_water(world: &World, x: i32) -> bool {
    let below = sea_level(world.height()) + 1;
    (x..x + UNIT_WIDTH).any(|column| {
        matches!(
            world.material(column, below),
            Material::Water | Material::Ice
        )
    })
}

fn nearest_dry_column(
    (lowest, highest): (i32, i32),
    from: i32,
    accepts: impl Fn(i32) -> bool,
) -> Option<i32> {
    (lowest..=highest)
        .filter(|&x| accepts(x))
        .min_by_key(|&x| (x - from).abs())
}

pub(crate) fn dry_column(
    world: &World,
    (lowest, highest): (i32, i32),
    width: i32,
    rng: &mut Rng,
) -> i32 {
    let mut x = lowest;
    for _ in 0..CANDIDATES_PER_UNIT {
        x = rng.range_i32(lowest, highest);
        if is_dry(world, x, width) {
            return x;
        }
    }
    nearest_dry_column((lowest, highest), x, |column| is_dry(world, column, width)).unwrap_or(x)
}

pub(crate) fn land_bounds(world: &World, lowest: i32, highest: i32) -> (i32, i32) {
    let (first, last) = land_span(world);
    let from = if first <= lowest {
        lowest
    } else {
        (first + DROP_MIN_SPACING).max(lowest)
    };
    let to = if last >= highest {
        highest
    } else {
        (last - DROP_MIN_SPACING).min(highest)
    };
    if from <= to {
        (from, to)
    } else {
        (lowest, highest)
    }
}

pub fn drop_positions(world: &World, count: usize, rng: &mut Rng) -> Vec<IVec2> {
    drop_positions_where(world, count, rng, |x| is_dry(world, x, UNIT_WIDTH))
}

pub(crate) fn drop_positions_on_drawn(world: &World, count: usize, rng: &mut Rng) -> Vec<IVec2> {
    drop_positions_where(world, count, rng, |_| true)
}

fn drop_positions_where(
    world: &World,
    count: usize,
    rng: &mut Rng,
    accepts: impl Fn(i32) -> bool,
) -> Vec<IVec2> {
    let _placement = sf_profile::span(Name::Placement);
    let mut chosen: Vec<i32> = Vec::with_capacity(count);
    let span = land_bounds(world, MARGIN, world.width() - UNIT_WIDTH - MARGIN);
    for _ in 0..count {
        chosen.push(pick_column(world, span, &chosen, rng, &accepts));
    }
    chosen.into_iter().map(|x| IVec2 { x, y: 0 }).collect()
}

pub(crate) fn drop_positions_by_island(
    world: &World,
    left_sides: impl IntoIterator<Item = bool>,
    rng: &mut Rng,
) -> Vec<IVec2> {
    let _placement = sf_profile::span(Name::Placement);
    let (lowest, highest) = land_bounds(world, MARGIN, world.width() - UNIT_WIDTH - MARGIN);
    let middle = world.width() / 2;
    let accepts = |x: i32| is_dry(world, x, UNIT_WIDTH) && !is_over_water(world, x);
    let mut chosen: Vec<i32> = Vec::new();
    for left in left_sides {
        let span = if left {
            (lowest, highest.min(middle - UNIT_WIDTH))
        } else {
            (lowest.max(middle), highest)
        };
        chosen.push(pick_column(world, span, &chosen, rng, accepts));
    }
    chosen.into_iter().map(|x| IVec2 { x, y: 0 }).collect()
}

fn pick_column(
    world: &World,
    (lowest, highest): (i32, i32),
    chosen: &[i32],
    rng: &mut Rng,
    accepts: impl Fn(i32) -> bool,
) -> i32 {
    let mut best: Option<(i32, i32)> = None;
    for _ in 0..CANDIDATES_PER_UNIT {
        let x = rng.range_i32(lowest, highest);
        if world.rect_blocked(IRect::from_pos_size(x, 0, UNIT_WIDTH, UNIT_HEIGHT)) || !accepts(x) {
            continue;
        }
        let spacing = chosen
            .iter()
            .map(|&other| (other - x).abs())
            .min()
            .unwrap_or(i32::MAX);
        if spacing >= DROP_MIN_SPACING {
            return x;
        }
        if best.is_none_or(|(_, best_spacing)| spacing > best_spacing) {
            best = Some((x, spacing));
        }
    }
    best.map(|(x, _)| x)
        .or_else(|| nearest_dry_column((lowest, highest), (lowest + highest) / 2, accepts))
        .unwrap_or(FALLBACK_X)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 300;
    const HEIGHT: i32 = 100;

    fn island_world(first: i32, last: i32) -> World {
        let mut world = World::new(WIDTH, HEIGHT, 1);
        for x in 0..WIDTH {
            if (first..=last).contains(&x) {
                world.place(x, 60, Material::Rock);
            } else {
                world.place(x, 85, Material::Water);
            }
        }
        world
    }

    #[test]
    fn land_span_skips_the_sea() {
        let world = island_world(100, 199);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_span_ignores_ice_and_lava() {
        let mut world = island_world(100, 199);
        world.place(100, 60, Material::Ice);
        world.place(199, 60, Material::Lava);
        assert_eq!(land_span(&world), (101, 198));
    }

    #[test]
    fn steam_and_fire_over_the_sea_are_not_land() {
        let mut world = island_world(100, 199);
        world.place(20, 40, Material::Steam);
        world.place(40, 40, Material::Smoke);
        world.place(260, 40, Material::Fire);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_under_smoke_stays_land() {
        let mut world = island_world(100, 199);
        world.place(100, 30, Material::Smoke);
        world.place(100, 31, Material::Steam);
        world.place(199, 30, Material::Fire);
        assert_eq!(land_span(&world), (100, 199));
    }

    #[test]
    fn land_span_covers_everything_without_land() {
        let world = World::new(WIDTH, HEIGHT, 1);
        assert_eq!(land_span(&world), (0, WIDTH - 1));
    }

    #[test]
    fn drops_stay_inside_the_reduced_span() {
        let world = island_world(100, 199);
        let mut rng = Rng::new(3);
        for position in drop_positions(&world, 32, &mut rng) {
            assert!(position.x >= 100 + DROP_MIN_SPACING);
            assert!(position.x <= 199 - DROP_MIN_SPACING);
        }
    }

    #[test]
    fn drop_columns_stay_the_same_for_a_fixed_seed() {
        let world = island_world(40, 259);
        let columns = |seed: u64| -> Vec<i32> {
            drop_positions(&world, 8, &mut Rng::new(seed))
                .iter()
                .map(|position| position.x)
                .collect()
        };
        assert_eq!(columns(1), [205, 139, 118, 63, 165, 93, 236, 181]);
        assert_eq!(columns(2), [158, 223, 200, 243, 74, 135, 182, 113]);
    }
}
