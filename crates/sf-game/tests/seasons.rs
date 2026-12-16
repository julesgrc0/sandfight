use sf_game::mapgen::generate;
use sf_game::{
    Buttons, Command, Game, GameEvent, GameSettings, MapSize, Phase, SEASON_TURNS, Season,
    SeasonMode, TerrainMode, TickInput,
};
use sf_sim::Material;
use sf_sim::World;
use sf_sim::scenes::busy_scene;
use std::time::Instant;

fn flat_map_of(size: MapSize) -> World {
    let (width, height) = size.dimensions();
    let mut world = World::new(width, height, 11);
    for y in height - 70..height {
        for x in 0..width {
            world.place(x, y, Material::Rock);
        }
    }
    world
}

fn idle() -> TickInput {
    TickInput::default()
}

fn seasonal(mode: SeasonMode) -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        seasons: mode,
        wind: false,
        units_per_player: 1,
        sudden_death_turn: None,
        ..GameSettings::default()
    }
}

fn skipping_input(game: &Game) -> TickInput {
    if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SkipTurn],
        }
    } else {
        idle()
    }
}

fn seasons_over_turns(mode: SeasonMode, turns: usize) -> Vec<(usize, Season)> {
    let mut game = Game::new(seasonal(mode), 2, &flat_map_of(MapSize::Small), 7);
    let mut turn = 0;
    let mut changes = Vec::new();
    for _ in 0..60_000 {
        game.step(&skipping_input(&game));
        for event in game.drain_events() {
            match event {
                GameEvent::TurnStarted { .. } => turn += 1,
                GameEvent::SeasonChanged { season } => changes.push((turn, season)),
                _ => {}
            }
        }
        if turn >= turns {
            break;
        }
    }
    changes
}

#[test]
fn auto_seasons_advance_every_few_turns_and_loop() {
    let turns = SEASON_TURNS as usize;
    let changes = seasons_over_turns(SeasonMode::Auto, turns * 4 + 1);
    assert_eq!(
        changes,
        vec![
            (0, Season::Printemps),
            (turns, Season::Ete),
            (turns * 2, Season::Automne),
            (turns * 3, Season::Hiver),
            (turns * 4, Season::Printemps),
        ]
    );
}

#[test]
fn fixed_season_never_changes() {
    let changes = seasons_over_turns(SeasonMode::Fixed(Season::Hiver), 10);
    assert_eq!(changes, vec![(0, Season::Hiver)]);
}

#[test]
fn disabled_seasons_emit_nothing() {
    assert!(seasons_over_turns(SeasonMode::Off, 6).is_empty());
}

#[test]
fn drawn_terrain_forces_seasons_off() {
    let settings = GameSettings {
        terrain: TerrainMode::Drawn,
        seasons: SeasonMode::Auto,
        ..GameSettings::default()
    };
    assert_eq!(settings.sanitized().seasons, SeasonMode::Off);
    let game = Game::new(settings, 2, &flat_map_of(MapSize::Small), 1);
    assert_eq!(game.settings().seasons, SeasonMode::Off);
    assert_eq!(game.season(), None);
}

#[test]
fn generated_terrain_keeps_the_chosen_seasons() {
    let settings = seasonal(SeasonMode::Fixed(Season::Ete));
    assert_eq!(settings.sanitized().seasons, SeasonMode::Fixed(Season::Ete));
}

#[test]
fn default_settings_have_no_seasons() {
    assert_eq!(GameSettings::default().seasons, SeasonMode::Off);
}

#[test]
fn winter_freezes_a_pond_during_a_real_game() {
    let mut world = flat_map_of(MapSize::Small);
    let top = world.height() - 71;
    for x in 0..world.width() {
        world.place(x, top, Material::Water);
    }
    let width = world.width() as usize;
    let mut game = Game::new(seasonal(SeasonMode::Fixed(Season::Hiver)), 2, &world, 3);
    for _ in 0..8000 {
        game.step(&idle());
    }
    assert!(game.world().count(Material::Ice) > width / 2);
}

fn resting_snow(game: &Game) -> usize {
    let world = game.world();
    let mut count = 0;
    for x in 0..world.width() {
        for y in 1..world.height() - 1 {
            if world.material(x, y) == Material::Snow && world.material(x, y + 1) != Material::Empty
            {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn winter_lays_a_visible_snow_cover_in_thirty_seconds() {
    let settings = GameSettings {
        map_size: MapSize::Medium,
        ..seasonal(SeasonMode::Fixed(Season::Hiver))
    };
    let world = generate(&settings.sanitized(), 2, 4);
    let mut game = Game::new(settings, 2, &world, 4);
    for _ in 0..1800 {
        game.step(&skipping_input(&game));
    }
    println!("resting snow: {}", resting_snow(&game));
    assert!(resting_snow(&game) >= MIN_SNOW_AFTER_THIRTY_SECONDS);
}

const MIN_SNOW_AFTER_THIRTY_SECONDS: usize = 200;

fn played_hash(seed: u64) -> u64 {
    let settings = seasonal(SeasonMode::Auto);
    let world = generate(&settings.sanitized(), 2, seed);
    let mut game = Game::new(settings, 2, &world, seed);
    for _ in 0..2000 {
        game.step(&skipping_input(&game));
    }
    game.checksum()
}

#[test]
fn identical_games_with_auto_seasons_hash_the_same() {
    assert_eq!(played_hash(5), played_hash(5));
    assert_ne!(played_hash(5), played_hash(6));
}

#[test]
fn season_state_survives_save_and_load() {
    let settings = seasonal(SeasonMode::Auto);
    let world = generate(&settings.sanitized(), 2, 9);
    let mut game = Game::new(settings, 2, &world, 9);
    for _ in 0..1500 {
        game.step(&skipping_input(&game));
    }
    let loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.season(), game.season());
    assert_eq!(loaded.checksum(), game.checksum());
}

fn step_seconds(mode: SeasonMode) -> f64 {
    let settings = GameSettings {
        map_size: MapSize::Huge,
        ..seasonal(mode)
    };
    let world = busy_scene(3);
    let mut game = Game::new(settings, 2, &world, 3);
    for _ in 0..600 {
        game.step(&idle());
    }
    let started = Instant::now();
    for _ in 0..1500 {
        game.step(&idle());
    }
    started.elapsed().as_secs_f64()
}

fn best_of_three(mode: SeasonMode) -> f64 {
    (0..3).map(|_| step_seconds(mode)).fold(f64::MAX, f64::min)
}

#[test]
#[ignore]
fn seasons_cost_on_a_huge_map() {
    let off = best_of_three(SeasonMode::Off);
    for mode in [
        SeasonMode::Auto,
        SeasonMode::Fixed(Season::Hiver),
        SeasonMode::Fixed(Season::Printemps),
    ] {
        let with = best_of_three(mode);
        println!(
            "{mode:?}: {with:.3}s against {off:.3}s without ({:+.2} %, {:+.2} us per step)",
            (with / off - 1.0) * 100.0,
            (with - off) * 1e6 / 1500.0
        );
    }
}
