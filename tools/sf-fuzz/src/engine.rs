use crate::guard;
use crate::mutate::{Rng, fingerprint, mutate};
use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, Once, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub type Run = fn(&[u8]) -> u64;

pub struct Target {
    pub name: &'static str,
    pub corpus: fn() -> Vec<Vec<u8>>,
    pub run: Run,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub budget: Duration,
    pub seed: u64,
    pub trial_limit: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Panic { location: String, message: String },
    Timeout,
    Memory,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Panic { location, message } => {
                write!(formatter, "panique {location} : {message}")
            }
            Fault::Timeout => write!(formatter, "essai trop long"),
            Fault::Memory => write!(formatter, "allocation excessive"),
        }
    }
}

pub struct Failure {
    pub fault: Fault,
    pub input: Vec<u8>,
}

pub struct Report {
    pub name: &'static str,
    pub trials: u64,
    pub elapsed: Duration,
    pub corpus: usize,
    pub outcomes: usize,
    pub failures: Vec<Failure>,
}

const POLL: Duration = Duration::from_millis(5);
const CORPUS_CAP: usize = 512;
const FAILURE_CAP: usize = 8;
const SHRINK_TRIALS: u32 = 1500;
const WORKER_STACK: usize = 64 * 1024 * 1024;

static LAST_PANIC: Mutex<Option<(String, String)>> = Mutex::new(None);
static HOOK: Once = Once::new();

pub fn install_panic_hook() {
    HOOK.call_once(|| {
        panic::set_hook(Box::new(|info| {
            let location = info
                .location()
                .map(|place| format!("{}:{}", place.file(), place.line()))
                .unwrap_or_default();
            let payload = info.payload();
            let message = payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            *LAST_PANIC.lock().unwrap_or_else(PoisonError::into_inner) = Some((location, message));
        }));
    });
}

enum Reply {
    Done(u64),
    Panicked,
}

struct Worker {
    send: mpsc::Sender<Vec<u8>>,
    receive: mpsc::Receiver<Reply>,
}

fn spawn_worker(run: Run) -> Worker {
    let (send, inbox) = mpsc::channel::<Vec<u8>>();
    let (outbox, receive) = mpsc::channel();
    thread::Builder::new()
        .stack_size(WORKER_STACK)
        .spawn(move || {
            for input in inbox {
                let reply = match panic::catch_unwind(AssertUnwindSafe(|| run(&input))) {
                    Ok(outcome) => Reply::Done(outcome),
                    Err(_) => Reply::Panicked,
                };
                if outbox.send(reply).is_err() {
                    break;
                }
            }
        })
        .expect("worker thread");
    Worker { send, receive }
}

enum Trial {
    Done(u64),
    Fault(Fault),
}

fn take_panic() -> Fault {
    let (location, message) = LAST_PANIC
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_default();
    Fault::Panic { location, message }
}

fn trial(worker: &Worker, input: &[u8], limit: Duration) -> Trial {
    guard::arm();
    let started = Instant::now();
    let sent = worker.send.send(input.to_vec()).is_ok();
    let result = loop {
        if !sent {
            break Trial::Fault(Fault::Panic {
                location: "moteur".to_string(),
                message: "fil d'essai perdu".to_string(),
            });
        }
        match worker.receive.recv_timeout(POLL) {
            Ok(Reply::Done(_)) if started.elapsed() > limit => {
                break Trial::Fault(Fault::Timeout);
            }
            Ok(Reply::Done(outcome)) => break Trial::Done(outcome),
            Ok(Reply::Panicked) => break Trial::Fault(take_panic()),
            Err(RecvTimeoutError::Timeout) => {
                if guard::tripped() {
                    break Trial::Fault(Fault::Memory);
                }
                if started.elapsed() > limit {
                    break Trial::Fault(Fault::Timeout);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                break Trial::Fault(Fault::Panic {
                    location: "moteur".to_string(),
                    message: "fil d'essai perdu".to_string(),
                });
            }
        }
    };
    guard::disarm();
    result
}

fn same_fault(first: &Fault, second: &Fault) -> bool {
    match (first, second) {
        (Fault::Panic { location: a, .. }, Fault::Panic { location: b, .. }) => a == b,
        (Fault::Timeout, Fault::Timeout) | (Fault::Memory, Fault::Memory) => true,
        _ => false,
    }
}

fn shrink(worker: &Worker, input: &[u8], fault: &Fault, limit: Duration) -> Vec<u8> {
    let mut best = input.to_vec();
    let mut budget = SHRINK_TRIALS;
    let mut chunk = best.len().div_ceil(2).max(1);
    while chunk > 0 {
        let mut at = 0;
        while at < best.len() && budget > 0 {
            budget -= 1;
            let mut candidate = best[..at].to_vec();
            candidate.extend_from_slice(&best[(at + chunk).min(best.len())..]);
            match trial(worker, &candidate, limit) {
                Trial::Fault(found) if same_fault(&found, fault) => best = candidate,
                _ => at += chunk,
            }
        }
        chunk /= 2;
    }
    best
}

pub fn run_target(target: &Target, config: &Config) -> Report {
    install_panic_hook();
    let started = Instant::now();
    let deadline = started + config.budget;
    let mut rng = Rng::new(config.seed ^ fingerprint(target.name.as_bytes()));
    let mut corpus = (target.corpus)();
    if corpus.is_empty() {
        corpus.push(Vec::new());
    }
    let mut worker = spawn_worker(target.run);
    let mut seen = HashSet::new();
    let mut failures: Vec<Failure> = Vec::new();
    let mut trials = 0u64;
    let initial = corpus.clone();
    let mut next_initial = 0;
    'run: loop {
        let input = if next_initial < initial.len() {
            next_initial += 1;
            initial[next_initial - 1].clone()
        } else if Instant::now() >= deadline {
            break;
        } else {
            let base = corpus[rng.below(corpus.len())].clone();
            mutate(&mut rng, &base, &corpus)
        };
        trials += 1;
        match trial(&worker, &input, config.trial_limit) {
            Trial::Done(outcome) => {
                if seen.insert(outcome) {
                    if corpus.len() < CORPUS_CAP {
                        corpus.push(input);
                    } else {
                        let slot = rng.below(corpus.len());
                        corpus[slot] = input;
                    }
                }
            }
            Trial::Fault(fault) => {
                let fatal = !matches!(fault, Fault::Panic { .. });
                let known = failures
                    .iter()
                    .any(|found| same_fault(&found.fault, &fault));
                if !known {
                    let input = if fatal {
                        input
                    } else {
                        shrink(&worker, &input, &fault, config.trial_limit)
                    };
                    failures.push(Failure { fault, input });
                }
                if fatal || failures.len() >= FAILURE_CAP {
                    break 'run;
                }
                if worker.send.send(Vec::new()).is_err() {
                    worker = spawn_worker(target.run);
                } else {
                    let _ = worker.receive.recv_timeout(config.trial_limit);
                }
            }
        }
    }
    Report {
        name: target.name,
        trials,
        elapsed: started.elapsed(),
        corpus: corpus.len(),
        outcomes: seen.len(),
        failures,
    }
}

pub fn replay(target: &Target, input: &[u8], limit: Duration) -> Option<Fault> {
    install_panic_hook();
    let worker = spawn_worker(target.run);
    match trial(&worker, input, limit) {
        Trial::Done(_) => None,
        Trial::Fault(fault) => Some(fault),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SERIAL: Mutex<()> = Mutex::new(());

    fn config() -> Config {
        Config {
            budget: Duration::from_secs(5),
            seed: 1,
            trial_limit: Duration::from_millis(200),
        }
    }

    fn corpus() -> Vec<Vec<u8>> {
        vec![vec![0x10, 1, 2, 3, 4, 5, 6, 7], vec![0x20; 32]]
    }

    fn planted_panic(input: &[u8]) -> u64 {
        if input.first() == Some(&0xff) {
            panic!("planted");
        }
        0
    }

    fn planted_allocation(input: &[u8]) -> u64 {
        if input.first() == Some(&0x7f) {
            let giant = vec![0u8; 1 << 30];
            return std::hint::black_box(giant).len() as u64;
        }
        0
    }

    fn planted_loop(input: &[u8]) -> u64 {
        if input.first() == Some(&0x80) {
            thread::sleep(Duration::from_millis(600));
        }
        0
    }

    fn find(run: Run) -> Report {
        let target = Target {
            name: "planted",
            corpus,
            run,
        };
        run_target(&target, &config())
    }

    #[test]
    fn a_planted_panic_is_found_and_shrunk() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let report = find(planted_panic);
        let failure = report.failures.first().expect("panic found");
        assert!(matches!(&failure.fault, Fault::Panic { message, .. } if message == "planted"));
        assert_eq!(failure.input, [0xff]);
    }

    #[test]
    fn a_giant_allocation_is_found() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let report = find(planted_allocation);
        let failure = report.failures.first().expect("allocation found");
        assert_eq!(failure.fault, Fault::Memory);
        assert_eq!(failure.input.first(), Some(&0x7f));
    }

    #[test]
    fn a_trial_that_takes_too_long_is_found() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let report = find(planted_loop);
        let failure = report.failures.first().expect("timeout found");
        assert_eq!(failure.fault, Fault::Timeout);
        assert_eq!(failure.input.first(), Some(&0x80));
    }

    #[test]
    fn faults_of_the_same_kind_are_the_same_fault() {
        let panic = |location: &str| Fault::Panic {
            location: location.to_string(),
            message: String::new(),
        };
        assert!(same_fault(&Fault::Timeout, &Fault::Timeout));
        assert!(same_fault(&Fault::Memory, &Fault::Memory));
        assert!(!same_fault(&Fault::Timeout, &Fault::Memory));
        assert!(same_fault(&panic("a.rs:1"), &panic("a.rs:1")));
        assert!(!same_fault(&panic("a.rs:1"), &panic("a.rs:2")));
        assert!(!same_fault(&panic("a.rs:1"), &Fault::Timeout));
    }

    #[test]
    fn a_healthy_target_reports_no_failure() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let target = Target {
            name: "healthy",
            corpus,
            run: |input| input.len() as u64 % 7,
        };
        let short = Config {
            budget: Duration::from_millis(300),
            ..config()
        };
        let report = run_target(&target, &short);
        assert!(report.failures.is_empty());
        assert!(report.trials > 100);
    }
}
