use super::binaries::TestBinary;
use super::keys::Keyed;
use super::store::Store;

pub const SLOW_SECONDS: f64 = 1.0;
const ALONE_SECONDS: f64 = 0.25;
const BATCH_SECONDS: f64 = 0.25;
const BATCH_TESTS: usize = 64;
const BATCH_NAMES: usize = 16_000;
const UNKNOWN_SECONDS: f64 = 0.02;
const WAITING: [(&str, &str); 2] = [("sf-net::suite", "rtc_"), ("sf-signal::relay", "")];

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub binary: usize,
    pub tests: Vec<usize>,
    pub estimate: f64,
    pub slow: bool,
    pub waits: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub jobs: Vec<Job>,
    pub proven: usize,
    pub skipped: usize,
    pub ignored: u32,
}

impl Plan {
    pub fn to_run(&self, slow: bool) -> usize {
        self.jobs
            .iter()
            .filter(|job| job.slow == slow)
            .map(|job| job.tests.len())
            .sum()
    }
}

pub fn test_id(binary: &TestBinary, test: &str) -> String {
    format!("{} {test}", binary.name)
}

pub fn plan(
    binaries: &[TestBinary],
    tests: &[Keyed],
    store: &Store,
    slow_wanted: bool,
    proven: impl Fn(u64) -> bool,
) -> Plan {
    let mut plan = Plan::default();
    let mut short: Vec<Vec<(usize, f64)>> = vec![Vec::new(); binaries.len()];
    for (number, test) in tests.iter().enumerate() {
        if test.ignored {
            plan.ignored += 1;
            continue;
        }
        if proven(test.key) {
            plan.proven += 1;
            continue;
        }
        let binary = &binaries[test.binary];
        let known = store.seconds(&test_id(binary, &test.name));
        let slow = known.is_some_and(|seconds| seconds > SLOW_SECONDS);
        if slow && !slow_wanted {
            plan.skipped += 1;
            continue;
        }
        let estimate = known.unwrap_or(UNKNOWN_SECONDS);
        let waits = sleeps(binary, &test.name);
        if slow || waits || estimate > ALONE_SECONDS {
            plan.jobs.push(Job {
                binary: test.binary,
                tests: vec![number],
                estimate,
                slow,
                waits,
            });
        } else {
            short[test.binary].push((number, estimate));
        }
    }
    for (binary, waiting) in short.into_iter().enumerate() {
        plan.jobs.extend(batches(binary, waiting, tests));
    }
    plan.jobs
        .sort_by(|first, second| second.estimate.total_cmp(&first.estimate));
    plan
}

fn sleeps(binary: &TestBinary, test: &str) -> bool {
    WAITING
        .iter()
        .any(|(name, prefix)| binary.name == *name && test.starts_with(prefix))
}

fn batches(binary: usize, mut waiting: Vec<(usize, f64)>, tests: &[Keyed]) -> Vec<Job> {
    waiting.sort_by(|first, second| second.1.total_cmp(&first.1));
    let mut jobs: Vec<Job> = Vec::new();
    let mut names = 0;
    for (number, estimate) in waiting {
        let length = tests[number].name.len();
        match jobs.last_mut() {
            Some(job)
                if job.estimate + estimate <= BATCH_SECONDS + f64::EPSILON
                    && job.tests.len() < BATCH_TESTS
                    && names + length <= BATCH_NAMES =>
            {
                job.tests.push(number);
                job.estimate += estimate;
                names += length;
            }
            _ => {
                jobs.push(Job {
                    binary,
                    tests: vec![number],
                    estimate,
                    slow: false,
                    waits: false,
                });
                names = length;
            }
        }
    }
    jobs
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    const FULL: bool = true;
    const QUICK: bool = false;

    struct Fake {
        root: PathBuf,
        binaries: Vec<TestBinary>,
        tests: Vec<Keyed>,
        store: Store,
    }

    impl Fake {
        fn new(name: &str) -> Fake {
            let root =
                std::env::temp_dir().join(format!("xtask-jobs-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let binaries = ["sf-game::suite", "sf-net::suite"]
                .map(|name| TestBinary {
                    name: name.into(),
                    crate_name: "suite".into(),
                    executable: PathBuf::new(),
                    directory: PathBuf::new(),
                })
                .to_vec();
            Fake {
                store: Store::open(&root),
                root,
                binaries,
                tests: Vec::new(),
            }
        }

        fn test(&mut self, binary: usize, name: &str, seconds: Option<f64>) -> usize {
            if let Some(seconds) = seconds {
                let id = test_id(&self.binaries[binary], name);
                self.store.learn(&[(id, seconds)]).unwrap();
            }
            self.tests.push(Keyed {
                binary,
                name: name.into(),
                ignored: false,
                key: self.tests.len() as u64,
            });
            self.tests.len() - 1
        }

        fn plan(&self, quick: bool) -> Plan {
            let known = |key| self.store.is_proven(key);
            plan(&self.binaries, &self.tests, &self.store, quick, known)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn plan_without_verdicts(fake: &Fake) -> Plan {
        plan(&fake.binaries, &fake.tests, &fake.store, FULL, |_| false)
    }

    fn tests_of(jobs: &[Job]) -> Vec<Vec<usize>> {
        jobs.iter().map(|job| job.tests.clone()).collect()
    }

    #[test]
    fn long_tests_run_alone_and_short_ones_in_batches_longest_first() {
        let mut fake = Fake::new("batches");
        let small = fake.test(0, "small", Some(0.05));
        let long = fake.test(0, "long", Some(3.0));
        let medium = fake.test(0, "medium", Some(0.2));
        let other = fake.test(0, "other", Some(0.1));
        let elsewhere = fake.test(1, "elsewhere", Some(0.01));
        let plan = fake.plan(FULL);
        assert_eq!(
            tests_of(&plan.jobs),
            [
                vec![long],
                vec![medium],
                vec![other, small],
                vec![elsewhere]
            ]
        );
        assert_eq!((plan.to_run(false), plan.to_run(true)), (4, 1));
    }

    #[test]
    fn an_unknown_duration_counts_for_two_hundredths() {
        let mut fake = Fake::new("unknown");
        for number in 0..13 {
            fake.test(0, &format!("t{number}"), None);
        }
        let sizes: Vec<usize> = fake
            .plan(FULL)
            .jobs
            .iter()
            .map(|job| job.tests.len())
            .collect();
        assert_eq!(sizes, [12, 1]);
    }

    #[test]
    fn a_batch_is_bounded_in_tests_and_in_name_length() {
        let mut fake = Fake::new("bounds");
        for number in 0..65 {
            fake.test(0, &format!("t{number}"), Some(0.001));
        }
        fake.test(1, &"a".repeat(9000), Some(0.001));
        fake.test(1, &"b".repeat(9000), Some(0.001));
        let mut sizes: Vec<usize> = fake
            .plan(FULL)
            .jobs
            .iter()
            .map(|job| job.tests.len())
            .collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [1, 1, 1, 64]);
    }

    #[test]
    fn a_quick_run_skips_and_counts_the_slow_tests() {
        let mut fake = Fake::new("quick");
        fake.test(0, "slow", Some(1.5));
        let limit = fake.test(0, "limit", Some(1.0));
        let plan = fake.plan(QUICK);
        assert_eq!(tests_of(&plan.jobs), [vec![limit]]);
        assert!(!plan.jobs[0].slow);
        assert_eq!(plan.skipped, 1);
        assert_eq!(fake.plan(FULL).skipped, 0);
    }

    #[test]
    fn sleeping_network_tests_are_set_apart_one_by_one() {
        let mut fake = Fake::new("waiting");
        let relay = fake.test(1, "rtc_relay::slow", Some(3.0));
        let native = fake.test(1, "rtc_native::quick", Some(0.01));
        let other = fake.test(1, "wire::other", Some(0.01));
        let same_name = fake.test(0, "rtc_relay::not_network", Some(0.01));
        let plan = fake.plan(FULL);
        let found: Vec<(usize, bool, bool)> = plan
            .jobs
            .iter()
            .map(|job| (job.tests[0], job.slow, job.waits))
            .collect();
        assert_eq!(
            found,
            [
                (relay, true, true),
                (native, false, true),
                (same_name, false, false),
                (other, false, false)
            ]
        );
        assert_eq!(fake.plan(QUICK).skipped, 1);
    }

    #[test]
    fn proven_and_ignored_tests_are_not_run() {
        let mut fake = Fake::new("proven");
        let proven = fake.test(0, "proven", None);
        let ignored = fake.test(0, "ignored", None);
        fake.tests[ignored].ignored = true;
        fake.store.prove(&[fake.tests[proven].key]).unwrap();
        let plan = fake.plan(FULL);
        assert_eq!((plan.to_run(false), plan.proven, plan.ignored), (0, 1, 1));
        let plan = plan_without_verdicts(&fake);
        assert_eq!((plan.to_run(false), plan.proven, plan.ignored), (1, 0, 1));
    }
}
