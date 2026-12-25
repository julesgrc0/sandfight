use std::collections::HashSet;
use std::num::NonZero;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, Scope};
use std::time::Instant;

use anyhow::anyhow;

use super::binaries::{Built, TestBinary};
use super::jobs::{self, Job};
use super::keys::{self, Keys, Memory};
use super::queue::Queue;
use super::store::Store;
use super::{LONGEST_TEST, Outcome, Run, Summary, Tally, execute, names, report};
use crate::children::{self, Cancel, Stderr, Stopped};

const BEHIND_THE_COMPILER: &str = "10";
const BEHIND_THE_SLEEPERS: &str = "5";
const WORKERS: usize = 32;
const SLEEPERS: usize = 8;
const BEHIND_EVERY_QUICK_TEST: f64 = -1.0e9;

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

#[derive(Default)]
struct Counts {
    quick: Summary,
    slow: usize,
}

struct Pass<'a> {
    queue: Queue<Task>,
    sleepers: Queue<Task>,
    later: Mutex<Vec<Task>>,
    done: Mutex<Vec<Done>>,
    groups: Mutex<Vec<Arc<Group>>>,
    counts: Mutex<Counts>,
    quick_pending: Mutex<usize>,
    quick_finished: Condvar,
    quick_red: AtomicBool,
    building: AtomicBool,
    split: bool,
    cancel: &'a Cancel,
    slow_cancel: Cancel,
}

pub struct Session<'a> {
    pub root: &'a Path,
    pub slow: bool,
    pub cached: bool,
    pub ran: &'a HashSet<u64>,
    pub cancel: &'a Cancel,
}

pub struct Finished {
    pub groups: Vec<Arc<Group>>,
    pub run: Option<Run>,
    pub proven: Vec<u64>,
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
    niced(command, BEHIND_THE_COMPILER)
}

impl<'a> Pass<'a> {
    fn new(limit: usize, building: bool, split: bool, cancel: &'a Cancel) -> Pass<'a> {
        Pass {
            queue: Queue::new(limit),
            sleepers: Queue::new(SLEEPERS),
            later: Mutex::default(),
            done: Mutex::default(),
            groups: Mutex::default(),
            counts: Mutex::default(),
            quick_pending: Mutex::default(),
            quick_finished: Condvar::new(),
            quick_red: AtomicBool::new(false),
            building: AtomicBool::new(building),
            split,
            cancel,
            slow_cancel: cancel.child(),
        }
    }

    fn start<'s>(&'s self, scope: &'s Scope<'s, '_>) {
        for _ in 0..WORKERS {
            scope.spawn(|| self.queue.work(|task| self.execute(task)));
        }
        for _ in 0..SLEEPERS {
            scope.spawn(|| self.sleepers.work(|task| self.execute(task)));
        }
    }

    fn held_back(&self, job: &Job) -> bool {
        self.split && job.slow
    }

    fn plan(&self, session: &Session, group: Arc<Group>) {
        let store = Store::open(session.root);
        let proven = |key| session.ran.contains(&key) || session.cached && store.is_proven(key);
        let plan = jobs::plan(
            &group.binaries,
            &group.keys.tests,
            &store,
            session.slow,
            proven,
        );
        {
            let mut counts = self.counts.lock().expect("aucun fil n'a paniqué");
            counts.quick.proven += plan.proven;
            counts.quick.ignored += plan.ignored;
            counts.quick.skipped += plan.skipped;
            counts.quick.launched += plan.to_run(false);
            counts.slow += plan.to_run(true);
            if self.split {
                counts.quick.skipped += plan.to_run(true);
            }
        }
        self.groups
            .lock()
            .expect("aucun fil n'a paniqué")
            .push(Arc::clone(&group));
        for job in plan.jobs {
            let task = Task {
                group: Arc::clone(&group),
                job,
            };
            if self.held_back(&task.job) {
                self.later.lock().expect("aucun fil n'a paniqué").push(task);
                continue;
            }
            *self.quick_pending.lock().expect("aucun fil n'a paniqué") += 1;
            self.push(task.job.estimate, task);
        }
    }

    fn push(&self, priority: f64, task: Task) {
        if task.job.waits {
            self.sleepers.push(priority, task);
        } else {
            self.queue.push(priority, task);
        }
    }

    fn release_slow_tests(&self) {
        let later = std::mem::take(&mut *self.later.lock().expect("aucun fil n'a paniqué"));
        for task in later {
            self.push(BEHIND_EVERY_QUICK_TEST + task.job.estimate, task);
        }
    }

    fn niceness(&self, task: &Task) -> Option<&'static str> {
        if task.job.waits {
            None
        } else if self.building.load(Ordering::SeqCst) {
            Some(BEHIND_THE_COMPILER)
        } else {
            Some(BEHIND_THE_SLEEPERS)
        }
    }

    fn execute(&self, task: Task) {
        let held_back = self.held_back(&task.job);
        let cancel = if held_back {
            &self.slow_cancel
        } else {
            self.cancel
        };
        let binary = &task.group.binaries[task.job.binary];
        let tests = names(&task.job, &task.group.keys.tests);
        let outcome = execute(binary, &tests, self.niceness(&task), LONGEST_TEST, cancel);
        if !held_back && self.split && outcome.as_ref().is_ok_and(|outcome| !outcome.green) {
            self.quick_red.store(true, Ordering::SeqCst);
            self.slow_cancel.cancel();
        }
        if let Ok(outcome) = outcome {
            self.done.lock().expect("aucun fil n'a paniqué").push(Done {
                group: task.group,
                job: task.job,
                outcome,
            });
        }
        if !held_back {
            *self.quick_pending.lock().expect("aucun fil n'a paniqué") -= 1;
            self.quick_finished.notify_all();
        }
    }

    fn wait_for_quick_tests(&self) {
        let pending = self.quick_pending.lock().expect("aucun fil n'a paniqué");
        drop(
            self.quick_finished
                .wait_while(pending, |pending| *pending > 0)
                .expect("aucun fil n'a paniqué"),
        );
    }

    fn drain(&self) {
        self.queue.drain();
        self.sleepers.drain();
    }

    fn close(&self) {
        self.queue.close();
        self.sleepers.close();
    }

    fn abandon(&self) {
        self.later.lock().expect("aucun fil n'a paniqué").clear();
        let dropped = self.queue.drop_waiting() + self.sleepers.drop_waiting();
        {
            let mut pending = self.quick_pending.lock().expect("aucun fil n'a paniqué");
            *pending = pending.saturating_sub(dropped);
        }
        self.quick_finished.notify_all();
    }

    fn conclude(
        &self,
        session: &Session,
        start: Instant,
        mut summary: Summary,
    ) -> Result<(Run, Vec<u64>), Stopped> {
        let done = std::mem::take(&mut *self.done.lock().expect("aucun fil n'a paniqué"));
        let groups = self.groups.lock().expect("aucun fil n'a paniqué").clone();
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
        summary.passed = tally.passed;
        summary.seconds = start.elapsed().as_secs_f64();
        let run = Run {
            summary,
            failures: tally.failures,
            failed: tally.failed,
            unsaved,
        };
        Ok((run, tally.proven))
    }

    fn finished(self, run: Option<Run>, proven: Vec<u64>) -> Finished {
        Finished {
            groups: self.groups.into_inner().expect("aucun fil n'a paniqué"),
            run,
            proven,
        }
    }
}

pub fn run_known(session: &Session, groups: &[Arc<Group>]) -> Result<Finished, Stopped> {
    let start = Instant::now();
    let pass = Pass::new(threads(), false, false, session.cancel);
    thread::scope(|scope| {
        pass.start(scope);
        for group in groups {
            pass.plan(session, Arc::clone(group));
        }
        pass.drain();
        pass.close();
    });
    let summary = {
        let counts = pass.counts.lock().expect("aucun fil n'a paniqué");
        Summary {
            launched: counts.quick.launched + counts.slow,
            ..counts.quick.clone()
        }
    };
    let (run, proven) = pass.conclude(session, start, summary)?;
    Ok(pass.finished(Some(run), proven))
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
    quick_done: impl FnOnce(Run),
) -> Result<Finished, Stopped> {
    let start = Instant::now();
    let limit = threads().saturating_sub(1);
    let pass = Pass::new(limit, true, session.slow, session.cancel);
    let failed = AtomicBool::new(false);
    let outcome = thread::scope(|scope| {
        pass.start(scope);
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
            pass.abandon();
        }
        drop(sender);
        let gathered = keyer.join().expect("la préparation n'a pas paniqué");
        let outcome = built.and(gathered).and_then(|()| {
            pass.release_slow_tests();
            pass.wait_for_quick_tests();
            let quick = pass
                .counts
                .lock()
                .expect("aucun fil n'a paniqué")
                .quick
                .clone();
            let (run, proven) = pass.conclude(session, start, quick)?;
            quick_done(run);
            Ok((proven, start.elapsed()))
        });
        if outcome.is_err() {
            pass.abandon();
            pass.slow_cancel.cancel();
        }
        pass.drain();
        pass.close();
        outcome
    });
    memory.forget_removed_files();
    let (mut proven, quick_elapsed) = match outcome {
        Ok(found) => found,
        Err(error) => {
            pass.conclude(session, start, Summary::default())?;
            return Err(error);
        }
    };
    let summary = {
        let counts = pass.counts.lock().expect("aucun fil n'a paniqué");
        Summary {
            proven: counts.quick.proven,
            ignored: counts.quick.ignored,
            launched: counts.slow,
            ..Summary::default()
        }
    };
    let red = pass.quick_red.load(Ordering::SeqCst);
    let (mut run, slow_proven) = pass.conclude(session, start, summary)?;
    run.summary.seconds = start.elapsed().saturating_sub(quick_elapsed).as_secs_f64();
    proven.extend(slow_proven);
    let wanted = session.slow && !red;
    Ok(pass.finished(wanted.then_some(run), proven))
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    const EXECUTABLE: &str = r#"#!/bin/sh
here=$(cd "$(dirname "$0")" && pwd)
case "$*" in
*--list*)
    for name in $(cat "$0.tests"); do
        echo '{ "type": "test", "event": "discovered", "name": "'$name'", "ignore": false }'
    done
    echo '{ "type": "suite", "event": "completed" }'
    ;;
*)
    while [ "$1" != "--exact" ]; do shift; done
    shift
    for name in "$@"; do
        echo "start $name" >> "$here/log"
        if [ -f "$here/$name.sh" ]; then . "$here/$name.sh"; fi
        echo "end $name" >> "$here/log"
        event=ok
        if [ -f "$here/$name.red" ]; then event=failed; fi
        echo '{ "type": "test", "event": "'$event'", "name": "'$name'", "exec_time": 0.01 }'
    done
    echo '{ "type": "suite", "event": "ok" }'
    ;;
esac
"#;

    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str) -> Fake {
            let root =
                std::env::temp_dir().join(format!("xtask-engine-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("sf-net")).unwrap();
            Fake(root)
        }

        fn binary(&self, number: u32, tests: &[&str]) -> String {
            let name = format!("suite-{number:016x}");
            let path = self.0.join(&name);
            fs::write(&path, EXECUTABLE).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            fs::write(self.0.join(format!("{name}.tests")), tests.join("\n")).unwrap();
            format!(
                r#"echo '{{"reason":"compiler-artifact","manifest_path":"{0}/sf-net/Cargo.toml","target":{{"name":"suite"}},"profile":{{"test":true}},"executable":"{0}/{name}"}}'"#,
                self.0.display()
            )
        }

        fn test(&self, name: &str, script: &str) {
            fs::write(self.0.join(format!("{name}.sh")), script).unwrap();
        }

        fn lasts(&self, name: &str, seconds: f64) {
            let id = format!("sf-net::suite {name}");
            Store::open(&self.0).learn(&[(id, seconds)]).unwrap();
        }

        fn wait_for(&self, file: &str) -> String {
            format!(
                r#"for i in $(seq 500); do [ -f "{0}" ] && break; sleep 0.01; done; [ -f "{0}" ] && echo x > "{0}.seen""#,
                self.0.join(file).display()
            )
        }

        fn run(
            &self,
            cargo: &str,
            slow: bool,
            cancel: &Cancel,
            compiled: impl FnOnce(),
            quick_done: impl FnOnce(Run),
        ) -> Result<Finished, Stopped> {
            let mut command = Command::new("sh");
            command.current_dir(&self.0).args(["-c", cargo]);
            let ran = HashSet::new();
            let session = Session {
                root: &self.0,
                slow,
                cached: true,
                ran: &ran,
                cancel,
            };
            run_while_compiling(
                &session,
                &mut command,
                Stderr::Captured,
                &mut Memory::default(),
                compiled,
                quick_done,
            )
        }

        fn quickly(&self, cargo: &str) -> Result<Run, Stopped> {
            let mut quick = None;
            self.run(
                cargo,
                false,
                &Cancel::never(),
                || {},
                |run| quick = Some(run),
            )?;
            Ok(quick.expect("les tests rapides ont un résultat"))
        }

        fn has(&self, file: &str) -> bool {
            self.0.join(file).exists()
        }

        fn log(&self) -> Vec<String> {
            fs::read_to_string(self.0.join("log"))
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn two_binaries(fake: &Fake, after_first: &str) -> String {
        let one = fake.binary(1, &["a"]);
        let two = fake.binary(2, &["b"]);
        let first = fake.wait_for("log");
        format!("{one}\n{first}\n{after_first}\n{two}")
    }

    #[test]
    fn a_binary_is_tested_before_cargo_has_finished() {
        let fake = Fake::new("early");
        let script = two_binaries(&fake, "");
        let mut compiled = false;
        let mut quick = None;
        fake.run(
            &script,
            false,
            &Cancel::never(),
            || compiled = true,
            |run| quick = Some(run),
        )
        .unwrap();
        assert!(compiled && fake.has("log.seen"));
        let quick = quick.unwrap().summary;
        assert_eq!((quick.launched, quick.passed), (2, 2));
        let again = fake.quickly(&script).unwrap().summary;
        assert_eq!((again.proven, again.launched), (2, 0));
    }

    #[test]
    fn a_failed_compilation_keeps_the_tests_already_green() {
        let fake = Fake::new("red");
        let one = fake.binary(1, &["a"]);
        let failing = format!(
            "{one}\n{}\nsleep 0.3\necho casse >&2\nexit 1",
            fake.wait_for("log")
        );
        let stopped = fake.quickly(&failing).map(|_| ());
        let Err(Stopped::Failed(error)) = stopped else {
            panic!("la compilation devait échouer");
        };
        assert_eq!(error.to_string(), "casse\néchec : compilation des tests");
        assert_eq!(fake.quickly(&one).unwrap().summary.proven, 1);
    }

    #[test]
    fn cancelling_stops_the_compilation_and_the_pass() {
        let fake = Fake::new("cancel");
        let cancel = Cancel::new();
        let script = two_binaries(&fake, "sleep 30");
        let stopped = thread::scope(|scope| {
            scope.spawn(|| {
                while !fake.has("log") {
                    thread::sleep(Duration::from_millis(5));
                }
                cancel.cancel();
            });
            fake.run(&script, false, &cancel, || {}, |_| {}).map(|_| ())
        });
        assert!(matches!(stopped, Err(Stopped::Cancelled)));
        assert!(!fake.log().contains(&"start b".to_string()));
    }

    #[test]
    fn a_group_whose_binary_changes_proves_nothing() {
        let fake = Fake::new("witness");
        let change = format!("sleep 0.2; echo '# change' >> suite-{:016x}", 1);
        let script = two_binaries(&fake, &change);
        let mut quick = None;
        let found = fake
            .run(
                &script,
                false,
                &Cancel::never(),
                || {},
                |run| quick = Some(run),
            )
            .unwrap();
        let quick = quick.unwrap();
        assert!(quick.unsaved);
        assert_eq!(quick.summary.passed, 2);
        assert_eq!(found.proven.len(), 1);
    }

    #[test]
    fn a_slow_test_waits_for_the_build_and_the_quick_tests() {
        let fake = Fake::new("order");
        let binary = fake.binary(1, &["slow", "quick", "other"]);
        fake.lasts("slow", 5.0);
        fake.lasts("quick", 0.5);
        fake.lasts("other", 0.4);
        fake.test("quick", "sleep 0.2");
        fake.test(
            "slow",
            &format!(
                r#"[ -f "{}" ] && echo x > "$here/after""#,
                fake.0.join("built").display()
            ),
        );
        let cargo = format!("{binary}\nsleep 0.4\necho x > built");
        fake.run(&cargo, true, &Cancel::never(), || {}, |_| {})
            .unwrap();
        assert!(fake.has("after"));
        let log = fake.log();
        let position = |line: &str| log.iter().position(|found| found == line).unwrap();
        assert!(position("start slow") > position("start quick"), "{log:?}");
        assert!(position("start slow") > position("start other"), "{log:?}");
    }

    #[test]
    fn the_quick_verdict_comes_before_the_slow_tests_end() {
        let fake = Fake::new("published");
        let binary = fake.binary(1, &["slow", "quick"]);
        fake.lasts("slow", 5.0);
        fake.test("slow", &fake.wait_for("published"));
        let mut quick = None;
        let found = fake
            .run(
                &binary,
                true,
                &Cancel::never(),
                || {},
                |run| {
                    fs::write(fake.0.join("published"), "").unwrap();
                    quick = Some(run.summary);
                },
            )
            .unwrap();
        assert!(fake.has("published.seen"));
        let quick = quick.unwrap();
        assert_eq!((quick.launched, quick.passed, quick.skipped), (1, 1, 1));
        let slow = found.run.unwrap().summary;
        assert_eq!((slow.launched, slow.passed, slow.skipped), (1, 1, 0));
        assert_eq!(found.proven.len(), 2);
    }

    #[test]
    fn a_red_quick_test_kills_the_slow_ones() {
        let fake = Fake::new("kill");
        let binary = fake.binary(1, &["slow", "quick"]);
        fake.lasts("slow", 30.0);
        fake.test("slow", "exec sleep 30");
        fake.test(
            "quick",
            r#"for i in $(seq 200); do grep -q "start slow" "$here/log" && break; sleep 0.01; done"#,
        );
        fs::write(fake.0.join("quick.red"), "").unwrap();
        let start = Instant::now();
        let found = fake
            .run(&binary, true, &Cancel::never(), || {}, |_| {})
            .unwrap();
        assert!(found.run.is_none());
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_quick_request_starts_no_slow_test() {
        let fake = Fake::new("quick-only");
        let binary = fake.binary(1, &["slow", "quick"]);
        fake.lasts("slow", 5.0);
        let quick = fake.quickly(&binary).unwrap().summary;
        assert_eq!((quick.launched, quick.skipped), (1, 1));
        assert!(!fake.log().contains(&"start slow".to_string()));
    }

    #[test]
    fn a_sleeping_test_starts_while_every_computing_place_is_taken() {
        let fake = Fake::new("sleeper");
        let busy: Vec<String> = (0..threads())
            .map(|number| format!("busy{number}"))
            .collect();
        let mut tests: Vec<&str> = busy.iter().map(String::as_str).collect();
        tests.push("rtc_sleeper");
        let binary = fake.binary(1, &tests);
        for name in &busy {
            fake.lasts(name, 0.9);
            fake.test(name, &fake.wait_for("woke"));
        }
        fake.test("rtc_sleeper", r#"echo x > "$here/woke""#);
        let quick = fake.quickly(&binary).unwrap().summary;
        assert_eq!(quick.passed, threads() + 1);
        assert!(fake.has("woke.seen"));
    }
}
