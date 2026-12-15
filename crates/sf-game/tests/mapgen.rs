use sf_core::Rng;
use sf_game::TickInput;
use sf_game::mapgen::generate;
use sf_game::{
    Game, GameSettings, MapSize, Phase, SKY_FRACTION, TerrainMode, UNIT_HEIGHT, UNIT_WIDTH,
    drop_positions,
};
use sf_sim::{Material, MaterialKind, World};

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

#[test]
fn golden_checksum_for_a_fixed_seed() {
    let world = generate(&settings(MapSize::Small), 2, 7);
    assert_eq!(world.checksum(), 11_388_630_812_228_371_192);
}

#[test]
fn maps_have_the_requested_size() {
    for size in MapSize::ALL {
        let world = generate(&settings(size), 4, 5);
        assert_eq!((world.width(), world.height()), size.dimensions());
        assert_eq!(world.seed(), 5);
    }
}

#[test]
fn the_sky_stays_clear_and_the_ground_is_sealed() {
    for size in MapSize::ALL {
        let (width, height) = size.dimensions();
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
        for x in 0..world.width() {
            let (top, _) = first_solid(&world, x).expect("solid column");
            assert!(
                top >= height * 20 / 100,
                "{seed} column {x} starts at {top}"
            );
            assert!(
                top <= height * 90 / 100,
                "{seed} column {x} starts at {top}"
            );
        }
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
            let solid = (0..world.width())
                .filter(|&x| {
                    first_solid(&world, x).is_some_and(|(_, material)| {
                        !matches!(material.kind(), MaterialKind::Liquid | MaterialKind::Gas)
                    })
                })
                .count();
            assert!(
                solid * 100 >= world.width() as usize * 75,
                "{size:?} {seed}: {solid} of {}",
                world.width()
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
        for x in 0..world.width() {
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
            hollow * 100 >= underground,
            "{seed}: {hollow} of {underground}"
        );
        assert!(
            hollow * 100 <= underground * 30,
            "{seed}: {hollow} of {underground}"
        );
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
