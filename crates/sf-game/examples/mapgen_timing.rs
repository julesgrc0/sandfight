use sf_game::mapgen::generate;
use sf_game::{Game, GameSettings, MapSize, TerrainMode};
use std::time::{Duration, Instant};

const SEEDS: u64 = 64;
const PLAYER_COUNTS: [usize; 2] = [2, 4];

struct Series {
    samples: Vec<(Duration, u64)>,
}

impl Series {
    fn new() -> Series {
        Series {
            samples: Vec::new(),
        }
    }

    fn report(&mut self, label: &str) {
        self.samples.sort();
        let total: Duration = self.samples.iter().map(|sample| sample.0).sum();
        let mean = total / self.samples.len() as u32;
        let p95 = self.samples[self.samples.len() * 95 / 100].0;
        let (max, seed) = self.samples[self.samples.len() - 1];
        println!(
            "{label:<32} mean {:>7.2} ms  p95 {:>7.2} ms  max {:>7.2} ms (seed {seed})",
            mean.as_secs_f64() * 1000.0,
            p95.as_secs_f64() * 1000.0,
            max.as_secs_f64() * 1000.0
        );
    }
}

fn main() {
    for size in MapSize::ALL {
        for players in PLAYER_COUNTS {
            let settings = GameSettings {
                map_size: size,
                terrain: TerrainMode::Generated,
                ..GameSettings::default()
            };
            let (mut generating, mut starting, mut both) =
                (Series::new(), Series::new(), Series::new());
            for seed in 1..=SEEDS {
                let begin = Instant::now();
                let world = generate(&settings, players, seed);
                let generated = begin.elapsed();
                let game = Game::new(settings.clone(), players, &world, seed);
                let total = begin.elapsed();
                std::hint::black_box(&game);
                generating.samples.push((generated, seed));
                starting.samples.push((total - generated, seed));
                both.samples.push((total, seed));
            }
            let name = format!("{size:?} x{players}");
            generating.report(&format!("{name} generate"));
            starting.report(&format!("{name} Game::new"));
            both.report(&format!("{name} total"));
        }
    }
}
