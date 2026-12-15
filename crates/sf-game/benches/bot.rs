use criterion::{Criterion, criterion_group, criterion_main};
use sf_core::IVec2;
use sf_game::{Bot, BotLevel, Game, GameSettings, Phase};
use sf_sim::scenes::busy_scene;
use std::hint::black_box;

const SEED: u64 = 1;
const MAX_SETUP_TICKS: u32 = 5000;

fn action_game() -> Game {
    let settings = GameSettings {
        units_per_player: 2,
        wind: false,
        ..GameSettings::default()
    };
    let spawns = [
        IVec2 { x: 90, y: 0 },
        IVec2 { x: 130, y: 0 },
        IVec2 { x: 340, y: 0 },
        IVec2 { x: 380, y: 0 },
    ];
    let mut game = Game::with_spawns(settings, 2, &busy_scene(SEED), SEED, &spawns);
    for _ in 0..MAX_SETUP_TICKS {
        if game.phase() == Phase::Action {
            break;
        }
        game.step(&Default::default());
    }
    game
}

fn plan_turn(c: &mut Criterion) {
    let game = action_game();
    let player = game.active_player().expect("active player");
    c.bench_function("bot_plan_turn", |b| {
        b.iter(|| {
            let mut bot = Bot::new(player, BotLevel::Difficile, SEED);
            black_box(bot.plan_turn(black_box(&game)))
        })
    });
}

criterion_group!(benches, plan_turn);
criterion_main!(benches);
