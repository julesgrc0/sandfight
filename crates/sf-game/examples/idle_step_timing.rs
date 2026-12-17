use sf_game::mapgen::generate;
use sf_game::{Game, GameSettings, MapSize, TerrainMode, TickInput};
use std::time::Instant;

const SEEDS: u64 = 8;
const PLAYER_COUNTS: [usize; 2] = [2, 4];
const SETTLE_TICKS: u32 = 180;
const LAST_TICK: u32 = 1200;

fn main() {
    for size in MapSize::ALL {
        for players in PLAYER_COUNTS {
            let settings = GameSettings {
                map_size: size,
                terrain: TerrainMode::Generated,
                ..GameSettings::default()
            };
            let mut total = 0.0;
            let mut samples = 0u32;
            let mut max: (f64, u64) = (0.0, 0);
            let mut awake_total = 0usize;
            let mut awake_max: (usize, u64) = (0, 0);
            for seed in 1..=SEEDS {
                let world = generate(&settings, players, seed);
                let mut game = Game::new(settings.clone(), players, &world, seed);
                let idle = TickInput::default();
                for tick in 0..LAST_TICK {
                    let begin = Instant::now();
                    game.step(&idle);
                    let millis = begin.elapsed().as_secs_f64() * 1000.0;
                    if tick < SETTLE_TICKS {
                        continue;
                    }
                    total += millis;
                    samples += 1;
                    if millis > max.0 {
                        max = (millis, seed);
                    }
                    let awake = game.world().active_chunks();
                    awake_total += awake;
                    if awake > awake_max.0 {
                        awake_max = (awake, seed);
                    }
                }
            }
            println!(
                "{size:?} x{players}: mean {:.3} ms  max {:.3} ms (seed {})  awake chunks mean {:.1} max {} (seed {})",
                total / f64::from(samples),
                max.0,
                max.1,
                awake_total as f64 / f64::from(samples),
                awake_max.0,
                awake_max.1
            );
        }
    }
}
