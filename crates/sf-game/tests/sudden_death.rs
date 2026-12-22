mod support;

use proptest::prelude::*;
use sf_core::{IRect, IVec2};
use sf_game::tuning::{MAX_AMMO, SUDDEN_DEATH_RISE};
use sf_game::{
    Buttons, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings, MapSize, Phase,
    TickInput, WeaponKind,
};
use sf_sim::{Material, World};
use support::{calm_settings, fill, flat_map, flat_map_of, held, idle, to_phase};

fn duel_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        ..calm_settings()
    }
}

fn skip_input(game: &Game) -> TickInput {
    if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SkipTurn],
        }
    } else {
        idle()
    }
}

fn thin_ground_map() -> World {
    let mut world = flat_map();
    let height = world.height();
    let width = world.width();
    fill(
        &mut world,
        IRect::new(0, height - 70, width - 1, height - 3),
        Material::Empty,
    );
    world
}

fn count_lava(game: &Game) -> usize {
    game.world().count(Material::Lava)
}

#[test]
fn sudden_death_raises_lava_each_turn_after_limit() {
    let settings = GameSettings {
        sudden_death_turn: Some(1),
        unit_hp: 200,
        crates: CrateRate::Off,
        ..duel_settings()
    };
    let mut game = Game::new(settings, 2, &thin_ground_map(), 3);
    let mut levels = Vec::new();
    let mut lava_on_turn_two = 0;
    for _ in 0..20_000 {
        game.step(&skip_input(&game));
        for event in game.drain_events() {
            if matches!(event, GameEvent::TurnStarted { .. }) {
                levels.push(game.lava_level());
                if levels.len() == 2 {
                    lava_on_turn_two = count_lava(&game);
                }
            }
        }
        if levels.len() == 3 {
            break;
        }
    }
    assert_eq!(levels, vec![0, SUDDEN_DEATH_RISE, 2 * SUDDEN_DEATH_RISE]);
    assert_eq!(game.turns_played(), 3);
    assert!(lava_on_turn_two > 0);
    assert!(count_lava(&game) > lava_on_turn_two);
}

#[test]
fn no_sudden_death_when_disabled() {
    let settings = GameSettings {
        sudden_death_turn: None,
        ..duel_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 3);
    let mut started = 0;
    for _ in 0..400_000 {
        game.step(&skip_input(&game));
        for event in game.drain_events() {
            assert!(!matches!(event, GameEvent::SuddenDeath { .. }));
            if matches!(event, GameEvent::TurnStarted { .. }) {
                started += 1;
            }
        }
        if started >= 40 {
            break;
        }
    }
    assert_eq!(started, 40);
    assert_eq!(game.lava_level(), 0);
    assert_eq!(count_lava(&game), 0);
}

fn fresh_game() -> Game {
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(duel_settings(), 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game
}

#[test]
fn checksum_covers_arsenal_state() {
    let base = fresh_game();
    assert_eq!(base.checksum(), fresh_game().checksum());
    let mut with_mine = fresh_game();
    with_mine.place_mine(IVec2 { x: 100, y: 100 }, 0);
    assert_ne!(base.checksum(), with_mine.checksum());
    let mut with_crate = fresh_game();
    with_crate.spawn_crate(IVec2 { x: 100, y: 0 }, CrateKind::Health);
    assert_ne!(base.checksum(), with_crate.checksum());
    let mut with_other_crate = fresh_game();
    with_other_crate.spawn_crate(IVec2 { x: 100, y: 0 }, CrateKind::Ammo(WeaponKind::Mine));
    assert_ne!(with_crate.checksum(), with_other_crate.checksum());
}

fn command_input(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn assert_round_trip(mut original: Game) {
    let mut loaded = Game::load(&original.save()).expect("load");
    assert_eq!(loaded.checksum(), original.checksum());
    for _ in 0..300 {
        original.step(&idle());
        loaded.step(&idle());
        assert_eq!(loaded.checksum(), original.checksum());
    }
    assert_eq!(loaded.mines(), original.mines());
    assert_eq!(loaded.crates(), original.crates());
    assert_eq!(loaded.drill(), original.drill());
}

fn game_with_scattered_objects() -> Game {
    let mut game = fresh_game();
    game.place_mine(IVec2 { x: 100, y: 199 }, 0);
    game.spawn_crate(
        IVec2 { x: 150, y: 0 },
        CrateKind::Ammo(WeaponKind::Dynamite),
    );
    game
}

#[test]
fn save_round_trips_arsenal_state() {
    let mut drilling = game_with_scattered_objects();
    drilling.step(&command_input(Command::SelectWeapon(WeaponKind::Drill)));
    drilling.step(&held(Buttons::FIRE));
    for _ in 0..40 {
        drilling.step(&idle());
    }
    assert!(drilling.drill().is_some());
    assert_round_trip(drilling);

    let mut throwing = game_with_scattered_objects();
    throwing.step(&command_input(Command::SelectWeapon(WeaponKind::Grenade)));
    throwing.step(&command_input(Command::SetFuse(5)));
    for _ in 0..30 {
        throwing.step(&held(Buttons::FIRE));
    }
    throwing.step(&idle());
    assert!(throwing.projectiles().iter().any(|p| p.fuse.is_some()));
    assert_round_trip(throwing);
}

fn weapon_command() -> impl Strategy<Value = Command> {
    prop_oneof![
        (0..WeaponKind::COUNT)
            .prop_map(|index| Command::SelectWeapon(WeaponKind::from_index(index).unwrap())),
        (0u8..=9).prop_map(Command::SetFuse),
        (-1000i32..=2000, -1000i32..=2000).prop_map(|(x, y)| Command::SetTarget(IVec2 { x, y })),
        Just(Command::SkipTurn),
    ]
}

fn arsenal_input() -> impl Strategy<Value = TickInput> {
    (
        any::<u16>(),
        proptest::option::weighted(0.1, proptest::collection::vec(weapon_command(), 1..=3)),
    )
        .prop_map(|(bits, commands)| TickInput {
            buttons: Buttons::from_bits_truncate(bits),
            commands: commands.unwrap_or_default(),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn random_arsenal_inputs_never_panic(
        players in 2usize..=4,
        seed in any::<u64>(),
        inputs in proptest::collection::vec(arsenal_input(), 3000),
    ) {
        let settings = GameSettings {
            map_size: MapSize::Small,
            turn_seconds: 5,
            crates: CrateRate::Frequent,
            sudden_death_turn: Some(5),
            ..GameSettings::default()
        };
        let mut game = Game::new(settings, players, &flat_map_of(MapSize::Small.dimensions()), seed);
        for input in &inputs {
            game.step(input);
        }
        let unit_hp = game.settings().unit_hp;
        for unit in game.units() {
            prop_assert!((0..=unit_hp).contains(&unit.hp));
        }
        for unit in 0..players * usize::from(game.settings().units_per_player) {
            for weapon in WeaponKind::ALL {
                prop_assert!((-1..=MAX_AMMO).contains(&game.ammo(unit as u8, weapon)));
            }
        }
    }
}

fn flat_small_map() -> World {
    let (width, height) = MapSize::Small.dimensions();
    let mut world = World::new(width, height, 11);
    fill(
        &mut world,
        IRect::new(0, height - 60, width - 1, height - 1),
        Material::Rock,
    );
    world
}

#[test]
fn arsenal_match_terminates() {
    let settings = GameSettings {
        map_size: MapSize::Small,
        units_per_player: 1,
        rounds_to_win: 1,
        sudden_death_turn: Some(4),
        turn_seconds: 5,
        crates: CrateRate::Frequent,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_small_map(), 5);
    let mut turn = 0usize;
    let mut selected_turn = 0usize;
    let mut action_ticks = 0u32;
    let mut over = false;
    for _ in 0..80_000 {
        let mut input = idle();
        if game.phase() == Phase::Action {
            if selected_turn != turn {
                selected_turn = turn;
                action_ticks = 0;
                let weapon = WeaponKind::ALL[turn % WeaponKind::COUNT];
                let active = game.active_player().expect("active player");
                let enemy = game
                    .units()
                    .iter()
                    .find(|unit| unit.alive && unit.player != active)
                    .map(|unit| unit.center())
                    .unwrap_or_default();
                input.commands = vec![Command::SelectWeapon(weapon), Command::SetTarget(enemy)];
            } else {
                action_ticks += 1;
                if action_ticks <= 40 {
                    input.buttons = Buttons::FIRE;
                }
            }
        }
        game.step(&input);
        for event in game.drain_events() {
            match event {
                GameEvent::TurnStarted { .. } => turn += 1,
                GameEvent::MatchOver { .. } => over = true,
                _ => {}
            }
        }
        if over {
            break;
        }
    }
    assert!(over, "phase {:?} lava {}", game.phase(), game.lava_level());
}
