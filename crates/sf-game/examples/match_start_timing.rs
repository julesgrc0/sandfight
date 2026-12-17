use sf_game::launch::match_start_steps;
use sf_game::{BotLevel, GameSettings, MapSize, TerrainMode};
use std::collections::BTreeMap;
use std::time::Instant;

const SEEDS: u64 = 32;
const PLAYER_COUNTS: [usize; 2] = [2, 4];
const LEVELS: [BotLevel; 3] = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort];

#[derive(Default)]
struct Series {
    samples: Vec<(f64, u64)>,
}

impl Series {
    fn report(&mut self, label: &str) {
        self.samples.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mean =
            self.samples.iter().map(|sample| sample.0).sum::<f64>() / self.samples.len() as f64;
        let p95 = self.samples[self.samples.len() * 95 / 100].0;
        let (max, seed) = self.samples[self.samples.len() - 1];
        println!(
            "{label:<32} mean {mean:>7.2} ms  p95 {p95:>7.2} ms  max {max:>7.2} ms (seed {seed})"
        );
    }
}

fn main() {
    let origin = Instant::now();
    let mut clock = || origin.elapsed().as_secs_f64();
    for size in MapSize::ALL {
        for players in PLAYER_COUNTS {
            for bot_count in 1..players {
                let settings = GameSettings {
                    map_size: size,
                    terrain: TerrainMode::Generated,
                    ..GameSettings::default()
                };
                let bots: Vec<BotLevel> = (0..bot_count).map(|index| LEVELS[index % 3]).collect();
                let mut series: BTreeMap<String, Series> = BTreeMap::new();
                let mut totals = Series::default();
                for seed in 1..=SEEDS {
                    let steps = match_start_steps(&settings, players, &bots, seed, &mut clock);
                    let total: f64 = steps.iter().map(|step| step.millis).sum();
                    totals.samples.push((total, seed));
                    for step in steps {
                        series
                            .entry(step.name)
                            .or_default()
                            .samples
                            .push((step.millis, seed));
                    }
                }
                let name = format!("{size:?} x{players} bots {bot_count}");
                for (step, mut samples) in series {
                    samples.report(&format!("{name} {step}"));
                }
                totals.report(&format!("{name} TOTAL"));
            }
        }
    }
}
