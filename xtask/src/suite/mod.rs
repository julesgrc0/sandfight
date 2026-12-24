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

use std::collections::HashSet;
use std::fmt;
use std::num::NonZero;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::anyhow;

use binaries::{Built, TestBinary};
use events::Events;
use jobs::Job;
use keys::{Keyed, Keys};

use crate::children::{self, Cancel, Stderr, Stopped};
use crate::run::{TEST_BUILD, cargo, workspace_root};

pub use keys::Memory;
pub use objects::hash_of;
pub use store::Store;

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

impl Summary {
    pub fn report(&self) -> String {
        if self.launched == 0 {
            return self.to_string();
        }
        format!(
            "tests : {}, {} déjà verts, {} à lancer\n{self}",
            self.proven + self.skipped + self.launched,
            self.proven,
            self.launched
        )
    }

    pub fn then(&self, later: &Summary) -> Summary {
        Summary {
            proven: self.proven,
            passed: self.passed + later.passed,
            ignored: later.ignored,
            skipped: later.skipped,
            seconds: self.seconds + later.seconds,
            launched: self.launched + later.launched,
        }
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
    failures: String,
}

pub struct Prepared {
    built: Built,
    keys: Keys,
    root: PathBuf,
}

pub struct Run {
    pub summary: Summary,
    pub failures: String,
    pub failed: usize,
    pub unsaved: bool,
}

pub fn prepare(memory: &mut Memory, cancel: &Cancel, stderr: Stderr) -> Result<Prepared, Stopped> {
    let built = build(cancel, stderr)?;
    let root = workspace_root();
    let keys = keys::keys(&root, &built, memory, cancel)?;
    Ok(Prepared { built, keys, root })
}

fn build(cancel: &Cancel, stderr: Stderr) -> Result<Built, Stopped> {
    let output = children::output(
        cargo()
            .args(TEST_BUILD)
            .arg("--message-format=json-render-diagnostics"),
        cancel,
        stderr,
    )?;
    if !output.status.success() {
        let shown = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("{shown}échec : compilation des tests").into());
    }
    let built =
        binaries::parse_artifacts(&workspace_root(), &String::from_utf8_lossy(&output.stdout));
    if built.binaries.is_empty() {
        return Err(anyhow!("échec : aucun binaire de test trouvé").into());
    }
    Ok(built)
}

impl Prepared {
    pub fn run(&self, quick: bool, cached: bool, cancel: &Cancel) -> Result<Run, Stopped> {
        let start = Instant::now();
        let threads = thread::available_parallelism().map_or(1, NonZero::get);
        let tests = &self.keys.tests;
        let mut store = Store::open(&self.root);
        let options = Options { quick, cached };
        let plan = jobs::plan(&self.built.binaries, tests, &store, &options);
        let run = |job: &Job| {
            let binary = &self.built.binaries[job.binary];
            execute(binary, &names(job, tests), cancel)
        };
        let mut outcomes = parallel(&plan.jobs, threads, run);
        outcomes.extend(parallel(&plan.alone, plan.alone.len(), run));

        let rewritten = self.keys.rewritten();
        let mut tally = Tally::default();
        for (job, outcome) in plan.jobs.iter().chain(&plan.alone).zip(outcomes) {
            let Ok(outcome) = outcome else {
                continue;
            };
            let binary = &self.built.binaries[job.binary];
            tally.failed += report(binary, &outcome, &mut tally.failures);
            tally.record(binary, job, tests, &outcome, &rewritten);
        }
        let unsaved = !self.keys.still_true();
        if unsaved {
            tally.failures.push_str(
                "tests : binaires remplacés pendant l'exécution, aucun verdict enregistré\n",
            );
        } else {
            store.prove(&tally.proven)?;
        }
        store.learn(&tally.measures)?;
        cancel.check()?;
        Ok(Run {
            summary: Summary {
                proven: plan.proven,
                passed: tally.passed,
                ignored: plan.ignored,
                skipped: plan.skipped,
                seconds: start.elapsed().as_secs_f64(),
                launched: plan.to_run(),
            },
            failures: tally.failures,
            failed: tally.failed,
            unsaved,
        })
    }
}

fn names<'a>(job: &Job, tests: &'a [Keyed]) -> Vec<&'a str> {
    job.tests
        .iter()
        .map(|&test| tests[test].name.as_str())
        .collect()
}

impl Tally {
    fn record(
        &mut self,
        binary: &TestBinary,
        job: &Job,
        tests: &[Keyed],
        outcome: &Outcome,
        rewritten: &HashSet<usize>,
    ) {
        let events = &outcome.events;
        for &number in &job.tests {
            let test = &tests[number];
            if events.passed.contains(&test.name) {
                self.passed += 1;
                if outcome.ended_normally() && !rewritten.contains(&number) {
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

pub fn parallel<T: Sync, R: Send>(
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

fn execute(binary: &TestBinary, tests: &[&str], cancel: &Cancel) -> Result<Outcome, Stopped> {
    let mut command = Command::new(&binary.executable);
    command
        .current_dir(&binary.directory)
        .env("CARGO_MANIFEST_DIR", &binary.directory)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["-Zunstable-options", "--format=json", "--report-time"])
        .args(["--test-threads=1", "--exact"])
        .args(tests);
    match children::output(&mut command, cancel, Stderr::Captured) {
        Ok(output) => {
            let events = events::parse(&String::from_utf8_lossy(&output.stdout));
            Ok(Outcome {
                green: output.status.success() && events.succeeded && all_passed(tests, &events),
                events,
                status: output.status.to_string(),
                errors: String::from_utf8_lossy(&output.stderr).into_owned(),
            })
        }
        Err(Stopped::Failed(error)) => Ok(Outcome {
            events: Events::default(),
            green: false,
            status: format!("{error:#}"),
            errors: String::new(),
        }),
        Err(Stopped::Cancelled) => Err(Stopped::Cancelled),
    }
}

fn all_passed(tests: &[&str], events: &Events) -> bool {
    tests
        .iter()
        .all(|test| events.passed.iter().any(|passed| passed == test))
}

fn report(binary: &TestBinary, outcome: &Outcome, text: &mut String) -> usize {
    let package = binary.name.split("::").next().unwrap_or_default();
    let mut add = |line: &str| {
        text.push_str(line);
        text.push('\n');
    };
    for failure in &outcome.events.failures {
        add(&format!("---- {} {}", binary.name, failure.test));
        add(failure.output.trim_end());
        add(&format!(
            "relancer : cargo test -p {package} {}",
            failure.test
        ));
    }
    if outcome.ended_normally() {
        return outcome.events.failures.len();
    }
    add(&format!("---- {} ({})", binary.name, outcome.status));
    let lines: Vec<&str> = outcome.errors.lines().collect();
    for line in &lines[lines.len().saturating_sub(STDERR_TAIL_LINES)..] {
        add(line);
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
    fn a_report_announces_what_it_launches_and_two_runs_add_up() {
        let quick = Summary {
            proven: 10,
            passed: 3,
            ignored: 1,
            skipped: 2,
            seconds: 1.0,
            launched: 3,
        };
        assert!(
            quick
                .report()
                .starts_with("tests : 15, 10 déjà verts, 3 à lancer\ntests : 3 réussis")
        );
        let slow = Summary {
            proven: 13,
            passed: 2,
            ignored: 1,
            skipped: 0,
            seconds: 2.0,
            launched: 2,
        };
        assert_eq!(
            quick.then(&slow).report(),
            "tests : 15, 10 déjà verts, 5 à lancer\ntests : 5 réussis, 1 ignorés en 3,0 s"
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
        tally.record(&binary, &job, &tests, &outcome(false), &HashSet::new());
        assert_eq!((tally.passed, tally.proven.len()), (1, 0));
        tally.record(&binary, &job, &tests, &outcome(true), &HashSet::from([0]));
        assert!(tally.proven.is_empty());
        tally.record(&binary, &job, &tests, &outcome(true), &HashSet::new());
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
