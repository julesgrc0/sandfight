use crate::support::turns;

use crate::support::{calm_settings, flat_map, held, idle, step_until, to_phase};
use sf_core::IVec2;
use sf_game::bot_time::CHOICE_DWELL_TICKS;
use sf_game::{
    Bot, BotLevel, Buttons, Command, CrateRate, Facing, Game, GameEvent, GameSettings, Personality,
    Phase, TIME_CHOICE_TICKS, TickInput, TimeStage, WeaponKind,
};
use turns::{active_player, ammo_of, bots_of, hp_of_player, run_turn, subject_first};

const SHOOTER: u8 = 0;
const SHOOTER_X: i32 = 200;
const ENEMY_X: i32 = 310;
const GROUND: i32 = 200;
const SEED: u64 = 7;
const LIMIT: u32 = 20_000;
const STURDY_HP: i32 = 500;
const SURE_KILL_HP: i32 = 10;
const WARM_UP_TURNS: u32 = 2;
const TURNS_TO_TRY: u32 = 8;

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn stage(game: &Game) -> Option<TimeStage> {
    game.time_split().map(|split| split.stage)
}

fn duel(unit_hp: i32) -> Game {
    duel_with(duel_settings(unit_hp))
}

fn duel_settings(unit_hp: i32) -> GameSettings {
    GameSettings {
        units_per_player: 1,
        unit_hp,
        crates: CrateRate::Off,
        ..calm_settings()
    }
}

fn duel_with(settings: GameSettings) -> Game {
    let spawns = [IVec2 { x: SHOOTER_X, y: 0 }, IVec2 { x: ENEMY_X, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    if game.active_unit() != Some(SHOOTER) {
        skip_turn(&mut game);
    }
    assert_eq!(game.active_unit(), Some(SHOOTER));
    game.drain_events();
    game
}

fn skip_turn(game: &mut Game) {
    let turn = game.turns_played();
    game.step(&command(Command::SkipTurn));
    assert!(step_until(game, LIMIT, |game| {
        game.phase() == Phase::Action && game.turns_played() != turn
    }));
}

fn finish_stage(game: &mut Game) {
    let started = stage(game);
    assert!(step_until(game, LIMIT, |game| stage(game) != started));
}

fn skip_stage(game: &mut Game) {
    game.step(&idle());
    game.step(&command(Command::SkipTurn));
    finish_stage(game);
}

fn strike_stage(game: &mut Game, x: i32) {
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
    game.step(&command(Command::SetTarget(IVec2 { x, y: GROUND })));
    game.step(&held(Buttons::FIRE));
    finish_stage(game);
}

fn swallowed(unit_hp: i32) -> Game {
    let mut game = duel(unit_hp);
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    game.step(&held(Buttons::FIRE));
    assert_eq!(stage(&game), Some(TimeStage::First));
    game
}

fn choice(unit_hp: i32, strikes: [Option<i32>; 2]) -> Game {
    let mut game = swallowed(unit_hp);
    for strike in strikes {
        match strike {
            Some(x) => strike_stage(&mut game, x),
            None => skip_stage(&mut game),
        }
    }
    assert!(step_until(&mut game, LIMIT, |game| game.phase() == Phase::TimeChoice));
    game.drain_events();
    game
}

fn let_the_bot_choose(game: &mut Game) -> (u8, u32) {
    let mut bot = Bot::new(SHOOTER, BotLevel::Moyen, SEED).with_personality(Personality::Artilleur);
    let mut ticks = 0;
    let mut chosen = None;
    while game.phase() == Phase::TimeChoice {
        let input = bot.input(game);
        game.step(&input);
        ticks += 1;
        for event in game.drain_events() {
            if let GameEvent::FutureChosen { index } = event {
                chosen = Some(index);
            }
        }
        assert!(ticks <= TIME_CHOICE_TICKS);
    }
    (chosen.expect("a chosen future"), ticks)
}

fn assert_chooses(mut game: Game, expected: u8) {
    let (chosen, ticks) = let_the_bot_choose(&mut game);
    assert_eq!(chosen, expected);
    assert!(ticks >= 2 * CHOICE_DWELL_TICKS, "{ticks}");
    assert!(ticks < 300, "{ticks}");
}

#[test]
fn a_bot_keeps_the_better_future() {
    assert_chooses(choice(100, [Some(ENEMY_X), None]), 0);
    assert_chooses(choice(100, [None, Some(ENEMY_X)]), 1);
}

#[test]
fn a_bot_never_keeps_the_future_where_it_died() {
    assert_chooses(choice(SURE_KILL_HP, [Some(SHOOTER_X), None]), 1);
    assert_chooses(choice(SURE_KILL_HP, [None, Some(SHOOTER_X)]), 0);
}

#[test]
fn a_bot_arriving_while_the_first_future_is_shown_still_compares_both() {
    let mut game = choice(100, [None, Some(ENEMY_X)]);
    game.step(&held(Buttons::LEFT));
    game.step(&idle());
    assert_eq!(game.time_split().expect("split").shown, 0);
    assert_chooses(game, 1);
}

#[test]
fn a_new_bot_finishes_a_split_loaded_midway() {
    let mut game = swallowed(STURDY_HP);
    skip_stage(&mut game);
    assert_eq!(stage(&game), Some(TimeStage::Second));
    let mut game = Game::load(&game.save()).expect("loaded");
    let turn = game.turns_played();
    let mut bot = Bot::new(SHOOTER, BotLevel::Fort, SEED).with_personality(Personality::Artilleur);
    let mut events = Vec::new();
    for _ in 0..LIMIT {
        if game.turns_played() != turn {
            break;
        }
        let input = bot.input(&game);
        game.step(&input);
        events.extend(game.drain_events());
    }
    assert_ne!(game.turns_played(), turn);
    assert!(events.contains(&GameEvent::FutureChosen { index: 1 }));
}

#[derive(Debug, PartialEq)]
struct Shot {
    weapon: WeaponKind,
    facing: Facing,
    aim_degrees: i32,
    power: u32,
}

#[derive(Default)]
struct PillTurn {
    inputs: Vec<TickInput>,
    taken: bool,
    fired: Vec<(Option<TimeStage>, Shot)>,
    chosen: usize,
}

impl PillTurn {
    fn first_of(&self, wanted: TimeStage) -> Option<&Shot> {
        self.fired
            .iter()
            .find(|(stage, _)| *stage == Some(wanted))
            .map(|(_, shot)| shot)
    }
}

fn warmed_up(game: &mut Game, bot: &mut Bot) {
    for _ in 0..WARM_UP_TURNS {
        bot.input(game);
        skip_turn(game);
        skip_turn(game);
    }
    game.drain_events();
}

fn play_bot_turn(game: &mut Game, bot: &mut Bot) -> PillTurn {
    let turn = game.turns_played();
    let mut played = PillTurn::default();
    for _ in 0..LIMIT {
        if game.turns_played() != turn || game.phase() == Phase::MatchOver {
            return played;
        }
        let input = bot.input(game);
        let before = stage(game);
        let power = game.power();
        game.step(&input);
        played.inputs.push(input);
        for event in game.drain_events() {
            match event {
                GameEvent::TimePillTaken { .. } => played.taken = true,
                GameEvent::FutureChosen { .. } => played.chosen += 1,
                GameEvent::WeaponFired { unit, weapon } => {
                    let shooter = &game.units()[usize::from(unit)];
                    played.fired.push((
                        before,
                        Shot {
                            weapon,
                            facing: shooter.facing,
                            aim_degrees: shooter.aim_degrees,
                            power,
                        },
                    ));
                }
                _ => {}
            }
        }
    }
    panic!("turn never ended");
}

fn until_the_pill(level: BotLevel) -> PillTurn {
    let mut settings = duel_settings(STURDY_HP);
    settings.ammo[WeaponKind::LavaCocktail.index()] = 0;
    let mut game = duel_with(settings);
    let mut bot = Bot::new(SHOOTER, level, SEED)
        .with_personality(Personality::Artilleur)
        .with_pill_chance(1, 1);
    let mut inputs = Vec::new();
    for _ in 0..TURNS_TO_TRY {
        let mut played = play_bot_turn(&mut game, &mut bot);
        inputs.append(&mut played.inputs);
        if played.taken {
            played.inputs = inputs;
            return played;
        }
        assert!(step_until(&mut game, LIMIT, |game| game.phase() == Phase::Action));
        skip_turn(&mut game);
    }
    PillTurn {
        inputs,
        ..PillTurn::default()
    }
}

#[test]
fn a_bot_takes_the_pill_and_plays_two_different_turns() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let played = until_the_pill(level);
        assert!(played.taken, "{level:?}");
        let first = played.first_of(TimeStage::First).expect("first shot");
        let second = played.first_of(TimeStage::Second).expect("second shot");
        assert_ne!(first, second, "{level:?}");
        assert_eq!(played.chosen, 1, "{level:?}");
    }
}

#[test]
fn a_weak_bot_never_takes_the_pill() {
    assert!(!until_the_pill(BotLevel::Faible).taken);
}

#[test]
fn a_bot_waits_two_turns_before_the_pill() {
    let mut game = duel(STURDY_HP);
    let mut bot = Bot::new(SHOOTER, BotLevel::Fort, SEED)
        .with_personality(Personality::Artilleur)
        .with_pill_chance(1, 1);
    let turn = game.turns_played();
    let mut events = Vec::new();
    for _ in 0..LIMIT {
        if game.turns_played() != turn {
            break;
        }
        let input = bot.input(&game);
        game.step(&input);
        events.extend(game.drain_events());
    }
    assert_ne!(game.turns_played(), turn);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::TimePillTaken { .. }))
    );
}

#[test]
fn a_pill_is_not_wasted_on_a_sure_kill() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut game = duel(SURE_KILL_HP);
        let mut bot = Bot::new(SHOOTER, level, SEED)
            .with_personality(Personality::Artilleur)
            .with_pill_chance(1, 1);
        warmed_up(&mut game, &mut bot);
        let played = play_bot_turn(&mut game, &mut bot);
        assert!(!played.taken, "{level:?}");
        assert!(!played.fired.is_empty(), "{level:?}");
    }
}

#[test]
fn matches_with_pills_are_reproducible() {
    let first = until_the_pill(BotLevel::Moyen);
    let second = until_the_pill(BotLevel::Moyen);
    assert!(first.taken);
    assert_eq!(first.inputs, second.inputs);
}

#[test]
fn matches_between_bots_with_pills_keep_moving() {
    let ammo = ammo_of(&[(WeaponKind::Rocket, -1), (WeaponKind::TimePill, -1)]);
    let spawn = |x| IVec2 { x, y: 0 };
    let mut game = subject_first(&flat_map(), spawn(SHOOTER_X), spawn(ENEMY_X), ammo, 1);
    let first = active_player(&game);
    let mut bots: Vec<Bot> = bots_of(&[BotLevel::Fort, BotLevel::Fort], SEED)
        .into_iter()
        .map(|bot| bot.with_pill_chance(1, 1))
        .collect();
    let mut taken = 0;
    for _ in 0..8 {
        run_turn(&mut game, &mut bots, |game| {
            taken += u32::from(stage(game) == Some(TimeStage::Choice));
        });
    }
    assert!(taken > 0);
    assert!(hp_of_player(&game, first) < 100 || hp_of_player(&game, 1 - first) < 100);
}
