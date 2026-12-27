use sf_core::IVec2;
use sf_game::{Buttons, FlyoverKind, Game, GameSettings, TickInput, VehicleKind};
use sf_sim::{Cell, Material, World};

pub fn arena() -> World {
    let mut world = World::new(160, 90, 1);
    for y in 70..90 {
        for x in 0..160 {
            world.set(x, y, Cell::spawn(Material::Rock, x, y, 0));
        }
    }
    world
}

pub fn game_in_turn_intro() -> Game {
    let mut game = spawned_game();
    step_to(&mut game, |game| {
        game.active_unit().is_some() && game.phase() == sf_game::Phase::TurnIntro
    });
    game
}

fn spawned_game() -> Game {
    Game::with_spawns(
        GameSettings::default(),
        2,
        &arena(),
        1,
        &[
            IVec2 { x: 30, y: 60 },
            IVec2 { x: 50, y: 60 },
            IVec2 { x: 100, y: 60 },
            IVec2 { x: 120, y: 60 },
        ],
    )
}

pub fn game_in_action() -> Game {
    let mut game = spawned_game();
    let idle = TickInput::default();
    for _ in 0..5000 {
        if game.active_unit().is_some() && game.phase() == sf_game::Phase::Action {
            break;
        }
        game.step(&idle);
    }
    game
}

fn skip_action(game: &mut Game) {
    game.step(&TickInput::default());
    game.step(&TickInput {
        buttons: sf_game::Buttons::empty(),
        commands: vec![sf_game::Command::SkipTurn],
    });
}

fn step_to(game: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(game) {
            return;
        }
        game.step(&TickInput::default());
    }
    panic!("never reached: {:?}", game.phase());
}

pub fn game_in_first_future() -> Game {
    let mut game = game_in_action();
    game.step(&TickInput {
        buttons: sf_game::Buttons::empty(),
        commands: vec![sf_game::Command::SelectWeapon(
            sf_game::WeaponKind::TimePill,
        )],
    });
    game.step(&TickInput {
        buttons: sf_game::Buttons::FIRE,
        commands: Vec::new(),
    });
    assert!(game.time_split().is_some());
    game
}

pub fn game_in_second_future() -> Game {
    let mut game = game_in_first_future();
    skip_action(&mut game);
    step_to(&mut game, |game| {
        game.phase() == sf_game::Phase::Action
            && game
                .time_split()
                .is_some_and(|split| split.stage == sf_game::TimeStage::Second)
    });
    game
}

pub fn game_in_time_choice() -> Game {
    let mut game = game_in_second_future();
    skip_action(&mut game);
    step_to(&mut game, |game| game.phase() == sf_game::Phase::TimeChoice);
    game
}

pub fn park_beside_active(game: &mut Game, kind: VehicleKind) {
    let unit = game.active_unit().expect("active unit");
    let rect = game.units()[usize::from(unit)].rect();
    let (width, height) = kind.size();
    let x = if rect.max_x + 3 + width < game.world().width() {
        rect.max_x + 3
    } else {
        rect.min_x - 3 - width
    };
    game.spawn_vehicle(
        kind,
        IVec2 {
            x,
            y: rect.max_y + 1 - height,
        },
    )
    .expect("room for the vehicle");
    for _ in 0..120 {
        game.step(&TickInput::default());
        if game.vehicle_in_reach(unit).is_some() {
            return;
        }
    }
    panic!("the vehicle never landed in reach");
}

pub fn press(game: &mut Game, buttons: Buttons) {
    game.step(&TickInput {
        buttons,
        commands: Vec::new(),
    });
    game.step(&TickInput::default());
}

pub fn game_with_a_hauler() -> Game {
    let settings = GameSettings {
        vehicles: true,
        ..GameSettings::default()
    };
    let mut game = Game::new(settings, 2, &arena(), 1);
    for _ in 0..40_000 {
        if game
            .flyovers()
            .iter()
            .any(|flyover| flyover.kind == FlyoverKind::Hauler)
        {
            return game;
        }
        if game.phase() == sf_game::Phase::Action {
            skip_action(&mut game);
        } else {
            game.step(&TickInput::default());
        }
    }
    panic!("no hauler ever flew");
}
