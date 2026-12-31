use crate::support::turns::{ammo_of, bot_input, bots_of, reference_bots_of};
use crate::support::{calm_settings, fill, flat_map, flat_map_of, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::mapgen::generate;
use sf_game::tuning::UNIT_WIDTH;
use sf_game::{
    Bot, BotLevel, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, MapSize, Motion,
    Phase, TerrainMode, TickInput, VehicleKind, VehicleMotion, WeaponKind,
};
use sf_sim::{Material, World};

const GROUND: i32 = 200;

fn pilot_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        sudden_death_turn: None,
        ammo: ammo_of(&[(WeaponKind::Fist, -1)]),
        ..calm_settings()
    }
}

fn skip() -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SkipTurn],
    }
}

fn turn_of(game: &mut Game, unit: u8) {
    for _ in 0..5000 {
        if game.phase() == Phase::Action {
            if game.active_unit() == Some(unit) {
                game.drain_events();
                return;
            }
            game.step(&skip());
        } else {
            game.step(&idle());
        }
    }
    panic!("unit {unit} never played");
}

fn field(map: &World, per_player: u8, xs: &[i32]) -> Game {
    let settings = GameSettings {
        units_per_player: per_player,
        ..pilot_settings()
    };
    let spawns: Vec<IVec2> = xs.iter().map(|&x| IVec2 { x, y: 0 }).collect();
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    turn_of(&mut game, 0);
    game
}

fn parked(game: &mut Game, kind: VehicleKind, x: i32) -> u8 {
    let top = GROUND - kind.size().1;
    let id = game
        .spawn_vehicle(kind, IVec2 { x, y: top })
        .expect("vehicle");
    for _ in 0..3 {
        game.step(&idle());
    }
    game.drain_events();
    id
}

fn island_map() -> World {
    let mut world = World::new(480, 270, 11);
    fill(&mut world, IRect::new(0, 230, 479, 269), Material::Water);
    fill(
        &mut world,
        IRect::new(120, GROUND, 359, 269),
        Material::Rock,
    );
    world
}

fn play_turn(game: &mut Game, bots: &mut [Bot]) -> Vec<GameEvent> {
    let turn = game.turns_played();
    let mut events = Vec::new();
    for _ in 0..20_000 {
        let landed = game
            .vehicles()
            .iter()
            .all(|vehicle| vehicle.motion == VehicleMotion::Grounded);
        let round_won = matches!(game.phase(), Phase::RoundOver | Phase::MatchOver);
        if game.turns_played() != turn || round_won && landed {
            return events;
        }
        let input = bot_input(bots, game);
        game.step(&input);
        events.extend(game.drain_events());
    }
    panic!("turn never ended");
}

fn entered(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::VehicleEntered { .. }))
}

fn left(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::VehicleLeft { .. }))
}

fn fired(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::VehicleFired { .. }))
        .count()
}

fn hp(game: &Game, unit: u8) -> i32 {
    game.units()[usize::from(unit)].hp
}

#[test]
fn a_bot_fires_the_tank_at_an_enemy() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut game = field(&flat_map(), 1, &[100, 400]);
        parked(&mut game, VehicleKind::Tank, 112);
        let mut bots = bots_of(&[level, level], 5);
        let events = play_turn(&mut game, &mut bots);
        assert!(entered(&events), "{level:?}");
        assert_eq!(fired(&events), 1, "{level:?}");
        assert!(hp(&game, 1) < 100, "{level:?}");
        assert_eq!(hp(&game, 0), 100, "{level:?}");
        turn_of(&mut game, 0);
        let before = hp(&game, 1);
        let events = play_turn(&mut game, &mut bots);
        assert_eq!(fired(&events), 1, "{level:?}");
        assert!(hp(&game, 1) < before, "{level:?}");
    }
}

#[test]
fn a_bot_hits_an_enemy_across_a_flat_field() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        for columns in [150, 250, 350] {
            let mut game = field(&flat_map_of((640, 270)), 1, &[50, 74 + columns]);
            parked(&mut game, VehicleKind::Tank, 62);
            let mut bots = bots_of(&[level, level], 5);
            let events = play_turn(&mut game, &mut bots);
            assert_eq!(fired(&events), 1, "{level:?} {columns}");
            assert!(hp(&game, 1) < 100, "{level:?} {columns}");
        }
    }
}

#[test]
fn a_bot_walks_to_a_vehicle() {
    let mut game = field(&flat_map(), 1, &[60, 400]);
    parked(&mut game, VehicleKind::Tank, 100);
    assert!(game.vehicle_in_reach(0).is_none());
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(entered(&events));
    assert_eq!(fired(&events), 1);
}

#[test]
fn a_bot_spares_its_allies_with_the_shell() {
    let mut game = field(&flat_map(), 2, &[100, 300, 292, 450]);
    parked(&mut game, VehicleKind::Tank, 112);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert_eq!(fired(&events), 1);
    assert_eq!(hp(&game, 1), 100);
    assert_eq!(hp(&game, 0), 100);
    assert!(hp(&game, 3) < 100);
}

#[test]
fn a_bot_flies_over_an_enemy_and_lands() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut game = field(&island_map(), 1, &[140, 300]);
        let id = parked(&mut game, VehicleKind::Helicopter, 150);
        let mut bots = bots_of(&[level, level], 5);
        let events = play_turn(&mut game, &mut bots);
        assert!(entered(&events), "{level:?}");
        assert!(fired(&events) > 0, "{level:?}");
        assert!(events.contains(&GameEvent::FlightEnded { vehicle: id }));
        assert!(hp(&game, 1) <= 80, "{level:?} {}", hp(&game, 1));
        assert_eq!(hp(&game, 0), 100, "{level:?}");
        let helicopter = &game.vehicles()[0];
        assert_eq!(helicopter.motion, VehicleMotion::Grounded);
        assert_eq!(helicopter.rect().max_y, GROUND - 1, "{level:?}");
        assert_eq!(helicopter.hp, 120);
    }
}

#[test]
fn a_bot_comes_back_from_the_sea_before_landing() {
    let mut map = island_map();
    fill(&mut map, IRect::new(368, GROUND, 377, 269), Material::Rock);
    let mut game = field(&map, 1, &[140, 372]);
    parked(&mut game, VehicleKind::Helicopter, 150);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(fired(&events) > 0);
    let rect = game.vehicles()[0].rect();
    assert!(rect.min_x >= 120 && rect.max_x <= 359, "{rect:?}");
    assert_eq!(rect.max_y, GROUND - 1);
    assert!(game.units()[0].alive);
}

#[test]
fn a_bot_low_on_time_leaves_the_sea_with_rounds_to_spare() {
    let mut map = island_map();
    fill(&mut map, IRect::new(408, GROUND, 417, 269), Material::Rock);
    let settings = GameSettings {
        unit_hp: 1000,
        ..pilot_settings()
    };
    let spawns = [IVec2 { x: 140, y: 0 }, IVec2 { x: 412, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    turn_of(&mut game, 0);
    parked(&mut game, VehicleKind::Helicopter, 150);
    game.step(&TickInput {
        buttons: Buttons::BACKFLIP,
        commands: Vec::new(),
    });
    for tick in 0..640 {
        let across = game.vehicles()[0].center().x < 400;
        let buttons = match tick {
            0..60 => Buttons::UP,
            _ if across => Buttons::RIGHT,
            _ => Buttons::empty(),
        };
        game.step(&TickInput {
            buttons,
            commands: Vec::new(),
        });
    }
    assert!(game.vehicles()[0].rect().min_x > 359);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(fired(&events) < 60);
    let rect = game.vehicles()[0].rect();
    assert!(rect.min_x >= 120 && rect.max_x <= 359, "{rect:?}");
    assert_eq!(rect.max_y, GROUND - 1);
}

#[test]
fn a_bot_lands_away_from_its_allies() {
    let mut game = field(&flat_map(), 2, &[100, 312, 300, 20]);
    parked(&mut game, VehicleKind::Helicopter, 112);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    play_turn(&mut game, &mut bots);
    assert_eq!(hp(&game, 1), 100);
    let rect = game.vehicles()[0].rect();
    let ally = game.units()[1].rect();
    assert!(rect.max_x < ally.min_x || rect.min_x > ally.max_x + UNIT_WIDTH - 5);
}

#[test]
fn a_bot_does_not_target_a_bubble() {
    let settings = GameSettings {
        ammo: ammo_of(&[(WeaponKind::Bubble, -1)]),
        ..pilot_settings()
    };
    let spawns = [IVec2 { x: 100, y: 0 }, IVec2 { x: 270, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    turn_of(&mut game, 1);
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SelectWeapon(WeaponKind::Bubble)],
    });
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        commands: Vec::new(),
    });
    assert!(game.units()[1].shielded);
    turn_of(&mut game, 0);
    parked(&mut game, VehicleKind::Tank, 112);
    parked(&mut game, VehicleKind::Helicopter, 60);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(!entered(&events));
}

#[test]
fn a_bot_never_boards_a_borer() {
    let mut game = field(&flat_map(), 1, &[100, 400]);
    parked(&mut game, VehicleKind::Borer, 112);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    for _ in 0..4 {
        let events = play_turn(&mut game, &mut bots);
        assert!(!entered(&events));
        to_phase(&mut game, Phase::Action);
    }
}

#[test]
fn a_weak_bot_ignores_vehicles() {
    let mut game = field(&flat_map(), 1, &[100, 400]);
    parked(&mut game, VehicleKind::Tank, 112);
    parked(&mut game, VehicleKind::Helicopter, 60);
    let mut bots = bots_of(&[BotLevel::Faible, BotLevel::Faible], 5);
    for _ in 0..6 {
        let events = play_turn(&mut game, &mut bots);
        assert!(!entered(&events));
        to_phase(&mut game, Phase::Action);
    }
}

fn boarded_at_the_start_of_a_turn(kind: VehicleKind, enemy: i32) -> Game {
    let mut game = field(&flat_map(), 1, &[100, enemy]);
    parked(&mut game, kind, 112);
    game.step(&TickInput {
        buttons: Buttons::BACKFLIP,
        commands: Vec::new(),
    });
    assert_eq!(game.units()[0].motion, Motion::Driving);
    turn_of(&mut game, 1);
    turn_of(&mut game, 0);
    assert_eq!(game.units()[0].motion, Motion::Driving);
    assert_eq!(game.vehicles()[0].motion, VehicleMotion::Grounded);
    game
}

#[test]
fn a_weak_bot_aboard_steps_out() {
    for kind in [VehicleKind::Tank, VehicleKind::Helicopter] {
        let mut game = boarded_at_the_start_of_a_turn(kind, 300);
        let mut bots = bots_of(&[BotLevel::Faible, BotLevel::Faible], 5);
        let events = play_turn(&mut game, &mut bots);
        assert!(left(&events), "{kind:?}");
        assert!(!entered(&events));
    }
}

#[test]
fn a_bot_aboard_a_helicopter_takes_off_again() {
    let mut game = boarded_at_the_start_of_a_turn(VehicleKind::Helicopter, 300);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(fired(&events) > 0);
    assert!(hp(&game, 1) < 100);
}

#[test]
fn a_bot_aboard_a_helicopter_out_of_range_steps_out() {
    let mut game = boarded_at_the_start_of_a_turn(VehicleKind::Helicopter, 420);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert!(left(&events));
    assert_eq!(fired(&events), 0);
}

#[test]
fn a_bot_aboard_a_tank_fires_again() {
    let mut game = boarded_at_the_start_of_a_turn(VehicleKind::Tank, 300);
    let mut bots = bots_of(&[BotLevel::Fort, BotLevel::Fort], 5);
    let events = play_turn(&mut game, &mut bots);
    assert_eq!(fired(&events), 1);
    assert!(hp(&game, 1) < 100);
}

#[test]
fn bots_play_the_same_without_vehicles() {
    let mut sums = Vec::new();
    for seed in [2, 9] {
        let settings = GameSettings {
            crates: CrateRate::Off,
            ..GameSettings::default()
        };
        let world = generate(&settings, 2, seed);
        let mut game = Game::new(settings, 2, &world, seed);
        let mut bots = reference_bots_of(&[BotLevel::Fort, BotLevel::Moyen], seed);
        for _ in 0..3000 {
            let input = bot_input(&mut bots, &game);
            game.step(&input);
            assert!(game.vehicles().is_empty());
        }
        sums.push(game.checksum());
    }
    assert_eq!(sums, [10242919133024863192, 10074971767316370591]);
}

fn drop_in(game: &mut Game, seed: u64) {
    let width = game.world().width();
    let kinds = [
        VehicleKind::Tank,
        VehicleKind::Helicopter,
        VehicleKind::Tank,
    ];
    for (index, kind) in (0..).zip(kinds) {
        let unit = game.units()[(index + seed as usize) % game.units().len()].rect();
        let x = (unit.max_x + 6).min(width - kind.size().0);
        game.spawn_vehicle(kind, IVec2 { x, y: 0 });
    }
}

#[test]
fn bots_finish_matches_full_of_vehicles() {
    let mut boardings = 0;
    for seed in 0..10 {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            vehicles: true,
            rounds_to_win: 1,
            units_per_player: 2,
            turn_seconds: 30,
            sudden_death_turn: Some(16),
            ..GameSettings::default()
        };
        let world = generate(&settings, 2, seed);
        let mut game = Game::new(settings, 2, &world, seed);
        to_phase(&mut game, Phase::Action);
        drop_in(&mut game, seed);
        let level = if seed % 2 == 0 {
            BotLevel::Fort
        } else {
            BotLevel::Moyen
        };
        let mut bots = bots_of(&[level, BotLevel::Faible], seed);
        assert!(
            step_until_over(&mut game, &mut bots, &mut boardings),
            "seed {seed}"
        );
        assert!(step_until(&mut game, 1, |game| game.phase() == Phase::MatchOver));
    }
    assert!(boardings >= 3, "{boardings}");
}

fn step_until_over(game: &mut Game, bots: &mut [Bot], boardings: &mut usize) -> bool {
    for _ in 0..200_000 {
        if game.phase() == Phase::MatchOver {
            return true;
        }
        let input = bot_input(bots, game);
        game.step(&input);
        *boardings += game
            .drain_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::VehicleEntered { .. }))
            .count();
    }
    false
}
