use crate::mapgen::SEA_CHECKSUM;
use sf_core::{IRect, IVec2};
use sf_game::mapgen::{bridge_parts, generate, sea_level};
use sf_game::spawn::is_sea_column;
use sf_game::{
    BridgeMaterial, BridgePart, CRATE_SIZE, Cargo, Command, CrateRate, Game, GameEvent,
    GameSettings, Landform, MapOptions, MapSize, Motion, Phase, TerrainMode, TickInput,
    UNIT_HEIGHT, UNIT_WIDTH, Unit, UnitControl, step_unit,
};
use sf_sim::{Material, World};
use std::collections::HashSet;

const SEEDS: std::ops::RangeInclusive<u64> = 1..=12;
const GAME_SEEDS: std::ops::RangeInclusive<u64> = 1..=4;
const MIN_LAND: i32 = 40;
const DECK_SCAN: i32 = 14;
const DECK_END: i32 = 4;
const TOWER_COLUMNS: usize = 5;
const WALK_LIMIT: u32 = 6000;
const STUCK_TICKS: u32 = 30;
const STAND_TICKS: u32 = 300;
const SETTLE_LIMIT: u32 = 20_000;
const CRATE_TURNS: u32 = 20;
const TICK_LIMIT: u32 = 200_000;

fn settings(size: MapSize, great_bridge: bool) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        map: MapOptions {
            landform: Landform::Twins,
            great_bridge,
            ..MapOptions::default()
        },
        ..GameSettings::default()
    }
}

fn each_map(great_bridge: bool, mut check: impl FnMut(MapSize, u64, &World)) {
    for size in MapSize::ALL {
        for seed in SEEDS {
            let world = generate(&settings(size, great_bridge), 2, seed);
            check(size, seed, &world);
        }
    }
}

fn dry_columns(world: &World, columns: std::ops::Range<i32>) -> i32 {
    columns.filter(|&x| !is_sea_column(world, x)).count() as i32
}

#[test]
fn two_islands_are_split_by_the_sea() {
    each_map(false, |size, seed, world| {
        let middle = world.width() / 2;
        assert!(is_sea_column(world, middle), "{size:?} {seed}");
        assert!(dry_columns(world, 0..middle) > 0, "{size:?} {seed}");
        assert!(
            dry_columns(world, middle..world.width()) > 0,
            "{size:?} {seed}"
        );
        let level = sea_level(world.height());
        assert!(
            matches!(
                world.material(middle, level + 2),
                Material::Water | Material::Ice
            ),
            "{size:?} {seed}"
        );
    });
}

#[test]
fn both_islands_offer_enough_land() {
    each_map(false, |size, seed, world| {
        let middle = world.width() / 2;
        let left = dry_columns(world, 0..middle);
        let right = dry_columns(world, middle..world.width());
        assert!(left >= MIN_LAND, "{size:?} {seed}: left {left}");
        assert!(right >= MIN_LAND, "{size:?} {seed}: right {right}");
    });
}

fn deck_row(world: &World, x: i32, near: i32) -> Option<i32> {
    [near, near - 1, near + 1].into_iter().find(|&y| {
        world.material(x, y) == Material::Wood
            && world.material(x, y + 1) == Material::Wood
            && world.material(x, y - 1) != Material::Wood
    })
}

fn deck_ends(world: &World) -> Option<((i32, i32), (i32, i32))> {
    let level = sea_level(world.height());
    let middle = world.width() / 2;
    let crown =
        (level - DECK_SCAN..level).find(|&y| world.material(middle, y) == Material::Wood)?;
    let follow = |direction: i32| {
        let (mut x, mut row) = (middle, crown);
        while let Some(next) = deck_row(world, x + direction, row) {
            x += direction;
            row = next;
        }
        (x, row)
    };
    Some((follow(-1), follow(1)))
}

fn standing(world: &World, x: i32) -> Unit {
    let y = (1..world.height())
        .find(|&y| world.rect_blocked(IRect::from_pos_size(x, y + UNIT_HEIGHT, UNIT_WIDTH, 1)))
        .expect("ground under the column");
    let mut unit = Unit::new(0, 0, IVec2 { x, y }, 1000);
    unit.motion = Motion::Grounded;
    unit
}

fn walk_right(world: &World, unit: &mut Unit, target: i32) -> bool {
    let mut furthest = unit.pos.floor().x;
    let mut stuck = 0;
    for _ in 0..WALK_LIMIT {
        let jump = stuck >= STUCK_TICKS;
        let control = UnitControl {
            right: true,
            jump,
            ..UnitControl::default()
        };
        let outcome = step_unit(unit, world, control, 0, true);
        if !unit.alive || outcome.damage > 0 {
            return false;
        }
        let x = unit.pos.floor().x;
        stuck = if jump || x > furthest { 0 } else { stuck + 1 };
        furthest = furthest.max(x);
        if x >= target && unit.motion == Motion::Grounded {
            return true;
        }
    }
    false
}

#[test]
fn a_unit_walks_across_the_great_bridge() {
    each_map(true, |size, seed, world| {
        let ((left, _), (right, _)) =
            deck_ends(world).unwrap_or_else(|| panic!("{size:?} {seed}: no deck"));
        assert!(right - left > size.dimensions().0 / 5, "{size:?} {seed}");
        let mut unit = standing(world, left - UNIT_WIDTH);
        assert!(
            walk_right(world, &mut unit, right + 1),
            "{size:?} {seed}: stopped at {:?} between {left} and {right}",
            unit.pos.floor()
        );
    });
}

#[test]
fn the_deck_meets_both_banks() {
    each_map(true, |size, seed, world| {
        let ((left, left_row), (right, right_row)) =
            deck_ends(world).unwrap_or_else(|| panic!("{size:?} {seed}: no deck"));
        for (beyond, row) in [(left - 1, left_row), (right + 1, right_row)] {
            let ground = (0..world.height())
                .find(|&y| y >= row - DECK_END && world.is_blocking(beyond, y))
                .unwrap_or(world.height());
            assert!((ground - row).abs() <= 3, "{size:?} {seed}: {ground} {row}");
        }
    });
}

#[test]
fn no_bridge_without_the_option() {
    each_map(false, |size, seed, world| {
        let level = sea_level(world.height());
        let middle = world.width() / 2;
        assert!(
            (level - DECK_SCAN..level).all(|y| world.material(middle, y) == Material::Empty),
            "{size:?} {seed}"
        );
    });
}

fn wood_cells(world: &World) -> u32 {
    world.count_in_rect(world.bounds(), |material| material == Material::Wood)
}

#[test]
fn the_great_bridge_stands_still() {
    each_map(true, |size, seed, world| {
        let mut moving = world.clone();
        let before = wood_cells(&moving);
        assert_eq!(moving.prune_floating_clusters(), 0, "{size:?} {seed}");
        for _ in 0..STAND_TICKS {
            moving.step();
        }
        assert_eq!(wood_cells(&moving), before, "{size:?} {seed}");
    });
}

fn part_cells(part: &BridgePart) -> impl Iterator<Item = (i32, i32)> {
    let part = *part;
    (part.x..part.x + part.w).flat_map(move |x| (part.y..part.y + part.h).map(move |y| (x, y)))
}

fn deck_rows(world: &World) -> Option<std::collections::HashMap<i32, i32>> {
    let ((left, left_row), (right, _)) = deck_ends(world)?;
    let mut row = left_row;
    let mut rows = std::collections::HashMap::from([(left, row)]);
    for x in left + 1..=right {
        row = deck_row(world, x, row)?;
        rows.insert(x, row);
    }
    Some(rows)
}

#[test]
fn only_the_deck_of_the_great_bridge_is_solid() {
    each_map(true, |size, seed, world| {
        let rows = deck_rows(world).unwrap_or_else(|| panic!("{size:?} {seed}: no deck"));
        for part in bridge_parts(&settings(size, true), world, seed) {
            for (x, y) in part_cells(&part) {
                if rows.get(&x).is_some_and(|&row| y < row) {
                    assert!(!world.is_blocking(x, y), "{size:?} {seed}: {x} {y}");
                }
            }
        }
        let ((left, _), (right, _)) = deck_ends(world).expect("deck");
        let third = (right - left) / 3;
        let level = sea_level(world.height());
        for x in left + third..=right - third {
            for y in rows[&x] + 2..level {
                assert!(!world.is_blocking(x, y), "{size:?} {seed}: under {x} {y}");
            }
        }
    });
}

#[test]
fn the_bridge_structure_is_drawn_without_overlap() {
    each_map(true, |size, seed, world| {
        let rows = deck_rows(world).unwrap_or_else(|| panic!("{size:?} {seed}: no deck"));
        let parts = bridge_parts(&settings(size, true), world, seed);
        assert!(!parts.is_empty(), "{size:?} {seed}");
        assert!(parts.len() < 600, "{size:?} {seed}: {}", parts.len());
        let mut covered = HashSet::new();
        let mut towers = std::collections::BTreeSet::new();
        let mut piers = 0;
        for part in &parts {
            for (x, y) in part_cells(part) {
                assert!(covered.insert((x, y)), "{size:?} {seed}: {x} {y} twice");
                if part.material == BridgeMaterial::Stone {
                    match rows.get(&x) {
                        Some(&row) if y < row => {
                            towers.insert(x);
                        }
                        Some(&row) if y >= row + 2 => piers += 1,
                        _ => panic!("{size:?} {seed}: stone off the bridge at {x} {y}"),
                    }
                }
            }
        }
        let towers: Vec<i32> = towers.into_iter().collect();
        assert_eq!(
            towers.len(),
            2 * TOWER_COLUMNS,
            "{size:?} {seed}: {towers:?}"
        );
        for tower in towers.chunks(TOWER_COLUMNS) {
            assert_eq!(tower[TOWER_COLUMNS - 1] - tower[0], 4, "{size:?} {seed}");
        }
        assert!(piers > 0, "{size:?} {seed}: no pier");
    });
}

#[test]
fn no_bridge_parts_without_a_great_bridge() {
    each_map(false, |size, seed, world| {
        assert!(bridge_parts(&settings(size, false), world, seed).is_empty());
    });
}

#[test]
fn a_loaded_game_keeps_its_bridge() {
    let config = settings(MapSize::Small, true);
    let world = generate(&config, 2, 3);
    let game = Game::new(config, 2, &world, 3);
    assert!(!game.scene().bridge().is_empty());
    let loaded = Game::load(&game.save()).expect("save");
    assert_eq!(loaded.scene().bridge(), game.scene().bridge());
}

fn landed(config: GameSettings, players: usize, seed: u64) -> Game {
    let world = generate(&config, players, seed);
    let mut game = Game::new(config, players, &world, seed);
    for _ in 0..SETTLE_LIMIT {
        if game.phase() == Phase::Action {
            break;
        }
        game.step(&TickInput::default());
    }
    assert_eq!(game.phase(), Phase::Action);
    game
}

#[test]
fn players_start_on_both_islands() {
    for great_bridge in [false, true] {
        for seed in GAME_SEEDS {
            let config = GameSettings {
                units_per_player: 1,
                ..settings(MapSize::Small, great_bridge)
            };
            let game = landed(config, 2, seed);
            let middle = game.world().width() / 2;
            assert!(game.units()[0].center().x < middle, "{seed}");
            assert!(game.units()[1].center().x > middle, "{seed}");
        }
    }
}

#[test]
fn eight_players_stay_dry() {
    for great_bridge in [false, true] {
        for seed in GAME_SEEDS {
            let config = GameSettings {
                units_per_player: 4,
                max_players: 8,
                ..settings(MapSize::Small, great_bridge)
            };
            let game = landed(config, 8, seed);
            let world = game.world();
            let level = sea_level(world.height());
            assert_eq!(game.units().len(), 32);
            for unit in game.units() {
                let rect = unit.rect();
                assert!(unit.alive, "{seed} unit {}", unit.id);
                assert!(!unit.floating(), "{seed} unit {}", unit.id);
                assert!(rect.max_y < level, "{seed} unit {} {rect:?}", unit.id);
                assert_eq!(
                    world.count_in_rect(rect, |m| m == Material::Water),
                    0,
                    "{seed} unit {}",
                    unit.id
                );
            }
        }
    }
}

#[test]
fn crates_fall_on_land() {
    for seed in GAME_SEEDS {
        let config = GameSettings {
            crates: CrateRate::Frequent,
            units_per_player: 1,
            wind: false,
            ..settings(MapSize::Small, false)
        };
        let world = generate(&config, 2, seed);
        let mut game = Game::new(config, 2, &world, seed);
        let mut checked = HashSet::new();
        let mut turns = 0;
        for _ in 0..TICK_LIMIT {
            let input = if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
                TickInput {
                    commands: vec![Command::SkipTurn],
                    ..TickInput::default()
                }
            } else {
                TickInput::default()
            };
            game.step(&input);
            for flyover in game.flyovers() {
                for cargo in &flyover.cargo {
                    if let Cargo::Crate { x, .. } = *cargo
                        && checked.insert((flyover.started, x))
                    {
                        for column in x..x + CRATE_SIZE {
                            assert!(
                                !is_sea_column(game.world(), column),
                                "seed {seed}: crate at {x}"
                            );
                        }
                    }
                }
            }
            turns += game
                .drain_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::TurnStarted { .. }))
                .count() as u32;
            if turns >= CRATE_TURNS {
                break;
            }
        }
        assert!(!checked.is_empty(), "seed {seed}");
    }
}

#[test]
fn one_island_is_unchanged() {
    let config = GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        map: MapOptions {
            landform: Landform::Island,
            great_bridge: true,
            ..MapOptions::default()
        },
        ..GameSettings::default()
    };
    assert_eq!(generate(&config, 2, 7).checksum(), SEA_CHECKSUM);
}
