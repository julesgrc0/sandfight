mod support;

use sf_core::{Fx, IVec2};
use sf_game::tuning::{PLANE_MARGIN, TRANSPORT_CROSSING_TICKS};
use sf_game::{
    Buttons, Flyover, FlyoverKind, Game, GameSettings, MapSize, Motion, Phase, Unit, UnitControl,
    damage_units, step_unit,
};
use support::{calm_settings, flat_map, flat_map_of, held, idle, to_phase};

const WIDTH: i32 = 400;

fn flyover(from_left: bool) -> Flyover {
    Flyover {
        kind: FlyoverKind::Transport,
        started: 10,
        from_left,
        cargo: Vec::new(),
    }
}

fn crowded_settings() -> GameSettings {
    GameSettings {
        units_per_player: 4,
        ..calm_settings()
    }
}

fn dropping_game(settings: GameSettings, players: usize) -> Game {
    let mut game = Game::new(settings, players, &flat_map_of(MapSize::Small), 7);
    to_phase(&mut game, Phase::Drop);
    game.step(&idle());
    game
}

fn aboard_count(game: &Game) -> usize {
    game.units()
        .iter()
        .filter(|unit| unit.motion == Motion::Aboard)
        .count()
}

#[test]
fn flyover_center_crosses_the_whole_map() {
    let rightward = flyover(true);
    let leftward = flyover(false);
    let end = 10 + rightward.duration();
    assert_eq!(rightward.center_x(10, WIDTH), -PLANE_MARGIN);
    assert_eq!(rightward.center_x(end, WIDTH), WIDTH + PLANE_MARGIN);
    assert_eq!(leftward.center_x(10, WIDTH), WIDTH + PLANE_MARGIN);
    assert_eq!(leftward.center_x(end, WIDTH), -PLANE_MARGIN);
    assert_eq!(rightward.center_x(end + 500, WIDTH), WIDTH + PLANE_MARGIN);
    let mut previous_right = i32::MIN;
    let mut previous_left = i32::MAX;
    for tick in 10..=end {
        let right = rightward.center_x(tick, WIDTH);
        let left = leftward.center_x(tick, WIDTH);
        assert!(right >= previous_right);
        assert!(left <= previous_left);
        previous_right = right;
        previous_left = left;
    }
    assert!(!rightward.finished(end - 1));
    assert!(rightward.finished(end));
}

#[test]
fn transport_duration_matches_tuning() {
    assert_eq!(
        flyover(true).duration(),
        u64::from(TRANSPORT_CROSSING_TICKS)
    );
}

#[test]
fn transport_drops_every_unit_in_flight_order() {
    let mut game = dropping_game(crowded_settings(), 4);
    assert_eq!(game.units().len(), 16);
    assert_eq!(aboard_count(&game), 16);
    assert_eq!(game.flyovers().len(), 1);
    let planned: Vec<IVec2> = game.units().iter().map(|unit| unit.pos.floor()).collect();
    let mut expected: Vec<usize> = (0..16).collect();
    expected.sort_by_key(|&id| planned[id].x);
    let mut released_at = vec![None; 16];
    for _ in 0..1000 {
        for unit in game.units() {
            let id = usize::from(unit.id);
            if released_at[id].is_none() && unit.motion != Motion::Aboard {
                released_at[id] = Some(game.tick());
                assert_eq!(unit.motion, Motion::Parachute);
                assert_eq!(unit.pos.floor(), planned[id]);
            }
        }
        if released_at.iter().all(Option::is_some) {
            break;
        }
        game.step(&idle());
    }
    assert!(released_at.iter().all(Option::is_some));
    let ticks: Vec<u64> = expected
        .iter()
        .map(|&id| released_at[id].unwrap())
        .collect();
    assert!(ticks.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(ticks.first() < ticks.last());
}

#[test]
fn drop_phase_waits_for_the_transport() {
    let mut game = dropping_game(crowded_settings(), 2);
    for _ in 0..1200 {
        if aboard_count(&game) > 0 {
            assert_eq!(game.phase(), Phase::Drop);
        }
        if game.phase() != Phase::Drop {
            break;
        }
        game.step(&idle());
    }
    assert_ne!(game.phase(), Phase::Drop);
    assert_eq!(aboard_count(&game), 0);
}

#[test]
fn aboard_units_are_neither_simulated_nor_hurt() {
    let mut game = Game::new(crowded_settings(), 2, &flat_map(), 7);
    to_phase(&mut game, Phase::Drop);
    game.step(&idle());
    let world = game.world().clone();
    for _ in 0..3 {
        game.step(&held(Buttons::empty()));
        let bodies = world.bounds();
        assert_eq!(
            game.world()
                .count_in_rect(bodies, |material| material == sf_sim::Material::Body),
            0
        );
    }
    let mut units: Vec<Unit> = game.units().to_vec();
    let before = units.clone();
    let center = units[0].center();
    let outcome = damage_units(&mut units, center, 30, 80, Fx::from_int(3));
    assert!(outcome.hits.is_empty());
    for unit in &mut units {
        step_unit(unit, &world, UnitControl::default(), 5, true);
    }
    assert_eq!(units, before);
}

#[test]
fn drop_positions_are_unchanged() {
    let settings = GameSettings {
        units_per_player: 2,
        ..calm_settings()
    };
    let game = dropping_game(settings, 2);
    let xs: Vec<i32> = game.units().iter().map(|unit| unit.pos.floor().x).collect();
    assert_eq!(xs, vec![65, 206, 284, 101]);
    assert!(game.units().iter().all(|unit| unit.pos.floor().y == 0));
}
