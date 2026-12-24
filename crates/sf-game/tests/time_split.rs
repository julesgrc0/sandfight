mod support;

use sf_core::{IRect, IVec2};
use sf_game::tuning::POWER_TICKS;
use sf_game::{
    Buttons, Command, CrateKind, CrateRate, DevCommand, DevPlane, Flyover, FlyoverKind, Game,
    GameEvent, GameSettings, Mine, Motion, Phase, Season, SeasonMode, SupplyCrate,
    TIME_CHOICE_GUARD_TICKS, TIME_CHOICE_TICKS, TerrainMode, TickInput, TimeStage, Unit,
    WeaponKind,
};
use sf_sim::{Material, World};
use support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};

const SHOOTER: u8 = 0;
const ENEMY: u8 = 1;
const HOMES: [i32; 2] = [200, 300];
const HOLE_A: i32 = 60;
const HOLE_B: i32 = 420;
const GROUND: i32 = 200;
const LIMIT: u32 = 5000;

fn settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        ..calm_settings()
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn skip_to_shooter(game: &mut Game) {
    for _ in 0..game.units().len() {
        if game.active_unit() == Some(SHOOTER) {
            return;
        }
        let current = game.active_unit();
        game.step(&command(Command::SkipTurn));
        assert!(step_until(game, LIMIT, |game| {
            game.phase() == Phase::Action && game.active_unit() != current
        }));
    }
    assert_eq!(game.active_unit(), Some(SHOOTER));
}

fn ready_on(settings: GameSettings, map: &World, height: i32) -> Game {
    ready_with(settings, map, height, &HOMES)
}

fn ready_with(settings: GameSettings, map: &World, height: i32, homes: &[i32]) -> Game {
    let spawns: Vec<IVec2> = homes.iter().map(|&x| IVec2 { x, y: height }).collect();
    let mut game = Game::with_spawns(settings, homes.len(), map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    skip_to_shooter(&mut game);
    game.drain_events();
    game
}

fn ready(settings: GameSettings) -> Game {
    ready_on(settings, &flat_map(), 0)
}

fn swallow(game: &mut Game) {
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    assert_eq!(game.selected_weapon(), WeaponKind::TimePill);
    game.step(&held(Buttons::FIRE));
    assert_eq!(stage(game), Some(TimeStage::First));
}

fn opened(settings: GameSettings) -> Game {
    let mut game = ready(settings);
    swallow(&mut game);
    game
}

fn stage(game: &Game) -> Option<TimeStage> {
    game.time_split().map(|split| split.stage)
}

fn shown(game: &Game) -> u8 {
    game.time_split().expect("split").shown
}

fn finish(game: &mut Game, input: TickInput) -> Vec<GameEvent> {
    let started = stage(game);
    let mut events = game.drain_events();
    for _ in 0..LIMIT {
        if stage(game) != started {
            return events;
        }
        game.step(&input);
        events.extend(game.drain_events());
    }
    panic!("the action never ended: {:?}", game.phase());
}

fn skip(game: &mut Game) -> Vec<GameEvent> {
    game.step(&idle());
    game.step(&command(Command::SkipTurn));
    finish(game, idle())
}

fn strike(game: &mut Game, x: i32) -> Vec<GameEvent> {
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
    assert_eq!(game.selected_weapon(), WeaponKind::Airstrike);
    game.step(&command(Command::SetTarget(IVec2 { x, y: GROUND })));
    game.step(&held(Buttons::FIRE));
    finish(game, idle())
}

fn rocket(game: &mut Game) {
    game.step(&idle());
    for _ in 0..20 {
        game.step(&held(Buttons::UP));
    }
    for _ in 0..30 {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
    finish(game, idle());
}

fn show(game: &mut Game, index: u8) {
    let button = if index == 0 {
        Buttons::LEFT
    } else {
        Buttons::RIGHT
    };
    game.step(&idle());
    game.step(&held(button));
    assert_eq!(shown(game), index);
    game.step(&idle());
}

fn choose(game: &mut Game, index: u8) -> Vec<GameEvent> {
    assert_eq!(game.phase(), Phase::TimeChoice);
    show(game, index);
    for _ in 0..TIME_CHOICE_GUARD_TICKS {
        game.step(&idle());
    }
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert_eq!(stage(game), None);
    game.drain_events()
}

fn dug(game: &Game, x: i32) -> bool {
    (x - 20..=x + 20).any(|column| game.world().material(column, GROUND) != Material::Rock)
}

fn unit(game: &Game, id: u8) -> &Unit {
    &game.units()[usize::from(id)]
}

#[derive(PartialEq, Debug)]
struct Instant {
    world: u64,
    units: Vec<Unit>,
    ammo: Vec<i8>,
    wind: i32,
    mines: Vec<Mine>,
    crates: Vec<SupplyCrate>,
    ticks_left: u32,
}

fn instant(game: &Game) -> Instant {
    Instant {
        world: game.world().checksum(),
        units: game.units().to_vec(),
        ammo: game
            .units()
            .iter()
            .flat_map(|unit| WeaponKind::ALL.map(|weapon| game.ammo(unit.id, weapon)))
            .collect(),
        wind: game.wind(),
        mines: game.mines().to_vec(),
        crates: game.crates().to_vec(),
        ticks_left: game.phase_ticks_left(),
    }
}

#[test]
fn both_actions_start_from_the_same_instant() {
    let mut game = ready(GameSettings {
        wind: true,
        ..settings()
    });
    game.apply_dev(DevCommand::SpawnCrate {
        at: IVec2 { x: 350, y: 100 },
        kind: CrateKind::Health,
    });
    swallow(&mut game);
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    assert_eq!(game.shots_left(), 1);
    assert_eq!(game.target(), None);
    let first = instant(&game);
    assert_eq!(first.crates.len(), 1);
    rocket(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    assert_eq!(instant(&game), first);
}

#[test]
fn the_same_inputs_give_the_same_future() {
    let mut game = opened(GameSettings {
        wind: true,
        ..settings()
    });
    rocket(&mut game);
    rocket(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    let second = (game.world().checksum(), game.units().to_vec());
    show(&mut game, 0);
    let first = (game.world().checksum(), game.units().to_vec());
    assert_eq!(first, second);
}

#[test]
fn skipping_the_first_action_starts_the_second() {
    let mut game = opened(settings());
    let events = skip(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    assert_eq!(game.phase(), Phase::Action);
    let tail = &events[events.len() - 2..];
    assert_eq!(
        tail,
        [
            GameEvent::PhaseChanged(Phase::Action),
            GameEvent::TimeRewound {
                stage: TimeStage::Second
            },
        ]
    );
    let events = skip(&mut game);
    assert_eq!(game.phase(), Phase::TimeChoice);
    assert_eq!(game.phase_ticks_left(), TIME_CHOICE_TICKS);
    assert_eq!(shown(&game), 1);
    let tail = &events[events.len() - 3..];
    assert_eq!(
        tail,
        [
            GameEvent::PhaseChanged(Phase::TimeChoice),
            GameEvent::TimeRewound {
                stage: TimeStage::Choice
            },
            GameEvent::FutureShown { index: 1 },
        ]
    );
}

#[test]
fn rewinding_keeps_the_tick_monotonic() {
    let mut game = opened(settings());
    let mut tick = game.tick();
    let mut seen = Vec::new();
    for step in 0..LIMIT {
        if stage(&game).is_none() {
            break;
        }
        let input = match (stage(&game), step % 7) {
            (Some(TimeStage::Choice), 2) => held(Buttons::LEFT),
            (Some(TimeStage::Choice), 4) => held(Buttons::RIGHT),
            (Some(TimeStage::Choice), _) => idle(),
            (_, 3) => command(Command::SkipTurn),
            _ => idle(),
        };
        game.step(&input);
        tick += 1;
        assert_eq!(game.tick(), tick);
        seen.extend(game.drain_events());
    }
    assert_eq!(stage(&game), None);
    assert!(seen.contains(&GameEvent::FutureShown { index: 0 }));
    assert!(
        seen.iter()
            .any(|event| matches!(event, GameEvent::FutureChosen { .. }))
    );
}

#[test]
fn the_chosen_future_becomes_real() {
    for index in [0, 1] {
        let mut game = opened(settings());
        strike(&mut game, HOLE_A);
        assert!(!dug(&game, HOLE_A));
        strike(&mut game, HOLE_B);
        assert!(dug(&game, HOLE_B) && !dug(&game, HOLE_A));
        show(&mut game, 0);
        assert!(dug(&game, HOLE_A) && !dug(&game, HOLE_B));
        let events = choose(&mut game, index);
        assert!(events.contains(&GameEvent::FutureChosen { index }));
        assert_eq!(game.phase(), Phase::TurnIntro);
        assert_eq!(dug(&game, HOLE_A), index == 0);
        assert_eq!(dug(&game, HOLE_B), index == 1);
    }
}

fn pick(game: &mut Game, weapon: WeaponKind) {
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
}

fn next_action(game: &mut Game) {
    to_phase(game, Phase::Action);
    game.drain_events();
}

fn pass(game: &mut Game) {
    let current = game.active_unit();
    game.step(&command(Command::SkipTurn));
    assert!(step_until(game, LIMIT, |game| {
        game.phase() == Phase::Action && game.active_unit() != current
    }));
}

#[test]
fn the_chosen_future_decides_the_remembered_weapon() {
    for (index, kept) in [(0, WeaponKind::Rifle), (1, WeaponKind::Dynamite)] {
        let mut game = ready(settings());
        pass(&mut game);
        pick(&mut game, WeaponKind::Grenade);
        pass(&mut game);
        swallow(&mut game);
        pick(&mut game, WeaponKind::Rifle);
        skip(&mut game);
        assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
        pick(&mut game, WeaponKind::Dynamite);
        skip(&mut game);
        choose(&mut game, index);
        next_action(&mut game);
        assert_eq!(game.selected_weapon(), WeaponKind::Grenade);
        pass(&mut game);
        assert_eq!(game.active_unit(), Some(SHOOTER));
        assert_eq!(game.selected_weapon(), kept);
    }
}

#[test]
fn both_arrows_together_change_nothing() {
    let mut game = opened(settings());
    skip(&mut game);
    skip(&mut game);
    game.step(&idle());
    game.step(&held(Buttons::LEFT | Buttons::RIGHT));
    assert_eq!(shown(&game), 1);
    assert!(game.drain_events().is_empty());
}

#[test]
fn a_unit_killed_in_the_other_future_lives() {
    for index in [0, 1] {
        let mut game = opened(GameSettings {
            unit_hp: 10,
            ..settings()
        });
        strike(&mut game, HOMES[1]);
        assert!(unit(&game, ENEMY).alive);
        skip(&mut game);
        assert!(unit(&game, ENEMY).alive);
        show(&mut game, 0);
        assert!(!unit(&game, ENEMY).alive);
        choose(&mut game, index);
        assert_eq!(unit(&game, ENEMY).alive, index == 1);
    }
}

#[test]
fn ammo_spent_in_the_other_future_comes_back() {
    for index in [0, 1] {
        let mut game = opened(settings());
        strike(&mut game, HOLE_A);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::Airstrike), 1);
        skip(&mut game);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::Airstrike), 1);
        show(&mut game, 0);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::Airstrike), 0);
        choose(&mut game, index);
        assert_eq!(
            game.ammo(SHOOTER, WeaponKind::Airstrike),
            i8::from(index == 1)
        );
    }
}

#[test]
fn a_clone_only_exists_in_its_own_future() {
    for index in [0, 1] {
        let mut game = opened(settings());
        let health = unit(&game, ENEMY).hp;
        game.step(&idle());
        game.step(&command(Command::SelectWeapon(WeaponKind::Clone)));
        for _ in 0..POWER_TICKS {
            game.step(&held(Buttons::FIRE));
        }
        assert_eq!(game.walkers().len(), 1);
        finish(&mut game, idle());
        assert_eq!(stage(&game), Some(TimeStage::Second));
        assert!(game.walkers().is_empty());
        assert_eq!(game.ammo(SHOOTER, WeaponKind::Clone), 1);
        assert_eq!(unit(&game, ENEMY).hp, health);
        skip(&mut game);
        show(&mut game, 0);
        assert!(game.walkers().is_empty());
        assert!(unit(&game, ENEMY).hp < health);
        assert!(Game::load(&game.save()).is_ok());
        choose(&mut game, index);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::Clone), i8::from(index == 1));
        assert_eq!(unit(&game, ENEMY).hp == health, index == 1);
    }
}

#[test]
fn the_timeout_keeps_the_shown_future() {
    let mut game = opened(settings());
    strike(&mut game, HOLE_A);
    strike(&mut game, HOLE_B);
    game.drain_events();
    for _ in 1..TIME_CHOICE_TICKS {
        game.step(&idle());
    }
    assert_eq!(game.phase(), Phase::TimeChoice);
    assert!(game.drain_events().is_empty());
    game.step(&idle());
    assert!(
        game.drain_events()
            .contains(&GameEvent::FutureChosen { index: 1 })
    );
    assert_eq!(stage(&game), None);
    assert_eq!(game.phase(), Phase::TurnIntro);
    assert!(dug(&game, HOLE_B) && !dug(&game, HOLE_A));
}

#[test]
fn holding_fire_does_not_choose_at_once() {
    let mut game = opened(settings());
    skip(&mut game);
    game.step(&idle());
    game.step(&command(Command::SkipTurn));
    finish(&mut game, held(Buttons::FIRE));
    for _ in 0..TIME_CHOICE_GUARD_TICKS * 3 {
        game.step(&held(Buttons::FIRE));
    }
    assert_eq!(game.phase(), Phase::TimeChoice);

    let mut game = opened(settings());
    skip(&mut game);
    skip(&mut game);
    for _ in 1..TIME_CHOICE_GUARD_TICKS {
        game.step(&idle());
    }
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.phase(), Phase::TimeChoice);
    game.step(&idle());
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.phase(), Phase::TurnIntro);
}

#[test]
fn the_pill_cannot_be_nested() {
    let mut settings = settings();
    settings.ammo[WeaponKind::TimePill.index()] = 2;
    let mut game = opened(settings);
    assert_eq!(game.ammo(SHOOTER, WeaponKind::TimePill), 1);
    game.drain_events();
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    game.step(&held(Buttons::FIRE));
    assert_eq!(stage(&game), Some(TimeStage::First));
    assert_eq!(game.ammo(SHOOTER, WeaponKind::TimePill), 1);
    assert!(
        !game
            .drain_events()
            .contains(&GameEvent::TimePillTaken { unit: SHOOTER })
    );
}

#[test]
fn the_pill_is_spent_in_both_futures() {
    for index in [0, 1] {
        let mut game = ready(settings());
        game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
        game.drain_events();
        game.step(&held(Buttons::FIRE));
        let events = game.drain_events();
        assert!(events.contains(&GameEvent::TimePillTaken { unit: SHOOTER }));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::WeaponFired { .. }))
        );
        assert_eq!(game.ammo(SHOOTER, WeaponKind::TimePill), 0);
        skip(&mut game);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::TimePill), 0);
        skip(&mut game);
        choose(&mut game, index);
        assert_eq!(game.ammo(SHOOTER, WeaponKind::TimePill), 0);
    }
}

fn round_over(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::RoundOver { .. }))
}

#[test]
fn a_victory_waits_for_the_choice() {
    for index in [0, 1] {
        let mut game = opened(GameSettings {
            unit_hp: 10,
            ..settings()
        });
        let mut before = strike(&mut game, HOMES[1]);
        before.extend(skip(&mut game));
        assert!(!round_over(&before));
        assert_eq!(game.phase(), Phase::TimeChoice);
        let after = choose(&mut game, index);
        assert_eq!(round_over(&after), index == 0);
        let expected = if index == 0 {
            Phase::RoundOver
        } else {
            Phase::TurnIntro
        };
        assert_eq!(game.phase(), expected);
    }
}

#[test]
fn damage_keeps_its_author() {
    let mut game = opened(settings());
    let first = strike(&mut game, HOMES[1]);
    let second = strike(&mut game, HOMES[1]);
    for events in [first, second] {
        let authors: Vec<Option<u8>> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::UnitDamaged { unit, by, .. } if *unit == ENEMY => Some(*by),
                _ => None,
            })
            .collect();
        assert!(!authors.is_empty());
        assert!(authors.iter().all(|&by| by == Some(SHOOTER)), "{authors:?}");
    }
    assert_eq!(unit(&game, ENEMY).last_attacker, Some(SHOOTER));
    show(&mut game, 0);
    assert_eq!(unit(&game, ENEMY).last_attacker, Some(SHOOTER));
}

fn plane(game: &Game, kind: FlyoverKind) -> &Flyover {
    game.flyovers()
        .iter()
        .find(|flyover| flyover.kind == kind)
        .expect("plane")
}

fn column(game: &Game, kind: FlyoverKind) -> i32 {
    plane(game, kind).center_x(game.tick(), game.world().width())
}

#[test]
fn planes_resume_after_a_rewind() {
    let mut game = ready(settings());
    game.apply_dev(DevCommand::Plane {
        kind: DevPlane::Supply,
        from_left: true,
        x: 400,
    });
    for _ in 0..20 {
        game.step(&idle());
    }
    swallow(&mut game);
    let start = column(&game, FlyoverKind::Supply);
    skip(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    assert_eq!(column(&game, FlyoverKind::Supply), start);
    game.step(&idle());
    game.step(&command(Command::SkipTurn));
    assert!(step_until(&mut game, LIMIT, |game| {
        game.crates()
            .iter()
            .any(|supply| supply.pos.y > GROUND - 50)
    }));
    game.apply_dev(DevCommand::Plane {
        kind: DevPlane::Transport,
        from_left: true,
        x: 0,
    });
    finish(&mut game, idle());
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    let held_at = column(&game, FlyoverKind::Transport);
    for _ in 0..100 {
        game.step(&idle());
    }
    assert_eq!(column(&game, FlyoverKind::Transport), held_at);
    show(&mut game, 0);
    show(&mut game, 1);
    assert_eq!(column(&game, FlyoverKind::Transport), held_at);
}

#[test]
fn a_roped_unit_can_take_the_pill() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(0, 140, 479, 144), Material::Rock);
    let mut game = ready_on(settings(), &map, 150);
    game.step(&command(Command::SelectWeapon(WeaponKind::Grapple)));
    for _ in 0..90 {
        game.step(&held(Buttons::UP));
    }
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    assert!(game.rope().is_some());
    assert_eq!(game.phase(), Phase::Action);
    swallow(&mut game);
    for expected in [TimeStage::First, TimeStage::Second] {
        assert_eq!(stage(&game), Some(expected));
        assert!(game.rope().is_some());
        assert_eq!(unit(&game, SHOOTER).motion, Motion::Roped);
        skip(&mut game);
    }
    assert_eq!(stage(&game), Some(TimeStage::Choice));
}

#[test]
fn the_season_is_the_same_in_both_futures() {
    let mut game = opened(GameSettings {
        terrain: TerrainMode::Generated,
        seasons: SeasonMode::Fixed(Season::Hiver),
        ..settings()
    });
    assert_eq!(game.season(), Some(Season::Hiver));
    rocket(&mut game);
    rocket(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    let second = game.world().checksum();
    show(&mut game, 0);
    assert_eq!(game.world().checksum(), second);
}

#[test]
fn the_pill_works_on_the_last_tick_of_the_turn() {
    let mut game = ready(settings());
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    while game.phase_ticks_left() > 1 {
        game.step(&idle());
    }
    game.step(&held(Buttons::FIRE));
    assert_eq!(stage(&game), Some(TimeStage::First));
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(
        game.phase_ticks_left(),
        GameSettings::ticks(game.settings().turn_seconds)
    );
}

#[test]
fn held_fire_does_not_shoot_after_a_rewind() {
    let mut game = opened(settings());
    game.step(&idle());
    game.step(&command(Command::SkipTurn));
    finish(&mut game, held(Buttons::FIRE));
    assert_eq!(stage(&game), Some(TimeStage::Second));
    for _ in 0..30 {
        game.step(&held(Buttons::FIRE));
    }
    assert!(!game.charging());
    assert_eq!(game.phase(), Phase::Action);
    game.step(&idle());
    game.step(&held(Buttons::FIRE));
    assert!(game.charging());
}

#[test]
fn a_shooter_killed_in_the_first_future_plays_the_second() {
    for index in [0, 1] {
        let mut game = opened(GameSettings {
            unit_hp: 10,
            ..settings()
        });
        strike(&mut game, HOMES[0]);
        assert_eq!(stage(&game), Some(TimeStage::Second));
        assert!(unit(&game, SHOOTER).alive);
        skip(&mut game);
        show(&mut game, 0);
        assert!(!unit(&game, SHOOTER).alive);
        choose(&mut game, index);
        assert_eq!(unit(&game, SHOOTER).alive, index == 1);
    }
}

const THIRD: u8 = 2;

fn trio() -> Game {
    let mut game = ready_with(settings(), &flat_map(), 0, &[HOMES[0], HOMES[1], 120]);
    swallow(&mut game);
    game
}

fn dead(game: &Game, id: u8) -> bool {
    !unit(game, id).alive && unit(game, id).hp == 0
}

fn next_turn(game: &mut Game) -> Vec<GameEvent> {
    let mut events = game.drain_events();
    for _ in 0..LIMIT {
        if game.phase() == Phase::TurnIntro {
            return events;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    panic!("no next turn: {:?}", game.phase());
}

fn fire_strike(game: &mut Game, x: i32) {
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
    game.step(&command(Command::SetTarget(IVec2 { x, y: GROUND })));
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.phase(), Phase::Retreat);
    game.step(&idle());
}

fn scripted(step: u32) -> TickInput {
    match step % 50 {
        3 => held(Buttons::LEFT),
        9 => held(Buttons::RIGHT),
        15..25 => held(Buttons::UP),
        30..40 => held(Buttons::FIRE),
        45 if step % 100 == 45 => command(Command::SkipTurn),
        _ => idle(),
    }
}

fn assert_reloads(game: &Game) {
    let mut original = game.clone();
    let mut loaded = Game::load(&original.save()).expect("loaded");
    assert_eq!(loaded.checksum(), original.checksum());
    for step in 0..300 {
        original.step(&scripted(step));
        loaded.step(&scripted(step));
        assert_eq!(loaded.checksum(), original.checksum(), "step {step}");
    }
}

#[test]
fn a_split_game_survives_save_and_load() {
    let mut game = opened(settings());
    assert_reloads(&game);
    strike(&mut game, HOLE_A);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    assert_reloads(&game);
    strike(&mut game, HOLE_B);
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    assert_reloads(&game);
    show(&mut game, 0);
    assert_reloads(&game);
}

#[test]
fn leaving_during_the_choice_ends_it() {
    for index in [0, 1] {
        let mut game = trio();
        strike(&mut game, HOLE_A);
        strike(&mut game, HOLE_B);
        show(&mut game, index);
        game.forfeit(SHOOTER);
        assert_eq!(stage(&game), None);
        assert_eq!(game.phase(), Phase::Resolve);
        assert!(dead(&game, SHOOTER));
        next_turn(&mut game);
        assert_ne!(game.active_player(), Some(SHOOTER));
        assert_eq!(dug(&game, HOLE_A), index == 0);
        assert_eq!(dug(&game, HOLE_B), index == 1);
        assert!(dead(&game, SHOOTER));
    }
}

fn leaves_during_an_action(mut game: Game) {
    fire_strike(&mut game, HOLE_B);
    game.forfeit(SHOOTER);
    assert_eq!(stage(&game), None);
    assert_eq!(game.phase(), Phase::Resolve);
    let events = next_turn(&mut game);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::TimeRewound { .. }))
    );
    assert!(dug(&game, HOLE_B) && !dug(&game, HOLE_A));
    assert!(dead(&game, SHOOTER));
    assert_ne!(game.active_player(), Some(SHOOTER));
}

#[test]
fn leaving_during_the_first_action_closes_the_split() {
    leaves_during_an_action(trio());
}

#[test]
fn leaving_during_the_second_action_closes_the_split() {
    let mut game = trio();
    strike(&mut game, HOLE_A);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    leaves_during_an_action(game);
}

#[test]
fn a_departed_player_stays_dead_after_a_rewind() {
    let mut game = trio();
    game.drain_events();
    game.forfeit(THIRD);
    assert!(dead(&game, THIRD));
    game.drain_events();
    let events = skip(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    assert!(dead(&game, THIRD));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::UnitDied { .. }))
    );
    skip(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    assert!(dead(&game, THIRD));
    show(&mut game, 0);
    assert!(dead(&game, THIRD));
    show(&mut game, 1);
    assert!(dead(&game, THIRD));
    choose(&mut game, 0);
    assert!(dead(&game, THIRD));
}

#[test]
fn a_player_leaving_during_the_choice_stays_dead_in_both_futures() {
    for index in [0, 1] {
        let mut game = trio();
        skip(&mut game);
        skip(&mut game);
        assert_eq!(stage(&game), Some(TimeStage::Choice));
        game.forfeit(THIRD);
        assert_eq!(game.phase(), Phase::TimeChoice);
        for future in [0, 1] {
            show(&mut game, future);
            assert!(dead(&game, THIRD));
            assert!(Game::load(&game.save()).is_ok());
        }
        choose(&mut game, index);
        assert!(dead(&game, THIRD));
        assert_eq!(game.active_player(), Some(ENEMY));
    }
}

#[test]
fn the_last_opponent_leaving_during_the_choice_gives_the_round() {
    let mut game = opened(settings());
    skip(&mut game);
    skip(&mut game);
    game.forfeit(ENEMY);
    assert_eq!(stage(&game), Some(TimeStage::Choice));
    let events = choose(&mut game, 0);
    assert!(events.contains(&GameEvent::RoundOver {
        winner: Some(SHOOTER)
    }));
    assert_eq!(game.phase(), Phase::RoundOver);
}

#[test]
fn leaving_while_drilling_closes_the_split() {
    let mut game = trio();
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(WeaponKind::Drill)));
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    game.forfeit(SHOOTER);
    assert!(game.drill().is_none());
    assert_eq!(stage(&game), None);
    assert_eq!(game.phase(), Phase::Resolve);
    assert!(Game::load(&game.save()).is_ok());
}
