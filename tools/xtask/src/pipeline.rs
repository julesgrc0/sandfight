use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::checks::{Checks, Contents};
use crate::children::{Cancel, Stderr, Stopped};
use crate::resident;
use crate::run::workspace_root;
use crate::state::{self, Outcome, Request, Stage, State, replace};
use crate::suite::{self, Memory, Prepared, Run, Summary, seconds_text};
use crate::tree::{self, Tree};

const LOCK: &str = "desk.lock";
const ASK: &str = "ask";
const POLL: Duration = Duration::from_millis(5);
const RESCAN: Duration = Duration::from_millis(50);
const ASK_AGAIN: Duration = Duration::from_secs(2);
const LONGEST_SETTLING: Duration = Duration::from_secs(2);
pub const PATIENCE: Duration = Duration::from_secs(1);

const TOLD: [Stage; 6] = [
    Stage::Format,
    Stage::Build,
    Stage::Quick,
    Stage::Slow,
    Stage::Clippy,
    Stage::Site,
];

const FAILURES: [(&str, &[Stage]); 4] = [
    ("format", &[Stage::Format]),
    ("clippy", &[Stage::Clippy]),
    ("tests", &[Stage::Build, Stage::Quick, Stage::Slow]),
    ("site", &[Stage::Site]),
];

pub type Stages = BTreeMap<Stage, Outcome>;

pub trait Trade: Sync {
    fn run(&self, stage: Stage, cancel: &Cancel) -> Result<Outcome, Stopped>;

    fn build_and_test(
        &self,
        slow: bool,
        cancel: &Cancel,
        built: &(dyn Fn(Outcome) + Sync),
        quick: &(dyn Fn(Outcome) + Sync),
    ) -> Result<Option<Outcome>, Stopped> {
        let build = self.run(Stage::Build, cancel)?;
        let green = build.green;
        built(build);
        if !green {
            return Ok(None);
        }
        let found = self.run(Stage::Quick, cancel)?;
        let green = found.green;
        quick(found);
        if !slow || !green {
            return Ok(None);
        }
        self.run(Stage::Slow, cancel).map(Some)
    }
}

#[derive(Clone, Debug)]
pub struct Desk {
    pub root: PathBuf,
    pub setting: u64,
}

impl Desk {
    pub fn folder(&self) -> PathBuf {
        self.root.join("target/xtask")
    }

    pub fn lock(&self) -> Result<Option<File>> {
        let folder = self.folder();
        fs::create_dir_all(&folder).with_context(|| format!("création de {}", folder.display()))?;
        let file = File::create(folder.join(LOCK)).context("verrou de l'atelier")?;
        Ok(file.try_lock().is_ok().then_some(file))
    }

    pub fn request(&self) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let text = format!("{} {} {now}", self.setting, std::process::id());
        replace(&self.folder().join(ASK), text.as_bytes())
    }

    pub fn latest_request(&self) -> Option<String> {
        fs::read_to_string(self.folder().join(ASK)).ok()
    }

    pub fn scan(&self) -> Result<Tree> {
        settled(&self.root)
    }
}

pub fn settled(root: &Path) -> Result<Tree> {
    let start = Instant::now();
    loop {
        let tree = tree::scan(root)?;
        if !tree.unstable(SystemTime::now()) || start.elapsed() > LONGEST_SETTLING {
            return Ok(tree);
        }
        thread::sleep(POLL);
    }
}

pub fn work(
    trade: &dyn Trade,
    missing: &[Stage],
    cancel: &Cancel,
    publish: &(dyn Fn(Stage, Outcome) + Sync),
) {
    let start = Instant::now();
    let deliver = |stage: Stage, mut found: Outcome| -> bool {
        found.seconds = start.elapsed().as_secs_f64();
        let green = found.green;
        publish(stage, found);
        green
    };
    let step = |stage: Stage| -> Option<bool> {
        if cancel.cancelled() {
            return None;
        }
        let found = match trade.run(stage, cancel) {
            Ok(found) => found,
            Err(Stopped::Cancelled) => return None,
            Err(Stopped::Failed(error)) => Outcome::failed(format!("{error:#}")),
        };
        Some(deliver(stage, found))
    };
    let step = &step;
    let wanted = |stage: Stage| missing.contains(&stage);
    let pass = |stage: Stage| !wanted(stage) || step(stage) == Some(true);
    thread::scope(|scope| {
        for stage in [Stage::Format, Stage::Site] {
            if wanted(stage) {
                scope.spawn(move || step(stage));
            }
        }
        let clippy = || {
            if wanted(Stage::Clippy) {
                scope.spawn(move || step(Stage::Clippy));
            }
        };
        if !wanted(Stage::Quick) || cancel.cancelled() {
            let built = pass(Stage::Build);
            clippy();
            if built {
                pass(Stage::Slow);
            }
            return;
        }
        let compiled = AtomicBool::new(false);
        let tested = AtomicBool::new(false);
        let built = |outcome: Outcome| {
            compiled.store(true, Ordering::SeqCst);
            let green = outcome.green;
            if wanted(Stage::Build) {
                deliver(Stage::Build, outcome);
            }
            if !green {
                clippy();
            }
        };
        let quick = |outcome: Outcome| {
            tested.store(true, Ordering::SeqCst);
            deliver(Stage::Quick, outcome);
            clippy();
        };
        match trade.build_and_test(wanted(Stage::Slow), cancel, &built, &quick) {
            Ok(slow) => {
                if let Some(slow) = slow {
                    deliver(Stage::Slow, slow);
                }
            }
            Err(Stopped::Cancelled) => {}
            Err(Stopped::Failed(error)) => {
                let failure = Outcome::failed(format!("{error:#}"));
                if !compiled.load(Ordering::SeqCst) {
                    deliver(Stage::Build, failure);
                    clippy();
                } else if !tested.load(Ordering::SeqCst) {
                    deliver(Stage::Quick, failure);
                    clippy();
                } else {
                    deliver(Stage::Slow, failure);
                }
            }
        }
    });
}

#[derive(Debug)]
pub struct Answer {
    pub tree: u64,
    pub stages: Stages,
    pub checked_ago: Option<u64>,
}

pub fn obtain(
    desk: &Desk,
    request: Request,
    trade: &dyn Trade,
    say: &dyn Fn(&str),
    patience: Duration,
) -> Result<Answer> {
    let start = Instant::now();
    let folder = desk.folder();
    let mut tree = desk.scan()?.fingerprint();
    let mut scanned = Instant::now();
    let mut watched = Watched::read(&folder);
    let mut asked = None;
    let mut told = None;
    loop {
        if watched.state.answers(tree, desk.setting, request) {
            return Ok(Answer {
                tree,
                checked_ago: Some(watched.state.age()),
                stages: watched.state.stages,
            });
        }
        if let Some(lock) = desk.lock()? {
            let (tree, stages) = work_alone(desk, request, trade)?;
            drop(lock);
            return Ok(Answer {
                tree,
                stages,
                checked_ago: None,
            });
        }
        if asked
            .is_none_or(|(known, at): (u64, Instant)| known != tree || at.elapsed() >= ASK_AGAIN)
        {
            desk.request()?;
            asked = Some((tree, Instant::now()));
        }
        if start.elapsed() >= patience {
            let line = progress(&watched.state, tree, desk.setting, request);
            if told != Some(line) {
                say(line);
                told = Some(line);
            }
        }
        thread::sleep(POLL);
        if scanned.elapsed() >= RESCAN {
            tree = desk.scan()?.fingerprint();
            scanned = Instant::now();
        }
        watched.refresh(&folder, RESCAN);
    }
}

struct Watched {
    state: State,
    stamp: Option<SystemTime>,
    at: Instant,
}

impl Watched {
    fn read(folder: &Path) -> Watched {
        Watched::read_between(folder, || {})
    }

    fn read_between(folder: &Path, between: impl FnOnce()) -> Watched {
        let at = Instant::now();
        let stamp = State::modified(folder);
        between();
        Watched {
            state: State::load(folder),
            stamp,
            at,
        }
    }

    fn refresh(&mut self, folder: &Path, longest: Duration) {
        if State::modified(folder) != self.stamp || self.at.elapsed() >= longest {
            *self = Watched::read(folder);
        }
    }
}

fn progress(state: &State, tree: u64, setting: u64, request: Request) -> &'static str {
    let next = if state.matches(tree, setting) {
        state.missing(request).first().copied()
    } else {
        None
    };
    match next.unwrap_or(Stage::Build) {
        Stage::Build => "résident : compilation en cours",
        Stage::Quick => "résident : tests rapides en cours",
        Stage::Slow => "résident : tests lents en cours",
        Stage::Format => "résident : format en cours",
        Stage::Clippy => "résident : clippy en cours",
        Stage::Site => "résident : site en cours",
    }
}

fn work_alone(desk: &Desk, request: Request, trade: &dyn Trade) -> Result<(u64, Stages)> {
    let folder = desk.folder();
    let tree = desk.scan()?.fingerprint();
    let mut state = State::load(&folder);
    if !state.matches(tree, desk.setting) {
        state = State::new(tree, desk.setting);
    }
    let missing = state.missing(request);
    let found = Mutex::new(state.stages);
    let failure = Mutex::new(None);
    work(trade, &missing, &Cancel::never(), &|stage, outcome| {
        if outcome.green
            && !outcome.unsaved
            && let Err(error) = save_if_current(desk, tree, stage, outcome.clone())
        {
            *failure.lock().expect("aucun fil n'a paniqué") = Some(error);
        }
        found
            .lock()
            .expect("aucun fil n'a paniqué")
            .insert(stage, outcome);
    });
    if let Some(error) = failure.into_inner().expect("aucun fil n'a paniqué") {
        return Err(error);
    }
    Ok((tree, found.into_inner().expect("aucun fil n'a paniqué")))
}

pub fn save_if_current(desk: &Desk, tree: u64, stage: Stage, outcome: Outcome) -> Result<()> {
    if tree::scan(&desk.root)?.fingerprint() != tree {
        return Ok(());
    }
    State::record(&desk.folder(), tree, desk.setting, stage, outcome)
}

pub fn verdict(answer: &Answer, request: Request) -> (Vec<(bool, String)>, Result<()>) {
    let requested = request.stages();
    let found = |stage: &Stage| {
        requested
            .contains(stage)
            .then(|| answer.stages.get(stage))
            .flatten()
    };
    let ci = request == Request::Ci;
    let mut lines = Vec::new();
    let mut error = None;
    let mut latency: f64 = 0.0;
    for stage in TOLD {
        let Some(outcome) = found(&stage) else {
            continue;
        };
        latency = latency.max(outcome.seconds);
        if stage == Stage::Quick && found(&Stage::Slow).is_some() {
            continue;
        }
        let mut report = outcome.report.trim_end();
        if !outcome.green && !ci {
            let (body, last) = report.rsplit_once('\n').unwrap_or(("", report));
            error = Some(last.to_string());
            report = body;
        }
        if !report.is_empty() {
            lines.push((outcome.green || !ci, report.to_string()));
        }
    }
    if let Some(ago) = answer.checked_ago {
        lines.push((
            true,
            format!(
                "résident : vérifié en {}, il y a {ago} s",
                seconds_text(latency)
            ),
        ));
    }
    if ci {
        let failed: Vec<&str> = FAILURES
            .iter()
            .filter(|(_, stages)| stages.iter().any(|s| found(s).is_some_and(|o| !o.green)))
            .map(|(label, _)| *label)
            .collect();
        if failed.is_empty() {
            lines.push((true, "CI locale : tout est vert".to_string()));
        } else {
            error = Some(format!("CI locale : échec de {}", failed.join(", ")));
        }
    }
    let result = match error {
        Some(error) => Err(anyhow::anyhow!(error)),
        None => Ok(()),
    };
    (lines, result)
}

pub fn tell(answer: &Answer, request: Request) -> Result<()> {
    let (lines, result) = verdict(answer, request);
    for (normal, line) in lines {
        if normal {
            println!("{line}");
        } else {
            eprintln!("{line}");
        }
    }
    result
}

pub fn direct(request: Request, trade: &dyn Trade) -> Result<()> {
    let found = Mutex::new(Stages::new());
    work(
        trade,
        request.stages(),
        &Cancel::never(),
        &|stage, outcome| {
            found
                .lock()
                .expect("aucun fil n'a paniqué")
                .insert(stage, outcome);
        },
    );
    let stages = found.into_inner().expect("aucun fil n'a paniqué");
    if stages.is_empty() {
        bail!("échec : aucune étape lancée");
    }
    tell(
        &Answer {
            tree: 0,
            stages,
            checked_ago: None,
        },
        request,
    )
}

pub struct Workshop<'a> {
    pub desk: Desk,
    pub cached: bool,
    pub stderr: Stderr,
    pub memory: &'a Mutex<Memory>,
    pub contents: &'a Mutex<Contents>,
    prepared: Mutex<Option<Prepared>>,
    quick: Mutex<Option<Summary>>,
}

impl<'a> Workshop<'a> {
    pub fn new(
        desk: Desk,
        cached: bool,
        stderr: Stderr,
        memory: &'a Mutex<Memory>,
        contents: &'a Mutex<Contents>,
    ) -> Workshop<'a> {
        Workshop {
            desk,
            cached,
            stderr,
            memory,
            contents,
            prepared: Mutex::default(),
            quick: Mutex::default(),
        }
    }

    fn prepare(&self, cancel: &Cancel) -> Result<Prepared, Stopped> {
        let mut memory = self.memory.lock().expect("aucun fil n'a paniqué");
        suite::prepare(&mut memory, cancel, self.stderr)
    }

    fn tests(&self, quick: bool, cancel: &Cancel) -> Result<Outcome, Stopped> {
        let mut prepared = self.prepared.lock().expect("aucun fil n'a paniqué");
        let ready = match prepared.take() {
            Some(ready) => ready,
            None => self.prepare(cancel)?,
        };
        let run = prepared.insert(ready).run(quick, self.cached, cancel)?;
        Ok(self.tested(quick, run))
    }

    fn tested(&self, quick: bool, run: Run) -> Outcome {
        let mut first = self.quick.lock().expect("aucun fil n'a paniqué");
        let summary = match first.as_ref() {
            Some(first) if !quick => first.then(&run.summary),
            _ => run.summary,
        };
        let mut report = format!("{}{}", run.failures, summary.report());
        if run.failed > 0 {
            report.push_str(&format!("\néchec : {} tests", run.failed));
        }
        if quick {
            *first = Some(summary);
        }
        Outcome {
            green: run.failed == 0,
            report,
            seconds: 0.0,
            unsaved: run.unsaved,
        }
    }

    fn check(&self, stage: Stage, cancel: &Cancel) -> Result<Outcome, Stopped> {
        let tree = self.desk.scan()?;
        let checks = Checks {
            root: &self.desk.root,
            tree: &tree,
            setting: self.desk.setting,
            cached: self.cached,
            contents: self.contents,
        };
        match stage {
            Stage::Format => checks.format(cancel),
            Stage::Clippy => checks.clippy(cancel),
            _ => checks.site(cancel),
        }
    }
}

fn built() -> Outcome {
    Outcome {
        green: true,
        report: String::new(),
        seconds: 0.0,
        unsaved: false,
    }
}

impl Trade for Workshop<'_> {
    fn build_and_test(
        &self,
        slow: bool,
        cancel: &Cancel,
        compiled: &(dyn Fn(Outcome) + Sync),
        quick: &(dyn Fn(Outcome) + Sync),
    ) -> Result<Option<Outcome>, Stopped> {
        let mut memory = self.memory.lock().expect("aucun fil n'a paniqué");
        let (ready, run) = suite::prepare_and_test(
            &mut memory,
            slow,
            self.cached,
            cancel,
            self.stderr,
            || compiled(built()),
            |run| quick(self.tested(true, run)),
        )?;
        *self.prepared.lock().expect("aucun fil n'a paniqué") = Some(ready);
        Ok(run.map(|run| self.tested(false, run)))
    }

    fn run(&self, stage: Stage, cancel: &Cancel) -> Result<Outcome, Stopped> {
        match stage {
            Stage::Build => {
                let ready = self.prepare(cancel)?;
                *self.prepared.lock().expect("aucun fil n'a paniqué") = Some(ready);
                Ok(built())
            }
            Stage::Quick => self.tests(true, cancel),
            Stage::Slow => self.tests(false, cancel),
            Stage::Format | Stage::Clippy | Stage::Site => self.check(stage, cancel),
        }
    }
}

pub fn trusts_verdicts(variable: impl Fn(&str) -> Option<String>) -> bool {
    variable("CI").is_none() || variable("GITHUB_EVENT_NAME").as_deref() == Some("pull_request")
}

pub fn command(request: Request, cached: bool) -> Result<()> {
    let root = workspace_root();
    let setting = state::setting(&root);
    let desk = Desk { root, setting };
    let folder = desk.folder();
    let memory = Mutex::default();
    let contents = Mutex::new(Contents::load(&folder));
    let cached = cached && trusts_verdicts(|name| std::env::var(name).ok());
    let workshop = Workshop::new(desk.clone(), cached, Stderr::Shown, &memory, &contents);
    let save = || {
        contents
            .lock()
            .expect("aucun fil n'a paniqué")
            .save(&folder)
    };
    if !cached {
        let result = direct(request, &workshop);
        save()?;
        return result;
    }
    let answer = obtain(
        &desk,
        request,
        &workshop,
        &|line| println!("{line}"),
        PATIENCE,
    )?;
    save()?;
    let result = tell(&answer, request);
    State::forget_red(&folder, answer.tree, request.stages())?;
    if answer.checked_ago.is_none()
        && let Err(error) = resident::start(&desk)
    {
        eprintln!("résident : {error:#}");
    }
    result
}

#[cfg(test)]
pub mod fake {
    use super::*;

    type Script = dyn Fn(Stage, &Cancel) -> Result<bool, Stopped> + Sync + Send;

    pub struct Fake {
        script: Box<Script>,
        pub events: Mutex<Vec<String>>,
    }

    impl Fake {
        pub fn new(
            script: impl Fn(Stage, &Cancel) -> Result<bool, Stopped> + Sync + Send + 'static,
        ) -> Fake {
            Fake {
                script: Box::new(script),
                events: Mutex::default(),
            }
        }

        pub fn green() -> Fake {
            Fake::new(|_, _| Ok(true))
        }

        pub fn note(&self, event: String) {
            self.events.lock().unwrap().push(event);
        }

        pub fn events(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }
    }

    impl Trade for Fake {
        fn run(&self, stage: Stage, cancel: &Cancel) -> Result<Outcome, Stopped> {
            self.note(format!("{stage:?} commence"));
            let green = (self.script)(stage, cancel)?;
            self.note(format!("{stage:?} finit"));
            let report = if green {
                format!("{stage:?} vert")
            } else {
                format!("{stage:?} rouge\néchec : {stage:?}")
            };
            Ok(Outcome {
                green,
                report,
                seconds: 0.0,
                unsaved: false,
            })
        }
    }

    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            let folder = Folder(path);
            folder.write("crates/a.rs", "1");
            folder.write("tools/xtask/main.rs", "1");
            folder
        }

        pub fn write(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        pub fn desk(&self) -> Desk {
            Desk {
                root: self.0.clone(),
                setting: 7,
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn wait_until(reached: impl Fn() -> bool) {
        let start = Instant::now();
        while !reached() {
            thread::sleep(Duration::from_millis(2));
            assert!(start.elapsed() < Duration::from_secs(20), "attente vaine");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};

    use super::fake::{Fake, Folder};
    use super::*;

    fn trusted(ci: Option<&str>, event: Option<&str>) -> bool {
        trusts_verdicts(|name| match name {
            "CI" => ci.map(String::from),
            "GITHUB_EVENT_NAME" => event.map(String::from),
            _ => None,
        })
    }

    #[test]
    fn verdicts_are_trusted_outside_ci_whatever_the_event() {
        assert!(trusted(None, None));
        assert!(trusted(None, Some("push")));
    }

    #[test]
    fn verdicts_are_trusted_in_ci_on_a_pull_request_only() {
        assert!(trusted(Some("true"), Some("pull_request")));
        for event in [
            "push",
            "schedule",
            "release",
            "workflow_dispatch",
            "workflow_call",
        ] {
            assert!(!trusted(Some("true"), Some(event)), "{event}");
        }
        assert!(!trusted(Some("true"), None));
    }

    fn run_all(trade: &Fake) -> Vec<Stage> {
        let published = Mutex::new(Vec::new());
        work(
            trade,
            Request::Ci.stages(),
            &Cancel::never(),
            &|stage, _| published.lock().unwrap().push(stage),
        );
        let mut published = published.into_inner().unwrap();
        published.sort_unstable();
        published
    }

    fn position(events: &[String], event: &str) -> usize {
        events.iter().position(|found| found == event).unwrap()
    }

    #[test]
    fn format_and_site_run_beside_the_build_and_clippy_after_the_quick_tests() {
        let meeting = Arc::new(Barrier::new(3));
        let trade = Fake::new(move |stage, _| {
            if matches!(stage, Stage::Format | Stage::Site | Stage::Build) {
                meeting.wait();
            }
            Ok(true)
        });
        let mut all = Request::Ci.stages().to_vec();
        all.sort_unstable();
        assert_eq!(run_all(&trade), all);
        let events = trade.events();
        assert!(position(&events, "Quick finit") < position(&events, "Clippy commence"));
        assert!(position(&events, "Build finit") < position(&events, "Quick commence"));
        assert!(position(&events, "Quick finit") < position(&events, "Slow commence"));
    }

    #[test]
    fn a_red_build_stops_only_the_tests() {
        let trade = Fake::new(|stage, _| Ok(stage != Stage::Build));
        assert_eq!(
            run_all(&trade),
            [Stage::Build, Stage::Format, Stage::Clippy, Stage::Site]
        );
    }

    #[test]
    fn red_quick_tests_stop_the_slow_ones() {
        let trade = Fake::new(|stage, _| Ok(stage != Stage::Quick));
        let done = run_all(&trade);
        assert!(!done.contains(&Stage::Slow) && done.contains(&Stage::Clippy));
    }

    const NEVER: Duration = Duration::from_secs(3600);

    fn written(folder: &Path, stage: Stage) {
        State::record(folder, 1, 2, stage, outcome(true, "", 0.0)).unwrap();
    }

    #[test]
    fn a_state_written_while_it_is_being_read_is_not_lost() {
        let folder = Folder::new("watched-between");
        let desk = folder.desk().folder();
        written(&desk, Stage::Build);
        let first = State::modified(&desk).unwrap();
        let mut watched = Watched::read_between(&desk, || {
            while State::modified(&desk) == Some(first) {
                written(&desk, Stage::Quick);
                State::record(&desk, 1, 2, Stage::Slow, outcome(true, "", 0.0)).unwrap();
                touch(&desk, first + Duration::from_secs(1));
            }
        });
        watched.refresh(&desk, NEVER);
        assert!(watched.state.stages.contains_key(&Stage::Quick));
    }

    fn touch(folder: &Path, date: SystemTime) {
        File::options()
            .write(true)
            .open(folder.join("state.json"))
            .unwrap()
            .set_modified(date)
            .unwrap();
    }

    #[test]
    fn a_second_write_with_the_same_date_is_read_after_a_while() {
        let folder = Folder::new("watched-same-date");
        let desk = folder.desk().folder();
        written(&desk, Stage::Build);
        let first = State::modified(&desk).unwrap();
        let mut watched = Watched::read(&desk);
        written(&desk, Stage::Quick);
        touch(&desk, first);
        watched.refresh(&desk, NEVER);
        assert!(!watched.state.stages.contains_key(&Stage::Quick));
        watched.refresh(&desk, Duration::ZERO);
        assert!(watched.state.stages.contains_key(&Stage::Quick));
    }

    #[test]
    fn a_command_alone_works_then_answers_from_the_state_and_keeps_only_green() {
        let folder = Folder::new("ask-alone");
        let desk = folder.desk();
        let trade = Fake::new(|stage, _| Ok(stage != Stage::Slow));
        let first = obtain(&desk, Request::Test, &trade, &|_| {}, PATIENCE).unwrap();
        assert_eq!(first.checked_ago, None);
        assert!(!first.stages[&Stage::Slow].green);
        let kept: Vec<Stage> = State::load(&desk.folder()).stages.into_keys().collect();
        assert_eq!(kept, [Stage::Build, Stage::Quick]);
        let again = obtain(&desk, Request::TestQuick, &Fake::green(), &|_| {}, PATIENCE).unwrap();
        assert!(again.checked_ago.is_some());
    }

    #[test]
    fn a_command_takes_over_when_the_worker_lets_go_without_answering() {
        let folder = Folder::new("ask-takeover");
        let desk = folder.desk();
        let lock = desk.lock().unwrap().unwrap();
        let said = Mutex::new(Vec::new());
        let answer = thread::scope(|scope| {
            scope.spawn(|| {
                fake::wait_until(|| !said.lock().unwrap().is_empty());
                drop(lock);
            });
            obtain(
                &desk,
                Request::TestQuick,
                &Fake::green(),
                &|line| said.lock().unwrap().push(line.to_string()),
                Duration::from_millis(20),
            )
            .unwrap()
        });
        assert_eq!(answer.checked_ago, None);
        assert_eq!(*said.lock().unwrap(), ["résident : compilation en cours"]);
        assert!(desk.latest_request().unwrap().starts_with("7 "));
    }

    fn outcome(green: bool, report: &str, seconds: f64) -> Outcome {
        Outcome {
            green,
            report: report.into(),
            seconds,
            unsaved: false,
        }
    }

    #[test]
    fn reports_come_in_order_and_failures_are_named() {
        let answer = Answer {
            tree: 0,
            stages: Stages::from([
                (Stage::Build, outcome(true, "", 1.0)),
                (Stage::Quick, outcome(true, "rapides", 2.0)),
                (Stage::Slow, outcome(false, "lents\néchec : 3 tests", 3.9)),
                (Stage::Format, outcome(false, "échec : format", 0.1)),
                (Stage::Clippy, outcome(true, "clippy", 2.0)),
            ]),
            checked_ago: Some(12),
        };
        let told = |request| {
            let (lines, result) = verdict(&answer, request);
            let lines: Vec<String> = lines.into_iter().map(|(_, line)| line).collect();
            (lines, result.map_err(|error| error.to_string()))
        };
        let (lines, result) = told(Request::Ci);
        assert_eq!(
            lines,
            [
                "échec : format",
                "lents\néchec : 3 tests",
                "clippy",
                "résident : vérifié en 3,9 s, il y a 12 s"
            ]
        );
        assert_eq!(result.unwrap_err(), "CI locale : échec de format, tests");
        let (lines, result) = told(Request::Test);
        assert_eq!(lines, ["lents", "résident : vérifié en 3,9 s, il y a 12 s"]);
        assert_eq!(result.unwrap_err(), "échec : 3 tests");
        let (lines, result) = told(Request::TestQuick);
        assert_eq!(
            lines,
            ["rapides", "résident : vérifié en 2,0 s, il y a 12 s"]
        );
        assert!(result.is_ok());
    }
}
