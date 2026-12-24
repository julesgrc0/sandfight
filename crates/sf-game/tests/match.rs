mod support;

use proptest::prelude::*;
use sf_core::{IVec2, Rng};
use sf_game::{
    Buttons, Command, Game, GameSettings, LoadError, MapSize, Phase, TickInput, WeaponKind,
};
use sf_sim::Material;
use support::{calm_settings, fill, flat_map, flat_map_of, held, idle, to_phase};

fn self_destruct_input(game: &Game, action_ticks: u32) -> TickInput {
    let buttons = if game.phase() != Phase::Action {
        Buttons::empty()
    } else if action_ticks < 100 {
        Buttons::DOWN
    } else {
        Buttons::FIRE
    };
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn self_destruct_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        unit_hp: 50,
        rounds_to_win: 2,
        turn_seconds: 10,
        ..calm_settings()
    }
}

fn random_input(rng: &mut Rng) -> TickInput {
    let buttons = Buttons::from_bits_truncate(rng.next_u32() as u16);
    let mut commands = Vec::new();
    match rng.next_u32() % 40 {
        0 => commands.push(Command::SelectWeapon(
            WeaponKind::from_index(rng.next_u32() as usize % WeaponKind::COUNT).unwrap(),
        )),
        1 => commands.push(Command::SetFuse(rng.next_u32() as u8)),
        2 => commands.push(Command::SetTarget(IVec2 {
            x: rng.range_i32(-100, 600),
            y: rng.range_i32(-100, 400),
        })),
        3 => commands.push(Command::SkipTurn),
        _ => {}
    }
    TickInput { buttons, commands }
}

fn busy_map() -> sf_sim::World {
    let mut map = flat_map();
    fill(
        &mut map,
        sf_core::IRect::new(100, 150, 140, 199),
        Material::Sand,
    );
    fill(
        &mut map,
        sf_core::IRect::new(300, 190, 340, 199),
        Material::Water,
    );
    map
}

fn material_counts(world: &sf_sim::World) -> Vec<usize> {
    Material::paintable()
        .chain([Material::Rock, Material::Empty])
        .map(|material| world.count(material))
        .collect()
}

fn play_self_destruct(game: &mut Game, limit: u32, stop: impl Fn(&Game) -> bool) -> bool {
    let mut action_ticks = 0;
    for _ in 0..limit {
        if stop(game) {
            return true;
        }
        action_ticks = if game.phase() == Phase::Action {
            action_ticks + 1
        } else {
            0
        };
        let input = self_destruct_input(game, action_ticks.max(1) - 1);
        game.step(&input);
    }
    stop(game)
}

#[test]
fn self_destruct_match_terminates() {
    let mut game = Game::new(self_destruct_settings(), 2, &flat_map(), 3);
    let finished = play_self_destruct(&mut game, 40_000, |game| game.phase() == Phase::MatchOver);
    assert!(
        finished,
        "stuck in {:?} at tick {}",
        game.phase(),
        game.tick()
    );
    let winner = game.winner().expect("winner");
    assert_eq!(game.scores()[usize::from(winner)], 2);
}

#[test]
fn round_restart_restores_map() {
    let map = busy_map();
    let original = material_counts(&map);
    let mut game = Game::new(self_destruct_settings(), 2, &map, 3);
    let restarted = play_self_destruct(&mut game, 40_000, |game| game.round() == 2);
    assert!(restarted);
    assert_eq!(game.phase(), Phase::Settle);
    assert_eq!(material_counts(game.world()), original);
    assert!(game.units().is_empty());
    assert!(game.projectiles().is_empty());
}

fn run_pair(ticks: u32, check: impl Fn(&Game, &Game)) -> (Game, Game) {
    let mut first = Game::new(GameSettings::default(), 3, &busy_map(), 77);
    let mut second = first.clone();
    let mut rng_first = Rng::new(5);
    let mut rng_second = Rng::new(5);
    for _ in 0..ticks {
        first.step(&random_input(&mut rng_first));
        second.step(&random_input(&mut rng_second));
        check(&first, &second);
    }
    (first, second)
}

#[test]
fn replay_is_deterministic() {
    run_pair(6000, |first, second| {
        assert_eq!(first.checksum(), second.checksum());
    });
}

#[test]
fn different_inputs_diverge() {
    let mut first = Game::new(calm_settings(), 2, &flat_map(), 1);
    let mut second = first.clone();
    to_phase(&mut first, Phase::Action);
    to_phase(&mut second, Phase::Action);
    assert_eq!(first.checksum(), second.checksum());
    for _ in 0..30 {
        first.step(&idle());
        second.step(&held(Buttons::RIGHT));
    }
    assert_ne!(first.checksum(), second.checksum());
}

#[test]
fn save_load_continues_identically() {
    let mut original = Game::new(GameSettings::default(), 3, &busy_map(), 77);
    let mut rng = Rng::new(8);
    for _ in 0..3000 {
        original.step(&random_input(&mut rng));
    }
    let mut loaded = Game::load(&original.save()).expect("load");
    assert_eq!(loaded.checksum(), original.checksum());
    assert_eq!(loaded.phase(), original.phase());
    for _ in 0..3000 {
        let input = random_input(&mut rng);
        original.step(&input);
        loaded.step(&input);
        assert_eq!(loaded.checksum(), original.checksum());
    }
}

#[test]
fn load_rejects_garbage() {
    assert!(matches!(Game::load(&[]), Err(LoadError::Corrupt)));
    assert!(matches!(
        Game::load(&[11, 0, 0]),
        Err(LoadError::BadVersion(11))
    ));
    let mut rng = Rng::new(21);
    for length in [1usize, 2, 17, 64, 500] {
        let mut bytes: Vec<u8> = (0..length).map(|_| rng.next_u32() as u8).collect();
        bytes[0] = 10;
        assert!(matches!(Game::load(&bytes), Err(LoadError::Corrupt)));
    }
    let mut truncated = Game::new(calm_settings(), 2, &flat_map(), 1).save();
    truncated.truncate(truncated.len() / 2);
    assert!(matches!(Game::load(&truncated), Err(LoadError::Corrupt)));
}

fn command_strategy() -> impl Strategy<Value = Command> {
    prop_oneof![
        (0..WeaponKind::COUNT)
            .prop_map(|index| Command::SelectWeapon(WeaponKind::from_index(index).unwrap())),
        any::<u8>().prop_map(Command::SetFuse),
        (any::<i32>(), any::<i32>()).prop_map(|(x, y)| Command::SetTarget(IVec2 { x, y })),
        Just(Command::SkipTurn),
    ]
}

fn input_strategy() -> impl Strategy<Value = TickInput> {
    (
        any::<u16>(),
        proptest::option::weighted(0.1, command_strategy()),
    )
        .prop_map(|(bits, command)| TickInput {
            buttons: Buttons::from_bits_truncate(bits),
            commands: command.into_iter().collect(),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]

    #[test]
    fn random_inputs_never_panic(
        players in 2usize..=4,
        seed in any::<u64>(),
        inputs in proptest::collection::vec(input_strategy(), 2000),
    ) {
        let settings = GameSettings {
            map_size: MapSize::Small,
            turn_seconds: 5,
            ..GameSettings::default()
        };
        let mut game = Game::new(settings, players, &flat_map_of(MapSize::Small.dimensions()), seed);
        for input in &inputs {
            game.step(input);
        }
        game.drain_events();
        prop_assert!(game.tick() == 2000);
    }
}

#[test]
fn a_match_loads_back_in_every_phase_as_the_lava_rises() {
    let settings = GameSettings {
        sudden_death_turn: Some(1),
        ..self_destruct_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 3);
    let mut seen = Vec::new();
    let mut highest = 0;
    for tick in 0..200_000u32 {
        let entered = !seen.contains(&game.phase());
        if entered {
            seen.push(game.phase());
        }
        if entered || tick % 50 == 0 {
            assert!(Game::load(&game.save()).is_ok(), "{:?}", game.phase());
        }
        if game.phase() == Phase::MatchOver {
            break;
        }
        highest = highest.max(game.lava_level());
        let input = match (game.phase(), tick % 120) {
            (Phase::Action, 0..30) => held(Buttons::FIRE),
            (Phase::Action, 90) => TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SkipTurn],
            },
            _ => idle(),
        };
        game.step(&input);
    }
    for phase in [
        Phase::Settle,
        Phase::Drop,
        Phase::TurnIntro,
        Phase::Action,
        Phase::Retreat,
        Phase::Resolve,
        Phase::RoundOver,
        Phase::MatchOver,
    ] {
        assert!(seen.contains(&phase), "{phase:?} never reached: {seen:?}");
    }
    assert!(highest >= 20, "lava only reached {highest}");
}
