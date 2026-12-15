mod support;

use sf_game::{Buttons, Game, GameEvent, Phase};
use support::{calm_settings, flat_map, held, idle, to_phase};

fn action_game() -> Game {
    let settings = sf_game::GameSettings {
        units_per_player: 1,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 3);
    to_phase(&mut game, Phase::Action);
    game
}

#[test]
fn forfeit_kills_units_and_ends_turn() {
    let mut game = action_game();
    let player = game.active_player().unwrap();
    game.drain_events();
    game.forfeit(player);
    assert!(
        game.units()
            .iter()
            .filter(|unit| unit.player == player)
            .all(|unit| !unit.alive && unit.hp == 0)
    );
    assert!(
        game.units()
            .iter()
            .filter(|unit| unit.player != player)
            .all(|unit| unit.alive)
    );
    let died = game
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, GameEvent::UnitDied { .. }))
        .count();
    assert_eq!(died, 1);
    game.step(&idle());
    assert_eq!(game.phase(), Phase::Resolve);
    to_phase(&mut game, Phase::RoundOver);
    let survivor = 1 - player;
    assert_eq!(game.scores()[usize::from(survivor)], 1);
}

#[test]
fn forfeit_of_a_waiting_player_keeps_the_turn() {
    let mut game = action_game();
    let waiting = 1 - game.active_player().unwrap();
    game.forfeit(waiting);
    game.step(&held(Buttons::RIGHT));
    assert_eq!(game.phase(), Phase::Action);
    assert!(
        game.units()
            .iter()
            .filter(|unit| unit.player == waiting)
            .all(|unit| !unit.alive)
    );
}

#[test]
fn forfeit_out_of_range_changes_nothing() {
    let mut game = action_game();
    let before = game.checksum();
    game.forfeit(9);
    assert_eq!(game.checksum(), before);
    assert!(game.units().iter().all(|unit| unit.alive));
}
