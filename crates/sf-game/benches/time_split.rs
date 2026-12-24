use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use sf_game::mapgen::generate_scene;
use sf_game::{
    Buttons, Command, Game, GameSettings, MapSize, Phase, TickInput, TimeStage, WeaponKind,
};
use std::hint::black_box;

const SEED: u64 = 1;
const PLAYERS: usize = 4;
const UNITS_PER_PLAYER: u8 = 4;
const MAX_SETUP_TICKS: u32 = 5000;

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn press(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn step_until(game: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..MAX_SETUP_TICKS {
        if done(game) {
            return;
        }
        game.step(&TickInput::default());
    }
    panic!("never reached: {:?}", game.phase());
}

fn choice_game() -> Game {
    let settings = GameSettings {
        map_size: MapSize::Huge,
        units_per_player: UNITS_PER_PLAYER,
        wind: false,
        ..GameSettings::default()
    };
    let (map, buried) = generate_scene(&settings, PLAYERS, SEED);
    let mut game = Game::new(settings, PLAYERS, &map, SEED).with_buried_crates(buried);
    step_until(&mut game, |game| game.phase() == Phase::Action);
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    game.step(&press(Buttons::FIRE));
    game.step(&command(Command::SkipTurn));
    step_until(&mut game, |game| {
        game.phase() == Phase::Action
            && game
                .time_split()
                .is_some_and(|split| split.stage == TimeStage::Second)
    });
    game.step(&command(Command::SkipTurn));
    step_until(&mut game, |game| game.phase() == Phase::TimeChoice);
    game
}

fn switch_future(c: &mut Criterion) {
    let game = choice_game();
    let left = press(Buttons::LEFT);
    c.bench_function("time_switch_future_huge_4x4", |b| {
        b.iter_batched_ref(
            || game.clone(),
            |game| game.step(black_box(&left)),
            BatchSize::PerIteration,
        )
    });
}

criterion_group! {
    name = benches;
    config = Criterion::default().sample_size(50);
    targets = switch_future
}
criterion_main!(benches);
