use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::{Buttons, TickInput};
use crate::settings::{CrateRate, GameSettings};
use crate::tuning::{TANK_HEIGHT, TANK_WIDTH};
use crate::vehicle::{VehicleKind, VehicleMotion};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

const GROUND: i32 = 200;
const LEFT_EDGE: i32 = 212;

fn held(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn steer(game: &mut Game, buttons: Buttons, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&held(buttons));
        events.extend(game.drain_events());
    }
    events
}

fn aboard() -> Game {
    let mut map = World::new(480, 270, 11);
    for y in GROUND..270 {
        for x in 0..480 {
            map.place(x, y, Material::Rock);
        }
    }
    let settings = GameSettings {
        units_per_player: 1,
        wind: false,
        crates: CrateRate::Off,
        ..GameSettings::default()
    };
    let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 420, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
    for _ in 0..5000 {
        if game.phase == Phase::Action && game.active_unit == Some(0) {
            break;
        }
        if game.phase == Phase::Action {
            game.enter_resolve();
        }
        game.step(&TickInput::default());
    }
    let top = GROUND - TANK_HEIGHT;
    game.spawn_vehicle(
        VehicleKind::Tank,
        IVec2 {
            x: LEFT_EDGE,
            y: top,
        },
    );
    steer(&mut game, Buttons::empty(), 3);
    steer(&mut game, Buttons::BACKFLIP, 1);
    steer(&mut game, Buttons::empty(), 1);
    assert_eq!(game.vehicles[0].driver, Some(0));
    assert_eq!(game.vehicles[0].motion, VehicleMotion::Grounded);
    game
}

fn wall(game: &mut Game, rect: IRect) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            game.world.place(x, y, Material::Rock);
        }
    }
}

fn beside(game: &mut Game, height: i32) {
    let right = LEFT_EDGE + TANK_WIDTH;
    wall(
        game,
        IRect::new(LEFT_EDGE - 14, GROUND - height, LEFT_EDGE - 1, GROUND - 1),
    );
    wall(
        game,
        IRect::new(right, GROUND - height, right + 13, GROUND - 1),
    );
}

fn pilot(game: &Game) -> IRect {
    game.units[0].rect()
}

#[test]
fn a_driver_between_walls_climbs_out() {
    let mut game = aboard();
    beside(&mut game, 60);
    let events = steer(&mut game, Buttons::BACKFLIP, 1);
    assert!(events.contains(&GameEvent::VehicleLeft {
        vehicle: 0,
        unit: 0
    }));
    assert!(pilot(&game).max_y < game.vehicles[0].rect().min_y);
}

#[test]
fn a_driver_climbs_onto_a_low_wall() {
    let mut game = aboard();
    beside(&mut game, 5);
    steer(&mut game, Buttons::BACKFLIP, 1);
    assert_eq!(game.vehicles[0].driver, None);
    assert!(pilot(&game).max_x < LEFT_EDGE);
    assert_eq!(pilot(&game).max_y, GROUND - 6);
}

#[test]
fn a_blocked_hatch_says_so() {
    let mut game = aboard();
    beside(&mut game, 60);
    let roof = GROUND - TANK_HEIGHT - 1;
    wall(
        &mut game,
        IRect::new(LEFT_EDGE, roof - 5, LEFT_EDGE + TANK_WIDTH - 1, roof),
    );
    let blocked = GameEvent::HatchBlocked {
        vehicle: 0,
        unit: 0,
    };
    let events = steer(&mut game, Buttons::BACKFLIP, 20);
    assert_eq!(events.iter().filter(|&event| *event == blocked).count(), 1);
    assert_eq!(game.vehicles[0].driver, Some(0));
    assert!(!game.vehicles[0].leaving);
    assert!(game.hatch_stuck(0));
    steer(&mut game, Buttons::empty(), 5);
    let events = steer(&mut game, Buttons::BACKFLIP, 1);
    assert!(events.contains(&blocked));
}

fn soaked(material: Material) -> Vec<GameEvent> {
    let mut game = aboard();
    let top = GROUND - TANK_HEIGHT;
    for y in top - 16..GROUND {
        for x in LEFT_EDGE - 14..LEFT_EDGE + TANK_WIDTH + 14 {
            let hull = (LEFT_EDGE..LEFT_EDGE + TANK_WIDTH).contains(&x) && y >= top;
            if !hull {
                game.world.place(x, y, material);
            }
        }
    }
    let events = steer(&mut game, Buttons::BACKFLIP, 1);
    assert_eq!(game.vehicles[0].driver, Some(0), "{material:?}");
    events
}

#[test]
fn nobody_steps_out_into_lava() {
    assert!(soaked(Material::Lava).contains(&GameEvent::HatchBlocked {
        vehicle: 0,
        unit: 0
    }));
}

#[test]
fn nobody_steps_out_into_fire() {
    assert!(soaked(Material::Fire).contains(&GameEvent::HatchBlocked {
        vehicle: 0,
        unit: 0
    }));
}

#[test]
fn nobody_steps_out_into_acid() {
    assert!(soaked(Material::Acid).contains(&GameEvent::HatchBlocked {
        vehicle: 0,
        unit: 0
    }));
}

#[test]
fn a_dry_place_comes_before_water() {
    let mut game = aboard();
    let right = LEFT_EDGE + TANK_WIDTH;
    for y in GROUND - 20..GROUND {
        for x in LEFT_EDGE - 14..LEFT_EDGE {
            game.world.place(x, y, Material::Water);
        }
    }
    steer(&mut game, Buttons::BACKFLIP, 1);
    assert_eq!(game.vehicles[0].driver, None);
    assert!(pilot(&game).min_x >= right);
}
