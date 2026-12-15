mod support;

use sf_core::IVec2;
use sf_game::tuning::{CRATE_HEAL, CRATE_SIZE, MINE_ARM_TICKS, MINE_FUSE_TICKS};
use sf_game::{
    Buttons, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings, Phase, TickInput,
    WeaponKind,
};
use support::{calm_settings, flat_map, held, idle, to_phase};

const GROUND_OFFSET: i32 = 70;

fn duel_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        ..calm_settings()
    }
}

fn action_game(settings: GameSettings) -> Game {
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn ground_top(game: &Game) -> i32 {
    game.world().height() - GROUND_OFFSET
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn tick_events(game: &mut Game) -> Vec<GameEvent> {
    game.step(&idle());
    game.drain_events()
}

fn collect_events(game: &mut Game, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        events.extend(tick_events(game));
    }
    events
}

fn skip_turns(game: &mut Game, turns: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    let mut started = 0;
    for _ in 0..400_000 {
        let input = if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
            command(Command::SkipTurn)
        } else {
            idle()
        };
        game.step(&input);
        let batch = game.drain_events();
        started += batch
            .iter()
            .filter(|event| matches!(event, GameEvent::TurnStarted { .. }))
            .count() as u32;
        events.extend(batch);
        if started >= turns {
            break;
        }
    }
    events
}

fn explosions(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::Explosion { .. }))
        .count()
}

fn mine_beside_first_unit(game: &mut Game, offset: i32) {
    let center = game.units()[0].center();
    let at = IVec2 {
        x: center.x + offset,
        y: ground_top(game) - 1,
    };
    game.place_mine(at, 0);
}

fn first_unit_corner(game: &Game) -> IVec2 {
    let rect = game.units()[0].rect();
    IVec2 {
        x: rect.min_x,
        y: rect.min_y,
    }
}

#[test]
fn mine_is_not_triggered_before_arming() {
    let mut game = action_game(duel_settings());
    mine_beside_first_unit(&mut game, 3);
    let events = collect_events(&mut game, MINE_ARM_TICKS - 1);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::MineTriggered { .. }))
    );
    assert_eq!(game.mines().len(), 1);
}

#[test]
fn mine_arms_then_triggers_on_approach() {
    let mut game = action_game(duel_settings());
    mine_beside_first_unit(&mut game, 3);
    collect_events(&mut game, MINE_ARM_TICKS - 1);
    let mut triggered_at = None;
    for tick in 0..5 {
        let events = tick_events(&mut game);
        if events
            .iter()
            .any(|event| matches!(event, GameEvent::MineTriggered { .. }))
        {
            triggered_at = Some(tick);
            break;
        }
    }
    assert!(triggered_at.is_some());
    for tick in 1..=MINE_FUSE_TICKS {
        let events = tick_events(&mut game);
        let blast = events
            .iter()
            .any(|event| matches!(event, GameEvent::Explosion { radius: 10, .. }));
        assert_eq!(blast, tick == MINE_FUSE_TICKS, "tick {tick}");
    }
    assert!(game.mines().is_empty());
}

#[test]
fn explosion_chains_mines() {
    let mut game = action_game(duel_settings());
    mine_beside_first_unit(&mut game, 3);
    mine_beside_first_unit(&mut game, 11);
    mine_beside_first_unit(&mut game, 19);
    let mut first_blast = None;
    let mut blasts = 0;
    for tick in 0..400 {
        let events = tick_events(&mut game);
        let count = explosions(&events);
        if count > 0 && first_blast.is_none() {
            first_blast = Some(tick);
        }
        blasts += count;
        if let Some(first) = first_blast
            && tick > first + 5
        {
            break;
        }
    }
    assert_eq!(blasts, 3);
    assert!(game.mines().is_empty());
}

#[test]
fn mine_persists_across_turns() {
    let mut game = action_game(duel_settings());
    game.place_mine(
        IVec2 {
            x: 100,
            y: ground_top(&game) - 1,
        },
        0,
    );
    let events = skip_turns(&mut game, 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::TurnStarted { .. }))
    );
    assert_eq!(game.mines().len(), 1);
}

#[test]
fn mine_weapon_places_a_mine_on_press() {
    let mut game = action_game(duel_settings());
    game.step(&command(Command::SelectWeapon(WeaponKind::Mine)));
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    let events = game.drain_events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::MinePlaced { .. }))
    );
    assert_eq!(game.mines().len(), 1);
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn crates_off_never_spawn() {
    let settings = GameSettings {
        crates: CrateRate::Off,
        ..duel_settings()
    };
    let mut game = action_game(settings);
    let events = skip_turns(&mut game, 30);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CrateDropped { .. }))
    );
    assert!(game.crates().is_empty());
}

#[test]
fn frequent_crates_are_deterministic() {
    let settings = GameSettings {
        crates: CrateRate::Frequent,
        ..duel_settings()
    };
    let drops = |game: &mut Game| -> Vec<GameEvent> {
        skip_turns(game, 10)
            .into_iter()
            .filter(|event| matches!(event, GameEvent::CrateDropped { .. }))
            .collect()
    };
    let first = drops(&mut action_game(settings.clone()));
    let second = drops(&mut action_game(settings));
    assert!(!first.is_empty());
    assert_eq!(first, second);
}

#[test]
fn crate_falls_and_lands() {
    let mut game = action_game(duel_settings());
    game.spawn_crate(IVec2 { x: 100, y: 0 }, CrateKind::Health);
    let mut landed = false;
    for _ in 0..2 * 270 {
        game.step(&idle());
        if game.crates().first().is_some_and(|supply| supply.grounded) {
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert_eq!(game.crates()[0].rect().max_y, ground_top(&game) - 1);
    assert_eq!(game.crates()[0].rect().width(), CRATE_SIZE);
}

fn damaged_game() -> Game {
    let mut game = action_game(duel_settings());
    mine_beside_first_unit(&mut game, 3);
    collect_events(&mut game, 400);
    assert!(game.units()[0].hp < game.settings().unit_hp);
    assert_eq!(game.phase(), Phase::Action);
    game
}

#[test]
fn health_crate_heals_capped() {
    let mut game = damaged_game();
    let max_hp = game.settings().unit_hp;
    let before = game.units()[0].hp;
    game.spawn_crate(first_unit_corner(&game), CrateKind::Health);
    let events = tick_events(&mut game);
    assert_eq!(game.units()[0].hp, (before + CRATE_HEAL).min(max_hp));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CratePicked {
            unit: 0,
            kind: CrateKind::Health
        }
    )));
    for _ in 0..3 {
        game.spawn_crate(first_unit_corner(&game), CrateKind::Health);
    }
    tick_events(&mut game);
    assert_eq!(game.units()[0].hp, max_hp);
    assert!(game.crates().is_empty());
}

#[test]
fn ammo_crate_adds_one() {
    let mut game = action_game(duel_settings());
    let dynamite = game.ammo(0, WeaponKind::Dynamite);
    let rocket = game.ammo(0, WeaponKind::Rocket);
    assert_eq!(rocket, -1);
    game.spawn_crate(
        first_unit_corner(&game),
        CrateKind::Ammo(WeaponKind::Dynamite),
    );
    game.spawn_crate(
        first_unit_corner(&game),
        CrateKind::Ammo(WeaponKind::Rocket),
    );
    tick_events(&mut game);
    assert_eq!(game.ammo(0, WeaponKind::Dynamite), dynamite + 1);
    assert_eq!(game.ammo(0, WeaponKind::Rocket), rocket);
    assert!(game.crates().is_empty());
}

#[test]
fn explosion_destroys_crate() {
    let mut game = action_game(duel_settings());
    let active = usize::from(game.active_unit().expect("active unit"));
    let rect = game.units()[active].rect();
    game.spawn_crate(
        IVec2 {
            x: rect.max_x + 4,
            y: ground_top(&game) - CRATE_SIZE,
        },
        CrateKind::Health,
    );
    collect_events(&mut game, 5);
    assert!(game.crates()[0].grounded);
    for _ in 0..90 {
        game.step(&held(Buttons::DOWN));
    }
    let mut events = Vec::new();
    for _ in 0..5 {
        game.step(&held(Buttons::FIRE));
        events.extend(game.drain_events());
    }
    events.extend(collect_events(&mut game, 60));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::CrateDestroyed { .. }))
    );
    assert!(game.crates().is_empty());
}
