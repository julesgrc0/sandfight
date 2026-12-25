use std::collections::HashSet;
use std::num::NonZero;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use anyhow::anyhow;

use super::binaries::{Built, TestBinary};
use super::jobs::{self, Job};
use super::keys::{self, Keys, Memory};
use super::queue::Queue;
use super::store::Store;
use super::{Outcome, Run, Summary, Tally, execute, names, report};
use crate::children::{self, Cancel, Stderr, Stopped};

const NICENESS: &str = "10";
const WORKERS: usize = 32;

pub struct Group {
    pub binaries: Vec<TestBinary>,
    pub keys: Keys,
}

struct Task {
    group: Arc<Group>,
    job: Job,
}

struct Done {
    group: Arc<Group>,
    job: Job,
    outcome: Outcome,
}

struct Pass<'a> {
    queue: Queue<Task>,
    deferred: Mutex<Vec<Task>>,
    done: Mutex<Vec<Done>>,
    groups: Mutex<Vec<Arc<Group>>>,
    totals: Mutex<Summary>,
    building: AtomicBool,
    nice: bool,
    cancel: &'a Cancel,
}

pub struct Session<'a> {
    pub root: &'a Path,
    pub quick: bool,
    pub cached: bool,
    pub ran: &'a HashSet<u64>,
    pub cancel: &'a Cancel,
}

pub fn threads() -> usize {
    thread::available_parallelism().map_or(1, NonZero::get)
}

fn nice_found() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        cfg!(unix)
            && Command::new("nice")
                .arg("true")
                .output()
                .is_ok_and(|output| output.status.success())
    })
}

pub fn niced(command: Command, niceness: &str) -> Command {
    if !nice_found() {
        return command;
    }
    let mut lowered = Command::new("nice");
    lowered
        .args(["-n", niceness])
        .arg(command.get_program())
        .args(command.get_args());
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => lowered.env(name, value),
            None => lowered.env_remove(name),
        };
    }
    if let Some(folder) = command.get_current_dir() {
        lowered.current_dir(folder);
    }
    lowered
}

pub fn behind_the_tests(command: Command) -> Command {
    niced(command, NICENESS)
}

impl<'a> Pass<'a> {
    fn new(limit: usize, building: bool, cancel: &'a Cancel) -> Pass<'a> {
        Pass {
            queue: Queue::new(limit),
            deferred: Mutex::default(),
            done: Mutex::default(),
            groups: Mutex::default(),
            totals: Mutex::new(Summary::default()),
            building: AtomicBool::new(building),
            nice: building && nice_found(),
            cancel,
        }
    }

    fn plan(&self, session: &Session, group: Arc<Group>) {
        let store = Store::open(session.root);
        let proven = |key| session.ran.contains(&key) || session.cached && store.is_proven(key);
        let plan = jobs::plan(
            &group.binaries,
            &group.keys.tests,
            &store,
            session.quick,
            proven,
        );
        {
            let mut totals = self.totals.lock().expect("aucun fil n'a paniqué");
            totals.proven += plan.proven;
            totals.skipped += plan.skipped;
            totals.ignored += plan.ignored;
            totals.launched += plan.to_run();
        }
        self.groups
            .lock()
            .expect("aucun fil n'a paniqué")
            .push(Arc::clone(&group));
        let task = |job| Task {
            group: Arc::clone(&group),
            job,
        };
        self.deferred
            .lock()
            .expect("aucun fil n'a paniqué")
            .extend(plan.alone.into_iter().map(task));
        for job in plan.jobs {
            self.queue.push(job.estimate, task(job));
        }
    }

    fn execute(&self, task: Task) {
        let binary = &task.group.binaries[task.job.binary];
        let niced = self.nice && self.building.load(Ordering::SeqCst);
        let tests = names(&task.job, &task.group.keys.tests);
        if let Ok(outcome) = execute(binary, &tests, niced.then_some(NICENESS), self.cancel) {
            self.done.lock().expect("aucun fil n'a paniqué").push(Done {
                group: task.group,
                job: task.job,
                outcome,
            });
        }
    }

    fn run_deferred(&self) {
        self.queue.drain();
        let deferred = std::mem::take(&mut *self.deferred.lock().expect("aucun fil n'a paniqué"));
        self.queue.widen(deferred.len().max(threads()));
        for task in deferred {
            self.queue.push(task.job.estimate, task);
        }
        self.queue.drain();
    }

    fn conclude(self, session: &Session, start: Instant) -> Result<Finished, Stopped> {
        let done = self.done.into_inner().expect("aucun fil n'a paniqué");
        let groups = self.groups.into_inner().expect("aucun fil n'a paniqué");
        let mut store = Store::open(session.root);
        let mut tally = Tally::default();
        let mut unsaved = false;
        for group in &groups {
            let rewritten = group.keys.rewritten();
            let mut own = Tally::default();
            for done in done.iter().filter(|done| Arc::ptr_eq(&done.group, group)) {
                let binary = &group.binaries[done.job.binary];
                own.failed += report(binary, &done.outcome, &mut own.failures);
                own.record(
                    binary,
                    &done.job,
                    &group.keys.tests,
                    &done.outcome,
                    &rewritten,
                );
            }
            if group.keys.still_true() {
                store.prove(&own.proven)?;
                tally.proven.append(&mut own.proven);
            } else {
                unsaved = true;
            }
            tally.passed += own.passed;
            tally.failed += own.failed;
            tally.failures.push_str(&own.failures);
            tally.measures.append(&mut own.measures);
        }
        if unsaved {
            tally.failures.push_str(
                "tests : binaires remplacés pendant l'exécution, des verdicts ne sont pas enregistrés\n",
            );
        }
        store.learn(&tally.measures)?;
        session.cancel.check()?;
        let mut summary = self.totals.into_inner().expect("aucun fil n'a paniqué");
        summary.passed = tally.passed;
        summary.seconds = start.elapsed().as_secs_f64();
        let run = Run {
            summary,
            failures: tally.failures,
            failed: tally.failed,
            unsaved,
        };
        Ok(Finished {
            groups,
            run,
            proven: tally.proven,
        })
    }
}

pub struct Finished {
    pub groups: Vec<Arc<Group>>,
    pub run: Run,
    pub proven: Vec<u64>,
}

pub fn run_known(session: &Session, groups: &[Arc<Group>]) -> Result<Finished, Stopped> {
    let start = Instant::now();
    let pass = Pass::new(threads(), false, session.cancel);
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| pass.queue.work(|task| pass.execute(task)));
        }
        for group in groups {
            pass.plan(session, Arc::clone(group));
        }
        pass.run_deferred();
        pass.queue.close();
    });
    pass.conclude(session, start)
}

fn gather(
    session: &Session,
    pass: &Pass,
    memory: &mut Memory,
    announced: Receiver<(TestBinary, Built)>,
    failed: &AtomicBool,
) -> Result<(), Stopped> {
    while let Ok((first, mut built)) = announced.recv() {
        let mut binaries = vec![first];
        while let Ok((binary, later)) = announced.try_recv() {
            binaries.push(binary);
            built = later;
        }
        if failed.load(Ordering::SeqCst) {
            break;
        }
        built.binaries = binaries;
        let keys = keys::keys(session.root, &built, memory, session.cancel)?;
        if failed.load(Ordering::SeqCst) {
            break;
        }
        let group = Group {
            binaries: built.binaries,
            keys,
        };
        pass.plan(session, Arc::new(group));
    }
    Ok(())
}

fn compilation_failure(output: &Output) -> Stopped {
    let shown = String::from_utf8_lossy(&output.stderr);
    Stopped::Failed(anyhow!("{shown}échec : compilation des tests"))
}

pub fn compile(
    cargo: &mut Command,
    root: &Path,
    cancel: &Cancel,
    stderr: Stderr,
    mut announce: impl FnMut(TestBinary, &Built),
) -> Result<Built, Stopped> {
    let mut built = Built::default();
    let output = children::lines(cargo, cancel, stderr, |line| {
        if let Some(binary) = built.absorb(root, line) {
            announce(binary, &built);
        }
    })?;
    if !output.status.success() {
        return Err(compilation_failure(&output));
    }
    if built.binaries.is_empty() {
        return Err(anyhow!("échec : aucun binaire de test trouvé").into());
    }
    Ok(built)
}

pub fn run_while_compiling(
    session: &Session,
    cargo: &mut Command,
    stderr: Stderr,
    memory: &mut Memory,
    compiled: impl FnOnce(),
) -> Result<Finished, Stopped> {
    let start = Instant::now();
    let pass = Pass::new(threads().saturating_sub(1), true, session.cancel);
    let failed = AtomicBool::new(false);
    let built = thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| pass.queue.work(|task| pass.execute(task)));
        }
        let (sender, announced) = mpsc::channel();
        let (pass, failed) = (&pass, &failed);
        let cache = &mut *memory;
        let keyer = scope.spawn(move || gather(session, pass, cache, announced, failed));
        let built = compile(
            cargo,
            session.root,
            session.cancel,
            stderr,
            |binary, built| {
                let _ = sender.send((binary, built.clone()));
            },
        );
        if built.is_ok() {
            compiled();
            pass.building.store(false, Ordering::SeqCst);
            pass.queue.widen(threads());
        } else {
            failed.store(true, Ordering::SeqCst);
            pass.queue.drop_waiting();
        }
        drop(sender);
        let gathered = keyer.join().expect("la préparation n'a pas paniqué");
        if built.is_ok() && gathered.is_ok() {
            pass.run_deferred();
        } else {
            pass.queue.drop_waiting();
            pass.queue.drain();
        }
        pass.queue.close();
        built.and(gathered)
    });
    memory.forget_removed_files();
    let finished = pass.conclude(session, start)?;
    built?;
    Ok(finished)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    const EXECUTABLE: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$*" in
*--list*)
    echo '{ "type": "test", "event": "discovered", "name": "a", "ignore": false }'
    echo '{ "type": "suite", "event": "completed" }'
    ;;
*)
    echo x > "$here/$(basename "$0").ran"
    echo '{ "type": "test", "event": "ok", "name": "a", "exec_time": 0.01 }'
    echo '{ "type": "suite", "event": "ok" }'
    ;;
esac
"#;

    const WAIT_FOR_FIRST: &str =
        "for i in $(seq 500); do [ -f one-0000000000000001.ran ] && break; sleep 0.01; done";

    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str) -> Fake {
            let root =
                std::env::temp_dir().join(format!("xtask-engine-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            let fake = Fake(root);
            fake.executable("one-0000000000000001");
            fake.executable("two-0000000000000002");
            fake
        }

        fn executable(&self, name: &str) {
            let path = self.0.join(name);
            fs::write(&path, EXECUTABLE).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        fn announce(&self, name: &str) -> String {
            format!(
                r#"echo '{{"reason":"compiler-artifact","manifest_path":"{0}/Cargo.toml","target":{{"name":"{name}"}},"profile":{{"test":true}},"executable":"{0}/{name}"}}'"#,
                self.0.display()
            )
        }

        fn script(&self, after_first: &str) -> String {
            format!(
                "{}\n{WAIT_FOR_FIRST}\n{after_first}\n{}",
                self.announce("one-0000000000000001"),
                self.announce("two-0000000000000002")
            )
        }

        fn run(
            &self,
            script: &str,
            cancel: &Cancel,
            compiled: impl FnOnce(),
        ) -> Result<Finished, Stopped> {
            let mut cargo = Command::new("sh");
            cargo.current_dir(&self.0).args(["-c", script]);
            let ran = HashSet::new();
            let session = Session {
                root: &self.0,
                quick: true,
                cached: true,
                ran: &ran,
                cancel,
            };
            run_while_compiling(
                &session,
                &mut cargo,
                Stderr::Captured,
                &mut Memory::default(),
                compiled,
            )
        }

        fn has(&self, file: &str) -> bool {
            self.0.join(file).exists()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_binary_is_tested_before_cargo_has_finished() {
        let fake = Fake::new("early");
        let script = fake.script("[ -f one-0000000000000001.ran ] && echo x > before");
        let mut compiled = false;
        let found = fake
            .run(&script, &Cancel::never(), || compiled = true)
            .unwrap();
        assert!(compiled && fake.has("before"));
        assert_eq!(found.run.summary.launched, 2);
        assert_eq!(found.run.summary.passed, 2);
        assert_eq!(found.proven.len(), 2);
        let again = fake.run(&script, &Cancel::never(), || {}).unwrap();
        assert_eq!(again.run.summary.proven, 2);
        assert_eq!(again.run.summary.launched, 0);
    }

    #[test]
    fn a_failed_compilation_keeps_the_tests_already_green() {
        let fake = Fake::new("red");
        let failing = format!(
            "{}\n{WAIT_FOR_FIRST}\nsleep 0.3\necho casse >&2\nexit 1",
            fake.announce("one-0000000000000001")
        );
        let mut compiled = false;
        let stopped = fake.run(&failing, &Cancel::never(), || compiled = true);
        let Err(Stopped::Failed(error)) = stopped.map(|_| ()) else {
            panic!("la compilation devait échouer");
        };
        assert_eq!(error.to_string(), "casse\néchec : compilation des tests");
        assert!(!compiled);
        let again = fake.run(&fake.script(""), &Cancel::never(), || {}).unwrap();
        assert_eq!(again.run.summary.proven, 1);
    }

    #[test]
    fn cancelling_stops_the_compilation_and_the_pass() {
        let fake = Fake::new("cancel");
        let cancel = Cancel::new();
        let script = fake.script("sleep 30");
        let stopped = thread::scope(|scope| {
            scope.spawn(|| {
                while !fake.has("one-0000000000000001.ran") {
                    thread::sleep(Duration::from_millis(5));
                }
                cancel.cancel();
            });
            fake.run(&script, &cancel, || {}).map(|_| ())
        });
        assert!(matches!(stopped, Err(Stopped::Cancelled)));
        assert!(!fake.has("two-0000000000000002.ran"));
    }

    #[test]
    fn a_group_whose_binary_changes_proves_nothing() {
        let fake = Fake::new("witness");
        let script = fake.script("sleep 0.2; echo '# change' >> one-0000000000000001");
        let found = fake.run(&script, &Cancel::never(), || {}).unwrap();
        assert!(found.run.unsaved);
        assert_eq!(found.run.summary.passed, 2);
        assert_eq!(found.proven.len(), 1);
    }
}
