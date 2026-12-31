use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{Fx, IRect, IVec2, Rng};
use sf_game::showcase::{Exhibit, Showcase};
use sf_game::tuning::{CALM_TICKS, POWER_TICKS, RESOLVE_MIN_TICKS, TICKS_PER_SECOND};
use sf_game::{
    Buttons, Command, CrateRate, Game, GameEvent, GameSettings, Motion, Phase, TickInput,
    WeaponKind, drop_positions,
};
use sf_sim::{Material, World};

fn calm_game() -> Game {
    Game::new(calm_settings(), 2, &flat_map(), 1)
}

fn action_game() -> Game {
    let mut game = calm_game();
    to_phase(&mut game, Phase::Action);
    game
}

fn skip() -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SkipTurn],
    }
}

fn with_commands(commands: Vec<Command>) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands,
    }
}

fn hold_for(game: &mut Game, buttons: Buttons, ticks: u32) {
    for _ in 0..ticks {
        game.step(&held(buttons));
    }
}

fn fire_rocket(game: &mut Game, power_ticks: u32) {
    hold_for(game, Buttons::FIRE, power_ticks);
    game.step(&idle());
}

fn active_unit_x(game: &Game) -> i32 {
    let id = game.active_unit().expect("active unit");
    game.units()[usize::from(id)].pos.floor().x
}

#[test]
fn settle_drop_then_first_turn() {
    let mut game = calm_game();
    assert_eq!(game.phase(), Phase::Settle);
    assert_eq!(game.round(), 1);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    assert!(game.units().is_empty());
    to_phase(&mut game, Phase::Drop);
    game.step(&idle());
    assert_eq!(game.units().len(), 4);
    assert!(
        game.units()
            .iter()
            .all(|unit| unit.motion == Motion::Aboard)
    );
    to_phase(&mut game, Phase::TurnIntro);
    assert!(
        game.units()
            .iter()
            .all(|unit| unit.motion == Motion::Grounded)
    );
    assert!(game.active_player().is_some());
    assert!(game.active_unit().is_some());
    assert_eq!(game.shots_left(), 1);
    assert_eq!(game.fuse_seconds(), 3);
    to_phase(&mut game, Phase::Action);
    let phases: Vec<Phase> = game
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            GameEvent::PhaseChanged(phase) => Some(phase),
            _ => None,
        })
        .collect();
    assert_eq!(phases, vec![Phase::Drop, Phase::TurnIntro, Phase::Action]);
}

#[test]
fn drop_positions_are_spaced_and_deterministic() {
    let world = flat_map();
    let first = drop_positions(&world, 8, &mut Rng::new(5));
    let second = drop_positions(&world, 8, &mut Rng::new(5));
    assert_eq!(first, second);
    assert_eq!(first.len(), 8);
    for (index, a) in first.iter().enumerate() {
        assert_eq!(a.y, 0);
        assert!((2..=473).contains(&a.x));
        for b in &first[index + 1..] {
            assert!((a.x - b.x).abs() >= 16, "{a:?} {b:?}");
        }
    }
    let other = drop_positions(&world, 8, &mut Rng::new(6));
    assert_ne!(first, other);
}

#[test]
fn drop_positions_avoid_blocked_columns() {
    let mut world = flat_map();
    fill(&mut world, IRect::new(0, 0, 469, 3), Material::Rock);
    let positions = drop_positions(&world, 1, &mut Rng::new(3));
    assert!(positions[0].x >= 462 || positions[0].x == 2);
}

#[test]
fn turn_rotation_cycles_players_and_units() {
    let settings = GameSettings {
        units_per_player: 2,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 3, &flat_map(), 9);
    let mut turns: Vec<(u8, u8)> = Vec::new();
    for _ in 0..20_000 {
        if turns.len() == 12 {
            break;
        }
        let input = if game.phase() == Phase::Action {
            skip()
        } else {
            idle()
        };
        game.step(&input);
        for event in game.drain_events() {
            if let GameEvent::TurnStarted { player, unit, .. } = event {
                turns.push((player, unit));
            }
        }
    }
    assert_eq!(turns.len(), 12);
    for window in turns.windows(2) {
        assert_eq!(window[1].0, (window[0].0 + 1) % 3);
    }
    for (player, unit) in &turns {
        assert_eq!(unit / 2, *player);
    }
    for player in 0..3u8 {
        let units: Vec<u8> = turns
            .iter()
            .filter(|turn| turn.0 == player)
            .map(|turn| turn.1)
            .collect();
        assert_eq!(units.len(), 4);
        for pair in units.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
    }
}

#[test]
fn aiming_and_precise_aiming() {
    let mut game = action_game();
    let id = usize::from(game.active_unit().unwrap());
    hold_for(&mut game, Buttons::UP, 10);
    assert_eq!(game.units()[id].aim_degrees, 10);
    hold_for(&mut game, Buttons::DOWN, 25);
    assert_eq!(game.units()[id].aim_degrees, -15);
    hold_for(&mut game, Buttons::UP | Buttons::PRECISE, 8);
    assert_eq!(game.units()[id].aim_degrees, -13);
    hold_for(&mut game, Buttons::UP, 200);
    assert_eq!(game.units()[id].aim_degrees, 90);
    hold_for(&mut game, Buttons::DOWN, 300);
    assert_eq!(game.units()[id].aim_degrees, -90);
}

#[test]
fn power_charges_and_fires_rocket() {
    let mut game = action_game();
    hold_for(&mut game, Buttons::FIRE, 45);
    assert_eq!(game.power(), 45);
    assert!(game.projectiles().is_empty());
    game.step(&idle());
    assert_eq!(game.projectiles().len(), 1);
    assert_eq!(game.projectiles()[0].vel.x, Fx::from_int(3));
    assert_eq!(game.phase(), Phase::Retreat);
    assert_eq!(game.power(), 0);
    let fired = game
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { .. }))
        .count();
    assert_eq!(fired, 1);
}

#[test]
fn full_power_fires_automatically() {
    let mut game = action_game();
    hold_for(&mut game, Buttons::FIRE, POWER_TICKS - 1);
    assert!(game.projectiles().is_empty());
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.projectiles().len(), 1);
    assert_eq!(game.projectiles()[0].vel.x, Fx::from_int(6));
    assert_eq!(game.phase(), Phase::Retreat);
    hold_for(&mut game, Buttons::FIRE, 5);
    assert!(game.projectiles().len() <= 1);
}

#[test]
fn turn_timer_expires_without_shot() {
    let settings = GameSettings {
        turn_seconds: 5,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 1);
    to_phase(&mut game, Phase::Action);
    assert_eq!(game.phase_ticks_left(), 5 * TICKS_PER_SECOND);
    for _ in 0..(5 * TICKS_PER_SECOND - 1) {
        game.step(&idle());
        assert_eq!(game.phase(), Phase::Action);
    }
    game.step(&idle());
    assert_eq!(game.phase(), Phase::Resolve);
    assert!(game.projectiles().is_empty());
}

#[test]
fn retreat_allows_moving_but_not_firing() {
    let mut game = action_game();
    fire_rocket(&mut game, 20);
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(step_until(&mut game, 120, |game| game
        .projectiles()
        .is_empty()));
    assert_eq!(game.phase(), Phase::Retreat);
    let before = active_unit_x(&game);
    hold_for(&mut game, Buttons::LEFT, 20);
    assert_eq!(active_unit_x(&game), before - 4);
    hold_for(&mut game, Buttons::FIRE, 10);
    game.step(&idle());
    assert!(game.projectiles().is_empty());
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn resolve_waits_for_projectiles() {
    let settings = GameSettings {
        retreat_seconds: 0,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 1);
    to_phase(&mut game, Phase::Action);
    hold_for(&mut game, Buttons::UP, 90);
    fire_rocket(&mut game, 60);
    to_phase(&mut game, Phase::Resolve);
    let mut resolve_ticks = 0;
    while game.phase() == Phase::Resolve {
        resolve_ticks += 1;
        if !game.projectiles().is_empty() {
            assert_eq!(game.phase(), Phase::Resolve);
        }
        game.step(&idle());
        assert!(resolve_ticks < 1000);
    }
    assert!(resolve_ticks >= RESOLVE_MIN_TICKS);
    assert!(game.projectiles().is_empty());
    assert_eq!(game.phase(), Phase::TurnIntro);
}

#[test]
fn inputs_ignored_outside_control_phases() {
    let mut game = calm_game();
    let noisy = TickInput {
        buttons: Buttons::all(),
        commands: vec![
            Command::SelectWeapon(WeaponKind::Fist),
            Command::SetFuse(5),
            Command::SetTarget(IVec2 { x: 5, y: 5 }),
        ],
    };
    while game.phase() == Phase::Settle {
        game.step(&noisy);
    }
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    assert_eq!(game.fuse_seconds(), 3);
    assert_eq!(game.target(), None);
    game.step(&held(Buttons::all()));
    let starts: Vec<i32> = game.units().iter().map(|unit| unit.pos.floor().x).collect();
    while game.phase() == Phase::Drop {
        game.step(&held(Buttons::all()));
    }
    let ends: Vec<i32> = game.units().iter().map(|unit| unit.pos.floor().x).collect();
    assert_eq!(starts, ends);
    assert!(game.projectiles().is_empty());
    while game.phase() == Phase::TurnIntro {
        game.step(&held(Buttons::all()));
    }
    assert!(game.projectiles().is_empty());
    assert!(game.units().iter().all(|unit| unit.aim_degrees == 0));
    assert_eq!(game.phase(), Phase::Action);
}

#[test]
fn jump_is_edge_triggered() {
    let mut game = action_game();
    game.drain_events();
    hold_for(&mut game, Buttons::JUMP, 60);
    let jumps = game
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, GameEvent::UnitJumped { .. }))
        .count();
    assert_eq!(jumps, 1);
}

#[test]
fn weapon_selection_rules() {
    let mut settings = calm_settings();
    settings.ammo[WeaponKind::Grenade.index()] = 0;
    let mut game = Game::new(settings, 2, &flat_map(), 1);
    to_phase(&mut game, Phase::TurnIntro);
    game.step(&with_commands(vec![Command::SelectWeapon(
        WeaponKind::Grenade,
    )]));
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    game.step(&with_commands(vec![Command::SelectWeapon(
        WeaponKind::Rifle,
    )]));
    assert_eq!(game.selected_weapon(), WeaponKind::Rifle);
    assert_eq!(game.shots_left(), 2);
    let selected = game
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, GameEvent::WeaponSelected { .. }))
        .count();
    assert_eq!(selected, 1);
    to_phase(&mut game, Phase::Action);
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        commands: vec![Command::SelectWeapon(WeaponKind::Fist)],
    });
    assert_eq!(game.selected_weapon(), WeaponKind::Rifle);
    game.step(&with_commands(vec![Command::SelectWeapon(
        WeaponKind::Fist,
    )]));
    assert_eq!(game.selected_weapon(), WeaponKind::Fist);
    assert_eq!(game.shots_left(), 1);
    game.step(&with_commands(vec![
        Command::SetFuse(9),
        Command::SetTarget(IVec2 { x: 9999, y: -50 }),
    ]));
    assert_eq!(game.fuse_seconds(), 5);
    assert_eq!(game.target(), Some(IVec2 { x: 479, y: 0 }));
    game.step(&with_commands(vec![Command::SetFuse(0)]));
    assert_eq!(game.fuse_seconds(), 1);
}

#[test]
fn active_unit_death_ends_turn() {
    let mut map: World = flat_map();
    fill(&mut map, IRect::new(240, 200, 300, 215), Material::Lava);
    let settings = GameSettings {
        units_per_player: 1,
        unit_hp: 10,
        ..calm_settings()
    };
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &map, 4, &spawns);
    to_phase(&mut game, Phase::Action);
    let player = game.active_player().unwrap();
    let walk = if player == 0 {
        Buttons::RIGHT
    } else {
        Buttons::LEFT
    };
    game.drain_events();
    let mut died = false;
    for _ in 0..1500 {
        if game.phase() != Phase::Action {
            break;
        }
        game.step(&held(walk));
    }
    for event in game.drain_events() {
        if matches!(event, GameEvent::UnitDied { unit, .. } if unit == player) {
            died = true;
        }
    }
    assert!(died);
    assert!(!game.units()[usize::from(player)].alive);
    assert_eq!(game.phase(), Phase::Resolve);
    to_phase(&mut game, Phase::RoundOver);
    assert_eq!(game.scores()[usize::from(1 - player)], 1);
}

#[test]
fn the_aim_points_straight_ahead_at_the_start_of_a_turn() {
    let mut game = action_game();
    let first = game.active_unit().expect("active unit");
    hold_for(&mut game, Buttons::UP, 20);
    assert!(game.units()[usize::from(first)].aim_degrees > 0);
    for _ in 0..2 * game.units().len() {
        game.step(&skip());
        to_phase(&mut game, Phase::Action);
        if game.active_unit() == Some(first) {
            break;
        }
    }
    assert_eq!(game.active_unit(), Some(first));
    assert_eq!(game.units()[usize::from(first)].aim_degrees, 0);
}

const EXHIBIT_SEEDS: [u64; 3] = [1, 7, 23];
const EXHIBIT_TICK_LIMIT: u32 = 12_000;

fn shortest_pause(weapon: WeaponKind, seed: u64) -> Option<u32> {
    let (mut game, mut showcase) = Showcase::open(Exhibit::Weapon(weapon), seed);
    let mut blast = None;
    let mut shortest = None;
    for tick in 0..EXHIBIT_TICK_LIMIT {
        if showcase.finished() && blast.is_none() {
            return shortest;
        }
        let input = showcase.input(&mut game);
        game.step(&input);
        for event in game.drain_events() {
            match event {
                GameEvent::Explosion { .. } => blast = Some(tick),
                GameEvent::TurnStarted { .. } | GameEvent::RoundOver { .. } => {
                    if let Some(at) = blast.take() {
                        shortest = Some(shortest.unwrap_or(u32::MAX).min(tick - at));
                    }
                }
                _ => {}
            }
        }
    }
    panic!("{weapon:?} seed {seed}: the turn never ended");
}

#[test]
fn every_weapon_leaves_the_last_blast_to_be_seen() {
    let mut rushed = Vec::new();
    let mut measured = 0;
    for exhibit in Exhibit::all() {
        let Exhibit::Weapon(weapon) = exhibit else {
            continue;
        };
        for seed in EXHIBIT_SEEDS {
            let Some(pause) = shortest_pause(weapon, seed) else {
                continue;
            };
            measured += 1;
            if pause < CALM_TICKS {
                rushed.push(format!("{weapon:?} seed {seed}: {pause}"));
            }
        }
    }
    assert!(measured > 0);
    assert!(rushed.is_empty(), "{rushed:?}");
}

#[test]
fn an_early_impact_does_not_lengthen_the_resolution() {
    let settings = GameSettings {
        crates: CrateRate::Off,
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 1);
    to_phase(&mut game, Phase::Action);
    fire_rocket(&mut game, 20);
    to_phase(&mut game, Phase::Resolve);
    assert!(game.projectiles().is_empty());
    let mut resolve_ticks = 0;
    while game.phase() == Phase::Resolve {
        resolve_ticks += 1;
        game.step(&idle());
        assert!(resolve_ticks <= RESOLVE_MIN_TICKS);
    }
    assert_eq!(resolve_ticks, RESOLVE_MIN_TICKS);
}

#[test]
fn the_atomic_bomb_that_wins_the_round_stays_in_view() {
    let settings = GameSettings {
        units_per_player: 1,
        ammo: [1; WeaponKind::COUNT],
        ..calm_settings()
    };
    let mut game = Game::new(settings, 2, &flat_map(), 1);
    to_phase(&mut game, Phase::Action);
    let shooter = game.active_unit().expect("active unit");
    let victim = game.units()[usize::from(1 - shooter)].center();
    game.step(&with_commands(vec![
        Command::SelectWeapon(WeaponKind::AtomicBomb),
        Command::SetTarget(victim),
    ]));
    game.step(&held(Buttons::FIRE));
    game.drain_events();
    let mut blast = None;
    for tick in 0..2_000 {
        game.step(&idle());
        for event in game.drain_events() {
            match event {
                GameEvent::Explosion { .. } => blast = Some(tick),
                GameEvent::RoundOver { .. } => {
                    let pause = tick - blast.expect("an explosion");
                    assert!(pause >= CALM_TICKS, "{pause}");
                    return;
                }
                _ => {}
            }
        }
    }
    panic!("the round never ended: {:?}", game.phase());
}

#[test]
fn a_save_taken_during_the_pause_resumes_the_same_game() {
    let mut game = action_game();
    fire_rocket(&mut game, 20);
    assert!(step_until(&mut game, 120, |game| game
        .projectiles()
        .is_empty()));
    for _ in 0..CALM_TICKS / 2 {
        game.step(&idle());
    }
    let mut loaded = Game::load(&game.save()).expect("load");
    for _ in 0..10 {
        game.step(&idle());
        loaded.step(&idle());
    }
    assert_eq!(loaded.checksum(), game.checksum());
}
