use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const STATE: &str = "state.json";
const STATE_LOCK: &str = "state.lock";

const SETTING_VARIABLES: [&str; 9] = [
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
    "CARGO_TARGET_DIR",
    "CARGO_BUILD_TARGET",
    "CARGO_INCREMENTAL",
    "RUSTC_WRAPPER",
    "RUSTC_BOOTSTRAP",
    "SANDFIGHT_PLAY_URL",
];
const PREFIXES: [&str; 2] = ["CARGO_PROFILE_", "PROPTEST_"];
const TOOLCHAIN_VARIABLE: &str = "RUSTUP_TOOLCHAIN";
const TOOLCHAIN_FILE: &str = "rust-toolchain.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    Build,
    Quick,
    Slow,
    Format,
    Clippy,
    Site,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub green: bool,
    pub report: String,
    pub seconds: f64,
    #[serde(skip)]
    pub unsaved: bool,
}

impl Outcome {
    pub fn failed(report: String) -> Outcome {
        Outcome {
            green: false,
            report,
            seconds: 0.0,
            unsaved: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    TestQuick,
    Test,
    Ci,
}

impl Request {
    pub fn stages(self) -> &'static [Stage] {
        match self {
            Request::TestQuick => &[Stage::Build, Stage::Quick],
            Request::Test => &[Stage::Build, Stage::Quick, Stage::Slow],
            Request::Ci => &[
                Stage::Build,
                Stage::Quick,
                Stage::Slow,
                Stage::Format,
                Stage::Clippy,
                Stage::Site,
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tree: u64,
    pub setting: u64,
    pub saved_at: u64,
    pub stages: BTreeMap<Stage, Outcome>,
}

impl State {
    pub fn new(tree: u64, setting: u64) -> State {
        State {
            tree,
            setting,
            ..State::default()
        }
    }

    pub fn matches(&self, tree: u64, setting: u64) -> bool {
        self.tree == tree && self.setting == setting
    }

    pub fn answers(&self, tree: u64, setting: u64, request: Request) -> bool {
        self.matches(tree, setting) && self.missing(request).is_empty()
    }

    pub fn missing(&self, request: Request) -> Vec<Stage> {
        request
            .stages()
            .iter()
            .copied()
            .filter(|&stage| !self.stages.contains_key(&stage) && !self.ruled_out(stage))
            .collect()
    }

    fn ruled_out(&self, stage: Stage) -> bool {
        let red = |stage| self.stages.get(&stage).is_some_and(|found| !found.green);
        match stage {
            Stage::Quick => red(Stage::Build),
            Stage::Slow => red(Stage::Build) || red(Stage::Quick),
            _ => false,
        }
    }

    pub fn age(&self) -> u64 {
        now().saturating_sub(self.saved_at)
    }

    pub fn load(folder: &Path) -> State {
        fs::read(folder.join(STATE))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn modified(folder: &Path) -> Option<SystemTime> {
        fs::metadata(folder.join(STATE)).ok()?.modified().ok()
    }

    pub fn record(
        folder: &Path,
        tree: u64,
        setting: u64,
        stage: Stage,
        found: Outcome,
    ) -> Result<()> {
        change(folder, |state| {
            if !state.matches(tree, setting) {
                *state = State::new(tree, setting);
            }
            state.stages.insert(stage, found);
            state.saved_at = now();
        })
    }

    pub fn forget_red(folder: &Path, tree: u64, stages: &[Stage]) -> Result<()> {
        change(folder, |state| {
            if state.tree != tree {
                return;
            }
            state
                .stages
                .retain(|stage, found| found.green || !stages.contains(stage));
        })
    }
}

fn change(folder: &Path, edit: impl FnOnce(&mut State)) -> Result<()> {
    fs::create_dir_all(folder).with_context(|| format!("création de {}", folder.display()))?;
    let lock = File::create(folder.join(STATE_LOCK)).context("verrou de l'état")?;
    lock.lock().context("verrou de l'état")?;
    let mut state = State::load(folder);
    let before = state.clone();
    edit(&mut state);
    if state == before {
        return Ok(());
    }
    replace(&folder.join(STATE), &serde_json::to_vec(&state)?)
}

pub fn replace(path: &Path, content: &[u8]) -> Result<()> {
    let draft: PathBuf = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&draft, content)
        .and_then(|()| fs::rename(&draft, path))
        .with_context(|| format!("écriture de {}", path.display()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

pub fn setting(root: &Path) -> u64 {
    let toolchain = fs::read_to_string(root.join(TOOLCHAIN_FILE)).unwrap_or_default();
    setting_of(std::env::vars_os(), channel(&toolchain))
}

fn channel(toolchain: &str) -> Option<&str> {
    toolchain.lines().find_map(|line| {
        let value = line.trim().strip_prefix("channel")?.trim_start();
        value
            .strip_prefix('=')?
            .trim()
            .strip_prefix('"')?
            .split('"')
            .next()
    })
}

fn setting_of(
    variables: impl IntoIterator<Item = (OsString, OsString)>,
    channel: Option<&str>,
) -> u64 {
    let usual = |value: &OsString| {
        let rest = value
            .to_str()
            .zip(channel)
            .and_then(|(value, channel)| value.strip_prefix(channel));
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    };
    let mut kept: Vec<(OsString, OsString)> = variables
        .into_iter()
        .filter(|(name, value)| {
            name.to_str().is_some_and(|name| {
                SETTING_VARIABLES.contains(&name)
                    || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
                    || name == TOOLCHAIN_VARIABLE && !usual(value)
            })
        })
        .collect();
    kept.sort();
    let mut hasher = DefaultHasher::new();
    kept.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(green: bool) -> Outcome {
        Outcome {
            green,
            report: String::new(),
            seconds: 0.0,
            unsaved: false,
        }
    }

    fn state(stages: &[(Stage, bool)]) -> State {
        let mut state = State::new(1, 2);
        state.stages = stages
            .iter()
            .map(|&(stage, green)| (stage, outcome(green)))
            .collect();
        state
    }

    #[test]
    fn a_state_answers_only_for_its_tree_setting_and_known_stages() {
        let quick = state(&[(Stage::Build, true), (Stage::Quick, true)]);
        assert!(quick.answers(1, 2, Request::TestQuick));
        assert!(!quick.answers(3, 2, Request::TestQuick));
        assert!(!quick.answers(1, 3, Request::TestQuick));
        assert!(!quick.answers(1, 2, Request::Test));
        assert_eq!(quick.missing(Request::Test), [Stage::Slow]);
    }

    #[test]
    fn a_red_stage_rules_out_the_ones_that_will_not_come() {
        let build = state(&[(Stage::Build, false)]);
        assert!(build.answers(1, 2, Request::Test));
        assert_eq!(
            build.missing(Request::Ci),
            [Stage::Format, Stage::Clippy, Stage::Site]
        );
        let quick = state(&[(Stage::Build, true), (Stage::Quick, false)]);
        assert!(quick.answers(1, 2, Request::Test));
    }

    #[test]
    fn a_red_stage_is_forgotten_once_told() {
        let folder = std::env::temp_dir().join(format!("xtask-state-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(State::load(&folder), State::default());
        State::record(&folder, 1, 2, Stage::Build, outcome(true)).unwrap();
        State::record(&folder, 1, 2, Stage::Quick, outcome(false)).unwrap();
        State::record(&folder, 1, 2, Stage::Format, outcome(false)).unwrap();
        State::forget_red(&folder, 9, Request::Test.stages()).unwrap();
        assert_eq!(State::load(&folder).stages.len(), 3);
        State::forget_red(&folder, 1, Request::Test.stages()).unwrap();
        let left: Vec<Stage> = State::load(&folder).stages.into_keys().collect();
        assert_eq!(left, [Stage::Build, Stage::Format]);
        State::record(&folder, 3, 2, Stage::Site, outcome(true)).unwrap();
        assert_eq!(State::load(&folder).stages.len(), 1);
        fs::write(folder.join(STATE), "{").unwrap();
        assert_eq!(State::load(&folder), State::default());
        fs::remove_dir_all(&folder).unwrap();
    }

    fn of(pairs: &[(&str, &str)]) -> u64 {
        setting_of(
            pairs
                .iter()
                .map(|(name, value)| (name.into(), value.into())),
            Some("1.100.1"),
        )
    }

    #[test]
    fn only_the_variables_that_change_the_result_make_the_setting() {
        let plain = of(&[]);
        assert_eq!(of(&[("HOME", "/a")]), plain);
        for name in [
            "RUSTFLAGS",
            "CARGO_PROFILE_DEV_OPT_LEVEL",
            "RUSTC_WRAPPER",
            "PROPTEST_CASES",
        ] {
            assert_ne!(of(&[(name, "1")]), plain, "{name}");
        }
        assert_eq!(
            of(&[("RUSTFLAGS", "1"), ("RUSTC_WRAPPER", "2")]),
            of(&[("RUSTC_WRAPPER", "2"), ("RUSTFLAGS", "1")])
        );
    }

    #[test]
    fn only_a_toolchain_other_than_the_pinned_one_counts() {
        let plain = of(&[]);
        for usual in ["1.100.1", "1.100.1-x86_64-unknown-linux-gnu"] {
            assert_eq!(of(&[("RUSTUP_TOOLCHAIN", usual)]), plain, "{usual}");
        }
        for other in ["nightly-x86_64-unknown-linux-gnu", "1.100.10", "stable"] {
            assert_ne!(of(&[("RUSTUP_TOOLCHAIN", other)]), plain, "{other}");
        }
        assert_eq!(
            channel("[toolchain]\nchannel = \"1.100.1\"\ntargets = []\n"),
            Some("1.100.1")
        );
    }
}
