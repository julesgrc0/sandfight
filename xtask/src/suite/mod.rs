mod binaries;
mod engine;
mod events;
mod graph;
mod jobs;
mod keys;
mod objects;
mod queue;
#[cfg(all(test, target_os = "linux"))]
mod rig;
mod scope;
mod sessions;
mod store;

use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use binaries::TestBinary;
use engine::{Group, Session};
use events::Events;
use jobs::Job;
use keys::Keyed;

use crate::children::{self, Bounded, Cancel, Stderr, Stopped};
use crate::run::{TEST_BUILD, cargo, workspace_root};

pub use engine::behind_the_tests;
pub use keys::Memory;
pub use objects::hash_of;
pub use store::Store;

const STDERR_TAIL_LINES: usize = 20;
pub const LONGEST_TEST: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Default)]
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
                "\ntests : {} tests lents sautés, \"cargo xtask test\" les lance quand les rapides sont verts",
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
    unfinished: Vec<String>,
}

impl Outcome {
    fn ended_normally(&self) -> bool {
        self.unfinished.is_empty() && (self.green || !self.events.failures.is_empty())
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
    groups: Vec<Arc<Group>>,
    root: PathBuf,
    ran: HashSet<u64>,
}

pub struct Run {
    pub summary: Summary,
    pub failures: String,
    pub failed: usize,
    pub unsaved: bool,
}

fn cargo_build() -> Command {
    let mut command = cargo();
    command
        .args(TEST_BUILD)
        .arg("--message-format=json-render-diagnostics");
    command
}

pub fn prepare(memory: &mut Memory, cancel: &Cancel, stderr: Stderr) -> Result<Prepared, Stopped> {
    let root = workspace_root();
    let built = engine::compile(&mut cargo_build(), &root, cancel, stderr, |_, _| {})?;
    let keys = keys::keys(&root, &built, memory, cancel)?;
    memory.forget_removed_files();
    let group = Group {
        binaries: built.binaries,
        keys,
    };
    Ok(Prepared {
        groups: vec![Arc::new(group)],
        root,
        ran: HashSet::new(),
    })
}

pub fn prepare_and_test(
    memory: &mut Memory,
    slow: bool,
    cached: bool,
    cancel: &Cancel,
    stderr: Stderr,
    compiled: impl FnOnce(),
    quick_done: impl FnOnce(Run),
) -> Result<(Prepared, Option<Run>), Stopped> {
    let root = workspace_root();
    let ran = HashSet::new();
    let session = Session {
        root: &root,
        slow,
        cached,
        ran: &ran,
        cancel,
    };
    let finished = engine::run_while_compiling(
        &session,
        &mut cargo_build(),
        stderr,
        memory,
        compiled,
        quick_done,
    )?;
    let prepared = Prepared {
        groups: finished.groups,
        ran: finished.proven.into_iter().collect(),
        root,
    };
    Ok((prepared, finished.run))
}

impl Prepared {
    pub fn run(&mut self, quick: bool, cached: bool, cancel: &Cancel) -> Result<Run, Stopped> {
        let session = Session {
            root: &self.root,
            slow: !quick,
            cached,
            ran: &self.ran,
            cancel,
        };
        let finished = engine::run_known(&session, &self.groups)?;
        self.ran.extend(finished.proven);
        finished
            .run
            .ok_or_else(|| Stopped::Failed(anyhow::anyhow!("échec : aucun résultat de tests")))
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

fn execute(
    binary: &TestBinary,
    tests: &[&str],
    niceness: Option<&str>,
    longest: Duration,
    cancel: &Cancel,
) -> Result<Outcome, Stopped> {
    let mut command = Command::new(&binary.executable);
    command
        .current_dir(&binary.directory)
        .env("CARGO_MANIFEST_DIR", &binary.directory)
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["-Zunstable-options", "--format=json", "--report-time"])
        .args(["--test-threads=1", "--exact"])
        .args(tests);
    if let Some(niceness) = niceness {
        command = engine::niced(command, niceness);
    }
    match children::output_within(&mut command, cancel, longest) {
        Ok(Bounded { output, overdue }) => {
            let events = events::parse(&String::from_utf8_lossy(&output.stdout));
            let unfinished = if overdue {
                unfinished(tests, &events)
            } else {
                Vec::new()
            };
            let status = if overdue {
                format!("arrêté après {} s", longest.as_secs())
            } else {
                output.status.to_string()
            };
            Ok(Outcome {
                green: !overdue
                    && output.status.success()
                    && events.succeeded
                    && all_passed(tests, &events),
                events,
                status,
                errors: String::from_utf8_lossy(&output.stderr).into_owned(),
                unfinished,
            })
        }
        Err(Stopped::Failed(error)) => Ok(Outcome {
            events: Events::default(),
            green: false,
            status: format!("{error:#}"),
            errors: String::new(),
            unfinished: Vec::new(),
        }),
        Err(Stopped::Cancelled) => Err(Stopped::Cancelled),
    }
}

fn unfinished(tests: &[&str], events: &Events) -> Vec<String> {
    tests
        .iter()
        .filter(|test| {
            !events.passed.iter().any(|passed| passed == *test)
                && !events.failures.iter().any(|failure| failure.test == **test)
        })
        .map(|test| test.to_string())
        .collect()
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
    for test in &outcome.unfinished {
        add(&format!("non terminé : {test}"));
    }
    let lines: Vec<&str> = outcome.errors.lines().collect();
    for line in &lines[lines.len().saturating_sub(STDERR_TAIL_LINES)..] {
        add(line);
    }
    (outcome.events.failures.len() + outcome.unfinished.len()).max(1)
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
            "tests : 266 réussis, 9 ignorés en 1,2 s\ntests : 47 tests lents sautés, \"cargo xtask test\" les lance quand les rapides sont verts"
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
            slow: false,
            waits: false,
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
            unfinished: Vec::new(),
        };
        let mut tally = Tally::default();
        tally.record(&binary, &job, &tests, &outcome(false), &HashSet::new());
        assert_eq!((tally.passed, tally.proven.len()), (1, 0));
        tally.record(&binary, &job, &tests, &outcome(true), &HashSet::from([0]));
        assert!(tally.proven.is_empty());
        tally.record(&binary, &job, &tests, &outcome(true), &HashSet::new());
        assert_eq!(tally.proven, [7]);
    }

    #[cfg(unix)]
    #[test]
    fn a_test_that_never_ends_is_stopped_and_named() {
        use std::os::unix::fs::PermissionsExt;

        let folder = std::env::temp_dir().join(format!("xtask-endless-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let executable = folder.join("endless");
        let script = r#"#!/bin/sh
echo '{ "type": "test", "event": "ok", "name": "done" }'
exec sleep 30
"#;
        std::fs::write(&executable, script).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
        let binary = TestBinary {
            name: "sf-game::suite".into(),
            crate_name: "suite".into(),
            executable,
            directory: folder.clone(),
        };
        let outcome = execute(
            &binary,
            &["done", "stuck"],
            None,
            Duration::from_millis(500),
            &Cancel::never(),
        )
        .unwrap();
        let mut text = String::new();
        assert_eq!(report(&binary, &outcome, &mut text), 1);
        assert!(!outcome.green && !outcome.ended_normally());
        assert!(
            text.contains("---- sf-game::suite (arrêté après 0 s)"),
            "{text}"
        );
        assert!(text.contains("non terminé : stuck"), "{text}");
        assert!(!text.contains("non terminé : done"), "{text}");
        std::fs::remove_dir_all(&folder).unwrap();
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
