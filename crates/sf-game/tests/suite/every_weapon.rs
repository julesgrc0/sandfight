use sf_core::{IVec2, Rng};
use sf_game::tuning::UNIT_HEIGHT;
use sf_game::{
    Behavior, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, MapSize, Phase,
    TerrainMode, TickInput, TimeStage, Unit, WeaponKind, mapgen,
};

const SEEDS: [u64; 3] = [1, 9, 40];
const LARGEST_MAP_SEED: u64 = 4;
const PLAYERS: usize = 2;
const AIM_DEGREES: i32 = 45;
const CHARGE_TICKS: u32 = 45;
const SWING_TICKS: u32 = 30;
const DRILL_STEER_TICKS: u32 = 200;
const CHOICE_WAIT_TICKS: u32 = 25;
const SHOT_MARGIN_TICKS: u32 = 1200;
const RETREAT_MARGIN_TICKS: u32 = 600;
const RESOLVE_MARGIN_TICKS: u32 = 960;
const RANDOM_SEEDS: u64 = 16;
const RANDOM_TICKS: u32 = 40_000;
const SAVE_EVERY_TICKS: u32 = 500;
const SAVE_DELAYS: [u32; 3] = [5, 40, 150];
const REPLAY_TICKS: u32 = 300;
const GIRDER_HEADROOM: i32 = 30;
const NEW_WEAPONS: [WeaponKind; 7] = [
    WeaponKind::Grapple,
    WeaponKind::TimePill,
    WeaponKind::AtomicBomb,
    WeaponKind::XRay,
    WeaponKind::Clone,
    WeaponKind::FragGrenade,
    WeaponKind::Bubble,
];

fn settings(map_size: MapSize) -> GameSettings {
    GameSettings {
        map_size,
        terrain: TerrainMode::Generated,
        ..GameSettings::default()
    }
}

fn opened(settings: GameSettings, players: usize, seed: u64) -> Game {
    let (map, buried) = mapgen::generate_scene(&settings, players, seed);
    Game::new(settings, players, &map, seed).with_buried_crates(buried)
}

fn in_action(settings: GameSettings, seed: u64) -> Game {
    let mut game = opened(settings, PLAYERS, seed);
    for _ in 0..5000 {
        if game.phase() == Phase::Action {
            game.drain_events();
            return game;
        }
        game.step(&idle());
    }
    panic!("seed {seed} never reached the first action");
}

fn idle() -> TickInput {
    TickInput::default()
}

fn held(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn turn_bound(game: &Game, weapon: WeaponKind) -> u32 {
    let bound = GameSettings::ticks(game.settings().turn_seconds)
        + SHOT_MARGIN_TICKS
        + RETREAT_MARGIN_TICKS
        + RESOLVE_MARGIN_TICKS;
    if weapon == WeaponKind::TimePill {
        2 * bound + RETREAT_MARGIN_TICKS
    } else {
        bound
    }
}

fn active(game: &Game) -> &Unit {
    let id = game.active_unit().expect("active unit");
    &game.units()[usize::from(id)]
}

fn nearest_enemy(game: &Game) -> IVec2 {
    let shooter = active(game);
    let from = shooter.center();
    game.units()
        .iter()
        .filter(|unit| unit.alive && unit.player != shooter.player)
        .map(Unit::center)
        .min_by_key(|at| (at.x - from.x).abs() + (at.y - from.y).abs())
        .expect("living enemy")
}

struct Run {
    ticks: u32,
    bound: u32,
    over: bool,
    fired: bool,
    hooked: bool,
    shot_from_the_rope: bool,
    chosen_future: Option<u8>,
}

struct Play<'a, F: FnMut(&Game, &TickInput, &[GameEvent])> {
    game: &'a mut Game,
    each: F,
    turn: u32,
    run: Run,
}

impl<'a, F: FnMut(&Game, &TickInput, &[GameEvent])> Play<'a, F> {
    fn new(game: &'a mut Game, weapon: WeaponKind, each: F) -> Play<'a, F> {
        assert_eq!(game.phase(), Phase::Action);
        let turn = game.turns_played();
        let bound = turn_bound(game, weapon);
        Play {
            game,
            each,
            turn,
            run: Run {
                ticks: 0,
                bound,
                over: false,
                fired: false,
                hooked: false,
                shot_from_the_rope: false,
                chosen_future: None,
            },
        }
    }

    fn running(&self) -> bool {
        !self.run.over && self.run.ticks < self.run.bound
    }

    fn step(&mut self, input: TickInput) {
        if !self.running() {
            return;
        }
        let roped = self.game.rope().is_some();
        self.game.step(&input);
        self.run.ticks += 1;
        self.run.over = self.game.turns_played() > self.turn
            || matches!(self.game.phase(), Phase::RoundOver | Phase::MatchOver);
        let events = self.game.drain_events();
        self.run.fired |= events.iter().any(|event| {
            matches!(
                event,
                GameEvent::WeaponFired { .. }
                    | GameEvent::RopeHooked { .. }
                    | GameEvent::TimePillTaken { .. }
            )
        });
        self.run.hooked |= self.game.rope().is_some();
        self.run.shot_from_the_rope |= roped
            && events.iter().any(|event| {
                matches!(
                    event,
                    GameEvent::WeaponFired {
                        weapon: WeaponKind::Rocket,
                        ..
                    }
                )
            });
        for event in &events {
            if let GameEvent::FutureChosen { index } = event {
                self.run.chosen_future = Some(*index);
            }
        }
        (self.each)(self.game, &input, &events);
    }

    fn hold(&mut self, buttons: Buttons, ticks: u32) {
        for _ in 0..ticks {
            self.step(held(buttons));
        }
    }

    fn press(&mut self, buttons: Buttons) {
        self.step(held(buttons));
        self.step(idle());
    }

    fn wait_until(&mut self, done: impl Fn(&Game) -> bool) {
        while self.running() && !done(self.game) {
            self.step(idle());
        }
    }

    fn select(&mut self, weapon: WeaponKind) {
        self.step(command(Command::SelectWeapon(weapon)));
        assert_eq!(self.game.selected_weapon(), weapon);
    }

    fn face(&mut self, direction: Buttons) {
        self.press(direction);
    }

    fn aim(&mut self) {
        while self.running()
            && self.game.phase() == Phase::Action
            && active(self.game).aim_degrees != AIM_DEGREES
        {
            let button = if active(self.game).aim_degrees < AIM_DEGREES {
                Buttons::UP
            } else {
                Buttons::DOWN
            };
            self.step(held(button));
        }
        self.step(idle());
    }

    fn trigger(&mut self) {
        let ticks = if self.game.selected_weapon().spec().aiming.charges() {
            CHARGE_TICKS
        } else {
            1
        };
        self.hold(Buttons::FIRE, ticks);
        self.step(idle());
    }

    fn attack(&mut self) {
        let spec = self.game.selected_weapon().spec();
        let enemy = nearest_enemy(self.game);
        let toward = if enemy.x < active(self.game).center().x {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        };
        self.face(toward);
        self.aim();
        if spec.aiming.needs_target() {
            let above = active(self.game).center();
            let target = match self.game.selected_weapon() {
                WeaponKind::Teleporter => IVec2 {
                    x: enemy.x,
                    y: enemy.y - 2 * UNIT_HEIGHT,
                },
                WeaponKind::Girder
                | WeaponKind::Turret
                | WeaponKind::Stairs
                | WeaponKind::Interceptor
                | WeaponKind::Tesla
                | WeaponKind::Fan => IVec2 {
                    x: above.x,
                    y: above.y - GIRDER_HEADROOM,
                },
                _ => enemy,
            };
            self.step(command(Command::SetTarget(target)));
        }
        for _ in 0..spec.shots {
            if self.game.phase() == Phase::Action {
                self.trigger();
            }
        }
    }

    fn swing_and_shoot(&mut self) {
        if self.game.rope().is_none() {
            return;
        }
        self.hold(Buttons::RIGHT, SWING_TICKS);
        self.hold(Buttons::LEFT, SWING_TICKS);
        self.trigger();
        self.press(Buttons::JUMP);
    }

    fn steer_drill(&mut self) {
        self.hold(
            Buttons::FIRE | Buttons::DOWN | Buttons::RIGHT,
            DRILL_STEER_TICKS,
        );
    }

    fn live_both_futures(&mut self) {
        if self.game.time_split().is_none() {
            return;
        }
        self.face(Buttons::LEFT);
        self.aim();
        self.trigger();
        self.wait_until(|game| {
            game.phase() == Phase::Action
                && game
                    .time_split()
                    .is_some_and(|split| split.stage == TimeStage::Second)
        });
        self.face(Buttons::RIGHT);
        self.aim();
        self.trigger();
        self.wait_until(|game| game.phase() == Phase::TimeChoice);
        for _ in 0..CHOICE_WAIT_TICKS {
            self.step(idle());
        }
        self.press(Buttons::RIGHT);
        self.press(Buttons::LEFT);
        self.press(Buttons::FIRE);
    }

    fn finish(mut self) -> Run {
        self.wait_until(|_| false);
        self.run
    }
}

fn play_weapon(
    game: &mut Game,
    weapon: WeaponKind,
    each: impl FnMut(&Game, &TickInput, &[GameEvent]),
) -> Run {
    let mut play = Play::new(game, weapon, each);
    play.select(weapon);
    play.attack();
    match weapon {
        WeaponKind::Grapple => play.swing_and_shoot(),
        WeaponKind::Drill => play.steer_drill(),
        WeaponKind::TimePill => play.live_both_futures(),
        _ => {}
    }
    play.finish()
}

fn assert_ended(run: &Run, weapon: WeaponKind, seed: u64) {
    assert!(
        run.over,
        "{weapon:?} seed {seed}: turn still running after {} ticks",
        run.ticks
    );
    assert!(run.ticks < run.bound, "{weapon:?} seed {seed}");
}

fn end_every_weapon(map_size: MapSize, seeds: &[u64]) {
    let bases: Vec<(u64, Game)> = seeds
        .iter()
        .map(|&seed| (seed, in_action(settings(map_size), seed)))
        .collect();
    for weapon in WeaponKind::ALL {
        let mut fired = false;
        let mut hooked = false;
        let mut shot_from_the_rope = false;
        let mut chosen_future = None;
        for (seed, base) in &bases {
            let run = play_weapon(&mut base.clone(), weapon, |_, _, _| {});
            assert_ended(&run, weapon, *seed);
            fired |= run.fired;
            hooked |= run.hooked;
            shot_from_the_rope |= run.shot_from_the_rope;
            chosen_future = chosen_future.or(run.chosen_future);
        }
        assert!(fired, "{weapon:?} never fired");
        assert_eq!(hooked, weapon == WeaponKind::Grapple, "{weapon:?}");
        assert_eq!(
            shot_from_the_rope,
            weapon == WeaponKind::Grapple,
            "{weapon:?}"
        );
        assert_eq!(
            chosen_future,
            (weapon == WeaponKind::TimePill).then_some(0),
            "{weapon:?}"
        );
    }
}

#[test]
fn every_weapon_ends_its_turn() {
    end_every_weapon(MapSize::Small, &SEEDS);
}

#[test]
fn every_weapon_works_on_the_largest_map() {
    end_every_weapon(MapSize::Huge, &[LARGEST_MAP_SEED]);
}

#[test]
fn every_weapon_ends_its_turn_without_input() {
    for seed in SEEDS {
        let base = in_action(settings(MapSize::Small), seed);
        for weapon in WeaponKind::ALL {
            let mut game = base.clone();
            let mut play = Play::new(&mut game, weapon, |_, _, _| {});
            play.select(weapon);
            assert_ended(&play.finish(), weapon, seed);
        }
    }
}

fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> T {
    items[rng.range_i32(0, items.len() as i32 - 1) as usize]
}

fn random_coordinate(rng: &mut Rng, size: i32) -> i32 {
    match rng.range_i32(0, 9) {
        0 => i32::MIN,
        1 => i32::MAX,
        2 => -rng.range_i32(1, size),
        3 => size + rng.range_i32(0, size),
        _ => rng.range_i32(0, size - 1),
    }
}

fn random_buttons(rng: &mut Rng) -> Buttons {
    let mut buttons = Buttons::empty();
    for (button, percent) in [
        (Buttons::LEFT, 20),
        (Buttons::RIGHT, 20),
        (Buttons::UP, 20),
        (Buttons::DOWN, 15),
        (Buttons::JUMP, 8),
        (Buttons::BACKFLIP, 4),
        (Buttons::FIRE, 35),
        (Buttons::PRECISE, 8),
    ] {
        if rng.range_i32(0, 99) < percent {
            buttons |= button;
        }
    }
    buttons
}

fn random_command(rng: &mut Rng, (width, height): (i32, i32)) -> Command {
    match rng.range_i32(0, 99) {
        0..50 => Command::SelectWeapon(pick(rng, &WeaponKind::ALL)),
        50..60 => Command::SetFuse(rng.range_i32(0, 255) as u8),
        60..99 => Command::SetTarget(IVec2 {
            x: random_coordinate(rng, width),
            y: random_coordinate(rng, height),
        }),
        _ => Command::SkipTurn,
    }
}

fn near_the_builder(game: &Game, command: Command) -> Command {
    let building = matches!(game.selected_weapon().behavior(), Behavior::Build(_));
    match (command, game.active_unit()) {
        (Command::SetTarget(point), Some(id)) if building => {
            let from = game.units()[usize::from(id)].center();
            Command::SetTarget(IVec2 {
                x: from.x + point.x.rem_euclid(81) - 40,
                y: from.y - point.y.rem_euclid(41),
            })
        }
        (command, _) => command,
    }
}

#[test]
fn random_inputs_never_panic() {
    let mut used = [false; WeaponKind::COUNT];
    for seed in 0..RANDOM_SEEDS {
        let players = 2 + (seed % 3) as usize;
        let settings = GameSettings {
            ammo: [9; WeaponKind::COUNT],
            ..settings(MapSize::Small)
        };
        let grid = settings.grid_size();
        let mut game = opened(settings, players, seed);
        let mut rng = Rng::new(seed);
        let mut buttons = Buttons::empty();
        let mut hold = 0;
        for tick in 1..=RANDOM_TICKS {
            if hold == 0 {
                buttons = random_buttons(&mut rng);
                hold = rng.range_i32(1, 40);
            }
            hold -= 1;
            let commands = if rng.range_i32(0, 29) == 0 {
                vec![near_the_builder(&game, random_command(&mut rng, grid))]
            } else {
                Vec::new()
            };
            game.step(&TickInput { buttons, commands });
            for event in game.drain_events() {
                match event {
                    GameEvent::WeaponFired { weapon, .. } => used[weapon.index()] = true,
                    GameEvent::RopeHooked { .. } => used[WeaponKind::Grapple.index()] = true,
                    GameEvent::TimePillTaken { .. } => used[WeaponKind::TimePill.index()] = true,
                    _ => {}
                }
            }
            if tick % SAVE_EVERY_TICKS == 0 {
                let loaded = Game::load(&game.save());
                assert_eq!(
                    loaded.map(|loaded| loaded.checksum()),
                    Ok(game.checksum()),
                    "seed {seed} tick {tick}"
                );
            }
            if game.phase() == Phase::MatchOver {
                break;
            }
        }
    }
    let unused: Vec<WeaponKind> = WeaponKind::ALL
        .into_iter()
        .filter(|weapon| !used[weapon.index()])
        .collect();
    assert!(unused.is_empty(), "never used: {unused:?}");
}

struct Replay {
    delay: u32,
    copy: Option<Game>,
    compared: u32,
}

struct Replays {
    since_shot: Option<u32>,
    replays: [Replay; 3],
}

impl Replays {
    fn new() -> Replays {
        Replays {
            since_shot: None,
            replays: SAVE_DELAYS.map(|delay| Replay {
                delay,
                copy: None,
                compared: 0,
            }),
        }
    }

    fn follow(&mut self, game: &Game, input: &TickInput, events: &[GameEvent], seed: u64) {
        match &mut self.since_shot {
            Some(ticks) => *ticks += 1,
            None => {
                let shot = events.iter().any(|event| {
                    matches!(
                        event,
                        GameEvent::WeaponFired { .. }
                            | GameEvent::RopeHooked { .. }
                            | GameEvent::TimePillTaken { .. }
                    )
                });
                self.since_shot = shot.then_some(0);
            }
        }
        for replay in &mut self.replays {
            let at = (game.selected_weapon(), seed, replay.delay, game.tick());
            if let Some(copy) = &mut replay.copy {
                if replay.compared < REPLAY_TICKS {
                    copy.step(input);
                    copy.drain_events();
                    assert_eq!(copy.checksum(), game.checksum(), "{at:?}");
                    replay.compared += 1;
                }
            } else if self.since_shot == Some(replay.delay) {
                let copy = Game::load(&game.save()).expect("save loads");
                assert_eq!(copy.checksum(), game.checksum(), "{at:?}");
                replay.copy = Some(copy);
            }
        }
    }

    fn complete(&self) -> bool {
        self.replays
            .iter()
            .all(|replay| replay.compared >= REPLAY_TICKS)
    }
}

#[test]
fn save_and_load_in_the_middle_of_every_weapon() {
    let bases: Vec<(u64, Game)> = SEEDS
        .iter()
        .map(|&seed| (seed, in_action(settings(MapSize::Small), seed)))
        .collect();
    for weapon in WeaponKind::ALL {
        let fired = bases.iter().any(|(seed, base)| {
            let mut game = base.clone();
            let mut replays = Replays::new();
            let run = play_weapon(&mut game, weapon, |game, input, events| {
                replays.follow(game, input, events, *seed);
            });
            if !run.fired {
                return false;
            }
            for _ in 0..REPLAY_TICKS + SAVE_DELAYS[2] {
                game.step(&idle());
                let events = game.drain_events();
                replays.follow(&game, &idle(), &events, *seed);
            }
            assert!(replays.complete(), "{weapon:?} seed {seed}");
            true
        });
        assert!(fired, "{weapon:?} never fired");
    }
}

fn stocks(game: &Game) -> Vec<[i8; WeaponKind::COUNT]> {
    game.units()
        .iter()
        .map(|unit| WeaponKind::ALL.map(|weapon| game.ammo(unit.id, weapon)))
        .collect()
}

#[test]
fn each_unit_keeps_its_own_stock_with_new_weapons() {
    let calm = GameSettings {
        crates: CrateRate::Off,
        ..settings(MapSize::Small)
    };
    let bases: Vec<Game> = SEEDS
        .iter()
        .map(|&seed| in_action(calm.clone(), seed))
        .collect();
    for weapon in NEW_WEAPONS {
        let fired = bases.iter().any(|base| {
            let mut game = base.clone();
            let shooter = usize::from(game.active_unit().expect("active unit"));
            let mut expected = stocks(&game);
            if !play_weapon(&mut game, weapon, |_, _, _| {}).fired {
                return false;
            }
            expected[shooter][weapon.index()] -= 1;
            assert_eq!(stocks(&game), expected, "{weapon:?}");
            true
        });
        assert!(fired, "{weapon:?} never fired");
    }
}
