use crate::support::{fill, flat_map, held, idle};
use crate::vehicles::{duel, parked, unit_of, vehicle, vehicle_settings};
use sf_core::{IRect, IVec2};
use sf_game::tuning::FLIGHT_TICKS;
use sf_game::{Buttons, Game, GameEvent, Motion, Phase, VehicleKind, VehicleMotion};
use sf_sim::{Material, World};

const PRESSES: [u32; 3] = [1, 5, 20];

type Scene = fn() -> (Game, u8);

fn steer(game: &mut Game, buttons: Buttons, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&held(buttons));
        events.extend(game.drain_events());
    }
    events
}

fn count(events: &[GameEvent], wanted: fn(&GameEvent) -> bool) -> usize {
    events.iter().filter(|event| wanted(event)).count()
}

fn left(events: &[GameEvent]) -> usize {
    count(events, |event| {
        matches!(event, GameEvent::VehicleLeft { .. })
    })
}

fn entered(events: &[GameEvent]) -> usize {
    count(events, |event| {
        matches!(event, GameEvent::VehicleEntered { .. })
    })
}

fn press(game: &mut Game, ticks: u32, along: Buttons) -> Vec<GameEvent> {
    let mut events = steer(game, along | Buttons::BACKFLIP, ticks);
    for _ in 0..1500 {
        if left(&events) > 0 {
            break;
        }
        events.extend(steer(game, along, 1));
    }
    events
}

fn aboard(map: &World, kind: VehicleKind) -> (Game, u8) {
    let mut game = duel(vehicle_settings(), map, [200, 420]);
    let id = parked(&mut game, kind, 212);
    steer(&mut game, Buttons::BACKFLIP, 1);
    steer(&mut game, Buttons::empty(), 1);
    assert_eq!(unit_of(&game, 0).motion, Motion::Driving);
    (game, id)
}

fn cliff() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(262, 200, 479, 261), Material::Empty);
    map
}

fn harbour() -> World {
    let mut map = World::new(480, 270, 11);
    fill(&mut map, IRect::new(0, 250, 479, 269), Material::Rock);
    fill(&mut map, IRect::new(0, 200, 99, 249), Material::Rock);
    fill(&mut map, IRect::new(100, 210, 479, 249), Material::Water);
    map
}

fn moored() -> (Game, u8) {
    let mut game = duel(vehicle_settings(), &harbour(), [92, 60]);
    let id = game
        .spawn_vehicle(VehicleKind::Submarine, IVec2 { x: 100, y: 196 })
        .expect("submarine");
    for _ in 0..120 {
        game.step(&idle());
    }
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Grounded);
    game.drain_events();
    (game, id)
}

fn diving() -> (Game, u8) {
    let (mut game, id) = moored();
    steer(&mut game, Buttons::BACKFLIP, 1);
    steer(&mut game, Buttons::empty(), 30);
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Flying);
    (game, id)
}

fn airborne() -> (Game, u8) {
    let (mut game, id) = aboard(&flat_map(), VehicleKind::Helicopter);
    steer(&mut game, Buttons::UP, 60);
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Flying);
    (game, id)
}

fn wait_for_the_next_turn(game: &mut Game) {
    let turn = game.turns_played();
    for _ in 0..FLIGHT_TICKS + 8000 {
        if game.turns_played() > turn
            && game.active_unit() == Some(0)
            && game.phase() == Phase::Action
        {
            return;
        }
        game.step(&idle());
    }
    panic!("the turn never came back");
}

fn landed_with_pilot() -> (Game, u8) {
    let (mut game, id) = airborne();
    wait_for_the_next_turn(&mut game);
    game.drain_events();
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Grounded);
    assert_eq!(vehicle(&game, id).driver, Some(0));
    (game, id)
}

fn falling(kind: VehicleKind) -> (Game, u8) {
    let (mut game, id) = aboard(&cliff(), kind);
    for _ in 0..400 {
        if vehicle(&game, id).motion == VehicleMotion::Falling {
            game.drain_events();
            return (game, id);
        }
        steer(&mut game, Buttons::RIGHT, 1);
    }
    panic!("never fell");
}

fn rolling(kind: VehicleKind) -> (Game, u8) {
    let (mut game, id) = aboard(&flat_map(), kind);
    steer(&mut game, Buttons::RIGHT, 40);
    (game, id)
}

#[test]
fn one_press_leaves_every_vehicle() {
    let empty = Buttons::empty();
    let cases: [(&str, Scene, Buttons); 10] = [
        (
            "tank still",
            || aboard(&flat_map(), VehicleKind::Tank),
            empty,
        ),
        (
            "tank rolling",
            || rolling(VehicleKind::Tank),
            Buttons::RIGHT,
        ),
        ("tank falling", || falling(VehicleKind::Tank), empty),
        (
            "borer still",
            || aboard(&flat_map(), VehicleKind::Borer),
            empty,
        ),
        (
            "borer rolling",
            || rolling(VehicleKind::Borer),
            Buttons::RIGHT,
        ),
        ("borer falling", || falling(VehicleKind::Borer), empty),
        ("helicopter still", landed_with_pilot, empty),
        ("helicopter flying", airborne, empty),
        ("submarine still", moored_aboard, empty),
        ("submarine diving", diving, empty),
    ];
    for (name, scene, along) in cases {
        for ticks in PRESSES {
            let (mut game, id) = scene();
            let events = press(&mut game, ticks, along);
            assert_eq!(left(&events), 1, "{name} {ticks}");
            assert_eq!(vehicle(&game, id).driver, None, "{name} {ticks}");
            assert_ne!(unit_of(&game, 0).motion, Motion::Driving, "{name} {ticks}");
        }
    }
}

fn moored_aboard() -> (Game, u8) {
    let (mut game, id) = diving();
    wait_for_the_next_turn(&mut game);
    game.drain_events();
    assert_eq!(vehicle(&game, id).motion, VehicleMotion::Grounded);
    assert_eq!(vehicle(&game, id).driver, Some(0));
    (game, id)
}

#[test]
fn one_press_leaves_a_tank_going_downhill() {
    let mut map = flat_map();
    for step in 0..40 {
        fill(
            &mut map,
            IRect::new(250 + step, 200, 479, 200 + step),
            Material::Empty,
        );
    }
    let (mut game, id) = aboard(&map, VehicleKind::Tank);
    let mut tried = 0;
    for _ in 0..600 {
        let bottom = vehicle(&game, id).rect().max_y;
        if bottom >= 239 {
            break;
        }
        if bottom > 199 {
            let mut copy = game.clone();
            let mut events = steer(&mut copy, Buttons::RIGHT | Buttons::BACKFLIP, 1);
            events.extend(steer(&mut copy, Buttons::RIGHT, 9));
            assert_eq!(left(&events), 1, "row {bottom}");
            tried += 1;
        }
        steer(&mut game, Buttons::RIGHT, 1);
    }
    assert!(tried >= 40, "{tried}");
}

#[test]
fn a_held_button_never_boards_again() {
    let (mut game, id) = aboard(&flat_map(), VehicleKind::Tank);
    let events = steer(&mut game, Buttons::BACKFLIP, 200);
    assert_eq!((left(&events), entered(&events)), (1, 0));
    assert_eq!(vehicle(&game, id).driver, None);
}

#[test]
fn a_pending_exit_survives_a_save() {
    let (mut game, id) = airborne();
    steer(&mut game, Buttons::BACKFLIP, 1);
    assert!(vehicle(&game, id).leaving);
    let mut loaded = Game::load(&game.save()).expect("load");
    assert_eq!(loaded.checksum(), game.checksum());
    assert_eq!(loaded.vehicles(), game.vehicles());
    for side in [&mut game, &mut loaded] {
        let events = press(side, 0, Buttons::empty());
        assert_eq!(left(&events), 1);
    }
    assert_eq!(loaded.checksum(), game.checksum());
    assert!(!vehicle(&game, id).leaving);
}

#[test]
fn a_flight_that_times_out_keeps_its_pilot() {
    let (game, id) = landed_with_pilot();
    assert!(!vehicle(&game, id).leaving);
}
