mod binaries;
mod events;
mod graph;
mod jobs;
mod keys;
mod objects;
#[cfg(all(test, target_os = "linux"))]
mod rig;
mod scope;
mod sessions;
mod store;

use std::fmt;
use std::num::NonZero;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result, bail};

use binaries::{Built, TestBinary};
use events::Events;
use jobs::{Job, Plan};
use keys::Keyed;
use store::Store;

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
    pub proven: usize,
    pub passed: usize,
    pub ignored: u32,
    pub skipped: usize,
    pub seconds: f64,
    pub launched: usize,
}

impl fmt::Display for Summary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.launched == 0 {
            write!(
                formatter,
                "tests : {} déjà verts, {} ignorés",
                self.proven, self.ignored
            )?;
        } else {
            write!(
                formatter,
                "tests : {} réussis, {} ignorés en {}",
                self.passed,
                self.ignored,
                seconds_text(self.seconds)
            )?;
        }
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

impl Outcome {
    fn ended_normally(&self) -> bool {
        self.green || !self.events.failures.is_empty()
    }
}

#[derive(Default)]
struct Tally {
    proven: Vec<u64>,
    measures: Vec<(String, f64)>,
    passed: usize,
    failed: usize,
}

pub fn build() -> Result<Built> {
    let output = cargo()
        .args([
            "test",
            "--workspace",
            "--tests",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(Stdio::inherit())
        .output()
        .context("impossible de lancer : compilation des tests")?;
    if !output.status.success() {
        bail!("échec : compilation des tests");
    }
    let built =
        binaries::parse_artifacts(&workspace_root(), &String::from_utf8_lossy(&output.stdout));
    if built.binaries.is_empty() {
        bail!("échec : aucun binaire de test trouvé");
    }
    Ok(built)
}

pub fn check(built: &Built, options: &Options) -> Result<Summary> {
    let start = Instant::now();
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    let root = workspace_root();
    let options = Options {
        cached: options.cached && std::env::var_os("CI").is_none(),
        ..*options
    };
    let keys = keys::keys(&root, built)?;
    let mut store = Store::open(&root);
    let plan = jobs::plan(&built.binaries, &keys.tests, &store, &options);
    announce(&plan);
    let run = |job: &Job| execute(&built.binaries[job.binary], &names(job, &keys.tests));
    let mut outcomes = parallel(&plan.jobs, threads, run);
    outcomes.extend(plan.alone.iter().map(run));

    let mut tally = Tally::default();
    for (job, outcome) in plan.jobs.iter().chain(&plan.alone).zip(&outcomes) {
        let binary = &built.binaries[job.binary];
        tally.failed += report(binary, outcome);
        tally.record(binary, job, &keys.tests, outcome);
    }
    if keys.still_true() {
        store.prove(&tally.proven)?;
    } else {
        println!("tests : binaires remplacés pendant l'exécution, aucun verdict enregistré");
    }
    store.learn(&tally.measures)?;
    if tally.failed > 0 {
        bail!("échec : {} tests", tally.failed);
    }
    Ok(Summary {
        proven: plan.proven,
        passed: tally.passed,
        ignored: plan.ignored,
        skipped: plan.skipped,
        seconds: start.elapsed().as_secs_f64(),
        launched: plan.to_run(),
    })
}

pub fn run(options: &Options) -> Result<()> {
    let built = build()?;
    let summary = check(&built, options)?;
    println!("{summary}");
    Ok(())
}

fn announce(plan: &Plan) {
    let launched = plan.to_run();
    if launched > 0 {
        println!(
            "tests : {}, {} déjà verts, {launched} à lancer",
            plan.proven + plan.skipped + launched,
            plan.proven
        );
    }
}

fn names<'a>(job: &Job, tests: &'a [Keyed]) -> Vec<&'a str> {
    job.tests
        .iter()
        .map(|&test| tests[test].name.as_str())
        .collect()
}

impl Tally {
    fn record(&mut self, binary: &TestBinary, job: &Job, tests: &[Keyed], outcome: &Outcome) {
        let events = &outcome.events;
        for &number in &job.tests {
            let test = &tests[number];
            if events.passed.contains(&test.name) {
                self.passed += 1;
                if outcome.ended_normally() {
                    self.proven.push(test.key);
                }
            }
            if let Some(&seconds) = events.seconds.get(&test.name) {
                self.measures
                    .push((jobs::test_id(binary, &test.name), seconds));
            }
        }
    }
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

fn execute(binary: &TestBinary, tests: &[&str]) -> Outcome {
    let output = Command::new(&binary.executable)
        .current_dir(&binary.directory)
        .env("CARGO_MANIFEST_DIR", &binary.directory)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["-Zunstable-options", "--format=json", "--report-time"])
        .args(["--test-threads=1", "--exact"])
        .args(tests)
        .output();
    match output {
        Ok(output) => {
            let events = events::parse(&String::from_utf8_lossy(&output.stdout));
            Outcome {
                green: output.status.success() && events.succeeded && all_passed(tests, &events),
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

fn all_passed(tests: &[&str], events: &Events) -> bool {
    tests
        .iter()
        .all(|test| events.passed.iter().any(|passed| passed == test))
}

fn report(binary: &TestBinary, outcome: &Outcome) -> usize {
    let package = binary.name.split("::").next().unwrap_or_default();
    for failure in &outcome.events.failures {
        println!("---- {} {}", binary.name, failure.test);
        println!("{}", failure.output.trim_end());
        println!("relancer : cargo test -p {package} {}", failure.test);
    }
    if outcome.ended_normally() {
        return outcome.events.failures.len();
    }
    println!("---- {} ({})", binary.name, outcome.status);
    let lines: Vec<&str> = outcome.errors.lines().collect();
    for line in &lines[lines.len().saturating_sub(STDERR_TAIL_LINES)..] {
        println!("{line}");
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_the_skipped_tests() {
        let mut summary = Summary {
            proven: 1890,
            passed: 266,
            ignored: 9,
            skipped: 0,
            seconds: 1.21,
            launched: 266,
        };
        assert_eq!(seconds_text(63.31), "63,3 s");
        assert_eq!(
            summary.to_string(),
            "tests : 266 réussis, 9 ignorés en 1,2 s"
        );
        summary.skipped = 47;
        assert_eq!(
            summary.to_string(),
            "tests : 266 réussis, 9 ignorés en 1,2 s\ntests : 47 tests lents sautés, \"cargo xtask test\" les lance"
        );
    }

    #[test]
    fn a_run_with_nothing_to_launch_is_one_line() {
        let summary = Summary {
            proven: 2147,
            passed: 0,
            ignored: 9,
            skipped: 0,
            seconds: 0.4,
            launched: 0,
        };
        assert_eq!(summary.to_string(), "tests : 2147 déjà verts, 9 ignorés");
    }

    #[test]
    fn a_process_that_dies_after_its_tests_proves_nothing() {
        let binary = TestBinary {
            name: "sf-game::suite".into(),
            crate_name: "suite".into(),
            executable: "suite".into(),
            directory: ".".into(),
        };
        let job = Job {
            binary: 0,
            tests: vec![0],
            estimate: 0.1,
        };
        let tests = [Keyed {
            binary: 0,
            name: "a".into(),
            ignored: false,
            key: 7,
        }];
        let outcome = |green| Outcome {
            events: Events {
                passed: vec!["a".into()],
                ..Events::default()
            },
            green,
            status: String::new(),
            errors: String::new(),
        };
        let mut tally = Tally::default();
        tally.record(&binary, &job, &tests, &outcome(false));
        assert_eq!((tally.passed, tally.proven.len()), (1, 0));
        tally.record(&binary, &job, &tests, &outcome(true));
        assert_eq!(tally.proven, [7]);
    }

    #[test]
    fn a_requested_test_without_a_verdict_is_not_green() {
        let events = Events {
            passed: vec!["a".into()],
            ..Events::default()
        };
        assert!(all_passed(&["a"], &events));
        assert!(!all_passed(&["a", "b"], &events));
    }
}
