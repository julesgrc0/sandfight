use std::collections::BTreeMap;

use super::Options;
use super::verdicts::{Record, Verdicts};

pub const SLOW_SECONDS: f64 = 1.0;
const ALONE_SECONDS: f64 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Everything,
    Only(String),
    Except(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub binary: usize,
    pub filter: Filter,
    pub estimate: f64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub jobs: Vec<Job>,
    pub skipped: BTreeMap<usize, Vec<String>>,
    pub proven: Vec<usize>,
}

pub fn plan(suites: &[(String, Option<String>)], verdicts: &Verdicts, options: &Options) -> Plan {
    let mut plan = Plan::default();
    let unknown = Record::default();
    for (binary, (name, fingerprint)) in suites.iter().enumerate() {
        let record = verdicts.0.get(name).unwrap_or(&unknown);
        if options.cached && fingerprint.is_some() && *fingerprint == record.fingerprint {
            if record.unproven.is_empty() || options.quick {
                plan.proven.push(binary);
            } else {
                plan.rerun_unproven(binary, record);
            }
        } else {
            plan.run_changed(binary, record, options.quick);
        }
    }
    plan.jobs
        .sort_by(|first, second| second.estimate.total_cmp(&first.estimate));
    plan
}

impl Plan {
    fn push(&mut self, binary: usize, filter: Filter, estimate: f64) {
        self.jobs.push(Job {
            binary,
            filter,
            estimate,
        });
    }

    fn rerun_unproven(&mut self, binary: usize, record: &Record) {
        for test in &record.unproven {
            let estimate = record.seconds.get(test).copied().unwrap_or_default();
            self.push(binary, Filter::Only(test.clone()), estimate);
        }
    }

    fn run_changed(&mut self, binary: usize, record: &Record, quick: bool) {
        let mut skipped = Vec::new();
        let mut excluded = Vec::new();
        let mut remaining = 0.0;
        for (test, &seconds) in &record.seconds {
            if quick && seconds > SLOW_SECONDS {
                skipped.push(test.clone());
            } else if seconds > ALONE_SECONDS {
                self.push(binary, Filter::Only(test.clone()), seconds);
            } else {
                remaining += seconds;
                continue;
            }
            excluded.push(test.clone());
        }
        if record.seconds.is_empty() {
            remaining = f64::INFINITY;
        }
        let rest = if excluded.is_empty() {
            Filter::Everything
        } else {
            Filter::Except(excluded)
        };
        self.push(binary, rest, remaining);
        if !skipped.is_empty() {
            self.skipped.insert(binary, skipped);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Options = Options {
        quick: false,
        cached: true,
    };
    const QUICK: Options = Options {
        quick: true,
        cached: true,
    };

    fn suite(fingerprint: &str) -> Vec<(String, Option<String>)> {
        vec![("sf-game::mapgen".into(), Some(fingerprint.into()))]
    }

    fn register(unproven: &[&str]) -> Verdicts {
        let record = Record {
            fingerprint: Some("a".into()),
            unproven: unproven.iter().map(|name| (*name).into()).collect(),
            seconds: BTreeMap::from([
                ("fast".into(), 0.1),
                ("long".into(), 0.5),
                ("slow".into(), 3.0),
            ]),
        };
        Verdicts(BTreeMap::from([("sf-game::mapgen".into(), record)]))
    }

    fn job(filter: Filter, estimate: f64) -> Job {
        Job {
            binary: 0,
            filter,
            estimate,
        }
    }

    fn only(test: &str) -> Filter {
        Filter::Only(test.into())
    }

    fn except(tests: &[&str]) -> Filter {
        Filter::Except(tests.iter().map(|name| (*name).into()).collect())
    }

    fn all_split() -> Vec<Job> {
        vec![
            job(only("slow"), 3.0),
            job(only("long"), 0.5),
            job(except(&["long", "slow"]), 0.1),
        ]
    }

    #[test]
    fn a_proven_binary_is_not_run_again() {
        let plan = plan(&suite("a"), &register(&[]), &FULL);
        assert_eq!(plan.jobs, []);
        assert_eq!(plan.proven, [0]);
    }

    #[test]
    fn a_changed_binary_runs_its_long_tests_alone_and_first() {
        let plan = plan(&suite("b"), &register(&[]), &FULL);
        assert_eq!(plan.jobs, all_split());
        assert!(plan.skipped.is_empty());
        assert!(plan.proven.is_empty());
    }

    #[test]
    fn a_quick_run_skips_the_slow_tests() {
        let plan = plan(&suite("b"), &register(&[]), &QUICK);
        assert_eq!(
            plan.jobs,
            [job(only("long"), 0.5), job(except(&["long", "slow"]), 0.1)]
        );
        assert_eq!(plan.skipped, BTreeMap::from([(0, vec!["slow".into()])]));
    }

    #[test]
    fn a_full_run_after_a_quick_one_only_runs_what_was_skipped() {
        let full = plan(&suite("a"), &register(&["slow"]), &FULL);
        assert_eq!(full.jobs, [job(only("slow"), 3.0)]);
        assert!(full.proven.is_empty());
        let quick = plan(&suite("a"), &register(&["slow"]), &QUICK);
        assert_eq!(quick.jobs, []);
        assert_eq!(quick.proven, [0]);
    }

    #[test]
    fn without_cache_everything_runs() {
        let options = Options {
            quick: false,
            cached: false,
        };
        let plan = plan(&suite("a"), &register(&[]), &options);
        assert_eq!(plan.jobs, all_split());
        assert!(plan.proven.is_empty());
    }

    #[test]
    fn an_unknown_binary_runs_whole_and_first() {
        let mut suites = suite("b");
        suites.push(("sf-core::sf_core".into(), None));
        let plan = plan(&suites, &register(&[]), &FULL);
        assert_eq!(
            plan.jobs[0],
            Job {
                binary: 1,
                filter: Filter::Everything,
                estimate: f64::INFINITY
            }
        );
        assert_eq!(plan.jobs.len(), 4);
    }
}
