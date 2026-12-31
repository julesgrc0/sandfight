mod sea;
mod shaped;
mod surface;
mod underground;

use super::caves::tests as caves;
use super::chambers::tests as chambers;
use super::crates::tests as crates;
use super::decor::tests as decor;
use super::mines::tests as mines;
use super::{Canvas, Terrain, Widened, draft, generate, widen};
use crate::SEA_MARGIN;
use crate::settings::{GameSettings, MapSize, TerrainMode};
use sf_sim::{Material, World};
use std::cell::OnceCell;
use std::collections::HashSet;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(super) const PLAYERS: usize = 4;
const LAST_SEED: u64 = 100;

pub(super) struct Map {
    pub size: MapSize,
    pub seed: u64,
    pub settings: GameSettings,
    pub island: Canvas,
    pub terrain: Terrain,
    widened: OnceCell<Widened>,
}

impl Map {
    fn new(size: MapSize, seed: u64) -> Map {
        let settings = GameSettings {
            map_size: size,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let (island, terrain) = draft(&settings, PLAYERS, seed);
        Map {
            size,
            seed,
            settings,
            island,
            terrain,
            widened: OnceCell::new(),
        }
    }

    fn widened(&self) -> &Widened {
        self.widened
            .get_or_init(|| widen(&self.settings, &self.island, &self.terrain, self.seed))
    }

    pub(super) fn world(&self) -> &World {
        &self.widened().world
    }

    pub(super) fn buried_crates(&self) -> &[(i32, i32)] {
        &self.widened().buried_crates
    }
}

#[derive(Default)]
pub(super) struct Tally {
    pub size: Option<MapSize>,
    pub surface: i32,
    pub underground: i32,
    pub seen: HashSet<Material>,
    pub temperate: i32,
    pub frozen: i32,
    pub desert: i32,
    pub temperate_lakes: Vec<bool>,
    pub lakes: i32,
    pub with_lava: usize,
    pub healthy: usize,
    pub mined: u64,
    pub inhabited: u64,
    pub maps: u64,
    pub rooms: usize,
    pub hanging: usize,
    pub standing: usize,
    pub decorated: u64,
    pub stocked: u64,
}

struct Property {
    name: &'static str,
    sizes: &'static [MapSize],
    seeds: Range<u64>,
    check: fn(&Map, &mut Tally),
}

struct Conclusion {
    name: &'static str,
    sizes: &'static [MapSize],
    check: fn(&Tally),
}

macro_rules! property {
    ($check:path, $sizes:expr, $seeds:expr) => {
        Property {
            name: stringify!($check),
            sizes: $sizes,
            seeds: $seeds,
            check: $check,
        }
    };
}

macro_rules! conclusion {
    ($check:path, $sizes:expr) => {
        Conclusion {
            name: stringify!($check),
            sizes: $sizes,
            check: $check,
        }
    };
}

const ALL: &[MapSize] = &MapSize::ALL;
const MEDIUM: &[MapSize] = &[MapSize::Medium];
const LARGE: &[MapSize] = &[MapSize::Large];
const ROOMY: &[MapSize] = &[MapSize::Small, MapSize::Medium, MapSize::Huge];
const LAKELAND: &[MapSize] = &[MapSize::Medium, MapSize::Large, MapSize::Huge];

const PROPERTIES: [Property; 30] = [
    property!(sea::the_sea_reaches_both_edges, ALL, 0..5),
    property!(sea::the_seabed_has_no_step_at_the_seam, ALL, 0..5),
    property!(
        sea::only_the_bottom_rows_of_the_margin_are_bedrock,
        ALL,
        0..5
    ),
    property!(sea::no_decor_stands_in_the_sea_or_on_its_bed, ALL, 0..5),
    property!(sea::island_is_surrounded_by_sea, ALL, 0..20),
    property!(sea::sea_water_never_rises_above_sea_level, ALL, 0..20),
    property!(surface::mapgen_leaves_no_small_floating_cluster, ALL, 0..5),
    property!(surface::maps_have_the_requested_size, ALL, 5..6),
    property!(
        surface::the_sky_stays_clear_and_the_ground_is_sealed,
        ALL,
        0..10
    ),
    property!(surface::every_player_finds_a_drop_position, ALL, 0..10),
    property!(surface::drops_land_on_the_island, ALL, 0..20),
    property!(surface::most_columns_offer_solid_footing, ROOMY, 0..20),
    property!(
        surface::terrain_rises_between_a_third_and_three_quarters_of_the_height,
        MEDIUM,
        0..40
    ),
    property!(surface::nothing_transient_is_generated, MEDIUM, 0..20),
    property!(surface::relief_keeps_some_height_variety, MEDIUM, 0..16),
    property!(
        surface::every_material_of_the_scenery_shows_up_across_seeds,
        LARGE,
        0..40
    ),
    property!(
        surface::tall_grass_tufts_stand_above_temperate_ground,
        LARGE,
        0..40
    ),
    property!(
        surface::tufts_are_rare_on_ice_and_absent_from_deserts,
        LARGE,
        0..40
    ),
    property!(
        surface::temperate_large_maps_usually_hold_lakes,
        LARGE,
        0..40
    ),
    property!(
        surface::lake_banks_slope_instead_of_standing_as_walls,
        LAKELAND,
        0..40
    ),
    property!(
        underground::caves_fill_every_depth_without_swallowing_the_ground,
        ALL,
        0..20
    ),
    property!(underground::lava_only_fills_local_basins, ALL, 0..40),
    property!(
        underground::no_usable_cave_is_sealed_off,
        MEDIUM,
        0..underground::CAVE_SEEDS
    ),
    property!(
        underground::the_cave_network_opens_to_the_surface,
        MEDIUM,
        0..20
    ),
    property!(
        mines::mines_and_dwellings_are_common_dry_and_open_from_their_mouth,
        ALL,
        1..mines::SEEDS + 1
    ),
    property!(
        chambers::nearly_every_map_holds_a_wide_reachable_chamber,
        ALL,
        1..chambers::SEEDS + 1
    ),
    property!(
        caves::most_maps_of_every_size_hold_stalactites,
        ALL,
        1..caves::SEEDS + 1
    ),
    property!(
        crates::crates_are_buried_on_nearly_every_map_apart_and_on_solid_ground,
        ALL,
        1..crates::SEEDS + 1
    ),
    property!(
        decor::no_wood_or_leaves_touches_water,
        ALL,
        1..decor::SEEDS + 1
    ),
    property!(a_map_drawn_again_is_identical, ALL, 1..2),
];

const CONCLUSIONS: [Conclusion; 12] = [
    conclusion!(sea::decor_is_seen_above_and_below_ground, ALL),
    conclusion!(surface::every_scenery_material_was_seen, LARGE),
    conclusion!(surface::enough_temperate_maps_grew_tufts, LARGE),
    conclusion!(surface::frozen_and_desert_maps_were_seen, LARGE),
    conclusion!(surface::most_temperate_maps_hold_a_lake, LARGE),
    conclusion!(surface::some_lake_was_measured, LAKELAND),
    conclusion!(underground::some_map_holds_lava, ALL),
    conclusion!(underground::most_maps_have_open_caves, MEDIUM),
    conclusion!(mines::mines_and_dwellings_are_common, ALL),
    conclusion!(chambers::wide_chambers_are_common_and_decorated, ALL),
    conclusion!(caves::stalactites_are_common, ALL),
    conclusion!(crates::crates_are_common, ALL),
];

fn island_columns(world: &World) -> Range<i32> {
    SEA_MARGIN..world.width() - SEA_MARGIN
}

fn first_solid(world: &World, x: i32) -> Option<(i32, Material)> {
    (0..world.height())
        .map(|y| (y, world.material(x, y)))
        .find(|&(_, material)| material != Material::Empty)
}

fn a_map_drawn_again_is_identical(map: &Map, _: &mut Tally) {
    let size = map.size;
    let first = map.world();
    let again = generate(&map.settings, PLAYERS, map.seed);
    assert_eq!(first.checksum(), again.checksum(), "{size:?}");
}

fn examine(
    draw: fn(MapSize, u64) -> Map,
    size: MapSize,
    properties: &[Property],
    conclusions: &[Conclusion],
) -> Vec<String> {
    let mut tally = Tally {
        size: Some(size),
        ..Tally::default()
    };
    let mut failures = Vec::new();
    for seed in 0..=LAST_SEED {
        let due: Vec<&Property> = properties
            .iter()
            .filter(|property| property.sizes.contains(&size) && property.seeds.contains(&seed))
            .collect();
        if due.is_empty() {
            continue;
        }
        let Ok(map) = catch_unwind(|| draw(size, seed)) else {
            failures.push(format!("generation {size:?} {seed}"));
            continue;
        };
        for property in due {
            if catch_unwind(AssertUnwindSafe(|| (property.check)(&map, &mut tally))).is_err() {
                failures.push(format!("{} {size:?} {seed}", property.name));
            }
        }
    }
    for conclusion in conclusions
        .iter()
        .filter(|conclusion| conclusion.sizes.contains(&size))
    {
        if catch_unwind(AssertUnwindSafe(|| (conclusion.check)(&tally))).is_err() {
            failures.push(format!("{} {size:?}", conclusion.name));
        }
    }
    failures
}

fn survey(size: MapSize) {
    let failures = examine(Map::new, size, &PROPERTIES, &CONCLUSIONS);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_property_holds_on_small_maps() {
    survey(MapSize::Small);
}

#[test]
fn every_property_holds_on_medium_maps() {
    survey(MapSize::Medium);
}

#[test]
fn every_property_holds_on_large_maps() {
    survey(MapSize::Large);
}

#[test]
fn every_property_holds_on_huge_maps() {
    survey(MapSize::Huge);
}

#[test]
fn a_broken_property_is_named_and_the_others_still_run() {
    let properties = [
        Property {
            name: "always_wrong",
            sizes: &[MapSize::Small],
            seeds: 3..4,
            check: |_, _| panic!("wrong on purpose"),
        },
        Property {
            name: "counts_lakes",
            sizes: &[MapSize::Small],
            seeds: 3..5,
            check: |_, tally| tally.lakes += 1,
        },
    ];
    let conclusions = [Conclusion {
        name: "two_maps_were_seen",
        sizes: &[MapSize::Small],
        check: |tally| assert_eq!(tally.lakes, 2),
    }];
    assert_eq!(
        examine(Map::new, MapSize::Small, &properties, &conclusions),
        ["always_wrong Small 3"]
    );
}

#[test]
fn a_seed_that_cannot_be_drawn_is_named_and_the_next_one_still_runs() {
    let properties = [Property {
        name: "counts_lakes",
        sizes: &[MapSize::Small],
        seeds: 3..5,
        check: |_, tally| tally.lakes += 1,
    }];
    let conclusions = [Conclusion {
        name: "one_map_was_seen",
        sizes: &[MapSize::Small],
        check: |tally| assert_eq!(tally.lakes, 1),
    }];
    let draw: fn(MapSize, u64) -> Map = |size, seed| {
        assert_ne!(seed, 3, "drawn on purpose");
        Map::new(size, seed)
    };
    assert_eq!(
        examine(draw, MapSize::Small, &properties, &conclusions),
        ["generation Small 3"]
    );
}
