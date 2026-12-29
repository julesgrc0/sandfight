use criterion::{Criterion, criterion_group, criterion_main};
use sf_game::mapgen::generate;
use sf_game::stress::settings;
use sf_game::{Game, MapSize, TickInput};
use std::hint::black_box;

const PLAYERS: usize = 4;
const SEED: u64 = 1;
const WARMUP_TICKS: u32 = 600;

fn huge_match() -> Game {
    let settings = settings(MapSize::Huge);
    let world = generate(&settings, PLAYERS, SEED);
    let mut game = Game::new(settings, PLAYERS, &world, SEED);
    for _ in 0..WARMUP_TICKS {
        game.step(&TickInput::default());
    }
    game
}

fn saving(c: &mut Criterion) {
    let game = huge_match();
    let bytes = game.save();
    c.bench_function("save_huge", |b| b.iter(|| black_box(&game).save()));
    c.bench_function("load_huge", |b| {
        b.iter(|| Game::load(black_box(&bytes)).expect("load"))
    });
}

criterion_group!(benches, saving);
criterion_main!(benches);
