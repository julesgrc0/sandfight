use sf_game::TickInput;
use sf_game::mapgen::{generate, sea_level};
use sf_game::{Game, GameSettings, MapSize, Phase, SEA_MARGIN, TerrainMode};
use sf_sim::{Material, World};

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

fn settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    }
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

const ISLAND_CHECKSUM: u64 = 6_952_184_395_458_124_931;
pub(crate) const SEA_CHECKSUM: u64 = 17_130_163_977_698_371_204;

#[test]
fn golden_checksum_for_a_fixed_seed() {
    let world = generate(&settings(MapSize::Small), 2, 7);
    assert_eq!(world.checksum(), SEA_CHECKSUM);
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
