mod engine;
mod guard;
mod mutate;
mod targets;

use engine::{Config, Report, Target, replay, run_target};
use mutate::fingerprint;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[global_allocator]
static ALLOCATOR: guard::Counting = guard::Counting;

const DEFAULT_SECONDS: u64 = 10;
const DEFAULT_SEED: u64 = 1;
const TRIAL_LIMIT: Duration = Duration::from_secs(1);

struct Arguments {
    target: Option<String>,
    seconds: u64,
    seed: u64,
    replay: Option<PathBuf>,
}

fn parse_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        target: None,
        seconds: DEFAULT_SECONDS,
        seed: DEFAULT_SEED,
        replay: None,
    };
    while let Some(flag) = arguments.next() {
        let value = arguments
            .next()
            .ok_or_else(|| format!("valeur manquante pour {flag}"))?;
        let number = |text: &str| {
            text.parse::<u64>()
                .map_err(|_| format!("nombre invalide : {text}"))
        };
        match flag.as_str() {
            "--target" => parsed.target = Some(value),
            "--seconds" => parsed.seconds = number(&value)?,
            "--seed" => parsed.seed = number(&value)?,
            "--replay" => parsed.replay = Some(PathBuf::from(value)),
            _ => return Err(format!("option inconnue : {flag}")),
        }
    }
    Ok(parsed)
}

fn output_root() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        PathBuf::from,
    );
    target.join("fuzz")
}

fn save_failure(name: &str, input: &[u8]) -> Result<PathBuf, String> {
    let folder = output_root().join(name);
    let path = folder.join(format!("{:016x}.bin", fingerprint(input)));
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, input))
        .map_err(|error| format!("{} : {error}", path.display()))?;
    Ok(path)
}

fn print_report(report: &Report, seed: u64) {
    let seconds = report.elapsed.as_secs_f64().max(0.001);
    println!(
        "{} : {} essais, {:.0}/s, corpus {}, {} issues, {} échec(s)",
        report.name,
        report.trials,
        report.trials as f64 / seconds,
        report.corpus,
        report.outcomes,
        report.failures.len()
    );
    for failure in &report.failures {
        let saved = match save_failure(report.name, &failure.input) {
            Ok(path) => format!("-> {}", path.display()),
            Err(error) => format!("entrée non enregistrée ({error})"),
        };
        println!(
            "  ÉCHEC graine {seed} : {} ({} octets) {saved}",
            failure.fault,
            failure.input.len()
        );
    }
}

fn find_target<'a>(all: &'a [Target], name: &str) -> Option<&'a Target> {
    all.iter().find(|target| target.name == name)
}

fn replay_file(all: &[Target], arguments: &Arguments, path: &PathBuf) -> Result<bool, String> {
    let name = arguments.target.clone().or_else(|| {
        path.parent()?
            .file_name()
            .map(|folder| folder.to_string_lossy().into_owned())
    });
    let name = name.ok_or("cible inconnue : précisez --target")?;
    let target = find_target(all, &name).ok_or_else(|| format!("cible inconnue : {name}"))?;
    let input = std::fs::read(path).map_err(|error| format!("lecture impossible : {error}"))?;
    match replay(target, &input, TRIAL_LIMIT) {
        None => {
            println!("{name} : l'entrée passe");
            Ok(true)
        }
        Some(fault) => {
            println!("{name} : {fault}");
            Ok(false)
        }
    }
}

fn main() -> ExitCode {
    let arguments = match parse_arguments(std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!(
                "{message}\nusage : sf-fuzz [--target <nom>] [--seconds <n>] [--seed <n>] [--replay <fichier>]"
            );
            return ExitCode::from(2);
        }
    };
    let all = targets::all();
    if let Some(path) = &arguments.replay {
        return match replay_file(&all, &arguments, path) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(message) => {
                eprintln!("{message}");
                ExitCode::from(2)
            }
        };
    }
    let chosen: Vec<&Target> = match &arguments.target {
        Some(name) => match find_target(&all, name) {
            Some(target) => vec![target],
            None => {
                eprintln!("cible inconnue : {name}");
                return ExitCode::from(2);
            }
        },
        None => all.iter().collect(),
    };
    let budget = if arguments.target.is_some() {
        Duration::from_secs(arguments.seconds)
    } else {
        Duration::from_secs(arguments.seconds) / chosen.len() as u32
    };
    let config = Config {
        budget,
        seed: arguments.seed,
        trial_limit: TRIAL_LIMIT,
    };
    let mut failed = false;
    for target in chosen {
        let report = run_target(target, &config);
        print_report(&report, arguments.seed);
        failed |= !report.failures.is_empty();
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
