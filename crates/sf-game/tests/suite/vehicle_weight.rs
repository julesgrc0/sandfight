use crate::support::{fill, flat_map, held};
use crate::vehicles::{duel, parked, vehicle, vehicle_settings};
use sf_core::{Fx, IRect};
use sf_game::tuning::{HELICOPTER_MAX_X, HELICOPTER_MAX_Y};
use sf_game::{Buttons, Facing, Game, VehicleKind, VehicleMotion};
use sf_sim::{Material, World};

fn aboard(map: &World, kind: VehicleKind) -> (Game, u8) {
    let mut game = duel(vehicle_settings(), map, [200, 420]);
    let id = parked(&mut game, kind, 212);
    game.step(&held(Buttons::BACKFLIP));
    game.step(&held(Buttons::empty()));
    assert_eq!(vehicle(&game, id).driver, Some(0));
    (game, id)
}

fn speeds(game: &mut Game, id: u8, buttons: Buttons, ticks: u32) -> Vec<Fx> {
    (0..ticks)
        .map(|_| {
            game.step(&held(buttons));
            vehicle(game, id).vel.x
        })
        .collect()
}

#[test]
fn a_tank_starts_and_stops_softly() {
    for (kind, top) in [
        (VehicleKind::Tank, Fx::from_ratio(1, 3)),
        (VehicleKind::Borer, Fx::from_ratio(1, 4)),
    ] {
        let (mut game, id) = aboard(&flat_map(), kind);
        let start = speeds(&mut game, id, Buttons::RIGHT, 60);
        assert!(start.windows(2).all(|pair| pair[0] <= pair[1]), "{kind:?}");
        let full = start.iter().position(|&speed| speed == top).expect("full") + 1;
        assert!((30..=50).contains(&full), "{kind:?} {full}");
        let stop = speeds(&mut game, id, Buttons::empty(), 60);
        assert!(stop.windows(2).all(|pair| pair[0] >= pair[1]), "{kind:?}");
        let still = stop
            .iter()
            .position(|&speed| speed == Fx::ZERO)
            .expect("still")
            + 1;
        assert!((12..=28).contains(&still), "{kind:?} {still}");
        let all: Vec<Fx> = start.iter().chain(&stop).copied().collect();
        assert!(
            all.windows(2)
                .all(|pair| (pair[1] - pair[0]).abs() <= Fx::from_ratio(1, 16)),
            "{kind:?}"
        );
    }
}

#[test]
fn a_tank_brakes_before_it_turns_round() {
    let (mut game, id) = aboard(&flat_map(), VehicleKind::Tank);
    speeds(&mut game, id, Buttons::RIGHT, 60);
    let mut braking = 0;
    loop {
        game.step(&held(Buttons::LEFT));
        let tank = vehicle(&game, id);
        if tank.vel.x <= Fx::ZERO {
            break;
        }
        assert_eq!(tank.facing, Facing::Right);
        braking += 1;
        assert!(braking < 60);
    }
    assert!(braking >= 10, "{braking}");
    speeds(&mut game, id, Buttons::LEFT, 2);
    assert_eq!(vehicle(&game, id).facing, Facing::Left);
    assert!(vehicle(&game, id).vel.x < Fx::ZERO);
}

#[test]
fn a_climb_costs_speed() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(262, 197, 479, 199), Material::Rock);
    let (mut game, id) = aboard(&map, VehicleKind::Tank);
    let climbing = speeds(&mut game, id, Buttons::RIGHT, 120);
    let slowest = climbing
        .windows(2)
        .map(|pair| pair[0] - pair[1])
        .max()
        .expect("speeds");
    assert!(slowest > Fx::from_ratio(1, 12), "{slowest:?}");
    assert_eq!(vehicle(&game, id).rect().max_y, 196);
    assert_eq!(climbing.last(), Some(&Fx::from_ratio(1, 3)));
}

#[test]
fn a_slope_down_keeps_the_tank_on_the_ground() {
    let mut map = flat_map();
    for step in 0..40 {
        fill(
            &mut map,
            IRect::new(250 + step, 200, 479, 200 + step),
            Material::Empty,
        );
    }
    let (mut game, id) = aboard(&map, VehicleKind::Tank);
    let mut fastest = Fx::ZERO;
    for _ in 0..600 {
        if vehicle(&game, id).rect().max_y >= 239 {
            break;
        }
        game.step(&held(Buttons::RIGHT));
        assert_eq!(vehicle(&game, id).motion, VehicleMotion::Grounded);
        fastest = fastest.max(vehicle(&game, id).vel.x);
    }
    let top = Fx::from_ratio(1, 3);
    assert!(fastest > top, "{fastest:?}");
    assert!(fastest <= top * Fx::from_ratio(115, 100), "{fastest:?}");
    assert_eq!(vehicle(&game, id).rect().max_y, 239);
}

#[test]
fn a_helicopter_never_passes_its_top_speed() {
    let (mut game, id) = aboard(&flat_map(), VehicleKind::Helicopter);
    let course = [
        Buttons::UP | Buttons::RIGHT,
        Buttons::LEFT,
        Buttons::DOWN,
        Buttons::UP | Buttons::LEFT,
        Buttons::empty(),
    ];
    let mut across = Vec::new();
    for buttons in course {
        for _ in 0..90 {
            game.step(&held(buttons));
            let vel = vehicle(&game, id).vel;
            assert!(vel.x.abs() <= HELICOPTER_MAX_X && vel.y.abs() <= HELICOPTER_MAX_Y);
            across.push(vel.x);
        }
    }
    let full = across
        .iter()
        .position(|&speed| speed == HELICOPTER_MAX_X)
        .expect("full")
        + 1;
    assert!((40..=50).contains(&full), "{full}");
}

#[test]
fn a_drive_replays_the_same_through_a_save() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(262, 197, 479, 199), Material::Rock);
    let course = [
        Buttons::RIGHT,
        Buttons::LEFT,
        Buttons::empty(),
        Buttons::RIGHT,
    ];
    for kind in [VehicleKind::Tank, VehicleKind::Borer] {
        let (mut game, id) = aboard(&map, kind);
        let (mut twin, _) = aboard(&map, kind);
        speeds(&mut game, id, Buttons::RIGHT, 17);
        speeds(&mut twin, id, Buttons::RIGHT, 17);
        let mut loaded = Game::load(&game.save()).expect("load");
        for buttons in course {
            for side in [&mut game, &mut twin, &mut loaded] {
                speeds(side, id, buttons, 23);
            }
            assert_eq!(game.checksum(), twin.checksum());
            assert_eq!(game.checksum(), loaded.checksum());
        }
    }
}
