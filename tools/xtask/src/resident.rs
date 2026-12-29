use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::checks::Contents;
use crate::children::{Cancel, Stderr};
use crate::cli::ResidentCommand;
use crate::pipeline::{Desk, Trade, Workshop, save_if_current, work};
use crate::run::workspace_root;
use crate::state::{self, Request, State};

const STOP: &str = "stop";
const COPIES: &str = "bin";
const STEP: Duration = Duration::from_millis(5);
const REQUEST_POLL: Duration = Duration::from_millis(20);
const WATCH: Duration = Duration::from_millis(100);
const QUIET: Duration = Duration::from_millis(300);
const PATIENCE_TO_STOP: Duration = Duration::from_secs(10);
const IDLE: Duration = Duration::from_secs(30 * 60);
const ONE_MINUTE: Duration = Duration::from_secs(60);
const TEN_MINUTES: Duration = Duration::from_secs(10 * 60);

pub fn run(command: ResidentCommand) -> Result<()> {
    let root = workspace_root();
    let setting = state::setting(&root);
    let desk = Desk { root, setting };
    match command {
        ResidentCommand::Start => start(&desk),
        ResidentCommand::Stop => stop(&desk),
        ResidentCommand::Status => status(&desk),
        ResidentCommand::Run => live(&desk),
    }
}

pub fn start(desk: &Desk) -> Result<()> {
    let refused = std::env::var_os("CI").is_some()
        || std::env::var("SANDFIGHT_RESIDENT").is_ok_and(|value| value == "non");
    if refused || desk.lock()?.is_none() {
        return Ok(());
    }
    let copies = desk.folder().join(COPIES);
    fs::create_dir_all(&copies).with_context(|| format!("création de {}", copies.display()))?;
    for old in fs::read_dir(&copies)?.flatten() {
        let _ = fs::remove_file(old.path());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let copy = copies.join(format!("xtask-{now}{}", std::env::consts::EXE_SUFFIX));
    let current = std::env::current_exe().context("exécutable courant")?;
    fs::copy(&current, &copy).with_context(|| format!("copie de {}", current.display()))?;
    let mut command = Command::new(&copy);
    command
        .args(["resident", "run"])
        .current_dir(&desk.root)
        .env_remove("CARGO_MANIFEST_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    command.spawn().context("lancement du résident")?;
    println!(
        "résident : lancé, il vérifie chaque enregistrement (pour l'arrêter : cargo xtask resident stop)"
    );
    Ok(())
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    std::os::windows::process::CommandExt::creation_flags(command, 0x0000_0008 | 0x0000_0200);
}

fn live(desk: &Desk) -> Result<()> {
    #[cfg(unix)]
    let _ = rustix::process::nice(5);
    let folder = desk.folder();
    let memory = Mutex::default();
    let contents = Mutex::new(Contents::load(&folder));
    serve(desk, IDLE, || {
        Workshop::new(desk.clone(), true, Stderr::Captured, &memory, &contents)
    })?;
    Ok(())
}

pub fn serve<T: Trade>(desk: &Desk, idle: Duration, mut trade: impl FnMut() -> T) -> Result<bool> {
    let Some(_lock) = desk.lock()? else {
        return Ok(false);
    };
    let stop = desk.folder().join(STOP);
    let _ = fs::remove_file(&stop);
    let own_code = desk.scan()?.part("tools/xtask");
    let mut handled: Option<(u64, Option<String>)> = None;
    let mut started: Option<String> = None;
    let mut seen = None;
    let mut changed = Instant::now();
    let mut active = Instant::now();
    while !stop.exists() && desk.root.is_dir() {
        let tree = desk.scan()?;
        let fingerprint = tree.fingerprint();
        if seen != Some(fingerprint) {
            seen = Some(fingerprint);
            changed = Instant::now();
        }
        let request = desk.latest_request();
        if tree.part("tools/xtask") != own_code || foreign(desk, request.as_deref()) {
            break;
        }
        let wanted = Some((fingerprint, request.clone()));
        if handled != wanted {
            let asked = request.is_some() && request != started;
            if !due(changed.elapsed(), asked) {
                thread::sleep(REQUEST_POLL);
                continue;
            }
            started = request.clone();
            let passed = pass(desk, fingerprint, &trade())?;
            active = Instant::now();
            match passed {
                Pass::Cancelled => continue,
                Pass::Complete => handled = wanted,
                Pass::Incomplete => {}
            }
        } else if changed.elapsed() > idle && active.elapsed() > idle {
            break;
        }
        pause(desk, request, changed.elapsed());
    }
    let _ = fs::remove_file(&stop);
    Ok(true)
}

enum Pass {
    Complete,
    Incomplete,
    Cancelled,
}

fn due(since_change: Duration, asked: bool) -> bool {
    asked || since_change >= QUIET
}

fn foreign(desk: &Desk, request: Option<&str>) -> bool {
    request.is_some_and(|text| text.split(' ').next() != Some(&desk.setting.to_string()))
}

fn pass(desk: &Desk, tree: u64, trade: &dyn Trade) -> Result<Pass> {
    let folder = desk.folder();
    let complete = || {
        let state = State::load(&folder);
        state.answers(tree, desk.setting, Request::Ci)
    };
    let mut state = State::load(&folder);
    if !state.matches(tree, desk.setting) {
        state = State::new(tree, desk.setting);
    }
    let missing = state.missing(Request::Ci);
    if missing.is_empty() {
        return Ok(Pass::Complete);
    }
    let cancel = Cancel::new();
    let done = AtomicBool::new(false);
    let failure = Mutex::new(None);
    thread::scope(|scope| {
        scope.spawn(|| watch(desk, tree, &cancel, &done));
        work(trade, &missing, &cancel, &|stage, outcome| {
            if !cancel.cancelled()
                && !outcome.unsaved
                && let Err(error) = save_if_current(desk, tree, stage, outcome)
            {
                *failure.lock().expect("aucun fil n'a paniqué") = Some(error);
            }
        });
        done.store(true, Ordering::SeqCst);
    });
    if let Some(error) = failure.into_inner().expect("aucun fil n'a paniqué") {
        return Err(error);
    }
    Ok(if cancel.cancelled() {
        Pass::Cancelled
    } else if complete() {
        Pass::Complete
    } else {
        Pass::Incomplete
    })
}

fn watch(desk: &Desk, tree: u64, cancel: &Cancel, done: &AtomicBool) {
    let stop = desk.folder().join(STOP);
    let mut read = Instant::now();
    while !done.load(Ordering::SeqCst) {
        thread::sleep(STEP);
        if read.elapsed() < WATCH {
            continue;
        }
        read = Instant::now();
        let moved = desk
            .scan()
            .map_or(true, |found| found.fingerprint() != tree);
        if moved || stop.exists() || foreign(desk, desk.latest_request().as_deref()) {
            cancel.cancel();
            return;
        }
    }
}

fn rest(since_change: Duration) -> Duration {
    if since_change < ONE_MINUTE {
        Duration::from_millis(100)
    } else if since_change < TEN_MINUTES {
        Duration::from_millis(300)
    } else {
        Duration::from_secs(1)
    }
}

fn pause(desk: &Desk, request: Option<String>, since_change: Duration) {
    let start = Instant::now();
    let length = rest(since_change);
    while start.elapsed() < length && desk.latest_request() == request {
        thread::sleep(REQUEST_POLL);
    }
}

fn running(desk: &Desk) -> Result<bool> {
    Ok(desk.lock()?.is_none())
}

fn stop(desk: &Desk) -> Result<()> {
    if running(desk)? {
        let file = desk.folder().join(STOP);
        fs::write(&file, "").with_context(|| format!("écriture de {}", file.display()))?;
        let start = Instant::now();
        while running(desk)? {
            if start.elapsed() > PATIENCE_TO_STOP {
                bail!("échec : le résident ne s'arrête pas");
            }
            thread::sleep(REQUEST_POLL);
        }
        let _ = fs::remove_file(file);
    }
    println!("résident : arrêté");
    Ok(())
}

fn status(desk: &Desk) -> Result<()> {
    let alive = if running(desk)? { "vivant" } else { "arrêté" };
    println!("résident : {alive}");
    for line in known(&desk.root, desk.setting, &State::load(&desk.folder()))? {
        println!("{line}");
    }
    Ok(())
}

fn known(root: &Path, setting: u64, state: &State) -> Result<Vec<String>> {
    if state.stages.is_empty() {
        return Ok(vec!["aucune étape connue".to_string()]);
    }
    let current = state.matches(crate::tree::scan(root)?.fingerprint(), setting);
    let age = state.age();
    let mut lines: Vec<String> = state
        .stages
        .iter()
        .map(|(stage, outcome)| {
            let color = if outcome.green { "vert" } else { "rouge" };
            format!("{stage:?} : {color}, il y a {age} s")
        })
        .collect();
    lines.push(if current {
        "arbre à jour".to_string()
    } else {
        "arbre modifié depuis".to_string()
    });
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use super::*;
    use crate::children::Stopped;
    use crate::pipeline::fake::{Fake, Folder, wait_until};
    use crate::pipeline::{PATIENCE, obtain};
    use crate::state::Stage;

    const FOREVER: Duration = Duration::from_secs(600);

    fn fingerprint(desk: &Desk) -> u64 {
        desk.scan().unwrap().fingerprint()
    }

    fn answered(desk: &Desk) -> bool {
        State::load(&desk.folder()).answers(fingerprint(desk), desk.setting, Request::Ci)
    }

    fn served(folder: &Folder, fake: &Fake, act: impl FnOnce(&Desk)) {
        let desk = folder.desk();
        thread::scope(|scope| {
            let resident = scope.spawn(|| {
                while !serve(&desk, FOREVER, || Borrowed(fake)).unwrap() {}
                true
            });
            wait_until(|| desk.lock().unwrap().is_none());
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act(&desk)));
            fs::create_dir_all(desk.folder()).unwrap();
            fs::write(desk.folder().join(STOP), "").unwrap();
            assert!(resident.join().unwrap());
            if let Err(panic) = outcome {
                std::panic::resume_unwind(panic);
            }
        });
    }

    struct Borrowed<'a>(&'a Fake);

    impl Trade for Borrowed<'_> {
        fn run(&self, stage: Stage, cancel: &Cancel) -> Result<state::Outcome, Stopped> {
            self.0.run(stage, cancel)
        }
    }

    fn builds(fake: &Fake) -> usize {
        fake.events()
            .iter()
            .filter(|event| *event == "Build commence")
            .count()
    }

    #[test]
    fn a_changed_file_gets_a_new_verdict_and_a_command_reads_it() {
        let folder = Folder::new("resident-change");
        let fake = Fake::green();
        served(&folder, &fake, |desk| {
            wait_until(|| answered(desk));
            folder.write("crates/a.rs", "22");
            let answer = obtain(desk, Request::Ci, &Fake::green(), &|_| {}, PATIENCE).unwrap();
            assert!(answer.checked_ago.is_some());
            assert_eq!(answer.tree, fingerprint(desk));
            assert_eq!(builds(&fake), 2);
        });
    }

    #[test]
    fn a_change_during_the_work_cancels_it_and_starts_on_the_latest_files() {
        let folder = Folder::new("resident-cancel");
        let calls = Arc::new(AtomicUsize::new(0));
        let fake = Fake::new(move |stage, cancel| {
            if stage == Stage::Build && calls.fetch_add(1, Ordering::SeqCst) == 0 {
                wait_until(|| cancel.cancelled());
                return Err(Stopped::Cancelled);
            }
            Ok(true)
        });
        served(&folder, &fake, |desk| {
            wait_until(|| builds(&fake) == 1);
            folder.write("crates/a.rs", "22");
            wait_until(|| answered(desk));
            assert_eq!(builds(&fake), 2);
        });
    }

    #[test]
    fn a_request_runs_the_missing_stages_again() {
        let folder = Folder::new("resident-request");
        let calls = Arc::new(AtomicUsize::new(0));
        let fake = Fake::new(move |stage, _| {
            Ok(stage != Stage::Quick || calls.fetch_add(1, Ordering::SeqCst) > 0)
        });
        served(&folder, &fake, |desk| {
            wait_until(|| answered(desk));
            let tree = fingerprint(desk);
            State::forget_red(&desk.folder(), tree, Request::Ci.stages()).unwrap();
            assert!(!answered(desk));
            desk.request().unwrap();
            wait_until(|| {
                State::load(&desk.folder())
                    .stages
                    .contains_key(&Stage::Slow)
            });
            assert_eq!(builds(&fake), 2);
        });
    }

    #[test]
    fn work_waits_for_quiet_unless_it_is_asked_for() {
        assert!(!due(Duration::from_millis(299), false));
        assert!(due(QUIET, false));
        assert!(due(Duration::ZERO, true));
    }

    #[test]
    fn two_residents_do_not_live_together() {
        let folder = Folder::new("resident-single");
        served(&folder, &Fake::green(), |desk| {
            assert!(!serve(desk, FOREVER, Fake::green).unwrap());
        });
    }

    #[test]
    fn a_resident_leaves_when_its_own_code_or_setting_no_longer_fits() {
        for name in ["resident-code", "resident-setting"] {
            let folder = Folder::new(name);
            let desk = folder.desk();
            thread::scope(|scope| {
                let resident = scope.spawn(|| serve(&desk, FOREVER, Fake::green).unwrap());
                wait_until(|| answered(&desk));
                if name == "resident-code" {
                    folder.write("tools/xtask/main.rs", "22");
                } else {
                    let other = Desk {
                        setting: 8,
                        ..desk.clone()
                    };
                    other.request().unwrap();
                }
                assert!(resident.join().unwrap());
            });
        }
    }

    #[test]
    fn an_idle_resident_leaves() {
        let folder = Folder::new("resident-idle");
        assert!(serve(&folder.desk(), Duration::from_millis(50), Fake::green).unwrap());
        assert!(answered(&folder.desk()));
    }

    #[test]
    fn the_longer_nothing_moves_the_less_often_it_looks() {
        assert_eq!(rest(Duration::ZERO), Duration::from_millis(100));
        assert_eq!(rest(ONE_MINUTE), Duration::from_millis(300));
        assert_eq!(rest(TEN_MINUTES), Duration::from_secs(1));
    }
}
