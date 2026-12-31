use super::{Map, PLAYERS, Tally, decor, sea, surface};
use crate::map_options::{Climate, Lakes, MapOptions};
use crate::mapgen::{generate_shaped, sea_level, shaped_draft};
use crate::settings::{GameSettings, MapSize, TerrainMode};
use crate::skyline::{SHAPE_BOTTOM_PERCENT, SHAPE_TOP_PERCENT, Skyline};
use sf_sim::Material;
use std::cell::OnceCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

const SEEDS: u64 = 3;
const REST_TICKS: u32 = 300;
const LINE_DRIFT: i32 = 4;

#[derive(Copy, Clone, Debug)]
enum Line {
    Flat,
    Hills,
    Valley,
    Cliff,
    Sawtooth,
    Top,
    Bottom,
    Mesa,
}

const LINES: [Line; 8] = [
    Line::Flat,
    Line::Hills,
    Line::Valley,
    Line::Cliff,
    Line::Sawtooth,
    Line::Top,
    Line::Bottom,
    Line::Mesa,
];

fn triangle(x: i32, half: i32) -> i32 {
    (x % (2 * half) - half).abs()
}

fn settings(size: MapSize, options: MapOptions) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Shaped,
        map: options,
        ..GameSettings::default()
    }
}

fn line_of(settings: &GameSettings, row: impl Fn(i32, i32, i32) -> i32) -> Skyline {
    let (width, height) = settings.map_size.dimensions();
    let (top, bottom) = (
        height * SHAPE_TOP_PERCENT / 100,
        height * SHAPE_BOTTOM_PERCENT / 100,
    );
    let bytes: Vec<u8> = (0..width)
        .flat_map(|x| (row(x, width, height).clamp(top, bottom) as u16).to_le_bytes())
        .collect();
    Skyline::decode(settings, &bytes).unwrap()
}

fn drawn(settings: &GameSettings, line: Line) -> Skyline {
    line_of(settings, |x, width, height| match line {
        Line::Flat => height * 55 / 100,
        Line::Hills => height / 2 - 30 + triangle(x, 60),
        Line::Valley => {
            let from_middle = (x - width / 2).abs();
            (sea_level(height) + 20 - (from_middle - width / 12).max(0)).max(height / 2)
        }
        Line::Cliff if x < width / 2 => height * 30 / 100,
        Line::Cliff => height * 75 / 100,
        Line::Sawtooth => height * 45 / 100 + 3 * triangle(x, 14),
        Line::Top => 0,
        Line::Bottom => height,
        Line::Mesa if (width / 6..width / 3).contains(&x) => height * 25 / 100,
        Line::Mesa => height * 60 / 100,
    })
}

fn draft_of(size: MapSize, seed: u64, line: Line) -> Map {
    let settings = settings(size, MapOptions::default());
    let skyline = drawn(&settings, line);
    let (island, terrain) = shaped_draft(&settings, PLAYERS, &skyline, seed);
    Map {
        size,
        seed,
        settings,
        island,
        terrain,
        widened: OnceCell::new(),
    }
}

fn survey_lines(size: MapSize) {
    let checks: [fn(&Map, &mut Tally); 9] = [
        surface::mapgen_leaves_no_small_floating_cluster,
        surface::the_sky_stays_clear_and_the_ground_is_sealed,
        surface::every_player_finds_a_drop_position,
        surface::drops_land_on_the_island,
        sea::the_sea_reaches_both_edges,
        sea::the_seabed_has_no_step_at_the_seam,
        sea::only_the_bottom_rows_of_the_margin_are_bedrock,
        sea::no_decor_stands_in_the_sea_or_on_its_bed,
        decor::no_wood_or_leaves_touches_water,
    ];
    let mut tally = Tally::default();
    let mut failures = Vec::new();
    for line in LINES {
        for seed in 0..SEEDS {
            let map = draft_of(size, seed, line);
            for check in checks {
                if catch_unwind(AssertUnwindSafe(|| check(&map, &mut tally))).is_err() {
                    failures.push(format!("{size:?} {seed} {line:?}"));
                }
            }
            let mut world = map.world().clone();
            for _ in 0..REST_TICKS {
                world.step();
            }
            if !world.is_settled() {
                failures.push(format!("water moves {size:?} {seed} {line:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn drawn_lines_give_playable_small_maps() {
    survey_lines(MapSize::Small);
}

#[test]
fn drawn_lines_give_playable_medium_maps() {
    survey_lines(MapSize::Medium);
}

#[test]
fn drawn_lines_give_playable_large_maps() {
    survey_lines(MapSize::Large);
}

#[test]
fn drawn_lines_give_playable_huge_maps() {
    survey_lines(MapSize::Huge);
}

#[test]
fn the_ground_follows_the_drawn_line() {
    for size in MapSize::ALL {
        for seed in 0..SEEDS {
            let map = draft_of(size, seed, Line::Hills);
            let line = drawn(&map.settings, Line::Hills);
            let (first, last) = map.terrain.inland;
            let columns: Vec<i32> = (first..=last)
                .filter(|&x| {
                    !map.terrain
                        .lakes
                        .iter()
                        .any(|lake| (lake.left..=lake.right).contains(&x))
                })
                .collect();
            assert!(columns.len() * 2 > line.rows().len(), "{size:?} {seed}");
            let drift: i32 = columns
                .iter()
                .map(|&x| (map.terrain.surface_at(x) - line.rows()[x as usize]).abs())
                .sum();
            assert!(
                drift <= LINE_DRIFT * columns.len() as i32,
                "{size:?} {seed}: {drift} over {}",
                columns.len()
            );
        }
    }
}

#[test]
fn the_same_line_and_seed_give_the_same_map() {
    let settings = settings(MapSize::Small, MapOptions::default());
    let line = drawn(&settings, Line::Hills);
    let checksum = |seed| generate_shaped(&settings, 2, &line, seed).0.checksum();
    assert_eq!(checksum(7), checksum(7));
    assert_ne!(checksum(7), checksum(8));
    let other = drawn(&settings, Line::Sawtooth);
    assert_ne!(
        checksum(7),
        generate_shaped(&settings, 2, &other, 7).0.checksum()
    );
}

#[test]
fn a_dip_below_the_sea_becomes_a_bay() {
    let settings = settings(MapSize::Medium, MapOptions::default());
    let map = draft_of(MapSize::Medium, 1, Line::Valley);
    let (width, height) = settings.map_size.dimensions();
    let level = sea_level(height);
    assert!(
        map.terrain
            .lakes
            .iter()
            .any(|lake| lake.level == level - 1 && (lake.left..=lake.right).contains(&(width / 2)))
    );
    let margin = map.settings.sea_margin();
    let middle = margin + width / 2;
    assert!(
        (middle - 6..middle + 6).any(|x| map.world().material(x, level + 4) == Material::Water)
    );
}

#[test]
fn closed_dips_fill_with_water_as_the_lakes_setting_asks() {
    let lakes_of = |lakes, climate| {
        let options = MapOptions {
            lakes,
            climate,
            ..MapOptions::default()
        };
        let settings = settings(MapSize::Huge, options);
        let line = line_of(&settings, |x, _, height| {
            let dip = |centre: i32, depth: i32| (depth - (x - centre).abs()).max(0);
            height * 40 / 100 + dip(250, 50) + dip(640, 40) + dip(1030, 30)
        });
        let (_, terrain) = shaped_draft(&settings, 2, &line, 3);
        terrain
            .lakes
            .iter()
            .map(|lake| (lake.left + lake.right) / 2 / 100)
            .collect::<Vec<i32>>()
    };
    assert!(lakes_of(Lakes::None, Climate::Temperate).is_empty());
    assert!(lakes_of(Lakes::Many, Climate::Desert).is_empty());
    assert_eq!(lakes_of(Lakes::Normal, Climate::Temperate), [2, 6]);
    assert_eq!(lakes_of(Lakes::Many, Climate::Temperate), [2, 6, 10]);
}

#[test]
fn no_grass_lies_under_the_sea_around_a_drawn_map() {
    for size in MapSize::ALL {
        for seed in 0..SEEDS {
            let options = MapOptions {
                climate: Climate::Temperate,
                ..MapOptions::default()
            };
            let settings = settings(size, options);
            let line = line_of(&settings, |x, width, height| {
                height * if x < width / 2 { 25 } else { 80 } / 100
            });
            let (world, _) = generate_shaped(&settings, 2, &line, seed);
            let drowned = (0..world.width())
                .flat_map(|x| (1..world.height()).map(move |y| (x, y)))
                .filter(|&(x, y)| {
                    world.material(x, y) == Material::Grass
                        && world.material(x, y - 1) == Material::Water
                })
                .count();
            assert_eq!(drowned, 0, "{size:?} {seed}");
        }
    }
}
