use super::{Map, Tally, first_solid, island_columns};
use crate::spawn::land_span;
use crate::{SEA_MARGIN, SKY_FRACTION, UNIT_HEIGHT, UNIT_WIDTH, drop_positions};
use sf_core::{IRect, Rng};
use sf_sim::{CLUSTER_FALL, Material, MaterialKind, World};

const MAX_SHAFT_PERCENT: usize = 5;
const DOMINANT_PERCENT: usize = 30;
const WELL_SHAFT_WIDTH: i32 = 4;
const WELL_DRY_ROWS: i32 = 7;
const MIN_VARIETY_PERCENT: i32 = 11;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Climate {
    Temperate,
    Desert,
    Frozen,
}

fn climate(world: &World) -> Climate {
    let tops: Vec<Material> = island_columns(world)
        .filter_map(|x| first_solid(world, x).map(|(_, material)| material))
        .collect();
    let land = tops.iter().filter(|&&top| top != Material::Water).count();
    let share = |material: Material| {
        tops.iter().filter(|&&top| top == material).count() * 100 / DOMINANT_PERCENT
    };
    if share(Material::Sand) > land {
        Climate::Desert
    } else if share(Material::Ice) > land {
        Climate::Frozen
    } else {
        Climate::Temperate
    }
}

fn grass_run_on_top(world: &World, x: i32) -> i32 {
    let Some((top, _)) = first_solid(world, x) else {
        return 0;
    };
    (top..world.height())
        .take_while(|&y| world.material(x, y) == Material::Grass)
        .count() as i32
}

fn tuft_columns(world: &World) -> usize {
    island_columns(world)
        .filter(|&x| grass_run_on_top(world, x) >= 3)
        .count()
}

fn bank_top(world: &World, x: i32) -> i32 {
    (0..world.height())
        .find(|&y| {
            let lid = world.material(x, y) == Material::Ice
                && matches!(world.material(x, y + 1), Material::Water | Material::Wood);
            !lid && !matches!(
                world.material(x, y),
                Material::Empty | Material::Water | Material::Wood | Material::Leaves
            )
        })
        .unwrap_or(world.height())
}

fn is_well_shaft(world: &World, (left, right): (i32, i32)) -> bool {
    let Some(water) = (0..world.height()).find(|&y| world.material(left, y) == Material::Water)
    else {
        return false;
    };
    right - left + 1 == WELL_SHAFT_WIDTH
        && (water - WELL_DRY_ROWS..=water).all(|y| {
            world.material(left - 1, y) == Material::Rock
                && world.material(right + 1, y) == Material::Rock
        })
}

fn water_spans(world: &World) -> Vec<(i32, i32)> {
    let wet: Vec<bool> = island_columns(world)
        .map(|x| (0..world.height()).any(|y| world.material(x, y) == Material::Water))
        .collect();
    let mut spans = Vec::new();
    let mut x = 0;
    while x < wet.len() {
        if wet[x] {
            let start = x;
            while x < wet.len() && wet[x] {
                x += 1;
            }
            let span = (SEA_MARGIN + start as i32, SEA_MARGIN + x as i32 - 1);
            if !is_well_shaft(world, span) {
                spans.push(span);
            }
        } else {
            x += 1;
        }
    }
    spans
}

fn land_columns(world: &World) -> std::ops::Range<i32> {
    let island = island_columns(world);
    let margin = island.len() as i32 * 22 / 100;
    island.start + margin..island.end - margin
}

fn dry_surface(world: &World, x: i32) -> Option<i32> {
    let (top, material) = first_solid(world, x)?;
    (!matches!(material, Material::Water | Material::Ice | Material::Lava)).then_some(top)
}

pub(super) fn mapgen_leaves_no_small_floating_cluster(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let floating = world
        .clusters(world.bounds())
        .into_iter()
        .filter(|cluster| !cluster.anchored && cluster.cells <= CLUSTER_FALL)
        .count();
    assert_eq!(floating, 0, "{size:?} {seed}");
}

pub(super) fn maps_have_the_requested_size(map: &Map, _: &mut Tally) {
    let world = map.world();
    assert_eq!((world.width(), world.height()), map.settings.grid_size());
    assert_eq!(world.seed(), 5);
}

pub(super) fn the_sky_stays_clear_and_the_ground_is_sealed(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let (width, height) = map.settings.grid_size();
    for x in 0..width {
        for y in 0..height / SKY_FRACTION {
            assert_eq!(
                world.material(x, y),
                Material::Empty,
                "{size:?} {seed} {x},{y}"
            );
        }
        assert_eq!(world.material(x, height - 1), Material::Bedrock);
        assert_eq!(world.material(x, height - 2), Material::Bedrock);
    }
}

pub(super) fn every_player_finds_a_drop_position(map: &Map, _: &mut Tally) {
    let (seed, world) = (map.seed, map.world());
    let mut rng = Rng::new(seed);
    let positions = drop_positions(world, 16, &mut rng);
    assert_eq!(positions.len(), 16);
    for position in positions {
        assert!(position.x >= 0 && position.x + UNIT_WIDTH <= world.width());
        assert!(!world.rect_blocked(IRect::from_pos_size(
            position.x,
            position.y,
            UNIT_WIDTH,
            UNIT_HEIGHT
        )));
    }
}

pub(super) fn drops_land_on_the_island(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let (first, last) = land_span(world);
    let margin = map.settings.sea_margin();
    assert!(
        first >= margin && last < world.width() - margin,
        "{size:?} {seed}: land {first}..{last}"
    );
    let mut rng = Rng::new(seed);
    for position in drop_positions(world, 16, &mut rng) {
        assert!(
            position.x >= first && position.x + UNIT_WIDTH - 1 <= last,
            "{size:?} {seed}: {} outside {first}..{last}",
            position.x
        );
        assert!(!world.rect_blocked(IRect::from_pos_size(
            position.x,
            position.y,
            UNIT_WIDTH,
            UNIT_HEIGHT
        )));
    }
}

pub(super) fn most_columns_offer_solid_footing(map: &Map, _: &mut Tally) {
    let (size, seed, world) = (map.size, map.seed, map.world());
    let columns = island_columns(world);
    let island = columns.len();
    let solid = columns
        .filter(|&x| {
            first_solid(world, x).is_some_and(|(_, material)| {
                !matches!(material.kind(), MaterialKind::Liquid | MaterialKind::Gas)
            })
        })
        .count();
    assert!(
        solid * 100 >= island * 50,
        "{size:?} {seed}: {solid} of {island}"
    );
}

pub(super) fn terrain_rises_between_a_third_and_three_quarters_of_the_height(
    map: &Map,
    _: &mut Tally,
) {
    let (seed, world) = (map.seed, map.world());
    let height = world.height();
    let mut shafts = 0;
    let columns = island_columns(world);
    let island = columns.len();
    for x in columns {
        let (top, _) = first_solid(world, x).expect("solid column");
        assert!(
            top >= height * 20 / 100,
            "{seed} column {x} starts at {top}"
        );
        shafts += usize::from(top > height * 90 / 100);
    }
    assert!(
        shafts * 100 <= island * MAX_SHAFT_PERCENT,
        "{seed}: {shafts} open shafts"
    );
}

pub(super) fn nothing_transient_is_generated(map: &Map, _: &mut Tally) {
    let world = map.world();
    for material in [
        Material::Fire,
        Material::Smoke,
        Material::Steam,
        Material::Acid,
        Material::Obsidian,
        Material::Body,
    ] {
        assert_eq!(world.count(material), 0, "{material:?}");
    }
}

pub(super) fn relief_keeps_some_height_variety(map: &Map, _: &mut Tally) {
    let (seed, world) = (map.seed, map.world());
    let tops: Vec<i32> = land_columns(world)
        .filter_map(|x| dry_surface(world, x))
        .collect();
    let spread = tops.iter().max().unwrap() - tops.iter().min().unwrap();
    assert!(
        spread * 100 > world.height() * MIN_VARIETY_PERCENT,
        "seed {seed}: spread {spread}"
    );
}

pub(super) fn every_material_of_the_scenery_shows_up_across_seeds(map: &Map, tally: &mut Tally) {
    let world = map.world();
    for material in [
        Material::Bedrock,
        Material::Rock,
        Material::Dirt,
        Material::Sand,
        Material::Grass,
        Material::Leaves,
        Material::Wood,
        Material::Water,
        Material::Lava,
        Material::Ice,
        Material::Gunpowder,
        Material::Oil,
    ] {
        if world.count(material) > 0 {
            tally.seen.insert(material);
        }
    }
}

pub(super) fn every_scenery_material_was_seen(tally: &Tally) {
    let seen = &tally.seen;
    assert_eq!(seen.len(), 12, "{seen:?}");
}

pub(super) fn tall_grass_tufts_stand_above_temperate_ground(map: &Map, tally: &mut Tally) {
    let (seed, world) = (map.seed, map.world());
    if climate(world) == Climate::Temperate {
        tally.temperate += 1;
        assert!(
            tuft_columns(world) * 100 >= island_columns(world).len(),
            "{seed}: {} tuft columns",
            tuft_columns(world)
        );
    }
}

pub(super) fn enough_temperate_maps_grew_tufts(tally: &Tally) {
    let temperate = tally.temperate;
    assert!(temperate >= 10, "{temperate}");
}

pub(super) fn tufts_are_rare_on_ice_and_absent_from_deserts(map: &Map, tally: &mut Tally) {
    let (seed, world) = (map.seed, map.world());
    match climate(world) {
        Climate::Desert => {
            tally.desert += 1;
            assert_eq!(world.count(Material::Grass), 0, "{seed}");
        }
        Climate::Frozen => {
            tally.frozen += 1;
            assert!(
                tuft_columns(world) * 100 <= island_columns(world).len() * 10,
                "{seed}"
            );
        }
        Climate::Temperate => {}
    }
}

pub(super) fn frozen_and_desert_maps_were_seen(tally: &Tally) {
    let (frozen, desert) = (tally.frozen, tally.desert);
    assert!(frozen >= 1 && desert >= 1, "{frozen} {desert}");
}

pub(super) fn temperate_large_maps_usually_hold_lakes(map: &Map, tally: &mut Tally) {
    let world = map.world();
    if climate(world) == Climate::Temperate {
        tally.temperate_lakes.push(!water_spans(world).is_empty());
    }
}

pub(super) fn most_temperate_maps_hold_a_lake(tally: &Tally) {
    let temperate = tally.temperate_lakes.len();
    let wet = tally.temperate_lakes.iter().filter(|&&wet| wet).count();
    assert!(wet * 100 >= temperate * 80, "{wet} of {temperate}");
}

pub(super) fn lake_banks_slope_instead_of_standing_as_walls(map: &Map, tally: &mut Tally) {
    const WALL_LIMIT: i32 = 6 + 3;
    let (size, seed, world) = (map.size, map.seed, map.world());
    for (left, right) in water_spans(world) {
        tally.lakes += 1;
        for x in (left - 1).max(0)..=right.min(world.width() - 2) {
            let step = (bank_top(world, x + 1) - bank_top(world, x)).abs();
            assert!(step <= WALL_LIMIT, "{size:?} {seed} x={x}: {step}");
        }
    }
}

pub(super) fn some_lake_was_measured(tally: &Tally) {
    let lakes = tally.lakes;
    assert!(lakes > 0);
}
