use sf_game::MapSize;
use sf_game::stress::{Scenario, StressConfig, StressReport, run};
use std::time::Instant;

const SEED: u64 = 1;
const DEFAULT_REPEATS: u32 = 3;

fn parse_size(name: &str) -> Option<MapSize> {
    MapSize::ALL
        .into_iter()
        .find(|size| size.name_fr().eq_ignore_ascii_case(name))
}

fn parse_scenario(name: &str) -> Option<Scenario> {
    Scenario::ALL
        .into_iter()
        .find(|scenario| scenario.name() == name)
}

fn option<'a>(arguments: &'a [String], flag: &str) -> Option<&'a str> {
    let position = arguments.iter().position(|argument| argument == flag)?;
    arguments.get(position + 1).map(String::as_str)
}

fn print_row(report: &StressReport) {
    println!(
        "{:<11} {:<8} {:>6} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>6} {:>7.0} {:>9.0} {:>9.0} {:>6.0} {:>9.0} {:>9} {:>7.3} {:>7.3}",
        report.scenario.name(),
        report.size,
        report.ticks_run,
        report.tick_millis.mean,
        report.tick_millis.p95,
        report.tick_millis.p99,
        report.tick_millis.max,
        report.worst_tick,
        report.active_chunks.max,
        report.visited_cells.max,
        report.moved_cells.max,
        report.dirty_rects.max,
        report.dirty_cells.max,
        report.snapshot_bytes,
        report.snapshot_millis,
        report.checksum_millis,
    );
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let sizes: Vec<MapSize> = match option(&arguments, "--size") {
        Some(name) => parse_size(name).into_iter().collect(),
        None => vec![MapSize::Medium, MapSize::Huge],
    };
    let scenarios: Vec<Scenario> = match option(&arguments, "--scenario") {
        Some(name) => parse_scenario(name).into_iter().collect(),
        None => Scenario::ALL.to_vec(),
    };
    let ticks = option(&arguments, "--ticks").and_then(|value| value.parse::<u32>().ok());
    let repeats = option(&arguments, "--repeat")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(DEFAULT_REPEATS);
    let json = arguments.iter().any(|argument| argument == "--json");
    let origin = Instant::now();
    let mut clock = || origin.elapsed().as_secs_f64();
    let mut reports = Vec::new();
    if !json {
        println!(
            "{:<11} {:<8} {:>6} {:>8} {:>8} {:>8} {:>8} {:>6} {:>7} {:>9} {:>9} {:>6} {:>9} {:>9} {:>7} {:>7}",
            "scenario",
            "carte",
            "ticks",
            "moy ms",
            "p95 ms",
            "p99 ms",
            "max ms",
            "pire",
            "chunks",
            "visitees",
            "bougees",
            "rects",
            "px sales",
            "snapshot",
            "snap ms",
            "sum ms"
        );
    }
    for size in sizes {
        for &scenario in &scenarios {
            let config = StressConfig {
                size,
                seed: SEED,
                ticks: ticks.unwrap_or_else(|| scenario.default_ticks()),
            };
            let report = run(scenario, config, repeats, &mut clock);
            if !json {
                print_row(&report);
            }
            reports.push(report);
        }
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&reports).unwrap_or_default()
        );
    }
}
