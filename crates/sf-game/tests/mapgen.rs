use sf_core::Rng;
use sf_game::TickInput;
use sf_game::mapgen::{generate, sea_level};
use sf_game::{
    Game, GameSettings, MapScene, MapSize, Phase, SEA_MARGIN, SKY_FRACTION, TerrainMode,
    UNIT_HEIGHT, UNIT_WIDTH, drop_positions,
};
use sf_sim::{CLUSTER_FALL, Material, MaterialKind, World};

fn step_until(game: &mut Game, limit: u32, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..limit {
        if done(game) {
            return true;
        }
        game.step(&TickInput::default());
    }
    done(game)
}

fn to_phase(game: &mut Game, phase: Phase) {
    assert!(
        step_until(game, 5000, |game| game.phase() == phase),
        "never reached {phase:?}"
    );
}

const SEEDS: u64 = 40;
const MAX_SHAFT_PERCENT: usize = 5;
const DOMINANT_PERCENT: usize = 30;

fn settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    }
}

fn first_solid(world: &World, x: i32) -> Option<(i32, Material)> {
    (0..world.height())
        .map(|y| (y, world.material(x, y)))
        .find(|&(_, material)| material != Material::Empty)
}

const WELL_SHAFT_WIDTH: i32 = 4;
const WELL_DRY_ROWS: i32 = 7;

fn count_all(world: &World, material: Material) -> usize {
    world.count(material)
}

#[test]
fn generation_is_deterministic_and_seeded() {
    let settings = settings(MapSize::Medium);
    let first = generate(&settings, 4, 99);
    let second = generate(&settings, 4, 99);
    let other = generate(&settings, 4, 100);
    assert_eq!(first.checksum(), second.checksum());
    assert_ne!(first.checksum(), other.checksum());
}

const ISLAND_CHECKSUM: u64 = 3_408_893_224_522_088_428;
const SEA_CHECKSUM: u64 = 18_386_142_191_978_258_715;

#[test]
fn golden_checksum_for_a_fixed_seed() {
    let world = generate(&settings(MapSize::Small), 2, 7);
    assert_eq!(world.checksum(), SEA_CHECKSUM);
}

fn island_columns(world: &World) -> std::ops::Range<i32> {
    SEA_MARGIN..world.width() - SEA_MARGIN
}

#[test]
fn the_island_is_unchanged_inside_the_sea() {
    let world = generate(&settings(MapSize::Small), 2, 7);
    let (width, height) = MapSize::Small.dimensions();
    let mut island = World::new(width, height, 7);
    for y in 0..height {
        for x in 0..width {
            island.place(x, y, world.material(x + SEA_MARGIN, y));
        }
    }
    assert_eq!(island.checksum(), ISLAND_CHECKSUM);
}

const SEA_SEEDS: u64 = 5;
const REFILL_TICKS: u32 = 600;

fn sea_bed(world: &World, x: i32) -> i32 {
    (sea_level(world.height())..world.height())
        .find(|&y| !matches!(world.material(x, y), Material::Water | Material::Ice))
        .unwrap_or(world.height())
}

#[test]
fn the_sea_margin_only_exists_on_generated_maps() {
    for size in MapSize::ALL {
        let drawn = GameSettings {
            terrain: TerrainMode::Drawn,
            ..settings(size)
        };
        assert_eq!(drawn.sea_margin(), 0);
        assert_eq!(drawn.grid_size(), size.dimensions());
        assert_eq!(settings(size).sea_margin(), SEA_MARGIN);
        let (width, height) = size.dimensions();
        assert_eq!(settings(size).grid_size(), (width + 2 * SEA_MARGIN, height));
    }
}

#[test]
fn the_sea_reaches_both_edges() {
    for size in MapSize::ALL {
        for seed in 0..SEA_SEEDS {
            let world = generate(&settings(size), 4, seed);
            assert_eq!(world.width(), size.dimensions().0 + 2 * SEA_MARGIN);
            let level = sea_level(world.height());
            for x in [0, world.width() - 1] {
                let bed = sea_bed(&world, x);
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
    }
}

#[test]
fn the_seabed_has_no_step_at_the_seam() {
    for size in MapSize::ALL {
        for seed in 0..SEA_SEEDS {
            let world = generate(&settings(size), 4, seed);
            let width = world.width();
            let left = 0..SEA_MARGIN;
            let right = width - SEA_MARGIN - 1..width - 1;
            for x in left.chain(right) {
                let step = (sea_bed(&world, x + 1) - sea_bed(&world, x)).abs();
                assert!(step <= 1, "{size:?} {seed} column {x}: {step}");
            }
            for x in 0..width {
                for y in world.height() - 2..world.height() {
                    assert_eq!(world.material(x, y), Material::Bedrock);
                }
            }
        }
    }
}

#[test]
fn only_the_bottom_rows_of_the_margin_are_bedrock() {
    for size in MapSize::ALL {
        for seed in 0..SEA_SEEDS {
            let world = generate(&settings(size), 4, seed);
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
    }
}

#[test]
fn the_new_sea_is_at_rest() {
    for seed in 0..SEA_SEEDS {
        let mut world = generate(&settings(MapSize::Small), 4, seed);
        for _ in 0..300 {
            world.step();
        }
        assert!(world.is_settled(), "seed {seed}");
    }
}

#[test]
fn water_flows_across_the_old_edge() {
    for seed in 0..SEA_SEEDS {
        let mut world = generate(&settings(MapSize::Small), 4, seed);
        for _ in 0..300 {
            world.step();
        }
        let level = sea_level(world.height());
        let width = world.width();
        for x in (0..SEA_MARGIN).chain(width - SEA_MARGIN..width) {
            for y in level..world.height() {
                if world.material(x, y) == Material::Water {
                    world.place(x, y, Material::Empty);
                }
            }
        }
        for _ in 0..REFILL_TICKS {
            world.step();
        }
        let seams =
            (SEA_MARGIN - 20..SEA_MARGIN).chain(width - SEA_MARGIN..width - SEA_MARGIN + 20);
        for x in seams {
            let wet = (level..world.height()).any(|y| world.material(x, y) == Material::Water);
            assert!(wet, "seed {seed} column {x}");
        }
    }
}

#[test]
fn mapgen_leaves_no_small_floating_cluster() {
    for size in MapSize::ALL {
        for seed in 0..SEEDS / 8 {
            let world = generate(&settings(size), 4, seed);
            let floating = world
                .clusters(world.bounds())
                .into_iter()
                .filter(|cluster| !cluster.anchored && cluster.cells <= CLUSTER_FALL)
                .count();
            assert_eq!(floating, 0, "{size:?} {seed}");
        }
    }
}

#[test]
fn maps_have_the_requested_size() {
    for size in MapSize::ALL {
        let world = generate(&settings(size), 4, 5);
        assert_eq!((world.width(), world.height()), settings(size).grid_size());
        assert_eq!(world.seed(), 5);
    }
}

#[test]
fn grid_size_matches_the_generated_world() {
    for size in MapSize::ALL {
        for terrain in TerrainMode::ALL {
            let settings = GameSettings {
                terrain,
                ..settings(size)
            };
            let world = generate(&settings, 4, 5);
            assert_eq!(
                (world.width(), world.height()),
                settings.grid_size(),
                "{size:?} {terrain:?}"
            );
        }
    }
}

#[test]
fn play_bounds_cover_a_map_without_margin() {
    let settings = settings(MapSize::Medium);
    let (island_width, height) = MapSize::Medium.dimensions();
    for width in [island_width / 2, island_width] {
        let map = World::new(width, height, 11);
        let game = Game::new(settings.clone(), 2, &map, 3);
        assert_eq!(game.play_bounds(), (0, width - 1), "{width}");
    }
}

#[test]
fn play_bounds_leave_the_generated_sea_out() {
    for size in MapSize::ALL {
        let settings = settings(size);
        let world = generate(&settings, 2, 3);
        let game = Game::new(settings, 2, &world, 3);
        assert_eq!(game.play_bounds(), (160, world.width() - 161), "{size:?}");
    }
}

#[test]
fn the_sky_stays_clear_and_the_ground_is_sealed() {
    for size in MapSize::ALL {
        let (width, height) = settings(size).grid_size();
        for seed in 0..SEEDS / 4 {
            let world = generate(&settings(size), 4, seed);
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
    }
}

#[test]
fn terrain_rises_between_a_third_and_three_quarters_of_the_height() {
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Medium), 4, seed);
        let height = world.height();
        let mut shafts = 0;
        let columns = island_columns(&world);
        let island = columns.len();
        for x in columns {
            let (top, _) = first_solid(&world, x).expect("solid column");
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
}

#[test]
fn every_player_finds_a_drop_position() {
    for size in MapSize::ALL {
        for seed in 0..SEEDS / 4 {
            let world = generate(&settings(size), 4, seed);
            let mut rng = Rng::new(seed);
            let positions = drop_positions(&world, 16, &mut rng);
            assert_eq!(positions.len(), 16);
            for position in positions {
                assert!(position.x >= 0 && position.x + UNIT_WIDTH <= world.width());
                assert!(!world.rect_blocked(sf_core::IRect::from_pos_size(
                    position.x,
                    position.y,
                    UNIT_WIDTH,
                    UNIT_HEIGHT
                )));
            }
        }
    }
}

#[test]
fn most_columns_offer_solid_footing() {
    for size in [MapSize::Small, MapSize::Medium, MapSize::Huge] {
        for seed in 0..SEEDS / 2 {
            let world = generate(&settings(size), 4, seed);
            let columns = island_columns(&world);
            let island = columns.len();
            let solid = columns
                .filter(|&x| {
                    first_solid(&world, x).is_some_and(|(_, material)| {
                        !matches!(material.kind(), MaterialKind::Liquid | MaterialKind::Gas)
                    })
                })
                .count();
            assert!(
                solid * 100 >= island * 50,
                "{size:?} {seed}: {solid} of {island}"
            );
        }
    }
}

#[test]
fn every_material_of_the_scenery_shows_up_across_seeds() {
    let mut seen = std::collections::HashSet::new();
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Large), 4, seed);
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
            if count_all(&world, material) > 0 {
                seen.insert(material);
            }
        }
    }
    assert_eq!(seen.len(), 12, "{seen:?}");
}

#[test]
fn nothing_transient_is_generated() {
    for seed in 0..SEEDS / 2 {
        let world = generate(&settings(MapSize::Medium), 4, seed);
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
}

#[test]
fn caves_hollow_out_the_ground_without_swallowing_it() {
    for seed in 0..SEEDS / 2 {
        let world = generate(&settings(MapSize::Medium), 4, seed);
        let height = world.height();
        let mut underground = 0usize;
        let mut hollow = 0usize;
        for x in island_columns(&world) {
            let Some((top, _)) = first_solid(&world, x) else {
                continue;
            };
            for y in top + 20..height - 2 {
                underground += 1;
                if world.material(x, y) == Material::Empty {
                    hollow += 1;
                }
            }
        }
        assert!(
            hollow * 1000 >= underground * 2,
            "{seed}: {hollow} of {underground}"
        );
        assert!(
            hollow * 100 <= underground * 30,
            "{seed}: {hollow} of {underground}"
        );
    }
}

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

#[test]
fn tall_grass_tufts_stand_above_temperate_ground() {
    let mut temperate = 0;
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Large), 4, seed);
        if climate(&world) == Climate::Temperate {
            temperate += 1;
            assert!(
                tuft_columns(&world) * 100 >= island_columns(&world).len(),
                "{seed}: {} tuft columns",
                tuft_columns(&world)
            );
        }
    }
    assert!(temperate >= 10, "{temperate}");
}

#[test]
fn tufts_are_rare_on_ice_and_absent_from_deserts() {
    let mut frozen = 0;
    let mut desert = 0;
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Large), 4, seed);
        match climate(&world) {
            Climate::Desert => {
                desert += 1;
                assert_eq!(world.count(Material::Grass), 0, "{seed}");
            }
            Climate::Frozen => {
                frozen += 1;
                assert!(
                    tuft_columns(&world) * 100 <= island_columns(&world).len() * 10,
                    "{seed}"
                );
            }
            Climate::Temperate => {}
        }
    }
    assert!(frozen >= 1 && desert >= 1, "{frozen} {desert}");
}

#[test]
fn lava_only_fills_local_basins() {
    let mut with_lava = 0;
    for size in MapSize::ALL {
        for seed in 0..SEEDS {
            let world = generate(&settings(size), 4, seed);
            let width = world.width();
            let island = island_columns(&world).len() as i32;
            let mut total = 0;
            for y in 0..world.height() {
                let lava = (0..width)
                    .filter(|&x| world.material(x, y) == Material::Lava)
                    .count() as i32;
                assert!(lava * 3 <= island, "{size:?} {seed} row {y}: {lava}");
                total += lava;
            }
            with_lava += usize::from(total > 0);
            let zone = world.height() - world.height() / 6;
            for y in 0..zone {
                for x in 0..width {
                    assert_ne!(world.material(x, y), Material::Lava, "{size:?} {seed}");
                }
            }
        }
    }
    assert!(with_lava > 0);
}

fn ground_top(world: &World, x: i32) -> i32 {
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

#[test]
fn lake_banks_slope_instead_of_standing_as_walls() {
    const WALL_LIMIT: i32 = 6 + 3;
    let mut lakes = 0;
    for size in [MapSize::Medium, MapSize::Large, MapSize::Huge] {
        for seed in 0..SEEDS {
            let world = generate(&settings(size), 4, seed);
            for (left, right) in water_spans(&world) {
                lakes += 1;
                for x in (left - 1).max(0)..=right.min(world.width() - 2) {
                    let step = (ground_top(&world, x + 1) - ground_top(&world, x)).abs();
                    assert!(step <= WALL_LIMIT, "{size:?} {seed} x={x}: {step}");
                }
            }
        }
    }
    assert!(lakes > 0);
}

#[test]
fn temperate_large_maps_usually_hold_lakes() {
    let mut temperate = 0;
    let mut wet = 0;
    for seed in 0..SEEDS {
        let world = generate(&settings(MapSize::Large), 4, seed);
        if climate(&world) == Climate::Temperate {
            temperate += 1;
            wet += usize::from(!water_spans(&world).is_empty());
        }
    }
    assert!(wet * 100 >= temperate * 80, "{wet} of {temperate}");
}

#[test]
fn bots_and_humans_alike_get_every_unit_on_a_generated_map() {
    let settings = GameSettings {
        units_per_player: 3,
        ..settings(MapSize::Medium)
    };
    let world = generate(&settings, 3, 12);
    let mut game = Game::new(settings, 3, &world, 12);
    assert!(step_until(&mut game, 5000, |game| game.units().len() == 9));
}

#[test]
fn each_round_gets_its_own_deterministic_map() {
    let settings = GameSettings {
        units_per_player: 1,
        rounds_to_win: 3,
        ..settings(MapSize::Small)
    };
    let world = generate(&settings, 2, 31);
    let mut first = Game::new(settings.clone(), 2, &world, 31);
    let mut second = first.clone();
    let opening = first.world().checksum();
    for game in [&mut first, &mut second] {
        to_phase(game, Phase::Action);
        game.forfeit(0);
        assert!(step_until(game, 5000, |game| game.round() == 2));
    }
    assert_eq!(first.phase(), Phase::Settle);
    assert_ne!(first.world().checksum(), opening);
    assert_eq!(first.world().checksum(), second.world().checksum());
    assert_eq!(first.checksum(), second.checksum());
}

#[test]
fn drawn_rounds_still_restore_the_same_map() {
    let settings = GameSettings {
        units_per_player: 1,
        terrain: TerrainMode::Drawn,
        wind: false,
        ..GameSettings::default()
    };
    let (width, height) = settings.map_size.dimensions();
    let mut map = World::new(width, height, 11);
    for y in height - 70..height {
        for x in 0..width {
            map.place(x, y, Material::Rock);
        }
    }
    let opening = map.checksum();
    let mut game = Game::new(settings, 2, &map, 3);
    to_phase(&mut game, Phase::Action);
    game.forfeit(0);
    assert!(step_until(&mut game, 5000, |game| game.round() == 2));
    assert_eq!(game.world().checksum(), opening);
}

#[test]
fn generated_saves_round_trip() {
    let settings = settings(MapSize::Small);
    let world = generate(&settings, 2, 4);
    let mut game = Game::new(settings, 2, &world, 4);
    to_phase(&mut game, Phase::Drop);
    let loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.checksum(), game.checksum());
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore]
fn a_huge_map_generates_quickly() {
    let settings = settings(MapSize::Huge);
    let start = std::time::Instant::now();
    for seed in 0..10 {
        generate(&settings, 4, seed);
    }
    let average = start.elapsed() / 10;
    assert!(average.as_millis() < 50, "{average:?}");
}

const GENTLE_SEEDS: u64 = 16;
const MIN_VARIETY_PERCENT: i32 = 11;

fn land_columns(world: &World) -> std::ops::Range<i32> {
    let island = island_columns(world);
    let margin = island.len() as i32 * 22 / 100;
    island.start + margin..island.end - margin
}

fn dry_surface(world: &World, x: i32) -> Option<i32> {
    let (top, material) = first_solid(world, x)?;
    (!matches!(material, Material::Water | Material::Ice | Material::Lava)).then_some(top)
}

#[test]
fn relief_keeps_some_height_variety() {
    for seed in 0..GENTLE_SEEDS {
        let world = generate(&settings(MapSize::Medium), 4, seed);
        let tops: Vec<i32> = land_columns(&world)
            .filter_map(|x| dry_surface(&world, x))
            .collect();
        let spread = tops.iter().max().unwrap() - tops.iter().min().unwrap();
        assert!(
            spread * 100 > world.height() * MIN_VARIETY_PERCENT,
            "seed {seed}: spread {spread}"
        );
    }
}

#[test]
fn no_decor_stands_in_the_sea_or_on_its_bed() {
    let (mut surface, mut underground) = (0, 0);
    for size in MapSize::ALL {
        for seed in 0..SEA_SEEDS {
            let world = generate(&settings(size), 4, seed);
            let inland = island_columns(&world);
            for sprite in MapScene::scan(&world, seed).decor() {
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
                    underground += 1;
                } else {
                    surface += 1;
                }
            }
        }
    }
    assert!(surface > 0 && underground > 0, "{surface} {underground}");
}
