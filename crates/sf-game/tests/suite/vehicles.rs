use crate::support::turns::{bot_input, bots_of};
use crate::support::{calm_settings, fill, flat_map, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::tuning::MAX_VEHICLES;
use sf_game::{
    BotLevel, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, Phase, TickInput,
    VehicleMotion,
};
use sf_sim::{Material, World};

fn vehicle_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        vehicles: true,
        sudden_death_turn: None,
        ..calm_settings()
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn island_map() -> World {
    let mut world = World::new(480, 270, 11);
    fill(&mut world, IRect::new(0, 230, 479, 269), Material::Water);
    fill(&mut world, IRect::new(120, 200, 359, 269), Material::Rock);
    world
}

fn next_turn(game: &mut Game) -> Vec<GameEvent> {
    let turn = game.turns_played();
    let mut events = game.drain_events();
    game.step(&command(Command::SkipTurn));
    for _ in 0..5000 {
        events.extend(game.drain_events());
        if game.turns_played() > turn && game.phase() == Phase::Action {
            return events;
        }
        game.step(&idle());
    }
    panic!("the next turn never came");
}

#[test]
fn nothing_is_dropped_without_the_option() {
    let mut game = Game::new(GameSettings::default(), 2, &flat_map(), 7);
    let mut bots = bots_of(&[BotLevel::Moyen, BotLevel::Moyen], 3);
    let mut sums = Vec::new();
    for tick in 0..4000 {
        let input = bot_input(&mut bots, &game);
        game.step(&input);
        assert!(game.vehicles().is_empty());
        if tick % 800 == 799 {
            sums.push(game.checksum());
        }
    }
    assert!(game.turns_played() >= 5);
    assert_eq!(
        sums,
        [
            10654725876892688430,
            10386408530867961115,
            11375066628640095328,
            17658888583501353102,
            14407431001715335895,
        ]
    );
}

#[test]
fn the_hauler_drops_a_vehicle_on_land() {
    for seed in 0..4 {
        let spawns = [IVec2 { x: 150, y: 0 }, IVec2 { x: 330, y: 0 }];
        let mut game = Game::with_spawns(vehicle_settings(), 2, &island_map(), seed, &spawns);
        to_phase(&mut game, Phase::Action);
        let mut dropped = 0;
        for _ in 0..60 {
            let events = next_turn(&mut game);
            dropped += events
                .iter()
                .filter(|event| matches!(event, GameEvent::VehicleDropped { .. }))
                .count();
            assert!(game.vehicles().len() <= MAX_VEHICLES);
        }
        assert_eq!(dropped, MAX_VEHICLES, "seed {seed}");
        assert!(step_until(&mut game, 2000, |game| game
            .vehicles()
            .iter()
            .all(|vehicle| vehicle.motion == VehicleMotion::Grounded)));
        for vehicle in game.vehicles() {
            let rect = vehicle.rect();
            assert_eq!(rect.max_y, 199, "seed {seed}");
            assert!(rect.max_x >= 120 && rect.min_x <= 359, "seed {seed}");
        }
    }
}

#[test]
fn nothing_is_dropped_underground() {
    let settings = GameSettings {
        terrain: sf_game::TerrainMode::Generated,
        map: sf_game::MapOptions {
            landform: sf_game::Landform::Cavern,
            ..sf_game::MapOptions::default()
        },
        ..vehicle_settings()
    };
    let (map, _) = sf_game::mapgen::generate_scene(&settings, 2, 3);
    let mut game = Game::new(settings, 2, &map, 3);
    to_phase(&mut game, Phase::Action);
    for _ in 0..30 {
        let events = next_turn(&mut game);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::VehicleDropped { .. }))
        );
    }
}
