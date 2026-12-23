use super::{Map, Tally, island_columns};
use crate::mapgen::sea_level;
use crate::{MapScene, SEA_MARGIN};
use sf_sim::{Material, World};

const MIN_DRY_PERCENT: usize = 95;
const OPEN_SEA_PERCENT: i32 = 6;
const COAST_END_PERCENT: i32 = 13;

fn sea_bed(world: &World, x: i32) -> i32 {
    (sea_level(world.height())..world.height())
        .find(|&y| !matches!(world.material(x, y), Material::Water | Material::Ice))
        .unwrap_or(world.height())
}

fn first_filled(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| world.material(x, y) != Material::Empty)
        .unwrap_or(world.height())
}

pub(super) fn the_sea_reaches_both_edges(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    assert_eq!(world.width(), size.dimensions().0 + 2 * SEA_MARGIN);
    let level = sea_level(world.height());
    for x in [0, world.width() - 1] {
        let bed = sea_bed(world, x);
        assert!(bed > level, "{size:?} {seed} column {x}");
        assert!(bed <= world.height() - 2, "{size:?} {seed} column {x}");
        for y in 0..level {
            assert_eq!(world.material(x, y), Material::Empty, "{size:?} {seed}");
        }
        let lid = (level..bed)
            .take_while(|&y| world.material(x, y) == Material::Ice)
            .count() as i32;
        assert!(lid == 0 || lid == 2, "{size:?} {seed} column {x}: {lid}");
        for y in level + lid..bed {
            assert_eq!(
                world.material(x, y),
                Material::Water,
                "{size:?} {seed} {x},{y}"
            );
        }
    }
}

pub(super) fn the_seabed_has_no_step_at_the_seam(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let width = world.width();
    let left = 0..SEA_MARGIN;
    let right = width - SEA_MARGIN - 1..width - 1;
    for x in left.chain(right) {
        let step = (sea_bed(world, x + 1) - sea_bed(world, x)).abs();
        assert!(step <= 1, "{size:?} {seed} column {x}: {step}");
    }
    for x in 0..width {
        for y in world.height() - 2..world.height() {
            assert_eq!(world.material(x, y), Material::Bedrock);
        }
    }
}

pub(super) fn only_the_bottom_rows_of_the_margin_are_bedrock(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let width = world.width();
    for x in (0..SEA_MARGIN).chain(width - SEA_MARGIN..width) {
        for y in 0..world.height() - 2 {
            assert_ne!(
                world.material(x, y),
                Material::Bedrock,
                "{size:?} {seed} {x},{y}"
            );
        }
    }
}

pub(super) fn no_decor_stands_in_the_sea_or_on_its_bed(map: &Map, tally: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let inland = island_columns(world);
    for sprite in MapScene::scan(world, seed).decor() {
        let at = format!("{size:?} {seed} {sprite:?}");
        assert!(inland.contains(&sprite.x), "{at}");
        assert_ne!(
            world.material(sprite.x, sprite.y - 1),
            Material::Water,
            "{at}"
        );
        let cover = (0..sprite.y)
            .rev()
            .map(|y| world.material(sprite.x, y))
            .find(|&material| material != Material::Empty);
        assert_ne!(cover, Some(Material::Water), "{at}");
        if cover.is_some() {
            tally.underground += 1;
        } else {
            tally.surface += 1;
        }
    }
}

pub(super) fn decor_is_seen_above_and_below_ground(tally: &Tally) {
    let (surface, underground) = (tally.surface, tally.underground);
    assert!(surface > 0 && underground > 0, "{surface} {underground}");
}

pub(super) fn island_is_surrounded_by_sea(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let (width, height) = map.settings.grid_size();
    let level = sea_level(height);
    for x in [0, width - 1] {
        assert!(
            matches!(world.material(x, level), Material::Water | Material::Ice),
            "{size:?} {seed} column {x}"
        );
    }
    let margin = map.settings.sea_margin();
    let island = size.dimensions().0;
    let middle = margin + island / 4..margin + island * 3 / 4;
    let dry = middle
        .clone()
        .filter(|&x| first_filled(world, x) < level)
        .count();
    assert!(
        dry * 100 >= middle.len() * MIN_DRY_PERCENT,
        "{size:?} {seed}: {dry} of {}",
        middle.len()
    );
}

pub(super) fn sea_water_never_rises_above_sea_level(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let (width, height) = map.settings.grid_size();
    let margin = map.settings.sea_margin();
    let island = size.dimensions().0;
    let level = sea_level(height);
    let edge = margin + island * COAST_END_PERCENT / 100;
    for x in (0..edge).chain(width - edge..width) {
        for y in 0..level {
            assert_ne!(
                world.material(x, y),
                Material::Water,
                "{size:?} {seed} {x},{y}"
            );
        }
    }
    let open = island * OPEN_SEA_PERCENT / 100;
    assert!(world.material(margin + open / 2, level + 1) != Material::Empty);
}
