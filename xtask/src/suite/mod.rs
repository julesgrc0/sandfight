mod binaries;
mod events;
mod jobs;
mod verdicts;

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZero;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result, bail};

pub use binaries::TestBinary;
use events::Events;
use jobs::{Filter, Job};
use verdicts::{Record, Verdicts};

use crate::run::{cargo, workspace_root};

pub const REGISTER: &str = "target/xtask/verdicts.json";

const STDERR_TAIL_LINES: usize = 20;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub quick: bool,
    pub cached: bool,
}

#[derive(Debug)]
pub struct Summary {
    pub binaries: usize,
    pub proven: usize,
    pub passed: u32,
    pub ignored: u32,
    pub skipped: usize,
    pub seconds: f64,
}

impl fmt::Display for Summary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "tests : {} réussis, {} ignorés en {}",
            self.passed,
            self.ignored,
            seconds_text(self.seconds)
        )?;
        if self.skipped > 0 {
            write!(
                formatter,
                "\ntests : {} tests lents sautés, \"cargo xtask test\" les lance",
                self.skipped
            )?;
        }
        Ok(())
    }
}

struct Outcome {
    events: Events,
    green: bool,
    status: String,
    errors: String,
}

pub fn build() -> Result<Vec<TestBinary>> {
    let output = cargo()
        .args([
            "test",
            "--workspace",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(Stdio::inherit())
        .output()
        .context("impossible de lancer : compilation des tests")?;
    if !output.status.success() {
        bail!("échec : compilation des tests");
    }
    let binaries = binaries::parse_artifacts(&String::from_utf8_lossy(&output.stdout));
    if binaries.is_empty() {
        bail!("échec : aucun binaire de test trouvé");
    }
    Ok(binaries)
}

pub fn check(binaries: &[TestBinary], options: &Options) -> Result<Summary> {
    let start = Instant::now();
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    let register = workspace_root().join(REGISTER);
    let mut verdicts = Verdicts::load(&register);
    let options = Options {
        cached: options.cached && std::env::var_os("CI").is_none(),
        ..*options
    };
    let fingerprints = parallel(binaries, threads, verdicts::fingerprint)
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let suites: Vec<(String, Option<String>)> = binaries
        .iter()
        .map(|binary| binary.name.clone())
        .zip(fingerprints)
        .collect();
    let plan = jobs::plan(&suites, &verdicts, &options);
    let mut summary = Summary {
        binaries: binaries.len(),
        proven: plan.proven.len(),
        passed: 0,
        ignored: 0,
        skipped: plan.skipped.values().map(Vec::len).sum(),
        seconds: 0.0,
    };
    println!(
        "tests : {} binaires, {} déjà verts, {} à lancer",
        summary.binaries,
        summary.proven,
        summary.binaries - summary.proven
    );
    let outcomes = parallel(&plan.jobs, threads, |job| {
        execute(&binaries[job.binary], job, threads)
    });

    if options.quick {
        summary.skipped += plan
            .proven
            .iter()
            .filter_map(|&binary| verdicts.0.get(&suites[binary].0))
            .map(|record| record.unproven.len())
            .sum::<usize>();
    }
    let mut failed = 0;
    let mut runs: BTreeMap<usize, (Vec<Events>, bool)> = BTreeMap::new();
    for (job, outcome) in plan.jobs.iter().zip(outcomes) {
        failed += report(&binaries[job.binary], &outcome);
        summary.passed += outcome.events.passed;
        summary.ignored += outcome.events.ignored;
        let (events, green) = runs.entry(job.binary).or_insert((Vec::new(), true));
        *green &= outcome.green;
        events.push(outcome.events);
    }
    for (binary, (events, green)) in runs {
        let (name, fingerprint) = &suites[binary];
        let record = verdicts.0.entry(name.clone()).or_default();
        let skipped = plan.skipped.get(&binary).cloned().unwrap_or_default();
        *record = updated(record, fingerprint.clone(), skipped, &events, green);
    }
    verdicts.save(&register)?;
    if failed > 0 {
        bail!("échec : {failed} tests");
    }
    summary.seconds = start.elapsed().as_secs_f64();
    Ok(summary)
}

pub fn run(options: &Options) -> Result<()> {
    let binaries = build()?;
    let summary = check(&binaries, options)?;
    println!("{summary}");
    Ok(())
}

pub fn seconds_text(seconds: f64) -> String {
    format!("{seconds:.1} s").replace('.', ",")
}

fn parallel<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = work(item);
                    done.lock()
                        .expect("aucun fil n'a paniqué")
                        .push((index, result));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("aucun fil n'a paniqué");
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

fn execute(binary: &TestBinary, job: &Job, threads: usize) -> Outcome {
    let test_threads = if job.estimate.is_infinite() {
        threads
    } else {
        1
    };
    let mut command = Command::new(&binary.executable);
    command
        .current_dir(&binary.directory)
        .env("CARGO_MANIFEST_DIR", &binary.directory)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["-Zunstable-options", "--format=json", "--report-time"])
        .arg(format!("--test-threads={test_threads}"));
    match &job.filter {
        Filter::Everything => {}
        Filter::Only(test) => {
            command.args(["--exact", test]);
        }
        Filter::Except(tests) => {
            command.arg("--exact");
            for test in tests {
                command.args(["--skip", test]);
            }
        }
    }
    match command.output() {
        Ok(output) => {
            let events = events::parse(&String::from_utf8_lossy(&output.stdout));
            Outcome {
                green: output.status.success() && events.succeeded,
                events,
                status: output.status.to_string(),
                errors: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }
        Err(error) => Outcome {
            events: Events::default(),
            green: false,
            status: error.to_string(),
            errors: String::new(),
        },
    }
}

fn report(binary: &TestBinary, outcome: &Outcome) -> usize {
    let package = binary.name.split("::").next().unwrap_or_default();
    for failure in &outcome.events.failures {
        println!("---- {} {}", binary.name, failure.test);
        println!("{}", failure.output.trim_end());
        println!("relancer : cargo test -p {package} {}", failure.test);
    }
    if outcome.green || !outcome.events.failures.is_empty() {
        return outcome.events.failures.len();
    }
    println!("---- {} ({})", binary.name, outcome.status);
    let lines: Vec<&str> = outcome.errors.lines().collect();
    for line in &lines[lines.len().saturating_sub(STDERR_TAIL_LINES)..] {
        println!("{line}");
    }
    1
}

fn updated(
    record: &Record,
    fingerprint: Option<String>,
    skipped: Vec<String>,
    outcomes: &[Events],
    green: bool,
) -> Record {
    let same_binary = fingerprint.is_some() && fingerprint == record.fingerprint;
    let mut seconds = record.seconds.clone();
    if green {
        seconds.retain(|test, _| {
            skipped.contains(test) || (same_binary && !record.unproven.contains(test))
        });
    }
    for events in outcomes {
        seconds.extend(events.seconds.clone());
    }
    Record {
        fingerprint: fingerprint.filter(|_| green),
        unproven: skipped,
        seconds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        Record {
            fingerprint: Some("a".into()),
            unproven: vec!["slow".into()],
            seconds: BTreeMap::from([
                ("fast".into(), 0.1),
                ("gone".into(), 2.0),
                ("slow".into(), 3.0),
            ]),
        }
    }

    fn outcome(test: &str, seconds: f64) -> Events {
        Events {
            seconds: BTreeMap::from([(test.into(), seconds)]),
            ..Events::default()
        }
    }

    #[test]
    fn a_green_full_run_proves_the_binary() {
        let outcomes = [outcome("fast", 0.2), outcome("slow", 2.0)];
        let new = updated(&record(), Some("b".into()), Vec::new(), &outcomes, true);
        assert_eq!(new.fingerprint.as_deref(), Some("b"));
        assert!(new.unproven.is_empty());
        assert_eq!(
            new.seconds,
            BTreeMap::from([("fast".into(), 0.2), ("slow".into(), 2.0)])
        );
    }

    #[test]
    fn a_green_quick_run_keeps_the_skipped_tests_unproven() {
        let outcomes = [outcome("fast", 0.2)];
        let skipped = vec!["slow".to_string()];
        let new = updated(&record(), Some("b".into()), skipped, &outcomes, true);
        assert_eq!(new.fingerprint.as_deref(), Some("b"));
        assert_eq!(new.unproven, ["slow"]);
        assert_eq!(
            new.seconds,
            BTreeMap::from([("fast".into(), 0.2), ("slow".into(), 3.0)])
        );
    }

    #[test]
    fn a_red_run_forgets_the_fingerprint() {
        let new = updated(&record(), Some("b".into()), Vec::new(), &[], false);
        assert_eq!(new.fingerprint, None);
        assert_eq!(new.seconds, record().seconds);
    }

    #[test]
    fn a_green_run_forgets_the_tests_that_no_longer_exist() {
        let outcomes = [outcome("fast", 0.2), outcome("slow", 2.0)];
        let new = updated(&record(), Some("b".into()), Vec::new(), &outcomes, true);
        assert!(!new.seconds.contains_key("gone"));
    }

    #[test]
    fn proving_skipped_tests_forgets_the_missing_ones_and_keeps_the_others() {
        let old = Record {
            unproven: vec!["gone".into(), "slow".into()],
            ..record()
        };
        let outcomes = [outcome("slow", 2.0)];
        let new = updated(&old, Some("a".into()), Vec::new(), &outcomes, true);
        assert_eq!(
            new.seconds,
            BTreeMap::from([("fast".into(), 0.1), ("slow".into(), 2.0)])
        );
    }

    #[test]
    fn the_summary_names_the_skipped_tests() {
        let mut summary = Summary {
            binaries: 74,
            proven: 62,
            passed: 1796,
            ignored: 9,
            skipped: 0,
            seconds: 63.31,
        };
        assert_eq!(seconds_text(63.31), "63,3 s");
        assert_eq!(
            summary.to_string(),
            "tests : 1796 réussis, 9 ignorés en 63,3 s"
        );
        summary.skipped = 47;
        assert_eq!(
            summary.to_string(),
            "tests : 1796 réussis, 9 ignorés en 63,3 s\ntests : 47 tests lents sautés, \"cargo xtask test\" les lance"
        );
    }
}
