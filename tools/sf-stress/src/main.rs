use sf_game::duel::{DuelConfig, MatchResult, Tally, duel};
use sf_game::stress::{Scenario, StressConfig, StressReport, run};
use sf_game::{BotLevel, Brains, MapSize};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Instant;

const SEED: u64 = 1;
const DEFAULT_REPEATS: u32 = 3;
const DUEL_COMMAND: &str = "duel";
const DEFAULT_DUEL_MATCHES: u32 = 200;
const DEFAULT_DUEL_SEED: u64 = 1;
const DUEL_USAGE: &str = "usage : sf-stress duel <bots.json> <rival.json> [--level Fort] [--rival Fort] [--matches 200] [--seed 1] [--size Moyenne] [--json]";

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

fn gathered<Value: Send>(
    count: u32,
    threads: usize,
    work: impl Fn(u32) -> Value + Sync,
) -> Vec<Value> {
    let next = AtomicU32::new(0);
    let mut indexed: Vec<(u32, Value)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            return done;
                        }
                        done.push((index, work(index)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    indexed.sort_by_key(|&(index, _)| index);
    indexed.into_iter().map(|(_, value)| value).collect()
}

fn parsed<Number: std::str::FromStr>(
    arguments: &[String],
    flag: &str,
    fallback: Number,
) -> Result<Number, String> {
    match option(arguments, flag) {
        Some(value) => value
            .parse()
            .map_err(|_| format!("valeur invalide pour {flag} : {value}")),
        None => Ok(fallback),
    }
}

fn parse_level(arguments: &[String], flag: &str) -> Result<BotLevel, String> {
    let Some(name) = option(arguments, flag) else {
        return Ok(BotLevel::Fort);
    };
    serde_json::from_value(serde_json::Value::from(name))
        .map_err(|_| format!("niveau inconnu pour {flag} : {name}"))
}

fn load_brains(path: &str) -> Result<Arc<Brains>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{path} illisible : {error}"))?;
    Brains::parse(&text)
        .map(Arc::new)
        .map_err(|error| format!("{path} : {error}"))
}

fn duel_config(arguments: &[String]) -> Result<DuelConfig, String> {
    let size = match option(arguments, "--size") {
        Some(name) => parse_size(name).ok_or_else(|| format!("carte inconnue : {name}"))?,
        None => MapSize::Medium,
    };
    Ok(DuelConfig {
        level: parse_level(arguments, "--level")?,
        rival: parse_level(arguments, "--rival")?,
        matches: parsed(arguments, "--matches", DEFAULT_DUEL_MATCHES)?,
        seed: parsed(arguments, "--seed", DEFAULT_DUEL_SEED)?,
        size,
    })
}

fn print_tally(config: DuelConfig, tally: &Tally, seconds: f64) {
    let matches = f64::from(config.matches.max(1));
    println!("duels        {}", config.matches);
    println!("victoires    {}", tally.wins);
    println!("défaites     {}", tally.losses);
    println!("nuls         {}", tally.draws);
    println!(
        "gagnées      {:.1} % des parties décidées, marge {:.1} %",
        tally.win_percent(),
        tally.margin_percent()
    );
    println!(
        "dégâts       {} infligés, {} contre son camp",
        tally.damage_dealt, tally.damage_to_self
    );
    println!("tirs au but  {} sur {}", tally.hits, tally.shots);
    println!(
        "durée        {:.1} tours par partie, {seconds:.1} s de calcul",
        tally.turns as f64 / matches
    );
}

fn tally_json(tally: &Tally) -> Result<String, serde_json::Error> {
    let mut report = serde_json::to_value(tally)?;
    report["win_percent"] = tally.win_percent().into();
    report["margin_percent"] = tally.margin_percent().into();
    serde_json::to_string_pretty(&report)
}

fn run_duels(arguments: &[String]) -> Result<(), String> {
    let [brains, rivals, ..] = arguments else {
        return Err(DUEL_USAGE.to_owned());
    };
    let brains = load_brains(brains)?;
    let rivals = load_brains(rivals)?;
    let config = duel_config(arguments)?;
    let origin = Instant::now();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let results: Vec<MatchResult> = gathered(config.matches, threads, |index| {
        duel(config, &brains, &rivals, index)
    });
    let mut tally = Tally::default();
    for result in &results {
        tally.add(result);
    }
    if arguments.iter().any(|argument| argument == "--json") {
        println!("{}", tally_json(&tally).map_err(|error| error.to_string())?);
    } else {
        print_tally(config, &tally, origin.elapsed().as_secs_f64());
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.split_first() {
        Some((command, rest)) if command == DUEL_COMMAND => match run_duels(rest) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}");
                ExitCode::FAILURE
            }
        },
        _ => {
            run_scenarios(&arguments);
            ExitCode::SUCCESS
        }
    }
}

fn run_scenarios(arguments: &[String]) {
    let sizes: Vec<MapSize> = match option(arguments, "--size") {
        Some(name) => parse_size(name).into_iter().collect(),
        None => vec![MapSize::Medium, MapSize::Huge],
    };
    let scenarios: Vec<Scenario> = match option(arguments, "--scenario") {
        Some(name) => parse_scenario(name).into_iter().collect(),
        None => Scenario::ALL.to_vec(),
    };
    let ticks = option(arguments, "--ticks").and_then(|value| value.parse::<u32>().ok());
    let repeats = option(arguments, "--repeat")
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

#[cfg(test)]
mod tests {
    use super::gathered;

    #[test]
    fn results_come_back_in_index_order_for_any_thread_count() {
        let expected: Vec<u32> = (0..50).map(|index| index * 3).collect();
        for threads in [0, 1, 3, 16] {
            assert_eq!(gathered(50, threads, |index| index * 3), expected);
        }
    }
}
